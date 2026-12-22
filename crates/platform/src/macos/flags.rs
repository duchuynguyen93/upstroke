//! `flagsChanged` decoding: the key code says which modifier, its device-dependent bit which way.

const CAPS_LOCK: u16 = 57;

/// The device bit of a modifier key code.
fn bit(code: u16) -> Option<u64> {
    Some(match code {
        59 => 0x0001,    // left control
        56 => 0x0002,    // left shift
        60 => 0x0004,    // right shift
        55 => 0x0008,    // left command
        54 => 0x0010,    // right command
        58 => 0x0020,    // left option
        61 => 0x0040,    // right option
        62 => 0x2000,    // right control
        63 => 0x80_0000, // fn
        _ => return None,
    })
}

/// The transitions (`true` = down) one `flagsChanged` event stands for.
pub fn transitions(code: u16, flags: u64) -> &'static [bool] {
    if code == CAPS_LOCK {
        // Caps lock reports once per press, whatever the light does.
        return &[true, false];
    }
    match bit(code) {
        Some(bit) if flags & bit != 0 => &[true],
        Some(_) => &[false],
        None => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_follow_their_own_bit() {
        // Right shift released while left shift is still held.
        assert_eq!(transitions(60, 0x0002), [false]);
        assert_eq!(transitions(56, 0x0002), [true]);
        assert_eq!(transitions(63, 0x80_0000), [true]);
        assert_eq!(transitions(57, 0), [true, false]);
        assert!(transitions(0, 0x0001).is_empty());
    }
}
