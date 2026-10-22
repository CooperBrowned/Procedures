//! Revision letters (REV-03): A … Z, AA … AZ, BA … — bijective base-26, starting at index 0 = A.

pub fn letter_for_index(mut index: u32) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b'A' + (index % 26) as u8);
        if index < 26 {
            break;
        }
        index = index / 26 - 1;
    }
    out.reverse();
    String::from_utf8(out).expect("ASCII")
}

/// Inverse of [`letter_for_index`]. Accepts uppercase A–Z only.
pub fn index_for_letter(letter: &str) -> Option<u32> {
    if letter.is_empty() || letter.len() > 6 {
        return None;
    }
    let mut n: u64 = 0;
    for b in letter.bytes() {
        if !b.is_ascii_uppercase() {
            return None;
        }
        n = n * 26 + u64::from(b - b'A' + 1);
    }
    u32::try_from(n - 1).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rev_03_letters_roll_over() {
        let seq: Vec<_> = [0, 1, 25, 26, 27, 51, 52, 701, 702].map(letter_for_index).into();
        assert_eq!(seq, ["A", "B", "Z", "AA", "AB", "AZ", "BA", "ZZ", "AAA"]);
    }

    #[test]
    fn rev_03_round_trip() {
        for i in 0..20_000 {
            assert_eq!(index_for_letter(&letter_for_index(i)), Some(i));
        }
        assert_eq!(index_for_letter("a"), None);
        assert_eq!(index_for_letter(""), None);
    }
}
