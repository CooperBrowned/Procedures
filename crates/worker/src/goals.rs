//! SCHED-01..09: goals ("2 × S00012B by 1 March") and their tasks, kept in D1. The plan (BOM,
//! stock, which procedure makes what) comes from the workspace's Durable Object; the dates are
//! worked out here with `procedures_core::inv::schedule`.

use crate::acl::{require_ws, workspace_for};
use crate::auth::require_user;
use crate::db::{all, audit, d1, first, n, opt, s, stmt, User};
use crate::http::{self, ApiError};
use crate::util::{new_id, now_ms};
use procedures_core::inv::ipn::Scheme;
use procedures_core::inv::schedule::{date_of, day_number, schedule, Choice, PlanRow, RowKind};
use procedures_core::workspace::WsRole;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use worker::{D1Database, D1PreparedStatement, Env, Request, Response};

pub const MAX_TITLE_CHARS: usize = 200;

/// Stored JSON (these types always serialize).
fn js<T: Serialize + ?Sized>(v: &T) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GoalAsk {
    part_id: String,
    #[serde(default)]
    revision_id: Option<String>,
    qty: String,
    due: String,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    owner_id: Option<String>,
    #[serde(default = "yes")]
    use_stock: bool,
    #[serde(default)]
    choices: BTreeMap<String, Choice>,
}

#[derive(Deserialize)]
struct Plan {
    revision_id: Option<String>,
    rows: Vec<PlanRow>,
    number_width: u8,
}

/// SCHED-02/03: the workspace works out the rows; the caller schedules them.
/// `ask`: part_id, revision_id, qty, use_stock, choices.
async fn plan(env: &Env, user: &User, ws: &str, ask: Value) -> Result<Plan, ApiError> {
    let body = ask;
    let (status, v) = crate::inventory::internal(env, ws, user, "goal_plan", body).await?;
    if status != 200 {
        let msg = v.get("error").and_then(Value::as_str).unwrap_or("the plan could not be worked out");
        return Err(ApiError::new(if status == 404 { 404 } else { 400 }, msg));
    }
    serde_json::from_value(v).map_err(|e| ApiError::new(500, format!("bad plan: {e}")))
}

fn due_day(due: &str) -> Result<i64, ApiError> {
    day_number(due).ok_or_else(|| ApiError::bad_request("the due date must be a date (YYYY-MM-DD)"))
}

fn title_of(raw: Option<&str>, rows: &[PlanRow], qty: &str) -> Result<String, ApiError> {
    let t = raw.map(str::trim).unwrap_or("");
    if t.chars().count() > MAX_TITLE_CHARS {
        return Err(ApiError::bad_request(format!("a goal's title is at most {MAX_TITLE_CHARS} characters")));
    }
    if !t.is_empty() {
        return Ok(t.to_string());
    }
    let name = rows.first().map_or("", |r| r.name.as_str());
    Ok(format!("{qty} × {name}"))
}

async fn check_member(db: &D1Database, ws: &str, user_id: &str) -> Result<(), ApiError> {
    match workspace_for(db, user_id, ws).await? {
        Some(w) if w.role.is_some() => Ok(()),
        _ => Err(ApiError::bad_request("a goal's owner must be a member of its workspace")),
    }
}

/// SCHED-03: other active goals here that count the same stock on hand.
async fn stock_warnings(db: &D1Database, ws: &str, parts: &[String], not_goal: &str) -> Result<Vec<Value>, ApiError> {
    if parts.is_empty() {
        return Ok(Vec::new());
    }
    #[derive(Deserialize)]
    struct W {
        part_id: String,
        id: String,
        code: String,
        title: String,
    }
    let rows: Vec<W> = all(
        db,
        "SELECT DISTINCT t.part_id, g.id, g.code, g.title FROM goal_tasks t JOIN goals g ON g.id = t.goal_id
         WHERE g.workspace_id = ?1 AND g.state = 'active' AND g.id != ?2 AND t.live = 1 AND t.uses_stock = 1
           AND t.part_id IN (SELECT value FROM json_each(?3)) ORDER BY g.number LIMIT 200",
        &[s(ws), s(not_goal), s(&js(parts))],
    )
    .await?;
    let mut by: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    for w in rows {
        by.entry(w.part_id).or_default().push(json!({ "id": w.id, "code": w.code, "title": w.title }));
    }
    Ok(by.into_iter().map(|(part_id, goals)| json!({ "part_id": part_id, "goals": goals })).collect())
}

