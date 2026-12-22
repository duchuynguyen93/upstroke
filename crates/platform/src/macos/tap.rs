//! A listen-only event tap on its own thread and run loop.

use std::ffi::c_void;
use std::ptr::{self, NonNull};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Duration;

use objc2_core_foundation::{
    CFMachPort, CFRetained, CFRunLoop, kCFRunLoopCommonModes, kCFRunLoopDefaultMode,
};
use objc2_core_graphics::{
    CGEvent, CGEventField, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventTapProxy, CGEventType, CGPreflightListenEventAccess,
};
use upstroke_sound::Key;

use super::flags;
use crate::{ListenError, RawKey, keymap};

type OnKey = Box<dyn FnMut(RawKey) + Send>;

/// Owned by the listener thread; only its run loop calls back into it.
struct Context {
    on_key: OnKey,
    port: *const CFMachPort,
}

struct RunLoop(CFRetained<CFRunLoop>);

// SAFETY: the only calls made from another thread are `CFRunLoopStop` and `CFRunLoopWakeUp`,
// which CoreFoundation allows from any thread.
unsafe impl Send for RunLoop {}

pub struct Listener {
    stop: Arc<AtomicBool>,
    run_loop: RunLoop,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.stop.store(true, SeqCst);
        let Some(thread) = self.thread.take() else {
            return;
        };
        // A stop that arrives before the loop runs is lost, so repeat until the thread is done.
        while !thread.is_finished() {
            self.run_loop.0.stop();
            self.run_loop.0.wake_up();
            std::thread::sleep(Duration::from_millis(1));
        }
        if thread.join().is_err() {
            log::error!("the key listener thread panicked");
        }
    }
}

pub fn listen(on_key: OnKey) -> Result<Listener, ListenError> {
    if !CGPreflightListenEventAccess() {
        return Err(ListenError::NotAllowed);
    }
    let stop = Arc::new(AtomicBool::new(false));
    let (ready, started) = mpsc::sync_channel(1);
    let thread_stop = Arc::clone(&stop);
    let thread = std::thread::Builder::new()
        .name("upstroke-keys".into())
        .spawn(move || run(on_key, &thread_stop, &ready))
        .map_err(|e| ListenError::Failed(e.to_string()))?;
    match started.recv() {
        Ok(Ok(run_loop)) => Ok(Listener {
            stop,
            run_loop,
            thread: Some(thread),
        }),
        Ok(Err(e)) => Err(e),
        Err(_) => Err(ListenError::Failed("the listener thread died".into())),
    }
}

fn run(on_key: OnKey, stop: &AtomicBool, ready: &mpsc::SyncSender<Result<RunLoop, ListenError>>) {
    // SAFETY: changes only the QoS class of the current thread.
    let qos = unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE, 0)
    };
    if qos != 0 {
        log::warn!("the key listener runs without raised priority ({qos})");
    }
    let context = Box::into_raw(Box::new(Context {
        on_key,
        port: ptr::null(),
    }));
    serve(context, stop, ready);
    // SAFETY: `serve` has invalidated the tap, so nothing calls back any more.
    drop(unsafe { Box::from_raw(context) });
}

fn serve(
    context: *mut Context,
    stop: &AtomicBool,
    ready: &mpsc::SyncSender<Result<RunLoop, ListenError>>,
) {
    let mask = (1u64 << CGEventType::KeyDown.0)
        | (1u64 << CGEventType::KeyUp.0)
        | (1u64 << CGEventType::FlagsChanged.0);
    // SAFETY: the callback matches the expected signature and `context` outlives the tap.
    let tap = unsafe {
        CGEvent::tap_create(
            CGEventTapLocation::SessionEventTap,
            CGEventTapPlacement::HeadInsertEventTap,
            CGEventTapOptions::ListenOnly,
            mask,
            Some(on_event),
            context.cast(),
        )
    };
    let Some(tap) = tap else {
        let _ = ready.send(Err(ListenError::NotAllowed));
        return;
    };
    // SAFETY: the run loop is not running yet, so the callback cannot be using `context`.
    unsafe { (*context).port = &raw const *tap };
    let source = CFMachPort::new_run_loop_source(None, Some(&tap), 0);
    let (Some(source), Some(run_loop)) = (source, CFRunLoop::current()) else {
        let _ = ready.send(Err(ListenError::Failed("no run loop source".into())));
        tap.invalidate();
        return;
    };
    // SAFETY: constant provided by CoreFoundation.
    let common = unsafe { kCFRunLoopCommonModes };
    // SAFETY: constant provided by CoreFoundation.
    let default = unsafe { kCFRunLoopDefaultMode };
    run_loop.add_source(Some(&source), common);
    CGEvent::tap_enable(&tap, true);
    let _ = ready.send(Ok(RunLoop(run_loop.clone())));
    while !stop.load(SeqCst) {
        CFRunLoop::run_in_mode(default, 3600.0, false);
    }
    CGEvent::tap_enable(&tap, false);
    run_loop.remove_source(Some(&source), common);
    tap.invalidate();
}

