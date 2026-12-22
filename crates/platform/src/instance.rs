//! One running copy per user session, over a Unix socket in the runtime directory. The socket
//! carries one word, "show", and nothing else.

#![allow(dead_code, reason = "only the Linux code uses these outside tests")]

use std::fs::{File, OpenOptions, Permissions, TryLockError};
use std::io::{Read, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::time::Duration;

const SHOW: &[u8] = b"show";

#[derive(Default)]
pub struct Instance {
    listener: Option<UnixListener>,
    /// Held for as long as this copy owns the socket.
    _lock: Option<File>,
}

/// `None` when another copy owns `dir`: it has been asked to show its window. Without a usable
/// directory nothing is checked.
pub fn claim(dir: Option<&Path>) -> Option<Instance> {
    let Some(dir) = dir else {
        return Some(Instance::default());
    };
    let socket = dir.join("upstroke.sock");
    let lock = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(dir.join("upstroke.lock"));
    let lock = match lock {
        Ok(lock) => lock,
        Err(e) => {
            log::warn!("cannot check for a running copy: {e}");
            return Some(Instance::default());
        }
    };
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            ask_to_show(&socket);
            return None;
        }
        Err(TryLockError::Error(e)) => {
            log::warn!("cannot check for a running copy: {e}");
            return Some(Instance::default());
        }
    }
    let listener = listen(&socket)
        .map_err(|e| log::warn!("a second start cannot reach this copy: {e}"))
        .ok();
    Some(Instance {
        listener,
        _lock: Some(lock),
    })
}

fn listen(socket: &Path) -> std::io::Result<UnixListener> {
    // Left behind by a copy that did not quit cleanly; the lock says nobody uses it.
    match std::fs::remove_file(socket) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let listener = UnixListener::bind(socket)?;
    std::fs::set_permissions(socket, Permissions::from_mode(0o600))?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}

fn ask_to_show(socket: &Path) {
    // The first copy may hold the lock and not be listening yet.
    for _ in 0..10 {
        if let Ok(mut stream) = UnixStream::connect(socket) {
            if let Err(e) = stream.write_all(SHOW) {
                log::warn!("cannot reach the running copy: {e}");
            }
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    log::warn!("another copy is running but does not answer");
}

impl Instance {
    /// Whether a second start has asked for the window since the last call. Does not wait.
    pub fn show_requested(&self) -> bool {
        let Some(listener) = &self.listener else {
            return false;
        };
        let mut show = false;
        for _ in 0..8 {
            let Ok((stream, _)) = listener.accept() else {
                break;
            };
            show |= says_show(stream);
        }
        show
    }
}

fn says_show(stream: UnixStream) -> bool {
    if stream.set_nonblocking(false).is_err() {
        return false;
    }
    // macOS refuses a timeout once the other end has closed, and then the read cannot block.
    if let Err(e) = stream.set_read_timeout(Some(Duration::from_millis(50)))
        && e.kind() != std::io::ErrorKind::InvalidInput
    {
        return false;
    }
    let mut word = Vec::new();
    stream.take(5).read_to_end(&mut word).is_ok() && word == SHOW
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_claim_asks_the_first_to_show() {
        let dir = tempdir("claim");
        let first = claim(Some(&dir)).unwrap();
        assert!(!first.show_requested());
        let mode = std::fs::metadata(dir.join("upstroke.sock"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        assert!(claim(Some(&dir)).is_none());
        assert!(first.show_requested());
        assert!(!first.show_requested());

        let mut other = UnixStream::connect(dir.join("upstroke.sock")).unwrap();
        other.write_all(b"quit").unwrap();
        drop(other);
        assert!(!first.show_requested());

        // The socket file stays behind; the next copy takes it over.
        drop(first);
        assert!(claim(Some(&dir)).is_some());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn no_directory_means_no_check() {
        assert!(!claim(None).unwrap().show_requested());
    }

    /// Short, because a socket path has a small length limit.
    fn tempdir(name: &str) -> std::path::PathBuf {
        let dir = Path::new("/tmp").join(format!("ups-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
