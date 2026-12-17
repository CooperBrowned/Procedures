//! Parts (§21) and how their IPNs are given (§22): creation, revisions, which fields a lock
//! freezes, obsolete/void, re-filing. Pure rules; the Workspace DO stores the records and
//! appends ledger entries for every change (PART-23).

use super::bom::{check_structure, lock_blockers, BomLine, Catalog, LockBlocker, PartInfo, RevInfo};
use super::ipn::{format_ipn, format_part_ipn, IpnError, Kind, Scheme, YearTree};
use super::qty::Qty;
use super::raw::{check_kerf, Shape};
use super::stock::Tracking;
use super::units::{Factors, Form};
use crate::revletter::{index_for_letter, letter_for_index};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const MAX_NAME_CHARS: usize = 200;
pub const MAX_DESCRIPTION_CHARS: usize = 50_000;
pub const MAX_NOTES_CHARS: usize = 10_000;
pub const MAX_PARAMETERS: usize = 50;
pub const MAX_VOID_REASON_CHARS: usize = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Make,
    Buy,
}

/// PART-06. `value` is text or a canonical decimal string.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parameter {
    pub name: String,
    pub value: String,
    #[serde(default)]
    pub unit: Option<String>,
}

/// TRC-07: where an imported part came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportedFrom {
    pub workspace_id: String,
    #[serde(default)]
    pub workspace_name: String,
    pub part_id: String,
    pub ipn: String,
}

/// A number the part had in another system (an InvenTree IPN, an old spreadsheet's code). Kept
/// for search, label scans and re-imports; it is a record, not this app's number, so the UI shows
/// it read-only. `revision_id` ties it to one revision of a designed part.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FormerIpn {
    pub ipn: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revision_id: Option<String>,
}

pub const MAX_FORMER_IPNS: usize = 20;
pub const MAX_FORMER_IPN_CHARS: usize = 64;

/// IPN-01: where a part is filed: a category of a year's tree, written `27CAS` beside its
/// number. Parts go on leaves; it can move at any time without the number changing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Placed {
    pub year: u8,
    pub category_id: String,
}

/// A catalog part's number, and where it was first filed (older parts: one per IPN-09 re-filing,
/// back when the category was part of the number).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Filing {
    pub year: u8,
    pub category_id: String,
    pub ipn: String,
}

/// PART-13..18: one revision of a designed part.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Revision {
    pub id: String,
    pub letter: String,
    pub year: u8,
    pub category_id: String,
    pub ipn: String,
    pub locked: bool,
    pub inactive: bool,
    /// Set when a later revision is locked (PART-17).
    pub superseded_by: Option<String>,
    // Frozen by a lock (PART-15):
    pub description: String,
    pub form: Form,
    pub factors: Factors,
    pub design_mass: Option<Qty>,
    pub parameters: Vec<Parameter>,
    pub bom: Vec<BomLine>,
    pub photos: Vec<String>,
}

/// PART-08: another manufacturer's equivalent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alternate {
    pub manufacturer: String,
    pub mpn: String,
}

/// PART-09: a price break: at `qty` packs or more, each pack costs `usd`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PriceBreak {
    pub qty: Qty,
    pub usd: Qty,
}

/// PART-09/10: one place to buy the part.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SupplierListing {
    pub id: String,
    pub supplier: String,
    #[serde(default)]
    pub sku: String,
    #[serde(default)]
    pub url: String,
    /// How much one pack holds, in any unit compatible with the part (a 200 g pack, a bag of 100).
    pub pack_amount: Qty,
    pub pack_unit: String,
    #[serde(default)]
    pub price_breaks: Vec<PriceBreak>,
    /// PART-10: stored with the currency so others can be added later.
    #[serde(default = "usd")]
    pub currency: String,
    #[serde(default)]
    pub moq: Option<Qty>,
    #[serde(default)]
    pub lead_days: Option<Qty>,
    /// Designed parts bought from a shop: which revision this listing is for.
    #[serde(default)]
    pub revision_id: Option<String>,
    #[serde(default)]
    pub preferred: bool,
}

fn usd() -> String {
    "USD".into()
}

pub const MAX_SUPPLIERS: usize = 20;
pub const MAX_ALTERNATES: usize = 20;
pub const MAX_PRICE_BREAKS: usize = 20;
pub const MAX_PHOTOS: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Void {
    pub by: String,
    pub at_ms: u64,
    pub reason: String,
}

/// A part as the Workspace DO stores it. Revision-scoped fields of designed parts live on
/// [`Revision`]; catalog parts keep them here (they have no revisions).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub id: String,
    pub number: u32,
    pub kind: Kind,
    pub name: String,
    pub is_mix: bool,
    pub tracking: Tracking,
    pub source: Option<Source>,
    pub notes: String,
    pub est_price: Option<Qty>,
    pub min_qty: Option<Qty>,
    pub build_hours: Option<Qty>,
    pub lead_days: Option<Qty>,
    pub manufacturer: String,
    pub mpn: String,
    #[serde(default)]
    pub alternates: Vec<Alternate>,
    #[serde(default)]
    pub suppliers: Vec<SupplierListing>,
    pub obsolete: bool,
    pub void: Option<Void>,
    pub copied_from: Option<String>,
    /// TRC-07: the part in another workspace a bundle import copied.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub imported_from: Option<ImportedFrom>,
    /// Numbers from the system the part was imported from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub former_ipns: Vec<FormerIpn>,
    /// IPN-01: where it's filed now. None for a material (its pieces are filed, RAW-12), and on
    /// parts stored before it existed until they're renumbered (see [`Part::filed`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<Placed>,
    /// Catalog and material only.
    pub filings: Vec<Filing>,
    /// Designed only, oldest first.
    pub revisions: Vec<Revision>,
    /// Catalog parts' own copies of the revision-scoped fields.
    pub description: String,
    pub form: Form,
    pub factors: Factors,
    pub parameters: Vec<Parameter>,
    pub photos: Vec<String>,
    /// §30, raw material only: the shape every piece has (RAW-01) and the width a cut takes
    /// (RAW-04, [`super::raw::DEFAULT_KERF_MM`] when unset).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<Shape>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kerf: Option<Qty>,
    /// RAW-13, raw material only: where its pieces are filed unless someone picks otherwise when
    /// adding stock (5 mm carbon plate → Aerostructures). Any category, not just a leaf, as pieces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub piece_category: Option<Placed>,
    /// RAW-18: the empty weight (g) of one of its containers, a liquid's or a flight-critical
    /// filament spool's, filled in on each container when it's added.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tare: Option<Qty>,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PartError {
    #[error(transparent)]
    Ipn(#[from] IpnError),
    #[error("names are 1–{MAX_NAME_CHARS} characters")]
    BadName,
    #[error("{0} is too long")]
    TooLong(&'static str),
    #[error("a part can have at most {MAX_PARAMETERS} parameters")]
    TooManyParameters,
    #[error("only designed parts can be a recipe")]
    MixMustBeDesigned,
    #[error("a recipe never holds stock, so it can't be serial- or lot-tracked")]
    MixTracking,
    #[error("this part is void, so it can't be changed")]
    Void,
    #[error("Rev {0} is locked; start a new revision to change it")]
    Locked(String),
    #[error("Rev {0} is still a draft; lock or abandon it before starting another")]
    DraftExists(String),
    #[error("catalog parts don't have revisions")]
    NoRevisions,
    #[error("no such revision")]
    UnknownRevision,
    #[error("an inactive draft can't be locked")]
    InactiveDraft,
    #[error("only drafts can be marked inactive or active again")]
    NotADraft,
    #[error("tracking can't change once the part has stock")]
    TrackingHasStock,
    #[error("that isn't one of this part's numbers")]
    WrongIpn,
    #[error("give a reason")]
    NoReason,
    #[error("it's already filed there")]
    AlreadyCurrent,
    #[error("unknown field {0}")]
    UnknownField(String),
    #[error("{0} doesn't apply to {1} parts")]
    NotForKind(&'static str, &'static str),
    #[error("this revision can't be locked: {}", .0.iter().map(describe_blocker).collect::<Vec<_>>().join("; "))]
    Blocked(Vec<LockBlocker>),
    #[error("{0}")]
    BadValue(String),
    #[error("this category needs {}", .0.join(", "))]
    MissingParameters(Vec<String>),
}

fn describe_blocker(b: &LockBlocker) -> String {
    match b {
        LockBlocker::NoName => "it needs a name".into(),
        LockBlocker::NoCategory => "it needs a category in the current year's tree".into(),
        LockBlocker::ChildNotLocked(p) => format!("a BOM line uses an unlocked revision of {p}"),
        LockBlocker::Structure(e) => e.clone(),
    }
}

/// PART-05: the suggested tracking mode for a new part.
/// PART-02, RAW-15: the one unit form each kind has. A designed or catalog part is counted in
/// whole items; a recipe is a liquid; raw material is pieces of a shape, or a liquid (or
/// filament, RAW-17: see [`form_allowed`]).
pub fn required_form(kind: Kind, is_mix: bool, shape: Option<super::raw::Shape>) -> super::units::Form {
    use super::units::Form;
    match kind {
        Kind::Raw if shape.is_some() => Form::Count,
        Kind::Raw => Form::Liquid,
        Kind::Designed if is_mix => Form::Liquid,
        Kind::Designed | Kind::Catalogue => Form::Count,
    }
}

/// RAW-17: raw material without a shape is a liquid or 3D printer filament, both kept by mass;
/// every other part has just the one form [`required_form`] gives.
pub fn form_allowed(kind: Kind, is_mix: bool, shape: Option<super::raw::Shape>, form: super::units::Form) -> bool {
    form == required_form(kind, is_mix, shape) || (kind == Kind::Raw && shape.is_none() && form == super::units::Form::Filament)
}

fn check_form(kind: Kind, is_mix: bool, shape: Option<super::raw::Shape>, form: super::units::Form) -> Result<(), PartError> {
    if form_allowed(kind, is_mix, shape, form) {
        return Ok(());
    }
    Err(PartError::BadValue(
        match (kind, is_mix) {
            (Kind::Designed, true) => "a recipe is a liquid",
            (Kind::Catalogue, _) => "a catalog part is counted in whole items; a liquid is a raw material",
            (Kind::Raw, _) => "a raw material's form is fixed by its shape",
            (Kind::Designed, false) => "a designed part is counted in whole items",
        }
        .into(),
    ))
}

const FILAMENT_TRACKING: &str = "filament is tracked by quantity only, or by lot when it's flight-critical";

pub fn suggest_tracking(kind: Kind, is_mix: bool, expected_qty: Option<u32>, expires_or_critical: bool) -> Tracking {
    if is_mix {
        return Tracking::None;
    }
    match kind {
        Kind::Designed => match expected_qty {
            Some(n) if n < 10 => Tracking::Serial,
            Some(_) => Tracking::Lot,
            None => Tracking::Serial,
        },
        Kind::Catalogue if expires_or_critical => Tracking::Lot,
        Kind::Catalogue => Tracking::None,
        Kind::Raw => Tracking::Lot,
    }
}

fn check_name(name: &str) -> Result<String, PartError> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > MAX_NAME_CHARS {
        return Err(PartError::BadName);
    }
    Ok(n.to_string())
}