fn stock_parts(rows: &[PlanRow]) -> Vec<String> {
    rows.iter().filter(|r| r.in_stock.is_positive()).map(|r| r.part_id.clone()).collect::<BTreeSet<_>>().into_iter().collect()
}

/// POST /api/workspaces/{ws}/goals/plan — SCHED-02..04: the plan a goal would get, saving nothing.
pub async fn preview(req: Request, env: &Env, ws: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: GoalAsk = http::read_json(req).await?;
    let db = d1(env)?;
    require_ws(&db, &user, ws, WsRole::Viewer).await?;
    let due = due_day(&body.due)?;
    let p = plan(env, &user, ws, json!({ "part_id": body.part_id, "revision_id": body.revision_id, "qty": body.qty, "use_stock": body.use_stock, "choices": body.choices })).await?;
    let mut rows = p.rows;
    schedule(&mut rows, due, &BTreeMap::new());
    let warnings = stock_warnings(&db, ws, &stock_parts(&rows), "").await?;
    let title = title_of(body.title.as_deref(), &rows, &body.qty)?;
    http::json(&json!({ "revision_id": p.revision_id, "title": title, "rows": rows.iter().map(row_out).collect::<Vec<_>>(), "warnings": warnings }))
}

/// A plan row with its dates as dates.
fn row_out(r: &PlanRow) -> Value {
    let mut v = serde_json::to_value(r).unwrap_or(Value::Null);
    if let Some(o) = v.as_object_mut() {
        o.insert("start".into(), Value::String(date_of(r.start)));
        o.insert("end".into(), Value::String(date_of(r.end)));
    }
    v
}

#[derive(Deserialize)]
struct GoalRow {
    id: String,
    workspace_id: String,
    code: String,
    part_id: String,
    revision_id: Option<String>,
    qty: String,
    due: String,
    owner_id: Option<String>,
    state: String,
    #[serde(deserialize_with = "crate::db::int_bool")]
    use_stock: bool,
    choices: String,
}

const GOAL_COLS: &str = "SELECT g.id, g.workspace_id, g.code, g.part_id, g.revision_id, g.qty, g.due, g.owner_id, g.state, g.use_stock, g.choices FROM goals g";

async fn load_goal(db: &D1Database, user: &User, id: &str, min: WsRole) -> Result<GoalRow, ApiError> {
    let g: GoalRow = first(db, &format!("{GOAL_COLS} WHERE g.id = ?1"), &[s(id)]).await?.ok_or_else(ApiError::no_access)?;
    require_ws(db, user, &g.workspace_id, min).await?;
    Ok(g)
}

fn must_be_active(g: &GoalRow) -> Result<(), ApiError> {
    if g.state != "active" {
        return Err(ApiError::new(409, format!("{} is {}: reopen it to change its plan", g.code, g.state)));
    }
    Ok(())
}

#[derive(Deserialize)]
struct TaskKeep {
    id: String,
    key: String,
    number: Option<f64>,
    owner_id: Option<String>,
    pinned_end: Option<String>,
    #[serde(deserialize_with = "crate::db::int_bool")]
    live: bool,
}

