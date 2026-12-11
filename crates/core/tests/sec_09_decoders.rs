//! SEC-09 on every CI run (the cargo-fuzz targets in `fuzz/` run nightly): untrusted event JSON
//! never panics the decoder, ingest or the reducer.

use procedures_core::access::Role;
use procedures_core::event::{Event, EventDraft, EventStatus};
use procedures_core::revision::RevisionContent;
use procedures_core::run::{derive, ingest, Decision, IngestContext};
use proptest::prelude::*;

const CONTENT: &str = r#"{"steps":[
  {"id":"s1","title":"Measure","instructions":"","images":[],"verifications":[
    {"id":"num","label":"R","optional":false,"kind":{"type":"number","min":"1.0","max":"2.5","unit":"Ω","target":null,"decimals":null}}],
   "children":[{"id":"s1a","title":"Lot","instructions":"","images":[],"verifications":[
    {"id":"txt","label":"Lot","optional":false,"kind":{"type":"text"}}],"children":[]}]},
  {"id":"s2","title":"Weigh","instructions":"","images":[],"verifications":[
    {"id":"chk","label":"Done","optional":false,"kind":{"type":"checkbox"}}],"children":[]}]}"#;

const RUN: &str = "01900000-0000-7000-8000-000000000001";

fn event_json() -> impl Strategy<Value = String> {
    let ty = prop::sample::select(vec![
        "run.created",
        "run.renamed",
        "node.completed",
        "node.skipped",
        "node.undone",
        "verify.checkbox_set",
        "verify.number_set",
        "verify.text_committed",
        "comment.added",
        "run.completed",
        "bogus",
    ]);
    let node = prop::sample::select(vec!["s1", "s1a", "s2", "nope", ""]);
    let ver = prop::sample::select(vec!["num", "txt", "chk", "x"]);
    let val = prop::sample::select(vec!["\"2.0\"", "\"9\"", "\"abc\"", "true", "null", "1e999", "\"\""]);
    (ty, node, ver, val, 0u64..u64::MAX, 0u32..5, 0u8..16).prop_map(|(ty, node, ver, val, ms, c, idn)| {
        format!(
            r#"{{"id":"01900000-0000-7000-8000-0000000000{idn:02x}","run_id":"{RUN}","device_id":"d","hlc":{{"ms":{ms},"c":{c}}},"wall_ms":{ms},"tz":"UTC",
               "type":"{ty}","payload":{{"node_id":"{node}","verification_id":"{ver}","value":{val},"checked":{val},"text":{val},"reason":{val},
               "name":{val},"revision_id":"rev","content_hash":"h","deadline":null,"assignees":[],"comment_id":"c","images":[]}}}}"#
        )
    })
}

fn run_all(drafts: Vec<EventDraft>) {
    let content: RevisionContent = serde_json::from_str(CONTENT).unwrap();
    let hash = content.content_hash();
    let mut log: Vec<Event> = Vec::new();
    for (i, draft) in drafts.into_iter().enumerate() {
        let ctx = IngestContext {
            role: Some(if i % 5 == 4 { Role::Viewer } else { Role::Editor }),
            run_id: RUN,
            revision_id: "rev",
            content_hash: &hash,
            revision_inactive: false,
            server_ms: 1_800_000_000_000,
            device_connect_wall_ms: Some(1_800_000_000_000),
            trusted_completion: false,
        };
        match ingest(&content, &log, draft, &ctx) {
            Decision::Accept { draft, labels } => {
                let e = Event::seal(draft, log.last(), "u".into(), 1_800_000_000_000, EventStatus::Accepted, labels);
                log.push(e);
            }
            Decision::Reject { draft, reason } => {
                let e = Event::seal(draft, log.last(), "u".into(), 1_800_000_000_000, EventStatus::Rejected(reason), vec![]);
                log.push(e);
            }
            Decision::Duplicate | Decision::Invalid(_) => {}
        }
    }
    let _ = derive(&content, &log);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(400))]

    #[test]
    fn sec_09_event_decoder_never_panics(s in r"\PC{0,300}") {
        let _ = serde_json::from_str::<EventDraft>(&s);
        let _ = serde_json::from_str::<Vec<EventDraft>>(&s);
    }

    #[test]
    fn sec_09_ingest_and_reduce_never_panic(events in prop::collection::vec(event_json(), 0..30)) {
        let drafts: Vec<EventDraft> = events.iter().filter_map(|e| serde_json::from_str(e).ok()).collect();
        run_all(drafts);
    }
}

// BOM-08: a KiCad BOM file is untrusted text; any input parses or is refused, never panics.
proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]
    #[test]
    fn sec_09_kicad_bom_never_panics(body in "(\"|,|;|\n|\r|R[0-9]{1,3}|-|[A-Za-z0-9 _:.]{0,12}|DNP|\u{feff}){0,80}") {
        let text = format!("Refs,Value,Footprint,Qty,DNP,MPN\n{body}");
        let _ = procedures_core::inv::kicad::parse(&text);
        let _ = procedures_core::inv::kicad::parse(&body);
    }
}
