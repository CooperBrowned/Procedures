//! Locations and stock in the Workspace DO (§24, STK-01..14, BOM-06).
//!
//! Every stock change goes through [`WorkspaceRoom::post`]: it loads only the items the
//! operations touch (PLAT-03), applies them with `procedures_core::inv::stock::apply_batch`
//! (all or nothing, never negative: STK-06), then writes the items, one hash-chained ledger
//! entry (STK-11), the derived history rows (STK-12) and usage rows (STK-14), with no `await`
//! in between, and tells everyone watching (STK-13).

use super::{fail, id, now, part_fail, reply, Caller, Settings, WorkspaceRoom};
use procedures_core::inv::bom::build_check;
use procedures_core::inv::ipn::Kind;
use procedures_core::inv::ledger::LedgerBody;
use procedures_core::inv::location::{self, Location, LocationError, ROOT_ID};
use procedures_core::inv::order::{natural_cmp, stock_cmp, StockKey, StockSort};
use procedures_core::inv::part::{Part, PartError};
use procedures_core::inv::qty::Qty;
use procedures_core::inv::raw::{Blank, CutAt, Size};
use procedures_core::inv::serials::{project, Projection, Series};
use procedures_core::inv::stock::{
    apply_batch, reserved_from, NewPiece, PieceFiling, Status, StockError, StockItem, StockOp, StockState, Tracking, UsedFor,
};
use procedures_core::inv::units::to_canonical;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

/// RAW-12: blanks that pieces reserved for other categories would give: in all, and per
/// category (its names, top first), most first.
pub(super) type ReservedElsewhere = (Qty, Vec<(Vec<String>, Qty)>);
use worker::*;

/// The root location's id.
pub(super) const ROOT: &str = ROOT_ID;
/// STK-14: the usage window for the projection.
const USAGE_WINDOW_MS: u64 = 90 * 86_400_000;
/// Items per list.
const ITEM_LIMIT: i64 = 500;
/// INV-06: how many items a sorted list reads before sorting and keeping the first
/// `ITEM_LIMIT`.
const SORT_READ_LIMIT: i64 = 5_000;
/// Serial items one Add can create.
const MAX_SERIALS_PER_ADD: i128 = 500;
/// RAW-15/17: containers added at once, each its own lot.
const MAX_CONTAINERS_PER_ADD: i128 = 100;

/// Exact division rounded to six places (prices per canonical unit).
fn div(a: Qty, b: Qty) -> Option<Qty> {
    a.as_ratio().checked_div(b.as_ratio())?.to_qty()
}

fn micro(q: Qty) -> i64 {
    q.micro().clamp(i64::MIN as i128, i64::MAX as i128) as i64
}

fn stock_fail(e: StockError, label: &dyn Fn(&str) -> String) -> Result<Response> {
    match e {
        StockError::Short { item, have, need } => {
            fail(409, format!("Not enough stock in {}: {have} available, {need} needed.", label(&item)))
        }
        StockError::NoItem(i) => fail(404, format!("No stock item {}", label(&i))),
        other => fail(400, other.to_string()),
    }
}

fn loc_fail(e: LocationError) -> Result<Response> {
    let status = match e {
        LocationError::Unknown => 404,
        LocationError::NotEmpty | LocationError::Root | LocationError::Inactive => 409,
        _ => 400,
    };
    fail(status, e.to_string())
}

#[derive(Deserialize)]
struct Json {
    json: String,
}

/// STK-08: what Add stock takes.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct AddBody {
    part_id: String,
    #[serde(default)]
    revision_id: Option<String>,
    /// Amount in `unit` (any unit the part accepts), or a count of packs of `listing_id`.
    #[serde(default)]
    qty: Option<String>,
    #[serde(default)]
    unit: String,
    #[serde(default)]
    listing_id: Option<String>,
    #[serde(default)]
    packs: Option<String>,
    /// Total paid, USD (→ unit price = total ÷ canonical quantity).
    #[serde(default)]
    total_paid: Option<String>,
    #[serde(default)]
    supplier: Option<String>,
    #[serde(default)]
    supplier_lot: Option<String>,
    #[serde(default)]
    expiry: Option<String>,
    location_id: String,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    photos: Vec<String>,
    /// RAW-02: raw material: the size of each piece (then `qty` counts pieces).
    #[serde(default)]
    size: Option<Size>,
    /// RAW-12: where the pieces are filed, when not with their part.
    #[serde(default)]
    filed: Option<PieceFiling>,
    /// STK-17: a name of its own.
    #[serde(default)]
    name: Option<String>,
    /// RAW-15/17: how many containers (a liquid's, or flight-critical filament spools), each
    /// holding `qty`, each its own lot. With packs, each pack is a container.
    #[serde(default)]
    containers: Option<String>,
    /// RAW-18: each container's empty weight, in `tare_unit` (grams when blank); the material's
    /// default when left out.
    #[serde(default)]
    tare: Option<String>,
    #[serde(default)]
    tare_unit: String,
}

