//! Procedures Cloudflare Worker: HTTP API and auth. Static assets (the PWA) are served by
//! Workers Static Assets before this code runs, except for `/api/*` and `/auth/*`.
#![forbid(unsafe_code)]

mod admin;
mod auth;
mod db;
mod http;
mod util;

use http::ApiError;
use worker::*;

#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let resp = match route(req, &env).await {
        Ok(r) => r,
        Err(e) => e.into_response()?,
    };
    http::with_security_headers(resp)
}

async fn route(req: Request, env: &Env) -> std::result::Result<Response, ApiError> {
    let path = req.path();
    let method = req.method();

    // SEC-05: state-changing requests must come from our own origin.
    if !matches!(method, Method::Get | Method::Head | Method::Options) {
        http::require_same_origin(&req, env)?;
    }

    let segments: Vec<String> = path
        .split('/')
        .filter(|s| !s.is_empty())
        .map(|s| percent_encoding::percent_decode_str(s).decode_utf8().map(|c| c.into_owned()))
        .collect::<std::result::Result<_, _>>()
        .map_err(|_| ApiError::bad_request("invalid path"))?;
    let segs: Vec<&str> = segments.iter().map(String::as_str).collect();

    match (method, segs.as_slice()) {
        (Method::Get, ["api", "health"]) => Ok(Response::from_json(&serde_json::json!({ "ok": true }))?),

        (Method::Get, ["auth", "google", "start"]) => auth::start(&req, env).await,
        (Method::Get, ["auth", "google", "callback"]) => auth::callback(&req, env).await,
        (Method::Post, ["auth", "logout"]) => auth::logout(&req, env).await,
        (Method::Post, ["auth", "test-login"]) => auth::test_login(req, env).await,

        (Method::Get, ["api", "me"]) => auth::me(&req, env).await,
        (Method::Patch, ["api", "me"]) => auth::update_me(req, env).await,

        (Method::Get, ["api", "admin", "orgs"]) => admin::list_orgs(&req, env).await,
        (Method::Post, ["api", "admin", "orgs"]) => admin::create_org(req, env).await,
        (Method::Patch, ["api", "admin", "orgs", id]) => admin::rename_org(req, env, id).await,
        (Method::Post, ["api", "admin", "orgs", id, "domains"]) => admin::add_domain(req, env, id).await,
        (Method::Delete, ["api", "admin", "orgs", id, "domains", domain]) => admin::remove_domain(req, env, id, domain).await,
        (Method::Get, ["api", "admin", "users"]) => admin::list_users(&req, env).await,
        (Method::Put, ["api", "admin", "users", id, "admin"]) => admin::set_admin(req, env, id).await,

        _ => Err(ApiError::not_found()),
    }
}
