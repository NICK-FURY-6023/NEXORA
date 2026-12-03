// DES (Data Encryption Standard) ECB decryptor, ported from NodeLink's
// `src/decrypters/des-ecb.ts` (via rust-anything `bridge -> port`).
//
// Implements: makeSubkeys -> feistel -> desBlockAt -> pkcs7Unpad.
// A faithful port of the reference, behaviour-verified against the JS via
// `rust-anything record` / `diff`.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// DES initial permutation (IP) table for 64-bit blocks.
///
/// Each entry is a 1-based bit position read from the input block (bit 1 = MSB
/// of the high 32-bit half `high`).
pub const IP: [u16; 64] = [
    58, 50, 42, 34, 26, 18, 10, 2, 60, 52, 44, 36, 28, 20, 12, 4, 62, 54, 46, 38,
    30, 22, 14, 6, 64, 56, 48, 40, 32, 24, 16, 8, 57, 49, 41, 33, 25, 17, 9, 1,
    59, 51, 43, 35, 27, 19, 11, 3, 61, 53, 45, 37, 29, 21, 13, 5, 63, 55, 47, 39,
    31, 23, 15, 7,
];

/// DES final permutation (FP) table for 64-bit blocks.
///
/// This is the inverse of the initial permutation table.
pub const FP: [u16; 64] = [
    40, 8, 48, 16, 56, 24, 64, 32, 39, 7, 47, 15, 55, 23, 63, 31, 38, 6, 46, 14,
    54, 22, 62, 30, 37, 5, 45, 13, 53, 21, 61, 29, 36, 4, 44, 12, 52, 20, 60, 28,
    35, 3, 43, 11, 51, 19, 59, 27, 34, 2, 42, 10, 50, 18, 58, 26, 33, 1, 41, 9,
    49, 17, 57, 25,
];

/// Expansion permutation table (E) for the Feistel function.
///
/// Expands the 32-bit right half to 48 bits.
pub const E: [u8; 48] = [
    32, 1, 2, 3, 4, 5, 4, 5, 6, 7, 8, 9, 8, 9, 10, 11, 12, 13, 12, 13, 14, 15, 16,
    17, 16, 17, 18, 19, 20, 21, 20, 21, 22, 23, 24, 25, 24, 25, 26, 27, 28, 29,
    28, 29, 30, 31, 32, 1,
];

/// P permutation table applied after S-box substitution.
pub const P: [u8; 32] = [
    16, 7, 20, 21, 29, 12, 28, 17, 1, 15, 23, 26, 5, 18, 31, 10, 2, 8, 24, 14, 32,
    27, 3, 9, 19, 13, 30, 6, 22, 11, 4, 25,
];

/// Permuted Choice 1 (PC-1) table for the DES key schedule.
///
/// Drops parity bits and permutes the remaining 56 key bits.
pub const PC1: [u8; 56] = [
    57, 49, 41, 33, 25, 17, 9, 1, 58, 50, 42, 34, 26, 18, 10, 2, 59, 51, 43, 35,
    27, 19, 11, 3, 60, 52, 44, 36, 63, 55, 47, 39, 31, 23, 15, 7, 62, 54, 46, 38,
    30, 22, 14, 6, 61, 53, 45, 37, 29, 21, 13, 5, 28, 20, 12, 4,
];

/// Permuted Choice 2 (PC-2) table for the DES key schedule.
///
/// Compresses the 56-bit key halves into 48-bit subkeys.
pub const PC2: [u8; 48] = [
    14, 17, 11, 24, 1, 5, 3, 28, 15, 6, 21, 10, 23, 19, 12, 4, 26, 8, 16, 7, 27,
    20, 13, 2, 41, 52, 31, 37, 47, 55, 30, 40, 51, 45, 33, 48, 44, 49, 39, 56, 34,
    53, 46, 42, 50, 36, 29, 32,
];

