//! Revisions (REV-01..09) and the draft editor's connection (EDIT-13..17).

use crate::acl::{require, Kind};
use crate::auth::require_user;
use crate::db::{all, audit, d1, first, n, s, stmt, User};
use crate::http::{self, ApiError};
use crate::util::{new_id, now_ms};
use procedures_core::access::Role;
use procedures_core::revision::RevisionContent;
use procedures_core::revletter::letter_for_index;
use serde::{Deserialize, Serialize};
use worker::wasm_bindgen::JsValue;
use worker::{D1Database, Env, Headers, Method, Request, RequestInit, Response, Stub};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RevisionRow {
    pub id: String,
    pub procedure_id: String,
    pub letter: String,
    pub letter_index: f64,
    pub state: String,
    #[serde(deserialize_with = "crate::db::int_bool")]
    pub inactive: bool,
    #[serde(skip_serializing)]
    pub content_json: Option<String>,
    pub content_hash: Option<String>,
    pub created_ms: f64,
    pub locked_ms: Option<f64>,
}

impl RevisionRow {
    pub fn is_locked(&self) -> bool {
        self.state == "locked"
    }
}

pub async fn load(db: &D1Database, id: &str) -> Result<Option<RevisionRow>, ApiError> {
    first(
        db,
        "SELECT id, procedure_id, letter, letter_index, state, inactive, content_json, content_hash, created_ms, locked_ms FROM revisions WHERE id = ?1",
        &[s(id)],
    )
    .await
}

/// Load a revision and require a role on its procedure. Missing looks like no access (SHR-04).
pub(crate) async fn require_revision(db: &D1Database, user: &User, id: &str, min: Role) -> Result<(RevisionRow, Role), ApiError> {
    let rev = load(db, id).await?.ok_or_else(ApiError::no_access)?;
    let access = require(db, user, Kind::Procedure, &rev.procedure_id, min).await?;
    Ok((rev, access.role))
}

fn draft_stub(env: &Env, revision_id: &str) -> Result<Stub, ApiError> {
    Ok(env.durable_object("DRAFTS")?.id_from_name(revision_id)?.get_stub()?)
}

/// Call the draft's Durable Object. `extra` headers are added to the routing headers.
async fn call_draft(env: &Env, rev: &RevisionRow, method: Method, path: &str, body: Option<String>) -> Result<Response, ApiError> {
    let headers = Headers::new();
    headers.set("X-Revision-Id", &rev.id)?;
    headers.set("X-Procedure-Id", &rev.procedure_id)?;
    headers.set("Content-Type", "application/json")?;
    let mut init = RequestInit::new();
    init.with_method(method).with_headers(headers).with_body(body.map(|b| JsValue::from_str(&b)));
    let req = Request::new_with_init(&format!("https://draft{path}"), &init)?;
    Ok(draft_stub(env, &rev.id)?.fetch_with_request(req).await?)
}

/// The revision's content: stored at lock for locked revisions (REV-05), live for drafts.
pub async fn content_of(env: &Env, rev: &RevisionRow) -> Result<RevisionContent, ApiError> {
    if rev.is_locked() {
        let json = rev.content_json.as_deref().ok_or_else(|| ApiError::new(500, "locked revision has no content"))?;
        return serde_json::from_str(json).map_err(|e| ApiError::new(500, e.to_string()));
    }
    #[derive(Deserialize)]
    struct Live {
        content: RevisionContent,
    }
    let mut resp = call_draft(env, rev, Method::Get, "/content", None).await?;
    Ok(resp.json::<Live>().await?.content)
}

#[derive(Serialize)]
struct RevisionDetail {
    #[serde(flatten)]
    revision: RevisionRow,
    procedure_title: String,
    role: Role,
    content: RevisionContent,
    /// REV-07: the newest locked revision letter, when this one is older.
    superseded_by: Option<String>,
}

/// GET /api/revisions/{id}
pub async fn get(req: &Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let (rev, role) = require_revision(&db, &user, id, Role::Viewer).await?;
    let content = content_of(env, &rev).await?;
    #[derive(Deserialize)]
    struct Newest {
        letter: Option<String>,
        title: String,
    }
    let newest: Option<Newest> = first(
        &db,
        "SELECT r.letter, p.title FROM procedures p LEFT JOIN revisions r ON r.procedure_id = p.id AND r.state = 'locked'
         WHERE p.id = ?1 ORDER BY r.letter_index DESC LIMIT 1",
        &[s(&rev.procedure_id)],
    )
    .await?;
    let (procedure_title, newest_letter) = newest.map(|n| (n.title, n.letter)).unwrap_or_default();
    let superseded_by = newest_letter.filter(|l| rev.is_locked() && *l != rev.letter);
    http::json(&RevisionDetail { revision: rev, procedure_title, role, content, superseded_by })
}

