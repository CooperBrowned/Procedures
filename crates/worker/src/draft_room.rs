//! One Durable Object per draft revision (EDIT-13..17, REV-04..06). Holds the Yjs document in
//! memory, persists every update to its SQLite storage, relays updates and presence to
//! connected editors, keeps per-session snapshots, and performs the authoritative lock.
//!
//! Wire protocol on the WebSocket:
//! - binary `[0, stateVector]` client→server: sync request. Reply `[1, diff]` then `[2, serverStateVector]`.
//! - binary `[1, update]` both ways: a Yjs update.
//! - text JSON both ways: `{"type":"presence","node":id|null}` from clients; the server sends
//!   `hello`, `presence` (everyone connected), `locked`, `inactive` and `error` messages.
//!
//! The Worker authenticates and authorizes before forwarding; it passes the user and role in
//! `X-Session-*` headers. Durable Objects are not reachable from the internet directly.

use crate::db::{d1, first, s};
use crate::draftdoc;
use procedures_core::access::Role;
use procedures_core::revision::RevisionContent;
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use worker::*;
use yrs::updates::decoder::Decode;
use yrs::{Doc, ReadTxn, StateVector, Transact, Update};

const MSG_SYNC: u8 = 0;
const MSG_UPDATE: u8 = 1;
const MSG_STATE_VECTOR: u8 = 2;
/// SEC-02 [ASSUMED]: one update message.
const MAX_UPDATE_BYTES: usize = 256 * 1024;
/// Fold stored updates into one row past this many, to keep load time bounded.
const COMPACT_AFTER: i64 = 300;
/// Plain rowid order: AUTOINCREMENT would write its counter row on every save as well.
const UPDATES_TABLE: &str = "CREATE TABLE IF NOT EXISTS updates (id INTEGER PRIMARY KEY, data BLOB NOT NULL)";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Session {
    key: String,
    user_id: String,
    name: String,
    role: Role,
    color: String,
    node: Option<String>,
    /// Made an edit during this connection (EDIT-17 snapshot on close).
    dirty: bool,
}

#[derive(Serialize)]
struct Peer<'a> {
    key: &'a str,
    user_id: &'a str,
    name: &'a str,
    color: &'a str,
    node: Option<&'a str>,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum ClientText {
    Presence { node: Option<String> },
    Ping,
}

#[durable_object]
pub struct DraftRoom {
    state: State,
    env: Env,
    doc: RefCell<Option<Doc>>,
    /// Rows in `updates`, counted when the document loads, so a save doesn't re-count the table
    /// (every row a `COUNT(*)` visits is a row read on the free plan).
    stored: Cell<i64>,
}

/// Presence colors with ≥ 3:1 contrast on both themes (UI-05).
const COLORS: [&str; 8] = ["#e11d48", "#2563eb", "#16a34a", "#d97706", "#9333ea", "#0891b2", "#c026d3", "#65a30d"];

fn color_for(user_id: &str) -> String {
    let h = user_id.bytes().fold(0u32, |acc, b| acc.wrapping_mul(31).wrapping_add(b as u32));
    COLORS[(h as usize) % COLORS.len()].to_string()
}

fn json_response<T: Serialize>(v: &T, status: u16) -> Result<Response> {
    Ok(Response::from_json(v)?.with_status(status))
}

impl DraftRoom {
    fn sql(&self) -> SqlStorage {
        self.state.storage().sql()
    }

