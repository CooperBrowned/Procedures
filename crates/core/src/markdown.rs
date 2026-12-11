//! Markdown exchange format v1 (Appendix A). One renderer for revision and run exports
//! (EXP-01..03) and the strict parser behind import (EXP-04..06).
//!
//! The format is CommonMark with YAML front matter, `## N.` / `### N.M` node headings and fenced
//! `verify` blocks. Instruction text is free Markdown, so any of its lines that the parser would
//! read as structure (`#` headings at the start of a line, a ```` ```verify ```` fence) gets one
//! extra leading backslash on export, and loses one on import. That keeps export → import →
//! export identical (EXP-05).

use crate::decimal::Decimal;
use crate::revision::{ImageRef, Node, RevisionContent, RevisionError, Verification, VerificationKind};
use crate::text::{clean, Field};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const FORMAT: &str = "procedures/v1";

/// Imports larger than this are refused before parsing (SEC-09). [ASSUMED]
pub const MAX_IMPORT_BYTES: usize = 5 * 1024 * 1024;
/// Stop collecting errors after this many; the first ones are what the user needs.
const MAX_ERRORS: usize = 50;

const IMAGE_PATH: &str = "/api/images/sha256:";

// ---- Export -----------------------------------------------------------------------------------

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ExportMeta {
    /// "revision" or "run".
    pub kind: String,
    pub procedure: String,
    pub description: String,
    pub revision: String,
    /// RFC 3339 time the revision was locked; drafts have none.
    pub locked: Option<String>,
    pub hash: Option<String>,
    /// More front matter, in order (run exports). Values are written as quoted strings.
    pub extra: Vec<(String, String)>,
}

/// How image links are written: `{prefix}{hex}{suffix}`. A `.zip` uses `images/` + `.jpg`; a
/// single `.md` uses the app's absolute image URL (EXP-03).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageLinks {
    pub prefix: String,
    pub suffix: String,
}

impl Default for ImageLinks {
    fn default() -> Self {
        Self { prefix: "images/".into(), suffix: ".jpg".into() }
    }
}

/// Extra Markdown for run exports: after a node's verify block, and at the very end.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Extras {
    pub nodes: HashMap<String, String>,
    pub tail: String,
}

pub fn render(meta: &ExportMeta, content: &RevisionContent, links: &ImageLinks, extras: &Extras) -> String {
    let mut out = String::new();
    out.push_str("---\n");
    out.push_str(&format!("format: {FORMAT}\n"));
    out.push_str(&format!("kind: {}\n", if meta.kind == "run" { "run" } else { "revision" }));
    out.push_str(&format!("procedure: {}\n", quote(&meta.procedure)));
    if !meta.description.trim().is_empty() {
        out.push_str(&format!("description: {}\n", quote(&meta.description)));
    }
    out.push_str(&format!("revision: {}\n", meta.revision));
    if let Some(l) = &meta.locked {
        out.push_str(&format!("locked: {l}\n"));
    }
    if let Some(h) = &meta.hash {
        out.push_str(&format!("hash: {h}\n"));
    }
    for (k, v) in &meta.extra {
        if is_key(k) {
            out.push_str(&format!("{k}: {}\n", quote(v)));
        }
    }
    out.push_str("---\n\n");
    out.push_str(&format!("# {} — Rev {}\n\n", one_line(&meta.procedure), meta.revision));

    for (i, step) in content.steps.iter().enumerate() {
        render_node(&mut out, &format!("## {}.", i + 1), step, links, extras);
        for (j, sub) in step.children.iter().enumerate() {
            render_node(&mut out, &format!("### {}.{}", i + 1, j + 1), sub, links, extras);
        }
    }
    if !extras.tail.trim().is_empty() {
        out.push_str(extras.tail.trim_end());
        out.push('\n');
    }
    while out.ends_with("\n\n") {
        out.pop();
    }
    out
}

