//! Choosing and shaping sounds: selection, sliders, saved sounds, packs and bank builds.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::*;
use upstroke_engine::{KeyEvent, now_ns};
use upstroke_sound::pack::{self, PackError};
use upstroke_sound::{Bank, Key, Sound, presets};

use super::Model;
use crate::catalog::{self, Entry};
use crate::knobs::{self, Knob};
use crate::settings::{self, Custom, DEFAULT_VOLUME, Pack, Selection};
use crate::sound_jobs::Job;

/// Shortest time between the starts of two bank builds while a slider is dragged.
const BUILD_SPACING: Duration = Duration::from_millis(60);
const PREVIEW_HOLD: Duration = Duration::from_millis(70);
const PREVIEW_GAP: Duration = Duration::from_millis(40);
/// F, J and space.
const PREVIEW_KEYS: [Key; 3] = [Key(0x09), Key(0x0D), Key(0x2C)];
/// Rate used until the stream reports its own.
pub(super) const FIRST_RATE: u32 = 48_000;

impl Model {
    pub fn entry(&self) -> Option<Entry> {
        catalog::find(&self.settings, &self.settings.selected)
    }

    /// Id that picks the accent colour.
    pub fn stem(&self) -> String {
        self.entry().map_or_else(String::new, |e| e.stem)
    }

    /// The selected sound without any change.
    pub fn base(&self) -> Sound {
        catalog::base_sound(&self.settings, &self.settings.selected).unwrap_or_default()
    }

    pub fn is_modified(&self) -> bool {
        knobs::differs(&self.settings.sound, &self.base())
    }

    pub fn select(&mut self, selection: Selection, preview: bool, cx: &mut Context<Self>) {
        // Picking the selected sound again only plays it: changes made to it stay.
        if selection == self.settings.selected {
            if preview {
                self.play_preview(cx);
            }
            return;
        }
        let Some(sound) = catalog::base_sound(&self.settings, &selection) else {
            return;
        };
        // While comparing, a pick is a change of side: nothing is written.
        if let Some(compare) = &mut self.compare {
            compare.pick(selection, sound);
            self.show_active_side(preview, cx);
            return;
        }
        self.settings.selected = selection;
        self.sound_changed(sound, preview, cx);
        self.sync_tray_sounds();
    }

    fn sound_changed(&mut self, sound: Sound, preview: bool, cx: &mut Context<Self>) {
        if let Some(compare) = &mut self.compare {
            compare.edit(sound.clone());
        }
        self.settings.sound = sound;
        self.bank_error = None;
        if let Some(engine) = &self.engine {
            engine.set_mix(self.settings.sound.mix);
        }
        self.rebuild(preview, cx);
        self.save_soon(cx);
        cx.notify();
    }

    pub fn set_knob(&mut self, knob: Knob, value: f32, cx: &mut Context<Self>) {
        if knob == Knob::Volume {
            self.settings.volume = value;
            if let Some(engine) = &self.engine {
                engine.set_volume(value);
            }
            self.save_soon(cx);
            cx.notify();
            return;
        }
        let mut sound = self.settings.sound.clone();
        knob.set(&mut sound, value);
        if sound != self.settings.sound {
            self.sound_changed(sound, false, cx);
        }
    }

    /// Back to the value the selected sound has.
    pub fn reset_knob(&mut self, knob: Knob, cx: &mut Context<Self>) {
        let value = if knob == Knob::Volume {
            Some(DEFAULT_VOLUME)
        } else {
            knob.get(&self.base(), DEFAULT_VOLUME)
        };
        if let Some(v) = value {
            self.set_knob(knob, v, cx);
        }
    }

    /// Change a selector (switch kind, plate, keycaps).
    pub fn edit_sound(&mut self, f: impl FnOnce(&mut Sound), cx: &mut Context<Self>) {
        let mut sound = self.settings.sound.clone();
        f(&mut sound);
        if sound != self.settings.sound {
            self.sound_changed(sound, true, cx);
        }
    }

    pub fn reset_sound(&mut self, cx: &mut Context<Self>) {
        let base = self.base();
        self.sound_changed(base, true, cx);
    }

