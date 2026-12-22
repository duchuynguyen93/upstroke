//! Offline rendering of a [`Sound`] into ready-to-mix clips.

use std::sync::Arc;

use crate::keys::Key;
use crate::pack::PackError;
use crate::params::Sound;

/// Mono samples at the bank's rate, first sample is the attack (no leading silence).
pub type Clip = Arc<[f32]>;

/// All clips of one sound at one sample rate. Immutable once built.
pub struct Bank {
    pub sample_rate: u32,
}

impl Bank {
    /// Render off the audio thread (tens of milliseconds).
    pub fn build(_sound: &Sound, sample_rate: u32) -> Result<Self, PackError> {
        Ok(Self { sample_rate })
    }

    /// Clip for a hit; `take` picks between recordings/variations of the same key.
    pub fn clip(&self, _key: Key, _down: bool, _take: u32) -> Option<&Clip> {
        None
    }
}
