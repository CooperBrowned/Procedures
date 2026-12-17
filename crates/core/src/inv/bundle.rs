//! TRC-07: part bundles. A part, optionally with its whole BOM tree, exported from one workspace
//! and imported into another with new numbers. The zip around it (JSON plus photos) is the
//! client's; this is the JSON and the checks on it.

use super::ipn::Kind;
use super::part::{Alternate, Parameter, SupplierListing};
use super::qty::Qty;
use super::stock::Tracking;
use super::units::{Factors, Form};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const FORMAT: &str = "procedures.part-bundle";
pub const VERSION: u32 = 1;
/// Most parts one bundle may hold.
pub const MAX_PARTS: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle {
    pub format: String,
    pub version: u32,
    pub source: Source,
    /// The part the bundle was exported from.
    pub root: String,
    pub parts: Vec<BundlePart>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub workspace_id: String,
    #[serde(default)]
    pub workspace_name: String,
    pub exported_ms: u64,
}

/// One part as exported: a catalog part, or a designed part's newest locked revision (its
/// draft when none is locked).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundlePart {
    /// Its id in the source workspace; BOM lines refer to parts by this.
    pub id: String,
    pub ipn: String,
    pub kind: Kind,
    pub name: String,
    #[serde(default)]
    pub is_mix: bool,
    pub tracking: Tracking,
    #[serde(default)]
    pub manufacturer: String,
    #[serde(default)]
    pub mpn: String,
    #[serde(default)]
    pub description: String,
    pub form: Form,
    #[serde(default)]
    pub factors: Factors,
    #[serde(default)]
    pub parameters: Vec<Parameter>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub alternates: Vec<Alternate>,
    #[serde(default)]
    pub suppliers: Vec<SupplierListing>,
    /// Tagged SHA-256 of each photo; the zip holds them as `photos/<hex>.jpg`.
    #[serde(default)]
    pub photos: Vec<String>,
    #[serde(default)]
    pub build_hours: Option<Qty>,
    #[serde(default)]
    pub lead_days: Option<Qty>,
    #[serde(default)]
    pub design_mass: Option<Qty>,
    /// The category's names in the source workspace, top first, to suggest one here.
    #[serde(default)]
    pub category: Vec<String>,
    #[serde(default)]
    pub bom: Vec<BundleLine>,
    /// §30: raw material's shape and kerf.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shape: Option<super::raw::Shape>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kerf: Option<Qty>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BundleLine {
    pub child: String,
    /// Per one canonical unit of the parent, in the child's canonical unit.
    pub qty: Qty,
    #[serde(default)]
    pub ref_des: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub substitutes: Vec<String>,
    /// RAW-09: a raw-material line's blank.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blank: Option<super::raw::Blank>,
    /// BOM-10: a serial child used up instead of fitted.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub used_up: bool,
    /// BOM-11: split out of the child.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<super::bom::Split>,
}

