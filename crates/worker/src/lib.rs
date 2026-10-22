//! Procedures Cloudflare Worker: HTTP API and auth. Static assets (the PWA) are served by
//! Workers Static Assets before this code runs, except for `/api/*` and `/auth/*`.
#![forbid(unsafe_code)]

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

    match (method, path.as_str()) {
        (Method::Get, "/api/health") => Ok(Response::from_json(&serde_json::json!({ "ok": true }))?),
        (Method::Get, "/auth/google/start") => auth::start(&req, env).await,
        (Method::Get, "/auth/google/callback") => auth::callback(&req, env).await,
        (Method::Post, "/auth/logout") => auth::logout(&req, env).await,
        (Method::Get, "/api/me") => auth::me(&req, env).await,
        (Method::Patch, "/api/me") => auth::update_me(req, env).await,
        _ => Err(ApiError::not_found()),
    }
}
