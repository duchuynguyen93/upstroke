//! Real-time voice mixer. Nothing here allocates, frees, locks or blocks after `new`.

use std::sync::Arc;

use crate::dsp::{Rng, db};
use crate::keys::Key;
use crate::params::Mix;
use crate::synth::Bank;

const VOICES: usize = 48;
/// Longest possible reflection line, for 192 kHz.
const ROOM_LEN: usize = 16384;
/// Frames used to fade out voices of a replaced bank.
const TAIL: usize = 512;
const SILENCE: f32 = 1e-5;

#[derive(Clone, Copy, Default)]
struct Voice {
    active: bool,
    key: u16,
    down: bool,
    take: u32,
    pos: f64,
    step: f64,
    left: f32,
    right: f32,
}

/// Four short feedback delays mixed through a Householder matrix: the desk and walls near a keyboard.
struct Room {
    lines: Vec<[f32; 4]>,
    at: usize,
    delays: [usize; 4],
    damp: [f32; 4],
    level: f32,
}

impl Room {
    fn new() -> Self {
        Self {
            lines: vec![[0.0; 4]; ROOM_LEN],
            at: 0,
            delays: [1; 4],
            damp: [0.0; 4],
            level: 0.0,
        }
    }

    fn tune(&mut self, rate: u32) {
        for (d, ms) in self.delays.iter_mut().zip([7.1f32, 11.3, 17.9, 23.7]) {
            *d = ((ms * rate as f32 / 1000.0) as usize).clamp(1, ROOM_LEN - 1);
        }
    }

    fn tick(&mut self, input: f32) -> (f32, f32) {
        let mask = ROOM_LEN - 1;
        let mut v = [0.0f32; 4];
        for (i, x) in v.iter_mut().enumerate() {
            let d = self.lines[(self.at + ROOM_LEN - self.delays[i]) & mask][i];
            self.damp[i] += 0.45 * (d - self.damp[i]);
            *x = self.damp[i];
        }
        let half = v.iter().sum::<f32>() * 0.5;
        let slot = &mut self.lines[self.at & mask];
        for (s, x) in slot.iter_mut().zip(v) {
            let y = input + (x - half) * 0.68;
            // Flush tiny values: denormals are slow on some CPUs.
            *s = if y.abs() < 1e-9 { 0.0 } else { y };
        }
        self.at = (self.at + 1) & mask;
        self.level = (self.level * 0.9995).max(v[0].abs() + v[2].abs());
        (v[0] - v[2], v[1] - v[3])
    }
}

pub struct Mixer {
    bank: Arc<Bank>,
    mix: Mix,
    volume: f32,
    gain: f32,
    voices: [Voice; VOICES],
    next: usize,
    rng: Rng,
    last_press: Option<u64>,
    room: Room,
    tail: [[f32; 2]; TAIL],
    tail_at: usize,
}

impl Mixer {
    pub fn new(bank: Arc<Bank>, mix: Mix, volume: f32) -> Self {
        let mut room = Room::new();
        room.tune(bank.sample_rate);
        let gain = volume_gain(volume);
        Self {
            bank,
            mix,
            volume: gain,
            gain,
            voices: [Voice::default(); VOICES],
            next: 0,
            rng: Rng::new(7),
            last_press: None,
            room,
            tail: [[0.0; 2]; TAIL],
            tail_at: TAIL,
        }
    }

    /// Swap sounds. Playing voices are faded out over a few ms so a change never clicks. The
    /// caller must drop the returned `Arc` off the audio thread.
    pub fn set_bank(&mut self, bank: Arc<Bank>) -> Arc<Bank> {
        // What is left of an earlier fade, then the voices of the outgoing bank, both ramped down.
        let mut tail = [[0.0f32; 2]; TAIL];
        for (i, frame) in tail.iter_mut().enumerate() {
            let old = self.tail.get(self.tail_at + i).copied().unwrap_or_default();
            let ramp = 1.0 - i as f32 / TAIL as f32;
            let (l, r) = self.voices_frame();
            *frame = [old[0] + l * ramp, old[1] + r * ramp];
        }
        self.tail = tail;
        self.tail_at = 0;
        for v in &mut self.voices {
            v.active = false;
        }
        if bank.sample_rate != self.bank.sample_rate {
            self.room.tune(bank.sample_rate);
        }
        std::mem::replace(&mut self.bank, bank)
    }

