//! Every operating-system call that is not audio output, behind neutral types.

use upstroke_sound::Key;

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
pub struct Listener {}

/// Start listening on a dedicated high-priority thread. `on_key` runs on that thread and must not block.
pub fn listen(_on_key: impl FnMut(RawKey) + Send + 'static) -> Result<Listener, ListenError> {
    Err(ListenError::Unsupported)
}

/// May this process listen to keys (macOS Input Monitoring)?
pub fn can_listen() -> bool {
    false
}
/// Show the system prompt (macOS shows it once).
pub fn request_listen() {}
/// Open the settings page with the permission switch.
pub fn open_listen_settings() {}
/// A password field (or Terminal's secure entry) is hiding keys from every app.
pub fn secure_input_active() -> bool {
    false
}
/// Is any app recording from the default microphone?
pub fn microphone_in_use() -> bool {
    false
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

pub fn output_facts(_device_uid: Option<&str>) -> OutputFacts {
    OutputFacts::default()
}
