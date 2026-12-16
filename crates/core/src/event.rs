//! Run events (Appendix B, RT-01) and the per-run hash chain (HIST-03).
//!
//! A client submits an [`EventDraft`]. The run's Durable Object decides whether to accept it
//! ([`crate::run::ingest`]), stamps server fields and appends it as an [`Event`]. Rejected
//! drafts are stored too, with [`EventStatus::Rejected`], so nothing is silently dropped
//! (SYNC-03). This replaces a separate `event.rejected` record: the rejected event keeps its
//! original body and gains the reason.

use crate::hash::sha256_tagged;
use crate::hlc::Hlc;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deadline {
    /// UTC epoch milliseconds.
    pub utc_ms: i64,
    /// IANA timezone the deadline was entered in, for display (RUN-03).
    pub tz: String,
}

/// A captured image. All hashes are of the stored bytes in R2 (IMG-06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageAttachment {
    pub sha256: String,
    pub thumb_sha256: String,
    /// Present when "Keep full-resolution" was ticked (IMG-02).
    pub full_sha256: Option<String>,
}

/// MAKE-04: one stock item (or, offline, a scanned code resolved at completion) and how much.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartPick {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    pub qty: String,
}

pub const MAX_PART_PICKS: usize = 50;

/// What a completion posted (MAKE-07/10): kept on the run so its record shows what it made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MakeOutcome {
    /// The workspace ledger entry of the posting.
    pub ledger_seq: u64,
    /// Stock items created by the run.
    #[serde(default)]
    pub made: Vec<String>,
    /// Scrapped outputs, counted as run issues (MAKE-07, RUN-23).
    #[serde(default)]
    pub scrapped: Vec<Scrap>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub batch_id: Option<String>,
    /// RAW-10: raw pieces left after cutting blanks (offcuts and resized pieces), for labels.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offcuts: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scrap {
    pub part_id: String,
    pub name: String,
    pub qty: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum EventBody {
    #[serde(rename = "run.created")]
    RunCreated { revision_id: String, content_hash: String, name: String, deadline: Option<Deadline>, assignees: Vec<String> },
    #[serde(rename = "run.renamed")]
    RunRenamed { name: String },
    #[serde(rename = "run.deadline_set")]
    RunDeadlineSet { deadline: Option<Deadline> },
    #[serde(rename = "run.assigned")]
    RunAssigned { user_id: String },
    #[serde(rename = "run.unassigned")]
    RunUnassigned { user_id: String },
    #[serde(rename = "node.completed")]
    NodeCompleted { node_id: String },
    #[serde(rename = "node.skipped")]
    NodeSkipped { node_id: String, reason: String },
    #[serde(rename = "node.undone")]
    NodeUndone { node_id: String },
    #[serde(rename = "verify.checkbox_set")]
    CheckboxSet { node_id: String, verification_id: String, checked: bool },
    /// `value: None` clears the input.
    #[serde(rename = "verify.number_set")]
    NumberSet { node_id: String, verification_id: String, value: Option<String> },
    #[serde(rename = "verify.text_committed")]
    TextCommitted { node_id: String, verification_id: String, text: String },
    #[serde(rename = "verify.image_added")]
    ImageAdded { node_id: String, verification_id: String, image: ImageAttachment },
    /// Removes the attachment created by event `attachment_id`; the image stays in history.
    #[serde(rename = "verify.image_removed")]
    ImageRemoved { node_id: String, verification_id: String, attachment_id: String },
    #[serde(rename = "comment.added")]
    CommentAdded { node_id: String, comment_id: String, text: String, images: Vec<ImageAttachment> },
    #[serde(rename = "comment.edited")]
    CommentEdited { comment_id: String, text: String },
    #[serde(rename = "comment.hidden")]
    CommentHidden { comment_id: String },
    /// MAKE-04: the stock items picked (or codes scanned) for a Part verification.
    #[serde(rename = "verify.part_set")]
    PartSet { node_id: String, verification_id: String, picks: Vec<PartPick> },
    /// `make` is filled in by the server only, after the stock posting (MAKE-07/08, INV-02).
    #[serde(rename = "run.completed")]
    RunCompleted {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        make: Option<MakeOutcome>,
    },
    #[serde(rename = "run.inactive_set")]
    RunInactiveSet { inactive: bool },
}