    pub fn set_mix(&mut self, mix: Mix) {
        self.mix = mix;
    }

    /// Master volume 0..1, smoothed.
    pub fn set_volume(&mut self, volume: f32) {
        self.volume = volume_gain(volume);
    }

    /// Start a voice at the first frame of the next `render`. `at_ns` is the event time (for the
    /// typing-speed dynamics), any monotonic clock.
    pub fn key(&mut self, key: Key, down: bool, at_ns: u64) {
        let m = self.mix;
        let wobble = m.variation;
        // Each key keeps its own character; variation also alternates between two takes.
        let own = u32::from(key.0).wrapping_mul(7);
        let take = own
            + if wobble > 0.05 {
                self.rng.next() & 1
            } else {
                0
            };
        if self.bank.clip(key, down, take).is_none() {
            return;
        }
        let mut level = 1.0 + 0.22 * wobble * self.rng.signed();
        if down {
            let gap_ms = self
                .last_press
                .map_or(1000.0, |t| at_ns.saturating_sub(t) as f32 / 1e6);
            self.last_press = Some(at_ns);
            // 60 ms between keys (a fast roll) .. 400 ms (deliberate).
            let slow = ((gap_ms - 60.0) / 340.0).clamp(0.0, 1.0);
            level *= db(m.dynamics * (-6.0 + 8.0 * slow));
        } else {
            level *= m.release * 2.0;
        }
        if level < 1e-3 {
            return;
        }
        let character = (Rng::new(own + 11).signed()) * 0.022;
        let step = f64::from(1.0 + wobble * (character + 0.02 * self.rng.signed()));
        let pan = (key.pan() * m.width * 0.8).clamp(-1.0, 1.0);
        let angle = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
        let slot = self.free_slot();
        self.voices[slot] = Voice {
            active: true,
            key: key.0,
            down,
            take,
            pos: 0.0,
            step,
            left: level * angle.cos() * std::f32::consts::SQRT_2,
            right: level * angle.sin() * std::f32::consts::SQRT_2,
        };
    }

    /// A silent slot, else the one that has played longest.
    fn free_slot(&mut self) -> usize {
        for i in 0..VOICES {
            let at = (self.next + i) % VOICES;
            if !self.voices[at].active {
                self.next = (at + 1) % VOICES;
                return at;
            }
        }
        (0..VOICES)
            .max_by(|a, b| self.voices[*a].pos.total_cmp(&self.voices[*b].pos))
            .unwrap_or(0)
    }

    fn voices_frame(&mut self) -> (f32, f32) {
        let (mut l, mut r) = (0.0, 0.0);
        for v in self.voices.iter_mut().filter(|v| v.active) {
            let Some(clip) = self.bank.clip(Key(v.key), v.down, v.take) else {
                v.active = false;
                continue;
            };
            let i = v.pos as usize;
            let Some(&a) = clip.get(i) else {
                v.active = false;
                continue;
            };
            let b = clip.get(i + 1).copied().unwrap_or(0.0);
            let s = a + (b - a) * (v.pos - i as f64) as f32;
            l += s * v.left;
            r += s * v.right;
            v.pos += v.step;
        }
        (l, r)
    }

    /// Fill interleaved output with `channels` channels (extra channels silent, mono is summed).
    pub fn render(&mut self, out: &mut [f32], channels: usize) {
        out.fill(0.0);
        if channels == 0 || !self.is_active() {
            self.gain = self.volume;
            return;
        }
        let wet = self.mix.room * self.mix.room * 0.9;
        for frame in out.chunks_exact_mut(channels) {
            let (mut l, mut r) = self.voices_frame();
            if let Some(t) = self.tail.get(self.tail_at) {
                l += t[0];
                r += t[1];
                self.tail_at += 1;
            }
            let (rl, rr) = self.room.tick((l + r) * 0.5 * wet.min(1.0).sqrt());
            l += rl * wet.sqrt();
            r += rr * wet.sqrt();
            self.gain += 0.002 * (self.volume - self.gain);
            let (l, r) = (limit(l * self.gain), limit(r * self.gain));
            match frame {
                [m] => *m = (l + r) * 0.5,
                [a, b, ..] => (*a, *b) = (l, r),
                [] => {}
            }
        }
    }

