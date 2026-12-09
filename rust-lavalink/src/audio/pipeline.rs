//! Audio pipeline: decode → filter → encode → send.
//! Frame buffer manager with 5000ms buffer.

use crate::audio::{Decoder, Encoder, FilterChain, VolumeControl};
use crate::error::{LavalinkError, Result};
use crate::util::time::FrameTimer;
use bytes::BytesMut;
use std::sync::Arc;
use tokio::sync::mpsc;

/// Audio pipeline configuration.
#[derive(Debug, Clone)]
pub struct PipelineConfig {
    /// Frame buffer duration in ms
    pub buffer_duration_ms: u64,
    /// Opus bitrate in kbps
    pub opus_bitrate: i32,
    /// Volume percentage
    pub volume: f32,
}

impl Default for PipelineConfig {
    fn default() -> Self {
        Self {
            buffer_duration_ms: 5000,
            opus_bitrate: 128,
            volume: 100.0,
        }
    }
}

/// Audio pipeline that decodes, filters, and encodes audio for Discord transmission.
pub struct AudioPipeline {
    config: PipelineConfig,
    decoder: Decoder,
    encoder: Encoder,
    volume: VolumeControl,
    filter_chain: FilterChain,
    buffer: FrameBuffer,
    output_tx: Option<mpsc::UnboundedSender<Vec<u8>>>,
}

/// Frame buffer for audio pipeline.
#[derive(Debug, Clone)]
pub struct FrameBuffer {
    frames: Vec<Vec<f32>>,
    max_duration_ms: u64,
    current_duration_ms: u64,
    read_pos: usize,
}

impl FrameBuffer {
    /// Create a new frame buffer.
    pub fn new(max_duration_ms: u64) -> Self {
        Self {
            frames: Vec::new(),
            max_duration_ms,
            current_duration_ms: 0,
            read_pos: 0,
        }
    }

    /// Push a frame of PCM samples into the buffer.
    pub fn push(&mut self, samples: Vec<f32>) {
        // Each frame is 20ms at 48kHz stereo
        let frame_duration_ms = 20;
        self.current_duration_ms += frame_duration_ms;

        // Remove old frames if we exceed the buffer duration
        while self.current_duration_ms > self.max_duration_ms && !self.frames.is_empty() {
            let removed = self.frames.remove(0);
            self.current_duration_ms -= 20; // Approximate
        }

        self.frames.push(samples);
    }

    /// Pop a frame from the buffer.
    pub fn pop(&mut self) -> Option<Vec<f32>> {
        if self.frames.is_empty() {
            return None;
        }
        let frame = self.frames.remove(0);
        self.current_duration_ms = self.current_duration_ms.saturating_sub(20);
        Some(frame)
    }

    /// Check if buffer is empty.
    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    /// Get buffered duration in ms.
    pub fn duration_ms(&self) -> u64 {
        self.current_duration_ms
    }

    /// Clear the buffer.
    pub fn clear(&mut self) {
        self.frames.clear();
        self.current_duration_ms = 0;
    }
}

impl AudioPipeline {
    /// Create a new audio pipeline.
    pub fn new(config: PipelineConfig) -> Result<Self> {
        let decoder = Decoder::new()?;
        let encoder_config = crate::audio::encoder::EncoderConfig {
            bitrate_kbps: config.opus_bitrate,
            ..Default::default()
        };
        let encoder = Encoder::new(encoder_config)?;
        let mut volume = VolumeControl::new();
        volume.set_volume(config.volume)?;
        let filter_chain = FilterChain::new();
        let buffer = FrameBuffer::new(config.buffer_duration_ms);

        Ok(Self {
            config,
            decoder,
            encoder,
            volume,
            filter_chain,
            buffer,
            output_tx: None,
        })
    }

    /// Set the output channel for encoded frames.
    pub fn set_output(&mut self, tx: mpsc::UnboundedSender<Vec<u8>>) {
        self.output_tx = Some(tx);
    }

    /// Decode and push audio data into the pipeline.
    pub async fn feed(&mut self, data: &[u8]) -> Result<()> {
        let decoded = self.decoder.decode(data).await?;
        self.buffer.push(decoded.samples);
        Ok(())
    }

    /// Process the next frame: decode → filter → volume → encode → output.
    pub async fn process_frame(&mut self) -> Result<Option<Vec<u8>>> {
        let samples = match self.buffer.pop() {
            Some(s) => s,
            None => return Ok(None),
        };

        // Apply filters
        let mut filtered = samples.clone();
        let mut filtered_vec: Vec<f32> = filtered;
        self.filter_chain
            .apply(&mut filtered_vec, crate::audio::format::SAMPLE_RATE, crate::audio::format::CHANNELS);

        // Apply volume
        self.volume.apply(&mut filtered_vec);

        // Encode to Opus
        let encoded = self.encoder.encode_frame(&filtered_vec)?;

        // Send to output channel
        if let Some(ref tx) = self.output_tx {
            let _ = tx.send(encoded.clone());
        }

        Ok(Some(encoded))
    }

