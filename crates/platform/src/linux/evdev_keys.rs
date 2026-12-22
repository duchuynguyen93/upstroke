//! Keyboards under `/dev/input`, opened read-only and never grabbed. Key codes go to the caller
//! and nowhere else.

use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};

use evdev::{Device, EventSummary};
use upstroke_sound::Key;

use super::{Listener, OnKey, poll};
use crate::linuxlogic::{Held, hid, is_keyboard};
use crate::{ListenError, RawKey};

const DIR: &str = "/dev/input";

struct Keyboard {
    path: PathBuf,
    device: Device,
    held: Held,
}

fn event_nodes() -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(DIR)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with("event"))
        .map(|e| e.path())
}

/// `None` when this user may not read it, or it is not a keyboard. Not logged: this runs every
/// second while permission is missing.
fn open(path: &Path) -> Option<Device> {
    // Opened here because `Device::open` asks for write access first.
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
        .ok()?;
    let device = Device::from_fd(OwnedFd::from(file)).ok()?;
    let keys = device.supported_keys()?;
    is_keyboard(|code| keys.contains(evdev::KeyCode(code))).then_some(device)
}

pub fn available() -> bool {
    event_nodes().any(|path| open(&path).is_some())
}

fn scan(keyboards: &mut Vec<Keyboard>) {
    for path in event_nodes() {
        if keyboards.iter().any(|k| k.path == path) {
            continue;
        }
        if let Some(device) = open(&path) {
            keyboards.push(Keyboard {
                path,
                device,
                held: Held::default(),
            });
        }
    }
}

/// Reports plugged keyboards: a new node, and udev giving us access to it a moment later.
fn watch() -> std::io::Result<File> {
    // SAFETY: plain system call with valid flags.
    let fd = unsafe { libc::inotify_init1(libc::IN_NONBLOCK | libc::IN_CLOEXEC) };
    if fd < 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: `fd` was just created and nothing else owns it.
    let file = unsafe { File::from_raw_fd(fd) };
    let mask = libc::IN_CREATE | libc::IN_ATTRIB;
    // SAFETY: a valid inotify descriptor and a NUL-terminated path.
    let added = unsafe { libc::inotify_add_watch(file.as_raw_fd(), c"/dev/input".as_ptr(), mask) };
    if added < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(file)
}

fn send(on_key: &mut OnKey, code: u16, down: bool) {
    if let Some(usage) = hid(code) {
        // Event times are not on the engine's clock: the caller stamps them.
        on_key(RawKey {
            key: Key(usage),
            down,
            at_ns: None,
        });
    }
}

/// Read what is waiting; `false` once the device is gone.
fn read(keyboard: &mut Keyboard, on_key: &mut OnKey) -> bool {
    match keyboard.device.fetch_events() {
        Ok(events) => {
            for event in events {
                // 1 is down, 0 is up, 2 is auto-repeat.
                if let EventSummary::Key(_, code, value @ (0 | 1)) = event.destructure()
                    && let Some(down) = keyboard.held.set(code.0, value == 1)
                {
                    send(on_key, code.0, down);
                }
            }
            true
        }
        Err(e) => e.kind() == std::io::ErrorKind::WouldBlock,
    }
}

fn run(stop: UnixStream, mut watcher: Option<File>, mut on_key: OnKey) {
    let mut keyboards = Vec::new();
    scan(&mut keyboards);
    loop {
        let watched = watcher.as_ref().map_or(-1, AsRawFd::as_raw_fd);
        let mut fds = vec![stop.as_raw_fd(), watched];
        fds.extend(keyboards.iter().map(|k| k.device.as_raw_fd()));
        let ready = match poll::wait(&fds) {
            Ok(ready) => ready,
            Err(e) => {
                log::warn!("the key listener stopped: {e}");
                return;
            }
        };
        if ready[0] {
            return;
        }
        let mut flags = ready[2..].iter();
        keyboards.retain_mut(|keyboard| {
            if !flags.next().is_some_and(|&r| r) || read(keyboard, &mut on_key) {
                return true;
            }
            // Unplugged: nothing will ever release its keys.
            for code in keyboard.held.take() {
                send(&mut on_key, code, false);
            }
            false
        });
        if ready[1]
            && let Some(file) = &mut watcher
        {
            // Only that something changed matters, so the events are thrown away.
            let mut buffer = [0; 4096];
            while file.read(&mut buffer).is_ok_and(|n| n > 0) {}
            scan(&mut keyboards);
        }
    }
}

pub fn listen(on_key: OnKey) -> Result<Listener, ListenError> {
    let watcher = watch()
        .map_err(|e| log::warn!("keyboards plugged in later will not be heard: {e}"))
        .ok();
    Listener::spawn(move |stop| run(stop, watcher, on_key))
}
