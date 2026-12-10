//! Serial, lot and batch numbers (STK-09) and the low-stock projection (STK-14).
//!
//! Formats are fixed: `SN001`, `L0001`, `B0001`, counted per part number and never restarting
//! on a new revision.

use super::qty::Qty;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Series {
    Serial,
    Lot,
    Batch,
}

impl Series {
    fn prefix(self) -> &'static str {
        match self {
            Series::Serial => "SN",
            Series::Lot => "L",
            Series::Batch => "B",
        }
    }

    fn width(self) -> usize {
        match self {
            Series::Serial => 3,
            Series::Lot | Series::Batch => 4,
        }
    }

    /// `n` ≥ 1. Widths are minimums: SN1000 follows SN999.
    pub fn format(self, n: u32) -> String {
        format!("{}{:0w$}", self.prefix(), n, w = self.width())
    }

    pub fn parse(self, s: &str) -> Option<u32> {
        let digits = s.strip_prefix(self.prefix())?;
        if digits.len() < self.width() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        digits.parse().ok().filter(|n| *n > 0)
    }

    /// The next number after the ones already issued for a part.
    pub fn next<'a>(self, issued: impl IntoIterator<Item = &'a str>) -> String {
        let max = issued.into_iter().filter_map(|s| self.parse(s)).max().unwrap_or(0);
        self.format(max + 1)
    }
}

/// STK-14 projection: when will a part reach its minimum?
#[derive(Debug, Clone, PartialEq)]
pub enum Projection {
    /// Fewer than 3 uses in the window.
    NotEnoughHistory,
    /// Usage isn't going down (net additions or flat).
    NotDecreasing,
    AlreadyBelow,
    /// Days from `now` until the minimum is reached.
    Days(f64),
}

/// Least-squares line through cumulative use over the window. `uses` are (time ms, amount
/// used, positive) inside the window; `on_hand` and `minimum` in the part's canonical unit.
pub fn project(uses: &[(u64, Qty)], on_hand: Qty, minimum: Qty) -> Projection {
    if on_hand <= minimum {
        return Projection::AlreadyBelow;
    }
    if uses.len() < 3 {
        return Projection::NotEnoughHistory;
    }
    let mut pts: Vec<(f64, f64)> = Vec::with_capacity(uses.len());
    let mut sorted = uses.to_vec();
    sorted.sort_by_key(|u| u.0);
    let t0 = sorted[0].0 as f64;
    let mut cum = 0f64;
    for (t, q) in &sorted {
        cum += q.micro() as f64 / 1e6;
        pts.push(((*t as f64 - t0) / 86_400_000.0, cum));
    }
    let n = pts.len() as f64;
    let (sx, sy) = pts.iter().fold((0.0, 0.0), |(a, b), (x, y)| (a + x, b + y));
    let (mx, my) = (sx / n, sy / n);
    let (num, den) = pts.iter().fold((0.0, 0.0), |(a, b), (x, y)| (a + (x - mx) * (y - my), b + (x - mx) * (x - mx)));
    if den == 0.0 {
        return Projection::NotEnoughHistory;
    }
    let per_day = num / den;
    if per_day <= 0.0 {
        return Projection::NotDecreasing;
    }
    let gap = (on_hand.micro() - minimum.micro()) as f64 / 1e6;
    Projection::Days(gap / per_day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stk_09_formats_and_continuation() {
        assert_eq!(Series::Serial.format(4), "SN004");
        assert_eq!(Series::Lot.format(7), "L0007");
        assert_eq!(Series::Batch.format(12), "B0012");
        assert_eq!(Series::Serial.format(1000), "SN1000");
        // Rev B continues rev A's serials: the issued list spans every revision.
        assert_eq!(Series::Serial.next(["SN001", "SN002", "SN003"]), "SN004");
        assert_eq!(Series::Serial.next(Vec::<&str>::new()), "SN001");
        assert_eq!(Series::Lot.parse("L0007"), Some(7));
        assert_eq!(Series::Lot.parse("L7"), None);
        assert_eq!(Series::Serial.parse("SN-004"), None);
    }

    #[test]
    fn stk_14_projection() {
        let day = 86_400_000u64;
        let q = |s: &str| Qty::parse(s).unwrap();
        // 10 a day for 4 days; 100 on hand, minimum 20 → 8 days.
        let uses: Vec<_> = (0..4).map(|d| (d * day, q("10"))).collect();
        match project(&uses, q("100"), q("20")) {
            Projection::Days(d) => assert!((d - 8.0).abs() < 1e-9, "{d}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(project(&uses[..2], q("100"), q("20")), Projection::NotEnoughHistory);
        assert_eq!(project(&uses, q("20"), q("20")), Projection::AlreadyBelow);
        let same_time: Vec<_> = (0..3).map(|_| (day, q("1"))).collect();
        assert_eq!(project(&same_time, q("100"), q("1")), Projection::NotEnoughHistory);
    }
}
