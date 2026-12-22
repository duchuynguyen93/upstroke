//! Modal synthesis of a key switch: every contact between parts is a short pulse that excites
//! damped resonances (stem and cap, plate, case, spring) plus a burst of contact noise.
//!
//! Voicing was set against measurements of real switches: energy mostly in 1.2-4.5 kHz, -20 dB
//! within 3-40 ms, -40 dB within 50-80 ms, wide keys lower and with extra impacts.

use std::f32::consts::TAU;

use crate::dsp::{self, Rng, db};
use crate::keys::KeyClass;
use crate::params::{CapMaterial, PlateMaterial, SwitchKind, Timbre};

/// Seconds rendered at most; clips are cut earlier once they are inaudible.
const MAX_LEN: f32 = 0.45;

/// A family of resonances.
struct Bank {
    count: u32,
    low: f32,
    high: f32,
    /// Time constant of the lowest mode; higher ones die faster.
    tau: f32,
    level: f32,
}

struct Body {
    cap: Bank,
    plate: Bank,
    case: Bank,
    /// Contact time in seconds: longer = duller.
    contact: f32,
    noise: f32,
    noise_hz: f32,
}

fn plate(m: PlateMaterial) -> (f32, f32, f32, f32) {
    // low Hz, high Hz, tau s, level
    match m {
        PlateMaterial::Polycarbonate => (620.0, 1900.0, 0.0060, 0.80),
        PlateMaterial::Pom => (880.0, 2500.0, 0.0050, 0.75),
        PlateMaterial::Fr4 => (1050.0, 3100.0, 0.0080, 0.75),
        PlateMaterial::Aluminium => (1350.0, 4000.0, 0.010, 0.70),
        PlateMaterial::Brass => (1100.0, 3600.0, 0.016, 0.75),
    }
}

fn cap(m: CapMaterial) -> (f32, f32, f32, f32) {
    match m {
        CapMaterial::Abs => (2300.0, 6400.0, 0.0050, 0.95),
        CapMaterial::Pbt => (1500.0, 4300.0, 0.0042, 0.85),
        CapMaterial::Ceramic => (2100.0, 7800.0, 0.0085, 0.9),
    }
}

/// Mass scaling: (frequency factor, level).
fn mass(class: KeyClass) -> (f32, f32) {
    match class {
        KeyClass::Small => (1.0, 1.0),
        KeyClass::Medium => (0.93, 1.05),
        KeyClass::Wide => (0.8, 1.2),
        KeyClass::Space => (0.66, 1.35),
    }
}

fn body(t: &Timbre, class: KeyClass) -> Body {
    let (f, level) = mass(class);
    let dry = 1.25 - 0.75 * t.foam;
    let (pl, ph, pt, pv) = plate(t.plate);
    let (cl, ch, ct, cv) = cap(t.caps);
    let soft = if t.kind == SwitchKind::Dome {
        0.45
    } else {
        1.0
    };
    // More body moves everything down a little as well as adding lows.
    let tilt = f * (1.15 - 0.3 * t.body) * if soft < 1.0 { 0.62 } else { 1.0 };
    Body {
        cap: Bank {
            count: 14,
            low: cl * tilt,
            high: ch * tilt,
            tau: ct * dry,
            level: cv * level * (2.0 - 1.2 * t.body) * soft,
        },
        plate: Bank {
            count: 9,
            low: pl * tilt,
            high: ph * tilt,
            tau: pt * dry,
            level: pv * level * (0.6 + 0.6 * t.body),
        },
        case: Bank {
            count: 6,
            low: 105.0 * f.sqrt(),
            high: 520.0 * f.sqrt(),
            tau: 0.010 + 0.028 * t.hollow * dry,
            level: level * (0.13 * t.hollow + 0.10 * t.body),
        },
        contact: (0.00030 - 0.00024 * t.hardness.sqrt()) / soft,
        noise: (0.25 + 0.6 * t.hardness) * soft,
        noise_hz: (2100.0 + 3600.0 * t.hardness) * tilt,
    }
}

struct Render<'a> {
    out: &'a mut [f32],
    rate: f32,
    rng: Rng,
}

