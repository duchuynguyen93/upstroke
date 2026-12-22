//! 15 silent seconds on the real device, a key every 80 ms, at three buffer sizes.
//!
//! `cargo run --release -p upstroke-engine --example soak`
#![allow(clippy::print_stdout, reason = "a command line report")]

use std::sync::Arc;
use std::time::{Duration, Instant};

use upstroke_engine::{Config, Engine, KeyEvent, OutputChoice, now_ns};
use upstroke_sound::{Bank, Key, Mix, Sound};

#[cfg(unix)]
fn cpu_seconds() -> f64 {
    // SAFETY: `rusage` is plain data, so all zeroes is a valid value.
    let mut usage: libc::rusage = unsafe { std::mem::zeroed() };
    // SAFETY: `usage` is valid for writes.
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &raw mut usage) };
    let seconds = |t: libc::timeval| t.tv_sec as f64 + t.tv_usec as f64 / 1e6;
    seconds(usage.ru_utime) + seconds(usage.ru_stime)
}

#[cfg(not(unix))]
fn cpu_seconds() -> f64 {
    f64::NAN
}

fn main() {
    env_logger::init();
    let bank = match Bank::build(&Sound::default(), 48_000) {
        Ok(bank) => Arc::new(bank),
        Err(e) => {
            println!("cannot build the bank: {e}");
            return;
        }
    };
    let config = |buffer_frames| Config {
        output: OutputChoice::SystemDefault,
        buffer_frames,
        idle_sleep: Some(Duration::from_secs(60)),
    };
    let (engine, mut keys, _window) = Engine::start(config(32), bank, Mix::default(), 0.0);
    for frames in [32, 128, 512] {
        engine.set_config(config(frames));
        std::thread::sleep(Duration::from_millis(300));
        let (cpu, started) = (cpu_seconds(), Instant::now());
        let xruns = engine.status().xruns;
        while started.elapsed() < Duration::from_secs(5) {
            for down in [true, false] {
                keys.send(KeyEvent {
                    key: Key(0x04),
                    down,
                    at_ns: now_ns(),
                });
                std::thread::sleep(Duration::from_millis(40));
            }
        }
        let used = (cpu_seconds() - cpu) / started.elapsed().as_secs_f64() * 100.0;
        let status = engine.status();
        println!(
            "buffer {frames}: cpu {used:.2} %, xruns {}\n  {status:?}",
            status.xruns - xruns
        );
    }
}
