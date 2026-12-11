//! Google sign-in (AUTH-01, AUTH-04), the sign-up allowlist (AUTH-09), sessions (AUTH-06) and the
//! current user (AUTH-07).

use crate::db::{self, audit, d1, n, opt, s, stmt, User, USER_COLUMNS};
use crate::http::{self, ApiError};
use crate::util::{new_id, now_ms, random_token};
use procedures_core::access::{email_domain, is_initial_admin, signup_listed, signup_restricted};
use procedures_core::auth::{
    ct_eq, decode_id_token, pkce_challenge, session_token_hash, validate_claims, GOOGLE_AUTH_URL, GOOGLE_TOKEN_URL,
    SESSION_TOUCH_INTERVAL_MS, SESSION_TTL_MS,
};
use procedures_core::text::{clean, Field};
use serde::Deserialize;
use worker::wasm_bindgen::JsValue;
use worker::{Env, Fetch, Headers, Method, Request, RequestInit, Response, Url};

const OAUTH_COOKIE: &str = "oauth";
const SESSION_COOKIE: &str = "session";
const OAUTH_COOKIE_TTL_S: u64 = 600;
/// SEC-06 [ASSUMED]: sign-in attempts per IP per 10 minutes.
const SIGNIN_LIMIT: u64 = 30;
const SIGNIN_WINDOW_MS: u64 = 10 * 60 * 1000;

fn client_id(env: &Env) -> Result<String, ApiError> {
    Ok(env.var("GOOGLE_CLIENT_ID").map_err(|_| ApiError::new(500, "GOOGLE_CLIENT_ID not configured"))?.to_string())
}

fn redirect_uri(env: &Env) -> Result<String, ApiError> {
    Ok(format!("{}/auth/google/callback", http::app_origin(env)?))
}

/// Only same-site relative paths may be returned to after sign-in (no open redirects).
fn safe_return_path(p: Option<&str>) -> String {
    match p {
        Some(p) if p.starts_with('/') && !p.starts_with("//") && !p.contains('\\') && p.len() <= 512 => p.to_string(),
        _ => "/".to_string(),
    }
}

/// GET /auth/google/start?return=/p/123
pub async fn start(req: &Request, env: &Env) -> Result<Response, ApiError> {
    let url = req.url()?;
    // Google always redirects back to APP_ORIGIN, and cookies are per host, so the sign-in
    // cookie must be set there too (e.g. `wrangler dev` opens 127.0.0.1 but APP_ORIGIN is localhost).
    // Only the hostname is compared: behind a TLS-terminating tunnel the Worker sees http.
    let app_origin = http::app_origin(env)?;
    let app_host = Url::parse(&app_origin).ok().and_then(|u| u.host_str().map(str::to_ascii_lowercase));
    if url.host_str().map(str::to_ascii_lowercase) != app_host {
        let query = url.query().map(|q| format!("?{q}")).unwrap_or_default();
        return http::redirect(&format!("{app_origin}{}{query}", url.path()), &[]);
    }
    let ret = url.query_pairs().find(|(k, _)| k == "return").map(|(_, v)| v.into_owned());
    let (state, nonce, verifier) = (random_token()?, random_token()?, random_token()?);

    let mut google = Url::parse(GOOGLE_AUTH_URL).map_err(|e| ApiError::new(500, e.to_string()))?;
    google
        .query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", &client_id(env)?)
        .append_pair("redirect_uri", &redirect_uri(env)?)
        .append_pair("scope", "openid email profile")
        .append_pair("state", &state)
        .append_pair("nonce", &nonce)
        .append_pair("code_challenge", &pkce_challenge(&verifier))
        .append_pair("code_challenge_method", "S256")
        .append_pair("prompt", "select_account");

    // Values are base64url, so '.' is a safe separator; the return path is base64url'd too.
    let packed =
        format!("{state}.{nonce}.{verifier}.{}", procedures_core::auth::token_from_bytes(safe_return_path(ret.as_deref()).as_bytes()));
    let cookie = http::set_cookie(&http::cookie_name(env, OAUTH_COOKIE)?, &packed, OAUTH_COOKIE_TTL_S);
    http::redirect(google.as_str(), &[cookie])
}