    pub fn save_as(&mut self, name: &str, cx: &mut Context<Self>) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let id = 1 + self.settings.custom.iter().map(|c| c.id).max().unwrap_or(0);
        let stem = self.stem();
        self.settings.custom.push(Custom {
            id,
            name: name.to_owned(),
            stem,
            sound: self.settings.sound.clone(),
        });
        self.settings.selected = Selection::Custom(id);
        if let Some(compare) = &mut self.compare {
            compare.saved_as(Selection::Custom(id));
        }
        self.sync_tray_sounds();
        self.save_soon(cx);
        cx.notify();
    }

    pub fn rename_custom(&mut self, id: u64, name: &str, cx: &mut Context<Self>) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        if let Some(c) = self.settings.custom.iter_mut().find(|c| c.id == id) {
            c.name = name.to_owned();
            self.sync_tray_sounds();
            self.save_soon(cx);
            cx.notify();
        }
    }

    pub fn delete_custom(&mut self, id: u64, cx: &mut Context<Self>) {
        if self
            .compare
            .as_ref()
            .is_some_and(|c| c.uses(&Selection::Custom(id)))
        {
            self.end_compare(cx);
        }
        self.settings.custom.retain(|c| c.id != id);
        if self.settings.selected == Selection::Custom(id) {
            self.select(Selection::default(), false, cx);
        }
        self.sync_tray_sounds();
        self.save_soon(cx);
        cx.notify();
    }

    /// Copy a pack folder into the app's library and select it.
    pub fn import_pack(&mut self, source: PathBuf, cx: &mut Context<Self>) {
        let Some(library) = settings::config_dir().filter(|_| !self.demo) else {
            return;
        };
        let library = library.join("packs");
        self.import_error = None;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { import(&source, &library) })
                .await;
            if this
                .update(cx, |m, cx| match result {
                    Ok(found) => {
                        let dir = found.dir.clone();
                        m.settings.packs.retain(|p| p.dir != dir);
                        m.settings.packs.push(found);
                        m.select(Selection::Pack(dir), true, cx);
                    }
                    Err(e) => {
                        m.import_error = Some(e.to_string());
                        cx.notify();
                    }
                })
                .is_err()
            {
                log::debug!("app is closing; the pack stays unlisted");
            }
        })
        .detach();
    }

    pub fn dismiss_import_error(&mut self, cx: &mut Context<Self>) {
        self.import_error = None;
        cx.notify();
    }

    /// Ask for a new bank of the current sound.
    pub(super) fn rebuild(&mut self, preview: bool, cx: &mut Context<Self>) {
        if self.engine.is_none() {
            // Demo, or still starting: only the keys can be shown.
            if preview {
                self.play_preview(cx);
            }
            return;
        }
        let rate = match self.status.sample_rate {
            0 => FIRST_RATE,
            r => r,
        };
        self.bank_rate = rate;
        let job = Job {
            selection: self.settings.selected.clone(),
            sound: self.settings.sound.clone(),
            rate,
            preview,
        };
        if let Some(job) = self.jobs.submit(job) {
            run_jobs(job, cx);
        }
    }

    /// Start building a side of the compare that has no bank, if nothing else is building.
    pub(super) fn fill_slots(&mut self, cx: &mut Context<Self>) {
        if self.jobs.is_idle()
            && let Some(job) = self.slot_job()
            && let Some(job) = self.jobs.submit(job)
        {
            run_jobs(job, cx);
        }
    }

    fn slot_job(&self) -> Option<Job> {
        // No engine, no rate to build for.
        self.engine.as_ref()?;
        let (selection, sound) = self.compare.as_ref()?.missing(self.bank_rate)?;
        Some(Job {
            selection: selection.clone(),
            sound: sound.clone(),
            rate: self.bank_rate,
            preview: false,
        })
    }

    /// The build after the finished one: a waiting request, else a side still without a bank.
    fn next_build(&mut self) -> Option<Job> {
        if let Some(job) = self.jobs.next_job() {
            return Some(job);
        }
        let job = self.slot_job()?;
        self.jobs.submit(job)
    }

    fn finish_job(&mut self, job: &Job, bank: Result<Bank, PackError>, cx: &mut Context<Self>) {
        // A build for the other side of a compare only fills that side.
        let wanted = job.selection == self.settings.selected || job.sound == self.settings.sound;
        let bank = bank.map(Arc::new);
        if let Some(compare) = &mut self.compare {
            compare.built(&job.sound, job.rate, bank.as_ref().ok().map(Arc::clone));
        }
        match bank {
            Ok(bank) => {
                if wanted {
                    self.install(job.sound.clone(), bank);
                }
                if job.preview {
                    if self.jobs.superseded() {
                        self.jobs.keep_preview();
                    } else if wanted {
                        self.play_preview(cx);
                    }
                }
            }
            Err(e) => {
                if wanted && !self.jobs.superseded() {
                    self.bank_error = Some(e.to_string());
                    cx.notify();
                }
            }
        }
    }

    pub(super) fn install(&mut self, sound: Sound, bank: Arc<Bank>) {
        if let Some(engine) = &self.engine {
            engine.set_bank(Arc::clone(&bank));
        }
        self.installed = Some((sound, bank));
    }

    /// Press and release F, J and space, from the window's queue.
    pub(super) fn play_preview(&mut self, cx: &mut Context<Self>) {
        // The listen test is already playing.
        if self.listening.is_some() {
            return;
        }
        self.preview += 1;
        let this_preview = self.preview;
        for key in PREVIEW_KEYS {
            self.send(key, false);
        }
        cx.spawn(async move |this, cx| {
            for key in PREVIEW_KEYS {
                for (down, wait) in [(true, PREVIEW_HOLD), (false, PREVIEW_GAP)] {
                    let go = this.update(cx, |m, _| {
                        let current = m.preview == this_preview;
                        if current {
                            m.send(key, down);
                        }
                        current
                    });
                    if !matches!(go, Ok(true)) {
                        return;
                    }
                    cx.background_executor().timer(wait).await;
                }
            }
        })
        .detach();
    }

    /// End a running preview and unlight its keys. No release is played: it would be heard as
    /// three clacks before whatever comes next.
    pub(super) fn cancel_preview(&mut self) {
        self.preview += 1;
        for key in PREVIEW_KEYS {
            self.shared.light(key, false);
        }
    }

    /// Light a key and play it from the window (preview, mouse and listen test).
    pub(super) fn send(&mut self, key: Key, down: bool) {
        self.shared.light(key, down);
        if self.shared.audible()
            && let Some(sender) = &mut self.pointer
        {
            sender.send(KeyEvent {
                key,
                down,
                at_ns: now_ns(),
            });
        }
    }

    pub fn pointer_down(&mut self, key: Key) {
        self.pointer_up();
        self.held = Some(key);
        self.shared.interrupt();
        self.send(key, true);
    }

    pub fn pointer_up(&mut self) {
        if let Some(key) = self.held.take() {
            self.send(key, false);
        }
    }

    /// The bank the engine starts with; the default preset if the chosen sound cannot be loaded.
    pub(super) fn first_bank(sound: &Sound) -> (Result<Bank, PackError>, Option<String>) {
        match Bank::build(sound, FIRST_RATE) {
            Ok(bank) => (Ok(bank), None),
            Err(e) => {
                let fallback = presets::by_id(presets::DEFAULT_ID).unwrap_or_default();
                (Bank::build(&fallback, FIRST_RATE), Some(e.to_string()))
            }
        }
    }
}

fn import(source: &std::path::Path, library: &std::path::Path) -> Result<Pack, PackError> {
    let dir = pack::import(source, library)?;
    let name = pack::inspect(&dir)?;
    Ok(Pack { name, dir })
}

/// Build banks one after the other until no newer request waits.
fn run_jobs(first: Job, cx: &mut Context<Model>) {
    cx.spawn(async move |this, cx| {
        let mut job = first;
        loop {
            let started = Instant::now();
            let (sound, rate) = (job.sound.clone(), job.rate);
            let bank = cx
                .background_executor()
                .spawn(async move { Bank::build(&sound, rate) })
                .await;
            if this
                .update(cx, |m, cx| m.finish_job(&job, bank, cx))
                .is_err()
            {
                break;
            }
            let rest = BUILD_SPACING.saturating_sub(started.elapsed());
            cx.background_executor().timer(rest).await;
            match this.update(cx, |m, _| m.next_build()) {
                Ok(Some(next)) => job = next,
                _ => break,
            }
        }
    })
    .detach();
}
