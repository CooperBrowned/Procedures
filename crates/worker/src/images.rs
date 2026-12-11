//! Images in R2 (IMG-*, SEC-07). The client compresses, thumbnails, hashes and extracts metadata
//! (PLAT-03); the server checks size, type and access, and R2 verifies the SHA-256 on upload so
//! a client can't store bytes under someone else's hash (IMG-06).

use crate::acl::{require, require_ws, resolve, workspace_for, Kind};
use crate::auth::require_user;
use crate::db::{self, all, audit, d1, first, n, opt, s, stmt};
use crate::http::{self, ApiError};
use crate::util::now_ms;
use procedures_core::access::Role;
use procedures_core::hash::is_tagged_sha256;
use procedures_core::workspace::WsRole;
use serde::{Deserialize, Serialize};
use worker::{Data, Env, Headers, HttpMetadata, Request, Response};

/// §15.3: the R2 free tier.
pub const STORAGE_CAP_BYTES: u64 = 10 * 1024 * 1024 * 1024;
/// IMG-08 thresholds.
const WARN_AT: f64 = 0.90;
const BLOCK_AT: f64 = 0.98;
/// IMG-03.
const MAX_FULL_BYTES: u64 = 50 * 1024 * 1024;
const MAX_COMPRESSED_BYTES: u64 = 10 * 1024 * 1024;
const MAX_THUMB_BYTES: u64 = 1024 * 1024;
/// SEC-06 [ASSUMED]: uploads per user per hour.
const UPLOAD_LIMIT: u64 = 1_000;
const MAX_METADATA_BYTES: usize = 16 * 1024;

/// IMG-03 / SEC-07: served types come only from this list. No SVG, no raw formats.
const FULL_TYPES: [&str; 6] = ["image/jpeg", "image/png", "image/webp", "image/heic", "image/heif", "image/avif"];

fn r2_key(sha: &str) -> &str {
    sha.trim_start_matches("sha256:")
}

#[derive(Serialize)]
struct Storage {
    used_bytes: u64,
    cap_bytes: u64,
    warn: bool,
    full: bool,
}

pub(crate) async fn storage_used(db: &worker::D1Database) -> Result<u64, ApiError> {
    #[derive(Deserialize)]
    struct U {
        used: Option<f64>,
    }
    Ok(first::<U>(db, "SELECT SUM(bytes) AS used FROM images", &[]).await?.and_then(|u| u.used).unwrap_or(0.0) as u64)
}

/// The R2 cap (IMG-08). `STORAGE_CAP_BYTES` overrides it, so tests can simulate a nearly full
/// bucket without uploading gigabytes.
pub fn storage_cap(env: &Env) -> u64 {
    env.var("STORAGE_CAP_BYTES").ok().and_then(|v| v.to_string().parse().ok()).filter(|c| *c > 0).unwrap_or(STORAGE_CAP_BYTES)
}

fn storage(used: u64, cap: u64) -> Storage {
    let ratio = used as f64 / cap as f64;
    Storage { used_bytes: used, cap_bytes: cap, warn: ratio >= WARN_AT, full: ratio >= BLOCK_AT }
}

/// "ok" | "warn" | "full", for auditing when the state changes (AUD-01).
fn level(s: &Storage) -> &'static str {
    if s.full {
        "full"
    } else if s.warn {
        "warn"
    } else {
        "ok"
    }
}

/// GET /api/storage — IMG-08 meter, shown to everyone.
pub async fn meter(req: &Request, env: &Env) -> Result<Response, ApiError> {
    require_user(req, env).await?;
    http::json(&storage(storage_used(&d1(env)?).await?, storage_cap(env)))
}

