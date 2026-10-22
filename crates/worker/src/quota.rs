//! PLAT-05: quota usage against the Workers Free limits, for admins.
//!
//! Live numbers come from Cloudflare's GraphQL analytics API when the `CF_ACCOUNT_ID` variable and
//! `CF_API_TOKEN` secret (Account Analytics: Read) are set. Each dataset is queried on its own so
//! one unavailable metric doesn't hide the others. R2 storage is also known locally from the
//! images table, so it always shows.

use crate::admin::require_admin;
use crate::db::d1;
use crate::http::{self, ApiError};
use crate::images::{storage_used, STORAGE_CAP_BYTES};
use crate::util::now_ms;
use serde::Serialize;
use serde_json::{json, Value};
use worker::wasm_bindgen::JsValue;
use worker::{Env, Fetch, Headers, Method, Request, RequestInit, Response};

const GRAPHQL: &str = "https://api.cloudflare.com/client/v4/graphql";

/// Workers Free limits (§15.2). Re-verify when Cloudflare changes them (R3).
const REQUESTS_PER_DAY: u64 = 100_000;
const D1_ROWS_WRITTEN_PER_DAY: u64 = 100_000;
const D1_ROWS_READ_PER_DAY: u64 = 5_000_000;
const DO_ROWS_WRITTEN_PER_DAY: u64 = 100_000;
const DO_ROWS_READ_PER_DAY: u64 = 5_000_000;

#[derive(Serialize)]
struct Metric {
    key: &'static str,
    label: &'static str,
    used: Option<u64>,
    limit: u64,
    /// "day" (resets at 00:00 UTC) or "total".
    period: &'static str,
    unit: &'static str,
    source: &'static str,
    error: Option<String>,
}

