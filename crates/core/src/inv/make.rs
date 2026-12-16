//! Make (§26): pre-filling a completion's pick panel (MAKE-07), and cutting raw material's
//! blanks in order (RAW-10).

use super::qty::Qty;
use super::raw::{Blank, CutAt, Size};
use super::stock::StockItem;
use std::collections::{BTreeMap, BTreeSet};

/// RAW-10: cutting blanks from raw pieces in order, without touching stock, so the pick panel's
/// counts and the completion's cuts agree, across every input of a run. A blank comes from the
/// piece being cut while it still fits what's left, then from the item's next whole piece: split
/// off as an offcut while others remain, cut where it is when it's the last.
#[derive(Debug, Default, Clone)]
pub struct PieceSim {
    /// Each piece's size now and how many whole pieces it is.
    items: BTreeMap<String, (Option<Size>, i128)>,
    /// The piece being cut from each item.
    working: BTreeMap<String, String>,
    /// Pieces a cut changed the size of (offcuts, and pieces cut where they are).
    cut: BTreeSet<String>,
}

/// One cut the simulation made: from which item, where, and the offcut's id if it split one off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimCut {
    pub item_id: String,
    pub at: CutAt,
    pub offcut_id: Option<String>,
    /// Cut where it is, from a piece alone in its item (not split off one of several).
    pub alone: bool,
    /// Something usable is left of the piece cut.
    pub rest: bool,
}

impl PieceSim {
    /// Cut one blank for an input picked from `src`, or None when it gives no more. `fresh` is the
    /// id an offcut split off now would get.
    pub fn cut_one(&mut self, src: &StockItem, blank: &Blank, kerf: Qty, fresh: String) -> Option<SimCut> {
        self.items.entry(src.id.clone()).or_insert_with(|| (src.size.clone(), src.qty.micro() / 1_000_000));
        if let Some(w) = self.working.get(&src.id).cloned().filter(|w| w != &src.id) {
            if let Some((Some(size), 1)) = self.items.get(&w).cloned() {
                if let Some(c) = size.cuts(blank, kerf).into_iter().next() {
                    self.items.insert(w.clone(), (c.rest.clone(), if c.rest.is_some() { 1 } else { 0 }));
                    if c.rest.is_none() {
                        self.working.remove(&src.id);
                    }
                    self.cut.insert(w.clone());
                    return Some(SimCut { item_id: w, at: c.at, offcut_id: None, alone: true, rest: c.rest.is_some() });
                }
            }
            // Too small for this blank: it stays a piece of its own.
        }
        let (Some(size), n) = self.items.get(&src.id).cloned()? else { return None };
        if n <= 0 {
            return None;
        }
        let c = size.cuts(blank, kerf).into_iter().next()?;
        if n == 1 {
            self.items.insert(src.id.clone(), (c.rest.clone(), if c.rest.is_some() { 1 } else { 0 }));
            self.working.insert(src.id.clone(), src.id.clone());
            self.cut.insert(src.id.clone());
            return Some(SimCut { item_id: src.id.clone(), at: c.at, offcut_id: None, alone: true, rest: c.rest.is_some() });
        }
        self.items.insert(src.id.clone(), (Some(size), n - 1));
        let offcut_id = c.rest.clone().map(|r| {
            self.items.insert(fresh.clone(), (Some(r), 1));
            self.working.insert(src.id.clone(), fresh.clone());
            self.cut.insert(fresh.clone());
            fresh
        });
        let rest = offcut_id.is_some();
        Some(SimCut { item_id: src.id.clone(), at: c.at, offcut_id, alone: false, rest })
    }

    /// The pieces left whose size changed, for new labels.
    pub fn leftovers(&self) -> Vec<String> {
        self.cut.iter().filter(|id| self.items.get(*id).is_some_and(|(s, n)| s.is_some() && *n >= 1)).cloned().collect()
    }
}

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
    use crate::inv::stock::{Status, Tracking};

    fn piece(id: &str, n: i64, len: &str) -> StockItem {
        StockItem {
            id: id.into(),
            part_id: "rod".into(),
            revision_id: None,
            tracking: Tracking::Lot,
            qty: Qty::whole(n),
            location_id: Some("root".into()),
            status: Status::Ok,
            serial: None,
            lot: Some("LT1".into()),
            installed_in: None,
            unit_price: None,
            expiry: None,
            supplier_lot: None,
            made_by_run: None,
            batch_id: None,
            mass: None,
            supplier: None,
            notes: String::new(),
            photos: vec![],
            created_ms: 0,
            size: Some(Size::Round { l: Qty::parse(len).unwrap(), d: Qty::whole(25) }),
            piece: None,
            filed: None,
            name: None,
            tare: None,
        }
    }

    #[test]
    fn raw_10_blanks_come_from_the_piece_being_cut_then_the_next() {
        let kerf = Qty::parse("3.175").unwrap();
        let long = Blank::Round { l: Qty::whole(100), d: Qty::whole(25) };
        let short = Blank::Round { l: Qty::whole(50), d: Qty::whole(25) };
        let two = piece("two", 2, "250");
        let mut sim = PieceSim::default();
        let mut n = 0;
        let mut fresh = || {
            n += 1;
            format!("off{n}")
        };
        // From one of two pieces: split off, then cut that offcut again.
        let a = sim.cut_one(&two, &long, kerf, fresh()).unwrap();
        assert_eq!((a.item_id.as_str(), a.offcut_id.as_deref()), ("two", Some("off1")));
        let b = sim.cut_one(&two, &long, kerf, fresh()).unwrap();
        assert_eq!((b.item_id.as_str(), b.offcut_id), ("off1", None));
        // 250 − 2 × 103.175 = 43.65 left: too short for 50, so the last piece is cut where it is.
        let c = sim.cut_one(&two, &short, kerf, fresh()).unwrap();
        assert_eq!((c.item_id.as_str(), c.offcut_id), ("two", None));
        for _ in 0..3 {
            sim.cut_one(&two, &short, kerf, fresh()).unwrap();
        }
        // 250 − 4 × 53.175 = 37.3: nothing more fits.
        assert_eq!(sim.cut_one(&two, &short, kerf, fresh()), None);
        assert_eq!(sim.leftovers(), vec!["off1".to_string(), "two".to_string()]);
        // A blank the whole piece: used up, no offcut.
        let exact = piece("exact", 2, "100");
        let mut sim = PieceSim::default();
        assert_eq!(sim.cut_one(&exact, &long, kerf, "x".into()).unwrap().offcut_id, None);
        assert_eq!(sim.cut_one(&exact, &long, kerf, "y".into()).unwrap().item_id, "exact");
        assert_eq!(sim.cut_one(&exact, &long, kerf, "z".into()), None);
        assert!(sim.leftovers().is_empty());
    }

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
