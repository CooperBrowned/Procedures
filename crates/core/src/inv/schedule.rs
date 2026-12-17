//! BOM-09: how long one of a part takes to build if started today ([`schedule_forward`]), and
//! SCHED-02..05 (paused, branch `schedule-wip`): a goal's plan. "N of a part by a date" expands through the part's BOM into
//! tasks: a **make** task for a part a procedure makes (so many runs of it), a **buy** task for
//! what's bought, nothing for what stock on hand already covers. Then the tasks are scheduled
//! backwards from the due date: each ends when the task that needs it starts (as late as
//! possible), a make task lasting the part's lead time or its hands-on build hours at
//! [`HOURS_PER_DAY`] a day, seven days a week, whichever is longer; a buy task its lead time.
//!
//! Pure: the Workspace DO supplies the BOMs, stock and which procedure makes what, and the
//! Worker stores the rows. Dates are day numbers (days since 1970-01-01).

use crate::inv::bom::{bom_lines, Available, Catalog, Key, MAX_DEPTH};
use crate::inv::ipn::Kind;
use crate::inv::part::Source;
use crate::inv::qty::Qty;
use crate::inv::raw::Blank;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

/// SCHED-04: the calendar for build hours: 8 working hours a day, every day.
pub const HOURS_PER_DAY: i128 = 8;
/// BOM-09: a bought part (catalog or raw) with no lead time anywhere is assumed to take two
/// weeks to arrive, and flagged [`Flag::NoLeadTime`].
pub const DEFAULT_BUY_LEAD_DAYS: u32 = 14;
/// A plan has at most this many rows; past it the rest is cut off and flagged.
pub const MAX_ROWS: usize = 400;

/// What the plan needs to know about a part beyond its BOM.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanPart {
    pub name: String,
    pub ipn: String,
    pub source: Option<Source>,
    /// Elapsed days to make or get it (PART-16).
    pub lead_days: Option<Qty>,
    /// The preferred supplier listing's lead time (PART-09), for bought parts.
    pub buy_lead_days: Option<Qty>,
    /// Hands-on hours per unit (PART-16), when no procedure says.
    pub build_hours: Option<Qty>,
}

/// A procedure revision that makes a part (MAKE-01), as the plan uses it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Maker {
    pub procedure_id: String,
    pub revision_id: String,
    pub letter: String,
    pub title: String,
    /// PROC-04: `P00007`.
    pub code: Option<String>,
    /// How many of the part one run makes.
    pub per_run: Qty,
    /// MAKE-11: hands-on hours per run.
    pub build_hours: Option<Qty>,
    /// Process materials per run (MAKE-02): part, revision, quantity, blank.
    pub materials: Vec<Material>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Material {
    pub part_id: String,
    pub revision_id: Option<String>,
    pub qty: Qty,
    pub blank: Option<Blank>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RowKind {
    Make,
    Buy,
    /// Stock on hand covers it: no task.
    Stock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Flag {
    /// A part meant to be made, but no locked procedure revision makes it.
    NoProcedure,
    /// Made, with neither a lead time nor build hours: given one day.
    NoTime,
    /// Bought, with no lead time: given [`DEFAULT_BUY_LEAD_DAYS`].
    NoLeadTime,
    /// The plan was too big; rows past [`MAX_ROWS`] were left out.
    Truncated,
}

/// One row of a plan: a task, or a line stock covers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanRow {
    /// Stable within the goal across re-plans: the path of BOM line ids from the root (`root`,
    /// `root/<line>`, `root/<line>/m:<part>` for a process material).
    pub key: String,
    pub parent: Option<String>,
    pub depth: u32,
    pub kind: RowKind,
    pub part_id: String,
    pub revision_id: Option<String>,
    pub blank: Option<Blank>,
    pub name: String,
    pub ipn: String,
    /// What the parent needs.
    pub need: Qty,
    /// Of that, what stock on hand covers (SCHED-03: counted, not reserved).
    pub in_stock: Qty,
    /// To make (runs × per run, so it may be more than needed) or to buy.
    pub qty: Qty,
    pub runs: u32,
    pub maker: Option<Maker>,
    /// Hands-on hours (make tasks), if known.
    pub hours: Option<Qty>,
    pub days: u32,
    pub start: i64,
    pub end: i64,
    pub flags: Vec<Flag>,
    /// BOM-09: on the longest chain: making it any later makes the whole thing later.
    #[serde(default)]
    pub critical: bool,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PlanError {
    #[error("the quantity must be more than zero")]
    NotPositive,
    #[error("unknown part {0}")]
    UnknownPart(String),
}

/// SCHED-06: what someone chose for one row, by its key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Choice {
    /// Make it, even if it's bought or in stock.
    Make,
    /// Buy it, even if it's designed.
    Buy,
    /// Don't count stock on hand for it.
    NoStock,
}

pub struct PlanInput<'a> {
    pub cat: &'a dyn Catalog,
    pub parts: &'a BTreeMap<String, PlanPart>,
    /// By the part and revision it makes.
    pub makers: &'a BTreeMap<Key, Maker>,
    pub available: &'a Available<'a>,
    /// SCHED-03: count stock on hand (else make and buy everything).
    pub use_stock: bool,
    pub choices: &'a BTreeMap<String, Choice>,
}

