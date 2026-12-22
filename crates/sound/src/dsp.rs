//! Small offline helpers: trimming, resampling, tone shaping, loudness.

use std::f32::consts::{PI, TAU};

/// xorshift32: deterministic, allocation-free, good enough for humanising.
#[derive(Clone)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9) | 1)
    }

    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }

    /// 0..1
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }

    /// -1..1
    pub fn signed(&mut self) -> f32 {
        self.unit() * 2.0 - 1.0
    }
}

pub fn db(v: f32) -> f32 {
    10f32.powf(v / 20.0)
}

pub fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |m, v| m.max(v.abs()))
}

/// RMS over the first 50 ms, what the ear takes as the loudness of a hit.
pub fn hit_rms(x: &[f32], rate: u32) -> f32 {
    let n = x.len().min(rate as usize / 20).max(1);
    (x.iter().take(n).map(|v| v * v).sum::<f32>() / (rate as f32 / 20.0)).sqrt()
}

/// Drop everything before the attack: recorded slices start with silence or room noise that would
/// be heard as latency. A 0.5 ms run-up is kept and faded in, and the cut end is faded out.
pub fn trim_attack(x: &[f32], rate: u32) -> Vec<f32> {
    let p = peak(x);
    if p < 1e-4 {
        return Vec::new();
    }
    let onset = x.iter().position(|v| v.abs() > p * 0.08).unwrap_or(0);
    let lead = rate as usize / 2000;
    let start = onset.saturating_sub(lead);
    let mut out: Vec<f32> = x.get(start..).unwrap_or(&[]).to_vec();
    let lead = onset - start;
    for (i, v) in out.iter_mut().take(lead).enumerate() {
        *v *= i as f32 / lead as f32;
    }
    fade_out(&mut out, rate, 0.006);
    out
}

/// Start at the strike itself. Real presses brush the stem 10-35 ms before the loud contact, which
/// on a sound that is triggered by the finished key press is heard as lag.
pub fn skip_to_strike(x: &[f32], rate: u32) -> Vec<f32> {
    let p = peak(x);
    let strike = x.iter().position(|v| v.abs() > p * 0.3).unwrap_or(0);
    let lead = (rate as usize / 2000).min(strike);
    let mut out = x.get(strike - lead..).unwrap_or(&[]).to_vec();
    for (i, v) in out.iter_mut().take(lead).enumerate() {
        *v *= i as f32 / lead as f32;
    }
    out
}

pub fn fade_out(x: &mut [f32], rate: u32, seconds: f32) {
    let n = ((rate as f32 * seconds) as usize).min(x.len());
    for (i, v) in x.iter_mut().rev().take(n).enumerate() {
        *v *= i as f32 / n as f32;
    }
}

/// Windowed-sinc resampling by `step` input samples per output sample (>1 = higher pitch).
/// The kernel comes from a table of fractional positions, so a whole pack converts in a moment.
pub struct Resampler {
    step: f64,
    table: Vec<[f32; TAPS]>,
}

const TAPS: usize = 32;
const PHASES: usize = 256;

impl Resampler {
    pub fn new(step: f64) -> Self {
        let mut table = Vec::new();
        if (step - 1.0).abs() > 1e-6 {
            let cutoff = (1.0 / step).min(1.0) as f32;
            let half = (TAPS / 2) as f32;
            table.extend((0..=PHASES).map(|p| {
                let frac = p as f32 / PHASES as f32;
                std::array::from_fn(|k| {
                    let d = k as f32 + 1.0 - half - frac;
                    let s = PI * d * cutoff;
                    let sinc = if s.abs() < 1e-6 { 1.0 } else { s.sin() / s };
                    let window = 0.5 + 0.5 * (PI * (d / half).clamp(-1.0, 1.0)).cos();
                    sinc * cutoff * window
                })
            }));
        }
        Self { step, table }
    }