/// SCHED-02/05/07: store `rows` as the goal's tasks, keeping each existing task (its number,
/// owner, pinned date and order) by its key, retiring the ones the plan no longer has.
async fn store_plan(
    db: &D1Database,
    goal_id: &str,
    owner: Option<&str>,
    due: i64,
    mut rows: Vec<PlanRow>,
    now: u64,
) -> Result<Vec<D1PreparedStatement>, ApiError> {
    let existing: Vec<TaskKeep> =
        all(db, "SELECT id, key, number, owner_id, pinned_end, live FROM goal_tasks WHERE goal_id = ?1", &[s(goal_id)]).await?;
    let by_key: BTreeMap<&str, &TaskKeep> = existing.iter().map(|t| (t.key.as_str(), t)).collect();
    let pins: BTreeMap<String, i64> = existing
        .iter()
        .filter(|t| t.live)
        .filter_map(|t| Some((t.key.clone(), day_number(t.pinned_end.as_deref()?)?)))
        .collect();
    schedule(&mut rows, due, &pins);
    let mut next = existing.iter().filter_map(|t| t.number).fold(0.0_f64, f64::max) as u64 + 1;
    let mut out = Vec::new();
    let keys: BTreeSet<&str> = rows.iter().map(|r| r.key.as_str()).collect();
    for (pos, r) in rows.iter().enumerate() {
        let is_task = r.kind != RowKind::Stock;
        let kind = match r.kind {
            RowKind::Make => "make",
            RowKind::Buy => "buy",
            RowKind::Stock => "stock",
        };
        let procedure = r.maker.as_ref().map(|m| m.procedure_id.as_str());
        let json = js(r);
        let (start, end) = (date_of(r.start), date_of(r.end));
        let uses_stock = u64::from(r.in_stock.is_positive());
        match by_key.get(r.key.as_str()) {
            Some(t) => {
                let number = match (t.number, is_task) {
                    (Some(_), _) | (None, false) => None,
                    (None, true) => {
                        next += 1;
                        Some(next - 1)
                    }
                };
                let owner_now = if is_task && t.owner_id.is_none() { owner } else { None };
                out.push(stmt(
                    db,
                    "UPDATE goal_tasks SET position = ?2, kind = ?3, part_id = ?4, procedure_id = ?5, runs_needed = ?6, start = ?7, end = ?8,
                       uses_stock = ?9, row_json = ?10, live = 1, number = COALESCE(number, ?11), owner_id = COALESCE(owner_id, ?12), updated_ms = ?13
                     WHERE id = ?1",
                    &[
                        s(&t.id),
                        n(pos as u64),
                        s(kind),
                        s(&r.part_id),
                        opt(procedure),
                        n(u64::from(r.runs)),
                        s(&start),
                        s(&end),
                        n(uses_stock),
                        s(&json),
                        number.map_or(worker::wasm_bindgen::JsValue::NULL, n),
                        opt(owner_now),
                        n(now),
                    ],
                )?);
            }
            None => {
                let number = if is_task {
                    next += 1;
                    Some(next - 1)
                } else {
                    None
                };
                out.push(stmt(
                    db,
                    "INSERT INTO goal_tasks (id, goal_id, key, number, position, kind, part_id, procedure_id, runs_needed, start, end, owner_id, uses_stock, row_json, live, updated_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, 1, ?15)",
                    &[
                        s(&new_id()?),
                        s(goal_id),
                        s(&r.key),
                        number.map_or(worker::wasm_bindgen::JsValue::NULL, n),
                        n(pos as u64),
                        s(kind),
                        s(&r.part_id),
                        opt(procedure),
                        n(u64::from(r.runs)),
                        s(&start),
                        s(&end),
                        opt(if is_task { owner } else { None }),
                        n(uses_stock),
                        s(&json),
                        n(now),
                    ],
                )?);
            }
        }
    }
    for t in existing.iter().filter(|t| t.live && !keys.contains(t.key.as_str())) {
        out.push(stmt(db, "UPDATE goal_tasks SET live = 0, updated_ms = ?2 WHERE id = ?1", &[s(&t.id), n(now)])?);
    }
    Ok(out)
}

