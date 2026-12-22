# Upstroke guide

[Tiếng Việt](guide.vi.md)

- [Install](#install)
- [Choose and shape a sound](#choose-and-shape-a-sound)
- [Import a sound pack](#import-a-sound-pack)
- [Make your own pack](#make-your-own-pack)
- [Questions and answers](#questions-and-answers)

## Install

You need macOS 12 or later, on Apple silicon or Intel.

1. Download the `.dmg` from [Releases](https://github.com/duchuynguyen93/upstroke/releases), open it and drag Upstroke into Applications.
2. Open Upstroke. macOS blocks it because Apple has not notarised it. Go to **System Settings > Privacy & Security**, scroll down and press **Open Anyway**.
3. In Upstroke press **Allow…**, then turn Upstroke on in the **Input Monitoring** list.
4. Type something. If you hear nothing, quit Upstroke completely and open it again.

Closing the window leaves the app running in the menu bar. Use its icon there to turn sounds on or off, change the sound, reopen the window or quit.

## Choose and shape a sound

Click a sound on the left to hear it and use it.

| Group | What it is | What you can change |
|---|---|---|
| Recorded | Recorded from real keyboards | Mix tab |
| Synthesised | Made by the app | Switch, Board and Mix tabs |
| Imported packs | Packs you added | Mix tab |
| My sounds | Versions you changed and saved | Same as the original sound |

Double-click a slider to put it back. **Reset** restores the whole sound. **Save as…** keeps your version under My sounds.

### Listen and compare

- **Listen:** the app types sample sentences over and over. Change the sound or move sliders meanwhile to hear the difference. It pauses when you type and goes on 2 seconds later.
- **Compare:** the current sound becomes A; pick B on the left. The app takes turns, one sentence each; turn **Alternate** off to switch between A and B yourself. Press × to finish and keep the sound you are hearing.

### Not enough bass from laptop speakers?

Raise **Laptop thump** in the Mix tab. Try 50% first. If it distorts, lower Bass or the volume.

### Some recipes

| You want | Do this |
|---|---|
| Deep and heavy | Pick *Deep thock*. Pitch −3, Bass +9, Mid −2, Treble −8 |
| As deep as it goes | The same, with Pitch −6, Bass +12, Mid −4, Treble −10, Decay 60% |
| Quick weight, one slider | Laptop thump 60–100% |
| Less harsh | Lower Treble |
| Short and dry | Lower Decay and Room |
| Sound on press only | Set Key release to 0 |

## Import a sound pack

Upstroke reads packs made for [Mechvibes](https://mechvibes.com), an open-source keyboard sound app with many community packs.

1. Download a pack from the [Mechvibes library](https://mechvibes.com/sound-packs).
2. If it is a ZIP file, **unzip it** first.
3. In Upstroke press **Import a pack…** at the bottom left.
4. Choose the **folder** that contains `config.json`.

Upstroke keeps its own copy, so you can delete the downloaded folder afterwards. Keys the pack has no sound for borrow one from another key.

## Make your own pack

### The easy way: just arrange files

```
My keyboard/
  press/        key-down sounds (required)
    1.wav
    2.wav
    3.wav
    SPACE.wav
    ENTER.wav
  release/      key-up sounds (optional)
    1.wav
    SPACE.wav
```

- WAV, MP3, OGG and FLAC work. One sound per file, 2 seconds at most.
- Special names: `SPACE`, `ENTER`, `BACKSPACE`, `TAB`, `SHIFT`, `CAPS`. Files with any other name take turns on all the other keys, so three or more sound more natural.
- `press/` needs at least one file without a special name.
- Do not put a `config.json` in this folder.
- The folder name becomes the pack name.

### The detailed way: a sound for each key

Use the [Mechvibes pack editor](https://editor.mechvibes.com), or write `config.json` yourself:

```json
{
  "name": "My keyboard",
  "audio_file": "sound.ogg",
  "definitions": {
    "KeyA":  { "timing": [[1200, 1310], [1310, 1400]] },
    "Space": { "timing": [[5000, 5180], [5180, 5300]] }
  }
}
```

In `timing`, the first pair is the start and end of the key-down sound and the second pair is the key-up sound, in milliseconds within the audio file. Older Mechvibes packs work too.

If you share a pack, use sounds you recorded yourself or have permission to use.

## Questions and answers

### Does the app record what I type?

No. It needs the key code only to pick a sound and light the key on screen. It stores, logs and sends nothing, and has no network code. The source is public, so you can check.

### Why does macOS refuse to open the app, or mention malware?

Because Apple has not notarised it, which needs a paid developer account. Open it only if you downloaded it from the Releases page above and trust this source. Follow step 2 of [Install](#install).

### I gave permission but hear nothing

Try these in order:

1. The switch at the top right says **On**.
2. Quit Upstroke from the menu bar and open it again.
3. In Input Monitoring, remove Upstroke from the list and add it again. This is common after an update, because macOS sees the new version as a different app.
4. In the **Output** tab, check the output device and that Volume is not 0. Check the Mac's own volume too.
5. With **Quiet while the mic is in use** on, the app goes silent while another app uses the microphone.

### Why is there no sound when I type a password?

macOS hides keys from every app while you are in a password field. That is a good thing, and the app cannot get around it.

### The sound comes late

- Bluetooth headphones and AirPlay typically add 100–250 ms. Use the built-in speakers or wired headphones.
- In the **Output** tab choose **Realtime · 32**.
- For recorded sounds, turn on **Instant attack** in the Mix tab.
- The first key after a long pause can be slightly later. To avoid that set **Sleep when idle** to **Never**; the Mac will then not go to sleep by itself while the app runs.

### The sound crackles or breaks up

Choose **Balanced · 128** in the Output tab. If you raised Bass or Laptop thump a lot, lower it a little.

### Can people in a call hear it?

The microphone can pick up your speakers. Turn on **Quiet while the mic is in use**, or wear headphones.

### Why can I not change Switch and Board?

You are using a recording, so its switch is fixed. Pick a sound from the Synthesised group to use those tabs.

### Importing a pack fails

- Choose the folder that contains `config.json`. Many packs have an extra outer folder after unzipping.
- Unzip it first: the app cannot read ZIP files yet.
- If you made the pack, check [Make your own pack](#make-your-own-pack).

### How do I delete an imported pack?

This version has no button for that yet. Sounds under My sounds can be renamed and deleted.

### Is there a Windows or Linux version?

Not yet. The core is written to be portable, but only macOS is available today.

### How do I uninstall it?

1. Turn off **Start at login** if it is on, then quit the app.
2. Delete Upstroke from Applications.
3. To remove settings and imported packs as well, delete `~/Library/Application Support/Upstroke`.
4. Remove Upstroke from the Input Monitoring list.

Still stuck? [Open an issue](https://github.com/duchuynguyen93/upstroke/issues) with your macOS version, Mac model and output device.
