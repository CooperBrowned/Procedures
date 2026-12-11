//! Make (§26): pre-filling a completion's pick panel (MAKE-07).

use super::qty::Qty;

/// A stock item that could supply an input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub item_id: String,
    /// Available quantity in the item.
    pub qty: Qty,
    /// ISO date, if the item expires.
    pub expiry: Option<String>,
    pub created_ms: u64,
}

/// MAKE-07 [ASSUMED]: take `need` from `candidates` earliest-expiring first (items that never
/// expire after those that do), then oldest first. Returns (item, quantity) pairs; their sum is
/// less than `need` only when there isn't enough.
pub fn prefill(candidates: &[Candidate], need: Qty) -> Vec<(String, Qty)> {
    let mut order: Vec<&Candidate> = candidates.iter().filter(|c| c.qty.is_positive()).collect();
    order.sort_by(|a, b| {
        let ea = a.expiry.as_deref().unwrap_or("9999-12-31");
        let eb = b.expiry.as_deref().unwrap_or("9999-12-31");
        ea.cmp(eb).then(a.created_ms.cmp(&b.created_ms)).then(a.item_id.cmp(&b.item_id))
    });
    let mut left = need;
    let mut out = Vec::new();
    for c in order {
        if !left.is_positive() {
            break;
        }
        let take = if c.qty < left { c.qty } else { left };
        out.push((c.item_id.clone(), take));
        left = left.checked_sub(take).unwrap_or(Qty::ZERO);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn c(id: &str, qty: &str, expiry: Option<&str>, created_ms: u64) -> Candidate {
        Candidate { item_id: id.into(), qty: Qty::parse(qty).unwrap(), expiry: expiry.map(Into::into), created_ms }
    }

    #[test]
    fn make_07_prefill_earliest_expiry_then_oldest() {
        let cands = vec![
            c("new-no-expiry", "100", None, 30),
            c("old-no-expiry", "100", None, 10),
            c("late", "50", Some("2027-06-01"), 40),
            c("soon", "20", Some("2027-01-15"), 50),
            c("empty", "0", Some("2026-01-01"), 1),
        ];
        let got = prefill(&cands, Qty::parse("150").unwrap());
        assert_eq!(
            got,
            vec![
                ("soon".into(), Qty::parse("20").unwrap()),
                ("late".into(), Qty::parse("50").unwrap()),
                ("old-no-expiry".into(), Qty::parse("80").unwrap())
            ]
        );
        // Not enough: everything, summing short.
        let all = prefill(&cands, Qty::parse("1000").unwrap());
        assert_eq!(all.iter().map(|(_, q)| q.micro()).sum::<i128>(), Qty::parse("270").unwrap().micro());
        assert!(prefill(&cands, Qty::ZERO).is_empty());
    }
}
