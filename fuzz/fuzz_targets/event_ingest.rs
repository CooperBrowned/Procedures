//! SEC-09: decoding untrusted event JSON and running it through ingest and the reducer must
//! never panic, whatever arrives from a client.
#![no_main]

use libfuzzer_sys::fuzz_target;
use procedures_core::access::Role;
use procedures_core::event::{Event, EventDraft, EventStatus};
use procedures_core::revision::RevisionContent;
use procedures_core::run::{derive, ingest, Decision, IngestContext};

const CONTENT: &str = r#"{"steps":[
  {"id":"s1","title":"Measure","instructions":"","images":[],"verifications":[
    {"id":"num","label":"R","optional":false,"kind":{"type":"number","min":"1.0","max":"2.5","unit":"Ω","target":null,"decimals":null}},
    {"id":"img","label":"Photo","optional":true,"kind":{"type":"image"}}],
   "children":[{"id":"s1a","title":"Lot","instructions":"","images":[],"verifications":[
    {"id":"txt","label":"Lot","optional":false,"kind":{"type":"text"}}],"children":[]}]},
  {"id":"s2","title":"Weigh","instructions":"","images":[],"verifications":[
    {"id":"chk","label":"Done","optional":false,"kind":{"type":"checkbox"}}],"children":[]}]}"#;

fuzz_target!(|data: &[u8]| {
    let content: RevisionContent = serde_json::from_str(CONTENT).unwrap();
    let hash = content.content_hash();
    let Ok(drafts) = serde_json::from_slice::<Vec<EventDraft>>(data) else {
        let _ = serde_json::from_slice::<EventDraft>(data);
        return;
    };
    let mut log: Vec<Event> = Vec::new();
    for (i, draft) in drafts.into_iter().enumerate().take(200) {
        let run_id = draft.run_id.clone();
        let ctx = IngestContext {
            role: Some(if i % 7 == 6 { Role::Viewer } else { Role::Editor }),
            run_id: &run_id,
            revision_id: "rev",
            content_hash: &hash,
            revision_inactive: false,
            server_ms: 1_800_000_000_000,
            device_connect_wall_ms: Some(1_800_000_000_000),
            // Both completion paths: from a device, and the server's own after posting stock.
            trusted_completion: i % 5 == 4,
        };
        match ingest(&content, &log, draft, &ctx) {
            Decision::Accept { draft, labels } => {
                let e = Event::seal(draft, log.last(), "user".into(), 1_800_000_000_000, EventStatus::Accepted, labels);
                log.push(e);
            }
            Decision::Reject { draft, reason } => {
                let e = Event::seal(draft, log.last(), "user".into(), 1_800_000_000_000, EventStatus::Rejected(reason), vec![]);
                log.push(e);
            }
            Decision::Duplicate | Decision::Invalid(_) => {}
        }
    }
    let _ = derive(&content, &log);
});
