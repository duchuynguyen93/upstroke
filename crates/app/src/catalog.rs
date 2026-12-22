//! What the sound list shows: built-in recordings and presets, saved sounds, imported packs.

use upstroke_sound::{Sound, Source, presets};

use crate::settings::{Selection, Settings};
use crate::texts;

/// Stem of an imported pack (no family: neutral).
const PACK_STEM: &str = "pack";

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub selection: Selection,
    pub name: String,
    pub desc: Option<&'static str>,
    /// Id that picks the stem colour.
    pub stem: String,
}

pub fn recorded() -> Vec<Entry> {
    presets::RECORDED
        .iter()
        .map(|r| Entry {
            selection: Selection::Builtin(r.id.to_owned()),
            name: r.name.to_owned(),
            desc: None,
            stem: r.id.to_owned(),
        })
        .collect()
}

pub fn synthesised() -> Vec<Entry> {
    presets::IDS
        .iter()
        .map(|id| {
            let (name, desc) = texts::preset(id);
            Entry {
                selection: Selection::Builtin((*id).to_owned()),
                name: name.to_owned(),
                desc: Some(desc),
                stem: (*id).to_owned(),
            }
        })
        .collect()
}

pub fn custom(s: &Settings) -> Vec<Entry> {
    s.custom
        .iter()
        .map(|c| Entry {
            selection: Selection::Custom(c.id),
            name: c.name.clone(),
            desc: None,
            stem: c.stem.clone(),
        })
        .collect()
}

pub fn packs(s: &Settings) -> Vec<Entry> {
    s.packs
        .iter()
        .map(|p| Entry {
            selection: Selection::Pack(p.dir.clone()),
            name: p.name.clone(),
            desc: None,
            stem: PACK_STEM.to_owned(),
        })
        .collect()
}

pub fn all(s: &Settings) -> Vec<Entry> {
    let mut v = recorded();
    v.extend(synthesised());
    v.extend(custom(s));
    v.extend(packs(s));
    v
}

pub fn find(s: &Settings, sel: &Selection) -> Option<Entry> {
    all(s).into_iter().find(|e| e.selection == *sel)
}

/// The unchanged sound of a selection; `None` when it no longer exists.
pub fn base_sound(s: &Settings, sel: &Selection) -> Option<Sound> {
    match sel {
        Selection::Builtin(id) => presets::by_id(id),
        Selection::Custom(id) => s
            .custom
            .iter()
            .find(|c| c.id == *id)
            .map(|c| c.sound.clone()),
        Selection::Pack(dir) => s.packs.iter().any(|p| p.dir == *dir).then(|| Sound {
            source: Source::Pack(dir.clone()),
            mix: Default::default(),
        }),
    }
}

/// Stable text form, used as the menu bar's item id.
pub fn key_of(sel: &Selection) -> String {
    match sel {
        Selection::Builtin(id) => format!("b:{id}"),
        Selection::Custom(id) => format!("c:{id}"),
        Selection::Pack(dir) => format!("p:{}", dir.display()),
    }
}

pub fn from_key(key: &str) -> Option<Selection> {
    let (kind, rest) = key.split_once(':')?;
    match kind {
        "b" => Some(Selection::Builtin(rest.to_owned())),
        "c" => rest.parse().ok().map(Selection::Custom),
        "p" => Some(Selection::Pack(rest.into())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use upstroke_ui::theme;

    #[test]
    fn every_builtin_sound_has_a_stem_of_its_own_family() {
        for id in presets::IDS {
            assert_eq!(theme::stem_token(id), format!("stem_{id}"));
        }
        for r in presets::RECORDED {
            let token = theme::stem_token(r.id);
            // Only the Oreo has no colour in its name.
            assert_eq!(token == "stem_grey", r.id == "eg-oreo", "{} {token}", r.id);
        }
        assert_eq!(theme::stem_token(PACK_STEM), "stem_grey");
    }

    #[test]
    fn keys_round_trip() {
        for sel in [
            Selection::Builtin("creamy".into()),
            Selection::Custom(7),
            Selection::Pack("/a: b/c".into()),
        ] {
            assert_eq!(from_key(&key_of(&sel)), Some(sel));
        }
        assert_eq!(from_key("nope"), None);
    }

    #[test]
    fn every_entry_has_a_base_sound() {
        let s = Settings::default();
        for e in all(&s) {
            assert!(base_sound(&s, &e.selection).is_some(), "{}", e.name);
        }
        assert_eq!(base_sound(&s, &Selection::Custom(1)), None);
    }
}
