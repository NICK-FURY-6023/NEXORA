use nexora_audio_pipeline::filters::{FilterChain, apply_filters};
use nexora_protocol::nexora::{NexoraEqualizerBand, NexoraFilters};

const SAMPLE_RATE: u32 = 48_000;

fn eq_filters(gain: f32, band: i64) -> NexoraFilters {
    NexoraFilters {
        equalizer: Some(vec![NexoraEqualizerBand { band, gain }]),
        ..NexoraFilters::default()
    }
}

fn tone(frequency: f32, frames: usize) -> Vec<f32> {
    (0..frames)
        .map(|index| {
            (2.0 * std::f32::consts::PI * frequency * index as f32 / SAMPLE_RATE as f32).sin()
                * 0.25
        })
        .collect()
}

fn assert_close(actual: &[f32], expected: &[f32]) {
    assert_eq!(actual.len(), expected.len());
    for (index, (left, right)) in actual.iter().zip(expected).enumerate() {
        assert!(
            (left - right).abs() < 1e-4,
            "sample {index} differs: {left} != {right}"
        );
    }
}

#[test]
fn biquad_state_is_preserved_between_process_calls() {
    let filters = eq_filters(6.0, 1_000);
    let first = tone(440.0, 2_048);
    let second = tone(1_760.0, 2_048);

    let mut streaming = FilterChain::new(SAMPLE_RATE, 1, filters.clone()).unwrap();
    let mut first_half = first.clone();
    let mut second_half = second.clone();
    streaming.process(&mut first_half).unwrap();
    streaming.process(&mut second_half).unwrap();

    let mut whole = first;
    whole.extend_from_slice(&second);
    let mut reference = FilterChain::new(SAMPLE_RATE, 1, filters).unwrap();
    reference.process(&mut whole).unwrap();

    assert_ne!(second_half, second);
    assert_close(&second_half, &whole[first_half.len()..]);
}

#[test]
fn reset_clears_the_biquad_state() {
    let filters = eq_filters(6.0, 1_000);
    let first = tone(440.0, 2_048);
    let second = tone(1_760.0, 2_048);

    let mut chain = FilterChain::new(SAMPLE_RATE, 1, filters.clone()).unwrap();
    let mut prefix = first;
    chain.process(&mut prefix).unwrap();
    chain.reset().unwrap();

    let mut after_reset = second.clone();
    chain.process(&mut after_reset).unwrap();

    let mut fresh = FilterChain::new(SAMPLE_RATE, 1, filters).unwrap();
    let mut reference = second;
    fresh.process(&mut reference).unwrap();

    assert_close(&after_reset, &reference);
}

#[test]
fn non_finite_parameters_are_rejected() {
    assert!(FilterChain::new(SAMPLE_RATE, 1, eq_filters(f32::NAN, 1_000)).is_err());
    assert!(FilterChain::new(SAMPLE_RATE, 1, eq_filters(f32::INFINITY, 1_000)).is_err());
    let nan_volume = NexoraFilters {
        volume: Some(f32::NAN),
        ..NexoraFilters::default()
    };
    assert!(FilterChain::new(SAMPLE_RATE, 1, nan_volume).is_err());
}

#[test]
fn invalid_equalizer_frequencies_are_rejected() {
    assert!(FilterChain::new(SAMPLE_RATE, 1, eq_filters(6.0, 0)).is_err());
    assert!(FilterChain::new(SAMPLE_RATE, 1, eq_filters(6.0, -100)).is_err());
    assert!(FilterChain::new(SAMPLE_RATE, 1, eq_filters(6.0, 24_000)).is_err());
    assert!(FilterChain::new(SAMPLE_RATE, 1, eq_filters(6.0, 1_000)).is_ok());
}

#[test]
fn set_parameters_validates_before_replacing_the_current_filters() {
    let mut chain = FilterChain::new(SAMPLE_RATE, 1, eq_filters(6.0, 1_000)).unwrap();
    assert!(chain.set_parameters(eq_filters(6.0, 24_000)).is_err());

    let mut samples = tone(440.0, 128);
    let before = samples.clone();
    chain.process(&mut samples).unwrap();
    assert_ne!(samples, before);
}

#[test]
fn apply_filters_still_matches_a_fresh_chain() {
    let filters = eq_filters(6.0, 1_000);
    let mut via_wrapper = tone(440.0, 2_048);
    let mut via_chain = via_wrapper.clone();

    apply_filters(&mut via_wrapper, 1, SAMPLE_RATE, &filters).unwrap();
    FilterChain::new(SAMPLE_RATE, 1, filters)
        .unwrap()
        .process(&mut via_chain)
        .unwrap();

    assert_close(&via_wrapper, &via_chain);
}
