//! `--demo`: made-up settings and numbers for screenshots. Nothing is read from or written to the
//! user's files, no key is listened to and no sound is played.

use upstroke_engine::{OutputDevice, State, Status};
use upstroke_platform::{OutputFacts, Transport};
use upstroke_sound::{Key, Mix, Sound, presets};

use crate::args::Args;
use crate::catalog;
use crate::settings::{Custom, Pack, Selection, Settings};
use crate::texts;

/// Keys shown as pressed.
pub const LIT: [Key; 3] = [Key(0x09), Key(0x0D), Key(0x2C)];

pub fn settings() -> Settings {
    let mut s = Settings::default();
    let base = presets::by_id("creamy").unwrap_or_default();
    s.custom.push(Custom {
        id: 1,
        name: texts::DEMO_CUSTOM.to_owned(),
        stem: "creamy".to_owned(),
        sound: Sound {
            mix: Mix {
                pitch: -2.0,
                ..base.mix
            },
            ..base
        },
    });
    s.packs.push(Pack {
        name: "NK Cream".to_owned(),
        dir: "demo-pack".into(),
    });
    s
}

/// A `--sound` or `--compare` id.
pub fn selection(id: &str) -> Selection {
    match id {
        "custom" => Selection::Custom(1),
        "pack" => Selection::Pack("demo-pack".into()),
        _ => Selection::Builtin(id.to_owned()),
    }
}

/// `--sound <id>`.
pub fn apply_args(args: &Args, s: &mut Settings) {
    if let Some(t) = args.theme {
        s.theme = t;
    }
    if !args.demo {
        return;
    }
    if let Some(id) = &args.sound {
        let selection = selection(id);
        if let Some(sound) = catalog::base_sound(s, &selection) {
            s.selected = selection;
            s.sound = sound;
        }
    }
    if args.modified {
        s.sound.mix.pitch -= 3.0;
        s.sound.mix.room = 0.4;
    }
}

pub fn status() -> Status {
    Status {
        state: State::Running,
        device: Some(device()),
        sample_rate: 48_000,
        buffer_frames: 32,
        pickup_ms: Some(0.5),
        pickup_max_ms: Some(1.1),
        xruns: 0,
    }
}

pub fn device() -> OutputDevice {
    OutputDevice {
        id: "demo".to_owned(),
        name: if cfg!(target_os = "macos") {
            "MacBook Pro Speakers"
        } else {
            "Speakers"
        }
        .to_owned(),
    }
}

pub fn facts() -> OutputFacts {
    // Only the macOS code reads the output device, so a demo elsewhere must not show its numbers.
    if !cfg!(target_os = "macos") {
        return OutputFacts::default();
    }
    OutputFacts {
        transport: Transport::BuiltIn,
        hardware_ms: Some(17.4),
    }
}
