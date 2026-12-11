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
//! whole catalogue. All writes of a request happen without an `await` between them, so they
//! commit together.
//!
//! WebSocket messages are JSON text. Client → server: `view`, `lease`, `release`, `typing`,
//! `ping`. Server → client: `hello`, `part`, `parts`, `tree`, `presence`, `typing`,
//! `lease_denied`, `pong`, `error`.

use crate::db::{audit, d1, first, s, User, USER_COLUMNS};
use crate::util::new_id;
use procedures_core::inv::bom::{Catalog, MemCatalog};
use procedures_core::inv::ipn::{parse_bare_number, IpnError, Kind, Scheme, YearTree};
use procedures_core::inv::ledger::{verify_chain, LedgerBody, LedgerEntry, GENESIS};
use procedures_core::inv::part::{create, NewPart, Part, PartError};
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

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Settings {
    workspace_id: String,
    scheme: Scheme,
    /// IPN-04: two-digit year stamp, set by admins.
    year: u8,
    /// IPN-02: the next part number.
    next_number: u32,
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
}

fn summary(p: &Part, updated_ms: u64) -> PartSummary {
    let (category_id, year) = match p.kind {
        Kind::Catalogue => p.filings.last().map_or((String::new(), 0), |f| (f.category_id.clone(), f.year)),
        Kind::Designed => p.latest_locked().or(p.revisions.last()).map_or((String::new(), 0), |r| (r.category_id.clone(), r.year)),
    };
    let price = p.unit_price();
    PartSummary {
        id: p.id.clone(),
        number: p.number,
        kind: p.kind,
        name: p.name.clone(),
        ipn: p.current_ipn().to_string(),
        category_id,
        year,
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
    }
}

/// Everything searchable about a part, lowercased (UI-07: name, any IPN, bare number, MPNs).
fn search_text(p: &Part) -> String {
    let mut parts: Vec<String> = vec![p.name.clone(), p.manufacturer.clone(), p.mpn.clone()];
    parts.extend(p.all_ipns().into_iter().map(String::from));
    parts.extend(p.alternates.iter().flat_map(|a| [a.manufacturer.clone(), a.mpn.clone()]));
    parts.extend(p.suppliers.iter().map(|l| l.sku.clone()));
    // PART-06: parameters are searchable ("voltage 12", "M3").
    let params = match p.kind {
        Kind::Designed => p.latest_locked().or(p.revisions.last()).map(|r| r.parameters.clone()).unwrap_or_default(),
        Kind::Catalogue => p.parameters.clone(),
    };
    parts
        .extend(params.iter().map(|x| format!("{} {}{}", x.name, x.value, x.unit.as_deref().map(|u| format!(" {u}")).unwrap_or_default())));
    parts.join(" \u{1f} ").to_lowercase()
}

