//! SHA-256 helpers. Hashes are rendered as `sha256:<lowercase hex>`.

use sha2::{Digest, Sha256};

pub const PREFIX: &str = "sha256:";

pub fn sha256_tagged(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    format!("{PREFIX}{}", hex::encode(digest))
}

/// True if `s` looks like a value produced by [`sha256_tagged`].
pub fn is_tagged_sha256(s: &str) -> bool {
    s.len() == PREFIX.len() + 64 && s.starts_with(PREFIX) && s[PREFIX.len()..].bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// HIST-03, STK-11: the hash of a sealed record's stored JSON text without its closing
/// `,"hash":"…"}`, which is exactly what it was sealed over (records are written with `hash`
/// last). Checking this, not a re-encoding, keeps old records valid when a type gains a field.
/// None if the text doesn't end with that hash.
pub fn hash_as_written(text: &str, hash: &str) -> Option<String> {
    let tail = format!(",\"hash\":{}}}", serde_json::to_string(hash).ok()?);
    let body = text.trim_end().strip_suffix(&tail)?;
    Some(sha256_tagged(format!("{body}}}").as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_vector() {
        assert_eq!(sha256_tagged(b"abc"), "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert!(is_tagged_sha256(&sha256_tagged(b"")));
        assert!(!is_tagged_sha256("sha256:XYZ"));
    }
}