impl Render<'_> {
    /// One damped sine, starting at `at` seconds.
    fn mode(&mut self, at: f32, freq: f32, tau: f32, level: f32) {
        if freq >= self.rate * 0.45 || level < 1e-5 {
            return;
        }
        let start = (at * self.rate) as usize;
        // Rotation by one sample, with decay folded in.
        let w = TAU * freq / self.rate;
        let r = (-1.0 / (tau * self.rate)).exp();
        let (c, s) = (w.cos() * r, w.sin() * r);
        let (mut x, mut y) = (level, 0.0f32);
        let len = (tau * self.rate * 9.0) as usize;
        for v in self.out.iter_mut().skip(start).take(len) {
            *v += y;
            (x, y) = (x * c - y * s, x * s + y * c);
        }
    }

    fn bank(&mut self, at: f32, b: &Bank, contact: f32, level: f32) {
        let ratio = b.high / b.low;
        let norm = 1.6 / (b.count as f32).sqrt();
        for i in 0..b.count {
            let pos = (i as f32 + 0.5 + 0.8 * self.rng.signed() * 0.5) / b.count as f32;
            let freq = b.low * ratio.powf(pos);
            // Spectrum of a half-sine contact pulse, roughly a second-order roll-off.
            let x = freq * contact * 1.6;
            let drive = 1.0 / (1.0 + x * x);
            let tau = b.tau * (b.low / freq).powf(0.45) * (1.0 + 0.35 * self.rng.signed());
            let amp = b.level * norm * drive * (0.45 + 0.55 * self.rng.unit());
            let sign = if self.rng.next() & 1 == 0 { 1.0 } else { -1.0 };
            self.mode(at, freq, tau, amp * level * sign);
        }
    }

    /// Band-limited noise burst with a fast rise.
    fn noise(&mut self, at: f32, freq: f32, q: f32, tau: f32, level: f32) {
        let start = (at * self.rate) as usize;
        let g = (std::f32::consts::PI * (freq / self.rate).min(0.45)).tan();
        let k = 1.0 / q;
        let a = 1.0 / (1.0 + g * (g + k));
        let (mut s1, mut s2) = (0.0f32, 0.0f32);
        let mut env = level;
        let r = (-1.0 / (tau * self.rate)).exp();
        let len = (tau * self.rate * 7.0) as usize;
        for v in self.out.iter_mut().skip(start).take(len) {
            let n = self.rng.signed();
            // State-variable band-pass.
            let hp = (n - (g + k) * s1 - s2) * a;
            let bp = g * hp + s1;
            s1 = g * hp + bp;
            s2 += 2.0 * g * bp;
            *v += bp * k * env;
            env *= r;
        }
    }

    /// Two hard parts meeting.
    fn impact(&mut self, at: f32, b: &Body, level: f32) {
        self.bank(at, &b.cap, b.contact, level);
        self.bank(at, &b.plate, b.contact, level);
        self.bank(at, &b.case, b.contact, level);
        self.noise(at, b.noise_hz, 0.9, 0.0011, b.noise * level);
        self.noise(at, b.noise_hz * 0.55, 0.8, 0.0045, b.noise * level * 0.22);
    }

    /// The click of a click bar or jacket: tiny, light, bright.
    fn click(&mut self, at: f32, t: &Timbre, level: f32) {
        let f = 2500.0 * 2f32.powf((t.click_tone - 0.5) * 1.7);
        let bank = Bank {
            count: 8,
            low: f,
            high: f * 2.6,
            tau: 0.0036,
            level: 1.25,
        };
        self.bank(at, &bank, 0.00004, level);
        self.noise(at, f * 1.7, 1.2, 0.0008, level * 0.8);
    }

    /// Ringing coil: a few long, slightly beating partials.
    fn spring(&mut self, at: f32, amount: f32, level: f32) {
        let base = 1750.0 * (1.0 + 0.05 * self.rng.signed());
        for (i, ratio) in [1.0, 1.52, 2.13, 2.87, 3.71].into_iter().enumerate() {
            let f = base * ratio * (1.0 + 0.012 * self.rng.signed());
            let tau = 0.045 + 0.05 * amount - 0.007 * i as f32;
            let amp = level * amount * amount * 0.16 / (1.0 + 0.35 * i as f32);
            self.mode(at, f, tau, amp);
            self.mode(at, f * 1.0021, tau, amp * 0.6);
        }
    }
}

/// Render one hit. `take` gives small natural differences between hits.
pub fn render(t: &Timbre, class: KeyClass, down: bool, take: u32, rate: u32) -> Vec<f32> {
    let mut out = vec![0.0; (rate as f32 * MAX_LEN) as usize];
    let seed = 0x51ED ^ (take << 8) ^ ((class.index() as u32) << 4) ^ u32::from(down);
    let mut r = Render {
        out: &mut out,
        rate: rate as f32,
        // The mode layout must not jump while a slider moves, so the seed ignores the parameters.
        rng: Rng::new(seed),
    };
    let b = body(t, class);
    let jitter = 1.0 + 0.25 * r.rng.signed();
    if down {
        press(&mut r, t, &b, jitter);
    } else {
        lift(&mut r, t, &b, jitter);
    }
    if matches!(class, KeyClass::Wide | KeyClass::Space) && t.rattle > 0.01 {
        let hits = 3 + (r.rng.next() % 3);
        for _ in 0..hits {
            let at = 0.003 + 0.028 * r.rng.unit();
            let level = t.rattle * (0.12 + 0.3 * r.rng.unit());
            r.bank(at, &b.cap, 0.00006, level);
            r.noise(at, 4300.0, 1.0, 0.0011, level * 0.7);
        }
    }
    cut_silence(&mut out, rate);
    out
}