unsafe extern "C-unwind" fn on_event(
    _: CGEventTapProxy,
    kind: CGEventType,
    event: NonNull<CGEvent>,
    user: *mut c_void,
) -> *mut CGEvent {
    // SAFETY: `user` is the `Context` of this thread, alive while the tap is.
    let context = unsafe { &mut *user.cast::<Context>() };
    if kind == CGEventType::TapDisabledByTimeout || kind == CGEventType::TapDisabledByUserInput {
        // SAFETY: null or the live tap port.
        if let Some(port) = unsafe { context.port.as_ref() } {
            CGEvent::tap_enable(port, true);
        }
        return event.as_ptr();
    }
    // SAFETY: a key event is valid for the duration of the callback.
    let e = unsafe { event.as_ref() };
    let field = |f| CGEvent::integer_value_field(Some(e), f);
    let code = u16::try_from(field(CGEventField::KeyboardEventKeycode)).ok();
    let Some((code, usage)) = code.and_then(|c| Some((c, keymap::mac(c)?))) else {
        return event.as_ptr();
    };
    let downs: &[bool] = if kind == CGEventType::FlagsChanged {
        flags::transitions(code, CGEvent::flags(Some(e)).0)
    } else if kind == CGEventType::KeyUp {
        &[false]
    } else if field(CGEventField::KeyboardEventAutorepeat) == 0 {
        &[true]
    } else {
        &[]
    };
    let at_ns = Some(CGEvent::timestamp(Some(e))).filter(|t| *t != 0);
    for &down in downs {
        (context.on_key)(RawKey {
            key: Key(usage),
            down,
            at_ns,
        });
    }
    event.as_ptr()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::print_stdout, reason = "the device test reports what it saw")]

    use std::time::Instant;

    use super::*;

    const F20: u16 = 90;

    fn now() -> u64 {
        unsafe extern "C" {
            fn clock_gettime_nsec_np(clock: u32) -> u64;
        }
        // SAFETY: plain clock read with a valid clock id (`CLOCK_UPTIME_RAW`).
        unsafe { clock_gettime_nsec_np(8) }
    }

    #[test]
    #[ignore = "posts synthetic F20 events; needs Input Monitoring and Accessibility"]
    fn synthetic_key_reaches_the_callback() {
        let (tx, rx) = mpsc::channel();
        let listener = crate::listen(move |key| {
            if key.key == Key(0x6F) {
                let _ = tx.send((key, now()));
            }
        })
        .expect("listener");
        std::thread::sleep(Duration::from_millis(200));
        for down in [true, false] {
            let event = CGEvent::new_keyboard_event(None, F20, down).expect("event");
            CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&event));
            let (key, received) = rx.recv_timeout(Duration::from_secs(2)).expect("delivered");
            assert_eq!(key.down, down);
            // The engine drops presses older than 150 ms, so the stamp must be on its clock.
            if let Some(at) = key.at_ns {
                assert!(
                    received.abs_diff(at) < 150_000_000,
                    "stamp {at}, now {received}"
                );
            }
            println!("down={down} stamped={}", key.at_ns.is_some());
        }
        let stopping = Instant::now();
        drop(listener);
        assert!(stopping.elapsed() < Duration::from_secs(1));
    }
}
