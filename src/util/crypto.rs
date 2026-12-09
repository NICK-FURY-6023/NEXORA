//! Constant-time comparison and cryptographic helpers.

use sha2::{Digest, Sha256};

/// Compare two byte slices without an early exit.
#[must_use]
pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut difference = 0_u8;
    for (left, right) in left.iter().zip(right) {
        difference |= left ^ right;
    }
    difference == 0
}

/// Compare two strings without an early exit.
#[must_use]
pub fn constant_time_str_eq(left: &str, right: &str) -> bool {
    constant_time_eq(left.as_bytes(), right.as_bytes())
}

/// Hash bytes with SHA-256.
#[must_use]
pub fn sha256(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// Hash bytes with SHA-256 and return lowercase hexadecimal.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(sha256(bytes))
}

/// Generate a cryptographically random, URL-safe session identifier.
#[must_use]
pub fn random_session_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// Install the process-wide rustls crypto provider.
///
/// The HTTP client is built without a bundled provider, and `rustls` refuses to
/// build a client configuration until one is installed. Calling this more than
/// once is harmless.
// `ring` is deprecated in rustls 0.23.48 because it lacks post-quantum key
// exchange. The alternative (`aws-lc-rs`) needs cmake and a C toolchain, so
// `ring` stays: it is pure enough to build everywhere and TLS 1.3 to the
// streaming hosts does not require PQ.
#[allow(deprecated)]
pub fn install_tls_provider() {
    if rustls::crypto::CryptoProvider::get_default().is_some() {
        return;
    }
    // `install_default` only fails when another provider won the race.
    let _ = rustls::crypto::ring::default_provider().install_default();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constant_time_comparison_handles_equal_and_unequal_values() {
        assert!(constant_time_str_eq("secret", "secret"));
        assert!(!constant_time_str_eq("secret", "secreT"));
        assert!(!constant_time_str_eq("secret", "secret-long"));
    }

    #[test]
    fn hashes_are_stable() {
        assert_eq!(
            sha256_hex(b"lavalink"),
            "b326a3d9025abc0ae58074529dfe89c3f348fc5be0b618e5a9c5325e69196a09"
        );
    }
}
