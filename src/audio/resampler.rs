//! Sample-rate conversion using Rubato.

use rubato::{
    InterpolationParameters, InterpolationType, Resampler, SincFixedIn, WindowFunction,
};

use crate::audio::{AudioError, AudioFrame};

/// Buffered fixed-input sinc resampler.
pub struct AudioResampler {
    input_rate: u32,
    output_rate: u32,
    channels: u16,
    chunk_size: usize,
    pending: Vec<Vec<f32>>,
    resampler: SincFixedIn<f32>,
    bypass: bool,
}

impl std::fmt::Debug for AudioResampler {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AudioResampler")
            .field("input_rate", &self.input_rate)
            .field("output_rate", &self.output_rate)
            .field("channels", &self.channels)
            .field("chunk_size", &self.chunk_size)
            .field("bypass", &self.bypass)
            .finish()
    }
}

impl AudioResampler {
    /// Create a resampler.
    ///
    /// # Errors
    ///
    /// Returns an error for invalid rates, channel counts, or interpolation
    /// settings.
    pub fn new(
        input_rate: u32,
        output_rate: u32,
        channels: u16,
        interpolation: &str,
        quality: u8,
    ) -> Result<Self, AudioError> {
        if input_rate == 0 || output_rate == 0 {
            return Err(AudioError::Configuration(
                "sample rates must be greater than zero".to_owned(),
            ));
        }
        if channels == 0 {
            return Err(AudioError::Configuration(
                "channel count must be greater than zero".to_owned(),
            ));
        }
        let interpolation = match interpolation.to_ascii_lowercase().as_str() {
            "linear" => InterpolationType::Linear,
            "cubic" => InterpolationType::Cubic,
            "nearest" => InterpolationType::Nearest,
            "sinc" => InterpolationType::Linear,
            _ => {
                return Err(AudioError::Configuration(format!(
                    "unsupported interpolation mode: {interpolation}"
                )));
            }
        };
        let chunk_size = 1_024;
        let channels_usize = usize::from(channels);
        let ratio = f64::from(output_rate) / f64::from(input_rate);
        let sinc_len = usize::from(quality.max(2)).saturating_mul(16).max(32);
        let parameters = InterpolationParameters {
            sinc_len,
            f_cutoff: 0.95,
            oversampling_factor: 128,
            interpolation,
            window: WindowFunction::BlackmanHarris2,
        };
        let resampler = SincFixedIn::<f32>::new(
            ratio,
            parameters,
            chunk_size,
            channels_usize,
        );
        Ok(Self {
            input_rate,
            output_rate,
            channels,
            chunk_size,
            pending: vec![Vec::new(); channels_usize],
            resampler,
            bypass: input_rate == output_rate,
        })
    }

    /// Resample one PCM frame.
    ///
    /// # Errors
    ///
    /// Returns an error when Rubato rejects the input chunk.
    pub fn process(&mut self, frame: &AudioFrame) -> Result<Option<AudioFrame>, AudioError> {
        if self.bypass {
            return Ok(Some(frame.clone()));
        }
        if frame.channels != self.channels {
            return Err(AudioError::Configuration(format!(
                "expected {} channels, got {}",
                self.channels, frame.channels
            )));
        }
        for (channel, samples) in self.pending.iter_mut().zip(frame.samples.chunks_exact(usize::from(self.channels))) {
            channel.extend_from_slice(samples);
        }
        if self.pending[0].len() < self.chunk_size {
            return Ok(None);
        }
        let chunk = std::mem::take(&mut self.pending);
        let output = self
            .resampler
            .process(&chunk)
            .map_err(|error| AudioError::Resample(error.to_string()))?;
        Ok(Some(interleave(output, self.output_rate, self.channels)))
    }

    /// Flush the resampler with a final zero-padded chunk.
    ///
    /// # Errors
    ///
    /// Returns an error when Rubato rejects the final chunk.
    pub fn finish(&mut self) -> Result<Option<AudioFrame>, AudioError> {
        if self.bypass || self.pending[0].is_empty() {
            return Ok(None);
        }
        let missing = self.chunk_size - self.pending[0].len();
        for channel in &mut self.pending {
            channel.resize(self.chunk_size, 0.0);
        }
        let chunk = std::mem::take(&mut self.pending);
        let mut output = self
            .resampler
            .process(&chunk)
            .map_err(|error| AudioError::Resample(error.to_string()))?;
        for channel in &mut output {
            channel.truncate(channel.len().saturating_sub(missing));
        }
        Ok(Some(interleave(output, self.output_rate, self.channels)))
    }

    /// Target sample rate.
    #[must_use]
    pub fn output_rate(&self) -> u32 {
        self.output_rate
    }
}

fn interleave(channels: Vec<Vec<f32>>, sample_rate: u32, channel_count: u16) -> AudioFrame {
    let frame_count = channels.first().map_or(0, Vec::len);
    let mut samples = Vec::with_capacity(frame_count * usize::from(channel_count));
    for frame in 0..frame_count {
        for channel in &channels {
            samples.push(channel[frame]);
        }
    }
    AudioFrame::new(samples, sample_rate, channel_count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bypass_preserves_samples() {
        let mut resampler = AudioResampler::new(48_000, 48_000, 2, "sinc", 16)
            .expect("resampler");
        let frame = AudioFrame::new(vec![0.1, -0.1], 48_000, 2);
        let output = resampler.process(&frame).expect("process");
        assert_eq!(output.expect("output").samples, frame.samples);
    }
}
