//! Run state derivation and event ingest (§8, §9, §10.4).
//!
//! State is a pure function of the revision content and the run's event log (RT-01).
//! Accepted events are applied in HLC order (RT-02). Events ordered after the winning
//! completion are kept as post-completion submissions and not applied (SYNC-09, SYNC-11).

use crate::access::Role;
use crate::decimal::{in_range, Decimal};
use crate::event::{is_plausible_tz, Event, EventBody, EventDraft, ImageAttachment, Label, OrderKey};
use crate::hash::is_tagged_sha256;
use crate::hlc::{is_clock_skewed, Hlc};
use crate::ids::parse_v7;
use crate::revision::{Node, RevisionContent, VerificationKind};
use crate::text::{clean, Field};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum NodeStatus {
    Unresolved,
    Completed { by: String, hlc: Hlc },
    Skipped { by: String, hlc: Hlc, reason: String },
}

impl NodeStatus {
    pub fn is_resolved(&self) -> bool {
        !matches!(self, NodeStatus::Unresolved)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    /// The `verify.image_added` event that created it.
    pub id: String,
    pub image: ImageAttachment,
    pub by: String,
}

/// Current value of one verification input plus the event that set it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct VerificationState {
    pub checked: bool,
    pub number: Option<String>,
    pub text: String,
    pub images: Vec<Attachment>,
    /// MAKE-04: Part verification picks.
    #[serde(default)]
    pub parts: Vec<crate::event::PartPick>,
    pub last_event: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comment {
    pub id: String,
    pub node_id: String,
    pub by: String,
    /// Every version, oldest first (RUN-21).
    pub versions: Vec<String>,
    pub images: Vec<ImageAttachment>,
    pub hidden: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Issue {
    OutOfRange {
        node_id: String,
        verification_id: String,
        value: String,
    },
    Skipped {
        node_id: String,
    },
    /// SYNC-10: late-synced events left a completed run's node not meeting completion criteria.
    Discrepancy {
        node_id: String,
    },
    /// MAKE-07: outputs scrapped at completion.
    Scrapped {
        part_id: String,
        name: String,
        qty: String,
        reason: String,
    },
}

/// One thing standing between the run and completion (RUN-06).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Remaining {
    Unresolved { node_id: String },
    MissingVerification { node_id: String, verification_id: String },
    UnresolvedSubstep { node_id: String, substep_id: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Completion {
    pub event_id: String,
    pub by: String,
    pub hlc: Hlc,
    /// MAKE-07/10: what the completion posted to stock.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub make: Option<crate::event::MakeOutcome>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
pub struct Progress {
    pub total: usize,
    pub completed: usize,
    pub skipped: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunState {
    pub created: bool,
    pub revision_id: Option<String>,
    pub content_hash: Option<String>,
    pub name: String,
    pub deadline: Option<crate::event::Deadline>,
    pub assignees: BTreeSet<String>,
    pub inactive: bool,
    pub completion: Option<Completion>,
    pub nodes: BTreeMap<String, NodeStatus>,
    pub verifications: BTreeMap<String, VerificationState>,
    pub comments: BTreeMap<String, Comment>,
    /// Derived labels per event ID (SYNC-08, SYNC-09, RT-06), merged with stored labels.
    pub labels: BTreeMap<String, BTreeSet<Label>>,
    /// Event IDs not applied because they are ordered after completion (SYNC-09).
    pub post_completion: Vec<String>,
}

impl RunState {
    fn new(content: &RevisionContent) -> Self {
        let mut nodes = BTreeMap::new();
        let mut verifications = BTreeMap::new();
        for n in content.all_nodes() {
            nodes.insert(n.id.clone(), NodeStatus::Unresolved);
            for v in &n.verifications {
                verifications.insert(v.id.clone(), VerificationState::default());
            }
        }
        Self {
            created: false,
            revision_id: None,
            content_hash: None,
            name: String::new(),
            deadline: None,
            assignees: BTreeSet::new(),
            inactive: false,
            completion: None,
            nodes,
            verifications,
            comments: BTreeMap::new(),
            labels: BTreeMap::new(),
            post_completion: Vec::new(),
        }
    }

    pub fn is_completed(&self) -> bool {
        self.completion.is_some()
    }

    pub fn node_status(&self, id: &str) -> &NodeStatus {
        self.nodes.get(id).unwrap_or(&NodeStatus::Unresolved)
    }

    /// RUN-22
    pub fn progress(&self) -> Progress {
        let mut p = Progress { total: self.nodes.len(), ..Default::default() };
        for s in self.nodes.values() {
            match s {
                NodeStatus::Completed { .. } => p.completed += 1,
                NodeStatus::Skipped { .. } => p.skipped += 1,
                NodeStatus::Unresolved => {}
            }
        }
        p
    }

    fn satisfied(&self, kind: &VerificationKind, vid: &str) -> bool {
        let Some(v) = self.verifications.get(vid) else { return false };
        match kind {
            VerificationKind::Checkbox => v.checked,
            VerificationKind::Number { .. } => v.number.is_some(),
            VerificationKind::Text => !v.text.trim().is_empty(),
            // EDIT-11 [ASSUMED]: satisfied by ≥ 1 image.
            VerificationKind::Image => !v.images.is_empty(),
            VerificationKind::Part => !v.parts.is_empty(),
        }
    }

    /// RUN-11: what blocks completing `node` right now (empty = completable).
    pub fn node_blockers(&self, node: &Node) -> Vec<Remaining> {
        let mut out = Vec::new();
        for v in node.verifications.iter().filter(|v| !v.optional) {
            if !self.satisfied(&v.kind, &v.id) {
                out.push(Remaining::MissingVerification { node_id: node.id.clone(), verification_id: v.id.clone() });
            }
        }
        for c in &node.children {
            if !self.node_status(&c.id).is_resolved() {
                out.push(Remaining::UnresolvedSubstep { node_id: node.id.clone(), substep_id: c.id.clone() });
            }
        }
        out
    }

    /// RUN-06: every node resolved, and every required verification on every completed node
    /// satisfied. Empty means the run can be completed.
    pub fn remaining(&self, content: &RevisionContent) -> Vec<Remaining> {
        let mut out = Vec::new();
        for node in content.all_nodes() {
            match self.node_status(&node.id) {
                NodeStatus::Unresolved => out.push(Remaining::Unresolved { node_id: node.id.clone() }),
                NodeStatus::Completed { .. } => out.extend(self.node_blockers(node)),
                NodeStatus::Skipped { .. } => {}
            }
        }
        out
    }

    /// RUN-23: issues reflect current state [ASSUMED]; SYNC-10 discrepancies included.
    pub fn issues(&self, content: &RevisionContent) -> Vec<Issue> {
        let mut out = Vec::new();
        for node in content.all_nodes() {
            for v in &node.verifications {
                if let VerificationKind::Number { min, max, .. } = &v.kind {
                    let Some(value) = self.verifications.get(&v.id).and_then(|s| s.number.as_ref()) else { continue };
                    let (Some(d), lo, hi) =
                        (Decimal::parse(value), min.as_deref().and_then(Decimal::parse), max.as_deref().and_then(Decimal::parse))
                    else {
                        continue;
                    };
                    if !in_range(&d, lo.as_ref(), hi.as_ref()) {
                        out.push(Issue::OutOfRange { node_id: node.id.clone(), verification_id: v.id.clone(), value: value.clone() });
                    }
                }
            }
            if matches!(self.node_status(&node.id), NodeStatus::Skipped { .. }) {
                out.push(Issue::Skipped { node_id: node.id.clone() });
            }
        }
        if self.is_completed() {
            let mut flagged = HashSet::new();
            for r in self.remaining(content) {
                let node_id = match r {
                    Remaining::Unresolved { node_id }
                    | Remaining::MissingVerification { node_id, .. }
                    | Remaining::UnresolvedSubstep { node_id, .. } => node_id,
                };
                if flagged.insert(node_id.clone()) {
                    out.push(Issue::Discrepancy { node_id });
                }
            }
        }
        for s in self.completion.iter().filter_map(|c| c.make.as_ref()).flat_map(|m| &m.scrapped) {
            out.push(Issue::Scrapped { part_id: s.part_id.clone(), name: s.name.clone(), qty: s.qty.clone(), reason: s.reason.clone() });
        }
        out
    }

    pub fn labels_for(&self, event_id: &str) -> impl Iterator<Item = Label> + '_ {
        self.labels.get(event_id).into_iter().flatten().copied()
    }
}

/// Derive run state from the full event log (any order; rejected events are ignored).
pub fn derive(content: &RevisionContent, events: &[Event]) -> RunState {
    let mut st = RunState::new(content);
    let accepted: Vec<&Event> = events.iter().filter(|e| e.is_accepted()).collect();

    for e in &accepted {
        if !e.stored_labels.is_empty() {
            st.labels.entry(e.id.clone()).or_default().extend(e.stored_labels.iter().copied());
        }
    }

    // SYNC-11: the lowest-ordered completion wins.
    let completion = accepted
        .iter()
        .filter(|e| matches!(e.body, EventBody::RunCompleted { .. }))
        .min_by(|a, b| a.order_key().cmp(&b.order_key()))
        .copied();

    let mut sorted = accepted.clone();
    sorted.sort_by(|a, b| a.order_key().cmp(&b.order_key()));

    for e in sorted {
        if let Some(c) = completion {
            if e.id != c.id && !e.body.allowed_after_completion() {
                if e.order_key() > c.order_key() {
                    st.post_completion.push(e.id.clone());
                    st.labels.entry(e.id.clone()).or_default().insert(Label::PostCompletion);
                    continue;
                }
                if e.seq > c.seq {
                    st.labels.entry(e.id.clone()).or_default().insert(Label::LateSynced);
                }
            }
        }
        apply(&mut st, e);
    }

    mark_superseded(&mut st, &accepted, completion);
    st
}

/// Last-write-wins slot an event writes to, for RT-06 superseded detection.
fn lww_slot(body: &EventBody) -> Option<String> {
    match body {
        EventBody::NodeCompleted { node_id } | EventBody::NodeSkipped { node_id, .. } | EventBody::NodeUndone { node_id } => {
            Some(format!("node:{node_id}"))
        }
        EventBody::CheckboxSet { verification_id, .. }
        | EventBody::NumberSet { verification_id, .. }
        | EventBody::TextCommitted { verification_id, .. } => Some(format!("verify:{verification_id}")),
        EventBody::RunRenamed { .. } => Some("run:name".into()),
        EventBody::RunDeadlineSet { .. } => Some("run:deadline".into()),
        _ => None,
    }
}

/// RT-06: an event is superseded if, when the server received it, a value with a greater
/// HLC was already current for the same slot, so it never became the current value.
fn mark_superseded(st: &mut RunState, accepted: &[&Event], completion: Option<&Event>) {
    let mut by_seq: Vec<&Event> = accepted.to_vec();
    by_seq.sort_by_key(|e| e.seq);
    let mut winners: HashMap<String, OrderKey<'_>> = HashMap::new();
    for e in by_seq {
        if completion.is_some_and(|c| e.order_key() > c.order_key()) {
            continue;
        }
        let Some(slot) = lww_slot(&e.body) else { continue };
        match winners.get(&slot) {
            Some(w) if *w > e.order_key() => {
                st.labels.entry(e.id.clone()).or_default().insert(Label::Superseded);
            }
            _ => {
                winners.insert(slot, e.order_key());
            }
        }
    }
}

fn apply(st: &mut RunState, e: &Event) {
    let by = e.actor_user_id.clone();
    match &e.body {
        EventBody::RunCreated { revision_id, content_hash, name, deadline, assignees } => {
            st.created = true;
            st.revision_id = Some(revision_id.clone());
            st.content_hash = Some(content_hash.clone());
            st.name = name.clone();
            st.deadline = deadline.clone();
            st.assignees = assignees.iter().cloned().collect();
        }
        EventBody::RunRenamed { name } => st.name = name.clone(),
        EventBody::RunDeadlineSet { deadline } => st.deadline = deadline.clone(),
        EventBody::RunAssigned { user_id } => {
            st.assignees.insert(user_id.clone());
        }
        EventBody::RunUnassigned { user_id } => {
            st.assignees.remove(user_id);
        }
        EventBody::NodeCompleted { node_id } => {
            st.nodes.insert(node_id.clone(), NodeStatus::Completed { by, hlc: e.hlc });
        }
        EventBody::NodeSkipped { node_id, reason } => {
            st.nodes.insert(node_id.clone(), NodeStatus::Skipped { by, hlc: e.hlc, reason: reason.clone() });
        }
        EventBody::NodeUndone { node_id } => {
            st.nodes.insert(node_id.clone(), NodeStatus::Unresolved);
        }
        EventBody::CheckboxSet { verification_id, checked, .. } => {
            let v = st.verifications.entry(verification_id.clone()).or_default();
            v.checked = *checked;
            v.last_event = Some(e.id.clone());
        }
        EventBody::NumberSet { verification_id, value, .. } => {
            let v = st.verifications.entry(verification_id.clone()).or_default();
            v.number = value.clone();
            v.last_event = Some(e.id.clone());
        }
        EventBody::TextCommitted { verification_id, text, .. } => {
            let v = st.verifications.entry(verification_id.clone()).or_default();
            v.text = text.clone();
            v.last_event = Some(e.id.clone());
        }
        EventBody::ImageAdded { verification_id, image, .. } => {
            // RT-03: images accumulate.
            let v = st.verifications.entry(verification_id.clone()).or_default();
            v.images.push(Attachment { id: e.id.clone(), image: image.clone(), by });
            v.last_event = Some(e.id.clone());
        }
        EventBody::ImageRemoved { verification_id, attachment_id, .. } => {
            let v = st.verifications.entry(verification_id.clone()).or_default();
            v.images.retain(|a| &a.id != attachment_id);
            v.last_event = Some(e.id.clone());
        }
        EventBody::CommentAdded { node_id, comment_id, text, images } => {
            st.comments.insert(
                comment_id.clone(),
                Comment {
                    id: comment_id.clone(),
                    node_id: node_id.clone(),
                    by,
                    versions: vec![text.clone()],
                    images: images.clone(),
                    hidden: false,
                },
            );
        }
        EventBody::CommentEdited { comment_id, text } => {
            if let Some(c) = st.comments.get_mut(comment_id) {
                c.versions.push(text.clone());
            }
        }
        EventBody::CommentHidden { comment_id } => {
            if let Some(c) = st.comments.get_mut(comment_id) {
                c.hidden = true;
            }
        }
        EventBody::RunCompleted { make } => {
            st.completion = Some(Completion { event_id: e.id.clone(), by, hlc: e.hlc, make: make.clone() });
        }
        EventBody::PartSet { verification_id, picks, .. } => {
            let v = st.verifications.entry(verification_id.clone()).or_default();
            v.parts = picks.clone();
            v.last_event = Some(e.id.clone());
        }
        EventBody::RunInactiveSet { inactive } => st.inactive = *inactive,
    }
}

/// RUN-13: skipping a step also skips its unresolved substeps, each as its own event.
/// Returns the node IDs to emit `node.skipped` for, substeps first.
pub fn skip_targets(content: &RevisionContent, st: &RunState, node_id: &str) -> Vec<String> {
    let Some(node) = content.find_node(node_id) else { return Vec::new() };
    let mut out: Vec<String> = node.children.iter().filter(|c| !st.node_status(&c.id).is_resolved()).map(|c| c.id.clone()).collect();
    out.push(node.id.clone());
    out
}

/// Outcome of offering a draft event to a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Already stored (SYNC-02): acknowledge without appending.
    Duplicate,
    /// Append with this (normalised) body and these stored labels.
    Accept { draft: EventDraft, labels: Vec<Label> },
    /// Append as rejected with this reason, and audit it (SYNC-03).
    Reject { draft: EventDraft, reason: String },
    /// Malformed beyond storing (bad IDs, wrong run): refuse the request outright.
    Invalid(String),
}

/// Context the Worker supplies about the submitter and the run.
#[derive(Debug, Clone)]
pub struct IngestContext<'a> {
    pub role: Option<Role>,
    pub run_id: &'a str,
    pub revision_id: &'a str,
    pub content_hash: &'a str,
    /// REV-09: runs can't be started from an inactive revision.
    pub revision_inactive: bool,
    pub server_ms: u64,
    /// Wall-clock reported by the device on its most recent connect (SYNC-06).
    pub device_connect_wall_ms: Option<u64>,
    /// MAKE-08: the completion comes from the server's own completion path, after posting.
    pub trusted_completion: bool,
}

/// An order key that can be kept between requests.
pub type OwnedKey = (Hlc, String, String);

fn owned(k: OrderKey<'_>) -> OwnedKey {
    (k.0, k.1.to_string(), k.2.to_string())
}

/// What `ingest` needs to know about a run, kept up to date as events are appended, so checking
/// an event costs about the same in a run of 10 events or 10,000 (PLAT-03: the free plan allows
/// roughly 10 ms of CPU per request). The Run DO stores it next to the log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunIndex {
    /// Always equal to `derive(content, log)`.
    pub state: RunState,
    /// Greatest order key among accepted events.
    pub max_key: Option<OwnedKey>,
    /// Order key of the winning `run.completed` (SYNC-11).
    pub completion_key: Option<OwnedKey>,
    /// Accepted `verify.image_added` event IDs and their verification.
    pub attachments: BTreeMap<String, String>,
    /// Events stored, accepted or rejected.
    pub count: u64,
}

impl RunIndex {
    pub fn build(content: &RevisionContent, events: &[Event]) -> Self {
        let state = derive(content, events);
        let accepted = || events.iter().filter(|e| e.is_accepted());
        let max_key = accepted().map(|e| e.order_key()).max().map(owned);
        let completion_key =
            state.completion.as_ref().and_then(|c| events.iter().find(|e| e.id == c.event_id)).map(|e| owned(e.order_key()));
        let attachments = accepted()
            .filter_map(|e| match &e.body {
                EventBody::ImageAdded { verification_id, .. } => Some((e.id.clone(), verification_id.clone())),
                _ => None,
            })
            .collect();
        Self { state, max_key, completion_key, attachments, count: events.len() as u64 }
    }

