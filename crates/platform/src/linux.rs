//! Linux implementations. Keys are read from evdev, which works on Wayland and X11 alike but
//! needs the `input` group; without it, a real X11 session can use XInput2 instead.

mod evdev_keys;
mod poll;
mod xinput;

use std::io::Write;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::thread::JoinHandle;

pub use crate::instance::Instance;
use crate::{ListenError, OutputFacts, RawKey, instance, linuxlogic};

type OnKey = Box<dyn FnMut(RawKey) + Send>;

/// Running listener thread; dropping it wakes and joins the thread.
pub struct Listener {
    stop: UnixStream,
    thread: Option<JoinHandle<()>>,
}

impl Listener {
    /// `run` returns once its argument becomes readable.
    fn spawn(run: impl FnOnce(UnixStream) + Send + 'static) -> Result<Self, ListenError> {
        let failed = |e: std::io::Error| ListenError::Failed(e.to_string());
        let (stop, stopped) = UnixStream::pair().map_err(failed)?;
        let thread = std::thread::Builder::new()
            .name("upstroke-keys".into())
            .spawn(move || run(stopped))
            .map_err(failed)?;
        Ok(Self {
            stop,
            thread: Some(thread),
        })
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // A thread that already ended has closed its end; joining it is still right.
        if let Err(e) = self.stop.write_all(&[0]) {
            log::debug!("the key listener had already stopped: {e}");
        }
        if let Some(thread) = self.thread.take()
            && thread.join().is_err()
        {
            log::warn!("the key listener panicked");
        }
    }
}

fn x11_session() -> bool {
    linuxlogic::x11_session(std::env::var("XDG_SESSION_TYPE").ok().as_deref())
}

pub fn listen(on_key: OnKey) -> Result<Listener, ListenError> {
    if evdev_keys::available() {
        evdev_keys::listen(on_key)
    } else if x11_session() {
        xinput::listen(on_key)
    } else {
        Err(ListenError::NotAllowed)
    }
}

pub fn can_listen() -> bool {
    evdev_keys::available() || (x11_session() && xinput::available())
}

/// Linux has no prompt and no settings page: the app shows the command and the person runs it.
pub fn request_listen() {}

pub fn open_listen_settings() {}

pub fn secure_input_active() -> bool {
    false
}

/// Whether an ALSA capture stream is running, which is also how PipeWire and PulseAudio record.
/// Bluetooth microphones have no ALSA device and are not seen.
pub fn microphone_in_use() -> bool {
    let entries = |dir: PathBuf, prefix: &'static str, suffix: &'static str| {
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter(move |e| {
                let name = e.file_name();
                let name = name.to_string_lossy();
                name.starts_with(prefix) && name.ends_with(suffix)
            })
            .map(|e| e.path())
    };
    entries(PathBuf::from("/proc/asound"), "card", "")
        .flat_map(|card| entries(card, "pcm", "c"))
        .flat_map(|pcm| entries(pcm, "sub", ""))
        .any(|sub| {
            std::fs::read_to_string(sub.join("status")).is_ok_and(|s| linuxlogic::recording(&s))
        })
}

pub fn output_facts(_uid: Option<&str>) -> OutputFacts {
    OutputFacts::default()
}

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

fn autostart_file() -> Option<PathBuf> {
    let config = env_dir("XDG_CONFIG_HOME").or_else(|| Some(env_dir("HOME")?.join(".config")))?;
    Some(config.join("autostart/com.akitostudio.upstroke.desktop"))
}

pub fn autostart_enabled() -> bool {
    autostart_file()
        .and_then(|file| std::fs::read_to_string(file).ok())
        .is_some_and(|entry| linuxlogic::entry_enabled(&entry))
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let file = autostart_file().ok_or("no configuration folder")?;
    let failed = |e: std::io::Error| e.to_string();
    if !on {
        return match std::fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(failed(e)),
            _ => Ok(()),
        };
    }
    let program = linuxlogic::program(
        std::env::current_exe().map_err(failed)?,
        env_dir("APPIMAGE"),
        env_dir("APPDIR"),
    );
    let entry = linuxlogic::desktop_entry(&program).ok_or("the program path cannot be used")?;
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(failed)?;
    }
    std::fs::write(file, entry).map_err(failed)
}

pub fn set_dock_visible(_visible: bool) {}

/// Any copy may start at login.
pub fn bundled() -> bool {
    true
}

pub fn claim_instance() -> Option<Instance> {
    instance::claim(env_dir("XDG_RUNTIME_DIR").as_deref())
}
