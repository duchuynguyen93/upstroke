//! What the audio callback owns, and the atomics it shares with the control thread. Nothing here
//! allocates, frees, logs or blocks on the audio thread.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};

use parking_lot::Mutex;
use upstroke_sound::{Bank, Mix, Mixer};

use crate::{KeyEvent, Status};

/// Events older than this at pick-up are not played.
pub(crate) const STALE_NS: u64 = 150_000_000;

#[derive(Default)]
pub(crate) struct Shared {
    /// Written by the callback.
    pub active: AtomicBool,
    pub last_event_ns: AtomicU64,
    pub callbacks: AtomicU64,
    pub frames: AtomicU32,
    pub xruns: AtomicU64,
    volume: AtomicU32,
    /// Never touched by the callback.
    pub status: Mutex<Status>,
}

impl Shared {
    pub fn set_volume(&self, volume: f32) {
        let volume = if volume.is_finite() {
            volume.clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.volume.store(volume.to_bits(), Relaxed);
    }

    fn volume(&self) -> f32 {
        f32::from_bits(self.volume.load(Relaxed))
    }

    pub fn status(&self) -> Status {
        let mut status = self.status.lock().clone();
        let frames = self.frames.load(Relaxed);
        if frames != 0 {
            status.buffer_frames = frames;
        }
        status.xruns = self.xruns.load(Relaxed);
        status
    }
}

/// The control thread's ends of the rings.
pub(crate) struct ControlEnds {
    pub banks: rtrb::Producer<Arc<Bank>>,
    pub garbage: rtrb::Consumer<Arc<Bank>>,
    pub mixes: rtrb::Producer<Mix>,
    /// Pick-up latencies in microseconds.
    pub pickups: rtrb::Consumer<u32>,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) struct Rendered {
    pub delivered: u32,
    pub stale: u32,
}

pub(crate) struct AudioCore {
    /// Keys from the system listener: the only ones that count for latency.
    listener: rtrb::Consumer<KeyEvent>,
    window: rtrb::Consumer<KeyEvent>,
    mixer: Mixer,
    bank_rate: u32,
    /// 0 until a stream has been built.
    stream_rate: u32,
    banks: rtrb::Consumer<Arc<Bank>>,
    garbage: rtrb::Producer<Arc<Bank>>,
    mixes: rtrb::Consumer<Mix>,
    pickups: rtrb::Producer<u32>,
    shared: Arc<Shared>,
}

impl AudioCore {
    pub fn new(
        listener: rtrb::Consumer<KeyEvent>,
        window: rtrb::Consumer<KeyEvent>,
        bank: Arc<Bank>,
        mix: Mix,
        shared: Arc<Shared>,
    ) -> (Self, ControlEnds) {
        let (bank_tx, bank_rx) = rtrb::RingBuffer::new(8);
        // Larger than the bank ring, so a full drain never waits for the control thread.
        let (garbage_tx, garbage_rx) = rtrb::RingBuffer::new(16);
        let (mix_tx, mix_rx) = rtrb::RingBuffer::new(8);
        let (pickup_tx, pickup_rx) = rtrb::RingBuffer::new(256);
        let core = Self {
            listener,
            window,
            bank_rate: bank.sample_rate,
            mixer: Mixer::new(bank, mix, shared.volume()),
            stream_rate: 0,
            banks: bank_rx,
            garbage: garbage_tx,
            mixes: mix_rx,
            pickups: pickup_tx,
            shared,
        };
        let ends = ControlEnds {
            banks: bank_tx,
            garbage: garbage_rx,
            mixes: mix_tx,
            pickups: pickup_rx,
        };
        (core, ends)
    }

    pub fn set_stream_rate(&mut self, rate: u32) {
        self.stream_rate = rate;
    }

    pub fn has_queued_keys(&self) -> bool {
        !self.listener.is_empty() || !self.window.is_empty()
    }

    /// One block of interleaved output. `now` is on the key event clock.
    pub fn render(&mut self, out: &mut [f32], channels: usize, now: u64) -> Rendered {
        self.take_settings();
        let playable = self.bank_rate == self.stream_rate;
        let mut done = Rendered::default();
        for from_listener in [true, false] {
            let queue = if from_listener {
                &mut self.listener
            } else {
                &mut self.window
            };
            while let Ok(event) = queue.pop() {
                self.shared.last_event_ns.store(now, Relaxed);
                if !playable {
                    continue;
                }
                let age = now.saturating_sub(event.at_ns);
                // Voices do not wait for their release, so a late one can go as well.
                if age > STALE_NS {
                    done.stale += 1;
                    continue;
                }
                self.mixer.key(event.key, event.down, event.at_ns);
                done.delivered += 1;
                if event.down && from_listener {
                    let micros = u32::try_from(age / 1000).unwrap_or(u32::MAX);
                    // A full stats ring only loses a sample.
                    let _ = self.pickups.push(micros);
                }
            }
        }
        if playable {
            self.mixer.render(out, channels);
            self.shared.active.store(self.mixer.is_active(), Relaxed);
        } else {
            out.fill(0.0);
            self.shared.active.store(false, Relaxed);
        }
        done
    }

