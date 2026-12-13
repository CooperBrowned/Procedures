//! Bills of materials (§25) and the BOM-derived rules for locking parts (PART-18) and making
//! them with procedures (MAKE-01/02).

use super::ipn::Kind;
use super::qty::{Qty, Ratio};
use super::stock::Tracking;
use super::units::{mass_of, Factors, Form};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const MAX_LINES: usize = 500;
pub const MAX_DEPTH: usize = 16;
pub const MAX_OUTPUTS: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BomLine {
    pub id: String,
    pub child_part_id: String,
    /// Pinned revision; required for designed children, absent for catalogue ones (BOM-01/02).
    pub child_revision_id: Option<String>,
    /// Per one canonical unit of the parent, in the child's canonical unit.
    pub qty: Qty,
    #[serde(default)]
    pub ref_des: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub substitutes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartInfo {
    pub kind: Kind,
    pub form: Form,
    pub factors: Factors,
    pub tracking: Tracking,
    pub is_mix: bool,
    /// Grams per canonical unit (designed parts).
    pub design_mass: Option<Qty>,
    /// USD per canonical unit: an override or a supplier price (PART-11). `None` means derive.
    pub est_price: Option<Qty>,
    pub obsolete: bool,
    pub void: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevInfo {
    pub letter: String,
    pub locked: bool,
    pub inactive: bool,
    /// Letter of the newer locked revision, when superseded (PART-17).
    pub superseded_by: Option<String>,
    pub bom: Vec<BomLine>,
}

/// What BOM logic needs to look up. The Worker loads the relevant subset into a [`MemCatalog`].
pub trait Catalog {
    fn part(&self, id: &str) -> Option<&PartInfo>;
    fn revision(&self, part_id: &str, revision_id: &str) -> Option<&RevInfo>;
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemCatalog {
    pub parts: BTreeMap<String, PartInfo>,
    /// Keyed by (part id, revision id).
    pub revisions: BTreeMap<(String, String), RevInfo>,
}

impl Catalog for MemCatalog {
    fn part(&self, id: &str) -> Option<&PartInfo> {
        self.parts.get(id)
    }
    fn revision(&self, part_id: &str, revision_id: &str) -> Option<&RevInfo> {
        self.revisions.get(&(part_id.to_string(), revision_id.to_string()))
    }
}

/// A part, or a specific revision of a designed part.
pub type Key = (String, Option<String>);

fn bom_of<'a>(cat: &'a dyn Catalog, key: &Key) -> &'a [BomLine] {
    match &key.1 {
        Some(r) => cat.revision(&key.0, r).map_or(&[], |r| r.bom.as_slice()),
        None => &[],
    }
}

/// The BOM lines of a key (a revision's; empty for catalogue parts).
pub fn bom_lines<'a>(cat: &'a dyn Catalog, key: &Key) -> &'a [BomLine] {
    bom_of(cat, key)
}

fn child_key(l: &BomLine) -> Key {
    (l.child_part_id.clone(), l.child_revision_id.clone())
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum BomError {
    #[error("the BOM contains its own part ({0})")]
    Cycle(String),
    #[error("BOMs can nest at most {MAX_DEPTH} levels")]
    TooDeep,
    #[error("a BOM can have at most {MAX_LINES} lines")]
    TooManyLines,
    #[error("BOM quantities must be more than zero")]
    NotPositive,
    #[error("unknown part {0}")]
    UnknownPart(String),
    #[error("{0} is a designed part, so its line must name a revision")]
    NeedsRevision(String),
    #[error("{0} is a catalogue part, so its line can't name a revision")]
    NoRevisionAllowed(String),
    #[error("a recipe can't be made as an output: it never holds stock")]
    MixOutput,
    #[error("a procedure can make at most {MAX_OUTPUTS} different parts")]
    TooManyOutputs,
}

fn check_line(cat: &dyn Catalog, l: &BomLine) -> Result<(), BomError> {
    if !l.qty.is_positive() {
        return Err(BomError::NotPositive);
    }
    let p = cat.part(&l.child_part_id).ok_or_else(|| BomError::UnknownPart(l.child_part_id.clone()))?;
    match (p.kind, &l.child_revision_id) {
        (Kind::Designed, None) => Err(BomError::NeedsRevision(l.child_part_id.clone())),
        (Kind::Catalogue | Kind::Raw, Some(_)) => Err(BomError::NoRevisionAllowed(l.child_part_id.clone())),
        _ => Ok(()),
    }
}

/// BOM-01/BOM-03: line rules, no cycle through the part itself, depth ≤ 16. `bom` is the
/// (possibly draft) BOM of `part_id` being checked; deeper levels come from the catalogue.
pub fn check_structure(cat: &dyn Catalog, part_id: &str, bom: &[BomLine]) -> Result<(), BomError> {
    if bom.len() > MAX_LINES {
        return Err(BomError::TooManyLines);
    }
    for l in bom {
        check_line(cat, l)?;
    }
    fn walk(cat: &dyn Catalog, lines: &[BomLine], path: &mut Vec<String>, depth: usize) -> Result<(), BomError> {
        if depth > MAX_DEPTH {
            return Err(BomError::TooDeep);
        }
        for l in lines {
            if path.contains(&l.child_part_id) {
                return Err(BomError::Cycle(l.child_part_id.clone()));
            }
            let sub = bom_of(cat, &child_key(l));
            if !sub.is_empty() {
                path.push(l.child_part_id.clone());
                walk(cat, sub, path, depth + 1)?;
                path.pop();
            }
        }
        Ok(())
    }
    walk(cat, bom, &mut vec![part_id.to_string()], 1)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "flag", content = "detail", rename_all = "snake_case")]
