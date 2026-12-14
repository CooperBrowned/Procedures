//! The workspace ledger (STK-11, PART-23, D75): one append-only, hash-chained log per
//! workspace of every stock operation and every committed part change. A stock batch (e.g. a
//! run's completion postings) is a single entry, so it is atomic in history as well as state.

use super::stock::StockOp;
use crate::hash::sha256_tagged;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum LedgerBody {
    /// Stock operations applied together (STK-05, MAKE-08). `run_id` is set for run postings.
    #[serde(rename = "stock.batch")]
    StockBatch { ops: Vec<StockOp>, run_id: Option<String>, note: Option<String> },
    #[serde(rename = "part.created")]
    PartCreated { part_id: String, ipn: String, snapshot: Value },
    /// A committed field change (PART-22/23). `revision_id` for revision-scoped fields.
    #[serde(rename = "part.field_set")]
    PartFieldSet { part_id: String, revision_id: Option<String>, field: String, old: Value, new: Value },
    #[serde(rename = "part.revision_started")]
    RevisionStarted { part_id: String, revision_id: String, letter: String, ipn: String },
    #[serde(rename = "part.revision_locked")]
    RevisionLocked { part_id: String, revision_id: String, content_hash: String },
    #[serde(rename = "part.revision_inactive_set")]
    RevisionInactiveSet { part_id: String, revision_id: String, inactive: bool },
    #[serde(rename = "part.obsolete_set")]
    PartObsoleteSet { part_id: String, obsolete: bool },
    #[serde(rename = "part.voided")]
    PartVoided { part_id: String, reason: String },
    #[serde(rename = "part.refiled")]
    PartRefiled { part_id: String, old_ipn: String, new_ipn: String },
    /// IPN-01: filed in another category; `from`/`to` are written as shown (`27CAS`).
    #[serde(rename = "part.moved")]
    PartMoved { part_id: String, from: Option<String>, to: String, from_id: Option<String>, to_id: String },
    /// RAW-13: a material's default category for its pieces, written as shown (`27CAS`); None is none.
    #[serde(rename = "part.piece_category_set")]
    PieceCategorySet { part_id: String, from: Option<String>, to: Option<String> },
    /// Category tree, year stamp, kind letters (TRC-08).
    #[serde(rename = "settings.changed")]
    SettingsChanged { what: String, old: Value, new: Value },
    #[serde(rename = "location.changed")]
    LocationChanged { location_id: String, old: Value, new: Value },
    /// A stock item's descriptive field (notes, expiry, mass…), not its quantity (STK-02).
    #[serde(rename = "stock.item_edited")]
    StockItemEdited { item_id: String, field: String, old: Value, new: Value },
}

