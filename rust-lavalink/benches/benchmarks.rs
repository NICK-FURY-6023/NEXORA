//! Benchmark tests for rust-lavalink performance validation.
//!
//! Run with: cargo test --release --bench

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use rust_lavalink::audio::volume::VolumeControl;
use rust_lavalink::audio::filters::*;
use rust_lavalink::session::*;
use rust_lavalink::util::crypto;
use rust_lavalink::error::LavalinkError;

/// Benchmark volume control operations
fn bench_volume_control(c: &mut Criterion) {
    let mut vol = VolumeControl::new();
    vol.set_volume(150.0).unwrap();
    let samples: Vec<f32> = (0..1920).map(|i| (i as f32 / 1920.0 - 0.5)).collect();

    c.bench_function("volume_apply_1920_samples", |b| {
        b.iter(|| {
            let mut s = black_box(samples.clone());
            vol.apply(&mut s);
            s
        })
    });
}

/// Benchmark equalizer filter
fn bench_equalizer(c: &mut Criterion) {
    let bands = vec![
        EqualizerBand { band: 0, gain: 0.25 },
        EqualizerBand { band: 1, gain: -0.1 },
        EqualizerBand { band: 2, gain: 0.0 },
        EqualizerBand { band: 3, gain: 0.15 },
        EqualizerBand { band: 4, gain: -0.05 },
    ];
    let eq = Equalizer::from_bands(&bands);
    let mut samples: Vec<f32> = vec![0.1f32; 1920];

    c.bench_function("equalizer_5band_1920_samples", |b| {
        b.iter(|| {
            let mut s = black_box(samples.clone());
            eq.apply(&mut s, 48000, 2);
            s
        })
    });
}

/// Benchmark tremolo filter
fn bench_tremolo(c: &mut Criterion) {
    let mut tremolo = TremoloFilter::new(5.0, 0.5);
    let mut samples: Vec<f32> = vec![0.5f32; 1920];

    c.bench_function("tremolo_5hz_1920_samples", |b| {
        b.iter(|| {
            let mut s = black_box(samples.clone());
            tremolo.apply(&mut s, 48000);
            s
        })
    });
}

/// Benchmark vibrato filter
fn bench_vibrato(c: &mut Criterion) {
    let mut vibrato = VibratoFilter::new(5.0, 0.5);
    let mut samples: Vec<f32> = vec![0.5f32; 1920];

    c.bench_function("vibrato_5hz_1920_samples", |b| {
        b.iter(|| {
            let mut s = black_box(samples.clone());
            vibrato.apply(&mut s, 48000);
            s
        })
    });
}

/// Benchmark rotation filter
fn bench_rotation(c: &mut Criterion) {
    let mut rotation = RotationFilter::new(5.0);
    let mut samples: Vec<f32> = vec![0.5f32; 1920];

    c.bench_function("rotation_5hz_1920_samples", |b| {
        b.iter(|| {
            let mut s = black_box(samples.clone());
            rotation.apply(&mut s, 48000);
            s
        })
    });
}

/// Benchmark channel mix (karaoke)
fn bench_channel_mix(c: &mut Criterion) {
    let karaoke = ChannelMixFilter::karaoke();
    let mut samples: Vec<f32> = vec![0.5f32; 1920];

    c.bench_function("channel_mix_karaoke_1920_samples", |b| {
        b.iter(|| {
            let mut s = black_box(samples.clone());
            karaoke.apply(&mut s, 2);
            s
        })
    });
}

/// Benchmark low pass filter
fn bench_low_pass(c: &mut Criterion) {
    let mut lp = LowPassFilter::new(0.9);
    let mut samples: Vec<f32> = vec![0.5f32; 1920];

    c.bench_function("low_pass_0.9_1920_samples", |b| {
        b.iter(|| {
            let mut s = black_box(samples.clone());
            lp.apply(&mut s, 48000);
            s
        })
    });
}

/// Benchmark distortion filter
fn bench_distortion(c: &mut Criterion) {
    let dist = DistortionFilter::new(0.5, 0.5);
    let mut samples: Vec<f32> = vec![0.5f32; 1920];

    c.bench_function("distortion_0.5_1920_samples", |b| {
        b.iter(|| {
            let mut s = black_box(samples.clone());
            dist.apply(&mut s);
            s
        })
    });
}

