//! SEC-09: the importer must never panic, and whatever it accepts must render and re-import to
//! the same content (EXP-05).
#![no_main]

use libfuzzer_sys::fuzz_target;
use procedures_core::markdown::{parse, render, ExportMeta, Extras, ImageLinks};

fn ids() -> impl FnMut() -> String {
    let mut n = 0u32;
    move || {
        n += 1;
        format!("id{n}")
    }
}

fuzz_target!(|data: &[u8]| {
    let Ok(text) = std::str::from_utf8(data) else { return };
    let Ok(first) = parse(text, ids()) else { return };
    let meta = ExportMeta {
        kind: "revision".into(),
        procedure: first.title.clone(),
        description: first.description.clone(),
        revision: "A".into(),
        ..Default::default()
    };
    let md = render(&meta, &first.content, &ImageLinks::default(), &Extras::default());
    let second = parse(&md, ids()).expect("an export of imported content always imports");
    assert_eq!(second.content, first.content, "round trip changed the content:\n{md}");
});
