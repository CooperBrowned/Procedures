use super::*;
use crate::event::{Deadline, EventStatus};
use crate::ids::uuid_v7;
use crate::revision::fixtures::{node, number, v};
use proptest::prelude::*;

const RUN: &str = "run-1";
const REV: &str = "rev-a";

fn content() -> RevisionContent {
    RevisionContent {
        make: None,
        steps: vec![
            node(
                "s1",
                vec![v("chk", false, VerificationKind::Checkbox), v("opt", true, VerificationKind::Text)],
                vec![node("s1.1", vec![v("num", false, number(Some("1.0"), Some("2.5")))], vec![]), node("s1.2", vec![], vec![])],
            ),
            node("s2", vec![v("txt", false, VerificationKind::Text), v("img", false, VerificationKind::Image)], vec![]),
        ],
    }
}

fn id(n: u64) -> String {
    uuid_v7(1_700_000_000_000 + n, &[n as u8; 10]).to_string()
}

fn device(n: u8) -> String {
    uuid_v7(1, &[n; 10]).to_string()
}

fn img(n: u8) -> ImageAttachment {
    let h = |x: u8| format!("sha256:{}", format!("{x:02x}").repeat(32));
    ImageAttachment { sha256: h(n), thumb_sha256: h(n.wrapping_add(100)), full_sha256: None }
}

/// A run log plus the context the Worker would supply.
struct Harness {
    content: RevisionContent,
    events: Vec<Event>,
    next_id: u64,
    role: Option<Role>,
    revision_inactive: bool,
    connect_wall: Option<u64>,
    now: u64,
}

impl Harness {
    fn new() -> Self {
        let mut h = Self {
            content: content(),
            events: vec![],
            next_id: 0,
            role: Some(Role::Editor),
            revision_inactive: false,
            connect_wall: None,
            now: 10_000,
        };
        let hash = h.content.content_hash();
        let d = h.draft(
            1,
            1,
            EventBody::RunCreated { revision_id: REV.into(), content_hash: hash, name: "Run".into(), deadline: None, assignees: vec![] },
        );
        assert!(matches!(h.submit(d), Decision::Accept { .. }));
        h
    }

    fn draft(&mut self, dev: u8, hlc_ms: u64, body: EventBody) -> EventDraft {
        self.next_id += 1;
        EventDraft {
            id: id(self.next_id),
            run_id: RUN.into(),
            device_id: device(dev),
            hlc: Hlc::new(hlc_ms, 0),
            wall_ms: hlc_ms,
            tz: "America/New_York".into(),
            body,
        }
    }

    fn submit(&mut self, d: EventDraft) -> Decision {
        let ctx = IngestContext {
            role: self.role,
            run_id: RUN,
            revision_id: REV,
            content_hash: &self.content.content_hash(),
            revision_inactive: self.revision_inactive,
            server_ms: self.now,
            device_connect_wall_ms: self.connect_wall,
            trusted_completion: false,
        };
        let decision = ingest(&self.content, &self.events, d, &ctx);
        self.now += 1;
        let sealed = match &decision {
            Decision::Accept { draft, labels } => {
                Some(Event::seal(draft.clone(), self.events.last(), "user-1".into(), self.now, EventStatus::Accepted, labels.clone()))
            }
            Decision::Reject { draft, reason } => Some(Event::seal(
                draft.clone(),
                self.events.last(),
                "user-1".into(),
                self.now,
                EventStatus::Rejected(reason.clone()),
                vec![],
            )),
            _ => None,
        };
        self.events.extend(sealed);
        decision
    }

    /// Submit and require acceptance; returns the event ID.
    fn ok(&mut self, dev: u8, hlc_ms: u64, body: EventBody) -> String {
        let d = self.draft(dev, hlc_ms, body);
        let eid = d.id.clone();
        match self.submit(d) {
            Decision::Accept { .. } => eid,
            other => panic!("expected accept, got {other:?}"),
        }
    }