fn check_len(what: &'static str, s: &str, max: usize) -> Result<(), PartError> {
    if s.chars().count() > max {
        return Err(PartError::TooLong(what));
    }
    Ok(())
}

/// What the create form sends (IPN-10: category from the cascading dropdowns).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewPart {
    pub kind: Kind,
    pub name: String,
    /// Not for a material (RAW-12 files its pieces instead).
    #[serde(default)]
    pub category_id: String,
    pub form: Form,
    #[serde(default)]
    pub factors: Factors,
    pub tracking: Tracking,
    #[serde(default)]
    pub is_mix: bool,
    #[serde(default)]
    pub source: Option<Source>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub manufacturer: String,
    #[serde(default)]
    pub mpn: String,
    #[serde(default)]
    pub copied_from: Option<String>,
    /// PART-06: values for the category's parameter templates; blank ones are dropped.
    #[serde(default)]
    pub parameters: Vec<Parameter>,
    /// RAW-01: raw material only.
    #[serde(default)]
    pub shape: Option<Shape>,
    /// RAW-18: a liquid's or flight-critical filament's container empty weight (g).
    #[serde(default)]
    pub tare: Option<Qty>,
}

/// What [`Part::renumber`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renumbered {
    pub changed: bool,
    /// A material: where it was filed, for its pieces that aren't filed yet.
    pub material_was: Option<Placed>,
}

/// IPN-05: a place in `tree`: a category that exists and has no subcategories.
/// RAW-13: a category raw pieces can be filed in (any level, as RAW-12).
fn piece_placed(tree: &YearTree, category_id: &str) -> Result<Option<Placed>, PartError> {
    if category_id.is_empty() {
        return Ok(None);
    }
    if tree.get(category_id).is_none() {
        return Err(PartError::Ipn(IpnError::UnknownCategory));
    }
    Ok(Some(Placed { year: tree.year, category_id: category_id.to_string() }))
}

fn placed(tree: &YearTree, category_id: &str) -> Result<Placed, PartError> {
    if tree.get(category_id).is_none() {
        return Err(PartError::Ipn(IpnError::UnknownCategory));
    }
    if !tree.is_leaf(category_id) {
        return Err(PartError::Ipn(IpnError::NotALeaf));
    }
    Ok(Placed { year: tree.year, category_id: category_id.to_string() })
}

/// IPN-01/02/10, PART-02..05, PART-13: make a part with the next number. A designed part
/// starts with draft Rev A. Returns the part and the counter's next value.
pub fn create(
    scheme: &Scheme,
    tree: &YearTree,
    next_number: u32,
    new: NewPart,
    part_id: String,
    rev_id: String,
) -> Result<(Part, u32), PartError> {
    let name = check_name(&new.name)?;
    check_len("the description", &new.description, MAX_DESCRIPTION_CHARS)?;
    let number = scheme.check_number(next_number)?;
    if new.is_mix && new.kind != Kind::Designed {
        return Err(PartError::MixMustBeDesigned);
    }
    if new.is_mix && new.tracking != Tracking::None {
        return Err(PartError::MixTracking);
    }
    // RAW-01/02: raw material has a shape and is counted in pieces, or is a liquid (RAW-15);
    // either way it's always lot-tracked. RAW-17: filament is untracked unless it's for
    // flight-critical parts, then a lot per spool. PART-02: designed and catalog parts are
    // counted in whole items, and a recipe is a liquid.
    let (form, tracking) = match (new.kind, new.shape) {
        (Kind::Raw, None) if !matches!(new.form, super::units::Form::Liquid | super::units::Form::Filament) => {
            return Err(PartError::BadValue("choose the material's shape, Liquid or Filament".into()))
        }
        (Kind::Raw, None) if new.form == super::units::Form::Filament => {
            if new.tracking == Tracking::Serial {
                return Err(PartError::BadValue(FILAMENT_TRACKING.into()));
            }
            (new.form, new.tracking)
        }
        (Kind::Raw, None) => (new.form, Tracking::Lot),
        (Kind::Raw, _) => (required_form(new.kind, new.is_mix, new.shape), Tracking::Lot),
        (_, Some(_)) => return Err(PartError::NotForKind("a shape", new.kind.name())),
        (_, None) => {
            check_form(new.kind, new.is_mix, None, new.form)?;
            (new.form, new.tracking)
        }
    };
    let parameters: Vec<Parameter> = new.parameters.into_iter().filter(|p| !p.value.trim().is_empty()).collect();
    check_parameters(&parameters)?;
    // IPN-05: parts go on leaves; a material has no category (its pieces are filed, RAW-12),
    // only, optionally, the one its pieces are filed in unless chosen otherwise (RAW-13).
    let (category, piece_category) = match new.kind {
        Kind::Raw => (None, piece_placed(tree, &new.category_id)?),
        _ => (Some(placed(tree, &new.category_id)?), None),
    };
    let (filings, revisions) = match new.kind {
        Kind::Catalogue | Kind::Raw => {
            let ipn = format_ipn(scheme, new.kind, number, None)?;
            let category_id = if new.kind == Kind::Raw { String::new() } else { new.category_id.clone() };
            (vec![Filing { year: tree.year, category_id, ipn }], vec![])
        }
        Kind::Designed => {
            let ipn = format_part_ipn(scheme, Kind::Designed, new.is_mix, number, Some("A"))?;
            let rev = Revision {
                id: rev_id,
                letter: "A".into(),
                year: tree.year,
                category_id: new.category_id.clone(),
                ipn,
                locked: false,
                inactive: false,
                superseded_by: None,
                description: new.description.clone(),
                form,
                factors: new.factors.clone(),
                design_mass: None,
                parameters: parameters.clone(),
                bom: vec![],
                photos: vec![],
            };
            (vec![], vec![rev])
        }
    };
    let part = Part {
        id: part_id,
        number,
        kind: new.kind,
        name,
        is_mix: new.is_mix,
        tracking,
        source: if new.kind == Kind::Designed { new.source.or(Some(Source::Make)) } else { Some(Source::Buy) },
        notes: String::new(),
        est_price: None,
        min_qty: None,
        build_hours: None,
        lead_days: None,
        manufacturer: new.manufacturer.trim().to_string(),
        mpn: new.mpn.trim().to_string(),
        alternates: vec![],
        suppliers: vec![],
        obsolete: false,
        void: None,
        copied_from: new.copied_from,
        imported_from: None,
        category,
        piece_category,
        former_ipns: vec![],
        filings,
        revisions,
        description: if new.kind != Kind::Designed { new.description } else { String::new() },
        form,
        factors: new.factors,
        parameters: if new.kind != Kind::Designed { parameters } else { vec![] },
        photos: vec![],
        shape: new.shape,
        kerf: None,
        tare: None,
    };
    let mut part = part;
    if let Some(t) = new.tare {
        part.check_tare(Some(t))?;
        part.tare = Some(t);
    }
    Ok((part, number + 1))
}

/// RAW-15/17/18: a material stocked in containers measured one by one (a lot each, with an
/// empty weight): a liquid, or filament for flight-critical parts.
pub fn has_containers(kind: Kind, shape: Option<Shape>, form: Form, tracking: Tracking) -> bool {
    kind == Kind::Raw && shape.is_none() && (form == Form::Liquid || (form == Form::Filament && tracking == Tracking::Lot))
}