#[derive(Deserialize)]
struct TokenResponse {
    id_token: String,
}

/// GET /auth/google/callback?code=…&state=…
pub async fn callback(req: &Request, env: &Env) -> Result<Response, ApiError> {
    let db = d1(env)?;
    let now = now_ms();
    if !db::rate_limit(&db, &format!("signin:{}", http::client_ip(req)), SIGNIN_LIMIT, SIGNIN_WINDOW_MS, now).await? {
        return Err(ApiError::too_many());
    }

    let url = req.url()?;
    let q = |k: &str| url.query_pairs().find(|(name, _)| name == k).map(|(_, v)| v.into_owned());
    if let Some(err) = q("error") {
        return Err(ApiError::bad_request(format!("Google sign-in was cancelled ({err})")));
    }
    let (code, state) = (q("code").ok_or_else(|| ApiError::bad_request("missing code"))?, q("state").unwrap_or_default());

    let oauth_name = http::cookie_name(env, OAUTH_COOKIE)?;
    let packed = http::cookie(req, &oauth_name).ok_or_else(|| ApiError::bad_request("sign-in expired, try again"))?;
    let parts: Vec<&str> = packed.split('.').collect();
    let [want_state, nonce, verifier, ret] = parts[..] else { return Err(ApiError::bad_request("bad sign-in cookie")) };
    if !ct_eq(&state, want_state) {
        return Err(ApiError::bad_request("state mismatch"));
    }
    let ret = base64_return(ret);

    // Exchange the code (PKCE) for tokens.
    let client_secret =
        env.secret("GOOGLE_CLIENT_SECRET").map_err(|_| ApiError::new(500, "GOOGLE_CLIENT_SECRET not configured"))?.to_string();
    let body = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("code", &code)
        .append_pair("client_id", &client_id(env)?)
        .append_pair("client_secret", &client_secret)
        .append_pair("redirect_uri", &redirect_uri(env)?)
        .append_pair("grant_type", "authorization_code")
        .append_pair("code_verifier", verifier)
        .finish();
    let headers = Headers::new();
    headers.set("Content-Type", "application/x-www-form-urlencoded")?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post).with_headers(headers).with_body(Some(JsValue::from_str(&body)));
    let mut resp = Fetch::Request(Request::new_with_init(GOOGLE_TOKEN_URL, &init)?).send().await?;
    if resp.status_code() != 200 {
        return Err(ApiError::new(502, format!("token exchange failed: {}", resp.status_code())));
    }
    let tokens: TokenResponse = resp.json().await?;

    let claims = decode_id_token(&tokens.id_token).map_err(|e| ApiError::bad_request(e.to_string()))?;
    let identity = validate_claims(claims, &client_id(env)?, now / 1000, nonce).map_err(|e| ApiError::new(403, e.to_string()))?;
    let email = identity.email.to_ascii_lowercase();
    let domain = email_domain(&email).ok_or_else(|| ApiError::new(403, "unsupported email address"))?;

    let Some(user_id) = sign_in_user(&db, env, &identity.sub, &email, &domain, identity.name.as_deref(), now).await? else {
        // AUTH-09: the sign-in page explains that this site is invite-only. It keeps where the
        // person was going (an invite link, say), so signing in with another account still gets there.
        let back = if ret == "/" {
            String::new()
        } else {
            format!("&return={}", url::form_urlencoded::byte_serialize(ret.as_bytes()).collect::<String>())
        };
        return http::redirect(&format!("/?signin=invite-only{back}"), &[http::clear_cookie(&oauth_name)]);
    };
    let cookies = [create_session(&db, env, &user_id, now).await?, http::clear_cookie(&oauth_name)];
    http::redirect(&ret, &cookies)
}

/// Insert a session row and return its Set-Cookie value (AUTH-06).
async fn create_session(db: &worker::D1Database, env: &Env, user_id: &str, now: u64) -> Result<String, ApiError> {
    let token = random_token()?;
    stmt(
        db,
        "INSERT INTO sessions (token_hash, user_id, created_ms, expires_ms, last_seen_ms) VALUES (?1, ?2, ?3, ?4, ?3)",
        &[s(&session_token_hash(&token)), s(user_id), n(now), n(now + SESSION_TTL_MS)],
    )?
    .run()
    .await?;
    Ok(http::set_cookie(&http::cookie_name(env, SESSION_COOKIE)?, &token, SESSION_TTL_MS / 1000))
}