pub enum LineFlag {
    /// Pinned revision has a newer locked revision (BOM-02).
    Superseded(String),
    Obsolete,
    Void,
    /// Pinned revision isn't locked yet (blocks locking, PART-18).
    Unlocked,
}

pub fn line_flags(cat: &dyn Catalog, l: &BomLine) -> Vec<LineFlag> {
    let mut out = Vec::new();
    if let Some(p) = cat.part(&l.child_part_id) {
        if p.void {
            out.push(LineFlag::Void);
        } else if p.obsolete {
            out.push(LineFlag::Obsolete);
        }
    }
    if let Some(r) = l.child_revision_id.as_deref().and_then(|r| cat.revision(&l.child_part_id, r)) {
        if !r.locked {
            out.push(LineFlag::Unlocked);
        }
        if let Some(s) = &r.superseded_by {
            out.push(LineFlag::Superseded(s.clone()));
        }
    }
    out
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "blocker", content = "detail", rename_all = "snake_case")]
pub enum LockBlocker {
    NoName,
    NoCategory,
    /// A BOM line pins an unlocked revision.
    ChildNotLocked(String),
    Structure(String),
}

/// PART-18: everything that stops a designed revision from being locked.
pub fn lock_blockers(cat: &dyn Catalog, part_id: &str, name: &str, has_leaf_category: bool, bom: &[BomLine]) -> Vec<LockBlocker> {
    let mut out = Vec::new();
    if name.trim().is_empty() {
        out.push(LockBlocker::NoName);
    }
    if !has_leaf_category {
        out.push(LockBlocker::NoCategory);
    }
    if let Err(e) = check_structure(cat, part_id, bom) {
        out.push(LockBlocker::Structure(e.to_string()));
    }
    for l in bom {
        if line_flags(cat, l).contains(&LineFlag::Unlocked) {
            out.push(LockBlocker::ChildNotLocked(l.child_part_id.clone()));
        }
    }
    out
}

/// BOM-05: cost and mass per one canonical unit of a part, with the keys that lacked data.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rollup {
    pub cost: Qty,
    pub mass: Qty,
    pub missing_cost: BTreeSet<String>,
    pub missing_mass: BTreeSet<String>,
}

