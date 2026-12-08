//! Audio decoder implementations.

pub mod ffmpeg;
pub mod opus;

use crate::audio::AudioFrame;

pub use ffmpeg::SymphoniaDecoder;
pub use opus::OpusPacketDecoder;

/// Stateful PCM decoder.
pub trait AudioDecoder {
    /// Decode the next frame, returning `None` at end of stream.
    ///
    /// # Errors
    ///
    /// Returns an error when the current packet cannot be decoded.
    fn decode(&mut self) -> Result<Option<AudioFrame>, crate::audio::AudioError>;
}
