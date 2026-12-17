//! Bills of materials (§25) and the BOM-derived rules for locking parts (PART-18) and making
//! them with procedures (MAKE-01/02).

use super::ipn::Kind;
use super::qty::{Qty, Ratio};
use super::raw::{Blank, Shape};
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
    /// Pinned revision; required for designed children, absent for catalog ones (BOM-01/02).
    pub child_revision_id: Option<String>,
    /// Per one canonical unit of the parent, in the child's canonical unit.
    pub qty: Qty,
    #[serde(default)]
    pub ref_des: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub substitutes: Vec<String>,
    /// RAW-09: a raw-material line's blank; `qty` is then a whole number of blanks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blank: Option<Blank>,
    /// BOM-10: a serial child is **used up** making this part (it becomes this part) instead of
    /// fitted into it. Any other child is always used up.
    #[serde(default, skip_serializing_if = "is_false")]
    pub used_up: bool,
    /// BOM-11: this part is split out of the child, with others; `qty` is then 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<Split>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// BOM-11: one of the child gives `per` of this part (with other parts cut from it too), and
/// those `per` carry `share` percent of its cost and mass between them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Split {
    pub per: Qty,
    pub share: Qty,
}

pub const MAX_SPLIT_PER: i64 = 1000;

/// `n / d` rounded up, for whole counts.
fn ceil_ratio(n: Qty, d: Qty) -> Qty {
    if !d.is_positive() {
        return Qty::ZERO;
    }
    let one = Qty::whole(1).micro();
    let whole = n.micro().div_euclid(d.micro()) + i128::from(n.micro().rem_euclid(d.micro()) != 0);
    Qty::from_micro(whole.saturating_mul(one))
}

impl BomLine {
    /// BOM-05/11: how much of the child's cost and mass one of this part carries: the quantity,
    /// or for a split line its share of the child for one piece.
    pub fn rollup_factor(&self) -> Qty {
        match &self.split {
            Some(s) => {
                s.per.micro().checked_mul(100).and_then(|den| Ratio::new(s.share.micro(), den)).and_then(Ratio::to_qty).unwrap_or_default()
            }
            None => self.qty,
        }
    }

    /// How many of the child making `n` of this part takes: `qty × n`, or for a split line the
    /// whole number of children that give `n` (BOM-11).
    pub fn children_for(&self, n: Qty) -> Qty {
        match &self.split {
            Some(s) => ceil_ratio(n, s.per),
            None => self.qty.checked_mul(n).unwrap_or_default(),
        }
    }

    /// TRC-01/BOM-06: how many of this part `have` of the child is enough for.
    pub fn enough_for(&self, have: Qty) -> i128 {
        match &self.split {
            Some(s) => (have.micro() / Qty::whole(1).micro()).saturating_mul(s.per.micro() / Qty::whole(1).micro()),
            None if self.qty.is_positive() => have.micro() / self.qty.micro(),
            None => 0,
        }
    }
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
    /// Raw material: its shape (RAW-01). For raw material `est_price` is per kilogram.
    #[serde(default)]
    pub shape: Option<Shape>,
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

/// The BOM lines of a key (a revision's; empty for catalog parts).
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
    #[error("{0} is a catalog part, so its line can't name a revision")]
    NoRevisionAllowed(String),
    #[error("a recipe can't be made as an output: it never holds stock")]
    MixOutput,
    #[error("a procedure can make at most {MAX_OUTPUTS} different parts")]
    TooManyOutputs,
    #[error("{0} is raw material, so its line gives the size of the blank cut from it")]
    NeedsBlank(String),
    #[error("only raw-material lines give a blank size ({0} isn't raw material)")]
    BlankNotRaw(String),
    #[error("{0}: {1}")]
    BadBlank(String, String),
    #[error("{0} is cut into whole blanks: give a whole number")]
    WholeBlanks(String),
    #[error("{0}: one gives a whole number of this part, 1 to {MAX_SPLIT_PER}")]
    SplitPer(String),
    #[error("{0}: the share of its cost is more than 0 and at most 100%")]
    SplitShare(String),
    #[error("{0} is split once per BOM: give the line the number of this part it gives")]
    SplitTwice(String),
    #[error("a recipe's ingredients are mixed, not split")]
    SplitInMix,
    #[error("{0} is a recipe: it's mixed, not split")]
    SplitMix(String),
}

