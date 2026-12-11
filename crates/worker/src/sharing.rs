//! Sharing (SHR-01..09), ownership transfer (§5.1) and access requests (SHR-04).

use crate::acl::{load_item, require, resolve, Kind};
use crate::auth::require_user;
use crate::db::{self, all, audit, d1, first, n, s, stmt};
use crate::http::{self, ApiError};
use crate::util::{new_id, now_ms};
use procedures_core::access::{email_domain, Role};
use serde::{Deserialize, Serialize};
use worker::{D1Database, Env, Request, Response};

/// SEC-06 [ASSUMED]: share invitations and access requests per user per hour.
const INVITE_LIMIT: u64 = 200;
const REQUEST_LIMIT: u64 = 50;
const HOUR_MS: u64 = 60 * 60 * 1000;

#[derive(Serialize)]
struct Person {
    id: String,
    display_name: String,
    email: String,
}

#[derive(Serialize)]
struct ShareEntry {
    id: String,
    /// user | email (pending, no account yet) | org | everyone
    kind: String,
    subject_id: String,
    label: String,
    detail: String,
    role: String,
}

#[derive(Serialize)]
struct Shares {
    owner: Person,
    /// The org "share with my org" targets; `None` = owner is in no org (ORG-03).
    owner_org: Option<OrgRef>,
    grants: Vec<ShareEntry>,
}

#[derive(Serialize, Deserialize)]
struct OrgRef {
    id: String,
    name: String,
}

async fn person(db: &D1Database, user_id: &str) -> Result<Person, ApiError> {
    #[derive(Deserialize)]
    struct Row {
        id: String,
        display_name: String,
        email: String,
    }
    let r: Row =
        first(db, "SELECT id, display_name, email FROM users WHERE id = ?1", &[s(user_id)]).await?.ok_or_else(ApiError::not_found)?;
    Ok(Person { id: r.id, display_name: r.display_name, email: r.email })
}

async fn owner_org(db: &D1Database, owner_id: &str) -> Result<Option<OrgRef>, ApiError> {
    first(db, "SELECT o.id, o.name FROM users u JOIN orgs o ON o.id = u.org_id WHERE u.id = ?1", &[s(owner_id)]).await
}

async fn load_shares(db: &D1Database, kind: Kind, id: &str, owner_id: &str) -> Result<Shares, ApiError> {
    #[derive(Deserialize)]
    struct Row {
        id: String,
        subject_kind: String,
        subject_id: String,
        role: String,
        user_name: Option<String>,
        user_email: Option<String>,
        org_name: Option<String>,
    }
    let rows: Vec<Row> = all(
        db,
        "SELECT g.id, g.subject_kind, g.subject_id, g.role, u.display_name AS user_name, u.email AS user_email, o.name AS org_name
         FROM grants g
         LEFT JOIN users u ON g.subject_kind = 'user' AND u.id = g.subject_id
         LEFT JOIN orgs o ON g.subject_kind = 'org' AND o.id = g.subject_id
         WHERE g.resource_type = ?1 AND g.resource_id = ?2
         ORDER BY CASE g.subject_kind WHEN 'everyone' THEN 0 WHEN 'org' THEN 1 ELSE 2 END, g.created_ms",
        &[s(kind.as_str()), s(id)],
    )
    .await?;
    let grants = rows
        .into_iter()
        .map(|r| {
            let (label, detail) = match r.subject_kind.as_str() {
                "user" => (r.user_name.unwrap_or_default(), r.user_email.unwrap_or_default()),
                "email" => (r.subject_id.clone(), "Invited, hasn't signed in yet".into()),
                "org" => (r.org_name.unwrap_or_default(), "Everyone in this organization".into()),
                _ => ("Anyone signed in".into(), "Anyone with the link who signs in can view".into()),
            };
            ShareEntry { id: r.id, kind: r.subject_kind, subject_id: r.subject_id, label, detail, role: r.role }
        })
        .collect();
    Ok(Shares { owner: person(db, owner_id).await?, owner_org: owner_org(db, owner_id).await?, grants })
}

/// GET /api/{kind}/{id}/shares — editors and the owner see who has access.
pub async fn list(req: &Request, env: &Env, kind: Kind, id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let access = require(&db, &user, kind, id, Role::Editor).await?;
    http::json(&load_shares(&db, kind, id, &access.item.owner_id).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "snake_case")]