    /// Whether anything is still audible.
    pub fn is_active(&self) -> bool {
        self.tail_at < TAIL || self.room.level > SILENCE || self.voices.iter().any(|v| v.active)
    }
}

/// Slider position to gain: squared, so the lower half is useful; full scale allows +6 dB.
fn volume_gain(v: f32) -> f32 {
    let v = if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    };
    v * v * 2.0
}

/// Transparent below 0.7, then bends smoothly towards 1.
fn limit(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.7 {
        return x;
    }
    let over = (a - 0.7) / 0.3;
    x.signum() * (0.7 + 0.3 * over / (1.0 + over))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::Sound;

    fn mixer(mix: Mix) -> Mixer {
        let bank = Bank::build(&Sound::default(), 48000).expect("bank");
        Mixer::new(Arc::new(bank), mix, 0.6)
    }

    #[test]
    fn a_key_sounds_in_the_very_next_buffer_and_then_dies_out() {
        let mut m = mixer(Mix::default());
        let mut out = [0.0; 64];
        m.render(&mut out, 2);
        assert!(out.iter().all(|v| *v == 0.0) && !m.is_active());
        m.key(Key(0x04), true, 1);
        m.render(&mut out, 2);
        assert!(out.iter().any(|v| v.abs() > 0.02));
        for _ in 0..3000 {
            m.render(&mut out, 2);
        }
        assert!(!m.is_active());
    }

    #[test]
    fn width_moves_keys_left_and_right_and_zero_is_centred() {
        let side = |key, width| {
            let mut m = mixer(Mix {
                width,
                room: 0.0,
                ..Mix::default()
            });
            let mut out = [0.0; 960];
            m.key(Key(key), true, 1);
            m.render(&mut out, 2);
            let e = |c: usize| out.iter().skip(c).step_by(2).map(|v| v * v).sum::<f32>();
            e(1) / e(0)
        };
        assert!(side(0x04, 1.0) < 0.6);
        assert!(side(0x28, 1.0) > 1.6);
        assert!((side(0x04, 0.0) - 1.0).abs() < 1e-3);
    }

    #[test]
    fn mashing_every_key_never_clips_or_exceeds_the_voice_pool() {
        let mut m = mixer(Mix {
            room: 1.0,
            ..Mix::default()
        });
        m.set_volume(1.0);
        let mut out = [0.0; 128];
        for n in 0..2000u64 {
            for s in crate::LAYOUT.iter().take(12) {
                m.key(s.key, n % 2 == 0, n * 1_000_000);
            }
            m.render(&mut out, 2);
            assert!(out.iter().all(|v| v.is_finite() && v.abs() <= 1.0));
        }
    }

    #[test]
    fn swapping_banks_mid_sound_does_not_click() {
        let mut m = mixer(Mix {
            room: 0.0,
            variation: 0.0,
            ..Mix::default()
        });
        let mut a = [0.0; 256];
        m.key(Key(0x2C), true, 1);
        m.render(&mut a, 2);
        let mut plain = mixer(Mix {
            room: 0.0,
            variation: 0.0,
            ..Mix::default()
        });
        let mut same = [0.0; 256];
        plain.key(Key(0x2C), true, 1);
        plain.render(&mut same, 2);
        let old = m.set_bank(Arc::new(
            Bank::build(&Sound::default(), 48000).expect("bank"),
        ));
        assert_eq!(Arc::strong_count(&old), 1);
        m.render(&mut a, 2);
        plain.render(&mut same, 2);
        // The first faded frame continues the waveform.
        assert!((a[0] - same[0]).abs() < 0.01, "{} {}", a[0], same[0]);
    }

    #[test]
    fn channel_layouts() {
        for ch in [1usize, 2, 6] {
            let mut m = mixer(Mix::default());
            let mut out = vec![0.0; 64 * ch];
            m.key(Key(0x04), true, 1);
            m.render(&mut out, ch);
            assert!(out.iter().any(|v| *v != 0.0));
            if ch == 6 {
                assert!(out.chunks(6).all(|f| f[2..].iter().all(|v| *v == 0.0)));
            }
        }
    }
}
