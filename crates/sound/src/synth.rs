//! Offline rendering of a [`Sound`] into ready-to-mix clips.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::dsp::{self, Resampler};
use crate::keys::{Key, KeyClass};
use crate::modal;
use crate::pack::{self, PackError, RawPack};
use crate::params::{Mix, Sound, Source, Timbre};

/// Mono samples at the bank's rate, first sample is the attack (no leading silence).
pub type Clip = Arc<[f32]>;

/// Loudness of an ordinary key press (RMS over 50 ms) that every sound is levelled to.
const TARGET_RMS: f32 = 0.06;
/// Nothing in a bank is louder than this.
const MAX_PEAK: f32 = 0.95;

#[derive(Default)]
struct Takes {
    press: Vec<Clip>,
    release: Vec<Clip>,
}

impl Takes {
    fn clips(&self, down: bool) -> &[Clip] {
        if down { &self.press } else { &self.release }
    }
}

/// All clips of one sound at one sample rate. Immutable once built.
pub struct Bank {
    pub sample_rate: u32,
    /// Sounds of single keys (recorded packs), by HID usage.
    keys: Vec<Option<Takes>>,
    /// Fallback per key family.
    classes: [Takes; 4],
}

impl Bank {
    /// Render off the audio thread (tens of milliseconds).
    pub fn build(sound: &Sound, sample_rate: u32) -> Result<Self, PackError> {
        let rate = sample_rate.clamp(8000, 384_000);
        let sound = sound.clone().sanitized();
        let mut bank = match &sound.source {
            Source::Synth(t) => Self::synth(t, rate),
            Source::Recorded(id) => Self::pack(pack::load_builtin(id)?.as_ref(), rate),
            Source::Pack(dir) => Self::pack(pack::load_dir(dir)?.as_ref(), rate),
        };
        // A soft-landing switch stays quieter than a hard one instead of being levelled up to it.
        let target = match &sound.source {
            Source::Synth(t) => TARGET_RMS * (0.6 + 0.8 * t.hardness),
            Source::Recorded(_) | Source::Pack(_) => TARGET_RMS,
        };
        bank.finish(&sound.mix, target);
        Ok(bank)
    }

    fn empty(sample_rate: u32) -> Self {
        Self {
            sample_rate,
            keys: Vec::new(),
            classes: Default::default(),
        }
    }

    fn synth(t: &Timbre, rate: u32) -> Self {
        let mut bank = Self::empty(rate);
        for class in KeyClass::ALL {
            let takes = if class == KeyClass::Small { 6 } else { 3 };
            let render = |down| {
                (0..takes)
                    .map(|n| modal::render(t, class, down, n, rate).into())
                    .collect()
            };
            if let Some(slot) = bank.classes.get_mut(class.index()) {
                *slot = Takes {
                    press: render(true),
                    release: render(false),
                };
            }
        }
        bank
    }

    fn pack(raw: &RawPack, rate: u32) -> Self {
        // One converter per source rate; packs almost always have a single one.
        let mut converters: BTreeMap<u32, Resampler> = BTreeMap::new();
        for c in raw.clips() {
            converters
                .entry(c.rate)
                .or_insert_with(|| Resampler::new(f64::from(c.rate) / f64::from(rate)));
        }
        let convert = |clips: &[pack::RawClip]| -> Vec<Clip> {
            clips
                .iter()
                .filter_map(|c| Some(converters.get(&c.rate)?.run(&c.samples).into()))
                .collect()
        };
        let takes = |t: &pack::RawTakes| Takes {
            press: convert(&t.press),
            release: convert(&t.release),
        };
        let mut bank = Self::empty(rate);
        bank.keys = (0..256).map(|_| None).collect();
        for (key, t) in &raw.keys {
            if let Some(slot) = bank.keys.get_mut(usize::from(key.0)) {
                *slot = Some(takes(t));
            }
        }
        for (slot, t) in bank.classes.iter_mut().zip(&raw.classes) {
            *slot = takes(t);
        }
        bank
    }

    fn all_mut(&mut self) -> impl Iterator<Item = &mut Clip> {
        self.keys
            .iter_mut()
            .flatten()
            .chain(self.classes.iter_mut())
            .flat_map(|t| t.press.iter_mut().chain(t.release.iter_mut()))
    }

    /// Median loudness of ordinary presses.
    fn level(&self) -> f32 {
        let small = |t: &Takes| -> Vec<f32> {
            t.press
                .iter()
                .map(|c| dsp::hit_rms(c, self.sample_rate))
                .collect()
        };
        let mut v: Vec<f32> = self
            .keys
            .iter()
            .enumerate()
            .filter(|(u, _)| Key(*u as u16).class() == KeyClass::Small)
            .filter_map(|(_, t)| t.as_ref())
            .flat_map(small)
            .collect();
        if v.is_empty() {
            v = self.classes.iter().take(1).flat_map(small).collect();
        }
        v.sort_by(f32::total_cmp);
        v.get(v.len() / 2).copied().unwrap_or(0.0)
    }

    /// Level the bank, then apply the offline part of the mix (pitch, tail, tone).
    fn finish(&mut self, mix: &Mix, target: f32) {
        let rate = self.sample_rate;
        let pitch = Resampler::new(2f64.powf(f64::from(mix.pitch) / 12.0));
        if mix.tight && !self.keys.is_empty() {
            for clip in self.all_mut() {
                *clip = dsp::skip_to_strike(clip, rate).into();
            }
        }
        let level = self.level();
        let gain = if level > 1e-5 { target / level } else { 1.0 };
        for clip in self.all_mut() {
            let mut x = pitch.run(clip);
            dsp::shape_tail(&mut x, rate, mix.decay);
            dsp::tone(&mut x, rate, mix.bass, mix.mid, mix.treble);
            let g = gain.min(MAX_PEAK / dsp::peak(&x).max(1e-6));
            for v in &mut x {
                *v *= g;
            }
            *clip = x.into();
        }
    }

    /// Clip for a hit; `take` picks between recordings/variations of the same key.
    pub fn clip(&self, key: Key, down: bool, take: u32) -> Option<&Clip> {
        let pick = |clips: &'_ [Clip]| -> Option<usize> {
            (!clips.is_empty()).then(|| take as usize % clips.len())
        };
        if let Some(Some(own)) = self.keys.get(usize::from(key.0)) {
            let clips = own.clips(down);
            // A key with its own press but no release is silent on the way up.
            return clips.get(pick(clips)?);
        }
        let clips = self.classes.get(key.class().index())?.clips(down);
        clips.get(pick(clips)?)
    }
}
