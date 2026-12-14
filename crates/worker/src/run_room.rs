//! One Durable Object per run (§8, §9, §10.4). Owns the append-only, hash-chained event log
//! (RT-01, HIST-02/03) in its SQLite storage, validates every event with
//! `procedures_core::run::ingest`, pushes derived state to everyone watching (RUN-09), and runs
//! the text-verification leases (RT-04). The D1 `runs` row is a list index kept in step here.
//!
//! PLAT-03 (free plan: ~10 ms CPU per request): the DO keeps a small `RunIndex` (current state
//! and ordering keys) next to the log and checks each event against it, so a request costs about
//! the same whatever the run's length. The full log is read only for history, or to place an
//! event that arrives ordered before ones already applied (a late offline sync).
//!
//! WebSocket messages are JSON text. Client → server: `submit`, `lease`, `release`, `typing`,
//! `ping`. Server → client: `hello`, `state`, `ack`, `leases`, `typing`, `error`.

use crate::db::{audit, d1, first, n, opt, s, stmt, User, USER_COLUMNS};
use procedures_core::access::Role;
use procedures_core::event::{verify_stored, Event, EventBody, EventDraft, EventStatus, MakeOutcome};
use procedures_core::revision::{RevisionContent, VerificationKind};
use procedures_core::run::{ingest_indexed, Decision, IngestContext, Issue, Progress, Remaining, RunIndex, RunState};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use worker::*;

/// RT-04 [ASSUMED]: a text lease lapses 30 s after the holder's last heartbeat.
const LEASE_MS: u64 = 30_000;
/// SHR-08: re-check a connected user's access at least this often.
const ROLE_RECHECK_MS: u64 = 60_000;
/// SEC-02, PLAT-03: events per submission (clients send at most 50).
const MAX_BATCH: usize = 200;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Session {
    key: String,
    user_id: String,
    name: String,
    role: Option<Role>,
    role_checked_ms: u64,
    /// SYNC-06: device wall clock reported when it connected.
    connect_wall_ms: Option<u64>,
    lease: Option<Lease>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Lease {
    verification_id: String,
    expires_ms: u64,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ClientMsg {
    Submit { events: Vec<EventDraft> },
    Lease { verification_id: String },
    Release { verification_id: String },
    Typing { verification_id: String, text: String },
    Ping,
}

#[derive(Serialize, Deserialize, Clone)]
struct Meta {
    run_id: String,
    procedure_id: String,
    revision_id: String,
    content_hash: String,
}

struct Loaded {
    meta: Meta,
    content: RevisionContent,
    /// Always `RunIndex::build(content, log)`; stored in `meta` as `index`.
    index: RunIndex,
    /// The newest event, which the next one chains to (HIST-03).
    last: Option<Event>,
}

#[derive(Deserialize)]
struct CompleteBody {
    event: EventDraft,
    workspace_id: String,
    title: String,
    #[serde(default)]
    completion: Option<serde_json::Value>,
}

#[derive(Serialize)]
pub struct EventResult {
    id: String,
    /// accepted | rejected | duplicate | invalid
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
}

/// What clients render: the frozen revision plus everything derived from the log.
#[derive(Serialize)]
struct StatePayload<'a> {
    run_id: &'a str,
    procedure_id: &'a str,
    revision_id: &'a str,
    content_hash: &'a str,
    content: &'a RevisionContent,
    state: &'a RunState,
    progress: Progress,
    issues: Vec<Issue>,
    remaining: Vec<Remaining>,
    event_count: usize,
    head_hash: String,
}

#[durable_object]
pub struct RunRoom {
    state: State,
    env: Env,
    loaded: RefCell<Option<Loaded>>,
}

/// One `run_comments` row (migration 0008), replaced whole.
fn comment_row(db: &D1Database, meta: &Meta, c: &procedures_core::run::Comment, created_ms: u64) -> Result<D1PreparedStatement> {
    let images = serde_json::to_string(&c.images)?;
    stmt(
        db,
        "INSERT OR REPLACE INTO run_comments (id, run_id, procedure_id, node_id, by_user, text, edited, images, hidden, created_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        &[
            s(&c.id),
            s(&meta.run_id),
            s(&meta.procedure_id),
            s(&c.node_id),
            s(&c.by),
            s(c.versions.last().map_or("", |v| v.as_str())),
            n((c.versions.len() > 1) as u64),
            s(&images),
            n(c.hidden as u64),
            n(created_ms),
        ],
    )
    .map_err(api_err)
}

fn json_response<T: Serialize>(v: &T, status: u16) -> Result<Response> {
    Ok(Response::from_json(v)?.with_status(status))
}

fn api_err(e: crate::http::ApiError) -> Error {
    Error::RustError(e.message)
}

fn header(req: &Request, name: &str) -> String {
    req.headers().get(name).ok().flatten().unwrap_or_default()
}

impl RunRoom {
    fn sql(&self) -> SqlStorage {
        self.state.storage().sql()
    }

    fn init_schema(&self) -> Result<()> {
        let sql = self.sql();
        sql.exec("CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)", None)?;
        sql.exec("CREATE TABLE IF NOT EXISTS events (seq INTEGER PRIMARY KEY, id TEXT NOT NULL UNIQUE, json TEXT NOT NULL)", None)?;
        Ok(())
    }