    pub fn run(&self, x: &[f32]) -> Vec<f32> {
        if self.table.is_empty() || x.is_empty() {
            return x.to_vec();
        }
        let lead = TAPS / 2 - 1;
        let mut padded = vec![0.0; x.len() + TAPS * 2];
        for (d, v) in padded.iter_mut().skip(lead).zip(x) {
            *d = *v;
        }
        let len = (x.len() as f64 / self.step).ceil() as usize;
        (0..len)
            .map(|i| {
                let pos = i as f64 * self.step;
                let base = pos as usize;
                let phase = ((pos - base as f64) * PHASES as f64).round() as usize;
                match (self.table.get(phase), padded.get(base..base + TAPS)) {
                    (Some(k), Some(w)) => w.iter().zip(k).map(|(a, b)| a * b).sum(),
                    _ => 0.0,
                }
            })
            .collect()
    }
}

/// Shorten (0..0.5) or stretch (0.5..1) the tail of a finished clip.
pub fn shape_tail(x: &mut [f32], rate: u32, decay: f32) {
    let amount = (decay - 0.5) * 2.0;
    if amount.abs() < 0.01 {
        return;
    }
    // Shortening adds up to 220 dB/s of decay; stretching gives back up to 9 dB.
    for (i, v) in x.iter_mut().enumerate() {
        let t = i as f32 / rate as f32;
        *v *= if amount < 0.0 {
            db(amount * 220.0 * t)
        } else {
            db((amount * 130.0 * t).min(9.0 * amount))
        };
    }
    fade_out(x, rate, 0.01);
}

struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
}

impl Biquad {
    fn run(&self, x: &mut [f32]) {
        let (mut z1, mut z2) = (0.0f32, 0.0f32);
        for v in x {
            let i = *v;
            let o = self.b[0] * i + z1;
            z1 = self.b[1] * i - self.a[0] * o + z2;
            z2 = self.b[2] * i - self.a[1] * o;
            *v = o;
        }
    }

    fn shelf(rate: u32, freq: f32, gain_db: f32, high: bool) -> Self {
        let a = db(gain_db / 2.0);
        let w = TAU * freq / rate as f32;
        let alpha = w.sin() / 2.0 * 2f32.sqrt();
        // The high shelf mirrors the low one with the cosine negated.
        let s = if high { -1.0 } else { 1.0 };
        let c = w.cos() * s;
        let r = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) + (a - 1.0) * c + r;
        Self {
            b: [
                a * ((a + 1.0) - (a - 1.0) * c + r) / a0,
                s * 2.0 * a * ((a - 1.0) - (a + 1.0) * c) / a0,
                a * ((a + 1.0) - (a - 1.0) * c - r) / a0,
            ],
            a: [
                s * -2.0 * ((a - 1.0) + (a + 1.0) * c) / a0,
                ((a + 1.0) + (a - 1.0) * c - r) / a0,
            ],
        }
    }

    fn bell(rate: u32, freq: f32, gain_db: f32, q: f32) -> Self {
        let a = db(gain_db / 2.0);
        let w = TAU * freq / rate as f32;
        let alpha = w.sin() / (2.0 * q);
        let a0 = 1.0 + alpha / a;
        Self {
            b: [
                (1.0 + alpha * a) / a0,
                -2.0 * w.cos() / a0,
                (1.0 - alpha * a) / a0,
            ],
            a: [-2.0 * w.cos() / a0, (1.0 - alpha / a) / a0],
        }
    }
}

/// Bass below ~300 Hz, mid around 1.2 kHz, treble above ~4 kHz.
pub fn tone(x: &mut [f32], rate: u32, bass: f32, mid: f32, treble: f32) {
    if bass.abs() > 0.05 {
        Biquad::shelf(rate, 300.0, bass, false).run(x);
    }
    if mid.abs() > 0.05 {
        Biquad::bell(rate, 1200.0, mid, 0.8).run(x);
    }
    if treble.abs() > 0.05 {
        Biquad::shelf(rate, 4000.0, treble, true).run(x);
    }
}