/// Whole days, rounding up; zero or less is zero.
fn ceil_div(num: i128, den: i128) -> i128 {
    if num <= 0 || den <= 0 {
        0
    } else {
        (num + den - 1) / den
    }
}

fn ceil_days(q: Qty) -> i128 {
    ceil_div(q.micro(), Qty::whole(1).micro())
}

/// SCHED-02/03: expand `qty` of `root` into rows (unscheduled: dates are filled by
/// [`schedule`]).
pub fn expand(input: &PlanInput, root: &Key, qty: Qty) -> Result<Vec<PlanRow>, PlanError> {
    if !qty.is_positive() {
        return Err(PlanError::NotPositive);
    }
    if input.cat.part(&root.0).is_none() {
        return Err(PlanError::UnknownPart(root.0.clone()));
    }
    let mut ex = Expander { input, rows: Vec::new(), used: BTreeMap::new() };
    ex.node("root".into(), None, 0, root.clone(), None, qty);
    Ok(ex.rows)
}

struct Expander<'a, 'b> {
    input: &'a PlanInput<'b>,
    rows: Vec<PlanRow>,
    /// Stock already counted for earlier rows of this plan, so one item isn't counted twice.
    used: BTreeMap<(String, Option<String>, Option<Blank>), Qty>,
}

