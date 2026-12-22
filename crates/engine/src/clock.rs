//! The clock shared by key events and audio callbacks.

/// Monotonic clock shared by key events and audio callbacks. macOS: `CLOCK_UPTIME_RAW` (the clock
/// of `CGEventGetTimestamp`); elsewhere nanoseconds since a process-wide `Instant`.
#[cfg(target_os = "macos")]
pub fn now_ns() -> u64 {
    const CLOCK_UPTIME_RAW: u32 = 8;
    unsafe extern "C" {
        fn clock_gettime_nsec_np(clock: u32) -> u64;
    }
    // SAFETY: plain clock read with a valid clock id.
    unsafe { clock_gettime_nsec_np(CLOCK_UPTIME_RAW) }
}

/// Monotonic clock shared by key events and audio callbacks: nanoseconds since first use.
#[cfg(not(target_os = "macos"))]
pub fn now_ns() -> u64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    u64::try_from(
        START
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_nanos(),
    )
    .unwrap_or(u64::MAX)
}
