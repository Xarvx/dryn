// SPDX-License-Identifier: Zlib

//! Prototype M-1: streaming decode with `symphonia` and output with `cpal`.

use std::fs::File;
use std::path::Path;

use symphonia::core::audio::sample::Sample;
use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

/// A streaming decoder producing interleaved `f32` samples.
pub struct Decoder {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    /// Sample rate of the source.
    pub rate: u32,
    /// Channel count of the source.
    pub channels: usize,
    buf: Vec<f32>,
}

impl Decoder {
    /// Opens a file.
    ///
    /// # Errors
    ///
    /// Returns a message when the file cannot be opened or decoded.
    pub fn open(path: &Path) -> Result<Self, String> {
        let file = Box::new(File::open(path).map_err(|e| format!("{}: {e}", path.display()))?);
        let mss = MediaSourceStream::new(file, Default::default());
        let mut hint = Hint::new();
        if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
            hint.with_extension(ext);
        }
        let format = symphonia::default::get_probe()
            .probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())
            .map_err(|e| format!("probe: {e}"))?;
        let track = format.default_track(TrackType::Audio).ok_or("no audio track")?;
        let params = track
            .codec_params
            .as_ref()
            .and_then(|p| p.audio())
            .ok_or("no audio parameters")?;
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(params, &AudioDecoderOptions::default())
            .map_err(|e| format!("decoder: {e}"))?;
        let track_id = track.id;
        let rate = params.sample_rate.ok_or("unknown sample rate")?;
        let channels = params.channels.as_ref().map(|c| c.count()).ok_or("unknown channels")?;
        Ok(Self { format, decoder, track_id, rate, channels, buf: Vec::new() })
    }

    /// Decodes the next packet. `Ok(None)` at the end of the stream.
    ///
    /// # Errors
    ///
    /// Returns a message on a fatal decode error.
    pub fn next_chunk(&mut self) -> Result<Option<&[f32]>, String> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(p)) => p,
                Ok(None) => return Ok(None),
                Err(e) => return Err(format!("read: {e}")),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(audio) => {
                    self.buf.resize(audio.samples_interleaved(), f32::MID);
                    audio.copy_to_slice_interleaved(&mut self.buf);
                    return Ok(Some(&self.buf));
                }
                Err(Error::DecodeError(_)) => {}
                Err(e) => return Err(format!("decode: {e}")),
            }
        }
    }
}

/// Writes a 16-bit stereo WAV with a sine tone (test file).
///
/// # Errors
///
/// Returns an I/O error if the file cannot be written.
pub fn write_test_wav(path: &Path, seconds: u32, rate: u32, hz: f32) -> std::io::Result<()> {
    let frames = seconds * rate;
    let data_len = frames * 4;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for i in 0..frames {
        let s = (f32::sin(i as f32 * hz * std::f32::consts::TAU / rate as f32) * 0.1 * 32767.0) as i16;
        out.extend_from_slice(&s.to_le_bytes());
        out.extend_from_slice(&s.to_le_bytes());
    }
    std::fs::write(path, out)
}

/// Writes an MP3 made of silent MPEG-1 Layer III frames (44.1 kHz, 128 kbps, stereo). It is a valid stream
/// that decodes to silence; a real music file is needed to test decoding quality.
///
/// # Errors
///
/// Returns an I/O error if the file cannot be written.
pub fn write_silent_mp3(path: &Path, frames: usize) -> std::io::Result<()> {
    let mut frame = vec![0u8; 417];
    frame[..4].copy_from_slice(&[0xFF, 0xFB, 0x90, 0x00]);
    let mut out = Vec::with_capacity(frames * 417);
    for _ in 0..frames {
        out.extend_from_slice(&frame);
    }
    std::fs::write(path, out)
}
