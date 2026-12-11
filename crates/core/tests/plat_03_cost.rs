//! PLAT-03: the Workers Free plan allows roughly 10 ms of CPU per request. Checking and applying
//! an event with `ingest_indexed` + `RunIndex::push` must cost about the same in a long run as in
//! a short one, so offline syncs into big runs stay inside the limit.
//!
//! Timing is compared within one process (long run vs short run), not against wall-clock
//! numbers, so the test is meaningful in debug builds and on slow CI machines. Run with
//! `--nocapture` to see the absolute numbers.

use procedures_core::access::Role;
use procedures_core::event::{Event, EventDraft, EventStatus};
use procedures_core::revision::RevisionContent;
use procedures_core::run::{ingest, ingest_indexed, Decision, IngestContext, RunIndex};
use std::time::{Duration, Instant};

const CONTENT: &str = r#"{"steps":[
  {"id":"s1","title":"Measure","instructions":"","images":[],"verifications":[
    {"id":"num","label":"R","optional":false,"kind":{"type":"number","min":"1.0","max":"2.5","unit":"Ω","target":null,"decimals":null}}],
   "children":[{"id":"s1a","title":"Lot","instructions":"","images":[],"verifications":[
    {"id":"txt","label":"Lot","optional":false,"kind":{"type":"text"}}],"children":[]}]},
  {"id":"s2","title":"Weigh","instructions":"","images":[],"verifications":[
    {"id":"chk","label":"Done","optional":false,"kind":{"type":"checkbox"}}],"children":[]}]}"#;
const RUN: &str = "01900000-0000-7000-8000-000000000001";
const DEV: &str = "01900000-0000-7000-8000-00000000dddd";

fn id(n: u64) -> String {
    format!("01900000-0000-7000-8000-{n:012x}")
}

fn draft(n: u64, body: &str) -> EventDraft {
    let t = 1_800_000_000_000u64 + n;
    serde_json::from_str(&format!(
        r#"{{"id":"{}","run_id":"{RUN}","device_id":"{DEV}","hlc":{{"ms":{t},"c":0}},"wall_ms":{t},"tz":"UTC",{body}}}"#,
        id(n)
    ))
    .unwrap()
}

fn body(n: u64) -> String {
    match n % 4 {
        0 => r#""type":"verify.checkbox_set","payload":{"node_id":"s2","verification_id":"chk","checked":true}"#.into(),
        1 => r#""type":"verify.text_committed","payload":{"node_id":"s1a","verification_id":"txt","text":"lot 42"}"#.into(),
        2 => format!(
            r#""type":"comment.added","payload":{{"node_id":"s1","comment_id":"{}","text":"a comment","images":[]}}"#,
            id(5_000_000 + n)
        ),
        _ => r#""type":"node.completed","payload":{"node_id":"s2"}"#.into(),
    }
}

/// A run of `size` events, built with the reference `ingest` so it's exactly what a DO would hold.
fn run_of(content: &RevisionContent, hash: &str, size: u64) -> (Vec<Event>, RunIndex) {
    let ctx = IngestContext {
        role: Some(Role::Editor),
        run_id: RUN,
        revision_id: "rev",
        content_hash: hash,
        revision_inactive: false,
        server_ms: 0,
        device_connect_wall_ms: None,
        trusted_completion: false,
    };
    let mut log: Vec<Event> = Vec::new();
    let mut index = RunIndex::build(content, &log);
    let created = format!(
        r#""type":"run.created","payload":{{"revision_id":"rev","content_hash":"{hash}","name":"","deadline":null,"assignees":[]}}"#
    );
    for n in 1..=size {
        let b = if n == 1 { created.clone() } else { body(n) };
        let d = draft(n, &b);
        let full = || log.clone();
        let e = match ingest_indexed(content, &index, false, &full, d, &ctx) {
            Decision::Accept { draft, labels } => Event::seal(draft, log.last(), "u".into(), 0, EventStatus::Accepted, labels),
            Decision::Reject { draft, reason } => Event::seal(draft, log.last(), "u".into(), 0, EventStatus::Rejected(reason), vec![]),
            other => panic!("{other:?}"),
        };
        assert!(index.push(&e), "built in order");
        log.push(e);
    }
    (log, index)
}

/// Time to check and apply a batch of 50 new events (one sync request), best of `reps`.
fn batch_cost(content: &RevisionContent, hash: &str, log: &[Event], index: &RunIndex, indexed: bool) -> Duration {
    let ctx = IngestContext {
        role: Some(Role::Editor),
        run_id: RUN,
        revision_id: "rev",
        content_hash: hash,
        revision_inactive: false,
        server_ms: 0,
        device_connect_wall_ms: None,
        trusted_completion: false,
    };
    let start_n = log.len() as u64 + 1;
    let mut best = Duration::MAX;
    for _ in 0..5 {
        let mut idx = index.clone();
        let mut tail: Vec<Event> = Vec::new();
        let mut last = log.last().cloned();
        let t = Instant::now();
        for n in start_n..start_n + 50 {
            let d = draft(n, &body(n));
            let decision = if indexed {
                let full = || log.to_vec();
                ingest_indexed(content, &idx, false, &full, d, &ctx)
            } else {
                let all: Vec<Event> = log.iter().chain(tail.iter()).cloned().collect();
                ingest(content, &all, d, &ctx)
            };
            let Decision::Accept { draft, labels } = decision else { panic!("rejected") };
            let e = Event::seal(draft, last.as_ref(), "u".into(), 0, EventStatus::Accepted, labels);
            assert!(idx.push(&e));
            last = Some(e.clone());
            tail.push(e);
        }
        best = best.min(t.elapsed());
    }
    best
}

#[test]
fn plat_03_ingest_cost_does_not_grow_with_run_length() {
    let content: RevisionContent = serde_json::from_str(CONTENT).unwrap();
    let hash = content.content_hash();
    let (short_log, short_idx) = run_of(&content, &hash, 100);
    let (long_log, long_idx) = run_of(&content, &hash, 5_000);

    let short = batch_cost(&content, &hash, &short_log, &short_idx, true);
    let long = batch_cost(&content, &hash, &long_log, &long_idx, true);
    let reference = batch_cost(&content, &hash, &long_log, &long_idx, false);
    println!("50-event batch: run of 100 → {short:?}; run of 5,000 → {long:?} (full re-derive would take {reference:?})");

    // What the DO reads on wake-up instead of the whole log: the stored index.
    let json = serde_json::to_string(&long_idx).unwrap();
    let t = Instant::now();
    let back: RunIndex = serde_json::from_str(&json).unwrap();
    let load = t.elapsed();
    assert_eq!(back, long_idx);
    println!("stored index for 5,000 events: {} KB, parsed in {load:?}", json.len() / 1024);

    // Roughly flat: allow generous noise, but nothing like the 50× growth of the old path.
    assert!(long <= short * 4 + Duration::from_millis(2), "indexed ingest grew with run length: {short:?} → {long:?}");
    assert!(long * 10 < reference, "indexed ingest should be far cheaper than re-deriving: {long:?} vs {reference:?}");
}
