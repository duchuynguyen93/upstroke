//! The plain logic of the Windows code, compiled everywhere so it can be tested on any OS.

#![cfg_attr(
    not(windows),
    allow(dead_code, reason = "used by the Windows code and by tests")
)]

/// Auto-repeat of a held key comes at most this far apart: the longest repeat delay Windows
/// offers is 1 s and the slowest rate about 2.5 per second.
const REPEAT_GAP_MS: u32 = 1100;

/// Tells a new press from the auto-repeat of a held key.
pub struct KeyFilter {
    /// Usages currently down.
    down: [u64; 4],
    /// Time of the last down event of each usage that is still down, zero otherwise.
    last_ms: [u32; 256],
}

impl Default for KeyFilter {
    fn default() -> Self {
        Self {
            down: [0; 4],
            last_ms: [0; 256],
        }
    }
}

impl KeyFilter {
    /// Whether this event is a real transition. A key still marked down but silent for longer
    /// than auto-repeat allows was released where the hook cannot see (lock screen, elevation
    /// prompt), so it counts as a new press.
    pub fn accept(&mut self, usage: u16, down: bool, at_ms: u32) -> bool {
        let n = usize::from(usage);
        let (Some(word), Some(last)) = (self.down.get_mut(n / 64), self.last_ms.get_mut(n)) else {
            return false;
        };
        let bit = 1u64 << (n % 64);
        if !down {
            *word &= !bit;
            // Nothing about a key outlives its release.
            *last = 0;
            return true;
        }
        let repeat = *word & bit != 0 && at_ms.wrapping_sub(*last) <= REPEAT_GAP_MS;
        *word |= bit;
        *last = at_ms;
        !repeat
    }
}

/// An app's entry under `ConsentStore\microphone` says it is recording now: it has started and
/// its stop time is still zero.
pub fn recording(started: Option<u64>, stopped: Option<u64>) -> bool {
    started.is_some_and(|t| t != 0) && stopped == Some(0)
}

/// The `Run` registry value that starts `exe`.
pub fn run_command(exe: &str) -> String {
    format!("\"{exe}\"")
}

/// Whether a `Run` value starts this very executable (Windows paths ignore case).
pub fn starts(value: &str, exe: &str) -> bool {
    value.trim().to_lowercase() == run_command(exe).to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_repeat_is_dropped_until_release() {
        let mut f = KeyFilter::default();
        assert!(f.accept(0x04, true, 1_000));
        assert!(!f.accept(0x04, true, 2_000));
        assert!(!f.accept(0x04, true, 2_400));
        assert!(f.accept(0x04, false, 2_500));
        assert!(f.accept(0x04, true, 2_600));
        // Another key is not affected.
        assert!(f.accept(0xE7, true, 2_610));
    }

    #[test]
    fn a_release_that_was_never_seen_does_not_mute_the_next_press() {
        let mut f = KeyFilter::default();
        assert!(f.accept(0x0F, true, 1_000));
        assert!(f.accept(0x0F, true, 30_000));
        // The millisecond tick wraps after 49 days.
        assert!(f.accept(0x10, true, u32::MAX - 100));
        assert!(!f.accept(0x10, true, 300));
        assert!(!f.accept(999, true, 0));
    }

    #[test]
    fn recording_needs_a_start_and_no_stop() {
        assert!(recording(Some(5), Some(0)));
        assert!(!recording(Some(5), Some(9)));
        assert!(!recording(Some(0), Some(0)));
        assert!(!recording(None, Some(0)));
        assert!(!recording(Some(5), None));
    }

    #[test]
    fn the_run_value_must_point_here() {
        let exe = r"C:\Program Files\Upstroke\upstroke.exe";
        assert!(starts(&run_command(exe), exe));
        assert!(starts(r#""c:\program files\upstroke\UPSTROKE.EXE""#, exe));
        assert!(!starts(r#""D:\portable\upstroke.exe""#, exe));
        assert!(!starts(exe, exe));
        assert!(!starts("", exe));
    }
}
