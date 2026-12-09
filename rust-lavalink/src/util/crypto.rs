//! Cryptographic utilities: AES, SHA, base64, secure random.

use crate::error::{LavalinkError, Result};
use ring::aead;
use ring::rand::{SecureRandom, SystemRandom};
use secrecy::{ExposeSecret, SecretString};
use sha2::{Digest, Sha256};
use std::time::{SystemTime, UNIX_EPOCH};

/// Generate a secure random session ID.
pub fn generate_session_id() -> String {
    let mut rng = SystemRandom::new();
    let mut bytes = [0u8; 16];
    rng.fill(&mut bytes).expect("RNG failed");
    hex::encode(bytes)
}

/// Generate a secure random resume key.
pub fn generate_resume_key() -> String {
    let mut rng = SystemRandom::new();
    let mut bytes = [0u8; 32];
    rng.fill(&mut bytes).expect("RNG failed");
    base64::encode(bytes)
}

/// Constant-time password comparison to prevent timing attacks.
pub fn constant_time_compare(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let a_bytes = a.as_bytes();
    let b_bytes = b.as_bytes();
    let mut result = 0u8;
    for i in 0..a_bytes.len() {
        result |= a_bytes[i] ^ b_bytes[i];
    }
    result == 0
}

/// Hash a string using SHA-256.
pub fn sha256_hash(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    let result = hasher.finalize();
    hex::encode(result)
}

/// Encrypt data using AES-GCM (ring).
pub fn aes_gcm_encrypt(key: &[u8], nonce: &[u8], plaintext: &[u8]) -> Result<Vec<u8>> {
    let key = ring::aead::UnboundKey::new(&aead::AES_256_GCM, key)
        .map_err(|_| LavalinkError::Encryption("Failed to create AES key".to_string()))?;
    let nonce = aead::Nonce::try_assume_unique_for_key(nonce)
        .map_err(|_| LavalinkError::Encryption("Invalid nonce".to_string()))?;

    let mut in_out = plaintext.to_vec();
    let aad = aead::Aad::from([]);

    let sealed_key = ring::aead::LessSafeKey::new(key);
    sealed_key
        .seal_in_place_separate_tag(nonce, aad, &mut in_out)
        .map_err(|_| LavalinkError::Encryption("Encryption failed".to_string()))?;

    Ok(in_out)
}

/// Decrypt data using AES-GCM (ring).
pub fn aes_gcm_decrypt(key: &[u8], nonce: &[u8], ciphertext: &[u8]) -> Result<Vec<u8>> {
    let key = ring::aead::UnboundKey::new(&aead::AES_256_GCM, key)
        .map_err(|_| LavalinkError::Encryption("Failed to create AES key".to_string()))?;
    let nonce = aead::Nonce::try_assume_unique_for_key(nonce)
        .map_err(|_| LavalinkError::Encryption("Invalid nonce".to_string()))?;

    let mut in_out = ciphertext.to_vec();
    let aad = aead::Aad::from([]);

    let sealed_key = ring::aead::LessSafeKey::new(key);
    sealed_key
        .open_in_place(nonce, aad, &mut in_out)
        .map_err(|_| LavalinkError::Encryption("Decryption failed".to_string()))?;

    Ok(in_out)
}

/// Get current timestamp in milliseconds.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Get current timestamp in seconds.
pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constant_time_compare() {
        assert!(constant_time_compare("hello", "hello"));
        assert!(!constant_time_compare("hello", "world"));
        assert!(!constant_time_compare("hello", "helloo"));
    }

    #[test]
    fn test_sha256_hash() {
        let hash1 = sha256_hash("test");
        let hash2 = sha256_hash("test");
        assert_eq!(hash1, hash2);
        assert_eq!(hash1.len(), 64);
    }

    #[test]
    fn test_aes_gcm_roundtrip() {
        let key = [0u8; 32];
        let nonce = [0u8; 12];
        let plaintext = b"Hello, Lavalink!";

        let ciphertext = aes_gcm_encrypt(&key, &nonce, plaintext).unwrap();
        let decrypted = aes_gcm_decrypt(&key, &nonce, &ciphertext).unwrap();
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn test_generate_session_id() {
        let id1 = generate_session_id();
        let id2 = generate_session_id();
        assert_ne!(id1, id2);
        assert_eq!(id1.len(), 32);
    }

    #[test]
    fn test_now_ms() {
        let t1 = now_ms();
        std::thread::sleep(std::time::Duration::from_millis(10));
        let t2 = now_ms();
        assert!(t2 > t1);
    }
}