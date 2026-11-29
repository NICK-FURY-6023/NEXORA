use std::fs::File;
use std::io::Write;
use std::path::Path;

use nexora_error::{NexoraError, NexoraResult};
use ogg::writing::{PacketWriteEndInfo, PacketWriter};
use opus_rs::{Application, OpusEncoder};

const OGG_SERIAL: u32 = 0x4E58_4F52;

/// Writes a file through a temporary file next to the target.
///
/// The target is only replaced once the whole file was written, so a failed
/// write never leaves a half-written file behind and never destroys the
/// previous content.
fn write_atomically(
    path: &Path,
    write: impl FnOnce(&mut File) -> NexoraResult<()>,
) -> NexoraResult<()> {
    let directory = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let mut temporary = tempfile::Builder::new()
        .prefix(".nexora-")
        .suffix(".tmp")
        .tempfile_in(directory)
        .map_err(|error| NexoraError::io_with_source("cannot create a temporary file", error))?;
    write(temporary.as_file_mut())?;
    temporary
        .as_file_mut()
        .sync_all()
        .map_err(|error| NexoraError::io_with_source("cannot sync the output file", error))?;
    temporary.persist(path).map_err(|error| {
        NexoraError::io_with_source("cannot store the output file", error.error)
    })?;
    Ok(())
}

/// Write interleaved f32 samples as a 16-bit PCM WAV file.
pub fn write_wav(
    path: &Path,
    sample_rate: u32,
    channels: u16,
    samples: &[f32],
) -> NexoraResult<()> {
    if channels == 0 {
        return Err(NexoraError::audio("channels must be greater than zero"));
    }
    let data_len = samples.len().saturating_mul(2);
    let mut bytes = Vec::with_capacity(44 + data_len);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36u32.wrapping_add(data_len as u32)).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&channels.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.wrapping_mul(channels as u32 * 2).to_le_bytes());
    bytes.extend_from_slice(&channels.wrapping_mul(2).to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&(data_len as u32).to_le_bytes());

    for sample in samples {
        let clipped = sample.clamp(-1.0, 1.0);
        let pcm = (clipped * 32_767.0) as i16;
        bytes.extend_from_slice(&pcm.to_le_bytes());
    }

    write_atomically(path, |file| {
        file.write_all(&bytes)
            .map_err(|error| NexoraError::io_with_source("cannot write wav file", error))
    })
}

/// Encode interleaved f32 PCM into 20 ms Opus packets.
///
/// The encoder is built once for the whole call, so the codec state carries
/// from one packet to the next.
pub fn encode_opus_packets(
    sample_rate: u32,
    channels: u16,
    samples: &[f32],
) -> NexoraResult<Vec<Vec<u8>>> {
    let mut encoder = OpusStreamEncoder::new(sample_rate, channels)?;
    let (packets, remainder) = encoder.encode(samples)?;
    if remainder.is_empty() {
        return Ok(packets);
    }
    // The samples that do not fill a frame still belong to the stream, so the
    // last frame carries them padded with silence.
    let mut packets = packets;
    packets.push(encoder.encode_frame(&remainder)?);
    Ok(packets)
}

/// Write Opus packets into a minimal Ogg Opus container.
pub fn write_ogg_opus(
    path: &Path,
    sample_rate: u32,
    channels: u16,
    packets: &[Vec<u8>],
) -> NexoraResult<()> {
    if channels == 0 {
        return Err(NexoraError::audio("channels must be greater than zero"));
    }
    write_atomically(path, |file| {
        let file = file
            .try_clone()
            .map_err(|error| NexoraError::io_with_source("cannot create ogg opus file", error))?;
        let mut writer = PacketWriter::new(file);
        let pre_skip = opus_lookahead(sample_rate);
        let frame_samples = (sample_rate as usize / 50).max(1) as u64;

        let mut head = Vec::with_capacity(19);
        head.extend_from_slice(b"OpusHead");
        head.push(1);
        head.push(channels as u8);
        head.extend_from_slice(&(pre_skip as u16).to_le_bytes());
        head.extend_from_slice(&sample_rate.to_le_bytes());
        head.extend_from_slice(&0i16.to_le_bytes());
        head.push(0);
        writer
            .write_packet(&head[..], OGG_SERIAL, PacketWriteEndInfo::EndPage, 0)
            .map_err(|error| NexoraError::audio_with_source("ogg head write failed", error))?;

        let vendor = b"NEXORA";
        let mut tags = Vec::with_capacity(8 + 4 + vendor.len() + 4);
        tags.extend_from_slice(b"OpusTags");
        tags.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
        tags.extend_from_slice(vendor);
        tags.extend_from_slice(&0u32.to_le_bytes());
        writer
            .write_packet(&tags[..], OGG_SERIAL, PacketWriteEndInfo::NormalPacket, 0)
            .map_err(|error| NexoraError::audio_with_source("ogg tags write failed", error))?;

        let mut granule = pre_skip as u64;
        for (index, packet) in packets.iter().enumerate() {
            granule = granule.saturating_add(frame_samples);
            let info = if index + 1 == packets.len() {
                PacketWriteEndInfo::EndStream
            } else {
                PacketWriteEndInfo::NormalPacket
            };
            writer
                .write_packet(&packet[..], OGG_SERIAL, info, granule)
                .map_err(|error| {
                    NexoraError::audio_with_source("ogg packet write failed", error)
                })?;
        }

        writer
            .into_inner()
            .flush()
            .map_err(|error| NexoraError::io_with_source("cannot flush ogg opus file", error))
    })
}

