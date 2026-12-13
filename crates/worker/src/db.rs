//! D1 access helpers.

use crate::http::ApiError;
use serde::Deserialize;
use worker::wasm_bindgen::JsValue;
use worker::{D1Database, D1PreparedStatement, Env};

pub fn d1(env: &Env) -> Result<D1Database, ApiError> {
    Ok(env.d1("DB")?)
}

pub fn s(v: &str) -> JsValue {
    JsValue::from_str(v)
}

pub fn n(v: u64) -> JsValue {
    JsValue::from_f64(v as f64)
}

pub fn opt(v: Option<&str>) -> JsValue {
    v.map_or(JsValue::NULL, JsValue::from_str)
}

pub fn stmt(db: &D1Database, sql: &str, args: &[JsValue]) -> Result<D1PreparedStatement, ApiError> {
    Ok(db.prepare(sql).bind(args)?)
}

/// AUD-01: an audit statement, to be run alone or inside a batch with the change it records.
#[allow(clippy::too_many_arguments)] // one argument per audit_log column
pub fn audit(
    db: &D1Database,
    now_ms: u64,
    actor: Option<&str>,
    action: &str,
    target_type: &str,
    target_id: &str,
    procedure_id: Option<&str>,
    details: serde_json::Value,
) -> Result<D1PreparedStatement, ApiError> {
    stmt(
        db,
        "INSERT INTO audit_log (ts_ms, actor_user_id, action, target_type, target_id, procedure_id, details_json) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        &[n(now_ms), opt(actor), s(action), s(target_type), s(target_id), opt(procedure_id), s(&details.to_string())],
    )
}

/// UI-08: record that `user` edited a procedure or worked on a run (`kind`) at `ms`, for the
/// lists' "by me" orders (migration 0009). Run it in the batch with the change.
pub fn touched(db: &D1Database, kind: &str, id: &str, user: &str, ms: u64) -> Result<D1PreparedStatement, ApiError> {
    stmt(
        db,
        "INSERT INTO edits (kind, id, user_id, ms) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (kind, id, user_id) DO UPDATE SET ms = MAX(ms, excluded.ms)",
        &[s(kind), s(id), s(user), n(ms)],
    )
}

/// SEC-06: fixed-window counter. Returns `false` once `limit` is exceeded in the window.
pub async fn rate_limit(db: &D1Database, key: &str, limit: u64, window_ms: u64, now_ms: u64) -> Result<bool, ApiError> {
    #[derive(Deserialize)]
    struct Row {
        count: f64,
    }
    let row: Option<Row> = stmt(
        db,
        "INSERT INTO rate_limits (key, window_start_ms, count) VALUES (?1, ?2, 1)
         ON CONFLICT(key) DO UPDATE SET
           count = CASE WHEN window_start_ms <= ?2 - ?3 THEN 1 ELSE count + 1 END,
           window_start_ms = CASE WHEN window_start_ms <= ?2 - ?3 THEN ?2 ELSE window_start_ms END
         RETURNING count",
        &[s(key), n(now_ms), n(window_ms)],
    )?
    .first(None)
    .await?;
    Ok(row.is_some_and(|r| r.count as u64 <= limit))
}

#[derive(Debug, Clone, Deserialize, serde::Serialize)]
pub struct User {
    pub id: String,
    pub email: String,
    pub display_name: String,
    pub org_id: Option<String>,
    pub org_name: Option<String>,
    #[serde(deserialize_with = "int_bool")]
    pub is_admin: bool,
}

pub fn int_bool<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    Ok(f64::deserialize(d)? != 0.0)
}

pub const USER_COLUMNS: &str = "u.id, u.email, u.display_name, u.org_id, o.name AS org_name, u.is_admin";

/// Run a query and deserialize every row.
pub async fn all<T: serde::de::DeserializeOwned>(db: &D1Database, sql: &str, args: &[JsValue]) -> Result<Vec<T>, ApiError> {
    Ok(stmt(db, sql, args)?.all().await?.results()?)
}

/// Run a query and deserialize the first row, if any.
pub async fn first<T: serde::de::DeserializeOwned>(db: &D1Database, sql: &str, args: &[JsValue]) -> Result<Option<T>, ApiError> {
    Ok(stmt(db, sql, args)?.first(None).await?)
}

/// `?{start}, ?{start+1}, …` placeholders for an `IN (…)` list of `count` values.
pub fn placeholders(start: usize, count: usize) -> String {
    (start..start + count).map(|i| format!("?{i}")).collect::<Vec<_>>().join(", ")
}
