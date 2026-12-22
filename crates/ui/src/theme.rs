//! Design tokens by ROLE, not by value. The only place a colour, text size, radius or spacing
//! may be written as a literal (the app crate has a source check for it).
//!
//! Two palettes: dark (neutral graphite) and light (cool grey). Choose with [`apply`]. The accent
//! is the stem colour of the selected sound, see [`stem`].
//! Pattern copied from duchuynguyen93/assay theme.rs (MIT), recoloured.

use std::sync::atomic::{AtomicU8, Ordering};

use gpui_kit::{BoxShadow, Hsla, Pixels, Styled, point, px, rgb};

#[cfg(test)]
mod tests;

/// Main font family (bundled with the app).
pub const FONT: &str = "Inter";
/// Monospace for numbers: a font that ships with each OS.
pub const FONT_MONO: &str = if cfg!(target_os = "windows") {
    "Cascadia Mono"
} else if cfg!(target_os = "macos") {
    "Menlo"
} else {
    "DejaVu Sans Mono"
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheme {
    Dark,
    Light,
}

static SCHEME: AtomicU8 = AtomicU8::new(0);

/// Palette in use (read on every paint).
pub fn scheme() -> Scheme {
    if SCHEME.load(Ordering::Relaxed) == 1 {
        Scheme::Light
    } else {
        Scheme::Dark
    }
}

macro_rules! colors {
    ($($(#[$doc:meta])* $name:ident = $dark:literal / $light:literal),* $(,)?) => {
        $(
            $(#[$doc])*
            pub fn $name() -> Hsla {
                match scheme() {
                    Scheme::Dark => rgb($dark).into(),
                    Scheme::Light => rgb($light).into(),
                }
            }
        )*

        /// (token, dark, light) for every colour, for the contrast tests.
        pub const PALETTE: &[(&str, u32, u32)] = &[$((stringify!($name), $dark, $light),)*];
    };
}

colors! {
    // Surfaces.
    /// Window background and sidebar.
    frame = 0x141517 / 0xE4E6E9,
    /// Main content area.
    panel = 0x1B1C1F / 0xF1F2F4,
    /// Controls (buttons, segmented track).
    control = 0x25272B / 0xFFFFFF,
    hover = 0x2B2D32 / 0xDADDE2,
    pressed = 0x33363B / 0xCFD3D9,
    /// Selected row and segment.
    selected = 0x303338 / 0xFAFBFC,
    overlay = 0x222427 / 0xFFFFFF,
    veil = 0x08090A / 0x3A3D43,

    // Lines.
    line = 0x2C2E33 / 0xD0D3D9,
    line_strong = 0x45484F / 0xAEB3BB,

    // Text.
    text = 0xECEDEF / 0x1C1E21,
    text_muted = 0xA5A8AE / 0x4B5058,
    text_disabled = 0x62656B / 0x8F949C,

    // Keyboard.
    case = 0x0F1011 / 0xD3D6DB,
    cap_side = 0x2A2C30 / 0xFFFFFF,
    cap_top = 0x33363B / 0xF7F8F9,
    cap_shade = 0x08090A / 0xADB2BA,

    // Controls.
    thumb = 0xECEDEF / 0xFFFFFF,

    // Status. Always shown with a word, never colour alone.
    ok = 0x72CB8B / 0x17703C,
    warn = 0xE3A857 / 0x835000,
    danger = 0xF07A72 / 0xB3261E,

    // Switch housing behind the stem glyph, dark in both palettes.
    housing = 0x0B0C0D / 0x24262A,

    // Stem colours: one per preset id, plus the families of the recorded switches.
    stem_deep_thock = 0xB9A6F2 / 0x5B3FB5,
    stem_creamy = 0xE8D9A8 / 0x72560D,
    stem_raindrop = 0x7CC7F0 / 0x0E628F,
    stem_crisp_clack = 0xF09A8B / 0xA93724,
    stem_vintage_linear = 0xD3B58C / 0x775126,
    stem_soft_bump = 0xE0A36B / 0x8A4B12,
    stem_round_bump = 0xE9B949 / 0x775000,
    stem_blue_click = 0x78A9FF / 0x1F53BC,
    stem_heavy_click = 0x5FD0B8 / 0x0A6252,
    stem_buckling_spring = 0xC9CED6 / 0x4A5260,
    stem_rubber_dome = 0xEF9BC4 / 0x9E2A63,
    stem_quiet_office = 0x9CCB86 / 0x376720,
    stem_black = 0xB4B7BD / 0x33363B,
    stem_blue = 0x6FB1FF / 0x1A58A8,
    stem_brown = 0xCF9C74 / 0x74461F,
    stem_red = 0xFF8A80 / 0xA8231C,
    stem_purple = 0xC59CF5 / 0x6B2FB3,
    stem_grey = 0x9FB2C8 / 0x44586F,
}

/// Stem token name of a sound id: a preset has its own, anything else goes by the colour or
/// family named in it.
pub fn stem_token(id: &str) -> &'static str {
    let own = PALETTE
        .iter()
        .find(|(n, _, _)| n.strip_prefix("stem_") == Some(id));
    if let Some((name, _, _)) = own {
        return name;
    }
    for (word, token) in [
        ("black", "stem_black"),
        ("blue", "stem_blue"),
        ("brown", "stem_brown"),
        ("red", "stem_red"),
        ("topre", "stem_purple"),
        ("purple", "stem_purple"),
        ("crystal", "stem_purple"),
    ] {
        if id.split(['_', '-', ' ']).any(|part| part.ends_with(word)) {
            return token;
        }
    }
    "stem_grey"
}

fn lookup(token: &str) -> (u32, u32) {
    PALETTE
        .iter()
        .find(|(n, _, _)| *n == token)
        .map_or((0x9FB2C8, 0x44586F), |(_, d, l)| (*d, *l))
}

/// Accent of a sound, readable as text and fill on the current palette.
pub fn stem(id: &str) -> Hsla {
    let (dark, light) = lookup(stem_token(id));
    match scheme() {
        Scheme::Dark => rgb(dark).into(),
        Scheme::Light => rgb(light).into(),
    }
}

/// The bright variant, for drawing on the (always dark) switch housing.
pub fn stem_on_housing(id: &str) -> Hsla {
    rgb(lookup(stem_token(id)).0).into()
}

// Spacing.
pub const S2: Pixels = px(2.);
pub const S4: Pixels = px(4.);
pub const S6: Pixels = px(6.);
pub const S8: Pixels = px(8.);
pub const S12: Pixels = px(12.);
pub const S16: Pixels = px(16.);
pub const S20: Pixels = px(20.);
pub const S24: Pixels = px(24.);

// Control heights.
pub const H24: Pixels = px(24.);
pub const H28: Pixels = px(28.);
pub const H32: Pixels = px(32.);

// Radii.
pub const R4: Pixels = px(4.);
pub const R6: Pixels = px(6.);
pub const R8: Pixels = px(8.);
pub const R12: Pixels = px(12.);
pub const R_FULL: Pixels = px(999.);

// Icons and marks.
pub const ICON_S: Pixels = px(14.);
pub const ICON_M: Pixels = px(16.);
pub const DOT: Pixels = px(7.);
pub const ROW_MARK_W: Pixels = px(3.);
pub const STEM_BOX: Pixels = px(22.);
pub const STEM_ARM: Pixels = px(12.);
pub const STEM_BAR: Pixels = px(4.);

// Window layout.
pub const WINDOW_W: f32 = 1040.0;
pub const WINDOW_H: f32 = 700.0;
pub const WINDOW_MIN_W: f32 = 900.0;
pub const WINDOW_MIN_H: f32 = 620.0;
pub const SIDEBAR_W: f32 = 232.0;
/// Header row; on macOS it shares the title bar with the traffic lights.
pub const HEADER_H: Pixels = px(52.);
pub const TRAFFIC_X: Pixels = px(16.);
pub const TRAFFIC_Y: Pixels = px(18.);
pub const ROW_H: Pixels = px(44.);
pub const STATUS_H: Pixels = px(32.);
pub const BANNER_MIN_H: Pixels = px(56.);
pub const DIALOG_W: Pixels = px(360.);
pub const DIALOG_W_WIDE: Pixels = px(620.);
pub const LICENCES_H: Pixels = px(340.);
/// Width of the value column of a slider row.
pub const VALUE_W: Pixels = px(64.);
/// Width of the tab bar.
pub const TABS_W: Pixels = px(380.);

// Keyboard.
pub const CASE_PAD: f32 = 10.0;
/// Gap between two caps.
pub const CAP_GAP: f32 = 3.0;
/// Side of the cap left and right of the top face.
pub const CAP_SIDE: f32 = 3.0;
pub const CAP_SIDE_TOP: f32 = 2.0;
pub const CAP_SIDE_BOTTOM: f32 = 6.0;
/// How far a pressed cap sinks.
pub const CAP_SINK: f32 = 2.0;
/// Largest share of the window height the keyboard may take.
pub const KEYBOARD_MAX_SHARE: f32 = 0.43;

/// Width of one key unit for a keyboard of `cols` x `rows` units in a window of the given size.
pub fn key_unit(window_w: f32, window_h: f32, cols: f32, rows: f32) -> f32 {
    let avail = window_w - SIDEBAR_W - 2.0 * (f32::from(S20) + CASE_PAD);
    (avail / cols)
        .min(window_h * KEYBOARD_MAX_SHARE / rows)
        .max(1.0)
}

/// Text roles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Name of the selected sound.
    Title,
    Body,
    /// Secondary text.
    Caption,
    /// Group heading in lists.
    Section,
    /// Numbers.
    Mono,
    /// Legend on a key cap.
    Legend,
}

/// `.text_role(Role::Body)` sets size, weight, colour and font in one go.
pub trait StyledExt: Styled + Sized {
    fn text_role(self, role: Role) -> Self {
        use gpui_kit::{FontWeight, SharedString};
        match role {
            Role::Title => self
                .text_size(px(17.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(text()),
            Role::Body => self.text_size(px(13.)).text_color(text()),
            Role::Caption => self.text_size(px(12.)).text_color(text_muted()),
            Role::Section => self
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(text_muted()),
            Role::Mono => self
                .text_size(px(12.))
                .font_family(SharedString::from(FONT_MONO))
                .text_color(text_muted()),
            Role::Legend => self.text_size(px(11.)).text_color(text_muted()),
        }
    }
}

impl<T: Styled + Sized> StyledExt for T {}

/// Shadow of a floating surface.
pub fn elev_float() -> Vec<BoxShadow> {
    let alpha = match scheme() {
        Scheme::Dark => 0.55,
        Scheme::Light => 0.25,
    };
    vec![BoxShadow {
        color: Hsla {
            h: 0.0,
            s: 0.0,
            l: 0.0,
            a: alpha,
        },
        offset: point(px(0.), px(8.)),
        blur_radius: px(24.),
        spread_radius: px(0.),
        inset: false,
    }]
}

/// Pick the palette and map gpui-component's theme (input, tooltip, scrollbar) onto the tokens.
/// Call again on every light/dark change; views that `notify` afterwards paint the new colours.
pub fn apply(cx: &mut gpui_kit::App, scheme: Scheme) {
    use gpui_kit::component::theme::{Theme, ThemeMode};

    SCHEME.store(u8::from(scheme == Scheme::Light), Ordering::Relaxed);
    Theme::change(
        match scheme {
            Scheme::Dark => ThemeMode::Dark,
            Scheme::Light => ThemeMode::Light,
        },
        None,
        cx,
    );
    Theme::update(cx, |t| {
        t.background = panel();
        t.foreground = text();
        t.muted_foreground = text_muted();
        t.border = line();
        t.input = line_strong();
        t.popover = overlay();
        t.popover_foreground = text();
        t.secondary = hover();
        t.muted = hover();
        t.primary = text_muted();
        t.ring = line_strong();
        t.font_family = FONT.into();
    });
}