impl LedgerBody {
    pub fn type_name(&self) -> &'static str {
        match self {
            LedgerBody::StockBatch { .. } => "stock.batch",
            LedgerBody::PartCreated { .. } => "part.created",
            LedgerBody::PartFieldSet { .. } => "part.field_set",
            LedgerBody::RevisionStarted { .. } => "part.revision_started",
            LedgerBody::RevisionLocked { .. } => "part.revision_locked",
            LedgerBody::RevisionInactiveSet { .. } => "part.revision_inactive_set",
            LedgerBody::PartObsoleteSet { .. } => "part.obsolete_set",
            LedgerBody::PartVoided { .. } => "part.voided",
            LedgerBody::PartRefiled { .. } => "part.refiled",
            LedgerBody::PartMoved { .. } => "part.moved",
            LedgerBody::PieceCategorySet { .. } => "part.piece_category_set",
            LedgerBody::SettingsChanged { .. } => "settings.changed",
            LedgerBody::LocationChanged { .. } => "location.changed",
            LedgerBody::StockItemEdited { .. } => "stock.item_edited",
        }
    }

    /// The part this entry is about, for the part's History tab.
    pub fn part_id(&self) -> Option<&str> {
        match self {
            LedgerBody::PartCreated { part_id, .. }
            | LedgerBody::PartFieldSet { part_id, .. }
            | LedgerBody::RevisionStarted { part_id, .. }
            | LedgerBody::RevisionLocked { part_id, .. }
            | LedgerBody::RevisionInactiveSet { part_id, .. }
            | LedgerBody::PartObsoleteSet { part_id, .. }
            | LedgerBody::PartVoided { part_id, .. }
            | LedgerBody::PartRefiled { part_id, .. }
            | LedgerBody::PartMoved { part_id, .. }
            | LedgerBody::PieceCategorySet { part_id, .. } => Some(part_id),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerEntry {
    /// Append order within the workspace, from 1.
    pub seq: u64,
    pub id: String,
    pub workspace_id: String,
    pub actor_user_id: String,
    /// Server time, UTC epoch ms.
    pub at_ms: u64,
    #[serde(flatten)]
    pub body: LedgerBody,
    pub prev_hash: String,
    pub hash: String,
}

/// `prev_hash` of the first entry.
pub const GENESIS: &str = "sha256:0000000000000000000000000000000000000000000000000000000000000000";

impl LedgerEntry {
    pub fn compute_hash(&self) -> String {
        #[derive(Serialize)]
        struct Hashed<'a> {
            seq: u64,
            id: &'a str,
            workspace_id: &'a str,
            actor_user_id: &'a str,
            at_ms: u64,
            #[serde(flatten)]
            body: &'a LedgerBody,
            prev_hash: &'a str,
        }
        let h = Hashed {
            seq: self.seq,
            id: &self.id,
            workspace_id: &self.workspace_id,
            actor_user_id: &self.actor_user_id,
            at_ms: self.at_ms,
            body: &self.body,
            prev_hash: &self.prev_hash,
        };
        sha256_tagged(&serde_json::to_vec(&h).expect("ledger entry is serialisable"))
    }

    /// Seal a new entry after `prev` (`None` for the first).
    pub fn seal(prev: Option<(u64, &str)>, id: String, workspace_id: String, actor_user_id: String, at_ms: u64, body: LedgerBody) -> Self {
        let (seq, prev_hash) = match prev {
            Some((s, h)) => (s + 1, h.to_string()),
            None => (1, GENESIS.to_string()),
        };
        let mut e = Self { seq, id, workspace_id, actor_user_id, at_ms, body, prev_hash, hash: String::new() };
        e.hash = e.compute_hash();
        e
    }
}

/// STK-11: check a run of consecutive entries. Returns the `seq` of the first bad entry.
/// `before` is the hash the first entry should chain from (`GENESIS` for a full log).
pub fn verify_chain(entries: &[LedgerEntry], before: &str) -> Result<(), u64> {
    let mut prev = before.to_string();
    let first = entries.first().map_or(1, |e| e.seq);
    for (expected_seq, e) in (first..).zip(entries) {
        if e.seq != expected_seq || e.prev_hash != prev || e.hash != e.compute_hash() {
            return Err(e.seq);
        }
        prev = e.hash.clone();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inv::qty::Qty;
    use serde_json::json;

    fn chain(n: usize) -> Vec<LedgerEntry> {
        let mut out: Vec<LedgerEntry> = Vec::new();
        for i in 0..n {
            let prev = out.last().map(|e| (e.seq, e.hash.as_str()));
            let body = if i % 2 == 0 {
                LedgerBody::PartFieldSet {
                    part_id: "p1".into(),
                    revision_id: None,
                    field: "name".into(),
                    old: json!("a"),
                    new: json!(format!("b{i}")),
                }
            } else {
                LedgerBody::StockBatch {
                    ops: vec![StockOp::UseUp { item_id: "x".into(), qty: Qty::whole(1), reason: Some("r".into()), used_for: None }],
                    run_id: None,
                    note: None,
                }
            };
            out.push(LedgerEntry::seal(prev, format!("e{i}"), "w1".into(), "u1".into(), 1_000 + i as u64, body));
        }
        out
    }

    #[test]
    fn stk_11_chain_verifies() {
        let c = chain(6);
        assert_eq!(verify_chain(&c, GENESIS), Ok(()));
        assert_eq!(verify_chain(&c[3..], &c[2].hash), Ok(()), "a window verifies from its predecessor");
    }

    #[test]
    fn stk_11_tampering_breaks_the_chain() {
        let mut c = chain(5);
        if let LedgerBody::PartFieldSet { new, .. } = &mut c[2].body {
            *new = json!("forged");
        }
        assert_eq!(verify_chain(&c, GENESIS), Err(3));
        let mut c = chain(5);
        c.remove(1);
        assert_eq!(verify_chain(&c, GENESIS), Err(3), "a removed entry breaks the sequence");
    }

    #[test]
    fn ledger_serialises_with_type_tags() {
        let c = chain(2);
        let v = serde_json::to_value(&c[1]).unwrap();
        assert_eq!(v["type"], "stock.batch");
        assert_eq!(v["payload"]["ops"][0]["op"], "use_up");
        assert_eq!(v["payload"]["ops"][0]["qty"], "1");
        let back: LedgerEntry = serde_json::from_value(v).unwrap();
        assert_eq!(back, c[1]);
    }
}