fn press(r: &mut Render<'_>, t: &Timbre, b: &Body, jitter: f32) {
    if t.scratch > 0.01 {
        r.noise(0.0, 3600.0, 0.7, 0.006, 0.16 * t.scratch);
    }
    // The first contact always starts at 0: travel time before it would be plain latency.
    let bottom = match t.kind {
        SwitchKind::Linear => 0.0,
        SwitchKind::Tactile => {
            r.bank(0.0, &b.cap, 0.00018, 0.55 * t.click);
            r.noise(
                0.0,
                1500.0 + 1800.0 * t.click_tone,
                0.9,
                0.0012,
                0.4 * t.click,
            );
            0.0052 * jitter
        }
        SwitchKind::Clicky => {
            r.click(0.0, t, 0.35 + 0.95 * t.click);
            0.0068 * jitter
        }
        SwitchKind::Buckling => {
            r.click(0.0, t, 0.25 + 0.75 * t.click);
            r.impact(0.0009, b, 0.35 + 0.45 * t.click);
            0.0085 * jitter
        }
        SwitchKind::Dome => {
            r.noise(0.0, 500.0 + 900.0 * t.click_tone, 0.7, 0.004, 0.5 * t.click);
            0.0
        }
    };
    let force = 0.72 + 0.4 * t.hardness;
    r.impact(bottom, b, force);
    // The board answers a moment later, then the cap settles.
    r.impact(bottom + 0.0021 * jitter, b, force * 0.3);
    r.impact(bottom + 0.0068 * jitter, b, force * 0.1);
    r.spring(bottom, t.spring, 1.0);
}

fn lift(r: &mut Render<'_>, t: &Timbre, b: &Body, jitter: f32) {
    // The stem hits the top housing: lighter and brighter than the bottom.
    let top = Body {
        cap: Bank {
            low: b.cap.low * 1.12,
            high: b.cap.high * 1.12,
            ..b.cap
        },
        plate: Bank {
            low: b.plate.low * 1.1,
            high: b.plate.high * 1.1,
            level: b.plate.level * 0.7,
            ..b.plate
        },
        case: Bank {
            level: b.case.level * 0.45,
            ..b.case
        },
        ..*b
    };
    let at = match t.kind {
        SwitchKind::Clicky => {
            r.click(0.0, t, 0.2 + 0.4 * t.click);
            0.0055 * jitter
        }
        SwitchKind::Buckling => {
            r.click(0.0, t, 0.2 + 0.55 * t.click);
            0.011 * jitter
        }
        SwitchKind::Tactile => {
            r.noise(0.0015, 1900.0, 0.8, 0.0014, 0.2 * t.click);
            0.0
        }
        SwitchKind::Linear | SwitchKind::Dome => 0.0,
    };
    r.impact(at, &top, 0.42 + 0.12 * t.hardness);
    r.impact(at + 0.0032 * jitter, &top, 0.09);
    r.spring(at, t.spring, 0.7);
}

/// End the clip where it falls 66 dB below its peak.
fn cut_silence(x: &mut Vec<f32>, rate: u32) {
    let floor = dsp::peak(x) * db(-66.0);
    let end = x.iter().rposition(|v| v.abs() > floor).map_or(0, |i| i + 1);
    x.truncate(end);
    dsp::fade_out(x, rate, 0.005);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::Source;

    fn onset_ms(x: &[f32]) -> f32 {
        let p = dsp::peak(x);
        x.iter().position(|v| v.abs() > p * 0.1).expect("attack") as f32 / 48.0
    }

    #[test]
    fn every_preset_attacks_at_once_and_ends() {
        for p in crate::presets::all() {
            let Source::Synth(t) = p.sound.source else {
                panic!("synth preset expected")
            };
            for class in KeyClass::ALL {
                for down in [true, false] {
                    let x = render(&t, class, down, 0, 48000);
                    assert!(x.iter().all(|v| v.is_finite()));
                    assert!(
                        onset_ms(&x) < 1.5,
                        "{} {class:?} {down}: {}",
                        p.id,
                        onset_ms(&x)
                    );
                    assert!(x.len() < 48000 * 45 / 100, "{} {class:?} never ends", p.id);
                }
            }
        }
    }

    #[test]
    fn extreme_settings_stay_finite() {
        for v in [0.0, 1.0] {
            for kind in SwitchKind::ALL {
                let t = Timbre {
                    kind,
                    body: v,
                    hardness: v,
                    click: v,
                    click_tone: v,
                    spring: v,
                    scratch: v,
                    hollow: v,
                    foam: v,
                    rattle: v,
                    ..Timbre::default()
                };
                for rate in [22050, 44100, 192_000] {
                    let x = render(&t, KeyClass::Space, true, 1, rate);
                    assert!(!x.is_empty() && x.iter().all(|v| v.is_finite() && v.abs() < 50.0));
                }
            }
        }
    }
}