enum NewShare {
    /// SHR-02 (a): any email, in or out of an org.
    Email { email: String, role: String },
    /// SHR-02 (b): the owner's whole org.
    /// Refused since v0.3 (WS-11); kept so the request parses and gets a clear message.
    #[allow(dead_code)]
    Org { role: String },
    /// SHR-02 (c): any signed-in user, view-only.
    Everyone,
}

fn grant_role(raw: &str) -> Result<Role, ApiError> {
    match Role::parse(raw) {
        // Sharing gives at most Editor (§5.1); ownership is transferred separately.
        Some(r @ (Role::Viewer | Role::Editor)) => Ok(r),
        _ => Err(ApiError::bad_request("role must be viewer or editor")),
    }
}

/// POST /api/{kind}/{id}/shares — add or change a grant (SHR-02, SHR-03, SHR-09).
pub async fn add(req: Request, env: &Env, kind: Kind, id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: NewShare = http::read_json(req).await?;
    let db = d1(env)?;
    let access = require(&db, &user, kind, id, Role::Editor).await?;
    let now = now_ms();
    if !db::rate_limit(&db, &format!("invite:{}", user.id), INVITE_LIMIT, HOUR_MS, now).await? {
        return Err(ApiError::too_many());
    }

    let (subject_kind, subject_id, role) = match body {
        NewShare::Email { email, role } => {
            let email = email.trim().to_ascii_lowercase();
            if email.len() > 254 || email_domain(&email).is_none() {
                return Err(ApiError::bad_request("enter a valid email address"));
            }
            #[derive(Deserialize)]
            struct U {
                id: String,
            }
            match first::<U>(&db, "SELECT id FROM users WHERE email = ?1", &[s(&email)]).await? {
                Some(u) if u.id == access.item.owner_id => return Err(ApiError::new(409, "that person is the owner")),
                Some(u) => ("user", u.id, grant_role(&role)?),
                // SHR-03: pending until that email first signs in.
                None => ("email", email, grant_role(&role)?),
            }
        }
        NewShare::Org { .. } => {
            // WS-11 (v0.3): workspaces replace org-wide sharing. Existing org grants keep working.
            return Err(ApiError::bad_request(
                "sharing with a whole organization was replaced by workspaces; add people to a workspace instead",
            ));
        }
        NewShare::Everyone => ("everyone", String::new(), Role::Viewer),
    };

    let procedure_id = (kind == Kind::Procedure).then_some(id);
    db.batch(vec![
        stmt(
            &db,
            "INSERT INTO grants (id, resource_type, resource_id, subject_kind, subject_id, role, created_by, created_ms)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (resource_type, resource_id, subject_kind, subject_id) DO UPDATE SET role = excluded.role",
            &[s(&new_id()?), s(kind.as_str()), s(id), s(subject_kind), s(&subject_id), s(role.as_str()), s(&user.id), n(now)],
        )?,
        audit(
            &db,
            now,
            Some(&user.id),
            "share.granted",
            kind.as_str(),
            id,
            procedure_id,
            serde_json::json!({ "subject_kind": subject_kind, "subject_id": subject_id, "role": role.as_str() }),
        )?,
    ])
    .await?;
    http::json(&load_shares(&db, kind, id, &access.item.owner_id).await?)
}

