//! INV-06: the orders the inventory lists can be sorted in. Names, serials and lots compare
//! naturally (case-insensitive, digit runs as numbers), so `SN-2` comes before `SN-10`.

use core::cmp::Ordering;

use super::qty::Qty;

/// Case-insensitive, with runs of digits compared by value: `R2` < `R10`, `Box 9` < `box 10`.
/// Strings that differ only in case or leading zeros compare equal; callers break ties.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let run = |it: &mut core::iter::Peekable<core::str::Chars<'_>>| {
                    let mut s = String::new();
                    while let Some(c) = it.peek().copied().filter(char::is_ascii_digit) {
                        s.push(c);
                        it.next();
                    }
                    s
                };
                let (m, n) = (run(&mut x), run(&mut y));
                let (mt, nt) = (m.trim_start_matches('0'), n.trim_start_matches('0'));
                let by_value = mt.len().cmp(&nt.len()).then_with(|| mt.cmp(nt));
                if by_value != Ordering::Equal {
                    return by_value;
                }
            }
            (Some(c), Some(d)) => {
                let o = c.to_lowercase().cmp(d.to_lowercase());
                if o != Ordering::Equal {
                    return o;
                }
                x.next();
                y.next();
            }
        }
    }
}

/// The parts list's orders. The list is read from SQL, so each maps to an `ORDER BY`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PartSort {
    /// The parts the caller edited most recently first, then the rest by their last edit by
    /// anyone.
    #[default]
    Mine,
    /// Most recently edited by anyone first.
    Edited,
    /// Newest part number first.
    Newest,
    Oldest,
    Name,
    NameDesc,
    /// By IPN, which reads in category order.
    Ipn,
}

impl PartSort {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "mine" => Self::Mine,
            // "updated" was this order's name before "mine" existed.
            "edited" | "updated" => Self::Edited,
            "new" => Self::Newest,
            "old" => Self::Oldest,
            "name" => Self::Name,
            "name-desc" => Self::NameDesc,
            "ipn" => Self::Ipn,
            _ => return None,
        })
    }

    /// The `ORDER BY` terms, over the workspace's `parts` table and its `edits` index. Ties
    /// break on the part number, which is unique. `Mine` has one `?`: the caller's user id.
    pub fn sql(self) -> &'static str {
        match self {
            Self::Mine => {
                "(SELECT ms FROM edits WHERE kind = 'part' AND id = parts.id AND user_id = ?) DESC NULLS LAST,
                 (SELECT MAX(ms) FROM edits WHERE kind = 'part' AND id = parts.id) DESC NULLS LAST, updated_ms DESC, number DESC"
            }
            Self::Edited => {
                "(SELECT MAX(ms) FROM edits WHERE kind = 'part' AND id = parts.id) DESC NULLS LAST, updated_ms DESC, number DESC"
            }
            Self::Newest => "number DESC",
            Self::Oldest => "number ASC",
            Self::Name => "name COLLATE NOCASE ASC, number DESC",
            Self::NameDesc => "name COLLATE NOCASE DESC, number DESC",
            Self::Ipn => "ipn COLLATE NOCASE ASC, number ASC",
        }
    }
}

/// The stock lists' orders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockSort {
    /// The items the caller changed most recently first (added, moved, used, counted, edited),
    /// then the rest by their last change by anyone.
    Mine,
    /// Most recently changed by anyone first.
    Edited,
    Newest,
    Oldest,
    /// Part name, then serial or lot.
    Part,
    /// Location path, then part name, then serial or lot.
    Location,
    /// Largest quantity first.
    QtyDesc,
    /// Serial or lot, naturally.
    Code,
    /// Soonest expiry first; items with no expiry last.
    Expiry,
}

impl StockSort {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "mine" => Self::Mine,
            "edited" => Self::Edited,
            "new" => Self::Newest,
            "old" => Self::Oldest,
            "part" => Self::Part,
            "location" => Self::Location,
            "qty" => Self::QtyDesc,
            "code" => Self::Code,
            "expiry" => Self::Expiry,
            _ => return None,
        })
    }

    /// The orders SQL gives directly, as `ORDER BY` terms over `items` and the `edits` index
    /// (`Mine` has one `?`: the caller's user id). `None`: sorted with [`stock_cmp`].
    pub fn sql(self) -> Option<&'static str> {
        Some(match self {
            Self::Mine => {
                "(SELECT ms FROM edits WHERE kind = 'item' AND id = items.id AND user_id = ?) DESC NULLS LAST,
                 (SELECT MAX(ms) FROM edits WHERE kind = 'item' AND id = items.id) DESC NULLS LAST, created_ms DESC, id"
            }
            Self::Edited => "(SELECT MAX(ms) FROM edits WHERE kind = 'item' AND id = items.id) DESC NULLS LAST, created_ms DESC, id",
            Self::Newest => "created_ms DESC, id",
            Self::Oldest => "created_ms ASC, id",
            _ => return None,
        })
    }
}

