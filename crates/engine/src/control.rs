//! The control thread: it owns the stream and decides when to rebuild, sleep and wake.

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering, fence};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread::JoinHandle;
use std::time::Duration;

use cpal::traits::StreamTrait;
use parking_lot::Mutex;
use upstroke_sound::{Bank, Mix};

use crate::audio::{AudioCore, ControlEnds, Shared};
use crate::queue::KeySender;
use crate::stream::{self, Flags};
use crate::{Config, OutputDevice, State, now_ns};

const TICK: Duration = Duration::from_millis(250);
/// Also the tick while asleep.
const POLL_NS: u64 = 1_000_000_000;
/// A stream that was played but has not called back by then is dead.
const WAKE_NS: u64 = 500_000_000;
/// Same for a running stream that stops calling back (system sleep).
const STALL_NS: u64 = 2_000_000_000;
const BACKOFF_MIN_NS: u64 = 500_000_000;
const BACKOFF_MAX_NS: u64 = 5_000_000_000;
const RECENT: usize = 64;

pub(crate) enum Command {
    Config(Config),
    Bank(Arc<Bank>),
    Mix(Mix),
    /// A key arrived while `asleep` was set.
    Wake,
    Quit,
}

pub(crate) struct Parts {
    pub commands: mpsc::SyncSender<Command>,
    pub shared: Arc<Shared>,
    pub thread: Option<JoinHandle<()>>,
    pub listener: KeySender,
    pub window: KeySender,
}

pub(crate) fn spawn(config: Config, bank: Arc<Bank>, mix: Mix, volume: f32) -> Parts {
    let (commands, inbox) = mpsc::sync_channel(256);
    let shared = Arc::new(Shared::default());
    shared.set_volume(volume);
    let asleep = Arc::new(AtomicBool::new(false));
    let (listener_tx, listener_rx) = rtrb::RingBuffer::new(256);
    let (window_tx, window_rx) = rtrb::RingBuffer::new(64);
    let (core, ends) = AudioCore::new(
        listener_rx,
        window_rx,
        Arc::clone(&bank),
        mix,
        Arc::clone(&shared),
    );
    let listener = KeySender::new(listener_tx, Arc::clone(&asleep), commands.clone());
    let window = KeySender::new(window_tx, Arc::clone(&asleep), commands.clone());

    let thread_shared = Arc::clone(&shared);
    let spawned = std::thread::Builder::new()
        .name("upstroke-audio".into())
        .spawn(move || {
            // The stream may be `!Send`, so everything that holds it is created on this thread.
            Control {
                core: Arc::new(Mutex::new(core)),
                ends,
                shared: thread_shared,
                asleep,
                config,
                output: None,
                phase: Phase::Running,
                bank,
                bank_pending: false,
                mix_pending: None,
                recent: VecDeque::with_capacity(RECENT),
                backoff: BACKOFF_MIN_NS,
                floor: now_ns(),
                next_poll: 0,
            }
            .run(&inbox);
        });
    let thread = match spawned {
        Ok(handle) => Some(handle),
        Err(e) => {
            shared.status.lock().state = State::Failed(e.to_string());
            None
        }
    };
    Parts {
        commands,
        shared,
        thread,
        listener,
        window,
    }
}

struct Output {
    stream: cpal::Stream,
    info: OutputDevice,
    sample_rate: u32,
    flags: Arc<Flags>,
    built_at: u64,
    /// Callback count last seen and when it last changed.
    seen: (u64, u64),
    /// Set after a wake: the count to leave behind, and by when.
    wake: Option<(u64, u64)>,
}

enum Phase {
    Running,
    Sleeping,
    Failed { retry_at: u64 },
}

struct Control {
    core: Arc<Mutex<AudioCore>>,
    ends: ControlEnds,
    shared: Arc<Shared>,
    asleep: Arc<AtomicBool>,
    config: Config,
    output: Option<Output>,
    phase: Phase,
    /// The newest bank, kept even while its rate does not match.
    bank: Arc<Bank>,
    bank_pending: bool,
    mix_pending: Option<Mix>,
    recent: VecDeque<u32>,
    backoff: u64,
    /// Idle time never counts from before this.
    floor: u64,
    next_poll: u64,
}