/// GET /api/revisions/{id}/ws — live editing (editors) or watching (viewers).
pub async fn socket(req: Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    // SEC-05: WebSocket upgrades must come from our own page.
    http::require_same_origin(&req, env)?;
    if req.headers().get("Upgrade")?.as_deref() != Some("websocket") {
        return Err(ApiError::bad_request("expected a WebSocket upgrade"));
    }
    let user = require_user(&req, env).await?;
    let db = d1(env)?;
    let (rev, role) = require_revision(&db, &user, id, Role::Viewer).await?;
    if rev.is_locked() {
        return Err(ApiError::new(409, "this revision is locked"));
    }
    let headers = Headers::new();
    headers.set("Upgrade", "websocket")?;
    headers.set("X-Revision-Id", &rev.id)?;
    headers.set("X-Procedure-Id", &rev.procedure_id)?;
    headers.set("X-Session-User", &user.id)?;
    headers.set("X-Session-Name", &user.display_name)?;
    headers.set("X-Session-Role", role.as_str())?;
    headers.set("X-Session-Key", &new_id()?)?;
    let mut init = RequestInit::new();
    init.with_method(Method::Get).with_headers(headers);
    let forwarded = Request::new_with_init("https://draft/ws", &init)?;
    Ok(draft_stub(env, &rev.id)?.fetch_with_request(forwarded).await?)
}

/// POST /api/revisions/{id}/lock — REV-04..06. The confirmation dialog is the client's job;
/// the server validates, freezes and hashes the content.
pub async fn lock(req: Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let db = d1(env)?;
    let (rev, _) = require_revision(&db, &user, id, Role::Editor).await?;
    if rev.is_locked() {
        return Err(ApiError::new(409, format!("Rev {} is already locked", rev.letter)));
    }
    if rev.inactive {
        return Err(ApiError::new(409, "inactive drafts can't be locked"));
    }
    // MAKE-03: a revision that makes or uses parts locks only when every part revision it
    // references is locked and in this procedure's workspace.
    let (ws, title) = crate::inventory::procedure_workspace(&db, &rev.procedure_id).await?;
    let mut draft = content_of(env, &rev).await?;
    let _ = draft.validate_and_normalise();
    let checks: Vec<String> = draft.all_nodes().flat_map(|n| n.verifications.iter().filter_map(|v| v.input.clone())).collect();
    if draft.make.is_some() || !checks.is_empty() {
        let body = serde_json::json!({ "spec": draft.make.clone().unwrap_or_default(), "verification_inputs": checks });
        let (status, v) = crate::inventory::internal(env, &ws, &user, "refs", body).await?;
        if status != 200 {
            return Err(ApiError::new(status, v["error"].as_str().unwrap_or("the part check failed").to_string()));
        }
        let problems: Vec<String> = v["problems"].as_array().into_iter().flatten().filter_map(|p| p.as_str().map(String::from)).collect();
        if !problems.is_empty() {
            return Err(ApiError::new(409, format!("Can't lock yet: {}", problems.join(" "))));
        }
    }
    let mut resp = call_draft(env, &rev, Method::Post, "/lock", None).await?;
    #[derive(Deserialize)]
    struct Locked {
        content: Option<RevisionContent>,
        hash: Option<String>,
        error: Option<String>,
    }
    let status = resp.status_code();
    let body: Locked = resp.json().await?;
    if status != 200 {
        return Err(ApiError::new(status, body.error.unwrap_or_else(|| "lock failed".into())));
    }
    let (content, hash) = body.content.zip(body.hash).ok_or_else(|| ApiError::new(500, "lock returned no content"))?;
    let now = now_ms();
    let mut batch = vec![
        stmt(
            &db,
            "UPDATE revisions SET state = 'locked', content_json = ?2, content_hash = ?3, locked_by = ?4, locked_ms = ?5 WHERE id = ?1 AND state = 'draft'",
            &[s(id), s(&serde_json::to_string(&content).map_err(|e| ApiError::new(500, e.to_string()))?), s(&hash), s(&user.id), n(now)],
        )?,
        stmt(&db, "UPDATE procedures SET updated_ms = ?2 WHERE id = ?1", &[s(&rev.procedure_id), n(now)])?,
        audit(&db, now, Some(&user.id), "revision.locked", "revision", id, Some(&rev.procedure_id), serde_json::json!({ "letter": rev.letter, "hash": hash }))?,
        crate::db::touched(&db, "procedure", &rev.procedure_id, &user.id, now)?,
    ];
    // IMG-07: instructional images become viewable to everyone who can view this procedure.
    for sha in content.all_nodes().flat_map(|n| n.images.iter().map(|i| i.sha256.clone())) {
        batch.push(stmt(
            &db,
            "INSERT OR IGNORE INTO image_refs (sha256, procedure_id) SELECT ?1, ?2 WHERE EXISTS (SELECT 1 FROM images WHERE sha256 = ?1)",
            &[s(&sha), s(&rev.procedure_id)],
        )?);
    }
    db.batch(batch).await?;
    // MAKE-03 prompt, TRC-01: the workspace remembers which procedures make and use which parts.
    if content.make.is_some() {
        let body = serde_json::json!({ "procedure_id": rev.procedure_id, "revision_id": id, "letter": rev.letter, "title": title, "spec": content.make });
        let _ = crate::inventory::internal(env, &ws, &user, "register", body).await;
    }
    http::json(&serde_json::json!({ "letter": rev.letter, "hash": hash }))
}

