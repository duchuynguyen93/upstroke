//! `tray-icon` implementation.
//!
//! Adapted from duchuynguyen93/timbre `crates/platform/src/tray/native.rs` (MIT, same author).

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder, TrayIconEvent};

use super::{TrayError, TrayEvent, TrayLabels};

const ID_ENABLED: &str = "enabled";
const ID_OPEN: &str = "open";
const ID_QUIT: &str = "quit";
const ID_SOUND_PREFIX: &str = "sound:";

pub struct Tray {
    icon: TrayIcon,
    enabled: CheckMenuItem,
    sounds: Submenu,
    open: MenuItem,
    quit: MenuItem,
    /// Preset id and its item.
    presets: Vec<(String, CheckMenuItem)>,
}

/// Decode the embedded 8 bit PNG icon.
fn decode_png(bytes: &[u8]) -> Result<(Vec<u8>, u32, u32), String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("image too large")?];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        other => return Err(format!("unsupported colour type {other:?}")),
    };
    Ok((rgba, info.width, info.height))
}

fn make_icon(png_bytes: &[u8]) -> Result<Icon, TrayError> {
    let (rgba, width, height) = decode_png(png_bytes).map_err(TrayError::Create)?;
    // Scale 2: a 36 px image drawn at 18 pt stays sharp on Retina; Windows ignores it.
    Icon::from_rgba_with_scale(rgba, width, height, 2.0)
        .map_err(|e| TrayError::Create(e.to_string()))
}

impl Tray {
    /// Create the icon and menu. Call on the main thread.
    pub fn new(
        icon_png: &[u8],
        labels: &TrayLabels,
        presets: &[(String, String)],
        selected: &str,
    ) -> Result<Self, TrayError> {
        let err = |e: tray_icon::menu::Error| TrayError::Create(e.to_string());
        let enabled = CheckMenuItem::with_id(ID_ENABLED, &labels.enabled, true, true, None);
        let sounds = Submenu::new(&labels.sounds, true);
        let open = MenuItem::with_id(ID_OPEN, &labels.open, true, None);
        let quit = MenuItem::with_id(ID_QUIT, &labels.quit, true, None);

        let menu = Menu::new();
        menu.append(&enabled).map_err(err)?;
        menu.append(&sounds).map_err(err)?;
        menu.append(&PredefinedMenuItem::separator()).map_err(err)?;
        menu.append(&open).map_err(err)?;
        menu.append(&quit).map_err(err)?;

        let image = make_icon(icon_png)?;
        let builder = TrayIconBuilder::new();
        // A template image follows the light or dark menu bar.
        #[cfg(target_os = "macos")]
        let builder = builder.with_icon_templated(image);
        #[cfg(not(target_os = "macos"))]
        let builder = builder.with_icon(image);
        let icon = builder
            .with_tooltip(&labels.tooltip)
            .with_menu(Box::new(menu))
            // macOS opens the menu on a left click; on Windows that click opens the window.
            .with_menu_on_left_click(cfg!(target_os = "macos"))
            .build()
            .map_err(|e| TrayError::Create(e.to_string()))?;
        let mut tray = Self {
            icon,
            enabled,
            sounds,
            open,
            quit,
            presets: Vec::new(),
        };
        tray.set_presets(presets, selected);
        Ok(tray)
    }

    pub fn set_labels(&self, labels: &TrayLabels) {
        self.enabled.set_text(&labels.enabled);
        self.sounds.set_text(&labels.sounds);
        self.open.set_text(&labels.open);
        self.quit.set_text(&labels.quit);
        if let Err(e) = self.icon.set_tooltip(Some(&labels.tooltip)) {
            log::warn!("cannot set the tray tooltip: {e}");
        }
    }

    /// Sync the check mark (a click flips it by itself; the app sets the real state).
    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.set_checked(enabled);
    }

    /// Replace the preset submenu. Ids and names.
    pub fn set_presets(&mut self, presets: &[(String, String)], selected: &str) {
        for (_, item) in self.presets.drain(..) {
            if let Err(e) = self.sounds.remove(&item) {
                log::warn!("cannot remove a tray item: {e}");
            }
        }
        for (id, name) in presets {
            let item = CheckMenuItem::with_id(
                format!("{ID_SOUND_PREFIX}{id}"),
                name,
                true,
                id == selected,
                None,
            );
            match self.sounds.append(&item) {
                Ok(()) => self.presets.push((id.clone(), item)),
                Err(e) => log::warn!("cannot add a tray item: {e}"),
            }
        }
    }

    /// Menu and icon events since the last poll.
    pub fn poll(&self) -> Vec<TrayEvent> {
        let mut out = Vec::new();
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            match event.id.0.as_str() {
                ID_ENABLED => out.push(TrayEvent::ToggleEnabled),
                ID_OPEN => out.push(TrayEvent::Open),
                ID_QUIT => out.push(TrayEvent::Quit),
                other => {
                    if let Some(picked) = other.strip_prefix(ID_SOUND_PREFIX) {
                        // The click flipped that one item; keep it a radio group.
                        for (id, item) in &self.presets {
                            item.set_checked(id == picked);
                        }
                        out.push(TrayEvent::Sound(picked.to_owned()));
                    }
                }
            }
        }
        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            #[cfg(windows)]
            if let TrayIconEvent::Click {
                button: tray_icon::MouseButton::Left,
                button_state: tray_icon::MouseButtonState::Up,
                ..
            } = event
            {
                out.push(TrayEvent::Open);
            }
            // Drained on macOS too, so the queue does not grow.
            #[cfg(not(windows))]
            drop(event);
        }
        out
    }
}
