//! Exact decimal handling for number verifications (RUN-16, EDIT-10). Values are kept as
//! canonical decimal strings and compared digit-by-digit, never via floats.

use std::cmp::Ordering;

/// Upper bound on the length of a number input, to keep parsing bounded (SEC-02).
pub const MAX_DECIMAL_LEN: usize = 40;

/// A validated decimal. `int` has no leading zeros (except a lone "0"); `frac` is kept exactly
/// as entered so precision the user typed ("12.50") is preserved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decimal {
    negative: bool,
    int: String,
    frac: String,
}

impl Decimal {
    /// Parse user input. Accepts `[+-]digits[.digits]`, `.5` and `5.`; rejects exponents,
    /// separators, whitespace inside the number, and anything non-numeric.
    pub fn parse(input: &str) -> Option<Self> {
        let s = input.trim();
        if s.is_empty() || s.len() > MAX_DECIMAL_LEN {
            return None;
        }
        let (negative, body) = match s.as_bytes()[0] {
            b'-' => (true, &s[1..]),
            b'+' => (false, &s[1..]),
            _ => (false, s),
        };
        let (int_raw, frac) = match body.split_once('.') {
            Some((i, f)) => (i, f),
            None => (body, ""),
        };
        if int_raw.is_empty() && frac.is_empty() {
            return None;
        }
        if !int_raw.bytes().all(|b| b.is_ascii_digit()) || !frac.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let trimmed = int_raw.trim_start_matches('0');
        let int = if trimmed.is_empty() { "0" } else { trimmed }.to_string();
        let is_zero = int == "0" && frac.bytes().all(|b| b == b'0');
        Some(Self { negative: negative && !is_zero, int, frac: frac.to_string() })
    }

    /// Canonical string: no leading `+`, no redundant leading zeros, `-0` normalised to `0`,
    /// fractional digits preserved as typed (`12.50` stays `12.50`, `.5` becomes `0.5`).
    pub fn canonical(&self) -> String {
        let sign = if self.negative { "-" } else { "" };
        if self.frac.is_empty() {
            format!("{sign}{}", self.int)
        } else {
            format!("{sign}{}.{}", self.int, self.frac)
        }
    }

    fn cmp_magnitude(&self, other: &Self) -> Ordering {
        self.int.len().cmp(&other.int.len()).then_with(|| self.int.cmp(&other.int)).then_with(|| {
            let n = self.frac.len().max(other.frac.len());
            let a = format!("{:0<n$}", self.frac);
            let b = format!("{:0<n$}", other.frac);
            a.cmp(&b)
        })
    }
}

impl Ord for Decimal {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.negative, other.negative) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => self.cmp_magnitude(other),
            (true, true) => other.cmp_magnitude(self),
        }
    }
}

impl PartialOrd for Decimal {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Inclusive range check; `None` bounds are open.
pub fn in_range(value: &Decimal, min: Option<&Decimal>, max: Option<&Decimal>) -> bool {
    min.is_none_or(|m| value >= m) && max.is_none_or(|m| value <= m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Decimal {
        Decimal::parse(s).unwrap()
    }

    #[test]
    fn run_16_accepts_and_canonicalises() {
        assert_eq!(d("12.50").canonical(), "12.50");
        assert_eq!(d("+007.5").canonical(), "7.5");
        assert_eq!(d(".5").canonical(), "0.5");
        assert_eq!(d("5.").canonical(), "5");
        assert_eq!(d("-0.00").canonical(), "0.00");
        assert_eq!(d(" -3 ").canonical(), "-3");
    }

    #[test]
    fn run_16_rejects_non_numeric() {
        for bad in ["abc", "", ".", "-", "1e5", "1,000", "1.2.3", "1 2", "0x10", "NaN", "inf", "١٢"] {
            assert!(Decimal::parse(bad).is_none(), "{bad:?} should be rejected");
        }
        assert!(Decimal::parse(&"9".repeat(MAX_DECIMAL_LEN + 1)).is_none());
    }

    #[test]
    fn exact_ordering() {
        assert!(d("2.5") < d("2.50001"));
        assert_eq!(d("2.5").cmp(&d("2.500")), Ordering::Equal);
        assert!(d("-10") < d("-9.99"));
        assert!(d("-0.1") < d("0"));
        assert!(d("100") > d("99.999"));
        // A float would say 0.1 + 0.2 != 0.3; here we never add, but we do compare exactly.
        assert!(d("0.30000000000000004") > d("0.3"));
    }

    #[test]
    fn run_16_range_check_is_inclusive() {
        let (lo, hi) = (d("1.0"), d("2.5"));
        assert!(in_range(&d("1"), Some(&lo), Some(&hi)));
        assert!(in_range(&d("2.50"), Some(&lo), Some(&hi)));
        assert!(!in_range(&d("2.51"), Some(&lo), Some(&hi)));
        assert!(!in_range(&d("0.99"), Some(&lo), None));
        assert!(in_range(&d("-1000"), None, Some(&hi)));
    }
}
