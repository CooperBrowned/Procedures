//! TRC-06: CSV import rows. The client maps spreadsheet columns onto [`RowIn`] (with presets for
//! KiCad BOMs and InvenTree exports); this module checks each row's own fields, and the Workspace
//! DO checks the rest (categories, locations, existing parts) before anything is created.

use super::ipn::Kind;
use super::location::{self, Location};
use super::qty::Qty;
use super::stock::Tracking;
use super::units::{lookup, Dimension, Form};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Most rows one import may hold.
pub const MAX_ROWS: usize = 5_000;

/// One spreadsheet row after column mapping. Every field is text as typed; blank means unset.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RowIn {
    pub name: String,
    /// `catalog` (default; `catalogue` also accepted) or `designed`.
    pub kind: String,
    /// A category of this year's tree: its name, its code path (`E-PW`, `EPW`), or a value the
    /// person mapped to one.
    pub category: String,
    pub description: String,
    pub manufacturer: String,
    pub mpn: String,
    /// An existing part's number, to add stock to it instead of making a part.
    pub ipn: String,
    /// The part's number in the system it comes from. Kept read-only on the new part; a row whose
    /// old number is already on a part adds to that part instead.
    pub former_ipn: String,
    pub unit: String,
    /// `none` (default), `lot` or `serial`; `true`/`yes` mean serial (InvenTree's "Trackable").
    pub tracking: String,
    pub supplier: String,
    pub sku: String,
    pub url: String,
    /// Opening stock, in `unit`.
    pub qty: String,
    /// A location path (`Storage › Shelf B`, `Shelf B`, `Storage/Shelf B`).
    pub location: String,
    /// USD per one `unit`.
    pub unit_price: String,
    pub expiry: String,
    pub supplier_lot: String,
    pub notes: String,
}

/// A row's own fields, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub kind: Kind,
    /// PART-03: a recipe (a designed part numbered with the recipe letter, never stocked).
    pub is_mix: bool,
    pub form: Form,
    /// The unit quantities were typed in (the form's canonical unit when blank).
    pub unit: String,
    pub tracking: Tracking,
    pub qty: Option<Qty>,
    /// Total paid for `qty`, USD.
    pub total_paid: Option<Qty>,
    pub location: Vec<String>,
}

fn t(s: &str) -> &str {
    s.trim()
}

