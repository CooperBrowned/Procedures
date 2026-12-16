//! HTTP plumbing: errors, security headers, origin checks, bounded body parsing, cookies.

use serde::de::DeserializeOwned;
use worker::{Env, Headers, Request, Response};

/// SEC-02 [ASSUMED]: hard cap for JSON request bodies, enforced before parsing.
pub const MAX_JSON_BODY: usize = 256 * 1024;

#[derive(Debug)]
pub struct ApiError {
    pub status: u16,
    pub message: String,
}

impl ApiError {
    pub fn new(status: u16, message: impl Into<String>) -> Self {
        Self { status, message: message.into() }
    }
    pub fn bad_request(m: impl Into<String>) -> Self {
        Self::new(400, m)
    }
    pub fn unauthorized() -> Self {
        Self::new(401, "sign in required")
    }
    pub fn forbidden() -> Self {
        Self::new(403, "forbidden")
    }
    pub fn not_found() -> Self {
        Self::new(404, "not found")
    }
    /// SHR-04: the same response whether the item is missing or private, so titles and
    /// existence never leak. The client shows its request-access page on this.
    pub fn no_access() -> Self {
        Self::new(403, "no_access")
    }
    pub fn too_many() -> Self {
        Self::new(429, "too many requests")
    }

    pub fn into_response(self) -> worker::Result<Response> {
        // Don't leak internals on 5xx. 507 (storage full, IMG-08) is an answer, not a fault.
        let internal = self.status >= 500 && self.status != 507;
        if internal {
            worker::console_error!("{}", self.message);
        }
        let msg = if internal { "internal error".to_string() } else { self.message };
        Ok(Response::from_json(&serde_json::json!({ "error": msg }))?.with_status(self.status))
    }
}

impl From<worker::Error> for ApiError {
    fn from(e: worker::Error) -> Self {
        Self::new(500, e.to_string())
    }
}

/// SEC-03, PLAT-02. Static assets get the same headers from `web/public/_headers`.
pub fn with_security_headers(mut resp: Response) -> worker::Result<Response> {
    let h = resp.headers_mut();
    h.set("Content-Security-Policy", CSP)?;
    h.set("Strict-Transport-Security", "max-age=63072000; includeSubDomains")?;
    h.set("X-Content-Type-Options", "nosniff")?;
    h.set("Referrer-Policy", "same-origin")?;
    h.set("X-Frame-Options", "DENY")?;
    h.set("Cross-Origin-Opener-Policy", "same-origin")?;
    if h.get("Cache-Control")?.is_none() {
        h.set("Cache-Control", "no-store")?;
    }
    Ok(resp)
}

pub const CSP: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self'; img-src 'self' blob: data:; \
    connect-src 'self'; font-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; \
    form-action 'self'; worker-src 'self'; manifest-src 'self'";

pub fn app_origin(env: &Env) -> Result<String, ApiError> {
    Ok(env.var("APP_ORIGIN").map_err(|_| ApiError::new(500, "APP_ORIGIN not configured"))?.to_string())
}

/// SEC-05: CSRF defense on top of SameSite cookies.
pub fn require_same_origin(req: &Request, env: &Env) -> Result<(), ApiError> {
    let origin = req.headers().get("Origin")?;
    if origin.as_deref() == Some(app_origin(env)?.as_str()) {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

/// Read and parse a JSON body with the size cap applied before parsing (SEC-02).
pub async fn read_json<T: DeserializeOwned>(mut req: Request) -> Result<T, ApiError> {
    if let Some(len) = req.headers().get("Content-Length")? {
        if len.parse::<usize>().map_or(true, |n| n > MAX_JSON_BODY) {
            return Err(ApiError::new(413, "request body too large"));
        }
    }
    let bytes = req.bytes().await?;
    if bytes.len() > MAX_JSON_BODY {
        return Err(ApiError::new(413, "request body too large"));
    }
    serde_json::from_slice(&bytes).map_err(|e| ApiError::bad_request(format!("invalid JSON: {e}")))
}

pub fn json<T: serde::Serialize>(value: &T) -> Result<Response, ApiError> {
    Ok(Response::from_json(value)?)
}

pub fn redirect(location: &str, cookies: &[String]) -> Result<Response, ApiError> {
    let headers = Headers::new();
    headers.set("Location", location)?;
    for c in cookies {
        headers.append("Set-Cookie", c)?;
    }
    Ok(Response::empty()?.with_status(302).with_headers(headers))
}

/// Value of cookie `name` from the request, if present.
pub fn cookie(req: &Request, name: &str) -> Option<String> {
    let header = req.headers().get("Cookie").ok()??;
    header.split(';').find_map(|pair| {
        let (k, v) = pair.trim().split_once('=')?;
        (k == name).then(|| v.to_string())
    })
}

/// `__Host-` cookies require HTTPS; local `wrangler dev` runs on plain HTTP.
pub fn cookie_name(env: &Env, base: &str) -> Result<String, ApiError> {
    Ok(if app_origin(env)?.starts_with("https://") { format!("__Host-{base}") } else { base.to_string() })
}

/// AUTH-06: HttpOnly, Secure, SameSite=Lax. Over HTTPS cookies are always `__Host-` and `Secure`.
/// The plain-HTTP name is only for local development, where `Secure` is left off: Safari/WebKit
/// drops Secure cookies set by `http://localhost` (Chrome and Firefox allow them).
pub fn set_cookie(name: &str, value: &str, max_age_s: u64) -> String {
    let secure = if name.starts_with("__Host-") { " Secure;" } else { "" };
    format!("{name}={value}; Path=/; HttpOnly;{secure} SameSite=Lax; Max-Age={max_age_s}")
}

pub fn clear_cookie(name: &str) -> String {
    set_cookie(name, "", 0)
}

pub fn client_ip(req: &Request) -> String {
    req.headers().get("CF-Connecting-IP").ok().flatten().unwrap_or_else(|| "unknown".into())
}

#[cfg(test)]
mod tests {
    use super::{clear_cookie, set_cookie};

    #[test]
    fn auth_06_https_cookies_are_host_prefixed_and_secure() {
        let c = set_cookie("__Host-session", "abc", 60);
        assert_eq!(c, "__Host-session=abc; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=60");
        assert!(clear_cookie("__Host-session").contains("Secure;"));
    }

    #[test]
    fn auth_06_local_http_cookies_skip_secure_for_safari() {
        let c = set_cookie("session", "abc", 60);
        assert_eq!(c, "session=abc; Path=/; HttpOnly; SameSite=Lax; Max-Age=60");
    }
}