/// DELETE /api/{kind}/{id}/shares/{grant_id} — SHR-08: takes effect on the next request.
pub async fn remove(req: Request, env: &Env, kind: Kind, id: &str, grant_id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let db = d1(env)?;
    let access = require(&db, &user, kind, id, Role::Editor).await?;
    #[derive(Deserialize)]
    struct G {
        subject_kind: String,
        subject_id: String,
        role: String,
    }
    let g: G = first(
        &db,
        "SELECT subject_kind, subject_id, role FROM grants WHERE id = ?1 AND resource_type = ?2 AND resource_id = ?3",
        &[s(grant_id), s(kind.as_str()), s(id)],
    )
    .await?
    .ok_or_else(ApiError::not_found)?;
    let now = now_ms();
    db.batch(vec![
        stmt(&db, "DELETE FROM grants WHERE id = ?1", &[s(grant_id)])?,
        audit(
            &db,
            now,
            Some(&user.id),
            "share.revoked",
            kind.as_str(),
            id,
            (kind == Kind::Procedure).then_some(id),
            serde_json::json!({ "subject_kind": g.subject_kind, "subject_id": g.subject_id, "role": g.role }),
        )?,
    ])
    .await?;
    http::json(&load_shares(&db, kind, id, &access.item.owner_id).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Transfer {
    email: String,
}

/// POST /api/{kind}/{id}/owner — §5.1: only the owner can transfer ownership, to an existing
/// user. The previous owner keeps editor access. [ASSUMED]
pub async fn transfer(req: Request, env: &Env, kind: Kind, id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: Transfer = http::read_json(req).await?;
    let db = d1(env)?;
    let access = require(&db, &user, kind, id, Role::Owner).await?;
    if access.item.owner_id != user.id {
        return Err(ApiError::new(403, "only the owner can transfer ownership"));
    }
    #[derive(Deserialize)]
    struct U {
        id: String,
    }
    let email = body.email.trim().to_ascii_lowercase();
    let target: U = first(&db, "SELECT id FROM users WHERE email = ?1", &[s(&email)])
        .await?
        .ok_or_else(|| ApiError::bad_request("the new owner must have signed in to Procedures at least once"))?;
    if target.id == user.id {
        return http::json(&load_shares(&db, kind, id, &user.id).await?);
    }
    let table = match kind {
        Kind::Procedure => "procedures",
        Kind::Folder => "folders",
    };
    let now = now_ms();
    db.batch(vec![
        stmt(&db, &format!("UPDATE {table} SET owner_id = ?2, updated_ms = ?3 WHERE id = ?1"), &[s(id), s(&target.id), n(now)])?,
        // The new owner's own grant is now redundant.
        stmt(
            &db,
            "DELETE FROM grants WHERE resource_type = ?1 AND resource_id = ?2 AND subject_kind = 'user' AND subject_id = ?3",
            &[s(kind.as_str()), s(id), s(&target.id)],
        )?,
        stmt(
            &db,
            "INSERT INTO grants (id, resource_type, resource_id, subject_kind, subject_id, role, created_by, created_ms)
             VALUES (?1, ?2, ?3, 'user', ?4, 'editor', ?4, ?5)
             ON CONFLICT (resource_type, resource_id, subject_kind, subject_id) DO UPDATE SET role = 'editor'",
            &[s(&new_id()?), s(kind.as_str()), s(id), s(&user.id), n(now)],
        )?,
        audit(
            &db,
            now,
            Some(&user.id),
            "ownership.transferred",
            kind.as_str(),
            id,
            (kind == Kind::Procedure).then_some(id),
            serde_json::json!({ "from": user.id, "to": target.id }),
        )?,
    ])
    .await?;
    http::json(&load_shares(&db, kind, id, &target.id).await?)
}

// ---- Access requests (SHR-04) ---------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewRequest {
    resource_type: String,
    resource_id: String,
}

/// POST /api/access-requests. Always answers the same way for missing and private items, so
/// it can't be used to probe for existence (SHR-04).
pub async fn request_access(req: Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: NewRequest = http::read_json(req).await?;
    let kind = Kind::parse(&body.resource_type).ok_or_else(|| ApiError::bad_request("unknown resource type"))?;
    let db = d1(env)?;
    let now = now_ms();
    if !db::rate_limit(&db, &format!("access-request:{}", user.id), REQUEST_LIMIT, HOUR_MS, now).await? {
        return Err(ApiError::too_many());
    }
    if resolve(&db, &user, kind, &body.resource_id).await?.is_some() {
        return http::json(&serde_json::json!({ "status": "has_access" }));
    }
    if load_item(&db, kind, &body.resource_id).await?.is_some() {
        let id = new_id()?;
        db.batch(vec![
            stmt(
                &db,
                "INSERT OR IGNORE INTO access_requests (id, resource_type, resource_id, requester_id, created_ms) VALUES (?1, ?2, ?3, ?4, ?5)",
                &[s(&id), s(kind.as_str()), s(&body.resource_id), s(&user.id), n(now)],
            )?,
            audit(&db, now, Some(&user.id), "access.requested", kind.as_str(), &body.resource_id, None, serde_json::json!({}))?,
        ])
        .await?;
    }
    http::json(&serde_json::json!({ "status": "requested" }))
}

#[derive(Serialize, Deserialize)]
struct Notice {
    id: String,
    resource_type: String,
    resource_id: String,
    title: String,
    requester_id: String,
    requester_name: String,
    requester_email: String,
    created_ms: f64,
}

/// GET /api/notices — open access requests on items I own, or that sit in a workspace where I'm an
/// editor or admin (they can answer them too: `resolve_request` needs Editor). SHR-04 in-app notice.
pub async fn notices(req: &Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let rows: Vec<Notice> = all(
        &db,
        "SELECT r.id, r.resource_type, r.resource_id, COALESCE(p.title, f.name) AS title,
                r.requester_id, u.display_name AS requester_name, u.email AS requester_email, r.created_ms
         FROM access_requests r
         JOIN users u ON u.id = r.requester_id
         LEFT JOIN procedures p ON r.resource_type = 'procedure' AND p.id = r.resource_id
         LEFT JOIN folders f ON r.resource_type = 'folder' AND f.id = r.resource_id
         WHERE r.resolved_ms IS NULL AND r.requester_id <> ?1
           AND (COALESCE(p.owner_id, f.owner_id) = ?1
                OR COALESCE(p.workspace_id, f.workspace_id) IN
                   (SELECT workspace_id FROM workspace_members WHERE user_id = ?1 AND role IN ('editor', 'admin')))
         ORDER BY r.created_ms DESC LIMIT 100",
        &[s(&user.id)],
    )
    .await?;
    http::json(&rows)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Resolve {
    /// grant_viewer | grant_editor | dismiss
    action: String,
}

/// POST /api/access-requests/{id}/resolve — the item's owner or an editor answers a request.
pub async fn resolve_request(req: Request, env: &Env, request_id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: Resolve = http::read_json(req).await?;
    let db = d1(env)?;
    #[derive(Deserialize)]
    struct R {
        resource_type: String,
        resource_id: String,
        requester_id: String,
    }
    let r: R = first(
        &db,
        "SELECT resource_type, resource_id, requester_id FROM access_requests WHERE id = ?1 AND resolved_ms IS NULL",
        &[s(request_id)],
    )
    .await?
    .ok_or_else(ApiError::not_found)?;
    let kind = Kind::parse(&r.resource_type).ok_or_else(ApiError::not_found)?;
    require(&db, &user, kind, &r.resource_id, Role::Editor).await?;
    let (resolution, role) = match body.action.as_str() {
        "grant_viewer" => ("granted_viewer", Some(Role::Viewer)),
        "grant_editor" => ("granted_editor", Some(Role::Editor)),
        "dismiss" => ("dismissed", None),
        _ => return Err(ApiError::bad_request("action must be grant_viewer, grant_editor or dismiss")),
    };
    let now = now_ms();
    let procedure_id = (kind == Kind::Procedure).then_some(r.resource_id.as_str());
    let mut batch = vec![stmt(
        &db,
        "UPDATE access_requests SET resolved_ms = ?2, resolved_by = ?3, resolution = ?4 WHERE id = ?1",
        &[s(request_id), n(now), s(&user.id), s(resolution)],
    )?];
    if let Some(role) = role {
        batch.push(stmt(
            &db,
            "INSERT INTO grants (id, resource_type, resource_id, subject_kind, subject_id, role, created_by, created_ms)
             VALUES (?1, ?2, ?3, 'user', ?4, ?5, ?6, ?7)
             ON CONFLICT (resource_type, resource_id, subject_kind, subject_id) DO UPDATE SET role = excluded.role",
            &[s(&new_id()?), s(kind.as_str()), s(&r.resource_id), s(&r.requester_id), s(role.as_str()), s(&user.id), n(now)],
        )?);
        batch.push(audit(
            &db,
            now,
            Some(&user.id),
            "share.granted",
            kind.as_str(),
            &r.resource_id,
            procedure_id,
            serde_json::json!({ "subject_kind": "user", "subject_id": r.requester_id, "role": role.as_str(), "via": "access_request" }),
        )?);
    } else {
        batch.push(audit(
            &db,
            now,
            Some(&user.id),
            "access.dismissed",
            kind.as_str(),
            &r.resource_id,
            procedure_id,
            serde_json::json!({ "requester_id": r.requester_id }),
        )?);
    }
    db.batch(batch).await?;
    http::json(&serde_json::json!({ "ok": true }))
}
