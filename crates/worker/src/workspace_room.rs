//! One Durable Object per workspace (INV-01). Owns the workspace's IPN settings, the category
//! tree of every year, parts and (from M15) stock, and the append-only, hash-chained ledger of
//! every change (PART-23, STK-11). It serializes writes, so the part counter and stock never race,
//! and pushes changes to everyone watching (PART-22, STK-13).
//!
//! The Worker has already checked the caller is a member and passes their workspace role in
//! `X-Session-Role`; this object enforces the finer rules (admin-only settings, void) and every
//! domain rule, through `procedures_core::inv` (INV-03).
//!
//! PLAT-03: a request reads only the rows it needs (one part and its BOM children), never the
//! whole catalog. All writes of a request happen without an `await` between them, so they
//! commit together.
//!
//! WebSocket messages are JSON text. Client → server: `view`, `lease`, `release`, `typing`,
//! `ping`. Server → client: `hello`, `part`, `parts`, `tree`, `presence`, `typing`,
//! `lease_denied`, `pong`, `error`.

mod build_plan;
mod exchange;
mod make;
mod stock;

use crate::db::{all, audit, d1, first, s, stmt, User, USER_COLUMNS};
use crate::util::new_id;
use procedures_core::inv::bom::{line_flags, rollup, BomLine, Catalog, Key, MemCatalog, MAX_LINES};
use procedures_core::inv::export::{self, Label};
use procedures_core::inv::ipn::{parse_bare_number, IpnError, Kind, Scheme, YearTree};
use procedures_core::inv::kicad::{self, KicadLine};
use procedures_core::inv::ledger::{verify_stored, LedgerBody, LedgerEntry, GENESIS};
use procedures_core::inv::order::{natural_cmp, PartSort};
use procedures_core::inv::part::{check_required, create, missing_required, param_matches, NewPart, Part, PartError, Source};
use procedures_core::inv::qty::Qty;
use procedures_core::inv::similar::{material_name, similar};
use procedures_core::inv::stock::{Status, Tracking};

/// Who changes made by the app itself (a one-time conversion, RAW-17) are recorded as.
pub(crate) const APP_ACTOR: &str = "app";
use procedures_core::inv::units::{to_canonical, Factors, Form};
use procedures_core::workspace::WsRole;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use worker::*;

/// RT-04 [ASSUMED]: a field lease lapses 30 s after the holder's last heartbeat.
const LEASE_MS: u64 = 30_000;
/// SHR-08/WS-08: re-check a connected member's role at least this often.
const ROLE_RECHECK_MS: u64 = 60_000;
/// Parts per list page.
const LIST_LIMIT: i64 = 200;
/// UI-09: how many recent parts and items Home shows.
const RECENT_LIMIT: usize = 8;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Settings {
    workspace_id: String,
    scheme: Scheme,
    /// IPN-04: two-digit year stamp, set by admins.
    year: u8,
    /// IPN-02: the next part number.
    next_number: u32,
    /// PROC-04: how many of those numbers went to procedures.
    #[serde(default)]
    procedures: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Session {
    key: String,
    user_id: String,
    name: String,
    role: Option<WsRole>,
    role_checked_ms: u64,
    /// The part page this connection has open (presence, PART-22).
    viewing: Option<String>,
    lease: Option<Lease>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Lease {
    part_id: String,
    field: String,
    expires_ms: u64,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ClientMsg {
    View { part_id: Option<String> },
    Lease { part_id: String, field: String },
    Release { part_id: String, field: String },
    Typing { part_id: String, field: String, text: String },
    Ping,
}

/// What lists show (one row per part).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PartSummary {
    pub id: String,
    pub number: u32,
    pub kind: Kind,
    pub name: String,
    pub ipn: String,
    pub category_id: String,
    pub year: u8,
    /// IPN-01: the category as written beside the number (`27CAS`).
    pub category_code: Option<String>,
    pub is_mix: bool,
    pub tracking: procedures_core::inv::stock::Tracking,
    pub form: procedures_core::inv::units::Form,
    pub obsolete: bool,
    pub void: bool,
    /// Latest revision letter and whether any revision is locked (designed parts).
    pub revision: Option<String>,
    pub released: bool,
    /// PART-11: estimated price per canonical unit, and whether it was set by hand.
    pub price: Option<procedures_core::inv::qty::Qty>,
    pub price_source: Option<procedures_core::inv::part::PriceSource>,
    pub updated_ms: u64,
    /// §30: raw material's shape.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<procedures_core::inv::raw::Shape>,
    /// RAW-17: filament's grams per spool, so lists can show spools.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spool_g: Option<Qty>,
}

/// The IPN and letter a BOM line points at: the pinned revision's, or the part's current one.
fn ipn_and_letter(p: &Part, rev: Option<&str>) -> (String, String) {
    match rev.and_then(|r| p.revision(r)) {
        Some(r) => (r.ipn.clone(), r.letter.clone()),
        None => (p.current_ipn().to_string(), String::new()),
    }
}

fn summary(p: &Part, updated_ms: u64) -> PartSummary {
    let (year, category_id) = p.filed().map_or((0, String::new()), |(y, c)| (y, c.to_string()));
    let price = p.unit_price();
    PartSummary {
        id: p.id.clone(),
        number: p.number,
        kind: p.kind,
        name: p.name.clone(),
        ipn: p.current_ipn().to_string(),
        category_id,
        year,
        category_code: None,
        is_mix: p.is_mix,
        tracking: p.tracking,
        form: p.effective_form().0,
        obsolete: p.obsolete,
        void: p.void.is_some(),
        revision: p.revisions.last().map(|r| r.letter.clone()),
        released: p.latest_locked().is_some(),
        price: price.map(|(q, _)| q),
        price_source: price.map(|(_, s)| s),
        updated_ms,
        shape: p.shape,
        spool_g: (p.form == Form::Filament).then(|| p.factors.spool_g()),
    }
}

/// Everything searchable about a part, lowercased (UI-07: name, any IPN, bare number, MPNs).
fn search_text(p: &Part) -> String {
    let mut parts: Vec<String> = vec![p.name.clone(), p.manufacturer.clone(), p.mpn.clone()];
    parts.extend(p.all_ipns().into_iter().map(String::from));
    parts.extend(p.former_ipns.iter().map(|f| f.ipn.clone()));
    parts.extend(p.alternates.iter().flat_map(|a| [a.manufacturer.clone(), a.mpn.clone()]));
    parts.extend(p.suppliers.iter().map(|l| l.sku.clone()));
    // PART-06: parameters are searchable ("voltage 12", "M3").
    let params = match p.kind {
        Kind::Designed => p.latest_locked().or(p.revisions.last()).map(|r| r.parameters.clone()).unwrap_or_default(),
        Kind::Catalogue | Kind::Raw => p.parameters.clone(),
    };
    parts
        .extend(params.iter().map(|x| format!("{} {}{}", x.name, x.value, x.unit.as_deref().map(|u| format!(" {u}")).unwrap_or_default())));
    parts.join(" \u{1f} ").to_lowercase()
}

#[durable_object]
pub struct WorkspaceRoom {
    state: State,
    env: Env,
    /// INV-04: SQLite rows written while handling the current request (the free plan's daily
    /// budget counts these), reported in `X-Rows-Written`.
    writes: std::cell::Cell<usize>,
    /// Every year's tree, for writing categories beside part numbers; dropped when one is saved.
    trees: std::cell::RefCell<Option<std::rc::Rc<Codes>>>,
}

/// IPN-01: how categories are written beside part numbers (`27CAS`), from every year's tree.
#[derive(Default)]
pub(super) struct Codes(BTreeMap<u8, YearTree>);

impl Codes {
    pub(super) fn of(&self, year: u8, category_id: &str) -> Option<String> {
        self.0.get(&year).and_then(|t| t.code(category_id))
    }
}

/// The DO's SQL storage, counting rows written.
pub(super) struct Sql<'a> {
    inner: SqlStorage,
    writes: &'a std::cell::Cell<usize>,
}

impl Sql<'_> {
    pub(super) fn exec(&self, query: &str, bindings: impl Into<Option<Vec<SqlStorageValue>>>) -> Result<SqlCursor> {
        let cursor = self.inner.exec(query, bindings)?;
        // Statements that write run to completion here; reads report 0.
        self.writes.set(self.writes.get() + cursor.rows_written());
        Ok(cursor)
    }
}

fn reply<T: Serialize>(v: &T, status: u16) -> Result<Response> {
    Ok(Response::from_json(v)?.with_status(status))
}

fn fail(status: u16, message: impl Into<String>) -> Result<Response> {
    reply(&json!({ "error": message.into() }), status)
}

fn part_fail(e: PartError) -> Result<Response> {
    let status = match &e {
        PartError::Locked(_) | PartError::DraftExists(_) | PartError::Void | PartError::TrackingHasStock | PartError::AlreadyCurrent => 409,
        PartError::Ipn(IpnError::CounterExhausted(_)) => 409,
        _ => 400,
    };
    fail(status, e.to_string())
}

fn header(req: &Request, name: &str) -> String {
    req.headers().get(name).ok().flatten().unwrap_or_default()
}

fn id() -> Result<String> {
    new_id().map_err(|e| Error::RustError(e.message))
}

fn now() -> u64 {
    Date::now().as_millis()
}

/// The two-digit year a brand-new workspace starts with (IPN-04: admins change it later).
fn this_year() -> u8 {
    let d = worker::js_sys::Date::new_0();
    (d.get_utc_full_year() % 100) as u8
}

struct Caller {
    user_id: String,
    role: Option<WsRole>,
}

impl Caller {
    fn at_least(&self, min: WsRole) -> bool {
        self.role.is_some_and(|r| r >= min)
    }
}