    fn load(&self) -> Result<bool> {
        if self.loaded.borrow().is_some() {
            return Ok(true);
        }
        self.init_schema()?;
        #[derive(Deserialize)]
        struct Row {
            key: String,
            value: String,
        }
        let rows: Vec<Row> = self.sql().exec("SELECT key, value FROM meta", None)?.to_array()?;
        let get = |k: &str| rows.iter().find(|r| r.key == k).map(|r| r.value.clone());
        let (Some(meta), Some(content)) = (get("meta"), get("content")) else { return Ok(false) };
        let content: RevisionContent = serde_json::from_str(&content)?;
        #[derive(Deserialize)]
        struct E {
            json: String,
        }
        let last: Option<Event> = match self.sql().exec("SELECT json FROM events ORDER BY seq DESC LIMIT 1", None)?.to_array::<E>()?.pop() {
            Some(e) => Some(serde_json::from_str(&e.json)?),
            None => None,
        };
        // The stored index, unless it's missing (older runs) or behind the log: then rebuild once.
        let stored: Option<RunIndex> = get("index").and_then(|j| serde_json::from_str(&j).ok());
        let index = match stored {
            Some(i) if i.count == last.as_ref().map_or(0, |e| e.seq) => i,
            _ => {
                let i = RunIndex::build(&content, &self.read_log()?);
                self.save_index(&i)?;
                i
            }
        };
        *self.loaded.borrow_mut() = Some(Loaded { meta: serde_json::from_str(&meta)?, content, index, last });
        Ok(true)
    }

    /// The whole log, oldest first. Only for history and the rare out-of-order event.
    fn read_log(&self) -> Result<Vec<Event>> {
        Ok(self.read_log_text()?.iter().map(|t| serde_json::from_str(t)).collect::<serde_json::Result<Vec<Event>>>()?)
    }

    /// The log as stored, each event's text as it was written (HIST-03 checks these).
    fn read_log_text(&self) -> Result<Vec<String>> {
        #[derive(Deserialize)]
        struct E {
            json: String,
        }
        let rows: Vec<E> = self.sql().exec("SELECT json FROM events ORDER BY seq", None)?.to_array()?;
        Ok(rows.into_iter().map(|e| e.json).collect())
    }

    fn save_index(&self, index: &RunIndex) -> Result<()> {
        self.sql().exec("INSERT OR REPLACE INTO meta (key, value) VALUES ('index', ?)", vec![serde_json::to_string(index)?.into()])?;
        Ok(())
    }

    /// SYNC-02: is an event with this ID already stored? (`events.id` is UNIQUE, so indexed.)
    fn is_stored(&self, id: &str) -> Result<bool> {
        #[derive(Deserialize)]
        struct One {
            #[allow(dead_code)]
            n: i64,
        }
        Ok(!self.sql().exec("SELECT 1 AS n FROM events WHERE id = ?", vec![id.into()])?.to_array::<One>()?.is_empty())
    }

    fn payload_json(&self) -> Result<String> {
        let guard = self.loaded.borrow();
        let l = guard.as_ref().ok_or_else(|| Error::RustError("run not created".into()))?;
        let state = &l.index.state;
        let payload = StatePayload {
            run_id: &l.meta.run_id,
            procedure_id: &l.meta.procedure_id,
            revision_id: &l.meta.revision_id,
            content_hash: &l.meta.content_hash,
            content: &l.content,
            progress: state.progress(),
            issues: state.issues(&l.content),
            remaining: state.remaining(&l.content),
            event_count: l.index.count as usize,
            head_hash: l.last.as_ref().map(|e| e.hash.clone()).unwrap_or_default(),
            state,
        };
        Ok(serde_json::to_string(&serde_json::json!({ "type": "state", "run": payload }))?)
    }

    fn sessions(&self) -> Vec<(WebSocket, Session)> {
        self.state
            .get_websockets()
            .into_iter()
            .filter_map(|ws| ws.deserialize_attachment::<Session>().ok().flatten().map(|s| (ws, s)))
            .collect()
    }

    fn broadcast(&self, msg: &str) {
        for (ws, _) in self.sessions() {
            let _ = ws.send_with_str(msg);
        }
    }

    fn leases_json(&self, now: u64) -> String {
        let leases: Vec<_> = self
            .sessions()
            .into_iter()
            .filter_map(|(_, s)| {
                let l = s.lease?;
                (l.expires_ms > now).then(|| serde_json::json!({ "verification_id": l.verification_id, "user_id": s.user_id, "name": s.name, "key": s.key, "expires_ms": l.expires_ms }))
            })
            .collect();
        serde_json::json!({ "type": "leases", "leases": leases }).to_string()
    }