fn render_node(out: &mut String, heading: &str, node: &Node, links: &ImageLinks, extras: &Extras) {
    let title = one_line(&node.title);
    if title.is_empty() {
        out.push_str(&format!("{heading}\n\n"));
    } else {
        out.push_str(&format!("{heading} {title}\n\n"));
    }
    let mut text = trim_blank_lines(&node.instructions.replace("\r\n", "\n"));
    // Images attached to the node but not placed in its text still travel with it.
    for img in &node.images {
        if !text.contains(&format!("{IMAGE_PATH}{}", hex_of(&img.sha256))) {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&format!("![{}]({IMAGE_PATH}{})", img.alt.replace(']', ""), hex_of(&img.sha256)));
        }
    }
    if !text.is_empty() {
        for line in export_links(&text, links).split('\n') {
            if needs_escape(line) {
                out.push('\\');
            }
            out.push_str(line);
            out.push('\n');
        }
        out.push('\n');
    }
    if !node.verifications.is_empty() {
        out.push_str("```verify\n");
        for v in &node.verifications {
            out.push_str(&format!("- type: {}\n", v.kind.name()));
            out.push_str(&format!("  label: {}\n", quote(&v.label)));
            if let VerificationKind::Number { min, max, unit, target, decimals } = &v.kind {
                if let Some(u) = unit {
                    out.push_str(&format!("  unit: {}\n", quote(u)));
                }
                for (k, val) in [("min", min), ("max", max), ("target", target)] {
                    if let Some(val) = val {
                        out.push_str(&format!("  {k}: {val}\n"));
                    }
                }
                if let Some(d) = decimals {
                    out.push_str(&format!("  decimals: {d}\n"));
                }
            }
            if let Some(i) = &v.input {
                out.push_str(&format!("  input: {}\n", quote(i)));
            }
            out.push_str(&format!("  optional: {}\n", v.optional));
        }
        out.push_str("```\n\n");
    }
    if let Some(extra) = extras.nodes.get(&node.id) {
        if !extra.trim().is_empty() {
            out.push_str(extra.trim_end());
            out.push_str("\n\n");
        }
    }
}

/// JSON string syntax is valid YAML double-quoted syntax for everything JSON emits.
fn quote(s: &str) -> String {
    serde_json::to_string(s).expect("strings serialise")
}

fn one_line(s: &str) -> String {
    s.replace(['\r', '\n'], " ").trim().to_string()
}

