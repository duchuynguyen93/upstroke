//! Device lookup and stream construction. The callbacks built here follow the real-time rules.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, ErrorKind, FromSample, SampleFormat, SizedSample, SupportedBufferSize};
use parking_lot::Mutex;

use crate::audio::{AudioCore, Shared};
use crate::{OutputChoice, OutputDevice, now_ns};

/// Largest block converted in one go for non-f32 devices; longer callbacks render in chunks.
const SCRATCH_FRAMES: usize = 8192;

pub(crate) const NOTICE_REALTIME_DENIED: u32 = 1;
pub(crate) const NOTICE_DEVICE_CHANGED: u32 = 2;
pub(crate) const NOTICE_OTHER: u32 = 4;

/// Set by one stream's error callback, read by the control thread.
#[derive(Default)]
pub(crate) struct Flags {
    pub invalid: AtomicBool,
    pub notices: AtomicU32,
}

/// The device a stream should be on right now.
pub(crate) struct Target {
    device: cpal::Device,
    pub info: OutputDevice,
    config: cpal::SupportedStreamConfig,
}

impl Target {
    pub fn sample_rate(&self) -> u32 {
        self.config.sample_rate()
    }
}

fn describe(device: &cpal::Device) -> Result<OutputDevice, cpal::Error> {
    Ok(OutputDevice {
        id: device.id()?.to_string(),
        name: device.description()?.name().to_owned(),
    })
}

/// Output devices for the picker.
pub fn output_devices() -> Vec<OutputDevice> {
    match cpal::default_host().output_devices() {
        Ok(devices) => devices.filter_map(|d| describe(&d).ok()).collect(),
        Err(e) => {
            log::warn!("cannot list output devices: {e}");
            Vec::new()
        }
    }
}

/// The chosen device, or the default while it is missing.
pub(crate) fn resolve(choice: &OutputChoice) -> Result<Target, cpal::Error> {
    let host = cpal::default_host();
    let chosen = match choice {
        OutputChoice::SystemDefault => None,
        OutputChoice::Device(id) => id.parse().ok().and_then(|id| host.device_by_id(&id)),
    };
    let device = chosen
        .or_else(|| host.default_output_device())
        .ok_or_else(|| cpal::Error::new(ErrorKind::DeviceNotAvailable))?;
    let info = describe(&device)?;
    let config = device.default_output_config()?;
    Ok(Target {
        device,
        info,
        config,
    })
}

fn buffer_size(wanted: u32, supported: &SupportedBufferSize) -> BufferSize {
    match supported {
        SupportedBufferSize::Range { min, max } => BufferSize::Fixed(wanted.max(*min).min(*max)),
        SupportedBufferSize::Unknown => BufferSize::Default,
    }
}

/// Sizes to try, best first, ending with the system's own. ALSA devices can refuse a size inside
/// the range they advertise, so with `step_up` the next ones up are tried before giving up.
fn buffer_sizes(wanted: u32, supported: &SupportedBufferSize, step_up: bool) -> Vec<BufferSize> {
    /// Beyond this the system's own size is as good.
    const STEP_LIMIT: u32 = 1024;
    let mut sizes = vec![buffer_size(wanted, supported)];
    if step_up
        && let SupportedBufferSize::Range { max, .. } = supported
        && let Some(&BufferSize::Fixed(first)) = sizes.first()
    {
        let mut next = first.saturating_mul(2);
        while next > 0 && next <= STEP_LIMIT.min(*max) {
            sizes.push(BufferSize::Fixed(next));
            next = next.saturating_mul(2);
        }
    }
    if sizes.first() != Some(&BufferSize::Default) {
        sizes.push(BufferSize::Default);
    }
    sizes
}

/// Build (and with `play`, start) a stream, with a larger buffer size if the wanted one fails.
pub(crate) fn open(
    target: &Target,
    frames: u32,
    play: bool,
    core: &Arc<Mutex<AudioCore>>,
    shared: &Arc<Shared>,
    flags: &Arc<Flags>,
) -> Result<cpal::Stream, cpal::Error> {
    let attempt = |size| {
        let mut config = target.config.config();
        config.buffer_size = size;
        let stream = build(target, config, core, shared, flags)?;
        if play {
            stream.play()?;
        }
        Ok::<_, cpal::Error>(stream)
    };
    let mut sizes = buffer_sizes(
        frames,
        target.config.buffer_size(),
        cfg!(target_os = "linux"),
    )
    .into_iter();
    let mut result = attempt(sizes.next().unwrap_or(BufferSize::Default));
    for size in sizes {
        let Err(e) = &result else { break };
        log::warn!("buffer of {frames} frames refused, trying {size:?}: {e}");
        result = attempt(size);
    }
    result
}

