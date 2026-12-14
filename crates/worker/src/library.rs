//! Procedures: create, list, search, file, rename, move, mark inactive (PROC-*, SHR-05/07,
//! UI-07, AUD-02). Nothing here deletes anything. Folders are retired (migration 0012): a
//! procedure is filed under one of its workspace's categories instead (PROC-03).

use crate::acl::{self, personal_workspace, require, require_ws, Access, Kind, WsInfo, GRANT_MATCHES_ME};
use crate::auth::require_user;
use crate::db::{all, audit, d1, first, n, opt, s, stmt, touched, User};
use crate::http::{self, ApiError};
use crate::util::{new_id, now_ms};
use procedures_core::access::Role;
use procedures_core::sort::{natural_cmp, ProcSort};
use procedures_core::text::{clean, Field};
use procedures_core::workspace::WsRole;
use serde::{Deserialize, Serialize};
use worker::wasm_bindgen::JsValue;
use worker::{D1Database, Env, Request, Response};

fn text(field: Field, v: &str) -> Result<String, ApiError> {
    clean(field, v).map_err(|e| ApiError::bad_request(e.to_string()))
}

/// `?show_inactive=1` on list endpoints (PROC-02).
fn show_inactive(req: &Request) -> Result<bool, ApiError> {
    Ok(req.url()?.query_pairs().any(|(k, v)| k == "show_inactive" && v == "1"))
}

/// UI-08: `?sort=` on the procedure lists (default: what I edited last).
pub fn sort_param(req: &Request) -> Result<ProcSort, ApiError> {
    Ok(req.url()?.query_pairs().find(|(k, _)| k == "sort").and_then(|(_, v)| ProcSort::parse(&v)).unwrap_or_default())
}

/// The procedures matching `… WHERE`, in `sort`'s order (UI-08). `me` is pushed as one more
/// parameter when the order needs it.
async fn sorted_listing(
    db: &D1Database,
    procs_where: &str,
    mut args: Vec<JsValue>,
    sort: ProcSort,
    me: &str,
) -> Result<Vec<ListItem>, ApiError> {
    if sort.needs_me() {
        args.push(s(me));
    }
    Ok(match sort.sql(args.len()) {
        Some(order) => all(db, &format!("{PROCEDURE_COLS} WHERE {procs_where} ORDER BY {order}"), &args).await?,
        None => {
            let mut v: Vec<ListItem> = all(db, &format!("{PROCEDURE_COLS} WHERE {procs_where}"), &args).await?;
            v.sort_by(|a, b| natural_cmp(&a.name, &b.name).then_with(|| a.id.cmp(&b.id)));
            if sort == ProcSort::NameDesc {
                v.reverse();
            }
            v
        }
    })
}

/// A search's `LIKE` pattern, or a refusal if it's too long.
/// PROC-04: the condition (on procedures `p`) for a search that is a procedure number: the bare
/// number, the number with or without its revision (`P00001A`), or a former number. `None`:
/// the search isn't one.
pub fn number_match(q: &str, args: &mut Vec<JsValue>) -> Option<String> {
    if let Some(num) = procedures_core::inv::ipn::parse_bare_number(q) {
        args.push(n(u64::from(num)));
        return Some(format!("p.number = ?{}", args.len()));
    }
    let r = procedures_core::inv::ipn::parse_procedure_ref(q).filter(|r| r.run.is_none())?;
    procedure_match(&r, args)
}

/// PROC-04: the procedure a parsed number names (current or former number), if it names one.
pub fn procedure_match(r: &procedures_core::inv::ipn::ProcedureRef, args: &mut Vec<JsValue>) -> Option<String> {
    let (letter, num) = r.procedure?;
    args.push(n(u64::from(num)));
    args.push(s(&letter.to_string()));
    args.push(s(r.base.as_deref().unwrap_or_default()));
    let i = args.len();
    Some(format!(
        "((p.number = ?{} AND substr(p.code, 1, 1) = ?{}) OR EXISTS (SELECT 1 FROM json_each(p.former_codes) WHERE value = ?{i}))",
        i - 2,
        i - 1
    ))
}

