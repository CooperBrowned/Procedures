//! BOM-07: BOM as CSV, indented (every level, with quantities per parent and in total) or
//! flattened (the raw parts, summed across sub-assemblies), with cost and mass.

use super::bom::{bom_lines, rollup, Catalog, Key, MAX_DEPTH};
use super::csv;
use super::qty::Qty;
use std::collections::BTreeMap;

/// How a part shows up in the export.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Label {
    pub ipn: String,
    pub name: String,
    pub rev: String,
    pub unit: String,
}

fn opt(q: Option<Qty>) -> String {
    q.map(|q| q.to_string()).unwrap_or_default()
}

/// Unit cost and mass of a key (None when part of it is unknown), as BOM-05 rolls them up.
fn unit_figures(cat: &dyn Catalog, key: &Key) -> (Option<Qty>, Option<Qty>) {
    let r = rollup(cat, key);
    ((r.missing_cost.is_empty()).then_some(r.cost), (r.missing_mass.is_empty()).then_some(r.mass))
}

fn times(a: Option<Qty>, b: Qty) -> Option<Qty> {
    a.and_then(|a| a.checked_mul(b))
}

pub fn indented(cat: &dyn Catalog, root: &Key, label: &dyn Fn(&Key) -> Label) -> String {
    let mut out = csv::row(
        &[
            "Level",
            "IPN",
            "Name",
            "Rev",
            "Qty per parent",
            "Total qty",
            "Unit",
            "Ref des",
            "Unit cost (USD)",
            "Ext. cost (USD)",
            "Unit mass (g)",
            "Ext. mass (g)",
            "Missing",
        ]
        .map(String::from),
    );
    fn walk(cat: &dyn Catalog, key: &Key, mult: Qty, depth: usize, label: &dyn Fn(&Key) -> Label, out: &mut String) {
        if depth > MAX_DEPTH {
            return;
        }
        for l in bom_lines(cat, key) {
            let child: Key = (l.child_part_id.clone(), l.child_revision_id.clone());
            let total = mult.checked_mul(l.rollup_factor()).unwrap_or_default();
            let lb = label(&child);
            let (cost, mass) = unit_figures(cat, &child);
            let missing =
                [cost.is_none().then_some("cost"), mass.is_none().then_some("mass")].into_iter().flatten().collect::<Vec<_>>().join(" ");
            out.push_str(&csv::row(&[
                depth.to_string(),
                lb.ipn,
                lb.name,
                lb.rev,
                // BOM-11: a split line's share of its child for one of the parent.
                l.rollup_factor().to_string(),
                total.to_string(),
                lb.unit,
                l.ref_des.clone(),
                opt(cost),
                opt(times(cost, total)),
                opt(mass),
                opt(times(mass, total)),
                missing,
            ]));
            walk(cat, &child, total, depth + 1, label, out);
        }
    }
    walk(cat, root, Qty::whole(1), 1, label, &mut out);
    out
}

