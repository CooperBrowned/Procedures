//! Fractional order keys for draft nodes and verifications (EDIT-03, EDIT-14).
//!
//! Draft documents store each node's position as a sortable string key rather than as an index
//! in a list, so a concurrent move and edit of the same node merge cleanly. The format is the
//! base-62 "fractional indexing" scheme (integer part whose length is encoded by its first
//! character, then an optional fraction). The client implements `key_between`; the server only
//! needs to generate sequential keys when seeding a new draft, and to sort.

const DIGITS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// Length of the integer part implied by its head character (`a`→2 … `z`→27).
fn integer_len(head: u8) -> Option<usize> {
    match head {
        b'a'..=b'z' => Some((head - b'a') as usize + 2),
        b'A'..=b'Z' => Some((b'Z' - head) as usize + 2),
        _ => None,
    }
}

fn digit_index(d: u8) -> Option<usize> {
    DIGITS.iter().position(|&x| x == d)
}

/// True if `key` is a well-formed order key. Malformed keys from a client still sort as plain
/// strings; this is used to decide whether to trust them when seeding or repairing.
pub fn is_valid(key: &str) -> bool {
    let b = key.as_bytes();
    let Some(&head) = b.first() else { return false };
    let Some(int_len) = integer_len(head) else { return false };
    let has_fraction = b.len() > int_len;
    b.len() <= 64
        && b.len() >= int_len
        && b[1..].iter().all(|&c| digit_index(c).is_some())
        // A fraction never ends in the zero digit (it would equal the shorter key).
        && !(has_fraction && b.last() == Some(&DIGITS[0]))
}

/// The integer key after `x` (e.g. `a0`→`a1`, `az`→`b00`). `None` past the largest key.
fn increment_integer(x: &[u8]) -> Option<Vec<u8>> {
    let head = x[0];
    let mut digits = x[1..].to_vec();
    let mut carry = true;
    for d in digits.iter_mut().rev() {
        if !carry {
            break;
        }
        let i = digit_index(*d)? + 1;
        if i == DIGITS.len() {
            *d = DIGITS[0];
        } else {
            *d = DIGITS[i];
            carry = false;
        }
    }
    if !carry {
        let mut out = vec![head];
        out.extend(digits);
        return Some(out);
    }
    match head {
        b'Z' => Some(vec![b'a', DIGITS[0]]),
        b'z' => None,
        _ => {
            let next = head + 1;
            if next > b'a' {
                digits.push(DIGITS[0]);
            } else {
                digits.pop();
            }
            let mut out = vec![next];
            out.extend(digits);
            Some(out)
        }
    }
}

/// `n` increasing keys starting at `a0`, as `key_between(prev, null)` would generate them.
pub fn sequential_keys(n: usize) -> Vec<String> {
    let mut out = Vec::with_capacity(n);
    let mut cur = b"a0".to_vec();
    for _ in 0..n {
        out.push(String::from_utf8(cur.clone()).expect("ASCII"));
        cur = increment_integer(&cur).expect("2,000 nodes is far below the key space");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_03_sequential_keys_sort_in_order() {
        let keys = sequential_keys(5_000);
        assert_eq!(&keys[..3], ["a0", "a1", "a2"]);
        assert_eq!(keys[9], "a9");
        assert_eq!(keys[10], "aA");
        assert_eq!(keys[61], "az");
        assert_eq!(keys[62], "b00");
        assert!(keys.windows(2).all(|w| w[0] < w[1]), "keys must be strictly increasing");
    }

    #[test]
    fn validity() {
        assert!(is_valid("a0"));
        assert!(is_valid("b00"));
        assert!(is_valid("a0V"));
        assert!(!is_valid(""));
        assert!(!is_valid("!x"));
        assert!(!is_valid("a"));
        assert!(!is_valid(&"a".repeat(65)));
    }
}
