//! Latency spike: posts synthetic F20 key events, catches them with a listen-only event tap and
//! measures how long until the audio callback picks them up. Plays silence only.
#[cfg(not(target_os = "macos"))]
fn main() {}

#[cfg(target_os = "macos")]
fn main() {
    mac::run();
}

#[cfg(target_os = "macos")]
mod mac {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use objc2_core_foundation::{CFMachPort, CFRunLoop, kCFRunLoopCommonModes};
    use objc2_core_graphics::*;
    use std::ffi::c_void;
    use std::ptr::NonNull;
    use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
    use std::time::Duration;

    const KEY: u16 = 90; // F20: no app reacts to it

    fn now() -> u64 {
        // SAFETY: plain clock read.
        unsafe { clock_gettime_nsec_np(8) } // CLOCK_UPTIME_RAW
    }

    unsafe extern "C" {
        fn clock_gettime_nsec_np(clock: u32) -> u64;
    }

    static POSTED: AtomicU64 = AtomicU64::new(0);
    static STAMP: AtomicU64 = AtomicU64::new(0);

    type Tx = rtrb::Producer<(u64, u64)>;

    unsafe extern "C-unwind" fn on_event(
        _: CGEventTapProxy,
        ty: CGEventType,
        ev: NonNull<CGEvent>,
        user: *mut c_void,
    ) -> *mut CGEvent {
        // SAFETY: valid event for the duration of the callback.
        let e = unsafe { ev.as_ref() };
        if ty == CGEventType::KeyDown
            && CGEvent::integer_value_field(Some(e), CGEventField::KeyboardEventKeycode)
                == KEY as i64
        {
            STAMP.store(CGEvent::timestamp(Some(e)), Relaxed);
            // SAFETY: `user` is the leaked producer, used only by this thread.
            let tx = unsafe { &mut *(user as *mut Tx) };
            let _ = tx.push((POSTED.load(Relaxed), now()));
        }
        ev.as_ptr()
    }

    fn stats(name: &str, mut v: Vec<f64>) {
        v.sort_by(f64::total_cmp);
        if v.is_empty() {
            println!("  {name}: none");
            return;
        }
        let at = |q: f64| v[((v.len() - 1) as f64 * q) as usize];
        println!(
            "  {name}: p50 {:.2} p95 {:.2} max {:.2} ms (n={})",
            at(0.5),
            at(0.95),
            at(1.0),
            v.len()
        );
    }

    pub fn run() {
        println!("listen access: {}", CGPreflightListenEventAccess());
        let (mut tx_fwd, mut rx_tap) = rtrb::RingBuffer::<(u64, u64)>::new(64);
        let (tx_tap, mut rx_raw) = rtrb::RingBuffer::<(u64, u64)>::new(64);
        std::thread::spawn(move || {
            // SAFETY: sets the QoS of the current thread.
            unsafe {
                libc::pthread_set_qos_class_self_np(
                    libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE,
                    0,
                )
            };
            let user = Box::into_raw(Box::new(tx_tap)) as *mut c_void;
            // SAFETY: callback and user pointer live for the whole process.
            let tap = unsafe {
                CGEvent::tap_create(
                    CGEventTapLocation::SessionEventTap,
                    CGEventTapPlacement::HeadInsertEventTap,
                    CGEventTapOptions::ListenOnly,
                    1 << CGEventType::KeyDown.0,
                    Some(on_event),
                    user,
                )
            }
            .expect("tap refused");
            let src = CFMachPort::new_run_loop_source(None, Some(&tap), 0).expect("source");
            // SAFETY: constant provided by CoreFoundation.
            let mode = unsafe { kCFRunLoopCommonModes };
            CFRunLoop::current()
                .expect("loop")
                .add_source(Some(&src), mode);
            CGEvent::tap_enable(&tap, true);
            CFRunLoop::run();
        });
        std::thread::sleep(Duration::from_millis(300));
        let dev = cpal::default_host()
            .default_output_device()
            .expect("device");
        let cfg = dev.default_output_config().expect("config");
        println!(
            "{} {:?}",
            dev.id().map(|d| d.to_string()).unwrap_or_default(),
            cfg
        );
        for frames in [16u32, 32, 64, 128, 256, 512] {
            while rx_tap.pop().is_ok() {}
            let mut sc = cfg.config();
            sc.buffer_size = cpal::BufferSize::Fixed(frames);
            let ch = sc.channels as usize;
            let (mut otx, mut orx) = rtrb::RingBuffer::<(u64, u64, u64, u64, usize)>::new(256);
            let (mut etx, mut erx) = rtrb::RingBuffer::<(u64, u64)>::new(64);
            let xruns = std::sync::Arc::new(AtomicU64::new(0));
            let cbs = std::sync::Arc::new(AtomicU64::new(0));
            let (x2, c2) = (xruns.clone(), cbs.clone());
            let t_start = now();
            let first = std::sync::Arc::new(AtomicU64::new(0));
            let f2 = first.clone();
            let stream = dev
                .build_output_stream::<f32, _, _>(
                    sc,
                    move |out, info| {
                        let t = now();
                        if c2.fetch_add(1, Relaxed) == 0 {
                            f2.store(t, Relaxed);
                        }
                        out.fill(0.0);
                        let ts = info.timestamp();
                        let d = ts
                            .playback
                            .saturating_duration_since(ts.callback)
                            .as_nanos() as u64;
                        while let Ok((p, tap)) = erx.pop() {
                            let _ = otx.push((p, tap, t, d, out.len() / ch));
                        }
                    },
                    move |e| {
                        if e.kind() == cpal::ErrorKind::Xrun {
                            x2.fetch_add(1, Relaxed);
                        } else {
                            eprintln!("  stream: {e}");
                        }
                    },
                    None,
                )
                .expect("stream");
            stream.play().expect("play");
            std::thread::sleep(Duration::from_millis(400));
            let c0 = cbs.load(Relaxed);
            let w0 = now();
            for i in 0..60u64 {
                let e = CGEvent::new_keyboard_event(None, KEY, true).expect("event");
                POSTED.store(now(), Relaxed);
                CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&e));
                // Forward tap -> audio with a spin so the hop costs nothing measurable.
                let until = now() + 25_000_000 + (i * 137_311) % 5_000_000;
                while now() < until {
                    if let Ok(v) = rx_raw.pop() {
                        let _ = tx_fwd.push(v);
                        let _ = etx.push(v);
                    }
                    std::hint::spin_loop();
                }
            }
            let rate = (cbs.load(Relaxed) - c0) as f64 / ((now() - w0) as f64 / 1e9);
            let (mut a, mut b, mut o) = (vec![], vec![], vec![]);
            let mut got = 0;
            while let Ok((p, tap, cb, d, n)) = orx.pop() {
                a.push((tap - p) as f64 / 1e6);
                b.push(cb.saturating_sub(tap) as f64 / 1e6);
                o.push(d as f64 / 1e6);
                got = n;
            }
            println!(
                "buffer {frames} (got {got}), callbacks/s {rate:.0}, start {:.1} ms, xruns {}",
                (first.load(Relaxed) - t_start) as f64 / 1e6,
                xruns.load(Relaxed)
            );
            stats("post->tap   ", a);
            stats("tap->audio  ", b);
            stats("cb->playback", o);
        }
        println!(
            "event stamp vs clock: stamp={} now={}",
            STAMP.load(Relaxed),
            now()
        );
    }
}
