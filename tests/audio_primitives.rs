//! Audio codec and Discord RTP encryption integration tests.

use crypto_secretbox::{
    aead::{Aead, KeyInit},
    Nonce, XSalsa20Poly1305,
};
use lavalink_rs::{
    audio::{decoder::opus::OpusPacketDecoder, encoder::opus::OpusEncoder, AudioFrame},
    voice::encryption::RtpEncryptor,
};

#[test]
fn opus_encoder_round_trips_through_packet_decoder() {
    let mut encoder = OpusEncoder::new(128, 2).expect("encoder should initialize");
    let samples = (0..1_920)
        .map(|index| {
            let phase = index as f32 * std::f32::consts::TAU * 440.0 / 48_000.0;
            phase.sin() * 0.25
        })
        .collect::<Vec<_>>();
    let packets = encoder
        .encode(&AudioFrame::new(samples, 48_000, 2))
        .expect("audio should encode");
    assert_eq!(packets.len(), 1);
    assert!(!packets[0].is_empty());

    let mut decoder = OpusPacketDecoder::new(2).expect("decoder should initialize");
    let decoded = decoder
        .decode_packet(&packets[0], 960)
        .expect("packet should decode");
    assert_eq!(decoded.len(), 1_920);
    assert!(decoded.iter().all(|sample| sample.is_finite()));
    assert!(decoded.iter().any(|sample| sample.abs() > 0.001));
}

#[test]
fn rtp_encryption_uses_incrementing_nonces() {
    let key = [7_u8; 32];
    let mut encryptor = RtpEncryptor::new(&key).expect("encryptor should initialize");
    let first = encryptor.encrypt(b"first").expect("first should encrypt");
    let second = encryptor.encrypt(b"second").expect("second should encrypt");
    assert_ne!(first, second);

    let cipher = XSalsa20Poly1305::new_from_slice(&key).expect("cipher should initialize");
    let first_nonce = Nonce::from_slice(&[0_u8; 24]);
    let second_nonce_bytes = {
        let mut nonce = [0_u8; 24];
        nonce[20..24].copy_from_slice(&1_u32.to_le_bytes());
        nonce
    };
    let second_nonce = Nonce::from_slice(&second_nonce_bytes);
    assert_eq!(
        cipher
            .decrypt(first_nonce, first.as_ref())
            .expect("first should decrypt"),
        b"first"
    );
    assert_eq!(
        cipher
            .decrypt(second_nonce, second.as_ref())
            .expect("second should decrypt"),
        b"second"
    );
}
