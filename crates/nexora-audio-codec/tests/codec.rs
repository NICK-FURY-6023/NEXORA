use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

fn unique_path(suffix: &str) -> std::path::PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("nexora-{suffix}-{unique}"))
}

#[test]
fn writes_pcm16_wav_header_and_samples() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("nexora-wav-{unique}.wav"));
    let samples = vec![0.0f32, 0.5, -0.5, 1.0, -1.0];
    nexora_audio_codec::write_wav(&path, 48_000, 1, &samples).unwrap();
    let bytes = fs::read(&path).unwrap();
    let _ = fs::remove_file(&path);
    assert_eq!(&bytes[0..4], b"RIFF");
    assert_eq!(&bytes[8..12], b"WAVE");
    assert_eq!(&bytes[36..40], b"data");
    assert_eq!(bytes.len(), 44 + samples.len() * 2);
}

#[test]
fn a_failed_wav_write_leaves_the_previous_file_intact() {
    let directory = unique_path("wav-atomic-failure");
    fs::create_dir_all(&directory).unwrap();
    // A directory in place of the target file makes the final rename fail
    // after the temporary file was written.
    let blocked = directory.join("blocked.wav");
    fs::create_dir_all(&blocked).unwrap();

    let error = nexora_audio_codec::write_wav(&blocked, 48_000, 1, &[0.25]);
    assert!(error.is_err(), "the write must report the failure");

    // The previous content is untouched and no temporary file is left behind.
    assert!(blocked.is_dir());
    let entries: Vec<_> = fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(entries, vec!["blocked.wav".to_string()]);
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn a_wav_write_leaves_no_temporary_file_behind() {
    let directory = unique_path("wav-atomic-dir");
    fs::create_dir_all(&directory).unwrap();
    let path = directory.join("output.wav");
    nexora_audio_codec::write_wav(&path, 48_000, 1, &[0.25, -0.25]).unwrap();

    let entries: Vec<_> = fs::read_dir(&directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(entries, vec!["output.wav".to_string()]);
    let _ = fs::remove_dir_all(&directory);
}

#[test]
fn an_ogg_write_replaces_an_existing_file() {
    let path = unique_path("opus-atomic.opus");
    let samples: Vec<f32> = (0..1920)
        .map(|index| ((index as f32 / 1920.0) * std::f32::consts::TAU).sin() * 0.2)
        .collect();
    let packets = nexora_audio_codec::encode_opus_packets(48_000, 1, &samples).unwrap();

    nexora_audio_codec::write_ogg_opus(&path, 48_000, 1, &packets).unwrap();
    let first = fs::read(&path).unwrap();
    nexora_audio_codec::write_ogg_opus(&path, 48_000, 1, &packets).unwrap();
    let second = fs::read(&path).unwrap();
    let _ = fs::remove_file(&path);

    assert_eq!(&first[0..4], b"OggS");
    assert_eq!(first, second);
}

#[test]
fn opus_encoder_pads_a_partial_final_frame() {
    let samples = vec![0.1f32; 48_001];
    let packets = nexora_audio_codec::encode_opus_packets(48_000, 1, &samples).unwrap();
    assert_eq!(packets.len(), 51);
}

#[test]
fn encodes_opus_packets_and_writes_ogg_container() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("nexora-opus-{unique}.opus"));
    let samples: Vec<f32> = (0..9600)
        .map(|i| ((i as f32 / 9600.0) * std::f32::consts::TAU * 8.0).sin() * 0.2)
        .collect();
    let packets = nexora_audio_codec::encode_opus_packets(48_000, 1, &samples).unwrap();
    assert!(!packets.is_empty());
    assert!(packets.iter().any(|packet| !packet.is_empty()));

    nexora_audio_codec::write_ogg_opus(&path, 48_000, 1, &packets).unwrap();
    let bytes = fs::read(&path).unwrap();
    let _ = fs::remove_file(&path);
    assert_eq!(&bytes[0..4], b"OggS");
    assert!(bytes.windows(8).any(|window| window == b"OpusHead"));
    assert!(bytes.windows(8).any(|window| window == b"OpusTags"));
}

#[test]
fn the_reusable_encoder_produces_the_same_packets_as_the_one_shot_encoder() {
    let samples: Vec<f32> = (0..9600)
        .map(|index| ((index as f32 / 9600.0) * std::f32::consts::TAU * 8.0).sin() * 0.2)
        .collect();

    let one_shot = nexora_audio_codec::encode_opus_packets(48_000, 1, &samples).unwrap();

    let mut encoder = nexora_audio_codec::OpusStreamEncoder::new(48_000, 1).unwrap();
    let (streamed, remainder) = encoder.encode(&samples).unwrap();

    assert!(remainder.is_empty());
    assert_eq!(one_shot, streamed);
}

#[test]
fn the_reusable_encoder_carries_the_samples_over_between_calls() {
    let frame = nexora_audio_codec::opus_frame_samples(48_000, 1);
    let mut encoder = nexora_audio_codec::OpusStreamEncoder::new(48_000, 1).unwrap();

    let (packets, remainder) = encoder.encode(&vec![0.25f32; frame + 10]).unwrap();
    assert_eq!(packets.len(), 1);
    assert_eq!(remainder.len(), 10);

    let (packets, remainder) = encoder.encode(&remainder).unwrap();
    assert!(packets.is_empty());
    assert_eq!(remainder.len(), 10);
}

#[test]
fn the_reusable_decoder_reads_back_what_the_encoder_wrote() {
    let samples: Vec<f32> = (0..4800)
        .map(|index| ((index as f32 / 4800.0) * std::f32::consts::TAU * 4.0).sin() * 0.2)
        .collect();
    let packets = nexora_audio_codec::encode_opus_packets(48_000, 1, &samples).unwrap();

    let mut decoder = nexora_audio_codec::OpusStreamDecoder::new(48_000, 1).unwrap();
    let mut decoded = Vec::new();
    for packet in &packets {
        decoded.extend_from_slice(&decoder.decode_packet(packet).unwrap());
    }

    assert_eq!(decoded.len(), packets.len() * 960);
    // The decoded signal follows the original one closely enough to show
    // that the packets carry the audio and not noise.
    let correlation: f32 = decoded
        .iter()
        .zip(samples.iter())
        .map(|(left, right)| left * right)
        .sum();
    let energy: f32 = decoded.iter().map(|value| value * value).sum();
    assert!(
        energy > 0.0 && correlation > 0.0,
        "the decoded signal carries the encoded tone"
    );
}

#[test]
fn a_damaged_opus_packet_is_reported() {
    let mut decoder = nexora_audio_codec::OpusStreamDecoder::new(48_000, 1).unwrap();
    let error = decoder
        .decode_packet(&[0xff, 0xff, 0xff, 0xff, 0xff])
        .expect_err("a damaged packet is refused");
    assert!(
        matches!(error, nexora_error::NexoraError::Audio { .. }),
        "a damaged packet is an audio error, got {error:?}"
    );
}

#[test]
fn a_codec_without_channels_is_refused() {
    assert!(nexora_audio_codec::OpusStreamEncoder::new(48_000, 0).is_err());
    assert!(nexora_audio_codec::OpusStreamDecoder::new(48_000, 0).is_err());
}
