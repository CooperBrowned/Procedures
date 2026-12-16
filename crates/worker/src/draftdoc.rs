//! The collaborative draft document (EDIT-13/14) and its conversion to [`RevisionContent`].
//!
//! Layout of the Yjs document (the web client mirrors this in `web/src/lib/editor/doc.ts`):
//!
//! ```text
//! root map "nodes": { [nodeId]: Map {
//!     parent: string | null,          // a step's id for substeps, null for steps
//!     order: string,                  // fractional order key (procedures_core::order)
//!     title: Text, instructions: Text,
//!     images: Array<{ sha256, alt }>,
//!     verifications: Map { [verificationId]: Map {
//!         order, type: "checkbox"|"text"|"number"|"image", label, optional,
//!         min, max, unit, target: string|null, decimals: number|null } } } }
//! root map "make": { spec: string }  // MAKE-01/02: the MakeSpec as JSON, edited as a whole
//! ```
//!
//! Verifications may also carry `input` (the part id a part or number check is linked to,
//! MAKE-04/05).
//!
//! Nodes live in a map keyed by id rather than in an array, so moving a node is a field change
//! that merges with concurrent edits to its text. Two levels only (EDIT-01): if concurrent moves
//! ever leave a node under a substep or a missing parent, it is shown as a step.

use procedures_core::order::sequential_keys;
use procedures_core::revision::{ImageRef, MakeSpec, Node, RevisionContent, Verification, VerificationKind};
use std::collections::HashMap;
use yrs::any::Number;
use yrs::{Any, Array, ArrayPrelim, Doc, GetString, In, Map, MapPrelim, MapRef, Out, ReadTxn, TextPrelim, Transact};

pub const ROOT: &str = "nodes";
/// MAKE-01/02: the stock declaration, one last-writer-wins JSON value.
pub const MAKE: &str = "make";

fn any_str(v: Option<Out>) -> Option<String> {
    match v? {
        Out::Any(Any::String(s)) => Some(s.to_string()),
        Out::Any(Any::Number(Number::Int(n))) => Some(n.to_string()),
        Out::Any(Any::Number(Number::Float(n))) => Some(n.to_string()),
        _ => None,
    }
}

fn text_of<T: ReadTxn>(txn: &T, v: Option<Out>) -> String {
    match v {
        Some(Out::YText(t)) => t.get_string(txn),
        Some(Out::Any(Any::String(s))) => s.to_string(),
        _ => String::new(),
    }
}

fn bool_of(v: Option<Out>) -> bool {
    matches!(v, Some(Out::Any(Any::Bool(true))))
}

fn num_of(v: Option<Out>) -> Option<f64> {
    match v? {
        Out::Any(Any::Number(n)) => n.as_f64(),
        _ => None,
    }
}

struct RawNode {
    id: String,
    parent: Option<String>,
    order: String,
    node: Node,
}

fn read_verification<T: ReadTxn>(txn: &T, id: &str, m: &MapRef) -> (String, Verification) {
    let label = text_of(txn, m.get(txn, "label"));
    let optional = bool_of(m.get(txn, "optional"));
    let order = any_str(m.get(txn, "order")).unwrap_or_default();
    let input = any_str(m.get(txn, "input")).filter(|s| !s.is_empty());
    let kind = match any_str(m.get(txn, "type")).as_deref() {
        Some("part") => VerificationKind::Part,
        Some("text") => VerificationKind::Text,
        Some("image") => VerificationKind::Image,
        Some("number") => VerificationKind::Number {
            min: any_str(m.get(txn, "min")).filter(|s| !s.is_empty()),
            max: any_str(m.get(txn, "max")).filter(|s| !s.is_empty()),
            unit: any_str(m.get(txn, "unit")).filter(|s| !s.is_empty()),
            target: any_str(m.get(txn, "target")).filter(|s| !s.is_empty()),
            decimals: num_of(m.get(txn, "decimals")).filter(|d| (0.0..=255.0).contains(d)).map(|d| d as u8),
        },
        _ => VerificationKind::Checkbox,
    };
    (order, Verification { id: id.to_string(), label, optional, kind, input })
}