/// Benchmark compression filter
fn bench_compression(c: &mut Criterion) {
    let mut comp = CompressionFilter::default();
    let mut samples: Vec<f32> = vec![0.5f32; 1920];

    c.bench_function("compression_default_1920_samples", |b| {
        b.iter(|| {
            let mut s = black_box(samples.clone());
            comp.apply(&mut s, 48000);
            s
        })
    });
}

/// Benchmark timescale filter
fn bench_timescale(c: &mut Criterion) {
    let ts = TimescaleFilter::new(1.5, 1.0, 1.0);
    let mut samples: Vec<f32> = vec![0.5f32; 1920];

    c.bench_function("timescale_1.5x_1920_samples", |b| {
        b.iter(|| {
            let mut s = black_box(samples.clone());
            ts.apply(&mut s);
            s
        })
    });
}

/// Benchmark session manager operations
fn bench_session_manager(c: &mut Criterion) {
    c.bench_function("session_create_get", |b| {
        b.iter(|| {
            let config = SessionConfig::default();
            let manager = black_box(SessionManager::new(&config).unwrap());
            let _ = black_box(manager.get_or_create_player("main", "guild1").unwrap());
        })
    });
}

/// Benchmark player volume operations
fn bench_player_volume(c: &mut Criterion) {
    let player = Player::new("guild1".into());

    c.bench_function("player_set_get_volume", |b| {
        b.iter(|| {
            let p = black_box(&player);
            p.set_volume(150);
            p.volume()
        })
    });
}

/// Benchmark crypto operations (session ID generation)
fn bench_crypto(c: &mut Criterion) {
    c.bench_function("generate_session_id", |b| {
        b.iter(|| {
            black_box(crypto::generate_session_id())
        })
    });

    c.bench_function("sha256_hash", |b| {
        b.iter(|| {
            black_box(crypto::sha256_hash("test_input_data_for_hashing"))
        })
    });

    c.bench_function("constant_time_compare", |b| {
        b.iter(|| {
            black_box(crypto::constant_time_compare("hello", "hello"))
        })
    });
}

/// Benchmark filter chain (all filters combined)
fn bench_filter_chain_all(c: &mut Criterion) {
    let mut chain = FilterChain::new();
    chain.equalizer = Some(Equalizer::from_bands(&[
        EqualizerBand { band: 0, gain: 0.25 },
    ]));
    chain.timescale = Some(Timescale { speed: 1.1, pitch: 1.0, rate: 1.0 });
    chain.tremolo = Some(Tremolo { frequency: 5.0, depth: 0.3 });
    chain.vibrato = Some(Vibrato { frequency: 5.0, depth: 0.2 });
    chain.rotation = Some(Rotation { frequency_hz: 3.0 });
    chain.channel_mix = Some(ChannelMix { left_to_left: 1.0, left_to_right: 0.0, right_to_left: 0.0, right_to_right: 1.0 });
    chain.low_pass = Some(LowPass { smoothing: 0.8 });
    chain.distortion = Some(Distortion { distortion: 0.3, dry_wet: 0.4 });
    chain.compression = Some(Compression { threshold: -1.0, makeup_gain: 1.0, attack: 0.003, release: 0.1, ratio: 4.0, knee: 2.0 });

    let mut samples: Vec<f32> = vec![0.3f32; 1920];

    c.bench_function("filter_chain_all_11_filters_1920_samples", |b| {
        b.iter(|| {
            let mut s = black_box(samples.clone());
            chain.apply(&mut s, 48000, 2);
            s
        })
    });
}

/// Benchmark error type creation
fn bench_error_types(c: &mut Criterion) {
    c.bench_function("lavalink_error_create", |b| {
        b.iter(|| {
            let err: LavalinkError = black_box(LavalinkError::PlayerNotFound("guild123".into()));
            let _detail: rust_lavalink::error::ExceptionDetail = err.into();
        })
    });
}

criterion_group!(
    benches,
    bench_volume_control,
    bench_equalizer,
    bench_tremolo,
    bench_vibrato,
    bench_rotation,
    bench_channel_mix,
    bench_low_pass,
    bench_distortion,
    bench_compression,
    bench_timescale,
    bench_session_manager,
    bench_player_volume,
    bench_crypto,
    bench_filter_chain_all,
    bench_error_types
);

criterion_main!(benches);
