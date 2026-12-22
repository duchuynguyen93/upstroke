//! Audio output: a cpal stream owned by a control thread, fed by lock-free key queues.

mod audio;
mod clock;
mod control;
mod queue;
mod stream;

use std::sync::Arc;
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Duration;

use upstroke_sound::{Bank, Key, Mix};

pub use clock::now_ns;
pub use queue::KeySender;
pub use stream::output_devices;

use audio::Shared;
use control::Command;

/// One key transition. `at_ns` is the hardware event time on the [`now_ns`] clock.
#[derive(Clone, Copy, Debug)]
pub struct KeyEvent {
    pub key: Key,
    pub down: bool,
    pub at_ns: u64,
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

pub struct Engine {
    commands: mpsc::SyncSender<Command>,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Engine {
    /// Spawns the control thread. The first sender is for the key listener, the second for clicks
    /// in the window (each queue has a single producer).
    pub fn start(
        config: Config,
        bank: Arc<Bank>,
        mix: Mix,
        volume: f32,
    ) -> (Self, KeySender, KeySender) {
        let parts = control::spawn(config, bank, mix, volume);
        let engine = Self {
            commands: parts.commands,
            shared: parts.shared,
            thread: parts.thread,
        };
        (engine, parts.listener, parts.window)
    }

    pub fn set_config(&self, config: Config) {
        self.command(Command::Config(config));
    }

    /// A bank whose sample rate differs from the stream is ignored; see [`Status::sample_rate`].
    pub fn set_bank(&self, bank: Arc<Bank>) {
        self.command(Command::Bank(bank));
    }

    pub fn set_mix(&self, mix: Mix) {
        self.command(Command::Mix(mix));
    }

    pub fn set_volume(&self, volume: f32) {
        self.shared.set_volume(volume);
    }

    pub fn status(&self) -> Status {
        self.shared.status()
    }

    fn command(&self, command: Command) {
        // Fails only when the control thread is gone; `status` already shows that.
        let _ = self.commands.send(command);
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        // The key senders keep the channel open, so the thread needs an explicit quit.
        self.command(Command::Quit);
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            log::error!("audio control thread panicked");
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::print_stdout, reason = "the device test reports its numbers")]

    use super::*;
    use upstroke_sound::Sound;

    #[test]
    #[ignore = "opens the real output device (silent)"]
    fn real_device_picks_up_keys() {
        let bank = Arc::new(Bank::build(&Sound::default(), 48_000).unwrap());
        let config = Config {
            output: OutputChoice::SystemDefault,
            buffer_frames: 128,
            idle_sleep: Some(Duration::from_millis(600)),
        };
        let (engine, mut keys, _window) = Engine::start(config, bank, Mix::default(), 0.0);
        let mut send = |down| {
            keys.send(KeyEvent {
                key: Key(0x04),
                down,
                at_ns: now_ns(),
            });
        };
        std::thread::sleep(Duration::from_millis(400));
        send(true);
        send(false);
        std::thread::sleep(Duration::from_millis(400));
        let running = engine.status();
        assert_eq!(running.state, State::Running, "{running:?}");
        assert!(running.pickup_ms.is_some(), "{running:?}");
        std::thread::sleep(Duration::from_millis(1200));
        assert_eq!(engine.status().state, State::Sleeping);
        send(true);
        // Latency samples reach the status on the control thread's next tick.
        std::thread::sleep(Duration::from_millis(400));
        let woken = engine.status();
        assert_eq!(woken.state, State::Running, "{woken:?}");
        // The waking key is younger than the stale limit, so it was picked up too.
        println!("running {running:?}\nwoken {woken:?}");
        assert!(woken.pickup_max_ms > running.pickup_max_ms, "{woken:?}");
    }
}
