//! The path from the key listener to the engine, and the lit keys of the drawn keyboard.
//!
//! Key codes are private: they are never logged, stored or counted. The light bitmap is written
//! only while the window is visible and cleared when it is not.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use parking_lot::Mutex;
use upstroke_engine::{KeyEvent, KeySender, now_ns};
use upstroke_platform::RawKey;
use upstroke_sound::Key;

/// One bit per HID usage 0..256.
pub type Lights = [u64; 4];

pub fn is_lit(lights: &Lights, key: Key) -> bool {
    let n = usize::from(key.0);
    lights.get(n / 64).is_some_and(|w| w & (1 << (n % 64)) != 0)
}

/// State shared with the listener thread, all lock-free.
#[derive(Debug, Default)]
pub struct Shared {
    pub enabled: AtomicBool,
    pub muted: AtomicBool,
    watching: AtomicBool,
    /// True only while a listen test runs and the person has not touched a key since it last
    /// looked. No key and no count, just that one fact.
    undisturbed: AtomicBool,
    lights: [AtomicU64; 4],
}

impl Shared {
    /// Sounds are wanted now.
    pub fn audible(&self) -> bool {
        self.enabled.load(Ordering::Relaxed) && !self.muted.load(Ordering::Relaxed)
    }

    /// The person pressed something: a running listen test gives way.
    pub fn interrupt(&self) {
        self.undisturbed.store(false, Ordering::Relaxed);
    }

    /// For the listen test: whether it was interrupted since the last call.
    pub fn take_interrupt(&self) -> bool {
        !self.undisturbed.swap(true, Ordering::Relaxed)
    }

    pub fn light(&self, key: Key, down: bool) {
        if !self.watching.load(Ordering::Relaxed) {
            return;
        }
        let n = usize::from(key.0);
        if let Some(word) = self.lights.get(n / 64) {
            let bit = 1 << (n % 64);
            if down {
                word.fetch_or(bit, Ordering::Relaxed);
            } else {
                word.fetch_and(!bit, Ordering::Relaxed);
            }
        }
    }

    pub fn lights(&self) -> Lights {
        std::array::from_fn(|i| self.lights[i].load(Ordering::Relaxed))
    }

    pub fn watching(&self) -> bool {
        self.watching.load(Ordering::Relaxed)
    }

    /// Start or stop recording lit keys; nothing stays lit from before.
    pub fn set_watching(&self, on: bool) {
        self.watching.store(on, Ordering::Relaxed);
        for word in &self.lights {
            word.store(0, Ordering::Relaxed);
        }
    }
}

/// The sender of the listener queue. The lock is only ever taken by the listener thread; it is
/// there so a failed `listen` can be tried again with the same queue.
pub type Typing = Arc<Mutex<KeySender>>;

/// The system's time stamp, unless it is missing or plainly from another clock (some virtual
/// keyboards): the engine would take such a key for an old one and drop it.
fn event_time(stamp: Option<u64>, now: u64) -> u64 {
    const PLAUSIBLE_NS: u64 = 1_000_000_000;
    stamp
        .filter(|at| *at <= now && now - at < PLAUSIBLE_NS)
        .unwrap_or(now)
}

/// The callback given to the key listener.
pub fn handler(shared: Arc<Shared>, sender: Typing) -> impl FnMut(RawKey) + Send + 'static {
    move |raw: RawKey| {
        shared.light(raw.key, raw.down);
        if raw.down {
            shared.interrupt();
        }
        if shared.audible() {
            sender.lock().send(KeyEvent {
                key: raw.key,
                down: raw.down,
                at_ns: event_time(raw.at_ns, now_ns()),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lights_only_while_watching() {
        let s = Shared::default();
        let a = Key(0x04);
        s.light(a, true);
        assert!(!is_lit(&s.lights(), a));
        s.set_watching(true);
        s.light(a, true);
        s.light(Key(0xE7), true);
        s.light(Key(999), true);
        assert!(is_lit(&s.lights(), a) && is_lit(&s.lights(), Key(0xE7)));
        assert!(!is_lit(&s.lights(), Key(999)));
        s.light(a, false);
        assert!(!is_lit(&s.lights(), a));
        s.set_watching(false);
        assert_eq!(s.lights(), [0; 4]);
    }

    #[test]
    fn a_listen_test_hears_of_typing_once() {
        let s = Shared::default();
        s.take_interrupt();
        assert!(!s.take_interrupt());
        s.interrupt();
        assert!(s.take_interrupt());
        assert!(!s.take_interrupt());
    }

    #[test]
    fn implausible_time_stamps_become_now() {
        let now = 5_000_000_000;
        assert_eq!(event_time(Some(now - 300), now), now - 300);
        for bad in [None, Some(0), Some(now + 1), Some(1_000_000_000)] {
            assert_eq!(event_time(bad, now), now);
        }
    }

    #[test]
    fn audible_needs_enabled_and_no_microphone() {
        let s = Shared::default();
        assert!(!s.audible());
        s.enabled.store(true, Ordering::Relaxed);
        assert!(s.audible());
        s.muted.store(true, Ordering::Relaxed);
        assert!(!s.audible());
    }
}