/// PROC-04: number the workspace's procedures that have none yet (new, moved in, or made before
/// procedures were numbered). The counter is the workspace's, so its Durable Object does it.
pub async fn number_pending(env: &Env, db: &D1Database, user: &User, ws: &str) -> Result<(), ApiError> {
    #[derive(Deserialize)]
    struct One {
        #[allow(dead_code)]
        one: f64,
    }
    let pending: Option<One> =
        first(db, "SELECT 1 AS one FROM procedures WHERE workspace_id = ?1 AND code IS NULL LIMIT 1", &[s(ws)]).await?;
    if pending.is_some() {
        let (status, v) = crate::inventory::internal(env, ws, user, "number_procedures", serde_json::json!({})).await?;
        if status != 200 {
            return Err(ApiError::new(
                502,
                format!("couldn't number procedures: {}", v["error"].as_str().unwrap_or("workspace unavailable")),
            ));
        }
    }
    Ok(())
}

pub fn like_pattern(q: &str) -> Result<String, ApiError> {
    if q.chars().count() > 200 {
        return Err(ApiError::bad_request("search is too long"));
    }
    Ok(format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")))
}

/// `?category=` on a list: `none` (not filed), or ids separated by commas (a category and the
/// ones under it, as the client's tree has them). At most 1,000.
pub enum CategoryFilter {
    Any,
    Unfiled,
    In(Vec<String>),
}

impl CategoryFilter {
    pub fn parse(req: &Request) -> Result<Self, ApiError> {
        let Some(v) = req.url()?.query_pairs().find(|(k, _)| k == "category").map(|(_, v)| v.into_owned()).filter(|v| !v.is_empty()) else {
            return Ok(CategoryFilter::Any);
        };
        if v == "none" {
            return Ok(CategoryFilter::Unfiled);
        }
        let ids: Vec<String> = v.split(',').map(str::trim).filter(|s| !s.is_empty()).map(String::from).collect();
        if ids.len() > 1000 {
            return Err(ApiError::bad_request("too many categories"));
        }
        Ok(CategoryFilter::In(ids))
    }

    /// The SQL to add for column `col`, pushing what it needs onto `args`.
    pub fn sql(&self, col: &str, args: &mut Vec<JsValue>) -> Result<String, ApiError> {
        Ok(match self {
            CategoryFilter::Any => String::new(),
            CategoryFilter::Unfiled => format!(" AND {col} IS NULL"),
            CategoryFilter::In(ids) => {
                args.push(s(&serde_json::to_string(ids).map_err(|e| ApiError::new(500, e.to_string()))?));
                format!(" AND {col} IN (SELECT value FROM json_each(?{}))", args.len())
            }
        })
    }
}

/// Me as the ?1/?2/?3 parameters of [`GRANT_MATCHES_ME`].
fn me_args(user: &User) -> [JsValue; 3] {
    [s(&user.id), s(&user.email), opt(user.org_id.as_deref())]
}

// ---- Listing --------------------------------------------------------------------------------

#[derive(Debug, Serialize, Deserialize)]
pub struct ListItem {
    kind: Kind,
    id: String,
    name: String,
    description: String,
    owner_id: String,
    owner_name: String,
    #[serde(deserialize_with = "crate::db::int_bool")]
    inactive: bool,
    updated_ms: f64,
    /// PROC-03: where it's filed (`None`: not filed).
    category_id: Option<String>,
    /// PROC-04: its number (`P00001`) and current revision (the latest locked, else the draft).
    code: Option<String>,
    letter: Option<String>,
}

const PROCEDURE_COLS: &str =
    "SELECT 'procedure' AS kind, p.id, p.title AS name, p.description, p.owner_id, u.display_name AS owner_name, p.inactive, p.updated_ms, p.category_id, \
            p.code, (SELECT letter FROM revisions WHERE procedure_id = p.id ORDER BY (state = 'locked') DESC, letter_index DESC LIMIT 1) AS letter \
     FROM procedures p JOIN users u ON u.id = p.owner_id";

/// A workspace's procedures: those matching the search and category, and how many (active, or
/// all with `show_inactive`) are filed in each category (`""`: not filed), for browsing.
#[derive(Serialize)]
pub struct Listing {
    pub procedures: Vec<ListItem>,
    pub counts: std::collections::BTreeMap<String, u32>,
}

/// GET /api/library — the personal workspace's procedures (WS-03, formerly My Procedures, SHR-05).
pub async fn my_root(req: &Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let ws = personal_workspace(&db, &user.id).await?;
    let _ = number_pending(env, &db, &user, &ws).await;
    http::json(&workspace_listing(&db, req, &ws, &user.id).await?)
}

/// GET /api/workspaces/{id}?q=&category=&show_inactive=1&sort= (and /api/library): a workspace's
/// procedures, searched by title (UI-07) and filtered by category (PROC-03), in `sort`'s order
/// for `me` (UI-08).
pub async fn workspace_listing(db: &D1Database, req: &Request, ws_id: &str, me: &str) -> Result<Listing, ApiError> {
    let inactive = show_inactive(req)?;
    let q = req.url()?.query_pairs().find(|(k, _)| k == "q").map(|(_, v)| v.trim().to_string()).unwrap_or_default();
    let mut args = vec![s(ws_id), n(inactive as u64)];
    let mut sql = "p.workspace_id = ?1 AND (?2 = 1 OR p.inactive = 0)".to_string();
    if !q.is_empty() {
        args.push(s(&like_pattern(&q)?));
        let title = format!("p.title LIKE ?{} ESCAPE '\\'", args.len());
        // PROC-04: or its number.
        sql += &match number_match(&q, &mut args) {
            Some(num) => format!(" AND ({title} OR {num})"),
            None => format!(" AND {title}"),
        };
    }
    sql += &CategoryFilter::parse(req)?.sql("p.category_id", &mut args)?;
    let procedures = sorted_listing(db, &sql, args, sort_param(req)?, me).await?;
    #[derive(Deserialize)]
    struct Count {
        category_id: String,
        n: f64,
    }
    let rows: Vec<Count> = all(
        db,
        "SELECT COALESCE(category_id, '') AS category_id, COUNT(*) AS n FROM procedures WHERE workspace_id = ?1 AND (?2 = 1 OR inactive = 0) GROUP BY 1",
        &[s(ws_id), n(inactive as u64)],
    )
    .await?;
    Ok(Listing { procedures, counts: rows.into_iter().map(|r| (r.category_id, r.n as u32)).collect() })
}

/// Items in workspaces I'm a member of aren't "shared with me": they're in my workspaces (WS-11).
const NOT_MY_WS_P: &str =
    "(p.workspace_id IS NULL OR p.workspace_id NOT IN (SELECT workspace_id FROM workspace_members WHERE user_id = ?1))";
const IN_MY_WS_P: &str = "p.workspace_id IN (SELECT workspace_id FROM workspace_members WHERE user_id = ?1)";

/// GET /api/shared — SHR-07: items shared directly with me (by user, email or org) that I don't own.
pub async fn shared_with_me(req: &Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let [a1, a2, a3] = me_args(&user);
    let inactive = n(show_inactive(req)? as u64);
    let procedures = sorted_listing(
        &db,
        &format!(
            "p.owner_id != ?1 AND (?4 = 1 OR p.inactive = 0) AND {NOT_MY_WS_P}
             AND EXISTS (SELECT 1 FROM grants g WHERE g.resource_type = 'procedure' AND g.resource_id = p.id AND {GRANT_MATCHES_ME})"
        ),
        vec![a1, a2, a3, inactive],
        sort_param(req)?,
        &user.id,
    )
    .await?;
    http::json(&serde_json::json!({ "procedures": procedures }))
}

/// GET /api/search?q=…&show_inactive=1 — UI-07: procedures I can access, by title.
#[derive(Serialize, Deserialize)]
struct SearchHit {
    kind: Kind,
    id: String,
    name: String,
    description: String,
    owner_id: String,
    owner_name: String,
    #[serde(deserialize_with = "crate::db::int_bool")]
    inactive: bool,
    updated_ms: f64,
    workspace_name: Option<String>,
    #[serde(default, deserialize_with = "crate::db::int_bool")]
    workspace_personal: bool,
    workspace_id: Option<String>,
    category_id: Option<String>,
    code: Option<String>,
    letter: Option<String>,
}

pub async fn search(req: &Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let url = req.url()?;
    let q = url.query_pairs().find(|(k, _)| k == "q").map(|(_, v)| v.trim().to_string()).unwrap_or_default();
    let like = like_pattern(&q)?;
    let db = d1(env)?;
    let [a1, a2, a3] = me_args(&user);
    let mut args = vec![a1, a2, a3, s(&like), n(show_inactive(req)? as u64)];
    // PROC-04: by title or number.
    let matches = match number_match(&q, &mut args) {
        Some(num) => format!("(p.title LIKE ?4 ESCAPE '\\' OR {num})"),
        None => "p.title LIKE ?4 ESCAPE '\\'".to_string(),
    };
    // Each hit says where it lives (UI-07): its workspace (and category, PROC-03).
    let procedures: Vec<SearchHit> = all(
        &db,
        &format!(
            "SELECT 'procedure' AS kind, p.id, p.title AS name, p.description, p.owner_id, u.display_name AS owner_name, p.inactive, p.updated_ms,
                    w.name AS workspace_name, w.personal_owner_id IS NOT NULL AS workspace_personal, p.workspace_id, p.category_id, p.code,
                    (SELECT letter FROM revisions WHERE procedure_id = p.id ORDER BY (state = 'locked') DESC, letter_index DESC LIMIT 1) AS letter
             FROM procedures p JOIN users u ON u.id = p.owner_id
             LEFT JOIN workspaces w ON w.id = p.workspace_id
             WHERE (p.owner_id = ?1
                    OR {IN_MY_WS_P}
                    OR EXISTS (SELECT 1 FROM grants g WHERE g.resource_type = 'procedure' AND g.resource_id = p.id AND {GRANT_MATCHES_ME}))
               AND {matches}
               AND (?5 = 1 OR p.inactive = 0)
             ORDER BY p.updated_ms DESC LIMIT 50"
        ),
        &args,
    )
    .await?;
    http::json(&procedures)
}

#[derive(Serialize, Deserialize)]
struct ManifestEntry {
    procedure_id: String,
    title: String,
    updated_ms: f64,
    revision_id: Option<String>,
    letter: Option<String>,
    content_hash: Option<String>,
}

/// GET /api/offline/manifest — OFF-02c: every active procedure I can access (owned, in my
/// workspaces, or shared with me) with its latest active locked revision, so the client can cache
/// those and start runs offline.
pub async fn offline_manifest(req: &Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let [a1, a2, a3] = me_args(&user);
    let rows: Vec<ManifestEntry> = all(
        &db,
        &format!(
            "SELECT p.id AS procedure_id, p.title, p.updated_ms, r.id AS revision_id, r.letter, r.content_hash
             FROM procedures p
             LEFT JOIN revisions r ON r.id = (
               SELECT id FROM revisions WHERE procedure_id = p.id AND state = 'locked' AND inactive = 0 ORDER BY letter_index DESC LIMIT 1)
             WHERE p.inactive = 0
               AND (p.owner_id = ?1
                    OR {IN_MY_WS_P}
                    OR EXISTS (SELECT 1 FROM grants g WHERE g.resource_type = 'procedure' AND g.resource_id = p.id AND {GRANT_MATCHES_ME}))
             ORDER BY p.updated_ms DESC LIMIT 1000"
        ),
        &[a1, a2, a3],
    )
    .await?;
    http::json(&rows)
}

// ---- Filing and moving ----------------------------------------------------------------------

async fn owner_name(db: &D1Database, owner_id: &str) -> Result<String, ApiError> {
    #[derive(Deserialize)]
    struct Row {
        display_name: String,
    }
    Ok(first::<Row>(db, "SELECT display_name FROM users WHERE id = ?1", &[s(owner_id)]).await?.map(|r| r.display_name).unwrap_or_default())
}

/// The workspace a new item goes into: the named one, else the personal workspace, where the
/// user must be an editor (WS-01, WS-04).
pub async fn target_workspace(db: &D1Database, user: &crate::db::User, ws: Option<&str>) -> Result<String, ApiError> {
    let ws = match ws {
        Some(w) => w.to_string(),
        // No personal workspace: the client must say which workspace (WS-03).
        None => personal_workspace(db, &user.id).await.map_err(|_| ApiError::bad_request("choose which workspace it goes in"))?,
    };
    require_ws(db, user, &ws, WsRole::Editor).await?;
    Ok(ws)
}

/// PROC-03, RUN-24: a category to file something under, checked against the workspace's current
/// tree. `None` or `""` is "not filed".
pub async fn checked_category(env: &Env, user: &User, ws_id: &str, raw: Option<&str>) -> Result<Option<String>, ApiError> {
    let Some(id) = raw.map(str::trim).filter(|s| !s.is_empty()) else { return Ok(None) };
    if !crate::inventory::category_exists(env, ws_id, user, id).await? {
        return Err(ApiError::bad_request("that category isn't in this workspace's categories"));
    }
    Ok(Some(id.to_string()))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateItem {
    /// The procedure's title.
    name: Option<String>,
    description: Option<String>,
    inactive: Option<bool>,
    /// PROC-03: the category to file it under; `""` takes it out of its category.
    category_id: Option<String>,
}

/// PATCH /api/procedures/{id}: rename, describe, file (PROC-03), mark (in)active.
pub async fn update_item(req: Request, env: &Env, kind: Kind, id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: UpdateItem = http::read_json(req).await?;
    let db = d1(env)?;
    let access = require(&db, &user, kind, id, Role::Editor).await?;
    let now = now_ms();
    let mut batch = Vec::new();

    if let Some(raw) = &body.name {
        let name = text(Field::ProcedureTitle, raw)?;
        batch.push(stmt(&db, "UPDATE procedures SET title = ?2, updated_ms = ?3 WHERE id = ?1", &[s(id), s(&name), n(now)])?);
        batch.push(audit(
            &db,
            now,
            Some(&user.id),
            "procedure.renamed",
            "procedure",
            id,
            Some(id),
            serde_json::json!({ "from": access.item.name, "to": name }),
        )?);
    }
    if let Some(raw) = &body.description {
        let description = text(Field::ProcedureDescription, raw)?;
        batch.push(stmt(&db, "UPDATE procedures SET description = ?2, updated_ms = ?3 WHERE id = ?1", &[s(id), s(&description), n(now)])?);
        batch.push(audit(&db, now, Some(&user.id), "procedure.described", "procedure", id, Some(id), serde_json::json!({}))?);
    }
    if let Some(raw) = &body.category_id {
        let ws = access.item.workspace_id.clone().unwrap_or_default();
        let category = checked_category(env, &user, &ws, Some(raw)).await?;
        if category != access.item.category_id {
            batch.push(stmt(
                &db,
                "UPDATE procedures SET category_id = ?2, updated_ms = ?3 WHERE id = ?1",
                &[s(id), opt(category.as_deref()), n(now)],
            )?);
            batch.push(audit(
                &db,
                now,
                Some(&user.id),
                "procedure.filed",
                "procedure",
                id,
                Some(id),
                serde_json::json!({ "from": access.item.category_id, "to": category }),
            )?);
        }
    }
    if let Some(inactive) = body.inactive {
        if inactive != access.item.inactive {
            batch.push(stmt(
                &db,
                "UPDATE procedures SET inactive = ?2, updated_ms = ?3 WHERE id = ?1",
                &[s(id), n(inactive as u64), n(now)],
            )?);
            let action = if inactive { "procedure.inactive_set" } else { "procedure.reactivated" };
            batch.push(audit(&db, now, Some(&user.id), action, "procedure", id, Some(id), serde_json::json!({}))?);
        }
    }
    if !batch.is_empty() {
        batch.push(touched(&db, "procedure", id, &user.id, now)?);
        db.batch(batch).await?;
    }
    http::json(&serde_json::json!({ "ok": true }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Move {
    /// The workspace to move it to.
    workspace_id: String,
}

/// POST /api/procedures/{id}/move — WS-10: to another workspace. Needs editor on the procedure
/// and in both workspaces. Categories are a workspace's own, so it (and its runs) arrive not
/// filed (PROC-03).
pub async fn move_item(req: Request, env: &Env, kind: Kind, id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: Move = http::read_json(req).await?;
    let db = d1(env)?;
    let access = require(&db, &user, kind, id, Role::Editor).await?;
    let from_ws = access.item.workspace_id.clone().unwrap_or_default();
    let to_ws = body.workspace_id;
    if to_ws == from_ws {
        return http::json(&serde_json::json!({ "ok": true }));
    }
    require_ws(&db, &user, &to_ws, WsRole::Editor).await?;
    // WS-10: leaving a workspace needs editor rights there as a member, not just an item grant.
    require_ws(&db, &user, &from_ws, WsRole::Editor).await?;
    // WS-10: part numbers belong to a workspace, so a procedure that references parts stays.
    if references_parts(&db, env, id).await? {
        return Err(ApiError::new(409, "This procedure makes or uses parts from its workspace, so it can't move to another one."));
    }
    let now = now_ms();
    db.batch(vec![
        stmt(
            &db,
            // PROC-04: it's numbered again there; its number here stays findable as a former one.
            "UPDATE procedures SET workspace_id = ?2, category_id = NULL, updated_ms = ?3,
               former_codes = CASE WHEN code IS NULL THEN former_codes ELSE json_insert(former_codes, '$[#]', code) END, code = NULL, number = NULL
             WHERE id = ?1",
            &[s(id), s(&to_ws), n(now)],
        )?,
        stmt(&db, "UPDATE runs SET category_id = NULL WHERE procedure_id = ?1 AND category_id IS NOT NULL", &[s(id)])?,
        audit(
            &db,
            now,
            Some(&user.id),
            "procedure.moved",
            "procedure",
            id,
            Some(id),
            serde_json::json!({ "from_workspace": from_ws, "to_workspace": to_ws, "category_id": access.item.category_id }),
        )?,
        touched(&db, "procedure", id, &user.id, now)?,
    ])
    .await?;
    number_pending(env, &db, &user, &to_ws).await?;
    http::json(&serde_json::json!({ "ok": true }))
}

/// WS-10: does this procedure declare parts it makes or uses?
async fn references_parts(db: &D1Database, env: &Env, id: &str) -> Result<bool, ApiError> {
    #[derive(serde::Deserialize)]
    struct C {
        c: f64,
    }
    let sql = "SELECT COUNT(*) AS c FROM revisions r WHERE r.procedure_id = ?1 AND (r.content_json LIKE '%\"make\":{%' OR r.content_json LIKE '%\"input\":\"%')";
    let locked: Option<C> = crate::db::first(db, sql, &[crate::db::s(id)]).await?;
    if locked.is_some_and(|c| c.c > 0.0) {
        return Ok(true);
    }
    // The draft lives in its Durable Object until it's locked.
    let drafts: Vec<crate::revisions::RevisionRow> = crate::db::all(
        db,
        "SELECT id, procedure_id, letter, letter_index, state, inactive, NULL AS content_json, content_hash, created_ms, locked_ms FROM revisions WHERE procedure_id = ?1 AND state = 'draft'",
        &[crate::db::s(id)],
    )
    .await?;
    for d in drafts {
        let c = crate::revisions::content_of(env, &d).await?;
        if c.make.is_some() || c.all_nodes().any(|n| n.verifications.iter().any(|v| v.input.is_some())) {
            return Ok(true);
        }
    }
    Ok(false)
}

// ---- Procedures -----------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateProcedure {
    title: String,
    #[serde(default)]
    description: String,
    workspace_id: Option<String>,
    /// PROC-03: filed under this category from the start.
    category_id: Option<String>,
}

/// POST /api/procedures — PROC-01: starts with Rev A as a draft.
pub async fn create_procedure(req: Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: CreateProcedure = http::read_json(req).await?;
    let title = text(Field::ProcedureTitle, &body.title)?;
    let description = text(Field::ProcedureDescription, &body.description)?;
    let db = d1(env)?;
    let ws = target_workspace(&db, &user, body.workspace_id.as_deref()).await?;
    let category = checked_category(env, &user, &ws, body.category_id.as_deref()).await?;
    let (id, rev_id) = (new_id()?, new_id()?);
    let now = now_ms();
    db.batch(vec![
        stmt(
            &db,
            "INSERT INTO procedures (id, title, description, category_id, owner_id, created_ms, updated_ms, workspace_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7)",
            &[s(&id), s(&title), s(&description), opt(category.as_deref()), s(&user.id), n(now), s(&ws)],
        )?,
        stmt(
            &db,
            "INSERT INTO revisions (id, procedure_id, letter_index, letter, state, created_by, created_ms) VALUES (?1, ?2, 0, 'A', 'draft', ?3, ?4)",
            &[s(&rev_id), s(&id), s(&user.id), n(now)],
        )?,
        audit(&db, now, Some(&user.id), "procedure.created", "procedure", &id, Some(&id), serde_json::json!({ "title": title, "category_id": category, "workspace_id": ws }))?,
        audit(&db, now, Some(&user.id), "revision.created", "revision", &rev_id, Some(&id), serde_json::json!({ "letter": "A" }))?,
        touched(&db, "procedure", &id, &user.id, now)?,
    ])
    .await?;
    // PROC-04. If the workspace can't be reached now, it's numbered when next listed or opened.
    let _ = number_pending(env, &db, &user, &ws).await;
    Ok(http::json(&serde_json::json!({ "id": id }))?.with_status(201))
}

#[derive(Serialize, Deserialize)]
struct RevisionSummary {
    id: String,
    letter: String,
    state: String,
    #[serde(deserialize_with = "crate::db::int_bool")]
    inactive: bool,
    created_ms: f64,
    locked_ms: Option<f64>,
    content_hash: Option<String>,
}

#[derive(Serialize)]
struct ProcedureDetail {
    id: String,
    title: String,
    description: String,
    owner_id: String,
    owner_name: String,
    inactive: bool,
    created_ms: f64,
    updated_ms: f64,
    role: Role,
    /// PROC-03: the category it's filed under, if any.
    category_id: Option<String>,
    /// PROC-04: `P00001` (each revision adds its letter), and numbers it had in other workspaces.
    code: Option<String>,
    former_codes: Vec<String>,
    workspace: Option<WsInfo>,
    revisions: Vec<RevisionSummary>,
}

/// GET /api/procedures/{id} — anyone with view access (SHR-04: otherwise `no_access`).
/// POST /api/procedures/{id}/viewed — UI-09: I opened it (anyone who can see it), for Home's
/// Recent on every device (migration 0011).
pub async fn viewed(req: &Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    require(&db, &user, Kind::Procedure, id, Role::Viewer).await?;
    stmt(
        &db,
        "INSERT INTO views (kind, id, user_id, ms) VALUES ('procedure', ?1, ?2, ?3)
         ON CONFLICT (kind, id, user_id) DO UPDATE SET ms = MAX(ms, excluded.ms)",
        &[s(id), s(&user.id), n(now_ms())],
    )?
    .run()
    .await?;
    http::json(&serde_json::json!({ "ok": true }))
}

pub async fn procedure(req: &Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let Access { item, role, workspace } = require(&db, &user, Kind::Procedure, id, Role::Viewer).await?;
    #[derive(Deserialize)]
    struct Row {
        description: String,
        created_ms: f64,
        updated_ms: f64,
        code: Option<String>,
        former_codes: String,
    }
    const ROW: &str = "SELECT description, created_ms, updated_ms, code, former_codes FROM procedures WHERE id = ?1";
    let args = [s(id)];
    let get = || first::<Row>(&db, ROW, &args);
    let mut row: Row = get().await?.ok_or_else(ApiError::no_access)?;
    if let (None, Some(ws)) = (&row.code, &item.workspace_id) {
        // PROC-04: numbered the first time it's opened, if no list got there first.
        if number_pending(env, &db, &user, ws).await.is_ok() {
            row = get().await?.ok_or_else(ApiError::no_access)?;
        }
    }
    let revisions = all(
        &db,
        "SELECT id, letter, state, inactive, created_ms, locked_ms, content_hash FROM revisions WHERE procedure_id = ?1 ORDER BY letter_index",
        &[s(id)],
    )
    .await?;
    http::json(&ProcedureDetail {
        owner_name: owner_name(&db, &item.owner_id).await?,
        id: item.id,
        title: item.name,
        description: row.description,
        owner_id: item.owner_id,
        inactive: item.inactive,
        created_ms: row.created_ms,
        updated_ms: row.updated_ms,
        role,
        category_id: item.category_id,
        code: row.code,
        former_codes: serde_json::from_str(&row.former_codes).unwrap_or_default(),
        workspace,
        revisions,
    })
}

#[derive(Serialize, Deserialize)]
struct ActivityRow {
    id: f64,
    ts_ms: f64,
    actor_user_id: Option<String>,
    actor_name: Option<String>,
    action: String,
    target_type: String,
    target_id: String,
    details_json: String,
}

/// GET /api/procedures/{id}/activity?before={id} — AUD-02, visible to viewers.
pub async fn activity(req: &Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    require(&db, &user, Kind::Procedure, id, Role::Viewer).await?;
    let before = req.url()?.query_pairs().find(|(k, _)| k == "before").and_then(|(_, v)| v.parse::<u64>().ok()).unwrap_or(u64::MAX >> 11);
    let rows: Vec<ActivityRow> = all(
        &db,
        "SELECT a.id, a.ts_ms, a.actor_user_id, u.display_name AS actor_name, a.action, a.target_type, a.target_id, a.details_json
         FROM audit_log a LEFT JOIN users u ON u.id = a.actor_user_id
         WHERE a.procedure_id = ?1 AND a.id < ?2 ORDER BY a.id DESC LIMIT 100",
        &[s(id), n(before)],
    )
    .await?;
    http::json(&rows)
}

/// Shared by the item routes: `acl::Kind` from `/api/{plural}/…`.
pub fn kind_from_plural(plural: &str) -> Result<Kind, ApiError> {
    acl::Kind::from_plural(plural).ok_or_else(ApiError::not_found)
}
