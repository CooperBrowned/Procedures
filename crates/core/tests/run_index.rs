//! PLAT-03: `ingest_indexed` + `RunIndex::push` (what the Run DO uses, cheap per event) must give
//! exactly the same decisions and state as `ingest` + `derive` over the whole log (the reference),
//! for any mix of in-order, late-synced, duplicate, rejected and post-completion events.

use procedures_core::access::Role;
use procedures_core::event::{Event, EventDraft, EventStatus};
use procedures_core::revision::RevisionContent;
use procedures_core::run::{derive, ingest, ingest_indexed, Decision, IngestContext, RunIndex};
use proptest::prelude::*;

const CONTENT: &str = r#"{"steps":[
  {"id":"s1","title":"Measure","instructions":"","images":[],"verifications":[
    {"id":"num","label":"R","optional":false,"kind":{"type":"number","min":"1.0","max":"2.5","unit":"Ω","target":null,"decimals":null}},
    {"id":"img","label":"Photo","optional":true,"kind":{"type":"image"}}],
   "children":[{"id":"s1a","title":"Lot","instructions":"","images":[],"verifications":[
    {"id":"txt","label":"Lot","optional":false,"kind":{"type":"text"}}],"children":[]}]},
  {"id":"s2","title":"Weigh","instructions":"","images":[],"verifications":[
    {"id":"chk","label":"Done","optional":false,"kind":{"type":"checkbox"}}],"children":[]}]}"#;
const RUN: &str = "01900000-0000-7000-8000-000000000001";
const SHA: &str = "sha256:0000000000000000000000000000000000000000000000000000000000000001";

fn id(n: u64) -> String {
    format!("01900000-0000-7000-8000-{n:012x}")
}

/// (kind, event id, device, hlc ms, extra) → draft JSON.
fn draft_json(kind: u8, eid: u64, dev: u64, ms: u64, extra: u64, hash: &str) -> String {
    let body = match kind {
        0 => r#""type":"verify.checkbox_set","payload":{"node_id":"s2","verification_id":"chk","checked":true}"#.to_string(),
        1 => format!(
            r#""type":"verify.number_set","payload":{{"node_id":"s1","verification_id":"num","value":"{}"}}"#,
            ["2.0", "9", "1.5"][extra as usize % 3]
        ),
        2 => r#""type":"verify.text_committed","payload":{"node_id":"s1a","verification_id":"txt","text":"lot 7"}"#.to_string(),
        3 => format!(r#""type":"node.completed","payload":{{"node_id":"{}"}}"#, ["s1a", "s1", "s2"][extra as usize % 3]),
        4 => format!(r#""type":"node.undone","payload":{{"node_id":"{}"}}"#, ["s1a", "s1", "s2"][extra as usize % 3]),
        5 => r#""type":"run.completed","payload":{}"#.to_string(),
        6 => format!(
            r#""type":"comment.added","payload":{{"node_id":"s1","comment_id":"{}","text":"note","images":[]}}"#,
            id(500 + extra % 4)
        ),
        7 => format!(r#""type":"comment.edited","payload":{{"comment_id":"{}","text":"edited"}}"#, id(500 + extra % 4)),
        8 => format!(
            r#""type":"verify.image_added","payload":{{"node_id":"s1","verification_id":"img","image":{{"sha256":"{SHA}","thumb_sha256":"{SHA}","full_sha256":null}}}}"#
        ),
        9 => format!(
            r#""type":"verify.image_removed","payload":{{"node_id":"s1","verification_id":"img","attachment_id":"{}"}}"#,
            id(extra % 40)
        ),
        10 => format!(r#""type":"node.skipped","payload":{{"node_id":"{}","reason":"no time"}}"#, ["s1a", "s1", "s2"][extra as usize % 3]),
        _ => format!(
            r#""type":"run.created","payload":{{"revision_id":"rev","content_hash":"{hash}","name":"","deadline":null,"assignees":[]}}"#
        ),
    };
    format!(
        r#"{{"id":"{}","run_id":"{RUN}","device_id":"{}","hlc":{{"ms":{},"c":0}},"wall_ms":{},"tz":"UTC",{body}}}"#,
        id(eid),
        id(9000 + dev),
        1_800_000_000_000u64 + ms,
        1_800_000_000_000u64 + ms
    )
}

fn step() -> impl Strategy<Value = (u8, u64, u64, u64, u64, bool)> {
    // Small id and time ranges on purpose: duplicates and out-of-order arrivals are common.
    (0u8..12, 0u64..40, 0u64..3, 0u64..200, 0u64..12, prop::bool::weighted(0.1))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn plat_03_indexed_ingest_matches_full_log(steps in prop::collection::vec(step(), 1..80)) {
        let content: RevisionContent = serde_json::from_str(CONTENT).unwrap();
        let hash = content.content_hash();
        let mut log: Vec<Event> = Vec::new();
        let mut index = RunIndex::build(&content, &log);

        // The run is created first, then everything else in random order.
        let mut all = vec![(11u8, 1000u64, 0u64, 0u64, 0u64, false)];
        all.extend(steps);
        for (seq, (kind, eid, dev, ms, extra, viewer)) in all.into_iter().enumerate() {
            let Ok(draft) = serde_json::from_str::<EventDraft>(&draft_json(kind, eid, dev, ms, extra, &hash)) else { continue };
            let ctx = IngestContext {
                role: Some(if viewer { Role::Viewer } else { Role::Editor }),
                run_id: RUN,
                revision_id: "rev",
                content_hash: &hash,
                revision_inactive: false,
                server_ms: 1_800_000_000_000 + seq as u64,
                device_connect_wall_ms: None,
                trusted_completion: false,
            };
            let reference = ingest(&content, &log, draft.clone(), &ctx);
            let duplicate = log.iter().any(|e| e.id == draft.id);
            let snapshot = log.clone();
            let fast = ingest_indexed(&content, &index, duplicate, &|| snapshot.clone(), draft, &ctx);
            prop_assert_eq!(&fast, &reference);

            let appended = match reference {
                Decision::Accept { draft, labels } => Some(Event::seal(draft, log.last(), "u".into(), seq as u64, EventStatus::Accepted, labels)),
                Decision::Reject { draft, reason } => Some(Event::seal(draft, log.last(), "u".into(), seq as u64, EventStatus::Rejected(reason), vec![])),
                Decision::Duplicate | Decision::Invalid(_) => None,
            };
            if let Some(e) = appended {
                log.push(e.clone());
                if !index.push(&e) {
                    index = RunIndex::build(&content, &log);
                }
                prop_assert_eq!(&index.state, &derive(&content, &log));
                prop_assert_eq!(&index, &RunIndex::build(&content, &log));
            }
        }
    }
}