    fn take_settings(&mut self) {
        // A bank is only taken when its predecessor has somewhere to go.
        while !self.garbage.is_full() {
            let Ok(bank) = self.banks.pop() else { break };
            let old = if bank.sample_rate == self.stream_rate {
                self.bank_rate = bank.sample_rate;
                self.mixer.set_bank(bank)
            } else {
                bank
            };
            // Cannot fail: checked above and this is the only producer.
            if let Err(rtrb::PushError::Full(old)) = self.garbage.push(old) {
                std::mem::forget(old);
            }
        }
        while let Ok(mix) = self.mixes.pop() {
            self.mixer.set_mix(mix);
        }
        self.mixer.set_volume(self.shared.volume());
    }
}

#[cfg(test)]
mod tests {
    use upstroke_sound::{Key, Sound};

    use super::*;

    struct Rig {
        core: AudioCore,
        ends: ControlEnds,
        keys: rtrb::Producer<KeyEvent>,
        window: rtrb::Producer<KeyEvent>,
    }

    fn bank(rate: u32) -> Arc<Bank> {
        Arc::new(Bank::build(&Sound::default(), rate).unwrap())
    }

    fn rig(bank_rate: u32) -> Rig {
        let (keys, listener) = rtrb::RingBuffer::new(32);
        let (window, window_rx) = rtrb::RingBuffer::new(32);
        let shared = Arc::new(Shared::default());
        let (mut core, ends) =
            AudioCore::new(listener, window_rx, bank(bank_rate), Mix::default(), shared);
        core.set_stream_rate(48_000);
        Rig {
            core,
            ends,
            keys,
            window,
        }
    }

    fn key(down: bool, at_ns: u64) -> KeyEvent {
        KeyEvent {
            key: Key(4),
            down,
            at_ns,
        }
    }

    #[test]
    fn stale_events_are_dropped() {
        let mut r = rig(48_000);
        let now = 1_000_000_000;
        r.keys.push(key(true, now - STALE_NS - 1)).unwrap();
        r.keys.push(key(false, now - STALE_NS - 1)).unwrap();
        r.keys.push(key(true, now - 2_000_000)).unwrap();
        r.window.push(key(true, now)).unwrap();
        let done = r.core.render(&mut [0.0; 64], 2, now);
        assert_eq!(
            done,
            Rendered {
                delivered: 2,
                stale: 2
            }
        );
        // Only the fresh listener press is a latency sample.
        assert_eq!(r.ends.pickups.pop(), Ok(2000));
        assert!(r.ends.pickups.pop().is_err());
        assert!(!r.core.has_queued_keys());
    }

    #[test]
    fn swapping_banks_returns_the_old_one() {
        let mut r = rig(48_000);
        let new = bank(48_000);
        r.ends.banks.push(Arc::clone(&new)).unwrap();
        r.core.render(&mut [0.0; 64], 2, 0);
        let old = r.ends.garbage.pop().unwrap();
        assert!(!Arc::ptr_eq(&old, &new));
        assert!(r.ends.garbage.pop().is_err());
    }

    #[test]
    fn wrong_rate_bank_is_ignored() {
        let mut r = rig(48_000);
        let wrong = bank(44_100);
        r.ends.banks.push(Arc::clone(&wrong)).unwrap();
        r.core.render(&mut [0.0; 64], 2, 0);
        assert!(Arc::ptr_eq(&r.ends.garbage.pop().unwrap(), &wrong));
        assert_eq!(r.core.bank_rate, 48_000);
    }

    #[test]
    fn mismatched_stream_is_silent_until_a_matching_bank() {
        let mut r = rig(44_100);
        r.keys.push(key(true, 0)).unwrap();
        let mut out = [1.0; 64];
        assert_eq!(r.core.render(&mut out, 2, 0), Rendered::default());
        assert_eq!(out, [0.0; 64]);
        assert!(!r.core.has_queued_keys(), "keys are still drained");

        r.ends.banks.push(bank(48_000)).unwrap();
        r.keys.push(key(true, 0)).unwrap();
        assert_eq!(r.core.render(&mut out, 2, 0).delivered, 1);
    }

    #[test]
    fn full_garbage_ring_delays_the_new_bank() {
        let mut r = rig(48_000);
        while !r.core.garbage.is_full() {
            r.core.garbage.push(bank(48_000)).unwrap();
        }
        r.ends.banks.push(bank(48_000)).unwrap();
        r.core.render(&mut [0.0; 64], 2, 0);
        assert!(!r.core.banks.is_empty());
        r.ends.garbage.pop().unwrap();
        r.core.render(&mut [0.0; 64], 2, 0);
        assert!(r.core.banks.is_empty());
    }
}