    fn rejected(&mut self, dev: u8, hlc_ms: u64, body: EventBody) -> String {
        let d = self.draft(dev, hlc_ms, body);
        match self.submit(d) {
            Decision::Reject { reason, .. } => reason,
            other => panic!("expected reject, got {other:?}"),
        }
    }

    fn state(&self) -> RunState {
        derive(&self.content, &self.events)
    }
}

fn complete(n: &str) -> EventBody {
    EventBody::NodeCompleted { node_id: n.into() }
}
fn skip(n: &str, reason: &str) -> EventBody {
    EventBody::NodeSkipped { node_id: n.into(), reason: reason.into() }
}
fn undo(n: &str) -> EventBody {
    EventBody::NodeUndone { node_id: n.into() }
}
fn check(n: &str, vid: &str, checked: bool) -> EventBody {
    EventBody::CheckboxSet { node_id: n.into(), verification_id: vid.into(), checked }
}
fn num(n: &str, vid: &str, value: &str) -> EventBody {
    EventBody::NumberSet { node_id: n.into(), verification_id: vid.into(), value: Some(value.into()) }
}
fn text(n: &str, vid: &str, t: &str) -> EventBody {
    EventBody::TextCommitted { node_id: n.into(), verification_id: vid.into(), text: t.into() }
}
fn add_img(n: &str, vid: &str, i: u8) -> EventBody {
    EventBody::ImageAdded { node_id: n.into(), verification_id: vid.into(), image: img(i) }
}

/// Drive everything to a completable state, starting at HLC `t`.
fn fill_everything(h: &mut Harness, t: u64) {
    h.ok(1, t, num("s1.1", "num", "2.0"));
    h.ok(1, t + 1, complete("s1.1"));
    h.ok(1, t + 2, complete("s1.2"));
    h.ok(1, t + 3, check("s1", "chk", true));
    h.ok(1, t + 4, complete("s1"));
    h.ok(1, t + 5, text("s2", "txt", "lot 42"));
    h.ok(1, t + 6, add_img("s2", "img", 1));
    h.ok(1, t + 7, complete("s2"));
}

#[test]
fn run_11_required_verification_and_substeps_block_completion() {
    let mut h = Harness::new();
    assert!(h.rejected(1, 10, complete("s1.1")).contains("not completable"));
    h.ok(1, 11, num("s1.1", "num", "1.5"));
    h.ok(1, 12, complete("s1.1"));
    h.ok(1, 13, check("s1", "chk", true));
    // s1.2 still unresolved
    assert!(h.rejected(1, 14, complete("s1")).contains("not completable"));
    h.ok(1, 15, complete("s1.2"));
    // optional text verification on s1 does not block
    h.ok(1, 16, complete("s1"));
}

#[test]
fn edit_12_zero_verification_node_completes_directly() {
    let mut h = Harness::new();
    h.ok(1, 10, complete("s1.2"));
    assert!(h.state().node_status("s1.2").is_resolved());
}

#[test]
fn run_12_undo_redo_any_number_of_times() {
    let mut h = Harness::new();
    let mut t = 10;
    for _ in 0..5 {
        h.ok(1, t, complete("s1.2"));
        h.ok(1, t + 1, undo("s1.2"));
        t += 2;
    }
    h.ok(1, t, skip("s1.2", "n/a"));
    let st = h.state();
    assert!(matches!(st.node_status("s1.2"), NodeStatus::Skipped { reason, .. } if reason == "n/a"));
    assert_eq!(h.events.len(), 12);
}

#[test]
fn run_12_undo_keeps_verification_values() {
    let mut h = Harness::new();
    h.ok(1, 10, num("s1.1", "num", "2"));
    h.ok(1, 11, complete("s1.1"));
    h.ok(1, 12, undo("s1.1"));
    let st = h.state();
    assert_eq!(st.verifications["num"].number.as_deref(), Some("2"));
    assert_eq!(st.node_status("s1.1"), &NodeStatus::Unresolved);
}