/// Check one row's own fields (TRC-06). Errors read as a sentence the person can act on.
pub fn check(r: &RowIn) -> Result<Row, String> {
    let name = t(&r.name);
    if name.is_empty() && t(&r.ipn).is_empty() && t(&r.mpn).is_empty() {
        return Err("needs a name (or the IPN or MPN of a part that already exists)".into());
    }
    let (kind, is_mix) = match t(&r.kind).to_lowercase().as_str() {
        "" | "catalogue" | "catalog" | "c" | "buy" | "purchased" => (Kind::Catalogue, false),
        "designed" | "d" | "make" | "assembly" => (Kind::Designed, false),
        "recipe" | "mixture" | "mix" => (Kind::Designed, true),
        "raw" | "raw material" | "material" | "m" => (Kind::Raw, false),
        other => return Err(format!("kind \"{other}\" isn't catalog, designed, raw or recipe")),
    };
    let mut tracking = match t(&r.tracking).to_lowercase().as_str() {
        "" | "none" | "no" | "false" | "0" => Tracking::None,
        "lot" | "batch" => Tracking::Lot,
        "serial" | "yes" | "true" | "1" => Tracking::Serial,
        other => return Err(format!("tracking \"{other}\" isn't none, lot or serial")),
    };
    let unit = t(&r.unit);
    // PART-02, RAW-15: a recipe and a liquid raw material are liquids, in grams unless given.
    let liquid_kind = is_mix || kind == Kind::Raw;
    let (form, unit) = if unit.is_empty() && liquid_kind {
        (Form::Liquid, "g".to_string())
    } else if unit.is_empty() {
        (Form::Count, "ea".to_string())
    } else {
        let Some(def) = lookup(unit) else { return Err(format!("\"{unit}\" isn't a unit this app knows")) };
        let form = match def.dimension {
            Dimension::Count => Form::Count,
            Dimension::Length => Form::Length,
            Dimension::Area => Form::Area,
            Dimension::Mass => Form::Liquid,
            Dimension::Volume => return Err(format!("\"{unit}\" is a volume; give liquids in a mass unit (g, kg)")),
            Dimension::Spool => return Err(format!("\"{unit}\" is for filament; add filament in the app")),
        };
        (form, def.symbol.to_string())
    };
    let qty = match t(&r.qty) {
        "" => None,
        q => match Qty::parse(q) {
            Some(q) if q.is_positive() => Some(q),
            Some(q) if q.is_zero() => None,
            _ => return Err(format!("quantity \"{q}\" isn't a positive number")),
        },
    };
    // PART-02: designed and catalog parts are counted, a recipe is a liquid; a bought liquid
    // is a raw material (RAW-15), always lot-tracked. Cut stock has a shape, so it's added in the app.
    let kind = if kind == Kind::Catalogue && form == Form::Liquid { Kind::Raw } else { kind };
    match (kind, is_mix, form) {
        (Kind::Designed, false, f) if f != Form::Count => {
            return Err(format!("a designed part is counted in whole items, not \"{unit}\"; leave the unit blank"))
        }
        (Kind::Catalogue, _, f) if f != Form::Count => {
            return Err(format!(
                "a catalog part is counted in whole items, not \"{unit}\"; stock cut to size is a raw material, added in the app"
            ))
        }
        (Kind::Designed, true, f) if f != Form::Liquid => return Err(format!("a recipe is a liquid, given in g or kg, not \"{unit}\"")),
        (Kind::Raw, _, f) if f != Form::Liquid => {
            return Err(format!(
                "only a liquid raw material can be imported (in g or kg, not \"{unit}\"); add stock cut to size in the app"
            ))
        }
        _ => {}
    }
    if kind == Kind::Raw {
        tracking = Tracking::Lot;
    }
    if is_mix && (qty.is_some() || tracking != Tracking::None) {
        return Err("a recipe is never stocked or tracked; leave the quantity and tracking blank".into());
    }
    if qty.is_some() && kind == Kind::Designed {
        return Err("a designed part starts as a draft, which can't hold stock; leave the quantity blank".into());
    }
    if qty.is_some_and(|q| tracking == Tracking::Serial && !q.is_whole()) {
        return Err("serial parts are stocked in whole units".into());
    }
    let total_paid = match t(&r.unit_price).trim_start_matches('$') {
        "" => None,
        p => match (Qty::parse(p.trim()), qty) {
            (Some(p), _) if p.is_negative() => return Err("the unit price can't be negative".into()),
            (Some(p), Some(q)) => p.checked_mul(q),
            (Some(_), None) => None,
            (None, _) => return Err(format!("unit price \"{p}\" isn't a number of dollars")),
        },
    };
    let location = split_path(&r.location);
    Ok(Row { name: name.to_string(), kind, is_mix, form, unit, tracking, qty, total_paid, location })
}

/// `Storage › Shelf B`, `Storage > Shelf B` or `Storage/Shelf B` → its names.
pub fn split_path(s: &str) -> Vec<String> {
    s.split(['›', '>', '/', '\\']).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
}