impl Expander<'_, '_> {
    fn node(&mut self, key: String, parent: Option<String>, depth: u32, part: Key, blank: Option<Blank>, need: Qty) {
        if self.rows.len() >= MAX_ROWS {
            if let Some(last) = self.rows.last_mut() {
                if !last.flags.contains(&Flag::Truncated) {
                    last.flags.push(Flag::Truncated);
                }
            }
            return;
        }
        let Some(info) = self.input.cat.part(&part.0) else { return };
        // A recipe is never stocked or made on its own (MAKE-02): its ingredients are.
        if info.is_mix && depth > 0 {
            if (depth as usize) < MAX_DEPTH {
                for l in bom_lines(self.input.cat, &part) {
                    let q = l.qty.checked_mul(need).unwrap_or(need);
                    self.node(
                        format!("{key}/{}", l.id),
                        parent.clone(),
                        depth,
                        (l.child_part_id.clone(), l.child_revision_id.clone()),
                        l.blank.clone(),
                        q,
                    );
                }
            }
            return;
        }
        let meta = self.input.parts.get(&part.0).cloned().unwrap_or_default();
        let choice = self.input.choices.get(&key).copied();
        let in_stock = if self.input.use_stock && depth > 0 && choice.is_none() {
            let k = (part.0.clone(), part.1.clone(), blank.clone());
            let (have, _) = (self.input.available)(&part.0, part.1.as_deref(), blank.as_ref());
            let used = self.used.get(&k).copied().unwrap_or(Qty::ZERO);
            let left = have.checked_sub(used).filter(|q| q.is_positive()).unwrap_or(Qty::ZERO);
            let take = if left.micro() < need.micro() { left } else { need };
            if take.is_positive() {
                self.used.insert(k, used.checked_add(take).unwrap_or(used));
            }
            take
        } else {
            Qty::ZERO
        };
        let short = need.checked_sub(in_stock).unwrap_or(need);
        let mut row = PlanRow {
            key: key.clone(),
            parent,
            depth,
            kind: RowKind::Stock,
            part_id: part.0.clone(),
            revision_id: part.1.clone(),
            blank: blank.clone(),
            name: meta.name.clone(),
            ipn: meta.ipn.clone(),
            need,
            in_stock,
            qty: Qty::ZERO,
            runs: 0,
            maker: None,
            hours: None,
            days: 0,
            start: 0,
            end: 0,
            flags: Vec::new(),
            critical: false,
        };
        if !short.is_positive() {
            self.rows.push(row);
            return;
        }
        let designed = info.kind == Kind::Designed;
        let make = match choice {
            Some(Choice::Make) => designed,
            Some(Choice::Buy) => false,
            _ => designed && meta.source != Some(Source::Buy),
        };
        if !make {
            row.kind = RowKind::Buy;
            row.qty = short;
            match meta.buy_lead_days.or(meta.lead_days) {
                Some(d) => row.days = ceil_days(d) as u32,
                None => {
                    row.days = DEFAULT_BUY_LEAD_DAYS;
                    row.flags.push(Flag::NoLeadTime);
                }
            }
            self.rows.push(row);
            return;
        }
        row.kind = RowKind::Make;
        let maker = self.input.makers.get(&part).cloned();
        let (runs, made) = match &maker {
            Some(m) if m.per_run.is_positive() => {
                let runs = ceil_div(short.micro(), m.per_run.micro()).max(1);
                (runs, m.per_run.checked_mul(Qty::whole(runs as i64)).unwrap_or(short))
            }
            _ => (0, short),
        };
        row.runs = runs as u32;
        row.qty = made;
        // SCHED-04: hands-on hours, from the procedure (per run) or the part (per unit).
        row.hours = match &maker {
            Some(Maker { build_hours: Some(h), .. }) => h.checked_mul(Qty::whole(runs as i64)),
            _ => meta.build_hours.and_then(|h| h.checked_mul(made)),
        };
        let from_hours = row.hours.map(|h| ceil_div(h.micro(), Qty::whole(HOURS_PER_DAY as i64).micro()));
        let from_lead = meta.lead_days.map(ceil_days);
        row.days = match (from_lead, from_hours) {
            (None, None) => {
                row.flags.push(Flag::NoTime);
                1
            }
            (a, b) => a.unwrap_or(0).max(b.unwrap_or(0)).max(1) as u32,
        };
        if maker.is_none() {
            row.flags.push(Flag::NoProcedure);
        }
        row.maker = maker.clone();
        self.rows.push(row);
        if (depth as usize) >= MAX_DEPTH {
            return;
        }
        for l in bom_lines(self.input.cat, &part) {
            // BOM-11: a split line takes whole children (siblings in one plan aren't pooled).
            let q = l.children_for(made);
            self.node(
                format!("{key}/{}", l.id),
                Some(key.clone()),
                depth + 1,
                (l.child_part_id.clone(), l.child_revision_id.clone()),
                l.blank.clone(),
                q,
            );
        }
        if let Some(m) = maker {
            for mat in m.materials {
                let q = mat.qty.checked_mul(Qty::whole(runs as i64)).unwrap_or(mat.qty);
                self.node(format!("{key}/m:{}", mat.part_id), Some(key.clone()), depth + 1, (mat.part_id, mat.revision_id), mat.blank, q);
            }
        }
    }
}

