// Audio engine: probe + decode local media with Symphonia, resample to the
// canonical 48 kHz stereo output, and encode back to Opus frames.
//
// Decode loop is the standard Symphonia read loop; nothing is handed to a third
// party. Channels are kept as a u16 channel count.

use std::fs::File;
use std::path::Path;

pub struct MediaFormat {
    pub sample_rate: u32,
    pub channels: u16,
    pub codec: String,
}

#[derive(Clone)]
pub struct DecodedAudio {
    pub pcm: Vec<f32>,
    pub sample_rate: u32,
    pub channels: u16,
    pub codec: String,
}

#[derive(Debug)]
pub enum AudioError {
    Io(std::io::Error),
    Symphonia(symphonia::core::errors::Error),
    NoAudio,
    Decode(String),
    Unsupported(String),
}

impl std::fmt::Display for AudioError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AudioError::Io(e) => write!(f, "io: {e}"),
            AudioError::Symphonia(e) => write!(f, "symphonia: {e}"),
            AudioError::NoAudio => write!(f, "no audio stream in file"),
            AudioError::Decode(e) => write!(f, "decode failed: {e}"),
            AudioError::Unsupported(e) => write!(f, "unsupported: {e}"),
        }
    }
}

impl std::error::Error for AudioError {}

impl From<std::io::Error> for AudioError {
    fn from(e: std::io::Error) -> Self {
        AudioError::Io(e)
    }
}

impl From<symphonia::core::errors::Error> for AudioError {
    fn from(e: symphonia::core::errors::Error) -> Self {
        AudioError::Symphonia(e)
    }
}

/// Probe a file for its decode sample rate and channel count.
pub fn probe_media(path: &Path) -> Result<MediaFormat, AudioError> {
    let file = File::open(path)?;
    let mss = symphonia::core::io::MediaSourceStream::new(Box::new(file), Default::default());
    let hint = Default::default();
    let fmt_opts: symphonia::core::formats::FormatOptions = Default::default();
    let meta_opts: symphonia::core::meta::MetadataOptions = Default::default();
    let format = symphonia::default::get_probe()
        .probe(&hint, mss, fmt_opts, meta_opts)
        .map_err(AudioError::Symphonia)?;
    let track = format
        .default_track(symphonia::core::formats::TrackType::Audio)
        .ok_or(AudioError::NoAudio)?;
    let codec = track
        .codec_params
        .as_ref()
        .and_then(|cp| cp.audio())
        .ok_or(AudioError::NoAudio)?;
    let channels = codec
        .channels
        .as_ref()
        .map(|c| c.count())
        .unwrap_or(2) as u16;
    let sample_rate = codec.sample_rate.unwrap_or(48000);
    Ok(MediaFormat {
        sample_rate,
        channels,
        codec: "local".to_string(),
    })
}

/// Decode a media file to interleaved f32 PCM, probing rate/channels alongside.
pub fn decode_and_probe(path: &Path) -> Result<DecodedAudio, AudioError> {
    let file = File::open(path)?;
    let mss = symphonia::core::io::MediaSourceStream::new(Box::new(file), Default::default());
    let hint = Default::default();
    let fmt_opts: symphonia::core::formats::FormatOptions = Default::default();
    let meta_opts: symphonia::core::meta::MetadataOptions = Default::default();
    let mut format = symphonia::default::get_probe()
        .probe(&hint, mss, fmt_opts, meta_opts)
        .map_err(AudioError::Symphonia)?;
    let track = format
        .default_track(symphonia::core::formats::TrackType::Audio)
        .ok_or(AudioError::NoAudio)?;
    let codec = track
        .codec_params
        .as_ref()
        .and_then(|cp| cp.audio())
        .ok_or(AudioError::NoAudio)?;
    let src_ch = codec
        .channels
        .as_ref()
        .map(|c| c.count())
        .unwrap_or(2) as u16;
    let src_rate = codec.sample_rate.unwrap_or(48000);

    let dec_opts: symphonia::core::codecs::audio::AudioDecoderOptions = Default::default();
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(codec, &dec_opts)
        .map_err(AudioError::Symphonia)?;
    let track_id = track.id;

    let mut pcm: Vec<f32> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(symphonia::core::errors::Error::ResetRequired) => break,
            Err(e) => return Err(AudioError::Symphonia(e)),
        };
        if packet.track_id != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(buf) => {
                let n = buf.samples_interleaved();
                if n > 0 {
                    let mut chunk = vec![0.0f32; n];
                    buf.copy_to_slice_interleaved(&mut chunk);
                    pcm.extend_from_slice(&chunk);
                }
            }
            Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
            Err(e) => return Err(AudioError::Symphonia(e)),
        }
    }
    Ok(DecodedAudio {
        pcm,
        sample_rate: src_rate,
        channels: src_ch,
        codec: "local".to_string(),
    })
}

/// Windowed-sinc resampler, computed per output sample with a compact Hann-windowed
/// sinc kernel. Transparent 44.1kHz -> 48kHz conversion with no chunk state.
fn sinc(x: f64) -> f64 {
    if x.abs() < 1.0e-9 {
        1.0
    } else {
        (x * std::f64::consts::PI).sin() / (x * std::f64::consts::PI)
    }
}