/// Weight for small speakers, `amount` 0..1: lift the low end they can still play, tame the glare.
pub fn thump(x: &mut [f32], rate: u32, amount: f32) {
    if amount <= 0.0 {
        return;
    }
    // Keeps the filters stable at very low sample rates.
    let top = rate as f32 * 0.45;
    Biquad::shelf(rate, 200.0, 10.0 * amount, false).run(x);
    Biquad::bell(rate, 420.0, 3.0 * amount, 0.8).run(x);
    Biquad::bell(rate, 3600f32.min(top), -5.0 * amount, 1.0).run(x);
    Biquad::shelf(rate, 7000f32.min(top), -6.0 * amount, true).run(x);
}

/// Share of the clip's peak reached in its first millisecond.
pub fn attack(x: &[f32], rate: u32) -> f32 {
    let start = x.get(..rate as usize / 1000).unwrap_or(x);
    peak(start) / peak(x).max(1e-9)
}

/// Raise the first millisecond (fading out over three more) until it reaches `want` of the clip's
/// peak. The peak itself does not move.
pub fn sharpen_attack(x: &mut [f32], rate: u32, want: f32) {
    let now = attack(x, rate);
    if now >= want || now <= 0.0 {
        return;
    }
    let cap = want * peak(x);
    let hold = rate as usize / 1000;
    let lift = want / now - 1.0;
    for (i, v) in x.iter_mut().take(hold * 4).enumerate() {
        let fade = 1.0 - i.saturating_sub(hold) as f32 / (hold * 3) as f32;
        let a = v.abs();
        *v = v.signum() * (a * (1.0 + lift * fade)).min(a.max(cap));
    }
}

/// Unchanged up to `knee`, then bends smoothly towards `max` and never passes it.
pub fn soft_clip(v: f32, knee: f32, max: f32) -> f32 {
    let a = v.abs();
    if a <= knee {
        return v;
    }
    let room = max - knee;
    v.signum() * (knee + room * ((a - knee) / room).tanh()).min(max)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(freq: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| (TAU * freq * i as f32 / 48000.0).sin())
            .collect()
    }

    fn rms(x: &[f32]) -> f32 {
        (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
    }

    fn gain_at(freq: f32, bass: f32, mid: f32, treble: f32) -> f32 {
        let mut x = sine(freq, 48000);
        let before = rms(&x);
        tone(&mut x, 48000, bass, mid, treble);
        20.0 * (rms(&x) / before).log10()
    }

    #[test]
    fn tone_controls_move_their_own_band() {
        assert!((gain_at(60.0, 9.0, 0.0, 0.0) - 9.0).abs() < 0.5);
        assert!(gain_at(6000.0, 9.0, 0.0, 0.0).abs() < 0.3);
        assert!((gain_at(1200.0, 0.0, -9.0, 0.0) + 9.0).abs() < 0.3);
        assert!((gain_at(15000.0, 0.0, 0.0, 9.0) - 9.0).abs() < 0.5);
        assert!(gain_at(150.0, 0.0, 0.0, 9.0).abs() < 0.3);
    }

    #[test]
    fn trimming_leaves_at_most_half_a_millisecond_before_the_attack() {
        let mut x = vec![0.001; 960];
        x.extend(sine(2000.0, 2400));
        let y = trim_attack(&x, 48000);
        let onset = y.iter().position(|v| v.abs() > 0.08).expect("attack");
        assert!(onset <= 26, "{onset}");
        assert!(trim_attack(&[0.0; 100], 48000).is_empty());
    }

    #[test]
    fn resampling_changes_length_and_keeps_level() {
        let x = sine(1000.0, 4800);
        for step in [0.5, 44100.0 / 48000.0, 2.0] {
            let y = Resampler::new(step).run(&x);
            assert_eq!(y.len(), (4800.0 / step).ceil() as usize);
            assert!((rms(&y[100..y.len() - 100]) - 0.707).abs() < 0.02, "{step}");
        }
    }
}
