use super::*;
use crate::params::{Sound, Source};
use crate::synth::Bank;

/// 16-bit mono WAV: 20 ms of silence, then a decaying tone, repeated every 200 ms.
fn wav(path: &Path, hits: usize) {
    let mut pcm = Vec::new();
    for _ in 0..hits {
        for i in 0..8820i32 {
            let t = (i - 882) as f32 / 44100.0;
            let v = if t < 0.0 {
                0.0
            } else {
                (t * 9000.0).cos() * (-t * 60.0).exp()
            };
            pcm.extend(((v * 20000.0) as i16).to_le_bytes());
        }
    }
    let mut out = Vec::new();
    out.extend(b"RIFF");
    out.extend((36 + pcm.len() as u32).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1, 0, 1, 0]);
    out.extend(44100u32.to_le_bytes());
    out.extend(88200u32.to_le_bytes());
    out.extend([2, 0, 16, 0]);
    out.extend(b"data");
    out.extend((pcm.len() as u32).to_le_bytes());
    out.extend(pcm);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, out).unwrap();
}

fn bank(dir: &Path) -> Bank {
    let sound = Sound {
        source: Source::Pack(dir.to_owned()),
        ..Sound::default()
    };
    Bank::build(&sound, 48000).unwrap()
}

fn onset_ms(x: &[f32]) -> f32 {
    let p = dsp::peak(x);
    x.iter().position(|v| v.abs() > p * 0.29).unwrap() as f32 / 48.0
}

#[test]
fn every_builtin_recording_covers_the_layout_and_attacks_at_once() {
    for r in crate::presets::RECORDED {
        let b = Bank::build(&crate::presets::by_id(r.id).unwrap(), 48000).unwrap();
        for s in crate::LAYOUT {
            for down in [true, false] {
                let c = b
                    .clip(s.key, down, 0)
                    .unwrap_or_else(|| panic!("{} {}", r.id, s.label));
                assert!(onset_ms(c) < 1.0, "{} {} {}", r.id, s.label, onset_ms(c));
                assert!(dsp::peak(c) <= 0.951);
            }
        }
        assert!(b.clip(Key(0xE8), true, 0).is_some(), "fn key falls back");
    }
}

#[test]
fn mechvibes_v1_single_and_multi() {
    let tmp = tempfile::tempdir().unwrap();
    let single = tmp.path().join("single");
    wav(&single.join("s.wav"), 3);
    std::fs::write(
        single.join("config.json"),
        r#"{"name":"One file","key_define_type":"single","sound":"s.wav","defines":{"30":[0,200],"57":[200,200],"1":null}}"#,
    )
    .unwrap();
    assert_eq!(inspect(&single).unwrap(), "One file");
    let b = bank(&single);
    assert!(onset_ms(b.clip(Key(0x04), true, 0).unwrap()) < 1.0);
    assert!(b.clip(Key(0x04), false, 0).is_none(), "no release recorded");

    let multi = tmp.path().join("multi");
    for n in ["a0.wav", "a1.wav", "up.wav", "space.wav"] {
        wav(&multi.join(n), 1);
    }
    std::fs::write(
        multi.join("config.json"),
        r#"{"name":"Many","key_define_type":"multi","sound":"a{0-1}.wav","soundup":"up.wav","defines":{"57":"space.wav","30":"../../etc/passwd"}}"#,
    )
    .unwrap();
    let b = bank(&multi);
    assert!(b.clip(Key(0x05), true, 1).is_some());
    assert!(b.clip(Key(0x2C), false, 0).is_some());
}

#[test]
fn press_release_folder_and_import() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("My Board!");
    for n in [
        "press/GENERIC_R0.wav",
        "press/SPACE.wav",
        "release/GENERIC.wav",
    ] {
        wav(&src.join(n), 1);
    }
    std::fs::write(src.join("press/notes.txt"), "x").unwrap();
    let lib = tmp.path().join("lib");
    let a = import(&src, &lib).unwrap();
    let b = import(&src, &lib).unwrap();
    assert_eq!(a, lib.join("my-board"));
    assert_eq!(b, lib.join("my-board-2"));
    assert!(!a.join("press/notes.txt").exists());
    assert!(bank(&a).clip(Key(0x2C), true, 0).is_some());
}

#[test]
fn broken_packs_are_refused_and_leave_nothing_behind() {
    let tmp = tempfile::tempdir().unwrap();
    let lib = tmp.path().join("lib");
    let bad = tmp.path().join("bad");
    std::fs::create_dir_all(&bad).unwrap();
    assert!(import(&bad, &lib).is_err());
    std::fs::write(bad.join("config.json"), "{").unwrap();
    assert!(import(&bad, &lib).is_err());
    std::fs::write(
        bad.join("config.json"),
        r#"{"name":"x","defines":{"30":[0,10]},"sound":"missing.ogg"}"#,
    )
    .unwrap();
    assert!(import(&bad, &lib).is_err());
    assert!(!lib.exists());
}
