use std::fs::File;
use std::path::Path;

use nexora_audio_types::{AudioCodec, AudioFormat};
pub use nexora_error::NexoraResult;

use nexora_error::NexoraError;
use symphonia::core::audio::sample::Sample;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

/// The number of damaged packets in a row that ends the decode.
///
/// A damaged region costs the samples in that region, but a file that stays
/// damaged would keep the decoder busy forever, so the decode stops with an
/// error instead.
const MAX_CONSECUTIVE_ERRORS: usize = 32;

/// The maximum number of interleaved samples returned in one decoder frame.
pub const MAX_FRAME_SAMPLES: usize = 4_096;

#[derive(Debug, Clone)]
pub struct DecodedAudio {
    pub format: AudioFormat,
    pub samples: Vec<f32>,
    /// The number of packets the decoder could not read.
    ///
    /// A damaged file does not fail the whole decode: the readable part is
    /// returned and the number of packets that were skipped is reported, so
    /// the caller never has to guess what happened.
    pub skipped_packets: usize,
}

/// One block of decoded audio.
#[derive(Debug, Clone)]
pub struct DecodedChunk {
    /// The format of the samples in this block.
    pub format: AudioFormat,
    /// The interleaved samples of this block.
    pub samples: Vec<f32>,
    /// The number of packets the decoder could not read while producing this
    /// block.
    pub skipped_packets: usize,
}

/// A decoder that reads a media file in blocks.
///
/// The decoder keeps the format reader and the codec decoder open, so a
/// caller can read one block at a time instead of holding the whole file in
/// memory. The reader is positioned by [`seek_to`](Self::seek_to), which
/// decodes and drops the frames before the requested position.
pub struct StreamingDecoder {
    format: Box<dyn symphonia::core::formats::FormatReader>,
    decoder: Box<dyn symphonia::core::codecs::audio::AudioDecoder>,
    track_id: u32,
    format_info: AudioFormat,
    /// The number of frames the decoder produced so far.
    frames_decoded: u64,
    /// The number of packets the decoder could not read so far.
    skipped_packets: usize,
    /// Samples decoded past a seek target, returned by the next read.
    pending: std::collections::VecDeque<f32>,
}

impl std::fmt::Debug for StreamingDecoder {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StreamingDecoder")
            .field("format", &self.format_info)
            .field("frames_decoded", &self.frames_decoded)
            .field("skipped_packets", &self.skipped_packets)
            .finish()
    }
}

impl StreamingDecoder {
    /// Opens a media file and prepares it for decoding.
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
        let track_id = track.id;

