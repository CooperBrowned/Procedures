//! Exact quantities for inventory (UNIT-04). A [`Qty`] is a fixed-point number with six
//! decimal places held in an `i128`, so adding and subtracting stock never rounds. Unit
//! conversions multiply by exact [`Ratio`]s and round once, half-even, at the end.

use crate::decimal::MAX_DECIMAL_LEN;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::cmp::Ordering;
use std::fmt;

/// Decimal places kept in canonical quantities (UNIT-04 [ASSUMED]).
pub const SCALE: u32 = 6;
const ONE: i128 = 1_000_000;

/// A quantity in a part's canonical unit, or an amount of money, to six decimal places.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Qty(i128);

/// An exact fraction `num / den` with `den > 0`, reduced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ratio {
    num: i128,
    den: i128,
}

fn gcd(mut a: i128, mut b: i128) -> i128 {
    a = a.abs();
    b = b.abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a.max(1)
}

impl Ratio {
    pub fn new(num: i128, den: i128) -> Option<Self> {
        if den == 0 {
            return None;
        }
        let (num, den) = if den < 0 { (num.checked_neg()?, den.checked_neg()?) } else { (num, den) };
        let g = gcd(num, den);
        Some(Self { num: num / g, den: den / g })
    }

    pub const fn int(n: i128) -> Self {
        Self { num: n, den: 1 }
    }

    /// Parse a plain decimal (`12.5`, `-0.25`) exactly. Same grammar as [`crate::decimal::Decimal`].
    pub fn parse_decimal(s: &str) -> Option<Self> {
        let d = crate::decimal::Decimal::parse(s)?;
        let canon = d.canonical();
        let (neg, body) = match canon.strip_prefix('-') {
            Some(b) => (true, b),
            None => (false, canon.as_str()),
        };
        let (int, frac) = body.split_once('.').unwrap_or((body, ""));
        // Bound the digits so the i128 arithmetic below can't overflow (SEC-02).
        if int.len() + frac.len() > 30 {
            return None;
        }
        let digits: i128 = format!("{int}{frac}").parse().ok()?;
        let den = 10i128.checked_pow(frac.len() as u32)?;
        Self::new(if neg { -digits } else { digits }, den)
    }

    pub fn num(&self) -> i128 {
        self.num
    }

    pub fn den(&self) -> i128 {
        self.den
    }

    pub fn is_positive(&self) -> bool {
        self.num > 0
    }

    pub fn checked_mul(self, o: Self) -> Option<Self> {
        // Cross-reduce first to keep the products small.
        let g1 = gcd(self.num, o.den);
        let g2 = gcd(o.num, self.den);
        Self::new((self.num / g1).checked_mul(o.num / g2)?, (self.den / g2).checked_mul(o.den / g1)?)
    }

    pub fn checked_div(self, o: Self) -> Option<Self> {
        if o.num == 0 {
            return None;
        }
        self.checked_mul(Self::new(o.den, o.num)?)
    }

    pub fn checked_add(self, o: Self) -> Option<Self> {
        let g = gcd(self.den, o.den);
        let den = (self.den / g).checked_mul(o.den)?;
        let num = self.num.checked_mul(o.den / g)?.checked_add(o.num.checked_mul(self.den / g)?)?;
        Self::new(num, den)
    }

    /// Round to a [`Qty`], half to even.
    pub fn to_qty(self) -> Option<Qty> {
        let scaled = self.num.checked_mul(ONE)?;
        let q = scaled.div_euclid(self.den);
        let r = scaled.rem_euclid(self.den);
        let twice = r.checked_mul(2)?;
        let q = match twice.cmp(&self.den) {
            Ordering::Less => q,
            Ordering::Greater => q + 1,
            Ordering::Equal => q + (q & 1),
        };
        Some(Qty(q))
    }

    /// Round to the nearest whole number, halves away from zero (counting by weight, UNIT-01).
    pub fn round_whole(self) -> Option<i128> {
        let q = self.num.div_euclid(self.den);
        let r = self.num.rem_euclid(self.den);
        Some(if r.checked_mul(2)? >= self.den { q + 1 } else { q })
    }
}

impl Qty {
    pub const ZERO: Qty = Qty(0);

    pub const fn from_micro(micro: i128) -> Self {
        Self(micro)
    }

    pub const fn whole(n: i64) -> Self {
        Self(n as i128 * ONE)
    }