/// RAW-09: a raw-material line names a blank of the part's shape and a whole number of them;
/// any other line has no blank. Shared by BOM lines and a procedure's materials.
pub fn check_blank(p: &PartInfo, part_id: &str, blank: Option<&Blank>, qty: Qty) -> Result<(), BomError> {
    match (p.kind, blank) {
        // RAW-15: a liquid is measured out (grams), not cut.
        (Kind::Raw, None) if p.shape.is_none() => Ok(()),
        (Kind::Raw, None) => Err(BomError::NeedsBlank(part_id.into())),
        (Kind::Raw, Some(_)) if p.shape.is_none() => Err(BomError::BlankNotRaw(part_id.into())),
        (Kind::Raw, Some(b)) => {
            if let Some(shape) = p.shape {
                b.validate(shape).map_err(|e| BomError::BadBlank(part_id.into(), e.to_string()))?;
            }
            if qty.is_whole() {
                Ok(())
            } else {
                Err(BomError::WholeBlanks(part_id.into()))
            }
        }
        (_, Some(_)) => Err(BomError::BlankNotRaw(part_id.into())),
        (_, None) => Ok(()),
    }
}

/// RAW-04/09: one blank's mass (g) and cost (its mass × the price per kilogram).
pub fn blank_rollup(p: &PartInfo, b: &Blank) -> (Option<Qty>, Option<Qty>) {
    let mass = b.mass(p.factors.density, p.factors.areal_density);
    let cost = match (mass, p.est_price) {
        (Some(m), Some(per_kg)) => {
            m.as_ratio().checked_mul(per_kg.as_ratio()).and_then(|r| r.checked_mul(Ratio::new(1, 1000)?)).and_then(Ratio::to_qty)
        }
        _ => None,
    };
    (mass, cost)
}

fn check_line(cat: &dyn Catalog, l: &BomLine) -> Result<(), BomError> {
    if !l.qty.is_positive() {
        return Err(BomError::NotPositive);
    }
    let p = cat.part(&l.child_part_id).ok_or_else(|| BomError::UnknownPart(l.child_part_id.clone()))?;
    if let Some(s) = &l.split {
        if p.is_mix {
            return Err(BomError::SplitMix(l.child_part_id.clone()));
        }
        if !s.per.is_whole() || !s.per.is_positive() || s.per.micro() > Qty::whole(MAX_SPLIT_PER).micro() || l.qty != Qty::whole(1) {
            return Err(BomError::SplitPer(l.child_part_id.clone()));
        }
        if !s.share.is_positive() || s.share.micro() > Qty::whole(100).micro() {
            return Err(BomError::SplitShare(l.child_part_id.clone()));
        }
    }
    match (p.kind, &l.child_revision_id) {
        (Kind::Designed, None) => Err(BomError::NeedsRevision(l.child_part_id.clone())),
        (Kind::Catalogue | Kind::Raw, Some(_)) => Err(BomError::NoRevisionAllowed(l.child_part_id.clone())),
        _ => check_blank(p, &l.child_part_id, l.blank.as_ref(), l.qty),
    }
}

