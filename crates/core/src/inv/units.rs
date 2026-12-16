//! Unit forms and conversions (§23, UNIT-01..07).
//!
//! Every part has a [`Form`] that fixes its canonical unit: each, meter, square meter, or gram
//! (liquids and 3D printer filament are kept by mass, UNIT-02, RAW-17). Users may type any unit of a compatible dimension; a
//! part's [`Factors`] bridge mass to count, length, area or volume.

use super::qty::{Qty, Ratio};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    Count,
    Length,
    Area,
    Liquid,
    /// RAW-17: 3D printer filament, kept by mass; in spools (a kilogram each unless the part
    /// says otherwise), and by length once its g/m is set.
    Filament,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dimension {
    Count,
    Length,
    Area,
    Volume,
    Mass,
    /// RAW-17: filament spools, [`Factors::spool_mass`] grams each.
    Spool,
}

/// RAW-17: grams in a spool of filament unless the material sets its own.
pub const DEFAULT_SPOOL_G: i64 = 1000;

impl Form {
    /// The dimension a form is stored in.
    pub fn canonical_dimension(self) -> Dimension {
        match self {
            Form::Count => Dimension::Count,
            Form::Length => Dimension::Length,
            Form::Area => Dimension::Area,
            Form::Liquid | Form::Filament => Dimension::Mass,
        }
    }

    /// Symbol of the canonical unit.
    pub fn canonical_unit(self) -> &'static str {
        match self {
            Form::Count => "ea",
            Form::Length => "m",
            Form::Area => "m²",
            Form::Liquid | Form::Filament => "g",
        }
    }
}

/// Optional per-part conversion factors. All are decimals in grams per canonical unit.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Factors {
    /// g per each (Count parts; also lets bulk parts be counted by weighing).
    #[serde(default)]
    pub unit_mass: Option<Qty>,
    /// g/m (Length parts, and filament: lets it be entered by length).
    #[serde(default)]
    pub linear_density: Option<Qty>,
    /// g/m² (Area parts).
    #[serde(default)]
    pub areal_density: Option<Qty>,
    /// g/mL (Liquid parts).
    #[serde(default)]
    pub density: Option<Qty>,
    /// RAW-17: g per spool (filament), [`DEFAULT_SPOOL_G`] when unset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spool_mass: Option<Qty>,
}

