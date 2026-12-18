//! Stock items and stock operations (§24, STK-02..10).
//!
//! The Workspace DO keeps a [`StockState`] and applies operations through [`apply_batch`], which
//! is all-or-nothing: a batch that would take any item below zero, or break any other rule,
//! changes nothing (STK-06, MAKE-08).

use super::qty::Qty;
use super::raw::{share_of, Blank, CutAt, Size};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const MAX_REASON_CHARS: usize = 2_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tracking {
    Serial,
    Lot,
    None,
}

/// STK-04. `Consumed` = used up in something (gone); `Installed` = inside a serial item
/// (removable).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Ok,
    Damaged,
    Scrapped,
    Consumed,
    Installed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StockItem {
    pub id: String,
    pub part_id: String,
    /// Locked revision, for designed parts (STK-02).
    pub revision_id: Option<String>,
    pub tracking: Tracking,
    pub qty: Qty,
    /// `None` while installed or consumed.
    pub location_id: Option<String>,
    pub status: Status,
    pub serial: Option<String>,
    pub lot: Option<String>,
    pub installed_in: Option<String>,
    /// USD per canonical unit (STK-08).
    pub unit_price: Option<Qty>,
    /// ISO date `YYYY-MM-DD`.
    pub expiry: Option<String>,
    pub supplier_lot: Option<String>,
    /// The run that made this item (MAKE-10) and the mix batch it came from (MAKE-09).
    pub made_by_run: Option<String>,
    pub batch_id: Option<String>,
    /// Measured mass in grams (serial items, STK-02).
    #[serde(default)]
    pub mass: Option<Qty>,
    #[serde(default)]
    pub supplier: Option<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub photos: Vec<String>,
    /// When it was added (server ms), for "oldest first" picking (MAKE-07).
    #[serde(default)]
    pub created_ms: u64,
    /// RAW-02: raw material: the size of each of its (identical) pieces.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<Size>,
    /// RAW-06: an offcut's number within its lot (`LT3-1` is lot `LT3`, piece 1).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub piece: Option<u32>,
    /// RAW-12: where a raw-material piece is filed (its part's category, unless re-filed), and
    /// whether it's kept for parts filed there. Offcuts keep their piece's. Pieces from before
    /// have none: they count as filed with their part, not reserved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filed: Option<PieceFiling>,
    /// STK-17: a name of its own ("Fin stock"), shown beside its code. Offcuts keep it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// RAW-18: a container's empty weight in grams (a liquid's, or a flight-critical filament
    /// spool's), so it can be counted by weighing it whole. Stock split off it has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tare: Option<Qty>,
}

/// RAW-18: what's in a container that weighs `gross` (g) on the scale, with its empty weight.
pub fn net_of(gross: Qty, tare: Option<Qty>) -> Result<Qty, StockError> {
    let tare = tare.ok_or(StockError::NoTare)?;
    gross.checked_sub(tare).filter(|q| !q.is_negative()).ok_or(StockError::BelowTare { gross, tare })
}

/// RAW-12: a category in one year's tree, and whether only parts filed in it (or under it) may
/// use the piece.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PieceFiling {
    pub year: u8,
    pub category_id: String,
    #[serde(default)]
    pub reserved: bool,
}

/// RAW-12: whether a piece filed at `piece` (category codes, top first) is kept from every one
/// of `users` (the categories of the parts that would use it). A part filed in the piece's
/// category, or under it, may use it; one filed above it or beside it may not.
pub fn reserved_from(piece: &[String], users: &[Vec<String>]) -> bool {
    !users.iter().any(|u| u.starts_with(piece))
}

pub const MAX_ITEM_NOTES: usize = 10_000;
/// STK-17: a stock item's own name.
pub const MAX_ITEM_NAME: usize = 100;

impl StockItem {
    /// What it's called on labels and lists: its serial, or its lot and piece (`LT3-1`).
    pub fn code(&self) -> Option<String> {
        self.serial.clone().or_else(|| {
            self.lot.as_ref().map(|l| match self.piece {
                Some(n) => format!("{l}-{n}"),
                None => l.clone(),
            })
        })
    }

    /// STK-02: edit an item's descriptive fields (not its quantity, place or status, which only
    /// change through operations). Returns the old value for the ledger.
    pub fn apply_field(&mut self, field: &str, value: serde_json::Value) -> Result<serde_json::Value, StockError> {
        use serde_json::{to_value, Value};
        let text = |v: &Value, max: usize| -> Result<Option<String>, StockError> {
            match v {
                Value::Null => Ok(None),
                Value::String(s) if s.trim().is_empty() => Ok(None),
                Value::String(s) if s.chars().count() <= max => Ok(Some(s.trim().to_string())),
                _ => Err(StockError::BadField(field.to_string())),
            }
        };
        let old = match field {
            "name" => {
                let v = text(&value, MAX_ITEM_NAME)?;
                to_value(std::mem::replace(&mut self.name, v))
            }
            "notes" => {
                let v = text(&value, MAX_ITEM_NOTES)?.unwrap_or_default();
                to_value(std::mem::replace(&mut self.notes, v))
            }
            "supplier" => {
                let v = text(&value, 200)?;
                to_value(std::mem::replace(&mut self.supplier, v))
            }
            "supplier_lot" => {
                let v = text(&value, 200)?;
                to_value(std::mem::replace(&mut self.supplier_lot, v))
            }
            "expiry" => {
                let v = text(&value, 10)?;
                if v.as_deref().is_some_and(|d| !is_iso_date(d)) {
                    return Err(StockError::BadField(field.into()));
                }
                to_value(std::mem::replace(&mut self.expiry, v))
            }
            "mass" => {
                let v = match text(&value, 40)? {
                    None => None,
                    Some(s) => Some(Qty::parse(&s).filter(|q| q.is_positive()).ok_or_else(|| StockError::BadField(field.into()))?),
                };
                to_value(std::mem::replace(&mut self.mass, v))
            }
            "unit_price" => {
                let v = match text(&value, 40)? {
                    None => None,
                    Some(s) => Some(Qty::parse(&s).filter(|q| !q.is_negative()).ok_or_else(|| StockError::BadField(field.into()))?),
                };
                to_value(std::mem::replace(&mut self.unit_price, v))
            }
            // RAW-12: raw-material pieces only, and always somewhere (the category is checked
            // against the tree by the caller).
            // RAW-12/15: raw material is filed: its pieces, or a liquid's lots (added filed).
            "filed" if self.size.is_some() || self.filed.is_some() => {
                let v: PieceFiling = serde_json::from_value(value).map_err(|_| StockError::BadField(field.into()))?;
                if v.category_id.is_empty() || v.category_id.len() > 100 {
                    return Err(StockError::BadField(field.into()));
                }
                to_value(self.filed.replace(v))
            }
            "photos" => {
                let v: Vec<String> = serde_json::from_value(value).map_err(|_| StockError::BadField(field.into()))?;
                super::part::check_photos(&v).map_err(|_| StockError::BadField(field.into()))?;
                to_value(std::mem::replace(&mut self.photos, v))
            }
            // RAW-18: grams, 0 or more (the caller checks the item is a container).
            "tare" => {
                let v = match text(&value, 40)? {
                    None => None,
                    Some(s) => Some(Qty::parse(&s).filter(|q| !q.is_negative()).ok_or_else(|| StockError::BadField(field.into()))?),
                };
                to_value(std::mem::replace(&mut self.tare, v))
            }
            _ => return Err(StockError::BadField(field.to_string())),
        };
        old.map_err(|_| StockError::BadField(field.to_string()))
    }
}

