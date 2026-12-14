//! Runs API (RUN-01..08). The run's Durable Object holds the event log; this module does auth,
//! creation, the D1 list index and forwarding.

use crate::acl::{self, require, Kind};
use crate::auth::require_user;
use crate::db::{all, d1, first, n, s, stmt, User};
use crate::http::{self, ApiError};
use crate::revisions;
use crate::util::{new_id, now_ms};
use procedures_core::access::Role;
use procedures_core::event::{EventBody, EventDraft};
use procedures_core::ids::parse_v7;
use procedures_core::run::{Decision, IngestContext};
use procedures_core::sort::{serial_cmp, RunSort, Serial};
use serde::{Deserialize, Serialize};
use worker::wasm_bindgen::JsValue;
use worker::{D1Database, Env, Headers, Method, Request, RequestInit, Response, Stub};

fn stub(env: &Env, run_id: &str) -> Result<Stub, ApiError> {
    Ok(env.durable_object("RUNS")?.id_from_name(run_id)?.get_stub()?)
}

async fn call(
    env: &Env,
    run_id: &str,
    method: Method,
    path: &str,
    user: &User,
    role: Option<Role>,
    body: Option<String>,
) -> Result<Response, ApiError> {
    let headers = Headers::new();
    headers.set("X-Session-User", &user.id)?;
    headers.set("X-Session-Name", &user.display_name)?;
    headers.set("X-Session-Role", role.map_or("", |r| r.as_str()))?;
    headers.set("Content-Type", "application/json")?;
    let mut init = RequestInit::new();
    init.with_method(method).with_headers(headers).with_body(body.map(|b| JsValue::from_str(&b)));
    let req = Request::new_with_init(&format!("https://run{path}"), &init)?;
    Ok(stub(env, run_id)?.fetch_with_request(req).await?)
}

/// Pass a Durable Object's JSON response straight through.
async fn relay(mut resp: Response) -> Result<Response, ApiError> {
    let status = resp.status_code();
    let text = resp.text().await?;
    if status == 403 {
        return Err(ApiError::no_access());
    }
    let headers = Headers::new();
    headers.set("Content-Type", "application/json")?;
    Ok(Response::ok(text)?.with_status(status).with_headers(headers))
}

#[derive(Debug, Deserialize, Serialize)]
pub struct RunRow {
    id: String,
    procedure_id: String,
    revision_id: String,
    letter: String,
    procedure_title: String,
    name: String,
    /// RUN-03a: 1, 2, 3… within the procedure.
    number: Option<f64>,
    state: String,
    #[serde(deserialize_with = "crate::db::int_bool")]
    inactive: bool,
    created_by: String,
    creator_name: String,
    created_ms: f64,
    deadline_ms: Option<f64>,
    deadline_tz: Option<String>,
    completed_ms: Option<f64>,
    progress_total: f64,
    progress_completed: f64,
    progress_skipped: f64,
    issue_count: f64,
    updated_ms: f64,
    /// The numbers reserved when the run started (JSON); `get` sends it parsed.
    #[serde(skip_serializing)]
    reserved: Option<String>,
    /// RUN-24: the category it's filed under (its procedure's when it started), if any.
    category_id: Option<String>,
    /// PROC-04: its procedure's number (`P00001`); the run is `P00001A RN3` (RUN-03b).
    procedure_code: Option<String>,
}

/// Runs a serial-ordered list reads before sorting them here (the newest this many).
const SERIAL_READ_LIMIT: usize = 2_000;

/// UI-08: finish a run list's query with `?sort=` (default: what I worked on last) and run it.
/// The serial order is natural, so it is sorted here over the newest matches.
async fn sorted_runs(
    db: &D1Database,
    mut sql: String,
    mut args: Vec<JsValue>,
    sort: Option<&str>,
    me: &str,
    limit: usize,
) -> Result<Vec<RunRow>, ApiError> {
    let sort = sort.and_then(RunSort::parse).unwrap_or_default();
    if sort.needs_me() {
        args.push(s(me));
    }
    match sort.sql(args.len()) {
        Some(order) => {
            sql += &format!(" ORDER BY {order} LIMIT {limit}");
            all(db, &sql, &args).await
        }
        None => {
            sql += &format!(" ORDER BY r.created_ms DESC LIMIT {SERIAL_READ_LIMIT}");
            let mut rows: Vec<RunRow> = all(db, &sql, &args).await?;
            let key = |r: &RunRow| (r.procedure_title.clone(), r.letter.clone(), r.number.map(|x| x as u64));
            rows.sort_by(|a, b| {
                let (x, y) = (key(a), key(b));
                serial_cmp(&Serial { title: &x.0, letter: &x.1, number: x.2 }, &Serial { title: &y.0, letter: &y.1, number: y.2 })
                    .then_with(|| b.created_ms.total_cmp(&a.created_ms))
            });
            rows.truncate(limit);
            Ok(rows)
        }
    }
}