impl WorkspaceRoom {
    fn sql(&self) -> Sql<'_> {
        Sql { inner: self.state.storage().sql(), writes: &self.writes }
    }

    fn init_schema(&self) -> Result<()> {
        let sql = self.sql();
        sql.exec("CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)", None)?;
        sql.exec(
            "CREATE TABLE IF NOT EXISTS trees (year INTEGER PRIMARY KEY, archived INTEGER NOT NULL DEFAULT 0, json TEXT NOT NULL)",
            None,
        )?;
        sql.exec(
            "CREATE TABLE IF NOT EXISTS parts (id TEXT PRIMARY KEY, number INTEGER NOT NULL UNIQUE, kind TEXT NOT NULL, name TEXT NOT NULL,
               ipn TEXT NOT NULL, category_id TEXT NOT NULL, year INTEGER NOT NULL, obsolete INTEGER NOT NULL, void INTEGER NOT NULL,
               search TEXT NOT NULL, updated_ms INTEGER NOT NULL, json TEXT NOT NULL)",
            None,
        )?;
        sql.exec("CREATE INDEX IF NOT EXISTS parts_category ON parts(year, category_id)", None)?;
        // IPN-06: which categories have parts filed under them, per year (freezes them).
        sql.exec("CREATE TABLE IF NOT EXISTS filed (year INTEGER NOT NULL, category_id TEXT NOT NULL, part_id TEXT NOT NULL, PRIMARY KEY (year, category_id, part_id))", None)?;
        // IPN-03: every IPN a part has had, for exact lookups.
        sql.exec("CREATE TABLE IF NOT EXISTS ipns (ipn TEXT PRIMARY KEY COLLATE NOCASE, part_id TEXT NOT NULL)", None)?;
        sql.exec(
            "CREATE TABLE IF NOT EXISTS ledger (seq INTEGER PRIMARY KEY, id TEXT NOT NULL UNIQUE, part_id TEXT, json TEXT NOT NULL)",
            None,
        )?;
        sql.exec("CREATE INDEX IF NOT EXISTS ledger_part ON ledger(part_id, seq)", None)?;
        // Derived indexes, rebuilt from a part's JSON every time it's saved (not records).
        sql.exec(
            "CREATE TABLE IF NOT EXISTS bom_edges (parent_id TEXT NOT NULL, parent_rev_id TEXT NOT NULL, child_id TEXT NOT NULL,
               PRIMARY KEY (parent_id, parent_rev_id, child_id))",
            None,
        )?;
        sql.exec("CREATE INDEX IF NOT EXISTS bom_edges_child ON bom_edges(child_id)", None)?;
        sql.exec(
            "CREATE TABLE IF NOT EXISTS mpns (mpn TEXT NOT NULL COLLATE NOCASE, part_id TEXT NOT NULL, PRIMARY KEY (mpn, part_id))",
            None,
        )?;
        self.init_stock_schema()?;
        self.init_make_schema()?;
        self.init_edits()?;
        Ok(())
    }

    /// INV-06: who last edited each part and stock item, and when, for the "edited by me" and
    /// "edited by anyone" orders. Derived (kept in step by `append` and stock postings); built
    /// once from the ledger and stock history when it first appears.
    fn init_edits(&self) -> Result<()> {
        let sql = self.sql();
        sql.exec(
            "CREATE TABLE IF NOT EXISTS edits (kind TEXT NOT NULL, id TEXT NOT NULL, user_id TEXT NOT NULL, ms INTEGER NOT NULL,
               PRIMARY KEY (kind, id, user_id))",
            None,
        )?;
        sql.exec("CREATE INDEX IF NOT EXISTS edits_by_id ON edits(kind, id, ms)", None)?;
        sql.exec("CREATE INDEX IF NOT EXISTS edits_by_user ON edits(user_id, ms)", None)?;
        #[derive(Deserialize)]
        struct Done {
            #[allow(dead_code)]
            value: String,
        }
        if sql.exec("SELECT value FROM meta WHERE key = 'edits_v1'", None)?.to_array::<Done>()?.is_empty() {
            sql.exec(
                "INSERT OR REPLACE INTO edits (kind, id, user_id, ms)
                 SELECT 'part', part_id, json_extract(json, '$.actor_user_id'), MAX(json_extract(json, '$.at_ms'))
                 FROM ledger WHERE part_id IS NOT NULL GROUP BY part_id, json_extract(json, '$.actor_user_id')",
                None,
            )?;
            sql.exec(
                "INSERT OR REPLACE INTO edits (kind, id, user_id, ms)
                 SELECT 'item', item_id, actor, MAX(ms) FROM (
                   SELECT item_id, actor, ms FROM stock_hist
                   UNION ALL
                   SELECT json_extract(json, '$.payload.item_id'), json_extract(json, '$.actor_user_id'), json_extract(json, '$.at_ms')
                   FROM ledger WHERE json_extract(json, '$.type') = 'stock.item_edited'
                 ) GROUP BY item_id, actor",
                None,
            )?;
            sql.exec("INSERT OR REPLACE INTO meta (key, value) VALUES ('edits_v1', '1')", None)?;
        }
        if sql.exec("SELECT value FROM meta WHERE key = 'numbers_v3'", None)?.to_array::<Done>()?.is_empty() {
            self.renumber_parts()?;
            sql.exec("INSERT OR REPLACE INTO meta (key, value) VALUES ('numbers_v3', '1')", None)?;
        }
        if sql.exec("SELECT value FROM meta WHERE key = 'codes_v1'", None)?.to_array::<Done>()?.is_empty() {
            self.modernize_codes()?;
            sql.exec("INSERT OR REPLACE INTO meta (key, value) VALUES ('codes_v1', '1')", None)?;
        }
        // IPN-01 (v0.3): part numbers lost their underscores (`S_00012_B` → `S00012B`); the old
        // ones stay as former numbers, so searches and anything printed still find the part.
        if sql.exec("SELECT value FROM meta WHERE key = 'numbers_v4'", None)?.to_array::<Done>()?.is_empty() {
            self.renumber_parts()?;
            sql.exec("INSERT OR REPLACE INTO meta (key, value) VALUES ('numbers_v4', '1')", None)?;
        }
        // PROC-04: procedures got a letter of their own; P, unless a part kind already has it.
        if sql.exec("SELECT value FROM meta WHERE key = 'procedure_letter_v1'", None)?.to_array::<Done>()?.is_empty() {
            if let Some(mut s) = self.settings()? {
                if s.scheme.free_procedure_letter() {
                    self.save_settings(&s)?;
                }
            }
            sql.exec("INSERT OR REPLACE INTO meta (key, value) VALUES ('procedure_letter_v1', '1')", None)?;
        }
        // RAW-17 (2026-12-16): filament is untracked unless it's flight-critical.
        if sql.exec("SELECT value FROM meta WHERE key = 'filament_untracked_v1'", None)?.to_array::<Done>()?.is_empty() {
            self.untrack_filament()?;
            sql.exec("INSERT OR REPLACE INTO meta (key, value) VALUES ('filament_untracked_v1', '1')", None)?;
        }
        Ok(())
    }

    /// RAW-17: filament made when every spool was a lot becomes untracked, once per workspace:
    /// the part's tracking changes (in its history), and its spools in stock at each place, filed
    /// the same way, merge into the oldest of them at a quantity-weighted price, recorded as
    /// transfers by the app. Stock already used keeps its lot, so its history still reads.
    fn untrack_filament(&self) -> Result<()> {
        use procedures_core::inv::stock::StockOp;
        let Some(settings) = self.settings()? else { return Ok(()) };
        #[derive(Deserialize)]
        struct Row {
            json: String,
            updated_ms: f64,
        }
        let rows = self
            .sql()
            .exec(
                "SELECT json, updated_ms FROM parts WHERE json_extract(json, '$.form') = 'filament' AND json_extract(json, '$.tracking') = 'lot'",
                None,
            )?
            .to_array::<Row>()?;
        for r in rows {
            let mut p: Part = serde_json::from_str(&r.json)?;
            if p.kind != Kind::Raw {
                continue;
            }
            let t = now();
            p.tracking = Tracking::None;
            p.tare = None;
            self.save_part(&p, r.updated_ms as u64)?;
            self.append(
                &settings,
                APP_ACTOR,
                t,
                LedgerBody::PartFieldSet {
                    part_id: p.id.clone(),
                    revision_id: None,
                    field: "tracking".into(),
                    old: json!("lot"),
                    new: json!("none"),
                },
            )?;
            let items = self.items_where(
                "part_id = ? AND status IN ('ok', 'damaged') AND location_id IS NOT NULL ORDER BY created_ms",
                vec![p.id.as_str().into()],
                10_000,
            )?;
            // Oldest first, so each place's survivor is the spool that's been there longest.
            let mut groups: BTreeMap<(String, String, bool), Vec<String>> = BTreeMap::new();
            for mut it in items {
                it.tracking = Tracking::None;
                it.lot = None;
                it.piece = None;
                it.tare = None;
                if it.status == Status::Ok && it.installed_in.is_none() {
                    let f = it.filed.as_ref().map_or((String::new(), false), |f| (f.category_id.clone(), f.reserved));
                    groups.entry((it.location_id.clone().unwrap_or_default(), f.0, f.1)).or_default().push(it.id.clone());
                }
                self.save_item(&it)?;
            }
            for ids in groups.values().filter(|ids| ids.len() > 1) {
                let all: Vec<_> = ids.iter().filter_map(|i| self.load_item(i).ok().flatten()).collect();
                let Some(first) = all.first() else { continue };
                // The merged spool's price, weighted by what each held, when they all had one.
                let total = all.iter().try_fold(Qty::ZERO, |a, i| a.checked_add(i.qty));
                let paid =
                    all.iter().try_fold(Qty::ZERO, |a, i| i.unit_price.and_then(|u| u.checked_mul(i.qty)).and_then(|x| a.checked_add(x)));
                if let (Some(total), Some(paid)) = (total, paid) {
                    if total.is_positive() {
                        let mut keep = first.clone();
                        keep.unit_price = paid.as_ratio().checked_div(total.as_ratio()).and_then(|r| r.to_qty()).or(keep.unit_price);
                        self.save_item(&keep)?;
                    }
                }
                let ops: Vec<StockOp> = all[1..]
                    .iter()
                    .filter(|i| i.qty.is_positive())
                    .map(|i| StockOp::Transfer { from_item_id: i.id.clone(), to_item_id: first.id.clone(), qty: i.qty })
                    .collect();
                if !ops.is_empty() {
                    let note = Some("Filament is no longer tracked by spool: spools here were merged (RAW-17)".to_string());
                    let _ = self.post(&settings, APP_ACTOR, ops, None, note)?;
                }
            }
        }
        Ok(())
    }

    /// STK-09: serials and lots given before they lost their leading zeros (`SN001`, `L0003-1`)
    /// are written the current way (`SN1`, `LT3-1`), once per workspace. Labels scan by their
    /// QR code, which names the item, so printed ones still open it. A code is left alone if its
    /// new form is already taken on that part.
    fn modernize_codes(&self) -> Result<()> {
        use procedures_core::inv::serials::Series;
        #[derive(Deserialize)]
        struct Row {
            id: String,
            part_id: String,
            serial: Option<String>,
            lot: Option<String>,
        }
        let sql = self.sql();
        let rows: Vec<Row> =
            sql.exec("SELECT id, part_id, serial, lot FROM items WHERE serial IS NOT NULL OR lot IS NOT NULL", None)?.to_array()?;
        let taken: std::collections::BTreeSet<(String, String)> =
            rows.iter().flat_map(|r| [r.serial.clone(), r.lot.clone()].into_iter().flatten().map(|c| (r.part_id.clone(), c))).collect();
        let fresh = |part: &str, c: Option<String>| c.filter(|c| !taken.contains(&(part.to_string(), c.clone())));
        for r in &rows {
            let serial = fresh(&r.part_id, r.serial.as_deref().and_then(|s| Series::Serial.modernize(s)));
            let lot = fresh(&r.part_id, r.lot.as_deref().and_then(|l| Series::Lot.modernize(l).or_else(|| Series::Batch.modernize(l))));
            if serial.is_none() && lot.is_none() {
                continue;
            }
            let Some(mut it) = self.load_item(&r.id)? else { continue };
            if let Some(s) = serial {
                it.serial = Some(s);
            }
            if let Some(l) = lot {
                it.lot = Some(l);
            }
            self.save_item(&it)?;
        }
        // Numbers held for runs that haven't finished become the item's code when they do.
        #[derive(Deserialize)]
        struct Held {
            part_id: String,
            series: String,
            number: String,
        }
        let held: Vec<Held> = sql.exec("SELECT part_id, series, number FROM reserved", None)?.to_array()?;
        for h in held {
            let new = match h.series.as_str() {
                "serial" => Series::Serial.modernize(&h.number),
                _ => Series::Lot.modernize(&h.number).or_else(|| Series::Batch.modernize(&h.number)),
            };
            if let Some(n) = fresh(&h.part_id, new) {
                sql.exec(
                    "UPDATE OR IGNORE reserved SET number = ? WHERE part_id = ? AND series = ? AND number = ?",
                    vec![n.into(), h.part_id.as_str().into(), h.series.as_str().into(), h.number.as_str().into()],
                )?;
            }
        }
        Ok(())
    }

    /// IPN-01: part numbers lost their year and category (`S26LAV_00012_A` → `S_00012_A`; v0.3 also drops the underscores, `S00012A`; the
    /// category is kept beside it, changeable), materials took M and recipes R. Done once per
    /// workspace: the letters move (unless an admin chose others), every part is renumbered with
    /// its number kept and its old IPNs kept so labels still scan, each part is filed where its
    /// number said, and a material's pieces are filed where the material was (RAW-12).
    fn renumber_parts(&self) -> Result<()> {
        let Some(mut settings) = self.settings()? else { return Ok(()) };
        let s = &mut settings.scheme;
        let before = s.clone();
        if s.raw_letter == 'R' && s.designed_letter != 'M' && s.catalogue_letter != 'M' {
            s.raw_letter = 'M';
        }
        let taken = [s.designed_letter, s.catalogue_letter, s.raw_letter];
        let free = |c: &char| !taken.contains(c);
        if !free(&s.mix_letter) || (s.mix_letter == 'M' && before.raw_letter == 'R') {
            s.mix_letter = ('R'..='Z').find(free).or_else(|| ('A'..='Z').find(free)).unwrap_or('R');
        }
        if *s != before {
            self.save_settings(&settings)?;
        }
        #[derive(Deserialize)]
        struct Row {
            json: String,
            updated_ms: f64,
        }
        let rows = self.sql().exec("SELECT json, updated_ms FROM parts", None)?.to_array::<Row>()?;
        for r in rows {
            let mut p: Part = serde_json::from_str(&r.json)?;
            let done = p.renumber(&settings.scheme);
            if let Some(w) = &done.material_was {
                let filing = json!({ "year": w.year, "category_id": w.category_id, "reserved": false }).to_string();
                self.sql().exec(
                    "UPDATE items SET json = json_set(json, '$.filed', json(?)) WHERE part_id = ? AND json_extract(json, '$.filed') IS NULL",
                    vec![filing.into(), p.id.as_str().into()],
                )?;
            }
            if done.changed {
                self.save_part(&p, r.updated_ms as u64)?;
            }
        }
        Ok(())
    }

    /// INV-06: `user` edited this part or item at `ms`.
    pub(super) fn touched(&self, kind: &str, id: &str, user: &str, ms: u64) -> Result<()> {
        self.sql().exec(
            "INSERT INTO edits (kind, id, user_id, ms) VALUES (?, ?, ?, ?)
             ON CONFLICT (kind, id, user_id) DO UPDATE SET ms = MAX(ms, excluded.ms)",
            vec![kind.into(), id.into(), user.into(), (ms as i64).into()],
        )?;
        Ok(())
    }

    fn settings(&self) -> Result<Option<Settings>> {
        #[derive(Deserialize)]
        struct Row {
            value: String,
        }
        Ok(match self.sql().exec("SELECT value FROM meta WHERE key = 'settings'", None)?.to_array::<Row>()?.pop() {
            Some(r) => Some(serde_json::from_str(&r.value)?),
            None => None,
        })
    }

    fn save_settings(&self, s: &Settings) -> Result<()> {
        self.sql().exec("INSERT OR REPLACE INTO meta (key, value) VALUES ('settings', ?)", vec![serde_json::to_string(s)?.into()])?;
        Ok(())
    }

    /// First use: default scheme, this year's stamp and an empty two-level tree.
    fn ensure(&self, workspace_id: &str) -> Result<Settings> {
        self.init_schema()?;
        if let Some(s) = self.settings()? {
            return Ok(s);
        }
        let s = Settings {
            workspace_id: workspace_id.to_string(),
            scheme: Scheme::default(),
            year: this_year(),
            next_number: 1,
            procedures: 0,
        };
        self.save_settings(&s)?;
        self.save_tree(&YearTree::empty(s.year, vec![1, 2]), false)?;
        Ok(s)
    }

    fn tree(&self, year: u8) -> Result<Option<(YearTree, bool)>> {
        #[derive(Deserialize)]
        struct Row {
            json: String,
            archived: i64,
        }
        Ok(match self.sql().exec("SELECT json, archived FROM trees WHERE year = ?", vec![(year as i64).into()])?.to_array::<Row>()?.pop() {
            Some(r) => Some((serde_json::from_str(&r.json)?, r.archived != 0)),
            None => None,
        })
    }

    fn save_tree(&self, t: &YearTree, archived: bool) -> Result<()> {
        self.trees.replace(None);
        self.sql().exec(
            "INSERT OR REPLACE INTO trees (year, archived, json) VALUES (?, ?, ?)",
            vec![(t.year as i64).into(), (archived as i64).into(), serde_json::to_string(t)?.into()],
        )?;
        Ok(())
    }

    fn current_tree(&self, s: &Settings) -> Result<YearTree> {
        Ok(self.tree(s.year)?.map(|(t, _)| t).unwrap_or_else(|| YearTree::empty(s.year, vec![1, 2])))
    }

    fn used(&self, year: u8) -> Result<BTreeMap<String, i64>> {
        #[derive(Deserialize)]
        struct Row {
            category_id: String,
            n: i64,
        }
        let rows: Vec<Row> = self
            .sql()
            .exec("SELECT category_id, COUNT(*) AS n FROM filed WHERE year = ? GROUP BY category_id", vec![(year as i64).into()])?
            .to_array()?;
        Ok(rows.into_iter().map(|r| (r.category_id, r.n)).collect())
    }

    /// IPN-01: a category as written beside a part number (`27CAS`), from its year's tree.
    pub(super) fn category_code(&self, year: u8, category_id: &str) -> Result<Option<String>> {
        Ok(self.codes()?.of(year, category_id))
    }

    pub(super) fn codes(&self) -> Result<std::rc::Rc<Codes>> {
        if let Some(c) = self.trees.borrow().as_ref() {
            return Ok(c.clone());
        }
        #[derive(Deserialize)]
        struct Row {
            json: String,
        }
        let rows: Vec<Row> = self.sql().exec("SELECT json FROM trees", None)?.to_array()?;
        let mut map = BTreeMap::new();
        for r in rows {
            let t: YearTree = serde_json::from_str(&r.json)?;
            map.insert(t.year, t);
        }
        let c = std::rc::Rc::new(Codes(map));
        self.trees.replace(Some(c.clone()));
        Ok(c)
    }

    /// A part's summary for a reply: with its category written as shown.
    pub(super) fn sum(&self, p: &Part, updated_ms: u64) -> Result<PartSummary> {
        let mut s = summary(p, updated_ms);
        s.category_code = self.codes()?.of(s.year, &s.category_id);
        Ok(s)
    }

    fn load_part(&self, part_id: &str) -> Result<Option<(Part, u64)>> {
        #[derive(Deserialize)]
        struct Row {
            json: String,
            updated_ms: i64,
        }
        Ok(match self.sql().exec("SELECT json, updated_ms FROM parts WHERE id = ?", vec![part_id.into()])?.to_array::<Row>()?.pop() {
            Some(r) => Some((serde_json::from_str(&r.json)?, r.updated_ms as u64)),
            None => None,
        })
    }

    /// Write a part, its summary columns, every IPN it has, and where it's filed.
    fn save_part(&self, p: &Part, now: u64) -> Result<PartSummary> {
        let sum = self.sum(p, now)?;
        let sql = self.sql();
        sql.exec(
            "INSERT OR REPLACE INTO parts (id, number, kind, name, ipn, category_id, year, obsolete, void, search, updated_ms, json)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            vec![
                p.id.as_str().into(),
                (p.number as i64).into(),
                p.kind_name().into(),
                p.name.as_str().into(),
                sum.ipn.as_str().into(),
                sum.category_id.as_str().into(),
                (sum.year as i64).into(),
                (p.obsolete as i64).into(),
                (p.void.is_some() as i64).into(),
                // IPN-01: its category as written (27LAV) finds it too.
                format!(
                    "{}{}",
                    search_text(p),
                    sum.category_code.as_deref().map(|c| format!(" \u{1f} {}", c.to_lowercase())).unwrap_or_default()
                )
                .into(),
                (now as i64).into(),
                serde_json::to_string(p)?.into(),
            ],
        )?;
        // Old numbers resolve too, so an old label scans and a re-import finds the part. The
        // first part to claim a number keeps it.
        for ipn in p.all_ipns().into_iter().chain(p.former_ipns.iter().map(|f| f.ipn.as_str())) {
            sql.exec("INSERT OR IGNORE INTO ipns (ipn, part_id) VALUES (?, ?)", vec![ipn.into(), p.id.as_str().into()])?;
        }
        // IPN-06: where it's filed now (a material: nowhere, its pieces are filed instead).
        sql.exec("DELETE FROM filed WHERE part_id = ?", vec![p.id.as_str().into()])?;
        if let Some((year, cat)) = p.filed() {
            sql.exec(
                "INSERT OR IGNORE INTO filed (year, category_id, part_id) VALUES (?, ?, ?)",
                vec![(year as i64).into(), cat.into(), p.id.as_str().into()],
            )?;
        }
        // The derived indexes: replaced wholesale, they only mirror the part's JSON.
        sql.exec("DELETE FROM bom_edges WHERE parent_id = ?", vec![p.id.as_str().into()])?;
        for r in &p.revisions {
            for l in &r.bom {
                for child in std::iter::once(&l.child_part_id).chain(l.substitutes.iter()) {
                    sql.exec(
                        "INSERT OR IGNORE INTO bom_edges (parent_id, parent_rev_id, child_id) VALUES (?, ?, ?)",
                        vec![p.id.as_str().into(), r.id.as_str().into(), child.as_str().into()],
                    )?;
                }
            }
        }
        self.save_minimum(p)?;
        sql.exec("DELETE FROM mpns WHERE part_id = ?", vec![p.id.as_str().into()])?;
        if p.kind == Kind::Catalogue {
            for mpn in std::iter::once(&p.mpn).chain(p.alternates.iter().map(|a| &a.mpn)).filter(|m| !m.trim().is_empty()) {
                sql.exec("INSERT OR IGNORE INTO mpns (mpn, part_id) VALUES (?, ?)", vec![mpn.trim().into(), p.id.as_str().into()])?;
            }
        }
        Ok(sum)
    }

    /// PART-23, STK-11: append a sealed entry to the chain.
    fn append(&self, s: &Settings, actor: &str, now: u64, body: LedgerBody) -> Result<LedgerEntry> {
        #[derive(Deserialize)]
        struct Row {
            json: String,
        }
        let last: Option<LedgerEntry> =
            match self.sql().exec("SELECT json FROM ledger ORDER BY seq DESC LIMIT 1", None)?.to_array::<Row>()?.pop() {
                Some(r) => Some(serde_json::from_str(&r.json)?),
                None => None,
            };
        let part_id = body.part_id().map(String::from);
        match (&part_id, &body) {
            (Some(p), _) => self.touched("part", p, actor, now)?,
            (None, LedgerBody::StockItemEdited { item_id, .. }) => self.touched("item", item_id, actor, now)?,
            _ => {}
        }
        let entry =
            LedgerEntry::seal(last.as_ref().map(|e| (e.seq, e.hash.as_str())), id()?, s.workspace_id.clone(), actor.to_string(), now, body);
        self.sql().exec(
            "INSERT INTO ledger (seq, id, part_id, json) VALUES (?, ?, ?, ?)",
            vec![
                (entry.seq as i64).into(),
                entry.id.as_str().into(),
                part_id.map_or(SqlStorageValue::Null, |p| p.into()),
                serde_json::to_string(&entry)?.into(),
            ],
        )?;
        Ok(entry)
    }

    /// PART-18, BOM-03/05: `roots` (as given, possibly changed in memory) and `extra` part ids,
    /// plus everything their BOMs and substitutes reach (PLAT-03: only what's needed).
    fn catalog_for(&self, roots: Vec<Part>, extra: &[String]) -> Result<(MemCatalog, BTreeMap<String, Part>)> {
        let mut cat = MemCatalog::default();
        let mut parts: BTreeMap<String, Part> = BTreeMap::new();
        let mut queue: Vec<Part> = Vec::new();
        for id in extra {
            if !roots.iter().any(|r| &r.id == id) {
                if let Some((p, _)) = self.load_part(id)? {
                    queue.push(p);
                }
            }
        }
        // Roots go last so they're taken first and win over their stored copies.
        queue.extend(roots);
        while let Some(p) = queue.pop() {
            if parts.contains_key(&p.id) || parts.len() > 2_000 {
                continue;
            }
            for r in &p.revisions {
                for l in &r.bom {
                    for id in std::iter::once(&l.child_part_id).chain(l.substitutes.iter()) {
                        if !parts.contains_key(id) && !queue.iter().any(|q| &q.id == id) {
                            if let Some((child, _)) = self.load_part(id)? {
                                queue.push(child);
                            }
                        }
                    }
                }
                cat.revisions.insert((p.id.clone(), r.id.clone()), p.rev_info(r));
            }
            cat.parts.insert(p.id.clone(), p.info());
            parts.insert(p.id.clone(), p);
        }
        Ok((cat, parts))
    }

    fn catalog_from(&self, root: &Part) -> Result<MemCatalog> {
        Ok(self.catalog_for(vec![root.clone()], &[])?.0)
    }

    /// BOM-01/02/05: a revision's BOM with each child's details, flags and roll-up.
    fn bom_view(&self, part: &Part, rev_id: &str) -> Result<Value> {
        let rev = part.revision(rev_id).expect("checked by caller");
        let (cat, parts) = self.catalog_for(vec![part.clone()], &[])?;
        let names = |ids: &BTreeSet<String>| -> Vec<Value> {
            ids.iter()
                .map(|id| parts.get(id).map_or(json!({ "id": id }), |p| json!({ "id": p.id, "ipn": p.current_ipn(), "name": p.name })))
                .collect()
        };
        let lines: Vec<Value> = rev
            .bom
            .iter()
            .map(|l| {
                let child = parts.get(&l.child_part_id);
                // RAW-09: a raw line's cost and mass are per blank.
                let (cost, mass) = match (&l.blank, cat.part(&l.child_part_id)) {
                    (Some(b), Some(info)) => {
                        let (m, c) = procedures_core::inv::bom::blank_rollup(info, b);
                        (c, m)
                    }
                    _ => {
                        let r = rollup(&cat, &(l.child_part_id.clone(), l.child_revision_id.clone()));
                        (r.missing_cost.is_empty().then_some(r.cost), r.missing_mass.is_empty().then_some(r.mass))
                    }
                };
                let (ipn, letter) = child.map(|c| ipn_and_letter(c, l.child_revision_id.as_deref())).unwrap_or_default();
                json!({
                    "line": l,
                    "child": child.map(|c| json!({
                        "id": c.id, "name": c.name, "kind": c.kind, "is_mix": c.is_mix, "form": c.effective_form().0,
                        "unit": c.effective_form().0.canonical_unit(), "ipn": ipn, "letter": letter,
                        "latest": c.latest_locked().map(|r| json!({ "id": r.id, "letter": r.letter })),
                        "obsolete": c.obsolete, "void": c.void.is_some(), "shape": c.shape,
                    })),
                    "flags": line_flags(&cat, l),
                    "unit_cost": cost, "unit_mass": mass,
                    // BOM-11: a split line carries its share of the child.
                    "ext_cost": cost.and_then(|c| c.checked_mul(l.rollup_factor())), "ext_mass": mass.and_then(|m| m.checked_mul(l.rollup_factor())),
                    "tracking": child.map(|c| c.tracking),
                    "substitutes": l.substitutes.iter().filter_map(|s| parts.get(s)).map(|p| json!({ "id": p.id, "ipn": p.current_ipn(), "name": p.name })).collect::<Vec<_>>(),
                })
            })
            .collect();
        let total = rollup(&cat, &(part.id.clone(), Some(rev_id.to_string())));
        Ok(json!({
            "revision_id": rev_id, "letter": rev.letter, "locked": rev.locked, "lines": lines,
            "total": { "cost": total.cost, "mass": total.mass, "missing_cost": names(&total.missing_cost), "missing_mass": names(&total.missing_mass) },
        }))
    }

    /// BOM-08: the catalog part a KiCad line means: by MPN (or an alternate's), else by name.
    fn kicad_match(&self, l: &KicadLine) -> Result<Option<String>> {
        #[derive(Deserialize)]
        struct Row {
            id: String,
        }
        let rows: Vec<Row> = if !l.mpn.is_empty() {
            self.sql()
                .exec(
                    "SELECT p.id AS id FROM mpns m JOIN parts p ON p.id = m.part_id WHERE m.mpn = ? AND p.void = 0 ORDER BY p.number LIMIT 1",
                    vec![l.mpn.trim().into()],
                )?
                .to_array()?
        } else {
            self.sql()
                .exec(
                    "SELECT id FROM parts WHERE kind = 'catalogue' AND void = 0 AND name = ? COLLATE NOCASE ORDER BY number LIMIT 1",
                    vec![kicad::suggested_name(l).into()],
                )?
                .to_array()?
        };
        Ok(rows.into_iter().next().map(|r| r.id))
    }

    /// PART-05: tracking can't change once a part has stock.
    fn has_stock(&self, part_id: &str) -> Result<bool> {
        self.part_has_stock(part_id)
    }

    // ---- Live updates ------------------------------------------------------------------------

    fn sessions(&self) -> Vec<(WebSocket, Session)> {
        self.state
            .get_websockets()
            .into_iter()
            .filter_map(|ws| ws.deserialize_attachment::<Session>().ok().flatten().map(|s| (ws, s)))
            .collect()
    }

    fn broadcast(&self, msg: &str) {
        for (ws, _) in self.sessions() {
            let _ = ws.send_with_str(msg);
        }
    }

    fn broadcast_part(&self, p: &Part, sum: &PartSummary) {
        self.broadcast(&json!({ "type": "part", "part": p, "summary": sum }).to_string());
    }

    /// Who has this part open, and which field each one holds (PART-22 presence).
    fn presence_json(&self, part_id: &str, now: u64) -> String {
        let people: Vec<Value> = self
            .sessions()
            .into_iter()
            .filter(|(_, s)| s.viewing.as_deref() == Some(part_id))
            .map(|(_, s)| {
                let field = s.lease.filter(|l| l.part_id == part_id && l.expires_ms > now).map(|l| l.field);
                json!({ "key": s.key, "user_id": s.user_id, "name": s.name, "field": field })
            })
            .collect();
        json!({ "type": "presence", "part_id": part_id, "people": people }).to_string()
    }

    fn broadcast_presence(&self, part_id: &str) {
        let msg = self.presence_json(part_id, now());
        for (ws, s) in self.sessions() {
            if s.viewing.as_deref() == Some(part_id) {
                let _ = ws.send_with_str(&msg);
            }
        }
    }

    async fn current_role(&self, ws: &WebSocket, session: &mut Session, workspace_id: &str) -> Result<Option<WsRole>> {
        let t = now();
        if t.saturating_sub(session.role_checked_ms) < ROLE_RECHECK_MS {
            return Ok(session.role);
        }
        let db = d1(&self.env).map_err(|e| Error::RustError(e.message))?;
        let user: Option<User> = first(
            &db,
            &format!("SELECT {USER_COLUMNS} FROM users u LEFT JOIN orgs o ON o.id = u.org_id WHERE u.id = ?1"),
            &[s(&session.user_id)],
        )
        .await
        .map_err(|e| Error::RustError(e.message))?;
        session.role = match user {
            Some(u) => crate::acl::workspace_for(&db, &u.id, workspace_id).await.map_err(|e| Error::RustError(e.message))?.and_then(|w| {
                let r = w.ws_role()?;
                // WS-09: archived workspaces are read-only.
                Some(if w.archived { WsRole::Viewer } else { r })
            }),
            None => None,
        };
        session.role_checked_ms = t;
        ws.serialize_attachment(&*session)?;
        Ok(session.role)
    }

    /// PROC-03, RUN-24: the categories this workspace's procedures and runs are filed under (they
    /// live in D1, not here).
    async fn filed_in_d1(&self, workspace_id: &str) -> Result<BTreeSet<String>> {
        #[derive(Deserialize)]
        struct R {
            category_id: String,
        }
        let db = d1(&self.env).map_err(|e| Error::RustError(e.message))?;
        let rows: Vec<R> = all(
            &db,
            "SELECT category_id FROM procedures WHERE workspace_id = ?1 AND category_id IS NOT NULL
             UNION SELECT r.category_id FROM runs r JOIN procedures p ON p.id = r.procedure_id WHERE p.workspace_id = ?1 AND r.category_id IS NOT NULL",
            &[s(workspace_id)],
        )
        .await
        .map_err(|e| Error::RustError(e.message))?;
        Ok(rows.into_iter().map(|r| r.category_id).collect())
    }

    /// PROC-04: give every procedure of this workspace that has no number yet the next numbers
    /// from the part counter, oldest first (new ones, ones moved in from another workspace, and
    /// once, those made before procedures were numbered). Two calls at once can both pick the
    /// same procedure; the second write is refused by `code IS NULL`, so it only skips numbers,
    /// which are never reused anyway.
    pub(super) async fn number_procedures(&self, workspace_id: &str) -> Result<u32> {
        #[derive(Deserialize)]
        struct R {
            id: String,
        }
        let db = d1(&self.env).map_err(|e| Error::RustError(e.message))?;
        let rows: Vec<R> = all(
            &db,
            "SELECT id FROM procedures WHERE workspace_id = ?1 AND code IS NULL ORDER BY created_ms, id LIMIT 500",
            &[s(workspace_id)],
        )
        .await
        .map_err(|e| Error::RustError(e.message))?;
        if rows.is_empty() {
            return Ok(0);
        }
        // Read the counter after the await: nothing else may have taken these numbers.
        let Some(mut settings) = self.settings()? else { return Ok(0) };
        let mut batch = Vec::new();
        for r in &rows {
            let n = settings.next_number;
            let code = settings.scheme.procedure_number(n).map_err(|e| Error::RustError(e.to_string()))?;
            settings.next_number += 1;
            settings.procedures += 1;
            batch.push(
                stmt(
                    &db,
                    "UPDATE procedures SET code = ?2, number = ?3 WHERE id = ?1 AND code IS NULL",
                    &[s(&r.id), s(&code), crate::db::n(u64::from(n))],
                )
                .map_err(|e| Error::RustError(e.message))?,
            );
        }
        self.save_settings(&settings)?;
        db.batch(batch).await?;
        Ok(rows.len() as u32)
    }

    /// IPN-07: a new year's tree has fresh ids; procedures and runs filed under a category move to
    /// its copy (they carry no codes, so nothing of theirs changes).
    async fn refile_in_d1(&self, workspace_id: &str, map: &BTreeMap<String, String>) -> Result<()> {
        let used = self.filed_in_d1(workspace_id).await?;
        let db = d1(&self.env).map_err(|e| Error::RustError(e.message))?;
        let mut batch = Vec::new();
        for (old, new) in map.iter().filter(|(old, _)| used.contains(*old)) {
            let args = [s(old), s(new), s(workspace_id)];
            batch.push(
                stmt(&db, "UPDATE procedures SET category_id = ?2 WHERE workspace_id = ?3 AND category_id = ?1", &args)
                    .map_err(|e| Error::RustError(e.message))?,
            );
            batch.push(
                stmt(&db, "UPDATE runs SET category_id = ?2 WHERE category_id = ?1 AND procedure_id IN (SELECT id FROM procedures WHERE workspace_id = ?3)", &args)
                    .map_err(|e| Error::RustError(e.message))?,
            );
        }
        if !batch.is_empty() {
            db.batch(batch).await?;
        }
        Ok(())
    }

    async fn audit(&self, actor: &str, action: &str, part_id: &str, details: Value) {
        self.audit_on(actor, action, "part", part_id, details).await;
    }

    /// TRC-08: also in the global audit log. Best effort: the ledger is the record of truth.
    pub(super) async fn audit_on(&self, actor: &str, action: &str, target_type: &str, target_id: &str, details: Value) {
        if let Ok(db) = d1(&self.env) {
            if let Ok(st) = audit(&db, now(), Some(actor), action, target_type, target_id, None, details) {
                let _ = st.run().await;
            }
        }
    }
}