/// `YYYY-MM-DD` with a real month and day.
pub fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let num = |r: std::ops::Range<usize>| s.get(r).filter(|x| x.bytes().all(|c| c.is_ascii_digit())).and_then(|x| x.parse::<u32>().ok());
    match (num(0..4), num(5..7), num(8..10)) {
        (Some(y), Some(m), Some(d)) => {
            let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
            let days = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
            (1..=12).contains(&m) && d >= 1 && d <= days[m as usize - 1]
        }
        _ => false,
    }
}

/// What a use-up went into, for reverse traces (TRC-03).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "id", rename_all = "snake_case")]
pub enum UsedFor {
    Run(String),
    Batch(String),
    Item(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum StockOp {
    /// STK-08. The item is created whole; for untracked parts use `AddTo` on an existing item.
    Add {
        item: Box<StockItem>,
    },
    /// Add more to an untracked item (STK-03 merge). `unit_price` is the item's new
    /// (quantity-weighted) price, when the added stock had one.
    AddTo {
        item_id: String,
        qty: Qty,
        #[serde(default)]
        unit_price: Option<Qty>,
    },
    /// Move all of an item, or split off `qty` into `new_item_id` at the destination.
    Move {
        item_id: String,
        to_location_id: String,
        qty: Option<Qty>,
        new_item_id: Option<String>,
    },
    /// Move untracked quantity from one item into another of the same part (merge at a location).
    Transfer {
        from_item_id: String,
        to_item_id: String,
        qty: Qty,
    },
    /// Count correction (STK-05). Not for serial items: mark them scrapped instead.
    Adjust {
        item_id: String,
        qty: Qty,
        reason: String,
    },
    Split {
        item_id: String,
        new_item_id: String,
        qty: Qty,
    },
    SetStatus {
        item_id: String,
        status: Status,
        reason: Option<String>,
    },
    /// Use up stock. Outside a run a reason is required (STK-05); inside one, `used_for` names it.
    UseUp {
        item_id: String,
        qty: Qty,
        reason: Option<String>,
        used_for: Option<UsedFor>,
    },
    /// MAKE-13: stock taken for a run that was canceled goes back: what was used of an item is
    /// added back to it, and an item used up is back in stock at `location_id`.
    Return {
        item_id: String,
        qty: Qty,
        location_id: String,
        run_id: String,
    },
    Install {
        item_id: String,
        parent_id: String,
    },
    Uninstall {
        item_id: String,
        to_location_id: String,
    },
    /// RAW-05/06: cut a blank from one piece of a raw-material item, `at` a place `Size::cuts`
    /// offers (the first, when not given), with the part's `kerf`. What's left stays the item when
    /// it was the only piece; otherwise it becomes `offcut_id`, piece `piece` of the lot. With
    /// `scrap_rest` what's left is thrown away. Reasons and `used_for` as `UseUp`.
    Cut {
        item_id: String,
        blank: Blank,
        #[serde(default)]
        at: Option<CutAt>,
        kerf: Qty,
        #[serde(default)]
        offcut_id: Option<String>,
        #[serde(default)]
        piece: Option<u32>,
        #[serde(default)]
        scrap_rest: bool,
        reason: Option<String>,
        used_for: Option<UsedFor>,
        /// RAW-14: the piece cut off is kept, as a new piece of the lot, instead of used.
        /// Left out when there's none, so a cut is written as it was before RAW-14.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        kept: Option<NewPiece>,
    },
    /// STK-18: the item is another revision of its part, which it's interchangeable with (the
    /// caller checks the revision is the part's, and locked). A reason is required.
    SetRevision {
        item_id: String,
        revision_id: String,
        reason: String,
    },
}

/// A new piece of a lot (LT3-2), made by a cut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NewPiece {
    pub id: String,
    pub piece: Option<u32>,
}

impl StockOp {
    pub fn name(&self) -> &'static str {
        match self {
            StockOp::Add { .. } => "add",
            StockOp::AddTo { .. } => "add_to",
            StockOp::Move { .. } => "move",
            StockOp::Transfer { .. } => "transfer",
            StockOp::Adjust { .. } => "adjust",
            StockOp::Split { .. } => "split",
            StockOp::SetStatus { .. } => "set_status",
            StockOp::UseUp { .. } => "use_up",
            StockOp::Return { .. } => "return",
            StockOp::Install { .. } => "install",
            StockOp::Uninstall { .. } => "uninstall",
            StockOp::Cut { .. } => "cut",
            StockOp::SetRevision { .. } => "set_revision",
        }
    }

