//! Audio module - encoding/decoding, filtering, pipeline.

pub mod decoder;
pub mod encoder;
pub mod filters;
pub mod pipeline;
pub mod volume;

pub use decoder::Decoder;
pub use encoder::Encoder;
pub use filters::FilterChain;
pub use pipeline::AudioPipeline;
pub use volume::VolumeControl;
pub use filters::*;

use crate::error::{LavalinkError, Result};
use std::sync::Arc;

/// Audio format constants matching Discord voice requirements.
pub mod format {
    /// Sample rate in Hz (Discord requires 48000)
    pub const SAMPLE_RATE: u32 = 48000;
    /// Number of channels (stereo)
    pub const CHANNELS: u16 = 2;
    /// Frame size in samples per channel (20ms at 48kHz = 960 samples per channel)
    pub const FRAME_SIZE: u16 = 960;
    /// Frame duration in ms
    pub const FRAME_DURATION_MS: u64 = 20;
    /// Bytes per sample (f32)
    pub const BYTES_PER_SAMPLE: usize = 4;
    /// Bytes per frame (960 samples * 2 channels * 4 bytes)
    pub const FRAME_BYTES: usize = 7680;
}

/// Initialize the audio subsystem.
pub async fn init() -> Result<()> {
    tracing::info!("Initializing audio subsystem");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_constants() {
        assert_eq!(format::SAMPLE_RATE, 48000);
        assert_eq!(format::CHANNELS, 2);
        assert_eq!(format::FRAME_DURATION_MS, 20);
    }
}