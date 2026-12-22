//! Engine, key listener, permission, output facts, menu bar item and preferences.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use gpui_kit::*;
use parking_lot::Mutex;
use upstroke_engine::{Config, Engine, OutputChoice, output_devices};

use super::{Model, TICK};
use crate::catalog;
use crate::listen;
use crate::menus;
use crate::os::{self, Tray, TrayEvent, TrayLabels};
use crate::settings::{LangPref, LatencyPref, ThemePref};
use crate::texts;
use crate::{view, window};

/// How long secure input must last before it is mentioned.
const SECURE_AFTER: Duration = Duration::from_secs(2);
/// Ticks between the once-a-second jobs.
const SECOND: u32 = 5;
/// Gives this user read access to the keyboards on Linux, after the next login.
const INPUT_GROUP_COMMAND: &str = "sudo usermod -aG input $USER";
impl Model {
    fn config(&self) -> Config {
        Config {
            output: self
                .settings
                .output
                .clone()
                .map_or(OutputChoice::SystemDefault, OutputChoice::Device),
            buffer_frames: self.settings.latency.frames(),
            idle_sleep: (self.settings.idle_sleep > 0)
                .then(|| Duration::from_secs(self.settings.idle_sleep)),
        }
    }

    fn apply_config(&mut self, cx: &mut Context<Self>) {
        if let Some(engine) = &self.engine {
            engine.set_config(self.config());
        }
        self.save_soon(cx);
        cx.notify();
    }

    /// Build the first bank off the main thread, then open the stream and the key listener.
    pub(super) fn start_engine(&mut self, cx: &mut Context<Self>) {
        let sound = self.settings.sound.clone();
        cx.spawn(async move |this, cx| {
            let first = sound.clone();
            let (bank, error) = cx
                .background_executor()
                .spawn(async move { Self::first_bank(&first) })
                .await;
            let started = this.update(cx, |m, cx| match bank {
                Ok(bank) => {
                    let bank = Arc::new(bank);
                    // A fallback bank is not the sound that was asked for.
                    m.installed = error.is_none().then(|| (sound.clone(), Arc::clone(&bank)));
                    let (engine, typing, pointer) =
                        Engine::start(m.config(), bank, m.settings.sound.mix, m.settings.volume);
                    m.engine = Some(engine);
                    m.typing = Some(Arc::new(Mutex::new(typing)));
                    m.pointer = Some(pointer);
                    m.bank_rate = super::sound::FIRST_RATE;
                    m.bank_error = error;
                    m.devices_changed(cx);
                    if m.permission {
                        m.start_listener();
                    }
                    // Changed while the first bank was building.
                    if m.settings.sound != sound {
                        m.rebuild(false, cx);
                    }
                    m.fill_slots(cx);
                    cx.notify();
                }
                Err(e) => {
                    m.bank_error = Some(e.to_string());
                    cx.notify();
                }
            });
            if started.is_err() {
                log::debug!("app closed before the engine started");
            }
        })
        .detach();
    }

    fn start_listener(&mut self) {
        let Some(typing) = &self.typing else {
            return;
        };
        if self.listener.is_some() {
            return;
        }
        let handler = listen::handler(Arc::clone(&self.shared), Arc::clone(typing));
        match upstroke_platform::listen(handler) {
            Ok(listener) => {
                self.listener = Some(listener);
                self.listen_error = None;
            }
            Err(e) => {
                log::warn!("key listener did not start: {e}");
                self.listen_error = Some(e.to_string());
            }
        }
    }

    /// Whether the app keeps running once its window is closed: only if there is a way back.
    pub(crate) fn stays_when_closed(&self) -> bool {
        !cfg!(target_os = "linux") || self.tray.as_ref().is_some_and(Tray::visible)
    }

    pub fn request_permission(&mut self, cx: &mut Context<Self>) {
        if !self.demo {
            // Linux has no prompt: hand over the command, never run it.
            if cfg!(target_os = "linux") {
                cx.write_to_clipboard(ClipboardItem::new_string(INPUT_GROUP_COMMAND.to_owned()));
            }
            upstroke_platform::request_listen();
            upstroke_platform::open_listen_settings();
        }
    }