    fn init_schema(&self) -> Result<()> {
        let sql = self.sql();
        sql.exec("CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)", None)?;
        sql.exec(UPDATES_TABLE, None)?;
        sql.exec(
            "CREATE TABLE IF NOT EXISTS snapshots (id INTEGER PRIMARY KEY AUTOINCREMENT, created_ms INTEGER NOT NULL,
               user_id TEXT NOT NULL, user_name TEXT NOT NULL, reason TEXT NOT NULL, content TEXT NOT NULL)",
            None,
        )?;
        Ok(())
    }

    fn meta(&self, key: &str) -> Result<Option<String>> {
        #[derive(Deserialize)]
        struct Row {
            value: String,
        }
        let rows: Vec<Row> = self.sql().exec("SELECT value FROM meta WHERE key = ?", vec![key.into()])?.to_array()?;
        Ok(rows.into_iter().next().map(|r| r.value))
    }

    fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.sql().exec(
            "INSERT INTO meta (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            vec![key.into(), value.into()],
        )?;
        Ok(())
    }

    fn flag(&self, key: &str) -> Result<bool> {
        Ok(self.meta(key)?.as_deref() == Some("1"))
    }

    /// Load the document from storage, seeding a brand-new draft from the procedure's latest
    /// locked revision (REV-02). Revision and procedure ids come from the first request.
    async fn ensure_doc(&self, revision_id: Option<&str>, procedure_id: Option<&str>) -> Result<()> {
        if self.doc.borrow().is_some() {
            return Ok(());
        }
        self.init_schema()?;
        if let (Some(r), Some(p)) = (revision_id, procedure_id) {
            if self.meta("revision_id")?.is_none() {
                self.set_meta("revision_id", r)?;
                self.set_meta("procedure_id", p)?;
            }
        }
        let doc = Doc::new();
        let mut rows = 0usize;
        for row in self.sql().exec("SELECT data FROM updates ORDER BY id", None)?.raw() {
            if let Some(SqlStorageValue::Blob(bytes)) = row?.into_iter().next() {
                if let Ok(update) = Update::decode_v1(&bytes) {
                    let _ = doc.transact_mut().apply_update(update);
                }
                rows += 1;
            }
        }
        if rows == 0 && !self.flag("seeded")? {
            if let Some(base) = self.base_content().await? {
                draftdoc::seed(&doc, &base);
                let full = doc.transact().encode_state_as_update_v1(&StateVector::default());
                self.sql().exec("INSERT INTO updates (data) VALUES (?)", vec![SqlStorageValue::Blob(full)])?;
                rows = 1;
            }
            self.set_meta("seeded", "1")?;
        }
        self.stored.set(rows as i64);
        *self.doc.borrow_mut() = Some(doc);
        Ok(())
    }

    /// Starting content: what an import stored on this draft (EXP-04), otherwise the latest
    /// locked revision before this one (REV-02), if any.
    async fn base_content(&self) -> Result<Option<RevisionContent>> {
        let (Some(rev), Some(proc)) = (self.meta("revision_id")?, self.meta("procedure_id")?) else { return Ok(None) };
        let db = d1(&self.env).map_err(|e| Error::RustError(e.message))?;
        #[derive(Deserialize)]
        struct Row {
            content_json: String,
        }
        let row: Option<Row> = first(
            &db,
            "SELECT content_json FROM (
               SELECT content_json, 1 AS pref, 0 AS letter_index FROM revisions WHERE id = ?2 AND state = 'draft' AND content_json IS NOT NULL
               UNION ALL
               SELECT content_json, 0 AS pref, letter_index FROM revisions WHERE procedure_id = ?1 AND state = 'locked'
                 AND letter_index < (SELECT letter_index FROM revisions WHERE id = ?2))
             ORDER BY pref DESC, letter_index DESC LIMIT 1",
            &[s(&proc), s(&rev)],
        )
        .await
        .map_err(|e| Error::RustError(e.message))?;
        Ok(row.and_then(|r| serde_json::from_str(&r.content_json).ok()))
    }

    fn with_doc<T>(&self, f: impl FnOnce(&Doc) -> T) -> T {
        f(self.doc.borrow().as_ref().expect("ensure_doc ran"))
    }

    fn sessions(&self) -> Vec<(WebSocket, Session)> {
        self.state
            .get_websockets()
            .into_iter()
            .filter_map(|ws| ws.deserialize_attachment::<Session>().ok().flatten().map(|s| (ws, s)))
            .collect()
    }

    fn broadcast_text(&self, msg: &str, except: Option<&str>) {
        for (ws, s) in self.sessions() {
            if Some(s.key.as_str()) != except {
                let _ = ws.send_with_str(msg);
            }
        }
    }

    fn broadcast_presence(&self) {
        let sessions = self.sessions();
        let peers: Vec<Peer> = sessions
            .iter()
            .map(|(_, s)| Peer { key: &s.key, user_id: &s.user_id, name: &s.name, color: &s.color, node: s.node.as_deref() })
            .collect();
        let msg = serde_json::json!({ "type": "presence", "peers": peers }).to_string();
        for (ws, _) in &sessions {
            let _ = ws.send_with_str(&msg);
        }
    }

    fn snapshot(&self, user_id: &str, user_name: &str, reason: &str) -> Result<()> {
        let content = self.with_doc(draftdoc::content);
        let json = serde_json::to_string(&content)?;
        #[derive(Deserialize)]
        struct Last {
            content: String,
        }
        let last: Vec<Last> = self.sql().exec("SELECT content FROM snapshots ORDER BY id DESC LIMIT 1", None)?.to_array()?;
        if last.first().is_some_and(|l| l.content == json) {
            return Ok(());
        }
        self.sql().exec(
            "INSERT INTO snapshots (created_ms, user_id, user_name, reason, content) VALUES (?, ?, ?, ?, ?)",
            vec![(Date::now().as_millis() as i64).into(), user_id.into(), user_name.into(), reason.into(), json.into()],
        )?;
        Ok(())
    }

    /// Fold the stored updates into one row. Recreating the table (all in this one event, so
    /// atomically) also moves a draft made before v0.3 off AUTOINCREMENT.
    fn compact_if_needed(&self) -> Result<()> {
        if self.stored.get() > COMPACT_AFTER {
            let full = self.with_doc(|d| d.transact().encode_state_as_update_v1(&StateVector::default()));
            let sql = self.sql();
            sql.exec("DROP TABLE updates", None)?;
            sql.exec(UPDATES_TABLE, None)?;
            sql.exec("INSERT INTO updates (data) VALUES (?)", vec![SqlStorageValue::Blob(full)])?;
            self.stored.set(1);
        }
        Ok(())
    }

    fn read_only(&self) -> Result<bool> {
        Ok(self.flag("locked")? || self.flag("inactive")?)
    }

    async fn upgrade(&self, req: &Request) -> Result<Response> {
        let h = req.headers();
        let get = |k: &str| h.get(k).ok().flatten().unwrap_or_default();
        let role = Role::parse(&get("X-Session-Role")).unwrap_or(Role::Viewer);
        let user_id = get("X-Session-User");
        let session = Session {
            key: get("X-Session-Key"),
            color: color_for(&user_id),
            name: get("X-Session-Name"),
            user_id,
            role,
            node: None,
            dirty: false,
        };
        let pair = WebSocketPair::new()?;
        self.state.accept_web_socket(&pair.server);
        pair.server.serialize_attachment(&session)?;
        let hello = serde_json::json!({
            "type": "hello",
            "key": session.key,
            "role": session.role,
            "locked": self.flag("locked")?,
            "inactive": self.flag("inactive")?,
        });
        pair.server.send_with_str(hello.to_string())?;
        self.broadcast_presence();
        Response::from_websocket(pair.client)
    }

    fn lock(&self) -> Result<Response> {
        if self.flag("locked")? {
            let content: RevisionContent = serde_json::from_str(&self.meta("locked_content")?.unwrap_or_default())?;
            return json_response(&serde_json::json!({ "content": content, "hash": self.meta("locked_hash")? }), 200);
        }
        if self.flag("inactive")? {
            return json_response(&serde_json::json!({ "error": "this draft is inactive" }), 409);
        }
        let mut content = self.with_doc(draftdoc::content);
        if content.steps.is_empty() {
            return json_response(&serde_json::json!({ "error": "Add at least one step first." }), 400);
        }
        if let Err(e) = content.validate_and_normalize() {
            return json_response(&serde_json::json!({ "error": e.to_string() }), 400);
        }
        let hash = content.content_hash();
        let json = serde_json::to_string(&content)?;
        self.set_meta("locked_content", &json)?;
        self.set_meta("locked_hash", &hash)?;
        self.set_meta("locked", "1")?;
        self.snapshot("", "", "locked")?;
        self.broadcast_text(&serde_json::json!({ "type": "locked" }).to_string(), None);
        json_response(&serde_json::json!({ "content": content, "hash": hash }), 200)
    }
}