/// SCHED-04/07: new dates for the goal's tasks from the stored plan (a due date or pin moved).
async fn reschedule(db: &D1Database, goal_id: &str, due: i64, now: u64) -> Result<Vec<D1PreparedStatement>, ApiError> {
    #[derive(Deserialize)]
    struct T {
        id: String,
        pinned_end: Option<String>,
        row_json: String,
    }
    let tasks: Vec<T> =
        all(db, "SELECT id, pinned_end, row_json FROM goal_tasks WHERE goal_id = ?1 AND live = 1 ORDER BY position", &[s(goal_id)]).await?;
    let mut rows: Vec<PlanRow> = tasks.iter().filter_map(|t| serde_json::from_str(&t.row_json).ok()).collect();
    if rows.len() != tasks.len() {
        return Err(ApiError::new(500, "a stored task could not be read"));
    }
    let pins: BTreeMap<String, i64> =
        tasks.iter().zip(&rows).filter_map(|(t, r)| Some((r.key.clone(), day_number(t.pinned_end.as_deref()?)?))).collect();
    schedule(&mut rows, due, &pins);
    let mut out = Vec::new();
    for (t, r) in tasks.iter().zip(&rows) {
        out.push(stmt(
            db,
            "UPDATE goal_tasks SET start = ?2, end = ?3, row_json = ?4, updated_ms = ?5 WHERE id = ?1",
            &[s(&t.id), s(&date_of(r.start)), s(&date_of(r.end)), s(&js(r)), n(now)],
        )?);
    }
    Ok(out)
}

/// POST /api/workspaces/{ws}/goals — SCHED-01: editors make goals.
pub async fn create(req: Request, env: &Env, ws: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: GoalAsk = http::read_json(req).await?;
    let db = d1(env)?;
    let info = require_ws(&db, &user, ws, WsRole::Editor).await?;
    if info.archived {
        return Err(ApiError::new(409, "this workspace is archived"));
    }
    let due = due_day(&body.due)?;
    let owner = body.owner_id.clone().unwrap_or_else(|| user.id.clone());
    check_member(&db, ws, &owner).await?;
    let p = plan(env, &user, ws, json!({ "part_id": body.part_id, "revision_id": body.revision_id, "qty": body.qty, "use_stock": body.use_stock, "choices": body.choices })).await?;
    let title = title_of(body.title.as_deref(), &p.rows, &body.qty)?;
    let root = p.rows.first().ok_or_else(|| ApiError::bad_request("nothing to plan"))?;
    let (ipn, name, qty) = (root.ipn.clone(), root.name.clone(), root.need.canonical());
    let scheme = Scheme { number_width: p.number_width, ..Scheme::default() };
    let max: Option<f64> = first::<Value>(&db, "SELECT MAX(number) AS m FROM goals WHERE workspace_id = ?1", &[s(ws)])
        .await?
        .and_then(|v| v.get("m").and_then(Value::as_f64));
    let number = max.unwrap_or(0.0) as u32 + 1;
    let code = scheme.goal_number(number).map_err(|e| ApiError::new(409, e.to_string()))?;
    let id = new_id()?;
    let now = now_ms();
    let mut batch = vec![stmt(
        &db,
        "INSERT INTO goals (id, workspace_id, number, code, title, part_id, revision_id, part_ipn, part_name, qty, due, owner_id, state, use_stock, choices, planned_ms, created_by, created_ms, updated_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 'active', ?13, ?14, ?15, ?16, ?15, ?15)",
        &[
            s(&id),
            s(ws),
            n(u64::from(number)),
            s(&code),
            s(&title),
            s(&body.part_id),
            opt(p.revision_id.as_deref()),
            s(&ipn),
            s(&name),
            s(&qty),
            s(&date_of(due)),
            s(&owner),
            n(u64::from(body.use_stock)),
            s(&js(&body.choices)),
            n(now),
            s(&user.id),
        ],
    )?];
    batch.extend(store_plan(&db, &id, Some(&owner), due, p.rows, now).await?);
    batch.push(audit(&db, now, Some(&user.id), "goal.create", "goal", &id, None, json!({ "code": code, "part_id": body.part_id, "qty": qty, "due": body.due }))?);
    db.batch(batch).await.map_err(|e| {
        if e.to_string().contains("UNIQUE") {
            ApiError::new(409, "another goal was numbered at the same moment: try again")
        } else {
            e.into()
        }
    })?;
    Ok(http::json(&json!({ "id": id, "code": code }))?.with_status(201))
}

