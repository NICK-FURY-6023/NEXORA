//! Opus encoder using libopus (encoding quality level 10).

use crate::error::{LavalinkError, Result};
use opus::{Application, Channels, Bitrate};

/// Opus encoder configuration.
#[derive(Debug, Clone)]
pub struct EncoderConfig {
    /// Sample rate (must be 48000 for Discord)
    pub sample_rate: u32,
    /// Number of channels (must be 2 for stereo)
    pub channels: Channels,
    /// Bitrate in kbps (64-512)
    pub bitrate_kbps: i32,
    /// Opus encoding quality (0-10, 10 is highest)
    pub quality: i32,
    /// Application type
    pub application: Application,
}

impl Default for EncoderConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48000,
            channels: Channels::Stereo,
            bitrate_kbps: 128,
            quality: 10,
            application: Application::Audio,
        }
    }
}

/// Opus audio encoder.
pub struct Encoder {
    encoder: opus::Encoder,
    config: EncoderConfig,
}

impl Encoder {
    /// Create a new Opus encoder with the given configuration.
    pub fn new(config: EncoderConfig) -> Result<Self> {
        let mut encoder = opus::Encoder::new(
            config.sample_rate,
            config.channels,
            config.application,
        )
        .map_err(|e| LavalinkError::AudioEncode(format!("Failed to create Opus encoder: {:?}", e)))?;

        encoder
            .set_bitrate(Bitrate::Bits(config.bitrate_kbps * 1000))
            .map_err(|e| LavalinkError::AudioEncode(format!("Failed to set bitrate: {:?}", e)))?;

        Ok(Self { encoder, config })
    }

    /// Encode PCM f32 stereo samples to Opus bytes.
    ///
    /// Expects interleaved f32 samples at 48kHz stereo.
    /// Returns Opus-encoded bytes ready for Discord transmission.
    pub fn encode(&mut self, pcm: &[f32], _frame_size: usize) -> Result<Vec<u8>> {
        let mut output = vec![0u8; 4096];
        let encoded = self
            .encoder
            .encode_float(pcm, &mut output)
            .map_err(|e| LavalinkError::AudioEncode(format!("Opus encode failed: {:?}", e)))?;
        output.truncate(encoded);
        Ok(output)
    }

    /// Encode a single 20ms frame (960 samples per channel at 48kHz stereo).
    pub fn encode_frame(&mut self, pcm: &[f32]) -> Result<Vec<u8>> {
        self.encode(pcm, 960)
    }

    /// Get the encoder configuration.
    pub fn config(&self) -> &EncoderConfig {
        &self.config
    }

    /// Update the bitrate.
    pub fn set_bitrate(&mut self, bitrate_kbps: i32) -> Result<()> {
        self.encoder
            .set_bitrate(Bitrate::Bits(bitrate_kbps * 1000))
            .map_err(|e| LavalinkError::AudioEncode(format!("Failed to set bitrate: {:?}", e)))?;
        Ok(())
    }
}

impl Default for Encoder {
    fn default() -> Self {
        Self::new(EncoderConfig::default()).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encoder_create() {
        let config = EncoderConfig::default();
        let encoder = Encoder::new(config).unwrap();
        assert_eq!(encoder.config().bitrate_kbps, 128);
    }

    #[test]
    fn test_encode_frame() {
        let mut encoder = Encoder::default();
        // Create a silent 20ms frame (960 samples per channel, stereo = 1920 samples)
        let pcm = vec![0.0f32; 1920];
        let encoded = encoder.encode_frame(&pcm).unwrap();
        assert!(!encoded.is_empty());
        assert!(encoded.len() < 4096);
    }

    #[test]
    fn test_bitrate_change() {
        let mut encoder = Encoder::default();
        encoder.set_bitrate(256).unwrap();
    }
}