    pub fn micro(&self) -> i128 {
        self.0
    }

    /// Parse a canonical or user-typed decimal. More than six decimal places is refused rather
    /// than silently rounded; conversions that need rounding go through [`Ratio`].
    pub fn parse(s: &str) -> Option<Self> {
        if s.len() > MAX_DECIMAL_LEN {
            return None;
        }
        let r = Ratio::parse_decimal(s)?;
        let q = r.to_qty()?;
        (Ratio::new(q.0, ONE)? == r).then_some(q)
    }

    pub fn as_ratio(&self) -> Ratio {
        Ratio::new(self.0, ONE).expect("ONE is non-zero")
    }

    pub fn is_zero(&self) -> bool {
        self.0 == 0
    }

    pub fn is_negative(&self) -> bool {
        self.0 < 0
    }

    pub fn is_positive(&self) -> bool {
        self.0 > 0
    }

    pub fn is_whole(&self) -> bool {
        self.0 % ONE == 0
    }

    pub fn checked_add(self, o: Self) -> Option<Self> {
        self.0.checked_add(o.0).map(Self)
    }

    pub fn checked_sub(self, o: Self) -> Option<Self> {
        self.0.checked_sub(o.0).map(Self)
    }

    pub fn checked_mul(self, o: Self) -> Option<Self> {
        self.as_ratio().checked_mul(o.as_ratio())?.to_qty()
    }

    /// Canonical string: no trailing zeros, no trailing `.`, `-` only when negative.
    pub fn canonical(&self) -> String {
        let neg = self.0 < 0;
        let a = self.0.unsigned_abs();
        let int = a / ONE as u128;
        let frac = a % ONE as u128;
        let mut s = if frac == 0 {
            int.to_string()
        } else {
            let f = format!("{frac:06}");
            format!("{int}.{}", f.trim_end_matches('0'))
        };
        if neg {
            s.insert(0, '-');
        }
        s
    }
}

impl fmt::Display for Qty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.canonical())
    }
}

/// Quantities travel as canonical decimal strings, never floats (as RUN-16).
impl Serialize for Qty {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.canonical())
    }
}

impl<'de> Deserialize<'de> for Qty {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Qty::parse(&s).ok_or_else(|| serde::de::Error::custom("invalid quantity"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(s: &str) -> Qty {
        Qty::parse(s).unwrap()
    }

    #[test]
    fn unit_04_parse_and_canonical() {
        assert_eq!(q("12.50").canonical(), "12.5");
        assert_eq!(q("0.000001").canonical(), "0.000001");
        assert_eq!(q("-3").canonical(), "-3");
        assert_eq!(q("700").canonical(), "700");
        assert!(Qty::parse("0.0000001").is_none(), "seven places refused");
        assert!(Qty::parse("abc").is_none());
        assert!(Qty::parse("1e3").is_none());
    }

    #[test]
    fn unit_04_exact_arithmetic() {
        assert_eq!(q("0.1").checked_add(q("0.2")).unwrap(), q("0.3"));
        assert_eq!(q("1").checked_sub(q("0.3")).unwrap(), q("0.7"));
        assert_eq!(q("2.5").checked_mul(q("4")).unwrap(), q("10"));
    }

    #[test]
    fn ratio_rounds_half_even_once() {
        assert_eq!(Ratio::new(1, 3).unwrap().to_qty().unwrap(), q("0.333333"));
        assert_eq!(Ratio::new(5, 10_000_000).unwrap().to_qty().unwrap(), q("0"), "0.0000005 → even 0");
        assert_eq!(Ratio::new(15, 10_000_000).unwrap().to_qty().unwrap(), q("0.000002"));
        assert_eq!(Ratio::new(-1, 3).unwrap().to_qty().unwrap(), q("-0.333333"));
        assert_eq!(Ratio::new(7, 2).unwrap().round_whole(), Some(4));
        assert_eq!(Ratio::new(13, 4).unwrap().round_whole(), Some(3));
    }

    #[test]
    fn serde_as_string() {
        let v = serde_json::to_string(&q("1.25")).unwrap();
        assert_eq!(v, "\"1.25\"");
        assert_eq!(serde_json::from_str::<Qty>(&v).unwrap(), q("1.25"));
        assert!(serde_json::from_str::<Qty>("1.25").is_err(), "numbers must be strings");
    }
}
