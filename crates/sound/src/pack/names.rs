//! Key names used by sound packs -> HID usages.

use crate::keys::Key;

/// W3C `KeyboardEvent.code` names (Mechvibes config version 2).
pub fn from_code(code: &str) -> Option<Key> {
    let tail = |prefix: &str| code.strip_prefix(prefix);
    if let Some([c @ b'A'..=b'Z']) = tail("Key").map(str::as_bytes) {
        return Some(Key(u16::from(c - b'A') + 0x04));
    }
    if let Some([c @ b'0'..=b'9']) = tail("Digit").map(str::as_bytes) {
        return Some(Key(digit(*c, 0x1E)));
    }
    if let Some([c @ b'0'..=b'9']) = tail("Numpad").map(str::as_bytes) {
        return Some(Key(digit(*c, 0x59)));
    }
    if let Some(n @ 1..=12) = tail("F").and_then(|n| n.parse::<u16>().ok()) {
        return Some(Key(0x39 + n));
    }
    let usage = match code {
        "Enter" => 0x28,
        "Escape" => 0x29,
        "Backspace" => 0x2A,
        "Tab" => 0x2B,
        "Space" => 0x2C,
        "Minus" => 0x2D,
        "Equal" => 0x2E,
        "BracketLeft" => 0x2F,
        "BracketRight" => 0x30,
        "Backslash" => 0x31,
        "Semicolon" => 0x33,
        "Quote" => 0x34,
        "Backquote" => 0x35,
        "Comma" => 0x36,
        "Period" => 0x37,
        "Slash" => 0x38,
        "CapsLock" => 0x39,
        "PrintScreen" => 0x46,
        "ScrollLock" => 0x47,
        "Pause" => 0x48,
        "Insert" => 0x49,
        "Home" => 0x4A,
        "PageUp" => 0x4B,
        "Delete" => 0x4C,
        "End" => 0x4D,
        "PageDown" => 0x4E,
        "ArrowRight" => 0x4F,
        "ArrowLeft" => 0x50,
        "ArrowDown" => 0x51,
        "ArrowUp" => 0x52,
        "NumLock" => 0x53,
        "NumpadDivide" => 0x54,
        "NumpadMultiply" => 0x55,
        "NumpadSubtract" => 0x56,
        "NumpadAdd" => 0x57,
        "NumpadEnter" => 0x58,
        "NumpadDecimal" => 0x63,
        "ContextMenu" => 0x65,
        "ControlLeft" => 0xE0,
        "ShiftLeft" => 0xE1,
        "AltLeft" => 0xE2,
        "MetaLeft" => 0xE3,
        "ControlRight" => 0xE4,
        "ShiftRight" => 0xE5,
        "AltRight" => 0xE6,
        "MetaRight" => 0xE7,
        _ => return None,
    };
    Some(Key(usage))
}

/// HID puts 0 after 9.
fn digit(c: u8, one: u16) -> u16 {
    if c == b'0' {
        one + 9
    } else {
        one + u16::from(c - b'1')
    }
}

/// Codes of the original Mechvibes: PC scancode set 1, extended keys as 0x0Exx or 0xE0xx.
pub fn from_scancode(code: u32) -> Option<Key> {
    /// Usages of scancodes 0x01..=0x58; 0 = none.
    const BASE: [u8; 0x58] = [
        0x29, 0x1E, 0x1F, 0x20, 0x21, 0x22, 0x23, 0x24, 0x25, 0x26, 0x27, 0x2D, 0x2E, 0x2A, 0x2B,
        0x14, 0x1A, 0x08, 0x15, 0x17, 0x1C, 0x18, 0x0C, 0x12, 0x13, 0x2F, 0x30, 0x28, 0xE0, 0x04,
        0x16, 0x07, 0x09, 0x0A, 0x0B, 0x0D, 0x0E, 0x0F, 0x33, 0x34, 0x35, 0xE1, 0x31, 0x1D, 0x1B,
        0x06, 0x19, 0x05, 0x11, 0x10, 0x36, 0x37, 0x38, 0xE5, 0x55, 0xE2, 0x2C, 0x39, 0x3A, 0x3B,
        0x3C, 0x3D, 0x3E, 0x3F, 0x40, 0x41, 0x42, 0x43, 0x53, 0x47, 0x5F, 0x60, 0x61, 0x56, 0x5C,
        0x5D, 0x5E, 0x57, 0x59, 0x5A, 0x5B, 0x62, 0x63, 0, 0, 0x64, 0x44, 0x45,
    ];
    let low = code & 0xFF;
    let usage = match code >> 8 {
        0 => u16::from(*BASE.get((low as usize).checked_sub(1)?)?),
        0x0E | 0xE0 => match low {
            0x1C => 0x58,
            0x1D => 0xE4,
            0x35 => 0x54,
            0x37 => 0x46,
            0x38 => 0xE6,
            0x47 => 0x4A,
            0x48 => 0x52,
            0x49 => 0x4B,
            0x4B => 0x50,
            0x4D => 0x4F,
            0x4F => 0x4D,
            0x50 => 0x51,
            0x51 => 0x4E,
            0x52 => 0x49,
            0x53 => 0x4C,
            0x5B => 0xE3,
            0x5C => 0xE7,
            0x5D => 0x65,
            _ => 0,
        },
        _ => 0,
    };
    (usage != 0).then_some(Key(usage))
}

/// Named files of a press/release folder; empty = an ordinary take.
pub fn special(stem: &str) -> &'static [u16] {
    match stem {
        "SPACE" => &[0x2C],
        "ENTER" | "RETURN" => &[0x28, 0x58],
        "BACKSPACE" => &[0x2A],
        "TAB" => &[0x2B],
        "SHIFT" => &[0xE1, 0xE5],
        "CAPS" | "CAPSLOCK" => &[0x39],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_code_families_agree() {
        for (scan, code) in [
            (30, "KeyA"),
            (44, "KeyZ"),
            (50, "KeyM"),
            (11, "Digit0"),
            (57, "Space"),
            (28, "Enter"),
            (14, "Backspace"),
            (42, "ShiftLeft"),
            (54, "ShiftRight"),
            (59, "F1"),
            (68, "F10"),
            (87, "F11"),
            (88, "F12"),
            (71, "Numpad7"),
            (82, "Numpad0"),
            (3613, "ControlRight"),
            (57416, "ArrowUp"),
            (57421, "ArrowRight"),
            (3675, "MetaLeft"),
        ] {
            assert_eq!(from_scancode(scan), from_code(code), "{code}");
            assert!(from_code(code).is_some());
        }
        assert_eq!(from_scancode(0), None);
        assert_eq!(from_scancode(255), None);
        assert_eq!(from_code("MouseLeft"), None);
    }
}