/// The automated test suite signs in without Google. Only when all of these hold: the
/// `TEST_LOGIN` var is "enabled" (never set in wrangler.toml), APP_ORIGIN is plain-HTTP
/// localhost, and the request itself arrived on a loopback host. Otherwise the route 404s.
fn test_login_enabled(req: &Request, env: &Env) -> Result<bool, ApiError> {
    let flag = env.var("TEST_LOGIN").map(|v| v.to_string()).unwrap_or_default();
    let origin = http::app_origin(env)?;
    let host = req.url()?.host_str().unwrap_or_default().to_string();
    Ok(flag == "enabled" && origin.starts_with("http://localhost:") && matches!(host.as_str(), "localhost" | "127.0.0.1"))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TestLogin {
    email: String,
    name: Option<String>,
    /// Also make the personal workspace, as most tests expect (default yes).
    personal: Option<bool>,
}

/// WS-03: the statements that give a user their personal workspace, if they have none.
pub fn personal_workspace_stmts(db: &worker::D1Database, user_id: &str, now: u64) -> Result<Vec<worker::D1PreparedStatement>, ApiError> {
    let (ws_id, member_id) = (new_id()?, new_id()?);
    Ok(vec![
        stmt(
            db,
            "INSERT INTO workspaces (id, name, personal_owner_id, created_by, created_ms, updated_ms)
             SELECT ?1, 'Personal', ?2, ?2, ?3, ?3 WHERE NOT EXISTS (SELECT 1 FROM workspaces WHERE personal_owner_id = ?2)",
            &[s(&ws_id), s(user_id), n(now)],
        )?,
        stmt(
            db,
            "INSERT OR IGNORE INTO workspace_members (id, workspace_id, user_id, role, added_by, created_ms)
             SELECT ?1, w.id, ?2, 'admin', ?2, ?3 FROM workspaces w WHERE w.personal_owner_id = ?2",
            &[s(&member_id), s(user_id), n(now)],
        )?,
    ])
}

/// POST /auth/test-login — see [`test_login_enabled`].
pub async fn test_login(req: Request, env: &Env) -> Result<Response, ApiError> {
    if !test_login_enabled(&req, env)? {
        return Err(ApiError::not_found());
    }
    let body: TestLogin = http::read_json(req).await?;
    let email = body.email.trim().to_ascii_lowercase();
    let domain = email_domain(&email).ok_or_else(|| ApiError::bad_request("invalid email"))?;
    let db = d1(env)?;
    let now = now_ms();
    let user_id = sign_in_user(&db, env, &format!("test:{email}"), &email, &domain, body.name.as_deref(), now)
        .await?
        .ok_or_else(|| ApiError::new(403, "invite only"))?;
    if body.personal != Some(false) {
        db.batch(personal_workspace_stmts(&db, &user_id, now)?).await?;
    }
    let cookie = create_session(&db, env, &user_id, now).await?;
    let mut resp = http::json(&serde_json::json!({ "user_id": user_id }))?;
    resp.headers_mut().append("Set-Cookie", &cookie)?;
    Ok(resp)
}

fn base64_return(encoded: &str) -> String {
    use base64::Engine;
    let decoded = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(encoded).ok().and_then(|b| String::from_utf8(b).ok());
    safe_return_path(decoded.as_deref())
}

/// AUTH-09: may this email create a new account? Yes when no allowlist is set, or the email or its
/// domain is listed, or it's an initial admin (ORG-05), or something has been shared with it (SHR-03).
async fn signup_allowed(db: &worker::D1Database, env: &Env, email: &str) -> Result<bool, ApiError> {
    let list = env.var("ALLOWED_SIGNUPS").map(|v| v.to_string()).unwrap_or_default();
    if !signup_restricted(&list) || signup_listed(&list, email) {
        return Ok(true);
    }
    if env.var("INITIAL_ADMIN_EMAILS").is_ok_and(|v| is_initial_admin(&v.to_string(), email)) {
        return Ok(true);
    }
    let invite: Option<serde_json::Value> =
        stmt(db, "SELECT 1 AS invited FROM grants WHERE subject_kind = 'email' AND subject_id = ?1 COLLATE NOCASE LIMIT 1", &[s(email)])?
            .first(None)
            .await?;
    if invite.is_some() {
        return Ok(true);
    }
    // WS-05: an admin added this email to a workspace. (Invite links don't count: WS-06.)
    let member: Option<serde_json::Value> =
        stmt(db, "SELECT 1 AS invited FROM workspace_members WHERE email = ?1 COLLATE NOCASE LIMIT 1", &[s(email)])?.first(None).await?;
    Ok(member.is_some())
}

/// Create or refresh the user row, recompute org membership (ORG-04), apply the initial admin
/// (ORG-05), activate pending email grants (SHR-03) and audit, all in one D1 batch. `None` when
/// the sign-up allowlist refuses a new account (AUTH-09): nothing but the audit entry is written.
async fn sign_in_user(
    db: &worker::D1Database,
    env: &Env,
    sub: &str,
    email: &str,
    domain: &str,
    name: Option<&str>,
    now: u64,
) -> Result<Option<String>, ApiError> {
    #[derive(Deserialize)]
    struct Existing {
        id: String,
        #[serde(deserialize_with = "f64_bool")]
        is_admin: bool,
    }
    #[derive(Deserialize)]
    struct OrgRow {
        org_id: String,
    }
    let existing: Option<Existing> = stmt(db, "SELECT id, is_admin FROM users WHERE google_sub = ?1", &[s(sub)])?.first(None).await?;
    if existing.is_none() && !signup_allowed(db, env, email).await? {
        audit(db, now, None, "auth.signup_refused", "email", email, None, serde_json::json!({}))?.run().await?;
        return Ok(None);
    }
    let org: Option<OrgRow> = stmt(db, "SELECT org_id FROM org_domains WHERE domain = ?1", &[s(domain)])?.first(None).await?;
    let org_id = org.map(|o| o.org_id);

    let env_admin = env.var("INITIAL_ADMIN_EMAILS").is_ok_and(|v| is_initial_admin(&v.to_string(), email));

    let mut batch = Vec::new();
    let user_id = match &existing {
        Some(u) => {
            batch.push(stmt(
                db,
                "UPDATE users SET email = ?2, email_domain = ?3, org_id = ?4, is_admin = ?5, last_login_ms = ?6 WHERE id = ?1",
                &[s(&u.id), s(email), s(domain), opt(org_id.as_deref()), n((u.is_admin || env_admin) as u64), n(now)],
            )?);
            u.id.clone()
        }
        None => {
            let id = new_id()?;
            let display = name
                .and_then(|n| clean(Field::DisplayName, n).ok())
                .unwrap_or_else(|| email.split('@').next().unwrap_or(email).to_string());
            batch.push(stmt(
                db,
                "INSERT INTO users (id, google_sub, email, email_domain, display_name, org_id, is_admin, created_ms, last_login_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8)",
                &[s(&id), s(sub), s(email), s(domain), s(&display), opt(org_id.as_deref()), n(env_admin as u64), n(now)],
            )?);
            batch.push(audit(db, now, Some(&id), "user.created", "user", &id, None, serde_json::json!({ "email": email }))?);
            id
        }
    };
    if env_admin && !existing.as_ref().is_some_and(|u| u.is_admin) {
        batch.push(audit(db, now, None, "admin.granted", "user", &user_id, None, serde_json::json!({ "source": "INITIAL_ADMIN_EMAILS" }))?);
    }
    // SHR-03: pending grants for this email become user grants. OR IGNORE: if the user already
    // has a direct grant on the same item, the email grant stays and still matches by email.
    batch.push(stmt(
        db,
        "UPDATE OR IGNORE grants SET subject_kind = 'user', subject_id = ?1 WHERE subject_kind = 'email' AND subject_id = ?2 COLLATE NOCASE",
        &[s(&user_id), s(email)],
    )?);
    // WS-03 (v0.4): no personal workspace at sign-in. People mostly arrive through a team's
    // invite, and should land in that team's workspace; a personal one is made only on request.
    // WS-05: pending memberships for this email become real ones.
    batch.push(stmt(
        db,
        "UPDATE OR IGNORE workspace_members SET user_id = ?1, email = NULL WHERE email = ?2 COLLATE NOCASE AND user_id IS NULL",
        &[s(&user_id), s(email)],
    )?);
    batch.push(audit(db, now, Some(&user_id), "auth.sign_in", "user", &user_id, None, serde_json::json!({ "org_id": org_id }))?);
    db.batch(batch).await?;
    Ok(Some(user_id))
}

fn f64_bool<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    Ok(f64::deserialize(d)? != 0.0)
}