impl Part {
    /// The kind as stored and filtered on (`parts.kind`), as its JSON.
    pub fn kind_name(&self) -> &'static str {
        match self.kind {
            Kind::Designed => "designed",
            Kind::Catalogue => "catalogue",
            Kind::Raw => "raw",
        }
    }

    /// RAW-04: the width a cut takes, in mm.
    /// Where the part is filed now: (year, category): a designed part's latest locked revision
    /// (else its draft), any other part's latest filing.
    pub fn filed(&self) -> Option<(u8, &str)> {
        match (&self.category, self.kind) {
            (_, Kind::Raw) => None,
            (Some(c), _) => Some((c.year, c.category_id.as_str())),
            (None, _) => self.legacy_filed(),
        }
    }

    /// Where a part stored before [`Part::category`] was filed: its latest filing (a material
    /// had one then too), or its latest locked revision's (else its draft's).
    pub fn legacy_filed(&self) -> Option<(u8, &str)> {
        match self.kind {
            Kind::Catalogue | Kind::Raw => self.filings.last().map(|f| (f.year, f.category_id.as_str())),
            Kind::Designed => self.latest_locked().or(self.revisions.last()).map(|r| (r.year, r.category_id.as_str())),
        }
        .filter(|(_, c)| !c.is_empty())
    }

    /// IPN-01: file the part in another category (of the current tree). Its number doesn't
    /// change. Returns where it was.
    pub fn move_to(&mut self, tree: &YearTree, category_id: &str) -> Result<Option<Placed>, PartError> {
        self.not_void()?;
        if self.kind == Kind::Raw {
            return Err(PartError::NotForKind("a category", "material (its pieces are filed instead)"));
        }
        let to = placed(tree, category_id)?;
        let was = self.filed().map(|(year, c)| Placed { year, category_id: c.to_string() });
        if was.as_ref() == Some(&to) {
            return Err(PartError::AlreadyCurrent);
        }
        self.category = Some(to);
        Ok(was)
    }

    /// RAW-13: set (or, with "", clear) the category a material's pieces are filed in by
    /// default. Returns what it was.
    pub fn set_piece_category(&mut self, tree: &YearTree, category_id: &str) -> Result<Option<Placed>, PartError> {
        self.not_void()?;
        if self.kind != Kind::Raw {
            return Err(PartError::NotForKind("a default category for pieces", self.kind.name()));
        }
        let to = piece_placed(tree, category_id)?;
        if to == self.piece_category {
            return Err(PartError::AlreadyCurrent);
        }
        Ok(std::mem::replace(&mut self.piece_category, to))
    }

    pub fn kerf_mm(&self) -> Qty {
        self.kerf.unwrap_or_else(|| Qty::parse(super::raw::DEFAULT_KERF_MM).expect("a decimal"))
    }

    /// IPN-03: every IPN this part has had, oldest first (for search and the part page).
    pub fn all_ipns(&self) -> Vec<&str> {
        match self.kind {
            Kind::Catalogue | Kind::Raw => self.filings.iter().map(|f| f.ipn.as_str()).collect(),
            Kind::Designed => self.revisions.iter().map(|r| r.ipn.as_str()).collect(),
        }
    }

    /// The IPN shown by default: the current filing, or the latest locked revision (else the draft).
    pub fn current_ipn(&self) -> &str {
        match self.kind {
            Kind::Catalogue | Kind::Raw => self.filings.last().map_or("", |f| f.ipn.as_str()),
            Kind::Designed => self.latest_locked().or_else(|| self.revisions.last()).map_or("", |r| r.ipn.as_str()),
        }
    }

    pub fn latest_locked(&self) -> Option<&Revision> {
        self.revisions.iter().rev().find(|r| r.locked)
    }

    pub fn draft(&self) -> Option<&Revision> {
        self.revisions.iter().find(|r| !r.locked && !r.inactive)
    }

    pub fn revision(&self, id: &str) -> Option<&Revision> {
        self.revisions.iter().find(|r| r.id == id)
    }

    fn revision_mut(&mut self, id: &str) -> Result<&mut Revision, PartError> {
        self.revisions.iter_mut().find(|r| r.id == id).ok_or(PartError::UnknownRevision)
    }

    fn not_void(&self) -> Result<(), PartError> {
        if self.void.is_some() {
            return Err(PartError::Void);
        }
        Ok(())
    }

    /// RAW-15/17: stocked in containers, each its own lot with an empty weight (RAW-18).
    pub fn has_containers(&self) -> bool {
        has_containers(self.kind, self.shape, self.form, self.tracking)
    }

    /// RAW-18: an empty weight is for containers, and is 0 g or more.
    fn check_tare(&self, tare: Option<Qty>) -> Result<(), PartError> {
        if tare.is_some() && !self.has_containers() {
            return Err(PartError::BadValue("only a liquid's or flight-critical filament's containers have an empty weight".into()));
        }
        if tare.is_some_and(|t| t.is_negative()) {
            return Err(PartError::BadValue("an empty weight is 0 g or more".into()));
        }
        Ok(())
    }

    /// The form used for stock and BOMs: the latest locked revision's, else the draft's.
    /// RAW-01: raw material cut from pieces of a shape (not a liquid, RAW-15).
    pub fn is_pieces(&self) -> bool {
        self.kind == Kind::Raw && self.shape.is_some()
    }

    pub fn effective_form(&self) -> (Form, &Factors) {
        match self.kind {
            Kind::Catalogue | Kind::Raw => (self.form, &self.factors),
            Kind::Designed => {
                self.latest_locked().or_else(|| self.revisions.last()).map_or((self.form, &self.factors), |r| (r.form, &r.factors))
            }
        }
    }

    /// What BOM logic needs (bom::Catalog).
    pub fn info(&self) -> PartInfo {
        let (form, factors) = self.effective_form();
        PartInfo {
            kind: self.kind,
            form,
            factors: factors.clone(),
            tracking: self.tracking,
            is_mix: self.is_mix,
            design_mass: self.latest_locked().and_then(|r| r.design_mass),
            est_price: self.unit_price().map(|(p, _)| p),
            obsolete: self.obsolete,
            void: self.void.is_some(),
            shape: self.shape,
        }
    }

    pub fn rev_info(&self, rev: &Revision) -> RevInfo {
        RevInfo {
            letter: rev.letter.clone(),
            locked: rev.locked,
            inactive: rev.inactive,
            superseded_by: rev.superseded_by.as_deref().and_then(|id| self.revision(id)).map(|r| r.letter.clone()),
            bom: rev.bom.clone(),
        }
    }

    /// PART-13/14: start the next revision as a copy of the latest locked one. Its number is the
    /// part's with the next letter; `category_id`, when given, moves the part too (IPN-01).
    pub fn start_revision(
        &mut self,
        scheme: &Scheme,
        tree: &YearTree,
        category_id: Option<&str>,
        rev_id: String,
    ) -> Result<&Revision, PartError> {
        self.not_void()?;
        if self.kind != Kind::Designed {
            return Err(PartError::NoRevisions);
        }
        if let Some(d) = self.draft() {
            return Err(PartError::DraftExists(d.letter.clone()));
        }
        let base = self.latest_locked().ok_or(PartError::UnknownRevision)?.clone();
        let last_index = self.revisions.iter().filter_map(|r| index_for_letter(&r.letter)).max().unwrap_or(0);
        let letter = letter_for_index(last_index + 1);
        if let Some(c) = category_id {
            self.category = Some(placed(tree, c)?);
        }
        let ipn = format_part_ipn(scheme, Kind::Designed, self.is_mix, self.number, Some(&letter))?;
        // The revision records where the part was filed when it was started.
        let (year, category) = self.filed().map_or((tree.year, String::new()), |(y, c)| (y, c.to_string()));
        self.revisions.push(Revision {
            id: rev_id,
            letter,
            year,
            category_id: category,
            ipn,
            locked: false,
            inactive: false,
            superseded_by: None,
            ..base
        });
        Ok(self.revisions.last().expect("just pushed"))
    }

    /// PART-15/17/18: lock a draft; the previous locked revision becomes superseded. The
    /// caller passes the workspace catalog (with this part in it) for the BOM checks.
    pub fn lock(&mut self, cat: &dyn Catalog, tree: &YearTree, rev_id: &str) -> Result<(), PartError> {
        self.not_void()?;
        let rev = self.revision(rev_id).ok_or(PartError::UnknownRevision)?;
        if rev.locked {
            return Err(PartError::Locked(rev.letter.clone()));
        }
        if rev.inactive {
            return Err(PartError::InactiveDraft);
        }
        // IPN-05: filed on a leaf. One in an archived year's tree was a leaf when filed, and
        // archived trees don't change.
        let leaf = match self.filed() {
            Some((year, c)) if year == tree.year => tree.get(c).is_some() && tree.is_leaf(c),
            Some(_) => true,
            None => false,
        };
        let blockers = lock_blockers(cat, &self.id, &self.name, leaf, &rev.bom);
        if !blockers.is_empty() {
            return Err(PartError::Blocked(blockers));
        }
        let previous = self.latest_locked().map(|r| r.id.clone());
        let new_id = rev_id.to_string();
        if let Some(p) = previous {
            self.revision_mut(&p)?.superseded_by = Some(new_id.clone());
        }
        self.revision_mut(&new_id)?.locked = true;
        Ok(())
    }

    /// PART-14: abandon or restore a draft.
    /// BOM-01/03: replace a draft revision's BOM. Lines are checked against `cat` (which must
    /// hold every child and their BOMs, transitively). Returns the previous BOM.
    pub fn set_bom(&mut self, cat: &dyn Catalog, rev_id: &str, lines: Vec<BomLine>) -> Result<Vec<BomLine>, PartError> {
        self.not_void()?;
        if self.kind != Kind::Designed {
            return Err(PartError::NoRevisions);
        }
        let rev = self.revision(rev_id).ok_or(PartError::UnknownRevision)?;
        if rev.locked {
            return Err(PartError::Locked(rev.letter.clone()));
        }
        let mut ids = std::collections::BTreeSet::new();
        for l in &lines {
            if l.id.is_empty() || l.id.len() > 100 || !ids.insert(l.id.as_str()) {
                return Err(PartError::BadValue("each BOM line needs its own id".into()));
            }
            check_len("reference designators", &l.ref_des, 5_000)?;
            check_len("a line's notes", &l.notes, 1_000)?;
            if l.substitutes.len() > 20 || l.substitutes.iter().any(|s| s == &self.id || s == &l.child_part_id) {
                return Err(PartError::BadValue("substitutes: at most 20, and not the part itself or the line's own part".into()));
            }
            if let Some(s) = l.substitutes.iter().find(|s| cat.part(s).is_none()) {
                return Err(PartError::BadValue(format!("unknown substitute {s}")));
            }
        }
        check_structure(cat, &self.id, &lines).map_err(|e| PartError::BadValue(e.to_string()))?;
        let rev = self.revision_mut(rev_id)?;
        Ok(std::mem::replace(&mut rev.bom, lines))
    }

    /// BOM-02: re-pin one line (or every line) of a draft to the latest locked revision of its
    /// part. `latest` gives that revision for a designed part. Returns the previous BOM.
    pub fn bump_bom(
        &mut self,
        cat: &dyn Catalog,
        rev_id: &str,
        line_id: Option<&str>,
        latest: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Vec<BomLine>, PartError> {
        let rev = self.revision(rev_id).ok_or(PartError::UnknownRevision)?;
        if line_id.is_some_and(|id| !rev.bom.iter().any(|l| l.id == id)) {
            return Err(PartError::BadValue("no such BOM line".into()));
        }
        let lines: Vec<BomLine> = rev
            .bom
            .iter()
            .map(|l| {
                let mut l = l.clone();
                if l.child_revision_id.is_some() && line_id.is_none_or(|id| id == l.id) {
                    if let Some(r) = latest(&l.child_part_id) {
                        l.child_revision_id = Some(r);
                    }
                }
                l
            })
            .collect();
        self.set_bom(cat, rev_id, lines)
    }

    pub fn set_draft_inactive(&mut self, rev_id: &str, inactive: bool) -> Result<(), PartError> {
        self.not_void()?;
        let other_draft = self.revisions.iter().any(|r| r.id != rev_id && !r.locked && !r.inactive);
        let rev = self.revision_mut(rev_id)?;
        if rev.locked {
            return Err(PartError::NotADraft);
        }
        if !inactive && other_draft {
            return Err(PartError::DraftExists(rev.letter.clone()));
        }
        rev.inactive = inactive;
        Ok(())
    }

    /// PART-20: void needs one of the part's IPNs typed exactly (case-insensitive) and a reason.
    pub fn void(&mut self, typed_ipn: &str, reason: &str, by: &str, at_ms: u64) -> Result<(), PartError> {
        self.not_void()?;
        let typed = typed_ipn.trim();
        if !self.all_ipns().iter().any(|i| i.eq_ignore_ascii_case(typed)) {
            return Err(PartError::WrongIpn);
        }
        let reason = reason.trim();
        if reason.is_empty() {
            return Err(PartError::NoReason);
        }
        check_len("the reason", reason, MAX_VOID_REASON_CHARS)?;
        self.void = Some(Void { by: by.to_string(), at_ms, reason: reason.to_string() });
        Ok(())
    }

    /// PART-15/16/22: may `field` be changed (on `revision_id`, for revision-scoped fields)?
    pub fn check_field(&self, field: &str, revision_id: Option<&str>, has_stock: bool) -> Result<FieldScope, PartError> {
        self.not_void()?;
        let scope = field_scope(field).ok_or_else(|| PartError::UnknownField(field.to_string()))?;
        match scope {
            FieldScope::Part => {
                if field == "tracking" && has_stock {
                    return Err(PartError::TrackingHasStock);
                }
                // RAW-17: filament is untracked or, flight-critical, a lot per spool; every other
                // raw material is always lot-tracked.
                if field == "tracking" && self.kind == Kind::Raw && self.form != Form::Filament {
                    return Err(PartError::BadValue("raw material is always lot-tracked".into()));
                }
                if field == "tare" {
                    self.check_tare(Some(Qty::ZERO))?;
                }
                if field == "kerf" && !self.is_pieces() {
                    return Err(PartError::NotForKind("a kerf", self.kind.name()));
                }
                if matches!(field, "manufacturer" | "mpn") && self.kind == Kind::Designed {
                    return Err(PartError::NotForKind("a manufacturer part number", "designed"));
                }
                if matches!(field, "build_hours") && self.kind != Kind::Designed {
                    return Err(PartError::NotForKind("build time", self.kind.name()));
                }
            }
            FieldScope::Revision => {
                if self.kind == Kind::Designed {
                    let id = revision_id.ok_or(PartError::UnknownRevision)?;
                    let rev = self.revision(id).ok_or(PartError::UnknownRevision)?;
                    if rev.locked {
                        return Err(PartError::Locked(rev.letter.clone()));
                    }
                } else if matches!(field, "bom" | "design_mass") {
                    return Err(PartError::NotForKind(if field == "bom" { "a BOM" } else { "design mass" }, self.kind.name()));
                } else if field == "form" && self.kind == Kind::Raw {
                    return Err(PartError::BadValue("raw material is counted in pieces; its shape is fixed".into()));
                }
            }
        }
        Ok(scope)
    }
}

