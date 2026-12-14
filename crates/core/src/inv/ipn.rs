//! Internal part numbers and the per-year category tree (§22, IPN-01..13).
//!
//! `S 27 L AV _ 00012 _ B`: kind letter, two-digit year stamp, the category codes of a leaf in
//! that year's tree (every code on a level has the same width, so the prefix decodes by
//! character count), the workspace-wide number, and the revision letter for designed parts.

use crate::revletter;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const MAX_DEPTH: usize = 6;
pub const MAX_CODE_WIDTH: u8 = 3;
pub const MIN_NUMBER_WIDTH: u8 = 4;
pub const MAX_NUMBER_WIDTH: u8 = 6;
pub const DEFAULT_NUMBER_WIDTH: u8 = 5;
pub const MAX_CATEGORY_NAME: usize = 100;
/// PART-06: parameters a category prompts for.
pub const MAX_PARAM_TEMPLATES: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Designed,
    Catalogue,
    /// §30: material bought in sizes and cut to fit. No revisions, like a catalogue part.
    Raw,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Designed => "designed",
            Kind::Catalogue => "catalogue",
            Kind::Raw => "raw material",
        }
    }
}

/// Workspace-level IPN settings (IPN-01, IPN-02). Kind letters may change while unused; the
/// number width never changes after creation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scheme {
    pub designed_letter: char,
    pub catalogue_letter: char,
    /// Workspaces made before raw material get the default.
    #[serde(default = "raw_letter")]
    pub raw_letter: char,
    /// Recipes and mixtures: designed parts that are never stocked, numbered apart so the
    /// letter says so. Workspaces made before get the default (and their recipes renumbered).
    #[serde(default = "mix_letter")]
    pub mix_letter: char,
    pub number_width: u8,
}

/// IPN-01: M for material, R for recipe (the mixture letter).
pub fn raw_letter() -> char {
    'M'
}

pub fn mix_letter() -> char {
    'R'
}

