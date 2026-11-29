use std::path::Path;

use nexora_audio_decode::{NexoraDecoder, NexoraResult};

#[test]
fn a_wav_can_be_decoded_in_bounded_frames() {
    let decoder = NexoraDecoder::open(Path::new("tests/fixtures/sample.wav")).unwrap();
    let frames: Vec<_> = decoder
        .into_iter()
        .take(4)
        .collect::<NexoraResult<Vec<_>>>()
        .unwrap();
    assert_eq!(frames.len(), 4);
    assert!(frames.iter().all(|frame| frame.len() <= 4096));
}
