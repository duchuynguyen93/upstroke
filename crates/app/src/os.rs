//! Menu bar, login item and Dock: the part of the platform crate this app adds on top of keys.
//! One file so the app does not depend on where these live.

pub use upstroke_platform::{
    Tray, TrayEvent, TrayLabels, autostart_enabled, bundled, set_autostart, set_dock_visible,
};
