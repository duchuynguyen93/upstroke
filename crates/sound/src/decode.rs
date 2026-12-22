//! Audio file -> mono f32 (symphonia). Adapted from duchuynguyen93/timbre soundboard.rs (MIT).

use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;

/// A pack file longer than this is not a key sound collection.
const MAX_SECONDS: u64 = 600;

pub struct Audio {
    pub samples: Vec<f32>,
    pub rate: u32,
}

impl Audio {
    /// Samples between two times, clipped to the file.
    pub fn slice_ms(&self, start: f64, end: f64) -> &[f32] {
        let at = |ms: f64| {
            let i = (ms.max(0.0) * f64::from(self.rate) / 1000.0) as usize;
            i.min(self.samples.len())
        };
        let (a, b) = (at(start), at(end));
        self.samples.get(a..b).unwrap_or(&[])
    }
}

pub fn decode(source: Box<dyn MediaSource>, ext: Option<&str>) -> Result<Audio, String> {
    let mut hint = Hint::new();
    if let Some(e) = ext {
        hint.with_extension(e);
    }
    let stream = MediaSourceStream::new(source, Default::default());
    let mut format = symphonia::default::get_probe()
        .probe(
            &hint,
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )
        .map_err(|e| e.to_string())?;
    let track = format
        .default_track(TrackType::Audio)
        .ok_or("no audio track")?;
    let track_id = track.id;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .ok_or("no audio codec")?;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(|e| e.to_string())?;
    let (mut samples, mut scratch, mut rate) = (Vec::new(), Vec::new(), 0u32);
    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            // Some containers report the end as an I/O error.
            Ok(None) | Err(SymError::IoError(_)) => break,
            Err(e) => return Err(e.to_string()),
        };
        if packet.track_id != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(buf) => {
                rate = buf.spec().rate();
                let channels = buf.spec().channels().count().max(1);
                buf.copy_to_vec_interleaved::<f32>(&mut scratch);
                samples.extend(scratch.chunks_exact(channels).map(|f| {
                    let v = f.iter().sum::<f32>() / channels as f32;
                    if v.is_finite() { v } else { 0.0 }
                }));
                if samples.len() as u64 > u64::from(rate) * MAX_SECONDS {
                    return Err("file is too long".into());
                }
            }
            // A single damaged packet: keep the rest.
            Err(SymError::DecodeError(_)) => {}
            Err(_) => break,
        }
    }
    if samples.is_empty() || rate == 0 {
        return Err("no sound in the file".into());
    }
    Ok(Audio { samples, rate })
}