fn is_key(k: &str) -> bool {
    !k.is_empty() && k.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn hex_of(sha: &str) -> &str {
    sha.strip_prefix("sha256:").unwrap_or(sha)
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A line the parser would take as structure if it appeared at the start of a line.
fn needs_escape(line: &str) -> bool {
    let rest = line.trim_start_matches('\\');
    rest.starts_with('#') || rest.starts_with("```verify")
}

fn unescape(line: &str) -> &str {
    if line.starts_with('\\') && needs_escape(line) {
        &line[1..]
    } else {
        line
    }
}

/// Drop whitespace-only lines at the start and end.
fn trim_blank_lines(s: &str) -> String {
    let lines: Vec<&str> = s.split('\n').collect();
    let start = lines.iter().position(|l| !l.trim().is_empty());
    let end = lines.iter().rposition(|l| !l.trim().is_empty());
    match (start, end) {
        (Some(a), Some(b)) => lines[a..=b].join("\n"),
        _ => String::new(),
    }
}

/// Visit every Markdown link target (`](target)`), letting `f` replace it.
fn map_link_targets(text: &str, mut f: impl FnMut(&str) -> Option<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find("](") {
        out.push_str(&rest[..i + 2]);
        rest = &rest[i + 2..];
        let end = rest.find(|c: char| c == ')' || c.is_whitespace()).unwrap_or(rest.len());
        let target = &rest[..end];
        match f(target) {
            Some(new) => out.push_str(&new),
            None => out.push_str(target),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

fn export_links(text: &str, links: &ImageLinks) -> String {
    map_link_targets(text, |t| {
        let hex = t.strip_prefix(IMAGE_PATH)?;
        is_hex64(hex).then(|| format!("{}{hex}{}", links.prefix, links.suffix))
    })
}

/// The image a link target points at, in any form an export writes: `images/{hex}.{ext}` or
/// any URL ending in `/api/images/sha256:{hex}`.
fn image_in_target(t: &str) -> Option<String> {
    if let Some(i) = t.rfind(IMAGE_PATH) {
        let hex = &t[i + IMAGE_PATH.len()..];
        return is_hex64(hex).then(|| hex.to_string());
    }
    let name = t.strip_prefix("images/").or_else(|| t.strip_prefix("./images/"))?;
    let (hex, ext) = name.split_once('.')?;
    (is_hex64(hex) && matches!(ext, "jpg" | "jpeg" | "png" | "webp")).then(|| hex.to_string())
}

// ---- Import -----------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Imported {
    pub title: String,
    pub description: String,
    pub content: RevisionContent,
    /// Every image the content references (`sha256:{hex}`), so the importer can attach them.
    pub images: Vec<String>,
}

struct Parser<'a> {
    lines: Vec<&'a str>,
    i: usize,
    errors: Vec<ParseError>,
}

impl<'a> Parser<'a> {
    fn err(&mut self, line: usize, message: impl Into<String>) {
        if self.errors.len() < MAX_ERRORS {
            self.errors.push(ParseError { line, message: message.into() });
        }
    }

    fn peek(&self) -> Option<&'a str> {
        self.lines.get(self.i).copied()
    }

    /// 1-based number of the current line.
    fn line_no(&self) -> usize {
        self.i + 1
    }
}

enum Heading {
    Step(usize),
    Sub(usize, usize),
}

fn heading(line: &str) -> Option<(Heading, String)> {
    let (sub, rest) = match line.strip_prefix("### ") {
        Some(r) => (true, r),
        None => (false, line.strip_prefix("## ")?),
    };
    let (num, title) = rest.split_once(' ').unwrap_or((rest, ""));
    let h = if sub {
        let (a, b) = num.split_once('.')?;
        Heading::Sub(a.parse().ok()?, b.parse().ok()?)
    } else {
        Heading::Step(num.strip_suffix('.')?.parse().ok()?)
    };
    Some((h, title.trim().to_string()))
}

/// Parse an export of this app into a new procedure's content (EXP-04..06). `new_id` names nodes
/// and verifications. Errors carry 1-based line numbers; on any error nothing is returned.
pub fn parse(input: &str, mut new_id: impl FnMut() -> String) -> Result<Imported, Vec<ParseError>> {
    if input.len() > MAX_IMPORT_BYTES {
        return Err(vec![ParseError { line: 1, message: format!("file is larger than {} MB", MAX_IMPORT_BYTES / 1024 / 1024) }]);
    }
    let text = input.strip_prefix('\u{feff}').unwrap_or(input).replace("\r\n", "\n");
    let mut p = Parser { lines: text.split('\n').collect(), i: 0, errors: Vec::new() };

    // Front matter.
    if p.peek().map(str::trim_end) != Some("---") {
        return Err(vec![ParseError { line: 1, message: "expected front matter starting with ---".into() }]);
    }
    p.i += 1;
    let mut fm: HashMap<String, (usize, String)> = HashMap::new();
    loop {
        let Some(line) = p.peek() else {
            return Err(vec![ParseError { line: p.line_no(), message: "front matter is not closed with ---".into() }]);
        };
        let n = p.line_no();
        p.i += 1;
        if line.trim_end() == "---" {
            break;
        }
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        match line.split_once(':') {
            Some((k, v)) if is_key(k.trim()) => match scalar(v) {
                Ok(v) => {
                    fm.insert(k.trim().to_string(), (n, v));
                }
                Err(e) => p.err(n, e),
            },
            _ => p.err(n, "expected `key: value`"),
        }
    }
    match fm.get("format") {
        Some((_, f)) if f == FORMAT => {}
        Some((n, f)) => p.err(*n, format!("unsupported format `{f}`; this app reads {FORMAT}")),
        None => p.err(1, format!("front matter has no `format: {FORMAT}`")),
    }
    match fm.get("kind") {
        Some((_, k)) if k == "revision" => {}
        Some((n, k)) if k == "run" => {
            return Err(vec![ParseError {
                line: *n,
                message: "this is a run export; only procedure revision exports can be imported".into(),
            }]);
        }
        Some((n, k)) => p.err(*n, format!("unknown kind `{k}`; expected `revision`")),
        None => p.err(1, "front matter has no `kind`"),
    }
    let title = match fm.get("procedure") {
        Some((n, t)) => match clean(Field::ProcedureTitle, t) {
            Ok(t) => t,
            Err(e) => {
                p.err(*n, format!("procedure title: {e}"));
                String::new()
            }
        },
        None => {
            p.err(1, "front matter has no `procedure` title");
            String::new()
        }
    };
    let description = match fm.get("description") {
        Some((n, d)) => clean(Field::ProcedureDescription, d).unwrap_or_else(|e| {
            p.err(*n, format!("description: {e}"));
            String::new()
        }),
        None => String::new(),
    };

    // Title line.
    while p.peek().is_some_and(|l| l.trim().is_empty()) {
        p.i += 1;
    }
    match p.peek() {
        Some(l) if l.starts_with("# ") => p.i += 1,
        _ => {
            let n = p.line_no();
            p.err(n, "expected the `# Title — Rev X` line");
        }
    }

    // Nodes.
    let mut steps: Vec<Node> = Vec::new();
    let mut lines_of: HashMap<String, usize> = HashMap::new();
    while let Some(line) = p.peek() {
        let n = p.line_no();
        if line.trim().is_empty() {
            p.i += 1;
            continue;
        }
        let Some((h, title)) = heading(line) else {
            p.err(n, "expected a step heading (`## 1. Title`) or substep heading (`### 1.1 Title`)");
            p.i += 1;
            continue;
        };
        p.i += 1;
        let node = parse_node(&mut p, title, n, &mut new_id, &mut lines_of);
        match h {
            Heading::Step(k) => {
                if k != steps.len() + 1 {
                    p.err(n, format!("expected step {}, found step {k}", steps.len() + 1));
                }
                steps.push(node);
            }
            Heading::Sub(a, b) => match (steps.len(), steps.last_mut()) {
                (count, Some(parent)) if a == count => {
                    if b != parent.children.len() + 1 {
                        p.err(n, format!("expected substep {a}.{}, found {a}.{b}", parent.children.len() + 1));
                    }
                    parent.children.push(node);
                }
                _ => p.err(n, format!("substep {a}.{b} is not under step {a}")),
            },
        }
    }

    let mut content = RevisionContent { make: None, steps };
    if p.errors.is_empty() {
        if let Err(e) = content.validate_and_normalise() {
            let line = match &e {
                RevisionError::TooDeep(id)
                | RevisionError::DuplicateId(id)
                | RevisionError::TooManyVerifications(id)
                | RevisionError::TooManyImages(id)
                | RevisionError::BadNumber(id, _)
                | RevisionError::MinAboveMax(id)
                | RevisionError::BadDecimals(id) => lines_of.get(id).copied().unwrap_or(1),
                _ => 1,
            };
            p.err(line, e.to_string());
        }
    }
    if !p.errors.is_empty() {
        return Err(p.errors);
    }
    let mut images: Vec<String> = content.all_nodes().flat_map(|n| n.images.iter().map(|i| i.sha256.clone())).collect();
    images.sort();
    images.dedup();
    Ok(Imported { title, description, content, images })
}

fn parse_node(
    p: &mut Parser,
    title: String,
    heading_line: usize,
    new_id: &mut impl FnMut() -> String,
    lines_of: &mut HashMap<String, usize>,
) -> Node {
    let id = new_id();
    lines_of.insert(id.clone(), heading_line);
    let title = clean(Field::NodeTitle, &title).unwrap_or_else(|e| {
        p.err(heading_line, format!("title: {e}"));
        String::new()
    });

    // Instructions: everything up to the verify block or the next heading.
    let mut text: Vec<&str> = Vec::new();
    while let Some(line) = p.peek() {
        if heading(line).is_some() || line.starts_with("```verify") {
            break;
        }
        text.push(unescape(line));
        p.i += 1;
    }
    let raw = trim_blank_lines(&text.join("\n"));
    let mut images: Vec<ImageRef> = Vec::new();
    let instructions = map_link_targets(&raw, |t| image_in_target(t).map(|hex| format!("{IMAGE_PATH}{hex}")));
    for (alt, hex) in image_refs(&instructions) {
        if !images.iter().any(|i| i.sha256.ends_with(&hex)) {
            images.push(ImageRef { sha256: format!("sha256:{hex}"), alt });
        }
    }
    let instructions = clean(Field::Instructions, &instructions).unwrap_or_else(|e| {
        p.err(heading_line, format!("instructions: {e}"));
        String::new()
    });

    let mut verifications = Vec::new();
    if p.peek().is_some_and(|l| l.starts_with("```verify")) {
        let start = p.line_no();
        p.i += 1;
        verifications = parse_verify(p, start, new_id, lines_of);
        // Only blank lines may follow, up to the next heading.
        while let Some(line) = p.peek() {
            if heading(line).is_some() {
                break;
            }
            if !line.trim().is_empty() {
                let n = p.line_no();
                p.err(n, "unexpected text after the verify block");
            }
            p.i += 1;
        }
    }
    Node { id, title, instructions, images, verifications, children: Vec::new() }
}

/// `![alt](/api/images/sha256:{hex})` occurrences, in order.
fn image_refs(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let needle = format!("]({IMAGE_PATH}");
    let mut from = 0;
    while let Some(i) = text[from..].find(&needle) {
        let at = from + i;
        let hex_start = at + needle.len();
        let hex = text.get(hex_start..hex_start + 64).unwrap_or("");
        if is_hex64(hex) {
            let before = &text[..at];
            let alt = before.rfind("![").map(|s| before[s + 2..].to_string()).unwrap_or_default();
            out.push((one_line(&alt).chars().take(200).collect(), hex.to_string()));
        }
        from = hex_start;
    }
    out
}

fn parse_verify(
    p: &mut Parser,
    start: usize,
    new_id: &mut impl FnMut() -> String,
    lines_of: &mut HashMap<String, usize>,
) -> Vec<Verification> {
    // Collect `- key: value` items with their line numbers.
    type Fields = Vec<(usize, String, String)>;
    let mut items: Vec<(usize, Fields)> = Vec::new();
    let mut closed = false;
    while let Some(line) = p.peek() {
        let n = p.line_no();
        p.i += 1;
        if line.trim_end() == "```" {
            closed = true;
            break;
        }
        if line.trim().is_empty() {
            continue;
        }
        let (new_item, body) = if let Some(b) = line.strip_prefix("- ") {
            (true, b)
        } else if let Some(b) = line.strip_prefix("  ") {
            (false, b)
        } else {
            p.err(n, "expected `- type: …` or an indented `key: value` in the verify block");
            continue;
        };
        if new_item {
            items.push((n, Vec::new()));
        }
        let Some((_, fields)) = items.last_mut() else {
            p.err(n, "verify block must start with `- type: …`");
            continue;
        };
        match body.split_once(':') {
            Some((k, v)) => match scalar(v) {
                Ok(v) => fields.push((n, k.trim().to_string(), v)),
                Err(e) => p.err(n, e),
            },
            None => p.err(n, "expected `key: value`"),
        }
    }
    if !closed {
        p.err(start, "verify block is not closed with ```");
    }

    let mut out = Vec::new();
    for (n, fields) in items {
        let get = |k: &str| fields.iter().find(|(_, key, _)| key == k).map(|(l, _, v)| (*l, v.clone()));
        for (l, k, _) in &fields {
            if !matches!(k.as_str(), "type" | "label" | "unit" | "min" | "max" | "target" | "decimals" | "optional" | "input") {
                p.err(*l, format!("unknown verification field `{k}`"));
            }
        }
        let optional = match get("optional") {
            None => false,
            Some((_, v)) if v == "true" => true,
            Some((_, v)) if v == "false" => false,
            Some((l, v)) => {
                p.err(l, format!("optional must be true or false, not `{v}`"));
                false
            }
        };
        let label = get("label").map(|(_, v)| v).unwrap_or_default();
        let number = |p: &mut Parser, k: &str| -> Option<String> {
            let (l, v) = get(k)?;
            match Decimal::parse(&v) {
                Some(d) => Some(d.canonical()),
                None => {
                    p.err(l, format!("{k} `{v}` is not a number"));
                    None
                }
            }
        };
        let kind = match get("type").map(|(_, v)| v).as_deref() {
            Some("checkbox") => VerificationKind::Checkbox,
            Some("text") => VerificationKind::Text,
            Some("image") => VerificationKind::Image,
            Some("part") => VerificationKind::Part,
            Some("number") => {
                let decimals = match get("decimals") {
                    None => None,
                    Some((l, v)) => match v.parse::<u8>() {
                        Ok(d) => Some(d),
                        Err(_) => {
                            p.err(l, format!("decimals `{v}` is not a whole number"));
                            None
                        }
                    },
                };
                VerificationKind::Number {
                    min: number(p, "min"),
                    max: number(p, "max"),
                    unit: get("unit").map(|(_, v)| v),
                    target: number(p, "target"),
                    decimals,
                }
            }
            Some(other) => {
                p.err(n, format!("unknown verification type `{other}`"));
                continue;
            }
            None => {
                p.err(n, "verification has no type");
                continue;
            }
        };
        if !matches!(kind, VerificationKind::Number { .. }) {
            for k in ["unit", "min", "max", "target", "decimals"] {
                if let Some((l, _)) = get(k) {
                    p.err(l, format!("`{k}` only applies to number verifications"));
                }
            }
        }
        let id = new_id();
        lines_of.insert(id.clone(), n);
        let input = get("input").map(|(_, v)| v).filter(|v| !v.is_empty());
        if input.is_none() && matches!(kind, VerificationKind::Part) {
            p.err(n, "a part verification needs `input:` (the part it picks for)");
            continue;
        }
        out.push(Verification { id, label, optional, kind, input });
    }
    out
}

/// A YAML scalar as this format writes it: a JSON-style double-quoted string, or a plain value
/// (with an optional ` # comment`).
fn scalar(v: &str) -> Result<String, String> {
    let v = v.trim();
    if v.starts_with('"') {
        return serde_json::from_str::<String>(v).map_err(|_| "badly quoted string".to_string());
    }
    if v.starts_with('\'') {
        let inner = v.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')).ok_or("badly quoted string")?;
        return Ok(inner.replace("''", "'"));
    }
    let v = match v.find(" #") {
        Some(i) => v[..i].trim_end(),
        None => v,
    };
    Ok(v.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::revision::fixtures::{node, number, v};
    use proptest::prelude::*;

    fn ids() -> impl FnMut() -> String {
        let mut n = 0;
        move || {
            n += 1;
            format!("id{n}")
        }
    }

    const SHA: &str = "sha256:7a3e000000000000000000000000000000000000000000000000000000000001";
    const SHA2: &str = "sha256:7a3e000000000000000000000000000000000000000000000000000000000002";

    /// Every feature of the format: steps, substeps, every verification type and number option,
    /// placed and unplaced images, Markdown that looks like structure, odd characters.
    fn everything() -> (ExportMeta, RevisionContent) {
        let mut s1 = node("s1", vec![v("v1", false, number(Some("1.0"), Some("2.5"))), v("v2", false, VerificationKind::Image)], vec![]);
        s1.title = "Inspect e-match continuity".into();
        s1.instructions = format!(
            "Measure continuity with the meter on the 200 Ω range.\n\n![Meter setup]({IMAGE_PATH}{})\n\n## Not a step\n\\# already escaped\n```verify\nnot a block\n```",
            hex_of(SHA)
        );
        s1.images =
            vec![ImageRef { sha256: SHA.into(), alt: "Meter setup".into() }, ImageRef { sha256: SHA2.into(), alt: "Unplaced".into() }];
        if let VerificationKind::Number { unit, target, decimals, .. } = &mut s1.verifications[0].kind {
            *unit = Some("Ω".into());
            *target = Some("1.75".into());
            *decimals = Some(2);
        }
        s1.verifications[0].label = "Resistance \"R\"".into();
        let mut s1a = node("s1a", vec![v("v3", true, VerificationKind::Text)], vec![]);
        s1a.title = "Record lot number".into();
        s1.children = vec![s1a];
        let mut s2 = node("s2", vec![v("v4", false, VerificationKind::Checkbox)], vec![]);
        s2.title = "Load black powder: 0.6 g #FFF".into();
        let mut s3 = node("s3", vec![], vec![]);
        s3.title = String::new();
        let meta = ExportMeta {
            kind: "revision".into(),
            procedure: "Ejection Charge Prep \"v2\"".into(),
            description: "Line one\nLine two".into(),
            revision: "C".into(),
            locked: Some("2026-10-21T19:20:00-04:00".into()),
            hash: Some(SHA.into()),
            extra: vec![],
        };
        let mut content = RevisionContent { make: None, steps: vec![s1, s2, s3] };
        content.validate_and_normalise().unwrap();
        (meta, content)
    }

    /// Ids and dates differ between export and import (EXP-05); strip them to compare.
    fn without_ids(mut c: RevisionContent) -> RevisionContent {
        fn strip(n: &mut Node) {
            n.id.clear();
            n.verifications.iter_mut().for_each(|v| v.id.clear());
            n.children.iter_mut().for_each(strip);
        }
        c.steps.iter_mut().for_each(strip);
        c
    }

    fn reimport_meta(meta: &ExportMeta, imported: &Imported) -> ExportMeta {
        ExportMeta { procedure: imported.title.clone(), description: imported.description.clone(), ..meta.clone() }
    }

    #[test]
    fn exp_01_revision_export_matches_appendix_a() {
        let (meta, content) = everything();
        let md = render(&meta, &content, &ImageLinks::default(), &Extras::default());
        assert!(md.starts_with("---\nformat: procedures/v1\nkind: revision\nprocedure: \"Ejection Charge Prep \\\"v2\\\"\"\n"));
        assert!(md.contains("# Ejection Charge Prep \"v2\" — Rev C\n\n## 1. Inspect e-match continuity\n\n"));
        assert!(md.contains(&format!("![Meter setup](images/{}.jpg)", hex_of(SHA))));
        assert!(md.contains("\n\\## Not a step\n\\\\# already escaped\n\\```verify\n"));
        assert!(md.contains("```verify\n- type: number\n  label: \"Resistance \\\"R\\\"\"\n  unit: \"Ω\"\n  min: 1.0\n  max: 2.5\n  target: 1.75\n  decimals: 2\n  optional: false\n- type: image\n"), "{md}");
        assert!(md.contains("### 1.1 Record lot number\n\n```verify\n- type: text\n  label: \"V v3\"\n  optional: true\n```"));
        assert!(md.contains("## 3.\n"));
    }

    #[test]
    fn exp_05_round_trip_is_identical_except_ids() {
        let (meta, content) = everything();
        for links in [ImageLinks::default(), ImageLinks { prefix: format!("https://app.example{IMAGE_PATH}"), suffix: String::new() }] {
            let first = render(&meta, &content, &links, &Extras::default());
            let imported = parse(&first, ids()).unwrap_or_else(|e| panic!("{e:?}\n{first}"));
            assert_eq!(imported.title, meta.procedure);
            assert_eq!(imported.description, meta.description);
            assert_eq!(imported.images, vec![SHA.to_string(), SHA2.to_string()]);
            let second = render(&reimport_meta(&meta, &imported), &imported.content, &links, &Extras::default());
            assert_eq!(first, second);
            // And a second trip changes nothing at all.
            let again = parse(&second, ids()).unwrap();
            assert_eq!(without_ids(again.content), without_ids(imported.content.clone()));
        }
    }

    #[test]
    fn exp_04_run_exports_are_refused() {
        let (mut meta, content) = everything();
        meta.kind = "run".into();
        let md =
            render(&meta, &content, &ImageLinks::default(), &Extras { tail: "## History\n\n- something".into(), ..Default::default() });
        let e = parse(&md, ids()).unwrap_err();
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].line, 3);
        assert!(e[0].message.contains("run export"));
    }

    #[test]
    fn exp_06_malformed_input_reports_line_numbers() {
        let md = "---\nformat: procedures/v2\nkind: revision\nprocedure: \"X\"\n---\n\n# X — Rev A\n\nstray text\n## 2. Wrong number\n\n```verify\n- type: number\n  label: \"N\"\n  min: abc\n  colour: red\n- type: dial\n```\nafter block\n### 3.1 Orphan\n";
        let e = parse(md, ids()).unwrap_err();
        let lines: Vec<(usize, &str)> = e.iter().map(|e| (e.line, e.message.as_str())).collect();
        assert!(lines.iter().any(|(l, m)| *l == 2 && m.contains("unsupported format")), "{lines:?}");
        assert!(lines.iter().any(|(l, _)| *l == 9), "{lines:?}");
        assert!(lines.iter().any(|(l, m)| *l == 10 && m.contains("expected step 1")), "{lines:?}");
        assert!(lines.iter().any(|(l, m)| *l == 15 && m.contains("not a number")), "{lines:?}");
        assert!(lines.iter().any(|(l, m)| *l == 16 && m.contains("colour")), "{lines:?}");
        assert!(lines.iter().any(|(l, m)| *l == 17 && m.contains("dial")), "{lines:?}");
        assert!(lines.iter().any(|(l, m)| *l == 19 && m.contains("after the verify")), "{lines:?}");
        assert!(lines.iter().any(|(l, m)| *l == 20 && m.contains("not under step")), "{lines:?}");
    }

    #[test]
    fn exp_06_validation_errors_point_at_the_node() {
        let md = "---\nformat: procedures/v1\nkind: revision\nprocedure: X\n---\n# X — Rev A\n## 1. A\n```verify\n- type: number\n  min: 3\n  max: 1\n```\n";
        let e = parse(md, ids()).unwrap_err();
        assert_eq!(e[0].line, 9, "{e:?}");
        assert!(e[0].message.contains("min is greater than max"));
    }

    /// docs/import-format.md is handed to people and agents as the import spec; its example
    /// must always import cleanly and mean what the document says it means.
    #[test]
    fn exp_04_import_guide_example_imports() {
        let doc = include_str!("../../../docs/import-format.md").replace("\r\n", "\n");
        let open = "<!-- example:start -->\n````markdown\n";
        let close = "\n````\n<!-- example:end -->";
        let start = doc.find(open).expect("example start marker") + open.len();
        let end = doc[start..].find(close).expect("example end marker") + start;
        let imported = parse(&doc[start..end], ids()).unwrap_or_else(|e| panic!("the guide's example doesn't import: {e:?}"));
        assert_eq!(imported.title, "Rocket prep");
        let steps = &imported.content.steps;
        assert_eq!(steps.len(), 4);
        assert_eq!(steps[1].children.len(), 1);
        assert_eq!(steps[1].children[0].title, "Let the glue dry");
        let len = &steps[0].verifications[0];
        assert!(
            matches!(&len.kind, VerificationKind::Number { min: Some(a), target: Some(t), max: Some(b), unit: Some(u), .. } if a == "298" && t == "300" && b == "302" && u == "mm")
        );
        assert_eq!(steps[1].verifications.len(), 2);
        assert!(steps[3].verifications[0].optional);
        assert!(steps[2].instructions.starts_with("**Caution:**"));
    }

    #[test]
    fn exp_06_front_matter_and_title_are_required() {
        assert_eq!(parse("# Hello", ids()).unwrap_err()[0].line, 1);
        assert!(parse("---\nformat: procedures/v1\n", ids()).unwrap_err()[0].message.contains("not closed"));
        let e = parse("---\nformat: procedures/v1\nkind: revision\nprocedure: X\n---\n## 1. A\n", ids()).unwrap_err();
        assert!(e[0].message.contains("Title"));
    }

    #[test]
    fn imports_crlf_and_bom() {
        let md = "\u{feff}---\r\nformat: procedures/v1\r\nkind: revision # or run\r\nprocedure: 'It''s'\r\nrevision: A\r\n---\r\n\r\n# It's — Rev A\r\n\r\n## 1. One\r\n\r\nDo it.\r\n";
        let i = parse(md, ids()).unwrap();
        assert_eq!(i.title, "It's");
        assert_eq!(i.content.steps[0].instructions, "Do it.");
    }

    #[test]
    fn exp_02_run_extras_are_placed_under_nodes_and_at_the_end() {
        let (mut meta, content) = everything();
        meta.kind = "run".into();
        meta.extra = vec![("run".into(), "Run 1".into()), ("bad key".into(), "x".into())];
        let mut extras = Extras { tail: "## History\n\n1. created".into(), ..Default::default() };
        extras.nodes.insert(content.steps[1].id.clone(), "```result\nstatus: completed\n```".into());
        let md = render(&meta, &content, &ImageLinks::default(), &extras);
        assert!(md.contains("kind: run\n"));
        assert!(md.contains("run: \"Run 1\"\n"));
        assert!(!md.contains("bad key"));
        assert!(md.contains("  optional: false\n```\n\n```result\nstatus: completed\n```\n\n## 3."));
        assert!(md.ends_with("## History\n\n1. created\n"));
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(300))]

        /// SEC-09: the importer never panics, whatever it's given.
        #[test]
        fn sec_09_parse_never_panics(s in "\\PC{0,400}") {
            let _ = parse(&s, ids());
        }

        #[test]
        fn sec_09_parse_never_panics_on_near_valid_input(body in "(## [0-9]\\.|### [0-9]\\.[0-9]|```verify|```|- type: (number|text)|  min: [0-9a-z.]{0,4}|\\\\?#+ x|!\\[a\\]\\(images/[0-9a-f]{0,64}\\.jpg\\)|[a-z ]{0,10}|\n){0,40}") {
            let md = format!("---\nformat: procedures/v1\nkind: revision\nprocedure: X\n---\n# X — Rev A\n{}", body.replace("\n\n", "\n"));
            let _ = parse(&md, ids());
        }

        /// EXP-05: any instruction text survives export and import (blank edges aside).
        #[test]
        fn exp_05_instructions_round_trip(text in "([#`\\\\a-z >*-]{0,12}\n?){0,12}", title in "[^\r\n\u{0}-\u{1f}\u{7f}-\u{9f}]{0,30}") {
            let mut n = node("n", vec![], vec![]);
            n.instructions = text.clone();
            n.title = title;
            let mut content = RevisionContent { make: None, steps: vec![n] };
            prop_assume!(content.validate_and_normalise().is_ok());
            let meta = ExportMeta { kind: "revision".into(), procedure: "P".into(), revision: "A".into(), ..Default::default() };
            let md = render(&meta, &content, &ImageLinks::default(), &Extras::default());
            let imported = parse(&md, ids()).map_err(|e| TestCaseError::fail(format!("{e:?}\n{md}")))?;
            prop_assert_eq!(&imported.content.steps[0].instructions, &trim_blank_lines(&content.steps[0].instructions));
            prop_assert_eq!(&imported.content.steps[0].title, &content.steps[0].title);
        }
    }
}
