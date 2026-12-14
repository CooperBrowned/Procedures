//! Serial, lot and batch numbers (STK-09) and the low-stock projection (STK-14).
//!
//! Formats are fixed: `SN1`, `LT1`, `B1` (no leading zeros), counted per part number and never
//! restarting on a new revision.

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
            Series::Lot => "LT",
            Series::Batch => "B",
        }
    }

    /// Prefixes given before: lots were `L0001`.
    fn old_prefix(self) -> Option<&'static str> {
        match self {
            Series::Lot => Some("L"),
            _ => None,
        }
    }

    /// `n` ≥ 1, without leading zeros: `SN7`, `LT12`, `B3`.
    pub fn format(self, n: u32) -> String {
        format!("{}{n}", self.prefix())
    }

    /// The number in one of this series' codes, including ones given in the older, zero-padded
    /// formats (`SN004`, `L0007`, `B0012`), so numbering carries on after them.
    pub fn parse(self, s: &str) -> Option<u32> {
        let digits = s.strip_prefix(self.prefix()).or_else(|| self.old_prefix().and_then(|p| s.strip_prefix(p)))?;
        if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        digits.parse().ok().filter(|n| *n > 0)
    }

    /// A code given in an older, zero-padded format, written the current way: `SN004` → `SN4`,
    /// `L0007-1` → `LT7-1`, `B0012` → `B12`. None when it's already current or isn't one of
    /// this series' codes (a serial someone typed, like `SN-ab12`).
    pub fn modernize(self, s: &str) -> Option<String> {
        let (head, tail) = s.split_once('-').map_or((s, None), |(h, t)| (h, Some(t)));
        let mut out = self.format(self.parse(head)?);
        if let Some(t) = tail {
            out.push('-');
            out.push_str(t);
        }
        (out != s).then_some(out)
    }

    /// The next number after the ones already issued for a part.
    pub fn next<'a>(self, issued: impl IntoIterator<Item = &'a str>) -> String {
        let max = issued.into_iter().filter_map(|s| self.parse(s)).max().unwrap_or(0);
        self.format(max + 1)
    }
}

/// STK-14 / STK-16 projection: when will a part reach its minimum (or run out, minimum 0)?
#[derive(Debug, Clone, PartialEq)]
pub enum Projection {
    /// Fewer than 3 uses or stocktakes in the window.
    NotEnoughHistory,
    /// Usage isn't going down (net additions or flat).
    NotDecreasing,
    AlreadyBelow,
    /// Days from `now` until the minimum is reached.
    Days(f64),
}

const DAY_MS: f64 = 86_400_000.0;

