//! Decoder for raw Opus packets.

use opus_pure::OpusDecoder;

use crate::audio::AudioError;

/// Stateful raw Opus packet decoder.
#[derive(Debug)]
pub struct OpusPacketDecoder {
    decoder: OpusDecoder,
    channels: u16,
    sample_rate: u32,
}

impl OpusPacketDecoder {
    /// Create a 48 kHz decoder.
    ///
    /// # Errors
    ///
    /// Returns an error when the Opus decoder cannot be initialized.
    pub fn new(channels: u16) -> Result<Self, AudioError> {
        let channels_usize = usize::from(channels.max(1));
        let decoder = OpusDecoder::new(48_000, channels_usize)
            .map_err(|error| AudioError::Decode(error.to_string()))?;
        Ok(Self {
            decoder,
            channels,
            sample_rate: 48_000,
        })
    }

    /// Decode one Opus packet.
    ///
    /// # Errors
    ///
    /// Returns an error when the packet is malformed.
    pub fn decode_packet(
        &mut self,
        packet: &[u8],
        max_frame_samples: usize,
    ) -> Result<Vec<f32>, AudioError> {
        let mut output = vec![0.0_f32; max_frame_samples * usize::from(self.channels)];
        let samples = self
            .decoder
            .decode(packet, max_frame_samples, &mut output)
            .map_err(|error| AudioError::Decode(error.to_string()))?;
        output.truncate(samples * usize::from(self.channels));
        Ok(output)
    }

    /// Decoder sample rate.
    #[must_use]
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    /// Decoder channel count.
    #[must_use]
    pub fn channels(&self) -> u16 {
        self.channels
    }
}
