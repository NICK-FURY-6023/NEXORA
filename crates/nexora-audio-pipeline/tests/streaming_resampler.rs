use nexora_audio_pipeline::resampler::StreamingResampler;

const INPUT_RATE: u32 = 48_000;
const OUTPUT_RATE: u32 = 44_100;

fn tone(frequency: f32, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|index| {
            (2.0 * std::f32::consts::PI * frequency * index as f32 / INPUT_RATE as f32).sin() * 0.25
        })
        .collect()
}

#[test]
fn a_resampler_keeps_its_overlap_state_across_calls() {
    let mut resampler = StreamingResampler::new(INPUT_RATE, OUTPUT_RATE, 1).unwrap();
    let chunk = resampler.input_chunk_frames();

    let first = tone(440.0, chunk);
    let second = tone(1_760.0, chunk);

    let out_first = resampler.process(&first).unwrap();
    let out_second_continued = resampler.process(&second).unwrap();
    assert!(!out_first.is_empty());
    assert!(!out_second_continued.is_empty());

    let mut fresh = StreamingResampler::new(INPUT_RATE, OUTPUT_RATE, 1).unwrap();
    let out_second_fresh = fresh.process(&second).unwrap();
    assert_ne!(
        out_second_continued, out_second_fresh,
        "the second call must carry overlap state from the first"
    );

    fresh.reset();
    let out_second_after_reset = fresh.process(&second).unwrap();
    assert_eq!(out_second_fresh, out_second_after_reset);
}