impl Part {
    /// PART-16/22/23: set one field, returning its old value for the ledger. `has_stock`
    /// guards tracking (PART-05). BOM edits go through the BOM module (M14).
    pub fn apply_field(
        &mut self,
        field: &str,
        revision_id: Option<&str>,
        value: serde_json::Value,
        has_stock: bool,
    ) -> Result<serde_json::Value, PartError> {
        use serde_json::{to_value, Value};
        let scope = self.check_field(field, revision_id, has_stock)?;
        let bad = |m: &str| PartError::BadValue(m.to_string());
        let parse_opt_qty = |v: &Value, what: &str| -> Result<Option<Qty>, PartError> {
            match v {
                Value::Null => Ok(None),
                Value::String(s) if s.trim().is_empty() => Ok(None),
                Value::String(s) => Qty::parse(s.trim())
                    .filter(|q| !q.is_negative())
                    .map(Some)
                    .ok_or_else(|| bad(&format!("{what} must be a number, 0 or more, with up to 6 decimals"))),
                _ => Err(bad(&format!("{what} must be a number"))),
            }
        };
        let text = |v: &Value, max: usize, what: &'static str| -> Result<String, PartError> {
            let s = v.as_str().ok_or_else(|| bad("expected text"))?;
            check_len(what, s, max)?;
            Ok(s.to_string())
        };
        let ser = |v: Result<Value, serde_json::Error>| v.map_err(|e| PartError::BadValue(e.to_string()));
        if field == "bom" {
            return Err(bad("edit the BOM from its own editor"));
        }
        if scope == FieldScope::Revision && self.kind == Kind::Designed {
            let mix = self.is_mix;
            let id = revision_id.ok_or(PartError::UnknownRevision)?.to_string();
            let rev = self.revision_mut(&id)?;
            return Ok(match field {
                "description" => {
                    ser(to_value(std::mem::replace(&mut rev.description, text(&value, MAX_DESCRIPTION_CHARS, "the description")?)))?
                }
                "form" => {
                    let form: super::units::Form = serde_json::from_value(value).map_err(|_| bad("unknown unit form"))?;
                    // PART-02: a designed part is counted, a recipe is a liquid (one made before
                    // keeps its form until changed).
                    check_form(Kind::Designed, mix, None, form)?;
                    ser(to_value(std::mem::replace(&mut rev.form, form)))?
                }
                "factors" => ser(to_value(std::mem::replace(
                    &mut rev.factors,
                    serde_json::from_value(value).map_err(|e| PartError::BadValue(e.to_string()))?,
                )))?,
                "design_mass" => ser(to_value(std::mem::replace(&mut rev.design_mass, parse_opt_qty(&value, "design mass")?)))?,
                "parameters" => {
                    let params: Vec<Parameter> = serde_json::from_value(value).map_err(|e| PartError::BadValue(e.to_string()))?;
                    check_parameters(&params)?;
                    ser(to_value(std::mem::replace(&mut rev.parameters, params)))?
                }
                "photos" => {
                    let photos: Vec<String> = serde_json::from_value(value).map_err(|e| PartError::BadValue(e.to_string()))?;
                    check_photos(&photos)?;
                    ser(to_value(std::mem::replace(&mut rev.photos, photos)))?
                }
                _ => return Err(PartError::UnknownField(field.to_string())),
            });
        }
        Ok(match field {
            "name" => ser(to_value(std::mem::replace(&mut self.name, check_name(value.as_str().unwrap_or(""))?)))?,
            "notes" => ser(to_value(std::mem::replace(&mut self.notes, text(&value, MAX_NOTES_CHARS, "the notes")?)))?,
            "manufacturer" => {
                ser(to_value(std::mem::replace(&mut self.manufacturer, text(&value, 200, "the manufacturer")?.trim().to_string())))?
            }
            "mpn" => ser(to_value(std::mem::replace(&mut self.mpn, text(&value, 200, "the MPN")?.trim().to_string())))?,
            "est_price" => ser(to_value(std::mem::replace(&mut self.est_price, parse_opt_qty(&value, "the estimated price")?)))?,
            "min_qty" => ser(to_value(std::mem::replace(&mut self.min_qty, parse_opt_qty(&value, "the minimum quantity")?)))?,
            "build_hours" => ser(to_value(std::mem::replace(&mut self.build_hours, parse_opt_qty(&value, "build time")?)))?,
            "lead_days" => ser(to_value(std::mem::replace(&mut self.lead_days, parse_opt_qty(&value, "lead time")?)))?,
            "kerf" => {
                let k = parse_opt_qty(&value, "the kerf")?;
                if let Some(k) = k {
                    check_kerf(k).map_err(|e| bad(&e.to_string()))?;
                }
                ser(to_value(std::mem::replace(&mut self.kerf, k)))?
            }
            "source" => ser(to_value(std::mem::replace(
                &mut self.source,
                serde_json::from_value(value).map_err(|_| bad("source is make or buy"))?,
            )))?,
            "tare" => {
                let t = parse_opt_qty(&value, "the empty weight")?;
                ser(to_value(std::mem::replace(&mut self.tare, t)))?
            }
            "tracking" => {
                let t: Tracking = serde_json::from_value(value).map_err(|_| bad("tracking is serial, lot or none"))?;
                if self.is_mix && t != Tracking::None {
                    return Err(PartError::MixTracking);
                }
                if self.form == Form::Filament && self.kind == Kind::Raw && t == Tracking::Serial {
                    return Err(bad(FILAMENT_TRACKING));
                }
                ser(to_value(std::mem::replace(&mut self.tracking, t)))?
            }
            "alternates" => {
                let alts: Vec<Alternate> = serde_json::from_value(value).map_err(|e| PartError::BadValue(e.to_string()))?;
                if alts.len() > MAX_ALTERNATES
                    || alts.iter().any(|a| a.mpn.trim().is_empty() || a.mpn.len() > 200 || a.manufacturer.len() > 200)
                {
                    return Err(bad("each alternate needs an MPN (at most 20 alternates)"));
                }
                ser(to_value(std::mem::replace(&mut self.alternates, alts)))?
            }
            "suppliers" => {
                let list: Vec<SupplierListing> = serde_json::from_value(value).map_err(|e| PartError::BadValue(e.to_string()))?;
                self.check_suppliers(&list)?;
                ser(to_value(std::mem::replace(&mut self.suppliers, list)))?
            }
            "former_ipns" => {
                let list: Vec<FormerIpn> = serde_json::from_value(value).map_err(|e| PartError::BadValue(e.to_string()))?;
                let list = self.check_former_ipns(list)?;
                ser(to_value(std::mem::replace(&mut self.former_ipns, list)))?
            }
            // Catalog parts keep the revision-scoped fields on the part and they stay editable.
            "description" => {
                ser(to_value(std::mem::replace(&mut self.description, text(&value, MAX_DESCRIPTION_CHARS, "the description")?)))?
            }
            "form" => {
                let form: super::units::Form = serde_json::from_value(value).map_err(|_| bad("unknown unit form"))?;
                // PART-02: a catalog part is counted (one made before keeps its form until changed).
                check_form(self.kind, false, self.shape, form)?;
                ser(to_value(std::mem::replace(&mut self.form, form)))?
            }
            "factors" => ser(to_value(std::mem::replace(
                &mut self.factors,
                serde_json::from_value(value).map_err(|e| PartError::BadValue(e.to_string()))?,
            )))?,
            "parameters" => {
                let params: Vec<Parameter> = serde_json::from_value(value).map_err(|e| PartError::BadValue(e.to_string()))?;
                check_parameters(&params)?;
                ser(to_value(std::mem::replace(&mut self.parameters, params)))?
            }
            "photos" => {
                let photos: Vec<String> = serde_json::from_value(value).map_err(|e| PartError::BadValue(e.to_string()))?;
                check_photos(&photos)?;
                ser(to_value(std::mem::replace(&mut self.photos, photos)))?
            }
            _ => return Err(PartError::UnknownField(field.to_string())),
        })
    }

    /// Old numbers: trimmed, 1–64 characters, unique, not one of this app's own numbers for the
    /// part, and tied only to revisions the part has.
    /// IPN-01: a part numbered before numbers lost their year and category (`S26LAV_00012_A`,
    /// `C26LAV_00013`, a recipe's S, a material's `R26RAL_00005`) takes the new form
    /// (`S00012A`, `C00013`, `R00014A`, `M00005`), keeping its number and revisions. Its
    /// old numbers are kept so labels and searches still find it, and where it was filed becomes
    /// its category; a material's is returned instead, for its pieces (RAW-12).
    pub fn renumber(&mut self, scheme: &Scheme) -> Renumbered {
        let legacy = self.legacy_filed().map(|(year, c)| Placed { year, category_id: c.to_string() });
        let mut former = Vec::new();
        match self.kind {
            Kind::Designed => {
                for rev in &mut self.revisions {
                    if let Ok(new) = format_part_ipn(scheme, Kind::Designed, self.is_mix, self.number, Some(&rev.letter)) {
                        if rev.ipn != new {
                            former.push(FormerIpn { ipn: std::mem::replace(&mut rev.ipn, new), revision_id: Some(rev.id.clone()) });
                        }
                    }
                }
            }
            Kind::Catalogue | Kind::Raw => {
                if let (Ok(new), Some(last)) = (format_ipn(scheme, self.kind, self.number, None), self.filings.last().cloned()) {
                    if self.filings.len() != 1 || last.ipn != new {
                        former.extend(
                            self.filings.iter().filter(|f| f.ipn != new).map(|f| FormerIpn { ipn: f.ipn.clone(), revision_id: None }),
                        );
                        let category_id = if self.kind == Kind::Raw { String::new() } else { last.category_id };
                        self.filings = vec![Filing { year: last.year, category_id, ipn: new }];
                    }
                }
            }
        }
        let mut out = Renumbered { changed: self.keep_former(former), material_was: None };
        if self.kind == Kind::Raw {
            out.material_was = legacy.filter(|_| out.changed);
        } else if self.category.is_none() {
            self.category = legacy;
            out.changed = true;
        }
        out
    }

    fn keep_former(&mut self, former: Vec<FormerIpn>) -> bool {
        if former.is_empty() {
            return false;
        }
        for f in former {
            if !self.former_ipns.iter().any(|x| x.ipn.eq_ignore_ascii_case(&f.ipn)) {
                self.former_ipns.push(f);
            }
        }
        if self.former_ipns.len() > MAX_FORMER_IPNS {
            self.former_ipns.drain(..self.former_ipns.len() - MAX_FORMER_IPNS);
        }
        true
    }

    pub fn check_former_ipns(&self, list: Vec<FormerIpn>) -> Result<Vec<FormerIpn>, PartError> {
        let bad = |m: &str| PartError::BadValue(m.to_string());
        if list.len() > MAX_FORMER_IPNS {
            return Err(bad("at most 20 old numbers"));
        }
        let own = self.all_ipns();
        let mut out: Vec<FormerIpn> = Vec::with_capacity(list.len());
        for f in list {
            let ipn = f.ipn.trim().to_string();
            if ipn.is_empty() || ipn.chars().count() > MAX_FORMER_IPN_CHARS || ipn.chars().any(char::is_control) {
                return Err(bad("an old number is 1–64 characters"));
            }
            if own.iter().any(|o| o.eq_ignore_ascii_case(&ipn)) || out.iter().any(|o| o.ipn.eq_ignore_ascii_case(&ipn)) {
                return Err(bad("each old number is listed once, and isn't one of this part's own numbers"));
            }
            if let Some(r) = &f.revision_id {
                if self.kind != Kind::Designed || self.revision(r).is_none() {
                    return Err(PartError::UnknownRevision);
                }
            }
            out.push(FormerIpn { ipn, revision_id: f.revision_id });
        }
        Ok(out)
    }

    /// PART-09: listings are well-formed, their pack units fit the part's form, at most one is preferred.
    fn check_suppliers(&self, list: &[SupplierListing]) -> Result<(), PartError> {
        let bad = |m: String| PartError::BadValue(m);
        if list.len() > MAX_SUPPLIERS {
            return Err(bad(format!("at most {MAX_SUPPLIERS} supplier listings")));
        }
        if list.iter().filter(|l| l.preferred).count() > 1 {
            return Err(bad("only one listing can be preferred".into()));
        }
        let (form, factors) = self.effective_form();
        for l in list {
            if l.supplier.trim().is_empty() || l.supplier.len() > 200 || l.sku.len() > 200 || l.url.len() > 2_000 {
                return Err(bad("each listing needs a supplier name".into()));
            }
            if !l.url.is_empty() && !(l.url.starts_with("https://") || l.url.starts_with("http://")) {
                return Err(bad("supplier links must start with https://".into()));
            }
            if l.currency != "USD" {
                return Err(bad("prices are in USD only for now".into()));
            }
            if !l.pack_amount.is_positive() {
                return Err(bad("a pack must hold more than 0".into()));
            }
            super::units::to_canonical(form, factors, &l.pack_amount.canonical(), &l.pack_unit)
                .map_err(|e| bad(format!("pack size: {e}")))?;
            if l.price_breaks.len() > MAX_PRICE_BREAKS || l.price_breaks.iter().any(|b| !b.qty.is_positive() || b.usd.is_negative()) {
                return Err(bad("price breaks need a quantity above 0 and a price of 0 or more".into()));
            }
            if l.moq.is_some_and(|q| !q.is_positive()) || l.lead_days.is_some_and(|q| q.is_negative()) {
                return Err(bad("minimum order must be above 0 and lead time 0 or more".into()));
            }
            if let Some(r) = &l.revision_id {
                if self.revision(r).is_none() {
                    return Err(PartError::UnknownRevision);
                }
            }
        }
        Ok(())
    }

    /// PART-11: the price per pack at the preferred listing's minimum order (catalog default).
    pub fn listing_price(&self) -> Option<Qty> {
        let l = self.suppliers.iter().find(|l| l.preferred).or(self.suppliers.first())?;
        let at = l.moq.unwrap_or(Qty::whole(1));
        l.price_breaks.iter().filter(|b| b.qty <= at).max_by_key(|b| b.qty).or(l.price_breaks.iter().min_by_key(|b| b.qty)).map(|b| b.usd)
    }

    /// PART-11: the estimated price per canonical unit (each, m, m², g): the hand-set price if
    /// there is one, otherwise the preferred listing's pack price divided by its pack size.
    /// Designed parts made in-house get theirs from the BOM roll-up instead (BOM-05).
    pub fn unit_price(&self) -> Option<(Qty, PriceSource)> {
        if let Some(p) = self.est_price {
            return Some((p, PriceSource::Manual));
        }
        // RAW-04: raw material's estimated price is per kilogram, set by hand; listings are per
        // piece, and pieces differ. A liquid (RAW-15) is priced per gram, like any measured part.
        if self.is_pieces() {
            return None;
        }
        let l = self.suppliers.iter().find(|l| l.preferred).or(self.suppliers.first())?;
        let pack_price = self.listing_price()?;
        let (form, factors) = self.effective_form();
        let pack = super::units::to_canonical(form, factors, &l.pack_amount.canonical(), &l.pack_unit).ok()?;
        let each = pack_price.as_ratio().checked_div(pack.as_ratio())?.to_qty()?;
        Some((each, PriceSource::Supplier))
    }
}

