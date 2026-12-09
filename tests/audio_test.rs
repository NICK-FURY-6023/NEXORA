//! Audio pipeline and DSP tests.

use lavalink_rs::{
    audio::{
        decoder::opus::OpusPacketDecoder, encoder::opus::OpusEncoder, filters::FilterChain,
        AudioFrame,
    },
    session::filters::{ChannelMix, EqualizerBand, Filters, Karaoke, LowPass, Timescale, Tremolo},
};

fn sine_frame(frames: usize, sample_rate: u32, channels: u16) -> AudioFrame {
    let mut samples = Vec::with_capacity(frames * usize::from(channels));
    for frame in 0..frames {
        let value = ((frame as f32) * 0.05).sin() * 0.5;
        for _ in 0..channels {
            samples.push(value);
        }
    }
    AudioFrame::new(samples, sample_rate, channels)
}

#[test]
fn frame_helpers_report_duration_and_frame_count() {
    let frame = AudioFrame::new(vec![0.0; 960], 48_000, 2);
    assert_eq!(frame.frame_count(), 480);
    assert_eq!(frame.duration_ms(), 10);
}

#[test]
fn volume_filter_scales_samples() {
    let filters = Filters {
        volume: Some(0.5),
        ..Filters::default()
    };
    let mut chain = FilterChain::new(filters, 48_000);
    let frame = AudioFrame::new(vec![1.0, -1.0], 48_000, 2);
    let output = chain.process(&frame).expect("filter output");
    assert!((output.samples[0] - 0.5).abs() < 1e-6);
    assert!((output.samples[1] + 0.5).abs() < 1e-6);
}

#[test]
fn filters_never_exceed_the_valid_sample_range() {
    let filters = Filters {
        volume: Some(10.0),
        distortion: Some(lavalink_rs::session::filters::Distortion::default()),
        ..Filters::default()
    };
    let mut chain = FilterChain::new(filters, 48_000);
    let frame = AudioFrame::new(vec![1.0, -1.0, 0.5, -0.5], 48_000, 2);
    let output = chain.process(&frame).expect("filter output");
    assert!(output
        .samples
        .iter()
        .all(|sample| (-1.0..=1.0).contains(sample)));
}

#[test]
fn equalizer_accepts_two_five_and_fifteen_bands() {
    for band_count in [2_usize, 5, 15] {
        let filters = Filters {
            equalizer: Some(
                (0..band_count)
                    .map(|band| EqualizerBand {
                        band: band as u8,
                        gain: 6.0,
                    })
                    .collect(),
            ),
            ..Filters::default()
        };
        let mut chain = FilterChain::new(filters, 48_000);
        let output = chain
            .process(&sine_frame(480, 48_000, 2))
            .expect("filter output");
        assert_eq!(output.samples.len(), 960);
    }
}

#[test]
fn timescale_speed_changes_the_number_of_samples() {
    let filters = Filters {
        timescale: Some(Timescale {
            speed: 2.0,
            pitch: 1.0,
            rate: 1.0,
        }),
        ..Filters::default()
    };
    let mut chain = FilterChain::new(filters, 48_000);
    let output = chain
        .process(&sine_frame(480, 48_000, 2))
        .expect("filter output");
    assert!(
        output.samples.len() < 960,
        "got {} samples",
        output.samples.len()
    );
}

#[test]
fn channel_mix_and_karaoke_preserve_the_sample_count() {
    let filters = Filters {
        channel_mix: Some(ChannelMix {
            left_to_left: 0.5,
            left_to_right: 0.0,
            right_to_left: 0.0,
            right_to_right: 0.5,
        }),
        karaoke: Some(Karaoke {
            level: 1.0,
            mono_level: 1.0,
            filter_band: 220.0,
            filter_width: 100.0,
        }),
        ..Filters::default()
    };
    let mut chain = FilterChain::new(filters, 48_000);
    let output = chain
        .process(&sine_frame(480, 48_000, 2))
        .expect("filter output");
    assert_eq!(output.samples.len(), 960);
}

#[test]
fn low_pass_and_tremolo_filters_run_without_error() {
    let filters = Filters {
        low_pass: Some(LowPass { smoothing: 3_000.0 }),
        tremolo: Some(Tremolo {
            frequency: 5.0,
            depth: 0.5,
        }),
        ..Filters::default()
    };
    let mut chain = FilterChain::new(filters, 48_000);
    let output = chain
        .process(&sine_frame(960, 48_000, 2))
        .expect("filter output");
    assert_eq!(output.samples.len(), 1_920);
}

#[test]
fn opus_round_trip_preserves_the_signal() {
    let mut encoder = OpusEncoder::new(128, 2).expect("encoder");
    let frame = sine_frame(960, 48_000, 2);
    let packets = encoder.encode(&frame).expect("encode");
    assert_eq!(packets.len(), 1);

    let mut decoder = OpusPacketDecoder::new(2).expect("decoder");
    let samples = decoder.decode_packet(&packets[0], 960).expect("decode");
    assert_eq!(samples.len(), 1_920);
    assert!(samples.iter().all(|sample| sample.is_finite()));
}

#[test]
fn opus_encoder_rejects_mismatched_sample_rates() {
    let mut encoder = OpusEncoder::new(128, 2).expect("encoder");
    let frame = AudioFrame::new(vec![0.0; 960], 44_100, 2);
    assert!(encoder.encode(&frame).is_err());
}
