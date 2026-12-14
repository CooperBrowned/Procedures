//! Procedures Cloudflare Worker: HTTP API and auth. Static assets (the PWA) are served by
//! Workers Static Assets before this code runs, except for `/api/*` and `/auth/*`.
#![forbid(unsafe_code)]

mod acl;
mod admin;
mod auth;
mod db;
mod draft_room;
mod draftdoc;
mod exchange;
mod goals;
mod http;
mod images;
mod inventory;
mod labels;
mod library;
mod quota;
mod revisions;
mod run_room;
mod runs;
mod sharing;
mod util;
mod workspace_room;
mod workspaces;

use http::ApiError;
use worker::*;

#[event(fetch)]
async fn fetch(req: Request, env: Env, _ctx: Context) -> Result<Response> {
    let resp = match route(req, &env).await {
        Ok(r) => r,
        Err(e) => e.into_response()?,
    };
    // WebSocket upgrades come back from a Durable Object with immutable headers and no content.
    if resp.status_code() == 101 {
        return Ok(resp);
    }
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
        // Public, no sign-in: who runs this site, for the privacy policy and terms pages. Set in
        // Cloudflare (SUPPORT_EMAIL, OPERATOR_NAME) so no address is ever in the repo.
        (Method::Get, ["api", "public", "info"]) => {
            let get = |k: &str| env.var(k).ok().map(|v| v.to_string()).filter(|v| !v.trim().is_empty());
            Ok(Response::from_json(&serde_json::json!({ "contact_email": get("SUPPORT_EMAIL"), "operator": get("OPERATOR_NAME") }))?)
        }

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
        (Method::Get, ["api", "admin", "workspaces"]) => admin::list_workspaces(&req, env).await,
        (Method::Get, ["api", "admin", "quota"]) => quota::quota(&req, env).await,
        (Method::Put, ["api", "admin", "users", id, "admin"]) => admin::set_admin(req, env, id).await,

        (Method::Get, ["api", "workspaces"]) => workspaces::list(&req, env).await,
        (Method::Post, ["api", "workspaces"]) => workspaces::create(req, env).await,
        (Method::Post, ["api", "workspaces", "personal"]) => workspaces::create_personal(&req, env).await,
        (Method::Get, ["api", "workspaces", id]) => workspaces::get(&req, env, id).await,
        (Method::Get, ["api", "workspaces", id, "runs"]) => runs::workspace_runs(&req, env, id).await,
        (Method::Get, ["api", "workspaces", id, "goals"]) => goals::list(&req, env, id).await,
        (Method::Post, ["api", "workspaces", id, "goals"]) => goals::create(req, env, id).await,
        (Method::Post, ["api", "workspaces", id, "goals", "plan"]) => goals::preview(req, env, id).await,
        (Method::Get, ["api", "goals", id]) => goals::get(&req, env, id).await,
        (Method::Patch, ["api", "goals", id]) => goals::update(req, env, id).await,
        (Method::Post, ["api", "goals", id, "replan"]) => goals::replan(req, env, id).await,
        (Method::Patch, ["api", "goals", id, "tasks", tid]) => goals::update_task(req, env, id, tid).await,
        (Method::Get, ["api", "workspaces", id, "drafts"]) => workspaces::drafts(&req, env, id).await,
        (Method::Get, ["api", "workspaces", id, "recent"]) => workspaces::recent(&req, env, id).await,
        (Method::Patch, ["api", "workspaces", id]) => workspaces::update(req, env, id).await,
        (Method::Get, ["api", "workspaces", id, "members"]) => workspaces::list_members(&req, env, id).await,
        (Method::Post, ["api", "workspaces", id, "members"]) => workspaces::add_member(req, env, id).await,
        (Method::Patch, ["api", "workspaces", id, "members", mid]) => workspaces::set_role(req, env, id, mid).await,
        (Method::Delete, ["api", "workspaces", id, "members", mid]) => workspaces::remove_member(&req, env, id, mid).await,
        (Method::Get, ["api", "workspaces", id, "people"]) => workspaces::people(&req, env, id).await,
        (Method::Get, ["api", "workspaces", id, "invites"]) => workspaces::list_invites(&req, env, id).await,
        (Method::Post, ["api", "workspaces", id, "invites"]) => workspaces::create_invite(req, env, id).await,
        (Method::Post, ["api", "workspaces", id, "invites", lid, "revoke"]) => workspaces::revoke_invite(&req, env, id, lid).await,
        (_, ["api", "workspaces", id, "inv", rest @ ..]) if !rest.is_empty() => inventory::forward(req, env, id, rest).await,
        (Method::Get, ["api", "invites", token]) => workspaces::preview_invite(&req, env, token).await,
        (Method::Post, ["api", "invites", token, "accept"]) => workspaces::accept_invite(&req, env, token).await,

        (Method::Get, ["api", "library"]) => library::my_root(&req, env).await,
        (Method::Get, ["api", "shared"]) => library::shared_with_me(&req, env).await,
        (Method::Get, ["api", "search"]) => library::search(&req, env).await,
        (Method::Get, ["api", "runs", "search"]) => runs::search(&req, env).await,
        (Method::Get, ["api", "search", "inventory"]) => labels::search(&req, env).await,
        (Method::Post, ["api", "workspaces", id, "qr"]) => labels::codes(req, env, id).await,
        (Method::Get, ["api", "q", code]) => labels::resolve(&req, env, code).await,
        (Method::Get, ["api", "offline", "manifest"]) => library::offline_manifest(&req, env).await,
        (Method::Post, ["api", "procedures"]) => library::create_procedure(req, env).await,
        (Method::Get, ["api", "procedures", id]) => library::procedure(&req, env, id).await,
        (Method::Get, ["api", "procedures", id, "activity"]) => library::activity(&req, env, id).await,
        (Method::Post, ["api", "procedures", id, "viewed"]) => library::viewed(&req, env, id).await,
        (Method::Patch, ["api", plural @ "procedures", id]) => library::update_item(req, env, library::kind_from_plural(plural)?, id).await,
        (Method::Post, ["api", plural @ "procedures", id, "move"]) => {
            library::move_item(req, env, library::kind_from_plural(plural)?, id).await
        }

        (Method::Get, ["api", plural @ "procedures", id, "shares"]) => {
            sharing::list(&req, env, library::kind_from_plural(plural)?, id).await
        }
        (Method::Post, ["api", plural @ "procedures", id, "shares"]) => {
            sharing::add(req, env, library::kind_from_plural(plural)?, id).await
        }
        (Method::Delete, ["api", plural @ "procedures", id, "shares", grant]) => {
            sharing::remove(req, env, library::kind_from_plural(plural)?, id, grant).await
        }
        (Method::Post, ["api", plural @ "procedures", id, "owner"]) => {
            sharing::transfer(req, env, library::kind_from_plural(plural)?, id).await
        }
        (Method::Post, ["api", "access-requests"]) => sharing::request_access(req, env).await,
        (Method::Post, ["api", "access-requests", id, "resolve"]) => sharing::resolve_request(req, env, id).await,
        (Method::Get, ["api", "notices"]) => sharing::notices(&req, env).await,

        (Method::Get, ["api", "revisions", id]) => revisions::get(&req, env, id).await,
        (Method::Patch, ["api", "revisions", id]) => revisions::update(req, env, id).await,
        (Method::Get, ["api", "revisions", id, "ws"]) => revisions::socket(req, env, id).await,
        (Method::Post, ["api", "revisions", id, "lock"]) => revisions::lock(req, env, id).await,
        (Method::Get, ["api", "revisions", id, "snapshots"]) => revisions::snapshots(&req, env, id, None).await,
        (Method::Get, ["api", "revisions", id, "snapshots", sid]) => revisions::snapshots(&req, env, id, Some(sid)).await,
        (Method::Post, ["api", "procedures", id, "revisions"]) => revisions::create(req, env, id).await,
        (Method::Post, ["api", "revisions", id, "exported"]) => exchange::exported(req, env, "revision", id).await,
        (Method::Post, ["api", "runs", id, "exported"]) => exchange::exported(req, env, "run", id).await,
        (Method::Post, ["api", "import"]) => exchange::import(req, env).await,

        (Method::Post, ["api", "runs"]) => runs::create(req, env).await,
        (Method::Get, ["api", "runs", id]) => runs::get(&req, env, id).await,
        (Method::Patch, ["api", "runs", id]) => runs::file(req, env, id).await,
        (Method::Get, ["api", "runs", id, "events"]) => runs::events(&req, env, id).await,
        (Method::Post, ["api", "runs", id, "events"]) => runs::submit(req, env, id).await,
        (Method::Get, ["api", "runs", id, "make"]) => runs::make(&req, env, id).await,
        (Method::Post, ["api", "runs", id, "complete"]) => runs::complete(req, env, id).await,
        (Method::Post, ["api", "runs", id, "take"]) => runs::take(req, env, id).await,
        (Method::Post, ["api", "runs", id, "cancel"]) => runs::cancel(req, env, id).await,
        (Method::Get, ["api", "runs", id, "ws"]) => runs::socket(req, env, id).await,
        (Method::Get, ["api", "procedures", id, "runs"]) => runs::list(&req, env, id).await,
        (Method::Get, ["api", "procedures", id, "run-comments"]) => runs::past_comments(&req, env, id).await,
        (Method::Get, ["api", "assigned"]) => runs::assigned(&req, env).await,

        (Method::Get, ["api", "storage"]) => images::meter(&req, env).await,
        (Method::Post, ["api", "images"]) => images::upload(req, env).await,
        (Method::Get, ["api", "images", sha]) => images::get(&req, env, sha).await,
        (Method::Get, ["api", "images", sha, "metadata"]) => images::metadata(&req, env, sha).await,
        (Method::Post, ["api", "images", sha, "refs"]) => images::add_ref(req, env, sha).await,

        (Method::Get | Method::Head, ["assets", ..]) => built_file(req, env).await,

        _ => Err(ApiError::not_found()),
    }
}

/// The app's built files (`/assets/*`, hashed names). The static-asset handler answers a name it
/// doesn't have with the app's HTML page and 200 (single-page fallback). A service worker
/// installing while names change (a deploy) would cache that HTML as the app's code and leave the
/// app blank, so a missing built file is a plain 404 here.
async fn built_file(req: Request, env: &Env) -> std::result::Result<Response, ApiError> {
    let mut resp = env.assets("ASSETS")?.fetch_request(req).await?;
    let html = resp.headers().get("Content-Type")?.is_some_and(|t| t.starts_with("text/html"));
    if html {
        return Err(ApiError::not_found());
    }
    // The handler's headers are read-only; copy them so the security headers can be added.
    let headers = worker::Headers::new();
    for (k, v) in resp.headers().entries() {
        headers.set(&k, &v)?;
    }
    let status = resp.status_code();
    let out = match resp.body() {
        worker::ResponseBody::Stream(_) => Response::from_stream(resp.stream()?)?,
        _ => Response::empty()?,
    };
    Ok(out.with_status(status).with_headers(headers))
}
