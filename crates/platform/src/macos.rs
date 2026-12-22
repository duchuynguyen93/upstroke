//! macOS implementations.

mod audio;
mod flags;
mod system;
mod tap;

pub use audio::{microphone_in_use, output_facts};
pub use system::{
    autostart_enabled, bundled, can_listen, open_listen_settings, request_listen,
    secure_input_active, set_autostart, set_dock_visible,
};
pub use tap::{Listener, listen};