pub fn rollup(cat: &dyn Catalog, key: &Key) -> Rollup {
    fn unit(cat: &dyn Catalog, key: &Key, depth: usize) -> Rollup {
        let mut r = Rollup::default();
        let Some(p) = cat.part(&key.0) else {
            r.missing_cost.insert(key.0.clone());
            r.missing_mass.insert(key.0.clone());
            return r;
        };
        let bom = if depth < MAX_DEPTH { bom_of(cat, key) } else { &[] };
        let mut from_children = Rollup::default();
        for l in bom {
            let c = unit(cat, &child_key(l), depth + 1);
            from_children.cost = from_children.cost.checked_add(c.cost.checked_mul(l.qty).unwrap_or_default()).unwrap_or_default();
            from_children.mass = from_children.mass.checked_add(c.mass.checked_mul(l.qty).unwrap_or_default()).unwrap_or_default();
            from_children.missing_cost.extend(c.missing_cost);
            from_children.missing_mass.extend(c.missing_mass);
        }
        match p.est_price {
            Some(price) => r.cost = price,
            None if !bom.is_empty() => {
                r.cost = from_children.cost;
                r.missing_cost = from_children.missing_cost;
            }
            None => {
                r.missing_cost.insert(key.0.clone());
            }
        }
        let own_mass = match p.kind {
            Kind::Designed => p.design_mass,
            Kind::Catalogue => mass_of(p.form, &p.factors, Qty::whole(1)),
            Kind::Raw => None,
        };
        match own_mass {
            Some(m) => r.mass = m,
            None if !bom.is_empty() => {
                r.mass = from_children.mass;
                r.missing_mass = from_children.missing_mass;
            }
            None => {
                r.missing_mass.insert(key.0.clone());
            }
        }
        r
    }
    let p = cat.part(&key.0);
    // The part's own totals come from its children (that's the roll-up), even if it has its own figures.
    let bom = bom_of(cat, key);
    if bom.is_empty() || p.is_none() {
        return unit(cat, key, 0);
    }
    let mut r = Rollup::default();
    for l in bom {
        let c = unit(cat, &child_key(l), 1);
        r.cost = r.cost.checked_add(c.cost.checked_mul(l.qty).unwrap_or_default()).unwrap_or_default();
        r.mass = r.mass.checked_add(c.mass.checked_mul(l.qty).unwrap_or_default()).unwrap_or_default();
        r.missing_cost.extend(c.missing_cost);
        r.missing_mass.extend(c.missing_mass);
    }
    r
}