    /// Account for an event just appended to the log. Returns `false` when it is ordered before an
    /// event already applied (a change synced late from an offline device): then only a full
    /// derive gets ordering and labels right, so the caller must `build` again from the log.
    #[must_use]
    pub fn push(&mut self, e: &Event) -> bool {
        self.count += 1;
        if !e.is_accepted() {
            return true;
        }
        let key = owned(e.order_key());
        if self.max_key.as_ref().is_some_and(|m| &key < m) {
            return false;
        }
        if let EventBody::ImageAdded { verification_id, .. } = &e.body {
            self.attachments.insert(e.id.clone(), verification_id.clone());
        }
        // The same steps `derive` takes for the event with the greatest order key: it can't be
        // late-synced or superseded, and anything after the completion is kept, not applied.
        let st = &mut self.state;
        if !e.stored_labels.is_empty() {
            st.labels.entry(e.id.clone()).or_default().extend(e.stored_labels.iter().copied());
        }
        if st.completion.is_some() && !e.body.allowed_after_completion() {
            st.post_completion.push(e.id.clone());
            st.labels.entry(e.id.clone()).or_default().insert(Label::PostCompletion);
        } else {
            let completes = matches!(e.body, EventBody::RunCompleted { .. });
            apply(st, e);
            if completes {
                self.completion_key = Some(key.clone());
            }
        }
        self.max_key = Some(key);
        true
    }
}

/// Read access to a run's log for `ingest`: either the log itself, or its `RunIndex`.
trait LogView {
    fn is_duplicate(&self, id: &str) -> bool;
    fn created(&self) -> bool;
    fn current(&self) -> Cow<'_, RunState>;
    fn has_attachment(&self, id: &str, verification_id: &str) -> bool;
    fn completion_key(&self) -> Option<OwnedKey>;
    /// State as of just before `key` (accepted events ordered before it).
    fn state_before(&self, key: &OwnedKey) -> Cow<'_, RunState>;
}

struct FullLog<'a> {
    content: &'a RevisionContent,
    events: &'a [Event],
}

