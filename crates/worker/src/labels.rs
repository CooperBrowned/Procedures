//! Labels, QR short links and search across workspaces (§27, LBL-01/05).
//!
//! A label's QR code encodes `/q/{code}`. The code points at a record by id (never its IPN), so
//! re-filing a part keeps old labels working; opening it needs membership of the workspace.
//! A label printed during a run (LBL-07) names what the run will make, `{run}/{part}/{number}`:
//! it opens the run until then, and the stock item once it's made.

use crate::acl::require_ws;
use crate::auth::require_user;
use crate::db::{all, d1, first, n, s, stmt};
use crate::http::{self, ApiError};
use crate::util::{now_ms, random_bytes};
use procedures_core::workspace::WsRole;
use serde::{Deserialize, Serialize};
use worker::wasm_bindgen::JsValue;
use worker::{Env, Headers, Method, Request, RequestInit, Response};

/// Unambiguous characters: no 0/o, 1/l/i.
const ALPHABET: &[u8; 31] = b"23456789abcdefghjkmnpqrstuvwxyz";
const CODE_LEN: usize = 8;
const MAX_RECORDS: usize = 300;

fn new_code() -> Result<String, ApiError> {
    let bytes = random_bytes::<CODE_LEN>()?;
    // 31^8 ≈ 8.5e11 codes; the slight modulo bias doesn't matter for a lookup key.
    Ok(bytes.iter().map(|b| ALPHABET[(*b as usize) % ALPHABET.len()] as char).collect())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Records {
    records: Vec<Rec>,
}

#[derive(Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
struct Rec {
    kind: String,
    id: String,
}

#[derive(Deserialize, Serialize)]
struct CodeRow {
    code: String,
    workspace_id: String,
    kind: String,
    record_id: String,
}

/// POST /api/workspaces/{id}/qr — LBL-01: the QR code for each record, made on first use.
pub async fn codes(req: Request, env: &Env, workspace_id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: Records = http::read_json(req).await?;
    if body.records.is_empty() || body.records.len() > MAX_RECORDS {
        return Err(ApiError::bad_request(format!("label 1–{MAX_RECORDS} records at a time")));
    }
    for r in &body.records {
        let max = if r.kind == "made" { 160 } else { 64 };
        if !matches!(r.kind.as_str(), "part" | "item" | "location" | "made") || r.id.is_empty() || r.id.len() > max {
            return Err(ApiError::bad_request("records are parts, stock items, locations or what a run makes"));
        }
    }
    let db = d1(env)?;
    require_ws(&db, &user, workspace_id, WsRole::Viewer).await?;
    let pairs: Vec<(String, String)> = body.records.iter().map(|r| (r.kind.clone(), r.id.clone())).collect();
    let (status, v) = crate::inventory::internal(env, workspace_id, &user, "exists", serde_json::json!({ "records": pairs })).await?;
    if status != 200 {
        return Err(ApiError::new(status, v["error"].as_str().unwrap_or("couldn't check the records").to_string()));
    }
    let exists: Vec<bool> = v["exists"].as_array().into_iter().flatten().map(|x| x.as_bool().unwrap_or(false)).collect();
    let mut out = Vec::with_capacity(body.records.len());
    for (i, r) in body.records.iter().enumerate() {
        if !exists.get(i).copied().unwrap_or(false) {
            return Err(ApiError::new(404, format!("no such {}", r.kind)));
        }
        let mut code: Option<String> = existing(&db, workspace_id, r).await?;
        let mut tries = 0;
        while code.is_none() && tries < 5 {
            tries += 1;
            let c = new_code()?;
            stmt(
                &db,
                "INSERT INTO qr_codes (code, workspace_id, kind, record_id, created_ms) VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT DO NOTHING",
                &[s(&c), s(workspace_id), s(&r.kind), s(&r.id), n(now_ms())],
            )?
            .run()
            .await?;
            // Another request may have made one for this record meanwhile: use whichever won.
            code = existing(&db, workspace_id, r).await?;
        }
        let code = code.ok_or_else(|| ApiError::new(500, "couldn't make a code"))?;
        out.push(serde_json::json!({ "kind": r.kind, "id": r.id, "code": code }));
    }
    http::json(&out)
}

async fn existing(db: &worker::D1Database, ws: &str, r: &Rec) -> Result<Option<String>, ApiError> {
    #[derive(Deserialize)]
    struct C {
        code: String,
    }
    let c: Option<C> =
        first(db, "SELECT code FROM qr_codes WHERE workspace_id = ?1 AND kind = ?2 AND record_id = ?3", &[s(ws), s(&r.kind), s(&r.id)])
            .await?;
    Ok(c.map(|c| c.code))
}

/// The short code in a scanned label (`…/q/{code}`) or a typed one, as the web app's `codeFrom`.
pub fn label_code(text: &str) -> Option<String> {
    let t = text.trim();
    let code = match t.find("/q/") {
        Some(i) => t[i + 3..].trim_end_matches('/'),
        None => t,
    };
    (code.len() == 8 && code.chars().all(|c| c.is_ascii_alphanumeric())).then(|| code.to_ascii_lowercase())
}

/// MAKE-05: part checks may hold a scanned label (kept as text when it was scanned offline).
/// Turn each into the stock item it names, if that label is a stock item of this workspace, so the
/// pick panel matches it. Anything else stays as typed and is matched by serial or lot number.
pub async fn resolve_pick_codes(db: &worker::D1Database, workspace_id: &str, body: &mut serde_json::Value) -> Result<(), ApiError> {
    let Some(groups) = body.get_mut("part_picks").and_then(|v| v.as_array_mut()) else { return Ok(()) };
    for g in groups {
        let Some(picks) = g.get_mut("picks").and_then(|v| v.as_array_mut()) else { continue };
        for p in picks {
            if p.get("item_id").is_some_and(|v| !v.is_null()) {
                continue;
            }
            let Some(code) = p.get("code").and_then(|v| v.as_str()).and_then(label_code) else { continue };
            #[derive(serde::Deserialize)]
            struct R {
                kind: String,
                record_id: String,
            }
            let row: Option<R> = first(
                db,
                "SELECT kind, record_id FROM qr_codes WHERE code = ?1 AND workspace_id = ?2 AND kind IN ('item', 'made')",
                &[s(&code), s(workspace_id)],
            )
            .await?;
            match row {
                Some(r) if r.kind == "item" => p["item_id"] = serde_json::Value::String(r.record_id),
                // LBL-07: a label printed during the run that made it: matched by its number.
                Some(r) => {
                    if let Some(number) = made_number(&r.record_id) {
                        p["code"] = serde_json::Value::String(number.to_string());
                    }
                }
                None => {}
            }
        }
    }
    Ok(())
}

/// GET /api/q/{code} — LBL-01: where a scanned label points, for members of its workspace.
pub async fn resolve(req: &Request, env: &Env, code: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let code = code.trim().to_ascii_lowercase();
    if code.len() > 32 {
        return Err(ApiError::no_access());
    }
    let db = d1(env)?;
    let row: Option<CodeRow> = first(&db, "SELECT code, workspace_id, kind, record_id FROM qr_codes WHERE code = ?1", &[s(&code)]).await?;
    let row = row.ok_or_else(ApiError::no_access)?;
    // Unknown and not-yours look the same.
    require_ws(&db, &user, &row.workspace_id, WsRole::Viewer).await?;
    if row.kind == "made" {
        // LBL-07: the stock item once the run has made it, the run until then.
        let (status, v) =
            crate::inventory::internal(env, &row.workspace_id, &user, "made_item", serde_json::json!({ "id": row.record_id })).await?;
        let item = if status == 200 { v["item_id"].as_str().map(str::to_string) } else { None };
        let (kind, id) = match item {
            Some(i) => ("item", i),
            None => ("run", row.record_id.split('/').next().unwrap_or_default().to_string()),
        };
        return http::json(&serde_json::json!({ "workspace_id": row.workspace_id, "kind": kind, "id": id }));
    }
    http::json(&serde_json::json!({ "workspace_id": row.workspace_id, "kind": row.kind, "id": row.record_id }))
}

/// The serial or lot in a run label's record (`{run}/{part}/{number}`).
fn made_number(record_id: &str) -> Option<&str> {
    record_id.splitn(3, '/').nth(2).filter(|n| !n.is_empty())
}

/// GET /api/search/inventory?q= — LBL-05: parts and stock in every workspace I'm a member of.
pub async fn search(req: &Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let url = req.url()?;
    let q = url.query_pairs().find(|(k, _)| k == "q").map(|(_, v)| v.trim().to_string()).unwrap_or_default();
    if q.chars().count() > 200 {
        return Err(ApiError::bad_request("search is too long"));
    }
    if q.is_empty() {
        return http::json(&Vec::<serde_json::Value>::new());
    }
    #[derive(Deserialize)]
    struct W {
        id: String,
        name: String,
        role: String,
    }
    let db = d1(env)?;
    let mine: Vec<W> = all(
        &db,
        "SELECT w.id, w.name, m.role FROM workspaces w JOIN workspace_members m ON m.workspace_id = w.id
         WHERE m.user_id = ?1 ORDER BY w.name COLLATE NOCASE LIMIT 50",
        &[s(&user.id)],
    )
    .await?;
    let enc = |v: &str| percent_encoding::utf8_percent_encode(v, percent_encoding::NON_ALPHANUMERIC).to_string();
    let mut out = Vec::new();
    for w in mine {
        let parts = do_get(env, &w.id, &user, &w.role, &format!("parts?q={}", enc(&q))).await.unwrap_or(serde_json::Value::Null);
        let items = do_get(env, &w.id, &user, &w.role, &format!("stock?q={}", enc(&q))).await.unwrap_or(serde_json::Value::Null);
        let parts: Vec<serde_json::Value> = parts.as_array().map(|a| a.iter().take(20).cloned().collect()).unwrap_or_default();
        let items: Vec<serde_json::Value> = items.as_array().map(|a| a.iter().take(20).cloned().collect()).unwrap_or_default();
        if !parts.is_empty() || !items.is_empty() {
            out.push(serde_json::json!({ "workspace": { "id": w.id, "name": w.name }, "parts": parts, "items": items }));
        }
    }
    http::json(&out)
}

async fn do_get(env: &Env, ws: &str, user: &crate::db::User, role: &str, path: &str) -> Result<serde_json::Value, ApiError> {
    let headers = Headers::new();
    headers.set("X-Workspace-Id", ws)?;
    headers.set("X-Session-User", &user.id)?;
    headers.set("X-Session-Name", &user.display_name)?;
    headers.set("X-Session-Role", role)?;
    let mut init = RequestInit::new();
    init.with_method(Method::Get).with_headers(headers).with_body(None::<JsValue>);
    let stub = env.durable_object("WORKSPACES")?.id_from_name(ws)?.get_stub()?;
    let mut resp = stub.fetch_with_request(Request::new_with_init(&format!("https://workspace/{path}"), &init)?).await?;
    if resp.status_code() != 200 {
        return Ok(serde_json::Value::Null);
    }
    Ok(resp.json().await?)
}

#[cfg(test)]
mod tests {
    use super::{label_code, made_number};

    #[test]
    fn label_codes_from_scans_and_typing() {
        assert_eq!(label_code("https://example.test/q/AB3dE7gh").as_deref(), Some("ab3de7gh"));
        assert_eq!(label_code("https://example.test/q/ab3de7gh/").as_deref(), Some("ab3de7gh"));
        assert_eq!(label_code(" ab3de7gh ").as_deref(), Some("ab3de7gh"));
        assert_eq!(label_code("L0001"), None);
        assert_eq!(label_code("SN000123"), Some("sn000123".to_string()));
        assert_eq!(label_code("https://example.test/q/short"), None);
        assert_eq!(made_number("run1/part1/SN3"), Some("SN3"));
        assert_eq!(made_number("run1/part1/"), None);
    }
}
