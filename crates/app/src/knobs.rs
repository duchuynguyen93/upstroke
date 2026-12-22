//! The sliders: which field of a [`Sound`] each one moves, its range and how it reads.

use upstroke_sound::{Sound, Source, Timbre};

use crate::texts;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Knob {
    Click,
    ClickTone,
    Hardness,
    Spring,
    Scratch,
    Body,
    Hollow,
    Foam,
    Rattle,
    Thump,
    Pitch,
    Decay,
    Bass,
    Mid,
    Treble,
    Release,
    Variation,
    Dynamics,
    Width,
    Room,
    Volume,
}

pub const SWITCH: [Knob; 5] = [
    Knob::Click,
    Knob::ClickTone,
    Knob::Hardness,
    Knob::Spring,
    Knob::Scratch,
];
pub const BOARD: [Knob; 4] = [Knob::Body, Knob::Hollow, Knob::Foam, Knob::Rattle];
pub const MIX: [Knob; 11] = [
    Knob::Thump,
    Knob::Pitch,
    Knob::Decay,
    Knob::Bass,
    Knob::Mid,
    Knob::Treble,
    Knob::Release,
    Knob::Variation,
    Knob::Dynamics,
    Knob::Width,
    Knob::Room,
];

/// Every knob, for building the slider states.
pub fn all() -> impl Iterator<Item = Knob> {
    SWITCH
        .into_iter()
        .chain(BOARD)
        .chain(MIX)
        .chain([Knob::Volume])
}

impl Knob {
    pub fn range(self) -> (f32, f32, f32) {
        match self {
            Self::Pitch | Self::Bass | Self::Mid | Self::Treble => (-12.0, 12.0, 0.5),
            _ => (0.0, 1.0, 0.01),
        }
    }

    fn timbre(self, t: &Timbre) -> Option<f32> {
        Some(match self {
            Self::Click => t.click,
            Self::ClickTone => t.click_tone,
            Self::Hardness => t.hardness,
            Self::Spring => t.spring,
            Self::Scratch => t.scratch,
            Self::Body => t.body,
            Self::Hollow => t.hollow,
            Self::Foam => t.foam,
            Self::Rattle => t.rattle,
            _ => return None,
        })
    }

    /// `None` when the sound has no such value (a recording has no switch or board).
    pub fn get(self, sound: &Sound, volume: f32) -> Option<f32> {
        let m = &sound.mix;
        Some(match self {
            Self::Thump => m.thump,
            Self::Pitch => m.pitch,
            Self::Decay => m.decay,
            Self::Bass => m.bass,
            Self::Mid => m.mid,
            Self::Treble => m.treble,
            Self::Release => m.release,
            Self::Variation => m.variation,
            Self::Dynamics => m.dynamics,
            Self::Width => m.width,
            Self::Room => m.room,
            Self::Volume => volume,
            _ => match &sound.source {
                Source::Synth(t) => return self.timbre(t),
                _ => return None,
            },
        })
    }

    /// Volume is not part of a sound and is set by the caller.
    pub fn set(self, sound: &mut Sound, v: f32) {
        let m = &mut sound.mix;
        match self {
            Self::Thump => m.thump = v,
            Self::Pitch => m.pitch = v,
            Self::Decay => m.decay = v,
            Self::Bass => m.bass = v,
            Self::Mid => m.mid = v,
            Self::Treble => m.treble = v,
            Self::Release => m.release = v,
            Self::Variation => m.variation = v,
            Self::Dynamics => m.dynamics = v,
            Self::Width => m.width = v,
            Self::Room => m.room = v,
            Self::Volume => {}
            _ => {
                if let Source::Synth(t) = &mut sound.source {
                    let field = match self {
                        Self::Click => &mut t.click,
                        Self::ClickTone => &mut t.click_tone,
                        Self::Hardness => &mut t.hardness,
                        Self::Spring => &mut t.spring,
                        Self::Scratch => &mut t.scratch,
                        Self::Body => &mut t.body,
                        Self::Hollow => &mut t.hollow,
                        Self::Foam => &mut t.foam,
                        _ => &mut t.rattle,
                    };
                    *field = v;
                }
            }
        }
    }

    pub fn format(self, v: f32) -> String {
        match self {
            Self::Pitch => format!("{v:+.1} st"),
            Self::Bass | Self::Mid | Self::Treble => format!("{v:+.1} dB"),
            _ => format!("{}%", (v * 100.0).round()),
        }
    }

    pub fn label(self) -> &'static str {
        let t = texts::t();
        match self {
            Self::Click => t.k_click,
            Self::ClickTone => t.k_click_tone,
            Self::Hardness => t.k_hardness,
            Self::Spring => t.k_spring,
            Self::Scratch => t.k_scratch,
            Self::Body => t.k_body,
            Self::Hollow => t.k_hollow,
            Self::Foam => t.k_foam,
            Self::Rattle => t.k_rattle,
            Self::Thump => t.k_thump,
            Self::Pitch => t.k_pitch,
            Self::Decay => t.k_decay,
            Self::Bass => t.k_bass,
            Self::Mid => t.k_mid,
            Self::Treble => t.k_treble,
            Self::Release => t.k_release,
            Self::Variation => t.k_variation,
            Self::Dynamics => t.k_dynamics,
            Self::Width => t.k_width,
            Self::Room => t.k_room,
            Self::Volume => t.k_volume,
        }
    }
}

const TOLERANCE: f32 = 1e-4;

/// Whether one knob differs (beyond slider rounding).
pub fn knob_differs(k: Knob, a: &Sound, b: &Sound) -> bool {
    match (k.get(a, 0.0), k.get(b, 0.0)) {
        (Some(x), Some(y)) => (x - y).abs() > TOLERANCE,
        _ => false,
    }
}

/// Whether `a` sounds different from `b`.
pub fn differs(a: &Sound, b: &Sound) -> bool {
    let selectors = match (&a.source, &b.source) {
        (Source::Synth(x), Source::Synth(y)) => {
            x.kind != y.kind || x.plate != y.plate || x.caps != y.caps
        }
        (x, y) => x != y,
    };
    selectors
        || a.mix.tight != b.mix.tight
        || all()
            .filter(|k| *k != Knob::Volume)
            .any(|k| knob_differs(k, a, b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use upstroke_sound::SwitchKind;

    #[test]
    fn set_then_get_every_knob() {
        for k in all().filter(|k| *k != Knob::Volume) {
            let mut s = Sound::default();
            let (_, max, _) = k.range();
            k.set(&mut s, max);
            assert_eq!(k.get(&s, 0.0), Some(max), "{k:?}");
            assert!(differs(&s, &Sound::default()), "{k:?}");
        }
    }

    #[test]
    fn rounding_is_not_a_change() {
        let mut s = Sound::default();
        Knob::Foam.set(&mut s, 0.500_000_05);
        assert!(!differs(&s, &Sound::default()));
        if let Source::Synth(t) = &mut s.source {
            t.kind = SwitchKind::Clicky;
        }
        assert!(differs(&s, &Sound::default()));
    }

    #[test]
    fn a_recording_has_no_switch_values() {
        let s = Sound {
            source: Source::Recorded("x".into()),
            mix: Default::default(),
        };
        assert_eq!(Knob::Click.get(&s, 0.0), None);
        assert_eq!(Knob::Pitch.get(&s, 0.0), Some(0.0));
    }
}