/// Least-squares line through cumulative net use over the window, ending at `now` (so a quiet
/// stretch since the last use slows the rate). `uses` are (time ms, amount used) inside the
/// window: positive for a use or a stocktake that found less, negative for a stocktake that
/// found more. `on_hand` and `minimum` in the part's canonical unit. History shorter than a day
/// (say, a whole shelf counted in a minute) is spread over a day rather than read as a rate.
pub fn project(uses: &[(u64, Qty)], now: u64, on_hand: Qty, minimum: Qty) -> Projection {
    if on_hand <= minimum {
        return Projection::AlreadyBelow;
    }
    if uses.len() < 3 {
        return Projection::NotEnoughHistory;
    }
    let mut sorted = uses.to_vec();
    sorted.sort_by_key(|u| u.0);
    let t0 = sorted[0].0;
    let end = now.max(sorted[sorted.len() - 1].0);
    let mut pts: Vec<(f64, f64)> = Vec::with_capacity(sorted.len() + 1);
    let mut cum = 0f64;
    for (t, q) in &sorted {
        cum += q.micro() as f64 / 1e6;
        pts.push(((t - t0) as f64 / DAY_MS, cum));
    }
    let span_days = (end - t0) as f64 / DAY_MS;
    let per_day = if span_days < 1.0 {
        // Less than a day of history: what was used, over one day.
        cum
    } else {
        if end > sorted[sorted.len() - 1].0 {
            pts.push((span_days, cum));
        }
        let n = pts.len() as f64;
        let (sx, sy) = pts.iter().fold((0.0, 0.0), |(a, b), (x, y)| (a + x, b + y));
        let (mx, my) = (sx / n, sy / n);
        let (num, den) = pts.iter().fold((0.0, 0.0), |(a, b), (x, y)| (a + (x - mx) * (y - my), b + (x - mx) * (x - mx)));
        if den == 0.0 {
            return Projection::NotEnoughHistory;
        }
        num / den
    };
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
        assert_eq!(Series::Serial.format(4), "SN4");
        assert_eq!(Series::Lot.format(7), "LT7");
        assert_eq!(Series::Batch.format(12), "B12");
        assert_eq!(Series::Serial.format(1000), "SN1000");
        // Rev B continues rev A's serials: the issued list spans every revision.
        assert_eq!(Series::Serial.next(["SN1", "SN2", "SN3"]), "SN4");
        assert_eq!(Series::Serial.next(Vec::<&str>::new()), "SN1");
        // Numbers given in the old zero-padded formats still count.
        assert_eq!(Series::Serial.next(["SN001", "SN009"]), "SN10");
        assert_eq!(Series::Lot.next(["L0003", "LT2"]), "LT4");
        assert_eq!(Series::Batch.next(["B0012"]), "B13");
        assert_eq!(Series::Lot.parse("L0007"), Some(7));
        assert_eq!(Series::Lot.parse("LT7"), Some(7));
        assert_eq!(Series::Lot.parse("LT"), None);
        assert_eq!(Series::Lot.parse("LT0"), None);
        assert_eq!(Series::Serial.parse("SN-004"), None);
        assert_eq!(Series::Serial.parse("LT4"), None);
        // Codes given in the old formats are rewritten once (an offcut keeps its piece number).
        assert_eq!(Series::Serial.modernize("SN001").as_deref(), Some("SN1"));
        assert_eq!(Series::Lot.modernize("L0003").as_deref(), Some("LT3"));
        assert_eq!(Series::Lot.modernize("L0003-2").as_deref(), Some("LT3-2"));
        assert_eq!(Series::Lot.modernize("LT03").as_deref(), Some("LT3"));
        assert_eq!(Series::Batch.modernize("B0012").as_deref(), Some("B12"));
        for current in ["SN1", "LT3-2", "SN-ab12", "LOT42", "fin stock"] {
            assert_eq!(Series::Serial.modernize(current), None, "{current}");
            assert_eq!(Series::Lot.modernize(current), None, "{current}");
        }
    }

    #[test]
    fn stk_14_projection() {
        let day = 86_400_000u64;
        let q = |s: &str| Qty::parse(s).unwrap();
        // 10 a day for 4 days, asked on the last day; 100 on hand, minimum 20 → 8 days.
        let uses: Vec<_> = (0..4).map(|d| (d * day, q("10"))).collect();
        match project(&uses, 3 * day, q("100"), q("20")) {
            Projection::Days(d) => assert!((d - 8.0).abs() < 1e-9, "{d}"),
            other => panic!("{other:?}"),
        }
        assert_eq!(project(&uses[..2], 3 * day, q("100"), q("20")), Projection::NotEnoughHistory);
        assert_eq!(project(&uses, 3 * day, q("20"), q("20")), Projection::AlreadyBelow);
        // Nothing used for a month since: the rate drops, so the date moves out.
        match project(&uses, 33 * day, q("100"), q("20")) {
            Projection::Days(d) => assert!(d > 8.0 * 3.0, "{d}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn stk_16_runout_from_uses_and_stocktakes() {
        let day = 86_400_000u64;
        let q = |s: &str| Qty::parse(s).unwrap();
        // A shelf counted in a minute: 3 stocktakes that found 2 short each, read as 6 over a
        // day, not as 6 a minute. 30 left → 5 days.
        let burst: Vec<_> = (0..3).map(|i| (day + i * 20_000, q("2"))).collect();
        match project(&burst, day + 60_000, q("30"), Qty::ZERO) {
            Projection::Days(d) => assert!((d - 5.0).abs() < 1e-9, "{d}"),
            other => panic!("{other:?}"),
        }
        // A stocktake that found more than expected cancels use: net nothing used.
        let found: Vec<_> = vec![(0, q("5")), (day, q("5")), (2 * day, q("-10"))];
        assert_eq!(project(&found, 2 * day, q("30"), Qty::ZERO), Projection::NotDecreasing);
        assert_eq!(project(&found, 2 * day, Qty::ZERO, Qty::ZERO), Projection::AlreadyBelow);
    }
}