#[test]
fn run_13_skip_needs_reason_and_cascades_to_unresolved_substeps() {
    let mut h = Harness::new();
    assert!(h.rejected(1, 10, skip("s1", "   ")).contains("must not be empty"));
    h.ok(1, 11, complete("s1.2"));
    let targets = skip_targets(&h.content, &h.state(), "s1");
    assert_eq!(targets, ["s1.1", "s1"]);
    for (i, n) in targets.iter().enumerate() {
        h.ok(1, 12 + i as u64, skip(n, "meter broken"));
    }
    let st = h.state();
    assert!(matches!(st.node_status("s1.2"), NodeStatus::Completed { .. }));
    assert!(matches!(st.node_status("s1.1"), NodeStatus::Skipped { .. }));
}

#[test]
fn run_16_number_canonical_out_of_range_flags_but_does_not_block() {
    let mut h = Harness::new();
    assert!(h.rejected(1, 10, num("s1.1", "num", "abc")).contains("not a number"));
    h.ok(1, 11, num("s1.1", "num", "+03.50"));
    let st = h.state();
    assert_eq!(st.verifications["num"].number.as_deref(), Some("3.50"));
    assert_eq!(st.issues(&h.content), [Issue::OutOfRange { node_id: "s1.1".into(), verification_id: "num".into(), value: "3.50".into() }]);
    h.ok(1, 12, complete("s1.1"));
    // RUN-23 [ASSUMED]: correcting into range clears the flag.
    h.ok(1, 13, num("s1.1", "num", "2.50"));
    assert!(h.state().issues(&h.content).is_empty());
}

#[test]
fn run_type_mismatch_and_unknown_refs_rejected() {
    let mut h = Harness::new();
    assert!(h.rejected(1, 10, check("s1.1", "num", true)).contains("not a checkbox"));
    assert!(h.rejected(1, 11, complete("nope")).contains("unknown node"));
    assert!(h.rejected(1, 12, check("s2", "chk", true)).contains("unknown verification"));
}

#[test]
fn run_06_remaining_list_until_everything_resolved() {
    let mut h = Harness::new();
    assert_eq!(h.state().remaining(&h.content).len(), 4);
    assert!(h.rejected(1, 5, EventBody::RunCompleted { make: None }).contains("4 item(s)"));
    fill_everything(&mut h, 10);
    assert!(h.state().remaining(&h.content).is_empty());
    h.ok(1, 100, EventBody::RunCompleted { make: None });
    let st = h.state();
    assert!(st.is_completed());
    assert_eq!(st.progress(), Progress { total: 4, completed: 4, skipped: 0 });
}

#[test]
fn run_07_completed_run_ignores_inputs_but_accepts_comments() {
    let mut h = Harness::new();
    fill_everything(&mut h, 10);
    h.ok(1, 100, EventBody::RunCompleted { make: None });
    let late = h.ok(1, 101, undo("s2"));
    h.ok(
        1,
        102,
        EventBody::CommentAdded { node_id: "s2".into(), comment_id: "c1".into(), text: "looked fine".into(), images: vec![img(9)] },
    );
    let st = h.state();
    assert!(st.node_status("s2").is_resolved());
    assert_eq!(st.post_completion, std::slice::from_ref(&late));
    assert!(st.labels_for(&late).any(|l| l == Label::PostCompletion));
    assert_eq!(st.comments["c1"].versions, ["looked fine"]);
}

#[test]
fn run_20_viewers_cannot_comment() {
    let mut h = Harness::new();
    h.role = Some(Role::Viewer);
    let r = h.rejected(1, 10, EventBody::CommentAdded { node_id: "s1".into(), comment_id: "c".into(), text: "hi".into(), images: vec![] });
    assert!(r.contains("forbidden"));
    assert!(h.state().comments.is_empty());
}