/// The signed-in user for this request, extending the sliding session (AUTH-06).
pub async fn current_user(req: &Request, env: &Env) -> Result<Option<User>, ApiError> {
    let Some(token) = http::cookie(req, &http::cookie_name(env, SESSION_COOKIE)?) else { return Ok(None) };
    let db = d1(env)?;
    let now = now_ms();
    #[derive(Deserialize)]
    struct Row {
        #[serde(flatten)]
        user: User,
        last_seen_ms: f64,
    }
    let hash = session_token_hash(&token);
    let row: Option<Row> = stmt(
        &db,
        &format!(
            "SELECT {USER_COLUMNS}, se.last_seen_ms FROM sessions se JOIN users u ON u.id = se.user_id LEFT JOIN orgs o ON o.id = u.org_id \
             WHERE se.token_hash = ?1 AND se.expires_ms > ?2"
        ),
        &[s(&hash), n(now)],
    )?
    .first(None)
    .await?;
    let Some(row) = row else { return Ok(None) };
    if now.saturating_sub(row.last_seen_ms as u64) > SESSION_TOUCH_INTERVAL_MS {
        stmt(
            &db,
            "UPDATE sessions SET last_seen_ms = ?2, expires_ms = ?3 WHERE token_hash = ?1",
            &[s(&hash), n(now), n(now + SESSION_TTL_MS)],
        )?
        .run()
        .await?;
    }
    Ok(Some(row.user))
}