#[derive(Serialize, Deserialize)]
struct ListRow {
    id: String,
    code: String,
    number: f64,
    title: String,
    part_id: String,
    revision_id: Option<String>,
    part_ipn: String,
    part_name: String,
    qty: String,
    due: String,
    owner_id: Option<String>,
    owner_name: Option<String>,
    state: String,
    tasks: f64,
    done: f64,
    late: f64,
    created_ms: f64,
    updated_ms: f64,
}

/// "Started": a make task with a run, a buy task ordered.
const STARTED: &str = "((t.kind = 'buy' AND t.ordered_on IS NOT NULL) OR (t.kind = 'make' AND EXISTS (SELECT 1 FROM runs r WHERE r.goal_task_id = t.id AND r.inactive = 0)))";
/// "Done": a buy task ordered, a make task with all its runs completed.
const DONE: &str = "((t.kind = 'buy' AND t.ordered_on IS NOT NULL) OR (t.kind = 'make' AND t.runs_needed > 0 AND (SELECT COUNT(*) FROM runs r WHERE r.goal_task_id = t.id AND r.inactive = 0 AND r.state = 'completed') >= t.runs_needed))";

fn today(req: &Request) -> Result<String, ApiError> {
    let url = req.url()?;
    let t = url.query_pairs().find(|(k, _)| k == "today").map(|(_, v)| v.to_string()).unwrap_or_default();
    Ok(day_number(&t).map_or_else(|| date_of((now_ms() / 86_400_000) as i64), date_of))
}

/// GET /api/workspaces/{ws}/goals?today=YYYY-MM-DD — SCHED-01: the Schedule tab.
pub async fn list(req: &Request, env: &Env, ws: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    require_ws(&db, &user, ws, WsRole::Viewer).await?;
    let today = today(req)?;
    let rows: Vec<ListRow> = all(
        &db,
        &format!(
            "SELECT g.id, g.code, g.number, g.title, g.part_id, g.revision_id, g.part_ipn, g.part_name, g.qty, g.due, g.owner_id, u.display_name AS owner_name, g.state,
               (SELECT COUNT(*) FROM goal_tasks t WHERE t.goal_id = g.id AND t.live = 1 AND t.kind != 'stock') AS tasks,
               (SELECT COUNT(*) FROM goal_tasks t WHERE t.goal_id = g.id AND t.live = 1 AND {DONE}) AS done,
               (SELECT COUNT(*) FROM goal_tasks t WHERE t.goal_id = g.id AND t.live = 1 AND t.kind != 'stock' AND t.start < ?2 AND NOT {STARTED}) AS late,
               g.created_ms, g.updated_ms
             FROM goals g LEFT JOIN users u ON u.id = g.owner_id
             WHERE g.workspace_id = ?1 ORDER BY (g.state = 'active') DESC, g.due, g.number LIMIT 500"
        ),
        &[s(ws), s(&today)],
    )
    .await?;
    http::json(&rows)
}

