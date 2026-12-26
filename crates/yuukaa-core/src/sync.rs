//! Local Zero-Cloud Sync Bundle (`.yuukaa`) using PBKDF2-HMAC-SHA256 + SHA-256 CTR + HMAC-SHA256 (Encrypt-then-MAC).
//!
//! 100% offline, constant-time MAC check, zero external servers or telemetry.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::bookmarks::Bookmark;
use crate::config::YuukaaConfig;

const MAGIC: &[u8; 8] = b"YUUKAA1\0";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 16;
const TAG_LEN: usize = 32;
const PBKDF2_ITERS: u32 = 50_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncBundle {
    pub exported_at: u64,
    pub config: YuukaaConfig,
    pub bookmarks: Vec<Bookmark>,
}

pub fn encrypt_bundle(bundle: &SyncBundle, passphrase: &str) -> Result<Vec<u8>, String> {
    if passphrase.len() < 4 {
        return Err("Passphrase sinkronisasi minimal 4 karakter.".to_string());
    }
    let plaintext = serde_json::to_vec(bundle).map_err(|e| e.to_string())?;
    let mut salt = [0u8; SALT_LEN];
    let mut nonce = [0u8; NONCE_LEN];
    getrandom::fill(&mut salt).map_err(|e| format!("rng salt: {e}"))?;
    getrandom::fill(&mut nonce).map_err(|e| format!("rng nonce: {e}"))?;

    let (enc_key, mac_key) = derive_keys(passphrase.as_bytes(), &salt, PBKDF2_ITERS);
    let ciphertext = xor_sha256_ctr(&plaintext, &enc_key, &nonce);

    let mut out = Vec::with_capacity(MAGIC.len() + SALT_LEN + NONCE_LEN + ciphertext.len() + TAG_LEN);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ciphertext);

    let tag = hmac_sha256(&mac_key, &out);
    out.extend_from_slice(&tag);
    Ok(out)
}

pub fn decrypt_bundle(data: &[u8], passphrase: &str) -> Result<SyncBundle, String> {
    let min_len = MAGIC.len() + SALT_LEN + NONCE_LEN + TAG_LEN;
    if data.len() < min_len || &data[..8] != MAGIC {
        return Err("Format file .yuukaa tidak valid.".to_string());
    }
    let payload_end = data.len() - TAG_LEN;
    let payload = &data[..payload_end];
    let provided_tag = &data[payload_end..];

    let salt = &data[8..8 + SALT_LEN];
    let nonce = &data[8 + SALT_LEN..8 + SALT_LEN + NONCE_LEN];
    let ciphertext = &data[8 + SALT_LEN + NONCE_LEN..payload_end];

    let (enc_key, mac_key) = derive_keys(passphrase.as_bytes(), salt, PBKDF2_ITERS);
    let expected_tag = hmac_sha256(&mac_key, payload);
    if !constant_time_eq(provided_tag, &expected_tag) {
        return Err("Passphrase salah atau file .yuukaa telah dimodifikasi.".to_string());
    }

    let plaintext = xor_sha256_ctr(ciphertext, &enc_key, nonce);
    serde_json::from_slice(&plaintext).map_err(|e| format!("Gagal membaca isi bundle: {e}"))
}

fn derive_keys(password: &[u8], salt: &[u8], iterations: u32) -> ([u8; 32], [u8; 32]) {
    let master_enc = pbkdf2_hmac_sha256(password, salt, iterations, 1);
    let master_mac = pbkdf2_hmac_sha256(password, salt, iterations, 2);
    (master_enc, master_mac)
}

fn pbkdf2_hmac_sha256(password: &[u8], salt: &[u8], iterations: u32, block_index: u32) -> [u8; 32] {
    let mut salt_block = Vec::with_capacity(salt.len() + 4);
    salt_block.extend_from_slice(salt);
    salt_block.extend_from_slice(&block_index.to_be_bytes());
    let mut u = hmac_sha256(password, &salt_block);
    let mut t = u;
    for _ in 1..iterations {
        u = hmac_sha256(password, &u);
        for (dst, src) in t.iter_mut().zip(u.iter()) {
            *dst ^= *src;
        }
    }
    t
}

pub fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    const BLOCK: usize = 64;
    let mut k_pad = [0u8; BLOCK];
    if key.len() > BLOCK {
        let hashed = Sha256::digest(key);
        k_pad[..32].copy_from_slice(&hashed);
    } else {
        k_pad[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0x36u8; BLOCK];
    let mut opad = [0x5cu8; BLOCK];
    for i in 0..BLOCK {
        ipad[i] ^= k_pad[i];
        opad[i] ^= k_pad[i];
    }

    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(msg);
    let inner_hash = inner.finalize();

    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner_hash);
    outer.finalize().into()
}

fn xor_sha256_ctr(input: &[u8], key: &[u8; 32], nonce: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len());
    for (idx, chunk) in input.chunks(32).enumerate() {
        let mut h = Sha256::new();
        h.update(key);
        h.update(nonce);
        h.update((idx as u64).to_be_bytes());
        let stream = h.finalize();
        for (b, s) in chunk.iter().zip(stream.iter()) {
            out.push(b ^ s);
        }
    }
    out
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_tamper_detection() {
        let bundle = SyncBundle {
            exported_at: 1_700_000_000,
            config: YuukaaConfig::default(),
            bookmarks: vec![Bookmark::new("Yuukaa", "https://example.com", "All Bookmarks")],
        };
        let mut enc = encrypt_bundle(&bundle, "super-secret-pass").unwrap();
        let dec = decrypt_bundle(&enc, "super-secret-pass").unwrap();
        assert_eq!(dec.bookmarks.len(), 1);
        assert_eq!(dec.bookmarks[0].url, "https://example.com");

        assert!(decrypt_bundle(&enc, "wrong-pass").is_err());

        let last = enc.len() - 1;
        enc[last] ^= 0x01;
        assert!(decrypt_bundle(&enc, "super-secret-pass").is_err());
    }

    #[test]
    fn hmac_sha256_matches_rfc4231_vector_2() {
        let tag = hmac_sha256(b"Jefe", b"what do ya want for nothing?");
        let expected = [
            0x5b, 0xdc, 0xc1, 0x46, 0xbf, 0x60, 0x75, 0x4e, 0x6a, 0x04, 0x24, 0x26, 0x08, 0x95,
            0x75, 0xc7, 0x5a, 0x00, 0x3f, 0x08, 0x9d, 0x27, 0x39, 0x83, 0x9d, 0xec, 0x58, 0xb9,
            0x64, 0xec, 0x38, 0x43,
        ];
        assert_eq!(tag, expected);
    }
}