/// Check a bundle and order its parts children first, so each BOM line's child exists before its
/// parent is made.
pub fn order(b: &Bundle) -> Result<Vec<usize>, String> {
    if b.format != FORMAT {
        return Err("this isn't a part bundle".into());
    }
    if b.version != VERSION {
        return Err(format!("bundle version {} isn't supported; this app reads version {VERSION}", b.version));
    }
    if b.parts.is_empty() || b.parts.len() > MAX_PARTS {
        return Err(format!("a bundle holds 1–{MAX_PARTS} parts"));
    }
    let mut index = BTreeMap::new();
    for (i, p) in b.parts.iter().enumerate() {
        if index.insert(p.id.as_str(), i).is_some() {
            return Err(format!("{} appears twice", p.name));
        }
        if p.kind != Kind::Designed && !p.bom.is_empty() {
            return Err(format!("{} is a {} part but has a BOM", p.name, p.kind.name()));
        }
        if p.kind != Kind::Raw && p.shape.is_some() {
            return Err(format!("{}: only raw material has a shape", p.name));
        }
        if p.kind == Kind::Raw
            && p.shape.is_none()
            && !matches!(p.form, crate::inv::units::Form::Liquid | crate::inv::units::Form::Filament)
        {
            return Err(format!("{}: raw material has a shape, or is a liquid or filament", p.name));
        }
    }
    if !index.contains_key(b.root.as_str()) {
        return Err("the bundle's root part is missing".into());
    }
    for p in &b.parts {
        for l in &p.bom {
            for c in std::iter::once(&l.child).chain(&l.substitutes) {
                if !index.contains_key(c.as_str()) {
                    return Err(format!("{}'s BOM uses a part that isn't in the bundle", p.name));
                }
            }
        }
    }
    // Depth-first, children first; a part met again while open is a cycle.
    fn visit(i: usize, b: &Bundle, index: &BTreeMap<&str, usize>, open: &mut BTreeSet<usize>, done: &mut Vec<usize>) -> Result<(), String> {
        if done.contains(&i) {
            return Ok(());
        }
        if !open.insert(i) {
            return Err(format!("{}'s BOM contains itself", b.parts[i].name));
        }
        for l in &b.parts[i].bom {
            for c in std::iter::once(&l.child).chain(&l.substitutes) {
                visit(index[c.as_str()], b, index, open, done)?;
            }
        }
        open.remove(&i);
        done.push(i);
        Ok(())
    }
    let mut done = Vec::with_capacity(b.parts.len());
    let mut open = BTreeSet::new();
    for i in 0..b.parts.len() {
        visit(i, b, &index, &mut open, &mut done)?;
    }
    Ok(done)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(id: &str, kind: Kind, bom: &[&str]) -> BundlePart {
        BundlePart {
            id: id.into(),
            ipn: format!("X-{id}"),
            kind,
            name: id.to_uppercase(),
            is_mix: false,
            tracking: Tracking::None,
            manufacturer: String::new(),
            mpn: String::new(),
            description: String::new(),
            form: Form::Count,
            factors: Factors::default(),
            parameters: vec![],
            notes: String::new(),
            alternates: vec![],
            suppliers: vec![],
            photos: vec![],
            build_hours: None,
            lead_days: None,
            design_mass: None,
            category: vec![],
            bom: bom
                .iter()
                .map(|c| BundleLine {
                    child: c.to_string(),
                    qty: Qty::whole(1),
                    ref_des: String::new(),
                    notes: String::new(),
                    substitutes: vec![],
                    blank: None,
                    used_up: false,
                    split: None,
                })
                .collect(),
            shape: None,
            kerf: None,
        }
    }

    fn bundle(parts: Vec<BundlePart>) -> Bundle {
        Bundle {
            format: FORMAT.into(),
            version: VERSION,
            source: Source { workspace_id: "w".into(), workspace_name: String::new(), exported_ms: 0 },
            root: parts[0].id.clone(),
            parts,
        }
    }

    #[test]
    fn trc_07_bundles_order_children_first_and_refuse_bad_ones() {
        let b = bundle(vec![
            part("top", Kind::Designed, &["sub", "nut"]),
            part("sub", Kind::Designed, &["nut"]),
            part("nut", Kind::Catalogue, &[]),
        ]);
        let ids: Vec<&str> = order(&b).unwrap().into_iter().map(|i| b.parts[i].id.as_str()).collect();
        assert_eq!(ids, ["nut", "sub", "top"]);

        let cyc = bundle(vec![part("a", Kind::Designed, &["b"]), part("b", Kind::Designed, &["a"])]);
        assert!(order(&cyc).unwrap_err().contains("contains itself"));
        let missing = bundle(vec![part("a", Kind::Designed, &["ghost"])]);
        assert!(order(&missing).unwrap_err().contains("isn't in the bundle"));
        let twice = bundle(vec![part("a", Kind::Catalogue, &[]), part("a", Kind::Catalogue, &[])]);
        assert!(order(&twice).unwrap_err().contains("twice"));
        let cat_bom = bundle(vec![part("a", Kind::Catalogue, &["a"])]);
        assert!(order(&cat_bom).unwrap_err().contains("catalog part but has a BOM"));
        let mut wrong = bundle(vec![part("a", Kind::Catalogue, &[])]);
        wrong.format = "zip".into();
        assert!(order(&wrong).is_err());
        let mut newer = bundle(vec![part("a", Kind::Catalogue, &[])]);
        newer.version = 2;
        assert!(order(&newer).unwrap_err().contains("version 2"));
    }
}