impl Control {
    fn run(mut self, inbox: &mpsc::Receiver<Command>) {
        self.rebuild();
        loop {
            match inbox.recv_timeout(self.timeout()) {
                Ok(Command::Quit) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(command) => self.handle(command),
                Err(RecvTimeoutError::Timeout) => {}
            }
            self.tick();
        }
        // Stop the callbacks before the core and its banks go away.
        self.output = None;
    }

    fn timeout(&self) -> Duration {
        let now = now_ns();
        let until = |at: u64| Duration::from_nanos(at.saturating_sub(now));
        match self.phase {
            Phase::Sleeping => Duration::from_nanos(POLL_NS),
            Phase::Failed { retry_at } => until(retry_at).min(TICK),
            Phase::Running => match self.output.as_ref().and_then(|o| o.wake) {
                Some((_, deadline)) => until(deadline).min(TICK),
                None => TICK,
            },
        }
    }

    fn handle(&mut self, command: Command) {
        match command {
            Command::Config(config) => {
                let rebuild = config.output != self.config.output
                    || config.buffer_frames != self.config.buffer_frames;
                let never_sleep = config.idle_sleep.is_none();
                self.config = config;
                if rebuild {
                    self.backoff = BACKOFF_MIN_NS;
                    self.rebuild();
                }
                if never_sleep {
                    self.wake();
                }
            }
            Command::Bank(bank) => {
                self.bank = bank;
                self.bank_pending = true;
            }
            Command::Mix(mix) => self.mix_pending = Some(mix),
            Command::Wake => self.wake(),
            // Handled by `run`.
            Command::Quit => {}
        }
    }

    fn tick(&mut self) {
        self.collect();
        self.flush();
        let now = now_ns();
        if let Phase::Failed { retry_at } = self.phase {
            if now >= retry_at {
                self.rebuild();
            }
            return;
        }
        self.check_errors(now);
        if now >= self.next_poll {
            self.next_poll = now + POLL_NS;
            self.check_device();
        }
        match self.phase {
            Phase::Running => {
                self.check_alive(now);
                self.maybe_sleep(now);
            }
            // A wake signal can only be lost when the command channel was full.
            Phase::Sleeping => {
                if self.core.lock().has_queued_keys() {
                    self.wake();
                }
            }
            Phase::Failed { .. } => {}
        }
    }

    /// Drop retired banks and fold new latency samples into the status.
    fn collect(&mut self) {
        while self.ends.garbage.pop().is_ok() {}
        let mut changed = false;
        while let Ok(micros) = self.ends.pickups.pop() {
            if self.recent.len() == RECENT {
                self.recent.pop_front();
            }
            self.recent.push_back(micros);
            changed = true;
        }
        if changed {
            let (median, max) = summarize(self.recent.iter().copied());
            let mut status = self.shared.status.lock();
            status.pickup_ms = median;
            status.pickup_max_ms = max;
        }
    }

    fn flush(&mut self) {
        if let Some(mix) = self.mix_pending
            && self.ends.mixes.push(mix).is_ok()
        {
            self.mix_pending = None;
        }
        let matches = self
            .output
            .as_ref()
            .is_some_and(|o| o.sample_rate == self.bank.sample_rate);
        if self.bank_pending && matches && self.ends.banks.push(Arc::clone(&self.bank)).is_ok() {
            self.bank_pending = false;
        }
    }

    fn check_errors(&mut self, now: u64) {
        let Some(output) = &self.output else { return };
        let notices = output.flags.notices.swap(0, Ordering::Relaxed);
        if notices & stream::NOTICE_REALTIME_DENIED != 0 {
            log::warn!("the audio thread was refused real-time scheduling");
        }
        if notices & stream::NOTICE_DEVICE_CHANGED != 0 {
            log::info!("the default output changed");
            self.next_poll = 0;
        }
        if notices & stream::NOTICE_OTHER != 0 {
            log::warn!("the audio stream reported an error");
        }
        if output.flags.invalid.load(Ordering::Relaxed) {
            // A stream that dies right after being built would otherwise be rebuilt in a loop.
            if now.saturating_sub(output.built_at) < POLL_NS {
                self.fail("the output stream stopped working".into());
            } else {
                self.rebuild();
            }
        }
    }

