//! Keys as USB HID usages (page 7), the neutral code every platform maps to, plus a 75 % layout.

/// USB HID keyboard usage, e.g. 0x04 = A, 0x2C = space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Key(pub u16);

/// Physical family: decides mass, stabilisers and pitch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyClass {
    /// 1u letter, digit, symbol, function or arrow key.
    Small,
    /// 1.25u-1.75u modifier, tab, caps lock.
    Medium,
    /// Stabilised wide key: shift, enter, backspace.
    Wide,
    Space,
}

impl KeyClass {
    pub const ALL: [Self; 4] = [Self::Small, Self::Medium, Self::Wide, Self::Space];

    pub fn index(self) -> usize {
        self as usize
    }
}

/// One key of the drawn layout. Units are key widths; origin top left.
#[derive(Clone, Copy, Debug)]
pub struct KeyShape {
    pub key: Key,
    pub label: &'static str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
}

/// Total size of [`LAYOUT`] in key units.
pub const LAYOUT_W: f32 = 15.0;
pub const LAYOUT_H: f32 = 6.0;

const fn k(usage: u16, label: &'static str, x: f32, y: f32, w: f32) -> KeyShape {
    KeyShape {
        key: Key(usage),
        label,
        x,
        y,
        w,
    }
}

/// 75 % layout with Mac modifiers.
pub const LAYOUT: &[KeyShape] = &[
    k(0x29, "esc", 0.0, 0.0, 1.0),
    k(0x3A, "F1", 1.25, 0.0, 1.0),
    k(0x3B, "F2", 2.25, 0.0, 1.0),
    k(0x3C, "F3", 3.25, 0.0, 1.0),
    k(0x3D, "F4", 4.25, 0.0, 1.0),
    k(0x3E, "F5", 5.5, 0.0, 1.0),
    k(0x3F, "F6", 6.5, 0.0, 1.0),
    k(0x40, "F7", 7.5, 0.0, 1.0),
    k(0x41, "F8", 8.5, 0.0, 1.0),
    k(0x42, "F9", 9.75, 0.0, 1.0),
    k(0x43, "F10", 10.75, 0.0, 1.0),
    k(0x44, "F11", 11.75, 0.0, 1.0),
    k(0x45, "F12", 12.75, 0.0, 1.0),
    k(0x4C, "del", 14.0, 0.0, 1.0),
    k(0x35, "`", 0.0, 1.0, 1.0),
    k(0x1E, "1", 1.0, 1.0, 1.0),
    k(0x1F, "2", 2.0, 1.0, 1.0),
    k(0x20, "3", 3.0, 1.0, 1.0),
    k(0x21, "4", 4.0, 1.0, 1.0),
    k(0x22, "5", 5.0, 1.0, 1.0),
    k(0x23, "6", 6.0, 1.0, 1.0),
    k(0x24, "7", 7.0, 1.0, 1.0),
    k(0x25, "8", 8.0, 1.0, 1.0),
    k(0x26, "9", 9.0, 1.0, 1.0),
    k(0x27, "0", 10.0, 1.0, 1.0),
    k(0x2D, "-", 11.0, 1.0, 1.0),
    k(0x2E, "=", 12.0, 1.0, 1.0),
    k(0x2A, "delete", 13.0, 1.0, 2.0),
    k(0x2B, "tab", 0.0, 2.0, 1.5),
    k(0x14, "Q", 1.5, 2.0, 1.0),
    k(0x1A, "W", 2.5, 2.0, 1.0),
    k(0x08, "E", 3.5, 2.0, 1.0),
    k(0x15, "R", 4.5, 2.0, 1.0),
    k(0x17, "T", 5.5, 2.0, 1.0),
    k(0x1C, "Y", 6.5, 2.0, 1.0),
    k(0x18, "U", 7.5, 2.0, 1.0),
    k(0x0C, "I", 8.5, 2.0, 1.0),
    k(0x12, "O", 9.5, 2.0, 1.0),
    k(0x13, "P", 10.5, 2.0, 1.0),
    k(0x2F, "[", 11.5, 2.0, 1.0),
    k(0x30, "]", 12.5, 2.0, 1.0),
    k(0x31, "\\", 13.5, 2.0, 1.5),
    k(0x39, "caps", 0.0, 3.0, 1.75),
    k(0x04, "A", 1.75, 3.0, 1.0),
    k(0x16, "S", 2.75, 3.0, 1.0),
    k(0x07, "D", 3.75, 3.0, 1.0),
    k(0x09, "F", 4.75, 3.0, 1.0),
    k(0x0A, "G", 5.75, 3.0, 1.0),
    k(0x0B, "H", 6.75, 3.0, 1.0),
    k(0x0D, "J", 7.75, 3.0, 1.0),
    k(0x0E, "K", 8.75, 3.0, 1.0),
    k(0x0F, "L", 9.75, 3.0, 1.0),
    k(0x33, ";", 10.75, 3.0, 1.0),
    k(0x34, "'", 11.75, 3.0, 1.0),
    k(0x28, "return", 12.75, 3.0, 2.25),
    k(0xE1, "shift", 0.0, 4.0, 2.25),
    k(0x1D, "Z", 2.25, 4.0, 1.0),
    k(0x1B, "X", 3.25, 4.0, 1.0),
    k(0x06, "C", 4.25, 4.0, 1.0),
    k(0x19, "V", 5.25, 4.0, 1.0),
    k(0x05, "B", 6.25, 4.0, 1.0),
    k(0x11, "N", 7.25, 4.0, 1.0),
    k(0x10, "M", 8.25, 4.0, 1.0),
    k(0x36, ",", 9.25, 4.0, 1.0),
    k(0x37, ".", 10.25, 4.0, 1.0),
    k(0x38, "/", 11.25, 4.0, 1.0),
    k(0xE5, "shift", 12.25, 4.0, 1.75),
    k(0x52, "↑", 14.0, 4.0, 1.0),
    k(0xE0, "ctrl", 0.0, 5.0, 1.25),
    k(0xE2, "opt", 1.25, 5.0, 1.25),
    k(0xE3, "cmd", 2.5, 5.0, 1.25),
    k(0x2C, "", 3.75, 5.0, 5.75),
    k(0xE7, "cmd", 9.5, 5.0, 1.25),
    k(0xE6, "opt", 10.75, 5.0, 1.25),
    k(0x50, "←", 12.0, 5.0, 1.0),
    k(0x51, "↓", 13.0, 5.0, 1.0),
    k(0x4F, "→", 14.0, 5.0, 1.0),
];

