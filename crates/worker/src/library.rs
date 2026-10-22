//! Procedures and folders: create, list, search, rename, move, mark inactive (PROC-*, SHR-05..07,
//! UI-07, AUD-02). Nothing here deletes anything.

use crate::acl::{self, accessible_folders_cte, folder_chain, require, Access, Crumb, Kind, GRANT_MATCHES_ME, MAX_FOLDER_DEPTH};
use crate::auth::require_user;
use crate::db::{all, audit, d1, first, n, opt, s, stmt, User};
use crate::http::{self, ApiError};
use crate::util::{new_id, now_ms};
use procedures_core::access::Role;
use procedures_core::text::{clean, Field};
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
}

const FOLDER_COLS: &str =
    "SELECT 'folder' AS kind, f.id, f.name, '' AS description, f.owner_id, u.display_name AS owner_name, f.inactive, f.updated_ms \
     FROM folders f JOIN users u ON u.id = f.owner_id";
const PROCEDURE_COLS: &str =
    "SELECT 'procedure' AS kind, p.id, p.title AS name, p.description, p.owner_id, u.display_name AS owner_name, p.inactive, p.updated_ms \
     FROM procedures p JOIN users u ON u.id = p.owner_id";

#[derive(Serialize)]
struct Listing {
    folders: Vec<ListItem>,
    procedures: Vec<ListItem>,
}

/// GET /api/library — My Procedures root (SHR-05).
pub async fn my_root(req: &Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let inactive = n(show_inactive(req)? as u64);
    let folders = all(
        &db,
        &format!(
            "{FOLDER_COLS} WHERE f.owner_id = ?1 AND f.parent_id IS NULL AND (?2 = 1 OR f.inactive = 0) ORDER BY f.name COLLATE NOCASE"
        ),
        &[s(&user.id), inactive.clone()],
    )
    .await?;
    let procedures = all(
        &db,
        &format!(
            "{PROCEDURE_COLS} WHERE p.owner_id = ?1 AND p.folder_id IS NULL AND (?2 = 1 OR p.inactive = 0) ORDER BY p.title COLLATE NOCASE"
        ),
        &[s(&user.id), inactive],
    )
    .await?;
    http::json(&Listing { folders, procedures })
}

/// GET /api/shared — SHR-07: items shared directly with me (by user, email or org) that I don't own.
pub async fn shared_with_me(req: &Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let [a1, a2, a3] = me_args(&user);
    let inactive = n(show_inactive(req)? as u64);
    let args = [a1, a2, a3, inactive];
    let folders = all(
        &db,
        &format!(
            "{FOLDER_COLS} WHERE f.owner_id != ?1 AND (?4 = 1 OR f.inactive = 0)
             AND EXISTS (SELECT 1 FROM grants g WHERE g.resource_type = 'folder' AND g.resource_id = f.id AND {GRANT_MATCHES_ME})
             ORDER BY f.name COLLATE NOCASE"
        ),
        &args,
    )
    .await?;
    let procedures = all(
        &db,
        &format!(
            "{PROCEDURE_COLS} WHERE p.owner_id != ?1 AND (?4 = 1 OR p.inactive = 0)
             AND EXISTS (SELECT 1 FROM grants g WHERE g.resource_type = 'procedure' AND g.resource_id = p.id AND {GRANT_MATCHES_ME})
             ORDER BY p.title COLLATE NOCASE"
        ),
        &args,
    )
    .await?;
    http::json(&Listing { folders, procedures })
}