fn opus_lookahead(sample_rate: u32) -> usize {
    (sample_rate as usize / 400) + (sample_rate as usize / 250)
}

/// The number of samples one 20 ms Opus frame holds.
pub fn opus_frame_samples(sample_rate: u32, channels: u16) -> usize {
    (sample_rate as usize / 50).max(1) * channels as usize
}

/// An Opus encoder that is reused for every frame.
///
/// The encoder holds the codec state, so a caller that encodes frame after
/// frame pays the setup cost once instead of once per frame.
pub struct OpusStreamEncoder {
    encoder: OpusEncoder,
    sample_rate: u32,
    channels: u16,
    frame_samples: usize,
    output: Vec<u8>,
}

impl std::fmt::Debug for OpusStreamEncoder {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OpusStreamEncoder")
            .field("sample_rate", &self.sample_rate)
            .field("channels", &self.channels)
            .finish()
    }
}

impl OpusStreamEncoder {
    /// Builds an encoder for the given output format.
    pub fn new(sample_rate: u32, channels: u16) -> NexoraResult<Self> {
        if channels == 0 {
            return Err(NexoraError::audio("channels must be greater than zero"));
        }
        if sample_rate == 0 {
            return Err(NexoraError::audio(
                "the sample rate must be greater than zero",
            ));
        }
        let encoder = OpusEncoder::new(sample_rate as i32, channels as usize, Application::Audio)
            .map_err(|_error| NexoraError::audio("opus encoder initialization failed"))?;
        Ok(Self {
            encoder,
            sample_rate,
            channels,
            frame_samples: (sample_rate as usize / 50).max(1),
            output: vec![0u8; 4_000],
        })
    }

    /// The number of samples one frame holds.
    pub fn frame_samples(&self) -> usize {
        self.frame_samples * self.channels as usize
    }

    /// Encodes one frame.
    ///
    /// The input must hold exactly [`frame_samples`](Self::frame_samples)
    /// samples. A shorter input is padded with silence and a longer input is
    /// refused, so a frame never carries the audio of two frames.
    pub fn encode_frame(&mut self, samples: &[f32]) -> NexoraResult<Vec<u8>> {
        let expected = self.frame_samples();
        if samples.len() > expected {
            return Err(NexoraError::audio(
                "the input holds more samples than one opus frame",
            ));
        }
        let mut padded = vec![0.0f32; expected];
        padded[..samples.len()].copy_from_slice(samples);
        let written = self
            .encoder
            .encode(&padded, self.frame_samples, &mut self.output)
            .map_err(|_error| NexoraError::audio("opus encoding failed"))?;
        Ok(self.output[..written].to_vec())
    }

    /// Encodes every whole frame in the input.
    ///
    /// The samples that do not fill a frame are returned with the packets, so
    /// the caller can carry them over to the next call.
    pub fn encode(&mut self, samples: &[f32]) -> NexoraResult<(Vec<Vec<u8>>, Vec<f32>)> {
        let frame = self.frame_samples();
        let mut packets = Vec::new();
        let mut offset = 0;
        while offset + frame <= samples.len() {
            packets.push(self.encode_frame(&samples[offset..offset + frame])?);
            offset += frame;
        }
        Ok((packets, samples[offset..].to_vec()))
    }
}

/// An Opus decoder that is reused for every packet.
///
/// The decoder holds the codec state, so consecutive packets decode without
/// losing the state the codec carries between them.
pub struct OpusStreamDecoder {
    decoder: opus_rs::OpusDecoder,
    sample_rate: u32,
    channels: u16,
    frame_samples: usize,
    output: Vec<f32>,
}

impl std::fmt::Debug for OpusStreamDecoder {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OpusStreamDecoder")
            .field("sample_rate", &self.sample_rate)
            .field("channels", &self.channels)
            .finish()
    }
}

impl OpusStreamDecoder {
    /// Builds a decoder for the given format.
    pub fn new(sample_rate: u32, channels: u16) -> NexoraResult<Self> {
        if channels == 0 {
            return Err(NexoraError::audio("channels must be greater than zero"));
        }
        if sample_rate == 0 {
            return Err(NexoraError::audio(
                "the sample rate must be greater than zero",
            ));
        }
        let decoder = opus_rs::OpusDecoder::new(sample_rate as i32, channels as usize)
            .map_err(|_error| NexoraError::audio("opus decoder initialization failed"))?;
        let frame_samples = (sample_rate as usize / 50).max(1);
        Ok(Self {
            decoder,
            sample_rate,
            channels,
            frame_samples,
            output: vec![0.0f32; frame_samples * channels as usize],
        })
    }

    /// The number of samples one decoded frame holds.
    pub fn frame_samples(&self) -> usize {
        self.frame_samples * self.channels as usize
    }

    /// Decodes one packet.
    pub fn decode_packet(&mut self, packet: &[u8]) -> NexoraResult<Vec<f32>> {
        let written = self
            .decoder
            .decode(packet, self.frame_samples, &mut self.output)
            .map_err(|_error| NexoraError::audio("opus decoding failed"))?;
        Ok(self.output[..written].to_vec())
    }

    /// The format the decoder produces.
    pub fn format(&self) -> nexora_audio_types::AudioFormat {
        nexora_audio_types::AudioFormat::new(
            self.sample_rate,
            self.channels,
            nexora_audio_types::AudioCodec::Opus,
        )
    }
}