impl EventBody {
    pub fn type_name(&self) -> &'static str {
        match self {
            EventBody::RunCreated { .. } => "run.created",
            EventBody::RunRenamed { .. } => "run.renamed",
            EventBody::RunDeadlineSet { .. } => "run.deadline_set",
            EventBody::RunAssigned { .. } => "run.assigned",
            EventBody::RunUnassigned { .. } => "run.unassigned",
            EventBody::NodeCompleted { .. } => "node.completed",
            EventBody::NodeSkipped { .. } => "node.skipped",
            EventBody::NodeUndone { .. } => "node.undone",
            EventBody::CheckboxSet { .. } => "verify.checkbox_set",
            EventBody::NumberSet { .. } => "verify.number_set",
            EventBody::TextCommitted { .. } => "verify.text_committed",
            EventBody::ImageAdded { .. } => "verify.image_added",
            EventBody::ImageRemoved { .. } => "verify.image_removed",
            EventBody::CommentAdded { .. } => "comment.added",
            EventBody::CommentEdited { .. } => "comment.edited",
            EventBody::CommentHidden { .. } => "comment.hidden",
            EventBody::PartSet { .. } => "verify.part_set",
            EventBody::RunCompleted { .. } => "run.completed",
            EventBody::RunInactiveSet { .. } => "run.inactive_set",
        }
    }

    pub fn node_id(&self) -> Option<&str> {
        match self {
            EventBody::NodeCompleted { node_id }
            | EventBody::NodeSkipped { node_id, .. }
            | EventBody::NodeUndone { node_id }
            | EventBody::CheckboxSet { node_id, .. }
            | EventBody::NumberSet { node_id, .. }
            | EventBody::TextCommitted { node_id, .. }
            | EventBody::ImageAdded { node_id, .. }
            | EventBody::ImageRemoved { node_id, .. }
            | EventBody::PartSet { node_id, .. }
            | EventBody::CommentAdded { node_id, .. } => Some(node_id),
            _ => None,
        }
    }

    pub fn verification_id(&self) -> Option<&str> {
        match self {
            EventBody::CheckboxSet { verification_id, .. }
            | EventBody::NumberSet { verification_id, .. }
            | EventBody::TextCommitted { verification_id, .. }
            | EventBody::ImageAdded { verification_id, .. }
            | EventBody::ImageRemoved { verification_id, .. }
            | EventBody::PartSet { verification_id, .. } => Some(verification_id),
            _ => None,
        }
    }

    /// Comments are allowed after completion (RUN-21) and inactive is independent of state
    /// (RUN-05), so these are never treated as post-completion submissions.
    pub fn allowed_after_completion(&self) -> bool {
        matches!(
            self,
            EventBody::CommentAdded { .. }
                | EventBody::CommentEdited { .. }
                | EventBody::CommentHidden { .. }
                | EventBody::RunInactiveSet { .. }
        )
    }
}

/// What a client sends. `actor_user_id` is never taken from the client: the server fills it
/// from the authenticated session (SEC-04).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
// No `deny_unknown_fields`: serde does not support it together with `flatten`.
pub struct EventDraft {
    pub id: String,
    pub run_id: String,
    pub device_id: String,
    pub hlc: Hlc,
    /// Device wall clock, UTC epoch ms (SYNC-04).
    pub wall_ms: u64,
    /// Device IANA timezone (SYNC-04).
    pub tz: String,
    #[serde(flatten)]
    pub body: EventBody,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Label {
    /// Stored at ingest (SYNC-06).
    ClockSkew,
    /// Derived (SYNC-08).
    LateSynced,
    /// Derived (SYNC-09, SYNC-11).
    PostCompletion,
    /// Derived (RT-06): arrived after a newer value and so never became current.
    Superseded,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", content = "reason", rename_all = "snake_case")]
pub enum EventStatus {
    Accepted,
    Rejected(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    /// Server append order within the run, starting at 1.
    pub seq: u64,
    pub id: String,
    pub run_id: String,
    pub actor_user_id: String,
    pub device_id: String,
    pub hlc: Hlc,
    pub wall_ms: u64,
    pub tz: String,
    pub received_ms: u64,
    #[serde(flatten)]
    pub body: EventBody,
    pub status: EventStatus,
    /// Labels fixed at ingest. Derived labels come from [`crate::run::RunState::labels`].
    pub stored_labels: Vec<Label>,
    pub prev_hash: String,
    pub hash: String,
}

/// Total order for last-write-wins (SYNC-05): HLC, then device, then event ID.
pub type OrderKey<'a> = (Hlc, &'a str, &'a str);

impl Event {
    pub fn order_key(&self) -> OrderKey<'_> {
        (self.hlc, &self.device_id, &self.id)
    }

    pub fn is_accepted(&self) -> bool {
        self.status == EventStatus::Accepted
    }

    /// Hash over every field except `hash` itself, chained to `prev_hash` (HIST-03).
    pub fn compute_hash(&self) -> String {
        #[derive(Serialize)]
        struct Hashed<'a> {
            seq: u64,
            id: &'a str,
            run_id: &'a str,
            actor_user_id: &'a str,
            device_id: &'a str,
            hlc: Hlc,
            wall_ms: u64,
            tz: &'a str,
            received_ms: u64,
            #[serde(flatten)]
            body: &'a EventBody,
            status: &'a EventStatus,
            stored_labels: &'a [Label],
            prev_hash: &'a str,
        }
        let h = Hashed {
            seq: self.seq,
            id: &self.id,
            run_id: &self.run_id,
            actor_user_id: &self.actor_user_id,
            device_id: &self.device_id,
            hlc: self.hlc,
            wall_ms: self.wall_ms,
            tz: &self.tz,
            received_ms: self.received_ms,
            body: &self.body,
            status: &self.status,
            stored_labels: &self.stored_labels,
            prev_hash: &self.prev_hash,
        };
        sha256_tagged(&serde_json::to_vec(&h).expect("event is serializable"))
    }

    /// Stamp server fields onto a draft and seal it into the chain after `prev`.
    pub fn seal(
        draft: EventDraft,
        prev: Option<&Event>,
        actor_user_id: String,
        received_ms: u64,
        status: EventStatus,
        stored_labels: Vec<Label>,
    ) -> Event {
        let mut e = Event {
            seq: prev.map_or(1, |p| p.seq + 1),
            id: draft.id,
            run_id: draft.run_id,
            actor_user_id,
            device_id: draft.device_id,
            hlc: draft.hlc,
            wall_ms: draft.wall_ms,
            tz: draft.tz,
            received_ms,
            body: draft.body,
            status,
            stored_labels,
            prev_hash: prev.map_or_else(String::new, |p| p.hash.clone()),
            hash: String::new(),
        };
        e.hash = e.compute_hash();
        e
    }
}

/// Verify a run's chain in server order. Returns the head hash, or the `seq` of the first
/// event that doesn't verify (HIST-03).
pub fn verify_chain(events: &[Event]) -> Result<String, u64> {
    check_chain(events.iter().map(|e| (e, e.compute_hash())))
}

/// HIST-03: check a run's stored log (each event's text, in order) as it was written, so an
/// event type that gains a field later doesn't make older events look altered. Returns the head
/// hash, or the `seq` of the first bad event (text that won't parse counts as the next one).
pub fn verify_stored(rows: &[&str]) -> Result<String, u64> {
    let mut events: Vec<(Event, String)> = Vec::with_capacity(rows.len());
    for (n, raw) in rows.iter().enumerate() {
        let Ok(e) = serde_json::from_str::<Event>(raw) else { return Err(n as u64 + 1) };
        let hashed = crate::hash::hash_as_written(raw, &e.hash).unwrap_or_else(|| e.compute_hash());
        events.push((e, hashed));
    }
    check_chain(events.iter().map(|(e, h)| (e, h.clone())))
}

fn check_chain<'a>(events: impl Iterator<Item = (&'a Event, String)>) -> Result<String, u64> {
    let mut prev = String::new();
    for (i, (e, hashed)) in events.enumerate() {
        if e.seq != i as u64 + 1 || e.prev_hash != prev || hashed != e.hash {
            return Err(e.seq);
        }
        prev = e.hash.clone();
    }
    Ok(prev)
}