impl Part {
    /// STK-08: what one canonical unit of stock is worth when no price was paid for it: the
    /// estimated price (PART-11); for a raw piece, its mass at the price per kg (RAW-04).
    pub fn estimated_price_of(&self, size: Option<&super::raw::Size>) -> Option<Qty> {
        if self.is_pieces() {
            let g = size?.mass(self.factors.density, self.factors.areal_density)?;
            return g.as_ratio().checked_mul(self.est_price?.as_ratio())?.checked_div(super::qty::Ratio::int(1000))?.to_qty();
        }
        self.unit_price().map(|(p, _)| p)
    }

    /// STK-08: an item's price per canonical unit: what was paid, else the estimate, and whether
    /// it's the estimate.
    pub fn price_of(&self, it: &super::stock::StockItem) -> Option<(Qty, bool)> {
        it.unit_price.map(|p| (p, false)).or_else(|| self.estimated_price_of(it.size.as_ref()).map(|p| (p, true)))
    }
}

/// Where an estimated price came from (PART-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PriceSource {
    Manual,
    Supplier,
}

/// Whether a field lives on the part (always editable, PART-16) or on a revision (frozen by
/// its lock, PART-15; catalog parts keep these on the part and they stay editable).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldScope {
    Part,
    Revision,
}

pub fn field_scope(field: &str) -> Option<FieldScope> {
    Some(match field {
        "name" | "notes" | "est_price" | "min_qty" | "source" | "build_hours" | "lead_days" | "manufacturer" | "mpn" | "tracking"
        | "suppliers" | "alternates" | "former_ipns" | "kerf" | "tare" => FieldScope::Part,
        "description" | "form" | "factors" | "design_mass" | "parameters" | "bom" | "photos" => FieldScope::Revision,
        _ => return None,
    })
}

/// PART-06: the required templates in `templates` that `params` has no value for.
pub fn missing_required(templates: &[super::ipn::ParamTemplate], params: &[Parameter]) -> Vec<String> {
    templates
        .iter()
        .filter(|t| t.required)
        .filter(|t| !params.iter().any(|p| p.name.trim().eq_ignore_ascii_case(t.name.trim()) && !p.value.trim().is_empty()))
        .map(|t| t.name.trim().to_string())
        .collect()
}

/// PART-06: refuse parameters that leave a required one empty, unless it was already missing
/// before (a part filed before the template became required isn't blocked from other edits).
pub fn check_required(templates: &[super::ipn::ParamTemplate], before: &[Parameter], after: &[Parameter]) -> Result<(), PartError> {
    let was = missing_required(templates, before);
    let now: Vec<String> = missing_required(templates, after).into_iter().filter(|n| !was.contains(n)).collect();
    if now.is_empty() {
        Ok(())
    } else {
        Err(PartError::MissingParameters(now))
    }
}

/// PART-06: parameter list limits.
pub fn check_parameters(params: &[Parameter]) -> Result<(), PartError> {
    if params.len() > MAX_PARAMETERS {
        return Err(PartError::TooManyParameters);
    }
    for p in params {
        if p.name.trim().is_empty() || p.name.chars().count() > 100 {
            return Err(PartError::BadName);
        }
        check_len("a parameter value", &p.value, 1_000)?;
    }
    Ok(())
}

/// PART-06: does a part with `params` pass the filter `name` = `want`? `want` is a range of
/// numbers (`10..100`, `..5`, `2.5..`), a number (equal as numbers: `10` matches `10.0`) or
/// text (contained, ignoring case). Names ignore case and surrounding spaces.
pub fn param_matches(params: &[Parameter], name: &str, want: &str) -> bool {
    let Some(p) = params.iter().find(|p| p.name.trim().eq_ignore_ascii_case(name.trim())) else { return false };
    let (want, value) = (want.trim(), p.value.trim());
    if let Some((lo, hi)) = want.split_once("..") {
        let Some(v) = Qty::parse(value) else { return false };
        let bound = |b: &str| if b.trim().is_empty() { Some(None) } else { Qty::parse(b.trim()).map(Some) };
        return match (bound(lo), bound(hi)) {
            (Some(lo), Some(hi)) => lo.is_none_or(|l| v >= l) && hi.is_none_or(|h| v <= h),
            _ => false,
        };
    }
    match (Qty::parse(want), Qty::parse(value)) {
        (Some(w), Some(v)) => w == v,
        _ => value.to_lowercase().contains(&want.to_lowercase()),
    }
}

/// PART-04: photos are content-addressed images (IMG-06), each listed once.
pub fn check_photos(photos: &[String]) -> Result<(), PartError> {
    if photos.len() > MAX_PHOTOS {
        return Err(PartError::BadValue(format!("a part can have at most {MAX_PHOTOS} photos")));
    }
    let mut seen = std::collections::BTreeSet::new();
    if photos.iter().any(|p| !crate::hash::is_tagged_sha256(p) || !seen.insert(p.as_str())) {
        return Err(PartError::BadValue("photos must be uploaded images, each listed once".into()));
    }
    Ok(())
}

