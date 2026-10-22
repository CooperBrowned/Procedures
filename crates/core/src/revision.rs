//! Revision content: steps, substeps and verification definitions (EDIT-01..12), plus the
//! canonical serialisation used for the locked-revision content hash (REV-06).

use crate::decimal::Decimal;
use crate::hash::{is_tagged_sha256, sha256_tagged};
use crate::text::{clean, Field, TextError};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use thiserror::Error;

/// Upper bounds that keep a revision document bounded in size (SEC-02). [ASSUMED]
pub const MAX_NODES: usize = 2_000;
pub const MAX_VERIFICATIONS_PER_NODE: usize = 100;
pub const MAX_IMAGES_PER_NODE: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevisionContent {
    pub steps: Vec<Node>,
}

/// A step (level 1) or substep (level 2). Substeps must have empty `children` (EDIT-01).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: String,
    pub title: String,
    pub instructions: String,
    pub images: Vec<ImageRef>,
    pub verifications: Vec<Verification>,
    pub children: Vec<Node>,
}

/// An instructional image referenced from the node's Markdown by `sha256`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageRef {
    pub sha256: String,
    pub alt: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Verification {
    pub id: String,
    pub label: String,
    /// EDIT-09: required unless explicitly optional.
    pub optional: bool,
    pub kind: VerificationKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum VerificationKind {
    Checkbox,
    Text,
    /// EDIT-10. Bounds and target are canonical decimal strings.
    Number {
        min: Option<String>,
        max: Option<String>,
        unit: Option<String>,
        target: Option<String>,
        decimals: Option<u8>,
    },
    /// EDIT-11
    Image,
}

impl VerificationKind {
    pub fn name(&self) -> &'static str {
        match self {
            VerificationKind::Checkbox => "checkbox",
            VerificationKind::Text => "text",
            VerificationKind::Number { .. } => "number",
            VerificationKind::Image => "image",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum RevisionError {
    #[error("node {0} is nested deeper than substep level")]
    TooDeep(String),
    #[error("duplicate id {0}")]
    DuplicateId(String),
    #[error("empty id")]
    EmptyId,
    #[error("too many nodes (max {MAX_NODES})")]
    TooManyNodes,
    #[error("node {0} has too many verifications")]
    TooManyVerifications(String),
    #[error("node {0} has too many images")]
    TooManyImages(String),
    #[error("verification {0}: {1} is not a number")]
    BadNumber(String, &'static str),
    #[error("verification {0}: min is greater than max")]
    MinAboveMax(String),
    #[error("verification {0}: decimals must be ≤ 12")]
    BadDecimals(String),
    #[error("image reference {0} is not a sha256 hash")]
    BadImageRef(String),
    #[error(transparent)]
    Text(#[from] TextError),
}

impl RevisionContent {
    pub fn empty() -> Self {
        Self { steps: Vec::new() }
    }

    /// Validate structure and normalise all text in place (SEC-01, EDIT-01..12).
    pub fn validate_and_normalise(&mut self) -> Result<(), RevisionError> {
        let mut ids = HashSet::new();
        let mut count = 0usize;
        for step in &mut self.steps {
            validate_node(step, 1, &mut ids, &mut count)?;
        }
        Ok(())
    }

    /// Canonical bytes: compact JSON in struct declaration order with every field present.
    /// Serde emits struct fields in declaration order, so this is stable across runs.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("revision content is always serialisable")
    }

    /// REV-06 content hash.
    pub fn content_hash(&self) -> String {
        sha256_tagged(&self.canonical_bytes())
    }

    /// Depth-first iteration over every node with its display number (EDIT-04).
    pub fn numbered(&self) -> Vec<(String, &Node)> {
        let mut out = Vec::new();
        for (i, step) in self.steps.iter().enumerate() {
            out.push(((i + 1).to_string(), step));
            for (j, sub) in step.children.iter().enumerate() {
                out.push((format!("{}.{}", i + 1, j + 1), sub));
            }
        }
        out
    }

    pub fn find_node(&self, id: &str) -> Option<&Node> {
        self.steps.iter().flat_map(|s| std::iter::once(s).chain(s.children.iter())).find(|n| n.id == id)
    }

    /// The step containing substep `id`, if `id` is a substep.
    pub fn parent_of(&self, id: &str) -> Option<&Node> {
        self.steps.iter().find(|s| s.children.iter().any(|c| c.id == id))
    }

    pub fn all_nodes(&self) -> impl Iterator<Item = &Node> {
        self.steps.iter().flat_map(|s| std::iter::once(s).chain(s.children.iter()))
    }
}

impl Node {
    pub fn verification(&self, id: &str) -> Option<&Verification> {
        self.verifications.iter().find(|v| v.id == id)
    }
}

fn check_id(id: &str, ids: &mut HashSet<String>) -> Result<(), RevisionError> {
    if id.is_empty() || id.len() > 64 {
        return Err(RevisionError::EmptyId);
    }
    if !ids.insert(id.to_string()) {
        return Err(RevisionError::DuplicateId(id.to_string()));
    }
    Ok(())
}

fn validate_node(node: &mut Node, depth: u8, ids: &mut HashSet<String>, count: &mut usize) -> Result<(), RevisionError> {
    *count += 1;
    if *count > MAX_NODES {
        return Err(RevisionError::TooManyNodes);
    }
    check_id(&node.id, ids)?;
    if depth > 1 && !node.children.is_empty() {
        return Err(RevisionError::TooDeep(node.id.clone()));
    }
    node.title = clean(Field::NodeTitle, &node.title)?;
    node.instructions = clean(Field::Instructions, &node.instructions)?;
    if node.verifications.len() > MAX_VERIFICATIONS_PER_NODE {
        return Err(RevisionError::TooManyVerifications(node.id.clone()));
    }
    if node.images.len() > MAX_IMAGES_PER_NODE {
        return Err(RevisionError::TooManyImages(node.id.clone()));
    }
    for img in &mut node.images {
        if !is_tagged_sha256(&img.sha256) {
            return Err(RevisionError::BadImageRef(img.sha256.clone()));
        }
        img.alt = clean(Field::NodeTitle, &img.alt)?;
    }
    for v in &mut node.verifications {
        check_id(&v.id, ids)?;
        v.label = clean(Field::VerificationLabel, &v.label)?;
        if let VerificationKind::Number { min, max, unit, target, decimals } = &mut v.kind {
            let canon = |s: &mut Option<String>, what| -> Result<Option<Decimal>, RevisionError> {
                match s {
                    None => Ok(None),
                    Some(raw) => {
                        let d = Decimal::parse(raw).ok_or_else(|| RevisionError::BadNumber(v.id.clone(), what))?;
                        *raw = d.canonical();
                        Ok(Some(d))
                    }
                }
            };
            let lo = canon(min, "min")?;
            let hi = canon(max, "max")?;
            canon(target, "target")?;
            if let (Some(lo), Some(hi)) = (&lo, &hi) {
                if lo > hi {
                    return Err(RevisionError::MinAboveMax(v.id.clone()));
                }
            }
            if let Some(u) = unit {
                *u = clean(Field::UnitLabel, u)?;
            }
            if decimals.is_some_and(|d| d > 12) {
                return Err(RevisionError::BadDecimals(v.id.clone()));
            }
        }
    }
    for child in &mut node.children {
        validate_node(child, depth + 1, ids, count)?;
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod fixtures {
    use super::*;

    pub fn node(id: &str, verifications: Vec<Verification>, children: Vec<Node>) -> Node {
        Node { id: id.into(), title: format!("Node {id}"), instructions: String::new(), images: vec![], verifications, children }
    }

    pub fn v(id: &str, optional: bool, kind: VerificationKind) -> Verification {
        Verification { id: id.into(), label: format!("V {id}"), optional, kind }
    }

    pub fn number(min: Option<&str>, max: Option<&str>) -> VerificationKind {
        VerificationKind::Number {
            min: min.map(Into::into),
            max: max.map(Into::into),
            unit: Some("Ω".into()),
            target: None,
            decimals: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;

    #[test]
    fn edit_01_third_level_rejected() {
        let mut c = RevisionContent { steps: vec![node("s1", vec![], vec![node("s1.1", vec![], vec![node("deep", vec![], vec![])])])] };
        assert_eq!(c.validate_and_normalise(), Err(RevisionError::TooDeep("s1.1".into())));
    }

    #[test]
    fn edit_04_numbering() {
        let c = RevisionContent {
            steps: vec![node("a", vec![], vec![node("a1", vec![], vec![]), node("a2", vec![], vec![])]), node("b", vec![], vec![])],
        };
        let nums: Vec<_> = c.numbered().into_iter().map(|(n, node)| format!("{n}:{}", node.id)).collect();
        assert_eq!(nums, ["1:a", "1.1:a1", "1.2:a2", "2:b"]);
    }

    #[test]
    fn edit_08_mixed_verifications_on_one_node() {
        let mut vs = Vec::new();
        for i in 0..12 {
            vs.push(v(&format!("img{i}"), i >= 9, VerificationKind::Image));
        }
        for i in 0..3 {
            vs.push(v(&format!("num{i}"), false, number(Some("0"), Some("10"))));
        }
        vs.push(v("txt", false, VerificationKind::Text));
        vs.push(v("chk", false, VerificationKind::Checkbox));
        let mut c = RevisionContent { steps: vec![node("s", vs, vec![])] };
        c.validate_and_normalise().unwrap();
        let n = c.find_node("s").unwrap();
        assert_eq!(n.verifications.len(), 17);
        assert_eq!(n.verifications.iter().filter(|v| matches!(v.kind, VerificationKind::Image) && !v.optional).count(), 9);
        // Survives a serialisation round trip unchanged.
        let back: RevisionContent = serde_json::from_slice(&c.canonical_bytes()).unwrap();
        assert_eq!(back, c);
    }

    #[test]
    fn edit_10_min_above_max_rejected_and_bounds_canonicalised() {
        let mut bad = RevisionContent { steps: vec![node("s", vec![v("n", false, number(Some("3"), Some("2.5")))], vec![])] };
        assert_eq!(bad.validate_and_normalise(), Err(RevisionError::MinAboveMax("n".into())));
        let mut ok = RevisionContent { steps: vec![node("s", vec![v("n", false, number(Some("+01.0"), None))], vec![])] };
        ok.validate_and_normalise().unwrap();
        match &ok.steps[0].verifications[0].kind {
            VerificationKind::Number { min, .. } => assert_eq!(min.as_deref(), Some("1.0")),
            _ => unreachable!(),
        }
    }

    #[test]
    fn duplicate_ids_rejected_across_nodes_and_verifications() {
        let mut c = RevisionContent { steps: vec![node("x", vec![v("x", false, VerificationKind::Checkbox)], vec![])] };
        assert_eq!(c.validate_and_normalise(), Err(RevisionError::DuplicateId("x".into())));
    }

    #[test]
    fn rev_06_hash_is_stable_across_reserialisation() {
        let c =
            RevisionContent { steps: vec![node("s", vec![v("n", true, number(Some("1"), Some("2")))], vec![node("t", vec![], vec![])])] };
        let json = serde_json::to_string_pretty(&c).unwrap();
        let back: RevisionContent = serde_json::from_str(&json).unwrap();
        assert_eq!(back.content_hash(), c.content_hash());
        let mut changed = c.clone();
        changed.steps[0].title.push('!');
        assert_ne!(changed.content_hash(), c.content_hash());
    }

    #[test]
    fn unknown_fields_rejected() {
        let r: Result<RevisionContent, _> = serde_json::from_str(r#"{"steps":[],"extra":1}"#);
        assert!(r.is_err());
    }
}