/// What a stock row is sorted on.
#[derive(Debug, Clone, Copy)]
pub struct StockKey<'a> {
    pub part: &'a str,
    /// The location's path, outermost first; empty when installed or used up.
    pub location: &'a [String],
    /// Serial, else lot, else empty.
    pub code: &'a str,
    pub qty: Qty,
    pub expiry: Option<&'a str>,
    pub created_ms: u64,
    pub id: &'a str,
}

fn path_cmp(a: &[String], b: &[String]) -> Ordering {
    // No location sorts after every place.
    match (a.is_empty(), b.is_empty()) {
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        _ => {}
    }
    for (m, n) in a.iter().zip(b) {
        let o = natural_cmp(m, n);
        if o != Ordering::Equal {
            return o;
        }
    }
    a.len().cmp(&b.len())
}

pub fn stock_cmp(sort: StockSort, a: &StockKey<'_>, b: &StockKey<'_>) -> Ordering {
    let part = || natural_cmp(a.part, b.part);
    let code = || natural_cmp(a.code, b.code);
    let newest = || b.created_ms.cmp(&a.created_ms);
    let o = match sort {
        // SQL orders these (`StockSort::sql`); here they keep the order they came in.
        StockSort::Mine | StockSort::Edited => return Ordering::Equal,
        StockSort::Newest => newest(),
        StockSort::Oldest => a.created_ms.cmp(&b.created_ms),
        StockSort::Part => part().then_with(code),
        StockSort::Location => path_cmp(a.location, b.location).then_with(part).then_with(code),
        StockSort::QtyDesc => b.qty.cmp(&a.qty).then_with(part),
        StockSort::Code => {
            // Items with no serial or lot go last.
            (a.code.is_empty()).cmp(&b.code.is_empty()).then_with(code).then_with(part)
        }
        StockSort::Expiry => match (a.expiry, b.expiry) {
            (Some(x), Some(y)) => x.cmp(y),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        }
        .then_with(part),
    };
    o.then_with(newest).then_with(|| a.id.cmp(b.id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(mut v: Vec<&str>) -> Vec<&str> {
        v.sort_by(|a, b| natural_cmp(a, b));
        v
    }

    #[test]
    fn natural_order() {
        assert_eq!(sorted(vec!["SN-10", "SN-2", "SN-1"]), ["SN-1", "SN-2", "SN-10"]);
        assert_eq!(sorted(vec!["box 10", "Box 9", "box 1"]), ["box 1", "Box 9", "box 10"]);
        assert_eq!(sorted(vec!["b", "A", "a"]), ["A", "a", "b"]);
        assert_eq!(sorted(vec!["R007", "R7", "R10"]), ["R007", "R7", "R10"]);
        assert_eq!(sorted(vec!["", "x"]), ["", "x"]);
        assert_eq!(natural_cmp("10k", "4.7k"), Ordering::Greater);
    }

    #[test]
    fn parses_only_known_orders() {
        assert_eq!(PartSort::parse("name"), Some(PartSort::Name));
        assert_eq!(PartSort::parse("name; DROP TABLE parts"), None);
        assert_eq!(PartSort::parse("updated"), Some(PartSort::Edited));
        assert_eq!(PartSort::default(), PartSort::Mine);
        assert!(StockSort::Mine.sql().is_some() && StockSort::Part.sql().is_none());
        assert_eq!(StockSort::parse("location"), Some(StockSort::Location));
        assert_eq!(StockSort::parse("nope"), None);
    }

    fn key<'a>(part: &'a str, location: &'a [String], code: &'a str, qty: i64, expiry: Option<&'a str>, created_ms: u64) -> StockKey<'a> {
        StockKey { part, location, code, qty: Qty::whole(qty), expiry, created_ms, id: part }
    }

    #[test]
    fn stock_orders() {
        let shelf = vec!["Shop".to_string(), "Shelf 2".to_string()];
        let shelf10 = vec!["Shop".to_string(), "Shelf 10".to_string()];
        let none: Vec<String> = vec![];
        let a = key("Bolt", &shelf10, "SN-10", 1, Some("2027-01-01"), 1);
        let b = key("bolt", &shelf, "SN-2", 5, None, 2);
        let c = key("Anchor", &none, "", 3, Some("2026-06-01"), 3);
        let order = |s: StockSort| {
            let mut v = [a, b, c];
            v.sort_by(|x, y| stock_cmp(s, x, y));
            v.iter().map(|k| k.created_ms).collect::<Vec<_>>()
        };
        assert_eq!(order(StockSort::Newest), [3, 2, 1]);
        assert_eq!(order(StockSort::Oldest), [1, 2, 3]);
        assert_eq!(order(StockSort::Part), [3, 2, 1]);
        assert_eq!(order(StockSort::Location), [2, 1, 3]);
        assert_eq!(order(StockSort::QtyDesc), [2, 3, 1]);
        assert_eq!(order(StockSort::Code), [2, 1, 3]);
        assert_eq!(order(StockSort::Expiry), [3, 1, 2]);
    }
}
