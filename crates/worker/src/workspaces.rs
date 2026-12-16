//! Workspaces (§20): create, list, archive, members and invite links (WS-01..13).

use crate::acl::{require_ws, workspace_for, WsInfo};
use crate::auth::require_user;
use crate::db::{all, audit, d1, first, n, opt, rate_limit, s, stmt, User};
use crate::http::{self, ApiError};
use crate::util::{new_id, now_ms, random_token};
use procedures_core::auth::session_token_hash as hash_token;
use procedures_core::workspace::{check_admin_change, InviteLink, WsRole, MAX_NAME_CHARS};
use serde::{Deserialize, Serialize};
use worker::{D1Database, Env, Request, Response};

fn ws_name(raw: &str) -> Result<String, ApiError> {
    let name = raw.trim();
    if name.is_empty() || name.chars().count() > MAX_NAME_CHARS {
        return Err(ApiError::bad_request(format!("workspace names are 1–{MAX_NAME_CHARS} characters")));
    }
    procedures_core::text::clean(procedures_core::text::Field::FolderName, name).map_err(|e| ApiError::bad_request(e.to_string()))
}

fn role_param(raw: &str) -> Result<WsRole, ApiError> {
    WsRole::parse(raw).ok_or_else(|| ApiError::bad_request("role must be admin, editor or viewer"))
}

#[derive(Serialize, Deserialize)]
struct WsListRow {
    id: String,
    name: String,
    #[serde(deserialize_with = "crate::db::int_bool")]
    personal: bool,
    #[serde(deserialize_with = "crate::db::int_bool")]
    archived: bool,
    role: String,
    members: f64,
    /// When I joined: the app lands someone in the workspace they joined last.
    joined_ms: f64,
}

