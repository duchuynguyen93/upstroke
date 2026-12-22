//! Stand-in for systems without a tray.

use super::{TrayError, TrayEvent, TrayLabels};

pub struct Tray;

impl Tray {
    pub fn new(
        _icon_png: &[u8],
        _labels: &TrayLabels,
        _presets: &[(String, String)],
        _selected: &str,
    ) -> Result<Self, TrayError> {
        Err(TrayError::Unsupported)
    }

    pub fn set_labels(&self, _labels: &TrayLabels) {}

    pub fn set_enabled(&self, _enabled: bool) {}

    pub fn set_presets(&mut self, _presets: &[(String, String)], _selected: &str) {}

    pub fn poll(&self) -> Vec<TrayEvent> {
        Vec::new()
    }
}
