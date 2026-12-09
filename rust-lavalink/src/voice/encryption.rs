//! Discord voice encryption: AEAD_XSALSA20_POLY1305, DAVE protocol end-to-end encryption.

use crate::error::{LavalinkError, Result};
use sodiumoxide::crypto::secretbox;
use sodiumoxide::crypto::secretbox::{Key, Nonce};
use sodiumoxide::randombytes::randombytes;

/// Voice encryption keys from Discord voice server.
#[derive(Debug, Clone)]
pub struct VoiceEncryptionKey {
    /// The encryption key (base64 decoded)
    pub key: Vec<u8>,
    /// The nonce (IV)
    pub nonce: Vec<u8>,
}

/// DAVE (Discord Audio Voice Encryption) using XSalsa20-Poly1305.
#[derive(Debug, Clone)]
pub struct DaveEncryption {
    key: Key,
}

impl DaveEncryption {
    /// Create a new DAVE encryption instance from a key.
    pub fn new(key_bytes: &[u8]) -> Result<Self> {
        if key_bytes.len() != 32 {
            return Err(LavalinkError::Encryption(
                "DAVE key must be 32 bytes".to_string(),
            ));
        }
        let key = Key::from_slice(key_bytes).ok_or_else(|| {
            LavalinkError::Encryption("Failed to create key from slice".to_string())
        })?;
        Ok(Self { key })
    }

    /// Encrypt an Opus packet with XSalsa20-Poly1305.
    /// Prepends the nonce to the ciphertext.
    pub fn encrypt(&self, plaintext: &[u8]) -> Vec<u8> {
        let nonce_bytes = randombytes(24);
        let nonce = Nonce::from_slice(&nonce_bytes).expect("Failed to create nonce");
        let ciphertext = secretbox::seal(plaintext, &nonce, &self.key);
        let mut result = nonce_bytes;
        result.extend_from_slice(&ciphertext);
        result
    }

    /// Decrypt an Opus packet.
    /// Expects nonce (24 bytes) prepended to ciphertext.
    pub fn decrypt(&self, data: &[u8]) -> Result<Vec<u8>> {
        if data.len() < 24 {
            return Err(LavalinkError::Encryption(
                "Encrypted data too short".to_string(),
            ));
        }
        let nonce = Nonce::from_slice(&data[..24]).ok_or_else(|| {
            LavalinkError::Encryption("Failed to create nonce from slice".to_string())
        })?;
        let ciphertext = &data[24..];
        secretbox::open(ciphertext, &nonce, &self.key)
            .map_err(|_| LavalinkError::Encryption("Decryption failed".to_string()))
    }

    /// Create an encrypted voice packet with XTCP header.
    /// Header: 0x78 (type), sequence (2 bytes), timestamp (4 bytes), SSRC (4 bytes)
    pub fn create_voice_packet(
        &self,
        opus_data: &[u8],
        sequence: u16,
        timestamp: u32,
        ssrc: u32,
    ) -> Vec<u8> {
        let mut header = Vec::with_capacity(12);
        header.push(0x78); // XT header
        header.push(0x78); // XT header
        header.push((sequence >> 8) as u8);
        header.push(sequence as u8);
        header.push((timestamp >> 24) as u8);
        header.push((timestamp >> 16) as u8);
        header.push((timestamp >> 8) as u8);
        header.push(timestamp as u8);
        header.push((ssrc >> 24) as u8);
        header.push((ssrc >> 16) as u8);
        header.push((ssrc >> 8) as u8);
        header.push(ssrc as u8);

        let encrypted = self.encrypt(opus_data);
        header.extend_from_slice(&encrypted);
        header
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dave_encrypt_decrypt() {
        let key_bytes = [0u8; 32];
        let dave = DaveEncryption::new(&key_bytes).unwrap();

        let plaintext = b"Hello, Discord voice!";
        let encrypted = dave.encrypt(plaintext);
        assert!(encrypted.len() > plaintext.len()); // Nonce + ciphertext
        assert!(encrypted.len() >= 24); // At least nonce size

        let decrypted = dave.decrypt(&encrypted).unwrap();
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn test_dave_invalid_key() {
        let key_bytes = [0u8; 16]; // Wrong size
        let result = DaveEncryption::new(&key_bytes);
        assert!(result.is_err());
    }

    #[test]
    fn test_dave_decrypt_invalid() {
        let key_bytes = [0u8; 32];
        let dave = DaveEncryption::new(&key_bytes).unwrap();
        let result = dave.decrypt(&[0u8; 10]); // Too short
        assert!(result.is_err());
    }

    #[test]
    fn test_voice_packet_creation() {
        let key_bytes = [0u8; 32];
        let dave = DaveEncryption::new(&key_bytes).unwrap();

        let opus_data = b"fake opus data";
        let packet = dave.create_voice_packet(opus_data, 1, 1000, 12345);

        // Header: 12 bytes + encrypted data
        assert!(packet.len() >= 12);
        assert_eq!(packet[0], 0x78);
        assert_eq!(packet[1], 0x78);
        assert_eq!(packet[2], 0); // sequence high byte
        assert_eq!(packet[3], 1); // sequence low byte
    }
}