    /// Ingest a batch as `actor` and persist what's accepted or rejected. Returns per-event
    /// results; the caller broadcasts state when anything was appended.
    async fn submit(
        &self,
        drafts: Vec<EventDraft>,
        actor: &str,
        role: Option<Role>,
        connect_wall_ms: Option<u64>,
        revision_inactive: bool,
        trusted_completion: bool,
    ) -> Result<(Vec<EventResult>, bool)> {
        if drafts.len() > MAX_BATCH {
            return Err(Error::RustError(format!("at most {MAX_BATCH} events per submission")));
        }
        let db = d1(&self.env).map_err(api_err)?;
        let now = Date::now().as_millis();
        let mut results = Vec::with_capacity(drafts.len());
        let mut appended: Vec<Event> = Vec::new();
        for draft in drafts {
            let draft_id = draft.id.clone();
            // SYNC-02: a retransmitted event is acknowledged, never stored twice.
            let duplicate = self.is_stored(&draft_id)?;
            if duplicate {
                results.push(EventResult { id: draft_id, status: "duplicate", reason: None });
                continue;
            }
            // RUN-04 (amended v0.3): assignees must be members of the procedure's workspace.
            if let EventBody::RunAssigned { user_id } = &draft.body {
                let procedure_id = self.loaded.borrow().as_ref().map(|l| l.meta.procedure_id.clone()).unwrap_or_default();
                if !crate::acl::in_workspace_of(&db, &procedure_id, user_id).await.map_err(api_err)? {
                    let reason = "assignee must be a member of this procedure's workspace".to_string();
                    results.push(EventResult { id: draft_id, status: "rejected", reason: Some(reason.clone()) });
                    appended.push(self.append(draft, actor, now, EventStatus::Rejected(reason), vec![])?);
                    continue;
                }
            }
            let decision = {
                let guard = self.loaded.borrow();
                let l = guard.as_ref().ok_or_else(|| Error::RustError("run not created".into()))?;
                let ctx = IngestContext {
                    role,
                    run_id: &l.meta.run_id,
                    revision_id: &l.meta.revision_id,
                    content_hash: &l.meta.content_hash,
                    revision_inactive,
                    server_ms: now,
                    device_connect_wall_ms: connect_wall_ms,
                    trusted_completion,
                };
                let full_log = || self.read_log().unwrap_or_default();
                ingest_indexed(&l.content, &l.index, duplicate, &full_log, draft, &ctx)
            };
            match decision {
                Decision::Duplicate => results.push(EventResult { id: draft_id, status: "duplicate", reason: None }),
                Decision::Invalid(reason) => results.push(EventResult { id: draft_id, status: "invalid", reason: Some(reason) }),
                Decision::Accept { draft, labels } => {
                    results.push(EventResult { id: draft.id.clone(), status: "accepted", reason: None });
                    appended.push(self.append(draft, actor, now, EventStatus::Accepted, labels)?);
                }
                Decision::Reject { draft, reason } => {
                    results.push(EventResult { id: draft.id.clone(), status: "rejected", reason: Some(reason.clone()) });
                    appended.push(self.append(draft, actor, now, EventStatus::Rejected(reason), vec![])?);
                }
            }
        }
        let changed = !appended.is_empty();
        if changed {
            // One index write per batch, not per event.
            if let Some(l) = self.loaded.borrow().as_ref() {
                self.save_index(&l.index)?;
            }
            self.sync_index(&db, &appended, actor, now).await?;
        }
        Ok((results, changed))
    }

