use rust_lavalink::audio::*;
use rust_lavalink::audio::filters::*;
use rust_lavalink::audio::volume::VolumeControl;

#[test]
fn test_volume_control() {
    let mut vol = VolumeControl::new();
    assert_eq!(vol.volume(), 100.0);
    assert_eq!(vol.gain(), 1.0);

    vol.set_volume(200.0).unwrap();
    assert_eq!(vol.gain(), 2.0);

    // Test apply
    let mut samples = vec![0.5, -0.5];
    vol.apply(&mut samples);
    assert_eq!(samples, vec![1.0, -1.0]);
}

#[test]
fn test_equalizer() {
    let bands = vec![crate::session::player::EqualizerBand { band: 0, gain: 0.25 }];
    let eq = Equalizer::from_bands(&bands);
    assert_eq!(eq.bands.len(), 1);
    assert_eq!(eq.bands[0].gain, 0.25);
}

#[test]
fn test_filter_chain() {
    let chain = FilterChain::new();
    assert!(chain.is_empty());

    let mut samples = vec![0.1, -0.1, 0.5, -0.5];
    chain.apply(&mut samples, 48000, 2);
    assert_eq!(samples, vec![0.1, -0.1, 0.5, -0.5]);
}

#[test]
fn test_tremolo() {
    let mut tremolo = TremoloFilter::new(5.0, 0.5);
    let mut samples = vec![1.0, 1.0, 1.0, 1.0];
    tremolo.apply(&mut samples, 48000);
    assert!(samples.iter().any(|s| *s != 1.0));
}

#[test]
fn test_vibrato() {
    let mut vibrato = VibratoFilter::new(5.0, 0.5);
    let mut samples = vec![1.0, 1.0, 1.0, 1.0];
    vibrato.apply(&mut samples, 48000);
    assert!(samples.iter().any(|s| *s != 1.0));
}

#[test]
fn test_rotation() {
    let mut rotation = RotationFilter::new(5.0);
    let mut samples = vec![1.0, 1.0, 1.0, 1.0];
    rotation.apply(&mut samples, 48000);
    // Stereo channels should be affected differently
    assert!(samples[0] != samples[1] || samples[0] != 1.0);
}

#[test]
fn test_channel_mix() {
    let mix = ChannelMixFilter::mono();
    let mut samples = vec![1.0, 0.0];
    mix.apply(&mut samples, 2);
    assert!((samples[0] - 0.5).abs() < 0.001);
    assert!((samples[1] - 0.5).abs() < 0.001);

    let karaoke = ChannelMixFilter::karaoke();
    let mut samples = vec![1.0, 1.0];
    karaoke.apply(&mut samples, 2);
    assert!((samples[0]).abs() < 0.001);
}

#[test]
fn test_low_pass() {
    let mut lp = LowPassFilter::new(0.5);
    let mut samples = vec![1.0, 1.0, 1.0, 1.0];
    lp.apply(&mut samples, 48000);
    assert!((samples[0] - 0.5).abs() < 0.001);
}

#[test]
fn test_distortion() {
    let dist = DistortionFilter::new(0.5, 1.0);
    let mut samples = vec![1.0, -1.0, 0.5];
    dist.apply(&mut samples);
    for s in &samples {
        assert!(*s >= -1.0 && *s <= 1.0);
    }
}

#[test]
fn test_compression() {
    let mut comp = CompressionFilter::default();
    let mut samples = vec![1.0, 1.0, 0.1, 0.1];
    comp.apply(&mut samples, 48000);
    assert!(samples[0] <= 1.0);
}

#[test]
fn test_timescale() {
    let ts = TimescaleFilter::new(1.0, 1.0, 1.0);
    let mut samples = vec![0.1, -0.1, 0.5, -0.5];
    ts.apply(&mut samples);
    assert_eq!(samples, vec![0.1, -0.1, 0.5, -0.5]);
}

#[test]
fn test_pipeline_config() {
    let config = PipelineConfig::default();
    assert_eq!(config.buffer_duration_ms, 5000);
    assert_eq!(config.opus_bitrate, 128);
    assert_eq!(config.volume, 100.0);
}

#[test]
fn test_frame_buffer() {
    use crate::audio::pipeline::FrameBuffer;
    let mut buffer = FrameBuffer::new(100);
    buffer.push(vec![0.1f32; 1920]);
    buffer.push(vec![0.2f32; 1920]);
    assert_eq!(buffer.duration_ms(), 40);
    let frame = buffer.pop().unwrap();
    assert_eq!(frame[0], 0.1);
}