/// SCHED-04: schedule the rows backwards from `due` (a day number): the root ends on the due
/// date, each row ends when its parent starts, or on its pinned end (`pins`, by key; the rows
/// under it follow). Stock rows take their parent's start as both dates.
pub fn schedule(rows: &mut [PlanRow], due: i64, pins: &BTreeMap<String, i64>) {
    let mut start_of: BTreeMap<String, i64> = BTreeMap::new();
    // Parents come before their children (rows are in expansion order).
    for r in rows.iter_mut() {
        let end = match pins.get(&r.key) {
            Some(p) => *p,
            None => r.parent.as_ref().and_then(|p| start_of.get(p).copied()).unwrap_or(due),
        };
        r.end = end;
        r.start = end - i64::from(r.days);
        start_of.insert(r.key.clone(), r.start);
    }
}

/// BOM-09: schedule the rows as soon as possible from `today`: what's bought is ordered today,
/// stock on hand is ready today, and a part is made once everything under it is in. Marks the
/// longest chain (`critical`) and returns the day the root is done.
pub fn schedule_forward(rows: &mut [PlanRow], today: i64) -> i64 {
    // Children come after their parent (expansion order), so backwards sees them first.
    let mut ready: BTreeMap<String, i64> = BTreeMap::new();
    for r in rows.iter_mut().rev() {
        r.start = ready.get(&r.key).copied().unwrap_or(today).max(today);
        r.end = r.start + i64::from(r.days);
        r.critical = false;
        if let Some(p) = &r.parent {
            let e = ready.entry(p.clone()).or_insert(today);
            *e = (*e).max(r.end);
        }
    }
    let Some(root) = rows.first_mut() else { return today };
    root.critical = true;
    let done = root.end;
    // A row is on the longest chain when its parent is and it's what the parent waits for.
    let mut on: BTreeMap<String, i64> = BTreeMap::new();
    on.insert(rows[0].key.clone(), rows[0].start);
    for r in rows.iter_mut().skip(1) {
        if let Some(start) = r.parent.as_ref().and_then(|p| on.get(p)).copied() {
            if r.end == start && r.end > today {
                r.critical = true;
                on.insert(r.key.clone(), r.start);
            }
        }
    }
    done
}

/// Days since 1970-01-01 for a `YYYY-MM-DD` date (proleptic Gregorian).
pub fn day_number(date: &str) -> Option<i64> {
    let mut it = date.trim().splitn(3, '-');
    let y: i64 = it.next()?.parse().ok()?;
    let m: i64 = it.next()?.parse().ok()?;
    let d: i64 = it.next()?.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || !(1970..=9999).contains(&y) {
        return None;
    }
    // Howard Hinnant's days_from_civil.
    let y2 = if m <= 2 { y - 1 } else { y };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let n = era * 146_097 + doe - 719_468;
    (date_of(n) == date.trim()).then_some(n)
}