    /// MAKE-04/05: what part checks picked and linked numbers say, for the pick panel.
    fn plan_body(&self) -> Result<serde_json::Value> {
        let guard = self.loaded.borrow();
        let l = guard.as_ref().ok_or_else(|| Error::RustError("run not created".into()))?;
        let mut part_picks = Vec::new();
        let mut linked = Vec::new();
        for n in l.content.all_nodes() {
            for v in &n.verifications {
                let (Some(input), Some(st)) = (&v.input, l.index.state.verifications.get(&v.id)) else { continue };
                match &v.kind {
                    VerificationKind::Part if !st.parts.is_empty() => {
                        part_picks.push(serde_json::json!({ "input": input, "picks": st.parts }))
                    }
                    VerificationKind::Number { unit, .. } => {
                        if let Some(val) = &st.number {
                            linked.push(serde_json::json!({ "input": input, "value": val, "unit": unit }));
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(
            serde_json::json!({ "spec": l.content.make.clone().unwrap_or_default(), "part_picks": part_picks, "linked": linked, "run_id": l.meta.run_id }),
        )
    }

    /// Call the procedure's Workspace DO on an internal make route (INV-02).
    async fn workspace_call(&self, workspace_id: &str, actor: &str, name: &str, route: &str, body: serde_json::Value) -> Result<Response> {
        let headers = Headers::new();
        headers.set("X-Internal", "1")?;
        headers.set("X-Workspace-Id", workspace_id)?;
        headers.set("X-Session-User", actor)?;
        headers.set("X-Session-Name", name)?;
        headers.set("X-Session-Role", "editor")?;
        headers.set("Content-Type", "application/json")?;
        let mut init = RequestInit::new();
        init.with_method(Method::Post).with_headers(headers).with_body(Some(worker::wasm_bindgen::JsValue::from_str(&body.to_string())));
        let req = Request::new_with_init(&format!("https://workspace/internal/make/{route}"), &init)?;
        let mut resp = self.env.durable_object("WORKSPACES")?.id_from_name(workspace_id)?.get_stub()?.fetch_with_request(req).await?;
        let status = resp.status_code();
        let text = resp.text().await?;
        let out = Headers::new();
        out.set("Content-Type", "application/json")?;
        Ok(Response::ok(text)?.with_status(status).with_headers(out))
    }

    fn pending(&self) -> Result<Option<String>> {
        #[derive(Deserialize)]
        struct V {
            value: String,
        }
        let rows: Vec<V> = self.sql().exec("SELECT value FROM meta WHERE key = 'pending_completion'", None)?.to_array()?;
        Ok(rows.into_iter().next().map(|r| r.value))
    }

    fn set_pending(&self, id: Option<&str>) -> Result<()> {
        match id {
            Some(id) => self.sql().exec("INSERT OR REPLACE INTO meta (key, value) VALUES ('pending_completion', ?)", vec![id.into()])?,
            None => self.sql().exec("DELETE FROM meta WHERE key = 'pending_completion'", None)?,
        };
        Ok(())
    }

    /// MAKE-07/08, INV-02: complete a run online. For runs that touch stock: post through the
    /// Workspace DO first (idempotent on the completion event id), then record the completion.
    /// A retry after a failure between the two posts nothing new and records it once.
    async fn complete(&self, body: CompleteBody, actor: &str, name: &str, role: Option<Role>, fail_after_post: bool) -> Result<Response> {
        let mut event = body.event;
        if !matches!(event.body, EventBody::RunCompleted { make: None }) {
            return json_response(&serde_json::json!({ "error": "expected a run.completed event" }), 400);
        }
        let (stock, spec, run_id, remaining, measurements) = {
            let guard = self.loaded.borrow();
            let l = guard.as_ref().ok_or_else(|| Error::RustError("run not created".into()))?;
            let measurements: Vec<serde_json::Value> = l
                .content
                .all_nodes()
                .flat_map(|n| n.verifications.iter())
                .filter_map(|v| match &v.kind {
                    VerificationKind::Number { unit, .. } => l
                        .index
                        .state
                        .verifications
                        .get(&v.id)
                        .and_then(|s| s.number.clone())
                        .map(|val| serde_json::json!({ "label": v.label, "value": val, "unit": unit })),
                    _ => None,
                })
                .collect();
            (
                l.content.make.as_ref().is_some_and(|m| m.touches_stock()),
                l.content.make.clone(),
                l.meta.run_id.clone(),
                l.index.state.remaining(&l.content).len(),
                measurements,
            )
        };
        if !self.is_stored(&event.id)?
            && self.loaded.borrow().as_ref().is_some_and(|l| l.index.state.inactive && !l.index.state.is_completed())
        {
            // MAKE-13: its stock went back when it was cancelled.
            return json_response(&serde_json::json!({ "error": "this run is cancelled: un-cancel it to complete it" }), 409);
        }
        if stock && !self.is_stored(&event.id)? {
            if self.loaded.borrow().as_ref().is_some_and(|l| l.index.state.is_completed()) {
                return json_response(&serde_json::json!({ "error": "this run is already complete" }), 409);
            }
            if remaining > 0 {
                return json_response(&serde_json::json!({ "error": format!("run not completable: {remaining} item(s) remaining") }), 409);
            }
            if role.is_none_or(|r| !r.can_edit()) {
                return json_response(&serde_json::json!({ "error": "no_access" }), 403);
            }
            match self.pending()? {
                Some(p) if p != event.id => {
                    return json_response(&serde_json::json!({ "error": "someone else is completing this run right now" }), 409);
                }
                _ => self.set_pending(Some(&event.id))?,
            }
            let post = serde_json::json!({
                "completion_id": event.id,
                "run_id": run_id,
                "title": body.title,
                "spec": spec.unwrap_or_default(),
                "completion": body.completion.unwrap_or(serde_json::json!({ "inputs": [], "outputs": [] })),
                "measurements": measurements,
            });
            let mut resp = self.workspace_call(&body.workspace_id, actor, name, "post", post).await?;
            if resp.status_code() != 200 {
                self.set_pending(None)?;
                return Ok(resp);
            }
            #[derive(Deserialize)]
            struct Posted {
                outcome: MakeOutcome,
            }
            let posted: Posted = resp.json().await?;
            if fail_after_post {
                // MAKE-08 test hook: the posting happened, the completion record didn't.
                return json_response(&serde_json::json!({ "error": "injected failure after posting" }), 500);
            }
            event.body = EventBody::RunCompleted { make: Some(posted.outcome) };
        }
        let (results, changed) = self.submit(vec![event], actor, role, None, false, stock).await?;
        if stock {
            self.set_pending(None)?;
        }
        if changed {
            self.broadcast(&self.payload_json()?);
        }
        json_response(&serde_json::json!({ "results": results }), 200)
    }

    fn append(
        &self,
        draft: EventDraft,
        actor: &str,
        now: u64,
        status: EventStatus,
        labels: Vec<procedures_core::event::Label>,
    ) -> Result<Event> {
        let mut guard = self.loaded.borrow_mut();
        let l = guard.as_mut().ok_or_else(|| Error::RustError("run not created".into()))?;
        let event = Event::seal(draft, l.last.as_ref(), actor.to_string(), now, status, labels);
        self.sql().exec(
            "INSERT INTO events (seq, id, json) VALUES (?, ?, ?)",
            vec![(event.seq as i64).into(), event.id.as_str().into(), serde_json::to_string(&event)?.into()],
        )?;
        if !l.index.push(&event) {
            // Ordered before events already applied (a late offline sync): place it properly.
            l.index = RunIndex::build(&l.content, &self.read_log()?);
        }
        l.last = Some(event.clone());
        Ok(event)
    }

    /// Keep the D1 list row (RUN-08) and audit log (AUD-01) in step with the log.
    async fn sync_index(&self, db: &D1Database, appended: &[Event], actor: &str, now: u64) -> Result<()> {
        let (meta, state, issues, progress, completed_ms) = {
            let guard = self.loaded.borrow();
            let l = guard.as_ref().expect("loaded");
            let st = &l.index.state;
            let completed_ms = match &st.completion {
                Some(c) => self.stored_event(&c.event_id)?.map(|e| e.received_ms),
                None => None,
            };
            (l.meta.clone(), st.clone(), st.issues(&l.content).len(), st.progress(), completed_ms)
        };
        let mut batch = vec![stmt(
            db,
            "UPDATE runs SET name = ?2, state = ?3, inactive = ?4, deadline_ms = ?5, deadline_tz = ?6, completed_by = ?7, completed_ms = ?8,
               progress_total = ?9, progress_completed = ?10, progress_skipped = ?11, issue_count = ?12, updated_ms = ?13 WHERE id = ?1",
            &[
                s(&meta.run_id),
                s(&state.name),
                s(if state.is_completed() { "completed" } else { "open" }),
                n(state.inactive as u64),
                state.deadline.as_ref().map_or(wasm_bindgen::JsValue::NULL, |d| wasm_bindgen::JsValue::from_f64(d.utc_ms as f64)),
                opt(state.deadline.as_ref().map(|d| d.tz.as_str())),
                opt(state.completion.as_ref().map(|c| c.by.as_str())),
                completed_ms.map_or(wasm_bindgen::JsValue::NULL, n),
                n(progress.total as u64),
                n(progress.completed as u64),
                n(progress.skipped as u64),
                n(issues as u64),
                n(now),
            ],
        )
        .map_err(api_err)?];
        batch.push(stmt(db, "DELETE FROM run_assignees WHERE run_id = ?1", &[s(&meta.run_id)]).map_err(api_err)?);
        for a in &state.assignees {
            batch.push(
                stmt(
                    db,
                    "INSERT OR IGNORE INTO run_assignees (run_id, user_id) SELECT ?1, ?2 WHERE EXISTS (SELECT 1 FROM users WHERE id = ?2)",
                    &[s(&meta.run_id), s(a)],
                )
                .map_err(api_err)?,
            );
        }
        // The editor's past-run comments (migration 0008): each comment touched here, as it is now.
        let touched: Vec<&Event> = appended
            .iter()
            .filter(|e| e.status == EventStatus::Accepted)
            .filter(|e| {
                matches!(e.body, EventBody::CommentAdded { .. } | EventBody::CommentEdited { .. } | EventBody::CommentHidden { .. })
            })
            .collect();
        for e in touched {
            match &e.body {
                EventBody::CommentAdded { comment_id, .. } => {
                    if let Some(c) = state.comments.get(comment_id) {
                        batch.push(comment_row(db, &meta, c, e.wall_ms)?);
                    }
                }
                EventBody::CommentEdited { comment_id, .. } | EventBody::CommentHidden { comment_id } => {
                    if let Some(c) = state.comments.get(comment_id) {
                        batch.push(
                            stmt(
                                db,
                                "UPDATE run_comments SET text = ?2, edited = ?3, hidden = ?4 WHERE id = ?1",
                                &[
                                    s(&c.id),
                                    s(c.versions.last().map_or("", |v| v.as_str())),
                                    n((c.versions.len() > 1) as u64),
                                    n(c.hidden as u64),
                                ],
                            )
                            .map_err(api_err)?,
                        );
                    }
                }
                _ => {}
            }
        }
        // UI-08: the caller worked on this run (anything it recorded that was accepted).
        if appended.iter().any(|e| e.status == EventStatus::Accepted) {
            batch.push(crate::db::touched(db, "run", &meta.run_id, actor, now).map_err(api_err)?);
        }
        for e in appended {
            let action = match (&e.status, &e.body) {
                (EventStatus::Rejected(_), _) => Some("sync.rejected"),
                (_, EventBody::RunCreated { .. }) => Some("run.created"),
                (_, EventBody::RunCompleted { .. }) => Some("run.completed"),
                (_, EventBody::RunInactiveSet { .. }) => Some("run.inactive_set"),
                (_, EventBody::RunAssigned { .. }) => Some("run.assigned"),
                (_, EventBody::RunUnassigned { .. }) => Some("run.unassigned"),
                _ => None,
            };
            if let Some(action) = action {
                let details = match &e.status {
                    EventStatus::Rejected(reason) => serde_json::json!({ "event_id": e.id, "type": e.body.type_name(), "reason": reason }),
                    _ => serde_json::json!({ "event_id": e.id }),
                };
                batch.push(audit(db, now, Some(actor), action, "run", &meta.run_id, Some(&meta.procedure_id), details).map_err(api_err)?);
            }
        }
        db.batch(batch).await?;
        Ok(())
    }

    /// Copy every comment in this run to the D1 index (runs from before migration 0008).
    /// Idempotent: rows are replaced as they are now.
    async fn index_comments(&self, db: &D1Database) -> Result<usize> {
        let log = self.read_log()?;
        let (meta, comments) = {
            let guard = self.loaded.borrow();
            let l = guard.as_ref().expect("loaded");
            (l.meta.clone(), l.index.state.comments.clone())
        };
        let mut batch = Vec::new();
        for c in comments.values() {
            let created = log
                .iter()
                .find(|e| {
                    e.status == EventStatus::Accepted
                        && matches!(&e.body, EventBody::CommentAdded { comment_id, .. } if comment_id == &c.id)
                })
                .map_or(0, |e| e.wall_ms);
            batch.push(comment_row(db, &meta, c, created)?);
        }
        let count = batch.len();
        batch.push(stmt(db, "UPDATE runs SET comments_indexed = 1 WHERE id = ?1", &[s(&meta.run_id)]).map_err(api_err)?);
        db.batch(batch).await?;
        Ok(count)
    }

    fn stored_event(&self, id: &str) -> Result<Option<Event>> {
        #[derive(Deserialize)]
        struct E {
            json: String,
        }
        match self.sql().exec("SELECT json FROM events WHERE id = ?", vec![id.into()])?.to_array::<E>()?.pop() {
            Some(e) => Ok(Some(serde_json::from_str(&e.json)?)),
            None => Ok(None),
        }
    }

    /// SHR-08: re-resolve a long-lived connection's role so revoked users are refused.
    async fn current_role(&self, ws: &WebSocket, session: &mut Session) -> Result<Option<Role>> {
        let now = Date::now().as_millis();
        if now.saturating_sub(session.role_checked_ms) < ROLE_RECHECK_MS {
            return Ok(session.role);
        }
        let db = d1(&self.env).map_err(api_err)?;
        let procedure_id = self.loaded.borrow().as_ref().map(|l| l.meta.procedure_id.clone()).unwrap_or_default();
        let user: Option<User> = first(
            &db,
            &format!("SELECT {USER_COLUMNS} FROM users u LEFT JOIN orgs o ON o.id = u.org_id WHERE u.id = ?1"),
            &[s(&session.user_id)],
        )
        .await
        .map_err(api_err)?;
        session.role = match user {
            Some(u) => crate::acl::resolve(&db, &u, crate::acl::Kind::Procedure, &procedure_id).await.map_err(api_err)?.map(|a| a.role),
            None => None,
        };
        session.role_checked_ms = now;
        ws.serialize_attachment(&*session)?;
        Ok(session.role)
    }
}

#[derive(Deserialize)]
struct CreateBody {
    meta: Meta,
    content: RevisionContent,
    revision_inactive: bool,
    event: EventDraft,
}

#[derive(Deserialize)]
struct SubmitBody {
    events: Vec<EventDraft>,
    connect_wall_ms: Option<u64>,
}

/// MAKE-12: stock taken for this run before it's done.
#[derive(Deserialize)]
struct TakeBody {
    take_id: String,
    workspace_id: String,
    title: String,
    inputs: serde_json::Value,
}

/// MAKE-13: cancel a run: its stock goes back (or is scrapped, line by line), then it's inactive.
#[derive(Deserialize)]
struct CancelBody {
    event: EventDraft,
    workspace_id: String,
    title: String,
    #[serde(default)]
    lines: serde_json::Value,
}

impl DurableObject for RunRoom {
    fn new(state: State, env: Env) -> Self {
        Self { state, env, loaded: RefCell::new(None) }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
        let exists = self.load()?;
        let actor = header(&req, "X-Session-User");
        let role = Role::parse(&header(&req, "X-Session-Role"));
        let path = req.path();
        match (req.method(), path.as_str()) {
            (Method::Post, "/create") => {
                let body: CreateBody = req.json().await?;
                if !exists {
                    self.init_schema()?;
                    let sql = self.sql();
                    sql.exec("INSERT INTO meta (key, value) VALUES ('meta', ?)", vec![serde_json::to_string(&body.meta)?.into()])?;
                    sql.exec("INSERT INTO meta (key, value) VALUES ('content', ?)", vec![serde_json::to_string(&body.content)?.into()])?;
                    let index = RunIndex::build(&body.content, &[]);
                    *self.loaded.borrow_mut() = Some(Loaded { meta: body.meta, content: body.content, index, last: None });
                }
                let (results, changed) = self.submit(vec![body.event], &actor, role, None, body.revision_inactive, false).await?;
                if changed {
                    self.broadcast(&self.payload_json()?);
                }
                json_response(&serde_json::json!({ "results": results }), 200)
            }
            _ if !exists => json_response(&serde_json::json!({ "error": "no_access" }), 403),
            (Method::Get, "/state") => {
                let headers = Headers::new();
                headers.set("Content-Type", "application/json")?;
                Ok(Response::ok(self.payload_json()?)?.with_headers(headers))
            }
            (Method::Get, "/events") => {
                let texts = self.read_log_text()?;
                let events = texts.iter().map(|t| serde_json::from_str(t)).collect::<serde_json::Result<Vec<Event>>>()?;
                let guard = self.loaded.borrow();
                let l = guard.as_ref().expect("loaded");
                // HIST-03: verify the whole chain, as written, on every history read.
                let verified = verify_stored(&texts.iter().map(String::as_str).collect::<Vec<_>>());
                json_response(
                    &serde_json::json!({
                        "events": events,
                        "labels": l.index.state.labels,
                        "chain": match verified { Ok(head) => serde_json::json!({ "ok": true, "head": head }), Err(seq) => serde_json::json!({ "ok": false, "broken_at": seq }) },
                    }),
                    200,
                )
            }
            (Method::Post, "/events") => {
                let body: SubmitBody = req.json().await?;
                // MAKE-13: a run that touches stock is cancelled through /cancel, which gives its
                // stock back first; never by a bare event (nor one queued offline).
                let open_stock = self
                    .loaded
                    .borrow()
                    .as_ref()
                    .is_some_and(|l| l.content.make.as_ref().is_some_and(|m| m.touches_stock()) && !l.index.state.is_completed());
                if open_stock && body.events.iter().any(|e| matches!(e.body, EventBody::RunInactiveSet { inactive: true })) {
                    return json_response(
                        &serde_json::json!({ "error": "cancel this run from its menu, online: its stock goes back first" }),
                        409,
                    );
                }
                let (results, changed) = self.submit(body.events, &actor, role, body.connect_wall_ms, false, false).await?;
                if changed {
                    self.broadcast(&self.payload_json()?);
                }
                json_response(&serde_json::json!({ "results": results }), 200)
            }
            (Method::Post, "/index-comments") => {
                let db = d1(&self.env).map_err(api_err)?;
                let count = self.index_comments(&db).await?;
                json_response(&serde_json::json!({ "comments": count }), 200)
            }
            (Method::Post, "/take") => {
                let body: TakeBody = req.json().await?;
                if role.is_none_or(|r| !r.can_edit()) {
                    return json_response(&serde_json::json!({ "error": "no_access" }), 403);
                }
                let (spec, run_id, refusal) = {
                    let guard = self.loaded.borrow();
                    let l = guard.as_ref().ok_or_else(|| Error::RustError("run not created".into()))?;
                    let refusal = if l.index.state.is_completed() {
                        Some("this run is complete")
                    } else if l.index.state.inactive {
                        Some("this run is cancelled: un-cancel it first")
                    } else if !l.content.make.as_ref().is_some_and(|m| m.touches_stock()) {
                        Some("this run doesn't use stock")
                    } else {
                        None
                    };
                    (l.content.make.clone().unwrap_or_default(), l.meta.run_id.clone(), refusal)
                };
                if let Some(e) = refusal {
                    return json_response(&serde_json::json!({ "error": e }), 409);
                }
                let post = serde_json::json!({ "take_id": body.take_id, "run_id": run_id, "title": body.title, "spec": spec, "inputs": body.inputs });
                self.workspace_call(&body.workspace_id, &actor, &header(&req, "X-Session-Name"), "take", post).await
            }
            (Method::Post, "/cancel") => {
                let body: CancelBody = req.json().await?;
                if role.is_none_or(|r| !r.can_edit()) {
                    return json_response(&serde_json::json!({ "error": "no_access" }), 403);
                }
                if !matches!(body.event.body, EventBody::RunInactiveSet { inactive: true }) {
                    return json_response(&serde_json::json!({ "error": "expected a run.inactive_set event" }), 400);
                }
                let (stock, run_id) = {
                    let guard = self.loaded.borrow();
                    let l = guard.as_ref().ok_or_else(|| Error::RustError("run not created".into()))?;
                    (l.content.make.as_ref().is_some_and(|m| m.touches_stock()) && !l.index.state.is_completed(), l.meta.run_id.clone())
                };
                if stock {
                    let post = serde_json::json!({ "run_id": run_id, "title": body.title, "lines": body.lines });
                    let resp = self.workspace_call(&body.workspace_id, &actor, &header(&req, "X-Session-Name"), "release", post).await?;
                    if resp.status_code() != 200 {
                        return Ok(resp);
                    }
                }
                let (results, changed) = self.submit(vec![body.event], &actor, role, None, false, false).await?;
                if changed {
                    self.broadcast(&self.payload_json()?);
                }
                json_response(&serde_json::json!({ "results": results }), 200)
            }
            (Method::Get, "/make") => {
                let ws = header(&req, "X-Workspace-Id");
                let mut body = self.plan_body()?;
                // MAKE-07: what was made, so what was used is planned for that.
                if let Some(made) = req.url()?.query_pairs().find(|(k, _)| k == "made").map(|(_, v)| v.to_string()) {
                    body["made"] = serde_json::json!(made.split(',').take(20).map(str::to_string).collect::<Vec<_>>());
                }
                let db = d1(&self.env).map_err(api_err)?;
                crate::labels::resolve_pick_codes(&db, &ws, &mut body).await.map_err(api_err)?;
                let resp = self.workspace_call(&ws, &actor, &header(&req, "X-Session-Name"), "plan", body).await?;
                Ok(resp)
            }
            (Method::Post, "/complete") => {
                let body: CompleteBody = req.json().await?;
                let fail_after_post = header(&req, "X-Test-Fail-After-Post") == "1"
                    && self.env.var("TEST_LOGIN").map(|v| v.to_string()).unwrap_or_default() == "enabled";
                self.complete(body, &actor, &header(&req, "X-Session-Name"), role, fail_after_post).await
            }
            (Method::Get, "/ws") => {
                let session = Session {
                    key: header(&req, "X-Session-Key"),
                    user_id: actor,
                    name: header(&req, "X-Session-Name"),
                    role,
                    role_checked_ms: Date::now().as_millis(),
                    connect_wall_ms: header(&req, "X-Device-Wall-Ms").parse().ok(),
                    lease: None,
                };
                let pair = WebSocketPair::new()?;
                self.state.accept_web_socket(&pair.server);
                pair.server.serialize_attachment(&session)?;
                pair.server.send_with_str(serde_json::json!({ "type": "hello", "key": session.key, "role": session.role }).to_string())?;
                pair.server.send_with_str(self.payload_json()?)?;
                pair.server.send_with_str(self.leases_json(Date::now().as_millis()))?;
                Response::from_websocket(pair.client)
            }
            _ => json_response(&serde_json::json!({ "error": "not found" }), 404),
        }
    }

    async fn websocket_message(&self, ws: WebSocket, message: WebSocketIncomingMessage) -> Result<()> {
        let Some(mut session) = ws.deserialize_attachment::<Session>()? else { return Ok(()) };
        let WebSocketIncomingMessage::String(text) = message else { return Ok(()) };
        // SEC-02: bounded message size before parsing.
        if text.len() > crate::http::MAX_JSON_BODY {
            return ws.send_with_str(r#"{"type":"error","message":"message too large"}"#);
        }
        let msg: ClientMsg = match serde_json::from_str(&text) {
            Ok(m) => m,
            Err(e) => return ws.send_with_str(serde_json::json!({ "type": "error", "message": format!("bad message: {e}") }).to_string()),
        };
        let now = Date::now().as_millis();
        match msg {
            ClientMsg::Submit { events } => {
                // Only submits need the run; typing, leases and pings never touch the log.
                if !self.load()? {
                    return Ok(());
                }
                let role = self.current_role(&ws, &mut session).await?;
                match self.submit(events, &session.user_id, role, session.connect_wall_ms, false, false).await {
                    Ok((results, changed)) => {
                        // New state first, then the ack: on the ack the client drops its
                        // optimistic copy, so the state it falls back to must already include
                        // these events (otherwise the step flickers back to "to do").
                        if changed {
                            self.broadcast(&self.payload_json()?);
                        }
                        ws.send_with_str(serde_json::json!({ "type": "ack", "results": results }).to_string())?;
                    }
                    Err(e) => ws.send_with_str(serde_json::json!({ "type": "error", "message": e.to_string() }).to_string())?,
                }
            }
            ClientMsg::Lease { verification_id } => {
                if session.role.is_none_or(|r| !r.can_edit()) {
                    return Ok(());
                }
                let held_by_other = self.sessions().into_iter().any(|(_, s)| {
                    s.key != session.key && s.lease.as_ref().is_some_and(|l| l.verification_id == verification_id && l.expires_ms > now)
                });
                if held_by_other {
                    ws.send_with_str(serde_json::json!({ "type": "lease_denied", "verification_id": verification_id }).to_string())?;
                } else {
                    session.lease = Some(Lease { verification_id, expires_ms: now + LEASE_MS });
                    ws.serialize_attachment(&session)?;
                    self.broadcast(&self.leases_json(now));
                }
            }
            ClientMsg::Release { verification_id } => {
                if session.lease.as_ref().is_some_and(|l| l.verification_id == verification_id) {
                    session.lease = None;
                    ws.serialize_attachment(&session)?;
                    self.broadcast(&self.leases_json(now));
                }
            }
            ClientMsg::Typing { verification_id, text } => {
                // RT-04/05: live keystrokes go to others but are never stored.
                let holds = session.lease.as_ref().is_some_and(|l| l.verification_id == verification_id && l.expires_ms > now);
                if holds && text.chars().count() <= 10_000 {
                    let msg = serde_json::json!({ "type": "typing", "verification_id": verification_id, "text": text, "name": session.name, "key": session.key }).to_string();
                    for (other, s) in self.sessions() {
                        if s.key != session.key {
                            let _ = other.send_with_str(&msg);
                        }
                    }
                }
            }
            ClientMsg::Ping => ws.send_with_str(r#"{"type":"pong"}"#)?,
        }
        Ok(())
    }

    async fn websocket_close(&self, ws: WebSocket, _code: usize, _reason: String, _was_clean: bool) -> Result<()> {
        self.on_close(ws)
    }

    async fn websocket_error(&self, ws: WebSocket, _error: Error) -> Result<()> {
        self.on_close(ws)
    }
}

impl RunRoom {
    fn on_close(&self, ws: WebSocket) -> Result<()> {
        let had_lease = ws.deserialize_attachment::<Session>().ok().flatten().is_some_and(|s| s.lease.is_some());
        let _ = ws.serialize_attachment(serde_json::Value::Null);
        let _ = ws.close(Some(1000), Some("closing"));
        if had_lease {
            self.broadcast(&self.leases_json(Date::now().as_millis()));
        }
        Ok(())
    }
}