#[test]
fn run_21_comment_edit_and_hide_keep_history() {
    let mut h = Harness::new();
    h.ok(1, 10, EventBody::CommentAdded { node_id: "s1".into(), comment_id: "c".into(), text: "v1".into(), images: vec![] });
    h.ok(1, 11, EventBody::CommentEdited { comment_id: "c".into(), text: "v2".into() });
    h.ok(1, 12, EventBody::CommentHidden { comment_id: "c".into() });
    let c = &h.state().comments["c"];
    assert_eq!(c.versions, ["v1", "v2"]);
    assert!(c.hidden);
    assert!(h.rejected(1, 13, EventBody::CommentHidden { comment_id: "zzz".into() }).contains("unknown comment"));
}

#[test]
fn shr_08_revoked_user_events_rejected_not_dropped() {
    let mut h = Harness::new();
    h.role = None;
    h.rejected(1, 10, check("s1", "chk", true));
    let last = h.events.last().unwrap();
    assert!(matches!(&last.status, EventStatus::Rejected(r) if r.contains("forbidden")));
    assert!(!h.state().verifications["chk"].checked);
}

#[test]
fn rev_09_run_from_inactive_revision_refused() {
    let content = content();
    let hash = content.content_hash();
    let d = EventDraft {
        id: id(1),
        run_id: RUN.into(),
        device_id: device(1),
        hlc: Hlc::new(1, 0),
        wall_ms: 1,
        tz: "UTC".into(),
        body: EventBody::RunCreated {
            revision_id: REV.into(),
            content_hash: hash.clone(),
            name: "r".into(),
            deadline: Some(Deadline { utc_ms: 0, tz: "UTC".into() }),
            assignees: vec![],
        },
    };
    let ctx = IngestContext {
        role: Some(Role::Editor),
        run_id: RUN,
        revision_id: REV,
        content_hash: &hash,
        revision_inactive: true,
        server_ms: 0,
        device_connect_wall_ms: None,
        trusted_completion: false,
    };
    assert!(matches!(ingest(&content, &[], d, &ctx), Decision::Reject { reason, .. } if reason.contains("inactive")));
}

#[test]
fn run_02_run_must_match_locked_revision_hash() {
    let content = content();
    let d = EventDraft {
        id: id(1),
        run_id: RUN.into(),
        device_id: device(1),
        hlc: Hlc::new(1, 0),
        wall_ms: 1,
        tz: "UTC".into(),
        body: EventBody::RunCreated {
            revision_id: REV.into(),
            content_hash: "sha256:bogus".into(),
            name: "r".into(),
            deadline: None,
            assignees: vec![],
        },
    };
    let hash = content.content_hash();
    let ctx = IngestContext {
        role: Some(Role::Editor),
        run_id: RUN,
        revision_id: REV,
        content_hash: &hash,
        revision_inactive: false,
        server_ms: 0,
        device_connect_wall_ms: None,
        trusted_completion: false,
    };
    assert!(matches!(ingest(&content, &[], d, &ctx), Decision::Reject { .. }));
}

#[test]
fn sync_02_replay_is_idempotent() {
    let mut h = Harness::new();
    let d = h.draft(1, 10, check("s1", "chk", true));
    assert!(matches!(h.submit(d.clone()), Decision::Accept { .. }));
    assert_eq!(h.submit(d), Decision::Duplicate);
    assert_eq!(h.events.len(), 2);
}

#[test]
fn sync_06_clock_skew_labelled() {
    let mut h = Harness::new();
    h.connect_wall = Some(h.now + 60 * 60 * 1000);
    let e = h.ok(1, 10, check("s1", "chk", true));
    assert!(h.state().labels_for(&e).any(|l| l == Label::ClockSkew));
}