impl DurableObject for DraftRoom {
    fn new(state: State, env: Env) -> Self {
        Self { state, env, doc: RefCell::new(None), stored: Cell::new(0) }
    }

    async fn fetch(&self, mut req: Request) -> Result<Response> {
        let h = req.headers().clone();
        let rev = h.get("X-Revision-Id")?;
        let proc = h.get("X-Procedure-Id")?;
        self.ensure_doc(rev.as_deref(), proc.as_deref()).await?;
        let path = req.path();
        let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        match (req.method(), segs.as_slice()) {
            (Method::Get, ["ws"]) => self.upgrade(&req).await,
            (Method::Get, ["content"]) => {
                let content = self.with_doc(draftdoc::content);
                json_response(&serde_json::json!({ "content": content, "locked": self.flag("locked")? }), 200)
            }
            (Method::Post, ["lock"]) => self.lock(),
            (Method::Post, ["inactive"]) => {
                #[derive(Deserialize)]
                struct B {
                    inactive: bool,
                }
                let b: B = req.json().await?;
                self.set_meta("inactive", if b.inactive { "1" } else { "0" })?;
                self.broadcast_text(&serde_json::json!({ "type": "inactive", "inactive": b.inactive }).to_string(), None);
                json_response(&serde_json::json!({ "ok": true }), 200)
            }
            (Method::Get, ["snapshots"]) => {
                #[derive(Serialize, Deserialize)]
                struct S {
                    id: i64,
                    created_ms: i64,
                    user_name: String,
                    reason: String,
                }
                let rows: Vec<S> = self
                    .sql()
                    .exec("SELECT id, created_ms, user_name, reason FROM snapshots ORDER BY id DESC LIMIT 200", None)?
                    .to_array()?;
                json_response(&rows, 200)
            }
            (Method::Get, ["snapshots", id]) => {
                #[derive(Deserialize)]
                struct S {
                    content: String,
                }
                let id: i64 = id.parse().map_err(|_| Error::RustError("bad id".into()))?;
                let rows: Vec<S> = self.sql().exec("SELECT content FROM snapshots WHERE id = ?", vec![id.into()])?.to_array()?;
                match rows.into_iter().next() {
                    Some(r) => Ok(Response::ok(r.content)?.with_headers({
                        let h = Headers::new();
                        h.set("Content-Type", "application/json")?;
                        h
                    })),
                    None => json_response(&serde_json::json!({ "error": "not found" }), 404),
                }
            }
            _ => json_response(&serde_json::json!({ "error": "not found" }), 404),
        }
    }

