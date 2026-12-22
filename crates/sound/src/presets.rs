//! Built-in sounds. Names are descriptive on purpose: no switch-maker trademarks.

use crate::params::{
    CapMaterial as C, Mix, PlateMaterial as P, Sound, Source, SwitchKind as K, Timbre,
};

pub struct Preset {
    /// Stable id, stored in settings and used as the key of the translated name.
    pub id: &'static str,
    pub sound: Sound,
}

pub const DEFAULT_ID: &str = "cherrymx-black-pbt";

fn preset(id: &'static str, timbre: Timbre, mix: Mix) -> Preset {
    Preset {
        id,
        sound: Sound {
            source: Source::Synth(timbre),
            mix,
        },
    }
}

/// Ids, in display order.
pub const IDS: [&str; 12] = [
    "deep_thock",
    "creamy",
    "raindrop",
    "crisp_clack",
    "vintage_linear",
    "soft_bump",
    "round_bump",
    "blue_click",
    "heavy_click",
    "buckling_spring",
    "rubber_dome",
    "quiet_office",
];

pub fn all() -> Vec<Preset> {
    let t = Timbre::default();
    let m = Mix::default();
    #[rustfmt::skip]
    let list = vec![
        preset("deep_thock", Timbre { plate: P::Polycarbonate, body: 0.9, hardness: 0.35, spring: 0.05, scratch: 0.05, hollow: 0.35, foam: 0.6, rattle: 0.05, ..t }, m),
        preset("creamy", Timbre { plate: P::Pom, body: 0.65, hardness: 0.45, spring: 0.03, scratch: 0.03, hollow: 0.15, foam: 0.75, rattle: 0.03, ..t }, m),
        preset("raindrop", Timbre { plate: P::Fr4, body: 0.45, hardness: 0.6, spring: 0.05, scratch: 0.03, hollow: 0.45, foam: 0.4, rattle: 0.05, ..t }, m),
        preset("crisp_clack", Timbre { plate: P::Aluminium, caps: C::Abs, body: 0.3, hardness: 0.8, spring: 0.12, scratch: 0.1, hollow: 0.3, foam: 0.35, rattle: 0.1, ..t }, m),
        preset("vintage_linear", Timbre { plate: P::Brass, caps: C::Abs, body: 0.5, hardness: 0.55, spring: 0.5, scratch: 0.5, hollow: 0.5, foam: 0.1, rattle: 0.4, ..t }, m),
        preset("soft_bump", Timbre { kind: K::Tactile, plate: P::Aluminium, body: 0.5, hardness: 0.45, click: 0.35, click_tone: 0.4, spring: 0.2, scratch: 0.25, foam: 0.45, ..t }, m),
        preset("round_bump", Timbre { kind: K::Tactile, plate: P::Polycarbonate, body: 0.8, hardness: 0.55, click: 0.6, click_tone: 0.25, spring: 0.05, scratch: 0.08, foam: 0.55, ..t }, m),
        preset("blue_click", Timbre { kind: K::Clicky, plate: P::Aluminium, caps: C::Abs, body: 0.35, hardness: 0.5, click: 0.65, click_tone: 0.65, spring: 0.25, scratch: 0.3, foam: 0.25, ..t }, m),
        preset("heavy_click", Timbre { kind: K::Clicky, plate: P::Brass, body: 0.6, hardness: 0.65, click: 0.9, click_tone: 0.35, spring: 0.15, scratch: 0.1, foam: 0.3, ..t }, m),
        preset("buckling_spring", Timbre { kind: K::Buckling, plate: P::Aluminium, body: 0.55, hardness: 0.7, click: 0.8, click_tone: 0.45, spring: 0.75, scratch: 0.15, hollow: 0.65, foam: 0.05, rattle: 0.35, ..t }, Mix { release: 0.7, ..m }),
        preset("rubber_dome", Timbre { kind: K::Dome, plate: P::Aluminium, body: 0.8, hardness: 0.3, click: 0.3, click_tone: 0.3, spring: 0.0, scratch: 0.1, hollow: 0.3, foam: 0.5, ..t }, Mix { release: 0.6, ..m }),
        preset("quiet_office", Timbre { plate: P::Polycarbonate, body: 0.55, hardness: 0.1, spring: 0.0, scratch: 0.05, hollow: 0.1, foam: 0.95, rattle: 0.0, ..t }, Mix { treble: -3.0, release: 0.25, room: 0.0, ..m }),
    ];
    list
}

/// A built-in recording of a real keyboard (Mechvibes, CC BY 4.0, see `packs/`).
pub struct Recorded {
    pub id: &'static str,
    pub name: &'static str,
}

const fn rec(id: &'static str, name: &'static str) -> Recorded {
    Recorded { id, name }
}

pub const RECORDED: &[Recorded] = &[
    rec("cherrymx-black-pbt", "CherryMX Black, PBT"),
    rec("cherrymx-black-abs", "CherryMX Black, ABS"),
    rec("cherrymx-red-abs", "CherryMX Red, ABS"),
    rec("cherrymx-brown-pbt", "CherryMX Brown, PBT"),
    rec("cherrymx-brown-abs", "CherryMX Brown, ABS"),
    rec("cherrymx-blue-pbt", "CherryMX Blue, PBT"),
    rec("cherrymx-blue-abs", "CherryMX Blue, ABS"),
    rec("topre-purple-hybrid-pbt", "Topre Purple Hybrid, PBT"),
    rec("eg-crystal-purple", "EG Crystal Purple"),
    rec("eg-oreo", "EG Oreo"),
];

/// Built-in sound by id, synthesised or recorded.
pub fn by_id(id: &str) -> Option<Sound> {
    if RECORDED.iter().any(|r| r.id == id) {
        return Some(Sound {
            source: Source::Recorded(id.to_owned()),
            mix: Mix::default(),
        });
    }
    all().into_iter().find(|p| p.id == id).map(|p| p.sound)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_match_and_values_are_in_range() {
        let ids: Vec<_> = all().iter().map(|p| p.id).collect();
        assert_eq!(ids, IDS);
        assert!(by_id(DEFAULT_ID).is_some());
        for p in all() {
            assert_eq!(p.sound.clone().sanitized(), p.sound, "{}", p.id);
        }
    }
}