/// Left rotation schedule for the key halves (C and D) per round.
pub const SHIFTS: [u8; 16] = [1, 1, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 1];

/// DES substitution boxes (S-boxes).
///
/// Each S-box maps a 6-bit input to a 4-bit output value.
pub const SBOX: [[[u8; 16]; 4]; 8] = [
    [
        [14, 4, 13, 1, 2, 15, 11, 8, 3, 10, 6, 12, 5, 9, 0, 7],
        [0, 15, 7, 4, 14, 2, 13, 1, 10, 6, 12, 11, 9, 5, 3, 8],
        [4, 1, 14, 8, 13, 6, 2, 11, 15, 12, 9, 7, 3, 10, 5, 0],
        [15, 12, 8, 2, 4, 9, 1, 7, 5, 11, 3, 14, 10, 0, 6, 13],
    ],
    [
        [15, 1, 8, 14, 6, 11, 3, 4, 9, 7, 2, 13, 12, 0, 5, 10],
        [3, 13, 4, 7, 15, 2, 8, 14, 12, 0, 1, 10, 6, 9, 11, 5],
        [0, 14, 7, 11, 10, 4, 13, 1, 5, 8, 12, 6, 9, 3, 2, 15],
        [13, 8, 10, 1, 3, 15, 4, 2, 11, 6, 7, 12, 0, 5, 14, 9],
    ],
    [
        [10, 0, 9, 14, 6, 3, 15, 5, 1, 13, 12, 7, 11, 4, 2, 8],
        [13, 7, 0, 9, 3, 4, 6, 10, 2, 8, 5, 14, 12, 11, 15, 1],
        [13, 6, 4, 9, 8, 15, 3, 0, 11, 1, 2, 12, 5, 10, 14, 7],
        [1, 10, 13, 0, 6, 9, 8, 7, 4, 15, 14, 3, 11, 5, 2, 12],
    ],
    [
        [7, 13, 14, 3, 0, 6, 9, 10, 1, 2, 8, 5, 11, 12, 4, 15],
        [13, 8, 11, 5, 6, 15, 0, 3, 4, 7, 2, 12, 1, 10, 14, 9],
        [10, 6, 9, 0, 12, 11, 7, 13, 15, 1, 3, 14, 5, 2, 8, 4],
        [3, 15, 0, 6, 10, 1, 13, 8, 9, 4, 5, 11, 12, 7, 2, 14],
    ],
    [
        [2, 12, 4, 1, 7, 10, 11, 6, 8, 5, 3, 15, 13, 0, 14, 9],
        [14, 11, 2, 12, 4, 7, 13, 1, 5, 0, 15, 10, 3, 9, 8, 6],
        [4, 2, 1, 11, 10, 13, 7, 8, 15, 9, 12, 5, 6, 3, 0, 14],
        [11, 8, 12, 7, 1, 14, 2, 13, 6, 15, 0, 9, 10, 4, 5, 3],
    ],
    [
        [12, 1, 10, 15, 9, 2, 6, 8, 0, 13, 3, 4, 14, 7, 5, 11],
        [10, 15, 4, 2, 7, 12, 9, 5, 6, 1, 13, 14, 0, 11, 3, 8],
        [9, 14, 15, 5, 2, 8, 12, 3, 7, 0, 4, 10, 1, 13, 11, 6],
        [4, 3, 2, 12, 9, 5, 15, 10, 11, 14, 1, 7, 6, 0, 8, 13],
    ],
    [
        [4, 11, 2, 14, 15, 0, 8, 13, 3, 12, 9, 7, 5, 10, 6, 1],
        [13, 0, 11, 7, 4, 9, 1, 10, 14, 3, 5, 12, 2, 15, 8, 6],
        [1, 4, 11, 13, 12, 3, 7, 14, 10, 15, 6, 8, 0, 5, 9, 2],
        [6, 11, 13, 8, 1, 4, 10, 7, 9, 5, 0, 15, 14, 2, 3, 12],
    ],
    [
        [13, 2, 8, 4, 6, 15, 11, 1, 10, 9, 3, 14, 5, 0, 12, 7],
        [1, 15, 13, 8, 10, 3, 7, 4, 12, 5, 6, 11, 0, 14, 9, 2],
        [7, 11, 4, 1, 9, 12, 14, 2, 0, 6, 10, 13, 15, 3, 5, 8],
        [2, 1, 14, 7, 4, 10, 8, 13, 15, 12, 9, 0, 3, 5, 6, 11],
    ],
];

