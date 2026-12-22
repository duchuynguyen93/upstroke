//! Every operating-system call that is not audio output, behind neutral types.

#[cfg(unix)]
mod instance;
mod keymap;
mod linuxlogic;
pub mod tray;
mod winlogic;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
use macos as sys;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
use windows as sys;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
use linux as sys;

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod unported;
#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
use unported as sys;

use upstroke_sound::Key;

pub use tray::{Tray, TrayError, TrayEvent, TrayLabels};

/// A key went down or up. Never carries characters. Auto-repeat is already filtered out.
#[derive(Clone, Copy, Debug)]
pub struct RawKey {
    pub key: Key,
    pub down: bool,
    /// Event time on the OS clock (macOS: `CGEventGetTimestamp`, i.e. `CLOCK_UPTIME_RAW` ns).
    /// `None` when the OS has none on that clock: the caller stamps it.
    pub at_ns: Option<u64>,
}

#[derive(Debug, thiserror::Error)]
pub enum ListenError {
    #[error("the system does not allow listening to keys yet")]
    NotAllowed,
    #[error("key listening is not supported on this system")]
    Unsupported,
    #[error("key listener failed: {0}")]
    Failed(String),
}

/// Running listener; dropping it stops the thread.
pub struct Listener {
    _inner: sys::Listener,
}

/// Start listening on a dedicated high-priority thread. `on_key` runs on that thread and must not block.
pub fn listen(on_key: impl FnMut(RawKey) + Send + 'static) -> Result<Listener, ListenError> {
    Ok(Listener {
        _inner: sys::listen(Box::new(on_key))?,
    })
}

/// Held by the running app for as long as it lives.
pub struct Instance {
    inner: sys::Instance,
}

impl Instance {
    /// Whether a second start has asked for the window since the last call (never on macOS).
    pub fn show_requested(&self) -> bool {
        self.inner.show_requested()
    }
}

/// `None` when another copy is already running and this one should exit. macOS does not
/// check: it never starts a second copy of an app bundle.
pub fn claim_instance() -> Option<Instance> {
    sys::claim_instance().map(|inner| Instance { inner })
}

/// May this process listen to keys (macOS Input Monitoring)?
pub fn can_listen() -> bool {
    sys::can_listen()
}
/// Show the system prompt (macOS shows it once).
pub fn request_listen() {
    sys::request_listen();
}
/// Open the settings page with the permission switch.
pub fn open_listen_settings() {
    sys::open_listen_settings();
}
/// A password field (or Terminal's secure entry) is hiding keys from every app.
pub fn secure_input_active() -> bool {
    sys::secure_input_active()
}
/// Is any app recording from the default microphone?
pub fn microphone_in_use() -> bool {
    sys::microphone_in_use()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Transport {
    BuiltIn,
    Wired,
    Bluetooth,
    AirPlay,
    /// Software device (mixers, meeting apps).
    Virtual,
    #[default]
    Unknown,
}

/// Facts about the default output device, or about the one with this CoreAudio UID.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OutputFacts {
    pub transport: Transport,
    /// Device latency + safety offset + stream latency, in ms: what no app can remove.
    pub hardware_ms: Option<f32>,
}

/// Accepts a bare UID or a cpal device id (`coreaudio:<uid>`).
pub fn output_facts(device_uid: Option<&str>) -> OutputFacts {
    sys::output_facts(device_uid.map(|id| id.strip_prefix("coreaudio:").unwrap_or(id)))
}

/// Whether the app starts at login.
pub fn autostart_enabled() -> bool {
    sys::autostart_enabled()
}

/// Start at login, or stop doing so. On macOS it fails outside an app bundle.
pub fn set_autostart(on: bool) -> Result<(), String> {
    sys::set_autostart(on)
}

/// Show or hide the Dock icon. Main thread only; does nothing outside macOS.
pub fn set_dock_visible(visible: bool) {
    sys::set_dock_visible(visible);
}

/// Whether this copy may start at login: an app bundle on macOS, any copy on Windows.
pub fn bundled() -> bool {
    sys::bundled()
}