#[durable_object]
pub struct WorkspaceRoom {
    state: State,
    env: Env,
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
    fn sql(&self) -> SqlStorage {
        self.state.storage().sql()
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
        let s = Settings { workspace_id: workspace_id.to_string(), scheme: Scheme::default(), year: this_year(), next_number: 1 };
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
        let sum = summary(p, now);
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
                search_text(p).into(),
                (now as i64).into(),
                serde_json::to_string(p)?.into(),
            ],
        )?;
        for ipn in p.all_ipns() {
            sql.exec("INSERT OR IGNORE INTO ipns (ipn, part_id) VALUES (?, ?)", vec![ipn.into(), p.id.as_str().into()])?;
        }
        let filings: Vec<(u8, &str)> = match p.kind {
            Kind::Catalogue => p.filings.iter().map(|f| (f.year, f.category_id.as_str())).collect(),
            Kind::Designed => p.revisions.iter().map(|r| (r.year, r.category_id.as_str())).collect(),
        };
        for (year, cat) in filings {
            sql.exec(
                "INSERT OR IGNORE INTO filed (year, category_id, part_id) VALUES (?, ?, ?)",
                vec![(year as i64).into(), cat.into(), p.id.as_str().into()],
            )?;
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

    /// PART-18: the part plus everything its revisions' BOMs reach, for lock checks.
    fn catalog_from(&self, root: &Part) -> Result<MemCatalog> {
        let mut cat = MemCatalog::default();
        let mut queue: Vec<Part> = vec![root.clone()];
        let mut seen: BTreeSet<String> = BTreeSet::new();
        while let Some(p) = queue.pop() {
            if !seen.insert(p.id.clone()) || seen.len() > 2_000 {
                continue;
            }
            for r in &p.revisions {
                for l in &r.bom {
                    if !seen.contains(&l.child_part_id) {
                        if let Some((child, _)) = self.load_part(&l.child_part_id)? {
                            queue.push(child);
                        }
                    }
                }
                cat.revisions.insert((p.id.clone(), r.id.clone()), p.rev_info(r));
            }
            cat.parts.insert(p.id.clone(), p.info());
        }
        Ok(cat)
    }

    /// M15 adds stock; until then no part has any (PART-05 tracking guard).
    fn has_stock(&self, _part_id: &str) -> Result<bool> {
        Ok(false)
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

    async fn audit(&self, actor: &str, action: &str, part_id: &str, details: Value) {
        // TRC-08: also in the global audit log. Best effort: the ledger is the record of truth.
        if let Ok(db) = d1(&self.env) {
            if let Ok(st) = audit(&db, now(), Some(actor), action, "part", part_id, None, details) {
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
    number_width: Option<u8>,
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CategoryBody {
    category_id: String,
}

impl DurableObject for WorkspaceRoom {
    fn new(state: State, env: Env) -> Self {
        Self { state, env }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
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
        let write = !matches!(method, Method::Get);
        if write && !caller.at_least(WsRole::Editor) {
            return fail(403, "workspace editor access required");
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
                        "parts": settings.next_number - 1,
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
                if settings.next_number > 1 {
                    return fail(409, "the kind letters and number width are fixed once the first part exists");
                }
                let mut next = settings.clone();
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
                reply(&json!({ "scheme": next.scheme }), 200)
            }
            (Method::Get, ["tree"]) => {
                let year = query("year").and_then(|y| y.parse::<u8>().ok()).unwrap_or(settings.year);
                let Some((tree, archived)) = self.tree(year)? else { return fail(404, "no tree for that year") };
                let used = self.used(year)?;
                // IPN-11: each category's prefix and the next IPN it would produce.
                let prefixes: BTreeMap<&str, Value> = tree
                    .categories
                    .iter()
                    .map(|c| {
                        let leaf = tree.is_leaf(&c.id);
                        let prefix = tree.prefix(&c.id).unwrap_or_default();
                        let next = |k: Kind| {
                            procedures_core::inv::ipn::format_ipn(&settings.scheme, k, &tree, &c.id, settings.next_number, (k == Kind::Designed).then_some("A")).ok()
                        };
                        (c.id.as_str(), json!({ "prefix": prefix, "leaf": leaf, "next_designed": if leaf { next(Kind::Designed) } else { None }, "next_catalogue": if leaf { next(Kind::Catalogue) } else { None } }))
                    })
                    .collect();
                reply(
                    &json!({ "tree": tree, "archived": archived, "current": year == settings.year, "used": used, "info": prefixes, "scheme": settings.scheme }),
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
                let used = self.used(settings.year)?;
                let used_ids: BTreeSet<String> = used.keys().cloned().collect();
                if let Err(e) = old.check_edit(&next, &used_ids, !used.is_empty()) {
                    return fail(400, e.to_string());
                }
                let t = now();
                self.save_tree(&next, false)?;
                self.append(
                    &settings,
                    &caller.user_id,
                    t,
                    LedgerBody::SettingsChanged { what: format!("tree.{}", settings.year), old: json!(old), new: json!(next) },
                )?;
                self.broadcast(&json!({ "type": "tree", "year": settings.year }).to_string());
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
                let (copy, _) = old.copy_for_year(body.year, || it.next().unwrap_or_default());
                let mut next = settings.clone();
                next.year = body.year;
                let t = now();
                self.save_tree(&old, true)?;
                self.save_tree(&copy, false)?;
                self.save_settings(&next)?;
                self.append(
                    &next,
                    &caller.user_id,
                    t,
                    LedgerBody::SettingsChanged { what: "year".into(), old: json!(settings.year), new: json!(next.year) },
                )?;
                self.broadcast(&json!({ "type": "tree", "year": next.year }).to_string());
                reply(&json!({ "year": next.year }), 200)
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
                if let Some(k) = query("kind") {
                    sql += " AND kind = ?";
                    args.push(k.into());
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
                sql += &format!(" ORDER BY number DESC LIMIT {LIST_LIMIT}");
                #[derive(Deserialize)]
                struct Row {
                    json: String,
                    updated_ms: i64,
                }
                let rows: Vec<Row> = self.sql().exec(&sql, args)?.to_array()?;
                let mut out = Vec::with_capacity(rows.len());
                for r in rows {
                    let p: Part = serde_json::from_str(&r.json)?;
                    out.push(summary(&p, r.updated_ms as u64));
                }
                reply(&out, 200)
            }
            (Method::Post, ["parts"]) => {
                let new: NewPart = match req.json().await {
                    Ok(n) => n,
                    Err(e) => return fail(400, format!("bad part: {e}")),
                };
                let tree = self.current_tree(&settings)?;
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
                let entries: Vec<LedgerEntry> =
                    rows.iter().map(|r| serde_json::from_str(&r.json)).collect::<std::result::Result<_, _>>()?;
                match verify_chain(&entries, GENESIS) {
                    Ok(()) => reply(&json!({ "ok": true, "entries": entries.len(), "head": entries.last().map(|e| e.hash.clone()) }), 200),
                    Err(seq) => reply(&json!({ "ok": false, "broken_at": seq }), 200),
                }
            }
            (_, ["parts", part_id, rest @ ..]) => {
                let Some((mut part, updated)) = self.load_part(part_id)? else { return fail(404, "no such part") };
                let t = now();
                let before = part.clone();
                let (action, body): (&str, LedgerBody) = match (req.method(), rest) {
                    (Method::Get, []) => {
                        let ipns = part.all_ipns().into_iter().map(String::from).collect::<Vec<_>>();
                        let copied_from = match &part.copied_from {
                            Some(c) => self.load_part(c)?.map(|(p, _)| json!({ "id": p.id, "ipn": p.current_ipn(), "name": p.name })),
                            None => None,
                        };
                        return reply(
                            &json!({ "part": part, "summary": summary(&part, updated), "ipns": ipns, "copied_from": copied_from, "has_stock": self.has_stock(part_id)? }),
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
                        if old == b.value {
                            return reply(&json!({ "part": part, "summary": summary(&part, updated), "changed": false }), 200);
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
                            return reply(&json!({ "part": part, "summary": summary(&part, updated), "changed": false }), 200);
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
                    (Method::Post, ["refile"]) => {
                        let b: CategoryBody = req.json().await?;
                        let tree = self.current_tree(&settings)?;
                        let old_ipn = part.current_ipn().to_string();
                        let new_ipn = match part.refile(&settings.scheme, &tree, &b.category_id) {
                            Ok(f) => f.ipn.clone(),
                            Err(e) => return part_fail(e),
                        };
                        ("part.refiled", LedgerBody::PartRefiled { part_id: part.id.clone(), old_ipn, new_ipn })
                    }
                    (Method::Post, ["copy"]) => {
                        // PART-24: a copy gets a new number and remembers where it came from.
                        let tree = self.current_tree(&settings)?;
                        let src = &part;
                        let base = src.latest_locked().or(src.revisions.last());
                        let category_id = match src.kind {
                            Kind::Catalogue => src.filings.last().map(|f| f.category_id.clone()),
                            Kind::Designed => base.map(|r| r.category_id.clone()),
                        }
                        .filter(|c| tree.get(c).is_some())
                        .or_else(|| {
                            // Filed under an older year: the same code path in this year's tree, if any.
                            let year = match src.kind {
                                Kind::Catalogue => src.filings.last().map(|f| f.year),
                                Kind::Designed => base.map(|r| r.year),
                            }?;
                            let (old_tree, _) = self.tree(year).ok().flatten()?;
                            let cat = match src.kind {
                                Kind::Catalogue => src.filings.last()?.category_id.clone(),
                                Kind::Designed => base?.category_id.clone(),
                            };
                            let codes: Vec<String> = old_tree.path(&cat)?.iter().map(|c| c.code.clone()).collect();
                            let refs: Vec<&str> = codes.iter().map(String::as_str).collect();
                            tree.find_by_codes(&refs).map(|c| c.id.clone())
                        });
                        let Some(category_id) = category_id else {
                            return fail(409, "its category isn't in this year's tree; create the part fresh instead");
                        };
                        let (form, factors) = src.effective_form();
                        let new = NewPart {
                            kind: src.kind,
                            name: format!("Copy of {}", src.name).chars().take(200).collect(),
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
                        };
                        let (mut copy, next_number) = match create(&settings.scheme, &tree, settings.next_number, new, id()?, id()?) {
                            Ok(x) => x,
                            Err(e) => return part_fail(e),
                        };
                        copy.alternates = src.alternates.clone();
                        copy.notes = src.notes.clone();
                        copy.est_price = src.est_price;
                        copy.min_qty = src.min_qty;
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
                    return reply(&json!({ "part": part, "summary": summary(&part, updated), "changed": false }), 200);
                }
                let sum = self.save_part(&part, t)?;
                let audit_details = json!({ "ipn": sum.ipn, "type": body.type_name() });
                self.append(&settings, &caller.user_id, t, body)?;
                self.broadcast_part(&part, &sum);
                if !action.is_empty() {
                    self.audit(&caller.user_id, action, &part.id, audit_details).await;
                }
                reply(&json!({ "part": part, "summary": sum, "changed": true }), 200)
            }
            _ => fail(404, "not found"),
        }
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
