//! Symphonia-backed decoder for common compressed and lossless formats.

use std::{collections::VecDeque, io::Cursor};

use symphonia::core::{
    codecs::audio::AudioDecoderOptions,
    errors::Error as SymphoniaError,
    formats::{probe::Hint, FormatOptions, TrackType},
    io::MediaSourceStream,
    meta::MetadataOptions,
};

use crate::audio::{decoder::AudioDecoder, AudioError, AudioFrame};

/// Decoder backed by the Symphonia pure-Rust format and codec registry.
#[derive(Debug)]
pub struct SymphoniaDecoder {
    frames: VecDeque<AudioFrame>,
    sample_rate: u32,
    channels: u16,
}

impl SymphoniaDecoder {
    /// Decode an in-memory media file.
    ///
    /// # Errors
    ///
    /// Returns an error when the container or codec is unsupported or the
    /// media data is malformed.
    pub fn new(bytes: &[u8], extension: Option<&str>) -> Result<Self, AudioError> {
        let mut hint = Hint::new();
        if let Some(extension) = extension {
            hint.with_extension(extension);
        }
        let source = MediaSourceStream::new(Box::new(Cursor::new(bytes)), Default::default());
        let mut format = symphonia::default::get_probe()
            .probe(
                &hint,
                source,
                FormatOptions::default(),
                MetadataOptions::default(),
            )
            .map_err(|error| AudioError::Decode(error.to_string()))?;
        let track = format
            .default_track(TrackType::Audio)
            .ok_or_else(|| AudioError::Decode("media has no audio track".to_owned()))?;
        let track_id = track.id;
        let codec_params = track
            .codec_params
            .as_ref()
            .ok_or_else(|| AudioError::Decode("audio track has no codec parameters".to_owned()))?;
        let mut decoder = symphonia::default::get_codecs()
            .make_audio_decoder(
                codec_params.audio().unwrap(),
                &AudioDecoderOptions::default(),
            )
            .map_err(|error| AudioError::Decode(error.to_string()))?;

        let mut frames = VecDeque::new();
        let mut sample_rate = 48_000;
        let mut channels = 2;
        loop {
            let packet = match format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => break,
                Err(SymphoniaError::ResetRequired) => break,
                Err(error) => return Err(AudioError::Decode(error.to_string())),
            };
            if packet.track_id != track_id {
                continue;
            }
            let decoded = match decoder.decode(&packet) {
                Ok(decoded) => decoded,
                Err(SymphoniaError::DecodeError(_)) | Err(SymphoniaError::IoError(_)) => continue,
                Err(error) => return Err(AudioError::Decode(error.to_string())),
            };
            sample_rate = decoded.spec().rate();
            channels = decoded.spec().channels().count() as u16;
            let mut samples = vec![0.0_f32; decoded.samples_interleaved()];
            decoded.copy_to_slice_interleaved(&mut samples);
            if !samples.is_empty() {
                frames.push_back(AudioFrame::new(samples, sample_rate, channels));
            }
        }
        Ok(Self {
            frames,
            sample_rate,
            channels,
        })
    }

    /// Source sample rate.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Source channel count.
    #[must_use]
    pub fn channels(&self) -> u16 {
        self.channels
    }
}

impl AudioDecoder for SymphoniaDecoder {
    fn decode(&mut self) -> Result<Option<AudioFrame>, AudioError> {
        Ok(self.frames.pop_front())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_empty_media() {
        assert!(SymphoniaDecoder::new(&[], None).is_err());
    }
}
