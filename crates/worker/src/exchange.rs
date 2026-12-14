//! Markdown export and import (EXP-01..06). Exports are rendered on the client from data it
//! already has (PLAT-03), so the server only records them (AUD-01). Imports are parsed and
//! validated here with `procedures-core` (SEC-04), and nothing is created unless the whole file
//! is valid (EXP-06).

use crate::auth::require_user;
use crate::db::{audit, d1, n, opt, s, stmt};
use crate::http::{self, ApiError};
use crate::images::can_view;
use crate::revisions::require_revision;
use crate::util::{new_id, now_ms};
use procedures_core::access::Role;
use procedures_core::markdown::{self, MAX_IMPORT_BYTES};
use worker::{Env, Request, Response};

/// POST /api/import?workspace_id=&category_id= — body is the `.md` file's text. A `.zip` is unpacked on the
/// client, which sends the Markdown here and then uploads any images the server doesn't have.
pub async fn import(mut req: Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let param = |name: &str| {
        req.url().ok().and_then(|u| u.query_pairs().find(|(k, _)| k == name).map(|(_, v)| v.into_owned())).filter(|v| !v.is_empty())
    };
    let category_id = param("category_id");
    let workspace_id = param("workspace_id");
    if let Some(len) = req.headers().get("Content-Length")? {
        if len.parse::<usize>().map_or(true, |n| n > MAX_IMPORT_BYTES) {
            return Err(ApiError::new(413, "file is too large to import"));
        }
    }
    let bytes = req.bytes().await?;
    if bytes.len() > MAX_IMPORT_BYTES {
        return Err(ApiError::new(413, "file is too large to import"));
    }
    let text = String::from_utf8(bytes).map_err(|_| ApiError::bad_request("the file isn't UTF-8 text"))?;
    let db = d1(env)?;
    let ws = crate::library::target_workspace(&db, &user, workspace_id.as_deref()).await?;
    // PROC-03: filed where the list it was imported from is showing.
    let category = crate::library::checked_category(env, &user, &ws, category_id.as_deref()).await?;

    let imported = match markdown::parse(&text, || new_id().unwrap_or_default()) {
        Ok(i) => i,
        Err(errors) => {
            let body = serde_json::json!({ "error": "This file can't be imported. Nothing was created.", "errors": errors });
            return Ok(http::json(&body)?.with_status(422));
        }
    };

    // Images this user can already see are attached now; the rest come from the zip.
    let mut attached = Vec::new();
    let mut missing = Vec::new();
    for sha in &imported.images {
        if can_view(&db, &user, sha).await? {
            attached.push(sha.clone());
        } else {
            missing.push(sha.clone());
        }
    }

    let (id, rev_id) = (new_id()?, new_id()?);
    let now = now_ms();
    // The draft's Durable Object seeds itself from this content on first open (EXP-04).
    let content = serde_json::to_string(&imported.content).map_err(|e| ApiError::new(500, e.to_string()))?;
    let mut batch = vec![
        stmt(
            &db,
            "INSERT INTO procedures (id, title, description, category_id, owner_id, created_ms, updated_ms, workspace_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?7)",
            &[s(&id), s(&imported.title), s(&imported.description), opt(category.as_deref()), s(&user.id), n(now), s(&ws)],
        )?,
        stmt(
            &db,
            "INSERT INTO revisions (id, procedure_id, letter_index, letter, state, content_json, created_by, created_ms) VALUES (?1, ?2, 0, 'A', 'draft', ?3, ?4, ?5)",
            &[s(&rev_id), s(&id), s(&content), s(&user.id), n(now)],
        )?,
        audit(
            &db,
            now,
            Some(&user.id),
            "procedure.imported",
            "procedure",
            &id,
            Some(&id),
            serde_json::json!({ "title": imported.title, "category_id": category, "nodes": imported.content.all_nodes().count(), "images": imported.images.len() }),
        )?,
        audit(&db, now, Some(&user.id), "revision.created", "revision", &rev_id, Some(&id), serde_json::json!({ "letter": "A" }))?,
        crate::db::touched(&db, "procedure", &id, &user.id, now)?,
    ];
    for sha in &attached {
        batch.push(stmt(&db, "INSERT OR IGNORE INTO image_refs (sha256, procedure_id) VALUES (?1, ?2)", &[s(sha), s(&id)])?);
    }
    db.batch(batch).await?;
    // PROC-04 (else when next listed or opened).
    let _ = crate::library::number_pending(env, &db, &user, &ws).await;
    Ok(http::json(&serde_json::json!({ "id": id, "revision_id": rev_id, "letter": "A", "missing_images": missing }))?.with_status(201))
}

/// POST /api/revisions/{id}/exported and /api/runs/{id}/exported — AUD-01: record an export.
pub async fn exported(req: Request, env: &Env, kind: &str, id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let db = d1(env)?;
    let procedure_id = match kind {
        "revision" => require_revision(&db, &user, id, Role::Viewer).await?.0.procedure_id,
        _ => crate::runs::procedure_of(&db, &user, id, Role::Viewer).await?,
    };
    let format = req.url()?.query_pairs().find(|(k, _)| k == "format").map(|(_, v)| v.into_owned()).unwrap_or_default();
    let format = if format == "md" { "md" } else { "zip" };
    db.batch(vec![audit(
        &db,
        now_ms(),
        Some(&user.id),
        &format!("{kind}.exported"),
        kind,
        id,
        Some(&procedure_id),
        serde_json::json!({ "format": format }),
    )?])
    .await?;
    http::json(&serde_json::json!({ "ok": true }))
}
