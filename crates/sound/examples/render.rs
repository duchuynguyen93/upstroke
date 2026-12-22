//! Writes every built-in sound as raw f32 mono 48 kHz files (A press, space press, A release) and
//! a short typed phrase, for listening and measuring: `cargo run --example render -- <dir>`.
use std::sync::Arc;
use std::time::Instant;
use upstroke_sound::{Bank, Key, Mixer, presets};

#[expect(clippy::print_stdout, clippy::unwrap_used, reason = "developer tool")]
fn main() {
    let dir = std::path::PathBuf::from(std::env::args().nth(1).unwrap());
    std::fs::create_dir_all(&dir).unwrap();
    let ids = presets::IDS
        .iter()
        .copied()
        .chain(presets::RECORDED.iter().map(|r| r.id));
    for id in ids {
        let sound = presets::by_id(id).unwrap();
        let t = Instant::now();
        let bank = Arc::new(Bank::build(&sound, 48000).unwrap());
        let first = t.elapsed();
        let t = Instant::now();
        let _again = Bank::build(&sound, 48000).unwrap();
        println!("{id}: {first:?}, again {:?}", t.elapsed());
        let save = |name: &str, x: &[f32]| {
            let bytes: Vec<u8> = x.iter().flat_map(|v| v.to_le_bytes()).collect();
            std::fs::write(dir.join(format!("{id}.{name}.f32")), bytes).unwrap();
        };
        for (name, key, down) in [
            ("a", 0x04, true),
            ("space", 0x2C, true),
            ("up", 0x04, false),
        ] {
            save(name, bank.clip(Key(key), down, 0).unwrap());
        }
        // "the quick fox " at about 75 words a minute, keys held 70 ms.
        let phrase = [
            0x17u16, 0x0B, 0x08, 0x2C, 0x14, 0x18, 0x0C, 0x06, 0x0E, 0x2C, 0x09, 0x12, 0x1B, 0x2C,
            0x28,
        ];
        let mut mixer = Mixer::new(bank, sound.mix, 0.6);
        let mut out = Vec::new();
        let block = 48; // 1 ms
        for ms in 0..2600usize {
            for (i, k) in phrase.iter().enumerate() {
                let at = 100 + i * 150 + (i * 37) % 40;
                if ms == at || ms == at + 70 {
                    mixer.key(Key(*k), ms == at, ms as u64 * 1_000_000);
                }
            }
            let mut buf = vec![0.0; block * 2];
            mixer.render(&mut buf, 2);
            out.extend(buf);
        }
        save("phrase", &out);
    }
}
