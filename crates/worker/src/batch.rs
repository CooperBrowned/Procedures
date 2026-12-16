//! NFR-07: several GETs in one request. The app asks for a page's data together, so the slow first
//! answer after a quiet spell (the Worker starting up) is waited for once. Each path is answered by
//! the same routing, sign-in and permission checks as if it had been asked for alone, with the
//! caller's own cookies; only reads are allowed.

use futures_util::future::{join_all, LocalBoxFuture};
use serde::Deserialize;
use worker::{Headers, Method, Request, RequestInit, Response};

use crate::http::{self, ApiError};

/// The most paths one batch may ask for.
pub const MAX_PATHS: usize = 12;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Batch {
    paths: Vec<String>,
}

/// A path a batch may ask for: an API read on this site that answers JSON. Not a batch (no
/// nesting), not a photo (bytes), not a live connection.
pub fn allowed(path: &str) -> bool {
    let route = path.split(['?', '#']).next().unwrap_or("");
    path.starts_with("/api/")
        && !path.contains('\\')
        && !path.contains("//")
        && !path.contains('#')
        && !path.chars().any(char::is_control)
        && route != "/api/batch"
        && !route.starts_with("/api/images/")
        && !route.ends_with("/ws")
}

/// POST /api/batch `{ "paths": [...] }` → `{ "results": [{ "status": 200, "body": … }, …] }`, in order.
pub async fn run(req: Request, env: &worker::Env) -> Result<Response, ApiError> {
    let base = req.url()?;
    let headers = Headers::new();
    for (k, v) in req.headers().entries() {
        if k != "content-type" && k != "content-length" {
            headers.set(&k, &v)?;
        }
    }
    let batch: Batch = http::read_json(req).await?;
    if batch.paths.is_empty() || batch.paths.len() > MAX_PATHS {
        return Err(ApiError::bad_request(format!("ask for 1 to {MAX_PATHS} paths")));
    }
    let mut calls: Vec<LocalBoxFuture<'_, Result<Response, ApiError>>> = Vec::with_capacity(batch.paths.len());
    for path in &batch.paths {
        if !allowed(path) {
            return Err(ApiError::bad_request(format!("can't batch {path}")));
        }
        let url = base.join(path).map_err(|_| ApiError::bad_request("invalid path"))?;
        if url.origin() != base.origin() {
            return Err(ApiError::bad_request("invalid path"));
        }
        let mut init = RequestInit::new();
        init.with_method(Method::Get).with_headers(clone_headers(&headers)?);
        let sub = Request::new_with_init(url.as_str(), &init)?;
        calls.push(Box::pin(crate::route(sub, env)));
    }
    let mut results = Vec::with_capacity(calls.len());
    for answer in join_all(calls).await {
        let mut resp = match answer {
            Ok(r) => r,
            Err(e) => e.into_response()?,
        };
        let json = resp.headers().get("Content-Type")?.is_some_and(|t| t.starts_with("application/json"));
        let body = if json { Some(resp.text().await?) } else { None };
        results.push((resp.status_code(), body));
    }
    let mut out = Response::ok(assemble(&results))?;
    out.headers_mut().set("Content-Type", "application/json")?;
    Ok(out)
}

fn clone_headers(h: &Headers) -> worker::Result<Headers> {
    let out = Headers::new();
    for (k, v) in h.entries() {
        out.set(&k, &v)?;
    }
    Ok(out)
}

/// The answers as one JSON document. Bodies are passed through as written (no second parse and
/// print on the server's time); one that isn't valid JSON becomes `null`.
pub fn assemble(results: &[(u16, Option<String>)]) -> String {
    let mut out = String::from("{\"results\":[");
    for (i, (status, body)) in results.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        let body = body
            .as_deref()
            .map(str::trim)
            .filter(|b| !b.is_empty() && serde_json::from_str::<serde::de::IgnoredAny>(b).is_ok())
            .unwrap_or("null");
        out.push_str(&format!("{{\"status\":{status},\"body\":{body}}}"));
    }
    out.push_str("]}");
    out
}

#[cfg(test)]
mod tests {
    use super::{allowed, assemble};

    #[test]
    fn nfr_07_only_api_reads_can_be_batched() {
        for ok in ["/api/me", "/api/workspaces/w1/inv/tree?year=2026", "/api/procedures/p1/runs?revision=B", "/api/runs/r1/events"] {
            assert!(allowed(ok), "{ok}");
        }
        for no in [
            "/api/batch",
            "/api/batch?x=1",
            "/api/images/sha256:00",
            "/api/runs/r1/ws",
            "/api/revisions/v1/ws?x",
            "//evil.example/api/me",
            "/api//evil.example",
            "/auth/logout",
            "https://evil.example/api/me",
            "api/me",
            "/api/me#x",
            "/api/me\n",
            "/api\\me",
        ] {
            assert!(!allowed(no), "{no}");
        }
    }

    #[test]
    fn nfr_07_answers_keep_their_order_and_status() {
        let s = assemble(&[
            (200, Some("{\"a\":1}".into())),
            (404, Some("{\"error\":\"not found\"}".into())),
            (200, None),
            (500, Some("oops".into())),
        ]);
        assert_eq!(
            s,
            r#"{"results":[{"status":200,"body":{"a":1}},{"status":404,"body":{"error":"not found"}},{"status":200,"body":null},{"status":500,"body":null}]}"#
        );
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["results"].as_array().unwrap().len(), 4);
    }
}