#[test]
fn rt_03_concurrent_image_adds_both_kept_and_removal_keeps_history() {
    let mut h = Harness::new();
    let a = h.ok(1, 10, add_img("s2", "img", 1));
    h.ok(2, 10, add_img("s2", "img", 2));
    assert_eq!(h.state().verifications["img"].images.len(), 2);
    h.ok(1, 11, EventBody::ImageRemoved { node_id: "s2".into(), verification_id: "img".into(), attachment_id: a.clone() });
    let imgs = &h.state().verifications["img"].images;
    assert_eq!(imgs.len(), 1);
    assert_eq!(imgs[0].image, img(2));
    assert!(h.events.iter().any(|e| e.id == a));
    assert!(h
        .rejected(1, 12, EventBody::ImageRemoved { node_id: "s2".into(), verification_id: "img".into(), attachment_id: "nope".into() })
        .contains("unknown image"));
}

#[test]
fn rt_06_offline_text_edits_greatest_hlc_wins_loser_superseded() {
    let mut h = Harness::new();
    // Device 2 edited later (HLC 20) and syncs first; device 1's earlier edit (HLC 15) arrives after.
    let newer = h.ok(2, 20, text("s2", "txt", "from device 2"));
    let older = h.ok(1, 15, text("s2", "txt", "from device 1"));
    let st = h.state();
    assert_eq!(st.verifications["txt"].text, "from device 2");
    assert!(st.labels_for(&older).any(|l| l == Label::Superseded));
    assert!(!st.labels_for(&newer).any(|l| l == Label::Superseded));
}

#[test]
fn sync_08_late_synced_events_merge_and_are_labelled() {
    let mut h = Harness::new();
    fill_everything(&mut h, 10);
    h.ok(1, 100, EventBody::RunCompleted { make: None });
    // Offline comment-free input from before completion arrives after it.
    let late = h.ok(2, 50, check("s1", "chk", true));
    let st = h.state();
    assert!(st.labels_for(&late).any(|l| l == Label::LateSynced));
    assert!(st.post_completion.is_empty());
}

#[test]
fn sync_10_late_undo_creates_discrepancy_but_run_stays_completed() {
    let mut h = Harness::new();
    fill_everything(&mut h, 10);
    h.ok(1, 100, EventBody::RunCompleted { make: None });
    h.ok(2, 90, undo("s1.2"));
    let st = h.state();
    assert!(st.is_completed());
    let issues = st.issues(&h.content);
    assert!(issues.contains(&Issue::Discrepancy { node_id: "s1.2".into() }));
    // s1 is completed but now has an unresolved substep → also a discrepancy.
    assert!(issues.contains(&Issue::Discrepancy { node_id: "s1".into() }));
}

#[test]
fn sync_11_lowest_hlc_completion_wins() {
    let mut h = Harness::new();
    fill_everything(&mut h, 10);
    let first_synced = h.ok(1, 200, EventBody::RunCompleted { make: None });
    let earlier = h.ok(2, 150, EventBody::RunCompleted { make: None });
    let st = h.state();
    assert_eq!(st.completion.as_ref().unwrap().event_id, earlier);
    assert_eq!(st.post_completion, [first_synced]);
}

#[test]
fn run_14_events_record_who_when_where() {
    let mut h = Harness::new();
    h.ok(3, 10, check("s1", "chk", true));
    let e = h.events.last().unwrap();
    assert_eq!(e.actor_user_id, "user-1");
    assert_eq!(e.device_id, device(3));
    assert_eq!(e.tz, "America/New_York");
    assert!(e.received_ms > 0);
    assert_eq!(crate::event::verify_chain(&h.events).unwrap(), e.hash);
    // HIST-03: the stored log checks as written; a changed byte is caught at its event.
    let mut texts: Vec<String> = h.events.iter().map(|e| serde_json::to_string(e).unwrap()).collect();
    fn refs(t: &[String]) -> Vec<&str> {
        t.iter().map(String::as_str).collect()
    }
    assert_eq!(crate::event::verify_stored(&refs(&texts)).unwrap(), e.hash);
    let last = texts.len() - 1;
    texts[last] = texts[last].replace("America/New_York", "America/Chicago");
    assert_eq!(crate::event::verify_stored(&refs(&texts)), Err(texts.len() as u64));
}