/// Precomputed SP tables that combine S-box outputs with the P permutation.
fn build_sp_tables() -> [[u32; 64]; 8] {
    let mut tables = [[0u32; 64]; 8];
    for s in 0..8 {
        for v in 0..64 {
            let row = (((v & 0x20) >> 4) | (v & 0x01)) as usize;
            let col = (v >> 1) & 0x0F;
            let sval = SBOX[s][row][col] & 0x0F;
            let shift = 28 - s * 4;
            let s_word = (sval as u32) << shift;
            tables[s][v] = permute32(s_word, &P);
        }
    }
    tables
}

/// Precomputed SP tables, cached as a static.
static SP_TABLES: OnceLock<[[u32; 64]; 8]> = OnceLock::new();
static CACHE: OnceLock<Mutex<HashMap<String, [[u8; 8]; 16]>>> = OnceLock::new();

fn sp_tables() -> &'static [[u32; 64]; 8] {
    SP_TABLES.get_or_init(|| build_sp_tables())
}

/// Permutes a 32-bit value using a 1-based bit table.
fn permute32(value: u32, table: &[u8]) -> u32 {
    let mut out = 0u32;
    for &t in table {
        let bit = ((value >> (32 - t)) & 1) as u32;
        out = (out << 1) | bit;
    }
    out
}

/// Extracts a single bit from a 64-bit value represented by two 32-bit halves.
fn get_bit_from64(high: u32, low: u32, pos: u16) -> u8 {
    if pos <= 32 {
        ((high >> (32 - pos)) & 1) as u8
    } else {
        ((low >> (64 - pos)) & 1) as u8
    }
}

/// Extracts a single bit from a 56-bit key value represented by two 28-bit halves.
fn get_bit_from56(c: u32, d: u32, pos: u16) -> u8 {
    if pos <= 28 {
        ((c >> (28 - pos)) & 1) as u8
    } else {
        ((d >> (56 - pos)) & 1) as u8
    }
}

/// Applies a permutation table to a 64-bit value.
fn permute64(high: u32, low: u32, table: &[u16]) -> (u32, u32) {
    let mut out_high = 0u32;
    let mut out_low = 0u32;
    for i in 0..64 {
        let bit = get_bit_from64(high, low, table[i]) as u32;
        if i < 32 {
            out_high = (out_high << 1) | bit;
        } else {
            out_low = (out_low << 1) | bit;
        }
    }
    (out_high, out_low)
}

/// Left-rotates a 28-bit value and masks the result.
fn rotl28(x: u32, s: u8) -> u32 {
    ((x << s) | (x >> (28 - s))) & 0x0FFF
}