impl Default for Scheme {
    fn default() -> Self {
        Self { designed_letter: 'S', catalogue_letter: 'C', raw_letter: 'M', mix_letter: 'R', number_width: DEFAULT_NUMBER_WIDTH }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Category {
    pub id: String,
    pub parent_id: Option<String>,
    pub code: String,
    pub name: String,
    /// PART-06: parameters that parts created here (or under here) are prompted for.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<ParamTemplate>,
}

/// PART-06: a parameter a category asks for, with its usual unit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParamTemplate {
    pub name: String,
    #[serde(default)]
    pub unit: Option<String>,
    /// A part can't be created here without it, nor clear it while filed here.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub required: bool,
}

/// One year's category tree (IPN-05).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct YearTree {
    pub year: u8,
    /// Width of the codes on each level, top first.
    pub level_widths: Vec<u8>,
    pub categories: Vec<Category>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Decoded {
    pub kind: Kind,
    pub number: u32,
    pub revision: Option<String>,
    /// A recipe or mixture (designed, numbered with the mixture letter).
    #[serde(default)]
    pub mix: bool,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum IpnError {
    #[error("kind letters must be four different capital letters")]
    BadKindLetters,
    #[error("the part number width must be {MIN_NUMBER_WIDTH}–{MAX_NUMBER_WIDTH} digits")]
    BadNumberWidth,
    #[error("the year must be 00–99")]
    BadYear,
    #[error("a tree has 1–{MAX_DEPTH} levels, each {}–{MAX_CODE_WIDTH} characters wide", 1)]
    BadLevelWidths,
    #[error("category \"{0}\" appears twice")]
    DuplicateId(String),
    #[error("category \"{0}\" has a parent that doesn't exist")]
    MissingParent(String),
    #[error("the categories loop back on themselves at \"{0}\"")]
    Cycle(String),
    #[error("categories can nest at most {MAX_DEPTH} levels")]
    TooDeep,
    #[error("code \"{code}\" must be {width} character(s) on level {level}")]
    WrongWidth { code: String, width: u8, level: usize },
    #[error("code \"{0}\" may only use capital letters and digits")]
    BadCode(String),
    #[error("two categories under the same parent both use code \"{0}\"")]
    DuplicateCode(String),
    #[error("category names must be 1–{MAX_CATEGORY_NAME} characters")]
    BadName,
    #[error("category \"{0}\": parameter templates need unique names of 1–100 characters, units of at most 20, and at most {MAX_PARAM_TEMPLATES} of them")]
    BadParamTemplate(String),
    #[error("parts can only go in a category with no subcategories")]
    NotALeaf,
    #[error("no such category")]
    UnknownCategory,
    #[error("all {0}-digit part numbers are used; no more parts can be created in this workspace")]
    CounterExhausted(u8),
    #[error("\"{0}\" isn't a revision letter")]
    BadRevision(String),
    #[error("designed parts need a revision letter and catalogue parts can't have one")]
    RevisionMismatch,
    #[error("\"{0}\" isn't a part number in this workspace")]
    Undecodable(String),
    #[error("{0} has parts, pieces, procedures or runs filed in it, so it stays (and parts stay in a category with no subcategories): move them first")]
    InUse(String),
}

fn is_code_char(c: char) -> bool {
    c.is_ascii_uppercase() || c.is_ascii_digit()
}

impl Scheme {
    pub fn validate(&self) -> Result<(), IpnError> {
        let ok = |c: char| c.is_ascii_uppercase();
        let l = [self.designed_letter, self.catalogue_letter, self.raw_letter, self.mix_letter];
        if !l.iter().all(|&c| ok(c)) || (0..4).any(|i| l[i + 1..].contains(&l[i])) {
            return Err(IpnError::BadKindLetters);
        }
        if !(MIN_NUMBER_WIDTH..=MAX_NUMBER_WIDTH).contains(&self.number_width) {
            return Err(IpnError::BadNumberWidth);
        }
        Ok(())
    }

    pub fn letter(&self, kind: Kind) -> char {
        match kind {
            Kind::Designed => self.designed_letter,
            Kind::Catalogue => self.catalogue_letter,
            Kind::Raw => self.raw_letter,
        }
    }

    /// The letter a part's numbers start with: a recipe's is the mixture letter.
    pub fn letter_of(&self, kind: Kind, mix: bool) -> char {
        if mix && kind == Kind::Designed {
            self.mix_letter
        } else {
            self.letter(kind)
        }
    }

    pub fn max_number(&self) -> u32 {
        10u32.pow(self.number_width as u32) - 1
    }

    /// IPN-02: the next number, or an error when the counter is used up.
    pub fn check_number(&self, number: u32) -> Result<u32, IpnError> {
        if number == 0 || number > self.max_number() {
            return Err(IpnError::CounterExhausted(self.number_width));
        }
        Ok(number)
    }
}

impl YearTree {
    pub fn empty(year: u8, level_widths: Vec<u8>) -> Self {
        Self { year, level_widths, categories: Vec::new() }
    }

    fn by_id(&self) -> BTreeMap<&str, &Category> {
        self.categories.iter().map(|c| (c.id.as_str(), c)).collect()
    }

    pub fn get(&self, id: &str) -> Option<&Category> {
        self.categories.iter().find(|c| c.id == id)
    }

    pub fn children<'a>(&'a self, parent: Option<&'a str>) -> impl Iterator<Item = &'a Category> + 'a {
        self.categories.iter().filter(move |c| c.parent_id.as_deref() == parent)
    }

    pub fn is_leaf(&self, id: &str) -> bool {
        self.children(Some(id)).next().is_none()
    }

    /// Ancestors-first path to `id`, inclusive.
    pub fn path(&self, id: &str) -> Option<Vec<&Category>> {
        let map = self.by_id();
        let mut out = Vec::new();
        let mut cur = map.get(id).copied();
        while let Some(c) = cur {
            if out.len() > MAX_DEPTH {
                return None;
            }
            out.push(c);
            cur = c.parent_id.as_deref().and_then(|p| map.get(p).copied());
        }
        if out.is_empty() {
            return None;
        }
        out.reverse();
        Some(out)
    }

    /// PART-06: the parameters a part in `id` is prompted for: its own templates and its
    /// ancestors', top first, the first of each name winning.
    pub fn param_templates(&self, id: &str) -> Vec<ParamTemplate> {
        let mut out: Vec<ParamTemplate> = Vec::new();
        for c in self.path(id).unwrap_or_default() {
            for t in &c.params {
                if !out.iter().any(|o| o.name.trim().eq_ignore_ascii_case(t.name.trim())) {
                    out.push(t.clone());
                }
            }
        }
        out
    }

    /// The concatenated codes for a category (IPN-11).
    pub fn prefix(&self, id: &str) -> Option<String> {
        Some(self.path(id)?.iter().map(|c| c.code.as_str()).collect())
    }

    /// IPN-05: structural rules for a year's tree.
    pub fn validate(&self) -> Result<(), IpnError> {
        if !(1..=MAX_DEPTH).contains(&self.level_widths.len()) || self.level_widths.iter().any(|w| !(1..=MAX_CODE_WIDTH).contains(w)) {
            return Err(IpnError::BadLevelWidths);
        }
        if self.year > 99 {
            return Err(IpnError::BadYear);
        }
        let mut ids = BTreeSet::new();
        for c in &self.categories {
            if !ids.insert(c.id.as_str()) {
                return Err(IpnError::DuplicateId(c.id.clone()));
            }
        }
        let map = self.by_id();
        let mut sibling_codes: BTreeSet<(Option<&str>, &str)> = BTreeSet::new();
        for c in &self.categories {
            let name = c.name.trim();
            if name.is_empty() || name.chars().count() > MAX_CATEGORY_NAME {
                return Err(IpnError::BadName);
            }
            if c.code.is_empty() || !c.code.chars().all(is_code_char) {
                return Err(IpnError::BadCode(c.code.clone()));
            }
            let mut names = BTreeSet::new();
            let bad_template = c.params.len() > MAX_PARAM_TEMPLATES
                || c.params.iter().any(|t| {
                    let n = t.name.trim();
                    n.is_empty()
                        || n.chars().count() > 100
                        || t.unit.as_deref().is_some_and(|u| u.chars().count() > 20)
                        || !names.insert(n.to_lowercase())
                });
            if bad_template {
                return Err(IpnError::BadParamTemplate(c.name.clone()));
            }
            // Walk to the root to find the depth and catch loops or dangling parents.
            let mut depth = 0usize;
            let mut cur = c;
            let mut seen = BTreeSet::new();
            while let Some(p) = cur.parent_id.as_deref() {
                if !seen.insert(cur.id.as_str()) {
                    return Err(IpnError::Cycle(c.id.clone()));
                }
                cur = map.get(p).copied().ok_or_else(|| IpnError::MissingParent(c.id.clone()))?;
                depth += 1;
                if depth >= MAX_DEPTH {
                    return Err(IpnError::TooDeep);
                }
            }
            let width = *self.level_widths.get(depth).ok_or(IpnError::TooDeep)?;
            if c.code.len() != width as usize {
                return Err(IpnError::WrongWidth { code: c.code.clone(), width, level: depth + 1 });
            }
            if !sibling_codes.insert((c.parent_id.as_deref(), c.code.as_str())) {
                return Err(IpnError::DuplicateCode(c.code.clone()));
            }
        }
        Ok(())
    }

    /// IPN-06: may `self` (the stored tree) become `next`? Part numbers hold no category codes,
    /// so codes, names, places and code lengths can all change (a part's `27CAS` just reads the
    /// new codes). A category parts are filed in must stay, and stay a leaf (parts go on leaves);
    /// one only pieces are filed in (RAW-12, any level) must stay.
    pub fn check_edit(&self, next: &YearTree, parts: &BTreeSet<String>, pieces: &BTreeSet<String>) -> Result<(), IpnError> {
        next.validate()?;
        if next.year != self.year {
            return Err(IpnError::BadYear);
        }
        let name = |id: &str| self.get(id).map_or(id.to_string(), |c| c.name.clone());
        for id in parts {
            if next.get(id).is_none() || !next.is_leaf(id) {
                return Err(IpnError::InUse(name(id)));
            }
        }
        for id in pieces {
            if next.get(id).is_none() {
                return Err(IpnError::InUse(name(id)));
            }
        }
        Ok(())
    }

    /// IPN-01: how a category is written beside a part number: the year and its path's codes,
    /// `27CAS` (2027, Composites › Aerostructures).
    pub fn code(&self, id: &str) -> Option<String> {
        self.prefix(id).map(|p| format!("{:02}{p}", self.year))
    }

    /// IPN-07: the starting tree for a new year, same structure, fresh ids, nothing frozen.
    /// Returns the tree and a map from old ids to new ids (for IPN-08 pre-selection).
    pub fn copy_for_year(&self, year: u8, mut new_id: impl FnMut() -> String) -> (YearTree, BTreeMap<String, String>) {
        let map: BTreeMap<String, String> = self.categories.iter().map(|c| (c.id.clone(), new_id())).collect();
        let categories = self
            .categories
            .iter()
            .map(|c| Category {
                id: map[&c.id].clone(),
                parent_id: c.parent_id.as_ref().map(|p| map.get(p).cloned().unwrap_or_default()),
                code: c.code.clone(),
                name: c.name.clone(),
                params: c.params.clone(),
            })
            .collect();
        (YearTree { year, level_widths: self.level_widths.clone(), categories }, map)
    }

    /// The category in `self` with the same code path as `path_codes`, if any (IPN-08).
    pub fn find_by_codes(&self, path_codes: &[&str]) -> Option<&Category> {
        let mut parent: Option<&str> = None;
        let mut found = None;
        for code in path_codes {
            let c = self.children(parent).find(|c| c.code == *code)?;
            parent = Some(c.id.as_str());
            found = Some(c);
        }
        found
    }
}

/// IPN-01: build an IPN: the kind's letter, the number and, for a designed part, the revision
/// (`S_00012_B`, `C_00013`, `M_00005`). A part's category is kept beside it, not in it, so
/// it can change without the number changing.
pub fn format_ipn(scheme: &Scheme, kind: Kind, number: u32, revision: Option<&str>) -> Result<String, IpnError> {
    format_part_ipn(scheme, kind, false, number, revision)
}

/// IPN-01 for a part that may be a recipe (numbered with the recipe letter).
pub fn format_part_ipn(scheme: &Scheme, kind: Kind, mix: bool, number: u32, revision: Option<&str>) -> Result<String, IpnError> {
    scheme.check_number(number)?;
    let mut s = format!("{}_{:0w$}", scheme.letter_of(kind, mix), number, w = scheme.number_width as usize);
    match (kind, revision) {
        (Kind::Designed, Some(r)) => {
            if revletter::index_for_letter(r).is_none() {
                return Err(IpnError::BadRevision(r.to_string()));
            }
            s.push('_');
            s.push_str(r);
        }
        (Kind::Catalogue | Kind::Raw, None) => {}
        _ => return Err(IpnError::RevisionMismatch),
    }
    Ok(s)
}

/// IPN-03: decode an IPN. The revision is optional so a base IPN (`S_00012`) also decodes.
pub fn decode(scheme: &Scheme, ipn: &str) -> Result<Decoded, IpnError> {
    let bad = || IpnError::Undecodable(ipn.to_string());
    let s = ipn.trim();
    if s.len() > 64 || !s.is_ascii() {
        return Err(bad());
    }
    let letter = s.chars().next().ok_or_else(bad)?;
    let mix = letter == scheme.mix_letter;
    let kind = if letter == scheme.designed_letter || mix {
        Kind::Designed
    } else if letter == scheme.catalogue_letter {
        Kind::Catalogue
    } else if letter == scheme.raw_letter {
        Kind::Raw
    } else {
        return Err(bad());
    };
    let mut parts = s[1..].strip_prefix('_').ok_or_else(bad)?.split('_');
    let number_s = parts.next().ok_or_else(bad)?;
    let revision = parts.next().map(str::to_string);
    if parts.next().is_some() {
        return Err(bad());
    }
    if number_s.len() != scheme.number_width as usize || !number_s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(bad());
    }
    let number: u32 = number_s.parse().map_err(|_| bad())?;
    if number == 0 {
        return Err(bad());
    }
    match (&kind, &revision) {
        (Kind::Catalogue | Kind::Raw, Some(_)) => return Err(bad()),
        (Kind::Designed, Some(r)) if revletter::index_for_letter(r).is_none() => return Err(bad()),
        _ => {}
    }
    Ok(Decoded { kind, number, revision, mix })
}

