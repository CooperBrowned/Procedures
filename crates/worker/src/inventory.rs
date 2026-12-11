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

/// Forward one inventory request. `rest` is the path after `/inv/`.
pub async fn forward(mut req: Request, env: &Env, workspace_id: &str, rest: &[&str]) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let db = d1(env)?;
    let method = req.method();
    let socket = rest == ["ws"];
    let min = if matches!(method, Method::Get) { WsRole::Viewer } else { WsRole::Editor };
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
    let body = if matches!(method, Method::Get | Method::Head) {
        None
    } else {
        let text = req.text().await?;
        if text.len() > http::MAX_JSON_BODY {
            return Err(ApiError::new(413, "request body too large"));
        }
        Some(text)
    };
    let query = req.url()?.query().map(|q| format!("?{q}")).unwrap_or_default();
    let path: Vec<String> = rest.iter().map(|s| percent_encoding::utf8_percent_encode(s, SEGMENT).to_string()).collect();
    init.with_method(method).with_headers(headers).with_body(body.map(|b| JsValue::from_str(&b)));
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
    Ok(Response::ok(text)?.with_status(status).with_headers(out))
}
