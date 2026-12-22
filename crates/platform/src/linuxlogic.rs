//! The parts of the Linux port that need no Linux: tables, rules and file contents. Compiled
//! everywhere so they can be tested on any OS, like `keymap`.

#![allow(dead_code, reason = "only the Linux code uses these outside tests")]

use std::path::{Path, PathBuf};

/// evdev key code (`linux/input-event-codes.h`) and USB HID usage (page 7). `fn` has no HID
/// usage, so it gets 0xE8 as on macOS.
#[rustfmt::skip]
const EVDEV: &[(u16, u16)] = &[
    (1, 0x29), (2, 0x1E), (3, 0x1F), (4, 0x20), (5, 0x21), (6, 0x22),
    (7, 0x23), (8, 0x24), (9, 0x25), (10, 0x26), (11, 0x27), (12, 0x2D),
    (13, 0x2E), (14, 0x2A), (15, 0x2B), (16, 0x14), (17, 0x1A), (18, 0x08),
    (19, 0x15), (20, 0x17), (21, 0x1C), (22, 0x18), (23, 0x0C), (24, 0x12),
    (25, 0x13), (26, 0x2F), (27, 0x30), (28, 0x28), (29, 0xE0), (30, 0x04),
    (31, 0x16), (32, 0x07), (33, 0x09), (34, 0x0A), (35, 0x0B), (36, 0x0D),
    (37, 0x0E), (38, 0x0F), (39, 0x33), (40, 0x34), (41, 0x35), (42, 0xE1),
    (43, 0x31), (44, 0x1D), (45, 0x1B), (46, 0x06), (47, 0x19), (48, 0x05),
    (49, 0x11), (50, 0x10), (51, 0x36), (52, 0x37), (53, 0x38), (54, 0xE5),
    (55, 0x55), (56, 0xE2), (57, 0x2C), (58, 0x39), (59, 0x3A), (60, 0x3B),
    (61, 0x3C), (62, 0x3D), (63, 0x3E), (64, 0x3F), (65, 0x40), (66, 0x41),
    (67, 0x42), (68, 0x43), (69, 0x53), (70, 0x47), (71, 0x5F), (72, 0x60),
    (73, 0x61), (74, 0x56), (75, 0x5C), (76, 0x5D), (77, 0x5E), (78, 0x57),
    (79, 0x59), (80, 0x5A), (81, 0x5B), (82, 0x62), (83, 0x63), (86, 0x64),
    (87, 0x44), (88, 0x45), (89, 0x87), (92, 0x8A), (93, 0x88), (94, 0x8B),
    (96, 0x58), (97, 0xE4), (98, 0x54), (99, 0x46), (100, 0xE6), (102, 0x4A),
    (103, 0x52), (104, 0x4B), (105, 0x50), (106, 0x4F), (107, 0x4D), (108, 0x51),
    (109, 0x4E), (110, 0x49), (111, 0x4C), (113, 0x7F), (114, 0x81), (115, 0x80),
    (117, 0x67), (119, 0x48), (121, 0x85), (122, 0x90), (123, 0x91), (124, 0x89),
    (125, 0xE3), (126, 0xE7), (127, 0x65), (183, 0x68), (184, 0x69), (185, 0x6A),
    (186, 0x6B), (187, 0x6C), (188, 0x6D), (189, 0x6E), (190, 0x6F), (191, 0x70),
    (192, 0x71), (193, 0x72), (194, 0x73), (464, 0xE8),
];

pub fn hid(code: u16) -> Option<u16> {
    EVDEV
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, usage)| *usage)
}

/// X11 keycodes of the evdev and libinput drivers are the kernel code plus 8.
pub fn x_keycode(detail: u32) -> Option<u16> {
    u16::try_from(detail.checked_sub(8)?).ok()
}

/// A device worth listening to has letters and a space bar: mice, power buttons and media
/// remotes do not.
pub fn is_keyboard(has: impl Fn(u16) -> bool) -> bool {
    const KEY_A: u16 = 30;
    const KEY_Z: u16 = 44;
    const KEY_SPACE: u16 = 57;
    [KEY_A, KEY_Z, KEY_SPACE].into_iter().all(has)
}

/// Keys one device holds down right now. In memory only, and only to drop repeats and to let go
/// when the device disappears.
#[derive(Default)]
pub struct Held([u64; 12]);

impl Held {
    /// The change to report: `None` for a repeat or for a release nothing was held for.
    pub fn set(&mut self, code: u16, down: bool) -> Option<bool> {
        let word = self.0.get_mut(usize::from(code / 64))?;
        let bit = 1 << (code % 64);
        if (*word & bit != 0) == down {
            return None;
        }
        *word ^= bit;
        Some(down)
    }

    /// Forget everything, returning what was down.
    pub fn take(&mut self) -> Vec<u16> {
        let held = (0..768u16)
            .filter(|c| self.0[usize::from(c / 64)] & (1 << (c % 64)) != 0)
            .collect();
        self.0 = [0; 12];
        held
    }
}

/// XInput may only stand in on a real X11 session: under Wayland, XWayland sees some keys only.
pub fn x11_session(session_type: Option<&str>) -> bool {
    session_type == Some("x11")
}