/// GET /api/goals/{id} — SCHED-01..09: a goal, its tasks and their runs.
pub async fn get(req: &Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(req, env).await?;
    let db = d1(env)?;
    let g = load_goal(&db, &user, id, WsRole::Viewer).await?;
    let today = today(req)?;
    let goal: Option<Value> = first(
        &db,
        "SELECT g.id, g.workspace_id, g.code, g.number, g.title, g.part_id, g.revision_id, g.part_ipn, g.part_name, g.qty, g.due, g.owner_id,
                u.display_name AS owner_name, g.state, g.use_stock, g.choices, g.planned_ms, g.created_by, g.created_ms, g.updated_ms
         FROM goals g LEFT JOIN users u ON u.id = g.owner_id WHERE g.id = ?1",
        &[s(id)],
    )
    .await?;
    #[derive(Deserialize)]
    struct T {
        id: String,
        key: String,
        number: Option<f64>,
        kind: String,
        part_id: String,
        procedure_id: Option<String>,
        runs_needed: f64,
        start: String,
        end: String,
        pinned_end: Option<String>,
        owner_id: Option<String>,
        owner_name: Option<String>,
        ordered_on: Option<String>,
        row_json: String,
        #[serde(deserialize_with = "crate::db::int_bool")]
        live: bool,
    }
    let tasks: Vec<T> = all(
        &db,
        "SELECT t.id, t.key, t.number, t.kind, t.part_id, t.procedure_id, t.runs_needed, t.start, t.end, t.pinned_end, t.owner_id,
                u.display_name AS owner_name, t.ordered_on, t.row_json, t.live
         FROM goal_tasks t LEFT JOIN users u ON u.id = t.owner_id
         WHERE t.goal_id = ?1 AND (t.live = 1 OR EXISTS (SELECT 1 FROM runs r WHERE r.goal_task_id = t.id AND r.inactive = 0))
         ORDER BY t.live DESC, t.position",
        &[s(id)],
    )
    .await?;
    let runs: Vec<Value> = all(
        &db,
        "SELECT r.id, r.goal_task_id, r.number, r.name, r.state, r.deadline_ms, r.progress_total, r.progress_completed, r.progress_skipped,
                v.letter, p.code AS procedure_code, p.title AS procedure_title
         FROM runs r JOIN goal_tasks t ON t.id = r.goal_task_id JOIN revisions v ON v.id = r.revision_id JOIN procedures p ON p.id = r.procedure_id
         WHERE t.goal_id = ?1 AND r.inactive = 0 ORDER BY r.created_ms",
        &[s(id)],
    )
    .await?;
    let tasks: Vec<Value> = tasks
        .into_iter()
        .map(|t| {
            let row: Value = serde_json::from_str(&t.row_json).unwrap_or(Value::Null);
            json!({
                "id": t.id, "key": t.key, "number": t.number, "kind": t.kind, "part_id": t.part_id, "procedure_id": t.procedure_id,
                "runs_needed": t.runs_needed, "start": t.start, "end": t.end, "pinned_end": t.pinned_end, "owner_id": t.owner_id,
                "owner_name": t.owner_name, "ordered_on": t.ordered_on, "live": t.live, "row": row,
            })
        })
        .collect();
    let parts: Vec<String> = all::<Value>(&db, "SELECT DISTINCT part_id FROM goal_tasks WHERE goal_id = ?1 AND live = 1 AND uses_stock = 1", &[s(id)])
        .await?
        .into_iter()
        .filter_map(|v| v.get("part_id").and_then(Value::as_str).map(String::from))
        .collect();
    let warnings = if g.state == "active" { stock_warnings(&db, &g.workspace_id, &parts, id).await? } else { Vec::new() };
    http::json(&json!({ "goal": goal, "tasks": tasks, "runs": runs, "warnings": warnings, "today": today }))
}