/// GET /api/search?q=…&show_inactive=1 — UI-07: procedures I can access, by title.
pub async fn search(req: &Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let url = req.url()?;
    let q = url.query_pairs().find(|(k, _)| k == "q").map(|(_, v)| v.trim().to_string()).unwrap_or_default();
    if q.chars().count() > 200 {
        return Err(ApiError::bad_request("search is too long"));
    }
    let like = format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"));
    let db = d1(env)?;
    let [a1, a2, a3] = me_args(&user);
    let procedures: Vec<ListItem> = all(
        &db,
        &format!(
            "WITH RECURSIVE {cte}
             {PROCEDURE_COLS}
             WHERE (p.owner_id = ?1
                    OR p.folder_id IN (SELECT id FROM acc)
                    OR EXISTS (SELECT 1 FROM grants g WHERE g.resource_type = 'procedure' AND g.resource_id = p.id AND {GRANT_MATCHES_ME}))
               AND p.title LIKE ?4 ESCAPE '\\'
               AND (?5 = 1 OR p.inactive = 0)
             ORDER BY p.updated_ms DESC LIMIT 50",
            cte = accessible_folders_cte()
        ),
        &[a1, a2, a3, s(&like), n(show_inactive(req)? as u64)],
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

/// GET /api/offline/manifest — OFF-02c: every active procedure I can access (owned, shared, or
/// inside a shared folder, plus link-shared ones I've been given directly) with its latest active
/// locked revision, so the client can cache those and start runs offline.
pub async fn offline_manifest(req: &Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let [a1, a2, a3] = me_args(&user);
    let rows: Vec<ManifestEntry> = all(
        &db,
        &format!(
            "WITH RECURSIVE {cte}
             SELECT p.id AS procedure_id, p.title, p.updated_ms, r.id AS revision_id, r.letter, r.content_hash
             FROM procedures p
             LEFT JOIN revisions r ON r.id = (
               SELECT id FROM revisions WHERE procedure_id = p.id AND state = 'locked' AND inactive = 0 ORDER BY letter_index DESC LIMIT 1)
             WHERE p.inactive = 0
               AND (p.owner_id = ?1
                    OR p.folder_id IN (SELECT id FROM acc)
                    OR EXISTS (SELECT 1 FROM grants g WHERE g.resource_type = 'procedure' AND g.resource_id = p.id AND {GRANT_MATCHES_ME}))
             ORDER BY p.updated_ms DESC LIMIT 1000",
            cte = accessible_folders_cte()
        ),
        &[a1, a2, a3],
    )
    .await?;
    http::json(&rows)
}

// ---- Folders --------------------------------------------------------------------------------

#[derive(Serialize)]
struct FolderDetail {
    id: String,
    name: String,
    owner_id: String,
    owner_name: String,
    inactive: bool,
    role: Role,
    breadcrumb: Vec<Crumb>,
    folders: Vec<ListItem>,
    procedures: Vec<ListItem>,
}

async fn owner_name(db: &D1Database, owner_id: &str) -> Result<String, ApiError> {
    #[derive(Deserialize)]
    struct Row {
        display_name: String,
    }
    Ok(first::<Row>(db, "SELECT display_name FROM users WHERE id = ?1", &[s(owner_id)]).await?.map(|r| r.display_name).unwrap_or_default())
}

/// GET /api/folders/{id}
pub async fn folder(req: &Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let access = require(&db, &user, Kind::Folder, id, Role::Viewer).await?;
    let inactive = n(show_inactive(req)? as u64);
    let folders = all(
        &db,
        &format!("{FOLDER_COLS} WHERE f.parent_id = ?1 AND (?2 = 1 OR f.inactive = 0) ORDER BY f.name COLLATE NOCASE"),
        &[s(id), inactive.clone()],
    )
    .await?;
    let procedures = all(
        &db,
        &format!("{PROCEDURE_COLS} WHERE p.folder_id = ?1 AND (?2 = 1 OR p.inactive = 0) ORDER BY p.title COLLATE NOCASE"),
        &[s(id), inactive],
    )
    .await?;
    let Access { item, role, breadcrumb } = access;
    http::json(&FolderDetail {
        owner_name: owner_name(&db, &item.owner_id).await?,
        id: item.id,
        name: item.name,
        owner_id: item.owner_id,
        inactive: item.inactive,
        role,
        breadcrumb,
        folders,
        procedures,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateFolder {
    name: String,
    parent_id: Option<String>,
}

/// POST /api/folders — SHR-06. Inside another folder needs editor there.
pub async fn create_folder(req: Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: CreateFolder = http::read_json(req).await?;
    let name = text(Field::FolderName, &body.name)?;
    let db = d1(env)?;
    if let Some(parent) = &body.parent_id {
        require(&db, &user, Kind::Folder, parent, Role::Editor).await?;
        if folder_chain(&db, Some(parent)).await?.len() >= MAX_FOLDER_DEPTH {
            return Err(ApiError::bad_request(format!("folders can be nested at most {MAX_FOLDER_DEPTH} deep")));
        }
    }
    let id = new_id()?;
    let now = now_ms();
    db.batch(vec![
        stmt(
            &db,
            "INSERT INTO folders (id, name, parent_id, owner_id, created_ms, updated_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            &[s(&id), s(&name), opt(body.parent_id.as_deref()), s(&user.id), n(now)],
        )?,
        audit(
            &db,
            now,
            Some(&user.id),
            "folder.created",
            "folder",
            &id,
            None,
            serde_json::json!({ "name": name, "parent_id": body.parent_id }),
        )?,
    ])
    .await?;
    Ok(http::json(&serde_json::json!({ "id": id }))?.with_status(201))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateItem {
    /// Folder name or procedure title.
    name: Option<String>,
    description: Option<String>,
    inactive: Option<bool>,
}

/// PATCH /api/folders/{id} and /api/procedures/{id}: rename, describe, mark (in)active.
pub async fn update_item(req: Request, env: &Env, kind: Kind, id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: UpdateItem = http::read_json(req).await?;
    let db = d1(env)?;
    let access = require(&db, &user, kind, id, Role::Editor).await?;
    let now = now_ms();
    let procedure_id = (kind == Kind::Procedure).then_some(id);
    let (table, name_col) = match kind {
        Kind::Procedure => ("procedures", "title"),
        Kind::Folder => ("folders", "name"),
    };
    let mut batch = Vec::new();

    if let Some(raw) = &body.name {
        let name = text(if kind == Kind::Procedure { Field::ProcedureTitle } else { Field::FolderName }, raw)?;
        batch.push(stmt(&db, &format!("UPDATE {table} SET {name_col} = ?2, updated_ms = ?3 WHERE id = ?1"), &[s(id), s(&name), n(now)])?);
        batch.push(audit(
            &db,
            now,
            Some(&user.id),
            &format!("{}.renamed", kind.as_str()),
            kind.as_str(),
            id,
            procedure_id,
            serde_json::json!({ "from": access.item.name, "to": name }),
        )?);
    }
    if let Some(raw) = &body.description {
        if kind != Kind::Procedure {
            return Err(ApiError::bad_request("folders have no description"));
        }
        let description = text(Field::ProcedureDescription, raw)?;
        batch.push(stmt(&db, "UPDATE procedures SET description = ?2, updated_ms = ?3 WHERE id = ?1", &[s(id), s(&description), n(now)])?);
        batch.push(audit(&db, now, Some(&user.id), "procedure.described", "procedure", id, procedure_id, serde_json::json!({}))?);
    }
    if let Some(inactive) = body.inactive {
        if inactive != access.item.inactive {
            batch.push(stmt(
                &db,
                &format!("UPDATE {table} SET inactive = ?2, updated_ms = ?3 WHERE id = ?1"),
                &[s(id), n(inactive as u64), n(now)],
            )?);
            let action = if inactive { "inactive_set" } else { "reactivated" };
            batch.push(audit(
                &db,
                now,
                Some(&user.id),
                &format!("{}.{action}", kind.as_str()),
                kind.as_str(),
                id,
                procedure_id,
                serde_json::json!({}),
            )?);
        }
    }
    if !batch.is_empty() {
        db.batch(batch).await?;
    }
    http::json(&serde_json::json!({ "ok": true }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Move {
    /// Destination folder; `null` = the owner's My Procedures root.
    folder_id: Option<String>,
}

/// POST /api/{procedures|folders}/{id}/move — SHR-06. Needs editor on the item and on the
/// destination. Only the owner may move an item to their own root, since the root is theirs.
pub async fn move_item(req: Request, env: &Env, kind: Kind, id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: Move = http::read_json(req).await?;
    let db = d1(env)?;
    let access = require(&db, &user, kind, id, Role::Editor).await?;
    match &body.folder_id {
        None if access.item.owner_id != user.id => {
            return Err(ApiError::new(403, "only the owner can move this to their My Procedures"));
        }
        None => {}
        Some(dest) => {
            require(&db, &user, Kind::Folder, dest, Role::Editor).await?;
            let chain = folder_chain(&db, Some(dest)).await?;
            if kind == Kind::Folder {
                if chain.iter().any(|f| f.id == id) {
                    return Err(ApiError::bad_request("a folder can't be moved into itself"));
                }
                if chain.len() + 1 + subtree_height(&db, id).await? > MAX_FOLDER_DEPTH {
                    return Err(ApiError::bad_request(format!("folders can be nested at most {MAX_FOLDER_DEPTH} deep")));
                }
            }
        }
    }
    if body.folder_id == access.item.parent_id {
        return http::json(&serde_json::json!({ "ok": true }));
    }
    let now = now_ms();
    let (table, col) = match kind {
        Kind::Procedure => ("procedures", "folder_id"),
        Kind::Folder => ("folders", "parent_id"),
    };
    db.batch(vec![
        stmt(
            &db,
            &format!("UPDATE {table} SET {col} = ?2, updated_ms = ?3 WHERE id = ?1"),
            &[s(id), opt(body.folder_id.as_deref()), n(now)],
        )?,
        audit(
            &db,
            now,
            Some(&user.id),
            &format!("{}.moved", kind.as_str()),
            kind.as_str(),
            id,
            (kind == Kind::Procedure).then_some(id),
            serde_json::json!({ "from": access.item.parent_id, "to": body.folder_id }),
        )?,
    ])
    .await?;
    http::json(&serde_json::json!({ "ok": true }))
}

async fn subtree_height(db: &D1Database, folder_id: &str) -> Result<usize, ApiError> {
    #[derive(Deserialize)]
    struct Row {
        h: Option<f64>,
    }
    let row: Option<Row> = first(
        db,
        &format!(
            "WITH RECURSIVE sub(id, d) AS (
               SELECT id, 0 FROM folders WHERE id = ?1
               UNION ALL SELECT f.id, sub.d + 1 FROM folders f JOIN sub ON f.parent_id = sub.id WHERE sub.d < {MAX_FOLDER_DEPTH}
             ) SELECT MAX(d) AS h FROM sub"
        ),
        &[s(folder_id)],
    )
    .await?;
    Ok(row.and_then(|r| r.h).unwrap_or(0.0) as usize)
}

// ---- Procedures -----------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateProcedure {
    title: String,
    #[serde(default)]
    description: String,
    folder_id: Option<String>,
}

/// POST /api/procedures — PROC-01: starts with Rev A as a draft.
pub async fn create_procedure(req: Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: CreateProcedure = http::read_json(req).await?;
    let title = text(Field::ProcedureTitle, &body.title)?;
    let description = text(Field::ProcedureDescription, &body.description)?;
    let db = d1(env)?;
    if let Some(folder) = &body.folder_id {
        require(&db, &user, Kind::Folder, folder, Role::Editor).await?;
    }
    let (id, rev_id) = (new_id()?, new_id()?);
    let now = now_ms();
    db.batch(vec![
        stmt(
            &db,
            "INSERT INTO procedures (id, title, description, folder_id, owner_id, created_ms, updated_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            &[s(&id), s(&title), s(&description), opt(body.folder_id.as_deref()), s(&user.id), n(now)],
        )?,
        stmt(
            &db,
            "INSERT INTO revisions (id, procedure_id, letter_index, letter, state, created_by, created_ms) VALUES (?1, ?2, 0, 'A', 'draft', ?3, ?4)",
            &[s(&rev_id), s(&id), s(&user.id), n(now)],
        )?,
        audit(&db, now, Some(&user.id), "procedure.created", "procedure", &id, Some(&id), serde_json::json!({ "title": title, "folder_id": body.folder_id }))?,
        audit(&db, now, Some(&user.id), "revision.created", "revision", &rev_id, Some(&id), serde_json::json!({ "letter": "A" }))?,
    ])
    .await?;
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
    folder_id: Option<String>,
    breadcrumb: Vec<Crumb>,
    revisions: Vec<RevisionSummary>,
}

/// GET /api/procedures/{id} — anyone with view access (SHR-04: otherwise `no_access`).
pub async fn procedure(req: &Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let Access { item, role, breadcrumb } = require(&db, &user, Kind::Procedure, id, Role::Viewer).await?;
    #[derive(Deserialize)]
    struct Row {
        description: String,
        created_ms: f64,
        updated_ms: f64,
    }
    let row: Row = first(&db, "SELECT description, created_ms, updated_ms FROM procedures WHERE id = ?1", &[s(id)])
        .await?
        .ok_or_else(ApiError::no_access)?;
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
        folder_id: item.parent_id,
        breadcrumb,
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