#[test]
fn run_23_issue_count_combines_kinds() {
    let mut h = Harness::new();
    h.ok(1, 10, num("s1.1", "num", "9"));
    h.ok(1, 11, skip("s2", "no camera"));
    let issues = h.state().issues(&h.content);
    assert_eq!(issues.len(), 2);
}

#[test]
fn invalid_ids_refused_outright() {
    let mut h = Harness::new();
    let mut d = h.draft(1, 10, check("s1", "chk", true));
    d.id = "not-a-uuid".into();
    assert!(matches!(h.submit(d), Decision::Invalid(_)));
    let mut d = h.draft(1, 10, check("s1", "chk", true));
    d.run_id = "other".into();
    assert!(matches!(h.submit(d), Decision::Invalid(_)));
}

// RT-01..02: whatever order the server receives a set of accepted events in, the derived
// values are identical, and every submitted value is retained in the log.
fn arb_body() -> impl Strategy<Value = EventBody> {
    prop_oneof![
        any::<bool>().prop_map(|b| check("s1", "chk", b)),
        (0u32..400).prop_map(|n| num("s1.1", "num", &format!("{}.{}", n / 100, n % 100))),
        "[a-z]{1,8}".prop_map(|t| text("s2", "txt", &t)),
        (0u8..50).prop_map(|i| add_img("s2", "img", i)),
        Just(complete("s1.2")),
        Just(undo("s1.2")),
        Just(skip("s1.2", "x")),
    ]
}

proptest! {
    #[test]
    fn rt_01_derived_state_is_independent_of_arrival_order(
        items in prop::collection::vec((0u8..3, 1u64..50, arb_body()), 1..40),
        seed in any::<u64>(),
    ) {
        let content = content();
        let hash = content.content_hash();
        let created = EventDraft { id: id(0), run_id: RUN.into(), device_id: device(9), hlc: Hlc::new(0, 0), wall_ms: 0, tz: "UTC".into(),
            body: EventBody::RunCreated { revision_id: REV.into(), content_hash: hash, name: "r".into(), deadline: None, assignees: vec![] } };
        let drafts: Vec<EventDraft> = items.into_iter().enumerate().map(|(i, (dev, ms, body))| EventDraft {
            id: id(i as u64 + 1), run_id: RUN.into(), device_id: device(dev), hlc: Hlc::new(ms, 0), wall_ms: ms, tz: "UTC".into(), body,
        }).collect();

        let seal_all = |order: &[EventDraft]| {
            let mut log: Vec<Event> = Vec::new();
            for d in std::iter::once(&created).chain(order) {
                let e = Event::seal(d.clone(), log.last(), "u".into(), 0, EventStatus::Accepted, vec![]);
                log.push(e);
            }
            log
        };
        let a = derive(&content, &seal_all(&drafts));
        let mut shuffled = drafts.clone();
        let mut s = seed | 1;
        for i in (1..shuffled.len()).rev() {
            s ^= s << 13; s ^= s >> 7; s ^= s << 17;
            shuffled.swap(i, (s % (i as u64 + 1)) as usize);
        }
        let log_b = seal_all(&shuffled);
        let b = derive(&content, &log_b);
        prop_assert_eq!(&a.nodes, &b.nodes);
        prop_assert_eq!(
            a.verifications.iter().map(|(k, v)| (k.clone(), v.checked, v.number.clone(), v.text.clone(), v.images.len())).collect::<Vec<_>>(),
            b.verifications.iter().map(|(k, v)| (k.clone(), v.checked, v.number.clone(), v.text.clone(), v.images.len())).collect::<Vec<_>>()
        );
        // Nothing discarded: every draft is in the log.
        prop_assert_eq!(log_b.len(), drafts.len() + 1);
    }
}
