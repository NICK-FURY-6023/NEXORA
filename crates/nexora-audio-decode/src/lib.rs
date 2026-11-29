use std::fs::File;
use std::path::Path;

use nexora_audio_types::{AudioCodec, AudioFormat};
use nexora_error::NexoraError;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

pub use nexora_error::NexoraResult;

/// The maximum number of interleaved samples returned in one decoder frame.
pub const MAX_FRAME_SAMPLES: usize = 4_096;

#[derive(Debug, Clone)]
pub struct DecodedAudio {
    pub format: AudioFormat,
    pub samples: Vec<f32>,
}

/// One bounded block of decoded PCM samples.
#[derive(Debug, Clone)]
pub struct AudioFrame {
    pub format: AudioFormat,
    pub samples: Vec<f32>,
}

impl AudioFrame {
    /// The number of decoded interleaved samples in this frame.
    pub fn len(&self) -> usize {
        self.samples.len()
    }

    /// Whether this frame carries no samples.
    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }
}

/// An incremental decoder for a local media file.
///
/// The decoder keeps the demuxer and codec state alive between calls. Each
/// call returns at most [`MAX_FRAME_SAMPLES`] interleaved samples, so memory
/// use does not grow with the length of the source file.
pub struct NexoraDecoder {
    format: Box<dyn symphonia::core::formats::FormatReader>,
    decoder: Box<dyn symphonia::core::codecs::audio::AudioDecoder>,
    track_id: u32,
    format_info: AudioFormat,
    pending: std::collections::VecDeque<f32>,
    finished: bool,
}

impl std::fmt::Debug for NexoraDecoder {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("NexoraDecoder")
            .field("format", &self.format_info)
            .field("pending_samples", &self.pending.len())
            .field("finished", &self.finished)
            .finish()
    }
}

impl NexoraDecoder {
    /// Opens a media file and prepares it for incremental decoding.
    pub fn open(path: &Path) -> NexoraResult<Self> {
        let file = File::open(path)
            .map_err(|error| NexoraError::io_with_source("cannot open media file", error))?;

        let mut hint = Hint::new();
        if let Some(extension) = path.extension().and_then(|value| value.to_str()) {
            hint.with_extension(extension);
        }

        let media_source = MediaSourceStream::new(Box::new(file), Default::default());
        let format = symphonia::default::get_probe()
            .probe(
                &hint,
                media_source,
                FormatOptions::default(),
                MetadataOptions::default(),
            )
            .map_err(|error| NexoraError::audio_with_source("format probe failed", error))?;

        let track = format
            .default_track(TrackType::Audio)
            .ok_or_else(|| NexoraError::audio("no default audio track found"))?;
        let audio_params = track
            .codec_params
            .as_ref()
            .and_then(|params| params.audio())
            .ok_or_else(|| NexoraError::audio("audio codec parameters missing"))?;
        let sample_rate = audio_params
            .sample_rate
            .ok_or_else(|| NexoraError::audio("sample rate is not set"))?;
        let channels = audio_params
            .channels
            .as_ref()
            .map(|value| value.count())
            .unwrap_or(1);
        if channels == 0 || channels > u16::MAX as usize {
            return Err(NexoraError::audio("unsupported channel count"));
        }

        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(audio_params, &AudioDecoderOptions::default())
            .map_err(|error| NexoraError::audio_with_source("decoder creation failed", error))?;

        Ok(Self {
            track_id: track.id,
            format,
            decoder,
            format_info: AudioFormat::new(sample_rate, channels as u16, codec_from_path(path)),
            pending: std::collections::VecDeque::with_capacity(MAX_FRAME_SAMPLES),
            finished: false,
        })
    }

    /// The format of the samples produced by this decoder.
    pub fn format(&self) -> AudioFormat {
        self.format_info.clone()
    }

    /// Reads the next bounded block of PCM samples.
    pub fn next_frame(&mut self) -> NexoraResult<Option<AudioFrame>> {
        if self.finished {
            return Ok(None);
        }

        while self.pending.len() < MAX_FRAME_SAMPLES {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => {
                    self.finished = true;
                    break;
                }
                Err(SymphoniaError::ResetRequired) => {
                    return Err(NexoraError::audio(
                        "the media format requires a reset that is not supported",
                    ));
                }
                Err(error) => {
                    return Err(NexoraError::audio_with_source("packet read failed", error));
                }
            };
            if packet.track_id != self.track_id {
                continue;
            }

            match self.decoder.decode(&packet) {
                Ok(audio_buffer) => {
                    let mut decoded = vec![0.0; audio_buffer.samples_interleaved()];
                    audio_buffer.copy_to_slice_interleaved(&mut decoded);
                    self.pending.extend(decoded);
                }
                Err(SymphoniaError::DecodeError(_)) | Err(SymphoniaError::IoError(_)) => continue,
                Err(error) => return Err(NexoraError::audio_with_source("decode failed", error)),
            }
        }

        if self.pending.is_empty() {
            return Ok(None);
        }

        let count = self.pending.len().min(MAX_FRAME_SAMPLES);
        let mut samples = Vec::with_capacity(count);
        for _ in 0..count {
            samples.push(
                self.pending
                    .pop_front()
                    .ok_or_else(|| NexoraError::audio("decoder frame buffer became empty"))?,
            );
        }

        Ok(Some(AudioFrame {
            format: self.format_info.clone(),
            samples,
        }))
    }
}

impl Iterator for NexoraDecoder {
    type Item = NexoraResult<AudioFrame>;

    fn next(&mut self) -> Option<Self::Item> {
        match self.next_frame() {
            Ok(Some(frame)) => Some(Ok(frame)),
            Ok(None) => None,
            Err(error) => {
                self.finished = true;
                Some(Err(error))
            }
        }
    }
}

/// Decode a local media file into interleaved f32 PCM samples.
///
/// This is an offline convenience API. Playback code should use
/// [`NexoraDecoder`] so the complete source is never buffered in memory.
pub fn decode_file(path: &Path) -> NexoraResult<DecodedAudio> {
    let mut decoder = NexoraDecoder::open(path)?;
    let format = decoder.format();
    let mut samples = Vec::new();
    while let Some(frame) = decoder.next_frame()? {
        samples.extend_from_slice(&frame.samples);
    }

    Ok(DecodedAudio { format, samples })
}

fn codec_from_path(path: &Path) -> AudioCodec {
    match path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "flac" => AudioCodec::Flac,
        "mp3" => AudioCodec::Mp3,
        "ogg" | "oga" => AudioCodec::Vorbis,
        "opus" => AudioCodec::Opus,
        "aac" | "m4a" => AudioCodec::Aac,
        _ => AudioCodec::Pcm,
    }
}
