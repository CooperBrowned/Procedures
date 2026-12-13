//! `procedures-core` for the browser. Offline (M7) the client derives run state itself from the
//! cached log plus its outbox, with the same ingest and reducer the server uses (RT-01).
//! Inputs and outputs are JSON strings so the boundary stays small and explicit.
#![forbid(unsafe_code)]

use procedures_core::access::Role;
use procedures_core::event::{Event, EventBody, EventDraft, EventStatus};
use procedures_core::markdown::{render, ExportMeta, Extras, ImageLinks};
use procedures_core::revision::RevisionContent;
use procedures_core::run::{derive, ingest, Decision, IngestContext};
use serde::Serialize;
use wasm_bindgen::prelude::*;

#[derive(Serialize)]
struct PendingResult {
    id: String,
    /// accepted | rejected | duplicate | invalid — what the server would most likely say.
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
}

fn err(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

/// EXP-01..03: Markdown export of a revision, or of a run when `extras_json` adds results under
/// each node and the history at the end. Same renderer the import parser is tested against.
#[wasm_bindgen]
pub fn render_markdown(meta_json: &str, content_json: &str, links_json: &str, extras_json: &str) -> Result<String, JsError> {
    let meta: ExportMeta = serde_json::from_str(meta_json).map_err(err)?;
    let content: RevisionContent = serde_json::from_str(content_json).map_err(err)?;
    let links: ImageLinks = serde_json::from_str(links_json).map_err(err)?;
    let extras: Extras = serde_json::from_str(extras_json).map_err(err)?;
    Ok(render(&meta, &content, &links, &extras))
}

/// Run state from the server's events plus this device's not-yet-synced drafts.
///
/// `pending` drafts are ingested in order as `actor` with `role`, exactly as the server would, so
/// the UI shows the same result it will get after syncing. Returns
/// `{ state, progress, issues, remaining, event_count, head_hash, pending: [result] }`.
#[wasm_bindgen]
pub fn run_state(
    content_json: &str,
    events_json: &str,
    pending_json: &str,
    actor: &str,
    role: &str,
    now_ms: f64,
) -> Result<String, JsError> {
    let content: RevisionContent = serde_json::from_str(content_json).map_err(err)?;
    let mut events: Vec<Event> = serde_json::from_str(events_json).map_err(err)?;
    let pending: Vec<EventDraft> = serde_json::from_str(pending_json).map_err(err)?;
    let role = Role::parse(role);
    let now = now_ms.max(0.0) as u64;

    // The run's identity comes from its creation event, wherever it is.
    let created = events.iter().map(|e| (&e.run_id, &e.body)).chain(pending.iter().map(|d| (&d.run_id, &d.body))).find_map(
        |(run, body)| match body {
            EventBody::RunCreated { revision_id, content_hash, .. } => Some((run.clone(), revision_id.clone(), content_hash.clone())),
            _ => None,
        },
    );
    let (run_id, revision_id, content_hash) = created.ok_or_else(|| JsError::new("run has no creation event"))?;

    let mut results = Vec::with_capacity(pending.len());
    for draft in pending {
        let id = draft.id.clone();
        let ctx = IngestContext {
            role,
            run_id: &run_id,
            revision_id: &revision_id,
            content_hash: &content_hash,
            revision_inactive: false,
            server_ms: now,
            device_connect_wall_ms: None,
            trusted_completion: false,
        };
        match ingest(&content, &events, draft, &ctx) {
            Decision::Accept { draft, labels } => {
                let e = Event::seal(draft, events.last(), actor.to_string(), now, EventStatus::Accepted, labels);
                events.push(e);
                results.push(PendingResult { id, status: "accepted", reason: None });
            }
            Decision::Reject { reason, .. } => results.push(PendingResult { id, status: "rejected", reason: Some(reason) }),
            Decision::Duplicate => results.push(PendingResult { id, status: "duplicate", reason: None }),
            Decision::Invalid(reason) => results.push(PendingResult { id, status: "invalid", reason: Some(reason) }),
        }
    }

    let state = derive(&content, &events);
    let out = serde_json::json!({
        "state": state,
        "progress": state.progress(),
        "issues": state.issues(&content),
        "remaining": state.remaining(&content),
        "event_count": events.len(),
        "head_hash": events.last().map(|e| e.hash.clone()).unwrap_or_default(),
        "pending": results,
    });
    Ok(out.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use procedures_core::hlc::Hlc;
    use procedures_core::revision::Node;

    fn content() -> RevisionContent {
        RevisionContent {
            make: None,
            steps: vec![Node {
                id: "s1".into(),
                title: "One".into(),
                instructions: String::new(),
                images: vec![],
                verifications: vec![],
                children: vec![],
            }],
        }
    }

    fn draft(id: &str, ms: u64, body: EventBody) -> EventDraft {
        EventDraft {
            id: id.into(),
            run_id: "01a16411-9dfb-7cc5-9cd0-3495a36ea968".into(),
            device_id: "01a16411-9dfb-7cc5-9cd0-3495a36ea969".into(),
            hlc: Hlc::new(ms, 0),
            wall_ms: ms,
            tz: "UTC".into(),
            body,
        }
    }

    #[test]
    fn off_03_offline_created_run_completes_locally() {
        let c = content();
        let created = draft(
            "01a16411-9dfb-7cc5-9cd0-3495a36ea901",
            1,
            EventBody::RunCreated {
                revision_id: "rev".into(),
                content_hash: c.content_hash(),
                name: "Offline".into(),
                deadline: None,
                assignees: vec![],
            },
        );
        let done = draft("01a16411-9dfb-7cc5-9cd0-3495a36ea902", 2, EventBody::NodeCompleted { node_id: "s1".into() });
        let finish = draft("01a16411-9dfb-7cc5-9cd0-3495a36ea903", 3, EventBody::RunCompleted { make: None });
        let pending = serde_json::to_string(&vec![created, done, finish]).unwrap();
        let out: serde_json::Value =
            serde_json::from_str(&run_state(&serde_json::to_string(&c).unwrap(), "[]", &pending, "me", "editor", 10.0).unwrap()).unwrap();
        assert_eq!(out["pending"].as_array().unwrap().iter().map(|r| r["status"].as_str().unwrap()).collect::<Vec<_>>(), ["accepted"; 3]);
        assert!(out["state"]["completion"].is_object());
        assert_eq!(out["progress"]["completed"], 1);
    }

    #[test]
    fn viewers_offline_changes_would_be_rejected() {
        let c = content();
        let created = draft(
            "01a16411-9dfb-7cc5-9cd0-3495a36ea901",
            1,
            EventBody::RunCreated {
                revision_id: "rev".into(),
                content_hash: c.content_hash(),
                name: "x".into(),
                deadline: None,
                assignees: vec![],
            },
        );
        let pending = serde_json::to_string(&vec![created]).unwrap();
        let out: serde_json::Value =
            serde_json::from_str(&run_state(&serde_json::to_string(&c).unwrap(), "[]", &pending, "me", "viewer", 10.0).unwrap()).unwrap();
        assert_eq!(out["pending"][0]["status"], "rejected");
    }
}

/// RAW-05/09: the ways `blank_json` can be cut from a piece of `size_json` with `kerf_mm`, best
/// first, and how many blanks the piece gives: `{ cuts: [Cut], yield: n, exact: bool }`. The
/// server cuts with the same code.
#[wasm_bindgen]
pub fn raw_cuts(size_json: &str, blank_json: &str, kerf_mm: &str) -> Result<String, JsError> {
    use procedures_core::inv::qty::Qty;
    use procedures_core::inv::raw::{Blank, Size};
    let size: Size = serde_json::from_str(size_json).map_err(err)?;
    let blank: Blank = serde_json::from_str(blank_json).map_err(err)?;
    let kerf = Qty::parse(kerf_mm).ok_or_else(|| JsError::new("the kerf is a number of mm"))?;
    let (n, exact) = size.yield_of(&blank, kerf);
    let cuts = size.cuts(&blank, kerf);
    serde_json::to_string(&serde_json::json!({ "cuts": cuts, "yield": n, "exact": exact })).map_err(err)
}
