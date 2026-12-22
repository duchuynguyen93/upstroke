//! The producer side of the key queues and the wake-up of a sleeping stream.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering, fence};
use std::sync::mpsc::SyncSender;

use crate::KeyEvent;
use crate::control::Command;

/// Producer side of a key queue. Never blocks, never allocates; wakes a sleeping stream.
pub struct KeySender {
    queue: rtrb::Producer<KeyEvent>,
    asleep: Arc<AtomicBool>,
    commands: SyncSender<Command>,
}

impl KeySender {
    pub(crate) fn new(
        queue: rtrb::Producer<KeyEvent>,
        asleep: Arc<AtomicBool>,
        commands: SyncSender<Command>,
    ) -> Self {
        Self {
            queue,
            asleep,
            commands,
        }
    }

    pub fn send(&mut self, event: KeyEvent) {
        // A full queue means nothing has drained it for a long time: the event is stale anyway.
        let _ = self.queue.push(event);
        // `push` only releases. The fence pairs with the one in the control thread's sleep path, so
        // either it sees this event or we see `asleep`.
        fence(Ordering::SeqCst);
        if self.asleep.load(Ordering::SeqCst) {
            // A full channel means the control thread is busy, not blocked.
            let _ = self.commands.try_send(Command::Wake);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use upstroke_sound::Key;

    use super::*;

    const EVENT: KeyEvent = KeyEvent {
        key: Key(4),
        down: true,
        at_ns: 0,
    };

    #[test]
    fn wakes_only_while_asleep_and_promptly() {
        let (queue, mut read) = rtrb::RingBuffer::new(8);
        let asleep = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::sync_channel(4);
        let mut sender = KeySender::new(queue, Arc::clone(&asleep), tx);

        sender.send(EVENT);
        assert!(rx.try_recv().is_err(), "awake: no signal");
        assert!(read.pop().is_ok());

        asleep.store(true, Ordering::SeqCst);
        let waiter = std::thread::spawn(move || {
            let woken = rx.recv_timeout(Duration::from_secs(1));
            (matches!(woken, Ok(Command::Wake)), Instant::now())
        });
        std::thread::sleep(Duration::from_millis(20));
        let sent = Instant::now();
        sender.send(EVENT);
        let (woken, at) = waiter.join().unwrap();
        assert!(woken);
        assert!(at.duration_since(sent) < Duration::from_millis(100));
    }
}