/// Loose IANA timezone shape check (e.g. `America/New_York`, `UTC`, `Etc/GMT+5`).
pub fn is_plausible_tz(tz: &str) -> bool {
    !tz.is_empty() && tz.len() <= 64 && tz.bytes().all(|b| b.is_ascii_alphanumeric() || b"/_+-".contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn draft(id: &str, ms: u64, body: EventBody) -> EventDraft {
        EventDraft {
            id: id.into(),
            run_id: "run".into(),
            device_id: "dev".into(),
            hlc: Hlc::new(ms, 0),
            wall_ms: ms,
            tz: "America/New_York".into(),
            body,
        }
    }

    #[test]
    fn wire_format_matches_appendix_b() {
        let d = draft("e1", 5, EventBody::NumberSet { node_id: "n".into(), verification_id: "v".into(), value: Some("12.50".into()) });
        let json = serde_json::to_value(&d).unwrap();
        assert_eq!(json["type"], "verify.number_set");
        assert_eq!(json["payload"]["value"], "12.50");
        let back: EventDraft = serde_json::from_value(json).unwrap();
        assert_eq!(back, d);
    }

    #[test]
    fn hist_03_tampering_breaks_chain() {
        let mut events = Vec::new();
        for i in 0..5u64 {
            let d = draft(
                &format!("e{i}"),
                i,
                EventBody::CheckboxSet { node_id: "n".into(), verification_id: "v".into(), checked: i % 2 == 0 },
            );
            let e = Event::seal(d, events.last(), "u".into(), 100 + i, EventStatus::Accepted, vec![]);
            events.push(e);
        }
        let head = verify_chain(&events).unwrap();
        assert_eq!(head, events[4].hash);

        let mut tampered = events.clone();
        tampered[2].body = EventBody::CheckboxSet { node_id: "n".into(), verification_id: "v".into(), checked: false };
        assert_eq!(verify_chain(&tampered), Err(3));

        let mut dropped = events.clone();
        dropped.remove(1);
        assert!(verify_chain(&dropped).is_err());
    }

    #[test]
    fn tz_shape() {
        assert!(is_plausible_tz("America/New_York"));
        assert!(is_plausible_tz("Etc/GMT+5"));
        assert!(!is_plausible_tz(""));
        assert!(!is_plausible_tz("<script>"));
    }
}
