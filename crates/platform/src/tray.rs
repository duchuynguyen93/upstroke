//! Tray (menu bar) icon and menu. Real on Windows and macOS through `tray-icon`, on Linux through
//! `ksni`, a stand-in elsewhere. Create it on the main thread; the app reads events with [`Tray::poll`] and supplies
//! every visible string ([`TrayLabels`]).
//!
//! Adapted from duchuynguyen93/timbre `crates/platform/src/tray.rs` (MIT, same author).

#[cfg(any(windows, target_os = "macos"))]
mod native;
#[cfg(any(windows, target_os = "macos"))]
pub use native::Tray;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::Tray;

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod unported;
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub use unported::Tray;

#[cfg(not(target_os = "linux"))]
impl Tray {
    /// Whether the icon is on screen right now. Only a Linux desktop can lack a tray.
    pub fn visible(&self) -> bool {
        true
    }
}

#[derive(Debug, thiserror::Error)]
pub enum TrayError {
    #[error("the tray is not supported on this system")]
    Unsupported,
    #[error("cannot create the tray icon: {0}")]
    Create(String),
}

/// Strings of the tray menu.
#[derive(Clone, Debug)]
pub struct TrayLabels {
    pub tooltip: String,
    /// Checked item that turns the sounds on and off.
    pub enabled: String,
    /// Title of the preset submenu.
    pub sounds: String,
    pub open: String,
    pub quit: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    ToggleEnabled,
    /// A preset was picked; carries its id.
    Sound(String),
    Open,
    Quit,
}