/// GET /api/workspaces — the workspaces I'm a member of: team workspaces by name, then my
/// personal one, then archived ones.
pub async fn list(req: &Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let rows: Vec<WsListRow> = all(
        &db,
        "SELECT w.id, w.name, (w.personal_owner_id IS NOT NULL) AS personal, w.archived, m.role,
                (SELECT COUNT(*) FROM workspace_members m2 WHERE m2.workspace_id = w.id) AS members,
                m.created_ms AS joined_ms
         FROM workspace_members m JOIN workspaces w ON w.id = m.workspace_id
         WHERE m.user_id = ?1
         ORDER BY w.archived, personal, w.name COLLATE NOCASE",
        &[s(&user.id)],
    )
    .await?;
    http::json(&rows)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateWs {
    name: String,
}

/// POST /api/workspaces — WS-02: the creator becomes admin.
pub async fn create(req: Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: CreateWs = http::read_json(req).await?;
    let name = ws_name(&body.name)?;
    let db = d1(env)?;
    let now = now_ms();
    if !rate_limit(&db, &format!("ws-create:{}", user.id), 20, 3_600_000, now).await? {
        return Err(ApiError::too_many());
    }
    let (id, mid) = (new_id()?, new_id()?);
    db.batch(vec![
        stmt(
            &db,
            "INSERT INTO workspaces (id, name, created_by, created_ms, updated_ms) VALUES (?1, ?2, ?3, ?4, ?4)",
            &[s(&id), s(&name), s(&user.id), n(now)],
        )?,
        stmt(
            &db,
            "INSERT INTO workspace_members (id, workspace_id, user_id, role, added_by, created_ms) VALUES (?1, ?2, ?3, 'admin', ?3, ?4)",
            &[s(&mid), s(&id), s(&user.id), n(now)],
        )?,
        audit(&db, now, Some(&user.id), "workspace.created", "workspace", &id, None, serde_json::json!({ "name": name }))?,
    ])
    .await?;
    Ok(http::json(&serde_json::json!({ "id": id }))?.with_status(201))
}

/// POST /api/workspaces/personal — WS-03: make my personal workspace, on request only. Answers
/// with its id, and does nothing new if I already have one.
pub async fn create_personal(req: &Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let now = now_ms();
    if let Ok(id) = crate::acl::personal_workspace(&db, &user.id).await {
        return http::json(&serde_json::json!({ "id": id, "created": false }));
    }
    db.batch(crate::auth::personal_workspace_stmts(&db, &user.id, now)?).await?;
    let id = crate::acl::personal_workspace(&db, &user.id).await?;
    db.batch(vec![audit(&db, now, Some(&user.id), "workspace.created", "workspace", &id, None, serde_json::json!({ "personal": true }))?])
        .await?;
    Ok(http::json(&serde_json::json!({ "id": id, "created": true }))?.with_status(201))
}

#[derive(Serialize)]
struct WsDetail {
    #[serde(flatten)]
    ws: WsInfo,
    #[serde(flatten)]
    listing: crate::library::Listing,
}

/// GET /api/workspaces/{id}?q=&category=&show_inactive=1&sort= — the workspace and its
/// procedures (members only; `workspace_listing`).
pub async fn get(req: &Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let ws = require_ws(&db, &user, id, WsRole::Viewer).await?;
    // PROC-04: best effort; a procedure not numbered yet shows without one.
    let _ = crate::library::number_pending(env, &db, &user, id).await;
    let listing = crate::library::workspace_listing(&db, req, id, &user.id).await?;
    http::json(&WsDetail { ws, listing })
}

/// GET /api/workspaces/{id}/drafts — the drafts being written in this workspace, for Home's "Drafts
/// in progress" (edit-draft-procedure.md). Editors only: a viewer can't open a draft to edit it.
/// The caller's own first, then newest; at most 10.
pub async fn drafts(req: &Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    require_ws(&db, &user, id, WsRole::Editor).await?;
    #[derive(Serialize, Deserialize)]
    struct Draft {
        procedure_id: String,
        title: String,
        letter: String,
        created_by: String,
        creator_name: String,
        created_ms: f64,
    }
    let rows: Vec<Draft> = all(
        &db,
        "SELECT p.id AS procedure_id, p.title, v.letter, v.created_by, u.display_name AS creator_name, v.created_ms
         FROM revisions v JOIN procedures p ON p.id = v.procedure_id JOIN users u ON u.id = v.created_by
         WHERE p.workspace_id = ?1 AND v.state = 'draft' AND v.inactive = 0 AND p.inactive = 0
         ORDER BY v.created_by = ?2 DESC, v.created_ms DESC LIMIT 10",
        &[s(id), s(&user.id)],
    )
    .await?;
    http::json(&rows)
}

/// GET /api/workspaces/{id}/recent — UI-09: the procedures and runs I edited or worked on last in
/// this workspace, newest first, at most 8 of each, for Home (parts and stock come from the
/// workspace's inventory, `inv/recent`).
pub async fn recent(req: &Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    require_ws(&db, &user, id, WsRole::Viewer).await?;
    #[derive(Serialize, Deserialize)]
    struct Proc {
        id: String,
        title: String,
        /// PROC-04: its number and latest revision letter, shown as `P00001A`.
        code: Option<String>,
        letter: Option<String>,
        ms: f64,
    }
    #[derive(Serialize, Deserialize)]
    struct Run {
        id: String,
        procedure_title: String,
        procedure_code: Option<String>,
        letter: String,
        number: Option<f64>,
        name: String,
        state: String,
        ms: f64,
    }
    let procedures: Vec<Proc> = all(
        &db,
        "SELECT p.id, p.title, p.code, (SELECT letter FROM revisions WHERE procedure_id = p.id ORDER BY (state = 'locked') DESC, letter_index DESC LIMIT 1) AS letter, e.ms FROM edits e JOIN procedures p ON p.id = e.id
         WHERE e.kind = 'procedure' AND e.user_id = ?2 AND p.workspace_id = ?1 AND p.inactive = 0
         ORDER BY e.ms DESC LIMIT 8",
        &[s(id), s(&user.id)],
    )
    .await?;
    let runs: Vec<Run> = all(
        &db,
        "SELECT r.id, p.title AS procedure_title, p.code AS procedure_code, v.letter, r.number, r.name, r.state, e.ms
         FROM edits e JOIN runs r ON r.id = e.id JOIN revisions v ON v.id = r.revision_id JOIN procedures p ON p.id = r.procedure_id
         WHERE e.kind = 'run' AND e.user_id = ?2 AND p.workspace_id = ?1 AND r.inactive = 0 AND p.inactive = 0
         ORDER BY e.ms DESC LIMIT 8",
        &[s(id), s(&user.id)],
    )
    .await?;
    // Opened on any device (migration 0011).
    let opened: Vec<Proc> = all(
        &db,
        "SELECT p.id, p.title, p.code, (SELECT letter FROM revisions WHERE procedure_id = p.id ORDER BY (state = 'locked') DESC, letter_index DESC LIMIT 1) AS letter, v.ms FROM views v JOIN procedures p ON p.id = v.id
         WHERE v.kind = 'procedure' AND v.user_id = ?2 AND p.workspace_id = ?1 AND p.inactive = 0
         ORDER BY v.ms DESC LIMIT 8",
        &[s(id), s(&user.id)],
    )
    .await?;
    http::json(&serde_json::json!({ "procedures": procedures, "runs": runs, "opened": opened }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateWs {
    name: Option<String>,
    archived: Option<bool>,
}

/// PATCH /api/workspaces/{id} — admins rename and archive (WS-09).
pub async fn update(req: Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: UpdateWs = http::read_json(req).await?;
    let db = d1(env)?;
    let ws = workspace_for(&db, &user.id, id).await?.ok_or_else(ApiError::no_access)?;
    if ws.ws_role() != Some(WsRole::Admin) {
        return Err(if ws.ws_role().is_some() { ApiError::new(403, "workspace admin access required") } else { ApiError::no_access() });
    }
    // Unarchiving is the one change allowed while archived.
    if ws.archived && body.archived != Some(false) {
        return Err(ApiError::new(403, "this workspace is archived, so it's read-only"));
    }
    let now = now_ms();
    let mut batch = Vec::new();
    if let Some(raw) = &body.name {
        let name = ws_name(raw)?;
        batch.push(stmt(&db, "UPDATE workspaces SET name = ?2, updated_ms = ?3 WHERE id = ?1", &[s(id), s(&name), n(now)])?);
        batch.push(audit(
            &db,
            now,
            Some(&user.id),
            "workspace.renamed",
            "workspace",
            id,
            None,
            serde_json::json!({ "from": ws.name, "to": name }),
        )?);
    }
    if let Some(archived) = body.archived {
        if ws.personal && archived {
            return Err(ApiError::bad_request("your personal workspace can't be archived"));
        }
        if archived != ws.archived {
            batch.push(stmt(
                &db,
                "UPDATE workspaces SET archived = ?2, updated_ms = ?3 WHERE id = ?1",
                &[s(id), n(archived as u64), n(now)],
            )?);
            let action = if archived { "workspace.archived" } else { "workspace.unarchived" };
            batch.push(audit(&db, now, Some(&user.id), action, "workspace", id, None, serde_json::json!({}))?);
        }
    }
    if !batch.is_empty() {
        db.batch(batch).await?;
    }
    http::json(&serde_json::json!({ "ok": true }))
}

// ---- Members --------------------------------------------------------------------------------

#[derive(Serialize, Deserialize)]
struct MemberRow {
    id: String,
    user_id: Option<String>,
    email: String,
    name: Option<String>,
    role: String,
    created_ms: f64,
}

async fn members(db: &D1Database, ws_id: &str) -> Result<Vec<MemberRow>, ApiError> {
    all(
        db,
        "SELECT m.id, m.user_id, COALESCE(u.email, m.email) AS email, u.display_name AS name, m.role, m.created_ms
         FROM workspace_members m LEFT JOIN users u ON u.id = m.user_id
         WHERE m.workspace_id = ?1
         ORDER BY CASE m.role WHEN 'admin' THEN 0 WHEN 'editor' THEN 1 ELSE 2 END, COALESCE(u.display_name, m.email) COLLATE NOCASE",
        &[s(ws_id)],
    )
    .await
}

/// GET /api/workspaces/{id}/members — any member can see who else is in it.
pub async fn list_members(req: &Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    require_ws(&db, &user, id, WsRole::Viewer).await?;
    http::json(&members(&db, id).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddMember {
    email: String,
    role: String,
}

/// POST /api/workspaces/{id}/members — WS-05. An email without an account becomes a pending
/// member until it first signs in. Admin can't be given this way (WS-07).
pub async fn add_member(req: Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: AddMember = http::read_json(req).await?;
    let db = d1(env)?;
    let ws = require_ws(&db, &user, id, WsRole::Admin).await?;
    if ws.personal {
        return Err(ApiError::bad_request("your personal workspace can't have other members"));
    }
    let role = role_param(&body.role)?;
    if role == WsRole::Admin {
        return Err(ApiError::bad_request("add them as an editor or viewer first; admin is given to existing members"));
    }
    let email = body.email.trim().to_lowercase();
    if email.len() > 254 || email.split('@').count() != 2 || email.starts_with('@') || email.ends_with('@') {
        return Err(ApiError::bad_request("that isn't an email address"));
    }
    let now = now_ms();
    if !rate_limit(&db, &format!("ws-invite:{}", user.id), 200, 3_600_000, now).await? {
        return Err(ApiError::too_many());
    }
    #[derive(Deserialize)]
    struct U {
        id: String,
    }
    let existing: Option<U> = first(&db, "SELECT id FROM users WHERE email = ?1 COLLATE NOCASE", &[s(&email)]).await?;
    #[derive(Deserialize)]
    struct M {
        id: String,
        role: String,
    }
    let already: Option<M> = first(
        &db,
        "SELECT id, role FROM workspace_members WHERE workspace_id = ?1 AND (user_id = ?2 OR email = ?3 COLLATE NOCASE)",
        &[s(id), opt(existing.as_ref().map(|u| u.id.as_str())), s(&email)],
    )
    .await?;
    if let Some(m) = already {
        let _ = m.id;
        return Err(ApiError::new(409, format!("they're already a member ({}); change their role instead", m.role)));
    }
    let mid = new_id()?;
    let (user_col, email_col) = match &existing {
        Some(u) => (Some(u.id.as_str()), None),
        None => (None, Some(email.as_str())),
    };
    db.batch(vec![
        stmt(
            &db,
            "INSERT INTO workspace_members (id, workspace_id, user_id, email, role, added_by, created_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            &[s(&mid), s(id), opt(user_col), opt(email_col), s(role.as_str()), s(&user.id), n(now)],
        )?,
        audit(&db, now, Some(&user.id), "workspace.member_added", "workspace", id, None, serde_json::json!({ "email": email, "role": role.as_str(), "pending": existing.is_none() }))?,
    ])
    .await?;
    http::json(&members(&db, id).await?)
}

async fn admin_count(db: &D1Database, ws_id: &str) -> Result<usize, ApiError> {
    #[derive(Deserialize)]
    struct C {
        c: f64,
    }
    Ok(first::<C>(
        db,
        "SELECT COUNT(*) AS c FROM workspace_members WHERE workspace_id = ?1 AND role = 'admin' AND user_id IS NOT NULL",
        &[s(ws_id)],
    )
    .await?
    .map_or(0, |c| c.c as usize))
}

#[derive(Deserialize)]
struct Target {
    id: String,
    user_id: Option<String>,
    role: String,
}

async fn target(db: &D1Database, ws_id: &str, member_id: &str) -> Result<Target, ApiError> {
    first(db, "SELECT id, user_id, role FROM workspace_members WHERE workspace_id = ?1 AND id = ?2", &[s(ws_id), s(member_id)])
        .await?
        .ok_or_else(ApiError::not_found)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SetRole {
    role: String,
}

/// PATCH /api/workspaces/{id}/members/{member} — WS-05/07: admins change roles, keeping one admin.
pub async fn set_role(req: Request, env: &Env, id: &str, member_id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: SetRole = http::read_json(req).await?;
    let db = d1(env)?;
    require_ws(&db, &user, id, WsRole::Admin).await?;
    let role = role_param(&body.role)?;
    let t = target(&db, id, member_id).await?;
    if role == WsRole::Admin && t.user_id.is_none() {
        return Err(ApiError::bad_request("they need to sign in once before they can be made an admin"));
    }
    check_admin_change(admin_count(&db, id).await?, t.role == "admin", Some(role)).map_err(|e| ApiError::bad_request(e.to_string()))?;
    let now = now_ms();
    db.batch(vec![
        stmt(&db, "UPDATE workspace_members SET role = ?2 WHERE id = ?1", &[s(&t.id), s(role.as_str())])?,
        audit(
            &db,
            now,
            Some(&user.id),
            "workspace.role_changed",
            "workspace",
            id,
            None,
            serde_json::json!({ "member": t.id, "from": t.role, "to": role.as_str() }),
        )?,
    ])
    .await?;
    http::json(&members(&db, id).await?)
}

/// DELETE /api/workspaces/{id}/members/{member} — admins remove anyone; anyone can remove
/// themselves (leave). The last admin can't go (WS-05). Takes effect at once (WS-08).
pub async fn remove_member(req: &Request, env: &Env, id: &str, member_id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let ws = workspace_for(&db, &user.id, id).await?.ok_or_else(ApiError::no_access)?;
    let my_role = ws.ws_role().ok_or_else(ApiError::no_access)?;
    let t = target(&db, id, member_id).await?;
    let is_self = t.user_id.as_deref() == Some(user.id.as_str());
    if !is_self && my_role != WsRole::Admin {
        return Err(ApiError::new(403, "workspace admin access required"));
    }
    if ws.personal {
        return Err(ApiError::bad_request("you can't leave your personal workspace"));
    }
    check_admin_change(admin_count(&db, id).await?, t.role == "admin", None).map_err(|e| ApiError::bad_request(e.to_string()))?;
    let now = now_ms();
    db.batch(vec![
        stmt(&db, "DELETE FROM workspace_members WHERE id = ?1", &[s(&t.id)])?,
        audit(
            &db,
            now,
            Some(&user.id),
            if is_self { "workspace.left" } else { "workspace.member_removed" },
            "workspace",
            id,
            None,
            serde_json::json!({ "member": t.id, "user_id": t.user_id, "role": t.role }),
        )?,
    ])
    .await?;
    http::json(&serde_json::json!({ "ok": true }))
}

// ---- Invite links ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize)]
struct LinkRow {
    id: String,
    role: String,
    expires_ms: Option<f64>,
    max_uses: Option<f64>,
    uses: f64,
    domain: Option<String>,
    created_ms: f64,
    revoked_ms: Option<f64>,
    created_by_name: Option<String>,
}

/// GET /api/workspaces/{id}/invites — admins see their links (never the tokens).
pub async fn list_invites(req: &Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    require_ws(&db, &user, id, WsRole::Admin).await?;
    let rows: Vec<LinkRow> = all(
        &db,
        "SELECT l.id, l.role, l.expires_ms, l.max_uses, l.uses, l.domain, l.created_ms, l.revoked_ms, u.display_name AS created_by_name
         FROM invite_links l LEFT JOIN users u ON u.id = l.created_by WHERE l.workspace_id = ?1 ORDER BY l.created_ms DESC",
        &[s(id)],
    )
    .await?;
    http::json(&rows)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewLink {
    role: String,
    expires_ms: Option<u64>,
    max_uses: Option<u64>,
    domain: Option<String>,
}

/// POST /api/workspaces/{id}/invites — WS-06. Returns the token once.
pub async fn create_invite(req: Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: NewLink = http::read_json(req).await?;
    let db = d1(env)?;
    let ws = require_ws(&db, &user, id, WsRole::Admin).await?;
    if ws.personal {
        return Err(ApiError::bad_request("your personal workspace can't have other members"));
    }
    let domain = body.domain.and_then(|d| procedures_core::access::normalize_domain(&d));
    let link = InviteLink {
        role: role_param(&body.role)?,
        expires_ms: body.expires_ms,
        max_uses: body.max_uses,
        uses: 0,
        domain: domain.clone(),
        revoked: false,
    };
    link.validate_new().map_err(|e| ApiError::bad_request(e.to_string()))?;
    let now = now_ms();
    let (lid, token) = (new_id()?, random_token()?);
    db.batch(vec![
        stmt(
            &db,
            "INSERT INTO invite_links (id, workspace_id, token_hash, role, expires_ms, max_uses, domain, created_by, created_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            &[
                s(&lid),
                s(id),
                s(&hash_token(&token)),
                s(link.role.as_str()),
                body.expires_ms.map_or(worker::wasm_bindgen::JsValue::NULL, n),
                body.max_uses.map_or(worker::wasm_bindgen::JsValue::NULL, n),
                opt(domain.as_deref()),
                s(&user.id),
                n(now),
            ],
        )?,
        audit(&db, now, Some(&user.id), "workspace.invite_created", "workspace", id, None, serde_json::json!({ "link": lid, "role": link.role.as_str(), "expires_ms": body.expires_ms, "max_uses": body.max_uses, "domain": domain }))?,
    ])
    .await?;
    Ok(http::json(&serde_json::json!({ "id": lid, "token": token, "path": format!("/join/{token}") }))?.with_status(201))
}

/// POST /api/workspaces/{id}/invites/{link}/revoke
pub async fn revoke_invite(req: &Request, env: &Env, id: &str, link_id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    require_ws(&db, &user, id, WsRole::Admin).await?;
    let now = now_ms();
    db.batch(vec![
        stmt(
            &db,
            "UPDATE invite_links SET revoked_ms = ?3 WHERE id = ?1 AND workspace_id = ?2 AND revoked_ms IS NULL",
            &[s(link_id), s(id), n(now)],
        )?,
        audit(&db, now, Some(&user.id), "workspace.invite_revoked", "workspace", id, None, serde_json::json!({ "link": link_id }))?,
    ])
    .await?;
    http::json(&serde_json::json!({ "ok": true }))
}

#[derive(Deserialize)]
struct LinkLookup {
    id: String,
    workspace_id: String,
    workspace_name: String,
    #[serde(deserialize_with = "crate::db::int_bool")]
    archived: bool,
    role: String,
    expires_ms: Option<f64>,
    max_uses: Option<f64>,
    uses: f64,
    domain: Option<String>,
    revoked_ms: Option<f64>,
}

async fn lookup(db: &D1Database, token: &str) -> Result<LinkLookup, ApiError> {
    if token.len() > 128 {
        return Err(ApiError::not_found());
    }
    first(
        db,
        "SELECT l.id, l.workspace_id, w.name AS workspace_name, w.archived, l.role, l.expires_ms, l.max_uses, l.uses, l.domain, l.revoked_ms
         FROM invite_links l JOIN workspaces w ON w.id = l.workspace_id WHERE l.token_hash = ?1",
        &[s(&hash_token(token))],
    )
    .await?
    .ok_or_else(|| ApiError::new(404, "this invite link doesn't exist"))
}

fn as_link(l: &LinkLookup) -> InviteLink {
    InviteLink {
        role: WsRole::parse(&l.role).unwrap_or(WsRole::Viewer),
        expires_ms: l.expires_ms.map(|v| v as u64),
        max_uses: l.max_uses.map(|v| v as u64),
        uses: l.uses as u64,
        domain: l.domain.clone(),
        revoked: l.revoked_ms.is_some(),
    }
}

async fn my_role(db: &D1Database, user: &User, ws_id: &str) -> Result<Option<WsRole>, ApiError> {
    Ok(workspace_for(db, &user.id, ws_id).await?.and_then(|w| w.ws_role()))
}

/// GET /api/invites/{token} — what joining would do, for the /join page.
pub async fn preview_invite(req: &Request, env: &Env, token: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let l = lookup(&db, token).await?;
    let problem = as_link(&l).check_use(&user.email, now_ms()).err().map(|e| e.to_string());
    let current = my_role(&db, &user, &l.workspace_id).await?;
    http::json(&serde_json::json!({
        "workspace_id": l.workspace_id,
        "workspace_name": l.workspace_name,
        "role": l.role,
        "current_role": current.map(WsRole::as_str),
        "problem": if l.archived { Some("this workspace is archived".to_string()) } else { problem },
    }))
}

/// POST /api/invites/{token}/accept — WS-06: join at once. An existing member is never
/// downgraded; a lower role is raised to the link's role.
pub async fn accept_invite(req: &Request, env: &Env, token: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let now = now_ms();
    if !rate_limit(&db, &format!("ws-join:{}", user.id), 50, 3_600_000, now).await? {
        return Err(ApiError::too_many());
    }
    let l = lookup(&db, token).await?;
    if l.archived {
        return Err(ApiError::bad_request("this workspace is archived"));
    }
    let link = as_link(&l);
    link.check_use(&user.email, now).map_err(|e| ApiError::bad_request(e.to_string()))?;
    let current = my_role(&db, &user, &l.workspace_id).await?;
    if current.is_some_and(|c| c >= link.role) {
        return http::json(&serde_json::json!({ "workspace_id": l.workspace_id, "role": current.map(WsRole::as_str), "joined": false }));
    }
    // Count the use only if it's still within the limit (two joins racing for the last use).
    #[derive(Deserialize)]
    struct Used {
        #[allow(dead_code)]
        uses: f64,
    }
    let used: Option<Used> = first(
        &db,
        "UPDATE invite_links SET uses = uses + 1 WHERE id = ?1 AND revoked_ms IS NULL AND (max_uses IS NULL OR uses < max_uses) RETURNING uses",
        &[s(&l.id)],
    )
    .await?;
    if used.is_none() {
        return Err(ApiError::bad_request("this invite link has been used as many times as it allows"));
    }
    let mid = new_id()?;
    db.batch(vec![
        stmt(
            &db,
            "INSERT INTO workspace_members (id, workspace_id, user_id, role, added_by, created_ms) VALUES (?1, ?2, ?3, ?4, NULL, ?5)
             ON CONFLICT(workspace_id, user_id) WHERE user_id IS NOT NULL DO UPDATE SET role = excluded.role",
            &[s(&mid), s(&l.workspace_id), s(&user.id), s(link.role.as_str()), n(now)],
        )?,
        audit(
            &db,
            now,
            Some(&user.id),
            "workspace.joined_by_link",
            "workspace",
            &l.workspace_id,
            None,
            serde_json::json!({ "link": l.id, "role": link.role.as_str(), "previous": current.map(WsRole::as_str) }),
        )?,
    ])
    .await?;
    http::json(&serde_json::json!({ "workspace_id": l.workspace_id, "role": link.role.as_str(), "joined": true }))
}

/// GET /api/workspaces/{id}/people?q= — members for pickers (run assignees, RUN-04 amended).
pub async fn people(req: &Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    require_ws(&db, &user, id, WsRole::Viewer).await?;
    let q = req.url()?.query_pairs().find(|(k, _)| k == "q").map(|(_, v)| v.trim().to_string()).unwrap_or_default();
    if q.chars().count() > 100 {
        return Err(ApiError::bad_request("search is too long"));
    }
    let like = format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
    #[derive(Serialize, Deserialize)]
    struct Person {
        id: String,
        display_name: String,
        email: String,
    }
    let rows: Vec<Person> = all(
        &db,
        "SELECT u.id, u.display_name, u.email FROM workspace_members m JOIN users u ON u.id = m.user_id
         WHERE m.workspace_id = ?1 AND (u.email LIKE ?2 ESCAPE '\\' OR u.display_name LIKE ?2 ESCAPE '\\')
         ORDER BY u.display_name COLLATE NOCASE LIMIT 50",
        &[s(id), s(&like)],
    )
    .await?;
    http::json(&rows)
}