    /// The default device, its rate, or the chosen device's presence may have changed.
    fn check_device(&mut self) {
        let Some(output) = &self.output else { return };
        match stream::resolve(&self.config.output) {
            Ok(target) => {
                if target.info.id != output.info.id || target.sample_rate() != output.sample_rate {
                    self.rebuild();
                }
            }
            Err(e) => self.fail(e.to_string()),
        }
    }

    fn check_alive(&mut self, now: u64) {
        let count = self.shared.callbacks.load(Ordering::Relaxed);
        let Some(output) = &mut self.output else {
            return;
        };
        if count != output.seen.0 {
            output.seen = (count, now);
        }
        let dead = match output.wake {
            Some((before, _)) if count != before => {
                output.wake = None;
                false
            }
            Some((_, deadline)) => now >= deadline,
            None => now.saturating_sub(output.seen.1) >= STALL_NS,
        };
        if dead {
            log::warn!("the output stream stopped calling back");
            self.rebuild();
        }
    }

    /// Drop the current stream and open one for the current config. A sleeping engine stays
    /// asleep with an unstarted stream.
    fn rebuild(&mut self) {
        let sleeping = matches!(self.phase, Phase::Sleeping);
        self.output = None;
        let flags = Arc::new(Flags::default());
        let opened = stream::resolve(&self.config.output).and_then(|target| {
            // No stream exists, so nothing contends this lock.
            self.core.lock().set_stream_rate(target.sample_rate());
            let stream = stream::open(
                &target,
                self.config.buffer_frames,
                !sleeping,
                &self.core,
                &self.shared,
                &flags,
            )?;
            Ok((stream, target))
        });
        let (stream, target) = match opened {
            Ok(opened) => opened,
            Err(e) => {
                self.fail(e.to_string());
                return;
            }
        };
        let now = now_ns();
        let sample_rate = target.sample_rate();
        let requested = stream.buffer_size().unwrap_or(self.config.buffer_frames);
        self.output = Some(Output {
            stream,
            info: target.info.clone(),
            sample_rate,
            flags,
            built_at: now,
            seen: (self.shared.callbacks.load(Ordering::Relaxed), now),
            wake: None,
        });
        if !sleeping {
            self.phase = Phase::Running;
            self.asleep.store(false, Ordering::SeqCst);
        }
        self.backoff = BACKOFF_MIN_NS;
        self.floor = now;
        self.bank_pending = true;
        self.recent.clear();
        self.shared.frames.store(0, Ordering::Relaxed);
        {
            let mut status = self.shared.status.lock();
            status.state = if sleeping {
                State::Sleeping
            } else {
                State::Running
            };
            status.device = Some(target.info);
            status.sample_rate = sample_rate;
            status.buffer_frames = requested;
            status.pickup_ms = None;
            status.pickup_max_ms = None;
        }
        self.flush();
    }

    fn fail(&mut self, message: String) {
        log::warn!("audio output failed: {message}");
        self.output = None;
        self.asleep.store(false, Ordering::SeqCst);
        self.phase = Phase::Failed {
            retry_at: now_ns() + self.backoff,
        };
        self.backoff = (self.backoff * 2).min(BACKOFF_MAX_NS);
        self.shared.active.store(false, Ordering::Relaxed);
        self.shared.status.lock().state = State::Failed(message);
    }

