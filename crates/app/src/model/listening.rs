//! The listen test and the A/B compare: playing the script, switching sides.

use std::sync::Arc;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use gpui_kit::*;
use upstroke_sound::{Bank, Key};

use super::Model;
use crate::args::Args;
use crate::catalog;
use crate::compare::{Compare, Side};
use crate::demo;
use crate::listen_test::{Act, Player};

impl Model {
    pub fn listening(&self) -> bool {
        self.listening.is_some()
    }

    /// The test makes sound, so it needs the master switch on and no microphone in use.
    pub fn can_listen_test(&self) -> bool {
        self.shared.audible()
    }

    pub fn toggle_listening(&mut self, cx: &mut Context<Self>) {
        if self.listening() {
            self.stop_listening();
        } else {
            self.start_listening(cx);
        }
        cx.notify();
    }

    fn start_listening(&mut self, cx: &mut Context<Self>) {
        if self.listening() || !self.can_listen_test() {
            return;
        }
        self.cancel_preview();
        self.listening = Some(Vec::new());
        self.test_run += 1;
        // A demo only shows the state.
        if !self.demo {
            self.shared.take_interrupt();
            play(self.test_run, cx);
        }
    }

    /// Stop the test, letting go of every key it holds.
    pub fn stop_listening(&mut self) {
        self.release_test_keys();
        if self.listening.take().is_some() {
            self.test_run += 1;
            self.shared.interrupt();
        }
    }

    fn release_test_keys(&mut self) {
        let held = self.listening.as_mut().map(std::mem::take);
        for key in held.into_iter().flatten() {
            self.send(key, false);
        }
    }

    fn test_key(&mut self, key: Key, down: bool) {
        let Some(held) = &mut self.listening else {
            return;
        };
        if down {
            held.push(key);
        } else if let Some(at) = held.iter().position(|k| *k == key) {
            held.swap_remove(at);
        } else {
            // Already let go when the test gave way.
            return;
        }
        self.send(key, down);
    }

    pub fn toggle_compare(&mut self, cx: &mut Context<Self>) {
        if self.compare.is_some() {
            self.end_compare(cx);
            return;
        }
        if !self.can_listen_test() {
            return;
        }
        self.compare = Some(self.new_compare());
        self.start_listening(cx);
        self.fill_slots(cx);
        cx.notify();
    }

    /// The current sound as side A, with its bank if that is the one installed.
    fn new_compare(&self) -> Compare<Arc<Bank>> {
        let sound = self.settings.sound.clone();
        let bank = self
            .installed
            .as_ref()
            .filter(|(of, _)| *of == sound)
            .map(|(_, bank)| (Arc::clone(bank), bank.sample_rate));
        Compare::new(self.settings.selected.clone(), sound, bank)
    }

    /// The side in use stays.
    pub fn end_compare(&mut self, cx: &mut Context<Self>) {
        if self.compare.take().is_some() {
            self.save_soon(cx);
            cx.notify();
        }
    }

    pub fn switch_side(&mut self, side: Side, cx: &mut Context<Self>) {
        if let Some(compare) = &mut self.compare
            && compare.active() != side
            && compare.switch(side)
        {
            self.show_active_side(false, cx);
        }
    }

    pub fn set_alternate(&mut self, on: bool, cx: &mut Context<Self>) {
        if let Some(compare) = &mut self.compare {
            compare.alternate = on;
            cx.notify();
        }
    }

    /// Make the settings, the engine and the menu bar follow the side in use.
    pub(super) fn show_active_side(&mut self, preview: bool, cx: &mut Context<Self>) {
        let Some(compare) = &self.compare else {
            return;
        };
        let Some(slot) = compare.slot(compare.active()) else {
            return;
        };
        let bank = compare.bank(compare.active(), self.bank_rate);
        self.settings.selected = slot.selection.clone();
        self.settings.sound = slot.sound.clone();
        self.bank_error = None;
        if let Some(engine) = &self.engine {
            engine.set_mix(self.settings.sound.mix);
        }
        match bank {
            Some(bank) => {
                self.install(self.settings.sound.clone(), bank);
                if preview {
                    self.play_preview(cx);
                }
            }
            None => self.rebuild(preview, cx),
        }
        self.sync_tray_sounds();
        cx.notify();
    }

    fn phrase_ended(&mut self, cx: &mut Context<Self>) {
        let Some(compare) = &self.compare else {
            return;
        };
        if compare.alternate && compare.ready(self.bank_rate) {
            let other = compare.active().other();
            self.switch_side(other, cx);
        }
    }

    /// `--listening` and `--compare <id>|none`: the states, without sound.
    pub(super) fn demo_states(&mut self, args: &Args, cx: &mut Context<Self>) {
        if let Some(id) = &args.compare {
            self.compare = Some(self.new_compare());
            let selection = demo::selection(id);
            if let Some(sound) = catalog::base_sound(&self.settings, &selection)
                && let Some(compare) = &mut self.compare
            {
                compare.pick(selection, sound);
                self.show_active_side(false, cx);
            }
        }
        if args.listening || args.compare.is_some() {
            self.start_listening(cx);
        }
    }
}

/// Play the script until this run is over.
fn play(run: u64, cx: &mut Context<Model>) {
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64);
    cx.spawn(async move |this, cx| {
        let mut player = Player::new(seed);
        loop {
            let wait = this.update(cx, |m, cx| {
                if m.test_run != run {
                    return None;
                }
                let typed = m.shared.take_interrupt();
                Some(match player.next(Instant::now(), typed) {
                    Act::Sleep(d) => Some(d),
                    Act::GiveWay(d) => {
                        m.release_test_keys();
                        Some(d)
                    }
                    Act::Key(key, down) => {
                        m.test_key(key, down);
                        None
                    }
                    Act::PhraseEnd => {
                        m.phrase_ended(cx);
                        None
                    }
                })
            });
            match wait {
                Ok(Some(Some(d))) => cx.background_executor().timer(d).await,
                Ok(Some(None)) => {}
                _ => break,
            }
        }
    })
    .detach();
}