/// PATCH /api/goals/{id} — SCHED-01/04/10: title, owner, due date (re-dates the plan), state.
pub async fn update(req: Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Body {
        title: Option<String>,
        due: Option<String>,
        owner_id: Option<String>,
        state: Option<String>,
    }
    let body: Body = http::read_json(req).await?;
    let db = d1(env)?;
    let g = load_goal(&db, &user, id, WsRole::Editor).await?;
    let now = now_ms();
    let mut batch = Vec::new();
    let mut changed = serde_json::Map::new();
    if let Some(t) = &body.title {
        let t = t.trim();
        if t.is_empty() || t.chars().count() > MAX_TITLE_CHARS {
            return Err(ApiError::bad_request(format!("a goal's title is 1–{MAX_TITLE_CHARS} characters")));
        }
        batch.push(stmt(&db, "UPDATE goals SET title = ?2, updated_ms = ?3 WHERE id = ?1", &[s(id), s(t), n(now)])?);
        changed.insert("title".into(), json!(t));
    }
    if let Some(o) = &body.owner_id {
        check_member(&db, &g.workspace_id, o).await?;
        batch.push(stmt(&db, "UPDATE goals SET owner_id = ?2, updated_ms = ?3 WHERE id = ?1", &[s(id), s(o), n(now)])?);
        changed.insert("owner_id".into(), json!(o));
    }
    if let Some(state) = &body.state {
        if !["active", "done", "cancelled"].contains(&state.as_str()) {
            return Err(ApiError::bad_request("a goal is active, done or cancelled"));
        }
        batch.push(stmt(&db, "UPDATE goals SET state = ?2, updated_ms = ?3 WHERE id = ?1", &[s(id), s(state), n(now)])?);
        changed.insert("state".into(), json!(state));
    }
    if let Some(due) = &body.due {
        must_be_active(&g)?;
        let d = due_day(due)?;
        batch.push(stmt(&db, "UPDATE goals SET due = ?2, updated_ms = ?3 WHERE id = ?1", &[s(id), s(&date_of(d)), n(now)])?);
        batch.extend(reschedule(&db, id, d, now).await?);
        changed.insert("due".into(), json!({ "from": g.due, "to": date_of(d) }));
    }
    if batch.is_empty() {
        return Err(ApiError::bad_request("nothing to change"));
    }
    batch.push(audit(&db, now, Some(&user.id), "goal.update", "goal", id, None, Value::Object(changed))?);
    db.batch(batch).await?;
    http::json(&json!({ "ok": true }))
}

/// SCHED-05/06: plan the goal again (the BOM, procedures or stock changed, or a choice did).
async fn replan_goal(db: &D1Database, env: &Env, user: &User, g: &GoalRow, choices: &BTreeMap<String, Choice>, use_stock: bool) -> Result<(), ApiError> {
    let p = plan(env, user, &g.workspace_id, json!({ "part_id": g.part_id, "revision_id": g.revision_id, "qty": g.qty, "use_stock": use_stock, "choices": choices })).await?;
    let now = now_ms();
    let due = due_day(&g.due)?;
    let (ipn, name) = p.rows.first().map(|r| (r.ipn.clone(), r.name.clone())).unwrap_or_default();
    let mut batch = vec![stmt(
        db,
        "UPDATE goals SET choices = ?2, use_stock = ?3, part_ipn = ?4, part_name = ?5, planned_ms = ?6, updated_ms = ?6 WHERE id = ?1",
        &[s(&g.id), s(&js(choices)), n(u64::from(use_stock)), s(&ipn), s(&name), n(now)],
    )?];
    batch.extend(store_plan(db, &g.id, g.owner_id.as_deref(), due, p.rows, now).await?);
    batch.push(audit(db, now, Some(&user.id), "goal.replan", "goal", &g.id, None, json!({ "choices": choices, "use_stock": use_stock }))?);
    db.batch(batch).await?;
    Ok(())
}

/// POST /api/goals/{id}/replan — SCHED-05.
pub async fn replan(req: Request, env: &Env, id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    struct Body {
        use_stock: Option<bool>,
    }
    let body: Body = http::read_json(req).await.unwrap_or_default();
    let db = d1(env)?;
    let g = load_goal(&db, &user, id, WsRole::Editor).await?;
    must_be_active(&g)?;
    let choices: BTreeMap<String, Choice> = serde_json::from_str(&g.choices).unwrap_or_default();
    replan_goal(&db, env, &user, &g, &choices, body.use_stock.unwrap_or(g.use_stock)).await?;
    http::json(&json!({ "ok": true }))
}

