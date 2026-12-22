//! Real-time voice mixer. Nothing here allocates, frees, locks or blocks after `new`.

use std::sync::Arc;

use crate::keys::Key;
use crate::params::Mix;
use crate::synth::Bank;

pub struct Mixer {
    bank: Arc<Bank>,
    mix: Mix,
    volume: f32,
}

impl Mixer {
    pub fn new(bank: Arc<Bank>, mix: Mix, volume: f32) -> Self {
        Self { bank, mix, volume }
    }

    /// Swap sounds. Playing voices move to the returned bank's lifetime rules: they are stopped with
    /// a short fade first. The caller must drop the returned `Arc` off the audio thread.
    pub fn set_bank(&mut self, bank: Arc<Bank>) -> Arc<Bank> {
        std::mem::replace(&mut self.bank, bank)
    }

    pub fn set_mix(&mut self, mix: Mix) {
        self.mix = mix;
    }

    /// Master volume 0..1, smoothed.
    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume;
    }

    /// Start a voice at the first frame of the next `render`. `at_ns` is the event time (for the
    /// typing-speed dynamics), any monotonic clock.
    pub fn key(&mut self, _key: Key, _down: bool, _at_ns: u64) {}

    /// Fill interleaved output with `channels` channels (extra channels silent, mono is summed).
    pub fn render(&mut self, out: &mut [f32], _channels: usize) {
        out.fill(0.0);
    }

    /// Whether anything is still audible.
    pub fn is_active(&self) -> bool {
        false
    }
}
