//! Raw key events through XInput2, for X11 sessions without access to `/dev/input`.

use std::collections::HashMap;
use std::os::fd::AsRawFd;
use std::os::unix::net::UnixStream;

use upstroke_sound::Key;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xinput::{self, ConnectionExt as _};
use x11rb::rust_connection::RustConnection;

use super::{Listener, OnKey, poll};
use crate::linuxlogic::{Held, hid, x_keycode};
use crate::{ListenError, RawKey};

/// A connection that has XInput 2.1 or later, which reports raw events during other programs'
/// grabs too, and the root window of its screen.
fn connect() -> Result<(RustConnection, u32), String> {
    let (conn, screen) = RustConnection::connect(None).map_err(|e| e.to_string())?;
    let version = conn
        .xinput_xi_query_version(2, 2)
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?;
    if (version.major_version, version.minor_version) < (2, 1) {
        return Err("XInput 2.1 is not available".into());
    }
    let root = conn
        .setup()
        .roots
        .get(screen)
        .ok_or("the X server has no screen")?
        .root;
    Ok((conn, root))
}

pub fn available() -> bool {
    connect().is_ok()
}

fn run(stop: UnixStream, conn: &RustConnection, mut on_key: OnKey) -> Result<(), String> {
    // By physical device, so the same key on two keyboards counts twice.
    let mut held: HashMap<u16, Held> = HashMap::new();
    loop {
        while let Some(event) = conn.poll_for_event().map_err(|e| e.to_string())? {
            let (source, detail, down) = match event {
                Event::XinputRawKeyPress(e) => (e.sourceid, e.detail, true),
                Event::XinputRawKeyRelease(e) => (e.sourceid, e.detail, false),
                _ => continue,
            };
            let Some(code) = x_keycode(detail) else {
                continue;
            };
            // The set also drops auto-repeat.
            if held.entry(source).or_default().set(code, down).is_some()
                && let Some(usage) = hid(code)
            {
                on_key(RawKey {
                    key: Key(usage),
                    down,
                    at_ns: None,
                });
            }
        }
        let ready = poll::wait(&[stop.as_raw_fd(), conn.stream().as_raw_fd()])
            .map_err(|e| e.to_string())?;
        if ready[0] {
            return Ok(());
        }
    }
}

pub fn listen(on_key: OnKey) -> Result<Listener, ListenError> {
    let (conn, root) = connect().map_err(ListenError::Failed)?;
    let mask = xinput::EventMask {
        deviceid: xinput::Device::ALL_MASTER.into(),
        mask: vec![xinput::XIEventMask::RAW_KEY_PRESS | xinput::XIEventMask::RAW_KEY_RELEASE],
    };
    conn.xinput_xi_select_events(root, &[mask])
        .map_err(|e| ListenError::Failed(e.to_string()))?
        .check()
        .map_err(|e| ListenError::Failed(e.to_string()))?;
    Listener::spawn(move |stop| {
        if let Err(e) = run(stop, &conn, on_key) {
            log::warn!("the key listener stopped: {e}");
        }
    })
}
