//! Everything the user can tune. All sliders are 0..1 unless a comment says otherwise.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SwitchKind {
    /// Smooth, only the bottom-out is heard.
    #[default]
    Linear,
    /// Soft bump before the bottom.
    Tactile,
    /// Sharp click on the way down.
    Clicky,
    /// Coil spring that snaps against the barrel, down and up.
    Buckling,
    /// Rubber dome under a slider: soft, round.
    Dome,
}

impl SwitchKind {
    pub const ALL: [Self; 5] = [
        Self::Linear,
        Self::Tactile,
        Self::Clicky,
        Self::Buckling,
        Self::Dome,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlateMaterial {
    Polycarbonate,
    Pom,
    Fr4,
    #[default]
    Aluminium,
    Brass,
}

impl PlateMaterial {
    pub const ALL: [Self; 5] = [
        Self::Polycarbonate,
        Self::Pom,
        Self::Fr4,
        Self::Aluminium,
        Self::Brass,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CapMaterial {
    /// Thin and bright.
    Abs,
    /// Thick and dry.
    #[default]
    Pbt,
    /// Heavy and glassy.
    Ceramic,
}

impl CapMaterial {
    pub const ALL: [Self; 3] = [Self::Abs, Self::Pbt, Self::Ceramic];
}

/// How the keyboard is built. Used by the synthesiser only, not by recorded packs.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Timbre {
    pub kind: SwitchKind,
    pub plate: PlateMaterial,
    pub caps: CapMaterial,
    /// Weight of the low "thock" body.
    pub body: f32,
    /// How hard the stem lands.
    pub hardness: f32,
    /// Loudness of the click or bump (kinds that have one).
    pub click: f32,
    /// Click pitch, 0.5 = neutral.
    pub click_tone: f32,
    /// Ringing spring.
    pub spring: f32,
    /// Stem scratch; lubed switches are near 0.
    pub scratch: f32,
    /// Hollow case resonance.
    pub hollow: f32,
    /// Foam under the plate: shortens every tail.
    pub foam: f32,
    /// Stabiliser rattle on wide keys.
    pub rattle: f32,
}

impl Default for Timbre {
    fn default() -> Self {
        Self {
            kind: SwitchKind::Linear,
            plate: PlateMaterial::Aluminium,
            caps: CapMaterial::Pbt,
            body: 0.6,
            hardness: 0.5,
            click: 0.5,
            click_tone: 0.5,
            spring: 0.15,
            scratch: 0.15,
            hollow: 0.3,
            foam: 0.5,
            rattle: 0.15,
        }
    }
}

/// Applied to synthesised and recorded sounds alike.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mix {
    /// Semitones, -12..12.
    pub pitch: f32,
    /// Tail length, 0.5 = as designed.
    pub decay: f32,
    /// Decibels, -12..12.
    pub bass: f32,
    /// Decibels, -12..12.
    pub mid: f32,
    /// Decibels, -12..12.
    pub treble: f32,
    /// Loudness of the key coming back up.
    pub release: f32,
    /// Random pitch and loudness differences between hits.
    pub variation: f32,
    /// Fast typing plays softer, slow single hits land harder.
    pub dynamics: f32,
    /// Stereo spread following the key position.
    pub width: f32,
    /// Room reflections.
    pub room: f32,
    /// Extra weight for laptop speakers; 0 = off.
    pub thump: f32,
    /// Recorded sounds start at the loud contact instead of the light touch 10-35 ms before it.
    pub tight: bool,
}

impl Default for Mix {
    fn default() -> Self {
        Self {
            pitch: 0.0,
            decay: 0.5,
            bass: 0.0,
            mid: 0.0,
            treble: 0.0,
            release: 0.5,
            variation: 0.4,
            dynamics: 0.4,
            width: 0.5,
            room: 0.12,
            thump: 0.0,
            tight: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Synth(Timbre),
    /// Built-in recording, an id from [`crate::presets::RECORDED`].
    Recorded(String),
    /// Folder of an imported pack.
    Pack(PathBuf),
}

/// One complete sound: source plus mix.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sound {
    pub source: Source,
    #[serde(default)]
    pub mix: Mix,
}

impl Default for Sound {
    fn default() -> Self {
        Self {
            source: Source::Synth(Timbre::default()),
            mix: Mix::default(),
        }
    }
}

fn unit(v: &mut f32) {
    *v = if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.5
    };
}

fn within(v: &mut f32, limit: f32) {
    *v = if v.is_finite() {
        v.clamp(-limit, limit)
    } else {
        0.0
    };
}

impl Sound {
    /// Bring every value into range (settings files can be edited by hand).
    pub fn sanitized(mut self) -> Self {
        if let Source::Synth(t) = &mut self.source {
            for v in [
                &mut t.body,
                &mut t.hardness,
                &mut t.click,
                &mut t.click_tone,
                &mut t.spring,
                &mut t.scratch,
                &mut t.hollow,
                &mut t.foam,
                &mut t.rattle,
            ] {
                unit(v);
            }
        }
        let m = &mut self.mix;
        for v in [
            &mut m.decay,
            &mut m.release,
            &mut m.variation,
            &mut m.dynamics,
            &mut m.width,
            &mut m.room,
        ] {
            unit(v);
        }
        // Off, not half way, when the value is nonsense.
        m.thump = if m.thump.is_finite() {
            m.thump.clamp(0.0, 1.0)
        } else {
            0.0
        };
        for v in [&mut m.pitch, &mut m.bass, &mut m.mid, &mut m.treble] {
            within(v, 12.0);
        }
        self
    }
}