/// POST /api/procedures/{id}/revisions — REV-01..03: next letter, copy of the latest locked.
pub async fn create(req: Request, env: &Env, procedure_id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let db = d1(env)?;
    require(&db, &user, Kind::Procedure, procedure_id, Role::Editor).await?;
    let revs: Vec<RevisionRow> = all(
        &db,
        "SELECT id, procedure_id, letter, letter_index, state, inactive, NULL AS content_json, content_hash, created_ms, locked_ms
         FROM revisions WHERE procedure_id = ?1 ORDER BY letter_index",
        &[s(procedure_id)],
    )
    .await?;
    if let Some(draft) = revs.iter().find(|r| !r.is_locked() && !r.inactive) {
        return Err(ApiError::new(409, format!("Rev {} is still a draft. Lock it before starting a new revision.", draft.letter)));
    }
    let next_index = revs.iter().map(|r| r.letter_index as u32 + 1).max().unwrap_or(0);
    let letter = letter_for_index(next_index);
    let id = new_id()?;
    let now = now_ms();
    db.batch(vec![
        stmt(
            &db,
            "INSERT INTO revisions (id, procedure_id, letter_index, letter, state, created_by, created_ms) VALUES (?1, ?2, ?3, ?4, 'draft', ?5, ?6)",
            &[s(&id), s(procedure_id), n(next_index as u64), s(&letter), s(&user.id), n(now)],
        )?,
        stmt(&db, "UPDATE procedures SET updated_ms = ?2 WHERE id = ?1", &[s(procedure_id), n(now)])?,
        audit(&db, now, Some(&user.id), "revision.created", "revision", &id, Some(procedure_id), serde_json::json!({ "letter": letter }))?,
        crate::db::touched(&db, "procedure", procedure_id, &user.id, now)?,
    ])
    .await?;
    Ok(http::json(&serde_json::json!({ "id": id, "letter": letter }))?.with_status(201))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateRevision {
    inactive: bool,
}

/// PATCH /api/revisions/{id} — REV-08: mark inactive or reactivate. Never deleted.
pub async fn update(req: Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: UpdateRevision = http::read_json(req).await?;
    let db = d1(env)?;
    let (rev, _) = require_revision(&db, &user, id, Role::Editor).await?;
    if rev.inactive == body.inactive {
        return http::json(&serde_json::json!({ "ok": true }));
    }
    if !body.inactive && !rev.is_locked() {
        // REV-01: reactivating a draft can't create a second active draft.
        #[derive(Deserialize)]
        struct C {
            c: f64,
        }
        let active: Option<C> = first(
            &db,
            "SELECT COUNT(*) AS c FROM revisions WHERE procedure_id = ?1 AND state = 'draft' AND inactive = 0",
            &[s(&rev.procedure_id)],
        )
        .await?;
        if active.is_some_and(|c| c.c > 0.0) {
            return Err(ApiError::new(409, "another draft is active; lock or deactivate it first"));
        }
    }
    let now = now_ms();
    let action = if body.inactive { "revision.inactive_set" } else { "revision.reactivated" };
    db.batch(vec![
        stmt(&db, "UPDATE revisions SET inactive = ?2 WHERE id = ?1", &[s(id), n(body.inactive as u64)])?,
        audit(&db, now, Some(&user.id), action, "revision", id, Some(&rev.procedure_id), serde_json::json!({ "letter": rev.letter }))?,
        crate::db::touched(&db, "procedure", &rev.procedure_id, &user.id, now)?,
    ])
    .await?;
    if !rev.is_locked() {
        call_draft(env, &rev, Method::Post, "/inactive", Some(serde_json::json!({ "inactive": body.inactive }).to_string())).await?;
    }
    http::json(&serde_json::json!({ "ok": true }))
}

/// GET /api/revisions/{id}/snapshots and /snapshots/{sid} — EDIT-17 version history.
pub async fn snapshots(req: &Request, env: &Env, id: &str, snapshot: Option<&str>) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let (rev, _) = require_revision(&db, &user, id, Role::Viewer).await?;
    let path = match snapshot {
        Some(sid) if sid.bytes().all(|b| b.is_ascii_digit()) && sid.len() <= 12 => format!("/snapshots/{sid}"),
        Some(_) => return Err(ApiError::not_found()),
        None => "/snapshots".to_string(),
    };
    let mut resp = call_draft(env, &rev, Method::Get, &path, None).await?;
    let status = resp.status_code();
    let text = resp.text().await?;
    let headers = Headers::new();
    headers.set("Content-Type", "application/json")?;
    Ok(Response::ok(text)?.with_status(status).with_headers(headers))
}