    async fn websocket_message(&self, ws: WebSocket, message: WebSocketIncomingMessage) -> Result<()> {
        // A keep-alive or presence message doesn't need the document; after hibernation, loading it
        // would read every stored row, every 25 seconds, for each editor left open.
        if let WebSocketIncomingMessage::Binary(_) = message {
            self.ensure_doc(None, None).await?;
        }
        let Some(mut session) = ws.deserialize_attachment::<Session>()? else { return Ok(()) };
        match message {
            WebSocketIncomingMessage::Binary(bytes) => {
                let Some((&kind, payload)) = bytes.split_first() else { return Ok(()) };
                match kind {
                    MSG_SYNC => {
                        let sv = StateVector::decode_v1(payload).unwrap_or_default();
                        let (diff, ours) = self.with_doc(|d| {
                            let txn = d.transact();
                            (txn.encode_state_as_update_v1(&sv), txn.state_vector())
                        });
                        let mut m = vec![MSG_UPDATE];
                        m.extend(diff);
                        ws.send_with_bytes(m)?;
                        let mut m = vec![MSG_STATE_VECTOR];
                        m.extend(yrs::updates::encoder::Encode::encode_v1(&ours));
                        ws.send_with_bytes(m)?;
                    }
                    MSG_UPDATE => {
                        let refuse = |why: &str| ws.send_with_str(serde_json::json!({ "type": "error", "message": why }).to_string());
                        if session.role < Role::Editor {
                            return refuse("you can only view this draft");
                        }
                        if self.read_only()? {
                            // REV-05: a locked revision never changes.
                            return refuse("this revision is locked or inactive and can't be edited");
                        }
                        if payload.len() > MAX_UPDATE_BYTES {
                            return refuse("that change is too large");
                        }
                        let Ok(update) = Update::decode_v1(payload) else { return refuse("malformed update") };
                        if self.with_doc(|d| d.transact_mut().apply_update(update)).is_err() {
                            return refuse("update could not be applied");
                        }
                        self.sql().exec("INSERT INTO updates (data) VALUES (?)", vec![SqlStorageValue::Blob(payload.to_vec())])?;
                        self.stored.set(self.stored.get() + 1);
                        let mut m = vec![MSG_UPDATE];
                        m.extend_from_slice(payload);
                        for (other, s) in self.sessions() {
                            if s.key != session.key {
                                let _ = other.send_with_bytes(&m);
                            }
                        }
                        if !session.dirty {
                            session.dirty = true;
                            ws.serialize_attachment(&session)?;
                            self.touched(&session.user_id).await;
                        }
                        self.compact_if_needed()?;
                    }
                    _ => {}
                }
            }
            WebSocketIncomingMessage::String(text) => {
                if text.len() > 4096 {
                    return Ok(());
                }
                match serde_json::from_str::<ClientText>(&text) {
                    Ok(ClientText::Presence { node }) => {
                        session.node = node.filter(|n| n.len() <= 64);
                        ws.serialize_attachment(&session)?;
                        self.broadcast_presence();
                    }
                    Ok(ClientText::Ping) => ws.send_with_str(r#"{"type":"pong"}"#)?,
                    Err(_) => {}
                }
            }
        }
        Ok(())
    }

    async fn websocket_close(&self, ws: WebSocket, _code: usize, _reason: String, _was_clean: bool) -> Result<()> {
        self.on_close(ws).await
    }

    async fn websocket_error(&self, ws: WebSocket, _error: Error) -> Result<()> {
        self.on_close(ws).await
    }
}

impl DraftRoom {
    /// UI-08: `user_id` edited this procedure's draft just now (when a session's first edit
    /// arrives and when it ends). Best effort: the lists' order never blocks an edit.
    async fn touched(&self, user_id: &str) {
        let Ok(Some(procedure_id)) = self.meta("procedure_id") else { return };
        let Ok(db) = d1(&self.env) else { return };
        if let Ok(st) = crate::db::touched(&db, "procedure", &procedure_id, user_id, Date::now().as_millis()) {
            let _ = st.run().await;
        }
    }

    async fn on_close(&self, ws: WebSocket) -> Result<()> {
        self.ensure_doc(None, None).await?;
        if let Some(session) = ws.deserialize_attachment::<Session>()? {
            if session.dirty {
                // EDIT-17: at least one snapshot per editing session per user.
                self.snapshot(&session.user_id, &session.name, "session")?;
                self.touched(&session.user_id).await;
            }
        }
        // Mark it gone so the presence list sent below no longer includes it.
        let _ = ws.serialize_attachment(serde_json::Value::Null);
        let _ = ws.close(Some(1000), Some("closing"));
        self.broadcast_presence();
        Ok(())
    }
}