/// UTC calendar date for a Unix time in ms, as YYYY-MM-DD.
pub fn utc_date(ms: u64) -> String {
    // Howard Hinnant's civil_from_days.
    let z = (ms / 86_400_000) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

struct Cf {
    account: String,
    token: String,
}

impl Cf {
    fn from_env(env: &Env) -> Option<Self> {
        let account = env.var("CF_ACCOUNT_ID").ok()?.to_string();
        let token = env.secret("CF_API_TOKEN").ok()?.to_string();
        (!account.is_empty() && !token.is_empty()).then_some(Self { account, token })
    }

    /// Run one dataset query; `pick` reads the number out of the account node.
    async fn query(&self, dataset: &str, vars: Value, pick: impl Fn(&Value) -> Option<u64>) -> Result<u64, String> {
        let query = format!("query($account: String!, $date: Date!, $since: Time!) {{ viewer {{ accounts(filter: {{accountTag: $account}}) {{ {dataset} }} }} }}");
        let body = json!({ "query": query, "variables": vars });
        let headers = Headers::new();
        headers.set("Authorization", &format!("Bearer {}", self.token)).map_err(|e| e.to_string())?;
        headers.set("Content-Type", "application/json").map_err(|e| e.to_string())?;
        let mut init = RequestInit::new();
        init.with_method(Method::Post).with_headers(headers).with_body(Some(JsValue::from_str(&body.to_string())));
        let req = Request::new_with_init(GRAPHQL, &init).map_err(|e| e.to_string())?;
        let mut resp = Fetch::Request(req).send().await.map_err(|e| e.to_string())?;
        let out: Value = resp.json().await.map_err(|e| e.to_string())?;
        if let Some(err) = out["errors"].as_array().and_then(|e| e.first()) {
            return Err(err["message"].as_str().unwrap_or("query failed").to_string());
        }
        let account = &out["data"]["viewer"]["accounts"][0];
        Ok(pick(account).unwrap_or(0))
    }
}

fn sum_field(account: &Value, group: &str, field: &str) -> Option<u64> {
    Some(account[group].as_array()?.iter().filter_map(|g| g["sum"][field].as_u64()).sum())
}

/// GET /api/admin/quota
pub async fn quota(req: &Request, env: &Env) -> Result<Response, ApiError> {
    require_admin(req, env).await?;
    let now = now_ms();
    let date = utc_date(now);
    let since = format!("{date}T00:00:00Z");
    let r2_local = storage_used(&d1(env)?).await?;

    let metric =
        |key, label, limit, period, unit| Metric { key, label, used: None, limit, period, unit, source: "cloudflare", error: None };
    let mut metrics = vec![
        metric("requests", "Worker requests today", REQUESTS_PER_DAY, "day", "requests"),
        metric("d1_rows_written", "D1 rows written today", D1_ROWS_WRITTEN_PER_DAY, "day", "rows"),
        metric("d1_rows_read", "D1 rows read today", D1_ROWS_READ_PER_DAY, "day", "rows"),
        metric("do_rows_written", "Durable Object rows written today", DO_ROWS_WRITTEN_PER_DAY, "day", "rows"),
        metric("do_rows_read", "Durable Object rows read today", DO_ROWS_READ_PER_DAY, "day", "rows"),
        Metric {
            key: "r2_storage",
            label: "Image storage (R2)",
            used: Some(r2_local),
            limit: STORAGE_CAP_BYTES,
            period: "total",
            unit: "bytes",
            source: "local",
            error: None,
        },
    ];

    let cf = Cf::from_env(env);
    if let Some(cf) = &cf {
        let vars = json!({ "account": cf.account, "date": date, "since": since });
        let day = "limit: 1000, filter: {date_geq: $date}";
        let results = [
            cf.query(&format!("g: workersInvocationsAdaptive({day}) {{ sum {{ requests }} }}"), vars.clone(), |a| {
                sum_field(a, "g", "requests")
            })
            .await,
            cf.query(&format!("g: d1AnalyticsAdaptiveGroups({day}) {{ sum {{ rowsWritten }} }}"), vars.clone(), |a| {
                sum_field(a, "g", "rowsWritten")
            })
            .await,
            cf.query(&format!("g: d1AnalyticsAdaptiveGroups({day}) {{ sum {{ rowsRead }} }}"), vars.clone(), |a| {
                sum_field(a, "g", "rowsRead")
            })
            .await,
            cf.query(&format!("g: durableObjectsPeriodicGroups({day}) {{ sum {{ rowsWritten }} }}"), vars.clone(), |a| {
                sum_field(a, "g", "rowsWritten")
            })
            .await,
            cf.query(&format!("g: durableObjectsPeriodicGroups({day}) {{ sum {{ rowsRead }} }}"), vars.clone(), |a| {
                sum_field(a, "g", "rowsRead")
            })
            .await,
        ];
        for (m, r) in metrics.iter_mut().zip(results) {
            match r {
                Ok(v) => m.used = Some(v),
                Err(e) => m.error = Some(e),
            }
        }
        let r2 = cf
            .query(
                "g: r2StorageAdaptiveGroups(limit: 1, filter: {datetime_geq: $since}, orderBy: [datetime_DESC]) { max { payloadSize metadataSize } }",
                vars,
                |a| {
                    let g = a["g"].as_array()?.first()?;
                    Some(g["max"]["payloadSize"].as_u64()? + g["max"]["metadataSize"].as_u64().unwrap_or(0))
                },
            )
            .await;
        if let (Ok(v), Some(m)) = (r2, metrics.last_mut()) {
            if v > 0 {
                m.used = Some(v);
                m.source = "cloudflare";
            }
        }
    }
    http::json(&json!({ "date": date, "configured": cf.is_some(), "metrics": metrics }))
}

#[cfg(test)]
mod tests {
    use super::utc_date;

    #[test]
    fn plat_05_utc_dates() {
        assert_eq!(utc_date(0), "1970-01-01");
        assert_eq!(utc_date(951_782_400_000), "2000-02-29");
        assert_eq!(utc_date(1_792_627_200_000), "2026-10-22");
    }
}