    /// The online guide in the browser; the app itself fetches nothing.
    pub fn open_guide(&self, import: bool, cx: &mut Context<Self>) {
        if !self.demo {
            cx.open_url(&texts::guide_url(import));
        }
    }

    pub fn restart(&mut self, cx: &mut Context<Self>) {
        if !self.demo {
            self.save_now();
            // The mounted AppImage is gone after quitting: start the image file itself.
            if cfg!(target_os = "linux")
                && let Some(image) = std::env::var_os("APPIMAGE")
            {
                cx.set_restart_path(image.into());
            }
            cx.restart();
        }
    }

    pub(super) fn start_ticking(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let mut n: u32 = 0;
            loop {
                cx.background_executor().timer(TICK).await;
                n = n.wrapping_add(1);
                if this.update(cx, |m, cx| m.tick(n, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn tick(&mut self, n: u32, cx: &mut Context<Self>) {
        self.poll_tray(cx);
        if self.instance.as_ref().is_some_and(|i| i.show_requested()) {
            cx.defer(window::open);
        }
        let second = n.is_multiple_of(SECOND);
        let visible = self.shared.watching();
        if second {
            if !self.permission && upstroke_platform::can_listen() {
                self.permission = true;
                self.start_listener();
                cx.notify();
            }
            self.check_microphone(cx);
            if visible {
                self.check_secure_input(cx);
            }
        }
        // Hidden: once a second is enough to follow a change of device.
        if visible || second {
            self.read_status(cx);
        }
    }

    fn read_status(&mut self, cx: &mut Context<Self>) {
        let Some(engine) = &self.engine else {
            return;
        };
        let status = engine.status();
        let device_changed = status.device != self.status.device;
        if status != self.status {
            self.status = status;
            cx.notify();
        }
        if device_changed {
            self.devices_changed(cx);
        }
        let rate = self.status.sample_rate;
        if rate != 0 && rate != self.bank_rate {
            self.rebuild(false, cx);
        }
    }

    /// Ask the system about devices off the main thread.
    pub fn devices_changed(&mut self, cx: &mut Context<Self>) {
        if self.demo {
            return;
        }
        let uid = self.status.device.as_ref().map(|d| d.id.clone());
        self.facts_for.clone_from(&uid);
        cx.spawn(async move |this, cx| {
            let asked = uid.clone();
            let (facts, devices) = cx
                .background_executor()
                .spawn(async move {
                    (
                        upstroke_platform::output_facts(asked.as_deref()),
                        output_devices(),
                    )
                })
                .await;
            let applied = this.update(cx, |m, cx| {
                // A later change has its own answer on the way.
                if m.facts_for == uid {
                    m.facts = facts;
                    m.devices = devices;
                    cx.notify();
                }
            });
            if applied.is_err() {
                log::debug!("app is closing");
            }
        })
        .detach();
    }

    fn check_microphone(&mut self, cx: &mut Context<Self>) {
        if !self.settings.quiet_on_mic {
            return;
        }
        cx.spawn(async move |this, cx| {
            let used = cx
                .background_executor()
                .spawn(async { upstroke_platform::microphone_in_use() })
                .await;
            let applied = this.update(cx, |m, cx| {
                let muted = used && m.settings.quiet_on_mic;
                if m.shared.muted.swap(muted, Ordering::Relaxed) != muted {
                    if muted {
                        m.stop_listening();
                    }
                    cx.notify();
                }
            });
            if applied.is_err() {
                log::debug!("app is closing");
            }
        })
        .detach();
    }

    fn check_secure_input(&mut self, cx: &mut Context<Self>) {
        if upstroke_platform::secure_input_active() {
            let since = *self.secure_since.get_or_insert_with(Instant::now);
            if !self.secure_note && since.elapsed() >= SECURE_AFTER {
                self.secure_note = true;
                cx.notify();
            }
        } else {
            self.secure_since = None;
            if std::mem::take(&mut self.secure_note) {
                cx.notify();
            }
        }
    }

    pub fn set_enabled(&mut self, on: bool, cx: &mut Context<Self>) {
        if !on {
            self.stop_listening();
        }
        self.settings.enabled = on;
        self.shared.enabled.store(on, Ordering::Relaxed);
        if let Some(tray) = &mut self.tray {
            tray.set_enabled(on);
        }
        self.save_soon(cx);
        cx.notify();
    }

    pub fn set_output(&mut self, device: Option<String>, cx: &mut Context<Self>) {
        self.settings.output = device;
        self.apply_config(cx);
    }

    pub fn set_latency(&mut self, latency: LatencyPref, cx: &mut Context<Self>) {
        self.settings.latency = latency;
        self.apply_config(cx);
    }

    pub fn set_idle_sleep(&mut self, seconds: u64, cx: &mut Context<Self>) {
        self.settings.idle_sleep = seconds;
        self.apply_config(cx);
    }

    pub fn set_quiet_on_mic(&mut self, on: bool, cx: &mut Context<Self>) {
        self.settings.quiet_on_mic = on;
        if !on {
            self.shared.muted.store(false, Ordering::Relaxed);
        }
        self.save_soon(cx);
        cx.notify();
    }

    pub fn set_autostart(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.demo {
            return;
        }
        if let Err(e) = os::set_autostart(on) {
            log::warn!("could not change the login item: {e}");
        }
        self.autostart = os::autostart_enabled();
        cx.notify();
    }

    pub fn set_hide_dock(&mut self, hide: bool, cx: &mut Context<Self>) {
        self.settings.hide_dock = hide;
        // Without a menu bar item the Dock is the only way back.
        if self.tray.is_some() {
            os::set_dock_visible(!hide);
            cx.activate(true);
        }
        self.save_soon(cx);
        cx.notify();
    }

    pub fn set_language(&mut self, pref: LangPref, cx: &mut Context<Self>) {
        self.settings.language = pref;
        texts::set_lang(texts::resolve(pref));
        menus::set_menu_bar(cx);
        let labels = tray_labels();
        if let Some(tray) = &mut self.tray {
            tray.set_labels(&labels);
        }
        self.sync_tray_sounds();
        self.save_soon(cx);
        cx.notify();
        cx.refresh_windows();
    }

    pub fn set_theme(&mut self, pref: ThemePref, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.theme = pref;
        view::apply_theme(pref, window.appearance(), cx);
        self.save_soon(cx);
        cx.notify();
        cx.refresh_windows();
    }

    pub(super) fn start_tray(&mut self) {
        let sounds = self.tray_sounds();
        let selected = catalog::key_of(&self.settings.selected);
        match Tray::new(os::TRAY_ICON, &tray_labels(), &sounds, &selected) {
            Ok(tray) => {
                tray.set_enabled(self.settings.enabled);
                self.tray = Some(tray);
                if self.settings.hide_dock {
                    os::set_dock_visible(false);
                }
            }
            Err(e) => log::warn!("no menu bar item: {e}"),
        }
    }

    fn tray_sounds(&self) -> Vec<(String, String)> {
        catalog::all(&self.settings)
            .into_iter()
            .map(|e| (catalog::key_of(&e.selection), e.name))
            .collect()
    }

    pub(super) fn sync_tray_sounds(&mut self) {
        let sounds = self.tray_sounds();
        let selected = catalog::key_of(&self.settings.selected);
        if let Some(tray) = &mut self.tray {
            tray.set_presets(&sounds, &selected);
        }
    }

    fn poll_tray(&mut self, cx: &mut Context<Self>) {
        let events = match &mut self.tray {
            Some(tray) => tray.poll(),
            None => return,
        };
        for event in events {
            match event {
                TrayEvent::ToggleEnabled => {
                    let on = !self.settings.enabled;
                    self.set_enabled(on, cx);
                }
                // Chosen while working elsewhere: no preview.
                TrayEvent::Sound(key) => {
                    if let Some(selection) = catalog::from_key(&key) {
                        self.select(selection, false, cx);
                    }
                }
                // Deferred: the new window reads this model.
                TrayEvent::Open => cx.defer(window::open),
                TrayEvent::Quit => cx.quit(),
            }
        }
    }
}

fn tray_labels() -> TrayLabels {
    let t = texts::t();
    TrayLabels {
        tooltip: t.tray_tooltip.to_owned(),
        enabled: t.tray_enabled.to_owned(),
        sounds: t.tray_sounds.to_owned(),
        open: t.tray_open.to_owned(),
        quit: t.tray_quit.to_owned(),
    }
}
