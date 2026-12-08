//! Pure-Rust Opus encoder for Discord voice RTP.

use opus_pure::{Application, OpusEncoder as PureOpusEncoder};

use crate::audio::{AudioError, AudioFrame};

/// Discord-compatible 48 kHz stereo Opus encoder.
#[derive(Debug)]
pub struct OpusEncoder {
    encoder: PureOpusEncoder,
    channels: u16,
    sample_rate: u32,
    frame_samples: usize,
    pending: Vec<f32>,
    packet: Vec<u8>,
}

impl OpusEncoder {
    /// Create an encoder.
    ///
    /// # Errors
    ///
    /// Returns an error when the Opus encoder cannot be initialized.
    pub fn new(bitrate_kbps: u16, channels: u16) -> Result<Self, AudioError> {
        let channels = if channels == 0 { 2 } else { channels };
        let mut encoder = PureOpusEncoder::new(48_000, usize::from(channels), Application::Audio)
            .map_err(|error| AudioError::Encode(error.to_string()))?;
        encoder.bitrate_bps = i32::from(bitrate_kbps.clamp(64, 512)) * 1_000;
        encoder.complexity = 10;
        Ok(Self {
            encoder,
            channels,
            sample_rate: 48_000,
            frame_samples: 960,
            pending: Vec::new(),
            packet: vec![0; 4_000],
        })
    }

    /// Encode one PCM frame, returning zero or more RTP payloads.
    ///
    /// # Errors
    ///
    /// Returns an error when Opus encoding fails.
    pub fn encode(&mut self, frame: &AudioFrame) -> Result<Vec<Vec<u8>>, AudioError> {
        if frame.sample_rate != self.sample_rate {
            return Err(AudioError::Configuration(format!(
                "Opus encoder requires {} Hz input, got {} Hz",
                self.sample_rate, frame.sample_rate
            )));
        }
        self.pending.extend_from_slice(&frame.samples);
        let mut packets = Vec::new();
        let samples_per_packet = self.frame_samples * usize::from(self.channels);
        while self.pending.len() >= samples_per_packet {
            let input = self.pending.drain(..samples_per_packet).collect::<Vec<_>>();
            packets.push(self.encode_block(&input)?);
        }
        Ok(packets)
    }

    /// Flush pending audio with silence.
    ///
    /// # Errors
    ///
    /// Returns an error when Opus encoding fails.
    pub fn finish(&mut self) -> Result<Option<Vec<u8>>, AudioError> {
        if self.pending.is_empty() {
            return Ok(None);
        }
        let samples_per_packet = self.frame_samples * usize::from(self.channels);
        self.pending.resize(samples_per_packet, 0.0);
        let input = std::mem::take(&mut self.pending);
        Ok(Some(self.encode_block(&input)?))
    }

    fn encode_block(&mut self, input: &[f32]) -> Result<Vec<u8>, AudioError> {
        let encoded = self
            .encoder
            .encode(input, self.frame_samples, &mut self.packet)
            .map_err(|error| AudioError::Encode(error.to_string()))?;
        Ok(self.packet[..encoded].to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_silence() {
        let mut encoder = OpusEncoder::new(128, 2).expect("encoder");
        let frame = AudioFrame::new(vec![0.0; 1_920], 48_000, 2);
        let packets = encoder.encode(&frame).expect("encode");
        assert_eq!(packets.len(), 1);
        assert!(!packets[0].is_empty());
    }
}
