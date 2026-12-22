//! The script of the listen test: what is "typed", with which rhythm, and when it gives way to the
//! person. Pure; `model/listening.rs` plays it.
//!
//! The keys here are our own made-up text, never the user's.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use upstroke_sound::Key;

/// `<` is backspace, `\n` is return.
const PHRASES: [&str; 3] = [
    "quick brown foxes jump past my lazt<y dog\n",
    "pack the box with five dozen quiet kwy<<eys\n",
    "vexed zebras blink at a jolly wizzard<<<<rd\n",
];

const SPACE: Key = Key(0x2C);
const RETURN: Key = Key(0x28);
const BACKSPACE: Key = Key(0x2A);

/// Between two presses, ms.
const GAP: (u64, u64) = (70, 190);
/// How long a key stays down, ms.
const HOLD: (u64, u64) = (55, 95);
/// Between two phrases, ms.
const BREAK: (u64, u64) = (550, 650);
/// How long the person must be quiet before the test goes on.
const QUIET: Duration = Duration::from_secs(2);
/// Longest sleep, so that typing is noticed quickly.
const POLL: Duration = Duration::from_millis(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub key: Key,
    pub down: bool,
    /// Time until the next step.
    pub wait: Duration,
}

fn key_of(c: char) -> Key {
    match c {
        ' ' => SPACE,
        '\n' => RETURN,
        '<' => BACKSPACE,
        // Letters only otherwise: HID usages run from a.
        c => Key(0x04 + u16::from((c as u8).saturating_sub(b'a'))),
    }
}

/// The phrases for ever, with jitter that is the same for the same seed.
#[derive(Debug)]
pub struct Script {
    seed: u64,
    next: usize,
}

impl Script {
    pub fn new(seed: u64) -> Self {
        Self {
            seed: seed | 1,
            next: 0,
        }
    }

    /// xorshift64, `from..=to`.
    fn between(&mut self, (from, to): (u64, u64)) -> u64 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        from + self.seed % (to - from + 1)
    }

    /// One phrase in time order. Keys overlap as in fast typing; all are up at the end, and the
    /// last step waits for the break.
    pub fn phrase(&mut self) -> Vec<Step> {
        let text = PHRASES[self.next % PHRASES.len()];
        self.next += 1;
        let keys: Vec<Key> = text.chars().map(key_of).collect();
        // (ms, down, key); at the same moment a release comes first.
        let mut events = Vec::with_capacity(keys.len() * 2);
        let mut at = 0;
        for (i, &key) in keys.iter().enumerate() {
            let gap = self.between(GAP);
            let mut hold = self.between(HOLD);
            // A double letter must come up before it goes down again.
            if keys.get(i + 1) == Some(&key) {
                hold = hold.min(gap - 10);
            }
            events.push((at, true, key));
            events.push((at + hold, false, key));
            at += gap;
        }
        events.sort_by_key(|&(ms, down, _)| (ms, down));
        let pause = self.between(BREAK);
        (0..events.len())
            .map(|i| {
                let (ms, down, key) = events[i];
                let wait = events.get(i + 1).map_or(pause, |next| next.0 - ms);
                Step {
                    key,
                    down,
                    wait: Duration::from_millis(wait),
                }
            })
            .collect()
    }
}

/// What the player of the test does next.
#[derive(Debug, PartialEq, Eq)]
pub enum Act {
    Sleep(Duration),
    /// The person is typing: let go of everything, then ask again after this.
    GiveWay(Duration),
    Key(Key, bool),
    /// A phrase and its break are over.
    PhraseEnd,
}

#[derive(Debug)]
pub struct Player {
    script: Script,
    queue: VecDeque<Step>,
    /// When the next step is due; `None` is now.
    due: Option<Instant>,
    typed_at: Option<Instant>,
    started: bool,
}

impl Player {
    pub fn new(seed: u64) -> Self {
        Self {
            script: Script::new(seed),
            queue: VecDeque::new(),
            due: None,
            typed_at: None,
            started: false,
        }
    }