impl Factors {
    /// RAW-17: grams in one spool of this filament.
    pub fn spool_g(&self) -> Qty {
        self.spool_mass.filter(|q| q.is_positive()).unwrap_or(Qty::whole(DEFAULT_SPOOL_G))
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum UnitError {
    #[error("\"{0}\" isn't a unit this app knows")]
    UnknownUnit(String),
    #[error("\"{0}\" isn't a number")]
    BadNumber(String),
    #[error("{unit} can't be used for a part measured by {form}")]
    Incompatible { unit: String, form: &'static str },
    #[error("set the part's {0} first to enter it this way")]
    MissingFactor(&'static str),
    #[error("a count must be a whole number")]
    NotWhole,
    #[error("that number is too large or too precise")]
    Overflow,
}

/// A known unit: its dimension and its size in the dimension's base unit
/// (each, m, m², mL, g).
#[derive(Debug, Clone, Copy)]
pub struct UnitDef {
    pub symbol: &'static str,
    pub dimension: Dimension,
    /// Exact decimal string: base units per one of this unit.
    pub to_base: &'static str,
    pub imperial: bool,
}

const fn u(symbol: &'static str, dimension: Dimension, to_base: &'static str, imperial: bool) -> UnitDef {
    UnitDef { symbol, dimension, to_base, imperial }
}

/// Every unit accepted on input (UNIT-03). Exact international definitions.
pub const UNITS: &[UnitDef] = &[
    u("ea", Dimension::Count, "1", false),
    u("mm", Dimension::Length, "0.001", false),
    u("cm", Dimension::Length, "0.01", false),
    u("m", Dimension::Length, "1", false),
    u("in", Dimension::Length, "0.0254", true),
    u("ft", Dimension::Length, "0.3048", true),
    u("yd", Dimension::Length, "0.9144", true),
    u("mm²", Dimension::Area, "0.000001", false),
    u("cm²", Dimension::Area, "0.0001", false),
    u("m²", Dimension::Area, "1", false),
    u("in²", Dimension::Area, "0.00064516", true),
    u("ft²", Dimension::Area, "0.09290304", true),
    u("yd²", Dimension::Area, "0.83612736", true),
    u("mL", Dimension::Volume, "1", false),
    u("cL", Dimension::Volume, "10", false),
    u("L", Dimension::Volume, "1000", false),
    u("cm³", Dimension::Volume, "1", false),
    u("fl oz", Dimension::Volume, "29.5735295625", true),
    u("pt", Dimension::Volume, "473.176473", true),
    u("qt", Dimension::Volume, "946.352946", true),
    u("gal", Dimension::Volume, "3785.411784", true),
    u("in³", Dimension::Volume, "16.387064", true),
    u("mg", Dimension::Mass, "0.001", false),
    u("g", Dimension::Mass, "1", false),
    u("kg", Dimension::Mass, "1000", false),
    u("oz", Dimension::Mass, "28.349523125", true),
    u("lb", Dimension::Mass, "453.59237", true),
    u("spool", Dimension::Spool, "1", false),
];

/// Spellings that map to a unit in [`UNITS`]. Matching is case-insensitive except where noted.
const ALIASES: &[(&str, &str)] = &[
    ("each", "ea"),
    ("pc", "ea"),
    ("pcs", "ea"),
    ("x", "ea"),
    ("meter", "m"),
    ("meters", "m"),
    ("metre", "m"),
    ("metres", "m"),
    ("inch", "in"),
    ("inches", "in"),
    ("\"", "in"),
    ("feet", "ft"),
    ("foot", "ft"),
    ("'", "ft"),
    ("yard", "yd"),
    ("yards", "yd"),
    ("sqmm", "mm²"),
    ("sqcm", "cm²"),
    ("sqm", "m²"),
    ("sqin", "in²"),
    ("sqft", "ft²"),
    ("sqyd", "yd²"),
    ("ml", "mL"),
    ("cl", "cL"),
    ("l", "L"),
    ("liter", "L"),
    ("liters", "L"),
    ("litre", "L"),
    ("litres", "L"),
    ("cc", "cm³"),
    ("floz", "fl oz"),
    ("fl.oz", "fl oz"),
    ("pint", "pt"),
    ("quart", "qt"),
    ("gallon", "gal"),
    ("gallons", "gal"),
    ("gram", "g"),
    ("grams", "g"),
    ("kilogram", "kg"),
    ("kilograms", "kg"),
    ("ounce", "oz"),
    ("ounces", "oz"),
    ("lbs", "lb"),
    ("pound", "lb"),
    ("pounds", "lb"),
    ("spools", "spool"),
];

/// Normalize a typed unit: trim, collapse spaces, `^2`/`2` → `²`, `^3`/`3` → `³`.
fn normalize(unit: &str) -> String {
    let mut s: String = unit.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    if let Some(rest) = s.strip_prefix("sq ") {
        s = format!("sq{rest}");
    }
    for (from, to) in [("^2", "²"), ("^3", "³")] {
        s = s.replace(from, to);
    }
    if let Some(stem) = s.strip_suffix('2') {
        s = format!("{stem}²");
    } else if let Some(stem) = s.strip_suffix('3') {
        s = format!("{stem}³");
    }
    s
}

pub fn lookup(unit: &str) -> Option<&'static UnitDef> {
    let n = normalize(unit);
    let target = ALIASES.iter().find(|(a, _)| *a == n).map(|(_, t)| t.to_lowercase()).unwrap_or(n);
    UNITS.iter().find(|d| d.symbol.to_lowercase() == target)
}

fn factor(r: Option<Qty>, name: &'static str) -> Result<Ratio, UnitError> {
    match r {
        Some(q) if q.is_positive() => Ok(q.as_ratio()),
        _ => Err(UnitError::MissingFactor(name)),
    }
}

/// Convert a typed amount in `unit` to the part's canonical quantity (UNIT-03).
/// An empty unit means the canonical unit. Counts must come out whole; a count entered by
/// weight is rounded to the nearest whole item.
pub fn to_canonical(form: Form, factors: &Factors, amount: &str, unit: &str) -> Result<Qty, UnitError> {
    let value = Ratio::parse_decimal(amount).ok_or_else(|| UnitError::BadNumber(amount.to_string()))?;
    let def = if unit.trim().is_empty() {
        lookup(form.canonical_unit()).expect("canonical units are in the table")
    } else {
        lookup(unit).ok_or_else(|| UnitError::UnknownUnit(unit.trim().to_string()))?
    };
    let base = value.checked_mul(Ratio::parse_decimal(def.to_base).expect("table factors parse")).ok_or(UnitError::Overflow)?;
    let incompatible = || UnitError::Incompatible { unit: def.symbol.to_string(), form: form_name(form) };
    let canonical = match (form, def.dimension) {
        (Form::Count, Dimension::Count) => {
            if base.den() != 1 {
                return Err(UnitError::NotWhole);
            }
            base
        }
        (Form::Count, Dimension::Mass) => {
            let n = base.checked_div(factor(factors.unit_mass, "mass per item")?).ok_or(UnitError::Overflow)?;
            Ratio::int(n.round_whole().ok_or(UnitError::Overflow)?)
        }
        (Form::Length, Dimension::Length) | (Form::Area, Dimension::Area) | (Form::Liquid | Form::Filament, Dimension::Mass) => base,
        (Form::Filament, Dimension::Length) => {
            base.checked_mul(factor(factors.linear_density, "linear density (g/m)")?).ok_or(UnitError::Overflow)?
        }
        (Form::Filament, Dimension::Spool) => base.checked_mul(factors.spool_g().as_ratio()).ok_or(UnitError::Overflow)?,
        (Form::Length, Dimension::Mass) => {
            base.checked_div(factor(factors.linear_density, "linear density (g/m)")?).ok_or(UnitError::Overflow)?
        }
        (Form::Area, Dimension::Mass) => {
            base.checked_div(factor(factors.areal_density, "areal density (g/m²)")?).ok_or(UnitError::Overflow)?
        }
        (Form::Liquid, Dimension::Volume) => base.checked_mul(factor(factors.density, "density (g/mL)")?).ok_or(UnitError::Overflow)?,
        _ => return Err(incompatible()),
    };
    canonical.to_qty().ok_or(UnitError::Overflow)
}

/// Express a canonical quantity in another unit of the same dimension (for display), exact.
pub fn from_canonical(form: Form, factors: &Factors, qty: Qty, unit: &str) -> Result<Ratio, UnitError> {
    let def = lookup(unit).ok_or_else(|| UnitError::UnknownUnit(unit.trim().to_string()))?;
    let base_per_unit = Ratio::parse_decimal(def.to_base).expect("table factors parse");
    let q = qty.as_ratio();
    let in_dim = match (form, def.dimension) {
        (Form::Count, Dimension::Count)
        | (Form::Length, Dimension::Length)
        | (Form::Area, Dimension::Area)
        | (Form::Liquid | Form::Filament, Dimension::Mass) => q,
        (Form::Filament, Dimension::Length) => {
            q.checked_div(factor(factors.linear_density, "linear density (g/m)")?).ok_or(UnitError::Overflow)?
        }
        (Form::Filament, Dimension::Spool) => q.checked_div(factors.spool_g().as_ratio()).ok_or(UnitError::Overflow)?,
        (_, Dimension::Mass) => mass_of(form, factors, qty).ok_or(UnitError::MissingFactor("density"))?.as_ratio(),
        (Form::Liquid, Dimension::Volume) => q.checked_div(factor(factors.density, "density (g/mL)")?).ok_or(UnitError::Overflow)?,
        _ => return Err(UnitError::Incompatible { unit: def.symbol.to_string(), form: form_name(form) }),
    };
    in_dim.checked_div(base_per_unit).ok_or(UnitError::Overflow)
}

/// RAW-18: a weight on a scale, or a container's empty weight, in grams: any mass unit (grams
/// when none is given).
pub fn to_grams(amount: &str, unit: &str) -> Result<Qty, UnitError> {
    let u = if unit.trim().is_empty() { "g" } else { unit };
    match lookup(u) {
        Some(d) if d.dimension == Dimension::Mass => to_canonical(Form::Liquid, &Factors::default(), amount, d.symbol),
        Some(d) => Err(UnitError::Incompatible { unit: d.symbol.to_string(), form: "weight" }),
        None => Err(UnitError::UnknownUnit(u.trim().to_string())),
    }
}

/// Mass in grams of a canonical quantity, when the part's factors allow it (BOM-05).
pub fn mass_of(form: Form, factors: &Factors, qty: Qty) -> Option<Qty> {
    let per = match form {
        Form::Liquid | Form::Filament => return Some(qty),
        Form::Count => factors.unit_mass?,
        Form::Length => factors.linear_density?,
        Form::Area => factors.areal_density?,
    };
    qty.checked_mul(per)
}

/// Units offered for a form in pickers: those that convert without any factor first.
pub fn units_for(form: Form) -> impl Iterator<Item = &'static UnitDef> {
    UNITS.iter().filter(move |d| {
        matches!(
            (form, d.dimension),
            (Form::Count, Dimension::Count)
                | (Form::Length, Dimension::Length)
                | (Form::Area, Dimension::Area)
                | (Form::Liquid, Dimension::Mass)
                | (Form::Liquid, Dimension::Volume)
                | (Form::Filament, Dimension::Mass)
                | (Form::Filament, Dimension::Spool)
        )
    })
}

pub fn form_name(form: Form) -> &'static str {
    match form {
        Form::Count => "count",
        Form::Length => "length",
        Form::Area => "area",
        Form::Liquid => "liquid",
        Form::Filament => "filament",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(s: &str) -> Qty {
        Qty::parse(s).unwrap()
    }

    fn twill() -> Factors {
        Factors { areal_density: Some(q("200")), ..Default::default() }
    }

    #[test]
    fn unit_03_every_listed_unit_converts() {
        let f = Factors {
            unit_mass: Some(q("2")),
            linear_density: Some(q("10")),
            areal_density: Some(q("200")),
            density: Some(q("1.16")),
            spool_mass: None,
        };
        for def in UNITS {
            let form = match def.dimension {
                Dimension::Count => Form::Count,
                Dimension::Length => Form::Length,
                Dimension::Area => Form::Area,
                Dimension::Volume | Dimension::Mass => Form::Liquid,
                Dimension::Spool => Form::Filament,
            };
            let got = to_canonical(form, &f, "1", def.symbol);
            assert!(got.is_ok(), "{} → {got:?}", def.symbol);
        }
    }

    #[test]
    fn unit_03_exact_imperial() {
        let none = Factors::default();
        assert_eq!(to_canonical(Form::Length, &none, "12", "in").unwrap(), q("0.3048"));
        assert_eq!(to_canonical(Form::Length, &none, "300", "mm").unwrap(), q("0.3"));
        assert_eq!(to_canonical(Form::Liquid, &none, "1", "lb").unwrap(), q("453.59237"));
        assert_eq!(to_canonical(Form::Area, &none, "1", "sq ft").unwrap(), q("0.092903"), "rounded to 6 places (UNIT-04)");
        assert_eq!(to_canonical(Form::Area, &none, "2", "ft^2").unwrap(), q("0.185806"));
        assert_eq!(to_canonical(Form::Length, &none, "3", "Inches").unwrap(), q("0.0762"));
        assert_eq!(to_canonical(Form::Count, &none, "12", "").unwrap(), q("12"));
    }

    /// RAW-17: filament is kept in grams; with its g/m set it can be entered and shown in meters.
    #[test]
    fn raw_17_filament_by_mass_or_length() {
        let none = Factors::default();
        assert_eq!(to_canonical(Form::Filament, &none, "1", "kg").unwrap(), q("1000"));
        assert!(matches!(to_canonical(Form::Filament, &none, "10", "m"), Err(UnitError::MissingFactor(_))));
        let pla = Factors { linear_density: Some(q("2.98")), ..Default::default() };
        assert_eq!(to_canonical(Form::Filament, &pla, "10", "m").unwrap(), q("29.8"));
        assert_eq!(from_canonical(Form::Filament, &pla, q("298"), "m").unwrap(), Ratio::parse_decimal("100").unwrap());
        assert!(to_canonical(Form::Filament, &pla, "1", "L").is_err(), "not by volume");
        assert_eq!(mass_of(Form::Filament, &none, q("250")), Some(q("250")));
        assert!(units_for(Form::Filament).all(|u| matches!(u.dimension, Dimension::Mass | Dimension::Spool)));
    }

    /// RAW-18: weights are in any mass unit, grams by default.
    #[test]
    fn raw_18_weights_in_grams() {
        assert_eq!(to_grams("1.25", "kg").unwrap(), q("1250"));
        assert_eq!(to_grams("250", "").unwrap(), q("250"));
        assert_eq!(to_grams("1", "lb").unwrap(), q("453.59237"));
        assert!(to_grams("1", "L").is_err() && to_grams("1", "spool").is_err() && to_grams("1", "parsec").is_err());
    }

    /// RAW-17: filament is entered in spools, a kilogram each unless the material says otherwise.
    #[test]
    fn raw_17_filament_in_spools() {
        let none = Factors::default();
        assert_eq!(to_canonical(Form::Filament, &none, "3", "spools").unwrap(), q("3000"));
        assert_eq!(to_canonical(Form::Filament, &none, "0.5", "spool").unwrap(), q("500"));
        let tpu = Factors { spool_mass: Some(q("750")), ..Default::default() };
        assert_eq!(to_canonical(Form::Filament, &tpu, "2", "spool").unwrap(), q("1500"));
        assert_eq!(from_canonical(Form::Filament, &tpu, q("1875"), "spool").unwrap(), Ratio::parse_decimal("2.5").unwrap());
        assert_eq!(from_canonical(Form::Filament, &none, q("2400"), "spools").unwrap(), Ratio::parse_decimal("2.4").unwrap());
        assert!(to_canonical(Form::Liquid, &none, "1", "spool").is_err(), "spools are filament's");
        assert!(units_for(Form::Filament).any(|u| u.symbol == "spool"));
    }

    #[test]
    fn unit_01_twill_by_area_or_weight() {
        // D13: carbon twill entered in m² or grams.
        assert_eq!(to_canonical(Form::Area, &twill(), "1.5", "m2").unwrap(), q("1.5"));
        assert_eq!(to_canonical(Form::Area, &twill(), "50", "g").unwrap(), q("0.25"));
        assert_eq!(mass_of(Form::Area, &twill(), q("0.25")), Some(q("50")));
    }

    #[test]
    fn unit_02_liquid_stored_by_mass() {
        let epoxy = Factors { density: Some(q("1.16")), ..Default::default() };
        assert_eq!(to_canonical(Form::Liquid, &epoxy, "500", "g").unwrap(), q("500"));
        assert_eq!(to_canonical(Form::Liquid, &epoxy, "1", "L").unwrap(), q("1160"));
        assert_eq!(to_canonical(Form::Liquid, &epoxy, "8", "fl oz").unwrap(), q("274.442354"));
        let back = from_canonical(Form::Liquid, &epoxy, q("1160"), "L").unwrap();
        assert_eq!(back.to_qty().unwrap(), q("1"));
    }

    #[test]
    fn unit_03_missing_factor_and_incompatible() {
        let none = Factors::default();
        assert_eq!(to_canonical(Form::Area, &none, "50", "g"), Err(UnitError::MissingFactor("areal density (g/m²)")));
        assert!(matches!(to_canonical(Form::Length, &none, "1", "kg"), Err(UnitError::MissingFactor(_))));
        assert!(matches!(to_canonical(Form::Length, &none, "1", "m²"), Err(UnitError::Incompatible { .. })));
        assert!(matches!(to_canonical(Form::Count, &none, "1", "furlong"), Err(UnitError::UnknownUnit(_))));
        assert_eq!(to_canonical(Form::Count, &none, "1.5", "ea"), Err(UnitError::NotWhole));
        assert!(matches!(to_canonical(Form::Count, &none, "abc", "ea"), Err(UnitError::BadNumber(_))));
    }

    #[test]
    fn unit_01_count_by_weighing() {
        let screws = Factors { unit_mass: Some(q("0.46")), ..Default::default() };
        // 46.3 g of M3 screws ≈ 100.65 → 101 screws.
        assert_eq!(to_canonical(Form::Count, &screws, "46.3", "g").unwrap(), q("101"));
    }

    #[test]
    fn unit_06_partial_use_is_plain_subtraction() {
        let bar = to_canonical(Form::Length, &Factors::default(), "1", "m").unwrap();
        let cut = to_canonical(Form::Length, &Factors::default(), "300", "mm").unwrap();
        assert_eq!(bar.checked_sub(cut).unwrap(), q("0.7"));
    }
}