pub fn flattened(cat: &dyn Catalog, root: &Key, label: &dyn Fn(&Key) -> Label) -> String {
    let mut totals: BTreeMap<Key, Qty> = BTreeMap::new();
    fn walk(cat: &dyn Catalog, key: &Key, mult: Qty, depth: usize, totals: &mut BTreeMap<Key, Qty>) {
        for l in bom_lines(cat, key) {
            let child: Key = (l.child_part_id.clone(), l.child_revision_id.clone());
            let total = mult.checked_mul(l.rollup_factor()).unwrap_or_default();
            if depth < MAX_DEPTH && !bom_lines(cat, &child).is_empty() {
                walk(cat, &child, total, depth + 1, totals);
            } else {
                let t = totals.entry(child).or_default();
                *t = t.checked_add(total).unwrap_or(*t);
            }
        }
    }
    walk(cat, root, Qty::whole(1), 1, &mut totals);
    let mut rows: Vec<(Label, Key, Qty)> = totals.into_iter().map(|(k, q)| (label(&k), k, q)).collect();
    rows.sort_by(|a, b| a.0.ipn.cmp(&b.0.ipn));
    let mut out = csv::row(
        &["IPN", "Name", "Rev", "Total qty", "Unit", "Unit cost (USD)", "Ext. cost (USD)", "Unit mass (g)", "Ext. mass (g)", "Missing"]
            .map(String::from),
    );
    for (lb, key, total) in rows {
        let (cost, mass) = unit_figures(cat, &key);
        let missing =
            [cost.is_none().then_some("cost"), mass.is_none().then_some("mass")].into_iter().flatten().collect::<Vec<_>>().join(" ");
        out.push_str(&csv::row(&[
            lb.ipn,
            lb.name,
            lb.rev,
            total.to_string(),
            lb.unit,
            opt(cost),
            opt(times(cost, total)),
            opt(mass),
            opt(times(mass, total)),
            missing,
        ]));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inv::bom::{BomLine, MemCatalog, PartInfo, RevInfo};
    use crate::inv::ipn::Kind;
    use crate::inv::stock::Tracking;
    use crate::inv::units::{Factors, Form};

    fn q(s: &str) -> Qty {
        Qty::parse(s).unwrap()
    }

    fn part(kind: Kind, price: Option<&str>, mass: Option<&str>) -> PartInfo {
        PartInfo {
            kind,
            form: Form::Count,
            factors: Factors { unit_mass: if kind == Kind::Catalogue { mass.map(q) } else { None }, ..Factors::default() },
            tracking: Tracking::None,
            is_mix: false,
            design_mass: if kind == Kind::Designed { mass.map(q) } else { None },
            est_price: price.map(q),
            obsolete: false,
            void: false,
            shape: None,
        }
    }

    fn line(id: &str, child: &str, rev: Option<&str>, qty: &str, refs: &str) -> BomLine {
        BomLine {
            id: id.into(),
            child_part_id: child.into(),
            child_revision_id: rev.map(String::from),
            qty: q(qty),
            ref_des: refs.into(),
            notes: String::new(),
            substitutes: vec![],
            blank: None,
            used_up: false,
            split: None,
        }
    }

    /// Rocket ← 2 × fin can (← 4 screws, 1 epoxy kit) + 1 nose cone (no price).
    fn fixture() -> MemCatalog {
        let mut c = MemCatalog::default();
        c.parts.insert("rocket".into(), part(Kind::Designed, None, None));
        c.parts.insert("fincan".into(), part(Kind::Designed, None, None));
        c.parts.insert("nose".into(), part(Kind::Designed, None, Some("120")));
        c.parts.insert("screw".into(), part(Kind::Catalogue, Some("0.25"), Some("1.5")));
        c.parts.insert("kit".into(), part(Kind::Catalogue, Some("12"), Some("40")));
        let rev = |bom: Vec<BomLine>| RevInfo { letter: "A".into(), locked: true, inactive: false, superseded_by: None, bom };
        c.revisions.insert(
            ("rocket".into(), "r".into()),
            rev(vec![line("1", "fincan", Some("f"), "2", ""), line("2", "nose", Some("n"), "1", "")]),
        );
        c.revisions
            .insert(("fincan".into(), "f".into()), rev(vec![line("3", "screw", None, "4", "S1-S4"), line("4", "kit", None, "1", "")]));
        c.revisions.insert(("nose".into(), "n".into()), rev(vec![]));
        c
    }

    fn label(k: &Key) -> Label {
        Label { ipn: k.0.to_uppercase(), name: k.0.clone(), rev: if k.1.is_some() { "A".into() } else { String::new() }, unit: "ea".into() }
    }

    #[test]
    fn bom_07_indented_matches_fixture() {
        let csv = indented(&fixture(), &("rocket".into(), Some("r".into())), &label);
        let expected = "Level,IPN,Name,Rev,Qty per parent,Total qty,Unit,Ref des,Unit cost (USD),Ext. cost (USD),Unit mass (g),Ext. mass (g),Missing\r\n\
1,FINCAN,fincan,A,2,2,ea,,13,26,46,92,\r\n\
2,SCREW,screw,,4,8,ea,S1-S4,0.25,2,1.5,12,\r\n\
2,KIT,kit,,1,2,ea,,12,24,40,80,\r\n\
1,NOSE,nose,A,1,1,ea,,,,120,120,cost\r\n";
        assert_eq!(csv, expected);
    }

    #[test]
    fn bom_07_flattened_matches_fixture() {
        let csv = flattened(&fixture(), &("rocket".into(), Some("r".into())), &label);
        let expected = "IPN,Name,Rev,Total qty,Unit,Unit cost (USD),Ext. cost (USD),Unit mass (g),Ext. mass (g),Missing\r\n\
KIT,kit,,2,ea,12,24,40,80,\r\n\
NOSE,nose,A,1,ea,,,120,120,cost\r\n\
SCREW,screw,,8,ea,0.25,2,1.5,12,\r\n";
        assert_eq!(csv, expected);
    }
}
