//! Stand-ins for systems without an implementation.

use crate::{ListenError, OutputFacts, RawKey};

pub struct Listener;

pub fn listen(_on_key: Box<dyn FnMut(RawKey) + Send>) -> Result<Listener, ListenError> {
    Err(ListenError::Unsupported)
}

pub fn can_listen() -> bool {
    false
}

pub fn request_listen() {}

pub fn open_listen_settings() {}

pub fn secure_input_active() -> bool {
    false
}

pub fn microphone_in_use() -> bool {
    false
}

pub fn output_facts(_uid: Option<&str>) -> OutputFacts {
    OutputFacts::default()
}

pub fn autostart_enabled() -> bool {
    false
}

pub fn set_autostart(_on: bool) -> Result<(), String> {
    Err("Open at login is not supported on this system yet".into())
}

pub fn set_dock_visible(_visible: bool) {}

pub fn bundled() -> bool {
    false
}

/// The system already keeps one copy of an app (or it is not handled here).
pub struct Instance;

impl Instance {
    pub fn show_requested(&self) -> bool {
        false
    }
}

pub fn claim_instance() -> Option<Instance> {
    Some(Instance)
}