/// BOM-01/BOM-03: line rules, no cycle through the part itself, depth ≤ 16. `bom` is the
/// (possibly draft) BOM of `part_id` being checked; deeper levels come from the catalog.
pub fn check_structure(cat: &dyn Catalog, part_id: &str, bom: &[BomLine]) -> Result<(), BomError> {
    if bom.len() > MAX_LINES {
        return Err(BomError::TooManyLines);
    }
    for l in bom {
        check_line(cat, l)?;
    }
    if bom.iter().any(|l| l.split.is_some()) && cat.part(part_id).is_some_and(|p| p.is_mix) {
        return Err(BomError::SplitInMix);
    }
    let mut split_from = BTreeSet::new();
    for l in bom.iter().filter(|l| l.split.is_some()) {
        if !split_from.insert(&l.child_part_id) {
            return Err(BomError::SplitTwice(l.child_part_id.clone()));
        }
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
    /// A line's child, per one of the line's units: a blank for a raw line (RAW-09).
    fn line_unit(cat: &dyn Catalog, l: &BomLine, depth: usize) -> Rollup {
        match (cat.part(&l.child_part_id), &l.blank) {
            (Some(p), Some(b)) if p.kind == Kind::Raw => {
                let mut r = Rollup::default();
                let (mass, cost) = blank_rollup(p, b);
                match mass {
                    Some(m) => r.mass = m,
                    None => {
                        r.missing_mass.insert(l.child_part_id.clone());
                    }
                }
                match cost {
                    Some(c) => r.cost = c,
                    None => {
                        r.missing_cost.insert(l.child_part_id.clone());
                    }
                }
                r
            }
            _ => unit(cat, &child_key(l), depth),
        }
    }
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
            let c = line_unit(cat, l, depth + 1);
            let f = l.rollup_factor();
            from_children.cost = from_children.cost.checked_add(c.cost.checked_mul(f).unwrap_or_default()).unwrap_or_default();
            from_children.mass = from_children.mass.checked_add(c.mass.checked_mul(f).unwrap_or_default()).unwrap_or_default();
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
            // RAW-15: a liquid is priced and weighed per gram, like any measured part.
            Kind::Raw if p.shape.is_none() => mass_of(p.form, &p.factors, Qty::whole(1)),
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
        let c = line_unit(cat, l, 1);
        let f = l.rollup_factor();
        r.cost = r.cost.checked_add(c.cost.checked_mul(f).unwrap_or_default()).unwrap_or_default();
        r.mass = r.mass.checked_add(c.mass.checked_mul(f).unwrap_or_default()).unwrap_or_default();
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
    /// RAW-09: the blank cut from a raw material; `qty` is then a number of blanks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blank: Option<Blank>,
    /// BOM-10: for a serial part from an output's BOM, how its BOM says it goes in (fitted or
    /// used up); the procedure may choose the other way, and `mode` is then that choice.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bom_mode: Option<InputMode>,
    /// BOM-11: what the outputs are split out of: as many as the output needing most asks for.
    #[serde(default, skip_serializing_if = "is_false")]
    pub split: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlannedLine {
    pub part_id: String,
    pub revision_id: Option<String>,
    pub qty: Qty,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blank: Option<Blank>,
}

/// Expand a line, replacing mixes with their (scaled) recipes, recursively.
#[allow(clippy::too_many_arguments)]
fn expand(
    cat: &dyn Catalog,
    part_id: &str,
    rev: Option<&str>,
    blank: Option<&Blank>,
    qty: Qty,
    via: Option<&str>,
    depth: usize,
    fitted: bool,
    out: &mut Vec<Input>,
) {
    let Some(p) = cat.part(part_id) else { return };
    if p.is_mix && depth < MAX_DEPTH {
        if let Some(r) = rev.and_then(|r| cat.revision(part_id, r)) {
            for l in &r.bom {
                let q = l.qty.checked_mul(qty).unwrap_or_default();
                let via = Some(via.unwrap_or(part_id));
                expand(cat, &l.child_part_id, l.child_revision_id.as_deref(), l.blank.as_ref(), q, via, depth + 1, !l.used_up, out);
            }
            return;
        }
    }
    let mode = if p.tracking == Tracking::Serial && fitted { InputMode::Install } else { InputMode::Consume };
    out.push(Input {
        part_id: part_id.into(),
        revision_id: rev.map(Into::into),
        qty,
        mode,
        via_mix: via.map(Into::into),
        blank: blank.cloned(),
        bom_mode: None,
        split: false,
    });
}

/// MAKE-02: a procedure's inputs = Σ outputs' BOMs × quantity (mixes expanded) + process
/// materials + explicit install/uninstall lines, merged by part, revision, mode and mix.
/// `used_up`: the procedure's own choice for serial parts from the BOMs (BOM-10), by part.
/// BOM-11: parts split out of one child share it, so a run needs as many as the output that
/// asks for most, not the sum (1 tube and 4 flaps, each 1 per section, take 1 section).
pub fn derive_inputs(
    cat: &dyn Catalog,
    outputs: &[PlannedLine],
    process: &[PlannedLine],
    installs: &[PlannedLine],
    uninstalls: &[PlannedLine],
    used_up: &BTreeMap<String, bool>,
) -> Result<Vec<Input>, BomError> {
    if outputs.len() > MAX_OUTPUTS {
        return Err(BomError::TooManyOutputs);
    }
    let mut raw = Vec::new();
    type SplitKey = (String, Option<String>, Option<Blank>);
    let mut splits: Vec<(SplitKey, Qty)> = Vec::new();
    for o in outputs {
        let p = cat.part(&o.part_id).ok_or_else(|| BomError::UnknownPart(o.part_id.clone()))?;
        if p.is_mix {
            return Err(BomError::MixOutput);
        }
        if !o.qty.is_positive() {
            return Err(BomError::NotPositive);
        }
        for l in bom_of(cat, &(o.part_id.clone(), o.revision_id.clone())) {
            if l.split.is_some() {
                let k = (l.child_part_id.clone(), l.child_revision_id.clone(), l.blank.clone());
                let n = l.children_for(o.qty);
                match splits.iter_mut().find(|(x, _)| *x == k) {
                    Some((_, q)) if q.micro() < n.micro() => *q = n,
                    Some(_) => {}
                    None => splits.push((k, n)),
                }
                continue;
            }
            let q = l.qty.checked_mul(o.qty).unwrap_or_default();
            let before = raw.len();
            expand(cat, &l.child_part_id, l.child_revision_id.as_deref(), l.blank.as_ref(), q, None, 1, !l.used_up, &mut raw);
            for i in &mut raw[before..] {
                let serial = cat.part(&i.part_id).is_some_and(|c| c.tracking == Tracking::Serial);
                if i.via_mix.is_none() && serial {
                    i.bom_mode = Some(i.mode);
                    if let Some(u) = used_up.get(&i.part_id) {
                        i.mode = if *u { InputMode::Consume } else { InputMode::Install };
                    }
                }
            }
        }
    }
    for ((part_id, revision_id, blank), qty) in splits {
        raw.push(Input { part_id, revision_id, qty, mode: InputMode::Consume, via_mix: None, blank, bom_mode: None, split: true });
    }
    for l in process {
        if !l.qty.is_positive() {
            return Err(BomError::NotPositive);
        }
        let before = raw.len();
        expand(cat, &l.part_id, l.revision_id.as_deref(), l.blank.as_ref(), l.qty, None, 1, false, &mut raw);
        for i in &mut raw[before..] {
            if i.via_mix.is_none() {
                i.mode = InputMode::Consume;
            }
        }
    }
    for (lines, mode) in [(installs, InputMode::Install), (uninstalls, InputMode::Uninstall)] {
        for l in lines {
            raw.push(Input {
                part_id: l.part_id.clone(),
                revision_id: l.revision_id.clone(),
                qty: l.qty,
                mode,
                via_mix: None,
                blank: None,
                bom_mode: None,
                split: false,
            });
        }
    }
    type InKey = (String, Option<String>, InputMode, Option<String>, Option<Blank>, bool);
    let mut merged: BTreeMap<InKey, (Qty, Option<InputMode>)> = BTreeMap::new();
    let mut order = Vec::new();
    for i in raw {
        let k = (i.part_id, i.revision_id, i.mode, i.via_mix, i.blank, i.split);
        match merged.get_mut(&k) {
            Some((q, m)) => {
                *q = q.checked_add(i.qty).unwrap_or(*q);
                *m = m.or(i.bom_mode);
            }
            None => {
                order.push(k.clone());
                merged.insert(k, (i.qty, i.bom_mode));
            }
        }
    }
    Ok(order
        .into_iter()
        .map(|k| {
            let (qty, bom_mode) = merged[&k];
            Input { qty, part_id: k.0, revision_id: k.1, mode: k.2, via_mix: k.3, blank: k.4, bom_mode, split: k.5 }
        })
        .collect())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineNeed {
    pub part_id: String,
    pub revision_id: Option<String>,
    /// RAW-09: counts are blanks of this size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blank: Option<Blank>,
    pub per_unit: Qty,
    pub need: Qty,
    pub have: Qty,
    pub short: Qty,
    /// RAW-10: of `have`, the blanks from pieces already the blank's size (no cuts).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub have_preferred: Option<Qty>,
    /// BOM-11: this part is split out of the child, `split_per` from each.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split_per: Option<Qty>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildCheck {
    /// Whole units buildable from available stock (one level, mixes expanded).
    pub max_buildable: i128,
    pub lines: Vec<LineNeed>,
}

/// What's available of a part (and revision), or, given a blank, how many of it the stock gives
/// and how many of those come from pieces already its size (RAW-10).
pub type Available<'a> = dyn Fn(&str, Option<&str>, Option<&Blank>) -> (Qty, Option<Qty>) + 'a;

/// BOM-06 / MAKE-06: how many of `key` can be made now, and the shortfall for `n`. A raw line
/// counts blanks (RAW-09); two lines cutting different blanks from one material are counted
/// apart, each against all its stock.
pub fn build_check(cat: &dyn Catalog, key: &Key, n: Qty, available: &Available) -> BuildCheck {
    let mut raw = Vec::new();
    let mut split_lines = Vec::new();
    for l in bom_of(cat, key) {
        if l.split.is_some() {
            split_lines.push(l);
            continue;
        }
        expand(cat, &l.child_part_id, l.child_revision_id.as_deref(), l.blank.as_ref(), l.qty, None, 1, true, &mut raw);
    }
    let mut per: BTreeMap<(String, Option<String>, Option<Blank>), Qty> = BTreeMap::new();
    let mut order = Vec::new();
    for i in raw {
        let k = (i.part_id, i.revision_id, i.blank);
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
            let (have, have_preferred) = available(&k.0, k.1.as_deref(), k.2.as_ref());
            let need = per_unit.checked_mul(n).unwrap_or_default();
            let short = need.checked_sub(have).filter(|s| s.is_positive()).unwrap_or_default();
            if per_unit.is_positive() {
                let can = Ratio::new(have.micro(), per_unit.micro()).map_or(0, |r| r.num().div_euclid(r.den()));
                max = Some(max.map_or(can, |m: i128| m.min(can)));
            }
            LineNeed { part_id: k.0, revision_id: k.1, blank: k.2, per_unit, need, have, short, have_preferred, split_per: None }
        })
        .collect::<Vec<_>>();
    let mut lines = lines;
    // BOM-11: a split line needs whole children: one per `per` made.
    for l in split_lines {
        let Some(s) = &l.split else { continue };
        let (have, have_preferred) = available(&l.child_part_id, l.child_revision_id.as_deref(), l.blank.as_ref());
        let need = l.children_for(n);
        let short = need.checked_sub(have).filter(|s| s.is_positive()).unwrap_or_default();
        let can = l.enough_for(have);
        max = Some(max.map_or(can, |m: i128| m.min(can)));
        let per_unit = Ratio::new(1, s.per.micro() / Qty::whole(1).micro()).and_then(Ratio::to_qty).unwrap_or_default();
        lines.push(LineNeed {
            part_id: l.child_part_id.clone(),
            revision_id: l.child_revision_id.clone(),
            blank: l.blank.clone(),
            per_unit,
            need,
            have,
            short,
            have_preferred,
            split_per: Some(s.per),
        });
    }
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

    fn rev(letter: &str, locked: bool, bom: Vec<BomLine>) -> RevInfo {
        RevInfo { letter: letter.into(), locked, inactive: false, superseded_by: None, bom }
    }

    /// Grain (designed, serial) = 1.2 kg propellant mix + 1 liner (catalog, lot).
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
        let outputs = [PlannedLine { part_id: "grain".into(), revision_id: Some("gA".into()), qty: q("4"), blank: None }];
        let process = [PlannedLine { part_id: "liner".into(), revision_id: None, qty: q("1"), blank: None }];
        let inputs = derive_inputs(&c, &outputs, &process, &[], &[], &BTreeMap::new()).unwrap();
        let find =
            |p: &str, via: Option<&str>| inputs.iter().find(|i| i.part_id == p && i.via_mix.as_deref() == via).map(|i| (i.qty, i.mode));
        assert_eq!(find("ap", Some("mix")), Some((q("3264"), InputMode::Consume)), "4 × 1200 × 0.68");
        assert_eq!(find("htpb", Some("mix")), Some((q("1536"), InputMode::Consume)));
        assert_eq!(find("liner", None), Some((q("5"), InputMode::Consume)), "4 from BOM + 1 process material");
        assert!(inputs.iter().all(|i| i.part_id != "mix"), "the mix itself is never an input");
        let rocket = [PlannedLine { part_id: "rocket".into(), revision_id: Some("rA".into()), qty: q("1"), blank: None }];
        let inputs = derive_inputs(&c, &rocket, &[], &[], &[], &BTreeMap::new()).unwrap();
        assert!(inputs.iter().any(|i| i.part_id == "bay" && i.mode == InputMode::Install));
        assert!(inputs.iter().any(|i| i.part_id == "grain" && i.mode == InputMode::Install && i.qty == q("4")));
        let mix_out = [PlannedLine { part_id: "mix".into(), revision_id: Some("mA".into()), qty: q("1"), blank: None }];
        assert_eq!(derive_inputs(&c, &mix_out, &[], &[], &[], &BTreeMap::new()), Err(BomError::MixOutput));
    }

    #[test]
    fn bom_06_build_check() {
        let c = catalog();
        let stock: BTreeMap<&str, Qty> = [("ap", q("5000")), ("htpb", q("1000")), ("liner", q("10"))].into();
        let avail = |p: &str, _r: Option<&str>, _b: Option<&Blank>| (stock.get(p).copied().unwrap_or_default(), None);
        let bc = build_check(&c, &("grain".into(), Some("gA".into())), q("4"), &avail);
        // HTPB limits: 1000 / (1200 × 0.32 = 384) = 2 grains.
        assert_eq!(bc.max_buildable, 2);
        let htpb = bc.lines.iter().find(|l| l.part_id == "htpb").unwrap();
        assert_eq!((htpb.need, htpb.have, htpb.short), (q("1536"), q("1000"), q("536")));
        assert_eq!(bc.lines.iter().find(|l| l.part_id == "liner").unwrap().short, Qty::ZERO);
    }

    #[test]
    fn raw_09_blank_lines_check_roll_up_and_count_blanks() {
        let mut c = catalog();
        let mut rod = part(Kind::Raw, Form::Count, Tracking::Lot);
        rod.shape = Some(Shape::Round);
        rod.factors.density = Some(q("2.7"));
        rod.est_price = Some(q("10"));
        c.parts.insert("rod".into(), rod);
        let blank = Blank::Round { l: q("100"), d: q("25") };
        let mut l = line("r1", "rod", None, "2");
        // A raw line names a blank of its shape and a whole number of them; others name none.
        assert_eq!(check_line(&c, &l), Err(BomError::NeedsBlank("rod".into())));
        l.blank = Some(Blank::Block { l: q("1"), w: q("1"), h: q("1") });
        assert!(matches!(check_line(&c, &l), Err(BomError::BadBlank(..))));
        l.blank = Some(blank.clone());
        assert_eq!(check_line(&c, &l), Ok(()));
        l.qty = q("1.5");
        assert_eq!(check_line(&c, &l), Err(BomError::WholeBlanks("rod".into())));
        l.qty = q("2");
        let mut screw = line("s", "liner", None, "1");
        screw.blank = Some(blank.clone());
        assert_eq!(check_line(&c, &screw), Err(BomError::BlankNotRaw("liner".into())));
        // Cost and mass per blank: π/4 × 25² × 100 mm³ × 2.7 g/cm³ = 132.536 g, × $10/kg.
        let (mass, cost) = blank_rollup(c.part("rod").unwrap(), &blank);
        assert_eq!(mass, Some(q("132.536")));
        assert_eq!(cost, Some(q("1.32536")));
        let mut fin = part(Kind::Designed, Form::Count, Tracking::Serial);
        fin.est_price = None;
        c.parts.insert("fin".into(), fin);
        let mut short = l.clone();
        short.id = "r2".into();
        short.blank = Some(Blank::Round { l: q("50"), d: q("25") });
        short.qty = q("1");
        c.revisions.insert(("fin".into(), "fA".into()), rev("A", true, vec![l.clone(), short]));
        let r = rollup(&c, &("fin".into(), Some("fA".into())));
        assert_eq!(r.mass, q("331.34"), "2 × 132.536 + 66.268");
        assert!(r.missing_cost.is_empty() && r.missing_mass.is_empty());
        // Build check: each blank size is its own line, counted in blanks.
        let avail = |_p: &str, _r: Option<&str>, b: Option<&Blank>| match b {
            Some(Blank::Round { l, .. }) if *l == q("100") => (q("5"), Some(q("2"))),
            Some(_) => (q("1"), Some(Qty::ZERO)),
            None => (Qty::ZERO, None),
        };
        let bc = build_check(&c, &("fin".into(), Some("fA".into())), q("3"), &avail);
        assert_eq!(bc.lines.len(), 2);
        assert_eq!(bc.max_buildable, 1, "one 50 mm blank");
        let long = bc.lines.iter().find(|l| l.blank == Some(blank.clone())).unwrap();
        assert_eq!((long.per_unit, long.need, long.have, long.short), (q("2"), q("6"), q("5"), q("1")));
        assert_eq!(long.have_preferred, Some(q("2")));
        // A process material with a blank keeps it through derive_inputs.
        let process = [PlannedLine { part_id: "rod".into(), revision_id: None, qty: q("3"), blank: Some(blank.clone()) }];
        let inputs = derive_inputs(&c, &[], &process, &[], &[], &BTreeMap::new()).unwrap();
        assert_eq!(inputs[0].blank, Some(blank));
    }

    /// An airbrake section (serial, $100, 1000 g) is cut into one airbrake tube (serial) and
    /// four flaps (lot): the tube takes 60% of it, the four flaps 40% between them.
    fn split_catalog() -> MemCatalog {
        let mut c = catalog();
        let mut section = part(Kind::Designed, Form::Count, Tracking::Serial);
        section.est_price = Some(q("100"));
        section.design_mass = Some(q("1000"));
        c.parts.insert("section".into(), section);
        c.revisions.insert(("section".into(), "sA".into()), rev("A", true, vec![]));
        c.parts.insert("tube".into(), part(Kind::Designed, Form::Count, Tracking::Serial));
        c.parts.insert("flap".into(), part(Kind::Designed, Form::Count, Tracking::Lot));
        let split = |id: &str, per: &str, share: &str| {
            let mut l = line(id, "section", Some("sA"), "1");
            l.split = Some(Split { per: q(per), share: q(share) });
            l
        };
        c.revisions.insert(("tube".into(), "tA".into()), rev("A", true, vec![split("t1", "1", "60")]));
        c.revisions.insert(("flap".into(), "fA".into()), rev("A", true, vec![split("f1", "4", "40")]));
        c
    }

    #[test]
    fn bom_10_serial_children_fitted_or_used_up() {
        let mut c = catalog();
        let mut used = line("1", "bay", Some("bA"), "1");
        used.used_up = true;
        c.revisions.insert(("rocket".into(), "rA".into()), rev("A", true, vec![used, line("2", "grain", Some("gA"), "4")]));
        let rocket = [PlannedLine { part_id: "rocket".into(), revision_id: Some("rA".into()), qty: q("1"), blank: None }];
        let inputs = derive_inputs(&c, &rocket, &[], &[], &[], &BTreeMap::new()).unwrap();
        let mode = |ins: &[Input], p: &str| ins.iter().find(|i| i.part_id == p).map(|i| (i.mode, i.bom_mode));
        assert_eq!(mode(&inputs, "bay"), Some((InputMode::Consume, Some(InputMode::Consume))));
        assert_eq!(mode(&inputs, "grain"), Some((InputMode::Install, Some(InputMode::Install))));
        // The procedure may choose otherwise; its BOM's way is kept beside it.
        let choice = BTreeMap::from([("bay".to_string(), false), ("grain".to_string(), true)]);
        let inputs = derive_inputs(&c, &rocket, &[], &[], &[], &choice).unwrap();
        assert_eq!(mode(&inputs, "bay"), Some((InputMode::Install, Some(InputMode::Consume))));
        assert_eq!(mode(&inputs, "grain"), Some((InputMode::Consume, Some(InputMode::Install))));
        // Non-serial children have no choice to show.
        assert_eq!(mode(&inputs, "liner"), None);
    }

    #[test]
    fn bom_11_split_lines_share_one_child() {
        let c = split_catalog();
        // Rules: a whole number from each, a share in (0, 100], one line per child, not a recipe.
        let mut l = c.revisions[&("flap".to_string(), "fA".to_string())].bom[0].clone();
        assert_eq!(check_line(&c, &l), Ok(()));
        l.split = Some(Split { per: q("2.5"), share: q("40") });
        assert_eq!(check_line(&c, &l), Err(BomError::SplitPer("section".into())));
        l.split = Some(Split { per: q("4"), share: q("0") });
        assert_eq!(check_line(&c, &l), Err(BomError::SplitShare("section".into())));
        l.split = Some(Split { per: q("4"), share: q("101") });
        assert_eq!(check_line(&c, &l), Err(BomError::SplitShare("section".into())));
        l.split = Some(Split { per: q("4"), share: q("40") });
        l.qty = q("2");
        assert_eq!(check_line(&c, &l), Err(BomError::SplitPer("section".into())));
        l.qty = q("1");
        assert_eq!(check_structure(&c, "flap", &[l.clone(), l.clone()]), Err(BomError::SplitTwice("section".into())));
        // Roll-up: a flap carries 40% / 4 = 10% of the section; the tube 60%.
        let flap = rollup(&c, &("flap".into(), Some("fA".into())));
        assert_eq!((flap.cost, flap.mass), (q("10"), q("100")));
        let tube = rollup(&c, &("tube".into(), Some("tA".into())));
        assert_eq!((tube.cost, tube.mass), (q("60"), q("600")));
        // A run making the tube and four flaps takes one section, consumed; eight flaps take two.
        let plan = |tubes: &str, flaps: &str| {
            let mut o = vec![];
            if tubes != "0" {
                o.push(PlannedLine { part_id: "tube".into(), revision_id: Some("tA".into()), qty: q(tubes), blank: None });
            }
            o.push(PlannedLine { part_id: "flap".into(), revision_id: Some("fA".into()), qty: q(flaps), blank: None });
            let ins = derive_inputs(&c, &o, &[], &[], &[], &BTreeMap::new()).unwrap();
            assert_eq!(ins.len(), 1);
            assert!(ins[0].split && ins[0].mode == InputMode::Consume && ins[0].part_id == "section");
            ins[0].qty
        };
        assert_eq!(plan("1", "4"), q("1"));
        assert_eq!(plan("0", "8"), q("2"));
        assert_eq!(plan("0", "3"), q("1"));
        assert_eq!(plan("2", "4"), q("2"));
        // Build check: 3 sections are enough for 12 flaps; 5 flaps need 2.
        let avail = |_p: &str, _r: Option<&str>, _b: Option<&Blank>| (q("3"), None);
        let bc = build_check(&c, &("flap".into(), Some("fA".into())), q("5"), &avail);
        assert_eq!(bc.max_buildable, 12);
        assert_eq!((bc.lines[0].need, bc.lines[0].per_unit, bc.lines[0].split_per), (q("2"), q("0.25"), Some(q("4"))));
    }
}
