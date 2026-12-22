//! Audio output: a cpal stream owned by a control thread, fed by lock-free key queues.

use std::sync::Arc;
use std::time::Duration;

use upstroke_sound::{Bank, Key, Mix};

/// One key transition. `at_ns` is the hardware event time on the [`now_ns`] clock.
#[derive(Clone, Copy, Debug)]
pub struct KeyEvent {
    pub key: Key,
    pub down: bool,
    pub at_ns: u64,
}

/// Monotonic clock shared by key events and audio callbacks. macOS: `CLOCK_UPTIME_RAW` (the clock
/// of `CGEventGetTimestamp`); elsewhere nanoseconds since a process-wide `Instant`.
pub fn now_ns() -> u64 {
    todo_clock()
}

fn todo_clock() -> u64 {
    0
}

/// Producer side of a key queue. Never blocks, never allocates; wakes a sleeping stream.
pub struct KeySender {}

impl KeySender {
    pub fn send(&mut self, _event: KeyEvent) {}
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum OutputChoice {
    #[default]
    SystemDefault,
    /// cpal device id string. Falls back to the default while the device is missing.
    Device(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    pub output: OutputChoice,
    pub buffer_frames: u32,
    /// `None` = never sleep.
    pub idle_sleep: Option<Duration>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputDevice {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub enum State {
    #[default]
    Starting,
    Running,
    /// Paused by the idle timer; the next key wakes it.
    Sleeping,
    Failed(String),
}

/// Snapshot for the UI. All times in milliseconds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub state: State,
    pub device: Option<OutputDevice>,
    pub sample_rate: u32,
    /// Frames the device really delivers per callback.
    pub buffer_frames: u32,
    /// Key event time to pick-up in the audio callback, median of the last 64 presses.
    pub pickup_ms: Option<f32>,
    pub pickup_max_ms: Option<f32>,
    pub xruns: u64,
}

pub struct Engine {}

impl Engine {
    /// Spawns the control thread. The first sender is for the key listener, the second for clicks
    /// in the window (each queue has a single producer).
    pub fn start(_config: Config, _bank: Arc<Bank>, _mix: Mix, _volume: f32) -> (Self, KeySender, KeySender) {
        (Self {}, KeySender {}, KeySender {})
    }

    pub fn set_config(&self, _config: Config) {}
    /// A bank whose sample rate differs from the stream is ignored; see [`Status::sample_rate`].
    pub fn set_bank(&self, _bank: Arc<Bank>) {}
    pub fn set_mix(&self, _mix: Mix) {}
    pub fn set_volume(&self, _volume: f32) {}
    pub fn status(&self) -> Status {
        Status::default()
    }
}

/// Output devices for the picker.
pub fn output_devices() -> Vec<OutputDevice> {
    Vec::new()
}