    /// `typed`: the person pressed something since the last call.
    pub fn next(&mut self, now: Instant, typed: bool) -> Act {
        if typed {
            self.typed_at = Some(now);
        }
        if self.typed_at.is_some_and(|at| now - at < QUIET) {
            self.due = None;
            return Act::GiveWay(POLL);
        }
        if let Some(due) = self.due
            && due > now
        {
            return Act::Sleep((due - now).min(POLL));
        }
        if self.queue.is_empty() {
            self.queue.extend(self.script.phrase());
            if std::mem::replace(&mut self.started, true) {
                return Act::PhraseEnd;
            }
        }
        match self.queue.pop_front() {
            Some(step) => {
                self.due = Some(now + step.wait);
                Act::Key(step.key, step.down)
            }
            None => Act::Sleep(POLL),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use upstroke_sound::KeyClass;

    #[test]
    fn every_key_is_released_and_none_is_pressed_twice() {
        let mut script = Script::new(1);
        let mut down = Vec::new();
        let mut classes = Vec::new();
        for _ in 0..PHRASES.len() * 4 {
            for s in script.phrase() {
                assert!(s.key.shape().is_some(), "{:?} is not drawn", s.key);
                if s.down {
                    assert!(!down.contains(&s.key), "{:?} is still down", s.key);
                    down.push(s.key);
                    classes.push(s.key.class());
                } else {
                    let at = down.iter().position(|k| *k == s.key).expect("was down");
                    down.remove(at);
                }
            }
            assert!(down.is_empty(), "held over a break");
        }
        for class in [KeyClass::Small, KeyClass::Wide, KeyClass::Space] {
            assert!(classes.contains(&class), "{class:?}");
        }
        assert!(classes.len() > 100);
    }

    #[test]
    fn rhythm_is_human_and_repeatable() {
        let (mut a, mut b) = (Script::new(9), Script::new(9));
        for _ in 0..PHRASES.len() * 4 {
            let steps = a.phrase();
            assert_eq!(steps, b.phrase());
            let (mut now, mut pressed) = (0, Vec::<(Key, u64)>::new());
            let mut last_press = None;
            for s in &steps {
                if s.down {
                    if let Some(last) = last_press {
                        let gap = now - last;
                        assert!((GAP.0..=GAP.1).contains(&gap), "gap {gap}");
                    }
                    last_press = Some(now);
                    pressed.push((s.key, now));
                } else {
                    let at = pressed.iter().position(|p| p.0 == s.key).expect("down");
                    let held = now - pressed.remove(at).1;
                    assert!((HOLD.0..=HOLD.1).contains(&held), "held {held}");
                }
                now += s.wait.as_millis() as u64;
            }
            let pause = steps.last().expect("steps").wait.as_millis() as u64;
            assert!((BREAK.0..=BREAK.1).contains(&pause));
        }
        assert_ne!(Script::new(9).phrase(), Script::new(10).phrase());
    }

    #[test]
    fn gives_way_at_once_and_goes_on_after_two_quiet_seconds() {
        let mut p = Player::new(3);
        let t = Instant::now();
        let ms = Duration::from_millis;
        assert!(matches!(p.next(t, false), Act::Key(_, true)));
        assert_eq!(p.next(t + ms(1), true), Act::GiveWay(POLL));
        assert_eq!(p.next(t + ms(1900), false), Act::GiveWay(POLL));
        // Typing again starts the wait anew.
        assert_eq!(p.next(t + ms(1950), true), Act::GiveWay(POLL));
        assert_eq!(p.next(t + ms(3900), false), Act::GiveWay(POLL));
        assert!(matches!(p.next(t + ms(3960), false), Act::Key(..)));
    }

    #[test]
    fn says_when_a_phrase_is_over_and_loops() {
        let mut p = Player::new(3);
        let mut now = Instant::now();
        let (mut ends, mut keys) = (0, 0);
        while ends < PHRASES.len() + 1 {
            match p.next(now, false) {
                Act::Sleep(d) => now += d,
                Act::Key(..) => keys += 1,
                Act::PhraseEnd => ends += 1,
                Act::GiveWay(_) => panic!("nobody typed"),
            }
        }
        assert!(keys > 200);
    }
}