/// `/proc/asound/card*/pcm*c/sub*/status` of a capture stream that is recording.
pub fn recording(status: &str) -> bool {
    status.lines().any(|line| line.trim() == "state: RUNNING")
}

/// PNG pixels (RGBA) to the ARGB order StatusNotifierItem wants.
pub fn argb(mut rgba: Vec<u8>) -> Vec<u8> {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.rotate_right(1);
    }
    rgba
}

/// What autostart should run. `$APPIMAGE` is inherited by every child of any AppImage, so it only
/// counts when this executable lives inside that image's mount (`$APPDIR`).
pub fn program(exe: PathBuf, appimage: Option<PathBuf>, appdir: Option<PathBuf>) -> PathBuf {
    match appimage {
        Some(image) if appdir.is_none_or(|dir| exe.starts_with(dir)) => image,
        _ => exe,
    }
}

/// The autostart entry, or `None` for a path a desktop file cannot carry.
pub fn desktop_entry(program: &Path) -> Option<String> {
    let path = program.to_str()?;
    if path.chars().any(char::is_control) {
        return None;
    }
    // Quoting of the Exec key, then the escaping every string value gets (backslashes double).
    let mut quoted = String::new();
    for c in path.chars() {
        match c {
            '"' | '`' | '$' | '\\' => {
                quoted.push('\\');
                quoted.push(c);
            }
            '%' => quoted.push_str("%%"),
            c => quoted.push(c),
        }
    }
    let quoted = quoted.replace('\\', "\\\\");
    Some(format!(
        "[Desktop Entry]\nType=Application\nName=Upstroke\nExec=\"{quoted}\"\n\
         Icon=com.akitostudio.upstroke\nTerminal=false\n"
    ))
}

/// Whether a desktop environment would start this entry.
pub fn entry_enabled(entry: &str) -> bool {
    !entry
        .lines()
        .map(str::trim)
        .any(|line| line == "Hidden=true" || line == "X-GNOME-Autostart-enabled=false")
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn unique(values: impl Iterator<Item = u16>) -> bool {
        let mut seen = HashSet::new();
        values.into_iter().all(|v| seen.insert(v))
    }

    #[test]
    fn evdev_table_covers_the_layout_without_duplicates() {
        assert!(unique(EVDEV.iter().map(|p| p.0)));
        assert!(unique(EVDEV.iter().map(|p| p.1)));
        for shape in upstroke_sound::LAYOUT {
            assert!(EVDEV.iter().any(|p| p.1 == shape.key.0), "{}", shape.label);
        }
        assert_eq!(hid(30), Some(0x04));
        assert_eq!(hid(272), None, "a mouse button is silent");
        assert_eq!(x_keycode(38).and_then(hid), Some(0x04));
        assert_eq!(x_keycode(7), None);
    }

    #[test]
    fn only_devices_with_letters_and_space_are_keyboards() {
        assert!(is_keyboard(|_| true));
        assert!(!is_keyboard(|c| c != 57));
        assert!(!is_keyboard(|c| c == 116));
    }

    #[test]
    fn repeats_and_stray_releases_are_dropped() {
        let mut held = Held::default();
        assert_eq!(held.set(30, true), Some(true));
        assert_eq!(held.set(30, true), None);
        assert_eq!(held.set(464, true), Some(true));
        assert_eq!(held.set(31, false), None);
        assert_eq!(held.set(u16::MAX, true), None);
        assert_eq!(held.take(), [30, 464]);
        assert_eq!(held.set(30, false), None);
    }

    #[test]
    fn small_rules() {
        assert!(x11_session(Some("x11")));
        assert!(!x11_session(Some("wayland")));
        assert!(!x11_session(None));
        assert!(recording("state: RUNNING\nowner_pid   : 1\n"));
        assert!(!recording("closed\n"));
        assert!(!recording("state: PREPARED\n"));
        assert_eq!(argb(vec![1, 2, 3, 4]), [4, 1, 2, 3]);
    }

    #[test]
    fn appimage_path_counts_only_from_its_own_mount() {
        let path = |s: &str| Some(PathBuf::from(s));
        let exe = PathBuf::from("/tmp/.mount_x/usr/bin/upstroke");
        let own = program(
            exe.clone(),
            path("/home/u/U.AppImage"),
            path("/tmp/.mount_x"),
        );
        assert_eq!(own, Path::new("/home/u/U.AppImage"));
        let installed = PathBuf::from("/usr/bin/upstroke");
        let other = program(
            installed.clone(),
            path("/o.AppImage"),
            path("/tmp/.mount_o"),
        );
        assert_eq!(other, installed);
        assert_eq!(program(exe.clone(), None, None), exe);
    }

    #[test]
    fn the_autostart_entry_quotes_its_path() {
        let entry = desktop_entry(Path::new("/home/a b/$x/100%/U\"p")).unwrap();
        assert!(
            entry.contains("\nExec=\"/home/a b/\\\\$x/100%%/U\\\\\"p\"\n"),
            "{entry}"
        );
        assert!(desktop_entry(Path::new("/a\nb")).is_none());
        assert!(entry_enabled(&entry));
        assert!(!entry_enabled(&format!("{entry}Hidden=true\n")));
    }
}