impl LogView for FullLog<'_> {
    fn is_duplicate(&self, id: &str) -> bool {
        self.events.iter().any(|e| e.id == id)
    }
    fn created(&self) -> bool {
        self.events.iter().any(|e| e.is_accepted() && matches!(e.body, EventBody::RunCreated { .. }))
    }
    fn current(&self) -> Cow<'_, RunState> {
        Cow::Owned(derive(self.content, self.events))
    }
    fn has_attachment(&self, id: &str, verification_id: &str) -> bool {
        self.events.iter().any(|e| {
            e.is_accepted() && e.id == id && matches!(&e.body, EventBody::ImageAdded { verification_id: v, .. } if v == verification_id)
        })
    }
    fn completion_key(&self) -> Option<OwnedKey> {
        let st = derive(self.content, self.events);
        let c = st.completion?;
        self.events.iter().find(|e| e.id == c.event_id).map(|e| owned(e.order_key()))
    }
    fn state_before(&self, key: &OwnedKey) -> Cow<'_, RunState> {
        let before: Vec<Event> = self.events.iter().filter(|e| &owned(e.order_key()) < key).cloned().collect();
        Cow::Owned(derive(self.content, &before))
    }
}

struct Indexed<'a> {
    content: &'a RevisionContent,
    index: &'a RunIndex,
    duplicate: bool,
    full_log: &'a dyn Fn() -> Vec<Event>,
}

