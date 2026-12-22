//! Contrast checks. Adapted from duchuynguyen93/assay theme.rs (MIT).

use super::*;

fn channel(c: u32) -> f64 {
    let v = f64::from(c) / 255.0;
    if v <= 0.03928 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn luminance(hex: u32) -> f64 {
    0.2126 * channel(hex >> 16 & 255)
        + 0.7152 * channel(hex >> 8 & 255)
        + 0.0722 * channel(hex & 255)
}

/// WCAG 2.x contrast ratio.
fn contrast(a: u32, b: u32) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

fn hex(name: &str, light: bool) -> u32 {
    let (_, d, l) = PALETTE.iter().find(|(n, _, _)| *n == name).expect(name);
    if light { *l } else { *d }
}

/// (text, surface) pairs that really occur in the UI, all needing 4.5:1.
fn pairs() -> Vec<(&'static str, &'static str)> {
    let mut v = Vec::new();
    for bg in ["frame", "panel", "control", "selected", "overlay"] {
        v.push(("text", bg));
        v.push(("text_muted", bg));
    }
    v.push(("text_muted", "cap_top"));
    for fg in ["ok", "warn", "danger"] {
        v.push((fg, "panel"));
    }
    v.push(("danger", "overlay"));
    // Stems: text on the panel, and panel-coloured legends on a lit key.
    for (name, _, _) in PALETTE {
        if name.starts_with("stem_") {
            v.push((name, "panel"));
        }
    }
    v
}

#[test]
fn text_pairs_meet_wcag_aa_in_both_palettes() {
    let mut bad = Vec::new();
    for light in [false, true] {
        for (fg, bg) in pairs() {
            let r = contrast(hex(fg, light), hex(bg, light));
            if r < 4.5 {
                bad.push(format!("light={light} {fg} on {bg}: {r:.2} < 4.5"));
            }
        }
    }
    assert!(bad.is_empty(), "low contrast:\n{}", bad.join("\n"));
}

#[test]
fn stem_glyphs_show_on_the_housing() {
    for (name, dark, _) in PALETTE.iter().filter(|p| p.0.starts_with("stem_")) {
        for light in [false, true] {
            assert!(contrast(*dark, hex("housing", light)) >= 3.0, "{name}");
        }
    }
}

#[test]
fn stems_are_distinct_and_found_by_id() {
    let stems: Vec<_> = PALETTE
        .iter()
        .filter(|p| p.0.starts_with("stem_"))
        .collect();
    for (i, a) in stems.iter().enumerate() {
        for b in &stems[i + 1..] {
            assert_ne!(a.1, b.1, "{} == {}", a.0, b.0);
            assert_ne!(a.2, b.2, "{} == {}", a.0, b.0);
        }
    }
    assert_eq!(stem_token("blue_click"), "stem_blue_click");
    assert_eq!(stem_token("cherrymx-black-abs"), "stem_black");
    assert_eq!(stem_token("topre"), "stem_purple");
    assert_eq!(stem_token("oreo"), "stem_grey");
}

#[test]
fn keyboard_fits_the_smallest_window() {
    let unit = key_unit(WINDOW_MIN_W, WINDOW_MIN_H, 15.0, 6.0);
    assert!(unit * 15.0 <= WINDOW_MIN_W - SIDEBAR_W);
    assert!(unit * 6.0 <= WINDOW_MIN_H * KEYBOARD_MAX_SHARE + 0.01);
}
