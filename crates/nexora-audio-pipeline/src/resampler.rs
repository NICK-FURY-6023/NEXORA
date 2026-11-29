use nexora_error::{NexoraError, NexoraResult};

const DEFAULT_INPUT_CHUNK_FRAMES: usize = 1_024;

/// A reusable sample-rate converter that retains interpolation state.
#[derive(Debug, Clone)]
pub struct StreamingResampler {
    input_rate: u32,
    output_rate: u32,
    channels: usize,
    output_step: f64,
    previous: Option<Vec<f32>>,
    previous_frame: u64,
    next_output_position: f64,
}

impl StreamingResampler {
    /// Creates a stateful resampler.
    pub fn new(input_rate: u32, output_rate: u32, channels: usize) -> NexoraResult<Self> {
        if input_rate == 0 || output_rate == 0 {
            return Err(NexoraError::config(
                "sample rates must be greater than zero",
            ));
        }
        if channels == 0 {
            return Err(NexoraError::audio("channels must be greater than zero"));
        }
        Ok(Self {
            input_rate,
            output_rate,
            channels,
            output_step: input_rate as f64 / output_rate as f64,
            previous: None,
            previous_frame: 0,
            next_output_position: 0.0,
        })
    }

    /// The recommended number of input frames for one real-time call.
    pub fn input_chunk_frames(&self) -> usize {
        DEFAULT_INPUT_CHUNK_FRAMES
    }

    /// Converts interleaved samples while retaining phase across calls.
    pub fn process(&mut self, input: &[f32]) -> NexoraResult<Vec<f32>> {
        if !input.len().is_multiple_of(self.channels) {
            return Err(NexoraError::audio(
                "input sample count must be divisible by channels",
            ));
        }
        if input.is_empty() {
            return Ok(Vec::new());
        }

        let frames = input.len() / self.channels;
        let mut output = Vec::new();
        let mut previous = self.previous.take();
        let mut previous_frame = self.previous_frame;
        for frame in 0..frames {
            let current = &input[frame * self.channels..(frame + 1) * self.channels];
            if previous.is_none() {
                previous = Some(current.to_vec());
                output.extend_from_slice(current);
                self.next_output_position = self.output_step;
                previous_frame = self.previous_frame;
                continue;
            }

            let current_frame = previous_frame + 1;
            let prior = previous.as_ref().expect("previous samples exist");
            while self.next_output_position <= current_frame as f64 {
                let position = self.next_output_position - previous_frame as f64;
                for channel in 0..self.channels {
                    let value =
                        prior[channel] + (current[channel] - prior[channel]) * position as f32;
                    output.push(value);
                }
                self.next_output_position += self.output_step;
            }
            previous = Some(current.to_vec());
            previous_frame = current_frame;
        }
        self.previous = previous;
        self.previous_frame = previous_frame;
        Ok(output)
    }

    /// Clears interpolation state.
    pub fn reset(&mut self) {
        self.previous = None;
        self.previous_frame = 0;
        self.next_output_position = 0.0;
    }

    /// The input sample rate.
    pub fn input_rate(&self) -> u32 {
        self.input_rate
    }

    /// The output sample rate.
    pub fn output_rate(&self) -> u32 {
        self.output_rate
    }
}