impl LogView for Indexed<'_> {
    fn is_duplicate(&self, _id: &str) -> bool {
        self.duplicate
    }
    fn created(&self) -> bool {
        self.index.state.created
    }
    fn current(&self) -> Cow<'_, RunState> {
        Cow::Borrowed(&self.index.state)
    }
    fn has_attachment(&self, id: &str, verification_id: &str) -> bool {
        self.index.attachments.get(id).is_some_and(|v| v == verification_id)
    }
    fn completion_key(&self) -> Option<OwnedKey> {
        self.index.completion_key.clone()
    }
    fn state_before(&self, key: &OwnedKey) -> Cow<'_, RunState> {
        // In order (the usual case): the state before it is the current state.
        if self.index.max_key.as_ref().is_none_or(|m| key > m) {
            return Cow::Borrowed(&self.index.state);
        }
        let log = (self.full_log)();
        Cow::Owned(FullLog { content: self.content, events: &log }.state_before(key).into_owned())
    }
}

/// Decide what to do with a submitted event. `existing` is the run's full log.
pub fn ingest(content: &RevisionContent, existing: &[Event], draft: EventDraft, ctx: &IngestContext<'_>) -> Decision {
    ingest_view(content, &FullLog { content, events: existing }, draft, ctx)
}

/// `ingest` against a run's `RunIndex` instead of its whole log. `duplicate` says whether an event
/// with this ID is already stored; `full_log` is only called for an event ordered before ones
/// already applied (a late offline sync). Gives exactly the same decisions as `ingest`.
pub fn ingest_indexed(
    content: &RevisionContent,
    index: &RunIndex,
    duplicate: bool,
    full_log: &dyn Fn() -> Vec<Event>,
    draft: EventDraft,
    ctx: &IngestContext<'_>,
) -> Decision {
    ingest_view(content, &Indexed { content, index, duplicate, full_log }, draft, ctx)
}