/// POST /api/images?(procedure_id=|workspace_id=)&variant=compressed|thumb|full&sha256=&width=&height=
/// Body: the image bytes. Optional `X-Image-Metadata`: base64url JSON of extracted metadata.
pub async fn upload(req: Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let url = req.url()?;
    let q = |k: &str| url.query_pairs().find(|(name, _)| name == k).map(|(_, v)| v.to_string());
    // Procedure images (IMG-07) or part photos (PART-04), never both.
    let target = match (q("procedure_id"), q("workspace_id")) {
        (Some(p), None) => (p, false),
        (None, Some(w)) => (w, true),
        _ => return Err(ApiError::bad_request("procedure_id or workspace_id is required")),
    };
    let variant = q("variant").unwrap_or_default();
    let sha = q("sha256").unwrap_or_default();
    if !is_tagged_sha256(&sha) {
        return Err(ApiError::bad_request("sha256 must be sha256:<64 hex>"));
    }
    let content_type = req.headers().get("Content-Type")?.unwrap_or_default().to_ascii_lowercase();
    let (max, allowed): (u64, &[&str]) = match variant.as_str() {
        "compressed" => (MAX_COMPRESSED_BYTES, &["image/jpeg"]),
        "thumb" => (MAX_THUMB_BYTES, &["image/jpeg"]),
        "full" => (MAX_FULL_BYTES, &FULL_TYPES),
        _ => return Err(ApiError::bad_request("variant must be compressed, thumb or full")),
    };
    if !allowed.contains(&content_type.as_str()) {
        return Err(ApiError::new(415, format!("{content_type} isn't an accepted image type here")));
    }
    let len: u64 = req
        .headers()
        .get("Content-Length")?
        .and_then(|l| l.parse().ok())
        .ok_or_else(|| ApiError::new(411, "Content-Length is required"))?;
    if len == 0 || len > max {
        return Err(ApiError::new(413, format!("images of this kind can be at most {} MB", max / (1024 * 1024))));
    }

    let db = d1(env)?;
    if target.1 {
        require_ws(&db, &user, &target.0, WsRole::Editor).await?;
    } else {
        require(&db, &user, Kind::Procedure, &target.0, Role::Editor).await?;
    }
    let now = now_ms();
    if !db::rate_limit(&db, &format!("upload:{}", user.id), UPLOAD_LIMIT, 60 * 60 * 1000, now).await? {
        return Err(ApiError::too_many());
    }

    #[derive(Deserialize)]
    struct Existing {
        bytes: f64,
    }
    let existing: Option<Existing> = first(&db, "SELECT bytes FROM images WHERE sha256 = ?1", &[s(&sha)]).await?;
    let ref_stmt = if target.1 {
        stmt(&db, "INSERT OR IGNORE INTO image_ws_refs (sha256, workspace_id) VALUES (?1, ?2)", &[s(&sha), s(&target.0)])?
    } else {
        stmt(&db, "INSERT OR IGNORE INTO image_refs (sha256, procedure_id) VALUES (?1, ?2)", &[s(&sha), s(&target.0)])?
    };
    if let Some(e) = existing {
        // IMG-06: same bytes, same object.
        db.batch(vec![ref_stmt]).await?;
        return http::json(&serde_json::json!({ "sha256": sha, "bytes": e.bytes, "existing": true }));
    }
    let cap = storage_cap(env);
    let before = storage(storage_used(&db).await?, cap);
    let after = storage(before.used_bytes + len, cap);
    if after.full {
        // IMG-08: uploads stop; everything else keeps working. Devices keep the photo in their outbox.
        if !before.full {
            let _ = db
                .batch(vec![audit(
                    &db,
                    now,
                    Some(&user.id),
                    "storage.full",
                    "storage",
                    "r2",
                    None,
                    serde_json::json!({ "used_bytes": before.used_bytes, "cap_bytes": cap }),
                )?])
                .await;
        }
        return Err(ApiError::new(507, "storage_full"));
    }

    let metadata = match req.headers().get("X-Image-Metadata")? {
        Some(b64) if b64.len() <= MAX_METADATA_BYTES * 4 / 3 + 4 => {
            use base64::Engine;
            let raw = base64::engine::general_purpose::URL_SAFE_NO_PAD
                .decode(b64.trim_end_matches('='))
                .map_err(|_| ApiError::bad_request("bad metadata"))?;
            let v: serde_json::Value = serde_json::from_slice(&raw).map_err(|_| ApiError::bad_request("bad metadata"))?;
            Some(v.to_string())
        }
        Some(_) => return Err(ApiError::bad_request("metadata too large")),
        None => None,
    };
    let width = q("width").and_then(|w| w.parse::<u64>().ok()).filter(|w| *w <= 100_000);
    let height = q("height").and_then(|h| h.parse::<u64>().ok()).filter(|h| *h <= 100_000);

    let body = req.inner().body().ok_or_else(|| ApiError::bad_request("empty body"))?;
    let digest = hex::decode(r2_key(&sha)).map_err(|_| ApiError::bad_request("bad sha256"))?;
    let bucket = env.bucket("IMAGES")?;
    bucket
        .put(r2_key(&sha), Data::ReadableStream(body))
        .sha256(digest)
        .http_metadata(HttpMetadata { content_type: Some(content_type.clone()), ..Default::default() })
        .execute()
        .await
        .map_err(|e| ApiError::bad_request(format!("upload rejected (does the hash match the bytes?): {e}")))?;

    db.batch(vec![
        stmt(
            &db,
            "INSERT OR IGNORE INTO images (sha256, variant, mime, bytes, width, height, metadata_json, uploaded_by, uploaded_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            &[
                s(&sha),
                s(&variant),
                s(&content_type),
                n(len),
                width.map_or(worker::wasm_bindgen::JsValue::NULL, n),
                height.map_or(worker::wasm_bindgen::JsValue::NULL, n),
                opt(metadata.as_deref()),
                s(&user.id),
                n(now),
            ],
        )?,
        ref_stmt,
    ])
    .await?;
    if level(&after) != level(&before) {
        db.batch(vec![audit(
            &db,
            now,
            Some(&user.id),
            &format!("storage.{}", level(&after)),
            "storage",
            "r2",
            None,
            serde_json::json!({ "used_bytes": after.used_bytes, "cap_bytes": cap }),
        )?])
        .await?;
    }
    Ok(http::json(&serde_json::json!({ "sha256": sha, "bytes": len, "existing": false }))?.with_status(201))
}

