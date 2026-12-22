//! Bundled resources: Lucide icons (ISC, see assets/icons/LICENSE-LUCIDE.txt), the Inter font
//! (OFL, see assets/fonts/OFL-Inter.txt), then gpui-kit's default bundle as a fallback.
//! Copied from duchuynguyen93/assay assets.rs (MIT).

use std::borrow::Cow;

use gpui_kit::{App, AssetSource, Result, SharedString};

macro_rules! icons {
    ($($name:literal),* $(,)?) => {
        const ICONS: &[(&str, &[u8])] = &[
            $((concat!("icons/", $name, ".svg"),
               include_bytes!(concat!("../assets/icons/", $name, ".svg")).as_slice())),*
        ];
    };
}

icons!(
    "check",
    "folder-plus",
    "info",
    "pencil",
    "play",
    "square",
    "trash-2",
    "triangle-alert",
    "x",
);

/// Tray icon. macOS: a template (black with alpha). Windows draws it as it is, and black would
/// vanish on a dark taskbar, so it gets the coloured app icon.
pub const TRAY_ICON_PNG: &[u8] = if cfg!(windows) {
    include_bytes!("../assets/icon/tray-windows.png")
} else {
    include_bytes!("../assets/icon/tray.png")
};

/// Main font (Inter, OFL).
const FONTS: [(&str, &[u8]); 1] = [("Inter", include_bytes!("../assets/fonts/Inter.ttf"))];

/// Register the bundled font; on failure GPUI falls back to the system font.
pub fn load_fonts(cx: &mut App) {
    for (name, bytes) in FONTS {
        if let Err(e) = cx.text_system().add_fonts(vec![Cow::Borrowed(bytes)]) {
            log::warn!("could not load font {name}: {e}");
        }
    }
}

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some((_, data)) = ICONS.iter().find(|(p, _)| *p == path) {
            return Ok(Some(Cow::Borrowed(data)));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut out: Vec<SharedString> = ICONS
            .iter()
            .filter(|(p, _)| p.starts_with(path))
            .map(|(p, _)| SharedString::from(*p))
            .collect();
        out.extend(gpui_kit::assets::Assets.list(path)?);
        Ok(out)
    }
}