fn ingest_view(content: &RevisionContent, log: &dyn LogView, draft: EventDraft, ctx: &IngestContext<'_>) -> Decision {
    if parse_v7(&draft.id).is_none() {
        return Decision::Invalid("event id must be a UUIDv7".into());
    }
    if parse_v7(&draft.device_id).is_none() {
        return Decision::Invalid("device id must be a UUIDv7".into());
    }
    if draft.run_id != ctx.run_id {
        return Decision::Invalid("event belongs to a different run".into());
    }
    if !is_plausible_tz(&draft.tz) {
        return Decision::Invalid("invalid timezone".into());
    }
    if log.is_duplicate(&draft.id) {
        return Decision::Duplicate;
    }

    let mut labels = Vec::new();
    if ctx.device_connect_wall_ms.is_some_and(|w| is_clock_skewed(w, ctx.server_ms)) {
        labels.push(Label::ClockSkew);
    }

    // SEC-04 / SHR-08 / RUN-20: only editors may write anything to a run, including comments.
    if !ctx.role.is_some_and(Role::can_edit) {
        return Decision::Reject { draft, reason: "forbidden: editor access required".into() };
    }

    let mut draft = draft;
    if let Err(reason) = normalise_body(content, &mut draft.body, ctx) {
        return Decision::Reject { draft, reason };
    }

    match (&draft.body, log.created()) {
        (EventBody::RunCreated { .. }, true) => return Decision::Reject { draft, reason: "run already created".into() },
        (EventBody::RunCreated { .. }, false) => return Decision::Accept { draft, labels },
        (_, false) => return Decision::Reject { draft, reason: "run does not exist yet".into() },
        _ => {}
    }

    let key: OwnedKey = (draft.hlc, draft.device_id.clone(), draft.id.clone());

    // References to things that exist anywhere in the log.
    match &draft.body {
        EventBody::ImageRemoved { verification_id, attachment_id, .. } => {
            if !log.has_attachment(attachment_id, verification_id) {
                return Decision::Reject { draft, reason: "unknown image attachment".into() };
            }
        }
        EventBody::CommentEdited { comment_id, .. } | EventBody::CommentHidden { comment_id }
            if !log.current().comments.contains_key(comment_id) =>
        {
            return Decision::Reject { draft, reason: "unknown comment".into() };
        }
        EventBody::CommentAdded { comment_id, .. } if log.current().comments.contains_key(comment_id) => {
            return Decision::Reject { draft, reason: "comment id already used".into() };
        }
        _ => {}
    }

    // SYNC-09: ordered after the run's completion → stored, not applied, not validated against state.
    if !draft.body.allowed_after_completion() && log.completion_key().is_some_and(|c| key > c) {
        return Decision::Accept { draft, labels };
    }

    // Preconditions are checked against the state as of this event's HLC.
    match &draft.body {
        EventBody::NodeCompleted { node_id } => {
            let node = content.find_node(node_id).expect("validated");
            let blockers = log.state_before(&key).node_blockers(node);
            if !blockers.is_empty() {
                return Decision::Reject { draft, reason: format!("node not completable: {} requirement(s) unmet", blockers.len()) };
            }
        }
        EventBody::RunCompleted { .. } => {
            let rem = log.state_before(&key).remaining(content);
            if !rem.is_empty() {
                return Decision::Reject { draft, reason: format!("run not completable: {} item(s) remaining", rem.len()) };
            }
        }
        _ => {}
    }
    Decision::Accept { draft, labels }
}

