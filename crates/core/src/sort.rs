//! UI-08: the orders the procedure and run lists can be sorted in. Each "by me" order reads the
//! `edits` table (migration 0009): who last edited each procedure or worked on each run, and when.
//! Name orders are natural (see [`natural_cmp`]), so they are sorted in Rust, not SQL.

pub use crate::inv::order::natural_cmp;

/// The procedure lists' orders (a workspace's or folder's contents, Shared with me). Folders are
/// always listed first, by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProcSort {
    /// What the caller edited most recently first, then the rest by their last edit by anyone.
    #[default]
    Mine,
    /// Most recently edited by anyone first.
    Edited,
    Newest,
    Oldest,
    Name,
    NameDesc,
}

/// When a procedure was last edited by anyone: its `edits` rows, or its own `updated_ms`.
const PROC_EDITED: &str = "max(p.updated_ms, COALESCE((SELECT MAX(e.ms) FROM edits e WHERE e.kind = 'procedure' AND e.id = p.id), 0)) DESC";

impl ProcSort {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "mine" => Self::Mine,
            "edited" => Self::Edited,
            "new" => Self::Newest,
            "old" => Self::Oldest,
            "name" => Self::Name,
            "name-desc" => Self::NameDesc,
            _ => return None,
        })
    }

    /// The `ORDER BY` terms over `procedures p`, or `None` for the name orders. `Mine` reads the
    /// caller's user id from parameter `?{me}`.
    pub fn sql(self, me: usize) -> Option<String> {
        Some(match self {
            Self::Mine => format!(
                "(SELECT e.ms FROM edits e WHERE e.kind = 'procedure' AND e.id = p.id AND e.user_id = ?{me}) DESC NULLS LAST, {PROC_EDITED}, p.id"
            ),
            Self::Edited => format!("{PROC_EDITED}, p.id"),
            Self::Newest => "p.created_ms DESC, p.id".into(),
            Self::Oldest => "p.created_ms ASC, p.id".into(),
            Self::Name | Self::NameDesc => return None,
        })
    }

    /// Whether `sql` takes the caller's id.
    pub fn needs_me(self) -> bool {
        self == Self::Mine
    }
}

/// The run lists' orders (the Runs page, a procedure's runs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RunSort {
    /// The runs the caller worked on most recently first, then the rest by their last change.
    #[default]
    Mine,
    /// Most recently changed by anyone first.
    Edited,
    /// Open runs first, soonest deadline first (no deadline last), then newest.
    Deadline,
    Newest,
    Oldest,
    /// By serial: procedure title, then revision, then run number.
    Serial,
}

impl RunSort {
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "mine" => Self::Mine,
            "edited" => Self::Edited,
            "deadline" => Self::Deadline,
            "new" => Self::Newest,
            "old" => Self::Oldest,
            "serial" => Self::Serial,
            _ => return None,
        })
    }

    /// The `ORDER BY` terms over `runs r`, or `None` for the serial order. `Mine` reads the
    /// caller's user id from parameter `?{me}`.
    pub fn sql(self, me: usize) -> Option<String> {
        Some(match self {
            Self::Mine => {
                format!("(SELECT e.ms FROM edits e WHERE e.kind = 'run' AND e.id = r.id AND e.user_id = ?{me}) DESC NULLS LAST, r.updated_ms DESC, r.id")
            }
            Self::Edited => "r.updated_ms DESC, r.id".into(),
            Self::Deadline => "r.state = 'open' DESC, COALESCE(r.deadline_ms, 9e15), r.created_ms DESC, r.id".into(),
            Self::Newest => "r.created_ms DESC, r.id".into(),
            Self::Oldest => "r.created_ms ASC, r.id".into(),
            Self::Serial => return None,
        })
    }

    pub fn needs_me(self) -> bool {
        self == Self::Mine
    }
}

/// A run's serial, "Make a rocket Rev B Run 3", for [`RunSort::Serial`].
pub struct Serial<'a> {
    pub title: &'a str,
    pub letter: &'a str,
    pub number: Option<u64>,
}

/// Title naturally, then revision (A … Z, AA …), then run number (unnumbered last).
pub fn serial_cmp(a: &Serial<'_>, b: &Serial<'_>) -> core::cmp::Ordering {
    natural_cmp(a.title, b.title)
        .then_with(|| a.letter.len().cmp(&b.letter.len()).then_with(|| a.letter.cmp(b.letter)))
        .then_with(|| a.number.is_none().cmp(&b.number.is_none()).then_with(|| a.number.cmp(&b.number)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_only_known_orders() {
        for (s, o) in [
            ("mine", ProcSort::Mine),
            ("edited", ProcSort::Edited),
            ("new", ProcSort::Newest),
            ("old", ProcSort::Oldest),
            ("name", ProcSort::Name),
            ("name-desc", ProcSort::NameDesc),
        ] {
            assert_eq!(ProcSort::parse(s), Some(o));
        }
        for (s, o) in [
            ("mine", RunSort::Mine),
            ("edited", RunSort::Edited),
            ("deadline", RunSort::Deadline),
            ("new", RunSort::Newest),
            ("old", RunSort::Oldest),
            ("serial", RunSort::Serial),
        ] {
            assert_eq!(RunSort::parse(s), Some(o));
        }
        for bad in ["", "Name", "title; DROP TABLE runs", "ipn"] {
            assert_eq!(ProcSort::parse(bad), None);
            assert_eq!(RunSort::parse(bad), None);
        }
        assert_eq!(ProcSort::default(), ProcSort::Mine);
        assert_eq!(RunSort::default(), RunSort::Mine);
    }

    #[test]
    fn only_the_by_me_orders_take_the_caller() {
        assert!(ProcSort::Mine.sql(3).unwrap().contains("?3"));
        assert!(RunSort::Mine.sql(5).unwrap().contains("?5"));
        for o in [ProcSort::Edited, ProcSort::Newest, ProcSort::Oldest] {
            assert!(!o.needs_me() && !o.sql(1).unwrap().contains('?'));
        }
        for o in [RunSort::Edited, RunSort::Deadline, RunSort::Newest, RunSort::Oldest] {
            assert!(!o.needs_me() && !o.sql(1).unwrap().contains('?'));
        }
        assert_eq!(ProcSort::Name.sql(1), None);
        assert_eq!(RunSort::Serial.sql(1), None);
    }

    #[test]
    fn serials_sort_by_title_revision_then_number() {
        let s = |title, letter, number| Serial { title, letter, number };
        let mut v = [
            s("Seal 10", "A", Some(1)),
            s("seal 9", "B", Some(2)),
            s("Seal 9", "AA", Some(1)),
            s("Seal 9", "B", None),
            s("Seal 9", "B", Some(10)),
            s("Seal 9", "Z", Some(1)),
        ];
        v.sort_by(serial_cmp);
        let got: Vec<_> = v.iter().map(|r| format!("{} {} {:?}", r.title, r.letter, r.number)).collect();
        assert_eq!(
            got,
            ["seal 9 B Some(2)", "Seal 9 B Some(10)", "Seal 9 B None", "Seal 9 Z Some(1)", "Seal 9 AA Some(1)", "Seal 10 A Some(1)"]
        );
    }
}
