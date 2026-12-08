//! Discord RTP payload encryption.

use crypto_secretbox::{
    aead::{Aead, KeyInit},
    Nonce, XSalsa20Poly1305,
};
use thiserror::Error;

/// RTP encryption failure.
#[derive(Debug, Error)]
pub enum EncryptionError {
    /// The key or nonce had an invalid size.
    #[error("invalid encryption key or nonce size")]
    InvalidSize,
    /// Authenticated encryption failed.
    #[error("RTP encryption failed: {0}")]
    Crypto(String),
}

/// Discord AES/secretbox-compatible RTP encryptor using XSalsa20-Poly1305.
#[derive(Clone)]
pub struct RtpEncryptor {
    cipher: XSalsa20Poly1305,
    nonce: [u8; 24],
}

impl std::fmt::Debug for RtpEncryptor {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RtpEncryptor")
            .field("nonce", &"[redacted]")
            .finish()
    }
}

impl RtpEncryptor {
    /// Create an encryptor from Discord's 32-byte secret key.
    ///
    /// # Errors
    ///
    /// Returns an error when the key size is invalid.
    pub fn new(key: &[u8]) -> Result<Self, EncryptionError> {
        let cipher = XSalsa20Poly1305::new_from_slice(key)
            .map_err(|_| EncryptionError::InvalidSize)?;
        Ok(Self {
            cipher,
            nonce: [0; 24],
        })
    }

    /// Encrypt an RTP payload and increment the nonce.
    ///
    /// # Errors
    ///
    /// Returns an error when authenticated encryption fails.
    pub fn encrypt(&mut self, payload: &[u8]) -> Result<Vec<u8>, EncryptionError> {
        let nonce = Nonce::from_slice(&self.nonce);
        let encrypted = self
            .cipher
            .encrypt(nonce, payload)
            .map_err(|error| EncryptionError::Crypto(error.to_string()))?;
        increment_nonce(&mut self.nonce);
        Ok(encrypted)
    }
}

fn increment_nonce(nonce: &mut [u8; 24]) {
    let counter = u32::from_le_bytes([nonce[20], nonce[21], nonce[22], nonce[23]]);
    let next = counter.wrapping_add(1).to_le_bytes();
    nonce[20..24].copy_from_slice(&next);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypts_and_increments_nonce() {
        let mut encryptor = RtpEncryptor::new(&[7; 32]).expect("encryptor");
        let first = encryptor.encrypt(b"opus").expect("encrypt");
        let second = encryptor.encrypt(b"opus").expect("encrypt");
        assert_ne!(first, second);
        assert_eq!(first.len(), 4 + 16);
    }
}
