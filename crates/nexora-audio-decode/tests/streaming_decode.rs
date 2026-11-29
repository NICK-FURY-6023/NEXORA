use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn write_test_wav(path: &Path, sample_rate: u32, frames: usize) {
    let mut data = Vec::with_capacity(44 + frames * 2);
    data.extend_from_slice(b"RIFF");
    data.extend_from_slice(&(36 + frames as u32 * 2).to_le_bytes());
    data.extend_from_slice(b"WAVEfmt ");
    data.extend_from_slice(&16u32.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&1u16.to_le_bytes());
    data.extend_from_slice(&sample_rate.to_le_bytes());
    data.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    data.extend_from_slice(&2u16.to_le_bytes());
    data.extend_from_slice(&16u16.to_le_bytes());
    data.extend_from_slice(b"data");
    data.extend_from_slice(&(frames as u32 * 2).to_le_bytes());
    for i in 0..frames {
        let value = ((i as f32 / frames as f32) * std::f32::consts::TAU).sin() * 0.5;
        data.extend_from_slice(&((value * 32767.0) as i16).to_le_bytes());
    }
    fs::write(path, data).unwrap();
}

fn unique_wav() -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("nexora-stream-decode-{unique}.wav"))
}

fn unique_path(suffix: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("nexora-stream-decode-{unique}.{suffix}"))
}

#[test]
fn the_streaming_decoder_reads_the_same_samples_as_the_whole_file_decoder() {
    let path = unique_wav();
    write_test_wav(&path, 44_100, 8_192);

    let whole = nexora_audio_decode::decode_file(&path).unwrap();

    let mut decoder = nexora_audio_decode::StreamingDecoder::open(&path).unwrap();
    let mut streamed = Vec::new();
    let mut chunks = 0;
    while let Some(chunk) = decoder.next_chunk().unwrap() {
        streamed.extend_from_slice(&chunk.samples);
        chunks += 1;
    }

    let _ = fs::remove_file(&path);

    assert_eq!(whole.format.sample_rate, 44_100);
    assert_eq!(whole.format.channels, 1);
    assert_eq!(whole.samples, streamed);
    assert!(chunks > 1, "the file is read in more than one block");
    assert_eq!(decoder.skipped_packets(), 0);
}

#[test]
fn a_damaged_file_reports_the_packets_it_skipped() {
    let path = unique_path("ogg");
    let samples: Vec<f32> = (0..48_000)
        .map(|index| ((index as f32 / 48_000.0) * std::f32::consts::TAU * 4.0).sin() * 0.2)
        .collect();
    let packets = nexora_audio_codec::encode_opus_packets(48_000, 1, &samples).unwrap();
    nexora_audio_codec::write_ogg_opus(&path, 48_000, 1, &packets).unwrap();

    // Damage the middle of the file so the container checksum no longer
    // matches the content.
    let mut bytes = fs::read(&path).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 0xff;
    bytes[middle + 1] ^= 0xff;
    fs::write(&path, &bytes).unwrap();

    let decoded = nexora_audio_decode::decode_file(&path);
    let _ = fs::remove_file(&path);

    match decoded {
        Ok(decoded) => assert!(
            decoded.skipped_packets > 0,
            "the damaged region is reported, not hidden"
        ),
        Err(error) => {
            // A file that cannot be read at all reports the failure instead
            // of returning partial audio.
            assert!(
                matches!(error, nexora_error::NexoraError::Audio { .. }),
                "a damaged file reports an audio error, got {error:?}"
            );
        }
    }
}

#[test]
fn the_decoder_seeks_forward_to_a_position() {
    let path = unique_wav();
    write_test_wav(&path, 48_000, 48_000);

    let mut decoder = nexora_audio_decode::StreamingDecoder::open(&path).unwrap();
    decoder.seek_to(500).unwrap();
    let position = decoder.position_ms();
    let frames = decoder.frames_decoded();

    let _ = fs::remove_file(&path);

    assert!(
        (490..=510).contains(&position),
        "the decoder sits at the requested position, got {position}"
    );
    assert!(
        frames >= 23_000,
        "the frames before the position are consumed"
    );
}

#[test]
fn the_decoder_refuses_to_seek_backwards() {
    let path = unique_wav();
    write_test_wav(&path, 48_000, 48_000);

    let mut decoder = nexora_audio_decode::StreamingDecoder::open(&path).unwrap();
    decoder.seek_to(500).unwrap();
    let error = decoder
        .seek_to(100)
        .expect_err("a backwards seek is refused");

    let _ = fs::remove_file(&path);

    assert!(
        matches!(error, nexora_error::NexoraError::InvalidInput { .. }),
        "a backwards seek is an input error, got {error:?}"
    );
}

#[test]
fn a_missing_file_is_reported() {
    let error = nexora_audio_decode::StreamingDecoder::open(Path::new("missing-file.wav"))
        .expect_err("a missing file is refused");
    assert!(
        matches!(error, nexora_error::NexoraError::Io { .. }),
        "a missing file is an input/output error, got {error:?}"
    );
}