fn read_node<T: ReadTxn>(txn: &T, id: &str, m: &MapRef) -> RawNode {
    let mut images = Vec::new();
    if let Some(Out::YArray(arr)) = m.get(txn, "images") {
        for item in arr.iter(txn) {
            if let Out::Any(Any::Map(fields)) = item {
                let get = |k: &str| match fields.get(k) {
                    Some(Any::String(s)) => s.to_string(),
                    _ => String::new(),
                };
                images.push(ImageRef { sha256: get("sha256"), alt: get("alt") });
            }
        }
    }
    let mut verifications: Vec<(String, Verification)> = Vec::new();
    if let Some(Out::YMap(vm)) = m.get(txn, "verifications") {
        for (vid, v) in vm.iter(txn) {
            if let Out::YMap(vmap) = v {
                verifications.push(read_verification(txn, vid, &vmap));
            }
        }
    }
    verifications.sort_by(|a, b| (&a.0, &a.1.id).cmp(&(&b.0, &b.1.id)));
    RawNode {
        id: id.to_string(),
        parent: any_str(m.get(txn, "parent")),
        order: any_str(m.get(txn, "order")).unwrap_or_default(),
        node: Node {
            id: id.to_string(),
            title: text_of(txn, m.get(txn, "title")),
            instructions: text_of(txn, m.get(txn, "instructions")),
            images,
            verifications: verifications.into_iter().map(|(_, v)| v).collect(),
            children: Vec::new(),
        },
    }
}

/// Derive the structured content from the live document. Not validated; call
/// [`RevisionContent::validate_and_normalize`] before locking.
pub fn content(doc: &Doc) -> RevisionContent {
    let root = doc.get_or_insert_map(ROOT);
    let make_map = doc.get_or_insert_map(MAKE);
    let txn = doc.transact();
    // A spec that doesn't parse is treated as none; lock validates what remains.
    let make = any_str(make_map.get(&txn, "spec")).and_then(|j| serde_json::from_str::<MakeSpec>(&j).ok());
    let mut raw: Vec<RawNode> = root
        .iter(&txn)
        .filter_map(|(id, v)| match v {
            Out::YMap(m) => Some(read_node(&txn, id, &m)),
            _ => None,
        })
        .collect();
    raw.sort_by(|a, b| (&a.order, &a.id).cmp(&(&b.order, &b.id)));

    // Steps are nodes without a parent, or whose parent isn't a step.
    let top: std::collections::HashSet<String> = raw.iter().filter(|n| n.parent.is_none()).map(|n| n.id.clone()).collect();
    let mut children: HashMap<String, Vec<Node>> = HashMap::new();
    let mut steps: Vec<Node> = Vec::new();
    for n in raw {
        match n.parent {
            Some(p) if top.contains(&p) => children.entry(p).or_default().push(n.node),
            _ => steps.push(n.node),
        }
    }
    // Keep step order stable: re-sort only by what the loop already established.
    for step in &mut steps {
        if let Some(kids) = children.remove(&step.id) {
            step.children = kids;
        }
    }
    RevisionContent { make, steps }
}

fn verification_prelim(order: &str, v: &Verification) -> MapPrelim {
    let s = |x: &Option<String>| -> In { x.as_ref().map_or(In::Any(Any::Null), |v| In::Any(Any::String(v.as_str().into()))) };
    let mut fields: Vec<(&str, In)> = vec![
        ("order", In::Any(Any::String(order.into()))),
        ("label", In::Any(Any::String(v.label.as_str().into()))),
        ("optional", In::Any(Any::Bool(v.optional))),
        ("type", In::Any(Any::String(v.kind.name().into()))),
    ];
    if let Some(i) = &v.input {
        fields.push(("input", In::Any(Any::String(i.as_str().into()))));
    }
    if let VerificationKind::Number { min, max, unit, target, decimals } = &v.kind {
        fields.push(("min", s(min)));
        fields.push(("max", s(max)));
        fields.push(("unit", s(unit)));
        fields.push(("target", s(target)));
        fields.push(("decimals", decimals.map_or(In::Any(Any::Null), |d| In::Any(Any::Number(Number::from(d as f64))))));
    }
    fields.into_iter().collect()
}

fn node_prelim(parent: Option<&str>, order: &str, n: &Node) -> MapPrelim {
    let keys = sequential_keys(n.verifications.len());
    let verifications: MapPrelim =
        n.verifications.iter().zip(&keys).map(|(v, k)| (v.id.as_str(), In::Map(verification_prelim(k, v)))).collect();
    let images: ArrayPrelim = n
        .images
        .iter()
        .map(|i| {
            let mut m = HashMap::new();
            m.insert("sha256".to_string(), Any::String(i.sha256.as_str().into()));
            m.insert("alt".to_string(), Any::String(i.alt.as_str().into()));
            In::Any(Any::Map(std::sync::Arc::new(m)))
        })
        .collect();
    let fields: Vec<(&str, In)> = vec![
        ("parent", parent.map_or(In::Any(Any::Null), |p| In::Any(Any::String(p.into())))),
        ("order", In::Any(Any::String(order.into()))),
        ("title", In::from(TextPrelim::new(n.title.as_str()))),
        ("instructions", In::from(TextPrelim::new(n.instructions.as_str()))),
        ("images", In::Array(images)),
        ("verifications", In::Map(verifications)),
    ];
    fields.into_iter().collect()
}