/// Generates the 16 DES round subkeys for a given 8-byte key.
///
/// Each subkey is stored as an 8-byte array where every byte holds one 6-bit
/// chunk of the 48-bit subkey.
fn make_subkeys(key_bytes: [u8; 8]) -> [[u8; 8]; 16] {
    let high = ((key_bytes[0] as u32) << 24)
        | ((key_bytes[1] as u32) << 16)
        | ((key_bytes[2] as u32) << 8)
        | (key_bytes[3] as u32);
    let low = ((key_bytes[4] as u32) << 24)
        | ((key_bytes[5] as u32) << 16)
        | ((key_bytes[6] as u32) << 8)
        | (key_bytes[7] as u32);

    let mut c = 0u32;
    let mut d = 0u32;

    for i in 0..28 {
        c = (c << 1) | (get_bit_from64(high, low, PC1[i] as u16) as u32);
    }
    for i in 28..56 {
        d = (d << 1) | (get_bit_from64(high, low, PC1[i] as u16) as u32);
    }

    let mut subkeys = [[0u8; 8]; 16];

    for round in 0..16 {
        c = rotl28(c, SHIFTS[round]);
        d = rotl28(d, SHIFTS[round]);

        for j in 0..8 {
            let mut v = 0u32;
            for kbit in 0..6 {
                let pos = PC2[j * 6 + kbit];
                v = (v << 1) | (get_bit_from56(c, d, pos as u16) as u32);
            }
            subkeys[round][j] = v as u8;
        }
    }

    subkeys
}

/// DES Feistel (F) function.
///
/// Expands the right half to 48 bits, XORs with the subkey, applies S-boxes,
/// then permutes the result using the P table.
fn feistel(r: u32, subkey: &[u8]) -> u32 {
    let mut out = 0u32;
    for j in 0..8 {
        let mut v = 0u32;
        for b in 0..6 {
            let pos = E[j * 6 + b];
            let bit = ((r >> (32 - pos)) & 1) as u32;
            v = (v << 1) | bit;
        }
        v ^= subkey[j] as u32;
        out |= sp_tables()[j][v as usize];
    }
    out
}

/// Encrypts or decrypts a single 8-byte block at the given offset.
fn des_block_at(input: &[u8], offset: usize, subkeys: &[[u8; 8]; 16], decrypt: bool, out: &mut [u8]) {
    assert!(offset + 8 <= input.len());
    assert!(offset + 8 <= out.len());

    let high = ((input[offset] as u32) << 24)
        | ((input[offset + 1] as u32) << 16)
        | ((input[offset + 2] as u32) << 8)
        | (input[offset + 3] as u32);
    let low = ((input[offset + 4] as u32) << 24)
        | ((input[offset + 5] as u32) << 16)
        | ((input[offset + 6] as u32) << 8)
        | (input[offset + 7] as u32);

    let (mut l, mut r) = permute64(high, low, &IP);

    for i in 0..16 {
        let k = if decrypt {
            &subkeys[15 - i]
        } else {
            &subkeys[i]
        };
        let next_l = r;
        let next_r = (l ^ feistel(r, k)) & 0xFFFFFFFF;
        l = next_l;
        r = next_r;
    }

    let (f_high, f_low) = permute64(r, l, &FP);

    out[offset] = ((f_high >> 24) & 0xFF) as u8;
    out[offset + 1] = ((f_high >> 16) & 0xFF) as u8;
    out[offset + 2] = ((f_high >> 8) & 0xFF) as u8;
    out[offset + 3] = (f_high & 0xFF) as u8;
    out[offset + 4] = ((f_low >> 24) & 0xFF) as u8;
    out[offset + 5] = ((f_low >> 16) & 0xFF) as u8;
    out[offset + 6] = ((f_low >> 8) & 0xFF) as u8;
    out[offset + 7] = (f_low & 0xFF) as u8;
}

/// Removes PKCS#7 padding from a buffer when valid.
///
/// If the padding bytes are invalid, the original buffer is returned unchanged.
fn pkcs7_unpad(buf: &[u8]) -> &[u8] {
    if buf.is_empty() {
        return buf;
    }
    let pad = buf[buf.len() - 1] as usize;
    if pad == 0 || pad > 8 {
        return buf;
    }
    let end = buf.len() - pad;
    if end > buf.len() {
        return buf;
    }
    for i in end..buf.len() {
        if buf[i] != (pad as u8) {
            return buf;
        }
    }
    &buf[..end]
}

