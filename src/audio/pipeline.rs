//! End-to-end decode-to-Opus audio pipeline.

pub mod buffer;
pub mod stages;

use crate::{
    audio::{
        pipeline::{
            buffer::FrameBuffer,
            stages::{DecodeStage, EncodeStage, FilterStage},
        },
        AudioError, AudioFrame,
    },
    session::{filters::Filters, track::TrackSource},
};

/// Result of running the audio pipeline.
#[derive(Debug)]
pub struct PipelineOutput {
    /// Encoded Opus packets.
    pub packets: Vec<Vec<u8>>,
    /// Number of decoded PCM frames.
    pub decoded_frames: usize,
    /// Number of PCM frames deferred by the bounded buffer.
    pub deferred_frames: usize,
}

/// Decode, resample, filter, and encode one media source.
#[derive(Debug)]
pub struct AudioPipeline {
    decoder: DecodeStage,
    filter: FilterStage,
    encoder: EncodeStage,
    resampler: Option<crate::audio::resampler::AudioResampler>,
    interpolation: String,
    quality: u8,
    buffer: FrameBuffer,
}

impl AudioPipeline {
    /// Create a pipeline.
    ///
    /// # Errors
    ///
    /// Returns an error when a pipeline stage cannot be initialized.
    pub fn new(
        filters: Filters,
        interpolation: &str,
        quality: u8,
        bitrate_kbps: u16,
        frame_buffer_duration_ms: u64,
        max_source_bytes: usize,
    ) -> Result<Self, AudioError> {
        Ok(Self {
            decoder: DecodeStage::new(max_source_bytes)?,
            filter: FilterStage::new(filters, 48_000),
            encoder: EncodeStage::new(bitrate_kbps)?,
            resampler: None,
            interpolation: interpolation.to_owned(),
            quality,
            buffer: FrameBuffer::new(frame_buffer_duration_ms.max(1)),
        })
    }

    /// Run the pipeline for a resolved media source.
    ///
    /// # Errors
    ///
    /// Returns an error when decoding, filtering, resampling, or encoding
    /// fails.
    pub async fn run(&mut self, source: &TrackSource) -> Result<PipelineOutput, AudioError> {
        let frames = self.decoder.decode(source).await?;
        let mut packets = Vec::new();
        let mut decoded_frames = 0;
        let mut deferred_frames = 0;
        if let Some(first) = frames.first() {
            self.resampler = Some(crate::audio::resampler::AudioResampler::new(
                first.sample_rate,
                48_000,
                2,
                &self.interpolation,
                self.quality,
            )?);
        }
        for frame in frames {
            decoded_frames += 1;
            let stereo = stereoize(&frame);
            let resampler = self
                .resampler
                .as_mut()
                .ok_or_else(|| AudioError::Configuration("missing audio frames".to_owned()))?;
            if let Some(resampled) = resampler.process(&stereo)? {
                if !self.buffer.push(resampled.clone()) {
                    deferred_frames += 1;
                }
                let filtered = self.filter.process(&resampled)?;
                packets.extend(self.encoder.process(&filtered)?);
            }
        }
        if let Some(resampled) = self
            .resampler
            .as_mut()
            .ok_or_else(|| AudioError::Configuration("missing audio frames".to_owned()))?
            .finish()?
        {
            if !self.buffer.push(resampled.clone()) {
                deferred_frames += 1;
            }
            let filtered = self.filter.process(&resampled)?;
            packets.extend(self.encoder.process(&filtered)?);
        }
        if let Some(packet) = self.encoder.finish()? {
            packets.push(packet);
        }
        Ok(PipelineOutput {
            packets,
            decoded_frames,
            deferred_frames,
        })
    }
}

fn stereoize(frame: &AudioFrame) -> AudioFrame {
    let channels = usize::from(frame.channels);
    if channels == 2 {
        return frame.clone();
    }
    let frames = frame.frame_count();
    let mut samples = Vec::with_capacity(frames * 2);
    for index in 0..frames {
        let left = frame.samples.get(index * channels).copied().unwrap_or(0.0);
        let right = if channels > 1 {
            frame
                .samples
                .get(index * channels + 1)
                .copied()
                .unwrap_or(left)
        } else {
            left
        };
        samples.push(left);
        samples.push(right);
    }
    AudioFrame::new(samples, frame.sample_rate, 2)
}