    /// Update the filter chain.
    pub fn update_filters(&mut self, filter_chain: FilterChain) {
        self.filter_chain = filter_chain;
    }

    /// Update volume.
    pub fn set_volume(&mut self, volume: f32) -> Result<()> {
        self.volume.set_volume(volume)
    }

    /// Clear the buffer (used on seek/stop).
    pub fn clear_buffer(&mut self) {
        self.buffer.clear();
    }

    /// Get buffered duration.
    pub fn buffered_duration_ms(&self) -> u64 {
        self.buffer.duration_ms()
    }

    /// Check if pipeline has buffered audio.
    pub fn has_buffered_audio(&self) -> bool {
        !self.buffer.is_empty()
    }
}

/// Pipeline stages for explicit stage-by-stage processing.
pub mod stages {
    use super::*;

    /// Decode stage: raw audio bytes → PCM samples.
    pub struct DecodeStage {
        decoder: Decoder,
    }

    impl DecodeStage {
        pub fn new() -> Result<Self> {
            Ok(Self {
                decoder: Decoder::new()?,
            })
        }

        pub async fn process(&self, data: &[u8]) -> Result<crate::audio::decoder::DecodedAudio> {
            self.decoder.decode(data).await
        }
    }

    /// Filter stage: PCM samples → filtered PCM samples.
    pub struct FilterStage {
        filter_chain: FilterChain,
        volume: VolumeControl,
    }

    impl FilterStage {
        pub fn new() -> Self {
            Self {
                filter_chain: FilterChain::new(),
                volume: VolumeControl::new(),
            }
        }

        pub fn process(
            &mut self,
            samples: &mut [f32],
            sample_rate: u32,
            channels: u16,
        ) {
            self.filter_chain
                .apply(samples, sample_rate, channels);
            self.volume.apply(samples);
        }

        pub fn update_filters(&mut self, filter_chain: FilterChain) {
            self.filter_chain = filter_chain;
        }

        pub fn set_volume(&mut self, volume: f32) -> Result<()> {
            self.volume.set_volume(volume)
        }
    }

    /// Encode stage: PCM samples → Opus bytes.
    pub struct EncodeStage {
        encoder: Encoder,
    }

    impl EncodeStage {
        pub fn new(bitrate_kbps: i32) -> Result<Self> {
            let config = crate::audio::encoder::EncoderConfig {
                bitrate_kbps,
                ..Default::default()
            };
            Ok(Self {
                encoder: Encoder::new(config)?,
            })
        }

        pub fn process(&mut self, pcm: &[f32]) -> Result<Vec<u8>> {
            self.encoder.encode_frame(pcm)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_pipeline_create() {
        let config = PipelineConfig::default();
        let pipeline = AudioPipeline::new(config).unwrap();
        assert_eq!(pipeline.buffered_duration_ms(), 0);
        assert!(!pipeline.has_buffered_audio());
    }

    #[test]
    fn test_frame_buffer() {
        let mut buffer = FrameBuffer::new(1000); // 1000ms = 50 frames
        assert!(buffer.is_empty());
        assert_eq!(buffer.duration_ms(), 0);

        buffer.push(vec![0.1f32; 1920]);
        assert!(!buffer.is_empty());
        assert_eq!(buffer.duration_ms(), 20);

        let frame = buffer.pop().unwrap();
        assert_eq!(frame.len(), 1920);
        assert!(buffer.is_empty());
    }

    #[test]
    fn test_frame_buffer_max_duration() {
        let mut buffer = FrameBuffer::new(40); // 40ms = 2 frames
        buffer.push(vec![0.1f32; 1920]);
        buffer.push(vec![0.2f32; 1920]);
        buffer.push(vec![0.3f32; 1920]); // Should push out the first

        assert_eq!(buffer.duration_ms(), 40);
        let frame = buffer.pop().unwrap();
        assert_eq!(frame[0], 0.2); // First frame was pushed out
    }

    #[test]
    fn test_stages() {
        let decode_stage = super::stages::DecodeStage::new().unwrap();
        let mut filter_stage = super::stages::FilterStage::new();
        let mut encode_stage = super::stages::EncodeStage::new(128).unwrap();

        // Test filter stage
        let mut samples = vec![1.0, -1.0, 0.5, -0.5];
        filter_stage.process(&mut samples, 48000, 2);
        assert_eq!(samples, vec![1.0, -1.0, 0.5, -0.5]); // No filters, no change

        // Test encode stage
        let pcm = vec![0.0f32; 1920];
        let encoded = encode_stage.process(&pcm).unwrap();
        assert!(!encoded.is_empty());
    }
}