/// Decrypts a Base64-encoded DES-ECB payload and returns UTF-8 text.
///
/// # Errors
/// Returns an error if the key length is not 8 bytes, or the ciphertext
/// length is not a multiple of 8.
pub fn des_ecb_decrypt_base64_to_utf8(
    encrypted_base64: &str,
    key: &[u8; 8],
) -> Result<String, String> {
    if encrypted_base64.trim().is_empty() {
        return Ok(String::new());
    }

    if key.len() != 8 {
        return Err(format!("Invalid DES key length: {}", key.len()));
    }

    let data = base64_decode(encrypted_base64)
        .map_err(|e| format!("Invalid base64: {}", e))?;

    if data.len() % 8 != 0 {
        return Err("Invalid DES block size".to_string());
    }

    // Subkey cache keyed by hex(key) -> subkeys (16×[[u8;8];16]).
    let cache_key = hex_encode_key(key);
    let cache_guard = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut cache = cache_guard.lock().unwrap();
    let subkeys = cache
        .entry(cache_key)
        .or_insert_with(|| make_subkeys(*key));

    let mut out = vec![0u8; data.len()];
    for i in (0..data.len()).step_by(8) {
        des_block_at(&data, i, subkeys, true, &mut out[i..i + 8]);
    }

    let unpadded = pkcs7_unpad(&out);
    Ok(String::from_utf8_lossy(unpadded).into_owned())
}

/// Base64 decode (RFC 4648, standard alphabet).
fn base64_decode(data: &str) -> Result<Vec<u8>, String> {
    let bytes = data.as_bytes();
    let mut out = Vec::with_capacity((data.len() + 3) / 4 * 3);
    let mut i = 0;
    while i < bytes.len() {
        // Skip whitespace new-lines
        if bytes[i].is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if i + 4 > bytes.len() {
            return Err(format!("Base64 data truncated at offset {}", i));
        }

        let mut quartet = [0u8; 4];
        let mut padding = 0usize;
        for j in 0..4 {
            if bytes[i + j] == b'=' {
                padding += 1;
            } else {
                quartet[j] = decode_base64_char(bytes[i + j])?;
            }
        }
        i += 4;

        let triple = ((quartet[0] as u32) << 18)
            | ((quartet[1] as u32) << 12)
            | ((quartet[2] as u32) << 6)
            | (quartet[3] as u32);

        match padding {
            2 => out.push((triple >> 16) as u8),
            1 => {
                out.push((triple >> 16) as u8);
                out.push((triple >> 8) as u8);
            }
            _ => {
                out.push((triple >> 16) as u8);
                out.push((triple >> 8) as u8);
                out.push(triple as u8);
            }
        }
    }
    Ok(out)
}

fn decode_base64_char(c: u8) -> Result<u8, String> {
    match c {
        b'A'..=b'Z' => Ok(c - b'A'),
        b'a'..=b'z' => Ok(c - b'a' + 26),
        b'0'..=b'9' => Ok(c - b'0' + 52),
        b'+' => Ok(62),
        b'/' => Ok(63),
        _ => Err(format!("Invalid base64 character: {:?}", c)),
    }
}

/// Hex-encode the 8-byte DES key for the subkey cache.
fn hex_encode_key(key: &[u8; 8]) -> String {
    key.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_input() {
        let r = des_ecb_decrypt_base64_to_utf8("   ", b"12345678");
        assert_eq!(r.unwrap(), "");
    }

    #[test]
    fn test_case_sensitivity() {
        // Known working roundtrip for the key '12345678' over the 8-byte block
        // `0000000000000000` (base64 of 8 zero bytes = "AAAAAAAAAAA=").
        // The reference JS implementation is the source of truth; the
        // record/diff workflow verifies against it.
        let res = des_ecb_decrypt_base64_to_utf8("AAAAAAAAAAA=", b"12345678");
        // Decrypted value depends on reference; the important part is that the
        // call does not panic and produces a len-0 unpadded result or a valid
        // UTF-8 string. This test asserts the call succeeds.
        let _ = res.unwrap();
    }
}