/// How an input is used when a part is made (MAKE-02, STK-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputMode {
    /// Used up (lot or untracked children, process materials).
    Consume,
    /// Serial children: installed in the output, removable later.
    Install,
    /// Teardown: taken out of an item.
    Uninstall,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Input {
    pub part_id: String,
    pub revision_id: Option<String>,
    pub qty: Qty,
    pub mode: InputMode,
    /// Set when the input comes from expanding a mix (MAKE-09).
    pub via_mix: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedLine {
    pub part_id: String,
    pub revision_id: Option<String>,
    pub qty: Qty,
}

/// Expand a line, replacing mixes with their (scaled) recipes, recursively.
fn expand(cat: &dyn Catalog, part_id: &str, rev: Option<&str>, qty: Qty, via: Option<&str>, depth: usize, out: &mut Vec<Input>) {
    let Some(p) = cat.part(part_id) else { return };
    if p.is_mix && depth < MAX_DEPTH {
        if let Some(r) = rev.and_then(|r| cat.revision(part_id, r)) {
            for l in &r.bom {
                let q = l.qty.checked_mul(qty).unwrap_or_default();
                expand(cat, &l.child_part_id, l.child_revision_id.as_deref(), q, Some(via.unwrap_or(part_id)), depth + 1, out);
            }
            return;
        }
    }
    let mode = if p.tracking == Tracking::Serial { InputMode::Install } else { InputMode::Consume };
    out.push(Input { part_id: part_id.into(), revision_id: rev.map(Into::into), qty, mode, via_mix: via.map(Into::into) });
}

/// MAKE-02: a procedure's inputs = Σ outputs' BOMs × quantity (mixes expanded) + process
/// materials + explicit install/uninstall lines, merged by part, revision, mode and mix.
pub fn derive_inputs(
    cat: &dyn Catalog,
    outputs: &[PlannedLine],
    process: &[PlannedLine],
    installs: &[PlannedLine],
    uninstalls: &[PlannedLine],
) -> Result<Vec<Input>, BomError> {
    if outputs.len() > MAX_OUTPUTS {
        return Err(BomError::TooManyOutputs);
    }
    let mut raw = Vec::new();
    for o in outputs {
        let p = cat.part(&o.part_id).ok_or_else(|| BomError::UnknownPart(o.part_id.clone()))?;
        if p.is_mix {
            return Err(BomError::MixOutput);
        }
        if !o.qty.is_positive() {
            return Err(BomError::NotPositive);
        }
        for l in bom_of(cat, &(o.part_id.clone(), o.revision_id.clone())) {
            expand(cat, &l.child_part_id, l.child_revision_id.as_deref(), l.qty.checked_mul(o.qty).unwrap_or_default(), None, 1, &mut raw);
        }
    }
    for l in process {
        if !l.qty.is_positive() {
            return Err(BomError::NotPositive);
        }
        let before = raw.len();
        expand(cat, &l.part_id, l.revision_id.as_deref(), l.qty, None, 1, &mut raw);
        for i in &mut raw[before..] {
            if i.via_mix.is_none() {
                i.mode = InputMode::Consume;
            }
        }
    }
    for (lines, mode) in [(installs, InputMode::Install), (uninstalls, InputMode::Uninstall)] {
        for l in lines {
            raw.push(Input { part_id: l.part_id.clone(), revision_id: l.revision_id.clone(), qty: l.qty, mode, via_mix: None });
        }
    }
    let mut merged: BTreeMap<(String, Option<String>, InputMode, Option<String>), Qty> = BTreeMap::new();
    let mut order = Vec::new();
    for i in raw {
        let k = (i.part_id, i.revision_id, i.mode, i.via_mix);
        match merged.get_mut(&k) {
            Some(q) => *q = q.checked_add(i.qty).unwrap_or(*q),
            None => {
                order.push(k.clone());
                merged.insert(k, i.qty);
            }
        }
    }
    Ok(order.into_iter().map(|k| Input { qty: merged[&k], part_id: k.0, revision_id: k.1, mode: k.2, via_mix: k.3 }).collect())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineNeed {
    pub part_id: String,
    pub revision_id: Option<String>,
    pub per_unit: Qty,
    pub need: Qty,
    pub have: Qty,
    pub short: Qty,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildCheck {
    /// Whole units buildable from available stock (one level, mixes expanded).
    pub max_buildable: i128,
    pub lines: Vec<LineNeed>,
}

/// BOM-06 / MAKE-06: how many of `key` can be made now, and the shortfall for `n`.
pub fn build_check(cat: &dyn Catalog, key: &Key, n: Qty, available: &dyn Fn(&str, Option<&str>) -> Qty) -> BuildCheck {
    let mut raw = Vec::new();
    for l in bom_of(cat, key) {
        expand(cat, &l.child_part_id, l.child_revision_id.as_deref(), l.qty, None, 1, &mut raw);
    }
    let mut per: BTreeMap<Key, Qty> = BTreeMap::new();
    let mut order = Vec::new();
    for i in raw {
        let k = (i.part_id, i.revision_id);
        match per.get_mut(&k) {
            Some(q) => *q = q.checked_add(i.qty).unwrap_or(*q),
            None => {
                order.push(k.clone());
                per.insert(k, i.qty);
            }
        }
    }
    let mut max: Option<i128> = None;
    let lines = order
        .into_iter()
        .map(|k| {
            let per_unit = per[&k];
            let have = available(&k.0, k.1.as_deref());
            let need = per_unit.checked_mul(n).unwrap_or_default();
            let short = need.checked_sub(have).filter(|s| s.is_positive()).unwrap_or_default();
            if per_unit.is_positive() {
                let can = Ratio::new(have.micro(), per_unit.micro()).map_or(0, |r| r.num().div_euclid(r.den()));
                max = Some(max.map_or(can, |m: i128| m.min(can)));
            }
            LineNeed { part_id: k.0, revision_id: k.1, per_unit, need, have, short }
        })
        .collect();
    BuildCheck { max_buildable: max.unwrap_or(0), lines }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(s: &str) -> Qty {
        Qty::parse(s).unwrap()
    }

    fn part(kind: Kind, form: Form, tracking: Tracking) -> PartInfo {
        PartInfo {
            kind,
            form,
            factors: Factors::default(),
            tracking,
            is_mix: false,
            design_mass: None,
            est_price: None,
            obsolete: false,
            void: false,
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
        }
    }

    fn rev(letter: &str, locked: bool, bom: Vec<BomLine>) -> RevInfo {
        RevInfo { letter: letter.into(), locked, inactive: false, superseded_by: None, bom }
    }

    /// Grain (designed, serial) = 1.2 kg propellant mix + 1 liner (catalogue, lot).
    /// Mix (per g) = 0.68 g AP + 0.32 g HTPB. Rocket = 1 avionics bay (serial) + 4 grains.
    fn catalog() -> MemCatalog {
        let mut c = MemCatalog::default();
        let mut ap = part(Kind::Catalogue, Form::Liquid, Tracking::Lot);
        ap.est_price = Some(q("0.05"));
        let mut htpb = part(Kind::Catalogue, Form::Liquid, Tracking::Lot);
        htpb.est_price = Some(q("0.02"));
        let mut liner = part(Kind::Catalogue, Form::Count, Tracking::Lot);
        liner.est_price = Some(q("3"));
        liner.factors.unit_mass = Some(q("40"));
        let mut mix = part(Kind::Designed, Form::Liquid, Tracking::Lot);
        mix.is_mix = true;
        let mut grain = part(Kind::Designed, Form::Count, Tracking::Serial);
        grain.design_mass = None;
        let mut bay = part(Kind::Designed, Form::Count, Tracking::Serial);
        bay.est_price = Some(q("250"));
        bay.design_mass = Some(q("400"));
        c.parts.insert("ap".into(), ap);
        c.parts.insert("htpb".into(), htpb);
        c.parts.insert("liner".into(), liner);
        c.parts.insert("mix".into(), mix);
        c.parts.insert("grain".into(), grain);
        c.parts.insert("bay".into(), bay);
        c.parts.insert("rocket".into(), part(Kind::Designed, Form::Count, Tracking::Serial));
        c.revisions
            .insert(("mix".into(), "mA".into()), rev("A", true, vec![line("1", "ap", None, "0.68"), line("2", "htpb", None, "0.32")]));
        c.revisions.insert(
            ("grain".into(), "gA".into()),
            rev("A", true, vec![line("1", "mix", Some("mA"), "1200"), line("2", "liner", None, "1")]),
        );
        c.revisions.insert(("bay".into(), "bA".into()), rev("A", true, vec![]));
        c.revisions.insert(
            ("rocket".into(), "rA".into()),
            rev("A", false, vec![line("1", "bay", Some("bA"), "1"), line("2", "grain", Some("gA"), "4")]),
        );
        c
    }

    #[test]
    fn bom_03_cycles_and_depth() {
        let mut c = catalog();
        let rocket_bom = c.revisions[&("rocket".to_string(), "rA".to_string())].bom.clone();
        assert_eq!(check_structure(&c, "rocket", &rocket_bom), Ok(()));
        // The bay's draft BOM tries to include the rocket.
        let bad = vec![line("x", "rocket", Some("rA"), "1")];
        assert_eq!(check_structure(&c, "bay", &bad), Err(BomError::Cycle("bay".into())));
        assert_eq!(check_structure(&c, "rocket", &[line("x", "rocket", Some("rA"), "1")]), Err(BomError::Cycle("rocket".into())));
        // A chain 17 deep.
        for i in 0..17 {
            c.parts.insert(format!("d{i}"), part(Kind::Designed, Form::Count, Tracking::None));
            let bom = if i == 0 { vec![] } else { vec![line("l", &format!("d{}", i - 1), Some("A"), "1")] };
            c.revisions.insert((format!("d{i}"), "A".into()), rev("A", true, bom));
        }
        assert_eq!(check_structure(&c, "top", &[line("l", "d16", Some("A"), "1")]), Err(BomError::TooDeep));
        assert_eq!(check_structure(&c, "top", &[line("l", "d14", Some("A"), "1")]), Ok(()));
    }

    #[test]
    fn bom_01_line_rules() {
        let c = catalog();
        assert_eq!(check_structure(&c, "rocket", &[line("x", "bay", None, "1")]), Err(BomError::NeedsRevision("bay".into())));
        assert_eq!(check_structure(&c, "rocket", &[line("x", "liner", Some("A"), "1")]), Err(BomError::NoRevisionAllowed("liner".into())));
        assert_eq!(check_structure(&c, "rocket", &[line("x", "liner", None, "0")]), Err(BomError::NotPositive));
        let many: Vec<_> = (0..501).map(|i| line(&i.to_string(), "liner", None, "1")).collect();
        assert_eq!(check_structure(&c, "rocket", &many), Err(BomError::TooManyLines));
    }

    #[test]
    fn bom_02_flags_and_part_18_lock_blockers() {
        let mut c = catalog();
        c.revisions.get_mut(&("bay".to_string(), "bA".to_string())).unwrap().superseded_by = Some("B".into());
        c.parts.get_mut("liner").unwrap().obsolete = true;
        let l = line("1", "bay", Some("bA"), "1");
        assert_eq!(line_flags(&c, &l), vec![LineFlag::Superseded("B".into())]);
        assert_eq!(line_flags(&c, &line("2", "liner", None, "1")), vec![LineFlag::Obsolete]);
        c.revisions.get_mut(&("bay".to_string(), "bA".to_string())).unwrap().locked = false;
        let blockers = lock_blockers(&c, "rocket", "  ", false, &[l]);
        assert!(blockers.contains(&LockBlocker::NoName));
        assert!(blockers.contains(&LockBlocker::NoCategory));
        assert!(blockers.contains(&LockBlocker::ChildNotLocked("bay".into())));
    }

    #[test]
    fn bom_05_rollup_flags_missing_data() {
        let c = catalog();
        let r = rollup(&c, &("grain".into(), Some("gA".into())));
        // 1200 g mix × (0.68×0.05 + 0.32×0.02) $/g + 1 liner × $3 = 1200 × 0.0404 + 3 = 51.48
        assert_eq!(r.cost, q("51.48"));
        assert!(r.missing_cost.is_empty());
        // Mix ingredients are liquids (mass = qty) → 1200 g + liner 40 g.
        assert_eq!(r.mass, q("1240"));
        let rocket = rollup(&c, &("rocket".into(), Some("rA".into())));
        assert_eq!(rocket.cost, q("455.92"), "250 + 4 × 51.48");
        assert_eq!(rocket.mass, q("5360"), "400 + 4 × 1240");
        let mut c2 = c.clone();
        c2.parts.get_mut("liner").unwrap().est_price = None;
        c2.parts.get_mut("liner").unwrap().factors.unit_mass = None;
        let r2 = rollup(&c2, &("rocket".into(), Some("rA".into())));
        assert!(r2.missing_cost.contains("liner") && r2.missing_mass.contains("liner"));
    }

    #[test]
    fn make_02_inputs_expand_mixes_and_split_install() {
        let c = catalog();
        let outputs = [PlannedLine { part_id: "grain".into(), revision_id: Some("gA".into()), qty: q("4") }];
        let process = [PlannedLine { part_id: "liner".into(), revision_id: None, qty: q("1") }];
        let inputs = derive_inputs(&c, &outputs, &process, &[], &[]).unwrap();
        let find =
            |p: &str, via: Option<&str>| inputs.iter().find(|i| i.part_id == p && i.via_mix.as_deref() == via).map(|i| (i.qty, i.mode));
        assert_eq!(find("ap", Some("mix")), Some((q("3264"), InputMode::Consume)), "4 × 1200 × 0.68");
        assert_eq!(find("htpb", Some("mix")), Some((q("1536"), InputMode::Consume)));
        assert_eq!(find("liner", None), Some((q("5"), InputMode::Consume)), "4 from BOM + 1 process material");
        assert!(inputs.iter().all(|i| i.part_id != "mix"), "the mix itself is never an input");
        let rocket = [PlannedLine { part_id: "rocket".into(), revision_id: Some("rA".into()), qty: q("1") }];
        let inputs = derive_inputs(&c, &rocket, &[], &[], &[]).unwrap();
        assert!(inputs.iter().any(|i| i.part_id == "bay" && i.mode == InputMode::Install));
        assert!(inputs.iter().any(|i| i.part_id == "grain" && i.mode == InputMode::Install && i.qty == q("4")));
        let mix_out = [PlannedLine { part_id: "mix".into(), revision_id: Some("mA".into()), qty: q("1") }];
        assert_eq!(derive_inputs(&c, &mix_out, &[], &[], &[]), Err(BomError::MixOutput));
    }

    #[test]
    fn bom_06_build_check() {
        let c = catalog();
        let stock: BTreeMap<&str, Qty> = [("ap", q("5000")), ("htpb", q("1000")), ("liner", q("10"))].into();
        let avail = |p: &str, _r: Option<&str>| stock.get(p).copied().unwrap_or_default();
        let bc = build_check(&c, &("grain".into(), Some("gA".into())), q("4"), &avail);
        // HTPB limits: 1000 / (1200 × 0.32 = 384) = 2 grains.
        assert_eq!(bc.max_buildable, 2);
        let htpb = bc.lines.iter().find(|l| l.part_id == "htpb").unwrap();
        assert_eq!((htpb.need, htpb.have, htpb.short), (q("1536"), q("1000"), q("536")));
        assert_eq!(bc.lines.iter().find(|l| l.part_id == "liner").unwrap().short, Qty::ZERO);
    }
}