const RUN_COLS: &str =
    "SELECT r.id, r.procedure_id, r.revision_id, v.letter, p.title AS procedure_title, r.name, r.number, r.state, r.inactive,
       r.created_by, u.display_name AS creator_name, r.created_ms, r.deadline_ms, r.deadline_tz, r.completed_ms,
       r.progress_total, r.progress_completed, r.progress_skipped, r.issue_count, r.updated_ms, r.reserved, r.category_id, p.code AS procedure_code
     FROM runs r JOIN revisions v ON v.id = r.revision_id JOIN procedures p ON p.id = r.procedure_id JOIN users u ON u.id = r.created_by";

async fn run_row(db: &D1Database, id: &str) -> Result<Option<RunRow>, ApiError> {
    first(db, &format!("{RUN_COLS} WHERE r.id = ?1"), &[s(id)]).await
}

/// The procedure a run belongs to, if `user` has at least `min` on it.
pub(crate) async fn procedure_of(db: &D1Database, user: &User, id: &str, min: Role) -> Result<String, ApiError> {
    Ok(require_run(db, user, id, min).await?.0.procedure_id)
}

/// The run's procedure-level role, or `no_access` (runs share their procedure's access).
async fn require_run(db: &D1Database, user: &User, id: &str, min: Role) -> Result<(RunRow, Role), ApiError> {
    let row = run_row(db, id).await?.ok_or_else(ApiError::no_access)?;
    let access = require(db, user, Kind::Procedure, &row.procedure_id, min).await?;
    Ok((row, access.role))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateRun {
    /// The client-generated `run.created` event; its `run_id` is the new run's id (OFF-04).
    event: EventDraft,
}

/// POST /api/runs — RUN-01..03. Only from an active locked revision; idempotent on retry.
pub async fn create(req: Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: CreateRun = http::read_json(req).await?;
    let EventBody::RunCreated { revision_id, assignees, .. } = &body.event.body else {
        return Err(ApiError::bad_request("expected a run.created event"));
    };
    let run_id = body.event.run_id.clone();
    if parse_v7(&run_id).is_none() {
        return Err(ApiError::bad_request("run id must be a UUIDv7"));
    }
    let db = d1(env)?;
    let rev = revisions::load(&db, revision_id).await?.ok_or_else(ApiError::no_access)?;
    let access = require(&db, &user, Kind::Procedure, &rev.procedure_id, Role::Editor).await?;
    if !rev.is_locked() {
        return Err(ApiError::new(409, "runs can only be started from a locked revision"));
    }
    if rev.inactive {
        return Err(ApiError::new(409, "this revision is inactive"));
    }
    if let Some(existing) = run_row(&db, &run_id).await? {
        if existing.procedure_id != rev.procedure_id {
            return Err(ApiError::new(409, "run id already used"));
        }
    }
    for a in assignees {
        if !crate::acl::in_workspace_of(&db, &rev.procedure_id, a).await? {
            return Err(ApiError::bad_request("assignees must be members of this procedure's workspace"));
        }
    }
    let content = revisions::content_of(env, &rev).await?;
    let hash = rev.content_hash.clone().unwrap_or_default();

    // Validate with the same rules the run's Durable Object applies, so the list row is only
    // created for a run that will exist.
    let ctx = IngestContext {
        role: Some(access.role),
        run_id: &run_id,
        revision_id: &rev.id,
        content_hash: &hash,
        revision_inactive: rev.inactive,
        server_ms: now_ms(),
        device_connect_wall_ms: None,
        trusted_completion: false,
    };
    let name = match procedures_core::run::ingest(&content, &[], body.event.clone(), &ctx) {
        Decision::Accept { draft: EventDraft { body: EventBody::RunCreated { name, .. }, .. }, .. } => name,
        Decision::Reject { reason, .. } | Decision::Invalid(reason) => return Err(ApiError::bad_request(reason)),
        _ => return Err(ApiError::bad_request("run could not be created")),
    };
    let now = now_ms();
    db.batch(vec![stmt(
        &db,
        // RUN-03a: the next number in this procedure, assigned in the same statement so two runs
        // created at once can't get the same one (and a retried create keeps its number).
        // RUN-24: filed where its procedure is.
        "INSERT OR IGNORE INTO runs (id, procedure_id, revision_id, content_hash, name, state, created_by, created_ms, updated_ms, number, comments_indexed, category_id)
         VALUES (?1, ?2, ?3, ?4, ?5, 'open', ?6, ?7, ?7, (SELECT COALESCE(MAX(number), 0) + 1 FROM runs WHERE procedure_id = ?2), 1,
                 (SELECT category_id FROM procedures WHERE id = ?2))",
        &[s(&run_id), s(&rev.procedure_id), s(&rev.id), s(&hash), s(&name), s(&user.id), n(now)],
    )?, crate::db::touched(&db, "run", &run_id, &user.id, now)?])
    .await?;

    let payload = serde_json::json!({
        "meta": { "run_id": run_id, "procedure_id": rev.procedure_id, "revision_id": rev.id, "content_hash": hash },
        "content": content,
        "revision_inactive": rev.inactive,
        "event": body.event,
    });
    let mut resp = call(env, &run_id, Method::Post, "/create", &user, Some(access.role), Some(payload.to_string())).await?;
    #[derive(Deserialize, Serialize)]
    struct Res {
        id: String,
        status: String,
        reason: Option<String>,
    }
    #[derive(Deserialize)]
    struct Out {
        results: Vec<Res>,
    }
    let out: Out = resp.json().await?;
    let result = out.results.into_iter().next().ok_or_else(|| ApiError::new(500, "no result"))?;
    if result.status != "accepted" && result.status != "duplicate" {
        return Err(ApiError::bad_request(result.reason.unwrap_or_else(|| "run could not be created".into())));
    }
    reserve_numbers(env, &db, &user, &run_id, &rev.procedure_id, &content).await;
    Ok(http::json(&serde_json::json!({ "id": run_id }))?.with_status(201))
}

/// A run that makes serial or lot parts gets their numbers now, so a step can say to write them
/// on the part. Best effort: without them, completing the run still numbers what it made.
/// The workspace keeps the reservation; the run row keeps a copy for the run page. Asking again
/// returns the same numbers.
async fn reserve_numbers(
    env: &Env,
    db: &D1Database,
    user: &User,
    run_id: &str,
    procedure_id: &str,
    content: &procedures_core::revision::RevisionContent,
) -> Option<serde_json::Value> {
    let make = content.make.as_ref().filter(|m| !m.outputs.is_empty())?;
    let (ws, _) = crate::inventory::procedure_workspace(db, procedure_id).await.ok()?;
    if ws.is_empty() {
        return None;
    }
    let body = serde_json::json!({ "run_id": run_id, "spec": make });
    let Ok((200, v)) = crate::inventory::internal(env, &ws, user, "reserve", body).await else { return None };
    let outputs = v["outputs"].clone();
    if let Ok(st) = stmt(db, "UPDATE runs SET reserved = ?2 WHERE id = ?1", &[s(run_id), s(&outputs.to_string())]) {
        let _ = db.batch(vec![st]).await;
    }
    Some(outputs)
}

/// GET /api/runs/{id}/make — MAKE-06/07: the build check and pick panel for a run that makes
/// or uses parts.
pub async fn make(req: &Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let (row, role) = require_run(&db, &user, id, Role::Viewer).await?;
    let (ws, _) = crate::inventory::procedure_workspace(&db, &row.procedure_id).await?;
    let headers = Headers::new();
    headers.set("X-Session-User", &user.id)?;
    headers.set("X-Session-Name", &user.display_name)?;
    headers.set("X-Session-Role", role.as_str())?;
    headers.set("X-Workspace-Id", &ws)?;
    let mut init = RequestInit::new();
    init.with_method(Method::Get).with_headers(headers);
    // MAKE-07: `?made=2,1` plans what was used for what was made.
    let made: String = req
        .url()?
        .query_pairs()
        .find(|(k, _)| k == "made")
        .map(|(_, v)| v.chars().filter(|c| c.is_ascii_digit() || *c == '.' || *c == ',').take(400).collect())
        .unwrap_or_default();
    let url = if made.is_empty() { "https://run/make".to_string() } else { format!("https://run/make?made={made}") };
    relay(stub(env, id)?.fetch_with_request(Request::new_with_init(&url, &init)?).await?).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Take {
    take_id: String,
    inputs: serde_json::Value,
}

/// POST /api/runs/{id}/take — MAKE-12: pick and cut a run's stock before it's done.
pub async fn take(req: Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: Take = http::read_json(req).await?;
    let db = d1(env)?;
    let (row, role) = require_run(&db, &user, id, Role::Editor).await?;
    let (ws, title) = crate::inventory::procedure_workspace(&db, &row.procedure_id).await?;
    let payload = serde_json::json!({ "take_id": body.take_id, "workspace_id": ws, "title": title, "inputs": body.inputs });
    forward(env, id, &user, role, "take", &payload).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cancel {
    event: EventDraft,
    #[serde(default)]
    lines: serde_json::Value,
}

/// POST /api/runs/{id}/cancel — MAKE-13: give a run's stock back (or scrap it) and cancel it.
pub async fn cancel(req: Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: Cancel = http::read_json(req).await?;
    let db = d1(env)?;
    let (row, role) = require_run(&db, &user, id, Role::Editor).await?;
    if body.event.run_id != id {
        return Err(ApiError::bad_request("event is for another run"));
    }
    let (ws, title) = crate::inventory::procedure_workspace(&db, &row.procedure_id).await?;
    let payload = serde_json::json!({ "event": body.event, "workspace_id": ws, "title": title, "lines": body.lines });
    forward(env, id, &user, role, "cancel", &payload).await
}

async fn forward(env: &Env, id: &str, user: &User, role: Role, route: &str, payload: &serde_json::Value) -> Result<Response, ApiError> {
    let headers = Headers::new();
    headers.set("X-Session-User", &user.id)?;
    headers.set("X-Session-Name", &user.display_name)?;
    headers.set("X-Session-Role", role.as_str())?;
    headers.set("Content-Type", "application/json")?;
    let mut init = RequestInit::new();
    init.with_method(Method::Post).with_headers(headers).with_body(Some(JsValue::from_str(&payload.to_string())));
    relay(stub(env, id)?.fetch_with_request(Request::new_with_init(&format!("https://run/{route}"), &init)?).await?).await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Complete {
    event: EventDraft,
    #[serde(default)]
    completion: Option<serde_json::Value>,
}

/// POST /api/runs/{id}/complete — MAKE-07/08: completing a run is online-only; for runs that
/// make or use parts the stock posting and the completion succeed together or not at all.
pub async fn complete(req: Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let fail_hook = req.headers().get("X-Test-Fail-After-Post")?.unwrap_or_default();
    let body: Complete = http::read_json(req).await?;
    let db = d1(env)?;
    let (row, role) = require_run(&db, &user, id, Role::Editor).await?;
    if body.event.run_id != id {
        return Err(ApiError::bad_request("event is for another run"));
    }
    let (ws, title) = crate::inventory::procedure_workspace(&db, &row.procedure_id).await?;
    let payload = serde_json::json!({ "event": body.event, "workspace_id": ws, "title": title, "completion": body.completion });
    let headers = Headers::new();
    headers.set("X-Session-User", &user.id)?;
    headers.set("X-Session-Name", &user.display_name)?;
    headers.set("X-Session-Role", role.as_str())?;
    headers.set("Content-Type", "application/json")?;
    if fail_hook == "1" {
        headers.set("X-Test-Fail-After-Post", "1")?;
    }
    let mut init = RequestInit::new();
    init.with_method(Method::Post).with_headers(headers).with_body(Some(JsValue::from_str(&payload.to_string())));
    let mut resp = stub(env, id)?.fetch_with_request(Request::new_with_init("https://run/complete", &init)?).await?;
    let status = resp.status_code();
    let text = resp.text().await?;
    // TRC-08: a refused completion (short stock, wrong picks) is audited.
    let refused = status >= 400
        || serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .is_some_and(|v| v["results"][0]["status"].as_str().is_some_and(|s| s == "rejected" || s == "invalid"));
    if refused && status != 403 {
        let reason = serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .and_then(|v| v["error"].as_str().or(v["results"][0]["reason"].as_str()).map(String::from));
        crate::db::audit(
            &db,
            now_ms(),
            Some(&user.id),
            "run.completion_refused",
            "run",
            id,
            Some(&row.procedure_id),
            serde_json::json!({ "status": status, "reason": reason }),
        )?
        .run()
        .await?;
    }
    let headers = Headers::new();
    headers.set("Content-Type", "application/json")?;
    if status == 403 {
        return Err(ApiError::no_access());
    }
    Ok(Response::ok(text)?.with_status(status).with_headers(headers))
}

/// GET /api/runs/{id} — the run with its frozen content and derived state (RUN-02).
pub async fn get(req: &Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let (row, role) = require_run(&db, &user, id, Role::Viewer).await?;
    let mut resp = call(env, id, Method::Get, "/state", &user, Some(role), None).await?;
    let mut state: serde_json::Value = resp.json().await?;
    let mut ids: Vec<String> = vec![row.created_by.clone()];
    collect_user_ids(&state["run"]["state"], &mut ids);
    state["people"] = people(&db, ids).await?;
    state["role"] = serde_json::json!(role);
    let mut reserved = row.reserved.as_deref().and_then(|r| serde_json::from_str(r).ok());
    // An open run without its copy (the save failed, or it started before runs got numbers at
    // the start) asks the workspace again; the answer is the same every time.
    if reserved.is_none() && row.state == "open" {
        if let Ok(content) = serde_json::from_value::<procedures_core::revision::RevisionContent>(state["run"]["content"].clone()) {
            reserved = reserve_numbers(env, &db, &user, id, &row.procedure_id, &content).await;
        }
    }
    state["reserved"] = reserved.unwrap_or(serde_json::Value::Null);
    state["summary"] = serde_json::to_value(&row).map_err(|e| ApiError::new(500, e.to_string()))?;
    http::json(&state)
}

/// User ids referenced anywhere in run state: `by` fields and assignees.
fn collect_user_ids(v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::Object(map) => {
            for (k, val) in map {
                match (k.as_str(), val) {
                    ("by" | "actor_user_id", serde_json::Value::String(s)) => out.push(s.clone()),
                    ("assignees", serde_json::Value::Array(a)) => out.extend(a.iter().filter_map(|x| x.as_str().map(String::from))),
                    _ => collect_user_ids(val, out),
                }
            }
        }
        serde_json::Value::Array(items) => items.iter().for_each(|x| collect_user_ids(x, out)),
        _ => {}
    }
}

/// `{ id: display_name }` for the given users, so clients can show names (RUN-14, HIST-01).
async fn people(db: &D1Database, mut ids: Vec<String>) -> Result<serde_json::Value, ApiError> {
    ids.sort();
    ids.dedup();
    ids.truncate(500);
    let mut out = serde_json::Map::new();
    for chunk in ids.chunks(90) {
        #[derive(Deserialize)]
        struct P {
            id: String,
            display_name: String,
        }
        let args: Vec<JsValue> = chunk.iter().map(|i| s(i)).collect();
        let rows: Vec<P> =
            all(db, &format!("SELECT id, display_name FROM users WHERE id IN ({})", crate::db::placeholders(1, chunk.len())), &args)
                .await?;
        for p in rows {
            out.insert(p.id, serde_json::Value::String(p.display_name));
        }
    }
    Ok(serde_json::Value::Object(out))
}

/// GET /api/runs/{id}/events — HIST-01/03.
pub async fn events(req: &Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let (_, role) = require_run(&db, &user, id, Role::Viewer).await?;
    let mut resp = call(env, id, Method::Get, "/events", &user, Some(role), None).await?;
    if resp.status_code() != 200 {
        return relay(resp).await;
    }
    let mut history: serde_json::Value = resp.json().await?;
    let mut ids = Vec::new();
    collect_user_ids(&history["events"], &mut ids);
    history["people"] = people(&db, ids).await?;
    http::json(&history)
}

/// POST /api/runs/{id}/events — batch submission (offline sync, and a fallback to the socket).
pub async fn submit(mut req: Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let db = d1(env)?;
    let (_, role) = require_run(&db, &user, id, Role::Viewer).await?;
    let body = req.text().await?;
    if body.len() > http::MAX_JSON_BODY {
        return Err(ApiError::new(413, "request body too large"));
    }
    relay(call(env, id, Method::Post, "/events", &user, Some(role), Some(body)).await?).await
}

/// GET /api/runs/{id}/ws — live run (RUN-09).
pub async fn socket(req: Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    http::require_same_origin(&req, env)?;
    if req.headers().get("Upgrade")?.as_deref() != Some("websocket") {
        return Err(ApiError::bad_request("expected a WebSocket upgrade"));
    }
    let user = require_user(&req, env).await?;
    let db = d1(env)?;
    let (_, role) = require_run(&db, &user, id, Role::Viewer).await?;
    let wall = req.url()?.query_pairs().find(|(k, _)| k == "wall_ms").map(|(_, v)| v.to_string()).unwrap_or_default();
    let headers = Headers::new();
    headers.set("Upgrade", "websocket")?;
    headers.set("X-Session-User", &user.id)?;
    headers.set("X-Session-Name", &user.display_name)?;
    headers.set("X-Session-Role", role.as_str())?;
    headers.set("X-Session-Key", &new_id()?)?;
    headers.set("X-Device-Wall-Ms", &wall)?;
    let mut init = RequestInit::new();
    init.with_method(Method::Get).with_headers(headers);
    Ok(stub(env, id)?.fetch_with_request(Request::new_with_init("https://run/ws", &init)?).await?)
}

/// GET /api/procedures/{id}/runs?revision=&state=&assignee=&issues=1&show_inactive=1&sort= — RUN-08,
/// UI-08.
pub async fn list(req: &Request, env: &Env, procedure_id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    require(&db, &user, Kind::Procedure, procedure_id, Role::Viewer).await?;
    let url = req.url()?;
    let q = |k: &str| url.query_pairs().find(|(name, _)| name == k).map(|(_, v)| v.to_string()).filter(|v| !v.is_empty());
    let mut sql = format!("{RUN_COLS} WHERE r.procedure_id = ?1");
    let mut args = vec![s(procedure_id)];
    if let Some(letter) = q("revision") {
        args.push(s(&letter));
        sql += &format!(" AND v.letter = ?{}", args.len());
    }
    if let Some(state) = q("state").filter(|s| s == "open" || s == "completed") {
        args.push(s(&state));
        sql += &format!(" AND r.state = ?{}", args.len());
    }
    if let Some(assignee) = q("assignee") {
        args.push(s(&assignee));
        sql += &format!(" AND EXISTS (SELECT 1 FROM run_assignees a WHERE a.run_id = r.id AND a.user_id = ?{})", args.len());
    }
    if q("issues").as_deref() == Some("1") {
        sql += " AND r.issue_count > 0";
    }
    if q("show_inactive").as_deref() != Some("1") {
        sql += " AND r.inactive = 0";
    }
    let rows = sorted_runs(&db, sql, args, q("sort").as_deref(), &user.id, 200).await?;
    http::json(&rows)
}

/// Runs whose comments a request copies into the index at most (each is a subrequest).
const INDEX_PER_REQUEST: usize = 25;

/// GET /api/procedures/{id}/run-comments — every visible comment from this procedure's runs, by
/// step, newest first: the editor shows them under the same step in the next revision. Runs from
/// before the index (migration 0008) are copied in here, a few per request; `incomplete` says
/// there are more to copy.
pub async fn past_comments(req: &Request, env: &Env, procedure_id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let access = require(&db, &user, Kind::Procedure, procedure_id, Role::Viewer).await?;
    #[derive(Deserialize)]
    struct Id {
        id: String,
    }
    let todo: Vec<Id> = all(
        &db,
        "SELECT id FROM runs WHERE procedure_id = ?1 AND comments_indexed = 0 ORDER BY created_ms DESC LIMIT ?2",
        &[s(procedure_id), n(INDEX_PER_REQUEST as u64 + 1)],
    )
    .await?;
    let incomplete = todo.len() > INDEX_PER_REQUEST;
    for r in todo.iter().take(INDEX_PER_REQUEST) {
        let resp = call(env, &r.id, Method::Post, "/index-comments", &user, Some(access.role), None).await?;
        // A run whose Durable Object never started has no comments.
        if resp.status_code() == 403 {
            db.batch(vec![stmt(&db, "UPDATE runs SET comments_indexed = 1 WHERE id = ?1", &[s(&r.id)])?]).await?;
        }
    }
    #[derive(Deserialize)]
    struct Row {
        id: String,
        run_id: String,
        node_id: String,
        by_user: String,
        by_name: Option<String>,
        text: String,
        #[serde(deserialize_with = "crate::db::int_bool")]
        edited: bool,
        images: String,
        created_ms: f64,
        run_name: String,
        run_number: Option<f64>,
        letter: String,
        #[serde(deserialize_with = "crate::db::int_bool")]
        run_completed: bool,
    }
    let rows: Vec<Row> = all(
        &db,
        "SELECT c.id, c.run_id, c.node_id, c.by_user, u.display_name AS by_name, c.text, c.edited, c.images, c.created_ms,
                r.name AS run_name, r.number AS run_number, v.letter, r.state = 'completed' AS run_completed
         FROM run_comments c JOIN runs r ON r.id = c.run_id JOIN revisions v ON v.id = r.revision_id
         LEFT JOIN users u ON u.id = c.by_user
         WHERE c.procedure_id = ?1 AND c.hidden = 0 AND r.inactive = 0
         ORDER BY c.created_ms DESC LIMIT 2000",
        &[s(procedure_id)],
    )
    .await?;
    let comments: Vec<serde_json::Value> = rows
        .into_iter()
        .map(|r| {
            serde_json::json!({
                "id": r.id,
                "run_id": r.run_id,
                "node_id": r.node_id,
                "by": r.by_user,
                "by_name": r.by_name,
                "text": r.text,
                "edited": r.edited,
                "images": serde_json::from_str::<serde_json::Value>(&r.images).unwrap_or_else(|_| serde_json::json!([])),
                "created_ms": r.created_ms as u64,
                "run_name": r.run_name,
                "run_number": r.run_number.map(|x| x as u64),
                "letter": r.letter,
                "run_completed": r.run_completed,
            })
        })
        .collect();
    http::json(&serde_json::json!({ "comments": comments, "incomplete": incomplete }))
}

/// GET /api/assigned — RUN-04: open runs assigned to me that I can open.
/// GET /api/workspaces/{id}/runs?state=open|completed|all&assignee=me|none|{user}&overdue=1&issues=1
/// &procedure={id}&q=&category=&sort= — the Runs view (docs/ui-flows/runs/check-on-the-teams-runs.md). Members
/// see every run in the workspace (WS-04). In the order asked for (UI-08); at most 200.
pub async fn workspace_runs(req: &Request, env: &Env, ws_id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    acl::require_ws(&db, &user, ws_id, procedures_core::workspace::WsRole::Viewer).await?;
    // PROC-04, RUN-03b: best effort, so the runs show their numbers.
    let _ = crate::library::number_pending(env, &db, &user, ws_id).await;
    let url = req.url()?;
    let q = |k: &str| url.query_pairs().find(|(n, _)| n == k).map(|(_, v)| v.into_owned()).filter(|v| !v.is_empty());
    let mut sql = format!("{RUN_COLS} WHERE p.workspace_id = ?1 AND r.inactive = 0 AND p.inactive = 0");
    let mut args = vec![s(ws_id)];
    match q("state").as_deref() {
        Some("all") => {}
        Some("completed") => sql += " AND r.state = 'completed'",
        _ => sql += " AND r.state = 'open'",
    }
    match q("assignee").as_deref() {
        None => {}
        Some("none") => sql += " AND NOT EXISTS (SELECT 1 FROM run_assignees a WHERE a.run_id = r.id)",
        Some(who) => {
            args.push(s(if who == "me" { &user.id } else { who }));
            sql += &format!(" AND EXISTS (SELECT 1 FROM run_assignees a WHERE a.run_id = r.id AND a.user_id = ?{})", args.len());
        }
    }
    if q("overdue").as_deref() == Some("1") {
        args.push(n(now_ms()));
        sql += &format!(" AND r.state = 'open' AND r.deadline_ms IS NOT NULL AND r.deadline_ms < ?{}", args.len());
    }
    if q("issues").as_deref() == Some("1") {
        sql += " AND r.issue_count > 0";
    }
    if let Some(pid) = q("procedure") {
        args.push(s(&pid));
        sql += &format!(" AND r.procedure_id = ?{}", args.len());
    }
    // UI-07: by serial ("Seal check Rev A Run 3"), the run's own name, or its number (RUN-03b).
    if let Some(text) = q("q").map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
        args.push(s(&crate::library::like_pattern(&text)?));
        let like = serial_like(args.len());
        sql += &match run_number_match(&text, &mut args) {
            Some(num) => format!(" AND ({like} OR {num})"),
            None => format!(" AND {like}"),
        };
    }
    // RUN-24
    sql += &crate::library::CategoryFilter::parse(req)?.sql("r.category_id", &mut args)?;
    let runs = sorted_runs(&db, sql, args, q("sort").as_deref(), &user.id, 200).await?;
    #[derive(Deserialize, Serialize)]
    struct Assignee {
        run_id: String,
        user_id: String,
        display_name: String,
    }
    let ids: std::collections::BTreeSet<&str> = runs.iter().map(|r| r.id.as_str()).collect();
    let assignees: Vec<Assignee> = all(
        &db,
        "SELECT a.run_id, a.user_id, u.display_name FROM run_assignees a
         JOIN runs r ON r.id = a.run_id JOIN procedures p ON p.id = r.procedure_id JOIN users u ON u.id = a.user_id
         WHERE p.workspace_id = ?1 AND r.inactive = 0 LIMIT 2000",
        &[s(ws_id)],
    )
    .await?;
    let assignees: Vec<Assignee> = assignees.into_iter().filter(|a| ids.contains(a.run_id.as_str())).collect();
    http::json(&serde_json::json!({ "runs": runs, "assignees": assignees }))
}

/// UI-07: a run's serial ("Seal check Rev A Run 3") or own name matches the `LIKE` pattern ?i.
/// RUN-03b: the condition for a search that is a run number (`P00001A RN3`, `P00001 RN3`,
/// `RN3`) or a procedure number (its runs, PROC-04). `None`: the search isn't one.
fn run_number_match(q: &str, args: &mut Vec<JsValue>) -> Option<String> {
    let r = procedures_core::inv::ipn::parse_procedure_ref(q)?;
    let mut all = Vec::new();
    if let Some(cond) = crate::library::procedure_match(&r, args) {
        all.push(cond);
    }
    if let Some(rev) = &r.revision {
        args.push(s(rev));
        all.push(format!("v.letter = ?{}", args.len()));
    }
    if let Some(num) = r.run {
        args.push(n(u64::from(num)));
        all.push(format!("r.number = ?{}", args.len()));
    }
    Some(format!("({})", all.join(" AND ")))
}

fn serial_like(i: usize) -> String {
    format!("(r.name LIKE ?{i} ESCAPE '\\' OR (p.title || ' Rev ' || v.letter || ' Run ' || COALESCE(r.number, '')) LIKE ?{i} ESCAPE '\\')")
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileRun {
    /// The category to file it under; `""` takes it out of its category.
    category_id: String,
}

/// PATCH /api/runs/{id} — RUN-24: file a run under one of its workspace's categories. Filing is
/// how runs are found, not part of the run's record, so a completed run can be filed too. Needs
/// editor on the procedure.
pub async fn file(req: Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: FileRun = http::read_json(req).await?;
    let db = d1(env)?;
    let (row, _) = require_run(&db, &user, id, Role::Editor).await?;
    let (ws, _) = crate::inventory::procedure_workspace(&db, &row.procedure_id).await?;
    let category = crate::library::checked_category(env, &user, &ws, Some(&body.category_id)).await?;
    if category != row.category_id {
        let now = now_ms();
        db.batch(vec![
            stmt(&db, "UPDATE runs SET category_id = ?2 WHERE id = ?1", &[s(id), crate::db::opt(category.as_deref())])?,
            crate::db::audit(
                &db,
                now,
                Some(&user.id),
                "run.filed",
                "run",
                id,
                Some(&row.procedure_id),
                serde_json::json!({ "from": row.category_id, "to": category }),
            )?,
        ])
        .await?;
    }
    http::json(&serde_json::json!({ "ok": true, "category_id": category }))
}

/// GET /api/runs/search?q= — UI-07: runs I can see whose serial ("Seal check Rev A Run 3") or own
/// name contains the text. Newest first, at most 20.
pub async fn search(req: &Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let url = req.url()?;
    let q = url.query_pairs().find(|(k, _)| k == "q").map(|(_, v)| v.trim().to_string()).unwrap_or_default();
    if q.is_empty() {
        return http::json(&Vec::<RunRow>::new());
    }
    let like = crate::library::like_pattern(&q)?;
    let db = d1(env)?;
    let mut args = vec![s(&like)];
    let matches = match run_number_match(&q, &mut args) {
        Some(num) => format!("({} OR {num})", serial_like(1)),
        None => serial_like(1),
    };
    let rows: Vec<RunRow> =
        all(&db, &format!("{RUN_COLS} WHERE r.inactive = 0 AND p.inactive = 0 AND {matches} ORDER BY r.created_ms DESC LIMIT 200"), &args)
            .await?;
    // Access is per procedure: check each once.
    let mut seen: std::collections::BTreeMap<String, bool> = std::collections::BTreeMap::new();
    let mut visible = Vec::new();
    for r in rows {
        let ok = match seen.get(&r.procedure_id) {
            Some(ok) => *ok,
            None => {
                let ok = acl::resolve(&db, &user, Kind::Procedure, &r.procedure_id).await?.is_some();
                seen.insert(r.procedure_id.clone(), ok);
                ok
            }
        };
        if ok {
            visible.push(r);
            if visible.len() == 20 {
                break;
            }
        }
    }
    http::json(&visible)
}

pub async fn assigned(req: &Request, env: &Env) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let rows: Vec<RunRow> = all(
        &db,
        &format!("{RUN_COLS} WHERE r.inactive = 0 AND r.state = 'open' AND EXISTS (SELECT 1 FROM run_assignees a WHERE a.run_id = r.id AND a.user_id = ?1) ORDER BY COALESCE(r.deadline_ms, 9e15), r.created_ms DESC LIMIT 100"),
        &[s(&user.id)],
    )
    .await?;
    let mut visible = Vec::new();
    for r in rows {
        if acl::resolve(&db, &user, Kind::Procedure, &r.procedure_id).await?.is_some() {
            visible.push(r);
        }
    }
    http::json(&visible)
}