impl Key {
    pub fn class(self) -> KeyClass {
        match self.0 {
            0x2C => KeyClass::Space,
            0x28 | 0x2A | 0xE1 | 0xE5 | 0x58 => KeyClass::Wide,
            0x2B | 0x39 | 0x31 | 0xE0 | 0xE2..=0xE4 | 0xE6 | 0xE7 => KeyClass::Medium,
            _ => KeyClass::Small,
        }
    }

    pub fn shape(self) -> Option<&'static KeyShape> {
        LAYOUT.iter().find(|s| s.key == self)
    }

    /// Left/right position, -1..1. Keys outside the drawn layout (keypad) sit on the right.
    pub fn pan(self) -> f32 {
        self.shape()
            .map_or(0.9, |s| (s.x + s.w / 2.0) / LAYOUT_W * 2.0 - 1.0)
    }

    /// 0 = top row, 1 = bottom row.
    pub fn depth(self) -> f32 {
        self.shape().map_or(0.5, |s| s.y / (LAYOUT_H - 1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_is_consistent() {
        for (i, a) in LAYOUT.iter().enumerate() {
            assert!(a.x >= 0.0 && a.x + a.w <= LAYOUT_W, "{}", a.label);
            assert!((-1.0..=1.0).contains(&a.key.pan()));
            for b in &LAYOUT[i + 1..] {
                assert_ne!(a.key, b.key, "{} / {}", a.label, b.label);
                let overlap = a.y == b.y && a.x < b.x + b.w && b.x < a.x + a.w;
                assert!(!overlap, "{} / {}", a.label, b.label);
            }
        }
    }
}
