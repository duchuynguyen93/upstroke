//! Key-to-speaker latency from the engine's measurements and the device facts.

use upstroke_engine::Status;
use upstroke_platform::{OutputFacts, Transport};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Latency {
    pub pickup_ms: Option<f32>,
    pub buffer_ms: Option<f32>,
    pub hardware_ms: Option<f32>,
}

impl Latency {
    /// `None` until all three parts are known: a partial sum would read lower than it is.
    pub fn total_ms(&self) -> Option<f32> {
        Some(self.pickup_ms? + self.buffer_ms? + self.hardware_ms?)
    }

    /// The app's own share, for systems that do not tell the speaker's delay.
    pub fn app_ms(&self) -> Option<f32> {
        Some(self.pickup_ms? + self.buffer_ms?)
    }
}

pub fn latency(status: &Status, facts: &OutputFacts) -> Latency {
    let buffer_ms = (status.sample_rate > 0 && status.buffer_frames > 0)
        .then(|| status.buffer_frames as f32 * 1000.0 / status.sample_rate as f32);
    Latency {
        pickup_ms: status.pickup_ms,
        buffer_ms,
        hardware_ms: facts.hardware_ms,
    }
}

/// Outputs that add delay the app cannot measure away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warning {
    Wireless,
    Virtual,
}

pub fn warning(t: Transport) -> Option<Warning> {
    match t {
        Transport::Bluetooth | Transport::AirPlay => Some(Warning::Wireless),
        Transport::Virtual => Some(Warning::Virtual),
        Transport::BuiltIn | Transport::Wired | Transport::Unknown => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn total_needs_every_part() {
        let mut s = Status::default();
        let facts = OutputFacts {
            hardware_ms: Some(17.4),
            ..Default::default()
        };
        assert_eq!(latency(&s, &facts).buffer_ms, None);
        assert_eq!(latency(&s, &facts).total_ms(), None);
        s.sample_rate = 48_000;
        s.buffer_frames = 32;
        assert_eq!(latency(&s, &facts).total_ms(), None);
        s.pickup_ms = Some(0.5);
        let total = latency(&s, &facts).total_ms().unwrap();
        assert!((total - 18.567).abs() < 0.01, "{total}");
        assert_eq!(latency(&s, &OutputFacts::default()).total_ms(), None);
    }

    #[test]
    fn wireless_and_virtual_warn() {
        assert_eq!(warning(Transport::AirPlay), Some(Warning::Wireless));
        assert_eq!(warning(Transport::Virtual), Some(Warning::Virtual));
        assert_eq!(warning(Transport::BuiltIn), None);
    }
}