    fn maybe_sleep(&mut self, now: u64) {
        let Some(idle) = self.config.idle_sleep else {
            return;
        };
        let Some(output) = &self.output else { return };
        let last = self.shared.last_event_ns.load(Ordering::Relaxed);
        let quiet = Duration::from_nanos(now.saturating_sub(last.max(self.floor)));
        if quiet < idle || output.wake.is_some() || self.shared.active.load(Ordering::Relaxed) {
            return;
        }
        // Flag first, then look for keys: see `KeySender::send`.
        self.asleep.store(true, Ordering::SeqCst);
        fence(Ordering::SeqCst);
        if let Err(e) = output.stream.pause() {
            log::warn!("cannot pause the output: {e}");
            self.asleep.store(false, Ordering::SeqCst);
            self.floor = now;
            return;
        }
        self.phase = Phase::Sleeping;
        // Paused, so the lock is free.
        if arrived_since(&self.core.lock(), &self.shared, last) {
            self.wake();
        } else {
            self.shared.status.lock().state = State::Sleeping;
        }
    }

    fn wake(&mut self) {
        if !matches!(self.phase, Phase::Sleeping) {
            return;
        }
        self.asleep.store(false, Ordering::SeqCst);
        self.phase = Phase::Running;
        let before = self.shared.callbacks.load(Ordering::Relaxed);
        let Some(output) = &mut self.output else {
            self.rebuild();
            return;
        };
        match output.stream.play() {
            Ok(()) => {
                let now = now_ns();
                output.wake = Some((before, now + WAKE_NS));
                output.seen = (before, now);
                self.floor = now;
                self.shared.status.lock().state = State::Running;
            }
            Err(e) => {
                log::warn!("cannot resume the output: {e}");
                self.rebuild();
            }
        }
    }
}

/// The second half of going to sleep, run after `asleep` is set and the stream is paused: did a
/// key come in since `last` was read?
fn arrived_since(core: &AudioCore, shared: &Shared, last: u64) -> bool {
    core.has_queued_keys() || shared.last_event_ns.load(Ordering::Relaxed) != last
}

/// Median and maximum of latencies in microseconds, as milliseconds.
fn summarize(samples: impl Iterator<Item = u32>) -> (Option<f32>, Option<f32>) {
    let mut sorted: Vec<u32> = samples.collect();
    sorted.sort_unstable();
    let ms = |micros: &u32| *micros as f32 / 1000.0;
    (sorted.get(sorted.len() / 2).map(ms), sorted.last().map(ms))
}

#[cfg(test)]
mod tests {
    use upstroke_sound::{Key, Sound};

    use super::*;
    use crate::KeyEvent;

    #[test]
    fn a_key_around_going_to_sleep_is_never_lost() {
        const EVENT: KeyEvent = KeyEvent {
            key: Key(4),
            down: true,
            at_ns: 0,
        };
        let shared = Arc::new(Shared::default());
        let asleep = Arc::new(AtomicBool::new(false));
        let (commands, inbox) = mpsc::sync_channel(4);
        let (queue, listener) = rtrb::RingBuffer::new(8);
        let (_window, window_rx) = rtrb::RingBuffer::new(8);
        let bank = Arc::new(Bank::build(&Sound::default(), 48_000).unwrap());
        let (mut core, _ends) = AudioCore::new(
            listener,
            window_rx,
            bank,
            Mix::default(),
            Arc::clone(&shared),
        );
        core.set_stream_rate(48_000);
        let mut keys = KeySender::new(queue, Arc::clone(&asleep), commands);
        assert!(!arrived_since(&core, &shared, 0));

        // Before the flag: no signal, so the re-check has to see it.
        keys.send(EVENT);
        asleep.store(true, Ordering::SeqCst);
        assert!(arrived_since(&core, &shared, 0));
        assert!(inbox.try_recv().is_err());

        // Picked up by a last callback between the idle decision and the pause.
        core.render(&mut [0.0; 64], 2, 7);
        assert!(arrived_since(&core, &shared, 0));
        assert!(!arrived_since(&core, &shared, 7));

        // After the flag: the sender signals.
        keys.send(EVENT);
        assert!(matches!(inbox.try_recv(), Ok(Command::Wake)));
    }

    #[test]
    fn median_and_max() {
        assert_eq!(summarize([].into_iter()), (None, None));
        assert_eq!(
            summarize([3000, 1000, 9000].into_iter()),
            (Some(3.0), Some(9.0))
        );
    }
}