/// IPN-03: a search for a bare number ("12", "00012") resolves to that number.
pub fn parse_bare_number(query: &str) -> Option<u32> {
    let q = query.trim();
    (!q.is_empty() && q.len() <= 9 && q.bytes().all(|b| b.is_ascii_digit())).then(|| q.parse().ok()).flatten().filter(|n| *n > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cat(id: &str, parent: Option<&str>, code: &str) -> Category {
        Category { id: id.into(), parent_id: parent.map(Into::into), code: code.into(), name: format!("{id} name"), params: vec![] }
    }

    /// 27: L (Liquids) → AV, SM; C (Competition) → AV, AB; G (General) as a single-level leaf.
    fn tree27() -> YearTree {
        YearTree {
            year: 27,
            level_widths: vec![1, 2],
            categories: vec![
                cat("liq", None, "L"),
                cat("liq-av", Some("liq"), "AV"),
                cat("liq-sm", Some("liq"), "SM"),
                cat("comp", None, "C"),
                cat("comp-av", Some("comp"), "AV"),
                cat("comp-ab", Some("comp"), "AB"),
                cat("gen", None, "G"),
            ],
        }
    }

    #[test]
    fn ipn_01_format() {
        let s = Scheme::default();
        assert_eq!(format_ipn(&s, Kind::Designed, 12, Some("B")).unwrap(), "S_00012_B");
        assert_eq!(format_ipn(&s, Kind::Catalogue, 13, None).unwrap(), "C_00013");
        assert_eq!(format_ipn(&s, Kind::Raw, 5, None).unwrap(), "M_00005");
        assert_eq!(format_part_ipn(&s, Kind::Designed, true, 14, Some("A")).unwrap(), "R_00014_A");
        assert_eq!(format_ipn(&s, Kind::Catalogue, 1, Some("A")), Err(IpnError::RevisionMismatch));
        assert_eq!(format_ipn(&s, Kind::Designed, 1, None), Err(IpnError::RevisionMismatch));
        // The category is written beside it: year and codes.
        assert_eq!(tree27().code("liq-av").as_deref(), Some("27LAV"));
        assert_eq!(tree27().code("liq").as_deref(), Some("27L"));
        assert_eq!(tree27().code("nope"), None);
    }

    #[test]
    fn ipn_02_counter_width_and_exhaustion() {
        let s = Scheme { number_width: 4, ..Scheme::default() };
        assert_eq!(s.check_number(9999), Ok(9999));
        assert_eq!(s.check_number(10_000), Err(IpnError::CounterExhausted(4)));
        assert!(Scheme { number_width: 7, ..Scheme::default() }.validate().is_err());
        assert!(Scheme { catalogue_letter: 'S', ..Scheme::default() }.validate().is_err());
        assert!(Scheme { raw_letter: 'C', ..Scheme::default() }.validate().is_err());
        assert!(Scheme { mix_letter: 'S', ..Scheme::default() }.validate().is_err(), "the mixture letter is its own");
        assert!(Scheme { mix_letter: 'm', ..Scheme::default() }.validate().is_err());
        // Settings saved before raw material load with R.
        let old: Scheme = serde_json::from_str(r#"{"designed_letter":"S","catalogue_letter":"C","number_width":5}"#).unwrap();
        assert_eq!(old, Scheme::default());
    }

    #[test]
    fn ipn_03_decode_and_bare_numbers() {
        let s = Scheme::default();
        let d = decode(&s, "S_00012_B").unwrap();
        assert_eq!((d.kind, d.number, d.revision.as_deref(), d.mix), (Kind::Designed, 12, Some("B"), false));
        assert_eq!(decode(&s, "S_00012").unwrap().revision, None, "a base IPN");
        assert!(decode(&s, "R_00014_A").unwrap().mix);
        assert_eq!(decode(&s, "M_00005").unwrap().kind, Kind::Raw);
        assert!(decode(&s, "C_00013_A").is_err(), "catalogue has no revision");
        assert!(decode(&s, "S_012_B").is_err(), "wrong width");
        assert!(decode(&s, "S27LAV_00012_B").is_err(), "the old form is a former IPN, found by lookup");
        assert!(decode(&s, "X_00012").is_err());
        assert_eq!(parse_bare_number("00012"), Some(12));
        assert_eq!(parse_bare_number("0"), None);
        assert_eq!(parse_bare_number("12a"), None);
    }

    #[test]
    fn ipn_05_structure_rules() {
        assert!(tree27().validate().is_ok());
        let mut t = tree27();
        t.categories.push(cat("bad", Some("liq"), "A"));
        assert!(matches!(t.validate(), Err(IpnError::WrongWidth { .. })), "fixed width per level");
        let mut t = tree27();
        t.categories.push(cat("dup", Some("liq"), "AV"));
        assert_eq!(t.validate(), Err(IpnError::DuplicateCode("AV".into())));
        let mut t = tree27();
        t.categories.push(cat("low", None, "x"));
        assert_eq!(t.validate(), Err(IpnError::BadCode("x".into())));
        let mut t = tree27();
        t.categories.push(cat("orph", Some("nope"), "QQ"));
        assert_eq!(t.validate(), Err(IpnError::MissingParent("orph".into())));
        let mut t = tree27();
        t.categories[0].parent_id = Some("liq-av".into());
        assert!(t.validate().is_err(), "cycle");
        let deep = YearTree { year: 27, level_widths: vec![1; 7], categories: vec![] };
        assert_eq!(deep.validate(), Err(IpnError::BadLevelWidths));
    }

    #[test]
    fn ipn_06_categories_change_freely_but_used_ones_stay() {
        let old = tree27();
        let parts: BTreeSet<String> = ["liq-av".to_string()].into();
        let none = BTreeSet::new();
        // Codes, names, code lengths and places all change, even of a used category: no part
        // number holds them.
        let mut next = old.clone();
        next.categories[1].name = "Avionics & Telemetry".into();
        next.categories[1].code = "AX".into();
        next.categories[0].code = "Q".into();
        assert!(old.check_edit(&next, &parts, &none).is_ok());
        let mut wider = old.clone();
        for c in wider.categories.iter_mut().filter(|c| c.parent_id.is_some()) {
            c.code.push('X');
        }
        let wider = YearTree { level_widths: vec![1, 3], ..wider };
        assert!(old.check_edit(&wider, &parts, &none).is_ok());
        // A category parts are in can't go, or get subcategories.
        let mut next = old.clone();
        next.categories.retain(|c| c.id != "liq-av");
        assert!(matches!(old.check_edit(&next, &parts, &none), Err(IpnError::InUse(_))));
        let mut next = YearTree { level_widths: vec![1, 2, 2], ..old.clone() };
        next.categories.push(cat("sub", Some("liq-av"), "ZZ"));
        assert!(matches!(old.check_edit(&next, &parts, &none), Err(IpnError::InUse(_))));
        // Pieces can be filed on a branch: it may get subcategories, but not go.
        let pieces: BTreeSet<String> = ["liq".to_string()].into();
        let mut next = old.clone();
        next.categories.push(cat("liq-zz", Some("liq"), "ZZ"));
        assert!(old.check_edit(&next, &none, &pieces).is_ok());
        let mut next = old.clone();
        next.categories.retain(|c| c.id != "liq" && c.parent_id.as_deref() != Some("liq"));
        assert!(matches!(old.check_edit(&next, &none, &pieces), Err(IpnError::InUse(_))));
    }

    #[test]
    fn ipn_07_new_year_copies_unfrozen() {
        let old = tree27();
        let mut n = 0;
        let (t28, map) = old.copy_for_year(28, || {
            n += 1;
            format!("n{n}")
        });
        assert_eq!(t28.year, 28);
        assert!(t28.validate().is_ok());
        assert_eq!(t28.prefix(&map["liq-av"]).unwrap(), "LAV");
        // The same category reads 28LAV in the new year.
        assert_eq!(old.code("liq-av").as_deref(), Some("27LAV"));
        assert_eq!(t28.code(&map["liq-av"]).as_deref(), Some("28LAV"));
        assert_eq!(t28.find_by_codes(&["L", "AV"]).unwrap().id, map["liq-av"]);
    }

    mod prop {
        use super::*;
        use proptest::prelude::*;

        proptest! {
            /// IPN-13: generate → decode round-trips for every leaf.
            #[test]
            fn ipn_13_round_trip(number in 1u32..99_999, rev_index in 0u32..800, kind_n in 0u8..4) {
                let scheme = Scheme::default();
                let rev = revletter::letter_for_index(rev_index);
                let (kind, r) = match kind_n { 0 | 3 => (Kind::Designed, Some(rev.as_str())), 1 => (Kind::Catalogue, None), _ => (Kind::Raw, None) };
                let mix = kind_n == 3;
                let ipn = format_part_ipn(&scheme, kind, mix, number, r).unwrap();
                prop_assert_eq!(ipn.starts_with('R'), mix);
                let d = decode(&scheme, &ipn).unwrap();
                prop_assert_eq!(d.kind, kind);
                prop_assert_eq!(d.mix, mix);
                prop_assert_eq!(d.number, number);
                prop_assert_eq!(d.revision.as_deref(), r);
            }
        }
    }
}