/// Validate references and normalise all user text and numbers in the body (SEC-01, RUN-16).
fn normalise_body(content: &RevisionContent, body: &mut EventBody, ctx: &IngestContext<'_>) -> Result<(), String> {
    let node_of = |id: &str| content.find_node(id).ok_or_else(|| format!("unknown node {id}"));
    let verification_kind = |node_id: &str, vid: &str| -> Result<VerificationKind, String> {
        let node = node_of(node_id)?;
        node.verification(vid).map(|v| v.kind.clone()).ok_or_else(|| format!("unknown verification {vid}"))
    };
    let check_image = |img: &ImageAttachment| -> Result<(), String> {
        let ok =
            is_tagged_sha256(&img.sha256) && is_tagged_sha256(&img.thumb_sha256) && img.full_sha256.as_deref().is_none_or(is_tagged_sha256);
        ok.then_some(()).ok_or_else(|| "invalid image hash".to_string())
    };
    let text_err = |e: crate::text::TextError| e.to_string();

    match body {
        EventBody::RunCreated { revision_id, content_hash, name, deadline, assignees } => {
            if revision_id != ctx.revision_id || content_hash != ctx.content_hash {
                return Err("run must reference its locked revision and content hash".into());
            }
            if ctx.revision_inactive {
                return Err("revision is inactive".into());
            }
            *name = clean(Field::RunName, name).map_err(text_err)?;
            if let Some(d) = deadline {
                if !is_plausible_tz(&d.tz) {
                    return Err("invalid deadline timezone".into());
                }
            }
            if assignees.len() > 200 {
                return Err("too many assignees".into());
            }
        }
        EventBody::RunRenamed { name } => *name = clean(Field::RunName, name).map_err(text_err)?,
        EventBody::RunDeadlineSet { deadline } => {
            if deadline.as_ref().is_some_and(|d| !is_plausible_tz(&d.tz)) {
                return Err("invalid deadline timezone".into());
            }
        }
        EventBody::RunAssigned { .. } | EventBody::RunUnassigned { .. } | EventBody::RunInactiveSet { .. } => {}
        EventBody::RunCompleted { make } => {
            // MAKE-07/08: runs that touch stock are completed only by the server, after posting.
            let stock = content.make.as_ref().is_some_and(|m| m.touches_stock());
            if stock && !ctx.trusted_completion {
                return Err("a run that makes or uses parts is completed from its completion screen, online".into());
            }
            if make.is_some() != (stock && ctx.trusted_completion) {
                return Err("unexpected stock outcome".into());
            }
        }
        EventBody::PartSet { node_id, verification_id, picks } => {
            if !matches!(verification_kind(node_id, verification_id)?, VerificationKind::Part) {
                return Err("verification is not a part check".into());
            }
            if picks.len() > crate::event::MAX_PART_PICKS {
                return Err("too many picks".into());
            }
            for p in picks.iter_mut() {
                let long = |s: &Option<String>| s.as_ref().is_some_and(|s| s.trim().is_empty() || s.len() > 200);
                if p.item_id.is_some() == p.code.is_some() || long(&p.item_id) || long(&p.code) {
                    return Err("each pick is one stock item or one scanned code".into());
                }
                if let Some(c) = &mut p.code {
                    *c = c.trim().to_string();
                }
                let q = crate::inv::qty::Qty::parse(p.qty.trim())
                    .filter(|q| q.is_positive())
                    .ok_or("pick quantities must be more than zero")?;
                p.qty = q.to_string();
            }
        }
        EventBody::NodeCompleted { node_id } | EventBody::NodeUndone { node_id } => {
            node_of(node_id)?;
        }
        EventBody::NodeSkipped { node_id, reason } => {
            node_of(node_id)?;
            *reason = clean(Field::SkipReason, reason).map_err(text_err)?;
        }
        EventBody::CheckboxSet { node_id, verification_id, .. } => {
            if !matches!(verification_kind(node_id, verification_id)?, VerificationKind::Checkbox) {
                return Err("verification is not a checkbox".into());
            }
        }
        EventBody::NumberSet { node_id, verification_id, value } => {
            if !matches!(verification_kind(node_id, verification_id)?, VerificationKind::Number { .. }) {
                return Err("verification is not a number".into());
            }
            if let Some(v) = value {
                *v = Decimal::parse(v).ok_or("value is not a number")?.canonical();
            }
        }
        EventBody::TextCommitted { node_id, verification_id, text } => {
            if !matches!(verification_kind(node_id, verification_id)?, VerificationKind::Text) {
                return Err("verification is not text".into());
            }
            *text = clean(Field::TextVerification, text).map_err(text_err)?;
        }
        EventBody::ImageAdded { node_id, verification_id, image } => {
            if !matches!(verification_kind(node_id, verification_id)?, VerificationKind::Image) {
                return Err("verification is not an image".into());
            }
            check_image(image)?;
        }
        EventBody::ImageRemoved { node_id, verification_id, .. } => {
            verification_kind(node_id, verification_id)?;
        }
        EventBody::CommentAdded { node_id, text, images, .. } => {
            node_of(node_id)?;
            *text = clean(Field::Comment, text).map_err(text_err)?;
            if images.len() > 20 {
                return Err("too many comment images".into());
            }
            images.iter().try_for_each(check_image)?;
        }
        EventBody::CommentEdited { text, .. } => *text = clean(Field::Comment, text).map_err(text_err)?,
        EventBody::CommentHidden { .. } => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests;