    /// Stock item ids this op touches (for history views, STK-12).
    pub fn item_ids(&self) -> Vec<&str> {
        match self {
            StockOp::Add { item } => vec![item.id.as_str()],
            StockOp::AddTo { item_id, .. }
            | StockOp::Adjust { item_id, .. }
            | StockOp::SetStatus { item_id, .. }
            | StockOp::SetRevision { item_id, .. }
            | StockOp::UseUp { item_id, .. }
            | StockOp::Return { item_id, .. }
            | StockOp::Uninstall { item_id, .. } => vec![item_id],
            StockOp::Move { item_id, new_item_id, .. } => std::iter::once(item_id.as_str()).chain(new_item_id.as_deref()).collect(),
            StockOp::Transfer { from_item_id, to_item_id, .. } => vec![from_item_id, to_item_id],
            StockOp::Split { item_id, new_item_id, .. } => vec![item_id, new_item_id],
            StockOp::Install { item_id, parent_id } => vec![item_id, parent_id],
            StockOp::Cut { item_id, offcut_id, kept, .. } => {
                std::iter::once(item_id.as_str()).chain(offcut_id.as_deref()).chain(kept.as_ref().map(|k| k.id.as_str())).collect()
            }
        }
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum StockError {
    #[error("no stock item {0}")]
    NoItem(String),
    #[error("stock item {0} already exists")]
    DuplicateItem(String),
    #[error("not enough stock in {item}: {have} available, {need} needed")]
    Short { item: String, have: Qty, need: Qty },
    #[error("quantities must be more than zero")]
    NotPositive,
    #[error("a serial item is always exactly one")]
    SerialQty,
    #[error("serial items need a serial number and lot items need a lot")]
    MissingIdentity,
    #[error("this can't be done to an item that is {0:?}")]
    WrongStatus(Status),
    #[error("choose another revision of a designed part")]
    SameRevision,
    #[error("only untracked items can be merged")]
    NotUntracked,
    #[error("those items are different parts")]
    DifferentParts,
    #[error("only serial items can be installed or hold installed parts")]
    NotSerial,
    #[error("an item can't be installed inside itself")]
    InstallCycle,
    #[error("a reason is required (1–{MAX_REASON_CHARS} characters)")]
    NeedReason,
    #[error("can't change status to {0:?} here")]
    BadStatusChange(Status),
    #[error("a count must be a whole number")]
    NotWhole,
    #[error("moving part of an item needs an id for the new item")]
    MissingNewId,
    #[error("can't set {0} to that")]
    BadField(String),
    #[error("{0}")]
    Raw(String),
    #[error("only raw material is cut")]
    NotRaw,
    #[error("set this container's empty weight first, to count it by weighing it")]
    NoTare,
    #[error("the scale reads {gross} g, less than the empty container ({tare} g)")]
    BelowTare { gross: Qty, tare: Qty },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StockState {
    pub items: BTreeMap<String, StockItem>,
}

fn reason_ok(r: Option<&str>) -> bool {
    r.is_some_and(|r| {
        let n = r.trim().chars().count();
        (1..=MAX_REASON_CHARS).contains(&n)
    })
}

impl StockState {
    pub fn get(&self, id: &str) -> Result<&StockItem, StockError> {
        self.items.get(id).ok_or_else(|| StockError::NoItem(id.to_string()))
    }

    fn get_mut(&mut self, id: &str) -> Result<&mut StockItem, StockError> {
        self.items.get_mut(id).ok_or_else(|| StockError::NoItem(id.to_string()))
    }

    /// STK-07: OK, at a location (not installed or consumed).
    pub fn is_available(item: &StockItem) -> bool {
        item.status == Status::Ok && item.location_id.is_some() && item.installed_in.is_none()
    }

    /// Available quantity of a part (optionally a specific revision).
    pub fn available(&self, part_id: &str, revision_id: Option<&str>) -> Qty {
        self.items
            .values()
            .filter(|i| i.part_id == part_id && (revision_id.is_none() || i.revision_id.as_deref() == revision_id) && Self::is_available(i))
            .fold(Qty::ZERO, |a, i| a.checked_add(i.qty).unwrap_or(a))
    }

    /// Available quantity per (part, revision) over the items held, for usage history
    /// (STK-14): the difference before and after a batch is what it used or added.
    pub fn available_by_part(&self) -> BTreeMap<(String, Option<String>), Qty> {
        let mut out: BTreeMap<(String, Option<String>), Qty> = BTreeMap::new();
        for i in self.items.values().filter(|i| Self::is_available(i)) {
            let e = out.entry((i.part_id.clone(), i.revision_id.clone())).or_default();
            *e = e.checked_add(i.qty).unwrap_or(*e);
        }
        out
    }

    /// Items installed directly in `parent` (STK-10 contents tree is built from this).
    pub fn installed_in<'a>(&'a self, parent: &'a str) -> impl Iterator<Item = &'a StockItem> + 'a {
        self.items.values().filter(move |i| i.installed_in.as_deref() == Some(parent))
    }

    fn take(&mut self, id: &str, qty: Qty) -> Result<(), StockError> {
        if !qty.is_positive() {
            return Err(StockError::NotPositive);
        }
        let it = self.get_mut(id)?;
        if !Self::is_available(it) {
            return Err(StockError::WrongStatus(it.status));
        }
        let left = it.qty.checked_sub(qty).filter(|q| !q.is_negative()).ok_or(StockError::Short {
            item: id.to_string(),
            have: it.qty,
            need: qty,
        })?;
        it.qty = left;
        Ok(())
    }

    fn check_new(&self, item: &StockItem) -> Result<(), StockError> {
        if self.items.contains_key(&item.id) {
            return Err(StockError::DuplicateItem(item.id.clone()));
        }
        if !item.qty.is_positive() {
            return Err(StockError::NotPositive);
        }
        if item.size.is_some() && !item.qty.is_whole() {
            return Err(StockError::NotWhole);
        }
        match item.tracking {
            Tracking::Serial if item.qty != Qty::whole(1) => return Err(StockError::SerialQty),
            Tracking::Serial if item.serial.is_none() => return Err(StockError::MissingIdentity),
            Tracking::Lot if item.lot.is_none() => return Err(StockError::MissingIdentity),
            _ => {}
        }
        if item.status != Status::Ok || item.location_id.is_none() || item.installed_in.is_some() {
            return Err(StockError::WrongStatus(item.status));
        }
        Ok(())
    }

    /// RAW-02: raw pieces are counted whole.
    fn whole_pieces(&self, item_id: &str, qty: Option<&Qty>) -> Result<(), StockError> {
        match qty {
            Some(q) if self.get(item_id)?.size.is_some() && !q.is_whole() => Err(StockError::NotWhole),
            _ => Ok(()),
        }
    }

    /// Apply one operation. On error `self` may be partly changed: use [`apply_batch`].
    fn apply(&mut self, op: &StockOp) -> Result<(), StockError> {
        match op {
            StockOp::Move { item_id, qty, .. } => self.whole_pieces(item_id, qty.as_ref())?,
            StockOp::Adjust { item_id, qty, .. } | StockOp::Split { item_id, qty, .. } | StockOp::UseUp { item_id, qty, .. } => {
                self.whole_pieces(item_id, Some(qty))?
            }
            _ => {}
        }
        match op {
            StockOp::Add { item } => {
                self.check_new(item)?;
                self.items.insert(item.id.clone(), (**item).clone());
            }
            StockOp::AddTo { item_id, qty, unit_price } => {
                if !qty.is_positive() {
                    return Err(StockError::NotPositive);
                }
                let it = self.get_mut(item_id)?;
                if it.tracking != Tracking::None {
                    return Err(StockError::NotUntracked);
                }
                if !Self::is_available(it) {
                    return Err(StockError::WrongStatus(it.status));
                }
                it.qty = it.qty.checked_add(*qty).ok_or(StockError::NotPositive)?;
                if unit_price.is_some() {
                    it.unit_price = *unit_price;
                }
            }
            StockOp::Move { item_id, to_location_id, qty, new_item_id } => {
                let it = self.get(item_id)?;
                if !matches!(it.status, Status::Ok | Status::Damaged) || it.location_id.is_none() {
                    return Err(StockError::WrongStatus(it.status));
                }
                match (qty, new_item_id) {
                    (Some(q), new_id) if *q != it.qty => {
                        let new_id = new_id.as_ref().ok_or(StockError::MissingNewId)?;
                        if it.tracking == Tracking::Serial {
                            return Err(StockError::SerialQty);
                        }
                        if !q.is_positive() {
                            return Err(StockError::NotPositive);
                        }
                        let mut moved = it.clone();
                        // RAW-18: what's poured off isn't in the container.
                        moved.tare = None;
                        let left = it.qty.checked_sub(*q).filter(|l| l.is_positive()).ok_or(StockError::Short {
                            item: item_id.clone(),
                            have: it.qty,
                            need: *q,
                        })?;
                        if self.items.contains_key(new_id) {
                            return Err(StockError::DuplicateItem(new_id.clone()));
                        }
                        moved.id = new_id.clone();
                        moved.qty = *q;
                        moved.location_id = Some(to_location_id.clone());
                        self.get_mut(item_id)?.qty = left;
                        self.items.insert(new_id.clone(), moved);
                    }
                    _ => self.get_mut(item_id)?.location_id = Some(to_location_id.clone()),
                }
            }
            StockOp::Transfer { from_item_id, to_item_id, qty } => {
                let (a, b) = (self.get(from_item_id)?, self.get(to_item_id)?);
                if a.tracking != Tracking::None || b.tracking != Tracking::None {
                    return Err(StockError::NotUntracked);
                }
                if a.part_id != b.part_id || a.revision_id != b.revision_id {
                    return Err(StockError::DifferentParts);
                }
                if !Self::is_available(b) {
                    return Err(StockError::WrongStatus(b.status));
                }
                self.take(from_item_id, *qty)?;
                let b = self.get_mut(to_item_id)?;
                b.qty = b.qty.checked_add(*qty).ok_or(StockError::NotPositive)?;
            }
            StockOp::Adjust { item_id, qty, reason } => {
                if !reason_ok(Some(reason)) {
                    return Err(StockError::NeedReason);
                }
                if qty.is_negative() {
                    return Err(StockError::Short { item: item_id.clone(), have: Qty::ZERO, need: *qty });
                }
                let it = self.get_mut(item_id)?;
                if it.tracking == Tracking::Serial {
                    return Err(StockError::SerialQty);
                }
                if !matches!(it.status, Status::Ok | Status::Damaged) || it.location_id.is_none() {
                    return Err(StockError::WrongStatus(it.status));
                }
                it.qty = *qty;
            }
            StockOp::Split { item_id, new_item_id, qty } => {
                let it = self.get(item_id)?;
                if it.tracking == Tracking::Serial {
                    return Err(StockError::SerialQty);
                }
                if !matches!(it.status, Status::Ok | Status::Damaged) || it.location_id.is_none() {
                    return Err(StockError::WrongStatus(it.status));
                }
                if !qty.is_positive() {
                    return Err(StockError::NotPositive);
                }
                let left = it.qty.checked_sub(*qty).filter(|l| l.is_positive()).ok_or(StockError::Short {
                    item: item_id.clone(),
                    have: it.qty,
                    need: *qty,
                })?;
                if self.items.contains_key(new_item_id) {
                    return Err(StockError::DuplicateItem(new_item_id.clone()));
                }
                let mut part = it.clone();
                part.tare = None;
                part.id = new_item_id.clone();
                part.qty = *qty;
                self.get_mut(item_id)?.qty = left;
                self.items.insert(new_item_id.clone(), part);
            }
            StockOp::SetRevision { item_id, revision_id, reason } => {
                if !reason_ok(Some(reason)) {
                    return Err(StockError::NeedReason);
                }
                let it = self.get_mut(item_id)?;
                if !matches!(it.status, Status::Ok | Status::Damaged | Status::Installed) {
                    return Err(StockError::WrongStatus(it.status));
                }
                if it.revision_id.is_none() || it.revision_id.as_deref() == Some(revision_id) {
                    return Err(StockError::SameRevision);
                }
                it.revision_id = Some(revision_id.clone());
            }
            StockOp::SetStatus { item_id, status, reason } => {
                let it = self.get_mut(item_id)?;
                if !matches!(it.status, Status::Ok | Status::Damaged) || it.location_id.is_none() {
                    return Err(StockError::WrongStatus(it.status));
                }
                match status {
                    Status::Ok | Status::Damaged => {}
                    Status::Scrapped => {
                        if !reason_ok(reason.as_deref()) {
                            return Err(StockError::NeedReason);
                        }
                    }
                    other => return Err(StockError::BadStatusChange(*other)),
                }
                it.status = *status;
                if *status == Status::Scrapped {
                    it.location_id = None;
                }
            }
            StockOp::UseUp { item_id, qty, reason, used_for } => {
                if used_for.is_none() && !reason_ok(reason.as_deref()) {
                    return Err(StockError::NeedReason);
                }
                let tracking = self.get(item_id)?.tracking;
                if tracking == Tracking::Serial && *qty != Qty::whole(1) {
                    return Err(StockError::SerialQty);
                }
                self.take(item_id, *qty)?;
                let it = self.get_mut(item_id)?;
                if it.qty.is_zero() && tracking != Tracking::None {
                    it.status = Status::Consumed;
                    it.location_id = None;
                }
            }
            StockOp::Return { item_id, qty, location_id, .. } => {
                if !qty.is_positive() {
                    return Err(StockError::NotPositive);
                }
                let it = self.get_mut(item_id)?;
                match it.status {
                    Status::Ok | Status::Damaged => it.qty = it.qty.checked_add(*qty).ok_or(StockError::NotPositive)?,
                    Status::Consumed => {
                        it.qty = *qty;
                        it.status = Status::Ok;
                        it.location_id = Some(location_id.clone());
                    }
                    s => return Err(StockError::WrongStatus(s)),
                }
            }
            StockOp::Install { item_id, parent_id } => {
                if item_id == parent_id {
                    return Err(StockError::InstallCycle);
                }
                let parent = self.get(parent_id)?;
                if parent.tracking != Tracking::Serial {
                    return Err(StockError::NotSerial);
                }
                if matches!(parent.status, Status::Consumed | Status::Scrapped) {
                    return Err(StockError::WrongStatus(parent.status));
                }
                // The child must not be an ancestor of the parent.
                let mut cur = parent.installed_in.clone();
                while let Some(id) = cur {
                    if id == *item_id {
                        return Err(StockError::InstallCycle);
                    }
                    cur = self.get(&id)?.installed_in.clone();
                }
                let it = self.get_mut(item_id)?;
                if it.tracking != Tracking::Serial {
                    return Err(StockError::NotSerial);
                }
                if !Self::is_available(it) {
                    return Err(StockError::WrongStatus(it.status));
                }
                it.status = Status::Installed;
                it.installed_in = Some(parent_id.clone());
                it.location_id = None;
            }
            StockOp::Uninstall { item_id, to_location_id } => {
                let it = self.get_mut(item_id)?;
                if it.status != Status::Installed {
                    return Err(StockError::WrongStatus(it.status));
                }
                it.status = Status::Ok;
                it.installed_in = None;
                it.location_id = Some(to_location_id.clone());
            }
            StockOp::Cut { item_id, blank, at, kerf, offcut_id, piece, scrap_rest, reason, used_for, kept } => {
                // Nothing is used when the piece cut off is kept, so it needs no reason.
                if kept.is_none() && used_for.is_none() && !reason_ok(reason.as_deref()) {
                    return Err(StockError::NeedReason);
                }
                if kept.is_some() && used_for.is_some() {
                    return Err(StockError::Raw("a piece cut for a run is used, not kept".into()));
                }
                let it = self.get(item_id)?;
                let Some(size) = it.size.clone() else { return Err(StockError::NotRaw) };
                if !Self::is_available(it) {
                    return Err(StockError::WrongStatus(it.status));
                }
                let raw = |e: super::raw::RawError| StockError::Raw(e.to_string());
                let cut = match at {
                    Some(a) => size.cut(blank, a, *kerf).map_err(raw)?,
                    None => {
                        size.cuts(blank, *kerf).into_iter().next().ok_or(StockError::Raw(super::raw::RawError::DoesNotFit.to_string()))?
                    }
                };
                let rest = cut.rest.clone().filter(|_| !scrap_rest);
                let price = it.unit_price.map(|p| share_of(p, cut.rest_share));
                let alone = it.qty == Qty::whole(1);
                // RAW-14: the piece cut off, kept: a new piece of the lot with its share of the price.
                let keep = kept.as_ref().map(|k| {
                    let mut p = it.clone();
                    p.id = k.id.clone();
                    p.qty = Qty::whole(1);
                    p.size = Some(cut.used.clone());
                    p.piece = k.piece;
                    p.unit_price = it.unit_price.map(|u| share_of(u, cut.used_share));
                    p
                });
                if let Some(k) = &keep {
                    if self.items.contains_key(&k.id) {
                        return Err(StockError::DuplicateItem(k.id.clone()));
                    }
                }
                match (alone, rest) {
                    // Only one piece and nothing left beside the one kept: it's the same piece, trimmed.
                    (true, None) if keep.is_some() => {
                        let k = keep.as_ref().expect("checked");
                        let it = self.get_mut(item_id)?;
                        it.size = k.size.clone();
                        it.unit_price = k.unit_price;
                        return Ok(());
                    }
                    (true, Some(r)) => {
                        let it = self.get_mut(item_id)?;
                        it.size = Some(r);
                        it.unit_price = price;
                    }
                    (true, None) => {
                        let it = self.get_mut(item_id)?;
                        it.qty = Qty::ZERO;
                        it.status = Status::Consumed;
                        it.location_id = None;
                    }
                    (false, rest) => {
                        self.take(item_id, Qty::whole(1))?;
                        if let Some(r) = rest {
                            let new_id = offcut_id.as_ref().ok_or(StockError::MissingNewId)?;
                            if self.items.contains_key(new_id) {
                                return Err(StockError::DuplicateItem(new_id.clone()));
                            }
                            let mut off = self.get(item_id)?.clone();
                            off.id = new_id.clone();
                            off.qty = Qty::whole(1);
                            off.size = Some(r);
                            off.piece = *piece;
                            off.unit_price = price;
                            self.items.insert(new_id.clone(), off);
                        }
                    }
                }
                if let Some(k) = keep {
                    self.items.insert(k.id.clone(), k);
                }
            }
        }
        Ok(())
    }
}

/// Apply operations atomically: the new state, or the index of the first failing op and why.
/// Nothing in `state` changes on failure (STK-06, MAKE-08).
pub fn apply_batch(state: &StockState, ops: &[StockOp]) -> Result<StockState, (usize, StockError)> {
    let mut next = state.clone();
    for (i, op) in ops.iter().enumerate() {
        next.apply(op).map_err(|e| (i, e))?;
    }
    Ok(next)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn q(s: &str) -> Qty {
        Qty::parse(s).unwrap()
    }

    pub fn item(id: &str, part: &str, tracking: Tracking, qty: &str) -> StockItem {
        StockItem {
            id: id.into(),
            part_id: part.into(),
            revision_id: None,
            tracking,
            qty: q(qty),
            location_id: Some("shop".into()),
            status: Status::Ok,
            serial: (tracking == Tracking::Serial).then(|| format!("SN-{id}")),
            lot: (tracking == Tracking::Lot).then(|| format!("L-{id}")),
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
            size: None,
            piece: None,
            filed: None,
            name: None,
            tare: None,
        }
    }

    #[test]
    fn raw_12_a_reserved_piece_is_for_its_category_and_under_it() {
        let p = |s: &str| s.split('/').map(String::from).collect::<Vec<_>>();
        let fins = p("M/ST/FN");
        assert!(!reserved_from(&fins, &[p("M/ST/FN")]), "filed there");
        assert!(!reserved_from(&fins, &[p("M/ST/FN/RT")]), "filed under it");
        assert!(reserved_from(&fins, &[p("M/ST")]), "the category above");
        assert!(reserved_from(&fins, &[p("M/ST/NC")]), "beside it");
        assert!(reserved_from(&fins, &[]), "nothing to use it for");
        assert!(!reserved_from(&fins, &[p("E/AV"), p("M/ST/FN")]), "one of a run's outputs is enough");
        // Only raw pieces are filed, and always somewhere.
        let mut it = item("a", "rod", Tracking::Lot, "1");
        let filed = serde_json::json!({ "year": 26, "category_id": "m-st-fn", "reserved": true });
        assert_eq!(it.apply_field("filed", filed.clone()), Err(StockError::BadField("filed".into())));
        it.size = Some(Size::Round { l: q("100"), d: q("25") });
        assert_eq!(it.apply_field("filed", filed), Ok(serde_json::Value::Null));
        assert!(it.filed.as_ref().is_some_and(|f| f.reserved));
        assert!(it.apply_field("filed", serde_json::Value::Null).is_err());
    }

    fn state(items: Vec<StockItem>) -> StockState {
        apply_batch(&StockState::default(), &items.into_iter().map(|item| StockOp::Add { item: Box::new(item) }).collect::<Vec<_>>())
            .unwrap()
    }

    fn use_up(id: &str, qty: &str) -> StockOp {
        StockOp::UseUp { item_id: id.into(), qty: q(qty), reason: Some("quick fix".into()), used_for: None }
    }

    #[test]
    fn stk_06_never_negative_and_atomic() {
        let s = state(vec![item("epoxy", "p-epoxy", Tracking::Lot, "500")]);
        let err = apply_batch(&s, &[use_up("epoxy", "300"), use_up("epoxy", "300")]).unwrap_err();
        assert_eq!(err.0, 1);
        assert!(matches!(err.1, StockError::Short { .. }));
        assert_eq!(s.get("epoxy").unwrap().qty, q("500"), "nothing applied");
        let ok = apply_batch(&s, &[use_up("epoxy", "300"), use_up("epoxy", "200")]).unwrap();
        let e = ok.get("epoxy").unwrap();
        assert_eq!((e.qty, e.status, e.location_id.as_deref()), (q("0"), Status::Consumed, None));
        assert!(apply_batch(&s, &[StockOp::Adjust { item_id: "epoxy".into(), qty: q("-1"), reason: "x".into() }]).is_err());
    }

    /// RAW-18: a container counted by weight is the scale's reading less its empty weight; what's
    /// split or moved off it is no longer in the container, so it has none.
    #[test]
    fn raw_18_weighing_a_container() {
        assert_eq!(net_of(q("1250.5"), Some(q("250"))).unwrap(), q("1000.5"));
        assert_eq!(net_of(q("250"), Some(q("250"))).unwrap(), Qty::ZERO);
        assert_eq!(net_of(q("1000"), None).unwrap_err(), StockError::NoTare);
        assert!(matches!(net_of(q("200"), Some(q("250"))), Err(StockError::BelowTare { .. })));
        let mut resin = item("r", "P", Tracking::Lot, "900");
        resin.lot = Some("LT4".into());
        resin.location_id = Some("L".into());
        resin.tare = Some(q("180"));
        assert_eq!(resin.apply_field("tare", serde_json::json!("200")).unwrap(), serde_json::json!("180"));
        assert!(resin.apply_field("tare", serde_json::json!("-5")).is_err());
        let s = StockState { items: [("r".to_string(), resin)].into() };
        let s = apply_batch(&s, &[StockOp::Split { item_id: "r".into(), new_item_id: "p".into(), qty: q("100") }]).unwrap();
        assert_eq!((s.items["r"].tare, s.items["p"].tare), (Some(q("200")), None));
    }

    #[test]
    fn stk_05_reasons_required_outside_runs() {
        let s = state(vec![item("m3", "p-m3", Tracking::None, "100")]);
        let no_reason = StockOp::UseUp { item_id: "m3".into(), qty: q("4"), reason: None, used_for: None };
        assert_eq!(apply_batch(&s, &[no_reason]).unwrap_err().1, StockError::NeedReason);
        let in_run = StockOp::UseUp { item_id: "m3".into(), qty: q("4"), reason: None, used_for: Some(UsedFor::Run("r1".into())) };
        let s2 = apply_batch(&s, &[in_run]).unwrap();
        assert_eq!(s2.get("m3").unwrap().qty, q("96"));
        let adj = StockOp::Adjust { item_id: "m3".into(), qty: q("90"), reason: "  ".into() };
        assert_eq!(apply_batch(&s, &[adj]).unwrap_err().1, StockError::NeedReason);
    }

    #[test]
    fn unit_06_partial_use_keeps_the_same_item() {
        let s = state(vec![item("bar", "p-bar", Tracking::Lot, "1")]);
        let s = apply_batch(&s, &[use_up("bar", "0.3")]).unwrap();
        let b = s.get("bar").unwrap();
        assert_eq!((b.qty, b.status), (q("0.7"), Status::Ok));
    }

    #[test]
    fn stk_03_identity_rules() {
        let mut two = item("s", "p", Tracking::Serial, "2");
        assert_eq!(
            apply_batch(&StockState::default(), &[StockOp::Add { item: Box::new(two.clone()) }]).unwrap_err().1,
            StockError::SerialQty
        );
        two.qty = q("1");
        two.serial = None;
        assert_eq!(
            apply_batch(&StockState::default(), &[StockOp::Add { item: Box::new(two) }]).unwrap_err().1,
            StockError::MissingIdentity
        );
        let s = state(vec![item("lot", "p", Tracking::Lot, "5")]);
        assert_eq!(
            apply_batch(&s, &[StockOp::AddTo { item_id: "lot".into(), qty: q("1"), unit_price: None }]).unwrap_err().1,
            StockError::NotUntracked
        );
    }

    #[test]
    fn stk_05_move_split_transfer() {
        let s =
            state(vec![item("a", "p", Tracking::None, "10"), item("b", "p", Tracking::None, "1"), item("lot", "q", Tracking::Lot, "8")]);
        let s = apply_batch(
            &s,
            &[
                StockOp::Move { item_id: "lot".into(), to_location_id: "bin2".into(), qty: Some(q("3")), new_item_id: Some("lot2".into()) },
                StockOp::Transfer { from_item_id: "a".into(), to_item_id: "b".into(), qty: q("4") },
                StockOp::Split { item_id: "a".into(), new_item_id: "a2".into(), qty: q("1") },
            ],
        )
        .unwrap();
        assert_eq!(s.get("lot").unwrap().qty, q("5"));
        let l2 = s.get("lot2").unwrap();
        assert_eq!((l2.qty, l2.location_id.as_deref(), l2.lot.as_deref()), (q("3"), Some("bin2"), Some("L-lot")));
        assert_eq!((s.get("a").unwrap().qty, s.get("b").unwrap().qty, s.get("a2").unwrap().qty), (q("5"), q("5"), q("1")));
        assert_eq!(s.available("p", None), q("11"));
    }

    #[test]
    fn stk_10_install_uninstall() {
        let s = state(vec![
            item("rocket", "p-rocket", Tracking::Serial, "1"),
            item("bay", "p-bay", Tracking::Serial, "1"),
            item("fc", "p-fc", Tracking::Serial, "1"),
        ]);
        let s = apply_batch(
            &s,
            &[
                StockOp::Install { item_id: "bay".into(), parent_id: "rocket".into() },
                StockOp::Install { item_id: "fc".into(), parent_id: "bay".into() },
            ],
        )
        .unwrap();
        assert_eq!(s.get("fc").unwrap().status, Status::Installed);
        assert_eq!(s.installed_in("rocket").map(|i| i.id.as_str()).collect::<Vec<_>>(), ["bay"]);
        assert_eq!(s.available("p-fc", None), Qty::ZERO, "installed isn't available (STK-07)");
        assert_eq!(
            apply_batch(&s, &[StockOp::Install { item_id: "fc".into(), parent_id: "fc".into() }]).unwrap_err().1,
            StockError::InstallCycle
        );
        let s = apply_batch(&s, &[StockOp::Uninstall { item_id: "fc".into(), to_location_id: "bench".into() }]).unwrap();
        let fc = s.get("fc").unwrap();
        assert_eq!((fc.status, fc.location_id.as_deref(), fc.installed_in.as_deref()), (Status::Ok, Some("bench"), None));
        let lot = state(vec![item("rocket", "p-rocket", Tracking::Serial, "1"), item("glue", "p-glue", Tracking::Lot, "5")]);
        assert_eq!(
            apply_batch(&lot, &[StockOp::Install { item_id: "glue".into(), parent_id: "rocket".into() }]).unwrap_err().1,
            StockError::NotSerial
        );
    }

    #[test]
    fn stk_10_install_cycle_through_ancestors() {
        let s = state(vec![item("a", "pa", Tracking::Serial, "1"), item("b", "pb", Tracking::Serial, "1")]);
        let s = apply_batch(&s, &[StockOp::Install { item_id: "b".into(), parent_id: "a".into() }]).unwrap();
        // a is not installed anywhere, but b is inside a: installing a into b must fail.
        assert_eq!(
            apply_batch(&s, &[StockOp::Install { item_id: "a".into(), parent_id: "b".into() }]).unwrap_err().1,
            StockError::InstallCycle
        );
    }

    #[test]
    fn stk_07_status_rules() {
        let s = state(vec![item("x", "p", Tracking::Lot, "2")]);
        let s = apply_batch(&s, &[StockOp::SetStatus { item_id: "x".into(), status: Status::Damaged, reason: None }]).unwrap();
        assert_eq!(s.available("p", None), Qty::ZERO);
        assert!(matches!(apply_batch(&s, &[use_up("x", "1")]).unwrap_err().1, StockError::WrongStatus(Status::Damaged)));
        assert_eq!(
            apply_batch(&s, &[StockOp::SetStatus { item_id: "x".into(), status: Status::Scrapped, reason: None }]).unwrap_err().1,
            StockError::NeedReason
        );
        let s = apply_batch(&s, &[StockOp::SetStatus { item_id: "x".into(), status: Status::Scrapped, reason: Some("cracked".into()) }])
            .unwrap();
        assert!(
            apply_batch(&s, &[StockOp::SetStatus { item_id: "x".into(), status: Status::Ok, reason: None }]).is_err(),
            "scrapped is final"
        );
        assert_eq!(
            apply_batch(&s, &[StockOp::SetStatus { item_id: "x".into(), status: Status::Installed, reason: None }]).unwrap_err().1,
            StockError::WrongStatus(Status::Scrapped)
        );
    }

    #[test]
    fn stk_02_item_fields() {
        let mut it = item("s", "p", Tracking::Serial, "1");
        assert_eq!(it.apply_field("mass", serde_json::json!("412.5")).unwrap(), serde_json::Value::Null);
        assert_eq!(it.mass, Some(q("412.5")));
        assert!(it.apply_field("mass", serde_json::json!("-1")).is_err());
        it.apply_field("expiry", serde_json::json!("2027-02-28")).unwrap();
        assert!(it.apply_field("expiry", serde_json::json!("2027-02-29")).is_err());
        assert!(it.apply_field("expiry", serde_json::json!("2028-02-29")).is_ok());
        it.apply_field("notes", serde_json::json!("  scuffed  ")).unwrap();
        assert_eq!(it.notes, "scuffed");
        assert!(it.apply_field("qty", serde_json::json!("5")).is_err(), "quantities change only through operations");
        assert!(it.apply_field("photos", serde_json::json!(["nope"])).is_err());
        // Old items without the newer fields still load.
        let old = r#"{"id":"x","part_id":"p","revision_id":null,"tracking":"none","qty":"1","location_id":"l","status":"ok","serial":null,"lot":null,"installed_in":null,"unit_price":null,"expiry":null,"supplier_lot":null,"made_by_run":null,"batch_id":null}"#;
        assert!(serde_json::from_str::<StockItem>(old).is_ok());
    }

    #[test]
    fn stk_14_available_by_part_tracks_use() {
        let s = state(vec![item("a", "p", Tracking::None, "10"), item("b", "p", Tracking::None, "5"), item("c", "r", Tracking::Lot, "2")]);
        let before = s.available_by_part();
        let after = apply_batch(&s, &[use_up("a", "3"), StockOp::SetStatus { item_id: "c".into(), status: Status::Damaged, reason: None }])
            .unwrap()
            .available_by_part();
        assert_eq!(before[&("p".to_string(), None)], q("15"));
        assert_eq!(after[&("p".to_string(), None)], q("12"));
        assert!(!after.contains_key(&("r".to_string(), None)), "damaged stock isn't available");
    }

    #[test]
    fn raw_06_cut_splits_an_offcut_or_resizes_the_only_piece() {
        let rod = |l: &str| Size::Round { l: q(l), d: q("25.4") };
        let mut bars = item("bars", "p-rod", Tracking::Lot, "3");
        bars.size = Some(rod("914.4"));
        bars.unit_price = Some(q("36"));
        let s = state(vec![bars]);
        let blank = Blank::Round { l: q("101.6"), d: q("25") };
        let cut = |item: &str, offcut: Option<&str>| StockOp::Cut {
            item_id: item.into(),
            blank: blank.clone(),
            at: None,
            kerf: q("3.175"),
            offcut_id: offcut.map(Into::into),
            piece: Some(1),
            scrap_rest: false,
            reason: None,
            used_for: Some(UsedFor::Run("r".into())),
            kept: None,
        };
        // One of three: the other two stay, the rest is LT…-1 with its share of the price.
        let s = apply_batch(&s, &[cut("bars", Some("off"))]).unwrap();
        assert_eq!(s.get("bars").unwrap().qty, q("2"));
        let off = s.get("off").unwrap();
        assert_eq!((off.qty, off.size.clone(), off.piece, off.unit_price), (q("1"), Some(rod("809.625")), Some(1), Some(q("31.875"))));
        assert_eq!(off.code().as_deref(), Some("L-bars-1"));
        assert_eq!(apply_batch(&s, &[cut("bars", None)]).unwrap_err().1, StockError::MissingNewId);
        // The only piece: it's the same item, shorter.
        let s = apply_batch(&s, &[cut("off", None)]).unwrap();
        assert_eq!(s.get("off").unwrap().size, Some(rod("704.85")));
        // Its rest scrapped: used up.
        let mut scrap = cut("off", None);
        if let StockOp::Cut { scrap_rest, .. } = &mut scrap {
            *scrap_rest = true;
        }
        let s = apply_batch(&s, &[scrap]).unwrap();
        assert_eq!(s.get("off").unwrap().status, Status::Consumed);
        // Pieces are whole; untracked parts aren't cut; outside a run a reason is needed.
        assert_eq!(apply_batch(&s, &[use_up("bars", "0.5")]).unwrap_err().1, StockError::NotWhole);
        let plain = state(vec![item("m3", "p-m3", Tracking::None, "100")]);
        assert_eq!(apply_batch(&plain, &[cut("m3", None)]).unwrap_err().1, StockError::NotRaw);
        let mut no_reason = cut("bars", Some("x"));
        if let StockOp::Cut { used_for, .. } = &mut no_reason {
            *used_for = None;
        }
        assert_eq!(apply_batch(&s, &[no_reason]).unwrap_err().1, StockError::NeedReason);
        let mut too_big = cut("bars", Some("y"));
        if let StockOp::Cut { blank, .. } = &mut too_big {
            *blank = Blank::Round { l: q("10"), d: q("30") };
        }
        assert!(matches!(apply_batch(&s, &[too_big]).unwrap_err().1, StockError::Raw(_)));
    }

    #[test]
    fn make_13_stock_taken_for_a_canceled_run_goes_back() {
        let s = state(vec![item("cells", "p-cell", Tracking::Lot, "10")]);
        let used = |q: &str| StockOp::UseUp {
            item_id: "cells".into(),
            qty: super::tests::q(q),
            reason: None,
            used_for: Some(UsedFor::Run("r".into())),
        };
        let back =
            |q: &str| StockOp::Return { item_id: "cells".into(), qty: super::tests::q(q), location_id: "bench".into(), run_id: "r".into() };
        // Some used: added back where it is.
        let s = apply_batch(&s, &[used("4")]).unwrap();
        let s2 = apply_batch(&s, &[back("4")]).unwrap();
        assert_eq!((s2.get("cells").unwrap().qty, s2.get("cells").unwrap().location_id.as_deref()), (q("10"), Some("shop")));
        // All used: back in stock, where it's put.
        let s = apply_batch(&s, &[used("6")]).unwrap();
        assert_eq!(s.get("cells").unwrap().status, Status::Consumed);
        let s = apply_batch(&s, &[back("6")]).unwrap();
        let it = s.get("cells").unwrap();
        assert_eq!((it.qty, it.status, it.location_id.as_deref()), (q("6"), Status::Ok, Some("bench")));
        // Never nothing; never into a scrapped item.
        assert_eq!(apply_batch(&s, &[back("0")]).unwrap_err().1, StockError::NotPositive);
        let scrapped =
            apply_batch(&s, &[StockOp::SetStatus { item_id: "cells".into(), status: Status::Scrapped, reason: Some("dropped".into()) }])
                .unwrap();
        assert_eq!(apply_batch(&scrapped, &[back("1")]).unwrap_err().1, StockError::WrongStatus(Status::Scrapped));
    }

    #[test]
    fn raw_14_a_cut_can_keep_both_pieces() {
        let rod = |l: &str| Size::Round { l: q(l), d: q("25.4") };
        let mut bars = item("bars", "p-rod", Tracking::Lot, "3");
        bars.size = Some(rod("1000"));
        bars.unit_price = Some(q("40"));
        let mut one = item("one", "p-rod", Tracking::Lot, "1");
        one.size = Some(rod("1000"));
        one.unit_price = Some(q("40"));
        let s = state(vec![bars, one]);
        let keep = |item: &str, offcut: Option<&str>, kept: &str, l: &str| StockOp::Cut {
            item_id: item.into(),
            blank: Blank::Round { l: q(l), d: q("25.4") },
            at: Some(CutAt::End),
            kerf: q("0"),
            offcut_id: offcut.map(Into::into),
            piece: offcut.map(|_| 1),
            scrap_rest: false,
            reason: None,
            used_for: None,
            kept: Some(NewPiece { id: kept.into(), piece: Some(2) }),
        };
        // One of three: the other two stay, and both halves are pieces of the lot, priced by length.
        let s = apply_batch(&s, &[keep("bars", Some("rest"), "kept", "250")]).unwrap();
        assert_eq!(s.get("bars").unwrap().qty, q("2"));
        let (rest, kept) = (s.get("rest").unwrap(), s.get("kept").unwrap());
        assert_eq!((rest.size.clone(), rest.piece, rest.unit_price), (Some(rod("750")), Some(1), Some(q("30"))));
        assert_eq!((kept.size.clone(), kept.piece, kept.unit_price, kept.status), (Some(rod("250")), Some(2), Some(q("10")), Status::Ok));
        // The only piece: it's what's left, and the one kept is new; no reason needed (nothing used).
        let s = apply_batch(&s, &[keep("one", None, "one-b", "400")]).unwrap();
        assert_eq!((s.get("one").unwrap().size.clone(), s.get("one").unwrap().unit_price), (Some(rod("600")), Some(q("24"))));
        assert_eq!(s.get("one-b").unwrap().size, Some(rod("400")));
        // Nothing left beside it: the same piece, trimmed, and nothing new.
        let s = apply_batch(&s, &[keep("one-b", None, "one-c", "400")]).unwrap();
        assert!(s.get("one-c").is_err());
        assert_eq!(s.get("one-b").unwrap().status, Status::Ok);
        // An id already taken is refused; a run's cut is used, never kept.
        assert_eq!(apply_batch(&s, &[keep("one", None, "kept", "10")]).unwrap_err().1, StockError::DuplicateItem("kept".into()));
        let mut run = keep("one", None, "new", "10");
        if let StockOp::Cut { used_for, .. } = &mut run {
            *used_for = Some(UsedFor::Run("r".into()));
        }
        assert!(matches!(apply_batch(&s, &[run]).unwrap_err().1, StockError::Raw(_)));
    }

    #[test]
    fn stk_18_set_revision_needs_a_reason_and_another_revision() {
        let mut tube = item("t", "p-tube", Tracking::Serial, "1");
        tube.serial = Some("SN1".into());
        tube.revision_id = Some("ra".into());
        let s = state(vec![tube, item("bolt", "p-bolt", Tracking::None, "5")]);
        let set = |id: &str, rev: &str, why: &str| StockOp::SetRevision { item_id: id.into(), revision_id: rev.into(), reason: why.into() };
        assert_eq!(apply_batch(&s, &[set("t", "rb", " ")]).unwrap_err().1, StockError::NeedReason);
        assert_eq!(apply_batch(&s, &[set("t", "ra", "same")]).unwrap_err().1, StockError::SameRevision);
        assert_eq!(apply_batch(&s, &[set("bolt", "rb", "same")]).unwrap_err().1, StockError::SameRevision);
        let after = apply_batch(&s, &[set("t", "rb", "only the drawing notes changed")]).unwrap();
        assert_eq!(after.get("t").unwrap().revision_id.as_deref(), Some("rb"));
    }
}