// ---- Request bodies -------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SchemeChange {
    designed_letter: Option<char>,
    catalogue_letter: Option<char>,
    #[serde(default)]
    raw_letter: Option<char>,
    #[serde(default)]
    mix_letter: Option<char>,
    number_width: Option<u8>,
    #[serde(default)]
    procedure_letter: Option<char>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TreeBody {
    level_widths: Vec<u8>,
    categories: Vec<procedures_core::inv::ipn::Category>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct YearBody {
    year: u8,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FieldBody {
    field: String,
    #[serde(default)]
    revision_id: Option<String>,
    value: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartRevision {
    #[serde(default)]
    category_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Flag {
    value: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VoidBody {
    ipn: String,
    reason: String,
}

/// BOM-01: a line as the editor sends it; the quantity is in any unit the child accepts.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LineIn {
    #[serde(default)]
    id: Option<String>,
    child_part_id: String,
    #[serde(default)]
    child_revision_id: Option<String>,
    qty: String,
    #[serde(default)]
    unit: String,
    #[serde(default)]
    ref_des: String,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    substitutes: Vec<String>,
    /// RAW-09: a raw-material line's blank.
    #[serde(default)]
    blank: Option<procedures_core::inv::raw::Blank>,
    /// BOM-10: a serial child used up instead of fitted.
    #[serde(default)]
    used_up: bool,
    /// BOM-11: split out of the child (`qty` is then 1).
    #[serde(default)]
    split: Option<procedures_core::inv::bom::Split>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BomBody {
    lines: Vec<LineIn>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BumpBody {
    #[serde(default)]
    line_id: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KicadBody {
    csv: String,
    #[serde(default)]
    category_id: Option<String>,
    #[serde(default)]
    apply: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CategoryBody {
    category_id: String,
}

impl WorkspaceRoom {
    async fn handle(&self, mut req: Request) -> Result<Response> {
        let workspace_id = header(&req, "X-Workspace-Id");
        let settings = self.ensure(&workspace_id)?;
        let caller = Caller { user_id: header(&req, "X-Session-User"), role: WsRole::parse(&header(&req, "X-Session-Role")) };
        if !caller.at_least(WsRole::Viewer) {
            return fail(403, "no_access");
        }
        let url = req.url()?;
        let query = |k: &str| url.query_pairs().find(|(n, _)| n == k).map(|(_, v)| v.into_owned()).filter(|v| !v.is_empty());
        let path = req.path();
        let decoded: Vec<String> = path
            .split('/')
            .filter(|s| !s.is_empty())
            .map(|s| percent_encoding::percent_decode_str(s).decode_utf8_lossy().into_owned())
            .collect();
        let segs: Vec<&str> = decoded.iter().map(String::as_str).collect();
        let method = req.method();
        // Internal calls (the Run DO and the Worker's lock check) carry a header the
        // browser-facing forwarder never sets.
        let internal = header(&req, "X-Internal") == "1";
        // MAKE-02: anyone who can see a procedure can see what it makes and uses.
        let read_only_post = segs.as_slice() == ["make", "derive"];
        let write = !matches!(method, Method::Get) && !read_only_post && !internal;
        if write && !caller.at_least(WsRole::Editor) {
            return fail(403, "workspace editor access required");
        }
        if let Some(r) = self.make_route(&mut req, &settings, &caller, &segs, internal).await? {
            return Ok(r);
        }
        if let Some(r) = self.exchange_route(&mut req, &settings, &caller, &segs, &url).await? {
            return Ok(r);
        }
        if let Some(r) = self.stock_route(&mut req, &settings, &caller, &segs, &url).await? {
            return Ok(r);
        }

        match (method, segs.as_slice()) {
            (Method::Get, ["ws"]) => {
                let session = Session {
                    key: header(&req, "X-Session-Key"),
                    user_id: caller.user_id.clone(),
                    name: header(&req, "X-Session-Name"),
                    role: caller.role,
                    role_checked_ms: now(),
                    viewing: None,
                    lease: None,
                };
                let pair = WebSocketPair::new()?;
                self.state.accept_web_socket(&pair.server);
                pair.server.serialize_attachment(&session)?;
                pair.server.send_with_str(json!({ "type": "hello", "key": session.key, "role": session.role }).to_string())?;
                Response::from_websocket(pair.client)
            }

            // ---- Settings, years, category trees (§22) ----------------------------------------
            (Method::Get, ["settings"]) => {
                #[derive(Deserialize, Serialize)]
                struct Y {
                    year: i64,
                    archived: i64,
                }
                let years: Vec<Y> = self.sql().exec("SELECT year, archived FROM trees ORDER BY year", None)?.to_array()?;
                reply(
                    &json!({
                        "scheme": settings.scheme,
                        "year": settings.year,
                        "next_number": settings.next_number,
                        "max_number": settings.scheme.max_number(),
                        "parts": settings.next_number - 1 - settings.procedures,
                        "procedures": settings.procedures,
                        "raw_parts": self.sql().exec("SELECT 1 AS n FROM parts WHERE kind = 'raw' LIMIT 1", None)?.to_array::<Value>()?.len(),
                        "mix_parts": self.sql().exec("SELECT 1 AS n FROM parts WHERE json_extract(json, '$.is_mix') = 1 LIMIT 1", None)?.to_array::<Value>()?.len(),
                        "years": years.iter().map(|y| json!({ "year": y.year, "archived": y.archived != 0 })).collect::<Vec<_>>(),
                    }),
                    200,
                )
            }
            (Method::Patch, ["settings"]) => {
                if !caller.at_least(WsRole::Admin) {
                    return fail(403, "workspace admin access required");
                }
                let body: SchemeChange = req.json().await?;
                let mut next = settings.clone();
                // RAW-01: the raw letter came later than the others, so it stays open until the
                // first raw part exists (a workspace that already used R can pick another).
                let changes_raw = body.raw_letter.is_some_and(|c| c.to_ascii_uppercase() != settings.scheme.raw_letter);
                let others = body.designed_letter.is_some_and(|c| c.to_ascii_uppercase() != settings.scheme.designed_letter)
                    || body.catalogue_letter.is_some_and(|c| c.to_ascii_uppercase() != settings.scheme.catalogue_letter)
                    || body.number_width.is_some_and(|w| w != settings.scheme.number_width);
                if settings.next_number > 1 && others {
                    return fail(409, "the kind letters and number width are fixed once the first part or procedure is numbered");
                }
                if changes_raw
                    && !self.sql().exec("SELECT 1 AS n FROM parts WHERE kind = 'raw' LIMIT 1", None)?.to_array::<Value>()?.is_empty()
                {
                    return fail(409, "the material letter is fixed once the first material exists");
                }
                if let Some(c) = body.raw_letter {
                    next.scheme.raw_letter = c.to_ascii_uppercase();
                }
                // Likewise the mixture letter, until the first recipe.
                if body.mix_letter.is_some_and(|c| c.to_ascii_uppercase() != settings.scheme.mix_letter)
                    && !self
                        .sql()
                        .exec("SELECT 1 AS n FROM parts WHERE json_extract(json, '$.is_mix') = 1 LIMIT 1", None)?
                        .to_array::<Value>()?
                        .is_empty()
                {
                    return fail(409, "the recipe letter is fixed once the first recipe exists");
                }
                if let Some(c) = body.mix_letter {
                    next.scheme.mix_letter = c.to_ascii_uppercase();
                }
                // PROC-04: and the procedure letter, until the first procedure is numbered.
                if body.procedure_letter.is_some_and(|c| c.to_ascii_uppercase() != settings.scheme.procedure_letter)
                    && settings.procedures > 0
                {
                    return fail(409, "the procedure letter is fixed once the first procedure is numbered");
                }
                if let Some(c) = body.procedure_letter {
                    next.scheme.procedure_letter = c.to_ascii_uppercase();
                }
                if let Some(c) = body.designed_letter {
                    next.scheme.designed_letter = c.to_ascii_uppercase();
                }
                if let Some(c) = body.catalogue_letter {
                    next.scheme.catalogue_letter = c.to_ascii_uppercase();
                }
                if let Some(w) = body.number_width {
                    next.scheme.number_width = w;
                }
                if let Err(e) = next.scheme.validate() {
                    return fail(400, e.to_string());
                }
                let t = now();
                self.save_settings(&next)?;
                self.append(
                    &next,
                    &caller.user_id,
                    t,
                    LedgerBody::SettingsChanged { what: "scheme".into(), old: json!(settings.scheme), new: json!(next.scheme) },
                )?;
                self.broadcast(&json!({ "type": "tree", "year": next.year }).to_string());
                self.audit_on(
                    &caller.user_id,
                    "inventory.scheme_changed",
                    "workspace",
                    &settings.workspace_id,
                    json!({ "old": settings.scheme, "new": next.scheme }),
                )
                .await;
                reply(&json!({ "scheme": next.scheme }), 200)
            }
            (Method::Get, ["tree"]) => {
                let year = query("year").and_then(|y| y.parse::<u8>().ok()).unwrap_or(settings.year);
                let Some((tree, archived)) = self.tree(year)? else { return fail(404, "no tree for that year") };
                let used = self.used(year)?;
                // RAW-12: materials have no category; the parts page lists them as a row of their own.
                #[derive(Deserialize)]
                struct N {
                    n: i64,
                }
                let materials = self.sql().exec("SELECT COUNT(*) AS n FROM parts WHERE kind = 'raw' AND void = 0", None)?.one::<N>()?.n;
                // IPN-11: each category's prefix and how it's written beside a part number.
                let prefixes: BTreeMap<&str, Value> = tree
                    .categories
                    .iter()
                    .map(|c| (c.id.as_str(), json!({ "prefix": tree.prefix(&c.id).unwrap_or_default(), "code": tree.code(&c.id), "leaf": tree.is_leaf(&c.id) })))
                    .collect();
                // IPN-01: the next part's number, the same whatever its category.
                let next = |k: Kind, mix: bool| {
                    procedures_core::inv::ipn::format_part_ipn(
                        &settings.scheme,
                        k,
                        mix,
                        settings.next_number,
                        (k == Kind::Designed).then_some("A"),
                    )
                    .ok()
                };
                reply(
                    &json!({
                        "tree": tree, "archived": archived, "current": year == settings.year, "used": used, "materials": materials, "info": prefixes, "scheme": settings.scheme,
                        "next_designed": next(Kind::Designed, false), "next_catalogue": next(Kind::Catalogue, false),
                        "next_raw": next(Kind::Raw, false), "next_mix": next(Kind::Designed, true),
                    }),
                    200,
                )
            }
            (Method::Put, ["tree"]) => {
                if !caller.at_least(WsRole::Admin) {
                    return fail(403, "workspace admin access required");
                }
                let body: TreeBody = req.json().await?;
                let old = self.current_tree(&settings)?;
                let next = YearTree { year: settings.year, level_widths: body.level_widths, categories: body.categories };
                let parts: BTreeSet<String> = self.used(settings.year)?.into_keys().collect();
                // RAW-12: a category raw pieces are filed in is in use too.
                let mut pieces: BTreeSet<String> = self.pieces_filed(settings.year)?.into_iter().collect();
                // PROC-03, RUN-24: so is one procedures or runs are filed under.
                pieces.extend(self.filed_in_d1(&settings.workspace_id).await?);
                if let Err(e) = old.check_edit(&next, &parts, &pieces) {
                    return fail(400, e.to_string());
                }
                let t = now();
                self.save_tree(&next, false)?;
                // IPN-01: parts in a category whose code changed are found by the new one.
                let recoded: Vec<&String> = parts.iter().filter(|c| old.code(c) != next.code(c)).collect();
                for cat in recoded {
                    #[derive(Deserialize)]
                    struct Row {
                        part_id: String,
                    }
                    let rows: Vec<Row> = self
                        .sql()
                        .exec(
                            "SELECT part_id FROM filed WHERE year = ? AND category_id = ?",
                            vec![(settings.year as i64).into(), cat.as_str().into()],
                        )?
                        .to_array()?;
                    for r in rows {
                        if let Some((p, u)) = self.load_part(&r.part_id)? {
                            self.save_part(&p, u)?;
                        }
                    }
                }
                self.append(
                    &settings,
                    &caller.user_id,
                    t,
                    LedgerBody::SettingsChanged { what: format!("tree.{}", settings.year), old: json!(old), new: json!(next) },
                )?;
                self.broadcast(&json!({ "type": "tree", "year": settings.year }).to_string());
                self.audit_on(
                    &caller.user_id,
                    "inventory.categories_changed",
                    "workspace",
                    &settings.workspace_id,
                    json!({ "year": settings.year, "categories": next.categories.len() }),
                )
                .await;
                reply(&json!({ "tree": next }), 200)
            }
            (Method::Post, ["year"]) => {
                if !caller.at_least(WsRole::Admin) {
                    return fail(403, "workspace admin access required");
                }
                let body: YearBody = req.json().await?;
                if body.year > 99 || body.year <= settings.year {
                    return fail(400, format!("the new year stamp must be after {:02} (two digits)", settings.year));
                }
                // IPN-07: copy the tree, unfrozen; archive the old one read-only.
                let old = self.current_tree(&settings)?;
                let mut fresh_ids = Vec::new();
                for _ in 0..old.categories.len() {
                    fresh_ids.push(id()?);
                }
                let mut it = fresh_ids.into_iter();
                let (copy, map) = old.copy_for_year(body.year, || it.next().unwrap_or_default());
                let mut next = settings.clone();
                next.year = body.year;
                let t = now();
                self.save_tree(&old, true)?;
                self.save_tree(&copy, false)?;
                self.save_settings(&next)?;
                // PROC-03, RUN-24: procedures and runs follow their categories into the new tree.
                self.refile_in_d1(&settings.workspace_id, &map).await?;
                self.append(
                    &next,
                    &caller.user_id,
                    t,
                    LedgerBody::SettingsChanged { what: "year".into(), old: json!(settings.year), new: json!(next.year) },
                )?;
                self.broadcast(&json!({ "type": "tree", "year": next.year }).to_string());
                self.audit_on(
                    &caller.user_id,
                    "inventory.year_started",
                    "workspace",
                    &settings.workspace_id,
                    json!({ "old": settings.year, "new": next.year }),
                )
                .await;
                reply(&json!({ "year": next.year }), 200)
            }

            // UI-09: the parts and stock items I edited last, newest first, for Home. Voided parts
            // and items no longer in stock (used up, scrapped) are left out.
            (Method::Get, ["recent"]) => {
                #[derive(Deserialize)]
                struct Edit {
                    kind: String,
                    id: String,
                    ms: i64,
                }
                let edits: Vec<Edit> = self
                    .sql()
                    .exec(
                        "SELECT kind, id, ms FROM edits WHERE user_id = ? ORDER BY ms DESC LIMIT 40",
                        vec![caller.user_id.as_str().into()],
                    )?
                    .to_array()?;
                let locs = self.locations()?;
                let mut parts = BTreeMap::new();
                let mut out = Vec::new();
                for e in edits {
                    if out.len() >= RECENT_LIMIT {
                        break;
                    }
                    match e.kind.as_str() {
                        "part" => {
                            if let Some((p, u)) = self.load_part(&e.id)? {
                                // Retired parts (void or obsolete) aren't something to go back to.
                                if p.void.is_none() && !p.obsolete {
                                    out.push(json!({ "kind": "part", "ms": e.ms, "part": self.sum(&p, u)? }));
                                }
                            }
                        }
                        "item" => {
                            if let Some(it) = self.load_item(&e.id)? {
                                if !matches!(it.status, Status::Scrapped | Status::Consumed) {
                                    out.push(json!({ "kind": "item", "ms": e.ms, "view": self.item_view(&it, &locs, &mut parts)? }));
                                }
                            }
                        }
                        _ => {}
                    }
                }
                reply(&out, 200)
            }

            // ---- Parts (§21) ----------------------------------------------------------------
            (Method::Get, ["parts"]) => {
                let mut sql = String::from("SELECT json, updated_ms FROM parts WHERE 1 = 1");
                let mut args: Vec<SqlStorageValue> = Vec::new();
                if query("void").is_none() {
                    sql += " AND void = 0";
                }
                if query("obsolete").is_none() {
                    sql += " AND obsolete = 0";
                }
                // PART-03: a recipe is its own kind in the list (stored as a designed part).
                match query("kind").as_deref() {
                    Some("recipe") => sql += " AND kind = 'designed' AND json_extract(json, '$.is_mix') = 1",
                    Some("designed") => sql += " AND kind = 'designed' AND COALESCE(json_extract(json, '$.is_mix'), 0) = 0",
                    Some(k) => {
                        sql += " AND kind = ?";
                        args.push(k.into());
                    }
                    None => {}
                }
                if let Some(c) = query("category") {
                    // A category and everything under it: the client sends the leaf ids.
                    let ids: Vec<&str> = c.split(',').take(500).collect();
                    sql += &format!(" AND category_id IN ({})", vec!["?"; ids.len()].join(","));
                    args.extend(ids.into_iter().map(SqlStorageValue::from));
                }
                if let Some(q) = query("q") {
                    let q = q.trim().to_lowercase();
                    if q.chars().count() > 200 {
                        return fail(400, "search is too long");
                    }
                    let like = format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
                    match parse_bare_number(&q) {
                        Some(n) => {
                            sql += " AND (search LIKE ? ESCAPE '\\' OR number = ?)";
                            args.push(like.into());
                            args.push((n as i64).into());
                        }
                        None => {
                            sql += " AND search LIKE ? ESCAPE '\\'";
                            args.push(like.into());
                        }
                    }
                }
                // PART-06: parameter filters, `param=Name=value` (repeatable), checked on the parts
                // themselves, so read further than one page before filtering.
                let filters: Vec<(String, String)> = url
                    .query_pairs()
                    .filter(|(k, _)| k == "param")
                    .filter_map(|(_, v)| v.split_once('=').map(|(n, w)| (n.trim().to_string(), w.trim().to_string())))
                    .filter(|(n, w)| !n.is_empty() && !w.is_empty())
                    .take(10)
                    .collect();
                // TRC-05: the same list as CSV.
                let as_csv = query("format").as_deref() == Some("csv");
                // INV-06: the order the user picked (an unknown one is the default, newest first).
                // SQL can't compare names naturally ("Bolt 9" before "bolt 10"), so a name order
                // reads every match and sorts here.
                let order = query("sort").and_then(|s| PartSort::parse(&s)).unwrap_or_default();
                let by_name = !as_csv && matches!(order, PartSort::Name | PartSort::NameDesc);
                let cap = if as_csv || by_name { 10_000 } else { LIST_LIMIT };
                let limit = if filters.is_empty() && !as_csv && !by_name { LIST_LIMIT } else { 10_000 };
                sql += &format!(" ORDER BY {} LIMIT {limit}", order.sql());
                if order == PartSort::Mine {
                    args.push(caller.user_id.as_str().into());
                }
                #[derive(Deserialize)]
                struct Row {
                    json: String,
                    updated_ms: i64,
                }
                let rows: Vec<Row> = self.sql().exec(&sql, args)?.to_array()?;
                let mut out = Vec::with_capacity(rows.len().min(LIST_LIMIT as usize));
                let mut full = Vec::new();
                for r in rows {
                    let p: Part = serde_json::from_str(&r.json)?;
                    // A designed part is filtered on its newest revision's parameters.
                    let params = match p.kind {
                        Kind::Designed => p.revisions.last().map_or(&[][..], |r| &r.parameters[..]),
                        Kind::Catalogue | Kind::Raw => &p.parameters[..],
                    };
                    if filters.iter().all(|(n, w)| param_matches(params, n, w)) {
                        if as_csv {
                            full.push((p, r.updated_ms as u64));
                        } else {
                            out.push(self.sum(&p, r.updated_ms as u64)?);
                        }
                        if out.len() + full.len() >= cap as usize {
                            break;
                        }
                    }
                }
                if as_csv {
                    full.sort_by(|a, b| a.0.current_ipn().cmp(b.0.current_ipn()));
                    return self.parts_csv(full);
                }
                if by_name {
                    out.sort_by(|a, b| {
                        let o = natural_cmp(&a.name, &b.name);
                        let o = if order == PartSort::NameDesc { o.reverse() } else { o };
                        o.then_with(|| b.number.cmp(&a.number))
                    });
                    out.truncate(LIST_LIMIT as usize);
                }
                reply(&out, 200)
            }
            // RAW-16: raw materials that are probably the one about to be made: the same shape (or
            // both liquids) and a name that says the same material. A hint for the person creating
            // it, who may still go ahead.
            (Method::Get, ["parts", "similar-materials"]) => {
                let name = query("name").unwrap_or_default();
                // A liquid or filament (RAW-15/17) has no shape: it's compared by its form.
                let asked = query("shape").unwrap_or_default();
                let (shape, form) = match asked.as_str() {
                    "liquid" | "filament" => (None, Some(asked.clone())),
                    _ => (Some(asked.clone()), None),
                };
                let wanted = material_name(&name);
                #[derive(Deserialize)]
                struct Row {
                    id: String,
                    name: String,
                    ipn: String,
                    obsolete: i64,
                    shape: Option<String>,
                    form: Option<String>,
                }
                let rows = self
                    .sql()
                    .exec(
                        "SELECT id, name, ipn, obsolete, json_extract(json, '$.shape') AS shape, json_extract(json, '$.form') AS form FROM parts WHERE kind = 'raw' AND void = 0",
                        None,
                    )?
                    .to_array::<Row>()?;
                let mut out: Vec<serde_json::Value> = rows
                    .into_iter()
                    .filter(|r| r.shape == shape && (form.is_none() || r.form == form) && similar(&wanted, &material_name(&r.name)))
                    .map(|r| json!({ "id": r.id, "name": r.name, "ipn": r.ipn, "obsolete": r.obsolete != 0, "shape": r.shape }))
                    .collect();
                out.truncate(10);
                reply(&json!({ "parts": out }), 200)
            }
            // RAW-17: the integration suite runs the one-time filament conversion again, on
            // filament it made lot-tracked. Only where test sign-in is on (never in production).
            (Method::Post, ["test", "untrack-filament"])
                if self.env.var("TEST_LOGIN").map(|v| v.to_string()).unwrap_or_default() == "enabled" =>
            {
                self.untrack_filament()?;
                reply(&json!({ "ok": true }), 200)
            }
            (Method::Post, ["parts"]) => {
                let new: NewPart = match req.json().await {
                    Ok(n) => n,
                    Err(e) => return fail(400, format!("bad part: {e}")),
                };
                let tree = self.current_tree(&settings)?;
                // PART-06: the form must fill in what the category requires.
                let missing = missing_required(&tree.param_templates(&new.category_id), &new.parameters);
                if !missing.is_empty() {
                    return part_fail(PartError::MissingParameters(missing));
                }
                let (part, next_number) = match create(&settings.scheme, &tree, settings.next_number, new, id()?, id()?) {
                    Ok(x) => x,
                    Err(e) => return part_fail(e),
                };
                let mut next = settings.clone();
                next.next_number = next_number;
                let t = now();
                self.save_settings(&next)?;
                let sum = self.save_part(&part, t)?;
                self.append(
                    &next,
                    &caller.user_id,
                    t,
                    LedgerBody::PartCreated { part_id: part.id.clone(), ipn: sum.ipn.clone(), snapshot: json!(part) },
                )?;
                self.broadcast(&json!({ "type": "parts" }).to_string());
                self.audit(&caller.user_id, "part.created", &part.id, json!({ "ipn": sum.ipn, "name": part.name })).await;
                reply(&json!({ "part": part, "summary": sum }), 201)
            }
            (Method::Get, ["ipn", ipn]) => {
                #[derive(Deserialize)]
                struct Row {
                    part_id: String,
                }
                match self.sql().exec("SELECT part_id FROM ipns WHERE ipn = ?", vec![(*ipn).into()])?.to_array::<Row>()?.pop() {
                    Some(r) => reply(&json!({ "part_id": r.part_id }), 200),
                    None => fail(404, "no part has that number"),
                }
            }
            (Method::Get, ["ledger", "verify"]) => {
                #[derive(Deserialize)]
                struct Row {
                    json: String,
                }
                let rows: Vec<Row> = self.sql().exec("SELECT json FROM ledger ORDER BY seq", None)?.to_array()?;
                // Each entry is checked as it was written, not as this build would write it.
                let texts: Vec<&str> = rows.iter().map(|r| r.json.as_str()).collect();
                match verify_stored(&texts, GENESIS) {
                    Ok(()) => {
                        let head = match texts.last() {
                            Some(t) => Some(serde_json::from_str::<LedgerEntry>(t)?.hash),
                            None => None,
                        };
                        reply(&json!({ "ok": true, "entries": texts.len(), "head": head }), 200)
                    }
                    Err(seq) => reply(&json!({ "ok": false, "broken_at": seq }), 200),
                }
            }
            (_, ["parts", part_id, rest @ ..]) => {
                let Some((mut part, updated)) = self.load_part(part_id)? else { return fail(404, "no such part") };
                let t = now();
                let before = part.clone();
                // Parts created along the way (KiCad import), audited once everything is written.
                let mut created_audit: Vec<(String, String)> = Vec::new();
                let (action, body): (&str, LedgerBody) = match (req.method(), rest) {
                    (Method::Get, []) => {
                        let ipns = part.all_ipns().into_iter().map(String::from).collect::<Vec<_>>();
                        let copied_from = match &part.copied_from {
                            Some(c) => self.load_part(c)?.map(|(p, _)| json!({ "id": p.id, "ipn": p.current_ipn(), "name": p.name })),
                            None => None,
                        };
                        return reply(
                            &json!({ "part": part, "summary": self.sum(&part, updated)?, "ipns": ipns, "copied_from": copied_from, "has_stock": self.has_stock(part_id)? }),
                            200,
                        );
                    }
                    (Method::Get, ["history"]) => {
                        #[derive(Deserialize)]
                        struct Row {
                            json: String,
                        }
                        let rows: Vec<Row> = self
                            .sql()
                            .exec("SELECT json FROM ledger WHERE part_id = ? ORDER BY seq DESC LIMIT 500", vec![(*part_id).into()])?
                            .to_array()?;
                        let entries: Vec<LedgerEntry> =
                            rows.iter().map(|r| serde_json::from_str(&r.json)).collect::<std::result::Result<_, _>>()?;
                        return reply(&entries, 200);
                    }
                    (Method::Patch, []) => {
                        let b: FieldBody = match req.json().await {
                            Ok(b) => b,
                            Err(e) => return fail(400, format!("bad change: {e}")),
                        };
                        let old = match part.apply_field(&b.field, b.revision_id.as_deref(), b.value.clone(), self.has_stock(part_id)?) {
                            Ok(o) => o,
                            Err(e) => return part_fail(e),
                        };
                        // PART-06: a required parameter can't be cleared while filed where it's required.
                        if b.field == "parameters" {
                            let (year, category) = part.filed().map_or((settings.year, String::new()), |(y, c)| (y, c.to_string()));
                            let (before, after) = match b.revision_id.as_deref().and_then(|r| part.revision(r)) {
                                Some(r) => (before.revision(&r.id).map(|x| x.parameters.clone()).unwrap_or_default(), r.parameters.clone()),
                                None => (before.parameters.clone(), part.parameters.clone()),
                            };
                            if let Some((tree, _)) = self.tree(year)? {
                                if let Err(e) = check_required(&tree.param_templates(&category), &before, &after) {
                                    return part_fail(e);
                                }
                            }
                        }
                        if old == b.value {
                            return reply(&json!({ "part": part, "summary": self.sum(&part, updated)?, "changed": false }), 200);
                        }
                        let new = match &b.revision_id {
                            Some(r)
                                if procedures_core::inv::part::field_scope(&b.field)
                                    == Some(procedures_core::inv::part::FieldScope::Revision)
                                    && part.kind == Kind::Designed =>
                            {
                                let rev = part.revision(r).expect("checked");
                                json!(serde_json::to_value(rev)?.get(&b.field).cloned())
                            }
                            _ => serde_json::to_value(&part)?.get(&b.field).cloned().unwrap_or(Value::Null),
                        };
                        let rev = if procedures_core::inv::part::field_scope(&b.field)
                            == Some(procedures_core::inv::part::FieldScope::Revision)
                        {
                            b.revision_id.clone()
                        } else {
                            None
                        };
                        ("", LedgerBody::PartFieldSet { part_id: part.id.clone(), revision_id: rev, field: b.field, old, new })
                    }
                    (Method::Post, ["revisions"]) => {
                        let b: StartRevision = req.json().await.unwrap_or(StartRevision { category_id: None });
                        let tree = self.current_tree(&settings)?;
                        let rev_id = id()?;
                        let (letter, ipn) = match part.start_revision(&settings.scheme, &tree, b.category_id.as_deref(), rev_id.clone()) {
                            Ok(r) => (r.letter.clone(), r.ipn.clone()),
                            Err(e) => return part_fail(e),
                        };
                        (
                            "part.revision_started",
                            LedgerBody::RevisionStarted { part_id: part.id.clone(), revision_id: rev_id, letter, ipn },
                        )
                    }
                    (Method::Post, ["revisions", rev_id, "lock"]) => {
                        let tree = self.current_tree(&settings)?;
                        let cat = self.catalog_from(&part)?;
                        if let Err(e) = part.lock(&cat as &dyn Catalog, &tree, rev_id) {
                            return part_fail(e);
                        }
                        let rev = part.revision(rev_id).expect("locked");
                        let hash = procedures_core::hash::sha256_tagged(serde_json::to_string(rev)?.as_bytes());
                        (
                            "part.revision_locked",
                            LedgerBody::RevisionLocked { part_id: part.id.clone(), revision_id: rev_id.to_string(), content_hash: hash },
                        )
                    }
                    (Method::Post, ["revisions", rev_id, "inactive"]) => {
                        let b: Flag = req.json().await?;
                        if let Err(e) = part.set_draft_inactive(rev_id, b.value) {
                            return part_fail(e);
                        }
                        (
                            "part.revision_inactive_set",
                            LedgerBody::RevisionInactiveSet {
                                part_id: part.id.clone(),
                                revision_id: rev_id.to_string(),
                                inactive: b.value,
                            },
                        )
                    }
                    (Method::Post, ["obsolete"]) => {
                        let b: Flag = req.json().await?;
                        if part.void.is_some() {
                            return part_fail(PartError::Void);
                        }
                        if part.obsolete == b.value {
                            return reply(&json!({ "part": part, "summary": self.sum(&part, updated)?, "changed": false }), 200);
                        }
                        part.obsolete = b.value;
                        ("part.obsolete_set", LedgerBody::PartObsoleteSet { part_id: part.id.clone(), obsolete: b.value })
                    }
                    (Method::Post, ["void"]) => {
                        if !caller.at_least(WsRole::Admin) {
                            return fail(403, "only workspace admins can void a part");
                        }
                        let b: VoidBody = req.json().await?;
                        if let Err(e) = part.void(&b.ipn, &b.reason, &caller.user_id, t) {
                            return part_fail(e);
                        }
                        ("part.voided", LedgerBody::PartVoided { part_id: part.id.clone(), reason: b.reason.trim().to_string() })
                    }
                    // IPN-01: file it in another category of this year's tree; the number stays.
                    (Method::Post, ["category"]) if part.kind == Kind::Raw => {
                        // RAW-13: a material has no category; this sets (or, with "", clears) the
                        // one its pieces are filed in unless someone picks another.
                        let b: CategoryBody = req.json().await?;
                        let tree = self.current_tree(&settings)?;
                        let was = match part.set_piece_category(&tree, &b.category_id) {
                            Ok(w) => w,
                            Err(e) => return part_fail(e),
                        };
                        let from = match &was {
                            Some(w) => self.category_code(w.year, &w.category_id)?,
                            None => None,
                        };
                        let to = part.piece_category.as_ref().and_then(|p| tree.code(&p.category_id));
                        ("part.piece_category_set", LedgerBody::PieceCategorySet { part_id: part.id.clone(), from, to })
                    }
                    (Method::Post, ["category"]) => {
                        let b: CategoryBody = req.json().await?;
                        let tree = self.current_tree(&settings)?;
                        let was = match part.move_to(&tree, &b.category_id) {
                            Ok(w) => w,
                            Err(e) => return part_fail(e),
                        };
                        let from = match &was {
                            Some(w) => self.category_code(w.year, &w.category_id)?,
                            None => None,
                        };
                        let to = tree.code(&b.category_id).unwrap_or_default();
                        (
                            "part.moved",
                            LedgerBody::PartMoved {
                                part_id: part.id.clone(),
                                from,
                                to,
                                from_id: was.map(|w| w.category_id),
                                to_id: b.category_id.clone(),
                            },
                        )
                    }
                    (Method::Get, ["where-used"]) => {
                        // PART-20, BOM-02: every part whose BOM (any revision) uses this one.
                        #[derive(Deserialize)]
                        struct Row {
                            parent_id: String,
                            parent_rev_id: String,
                        }
                        let rows: Vec<Row> = self
                            .sql()
                            .exec(
                                "SELECT DISTINCT parent_id, parent_rev_id FROM bom_edges WHERE child_id = ? LIMIT 2000",
                                vec![(*part_id).into()],
                            )?
                            .to_array()?;
                        let mut by: BTreeMap<String, Vec<String>> = BTreeMap::new();
                        for r in rows {
                            by.entry(r.parent_id).or_default().push(r.parent_rev_id);
                        }
                        let mut out = Vec::new();
                        for (pid, revs) in by {
                            if let Some((p, u)) = self.load_part(&pid)? {
                                let using: Vec<_> = p.revisions.iter().filter(|r| revs.contains(&r.id)).collect();
                                let letters: Vec<&str> = using.iter().map(|r| r.letter.as_str()).collect();
                                // BOM-06: how many of the latest revision that uses it this part's
                                // available stock (STK-07) alone would make, ignoring the other lines
                                // and substitutes. A mix's BOM is per unit of the mix, so it's an amount.
                                // RAW-09: a raw line counts the blanks its pieces give.
                                type PerKey<'a> = (Option<&'a str>, Option<&'a procedures_core::inv::raw::Blank>);
                                let mut per: BTreeMap<PerKey, Qty> = BTreeMap::new();
                                // BOM-11: a split line counts the parts each one gives, not a quantity.
                                let mut split = None;
                                for l in using.last().map_or(&[][..], |r| r.bom.as_slice()).iter().filter(|l| l.child_part_id == *part_id) {
                                    if l.split.is_some() {
                                        split = Some(l);
                                        continue;
                                    }
                                    let q = per.entry((l.child_revision_id.as_deref(), l.blank.as_ref())).or_default();
                                    *q = q.checked_add(l.qty).unwrap_or(*q);
                                }
                                let mut enough: Option<i128> = None;
                                let users = self.paths_of([&p])?;
                                for ((rev, blank), q) in &per {
                                    if q.is_positive() {
                                        let can = self.available_for(part_id, *rev, *blank, &users)?.0.micro() / q.micro();
                                        enough = Some(enough.map_or(can, |e| e.min(can)));
                                    }
                                }
                                if let Some(l) = split {
                                    let have = self.available_for(part_id, l.child_revision_id.as_deref(), l.blank.as_ref(), &users)?.0;
                                    let can = l.enough_for(have);
                                    enough = Some(enough.map_or(can, |e| e.min(can)));
                                }
                                let per_one = per.values().try_fold(Qty::ZERO, |a, q| a.checked_add(*q));
                                let blanks: Vec<_> = per.keys().filter_map(|(_, b)| *b).collect();
                                out.push(json!({
                                    "part": self.sum(&p, u)?,
                                    "revisions": letters,
                                    "per": per_one,
                                    "enough_for": enough.map(|e| e.to_string()),
                                    "unit": p.effective_form().0.canonical_unit(),
                                    "is_mix": p.is_mix,
                                    "blanks": blanks,
                                    "split": split.and_then(|l| l.split.clone()),
                                }));
                            }
                        }
                        return reply(&out, 200);
                    }
                    (Method::Get, ["revisions", rev_id, "bom"]) => {
                        if part.revision(rev_id).is_none() {
                            return fail(404, "no such revision");
                        }
                        return reply(&self.bom_view(&part, rev_id)?, 200);
                    }
                    (Method::Get, ["revisions", rev_id, "bom.csv"]) => {
                        // BOM-07: indented (default) or flattened.
                        let Some(rev) = part.revision(rev_id) else { return fail(404, "no such revision") };
                        let (cat, parts) = self.catalog_for(vec![part.clone()], &[])?;
                        let label = |k: &Key| {
                            let p = parts.get(&k.0);
                            let (ipn, rev) = p.map(|p| ipn_and_letter(p, k.1.as_deref())).unwrap_or_default();
                            Label {
                                ipn,
                                name: p.map(|p| p.name.clone()).unwrap_or_default(),
                                rev,
                                unit: p.map(|p| p.effective_form().0.canonical_unit().to_string()).unwrap_or_default(),
                            }
                        };
                        let key: Key = (part.id.clone(), Some(rev_id.to_string()));
                        let flat = query("mode").as_deref() == Some("flat");
                        let body = if flat { export::flattened(&cat, &key, &label) } else { export::indented(&cat, &key, &label) };
                        let headers = Headers::new();
                        headers.set("Content-Type", "text/csv; charset=utf-8")?;
                        let file = format!(
                            "{}-bom-{}.csv",
                            rev.ipn.replace(|c: char| !c.is_ascii_alphanumeric() && c != '_', ""),
                            if flat { "flat" } else { "indented" }
                        );
                        headers.set("Content-Disposition", &format!("attachment; filename=\"{file}\""))?;
                        return Ok(Response::ok(body)?.with_headers(headers));
                    }
                    (Method::Put, ["revisions", rev_id, "bom"]) => {
                        let b: BomBody = match req.json().await {
                            Ok(b) => b,
                            Err(e) => return fail(400, format!("bad BOM: {e}")),
                        };
                        if b.lines.len() > MAX_LINES {
                            return fail(400, format!("a BOM can have at most {MAX_LINES} lines"));
                        }
                        let ids: Vec<String> = b
                            .lines
                            .iter()
                            .flat_map(|l| std::iter::once(l.child_part_id.clone()).chain(l.substitutes.iter().cloned()))
                            .collect();
                        let (cat, parts) = self.catalog_for(vec![part.clone()], &ids)?;
                        let mut lines = Vec::with_capacity(b.lines.len());
                        for (i, l) in b.lines.into_iter().enumerate() {
                            let Some(child) = parts.get(&l.child_part_id) else {
                                return fail(400, format!("line {}: unknown part", i + 1));
                            };
                            let (form, factors) = child.effective_form();
                            let qty = match to_canonical(form, factors, l.qty.trim(), &l.unit) {
                                Ok(q) => q,
                                Err(e) => return fail(400, format!("line {} ({}): {e}", i + 1, child.name)),
                            };
                            let child_revision_id = match child.kind {
                                Kind::Designed => match l.child_revision_id {
                                    Some(r) if child.revision(&r).is_none() => {
                                        return fail(400, format!("line {}: {} has no such revision", i + 1, child.name))
                                    }
                                    Some(r) => Some(r),
                                    None => child.latest_locked().or(child.revisions.last()).map(|r| r.id.clone()),
                                },
                                Kind::Catalogue | Kind::Raw => None,
                            };
                            let line_id = match l.id {
                                Some(x) if !x.is_empty() => x,
                                _ => id()?,
                            };
                            lines.push(BomLine {
                                id: line_id,
                                child_part_id: l.child_part_id,
                                child_revision_id,
                                qty,
                                ref_des: l.ref_des,
                                notes: l.notes,
                                substitutes: l.substitutes,
                                blank: l.blank,
                                // Fitted or used up only means something for a serial child.
                                used_up: l.used_up && child.tracking == procedures_core::inv::stock::Tracking::Serial && l.split.is_none(),
                                split: l.split,
                            });
                        }
                        let old = match part.set_bom(&cat, rev_id, lines) {
                            Ok(o) => o,
                            Err(e) => return part_fail(e),
                        };
                        let new = json!(part.revision(rev_id).map(|r| &r.bom));
                        (
                            "",
                            LedgerBody::PartFieldSet {
                                part_id: part.id.clone(),
                                revision_id: Some(rev_id.to_string()),
                                field: "bom".into(),
                                old: json!(old),
                                new,
                            },
                        )
                    }
                    (Method::Post, ["revisions", rev_id, "bom", "bump"]) => {
                        // BOM-02: re-pin one line, or all, to the latest locked revisions.
                        let b: BumpBody = req.json().await.unwrap_or(BumpBody { line_id: None });
                        let (cat, parts) = self.catalog_for(vec![part.clone()], &[])?;
                        let latest = |pid: &str| parts.get(pid).and_then(|p| p.latest_locked()).map(|r| r.id.clone());
                        let old = match part.bump_bom(&cat, rev_id, b.line_id.as_deref(), &latest) {
                            Ok(o) => o,
                            Err(e) => return part_fail(e),
                        };
                        let new = json!(part.revision(rev_id).map(|r| &r.bom));
                        (
                            "",
                            LedgerBody::PartFieldSet {
                                part_id: part.id.clone(),
                                revision_id: Some(rev_id.to_string()),
                                field: "bom".into(),
                                old: json!(old),
                                new,
                            },
                        )
                    }
                    (Method::Post, ["revisions", rev_id, "bom", "kicad"]) => {
                        // BOM-08: preview the match, or apply it: create the missing catalog
                        // parts in one category, then merge the lines into this draft's BOM.
                        let b: KicadBody = match req.json().await {
                            Ok(b) => b,
                            Err(e) => return fail(400, format!("bad import: {e}")),
                        };
                        let Some(rev) = part.revision(rev_id) else { return fail(404, "no such revision") };
                        if rev.locked {
                            return part_fail(PartError::Locked(rev.letter.clone()));
                        }
                        let kl = match kicad::parse(&b.csv) {
                            Ok(l) => l,
                            Err(e) => return fail(400, e.to_string()),
                        };
                        if kl.len() > MAX_LINES {
                            return fail(400, format!("a BOM can have at most {MAX_LINES} lines"));
                        }
                        let mut matched = Vec::with_capacity(kl.len());
                        for l in &kl {
                            matched.push(self.kicad_match(l)?);
                        }
                        if !b.apply {
                            let mut rows = Vec::new();
                            for (l, m) in kl.iter().zip(&matched) {
                                let m = match m {
                                    Some(id) => self.load_part(id)?.map(|(p, u)| self.sum(&p, u)).transpose()?,
                                    None => None,
                                };
                                rows.push(json!({ "line": l, "match": m, "new_name": kicad::suggested_name(l) }));
                            }
                            return reply(&json!({ "lines": rows, "to_create": matched.iter().filter(|m| m.is_none()).count() }), 200);
                        }
                        let tree = self.current_tree(&settings)?;
                        let mut next = settings.clone();
                        let mut created: Vec<Part> = Vec::new();
                        let mut resolved: Vec<(KicadLine, String)> = Vec::new();
                        for (l, m) in kl.into_iter().zip(matched) {
                            let child = match m {
                                Some(id) => id,
                                None => {
                                    let name = kicad::suggested_name(&l);
                                    // Two lines naming the same new part share it.
                                    if let Some(p) = created.iter().find(|p| {
                                        (!l.mpn.is_empty() && p.mpn.eq_ignore_ascii_case(&l.mpn))
                                            || (l.mpn.is_empty() && p.mpn.is_empty() && p.name.eq_ignore_ascii_case(&name))
                                    }) {
                                        p.id.clone()
                                    } else {
                                        let Some(category_id) = b.category_id.clone() else {
                                            return fail(400, "choose a category for the new parts");
                                        };
                                        let new = NewPart {
                                            kind: Kind::Catalogue,
                                            name,
                                            category_id,
                                            form: Form::Count,
                                            factors: Factors::default(),
                                            tracking: Tracking::None,
                                            is_mix: false,
                                            source: Some(Source::Buy),
                                            description: String::new(),
                                            manufacturer: l.manufacturer.chars().take(200).collect(),
                                            mpn: l.mpn.chars().take(200).collect(),
                                            copied_from: None,
                                            parameters: vec![],
                                            shape: None,
                                            tare: None,
                                        };
                                        let (p, n) = match create(&settings.scheme, &tree, next.next_number, new, id()?, id()?) {
                                            Ok(x) => x,
                                            Err(e) => return part_fail(e),
                                        };
                                        next.next_number = n;
                                        let pid = p.id.clone();
                                        created.push(p);
                                        pid
                                    }
                                }
                            };
                            resolved.push((l, child));
                        }
                        let rev = part.revision(rev_id).expect("checked");
                        let mut lines = rev.bom.clone();
                        for (l, child) in &resolved {
                            let qty = Qty::parse(&l.qty.to_string()).unwrap_or_default();
                            let refs = l.refs.join(", ");
                            match lines.iter_mut().find(|x| &x.child_part_id == child) {
                                Some(x) => {
                                    x.qty = qty;
                                    x.ref_des = refs;
                                }
                                None => lines.push(BomLine {
                                    id: id()?,
                                    child_part_id: child.clone(),
                                    child_revision_id: None,
                                    qty,
                                    ref_des: refs,
                                    notes: String::new(),
                                    substitutes: vec![],
                                    blank: None,
                                    used_up: false,
                                    split: None,
                                }),
                            }
                        }
                        let ids: Vec<String> = resolved.iter().map(|(_, c)| c.clone()).collect();
                        let (mut cat, _) = self.catalog_for(vec![part.clone()], &ids)?;
                        for p in &created {
                            cat.parts.insert(p.id.clone(), p.info());
                        }
                        let old = match part.set_bom(&cat, rev_id, lines) {
                            Ok(o) => o,
                            Err(e) => return part_fail(e),
                        };
                        // Everything checked: write the new parts, then fall through for the BOM.
                        if !created.is_empty() {
                            self.save_settings(&next)?;
                        }
                        for p in &created {
                            let sum = self.save_part(p, t)?;
                            self.append(
                                &next,
                                &caller.user_id,
                                t,
                                LedgerBody::PartCreated { part_id: p.id.clone(), ipn: sum.ipn.clone(), snapshot: json!(p) },
                            )?;
                            created_audit.push((p.id.clone(), sum.ipn));
                        }
                        let new = json!(part.revision(rev_id).map(|r| &r.bom));
                        (
                            "",
                            LedgerBody::PartFieldSet {
                                part_id: part.id.clone(),
                                revision_id: Some(rev_id.to_string()),
                                field: "bom".into(),
                                old: json!(old),
                                new,
                            },
                        )
                    }
                    (Method::Post, ["copy"]) => {
                        // PART-24: a copy gets a new number and remembers where it came from. The
                        // copy dialog may name it and pick another category (copy-a-part.md).
                        #[derive(Deserialize, Default)]
                        struct CopyBody {
                            name: Option<String>,
                            category_id: Option<String>,
                        }
                        let opts: CopyBody = req.json().await.unwrap_or_default();
                        let tree = self.current_tree(&settings)?;
                        let src = &part;
                        let base = src.latest_locked().or(src.revisions.last());
                        // IPN-01: the copy goes where the part is (in this year's tree: the same
                        // code path if it's filed in an older year's), unless another is chosen.
                        // A material has no category.
                        let category_id = src.filed().and_then(|(year, cat)| {
                            if year == tree.year {
                                return tree.get(cat).map(|c| c.id.clone());
                            }
                            let (old_tree, _) = self.tree(year).ok().flatten()?;
                            let codes: Vec<String> = old_tree.path(cat)?.iter().map(|c| c.code.clone()).collect();
                            let refs: Vec<&str> = codes.iter().map(String::as_str).collect();
                            tree.find_by_codes(&refs).map(|c| c.id.clone())
                        });
                        let category_id = match opts.category_id.filter(|c| !c.is_empty()) {
                            // RAW-13: a material's copy keeps its pieces' default category, if it's still there.
                            _ if src.kind == Kind::Raw => Some(
                                src.piece_category
                                    .as_ref()
                                    .filter(|p| p.year == tree.year && tree.get(&p.category_id).is_some())
                                    .map(|p| p.category_id.clone())
                                    .unwrap_or_default(),
                            ),
                            Some(c) if tree.get(&c).is_some() => Some(c),
                            Some(_) => return fail(400, "that category isn't in this year's tree"),
                            None => category_id,
                        };
                        let Some(category_id) = category_id else {
                            return fail(409, "its category isn't in this year's tree; pick one for the copy");
                        };
                        let name = opts
                            .name
                            .map(|n| n.trim().to_string())
                            .filter(|n| !n.is_empty())
                            .unwrap_or_else(|| format!("Copy of {}", src.name));
                        let (form, factors) = src.effective_form();
                        let new = NewPart {
                            kind: src.kind,
                            name: name.chars().take(200).collect(),
                            category_id,
                            form,
                            factors: factors.clone(),
                            tracking: src.tracking,
                            is_mix: src.is_mix,
                            source: src.source,
                            description: base.map_or(src.description.clone(), |r| r.description.clone()),
                            manufacturer: src.manufacturer.clone(),
                            mpn: src.mpn.clone(),
                            copied_from: Some(src.id.clone()),
                            parameters: vec![],
                            shape: src.shape,
                            tare: src.tare.filter(|_| src.has_containers()),
                        };
                        let (mut copy, next_number) = match create(&settings.scheme, &tree, settings.next_number, new, id()?, id()?) {
                            Ok(x) => x,
                            Err(e) => return part_fail(e),
                        };
                        copy.alternates = src.alternates.clone();
                        copy.notes = src.notes.clone();
                        copy.est_price = src.est_price;
                        copy.min_qty = src.min_qty;
                        copy.kerf = src.kerf;
                        copy.lead_days = src.lead_days;
                        copy.build_hours = src.build_hours;
                        match (copy.revisions.first_mut(), base) {
                            (Some(r), Some(b)) => {
                                r.design_mass = b.design_mass;
                                r.parameters = b.parameters.clone();
                                r.bom = b.bom.clone();
                            }
                            _ => copy.parameters = src.parameters.clone(),
                        }
                        let mut next = settings.clone();
                        next.next_number = next_number;
                        self.save_settings(&next)?;
                        let sum = self.save_part(&copy, t)?;
                        self.append(
                            &next,
                            &caller.user_id,
                            t,
                            LedgerBody::PartCreated { part_id: copy.id.clone(), ipn: sum.ipn.clone(), snapshot: json!(copy) },
                        )?;
                        self.broadcast(&json!({ "type": "parts" }).to_string());
                        self.audit(&caller.user_id, "part.created", &copy.id, json!({ "ipn": sum.ipn, "copied_from": src.id })).await;
                        return reply(&json!({ "part": copy, "summary": sum }), 201);
                    }
                    _ => return fail(404, "not found"),
                };
                if part == before {
                    return reply(&json!({ "part": part, "summary": self.sum(&part, updated)?, "changed": false }), 200);
                }
                let sum = self.save_part(&part, t)?;
                let audit_details = json!({ "ipn": sum.ipn, "type": body.type_name() });
                self.append(&settings, &caller.user_id, t, body)?;
                self.broadcast_part(&part, &sum);
                if !created_audit.is_empty() {
                    self.broadcast(&json!({ "type": "parts" }).to_string());
                }
                if !action.is_empty() {
                    self.audit(&caller.user_id, action, &part.id, audit_details).await;
                }
                for (pid, ipn) in &created_audit {
                    self.audit(&caller.user_id, "part.created", pid, json!({ "ipn": ipn, "from": "kicad" })).await;
                }
                reply(&json!({ "part": part, "summary": sum, "changed": true, "created": created_audit.len() }), 200)
            }
            _ => fail(404, "not found"),
        }
    }
}

impl DurableObject for WorkspaceRoom {
    fn new(state: State, env: Env) -> Self {
        Self { state, env, writes: std::cell::Cell::new(0), trees: std::cell::RefCell::new(None) }
    }

    async fn fetch(&self, req: Request) -> Result<Response> {
        self.writes.set(0);
        let resp = self.handle(req).await?;
        if resp.status_code() == 101 {
            return Ok(resp);
        }
        let headers = resp.headers().clone();
        headers.set("X-Rows-Written", &self.writes.get().to_string())?;
        Ok(resp.with_headers(headers))
    }

    async fn websocket_message(&self, ws: WebSocket, message: WebSocketIncomingMessage) -> Result<()> {
        let Some(mut session) = ws.deserialize_attachment::<Session>()? else { return Ok(()) };
        let WebSocketIncomingMessage::String(text) = message else { return Ok(()) };
        if text.len() > crate::http::MAX_JSON_BODY {
            return ws.send_with_str(r#"{"type":"error","message":"message too large"}"#);
        }
        let msg: ClientMsg = match serde_json::from_str(&text) {
            Ok(m) => m,
            Err(e) => return ws.send_with_str(json!({ "type": "error", "message": format!("bad message: {e}") }).to_string()),
        };
        let t = now();
        let workspace_id = self.settings()?.map(|s| s.workspace_id).unwrap_or_default();
        let role = self.current_role(&ws, &mut session, &workspace_id).await?;
        if role.is_none() {
            let _ = ws.close(Some(4003), Some("no access"));
            return Ok(());
        }
        match msg {
            ClientMsg::View { part_id } => {
                let previous = session.viewing.clone();
                session.viewing = part_id.clone();
                if session.lease.as_ref().is_some_and(|l| Some(&l.part_id) != part_id.as_ref()) {
                    session.lease = None;
                }
                ws.serialize_attachment(&session)?;
                for p in previous.iter().chain(part_id.iter()) {
                    self.broadcast_presence(p);
                }
            }
            ClientMsg::Lease { part_id, field } => {
                if role.is_none_or(|r| r < WsRole::Editor) || field.len() > 200 {
                    return Ok(());
                }
                let held_by_other = self.sessions().into_iter().any(|(_, s)| {
                    s.key != session.key && s.lease.as_ref().is_some_and(|l| l.part_id == part_id && l.field == field && l.expires_ms > t)
                });
                if held_by_other {
                    ws.send_with_str(json!({ "type": "lease_denied", "part_id": part_id, "field": field }).to_string())?;
                } else {
                    session.viewing = Some(part_id.clone());
                    session.lease = Some(Lease { part_id: part_id.clone(), field, expires_ms: t + LEASE_MS });
                    ws.serialize_attachment(&session)?;
                    self.broadcast_presence(&part_id);
                }
            }
            ClientMsg::Release { part_id, field } => {
                if session.lease.as_ref().is_some_and(|l| l.part_id == part_id && l.field == field) {
                    session.lease = None;
                    ws.serialize_attachment(&session)?;
                    self.broadcast_presence(&part_id);
                }
            }
            ClientMsg::Typing { part_id, field, text } => {
                // PART-22, RT-05: keystrokes go to the others on the page and are never stored.
                let holds = session.lease.as_ref().is_some_and(|l| l.part_id == part_id && l.field == field && l.expires_ms > t);
                if holds && text.chars().count() <= 50_000 {
                    let msg = json!({ "type": "typing", "part_id": part_id, "field": field, "text": text, "name": session.name, "key": session.key }).to_string();
                    for (other, s) in self.sessions() {
                        if s.key != session.key && s.viewing.as_deref() == Some(part_id.as_str()) {
                            let _ = other.send_with_str(&msg);
                        }
                    }
                }
            }
            ClientMsg::Ping => ws.send_with_str(r#"{"type":"pong"}"#)?,
        }
        Ok(())
    }

    async fn websocket_close(&self, ws: WebSocket, _code: usize, _reason: String, _was_clean: bool) -> Result<()> {
        self.on_close(ws)
    }

    async fn websocket_error(&self, ws: WebSocket, _error: Error) -> Result<()> {
        self.on_close(ws)
    }
}

impl WorkspaceRoom {
    fn on_close(&self, ws: WebSocket) -> Result<()> {
        let viewing = ws.deserialize_attachment::<Session>().ok().flatten().and_then(|s| s.viewing);
        let _ = ws.serialize_attachment(Value::Null);
        let _ = ws.close(Some(1000), Some("closing"));
        if let Some(p) = viewing {
            self.broadcast_presence(&p);
        }
        Ok(())
    }
}
