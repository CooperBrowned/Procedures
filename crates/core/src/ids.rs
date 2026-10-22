//! UUIDv7 identifiers (OFF-04). Generated on whichever side creates the object, including
//! offline clients, so they never collide on sync.

use uuid::{Builder, Uuid, Variant, Version};

/// Build a UUIDv7 from a Unix timestamp in ms and 10 random bytes. The caller supplies the
/// randomness (crypto RNG on the client, `crypto.getRandomValues` in the Worker) so this crate
/// stays free of platform RNG dependencies.
pub fn uuid_v7(unix_ms: u64, random: &[u8; 10]) -> Uuid {
    Builder::from_unix_timestamp_millis(unix_ms, random).into_uuid()
}

/// Parse a client-supplied ID and require it to be a UUIDv7 in canonical hyphenated form.
pub fn parse_v7(s: &str) -> Option<Uuid> {
    if s.len() != 36 {
        return None;
    }
    let id = Uuid::try_parse(s).ok()?;
    (id.get_version() == Some(Version::SortRand) && id.get_variant() == Variant::RFC4122).then_some(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn off_04_generated_ids_are_v7_and_parse() {
        let id = uuid_v7(1_729_600_000_000, &[7; 10]);
        assert_eq!(parse_v7(&id.to_string()), Some(id));
        assert_eq!(parse_v7("not-a-uuid"), None);
        // v4 is refused
        assert_eq!(parse_v7("8f3b6f6a-3c2d-4b7e-9a1f-0c2d3e4f5a6b"), None);
    }

    #[test]
    fn off_04_no_collisions_over_a_million_ids() {
        // Deterministic xorshift for the random bytes; timestamps collide heavily on purpose.
        let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut seen = HashSet::with_capacity(1_000_000);
        for i in 0..1_000_000u64 {
            let mut rnd = [0u8; 10];
            for chunk in rnd.chunks_mut(5) {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                chunk.copy_from_slice(&state.to_le_bytes()[..chunk.len()]);
            }
            assert!(seen.insert(uuid_v7(1_729_600_000_000 + i / 1000, &rnd)));
        }
    }
}