/// PATCH /api/goals/{id}/tasks/{task} — SCHED-06..08: a task's owner, pinned end date, ordered
/// date, or make/buy/stock choice. A field given as `null` is cleared.
pub async fn update_task(req: Request, env: &Env, id: &str, task_id: &str) -> Result<Response, ApiError> {
    let user = require_user(&req, env).await?;
    let body: serde_json::Map<String, Value> = http::read_json(req).await?;
    if let Some(k) = body.keys().find(|k| !["owner_id", "pinned_end", "ordered_on", "choice"].contains(&k.as_str())) {
        return Err(ApiError::bad_request(format!("unknown field {k}")));
    }
    let db = d1(env)?;
    let g = load_goal(&db, &user, id, WsRole::Editor).await?;
    must_be_active(&g)?;
    #[derive(Deserialize)]
    struct T {
        key: String,
        kind: String,
    }
    let t: T = first(&db, "SELECT key, kind FROM goal_tasks WHERE id = ?1 AND goal_id = ?2 AND live = 1", &[s(task_id), s(id)])
        .await?
        .ok_or_else(ApiError::not_found)?;
    let now = now_ms();
    let date = |v: &Value, what: &str| -> Result<Option<String>, ApiError> {
        match v {
            Value::Null => Ok(None),
            Value::String(d) => day_number(d).map(|n| Some(date_of(n))).ok_or_else(|| ApiError::bad_request(format!("{what} must be a date (YYYY-MM-DD)"))),
            _ => Err(ApiError::bad_request(format!("{what} must be a date or null"))),
        }
    };
    let mut batch = Vec::new();
    if let Some(v) = body.get("owner_id") {
        let o = v.as_str().ok_or_else(|| ApiError::bad_request("owner_id must be a member's id"))?;
        check_member(&db, &g.workspace_id, o).await?;
        batch.push(stmt(&db, "UPDATE goal_tasks SET owner_id = ?2, updated_ms = ?3 WHERE id = ?1", &[s(task_id), s(o), n(now)])?);
    }
    if let Some(v) = body.get("ordered_on") {
        if t.kind != "buy" {
            return Err(ApiError::bad_request("only a buy task is ordered"));
        }
        let d = date(v, "ordered_on")?;
        batch.push(stmt(&db, "UPDATE goal_tasks SET ordered_on = ?2, updated_ms = ?3 WHERE id = ?1", &[s(task_id), opt(d.as_deref()), n(now)])?);
    }
    let mut redate = false;
    if let Some(v) = body.get("pinned_end") {
        let d = date(v, "pinned_end")?;
        batch.push(stmt(&db, "UPDATE goal_tasks SET pinned_end = ?2, updated_ms = ?3 WHERE id = ?1", &[s(task_id), opt(d.as_deref()), n(now)])?);
        redate = true;
    }
    if !batch.is_empty() {
        batch.push(audit(&db, now, Some(&user.id), "goal.task", "goal", id, None, json!({ "task": task_id, "changes": body }))?);
        db.batch(batch).await?;
    }
    if redate {
        db.batch(reschedule(&db, id, due_day(&g.due)?, now).await?).await?;
    }
    if let Some(v) = body.get("choice") {
        let mut choices: BTreeMap<String, Choice> = serde_json::from_str(&g.choices).unwrap_or_default();
        match v {
            Value::Null => {
                choices.remove(&t.key);
            }
            v => {
                let c: Choice = serde_json::from_value(v.clone()).map_err(|_| ApiError::bad_request("choice is make, buy or no_stock"))?;
                choices.insert(t.key.clone(), c);
            }
        }
        replan_goal(&db, env, &user, &g, &choices, g.use_stock).await?;
    }
    http::json(&json!({ "ok": true }))
}