/// Fill an empty document from existing content (REV-02: a new draft starts as a copy of the
/// latest locked revision).
pub fn seed(doc: &Doc, content: &RevisionContent) {
    let root = doc.get_or_insert_map(ROOT);
    let make_map = doc.get_or_insert_map(MAKE);
    let mut txn = doc.transact_mut();
    if let Some(m) = &content.make {
        make_map.insert(&mut txn, "spec", serde_json::to_string(m).unwrap_or_default());
    }
    let step_keys = sequential_keys(content.steps.len());
    for (step, key) in content.steps.iter().zip(&step_keys) {
        root.insert(&mut txn, step.id.as_str(), node_prelim(None, key, step));
        let child_keys = sequential_keys(step.children.len());
        for (child, ck) in step.children.iter().zip(&child_keys) {
            root.insert(&mut txn, child.id.as_str(), node_prelim(Some(&step.id), ck, child));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yrs::updates::decoder::Decode;
    use yrs::{StateVector, Text, Update};

    fn sample() -> RevisionContent {
        let v = |id: &str, kind: VerificationKind, optional: bool| Verification {
            id: id.into(),
            label: format!("L {id}"),
            optional,
            kind,
            input: None,
        };
        let node = |id: &str, children: Vec<Node>, verifications: Vec<Verification>| Node {
            id: id.into(),
            title: format!("T {id}"),
            instructions: format!("**do** {id}"),
            images: vec![ImageRef { sha256: format!("sha256:{}", "a".repeat(64)), alt: "pic".into() }],
            verifications,
            children,
        };
        RevisionContent {
            make: None,
            steps: vec![
                node(
                    "s1",
                    vec![
                        node("s1a", vec![], vec![]),
                        node(
                            "s1b",
                            vec![],
                            vec![v(
                                "n1",
                                VerificationKind::Number {
                                    min: Some("1.0".into()),
                                    max: Some("2.5".into()),
                                    unit: Some("Ω".into()),
                                    target: None,
                                    decimals: Some(2),
                                },
                                false,
                            )],
                        ),
                    ],
                    vec![v("c1", VerificationKind::Checkbox, false), v("t1", VerificationKind::Text, true)],
                ),
                node("s2", vec![], vec![v("i1", VerificationKind::Image, false)]),
            ],
        }
    }

    #[test]
    fn rev_02_seed_then_derive_round_trips() {
        let doc = Doc::new();
        seed(&doc, &sample());
        assert_eq!(content(&doc), sample());
    }

    #[test]
    fn edit_14_concurrent_edits_to_the_same_text_merge() {
        let a = Doc::new();
        seed(&a, &sample());
        let b = Doc::new();
        let full = a.transact().encode_state_as_update_v1(&StateVector::default());
        b.transact_mut().apply_update(Update::decode_v1(&full).unwrap()).unwrap();

        for (doc, insert) in [(&a, "AAA "), (&b, " BBB")] {
            let root = doc.get_or_insert_map(ROOT);
            let mut txn = doc.transact_mut();
            let Some(Out::YMap(node)) = root.get(&txn, "s2") else { panic!() };
            let Some(Out::YText(title)) = node.get(&txn, "title") else { panic!() };
            let at = if insert.starts_with('A') { 0 } else { title.len(&txn) };
            title.insert(&mut txn, at, insert);
        }
        let ua = a.transact().encode_state_as_update_v1(&b.transact().state_vector());
        let ub = b.transact().encode_state_as_update_v1(&a.transact().state_vector());
        a.transact_mut().apply_update(Update::decode_v1(&ub).unwrap()).unwrap();
        b.transact_mut().apply_update(Update::decode_v1(&ua).unwrap()).unwrap();
        let (ca, cb) = (content(&a), content(&b));
        assert_eq!(ca, cb);
        assert_eq!(ca.steps[1].title, "AAA T s2 BBB");
    }

    #[test]
    fn edit_01_orphans_and_grandchildren_become_steps() {
        let doc = Doc::new();
        seed(&doc, &sample());
        let root = doc.get_or_insert_map(ROOT);
        {
            let mut txn = doc.transact_mut();
            // s2 moved under the substep s1a: not allowed, so it's shown as a step.
            let Some(Out::YMap(s2)) = root.get(&txn, "s2") else { panic!() };
            s2.insert(&mut txn, "parent", "s1a");
        }
        let c = content(&doc);
        assert_eq!(c.steps.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), ["s1", "s2"]);
        assert!(c.steps.iter().all(|s| s.children.iter().all(|k| k.children.is_empty())));
    }

    #[test]
    fn empty_doc_is_empty_content() {
        assert_eq!(content(&Doc::new()), RevisionContent::empty());
    }
}
