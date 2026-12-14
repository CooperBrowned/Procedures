//! Inventory API: `/api/workspaces/{id}/inv/...` is forwarded to that workspace's Durable
//! Object (INV-01) after the membership check here (WS-04). Reads need viewer; writes need
//! editor in a workspace that isn't archived (WS-09); the DO enforces admin-only actions.

use crate::acl::require_ws;
use crate::auth::require_user;
use crate::db::d1;
use crate::http::{self, ApiError};
use crate::util::new_id;
use procedures_core::workspace::WsRole;
use worker::wasm_bindgen::JsValue;
use worker::{Env, Headers, Method, Request, RequestInit, Response, Stub};

/// Path segments keep ids and IPNs readable; anything else is escaped.
const SEGMENT: &percent_encoding::AsciiSet = &percent_encoding::NON_ALPHANUMERIC.remove(b'-').remove(b'_').remove(b'.');

fn stub(env: &Env, workspace_id: &str) -> Result<Stub, ApiError> {
    Ok(env.durable_object("WORKSPACES")?.id_from_name(workspace_id)?.get_stub()?)
}

/// The workspace a procedure is in, and its title.
pub async fn procedure_workspace(db: &worker::D1Database, procedure_id: &str) -> Result<(String, String), ApiError> {
    #[derive(serde::Deserialize)]
    struct P {
        workspace_id: Option<String>,
        title: String,
    }
    let p: Option<P> =
        crate::db::first(db, "SELECT workspace_id, title FROM procedures WHERE id = ?1", &[crate::db::s(procedure_id)]).await?;
    let p = p.ok_or_else(ApiError::no_access)?;
    Ok((p.workspace_id.unwrap_or_default(), p.title))
}

/// Call an internal make route of a workspace's DO (the lock check, MAKE-03).
pub async fn internal(
    env: &Env,
    workspace_id: &str,
    user: &crate::db::User,
    route: &str,
    body: serde_json::Value,
) -> Result<(u16, serde_json::Value), ApiError> {
    let headers = Headers::new();
    headers.set("X-Internal", "1")?;
    headers.set("X-Workspace-Id", workspace_id)?;
    headers.set("X-Session-User", &user.id)?;
    headers.set("X-Session-Name", &user.display_name)?;
    headers.set("X-Session-Role", "editor")?;
    headers.set("Content-Type", "application/json")?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post).with_headers(headers).with_body(Some(JsValue::from_str(&body.to_string())));
    let req = Request::new_with_init(&format!("https://workspace/internal/make/{route}"), &init)?;
    let mut resp = stub(env, workspace_id)?.fetch_with_request(req).await?;
    let status = resp.status_code();
    let v: serde_json::Value = resp.json().await.unwrap_or(serde_json::Value::Null);
    Ok((status, v))
}

/// PROC-03, RUN-24: is `category_id` a category of the workspace's current tree?
pub async fn category_exists(env: &Env, workspace_id: &str, user: &crate::db::User, category_id: &str) -> Result<bool, ApiError> {
    let (status, v) = internal(env, workspace_id, user, "category", serde_json::json!({ "id": category_id })).await?;
    Ok(status == 200 && v["ok"] == serde_json::Value::Bool(true))
}

/// Forward one inventory request. `rest` is the path after `/inv/`.
/// TRC-06/07: a CSV import (5,000 rows) or a part bundle (500 parts) in one request.
const MAX_EXCHANGE_BODY: usize = 8 * 1024 * 1024;

pub async fn forward(mut req: Request, env: &Env, workspace_id: &str, rest: &[&str]) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let db = d1(env)?;
    let method = req.method();
    let socket = rest == ["ws"];
    // MAKE-02: working out what a procedure makes and uses is a read, though it's a POST.
    let min = if matches!(method, Method::Get) || rest == ["make", "derive"] { WsRole::Viewer } else { WsRole::Editor };
    let ws = require_ws(&db, &user, workspace_id, min).await?;
    let role = ws.ws_role().ok_or_else(ApiError::no_access)?;
    // WS-09: in an archived workspace everyone is read-only, admins included.
    let role = if ws.archived { WsRole::Viewer } else { role };

    let headers = Headers::new();
    headers.set("X-Workspace-Id", workspace_id)?;
    headers.set("X-Session-User", &user.id)?;
    headers.set("X-Session-Name", &user.display_name)?;
    headers.set("X-Session-Role", role.as_str())?;
    let mut init = RequestInit::new();
    if socket {
        http::require_same_origin(&req, env)?;
        if req.headers().get("Upgrade")?.as_deref() != Some("websocket") {
            return Err(ApiError::bad_request("expected a WebSocket upgrade"));
        }
        headers.set("Upgrade", "websocket")?;
        headers.set("X-Session-Key", &new_id()?)?;
        init.with_method(Method::Get).with_headers(headers);
        return Ok(stub(env, workspace_id)?.fetch_with_request(Request::new_with_init("https://workspace/ws", &init)?).await?);
    }
    headers.set("Content-Type", "application/json")?;
    // SEC-02: 256 KB, except a CSV import or a part bundle (TRC-06/07), which can be large.
    let exchange = matches!(rest, ["import"] | ["bundle"]);
    let body: Option<JsValue> = if matches!(method, Method::Get | Method::Head) {
        None
    } else if exchange {
        // Streamed to the Durable Object untouched, so the Worker's CPU stays small; the
        // declared length is checked here and the DO parses it.
        match req.headers().get("Content-Length")?.and_then(|l| l.parse::<usize>().ok()) {
            Some(n) if n <= MAX_EXCHANGE_BODY => req.inner().body().map(JsValue::from),
            Some(_) => return Err(ApiError::new(413, "that file is too large to import at once; split it")),
            None => return Err(ApiError::new(411, "the upload needs a length")),
        }
    } else {
        let text = req.text().await?;
        if text.len() > http::MAX_JSON_BODY {
            return Err(ApiError::new(413, "request body too large"));
        }
        Some(JsValue::from_str(&text))
    };
    let query = req.url()?.query().map(|q| format!("?{q}")).unwrap_or_default();
    let path: Vec<String> = rest.iter().map(|s| percent_encoding::utf8_percent_encode(s, SEGMENT).to_string()).collect();
    init.with_method(method).with_headers(headers).with_body(body);
    let inner = Request::new_with_init(&format!("https://workspace/{}{query}", path.join("/")), &init)?;
    let mut resp = stub(env, workspace_id)?.fetch_with_request(inner).await?;
    let status = resp.status_code();
    let text = resp.text().await?;
    if status == 403 && text.contains("no_access") {
        return Err(ApiError::no_access());
    }
    let out = Headers::new();
    // JSON, or a CSV download (BOM-07): keep what the Durable Object said.
    let content_type = resp.headers().get("Content-Type")?.unwrap_or_else(|| "application/json".into());
    out.set("Content-Type", &content_type)?;
    if let Some(d) = resp.headers().get("Content-Disposition")? {
        out.set("Content-Disposition", &d)?;
    }
    // INV-04: what the request cost against the DO's daily row-write budget.
    if let Some(w) = resp.headers().get("X-Rows-Written")? {
        out.set("X-Rows-Written", &w)?;
    }
    Ok(Response::ok(text)?.with_status(status).with_headers(out))
}