pub fn check_notes(notes: &str) -> Result<(), PartError> {
    check_len("the notes", notes, MAX_NOTES_CHARS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inv::bom::MemCatalog;
    use crate::inv::ipn::Category;

    fn scheme() -> Scheme {
        Scheme::default()
    }

    fn tree(year: u8) -> YearTree {
        let mut t = YearTree::empty(year, vec![1, 2]);
        t.categories = vec![
            Category { id: "L".into(), parent_id: None, code: "L".into(), name: "Launch vehicle".into(), params: vec![] },
            Category { id: "AV".into(), parent_id: Some("L".into()), code: "AV".into(), name: "Avionics".into(), params: vec![] },
            Category { id: "ST".into(), parent_id: Some("L".into()), code: "ST".into(), name: "Structures".into(), params: vec![] },
        ];
        t
    }

    fn new(kind: Kind) -> NewPart {
        NewPart {
            kind,
            name: "Flight computer".into(),
            category_id: "AV".into(),
            form: Form::Count,
            factors: Factors::default(),
            tracking: Tracking::Serial,
            is_mix: false,
            source: None,
            description: String::new(),
            manufacturer: String::new(),
            mpn: String::new(),
            copied_from: None,
            parameters: vec![],
            shape: None,
            tare: None,
        }
    }

    fn catalog_of(parts: &[&Part]) -> MemCatalog {
        let mut c = MemCatalog::default();
        for p in parts {
            c.parts.insert(p.id.clone(), p.info());
            for r in &p.revisions {
                c.revisions.insert((p.id.clone(), r.id.clone()), p.rev_info(r));
            }
        }
        c
    }

    #[test]
    fn part_06_templates_inherit_and_prompted_values_are_kept() {
        use crate::inv::ipn::{IpnError, ParamTemplate};
        let mut t = tree(27);
        let tpl = |n: &str, u: Option<&str>| ParamTemplate { name: n.into(), unit: u.map(Into::into), required: false };
        t.categories[0].params = vec![tpl("Mass", Some("g")), tpl("Supplier lot", None)];
        t.categories[1].params = vec![tpl("Voltage", Some("V")), tpl("mass", Some("kg"))];
        t.validate().unwrap();
        // Ancestors first; the first of each name (case-insensitive) wins.
        let names: Vec<(String, Option<String>)> = t.param_templates("AV").into_iter().map(|p| (p.name, p.unit)).collect();
        assert_eq!(names, vec![("Mass".into(), Some("g".into())), ("Supplier lot".into(), None), ("Voltage".into(), Some("V".into()))]);
        assert_eq!(t.param_templates("ST").len(), 2);

        let mut bad = t.clone();
        bad.categories[1].params.push(tpl("VOLTAGE", None));
        assert!(matches!(bad.validate(), Err(IpnError::BadParamTemplate(_))));
        bad.categories[1].params = vec![tpl(" ", None)];
        assert!(bad.validate().is_err());
        bad.categories[1].params = vec![tpl("Length", Some("this unit is far too long"))];
        assert!(bad.validate().is_err());
        bad.categories[1].params = (0..51).map(|i| tpl(&format!("p{i}"), None)).collect();
        assert!(bad.validate().is_err());

        // Created with the prompted values; blank ones are dropped.
        let mut n = new(Kind::Designed);
        n.parameters = vec![
            Parameter { name: "Voltage".into(), value: "3.3".into(), unit: Some("V".into()) },
            Parameter { name: "Mass".into(), value: "  ".into(), unit: Some("g".into()) },
        ];
        let (p, _) = create(&scheme(), &t, 1, n, "p".into(), "r".into()).unwrap();
        assert_eq!(p.revisions[0].parameters.len(), 1);
        assert!(p.parameters.is_empty());
        let mut n = new(Kind::Catalogue);
        n.parameters = vec![Parameter { name: "Voltage".into(), value: "5".into(), unit: None }];
        let (p, _) = create(&scheme(), &t, 2, n, "q".into(), "r".into()).unwrap();
        assert_eq!(p.parameters[0].value, "5");
        // A templated tree round-trips, and a tree without templates serializes as before.
        let json = serde_json::to_string(&t).unwrap();
        assert_eq!(serde_json::from_str::<YearTree>(&json).unwrap(), t);
        assert!(!serde_json::to_string(&tree(27)).unwrap().contains("params"));
        assert!(!json.contains("required"), "optional templates serialize as before");
    }

    #[test]
    fn part_06_required_templates() {
        use crate::inv::ipn::ParamTemplate;
        let tpl = |n: &str, required: bool| ParamTemplate { name: n.into(), unit: None, required };
        let p = |n: &str, v: &str| Parameter { name: n.into(), value: v.into(), unit: None };
        let templates = vec![tpl("Alloy", true), tpl("Temper", false), tpl("Spec", true)];
        assert_eq!(missing_required(&templates, &[p("alloy ", "6061"), p("Spec", "  ")]), vec!["Spec".to_string()]);
        assert!(missing_required(&templates, &[p("Alloy", "6061"), p("Spec", "AMS 4027")]).is_empty());
        // Clearing a required value is refused; one already missing doesn't block other edits.
        let full = [p("Alloy", "6061"), p("Spec", "AMS 4027")];
        assert_eq!(check_required(&templates, &full, &[p("Alloy", "6061")]), Err(PartError::MissingParameters(vec!["Spec".into()])));
        assert!(check_required(&templates, &[p("Alloy", "6061")], &[p("Alloy", "7075")]).is_ok());
        assert_eq!(PartError::MissingParameters(vec!["Alloy".into(), "Spec".into()]).to_string(), "this category needs Alloy, Spec");
        let mut t = tree(27);
        t.categories[1].params = vec![tpl("Alloy", true)];
        t.validate().unwrap();
        assert!(serde_json::to_string(&t).unwrap().contains(r#""required":true"#));
    }

    #[test]
    fn part_06_parameter_filters() {
        let ps = vec![
            Parameter { name: "Resistance".into(), value: "4.7".into(), unit: Some("kΩ".into()) },
            Parameter { name: "Package".into(), value: "0603".into(), unit: None },
            Parameter { name: "Notes".into(), value: "Thick film".into(), unit: None },
        ];
        assert!(param_matches(&ps, " resistance ", "4.70"));
        assert!(!param_matches(&ps, "Resistance", "4.8"));
        assert!(param_matches(&ps, "Resistance", "1..10"));
        assert!(param_matches(&ps, "Resistance", "..4.7"));
        assert!(param_matches(&ps, "Resistance", "4.7.."));
        assert!(!param_matches(&ps, "Resistance", "5.."));
        assert!(!param_matches(&ps, "Resistance", "x..y"));
        assert!(param_matches(&ps, "Package", "603")); // numbers compare as numbers
        assert!(param_matches(&ps, "Notes", "FILM"));
        assert!(!param_matches(&ps, "Notes", "1..2"));
        assert!(!param_matches(&ps, "Voltage", "5"));
    }

    #[test]
    fn part_04_photos_are_unique_uploaded_images() {
        let sha = |c: char| format!("sha256:{}", c.to_string().repeat(64));
        assert!(check_photos(&[sha('a'), sha('b')]).is_ok());
        assert!(check_photos(&[sha('a'), sha('a')]).is_err());
        assert!(check_photos(&["https://example.com/x.jpg".into()]).is_err());
        assert!(check_photos(&(0..21).map(|i| format!("sha256:{:064x}", i)).collect::<Vec<_>>()).is_err());
        let (mut p, _) = create(&scheme(), &tree(27), 1, new(Kind::Catalogue), "p".into(), "r".into()).unwrap();
        assert!(p.apply_field("photos", None, serde_json::json!([sha('c')]), false).is_ok());
        assert!(p.apply_field("photos", None, serde_json::json!(["nope"]), false).is_err());
    }

    #[test]
    fn ipn_01_designed_part_starts_with_draft_rev_a() {
        let (p, next) = create(&scheme(), &tree(27), 12, new(Kind::Designed), "p1".into(), "r1".into()).unwrap();
        assert_eq!(next, 13);
        assert_eq!(p.revisions[0].ipn, "S00012A");
        assert!(!p.revisions[0].locked);
        assert_eq!(p.current_ipn(), "S00012A");
        assert_eq!(p.source, Some(Source::Make));
    }

    #[test]
    fn ipn_02_catalog_part_and_counter_exhaustion() {
        let mut n = new(Kind::Catalogue);
        n.tracking = Tracking::None;
        let (p, _) = create(&scheme(), &tree(27), 7, n.clone(), "p".into(), "r".into()).unwrap();
        assert_eq!(p.filings[0].ipn, "C00007");
        assert!(p.revisions.is_empty());
        assert_eq!(
            create(&scheme(), &tree(27), 100_000, n, "p".into(), "r".into()).unwrap_err(),
            PartError::Ipn(IpnError::CounterExhausted(5))
        );
    }

    #[test]
    fn ipn_05_parts_only_on_leaves() {
        let mut n = new(Kind::Designed);
        n.category_id = "L".into();
        assert_eq!(create(&scheme(), &tree(27), 1, n, "p".into(), "r".into()).unwrap_err(), PartError::Ipn(IpnError::NotALeaf));
    }

    #[test]
    fn part_03_mixes_are_designed_and_untracked() {
        let mut n = new(Kind::Catalogue);
        n.is_mix = true;
        assert_eq!(create(&scheme(), &tree(27), 1, n, "p".into(), "r".into()).unwrap_err(), PartError::MixMustBeDesigned);
        let mut n = new(Kind::Designed);
        n.is_mix = true;
        assert_eq!(create(&scheme(), &tree(27), 1, n, "p".into(), "r".into()).unwrap_err(), PartError::MixTracking);
    }

    #[test]
    fn ipn_01_mixtures_have_their_own_letter() {
        let mut n = new(Kind::Designed);
        n.is_mix = true;
        n.form = Form::Liquid;
        n.tracking = Tracking::None;
        let (mut p, _) = create(&scheme(), &tree(27), 12, n, "p".into(), "r".into()).unwrap();
        assert_eq!(p.revisions[0].ipn, "R00012A");
        let cat = catalog_of(&[&p]);
        p.lock(&cat, &tree(27), "r").unwrap();
        assert_eq!(p.start_revision(&scheme(), &tree(27), None, "r2".into()).unwrap().ipn, "R00012B");
    }

    #[test]
    fn ipn_01_renumbered_once_old_numbers_kept() {
        // A recipe made with S and the category in its number: R, the S numbers kept, filed
        // where its latest locked revision was.
        let mut n = new(Kind::Designed);
        n.is_mix = true;
        n.form = Form::Liquid;
        n.tracking = Tracking::None;
        let (mut p, _) = create(&scheme(), &tree(27), 12, n, "p".into(), "r".into()).unwrap();
        p.lock(&catalog_of(&[&p]), &tree(27), "r").unwrap();
        p.start_revision(&scheme(), &tree(27), None, "r2".into()).unwrap();
        p.category = None;
        p.revisions[0].ipn = "S26LAV_00012_A".into();
        p.revisions[1].ipn = "S00012B".into();
        p.revisions[0].year = 26;
        assert_eq!(p.renumber(&scheme()), Renumbered { changed: true, material_was: None });
        assert_eq!(p.all_ipns(), ["R00012A", "R00012B"]);
        assert_eq!(p.former_ipns.iter().map(|f| f.ipn.as_str()).collect::<Vec<_>>(), ["S26LAV_00012_A", "S00012B"]);
        assert_eq!(p.former_ipns[1].revision_id.as_deref(), Some("r2"));
        assert_eq!(p.category, Some(Placed { year: 26, category_id: "AV".into() }), "its latest locked revision's");
        assert!(!p.renumber(&scheme()).changed, "only once");
        // A catalog part re-filed in two years: one number, both old ones kept.
        let mut n = new(Kind::Catalogue);
        n.tracking = Tracking::None;
        let (mut c, _) = create(&scheme(), &tree(27), 7, n, "c".into(), "r".into()).unwrap();
        c.category = None;
        c.filings = vec![
            Filing { year: 26, category_id: "AV".into(), ipn: "C26LAV_00007".into() },
            Filing { year: 27, category_id: "ST".into(), ipn: "C27LST_00007".into() },
        ];
        assert!(c.renumber(&scheme()).changed);
        assert_eq!(c.all_ipns(), ["C00007"]);
        assert_eq!(c.former_ipns.len(), 2);
        assert_eq!(c.filed(), Some((27, "ST")));
        // New parts need nothing.
        let (mut d, _) = create(&scheme(), &tree(27), 13, new(Kind::Designed), "q".into(), "r".into()).unwrap();
        assert!(!d.renumber(&scheme()).changed);
    }

    #[test]
    fn ipn_01_a_material_has_one_number_and_no_category() {
        let mut n = new(Kind::Raw);
        n.shape = Some(Shape::Block);
        n.category_id = String::new();
        let (mut p, _) = create(&scheme(), &tree(27), 5, n, "p".into(), "r".into()).unwrap();
        assert_eq!(p.current_ipn(), "M00005");
        assert_eq!(p.filed(), None, "its pieces are filed, not it");
        assert!(matches!(p.move_to(&tree(27), "ST"), Err(PartError::NotForKind(..))));
        assert!(!p.renumber(&scheme()).changed, "already numbered so");
        // One made before, filed and re-filed: one number, the old ones kept, where it was returned.
        p.filings = vec![
            Filing { year: 26, category_id: "AV".into(), ipn: "R26LAV_00005".into() },
            Filing { year: 27, category_id: "AV".into(), ipn: "R00005".into() },
        ];
        assert_eq!(p.renumber(&scheme()).material_was, Some(Placed { year: 27, category_id: "AV".into() }));
        assert_eq!(p.all_ipns(), ["M00005"]);
        assert_eq!(p.former_ipns.iter().map(|f| f.ipn.as_str()).collect::<Vec<_>>(), ["R26LAV_00005", "R00005"]);
        assert_eq!((p.filed(), p.category.clone()), (None, None));
        assert!(!p.renumber(&scheme()).changed, "only once");
    }

    #[test]
    fn raw_13_a_material_can_default_its_pieces_category() {
        let mut n = new(Kind::Raw);
        n.shape = Some(Shape::Plate);
        n.category_id = "ST".into();
        let (mut p, _) = create(&scheme(), &tree(27), 6, n, "p".into(), "r".into()).unwrap();
        // It still has no category of its own: the default is only for its pieces.
        assert_eq!((p.filed(), p.category.clone()), (None, None));
        assert_eq!(p.piece_category, Some(Placed { year: 27, category_id: "ST".into() }));
        // Any level will do, as for pieces; an unknown one won't; the same one again says so.
        assert_eq!(p.set_piece_category(&tree(27), "L").unwrap(), Some(Placed { year: 27, category_id: "ST".into() }));
        assert!(matches!(p.set_piece_category(&tree(27), "XX"), Err(PartError::Ipn(IpnError::UnknownCategory))));
        assert!(matches!(p.set_piece_category(&tree(27), "L"), Err(PartError::AlreadyCurrent)));
        assert_eq!(p.set_piece_category(&tree(27), "").unwrap(), Some(Placed { year: 27, category_id: "L".into() }));
        assert_eq!(p.piece_category, None);
        let (mut c, _) = create(&scheme(), &tree(27), 7, new(Kind::Catalogue), "q".into(), "r".into()).unwrap();
        assert!(matches!(c.set_piece_category(&tree(27), "ST"), Err(PartError::NotForKind(..))));
    }

    #[test]
    fn former_ipns_are_checked() {
        let (mut p, _) = create(&scheme(), &tree(27), 1, new(Kind::Designed), "p".into(), "r".into()).unwrap();
        let set = |p: &mut Part, v: serde_json::Value| p.apply_field("former_ipns", None, v, false);
        set(&mut p, serde_json::json!([{ "ipn": " 27_152002_A ", "revision_id": "r" }])).unwrap();
        assert_eq!(p.former_ipns, [FormerIpn { ipn: "27_152002_A".into(), revision_id: Some("r".into()) }]);
        // Unknown revision, a duplicate, the part's own number, blank.
        assert_eq!(set(&mut p, serde_json::json!([{ "ipn": "X", "revision_id": "nope" }])).unwrap_err(), PartError::UnknownRevision);
        assert!(set(&mut p, serde_json::json!([{ "ipn": "X" }, { "ipn": "x" }])).is_err());
        let own = p.all_ipns()[0].to_string();
        assert!(set(&mut p, serde_json::json!([{ "ipn": own }])).is_err());
        assert!(set(&mut p, serde_json::json!([{ "ipn": "  " }])).is_err());
        assert_eq!(p.former_ipns.len(), 1);
    }

    #[test]
    fn part_05_tracking_suggestion() {
        assert_eq!(suggest_tracking(Kind::Designed, false, Some(3), false), Tracking::Serial);
        assert_eq!(suggest_tracking(Kind::Designed, false, Some(10), false), Tracking::Lot);
        assert_eq!(suggest_tracking(Kind::Catalogue, false, None, true), Tracking::Lot);
        assert_eq!(suggest_tracking(Kind::Catalogue, false, None, false), Tracking::None);
        assert_eq!(suggest_tracking(Kind::Designed, true, Some(3), false), Tracking::None);
    }

    #[test]
    fn part_13_to_17_revision_lifecycle() {
        let (mut p, _) = create(&scheme(), &tree(27), 12, new(Kind::Designed), "p1".into(), "r1".into()).unwrap();
        // Only one draft; a new revision needs a locked one first.
        assert_eq!(p.start_revision(&scheme(), &tree(27), None, "r2".into()).unwrap_err(), PartError::DraftExists("A".into()));
        let cat = catalog_of(&[&p]);
        p.lock(&cat, &tree(27), "r1").unwrap();
        assert_eq!(p.lock(&cat, &tree(27), "r1").unwrap_err(), PartError::Locked("A".into()));
        assert_eq!(p.check_field("description", Some("r1"), false).unwrap_err(), PartError::Locked("A".into()));
        assert_eq!(p.check_field("notes", None, false), Ok(FieldScope::Part));

        let b = p.start_revision(&scheme(), &tree(27), None, "r2".into()).unwrap();
        assert_eq!((b.letter.as_str(), b.ipn.as_str(), b.locked), ("B", "S00012B", false));
        // B is a draft: A is still current, nothing superseded yet.
        assert_eq!(p.current_ipn(), "S00012A");
        assert_eq!(p.check_field("description", Some("r2"), false), Ok(FieldScope::Revision));
        let cat = catalog_of(&[&p]);
        p.lock(&cat, &tree(27), "r2").unwrap();
        assert_eq!(p.revision("r1").unwrap().superseded_by.as_deref(), Some("r2"));
        assert_eq!(p.current_ipn(), "S00012B");
        assert_eq!(p.all_ipns(), ["S00012A", "S00012B"]);
    }

    #[test]
    fn ipn_08_a_revision_in_a_new_year_keeps_the_number_and_category() {
        let (mut p, _) = create(&scheme(), &tree(27), 12, new(Kind::Designed), "p1".into(), "r1".into()).unwrap();
        p.lock(&catalog_of(&[&p]), &tree(27), "r1").unwrap();
        let (t28, ids) = tree(27).copy_for_year(28, {
            let mut i = 0;
            move || {
                i += 1;
                format!("n{i}")
            }
        });
        // It stays filed where it was (27LAV) unless moved.
        let b = p.start_revision(&scheme(), &t28, None, "r2".into()).unwrap();
        assert_eq!(b.ipn, "S00012B");
        assert_eq!(p.filed(), Some((27, "AV")));
        let (mut q, _) = create(&scheme(), &tree(27), 13, new(Kind::Designed), "q".into(), "r1".into()).unwrap();
        q.lock(&catalog_of(&[&q]), &tree(27), "r1").unwrap();
        q.start_revision(&scheme(), &t28, Some(&ids["ST"]), "r2".into()).unwrap();
        assert_eq!(q.filed(), Some((28, ids["ST"].as_str())));
    }

    #[test]
    fn part_18_lock_needs_locked_children() {
        let (mut child, _) = create(&scheme(), &tree(27), 1, new(Kind::Designed), "c".into(), "cr".into()).unwrap();
        let (mut parent, _) = create(&scheme(), &tree(27), 2, new(Kind::Designed), "p".into(), "pr".into()).unwrap();
        parent.revisions[0].bom.push(BomLine {
            id: "l1".into(),
            child_part_id: "c".into(),
            child_revision_id: Some("cr".into()),
            qty: Qty::whole(2),
            ref_des: String::new(),
            notes: String::new(),
            substitutes: vec![],
            blank: None,
            used_up: false,
            split: None,
        });
        let cat = catalog_of(&[&child, &parent]);
        assert!(
            matches!(parent.lock(&cat, &tree(27), "pr"), Err(PartError::Blocked(b)) if b == vec![LockBlocker::ChildNotLocked("c".into())])
        );
        child.lock(&catalog_of(&[&child]), &tree(27), "cr").unwrap();
        parent.lock(&catalog_of(&[&child, &parent]), &tree(27), "pr").unwrap();
    }

    #[test]
    fn part_14_abandoned_drafts() {
        let (mut p, _) = create(&scheme(), &tree(27), 12, new(Kind::Designed), "p1".into(), "r1".into()).unwrap();
        p.set_draft_inactive("r1", true).unwrap();
        assert_eq!(p.lock(&catalog_of(&[&p]), &tree(27), "r1").unwrap_err(), PartError::InactiveDraft);
        p.set_draft_inactive("r1", false).unwrap();
        p.lock(&catalog_of(&[&p]), &tree(27), "r1").unwrap();
        assert_eq!(p.set_draft_inactive("r1", true).unwrap_err(), PartError::NotADraft);
    }

    #[test]
    fn part_20_void_needs_the_ipn_and_a_reason() {
        let (mut p, _) = create(&scheme(), &tree(27), 12, new(Kind::Designed), "p1".into(), "r1".into()).unwrap();
        assert_eq!(p.void("S00013A", "dup", "u", 1).unwrap_err(), PartError::WrongIpn);
        assert_eq!(p.void("s00012a", "  ", "u", 1).unwrap_err(), PartError::NoReason);
        p.void("s00012a", "made by mistake", "u", 1).unwrap();
        assert_eq!(p.check_field("notes", None, false).unwrap_err(), PartError::Void);
        assert_eq!(p.void("S00012A", "again", "u", 2).unwrap_err(), PartError::Void);
    }

    #[test]
    fn ipn_09_moving_category_keeps_the_number() {
        let mut n = new(Kind::Catalogue);
        n.tracking = Tracking::None;
        let (mut p, _) = create(&scheme(), &tree(27), 7, n, "p".into(), "r".into()).unwrap();
        assert_eq!(p.move_to(&tree(27), "AV").unwrap_err(), PartError::AlreadyCurrent);
        assert_eq!(p.move_to(&tree(27), "L").unwrap_err(), PartError::Ipn(IpnError::NotALeaf));
        assert_eq!(p.move_to(&tree(27), "ST").unwrap(), Some(Placed { year: 27, category_id: "AV".into() }));
        assert_eq!((p.current_ipn(), p.filed()), ("C00007", Some((27, "ST"))));
        let (t28, ids) = tree(27).copy_for_year(28, {
            let mut i = 0;
            move || {
                i += 1;
                format!("n{i}")
            }
        });
        p.move_to(&t28, &ids["ST"]).unwrap();
        assert_eq!(p.all_ipns(), ["C00007"]);
    }

    #[test]
    fn part_15_16_field_rules() {
        let mut n = new(Kind::Catalogue);
        n.tracking = Tracking::None;
        let (cat_part, _) = create(&scheme(), &tree(27), 7, n, "p".into(), "r".into()).unwrap();
        assert_eq!(cat_part.check_field("description", None, false), Ok(FieldScope::Revision));
        assert!(matches!(cat_part.check_field("bom", None, false), Err(PartError::NotForKind(..))));
        assert_eq!(cat_part.check_field("tracking", None, true).unwrap_err(), PartError::TrackingHasStock);
        assert_eq!(cat_part.check_field("mpn", None, false), Ok(FieldScope::Part));
        assert!(matches!(cat_part.check_field("color", None, false), Err(PartError::UnknownField(_))));
        let (designed, _) = create(&scheme(), &tree(27), 8, new(Kind::Designed), "d".into(), "dr".into()).unwrap();
        assert!(matches!(designed.check_field("mpn", None, false), Err(PartError::NotForKind(..))));
        assert_eq!(designed.check_field("description", None, false).unwrap_err(), PartError::UnknownRevision);
    }

    #[test]
    fn part_16_22_field_edits_and_history_values() {
        use serde_json::json;
        let (mut p, _) = create(&scheme(), &tree(27), 12, new(Kind::Designed), "p1".into(), "r1".into()).unwrap();
        assert_eq!(p.apply_field("name", None, json!("  Flight computer v2 "), false).unwrap(), json!("Flight computer"));
        assert_eq!(p.name, "Flight computer v2");
        assert_eq!(p.apply_field("est_price", None, json!("12.5"), false).unwrap(), json!(null));
        assert_eq!(p.est_price, Some(Qty::parse("12.5").unwrap()));
        assert!(matches!(p.apply_field("est_price", None, json!("-1"), false), Err(PartError::BadValue(_))));
        assert_eq!(p.apply_field("est_price", None, json!(""), false).unwrap(), json!("12.5"));
        p.apply_field("description", Some("r1"), json!("Two **CAN** buses"), false).unwrap();
        p.apply_field("design_mass", Some("r1"), json!("41.2"), false).unwrap();
        p.apply_field("parameters", Some("r1"), json!([{ "name": "Voltage", "value": "12", "unit": "V" }]), false).unwrap();
        assert_eq!(p.revisions[0].parameters[0].name, "Voltage");
        assert!(matches!(p.apply_field("bom", Some("r1"), json!([]), false), Err(PartError::BadValue(_))));
        assert!(matches!(p.apply_field("source", None, json!("steal"), false), Err(PartError::BadValue(_))));
        p.lock(&catalog_of(&[&p]), &tree(27), "r1").unwrap();
        // Locked: revision fields frozen, part fields still editable (PART-15/16).
        assert_eq!(p.apply_field("description", Some("r1"), json!("x"), false).unwrap_err(), PartError::Locked("A".into()));
        p.apply_field("notes", None, json!("Keep dry"), false).unwrap();
        p.apply_field("lead_days", None, json!("14"), false).unwrap();
    }

    /// PART-02, RAW-15: designed and catalog parts are counted, a recipe is a liquid, and raw
    /// material is pieces of a shape or a liquid.
    #[test]
    fn part_02_each_kind_has_its_form() {
        use serde_json::json;
        let bad = |r: Result<(Part, u32), PartError>| matches!(r, Err(PartError::BadValue(_)));
        let mut n = new(Kind::Designed);
        n.form = Form::Length;
        assert!(bad(create(&scheme(), &tree(27), 1, n.clone(), "p".into(), "r".into())));
        n.is_mix = true;
        n.tracking = Tracking::None;
        assert!(bad(create(&scheme(), &tree(27), 1, n.clone(), "p".into(), "r".into())), "a recipe isn't measured in meters");
        n.form = Form::Liquid;
        let (mut mix, _) = create(&scheme(), &tree(27), 1, n, "p".into(), "r".into()).unwrap();
        assert!(matches!(mix.apply_field("form", Some("r"), json!("count"), false), Err(PartError::BadValue(_))));
        let (mut d, _) = create(&scheme(), &tree(27), 2, new(Kind::Designed), "q".into(), "r".into()).unwrap();
        assert!(matches!(d.apply_field("form", Some("r"), json!("area"), false), Err(PartError::BadValue(_))));
        d.apply_field("form", Some("r"), json!("count"), false).unwrap();

        let mut c = new(Kind::Catalogue);
        c.tracking = Tracking::None;
        for f in [Form::Length, Form::Area, Form::Liquid] {
            c.form = f;
            assert!(bad(create(&scheme(), &tree(27), 3, c.clone(), "c".into(), "r".into())), "catalog {f:?}");
        }
        c.form = Form::Count;
        let (mut cat, _) = create(&scheme(), &tree(27), 3, c, "c".into(), "r".into()).unwrap();
        assert!(matches!(cat.apply_field("form", None, json!("liquid"), false), Err(PartError::BadValue(_))));

        // A liquid raw material: no shape, measured by mass, lot-tracked.
        let mut l = new(Kind::Raw);
        l.form = Form::Count;
        assert!(bad(create(&scheme(), &tree(27), 4, l.clone(), "l".into(), "r".into())), "no shape and not a liquid");
        l.form = Form::Liquid;
        l.tracking = Tracking::None;
        let (resin, _) = create(&scheme(), &tree(27), 4, l.clone(), "l".into(), "r".into()).unwrap();
        assert_eq!((resin.form, resin.tracking, resin.shape, resin.is_pieces()), (Form::Liquid, Tracking::Lot, None, false));
        assert_eq!(resin.current_ipn(), "M00004");
        // RAW-17: or 3D printer filament, also by mass; its form is fixed, and only a raw material
        // without a shape can be filament. It's untracked unless it's flight-critical, then a lot
        // per spool, changeable until it has stock.
        l.form = Form::Filament;
        let (mut pla, _) = create(&scheme(), &tree(27), 5, l.clone(), "f".into(), "r".into()).unwrap();
        assert_eq!((pla.form, pla.tracking, pla.shape, pla.is_pieces()), (Form::Filament, Tracking::None, None, false));
        assert!(matches!(pla.apply_field("form", None, json!("liquid"), false), Err(PartError::BadValue(_))));
        assert!(!pla.has_containers() && resin.has_containers());
        pla.apply_field("tracking", None, json!("lot"), false).unwrap();
        assert!(pla.has_containers(), "flight-critical filament comes a lot per spool");
        assert_eq!(pla.check_field("tracking", None, true).unwrap_err(), PartError::TrackingHasStock);
        assert!(pla.apply_field("tracking", None, json!("serial"), false).is_err());
        assert!(resin.clone().apply_field("tracking", None, json!("none"), false).is_err(), "a liquid is always a lot per container");
        let mut cf = l.clone();
        cf.tracking = Tracking::Serial;
        assert!(bad(create(&scheme(), &tree(27), 9, cf.clone(), "f".into(), "r".into())));
        cf.tracking = Tracking::Lot;
        cf.tare = Some(Qty::whole(240));
        let (cf, _) = create(&scheme(), &tree(27), 9, cf, "f".into(), "r".into()).unwrap();
        assert_eq!((cf.tracking, cf.tare), (Tracking::Lot, Some(Qty::whole(240))));
        let mut bar = new(Kind::Raw);
        bar.shape = Some(Shape::Round);
        bar.form = Form::Filament;
        let (bar, _) = create(&scheme(), &tree(27), 6, bar, "b".into(), "r".into()).unwrap();
        assert_eq!(bar.form, Form::Count, "a shape fixes the form");
        let mut cat = new(Kind::Catalogue);
        cat.form = Form::Filament;
        assert!(bad(create(&scheme(), &tree(27), 7, cat, "c".into(), "r".into())), "filament is a raw material");
    }

    /// RAW-18: a container's empty weight is set on liquids and flight-critical filament only.
    #[test]
    fn raw_18_empty_weight_only_for_containers() {
        use serde_json::json;
        let bad = |r: Result<(Part, u32), PartError>| matches!(r, Err(PartError::BadValue(_)));
        let mut l = new(Kind::Raw);
        l.form = Form::Liquid;
        l.tare = Some(Qty::whole(180));
        let (mut resin, _) = create(&scheme(), &tree(27), 4, l.clone(), "l".into(), "r".into()).unwrap();
        assert_eq!(resin.tare, Some(Qty::whole(180)));
        assert_eq!(resin.apply_field("tare", None, json!("250.5"), true).unwrap(), json!("180"));
        assert!(resin.apply_field("tare", None, json!("-1"), true).is_err());
        assert_eq!(resin.apply_field("tare", None, json!(""), true).unwrap(), json!("250.5"));
        assert_eq!(resin.tare, None);
        l.form = Form::Filament;
        l.tracking = Tracking::None;
        assert!(bad(create(&scheme(), &tree(27), 5, l.clone(), "f".into(), "r".into())), "untracked filament has no tare");
        l.tare = None;
        let (mut pla, _) = create(&scheme(), &tree(27), 5, l, "f".into(), "r".into()).unwrap();
        assert!(pla.apply_field("tare", None, json!("200"), false).is_err());
        let mut cat = new(Kind::Catalogue);
        cat.tracking = Tracking::None;
        let (mut cat, _) = create(&scheme(), &tree(27), 6, cat, "c".into(), "r".into()).unwrap();
        assert!(cat.apply_field("tare", None, json!("5"), false).is_err());
    }

    #[test]
    fn part_08_09_suppliers_and_alternates() {
        use serde_json::json;
        let mut n = new(Kind::Catalogue);
        n.tracking = Tracking::None;
        let (mut p, _) = create(&scheme(), &tree(27), 7, n, "p".into(), "r".into()).unwrap();
        p.apply_field("alternates", None, json!([{ "manufacturer": "West System", "mpn": "105" }]), false).unwrap();
        let listing = json!([{
            "id": "s1", "supplier": "McMaster", "url": "https://example.test/rivets", "pack_amount": "200", "pack_unit": "ea",
            "price_breaks": [{ "qty": "1", "usd": "18.40" }, { "qty": "10", "usd": "15" }], "preferred": true
        }]);
        p.apply_field("suppliers", None, listing, false).unwrap();
        assert_eq!(p.suppliers[0].currency, "USD");
        assert_eq!(p.listing_price(), Some(Qty::parse("18.4").unwrap()));
        // PART-11: $18.40 per pack of 200 is $0.092 each, unless a price is set by hand.
        assert_eq!(p.unit_price(), Some((Qty::parse("0.092").unwrap(), PriceSource::Supplier)));
        p.apply_field("est_price", None, json!("0.1"), false).unwrap();
        assert_eq!(p.unit_price(), Some((Qty::parse("0.1").unwrap(), PriceSource::Manual)));
        p.apply_field("est_price", None, json!(null), false).unwrap();
        // A pack size in a unit the form can't use is refused.
        let wrong = json!([{ "id": "s2", "supplier": "X", "pack_amount": "2", "pack_unit": "m" }]);
        assert!(matches!(p.apply_field("suppliers", None, wrong, false), Err(PartError::BadValue(_))));
        let two_preferred = json!([
            { "id": "a", "supplier": "A", "pack_amount": "1", "pack_unit": "ea", "preferred": true },
            { "id": "b", "supplier": "B", "pack_amount": "1", "pack_unit": "ea", "preferred": true }
        ]);
        assert!(matches!(p.apply_field("suppliers", None, two_preferred, false), Err(PartError::BadValue(_))));
        let js = json!([{ "id": "c", "supplier": "C", "url": "javascript:alert(1)", "pack_amount": "1", "pack_unit": "ea" }]);
        assert!(matches!(p.apply_field("suppliers", None, js, false), Err(PartError::BadValue(_))));
    }
}
