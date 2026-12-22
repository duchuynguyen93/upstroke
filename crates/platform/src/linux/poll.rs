//! `poll(2)` over a handful of descriptors.

use std::os::fd::RawFd;

/// Wait until one of `fds` has something to say (data, hang-up or error); one flag per entry.
pub fn wait(fds: &[RawFd]) -> std::io::Result<Vec<bool>> {
    let mut list: Vec<libc::pollfd> = fds
        .iter()
        .map(|&fd| libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        })
        .collect();
    loop {
        // SAFETY: the pointer and length describe `list`, which outlives the call.
        let n = unsafe { libc::poll(list.as_mut_ptr(), list.len() as libc::nfds_t, -1) };
        if n >= 0 {
            return Ok(list.iter().map(|p| p.revents != 0).collect());
        }
        let error = std::io::Error::last_os_error();
        if error.kind() != std::io::ErrorKind::Interrupted {
            return Err(error);
        }
    }
}