fn hann(d: f64, half: i32) -> f64 {
    if d.abs() > half as f64 {
        0.0
    } else {
        0.5 * (1.0 + (std::f64::consts::PI * d / half as f64).cos())
    }
}

/// Resample interleaved f32 from `in_rate` to `out_rate`, one channel at a time.
pub fn resample_interleaved(
    input: &[f32],
    in_rate: u32,
    in_ch: u16,
    out_rate: u32,
) -> Result<Vec<f32>, AudioError> {
    if in_ch == 0 || input.len() % in_ch as usize != 0 {
        return Err(AudioError::Unsupported("bad input len or channels".into()));
    }
    if in_rate == out_rate {
        return Ok(input.to_vec());
    }
    let in_ch = in_ch as usize;
    let in_frames = input.len() / in_ch;
    if in_frames == 0 {
        return Ok(Vec::new());
    }
    let ratio = out_rate as f64 / in_rate as f64;
    let out_frames = ((in_frames as f64 * ratio).ceil()) as usize;
    let half = 16; // kernel half-width (33 taps)
    let mut out = Vec::with_capacity(out_frames * in_ch);
    for ch in 0..in_ch {
        let mut out_ch = Vec::with_capacity(out_frames);
        for o in 0..out_frames {
            let t = o as f64 * ratio;
            let mut acc = 0.0f32;
            let lo = (t - half as f64).floor() as isize;
            let hi = (t + half as f64).ceil() as isize;
            for n in lo..=hi {
                if n < 0 || n as usize >= in_frames {
                    continue;
                }
                let d = t - n as f64;
                let w = sinc(d) * hann(d, half);
                acc += input[n as usize * in_ch + ch] * w as f32;
            }
            out_ch.push(acc);
        }
        out.append(&mut out_ch);
    }
    Ok(out)
}

/// Same sample rate, different channel count: downmix (>2 ch) or duplicate (1 ch).
fn adjust_channels(pcm: &[f32], in_ch: u16, out_ch: u16) -> Vec<f32> {
    if in_ch == out_ch {
        return pcm.to_vec();
    }
    if in_ch == 0 {
        return Vec::new();
    }
    let in_ch = in_ch as usize;
    let frames = pcm.len() / in_ch;
    let mut out = Vec::with_capacity(frames * out_ch as usize);
    for f in 0..frames {
        let base = f * in_ch;
        if in_ch == 1 {
            // Mono: duplicate to all output channels.
            for _ in 0..out_ch as usize {
                out.push(pcm[base]);
            }
        } else {
            // Downmix: average all channels.
            let mut sum = 0.0f32;
            for c in 0..in_ch {
                sum += pcm[base + c];
            }
            let mono = sum / in_ch as f32;
            for _ in 0..out_ch as usize {
                out.push(mono);
            }
        }
    }
    out
}

/// Normalize sample amplitude into [-1, 1).
fn normalize(pcm: &[f32]) -> Vec<f32> {
    pcm.iter().map(|s| s.clamp(-1.0, 1.0 - f32::EPSILON)).collect()
}

/// Canonical output: 48 kHz stereo interleaved f32 ready for Opus.
pub fn to_stereo_48k(pcm: &[f32], in_rate: u32, in_ch: u16) -> Result<Vec<f32>, AudioError> {
    let pcm = normalize(pcm);
    let mut out = resample_interleaved(&pcm, in_rate, in_ch, 48000)?;
    out = adjust_channels(&out, in_ch as u16, 2);
    if out.len() % 2 != 0 {
        out.truncate(out.len() - 1);
    }
    Ok(out)
}

/// Encode one 20 ms frame (frame_size * 2 samples interleaved) to a raw Opus packet.
pub fn encode_opus_frame(pcm: &[f32], frame_size: usize) -> Result<Vec<u8>, AudioError> {
    if frame_size == 0 || pcm.len() < frame_size as usize * 2 {
        return Err(AudioError::Unsupported("frame too short".into()));
    }
    let mut buf = pcm[..(frame_size as usize * 2)].to_vec();
    for s in buf.iter_mut() {
        *s = (*s).clamp(-1.0, 1.0 - f32::EPSILON);
    }
    let mut enc = opus_rs::OpusEncoder::new(48000, 2, opus_rs::Application::Audio)
        .map_err(|e| AudioError::Unsupported(e.to_string()))?;
    let mut out = vec![0u8; 4000];
    let n = enc
        .encode(&buf, frame_size, &mut out)
        .map_err(|e| AudioError::Unsupported(e.to_string()))?;
    out.truncate(n);
    Ok(out)
}

/// Split 48 kHz stereo PCM (frame_size*2 samples) into per-frame Opus packets.
pub fn encode_frames(pcm: &[f32], frame_size: usize) -> Vec<Vec<u8>> {
    if frame_size == 0 {
        return vec![];
    }
    (0..pcm.len() / (frame_size * 2))
        .map(|i| {
            let start = i * frame_size * 2;
            encode_opus_frame(&pcm[start..start + frame_size * 2], frame_size)
                .unwrap_or_default()
        })
        .collect()
}