/// The `YYYY-MM-DD` date of a day number.
pub fn date_of(n: i64) -> String {
    let z = n + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inv::bom::{BomLine, MemCatalog, PartInfo, RevInfo};
    use crate::inv::stock::Tracking;
    use crate::inv::units::{Factors, Form};

    fn q(s: &str) -> Qty {
        Qty::parse(s).unwrap()
    }

    fn info(kind: Kind, mix: bool) -> PartInfo {
        PartInfo {
            kind,
            form: Form::Count,
            factors: Factors::default(),
            tracking: Tracking::None,
            is_mix: mix,
            design_mass: None,
            est_price: None,
            obsolete: false,
            void: false,
            shape: None,
        }
    }

    fn line(id: &str, child: &str, rev: Option<&str>, qty: &str) -> BomLine {
        BomLine {
            id: id.into(),
            child_part_id: child.into(),
            child_revision_id: rev.map(Into::into),
            qty: q(qty),
            ref_des: String::new(),
            notes: String::new(),
            substitutes: vec![],
            blank: None,
            used_up: false,
            split: None,
        }
    }

    /// Flight computer (FC, designed) = 1 board (BD, designed) + 1 enclosure (EN, designed,
    /// bought) + 4 screws (SC, catalog) + 2 g of potting (PT, a recipe of 1 g resin RS each).
    /// Board = 1 PCB (PCB, catalog) + 1 MCU (MCU, catalog).
    fn world() -> (MemCatalog, BTreeMap<String, PlanPart>, BTreeMap<Key, Maker>) {
        let mut cat = MemCatalog::default();
        for (id, kind, mix) in [
            ("FC", Kind::Designed, false),
            ("BD", Kind::Designed, false),
            ("EN", Kind::Designed, false),
            ("SC", Kind::Catalogue, false),
            ("PT", Kind::Designed, true),
            ("RS", Kind::Catalogue, false),
            ("PCB", Kind::Catalogue, false),
            ("MCU", Kind::Catalogue, false),
            ("IPA", Kind::Catalogue, false),
        ] {
            cat.parts.insert(id.into(), info(kind, mix));
        }
        let rev = |bom: Vec<BomLine>| RevInfo { letter: "A".into(), locked: true, inactive: false, superseded_by: None, bom };
        cat.revisions.insert(
            ("FC".into(), "fcA".into()),
            rev(vec![
                line("l1", "BD", Some("bdA"), "1"),
                line("l2", "EN", Some("enA"), "1"),
                line("l3", "SC", None, "4"),
                line("l4", "PT", Some("ptA"), "2"),
            ]),
        );
        cat.revisions.insert(("BD".into(), "bdA".into()), rev(vec![line("b1", "PCB", None, "1"), line("b2", "MCU", None, "1")]));
        cat.revisions.insert(("EN".into(), "enA".into()), rev(vec![]));
        cat.revisions.insert(("PT".into(), "ptA".into()), rev(vec![line("p1", "RS", None, "1")]));
        let mut parts = BTreeMap::new();
        let p = |name: &str, lead: Option<&str>, buy: Option<&str>| PlanPart {
            name: name.into(),
            ipn: format!("X{name}"),
            source: None,
            lead_days: lead.map(q),
            buy_lead_days: buy.map(q),
            build_hours: None,
        };
        parts.insert("FC".into(), p("FC", None, None));
        parts.insert("BD".into(), p("BD", Some("3"), None));
        parts.insert("EN".into(), PlanPart { source: Some(Source::Buy), ..p("EN", Some("10"), None) });
        parts.insert("SC".into(), p("SC", None, Some("5")));
        parts.insert("RS".into(), p("RS", Some("7"), None));
        parts.insert("PCB".into(), p("PCB", Some("30"), Some("14")));
        parts.insert("MCU".into(), p("MCU", None, None));
        parts.insert("IPA".into(), p("IPA", None, Some("2")));
        let mut makers = BTreeMap::new();
        makers.insert(
            ("FC".into(), Some("fcA".into())),
            Maker {
                procedure_id: "assemble".into(),
                revision_id: "asmA".into(),
                letter: "A".into(),
                title: "Assemble FC".into(),
                code: Some("P00007".into()),
                per_run: q("1"),
                build_hours: Some(q("6")),
                materials: vec![Material { part_id: "IPA".into(), revision_id: None, qty: q("0.5"), blank: None }],
            },
        );
        makers.insert(
            ("BD".into(), Some("bdA".into())),
            Maker {
                procedure_id: "populate".into(),
                revision_id: "popA".into(),
                letter: "A".into(),
                title: "Populate".into(),
                code: None,
                per_run: q("4"),
                build_hours: Some(q("10")),
                materials: vec![],
            },
        );
        (cat, parts, makers)
    }

    fn rows(stock: &[(&str, &str)], qty: &str) -> Vec<PlanRow> {
        let (cat, parts, makers) = world();
        let have: BTreeMap<String, Qty> = stock.iter().map(|(p, n)| (p.to_string(), q(n))).collect();
        let avail = |p: &str, _: Option<&str>, _: Option<&Blank>| (have.get(p).copied().unwrap_or(Qty::ZERO), None);
        let none = BTreeMap::new();
        let input = PlanInput { cat: &cat, parts: &parts, makers: &makers, available: &avail, use_stock: true, choices: &none };
        expand(&input, &("FC".into(), Some("fcA".into())), q(qty)).unwrap()
    }

    fn by<'a>(rows: &'a [PlanRow], key: &str) -> &'a PlanRow {
        rows.iter().find(|r| r.key == key).unwrap_or_else(|| panic!("no row {key}"))
    }

    #[test]
    fn sched_02_expands_into_make_buy_and_stock_rows() {
        let r = rows(&[("MCU", "1"), ("SC", "100")], "2");
        let fc = by(&r, "root");
        assert_eq!((fc.kind, fc.runs, fc.qty, fc.hours, fc.days), (RowKind::Make, 2, q("2"), Some(q("12")), 2), "12 h at 8 h a day");
        assert_eq!(fc.maker.as_ref().unwrap().code.as_deref(), Some("P00007"));
        // One run of the board procedure makes 4: one run, 2 spare; the lead time (3 d) beats 10 h.
        let bd = by(&r, "root/l1");
        assert_eq!((bd.kind, bd.runs, bd.qty, bd.days, bd.depth), (RowKind::Make, 1, q("4"), 3, 1));
        // The board's parts are for the 4 it makes. One MCU is in stock, the rest bought.
        let mcu = by(&r, "root/l1/b2");
        assert_eq!((mcu.kind, mcu.need, mcu.in_stock, mcu.qty), (RowKind::Buy, q("4"), q("1"), q("3")));
        assert_eq!((mcu.flags.as_slice(), mcu.days), ([Flag::NoLeadTime].as_slice(), DEFAULT_BUY_LEAD_DAYS), "no lead time: two weeks");
        assert_eq!(by(&r, "root/l1/b1").days, 14, "the preferred listing's lead time wins over the part's");
        // A designed part marked buy is bought.
        assert_eq!((by(&r, "root/l2").kind, by(&r, "root/l2").days), (RowKind::Buy, 10));
        // Screws: all in stock.
        let sc = by(&r, "root/l3");
        assert_eq!((sc.kind, sc.need, sc.in_stock, sc.qty), (RowKind::Stock, q("8"), q("8"), Qty::ZERO));
        // The recipe isn't a row: its resin is, under the flight computer.
        assert!(r.iter().all(|x| x.part_id != "PT"));
        let rs = by(&r, "root/l4/p1");
        assert_eq!((rs.kind, rs.need, rs.parent.as_deref(), rs.depth), (RowKind::Buy, q("4"), Some("root"), 1));
        // Process materials, per run.
        assert_eq!(by(&r, "root/m:IPA").need, q("1"));
    }

    #[test]
    fn sched_03_stock_is_counted_once_per_plan() {
        // 5 screws in stock, 8 needed: 5 used, 3 bought.
        let r = rows(&[("SC", "5")], "2");
        assert_eq!((by(&r, "root/l3").in_stock, by(&r, "root/l3").qty), (q("5"), q("3")));
        // Without stock, everything is made or bought.
        let (cat, parts, makers) = world();
        let avail = |_: &str, _: Option<&str>, _: Option<&Blank>| (q("1000"), None);
        let none = BTreeMap::new();
        let input = PlanInput { cat: &cat, parts: &parts, makers: &makers, available: &avail, use_stock: false, choices: &none };
        let all = expand(&input, &("FC".into(), Some("fcA".into())), q("1")).unwrap();
        assert!(all.iter().all(|x| x.kind != RowKind::Stock));
        // The goal's own part is never taken from stock: you asked to make it.
        let input = PlanInput { use_stock: true, ..input };
        assert_eq!(expand(&input, &("FC".into(), Some("fcA".into())), q("1")).unwrap()[0].kind, RowKind::Make);
        assert_eq!(expand(&input, &("FC".into(), Some("fcA".into())), Qty::ZERO), Err(PlanError::NotPositive));
        // SCHED-06: choices per row: buy the board instead, ignore the screws in stock.
        let choices: BTreeMap<String, Choice> = [("root/l1".to_string(), Choice::Buy), ("root/l3".to_string(), Choice::NoStock)].into();
        let input = PlanInput { choices: &choices, ..input };
        let r = expand(&input, &("FC".into(), Some("fcA".into())), q("1")).unwrap();
        assert_eq!(by(&r, "root/l1").kind, RowKind::Buy);
        assert!(r.iter().all(|x| !x.key.starts_with("root/l1/")), "a bought board brings no parts of its own");
        assert_eq!((by(&r, "root/l3").kind, by(&r, "root/l3").qty), (RowKind::Buy, q("4")));
    }

    #[test]
    fn sched_04_schedules_backwards_from_the_due_date() {
        let mut r = rows(&[], "2");
        let due = day_number("2027-03-01").unwrap();
        schedule(&mut r, due, &BTreeMap::new());
        fn d(r: &[PlanRow], k: &str) -> (String, String) {
            (date_of(by(r, k).start), date_of(by(r, k).end))
        }
        assert_eq!(d(&r, "root"), ("2027-02-27".into(), "2027-03-01".into()));
        assert_eq!(d(&r, "root/l1"), ("2027-02-24".into(), "2027-02-27".into()));
        assert_eq!(d(&r, "root/l1/b1"), ("2027-02-10".into(), "2027-02-24".into()), "order the PCB 14 days before the board starts");
        // Pinning the board earlier moves what's under it.
        let mut pins = BTreeMap::new();
        pins.insert("root/l1".to_string(), day_number("2027-02-20").unwrap());
        schedule(&mut r, due, &pins);
        assert_eq!(d(&r, "root/l1"), ("2027-02-17".into(), "2027-02-20".into()));
        assert_eq!(d(&r, "root/l1/b1").1, "2027-02-17");
        assert_eq!(d(&r, "root").1, "2027-03-01");
    }

    #[test]
    fn bom_09_schedules_forward_from_today() {
        let mut r = rows(&[("MCU", "1")], "2");
        let today = day_number("2027-01-04").unwrap();
        let done = schedule_forward(&mut r, today);
        fn d(r: &[PlanRow], k: &str) -> (String, String, bool) {
            (date_of(by(r, k).start), date_of(by(r, k).end), by(r, k).critical)
        }
        // The PCB (14 days) holds up the board (3 days), which holds up the assembly (2 days).
        assert_eq!(d(&r, "root/l1/b1"), ("2027-01-04".into(), "2027-01-18".into(), true));
        assert_eq!(d(&r, "root/l1"), ("2027-01-18".into(), "2027-01-21".into(), true));
        assert_eq!(d(&r, "root"), ("2027-01-21".into(), "2027-01-23".into(), true));
        assert_eq!(date_of(done), "2027-01-23");
        // Everything else is bought today and waits; it isn't on the longest chain.
        assert_eq!(d(&r, "root/l3"), ("2027-01-04".into(), "2027-01-09".into(), false), "screws: 5 days");
        assert_eq!(d(&r, "root/l4/p1"), ("2027-01-04".into(), "2027-01-11".into(), false), "resin: 7 days");
        // The MCU has no lead time: two weeks, the same as the PCB, so it's on the longest chain too.
        assert_eq!(d(&r, "root/l1/b2"), ("2027-01-04".into(), "2027-01-18".into(), true));
        // Nothing to wait for: it's done when it's made.
        let mut one = vec![by(&r, "root").clone()];
        one[0].parent = None;
        assert_eq!(schedule_forward(&mut one, today), today + 2);
    }

    #[test]
    fn day_numbers_round_trip() {
        assert_eq!(day_number("1970-01-01"), Some(0));
        assert_eq!(day_number("2000-03-01"), Some(11_017));
        for n in [0, 59, 60, 11_016, 20_000, 30_000] {
            assert_eq!(day_number(&date_of(n)), Some(n));
        }
        for bad in ["2027-02-30", "2027-13-01", "27-01-01", "x", "2027-1-1x"] {
            assert_eq!(day_number(bad), None, "{bad}");
        }
    }
}