impl AddBody {
    /// TRC-06: opening stock from an import row.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn import(
        part_id: String,
        qty: String,
        unit: String,
        total_paid: Option<String>,
        supplier: Option<String>,
        supplier_lot: Option<String>,
        expiry: Option<String>,
        location_id: String,
    ) -> Self {
        AddBody {
            part_id,
            revision_id: None,
            qty: Some(qty),
            unit,
            listing_id: None,
            packs: None,
            total_paid,
            supplier,
            supplier_lot,
            expiry,
            location_id,
            notes: String::new(),
            photos: vec![],
            size: None,
            filed: None,
            name: None,
            containers: None,
            tare: None,
            tare_unit: String::new(),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpBody {
    #[serde(default)]
    qty: Option<String>,
    #[serde(default)]
    unit: String,
    #[serde(default)]
    to_location_id: Option<String>,
    #[serde(default)]
    parent_id: Option<String>,
    #[serde(default)]
    status: Option<Status>,
    #[serde(default)]
    reason: Option<String>,
    /// RAW-05: what to cut, where, and whether what's left is scrap.
    #[serde(default)]
    blank: Option<Blank>,
    #[serde(default)]
    at: Option<CutAt>,
    #[serde(default)]
    scrap_rest: bool,
    /// RAW-14: keep the piece cut off (two pieces from one) instead of using it.
    #[serde(default)]
    keep: bool,
    /// RAW-18: a count given as the container's weight on the scale, in `gross_unit` (grams when
    /// blank); its empty weight is taken off.
    #[serde(default)]
    gross: Option<String>,
    #[serde(default)]
    gross_unit: String,
    /// STK-18: the revision the item is relabeled as.
    #[serde(default)]
    revision_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MoveMany {
    item_ids: Vec<String>,
    to_location_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LocationBody {
    #[serde(default)]
    parent_id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    inactive: Option<bool>,
    #[serde(default)]
    notes: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemField {
    field: String,
    value: Value,
}

/// One row of a history view (STK-12): an item's change in one ledger entry.
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct HistRow {
    seq: i64,
    item_id: String,
    part_id: String,
    loc_before: Option<String>,
    loc_after: Option<String>,
    ops: String,
    before_q: Option<String>,
    after_q: Option<String>,
    status: String,
    actor: String,
    ms: i64,
    run_id: Option<String>,
    note: Option<String>,
    #[serde(default)]
    size_b: Option<String>,
    #[serde(default)]
    size_a: Option<String>,
}

/// The outcome of a posting.
pub(super) struct Posted {
    pub items: Vec<StockItem>,
    pub seq: u64,
}

/// INV-06: the positions of `items` in `sort` order (`paths`: each item's location path).
fn sort_order(items: &[StockItem], paths: &[Vec<String>], sort: StockSort, parts: &BTreeMap<String, Option<(Part, u64)>>) -> Vec<usize> {
    let key = |n: usize| {
        let it = &items[n];
        StockKey {
            part: parts.get(&it.part_id).and_then(|x| x.as_ref()).map_or("", |(p, _)| p.name.as_str()),
            location: &paths[n],
            code: it.serial.as_deref().or(it.lot.as_deref()).unwrap_or(""),
            qty: it.qty,
            expiry: it.expiry.as_deref(),
            created_ms: it.created_ms,
            id: &it.id,
        }
    };
    let mut order: Vec<usize> = (0..items.len()).collect();
    order.sort_by(|&a, &b| stock_cmp(sort, &key(a), &key(b)));
    order
}

/// §24: the stock list's filters as a clause: part (`part`, or the one given), revision (`rev`),
/// location, status (in stock or installed unless asked) and a search.
fn stock_clause(url: &Url, part: Option<&str>) -> (String, Vec<SqlStorageValue>) {
    let query = |k: &str| url.query_pairs().find(|(n, _)| n == k).map(|(_, v)| v.into_owned()).filter(|v| !v.is_empty());
    let mut clause = String::from("1 = 1");
    let mut args: Vec<SqlStorageValue> = Vec::new();
    if let Some(p) = part.map(str::to_string).or_else(|| query("part")) {
        clause += " AND part_id = ?";
        args.push(p.into());
    }
    if let Some(r) = query("rev") {
        clause += " AND revision_id = ?";
        args.push(r.into());
    }
    if let Some(l) = query("location") {
        clause += " AND location_id = ?";
        args.push(l.into());
    }
    match query("status").as_deref() {
        Some("all") => {}
        Some(s) => {
            clause += " AND status = ?";
            args.push(s.into());
        }
        None => clause += " AND status IN ('ok', 'damaged', 'installed')",
    }
    if let Some(q) = query("q") {
        let like = format!("%{}%", q.trim().to_lowercase().replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
        // RAW-06: an offcut is found by its lot and piece, `lt3-1`.
        clause += " AND (lower(coalesce(serial, '')) LIKE ? ESCAPE '\\'
                     OR lower(coalesce(lot, '') || coalesce('-' || json_extract(json, '$.piece'), '')) LIKE ? ESCAPE '\\'
                     OR lower(coalesce(json_extract(json, '$.name'), '')) LIKE ? ESCAPE '\\'
                     OR part_id IN (SELECT id FROM parts WHERE search LIKE ? ESCAPE '\\'))";
        args.extend([like.clone().into(), like.clone().into(), like.clone().into(), like.into()]);
    }
    (clause, args)
}

impl WorkspaceRoom {
    pub(super) fn init_stock_schema(&self) -> Result<()> {
        let sql = self.sql();
        sql.exec(
            "CREATE TABLE IF NOT EXISTS locations (id TEXT PRIMARY KEY, parent_id TEXT, name TEXT NOT NULL, inactive INTEGER NOT NULL DEFAULT 0, json TEXT NOT NULL)",
            None,
        )?;
        sql.exec(
            "CREATE TABLE IF NOT EXISTS items (id TEXT PRIMARY KEY, part_id TEXT NOT NULL, revision_id TEXT, location_id TEXT, status TEXT NOT NULL,
               serial TEXT, lot TEXT, installed_in TEXT, qty INTEGER NOT NULL, expiry TEXT, created_ms INTEGER NOT NULL, json TEXT NOT NULL)",
            None,
        )?;
        sql.exec("CREATE INDEX IF NOT EXISTS items_part ON items(part_id, status)", None)?;
        sql.exec("CREATE INDEX IF NOT EXISTS items_location ON items(location_id)", None)?;
        sql.exec("CREATE INDEX IF NOT EXISTS items_parent ON items(installed_in)", None)?;
        sql.exec("CREATE INDEX IF NOT EXISTS items_lot ON items(lot)", None)?;
        // STK-12: derived from the ledger, one row per item per entry.
        sql.exec(
            "CREATE TABLE IF NOT EXISTS stock_hist (seq INTEGER NOT NULL, item_id TEXT NOT NULL, part_id TEXT NOT NULL, loc_before TEXT, loc_after TEXT,
               ops TEXT NOT NULL, before_q TEXT, after_q TEXT, status TEXT NOT NULL, actor TEXT NOT NULL, ms INTEGER NOT NULL, run_id TEXT, note TEXT,
               PRIMARY KEY (seq, item_id))",
            None,
        )?;
        sql.exec("CREATE INDEX IF NOT EXISTS stock_hist_item ON stock_hist(item_id, seq)", None)?;
        sql.exec("CREATE INDEX IF NOT EXISTS stock_hist_part ON stock_hist(part_id, seq)", None)?;
        // TRC-02/03: what a run used and made.
        sql.exec("CREATE INDEX IF NOT EXISTS stock_hist_run ON stock_hist(run_id)", None)?;
        sql.exec("CREATE INDEX IF NOT EXISTS stock_hist_loc_a ON stock_hist(loc_after, seq)", None)?;
        sql.exec("CREATE INDEX IF NOT EXISTS stock_hist_loc_b ON stock_hist(loc_before, seq)", None)?;
        // RAW-05: a raw piece's size before and after (JSON), when it changed.
        if sql.exec("SELECT size_b, size_a FROM stock_hist LIMIT 0", None).is_err() {
            sql.exec("ALTER TABLE stock_hist ADD COLUMN size_b TEXT", None)?;
            sql.exec("ALTER TABLE stock_hist ADD COLUMN size_a TEXT", None)?;
        }
        // STK-14: amounts used per part (positive), for the projection.
        sql.exec("CREATE TABLE IF NOT EXISTS usage (part_id TEXT NOT NULL, ms INTEGER NOT NULL, qty INTEGER NOT NULL)", None)?;
        sql.exec("CREATE INDEX IF NOT EXISTS usage_part ON usage(part_id, ms)", None)?;
        // STK-16: which revision, and whether it was a use or a stocktake (`count`). Rows from
        // before are filled in from the history they came with.
        if sql.exec("SELECT rev, kind FROM usage LIMIT 0", None).is_err() {
            sql.exec("ALTER TABLE usage ADD COLUMN rev TEXT", None)?;
            sql.exec("ALTER TABLE usage ADD COLUMN kind TEXT NOT NULL DEFAULT 'use'", None)?;
            sql.exec(
                "UPDATE usage SET
                   rev = (SELECT i.revision_id FROM stock_hist h JOIN items i ON i.id = h.item_id
                          WHERE h.part_id = usage.part_id AND h.ms = usage.ms LIMIT 1),
                   kind = CASE WHEN EXISTS (SELECT 1 FROM stock_hist h WHERE h.part_id = usage.part_id AND h.ms = usage.ms
                                            AND (',' || h.ops || ',') LIKE '%,adjust,%') THEN 'count' ELSE 'use' END",
                None,
            )?;
        }
        // STK-14: parts with a minimum quantity (derived from the part's JSON on save).
        sql.exec("CREATE TABLE IF NOT EXISTS minimums (part_id TEXT PRIMARY KEY, min INTEGER NOT NULL)", None)?;
        // STK-01: the root location every workspace starts with.
        let root = Location { id: ROOT_ID.into(), parent_id: None, name: "Storage".into(), inactive: false, notes: String::new() };
        sql.exec(
            "INSERT OR IGNORE INTO locations (id, parent_id, name, inactive, json) VALUES (?, NULL, ?, 0, ?)",
            vec![ROOT_ID.into(), root.name.as_str().into(), serde_json::to_string(&root)?.into()],
        )?;
        Ok(())
    }

    /// Keep the minimums index in step with a saved part (called from `save_part`).
    pub(super) fn save_minimum(&self, p: &Part) -> Result<()> {
        match p.min_qty {
            Some(m) if p.void.is_none() => self
                .sql()
                .exec("INSERT OR REPLACE INTO minimums (part_id, min) VALUES (?, ?)", vec![p.id.as_str().into(), micro(m).into()])?,
            _ => self.sql().exec("DELETE FROM minimums WHERE part_id = ?", vec![p.id.as_str().into()])?,
        };
        Ok(())
    }

    pub(super) fn part_has_stock(&self, part_id: &str) -> Result<bool> {
        #[derive(Deserialize)]
        struct N {
            n: i64,
        }
        let r: Vec<N> = self.sql().exec("SELECT COUNT(*) AS n FROM items WHERE part_id = ?", vec![part_id.into()])?.to_array()?;
        Ok(r.first().is_some_and(|n| n.n > 0))
    }

    pub(super) fn location_ids(&self) -> Result<BTreeSet<String>> {
        Ok(self.locations()?.into_iter().filter(|(_, l)| !l.inactive).map(|(k, _)| k).collect())
    }

    pub(super) fn location_path(&self, id: &str) -> Result<Vec<String>> {
        Ok(location::path(&self.locations()?, id))
    }

    pub(super) fn locations(&self) -> Result<BTreeMap<String, Location>> {
        let rows: Vec<Json> = self.sql().exec("SELECT json FROM locations", None)?.to_array()?;
        let mut out = BTreeMap::new();
        for r in rows {
            let l: Location = serde_json::from_str(&r.json)?;
            out.insert(l.id.clone(), l);
        }
        Ok(out)
    }

    fn save_location(&self, l: &Location) -> Result<()> {
        self.sql().exec(
            "INSERT OR REPLACE INTO locations (id, parent_id, name, inactive, json) VALUES (?, ?, ?, ?, ?)",
            vec![
                l.id.as_str().into(),
                l.parent_id.as_deref().map_or(SqlStorageValue::Null, |p| p.into()),
                l.name.as_str().into(),
                (l.inactive as i64).into(),
                serde_json::to_string(l)?.into(),
            ],
        )?;
        Ok(())
    }

    pub(super) fn load_item(&self, id: &str) -> Result<Option<StockItem>> {
        let rows: Vec<Json> = self.sql().exec("SELECT json FROM items WHERE id = ?", vec![id.into()])?.to_array()?;
        Ok(match rows.into_iter().next() {
            Some(r) => Some(serde_json::from_str(&r.json)?),
            None => None,
        })
    }

    pub(super) fn items_where(&self, clause: &str, args: Vec<SqlStorageValue>, limit: i64) -> Result<Vec<StockItem>> {
        let rows: Vec<Json> = self.sql().exec(&format!("SELECT json FROM items WHERE {clause} LIMIT {limit}"), args)?.to_array()?;
        rows.into_iter().map(|r| serde_json::from_str(&r.json).map_err(Into::into)).collect()
    }

    pub(super) fn save_item(&self, i: &StockItem) -> Result<()> {
        let status = serde_json::to_value(i.status)?.as_str().unwrap_or("ok").to_string();
        let opt = |v: &Option<String>| v.as_deref().map_or(SqlStorageValue::Null, SqlStorageValue::from);
        self.sql().exec(
            "INSERT OR REPLACE INTO items (id, part_id, revision_id, location_id, status, serial, lot, installed_in, qty, expiry, created_ms, json)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            vec![
                i.id.as_str().into(),
                i.part_id.as_str().into(),
                opt(&i.revision_id),
                opt(&i.location_id),
                status.into(),
                opt(&i.serial),
                opt(&i.lot),
                opt(&i.installed_in),
                micro(i.qty).into(),
                opt(&i.expiry),
                (i.created_ms as i64).into(),
                serde_json::to_string(i)?.into(),
            ],
        )?;
        Ok(())
    }

    /// STK-07: available quantity of a part (revision).
    pub(super) fn available(&self, part_id: &str, revision_id: Option<&str>) -> Result<Qty> {
        #[derive(Deserialize)]
        struct S {
            q: Option<i64>,
        }
        let (sql, args): (&str, Vec<SqlStorageValue>) = match revision_id {
            Some(r) => (
                "SELECT SUM(qty) AS q FROM items WHERE part_id = ? AND revision_id = ? AND status = 'ok' AND location_id IS NOT NULL AND installed_in IS NULL",
                vec![part_id.into(), r.into()],
            ),
            None => (
                "SELECT SUM(qty) AS q FROM items WHERE part_id = ? AND status = 'ok' AND location_id IS NOT NULL AND installed_in IS NULL",
                vec![part_id.into()],
            ),
        };
        let r: Vec<S> = self.sql().exec(sql, args)?.to_array()?;
        Ok(Qty::from_micro(r.first().and_then(|s| s.q).unwrap_or(0) as i128))
    }

    /// RAW-09: how many `blank`s the part's available pieces give, each cut with the part's kerf,
    /// and (RAW-10) how many of those are from pieces already the blank's size.
    /// RAW-12: a piece reserved for another category doesn't count for parts filed at `users`.
    pub(super) fn blanks_available(&self, part_id: &str, blank: &Blank, users: &[Vec<String>]) -> Result<(Qty, Qty)> {
        let Some((p, _)) = self.load_part(part_id)? else { return Ok((Qty::ZERO, Qty::ZERO)) };
        let kerf = p.kerf_mm();
        let items = self.items_where(
            "part_id = ? AND status = 'ok' AND location_id IS NOT NULL AND installed_in IS NULL",
            vec![part_id.into()],
            5_000,
        )?;
        let (mut all, mut preferred) = (0i128, 0i128);
        for it in &items {
            let Some(size) = it.size.as_ref() else { continue };
            if self.kept_from(it, users)? {
                continue;
            }
            let n = size.yield_of(blank, kerf).0 as i128 * (it.qty.micro() / 1_000_000);
            all += n;
            if size.cuts_per_blank(blank) == Some(0) {
                preferred += n;
            }
        }
        let whole = |n: i128| Qty::from_micro(n.saturating_mul(1_000_000));
        Ok((whole(all), whole(preferred)))
    }

    /// RAW-12: how many `blank`s the pieces reserved away from `users` would give, in all and per
    /// category they're reserved for (names, top first), most first, for "Can we build it?".
    pub(super) fn blanks_reserved_elsewhere(&self, part_id: &str, blank: &Blank, users: &[Vec<String>]) -> Result<ReservedElsewhere> {
        let Some((p, _)) = self.load_part(part_id)? else { return Ok((Qty::ZERO, Vec::new())) };
        let kerf = p.kerf_mm();
        let items = self.items_where(
            "part_id = ? AND status = 'ok' AND location_id IS NOT NULL AND installed_in IS NULL",
            vec![part_id.into()],
            5_000,
        )?;
        let (mut n, mut cats) = (0i128, BTreeMap::<Vec<String>, i128>::new());
        for it in &items {
            let (Some(size), Some(f)) = (it.size.as_ref(), it.filed.as_ref()) else { continue };
            if !self.kept_from(it, users)? {
                continue;
            }
            let k = size.yield_of(blank, kerf).0 as i128 * (it.qty.micro() / 1_000_000);
            if k > 0 {
                n += k;
                *cats.entry(self.filing_names(f)?).or_default() += k;
            }
        }
        let whole = |n: i128| Qty::from_micro(n.saturating_mul(1_000_000));
        let mut cats: Vec<(Vec<String>, i128)> = cats.into_iter().collect();
        cats.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        Ok((whole(n), cats.into_iter().map(|(c, k)| (c, whole(k))).collect()))
    }

    /// What's available of a part, or with a blank, how many of it its pieces give and how many
    /// of those need no cut (RAW-09/10), for parts filed at `users` (RAW-12).
    pub(super) fn available_for(
        &self,
        part_id: &str,
        revision_id: Option<&str>,
        blank: Option<&Blank>,
        users: &[Vec<String>],
    ) -> Result<(Qty, Option<Qty>)> {
        match blank {
            Some(b) => self.blanks_available(part_id, b, users).map(|(a, p)| (a, Some(p))),
            None => self.available(part_id, revision_id).map(|a| (a, None)),
        }
    }

    /// RAW-12: a category's codes, top first, in its year's tree (None if it isn't there).
    pub(super) fn code_path(&self, year: u8, category_id: &str) -> Result<Option<Vec<String>>> {
        Ok(self.tree(year)?.and_then(|(t, _)| t.path(category_id).map(|p| p.iter().map(|c| c.code.clone()).collect())))
    }

    /// RAW-12: the codes of the category a part is filed in now.
    pub(super) fn part_path(&self, p: &Part) -> Result<Option<Vec<String>>> {
        match p.filed() {
            Some((year, c)) => self.code_path(year, c),
            None => Ok(None),
        }
    }

    /// RAW-12: the category paths of these parts, for `kept_from`.
    pub(super) fn paths_of<'a>(&self, parts: impl IntoIterator<Item = &'a Part>) -> Result<Vec<Vec<String>>> {
        let mut out = Vec::new();
        for p in parts {
            if let Some(v) = self.part_path(p)? {
                out.push(v);
            }
        }
        Ok(out)
    }

    /// RAW-12: whether a piece is reserved for a category none of `users` is filed in (or
    /// under). A piece filed in a category since removed from its tree is kept from no one.
    pub(super) fn kept_from(&self, it: &StockItem, users: &[Vec<String>]) -> Result<bool> {
        match &it.filed {
            Some(f) if f.reserved => Ok(self.code_path(f.year, &f.category_id)?.is_some_and(|p| reserved_from(&p, users))),
            _ => Ok(false),
        }
    }

    /// RAW-12: the category names a piece is filed under, top first.
    /// IPN-01: a piece's filing as it's written in its code: year and category codes, `27CAS`.
    pub(super) fn filing_code(&self, f: &PieceFiling) -> Result<Option<String>> {
        self.category_code(f.year, &f.category_id)
    }

    pub(super) fn filing_names(&self, f: &PieceFiling) -> Result<Vec<String>> {
        Ok(self
            .tree(f.year)?
            .and_then(|(t, _)| t.path(&f.category_id).map(|p| p.iter().map(|c| c.name.clone()).collect()))
            .unwrap_or_default())
    }

    /// RAW-12: the categories of a year's tree that pieces still in stock are filed in, and
    /// materials file new pieces in by default (RAW-13).
    pub(super) fn pieces_filed(&self, year: u8) -> Result<Vec<String>> {
        #[derive(Deserialize)]
        struct Row {
            c: Option<String>,
        }
        let rows: Vec<Row> = self
            .sql()
            .exec(
                "SELECT DISTINCT json_extract(json, '$.filed.category_id') AS c FROM items
                 WHERE json_extract(json, '$.filed.year') = ?1 AND status IN ('ok', 'damaged')
                 UNION SELECT json_extract(json, '$.piece_category.category_id') AS c FROM parts
                 WHERE kind = 'raw' AND void = 0 AND json_extract(json, '$.piece_category.year') = ?1",
                vec![(year as i64).into()],
            )?
            .to_array()?;
        Ok(rows.into_iter().filter_map(|r| r.c).collect())
    }

    fn check_filing(&self, f: &PieceFiling) -> std::result::Result<(), String> {
        match self.tree(f.year) {
            Ok(Some((t, _))) if t.get(&f.category_id).is_some() => Ok(()),
            _ => Err("no such category".into()),
        }
    }

    /// The items a batch touches, plus every item above an install target (cycle check).
    fn state_for(&self, ops: &[StockOp]) -> Result<StockState> {
        let mut st = StockState::default();
        let mut want: Vec<String> = ops.iter().flat_map(|o| o.item_ids().into_iter().map(String::from)).collect();
        while let Some(id) = want.pop() {
            if st.items.contains_key(&id) || st.items.len() > 5_000 {
                continue;
            }
            if let Some(it) = self.load_item(&id)? {
                if let Some(p) = &it.installed_in {
                    want.push(p.clone());
                }
                st.items.insert(id, it);
            }
        }
        Ok(st)
    }

    /// A readable name for an item in messages: "Part name SN4" / "Part name LT2".
    fn item_label(&self, st: &StockState, item_id: &str) -> String {
        let Some(it) = st.items.get(item_id) else { return item_id.to_string() };
        let name = self.load_part(&it.part_id).ok().flatten().map(|(p, _)| p.name).unwrap_or_default();
        match it.code() {
            Some(c) => format!("{name} {c}"),
            None => name,
        }
    }

    /// Apply `ops` atomically and record them. `Err` carries the refusal (nothing written).
    /// BOM-10: the run that fitted an item where it is now, when one did.
    fn fitted_by_run(&self, item_id: &str) -> Result<Option<String>> {
        #[derive(Deserialize)]
        struct R {
            run_id: Option<String>,
        }
        let last: Vec<R> = self
            .sql()
            .exec(
                &format!(
                    "SELECT run_id FROM stock_hist WHERE item_id = ? AND status = 'installed' AND {} ORDER BY seq DESC LIMIT 1",
                    super::exchange::ops_has("install")
                ),
                vec![item_id.into()],
            )?
            .to_array()?;
        Ok(last.into_iter().next().and_then(|r| r.run_id))
    }

    pub(super) fn post(
        &self,
        settings: &Settings,
        actor: &str,
        ops: Vec<StockOp>,
        run_id: Option<String>,
        note: Option<String>,
    ) -> Result<std::result::Result<Posted, Response>> {
        // Locations named by the ops must exist and be active.
        let locs = self.locations()?;
        for op in &ops {
            let to = match op {
                StockOp::Add { item } => item.location_id.as_deref(),
                StockOp::Move { to_location_id, .. } | StockOp::Uninstall { to_location_id, .. } => Some(to_location_id.as_str()),
                StockOp::Return { location_id, .. } => Some(location_id.as_str()),
                _ => None,
            };
            if let Some(l) = to {
                match locs.get(l) {
                    None => return Ok(Err(loc_fail(LocationError::Unknown)?)),
                    Some(x) if x.inactive => return Ok(Err(loc_fail(LocationError::Inactive)?)),
                    _ => {}
                }
            }
        }
        let before = self.state_for(&ops)?;
        let after = match apply_batch(&before, &ops) {
            Ok(s) => s,
            Err((_, e)) => {
                let label = |i: &str| self.item_label(&before, i);
                return Ok(Err(stock_fail(e, &label)?));
            }
        };
        let t = now();
        let mut changed: Vec<StockItem> = Vec::new();
        // In the order the operations name them (new serials come back SN1, SN2…).
        let mut order: Vec<&str> = Vec::new();
        for o in &ops {
            for i in o.item_ids() {
                if !order.contains(&i) {
                    order.push(i);
                }
            }
        }
        for iid in order {
            if let Some(it) = after.items.get(iid) {
                if before.items.get(iid) != Some(it) {
                    self.save_item(it)?;
                    changed.push(it.clone());
                }
            }
        }
        let entry =
            self.append(settings, actor, t, LedgerBody::StockBatch { ops: ops.clone(), run_id: run_id.clone(), note: note.clone() })?;
        for it in &changed {
            self.touched("item", &it.id, actor, t)?;
            let b = before.items.get(&it.id);
            let names: BTreeSet<&str> = ops.iter().filter(|o| o.item_ids().contains(&it.id.as_str())).map(|o| o.name()).collect();
            let status = serde_json::to_value(it.status)?.as_str().unwrap_or("ok").to_string();
            let opt = |v: Option<&String>| v.map_or(SqlStorageValue::Null, |s| s.as_str().into());
            // RAW-05/06: sizes when a cut changed them, or an offcut came from one.
            let size_b = b.and_then(|b| b.size.as_ref()).filter(|s| Some(*s) != it.size.as_ref()).map(serde_json::to_string).transpose()?;
            let size_a = it
                .size
                .as_ref()
                .filter(|_| size_b.is_some() || (b.is_none() && it.piece.is_some()))
                .map(serde_json::to_string)
                .transpose()?;
            self.sql().exec(
                "INSERT OR REPLACE INTO stock_hist (seq, item_id, part_id, loc_before, loc_after, ops, before_q, after_q, status, actor, ms, run_id, note, size_b, size_a)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
                vec![
                    (entry.seq as i64).into(),
                    it.id.as_str().into(),
                    it.part_id.as_str().into(),
                    opt(b.and_then(|b| b.location_id.as_ref())),
                    opt(it.location_id.as_ref()),
                    names.into_iter().collect::<Vec<_>>().join(",").into(),
                    b.map_or(SqlStorageValue::Null, |b| b.qty.to_string().into()),
                    it.qty.to_string().into(),
                    status.into(),
                    actor.into(),
                    (t as i64).into(),
                    opt(run_id.as_ref()),
                    opt(note.as_ref()),
                    opt(size_b.as_ref()),
                    opt(size_a.as_ref()),
                ],
            )?;
        }
        // STK-14/16: what this batch used, per part revision. A stocktake (a count correction)
        // is recorded whatever it found, more or less or the same, so it can steady the rate.
        let (a, b) = (before.available_by_part(), after.available_by_part());
        let mut per_rev: BTreeMap<(String, Option<String>), i128> = BTreeMap::new();
        for (k, q) in &a {
            let left = b.get(k).copied().unwrap_or_default();
            *per_rev.entry(k.clone()).or_default() += q.micro() - left.micro();
        }
        for (k, q) in &b {
            if !a.contains_key(k) {
                *per_rev.entry(k.clone()).or_default() -= q.micro();
            }
        }
        let is_count = ops.iter().any(|o| matches!(o, StockOp::Adjust { .. }));
        let is_use = ops
            .iter()
            .any(|o| matches!(o, StockOp::UseUp { .. } | StockOp::SetStatus { status: Status::Scrapped, .. } | StockOp::Install { .. }));
        if is_count {
            // A count that changed nothing has no row in `per_rev`: still a stocktake.
            for o in &ops {
                if let StockOp::Adjust { item_id, .. } = o {
                    if let Some(it) = before.items.get(item_id) {
                        per_rev.entry((it.part_id.clone(), it.revision_id.clone())).or_default();
                    }
                }
            }
        }
        if is_count || is_use {
            let kind = if is_count { "count" } else { "use" };
            for ((pid, rev), used) in per_rev.iter().filter(|(_, u)| is_count || **u > 0) {
                let used = i64::try_from(*used).unwrap_or(if *used > 0 { i64::MAX } else { i64::MIN });
                self.sql().exec(
                    "INSERT INTO usage (part_id, rev, ms, qty, kind) VALUES (?, ?, ?, ?, ?)",
                    vec![
                        pid.as_str().into(),
                        rev.as_deref().map_or(SqlStorageValue::Null, |r| r.into()),
                        (t as i64).into(),
                        used.into(),
                        kind.into(),
                    ],
                )?;
            }
        }
        let parts: BTreeSet<&str> = changed.iter().map(|i| i.part_id.as_str()).collect();
        self.broadcast(&json!({ "type": "stock", "parts": parts, "items": changed.iter().map(|i| &i.id).collect::<Vec<_>>() }).to_string());
        Ok(Ok(Posted { items: changed, seq: entry.seq }))
    }

    /// An item with what the UI shows next to it.
    pub(super) fn item_view(
        &self,
        it: &StockItem,
        locs: &BTreeMap<String, Location>,
        parts: &mut BTreeMap<String, Option<(Part, u64)>>,
    ) -> Result<Value> {
        if !parts.contains_key(&it.part_id) {
            parts.insert(it.part_id.clone(), self.load_part(&it.part_id)?);
        }
        let p = parts.get(&it.part_id).and_then(|x| x.as_ref());
        let rev = p.and_then(|(p, _)| it.revision_id.as_deref().and_then(|r| p.revision(r)));
        // RAW-04: a piece's mass from its size.
        let mass = it.size.as_ref().and_then(|s| p.and_then(|(p, _)| s.mass(p.factors.density, p.factors.areal_density)));
        let part = p.map(|(p, u)| self.sum(p, *u)).transpose()?;
        // IPN-01: where it's filed, as written after its number: a material's pieces have their
        // own filing (RAW-12); anything else is where its part is.
        let filed_code = match &it.filed {
            Some(f) => self.filing_code(f)?,
            None => part.as_ref().and_then(|s| s.category_code.clone()),
        };
        Ok(json!({
            "item": it,
            "code": it.code(),
            "piece_mass": mass,
            // STK-08: no price paid: what it's estimated at, per canonical unit (per piece).
            "est_price": if it.unit_price.is_none() { p.and_then(|(p, _)| p.estimated_price_of(it.size.as_ref())) } else { None },
            "part": part,
            "ipn": rev.map_or_else(|| p.map(|(p, _)| p.current_ipn().to_string()).unwrap_or_default(), |r| r.ipn.clone()),
            "letter": rev.map(|r| r.letter.clone()),
            "unit": p.map(|(p, _)| p.effective_form().0.canonical_unit()),
            "location": it.location_id.as_deref().map(|l| location::path(locs, l)),
            "available": StockState::is_available(it),
            // RAW-12: the category names it's filed under, top first.
            "filed_names": it.filed.as_ref().map(|f| self.filing_names(f)).transpose()?,
            "filed_code": filed_code,
        }))
    }

    /// INV-06: the items matching `clause` in `sort` order, the first `ITEM_LIMIT` of them, as
    /// views. SQL orders what it can; the rest sorts the newest `SORT_READ_LIMIT` matches here.
    fn stock_list(
        &self,
        clause: &str,
        mut args: Vec<SqlStorageValue>,
        sort: StockSort,
        user: &str,
        locs: &BTreeMap<String, Location>,
    ) -> Result<Vec<Value>> {
        let items = match sort.sql() {
            Some(order) => {
                if sort == StockSort::Mine {
                    args.push(user.into());
                }
                self.items_where(&format!("{clause} ORDER BY {order}"), args, ITEM_LIMIT)?
            }
            None => self.items_where(&format!("{clause} ORDER BY created_ms DESC"), args, SORT_READ_LIMIT)?,
        };
        self.sorted_views(&items, sort, locs)
    }

    /// INV-06: item views in `sort` order, the first `ITEM_LIMIT` of them.
    fn sorted_views(&self, items: &[StockItem], sort: StockSort, locs: &BTreeMap<String, Location>) -> Result<Vec<Value>> {
        let mut parts = BTreeMap::new();
        let views: Vec<Value> = items.iter().map(|i| self.item_view(i, locs, &mut parts)).collect::<Result<_>>()?;
        let paths: Vec<Vec<String>> =
            items.iter().map(|i| i.location_id.as_deref().map(|l| location::path(locs, l)).unwrap_or_default()).collect();
        let mut order = sort_order(items, &paths, sort, &parts);
        order.truncate(ITEM_LIMIT as usize);
        let mut views: Vec<Option<Value>> = views.into_iter().map(Some).collect();
        Ok(order.into_iter().filter_map(|n| views[n].take()).collect())
    }

    fn hist(&self, clause: &str, args: Vec<SqlStorageValue>, limit: i64) -> Result<Vec<HistRow>> {
        self.sql().exec(&format!("SELECT * FROM stock_hist WHERE {clause} ORDER BY seq DESC LIMIT {limit}"), args)?.to_array()
    }

    /// STK-12: history rows, with item and location names, filtered by op and user.
    fn hist_view(&self, rows: Vec<HistRow>, op: Option<&str>, user: Option<&str>) -> Result<Value> {
        let locs = self.locations()?;
        let mut names: BTreeMap<String, String> = BTreeMap::new();
        let mut out = Vec::new();
        for r in rows {
            if op.is_some_and(|o| !r.ops.split(',').any(|x| x == o)) || user.is_some_and(|u| r.actor != u) {
                continue;
            }
            if !names.contains_key(&r.part_id) {
                let n = self.load_part(&r.part_id)?.map(|(p, _)| format!("{} · {}", p.current_ipn(), p.name)).unwrap_or_default();
                names.insert(r.part_id.clone(), n);
            }
            let item = self.load_item(&r.item_id)?;
            out.push(json!({
                "row": r,
                "part": names[&r.part_id],
                "serial": item.as_ref().and_then(StockItem::code),
                "from": r.loc_before.as_deref().map(|l| location::path(&locs, l).join(" › ")),
                "to": r.loc_after.as_deref().map(|l| location::path(&locs, l).join(" › ")),
            }));
        }
        Ok(json!(out))
    }

    /// STK-10: what's installed in `id`, recursively.
    fn contents(
        &self,
        id: &str,
        depth: usize,
        locs: &BTreeMap<String, Location>,
        parts: &mut BTreeMap<String, Option<(Part, u64)>>,
    ) -> Result<Vec<Value>> {
        if depth > 16 {
            return Ok(vec![]);
        }
        let mut out = Vec::new();
        for c in self.items_where("installed_in = ?", vec![id.into()], ITEM_LIMIT)? {
            let mut v = self.item_view(&c, locs, parts)?;
            v["contents"] = json!(self.contents(&c.id, depth + 1, locs, parts)?);
            out.push(v);
        }
        Ok(out)
    }

    /// STK-14: when one part (every revision) reaches its minimum.
    fn projection(&self, part_id: &str, min: Qty, on_hand: Qty) -> Result<Value> {
        self.fit(part_id, None, min, on_hand)
    }

    /// STK-16: when one part revision runs out (`None`: every revision). Catalog parts have
    /// no revisions: `Some(None)`.
    pub(super) fn runout(&self, part_id: &str, rev: Option<Option<&str>>) -> Result<Value> {
        let on_hand = self.available(part_id, rev.flatten())?;
        self.fit(part_id, rev, Qty::ZERO, on_hand)
    }

    /// STK-14/16: the line through the last 90 days of uses and stocktakes, and what it rests on.
    fn fit(&self, part_id: &str, rev: Option<Option<&str>>, min: Qty, on_hand: Qty) -> Result<Value> {
        #[derive(Deserialize)]
        struct U {
            ms: i64,
            qty: i64,
            kind: String,
        }
        let since = now().saturating_sub(USAGE_WINDOW_MS) as i64;
        let mut args: Vec<SqlStorageValue> = vec![part_id.into(), since.into()];
        let mut clause = String::from("part_id = ? AND ms >= ?");
        if let Some(r) = rev {
            clause += " AND rev IS ?";
            args.push(r.map_or(SqlStorageValue::Null, |r| r.into()));
        }
        let rows: Vec<U> = self.sql().exec(&format!("SELECT ms, qty, kind FROM usage WHERE {clause} ORDER BY ms"), args)?.to_array()?;
        let counts = rows.iter().filter(|u| u.kind == "count").count();
        let uses: Vec<(u64, Qty)> = rows.iter().map(|u| (u.ms as u64, Qty::from_micro(u.qty as i128))).collect();
        let mut v = match project(&uses, now(), on_hand, min) {
            Projection::NotEnoughHistory => json!({ "kind": "not_enough_history" }),
            Projection::NotDecreasing => json!({ "kind": "not_decreasing" }),
            Projection::AlreadyBelow => json!({ "kind": "below" }),
            Projection::Days(d) => json!({ "kind": "days", "days": d, "date_ms": now() as f64 + d * 86_400_000.0 }),
        };
        v["uses"] = json!(rows.len() - counts);
        v["counts"] = json!(counts);
        v["since_ms"] = json!(rows.first().map(|u| u.ms));
        Ok(v)
    }

    /// STK-16: the stock list as one row per part revision, with its total, in `sort` order: a
    /// row sits where its first item would (largest quantity first: by the row's total).
    fn stock_groups(
        &self,
        clause: &str,
        mut args: Vec<SqlStorageValue>,
        sort: StockSort,
        user: &str,
        locs: &BTreeMap<String, Location>,
    ) -> Result<Vec<Value>> {
        let items = match sort.sql() {
            Some(order) => {
                if sort == StockSort::Mine {
                    args.push(user.into());
                }
                self.items_where(&format!("{clause} ORDER BY {order}"), args, SORT_READ_LIMIT)?
            }
            None => self.items_where(&format!("{clause} ORDER BY created_ms DESC"), args, SORT_READ_LIMIT)?,
        };
        let mut parts: BTreeMap<String, Option<(Part, u64)>> = BTreeMap::new();
        for it in &items {
            if !parts.contains_key(&it.part_id) {
                parts.insert(it.part_id.clone(), self.load_part(&it.part_id)?);
            }
        }
        let paths: Vec<Vec<String>> =
            items.iter().map(|i| i.location_id.as_deref().map(|l| location::path(locs, l)).unwrap_or_default()).collect();
        struct G<'a> {
            first: &'a StockItem,
            total: Qty,
            n: usize,
            codes: Vec<String>,
            places: BTreeSet<&'a [String]>,
            installed: usize,
            damaged: usize,
            expiry: Option<&'a str>,
        }
        let mut groups: Vec<G> = Vec::new();
        let mut index: BTreeMap<(&str, Option<&str>), usize> = BTreeMap::new();
        for n in sort_order(&items, &paths, sort, &parts) {
            let it = &items[n];
            let k = (it.part_id.as_str(), it.revision_id.as_deref());
            let g = match index.get(&k) {
                Some(&g) => &mut groups[g],
                None => {
                    index.insert(k, groups.len());
                    groups.push(G {
                        first: it,
                        total: Qty::ZERO,
                        n: 0,
                        codes: vec![],
                        places: BTreeSet::new(),
                        installed: 0,
                        damaged: 0,
                        expiry: None,
                    });
                    groups.last_mut().expect("just pushed")
                }
            };
            g.total = g.total.checked_add(it.qty).unwrap_or(g.total);
            g.n += 1;
            if let Some(c) = it.code() {
                g.codes.push(c);
            }
            if it.location_id.is_some() {
                g.places.insert(&paths[n]);
            }
            match it.status {
                Status::Installed => g.installed += 1,
                Status::Damaged => g.damaged += 1,
                _ => {}
            }
            if let Some(e) = it.expiry.as_deref() {
                if g.expiry.is_none_or(|x| e < x) {
                    g.expiry = Some(e);
                }
            }
        }
        if sort == StockSort::QtyDesc {
            groups.sort_by_key(|g| std::cmp::Reverse(g.total));
        }
        groups.truncate(ITEM_LIMIT as usize);
        let mut out = Vec::with_capacity(groups.len());
        for mut g in groups {
            let it = g.first;
            let p = parts.get(&it.part_id).and_then(|x| x.as_ref());
            let rev = p.and_then(|(p, _)| it.revision_id.as_deref().and_then(|r| p.revision(r)));
            g.codes.sort_by(|a, b| natural_cmp(a, b));
            let more = g.codes.len().saturating_sub(3);
            g.codes.truncate(3);
            out.push(json!({
                "part": p.map(|(p, u)| self.sum(p, *u)).transpose()?,
                "revision_id": it.revision_id,
                "letter": rev.map(|r| r.letter.clone()),
                "ipn": rev.map_or_else(|| p.map(|(p, _)| p.current_ipn().to_string()).unwrap_or_default(), |r| r.ipn.clone()),
                "unit": p.map(|(p, _)| p.effective_form().0.canonical_unit()),
                "tracking": it.tracking,
                "total": g.total,
                "items": g.n,
                "item_id": if g.n == 1 { Some(&it.id) } else { None },
                "codes": g.codes,
                "more_codes": more,
                "location": if g.places.len() == 1 { g.places.first().map(|p| p.to_vec()) } else { None },
                "places": g.places.len(),
                "installed": g.installed,
                "damaged": g.damaged,
                "expiry": g.expiry,
                // RAW-11: raw material's pieces change size, not number.
                "runout": if p.is_some_and(|(p, _)| p.is_pieces()) { Value::Null } else { self.runout(&it.part_id, Some(it.revision_id.as_deref()))? },
            }));
        }
        Ok(out)
    }

    /// Stock, locations, low stock and the build check. `None`: not a stock route.
    pub(super) async fn stock_route(
        &self,
        req: &mut Request,
        settings: &Settings,
        caller: &Caller,
        segs: &[&str],
        url: &Url,
    ) -> Result<Option<Response>> {
        let query = |k: &str| url.query_pairs().find(|(n, _)| n == k).map(|(_, v)| v.into_owned()).filter(|v| !v.is_empty());
        let method = req.method();
        let r = match (method, segs) {
            // ---- Locations (STK-01) -----------------------------------------------------------
            (Method::Get, ["locations"]) => {
                #[derive(Deserialize)]
                struct C {
                    location_id: String,
                    n: i64,
                }
                let counts: Vec<C> = self
                    .sql()
                    .exec("SELECT location_id, COUNT(*) AS n FROM items WHERE location_id IS NOT NULL GROUP BY location_id", None)?
                    .to_array()?;
                let counts: BTreeMap<String, i64> = counts.into_iter().map(|c| (c.location_id, c.n)).collect();
                let locs = self.locations()?;
                let list: Vec<Value> =
                    locs.values().map(|l| json!({ "location": l, "items": counts.get(&l.id).copied().unwrap_or(0) })).collect();
                reply(&json!({ "root": ROOT_ID, "locations": list }), 200)
            }
            (Method::Post, ["locations"]) => {
                let b: LocationBody = match req.json().await {
                    Ok(b) => b,
                    Err(e) => return Ok(Some(fail(400, format!("bad location: {e}"))?)),
                };
                let locs = self.locations()?;
                let parent = b.parent_id.unwrap_or_else(|| ROOT_ID.to_string());
                let name = match b.name.as_deref().map(location::check_name) {
                    Some(Ok(n)) => n,
                    Some(Err(e)) => return Ok(Some(loc_fail(e)?)),
                    None => return Ok(Some(loc_fail(LocationError::BadName)?)),
                };
                if let Err(e) = location::check_add(&locs, &parent) {
                    return Ok(Some(loc_fail(e)?));
                }
                let l = Location {
                    id: id()?,
                    parent_id: Some(parent),
                    name,
                    inactive: false,
                    notes: b.notes.unwrap_or_default().chars().take(2_000).collect(),
                };
                self.save_location(&l)?;
                self.append(
                    settings,
                    &caller.user_id,
                    now(),
                    LedgerBody::LocationChanged { location_id: l.id.clone(), old: Value::Null, new: json!(l) },
                )?;
                self.broadcast(&json!({ "type": "locations" }).to_string());
                reply(&json!({ "location": l }), 201)
            }
            (Method::Patch, ["locations", lid]) => {
                let b: LocationBody = match req.json().await {
                    Ok(b) => b,
                    Err(e) => return Ok(Some(fail(400, format!("bad location: {e}"))?)),
                };
                let locs = self.locations()?;
                let Some(old) = locs.get(*lid).cloned() else { return Ok(Some(loc_fail(LocationError::Unknown)?)) };
                let mut l = old.clone();
                if let Some(n) = b.name.as_deref() {
                    l.name = match location::check_name(n) {
                        Ok(n) => n,
                        Err(e) => return Ok(Some(loc_fail(e)?)),
                    };
                }
                if let Some(n) = b.notes {
                    l.notes = n.chars().take(2_000).collect();
                }
                if let Some(p) = b.parent_id.filter(|p| Some(p) != old.parent_id.as_ref()) {
                    if let Err(e) = location::check_move(&locs, lid, &p) {
                        return Ok(Some(loc_fail(e)?));
                    }
                    l.parent_id = Some(p);
                }
                if let Some(off) = b.inactive {
                    if off && old.parent_id.is_none() {
                        return Ok(Some(loc_fail(LocationError::Root)?));
                    }
                    if off {
                        let held = !self.items_where("location_id = ?", vec![(*lid).into()], 1)?.is_empty();
                        let kids = locs.values().any(|c| c.parent_id.as_deref() == Some(*lid) && !c.inactive);
                        if held || kids {
                            return Ok(Some(loc_fail(LocationError::NotEmpty)?));
                        }
                    }
                    l.inactive = off;
                }
                if l != old {
                    self.save_location(&l)?;
                    self.append(
                        settings,
                        &caller.user_id,
                        now(),
                        LedgerBody::LocationChanged { location_id: l.id.clone(), old: json!(old), new: json!(l) },
                    )?;
                    self.broadcast(&json!({ "type": "locations" }).to_string());
                }
                reply(&json!({ "location": l }), 200)
            }
            (Method::Get, ["locations", lid]) => {
                let locs = self.locations()?;
                let Some(l) = locs.get(*lid) else { return Ok(Some(loc_fail(LocationError::Unknown)?)) };
                let ids = if query("deep").is_some() { location::subtree(&locs, lid) } else { vec![lid.to_string()] };
                let ph = vec!["?"; ids.len().min(500)].join(",");
                // INV-06: by part name; with the places inside, by place first.
                let default = if ids.len() > 1 { StockSort::Location } else { StockSort::Part };
                let sort = query("sort").and_then(|s| StockSort::parse(&s)).unwrap_or(default);
                let views = self.stock_list(
                    &format!("location_id IN ({ph})"),
                    ids.iter().take(500).map(|s| s.as_str().into()).collect(),
                    sort,
                    &caller.user_id,
                    &locs,
                )?;
                let children: Vec<&Location> = locs.values().filter(|c| c.parent_id.as_deref() == Some(*lid)).collect();
                reply(&json!({ "location": l, "path": location::path(&locs, lid), "children": children, "items": views }), 200)
            }
            (Method::Get, ["locations", lid, "history"]) => {
                let rows = self.hist("loc_after = ? OR loc_before = ?", vec![(*lid).into(), (*lid).into()], 500)?;
                reply(&self.hist_view(rows, query("op").as_deref(), query("user").as_deref())?, 200)
            }

            // ---- Stock items (STK-02..12) -----------------------------------------------------
            (Method::Get, ["stock"]) => {
                let (clause, args) = stock_clause(url, None);
                // INV-06: what I changed most recently first, unless asked otherwise.
                let sort = query("sort").and_then(|s| StockSort::parse(&s)).unwrap_or(StockSort::Mine);
                let locs = self.locations()?;
                if query("group").is_some() {
                    // STK-16: one row per part revision.
                    return Ok(Some(reply(&self.stock_groups(&clause, args, sort, &caller.user_id, &locs)?, 200)?));
                }
                reply(&self.stock_list(&clause, args, sort, &caller.user_id, &locs)?, 200)
            }
            (Method::Post, ["stock"]) => {
                let b: AddBody = match req.json().await {
                    Ok(b) => b,
                    Err(e) => return Ok(Some(fail(400, format!("bad stock: {e}"))?)),
                };
                return Ok(Some(self.add_stock(settings, caller, b)?));
            }
            (Method::Post, ["stock", "move"]) => {
                // LBL-04 scan-to-move: several whole items to one location.
                let b: MoveMany = match req.json().await {
                    Ok(b) => b,
                    Err(e) => return Ok(Some(fail(400, format!("bad move: {e}"))?)),
                };
                if b.item_ids.is_empty() || b.item_ids.len() > 200 {
                    return Ok(Some(fail(400, "move 1–200 items at a time")?));
                }
                let ops = b
                    .item_ids
                    .iter()
                    .map(|i| StockOp::Move { item_id: i.clone(), to_location_id: b.to_location_id.clone(), qty: None, new_item_id: None })
                    .collect();
                match self.post(settings, &caller.user_id, ops, None, None)? {
                    Ok(p) => reply(&json!({ "items": p.items }), 200),
                    Err(r) => Ok(r),
                }
            }
            (Method::Get, ["stock", iid]) => {
                let Some(it) = self.load_item(iid)? else { return Ok(Some(fail(404, "no such stock item")?)) };
                let locs = self.locations()?;
                let mut parts = BTreeMap::new();
                let mut v = self.item_view(&it, &locs, &mut parts)?;
                v["contents"] = json!(self.contents(iid, 0, &locs, &mut parts)?);
                // Where it's installed, up to the top.
                let mut chain = Vec::new();
                let mut cur = it.installed_in.clone();
                while let Some(pid) = cur {
                    let Some(p) = self.load_item(&pid)? else { break };
                    cur = p.installed_in.clone();
                    chain.push(self.item_view(&p, &locs, &mut parts)?);
                    if chain.len() > 16 {
                        break;
                    }
                }
                v["installed_chain"] = json!(chain);
                if it.status == Status::Installed {
                    v["fitted_by_run"] = json!(self.fitted_by_run(iid)?);
                }
                // STK-16: when this part revision runs out.
                v["runout"] = self.runout(&it.part_id, Some(it.revision_id.as_deref()))?;
                let rows = self.hist("item_id = ?", vec![(*iid).into()], 200)?;
                v["history"] = self.hist_view(rows, None, None)?;
                reply(&v, 200)
            }
            (Method::Get, ["stock", iid, "history"]) => {
                let rows = self.hist("item_id = ?", vec![(*iid).into()], 1_000)?;
                reply(&self.hist_view(rows, query("op").as_deref(), query("user").as_deref())?, 200)
            }
            (Method::Patch, ["stock", iid]) => {
                let b: ItemField = match req.json().await {
                    Ok(b) => b,
                    Err(e) => return Ok(Some(fail(400, format!("bad change: {e}"))?)),
                };
                let Some(mut it) = self.load_item(iid)? else { return Ok(Some(fail(404, "no such stock item")?)) };
                let mut b = b;
                // RAW-18: a container's empty weight, in any mass unit ("250 g", "0.5 lb"; grams alone).
                if b.field == "tare" {
                    let Some((p, _)) = self.load_part(&it.part_id)? else { return Ok(Some(fail(404, "no such part")?)) };
                    if !p.has_containers() {
                        return Ok(Some(fail(400, "only a liquid's or flight-critical filament's containers have an empty weight")?));
                    }
                    if let Some(s) = b.value.as_str().map(str::trim).filter(|s| !s.is_empty()) {
                        let split = s.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ',')).unwrap_or(s.len());
                        let (amount, unit) = s.split_at(split);
                        match procedures_core::inv::units::to_grams(&amount.replace(',', ""), unit.trim()) {
                            Ok(g) => b.value = Value::String(g.to_string()),
                            Err(e) => return Ok(Some(fail(400, e.to_string())?)),
                        }
                    }
                }
                if b.field == "filed" {
                    if let Ok(f) = serde_json::from_value::<PieceFiling>(b.value.clone()) {
                        if let Err(e) = self.check_filing(&f) {
                            return Ok(Some(fail(400, e)?));
                        }
                    }
                }
                let old = match it.apply_field(&b.field, b.value) {
                    Ok(o) => o,
                    Err(e) => return Ok(Some(fail(400, e.to_string())?)),
                };
                let new = serde_json::to_value(&it)?.get(&b.field).cloned().unwrap_or(Value::Null);
                if old != new {
                    self.save_item(&it)?;
                    let t = now();
                    let filed = b.field == "filed";
                    let entry = self.append(
                        settings,
                        &caller.user_id,
                        t,
                        LedgerBody::StockItemEdited { item_id: it.id.clone(), field: b.field, old, new },
                    )?;
                    // RAW-12: re-filing (and reserving) shows in the piece's history, with who.
                    if let (true, Some(f)) = (filed, &it.filed) {
                        let note = format!("{}{}", self.filing_names(f)?.join(" › "), if f.reserved { ", reserved" } else { "" });
                        let status = serde_json::to_value(it.status)?.as_str().unwrap_or("ok").to_string();
                        let loc = it.location_id.as_deref().map_or(SqlStorageValue::Null, SqlStorageValue::from);
                        self.sql().exec(
                            "INSERT OR REPLACE INTO stock_hist (seq, item_id, part_id, loc_before, loc_after, ops, before_q, after_q, status, actor, ms, run_id, note)
                             VALUES (?, ?, ?, ?, ?, 'filed', ?, ?, ?, ?, ?, NULL, ?)",
                            vec![
                                (entry.seq as i64).into(),
                                it.id.as_str().into(),
                                it.part_id.as_str().into(),
                                loc.clone(),
                                loc,
                                it.qty.to_string().into(),
                                it.qty.to_string().into(),
                                status.into(),
                                caller.user_id.as_str().into(),
                                (t as i64).into(),
                                note.into(),
                            ],
                        )?;
                    }
                    self.broadcast(&json!({ "type": "stock", "parts": [it.part_id], "items": [it.id] }).to_string());
                }
                reply(&json!({ "item": it }), 200)
            }
            (Method::Post, ["stock", iid, op]) => {
                let b: OpBody = match req.json().await {
                    Ok(b) => b,
                    Err(e) => return Ok(Some(fail(400, format!("bad operation: {e}"))?)),
                };
                let Some(it) = self.load_item(iid)? else { return Ok(Some(fail(404, "no such stock item")?)) };
                // Quantities in any unit the part accepts (UNIT-02).
                let qty = match &b.qty {
                    None => None,
                    Some(q) => {
                        let Some((p, _)) = self.load_part(&it.part_id)? else { return Ok(Some(fail(404, "no such part")?)) };
                        let (form, factors) = p.effective_form();
                        match to_canonical(form, factors, q.trim(), &b.unit) {
                            Ok(q) => Some(q),
                            Err(e) => return Ok(Some(fail(400, e.to_string())?)),
                        }
                    }
                };
                let reason = b.reason.clone().filter(|r| !r.trim().is_empty());
                let need_qty = || qty.ok_or(());
                let mut weighed: Option<String> = None;
                let mut in_run: Option<String> = None;
                let ops = match *op {
                    "move" => {
                        let Some(to) = b.to_location_id.clone() else { return Ok(Some(fail(400, "choose where to move it")?)) };
                        let split = qty.filter(|q| *q != it.qty);
                        vec![StockOp::Move {
                            item_id: it.id.clone(),
                            to_location_id: to,
                            qty: split,
                            new_item_id: if split.is_some() { Some(id()?) } else { None },
                        }]
                    }
                    // RAW-18: or the container's weight on the scale, less its empty weight.
                    "adjust" if b.gross.as_deref().is_some_and(|g| !g.trim().is_empty()) => {
                        let Some((p, _)) = self.load_part(&it.part_id)? else { return Ok(Some(fail(404, "no such part")?)) };
                        if !p.has_containers() {
                            return Ok(Some(fail(400, "only a liquid's or flight-critical filament's containers are counted by weight")?));
                        }
                        let gross = match procedures_core::inv::units::to_grams(b.gross.as_deref().unwrap_or("").trim(), &b.gross_unit) {
                            Ok(g) => g,
                            Err(e) => return Ok(Some(fail(400, e.to_string())?)),
                        };
                        let q = match procedures_core::inv::stock::net_of(gross, it.tare) {
                            Ok(q) => q,
                            Err(e) => return Ok(Some(fail(400, e.to_string())?)),
                        };
                        weighed = Some(format!("{gross} g on the scale, less {} g for the empty container", it.tare.unwrap_or_default()));
                        vec![StockOp::Adjust { item_id: it.id.clone(), qty: q, reason: reason.clone().unwrap_or_default() }]
                    }
                    "adjust" => {
                        let Ok(q) = need_qty() else { return Ok(Some(fail(400, "enter the counted quantity")?)) };
                        vec![StockOp::Adjust { item_id: it.id.clone(), qty: q, reason: reason.clone().unwrap_or_default() }]
                    }
                    "split" => {
                        let Ok(q) = need_qty() else { return Ok(Some(fail(400, "enter how much to split off")?)) };
                        vec![StockOp::Split { item_id: it.id.clone(), new_item_id: id()?, qty: q }]
                    }
                    "status" => {
                        let Some(s) = b.status else { return Ok(Some(fail(400, "choose a status")?)) };
                        vec![StockOp::SetStatus { item_id: it.id.clone(), status: s, reason: reason.clone() }]
                    }
                    "use-up" => {
                        let q = if it.tracking == Tracking::Serial {
                            Qty::whole(1)
                        } else {
                            match need_qty() {
                                Ok(q) => q,
                                Err(()) => return Ok(Some(fail(400, "enter how much was used")?)),
                            }
                        };
                        vec![StockOp::UseUp { item_id: it.id.clone(), qty: q, reason: reason.clone(), used_for: None }]
                    }
                    // BOM-10: a part a run fitted that was really used up making what it's in: it
                    // comes out and is used up in that run, so what the run made still traces to it.
                    "used-up-in-run" => {
                        let run = if it.status == Status::Installed { self.fitted_by_run(&it.id)? } else { None };
                        let Some(run) = run else {
                            return Ok(Some(fail(400, "only a part a run fitted: otherwise remove it, then use it up")?));
                        };
                        in_run = Some(run.clone());
                        vec![
                            StockOp::Uninstall { item_id: it.id.clone(), to_location_id: ROOT.to_string() },
                            StockOp::UseUp {
                                item_id: it.id.clone(),
                                qty: it.qty,
                                reason: reason.clone(),
                                used_for: Some(UsedFor::Run(run)),
                            },
                        ]
                    }
                    // STK-18: interchangeable with another locked revision of its part.
                    "revision" => {
                        let Some((p, _)) = self.load_part(&it.part_id)? else { return Ok(Some(fail(404, "no such part")?)) };
                        let Some(to) = b.revision_id.as_deref().and_then(|r| p.revision(r)) else {
                            return Ok(Some(fail(400, "choose a revision of this part")?));
                        };
                        if !to.locked {
                            return Ok(Some(fail(400, format!("Rev {} is a draft: lock it first", to.letter))?));
                        }
                        let Some(why) = reason.clone() else {
                            return Ok(Some(fail(400, "say why it's the same as that revision")?));
                        };
                        let from =
                            it.revision_id.as_deref().and_then(|r| p.revision(r)).map_or_else(|| "?".to_string(), |r| r.letter.clone());
                        weighed = Some(format!("Rev {from} to Rev {}", to.letter));
                        vec![StockOp::SetRevision { item_id: it.id.clone(), revision_id: to.id.clone(), reason: why }]
                    }
                    "install" => {
                        let Some(parent) = b.parent_id.clone() else { return Ok(Some(fail(400, "choose what to install it in")?)) };
                        vec![StockOp::Install { item_id: it.id.clone(), parent_id: parent }]
                    }
                    "uninstall" => {
                        let Some(to) = b.to_location_id.clone() else { return Ok(Some(fail(400, "choose where it goes")?)) };
                        vec![StockOp::Uninstall { item_id: it.id.clone(), to_location_id: to }]
                    }
                    // RAW-05/06: cut a blank from one piece.
                    "cut" => {
                        let Some((p, _)) = self.load_part(&it.part_id)? else { return Ok(Some(fail(404, "no such part")?)) };
                        let (Some(shape), Some(blank)) = (p.shape, b.blank.clone()) else {
                            return Ok(Some(fail(400, "only raw material is cut; give the blank's size")?));
                        };
                        if let Err(e) = blank.validate(shape) {
                            return Ok(Some(fail(400, e.to_string())?));
                        }
                        let several = it.qty > Qty::whole(1);
                        let next = self.next_piece(&it.part_id, it.lot.as_deref())?;
                        // A lot of several: what's left is the next piece, the one kept the one after.
                        let kept =
                            if b.keep { Some(NewPiece { id: id()?, piece: Some(if several { next + 1 } else { next }) }) } else { None };
                        vec![StockOp::Cut {
                            item_id: it.id.clone(),
                            blank,
                            at: b.at.clone(),
                            kerf: p.kerf_mm(),
                            offcut_id: if several { Some(id()?) } else { None },
                            piece: if several { Some(next) } else { None },
                            scrap_rest: b.scrap_rest,
                            reason: reason.clone(),
                            used_for: None,
                            kept,
                        }]
                    }
                    _ => return Ok(Some(fail(404, "not found")?)),
                };
                // RAW-18: a count by weight keeps both weights with its reason.
                let note = match (weighed, reason) {
                    (Some(w), Some(r)) if *op == "revision" => Some(format!("{w}: {}", r.trim())),
                    (Some(w), Some(r)) => Some(format!("{} ({w})", r.trim())),
                    (w, r) => r.or(w),
                };
                let note = if in_run.is_some() { Some(note.unwrap_or_else(|| "Used up, not fitted".into())) } else { note };
                match self.post(settings, &caller.user_id, ops, in_run, note)? {
                    Ok(p) => reply(&json!({ "items": p.items, "seq": p.seq }), 200),
                    Err(r) => Ok(r),
                }
            }

            // ---- Per part: stock, history, low stock, build check -----------------------------
            (Method::Get, ["parts", pid, "stock"]) => {
                let Some((p, _)) = self.load_part(pid)? else { return Ok(Some(fail(404, "no such part")?)) };
                // STK-16: one revision (`rev`), and the stock list's filters, from its rows.
                let rev = query("rev");
                let mut in_stock = String::from("part_id = ? AND status IN ('ok', 'damaged', 'installed')");
                let mut in_args: Vec<SqlStorageValue> = vec![(*pid).into()];
                if let Some(r) = &rev {
                    in_stock += " AND revision_id = ?";
                    in_args.push(r.as_str().into());
                }
                let items = self.items_where(&format!("{in_stock} ORDER BY created_ms DESC"), in_args, SORT_READ_LIMIT)?;
                // INV-06: by place, then serial or lot.
                let sort = query("sort").and_then(|s| StockSort::parse(&s)).unwrap_or(StockSort::Location);
                let locs = self.locations()?;
                let (clause, args) = stock_clause(url, Some(pid));
                let mut views = self.stock_list(&clause, args, sort, &caller.user_id, &locs)?;
                // RAW-08: only the pieces a blank fits (`fits`, a blank as JSON), each with how many
                // it gives.
                if let Some(f) = query("fits") {
                    let Ok(blank) = serde_json::from_str::<Blank>(&f) else { return Ok(Some(fail(400, "fits is a blank's size")?)) };
                    let kerf = p.kerf_mm();
                    views.retain_mut(|v| {
                        let size: Option<Size> = serde_json::from_value(v["item"]["size"].clone()).ok();
                        let Some((n, exact)) = size.map(|s| s.yield_of(&blank, kerf)).filter(|(n, _)| *n > 0) else { return false };
                        v["yield"] = json!(n);
                        v["yield_exact"] = json!(exact);
                        true
                    });
                }
                let available = self.available(pid, rev.as_deref())?;
                let runout = self.runout(pid, rev.as_deref().map(Some))?;
                // STK-08: stock with no price paid is worth its estimated price.
                let mut estimated = false;
                let value = items.iter().filter(|i| StockState::is_available(i)).try_fold(Qty::ZERO, |a, i| match p.price_of(i) {
                    Some((u, est)) => {
                        estimated |= est;
                        u.checked_mul(i.qty).and_then(|v| a.checked_add(v))
                    }
                    None => Some(a),
                });
                let projection = match p.min_qty {
                    Some(m) => Some(self.projection(pid, m, available)?),
                    None => None,
                };
                let next_serial = match p.tracking {
                    Tracking::Serial => Some(self.next_number(pid, Series::Serial)?),
                    Tracking::Lot => Some(self.next_number(pid, Series::Lot)?),
                    Tracking::None => None,
                };
                reply(
                    &json!({ "available": available, "value": value, "value_estimated": estimated, "min_qty": p.min_qty, "projection": projection, "runout": runout, "items": views, "next": next_serial, "unit": p.effective_form().0.canonical_unit() }),
                    200,
                )
            }
            (Method::Get, ["parts", pid, "stock-history"]) => {
                let rows = self.hist("part_id = ?", vec![(*pid).into()], 1_000)?;
                reply(&self.hist_view(rows, query("op").as_deref(), query("user").as_deref())?, 200)
            }
            (Method::Get, ["low-stock"]) => {
                #[derive(Deserialize)]
                struct M {
                    part_id: String,
                    min: i64,
                }
                let mins: Vec<M> = self.sql().exec("SELECT part_id, min FROM minimums LIMIT 10000", None)?.to_array()?;
                let mut low = Vec::new();
                let mut watch = Vec::new();
                for m in mins {
                    let min = Qty::from_micro(m.min as i128);
                    let avail = self.available(&m.part_id, None)?;
                    let Some((p, u)) = self.load_part(&m.part_id)? else { continue };
                    if p.obsolete {
                        continue;
                    }
                    let projection = self.projection(&m.part_id, min, avail)?;
                    let days = projection.get("days").and_then(Value::as_f64);
                    let row = json!({ "part": self.sum(&p, u)?, "available": avail, "min_qty": min, "projection": projection });
                    let entry = (avail, min, p.name.clone(), days, row);
                    if avail <= min {
                        low.push(entry);
                    } else {
                        watch.push(entry);
                    }
                }
                // INV-06: furthest below its minimum (as a share of it) first; on the watch list,
                // soonest to reach it first.
                type Entry = (Qty, Qty, String, Option<f64>, Value);
                let share = |a: &Entry, b: &Entry| {
                    let (x, y) = (a.0.micro().saturating_mul(b.1.micro().max(1)), b.0.micro().saturating_mul(a.1.micro().max(1)));
                    x.cmp(&y)
                };
                low.sort_by(|a, b| share(a, b).then_with(|| natural_cmp(&a.2, &b.2)));
                watch.sort_by(|a, b| {
                    let days = match (a.3, b.3) {
                        (Some(x), Some(y)) => x.total_cmp(&y),
                        (Some(_), None) => std::cmp::Ordering::Less,
                        (None, Some(_)) => std::cmp::Ordering::Greater,
                        (None, None) => std::cmp::Ordering::Equal,
                    };
                    days.then_with(|| share(a, b)).then_with(|| natural_cmp(&a.2, &b.2))
                });
                let rows = |v: Vec<Entry>| v.into_iter().map(|e| e.4).collect::<Vec<_>>();
                reply(&json!({ "low": rows(low), "watch": rows(watch) }), 200)
            }
            (Method::Get, ["parts", pid, "revisions", rid, "build-check"]) => {
                let Some((p, _)) = self.load_part(pid)? else { return Ok(Some(fail(404, "no such part")?)) };
                if p.revision(rid).is_none() {
                    return Ok(Some(fail(404, "no such revision")?));
                }
                let n = query("qty").and_then(|q| Qty::parse(&q)).filter(|q| q.is_positive()).unwrap_or(Qty::whole(1));
                let (cat, parts) = self.catalog_for(vec![p.clone()], &[])?;
                let users = self.paths_of([&p])?;
                let avail =
                    |part: &str, rev: Option<&str>, blank: Option<&Blank>| self.available_for(part, rev, blank, &users).unwrap_or_default();
                let key = (p.id.clone(), Some(rid.to_string()));
                let check = build_check(&cat, &key, n, &avail);
                // RAW-12: pieces reserved for other categories don't count, but say they're there,
                // and how many could be built with them, so stock doesn't seem to vanish.
                let mut elsewhere: BTreeMap<usize, ReservedElsewhere> = BTreeMap::new();
                for (i, l) in check.lines.iter().enumerate() {
                    if let Some(b) = &l.blank {
                        let (q, cats) = self.blanks_reserved_elsewhere(&l.part_id, b, &users)?;
                        if q.is_positive() {
                            elsewhere.insert(i, (q, cats));
                        }
                    }
                }
                let with_reserved = if elsewhere.is_empty() {
                    None
                } else {
                    let extra: BTreeMap<(String, Option<Blank>), Qty> = check
                        .lines
                        .iter()
                        .enumerate()
                        .filter_map(|(i, l)| elsewhere.get(&i).map(|(q, _)| ((l.part_id.clone(), l.blank.clone()), *q)))
                        .collect();
                    let all = |part: &str, rev: Option<&str>, blank: Option<&Blank>| {
                        let (have, pref) = avail(part, rev, blank);
                        let more = extra.get(&(part.to_string(), blank.cloned())).copied().unwrap_or(Qty::ZERO);
                        (have.checked_add(more).unwrap_or(have), pref)
                    };
                    Some(build_check(&cat, &key, n, &all).max_buildable).filter(|m| *m > check.max_buildable)
                };
                let lines: Vec<Value> = check
                    .lines
                    .iter()
                    .enumerate()
                    .map(|(i, l)| {
                        let c = parts.get(&l.part_id);
                        let rev = c.and_then(|c| l.revision_id.as_deref().and_then(|r| c.revision(r)));
                        json!({
                            "need": l,
                            "name": c.map(|c| c.name.clone()),
                            "ipn": rev.map_or_else(|| c.map(|c| c.current_ipn().to_string()).unwrap_or_default(), |r| r.ipn.clone()),
                            "unit": c.map(|c| c.effective_form().0.canonical_unit()),
                            "shape": c.and_then(|c| c.shape),
                            "reserved_elsewhere": elsewhere.get(&i).map(|(q, _)| q),
                            "reserved_for": elsewhere.get(&i).map(|(_, c)| c.iter().map(|(path, q)| json!({ "path": path, "qty": q })).collect::<Vec<_>>()),
                        })
                    })
                    .collect();
                reply(
                    &json!({
                        "qty": n,
                        "max_buildable": check.max_buildable.to_string(),
                        "max_with_reserved": with_reserved.map(|m| m.to_string()),
                        "lines": lines,
                    }),
                    200,
                )
            }
            _ => return Ok(None),
        };
        r.map(Some)
    }

    /// STK-09: the next serial or lot number for a part (across all its revisions).
    /// RAW-06: the next piece number in a lot.
    pub(super) fn next_piece(&self, part_id: &str, lot: Option<&str>) -> Result<u32> {
        #[derive(Deserialize)]
        struct N {
            n: Option<i64>,
        }
        let rows: Vec<N> = self
            .sql()
            .exec(
                "SELECT MAX(json_extract(json, '$.piece')) AS n FROM items WHERE part_id = ? AND lot IS ?",
                vec![part_id.into(), lot.map_or(SqlStorageValue::Null, |l| l.into())],
            )?
            .to_array()?;
        Ok(rows.first().and_then(|r| r.n).unwrap_or(0) as u32 + 1)
    }

    pub(super) fn next_number(&self, part_id: &str, series: Series) -> Result<String> {
        #[derive(Deserialize)]
        struct N {
            n: Option<String>,
        }
        let col = match series {
            Series::Serial => "serial",
            Series::Lot => "lot",
            Series::Batch => "lot",
        };
        // Numbers reserved for runs that haven't finished count as issued.
        let rows: Vec<N> = self
            .sql()
            .exec(
                &format!("SELECT DISTINCT {col} AS n FROM items WHERE part_id = ?1 AND {col} IS NOT NULL UNION SELECT number AS n FROM reserved WHERE part_id = ?1 AND series = ?2"),
                vec![part_id.into(), col.into()],
            )?
            .to_array()?;
        Ok(series.next(rows.iter().filter_map(|r| r.n.as_deref())))
    }

    /// STK-08: add stock. Serial parts get one item per unit, lot parts one item with a new lot,
    /// untracked parts merge into what's already at the location.
    pub(super) fn add_stock(&self, settings: &Settings, caller: &Caller, b: AddBody) -> Result<Response> {
        let Some((p, _)) = self.load_part(&b.part_id)? else { return fail(404, "no such part") };
        if p.void.is_some() {
            return part_fail(PartError::Void);
        }
        if p.is_mix {
            return fail(400, "a recipe is made inside whatever uses it and never stocked");
        }
        // RAW-02: raw material comes as pieces of one size.
        let size = match (p.shape, b.size.clone()) {
            (Some(shape), Some(s)) => match s.validate(shape) {
                Ok(()) => Some(s),
                Err(e) => return fail(400, e.to_string()),
            },
            (Some(_), None) => return fail(400, "give the size of the pieces"),
            (None, Some(_)) => return fail(400, "only raw material has piece sizes"),
            (None, None) => None,
        };
        let revision_id = match p.kind {
            Kind::Catalogue | Kind::Raw => None,
            Kind::Designed => {
                let r = match &b.revision_id {
                    Some(r) => p.revision(r),
                    None => p.latest_locked(),
                };
                match r {
                    Some(r) if r.locked => Some(r.id.clone()),
                    Some(r) => return fail(409, format!("Rev {} is a draft. Only locked revisions can be stocked.", r.letter)),
                    None => return fail(409, "lock a revision first: only locked revisions can be stocked"),
                }
            }
        };
        let (form, factors) = p.effective_form();
        let listing = match &b.listing_id {
            Some(l) => match p.suppliers.iter().find(|s| &s.id == l) {
                Some(s) => Some(s),
                None => return fail(400, "no such supplier listing"),
            },
            None => None,
        };
        // RAW-15/17: a liquid, or flight-critical filament, comes in containers measured one by
        // one: `qty` is what each holds, and each pack of a listing is one.
        let containers_of = |n: &str| match Qty::parse(n.trim()) {
            Some(n) if n.is_positive() && n.is_whole() && n.micro() / 1_000_000 <= MAX_CONTAINERS_PER_ADD => Ok(n),
            _ => Err(format!("give a whole number of containers, 1 to {MAX_CONTAINERS_PER_ADD}")),
        };
        let mut containers = Qty::whole(1);
        if let Some(n) = b.containers.as_deref().filter(|n| !n.trim().is_empty()) {
            if !p.has_containers() {
                return fail(400, "only a liquid's or flight-critical filament's containers are added one by one");
            }
            containers = match containers_of(n) {
                Ok(n) => n,
                Err(e) => return fail(400, e),
            };
        }
        let qty = match (&b.qty, listing, &b.packs) {
            (Some(q), None, _) => to_canonical(form, factors, q.trim(), &b.unit),
            (None, Some(l), Some(n)) if p.has_containers() => {
                containers = match containers_of(n) {
                    Ok(n) => n,
                    Err(_) => {
                        return fail(400, format!("each pack is a container: give a whole number of packs, 1 to {MAX_CONTAINERS_PER_ADD}"))
                    }
                };
                to_canonical(form, factors, &l.pack_amount.to_string(), &l.pack_unit)
            }
            (None, Some(l), Some(n)) => {
                let per = to_canonical(form, factors, &l.pack_amount.to_string(), &l.pack_unit);
                match (per, Qty::parse(n.trim())) {
                    (Ok(per), Some(n)) => Ok(per.checked_mul(n).unwrap_or_default()),
                    (Err(e), _) => Err(e),
                    (_, None) => return fail(400, "enter how many packs"),
                }
            }
            _ => return fail(400, "enter a quantity, or a number of packs of one supplier listing"),
        };
        let qty = match qty {
            Ok(q) if size.is_some() && !q.is_whole() => return fail(400, "raw material is counted in whole pieces"),
            Ok(q) if q.is_positive() => q,
            Ok(_) => return fail(400, StockError::NotPositive.to_string()),
            Err(e) => return fail(400, e.to_string()),
        };
        // Split evenly between the containers.
        let unit_price = match b.total_paid.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            None => None,
            Some(t) => match Qty::parse(t).filter(|t| !t.is_negative()) {
                Some(total) => div(total, qty.checked_mul(containers).unwrap_or(qty)),
                None => return fail(400, "the total paid must be a number of dollars"),
            },
        };
        // RAW-18: each container's empty weight, the material's unless given.
        let tare = match b.tare.as_deref().map(str::trim).filter(|t| !t.is_empty()) {
            None => p.tare.filter(|_| p.has_containers()),
            Some(_) if !p.has_containers() => {
                return fail(400, "only a liquid's or flight-critical filament's containers have an empty weight")
            }
            Some(t) => match procedures_core::inv::units::to_grams(t, &b.tare_unit) {
                Ok(g) if !g.is_negative() => Some(g),
                Ok(_) => return fail(400, "an empty weight is 0 g or more"),
                Err(e) => return fail(400, e.to_string()),
            },
        };
        let expiry = b.expiry.filter(|e| !e.trim().is_empty());
        if expiry.as_deref().is_some_and(|e| !procedures_core::inv::stock::is_iso_date(e)) {
            return fail(400, "expiry dates are YYYY-MM-DD");
        }
        if let Err(e) = procedures_core::inv::part::check_photos(&b.photos) {
            return part_fail(e);
        }
        // RAW-12: raw material (pieces, or a liquid's lots, RAW-15) is always filed somewhere,
        // chosen when it's added.
        // RAW-13: left out, it goes where the material's stock goes by default, if it has one.
        let default_filing =
            p.piece_category.as_ref().map(|c| PieceFiling { year: c.year, category_id: c.category_id.clone(), reserved: false });
        let filed = match (p.kind == Kind::Raw, b.filed.or(default_filing.filter(|_| p.kind == Kind::Raw))) {
            (false, Some(_)) => return fail(400, "only raw material is filed in a category of its own"),
            (false, None) => None,
            (true, Some(f)) => {
                if let Err(e) = self.check_filing(&f) {
                    return fail(400, e);
                }
                Some(f)
            }
            // RAW-12: a material has no category of its own, so its pieces must be given one.
            (true, None) => return fail(400, "choose the category this stock is filed under"),
        };
        let t = now();
        let supplier =
            b.supplier.or(listing.map(|l| l.supplier.clone())).filter(|s| !s.trim().is_empty()).map(|s| s.chars().take(200).collect());
        let base = StockItem {
            id: String::new(),
            part_id: p.id.clone(),
            revision_id,
            tracking: p.tracking,
            qty,
            location_id: Some(b.location_id.clone()),
            status: Status::Ok,
            serial: None,
            lot: None,
            installed_in: None,
            unit_price,
            expiry,
            supplier_lot: b.supplier_lot.filter(|s| !s.trim().is_empty()).map(|s| s.chars().take(200).collect()),
            made_by_run: None,
            batch_id: None,
            mass: None,
            supplier,
            notes: b.notes.chars().take(10_000).collect(),
            photos: b.photos,
            created_ms: t,
            size,
            piece: None,
            filed,
            name: b
                .name
                .map(|n| n.trim().chars().take(procedures_core::inv::stock::MAX_ITEM_NAME).collect::<String>())
                .filter(|n| !n.is_empty()),
            tare,
        };
        let mut ops = Vec::new();
        match p.tracking {
            Tracking::Serial => {
                if !qty.is_whole() || qty.micro() / 1_000_000 > MAX_SERIALS_PER_ADD {
                    return fail(
                        400,
                        format!("serial parts are added as a whole number of units, at most {MAX_SERIALS_PER_ADD} at a time"),
                    );
                }
                let first = Series::Serial.parse(&self.next_number(&p.id, Series::Serial)?).unwrap_or(1);
                for k in 0..(qty.micro() / 1_000_000) as u32 {
                    let mut it = base.clone();
                    it.id = id()?;
                    it.qty = Qty::whole(1);
                    it.serial = Some(Series::Serial.format(first + k));
                    ops.push(StockOp::Add { item: Box::new(it) });
                }
            }
            // RAW-15/17: containers each get a lot number of their own (LT4, LT5, LT6).
            Tracking::Lot => {
                let first = Series::Lot.parse(&self.next_number(&p.id, Series::Lot)?).unwrap_or(1);
                for k in 0..(containers.micro() / 1_000_000) as u32 {
                    let mut it = base.clone();
                    it.id = id()?;
                    it.lot = Some(Series::Lot.format(first + k));
                    ops.push(StockOp::Add { item: Box::new(it) });
                }
            }
            Tracking::None => {
                // RAW-17: untracked filament merges with what's filed the same way there.
                let (cat, reserved) = base.filed.as_ref().map_or((String::new(), false), |f| (f.category_id.clone(), f.reserved));
                let existing = self
                    .items_where(
                        "part_id = ? AND coalesce(revision_id, '') = ? AND location_id = ? AND status = 'ok' AND installed_in IS NULL
                         AND coalesce(json_extract(json, '$.filed.category_id'), '') = ? AND coalesce(json_extract(json, '$.filed.reserved'), 0) = ?
                         ORDER BY created_ms",
                        vec![
                            p.id.as_str().into(),
                            base.revision_id.clone().unwrap_or_default().into(),
                            b.location_id.as_str().into(),
                            cat.into(),
                            (reserved as i64).into(),
                        ],
                        1,
                    )?
                    .into_iter()
                    .next();
                match existing {
                    Some(e) => {
                        // A quantity-weighted price when both sides have one.
                        let price = match (e.unit_price, unit_price) {
                            (Some(a), Some(n)) => a
                                .checked_mul(e.qty)
                                .and_then(|x| n.checked_mul(qty).and_then(|y| x.checked_add(y)))
                                .and_then(|tot| e.qty.checked_add(qty).and_then(|all| div(tot, all))),
                            (None, n) => n,
                            (a, None) => a,
                        };
                        ops.push(StockOp::AddTo { item_id: e.id, qty, unit_price: price });
                    }
                    None => {
                        let mut it = base.clone();
                        it.id = id()?;
                        ops.push(StockOp::Add { item: Box::new(it) });
                    }
                }
            }
        }
        match self.post(settings, &caller.user_id, ops, None, None)? {
            Ok(posted) => reply(&json!({ "items": posted.items, "seq": posted.seq }), 201),
            Err(r) => Ok(r),
        }
    }
}