fn build(
    target: &Target,
    config: cpal::StreamConfig,
    core: &Arc<Mutex<AudioCore>>,
    shared: &Arc<Shared>,
    flags: &Arc<Flags>,
) -> Result<cpal::Stream, cpal::Error> {
    macro_rules! converted {
        ($t:ty) => {
            build_converted::<$t>(&target.device, config, core, shared, flags)
        };
    }
    match target.config.sample_format() {
        SampleFormat::F32 => {
            let channels = usize::from(config.channels);
            let on_error = error_callback(shared, flags);
            let core = Arc::clone(core);
            let shared = Arc::clone(shared);
            target.device.build_output_stream::<f32, _, _>(
                config,
                move |out, _| {
                    count(&shared, out.len() / channels);
                    match core.try_lock() {
                        Some(mut core) => {
                            core.render(out, channels, now_ns());
                        }
                        None => out.fill(0.0),
                    }
                },
                on_error,
                None,
            )
        }
        SampleFormat::I8 => converted!(i8),
        SampleFormat::I16 => converted!(i16),
        SampleFormat::I24 => converted!(cpal::I24),
        SampleFormat::I32 => converted!(i32),
        SampleFormat::U8 => converted!(u8),
        SampleFormat::U16 => converted!(u16),
        SampleFormat::U32 => converted!(u32),
        SampleFormat::F64 => converted!(f64),
        _ => Err(cpal::Error::new(ErrorKind::UnsupportedConfig)),
    }
}

/// Runs on CoreAudio's threads, overloads even on the real-time one: atomics only.
fn error_callback(
    shared: &Arc<Shared>,
    flags: &Arc<Flags>,
) -> impl FnMut(cpal::Error) + Send + 'static {
    let shared = Arc::clone(shared);
    let flags = Arc::clone(flags);
    move |e| match e.kind() {
        ErrorKind::Xrun => {
            shared.xruns.fetch_add(1, Relaxed);
        }
        ErrorKind::DeviceNotAvailable | ErrorKind::StreamInvalidated => {
            flags.invalid.store(true, Relaxed);
        }
        kind => {
            let notice = match kind {
                ErrorKind::RealtimeDenied => NOTICE_REALTIME_DENIED,
                ErrorKind::DeviceChanged => NOTICE_DEVICE_CHANGED,
                _ => NOTICE_OTHER,
            };
            flags.notices.fetch_or(notice, Relaxed);
        }
    }
}

fn count(shared: &Shared, frames: usize) {
    shared
        .frames
        .store(u32::try_from(frames).unwrap_or(u32::MAX), Relaxed);
    shared.callbacks.fetch_add(1, Relaxed);
}

/// Render f32 in scratch-sized chunks and convert into the device's sample type.
fn render_converted<T: SizedSample + FromSample<f32>>(
    out: &mut [T],
    scratch: &mut [f32],
    channels: usize,
    mut render: impl FnMut(&mut [f32]),
) {
    let chunk = scratch.len() / channels * channels;
    if chunk == 0 {
        out.fill(T::EQUILIBRIUM);
        return;
    }
    for part in out.chunks_mut(chunk) {
        let block = &mut scratch[..part.len()];
        render(block);
        for (to, from) in part.iter_mut().zip(block) {
            *to = T::from_sample(from.clamp(-1.0, 1.0));
        }
    }
}

fn build_converted<T: SizedSample + FromSample<f32>>(
    device: &cpal::Device,
    config: cpal::StreamConfig,
    core: &Arc<Mutex<AudioCore>>,
    shared: &Arc<Shared>,
    flags: &Arc<Flags>,
) -> Result<cpal::Stream, cpal::Error> {
    let channels = usize::from(config.channels);
    let mut scratch = vec![0.0; SCRATCH_FRAMES * channels];
    let on_error = error_callback(shared, flags);
    let core = Arc::clone(core);
    let shared = Arc::clone(shared);
    device.build_output_stream::<T, _, _>(
        config,
        move |out, _| {
            count(&shared, out.len() / channels);
            let Some(mut core) = core.try_lock() else {
                out.fill(T::EQUILIBRIUM);
                return;
            };
            render_converted(out, &mut scratch, channels, |block| {
                core.render(block, channels, now_ns());
            });
        },
        on_error,
        None,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_in_chunks_without_growing() {
        let mut out = [7i16; 10];
        let mut scratch = [0.0; 4];
        let mut blocks = Vec::new();
        render_converted(&mut out, &mut scratch, 2, |block| {
            blocks.push(block.len());
            block.fill(2.0);
        });
        assert_eq!(blocks, [4, 4, 2]);
        assert_eq!(out, [i16::MAX; 10]);
    }

    #[test]
    fn refused_sizes_step_up_before_the_system_size() {
        use BufferSize::{Default, Fixed};
        let range = SupportedBufferSize::Range { min: 48, max: 300 };
        assert_eq!(
            buffer_sizes(32, &range, true),
            [Fixed(48), Fixed(96), Fixed(192), Default]
        );
        assert_eq!(buffer_sizes(32, &range, false), [Fixed(48), Default]);
        assert_eq!(
            buffer_sizes(32, &SupportedBufferSize::Unknown, true),
            [Default]
        );
    }

    #[test]
    fn clamps_the_buffer_into_the_supported_range() {
        let range = SupportedBufferSize::Range { min: 15, max: 4096 };
        assert_eq!(buffer_size(1, &range), BufferSize::Fixed(15));
        assert_eq!(buffer_size(9000, &range), BufferSize::Fixed(4096));
        assert_eq!(
            buffer_size(32, &SupportedBufferSize::Unknown),
            BufferSize::Default
        );
    }
}