/// May this user see image `sha`? True if they can view any procedure that references it, or are
/// a member of a workspace whose parts use it (IMG-07, PART-04).
pub(crate) async fn can_view(db: &worker::D1Database, user: &crate::db::User, sha: &str) -> Result<bool, ApiError> {
    #[derive(Deserialize)]
    struct R {
        procedure_id: String,
    }
    let refs: Vec<R> = all(db, "SELECT procedure_id FROM image_refs WHERE sha256 = ?1 LIMIT 50", &[s(sha)]).await?;
    for r in refs {
        if resolve(db, user, Kind::Procedure, &r.procedure_id).await?.is_some() {
            return Ok(true);
        }
    }
    #[derive(Deserialize)]
    struct W {
        workspace_id: String,
    }
    let refs: Vec<W> = all(db, "SELECT workspace_id FROM image_ws_refs WHERE sha256 = ?1 LIMIT 50", &[s(sha)]).await?;
    for r in refs {
        if workspace_for(db, &user.id, &r.workspace_id).await?.is_some_and(|w| w.ws_role().is_some()) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// GET /api/images/{sha} — streamed from R2 without passing through the Worker's CPU.
pub async fn get(req: &Request, env: &Env, sha: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    if !is_tagged_sha256(sha) {
        return Err(ApiError::not_found());
    }
    let db = d1(env)?;
    if !can_view(&db, &user, sha).await? {
        return Err(ApiError::not_found());
    }
    #[derive(Deserialize)]
    struct M {
        mime: String,
    }
    let mime = first::<M>(&db, "SELECT mime FROM images WHERE sha256 = ?1", &[s(sha)]).await?.ok_or_else(ApiError::not_found)?.mime;
    let mime = if FULL_TYPES.contains(&mime.as_str()) { mime } else { "application/octet-stream".into() };
    let object = env.bucket("IMAGES")?.get(r2_key(sha)).execute().await?.ok_or_else(ApiError::not_found)?;
    let body = object.body().ok_or_else(ApiError::not_found)?.response_body()?;
    let headers = Headers::new();
    headers.set("Content-Type", &mime)?;
    headers.set("X-Content-Type-Options", "nosniff")?;
    let ext = mime.trim_start_matches("image/");
    headers.set("Content-Disposition", &format!("inline; filename=\"{}.{ext}\"", &r2_key(sha)[..16]))?;
    // Content-addressed, so it never changes; private because access is per user.
    headers.set("Cache-Control", "private, max-age=31536000, immutable")?;
    Ok(Response::from_body(body)?.with_headers(headers))
}

/// GET /api/images/{sha}/metadata — IMG-05a.
pub async fn metadata(req: &Request, env: &Env, sha: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    if !is_tagged_sha256(sha) || !can_view(&db, &user, sha).await? {
        return Err(ApiError::not_found());
    }
    #[derive(Deserialize, Serialize)]
    struct M {
        mime: String,
        bytes: f64,
        width: Option<f64>,
        height: Option<f64>,
        metadata_json: Option<String>,
        uploaded_ms: f64,
    }
    let m: M = first(&db, "SELECT mime, bytes, width, height, metadata_json, uploaded_ms FROM images WHERE sha256 = ?1", &[s(sha)])
        .await?
        .ok_or_else(ApiError::not_found)?;
    http::json(&m)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddRef {
    procedure_id: String,
}

/// POST /api/images/{sha}/refs — EDIT-18: copying steps between procedures carries their images.
/// Needs view access to the image and edit access to the destination.
pub async fn add_ref(req: Request, env: &Env, sha: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: AddRef = http::read_json(req).await?;
    let db = d1(env)?;
    if !is_tagged_sha256(sha) || !can_view(&db, &user, sha).await? {
        return Err(ApiError::not_found());
    }
    require(&db, &user, Kind::Procedure, &body.procedure_id, Role::Editor).await?;
    db.batch(vec![stmt(&db, "INSERT OR IGNORE INTO image_refs (sha256, procedure_id) VALUES (?1, ?2)", &[s(sha), s(&body.procedure_id)])?])
        .await?;
    http::json(&serde_json::json!({ "ok": true }))
}
