# Upstroke

Mechanical keyboard sounds for every key you press, with as little delay as the hardware allows.
macOS first; the core is portable Rust.

**Guide and FAQ:** [English](docs/guide.md) · [Tiếng Việt](docs/guide.vi.md)

> Chú thích: dự án này ra đời để phục vụ việc combat với 2 thằng đồng nghiệp là fan của Man Đần =))

![Upstroke, dark](docs/screenshots/dark.png)

![Upstroke, light, in Vietnamese](docs/screenshots/light.png)

## What it does

- Plays a key-down and a key-up sound for every key, in any app.
- 10 recordings of real keyboards and 12 synthesised switches.
- Synthesised switches are fully tunable: switch type, click, spring, scratch, plate and keycap
  material, foam, case, stabiliser rattle. Everything also has pitch, tail, tone, release,
  variation, typing dynamics, stereo width and room.
- Listen test that types for you, A/B compare, and a one-slider bass boost for laptop speakers.
- Imports Mechvibes packs, or any folder with `press/` and `release/` audio files.
- Lives in the menu bar; can go quiet while the microphone is in use.

## Latency

Measured on an M1 Pro with its built-in speakers, 32-frame buffer at 48 kHz, using synthetic key events
(`cargo run --release -p upstroke-probe`):

| Step | Median |
|---|---|
| Key event reaches the app | 0.15 ms |
| Waiting for the next audio callback | 0.32 ms |
| Buffer (32 frames) | 0.67 ms |
| Device latency, safety offset, speaker processing (834 frames, reported by macOS) | 17.4 ms |

The last row belongs to the speakers and no app can remove it. The time the keyboard itself needs to
report a key is not included. Bluetooth headphones add far more than everything above, so use
built-in speakers or a wire.

## Privacy

macOS asks for **Input Monitoring** because the app must know when a key goes down. It reads key codes
only to pick a sound and to light the key in its own window. Nothing is stored, logged or sent;
there is no network code. In password fields macOS hides keys from every app, so there is no sound there.

## Install (macOS 12 or later, Apple silicon and Intel)

Download the `.dmg` from [Releases](https://github.com/duchuynguyen93/upstroke/releases) and drag Upstroke into Applications.

The app is not notarised by Apple, so macOS blocks it the first time. Either:

- open it once, then go to System Settings > Privacy & Security, scroll down and press **Open Anyway**; or
- run `xattr -dr com.apple.quarantine /Applications/Upstroke.app`. This skips the macOS check, so do it only
  for a download you trust.

Then press **Allow** in the app and turn Upstroke on under Input Monitoring. After an update macOS may
ask for this permission again.

## Build

```sh
cargo test
scripts/package-macos.sh --native   # dist/Upstroke.app
```

Grant Input Monitoring in System Settings > Privacy & Security, then reopen the app.

## Licence

Code: MIT. Recorded sounds: from [Mechvibes](https://mechvibes.com) by Hai Nguyen, CC BY 4.0
(`crates/sound/packs`). See `THIRD-PARTY.md`.