/// Find a location by its path, from the root or from just under it, or by a name only one
/// location has. Inactive locations don't take new stock.
pub fn find_location<'a>(tree: &'a BTreeMap<String, Location>, path: &[String]) -> Option<&'a Location> {
    if path.is_empty() {
        return None;
    }
    let norm = |v: &[String]| v.iter().map(|s| s.to_lowercase()).collect::<Vec<_>>();
    let want = norm(path);
    let live = || tree.values().filter(|l| !l.inactive);
    let full = |l: &Location| norm(&location::path(tree, &l.id));
    if let Some(l) = live().find(|l| full(l) == want || full(l).get(1..) == Some(&want[..])) {
        return Some(l);
    }
    if want.len() == 1 {
        let mut named = live().filter(|l| l.name.to_lowercase() == want[0]);
        if let (Some(l), None) = (named.next(), named.next()) {
            return Some(l);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(pairs: &[(&str, &str)]) -> RowIn {
        let mut v = serde_json::Map::new();
        for (k, x) in pairs {
            v.insert(k.to_string(), serde_json::Value::String(x.to_string()));
        }
        serde_json::from_value(serde_json::Value::Object(v)).unwrap()
    }

    #[test]
    fn trc_06_rows_are_checked_with_reasons() {
        let r = check(&row(&[("name", "M3 nut"), ("qty", "100"), ("unit", "pcs"), ("unit_price", "$0.02")])).unwrap();
        assert_eq!((r.kind, r.form, r.unit.as_str(), r.tracking), (Kind::Catalogue, Form::Count, "ea", Tracking::None));
        assert_eq!(r.qty, Qty::parse("100"));
        assert_eq!(r.total_paid, Qty::parse("2"));

        // RAW-15: a bought liquid is a raw material, lot-tracked whatever the row says.
        let r = check(&row(&[("name", "Epoxy"), ("unit", "kg"), ("qty", "1.5")])).unwrap();
        assert_eq!((r.kind, r.form, r.tracking), (Kind::Raw, Form::Liquid, Tracking::Lot));
        let r = check(&row(&[("name", "Acetone"), ("kind", "raw")])).unwrap();
        assert_eq!((r.kind, r.form, r.unit.as_str()), (Kind::Raw, Form::Liquid, "g"));
        // A recipe with no unit is a liquid in grams.
        assert_eq!(check(&row(&[("name", "Potting"), ("kind", "recipe")])).unwrap().form, Form::Liquid);
        assert_eq!(check(&row(&[("name", "Board"), ("tracking", "True")])).unwrap().tracking, Tracking::Serial);
        // PART-03: a recipe is its own kind in a CSV.
        let r = check(&row(&[("name", "Epoxy mix"), ("kind", "Recipe"), ("unit", "g")])).unwrap();
        assert_eq!((r.kind, r.is_mix, r.form), (Kind::Designed, true, Form::Liquid));

        for (bad, why) in [
            (row(&[]), "needs a name"),
            (row(&[("name", "x"), ("kind", "virtual")]), "isn't catalog, designed, raw or recipe"),
            (row(&[("name", "x"), ("unit", "m")]), "catalog part is counted"),
            (row(&[("name", "x"), ("kind", "raw"), ("unit", "m")]), "only a liquid raw material"),
            (row(&[("name", "x"), ("kind", "recipe"), ("unit", "ea")]), "a recipe is a liquid"),
            (row(&[("name", "x"), ("kind", "designed"), ("unit", "m")]), "counted in whole items"),
            (row(&[("name", "x"), ("kind", "recipe"), ("unit", "g"), ("qty", "5")]), "never stocked"),
            (row(&[("name", "x"), ("kind", "recipe"), ("tracking", "lot")]), "never stocked"),
            (row(&[("name", "x"), ("unit", "furlong")]), "isn't a unit"),
            (row(&[("name", "x"), ("unit", "mL")]), "volume"),
            (row(&[("name", "x"), ("qty", "-3")]), "positive"),
            (row(&[("name", "x"), ("qty", "ten")]), "positive"),
            (row(&[("name", "x"), ("kind", "designed"), ("qty", "1")]), "draft"),
            (row(&[("name", "x"), ("tracking", "serial"), ("qty", "1.5")]), "whole"),
            (row(&[("name", "x"), ("qty", "1"), ("unit_price", "free")]), "dollars"),
            (row(&[("name", "x"), ("tracking", "maybe")]), "tracking"),
        ] {
            let e = check(&bad).unwrap_err();
            assert!(e.contains(why), "{e} should mention {why}");
        }
        // Unknown columns are refused rather than silently dropped.
        assert!(serde_json::from_str::<RowIn>(r#"{"nmae":"x"}"#).is_err());
    }

    #[test]
    fn trc_06_locations_by_path_or_unique_name() {
        let mut tree = BTreeMap::new();
        let mut add = |id: &str, parent: Option<&str>, name: &str| {
            tree.insert(
                id.to_string(),
                Location { id: id.into(), parent_id: parent.map(String::from), name: name.into(), inactive: false, notes: String::new() },
            );
        };
        add("root", None, "Storage");
        add("a", Some("root"), "Shelf A");
        add("b", Some("root"), "Shelf B");
        add("a1", Some("a"), "Bin 1");
        add("b1", Some("b"), "Bin 1");
        let find = |s: &str| find_location(&tree, &split_path(s)).map(|l| l.id.as_str());
        assert_eq!(find("Storage › Shelf B"), Some("b"));
        assert_eq!(find("shelf a / bin 1"), Some("a1"));
        assert_eq!(find("Storage>Shelf B>Bin 1"), Some("b1"));
        assert_eq!(find("Shelf B"), Some("b"));
        assert_eq!(find("Bin 1"), None, "two bins share the name");
        assert_eq!(find("Attic"), None);
        assert_eq!(find(""), None);
    }
}