        Ok(Self {
            format,
            decoder,
            track_id,
            format_info: AudioFormat::new(sample_rate, channels as u16, codec_from_path(path)),
            frames_decoded: 0,
            skipped_packets: 0,
            pending: std::collections::VecDeque::new(),
        })
    }

    /// The format of the audio the decoder produces.
    pub fn format(&self) -> AudioFormat {
        self.format_info.clone()
    }

    /// The number of frames the decoder produced so far.
    pub fn frames_decoded(&self) -> u64 {
        self.frames_decoded
    }

    /// The number of packets the decoder could not read so far.
    pub fn skipped_packets(&self) -> usize {
        self.skipped_packets
    }

    /// Reads the next block of audio.
    ///
    /// The method returns `None` at the end of the file. A packet that cannot
    /// be read or decoded is counted and skipped, so a damaged region costs
    /// the samples in that region and not the whole stream. A file that stays
    /// damaged fails with an error instead of looping forever.
    pub fn next_chunk(&mut self) -> NexoraResult<Option<DecodedChunk>> {
        if !self.pending.is_empty() {
            let samples: Vec<f32> = self.pending.drain(..).collect();
            let frames = samples.len() / self.format_info.channels.max(1) as usize;
            self.frames_decoded += frames as u64;
            return Ok(Some(DecodedChunk {
                format: self.format_info.clone(),
                samples,
                skipped_packets: 0,
            }));
        }

        let mut samples = Vec::new();
        let mut skipped = 0usize;
        let mut consecutive_errors = 0usize;
        loop {
            let packet = match self.format.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => break,
                Err(SymphoniaError::ResetRequired) => {
                    return Err(NexoraError::audio(
                        "the format asked for a reset that the streaming decoder cannot do",
                    ));
                }
                Err(SymphoniaError::DecodeError(_)) | Err(SymphoniaError::IoError(_)) => {
                    // The reader resynchronises itself for the formats that
                    // can, so the damaged packet is counted and the next one
                    // is tried.
                    skipped += 1;
                    self.skipped_packets += 1;
                    consecutive_errors += 1;
                    if consecutive_errors > MAX_CONSECUTIVE_ERRORS {
                        return Err(NexoraError::audio(
                            "the media file stays damaged and cannot be read",
                        ));
                    }
                    continue;
                }
                Err(error) => {
                    return Err(NexoraError::audio_with_source("packet read failed", error));
                }
            };
            if packet.track_id != self.track_id {
                continue;
            }
            consecutive_errors = 0;

            match self.decoder.decode(&packet) {
                Ok(audio_buffer) => {
                    let start = samples.len();
                    samples.resize(start + audio_buffer.samples_interleaved(), f32::MID);
                    audio_buffer.copy_to_slice_interleaved(&mut samples[start..]);
                }
                Err(SymphoniaError::DecodeError(_)) | Err(SymphoniaError::IoError(_)) => {
                    skipped += 1;
                    self.skipped_packets += 1;
                    consecutive_errors += 1;
                    if consecutive_errors > MAX_CONSECUTIVE_ERRORS {
                        return Err(NexoraError::audio(
                            "the media file stays damaged and cannot be decoded",
                        ));
                    }
                    continue;
                }
                Err(error) => {
                    return Err(NexoraError::audio_with_source("decode failed", error));
                }
            }
            break;
        }

        if samples.is_empty() {
            if skipped > 0 {
                // The file ended on damaged packets. The count is still
                // reported through [`skipped_packets`](Self::skipped_packets),
                // so nothing is hidden from the caller.
                tracing::debug!(skipped, "the media file ended with damaged packets");
            }
            return Ok(None);
        }

        let frames = samples.len() / self.format_info.channels.max(1) as usize;
        self.frames_decoded += frames as u64;
        Ok(Some(DecodedChunk {
            format: self.format_info.clone(),
            samples,
            skipped_packets: skipped,
        }))
    }

    /// Moves the decoder to a position in milliseconds.
    ///
    /// The decoder reads and drops the frames before the position, so the
    /// first block after the call starts at the requested position. A
    /// position before the current one is refused: the decoder cannot rewind
    /// a stream it already consumed.
    pub fn seek_to(&mut self, position_ms: u64) -> NexoraResult<()> {
        let current_ms = self.position_ms();
        if position_ms < current_ms {
            return Err(NexoraError::invalid_input(
                "the decoder cannot seek backwards",
            ));
        }
        let target_frames =
            (position_ms as f64 * self.format_info.sample_rate as f64 / 1_000.0).round() as u64;
        let mut last_chunk = None;
        while self.frames_decoded < target_frames {
            match self.next_chunk()? {
                Some(chunk) => last_chunk = Some(chunk),
                None => break,
            }
        }

        // A block can cross the target position. The samples past it are
        // kept for the next read and the position is clamped to the exact
        // target, so a seek does not overshoot by a whole block.
        if self.frames_decoded > target_frames
            && let Some(chunk) = last_chunk
        {
            let channels = self.format_info.channels.max(1) as usize;
            let extra_frames = (self.frames_decoded - target_frames) as usize;
            let extra_samples = extra_frames.saturating_mul(channels);
            if extra_samples > 0 && extra_samples < chunk.samples.len() {
                self.pending
                    .extend(chunk.samples[chunk.samples.len() - extra_samples..].iter());
                self.frames_decoded = target_frames;
            }
        }
        Ok(())
    }

    /// The position the decoder has reached, in milliseconds.
    pub fn position_ms(&self) -> u64 {
        if self.format_info.sample_rate == 0 {
            return 0;
        }
        self.frames_decoded * 1_000 / self.format_info.sample_rate as u64
    }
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
pub fn decode_file(path: &Path) -> NexoraResult<DecodedAudio> {
    let mut decoder = StreamingDecoder::open(path)?;
    let format = decoder.format();
    let mut samples = Vec::new();
    let mut skipped_packets = 0usize;
    while let Some(chunk) = decoder.next_chunk()? {
        samples.extend_from_slice(&chunk.samples);
        skipped_packets += chunk.skipped_packets;
    }

    Ok(DecodedAudio {
        format,
        samples,
        skipped_packets,
    })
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
        "ogg" | "oga" | "opus" => AudioCodec::Vorbis,
        "aac" | "m4a" => AudioCodec::Aac,
        _ => AudioCodec::Pcm,
    }
}