pub async fn require_user(req: &Request, env: &Env) -> Result<User, ApiError> {
    current_user(req, env).await?.ok_or_else(ApiError::unauthorized)
}

/// POST /auth/logout. The client warns about unsynced changes first (AUTH-08).
pub async fn logout(req: &Request, env: &Env) -> Result<Response, ApiError> {
    let name = http::cookie_name(env, SESSION_COOKIE)?;
    if let Some(token) = http::cookie(req, &name) {
        let db = d1(env)?;
        stmt(&db, "DELETE FROM sessions WHERE token_hash = ?1", &[s(&session_token_hash(&token))])?.run().await?;
    }
    let mut resp = http::json(&serde_json::json!({ "ok": true }))?;
    resp.headers_mut().append("Set-Cookie", &http::clear_cookie(&name))?;
    Ok(resp)
}

/// GET /api/me
pub async fn me(req: &Request, env: &Env) -> Result<Response, ApiError> {
    http::json(&require_user(req, env).await?)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateMe {
    display_name: String,
}

/// PATCH /api/me — AUTH-07: display name is editable; email is not.
pub async fn update_me(req: Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: UpdateMe = http::read_json(req).await?;
    let name = clean(Field::DisplayName, &body.display_name).map_err(|e| ApiError::bad_request(e.to_string()))?;
    let db = d1(env)?;
    let now = now_ms();
    db.batch(vec![
        stmt(&db, "UPDATE users SET display_name = ?2 WHERE id = ?1", &[s(&user.id), s(&name)])?,
        audit(&db, now, Some(&user.id), "user.renamed", "user", &user.id, None, serde_json::json!({ "display_name": name }))?,
    ])
    .await?;
    http::json(&User { display_name: name, ..user })
}

#[cfg(test)]
mod tests {
    use super::safe_return_path;

    #[test]
    fn open_redirects_blocked() {
        assert_eq!(safe_return_path(Some("/p/123")), "/p/123");
        assert_eq!(safe_return_path(Some("//evil.com")), "/");
        assert_eq!(safe_return_path(Some("https://evil.com")), "/");
        assert_eq!(safe_return_path(Some("/\\evil.com")), "/");
        assert_eq!(safe_return_path(None), "/");
    }
}
