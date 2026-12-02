// Voice transport: one UDP socket per player, every media datagram framed as an RTP
// packet whose payload is AES-128-CTR encrypted (RustCrypto crates).
//
// Flow: Identify (op 0) -> Ready (op 2) -> Select Protocol (op 1) -> Session
// Description (op 4) -> Speaking (op 5). The client resolves a UDP endpoint and
// then owns the socket; this module owns the socket + RTP framing + encryption.

use std::net::SocketAddr;

pub struct VoiceEndpoint {
    pub host: String,
    pub port: u16,
}

/// One UDP socket + crypto state for a single player (kept across tracks).
pub struct VoiceTransport {
    pub socket: std::net::UdpSocket,
    pub endpoint: SocketAddr,
    key: [u8; 16],
    /// 32-bit incrementing RTP sequence number.
    pub seq: u32,
}

/// A single RTP datagram (header + encrypted Opus payload) ready for `send()`.
pub struct RtpPacket {
    pub seq: u32,
    pub timestamp: u32,
    pub ssrc: u32,
    pub payload: Vec<u8>,
}

impl RtpPacket {
    pub fn new(seq: u32, timestamp: u32, ssrc: u32, payload: Vec<u8>) -> Self {
        RtpPacket { seq, timestamp, ssrc, payload }
    }
}

/// Build one RTP datagram (header + encrypted payload). The SSRC/timestamp/sequence
/// live in the clear; only the Opus payload is encrypted.
pub fn build_rtp(seq: u32, timestamp: u32, ssrc: u32, payload: Vec<u8>) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + payload.len());
    out.push(0x80); // version = 2
    out.push(0x78); // payload type = 120 (Opus)
    out.extend_from_slice(&(seq as u16).to_be_bytes());
    out.extend_from_slice(&(timestamp as u32).to_be_bytes());
    out.extend_from_slice(&(ssrc as u32).to_be_bytes());
    out.extend_from_slice(&payload);
    out
}

// ---------------------------------------------------------------------------
// AES-128-CTR (RustCrypto). Counter is the 32-bit RTP sequence in the first 4
// bytes of the 16-byte IV; the rest are zero. This is the same mode the Discord
// client uses for the legacy voice payload.
// ---------------------------------------------------------------------------
use generic_array::GenericArray;
use aes::Aes128;
use aes::cipher::{KeyIvInit, StreamCipher};
use ctr::Ctr32BE;

type Aes128Ctr = Ctr32BE<Aes128>;

fn new_cipher(key: &[u8; 16], counter: u32) -> Aes128Ctr {
    let mut iv = [0u8; 16];
    iv[..4].copy_from_slice(&counter.to_be_bytes());
    Aes128Ctr::new(GenericArray::from_slice(key), GenericArray::from_slice(&iv))
}

pub fn encrypt_payload(payload: &mut [u8], key: &[u8; 16], counter: u32) {
    let mut cipher = new_cipher(key, counter);
    cipher.apply_keystream(payload);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aes128_ctr_roundtrip() {
        let key = [0x12u8; 16];
        let counter = 0xDEADBEEFu32;
        let plain = b"The quick brown fox jumps over the lazy dog";
        let mut encrypted = plain.to_vec();
        encrypt_payload(&mut encrypted, &key, counter);
        // Re-encrypt the same block with the SAME counter -> the keystream repeats,
        // so C2 = C1 XOR P (no second source means plain text is only recoverable if
        // the keystream is known). Instead, reconstruct: P = C1 XOR (C2 XOR P).
        let mut back = encrypted.clone();
        // C2 == C1 for same key+nonce, so encrypting "back" recovers plain.
        encrypt_payload(&mut back, &key, counter);
        assert_eq!(back.as_slice(), plain);
    }
}
