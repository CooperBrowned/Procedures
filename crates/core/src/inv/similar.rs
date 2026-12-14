//! RAW-16: is a new raw material probably one we already have? "Aluminum" and "6061 Rectangular
//! Stock", "Aluminium plate" and "aluminum", "Alumnium" and "Aluminum" are the same material;
//! "6061" and "7075" aren't. No embeddings: names are reduced to what they say the material is
//! (aliases folded, alloy grades with the family they imply, shape and size words dropped), then
//! compared word by word, a typo or two allowed. Only a hint: the person decides.

use std::collections::BTreeSet;

/// Words that name a shape, a size or a kind of stock, not a material.
const FILLER: &[&str] = &[
    "stock",
    "plate",
    "plates",
    "sheet",
    "sheets",
    "bar",
    "bars",
    "rod",
    "rods",
    "round",
    "rounds",
    "tube",
    "tubes",
    "tubing",
    "pipe",
    "block",
    "blocks",
    "billet",
    "rect",
    "rectangular",
    "rectangle",
    "square",
    "sq",
    "flat",
    "flats",
    "raw",
    "material",
    "materials",
    "the",
    "of",
    "and",
    "for",
    "in",
    "inch",
    "inches",
    "mm",
    "ft",
    "x",
    "by",
    "solid",
    "hollow",
    "cut",
    "piece",
    "pieces",
    "offcut",
    "bulk",
    "liquid",
    "alloy",
    "grade",
    "t6",
    "t651",
    "t6511",
    "t4",
    "t3",
    "t351",
    "h32",
    "h34",
    "o",
];

/// Words that describe rather than name a material: left out unless there's nothing else.
const GENERIC: &[&str] = &[
    "resin", "clear", "black", "white", "natural", "red", "blue", "green", "grey", "gray", "yellow", "orange", "cast", "extruded", "drawn",
    "cold", "hot", "rolled", "finished", "general", "purpose",
];

/// Other names for a material, folded to one.
const ALIASES: &[(&str, &str)] = &[
    ("aluminium", "aluminum"),
    ("alu", "aluminum"),
    ("al", "aluminum"),
    ("alum", "aluminum"),
    ("ss", "stainless"),
    ("inox", "stainless"),
    ("chromoly", "4130"),
    ("cromoly", "4130"),
    ("chromemoly", "4130"),
    ("fibre", "fiber"),
    ("cf", "carbonfiber"),
    ("cfrp", "carbonfiber"),
    ("carbon", "carbonfiber"),
    ("gf", "fiberglass"),
    ("gfrp", "fiberglass"),
    ("glass", "fiberglass"),
    ("fibreglass", "fiberglass"),
    ("pmma", "acrylic"),
    ("plexiglass", "acrylic"),
    ("plexiglas", "acrylic"),
    ("plexi", "acrylic"),
    ("perspex", "acrylic"),
    ("lucite", "acrylic"),
    ("delrin", "acetal"),
    ("pom", "acetal"),
    ("fr4", "g10"),
    ("garolite", "g10"),
    ("uhmwpe", "uhmw"),
    ("lexan", "polycarbonate"),
    ("pc", "polycarbonate"),
    ("teflon", "ptfe"),
    ("pa6", "nylon"),
    ("pa66", "nylon"),
    ("pa12", "nylon"),
    ("ti", "titanium"),
    ("cu", "copper"),
];

/// Alloy grades and the family each implies.
const GRADES: &[(&str, &str)] = &[
    ("1100", "aluminum"),
    ("2024", "aluminum"),
    ("3003", "aluminum"),
    ("5052", "aluminum"),
    ("6061", "aluminum"),
    ("6063", "aluminum"),
    ("6082", "aluminum"),
    ("7075", "aluminum"),
    ("mic6", "aluminum"),
    ("303", "stainless"),
    ("304", "stainless"),
    ("316", "stainless"),
    ("410", "stainless"),
    ("416", "stainless"),
    ("440", "stainless"),
    ("174", "stainless"),
    ("1018", "steel"),
    ("1020", "steel"),
    ("1045", "steel"),
    ("4130", "steel"),
    ("4140", "steel"),
    ("4340", "steel"),
    ("12l14", "steel"),
    ("a36", "steel"),
    ("o1", "steel"),
    ("a2", "steel"),
    ("d2", "steel"),
    ("c360", "brass"),
    ("c260", "brass"),
    ("c110", "copper"),
    ("c101", "copper"),
];

/// Families that are kinds of another (stainless is a steel; that doesn't make 304 match 4130,
/// since grades decide when both names have one).
const FAMILY_OF: &[(&str, &str)] = &[("stainless", "steel")];

/// What a material's name says it is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MaterialName {
    /// Alloy grades named (6061, 304, 4130).
    pub grades: BTreeSet<String>,
    /// Every other word, aliases folded, with the families the grades imply.
    pub words: BTreeSet<String>,
}

fn is_grade(w: &str) -> Option<&'static str> {
    GRADES.iter().find(|(g, _)| *g == w).map(|(_, f)| *f)
}

/// An aluminum temper (T6, T6511, T7351, H32, H116): the same material, heat-treated or worked.
fn is_temper(w: &str) -> bool {
    let mut c = w.chars();
    matches!(c.next(), Some('t' | 'h')) && (2..=6).contains(&w.len()) && c.all(|c| c.is_ascii_digit())
}

/// A grade written with a prefix or a suffix stuck on: "al6061", "aa7075", "ss304", "6061t6511",
/// "7075t7351", "304l", "316l".
fn grade_in(w: &str) -> Option<&str> {
    let w = ["aa", "alu", "al", "ss"]
        .iter()
        .find_map(|p| w.strip_prefix(p).filter(|r| r.starts_with(|c: char| c.is_ascii_digit())))
        .unwrap_or(w);
    let digits = w.len() - w.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let (grade, rest) = w.split_at(digits);
    let known = is_grade(grade).is_some() || grade.len() == 4;
    (digits >= 3 && known && (rest.is_empty() || rest == "l" || is_temper(rest))).then_some(grade)
}

/// A size, not a grade: 1/4, 0.25, 12, 3x4.
fn is_size(w: &str) -> bool {
    w.contains('.')
        || w.contains('/')
        || (w.chars().all(|c| c.is_ascii_digit()) && w.len() < 3)
        || w.chars().filter(|c| c.is_ascii_digit()).count() * 2 > w.len() && w.contains('x')
}

pub fn material_name(name: &str) -> MaterialName {
    let lower = name.to_lowercase();
    // "6061-T6" → 6061, t6; "17-4" → 174; "1/4" and "0.25" stay whole so they read as sizes.
    let lower = lower.replace("17-4", "174").replace("chrome-moly", "chromemoly").replace("chrome moly", "chromemoly");
    let mut out = MaterialName::default();
    for raw in lower.split(|c: char| !(c.is_alphanumeric() || c == '.' || c == '/')) {
        let w = raw.trim_matches(|c: char| c == '.' || c == '/');
        if w.is_empty() || is_size(w) || w.chars().all(|c| c == '"' || c == '\'') {
            continue;
        }
        let w = ALIASES.iter().find(|(a, _)| *a == w).map_or(w, |(_, to)| to);
        if FILLER.contains(&w) || is_temper(w) {
            continue;
        }
        // "6061T6511", "AL6061", "304L": the grade inside.
        let w = grade_in(w).unwrap_or(w);
        if let Some(family) = is_grade(w) {
            out.grades.insert(w.to_string());
            out.words.insert(family.to_string());
        } else if w.chars().all(|c| c.is_ascii_digit()) {
            // An unknown grade: a number of 3+ digits.
            out.grades.insert(w.to_string());
        } else {
            out.words.insert(w.to_string());
        }
    }
    if out.words.iter().any(|w| !GENERIC.contains(&w.as_str())) || !out.grades.is_empty() {
        out.words.retain(|w| !GENERIC.contains(&w.as_str()));
    }
    for (kind, of) in FAMILY_OF {
        if out.words.contains(*kind) {
            out.words.insert((*of).to_string());
        }
    }
    out
}

/// Optimal string alignment distance: Levenshtein plus swapping two neighbours ("alumnium").
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}

/// Two words that are the same up to a typo: one for 5–7 letters, two from 8.
fn same_word(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let n = a.chars().count().min(b.chars().count());
    let allowed = match n {
        0..=4 => 0,
        5..=7 => 1,
        _ => 2,
    };
    allowed > 0 && distance(a, b) <= allowed
}

/// RAW-16: probably the same material. Grades decide when both names have them (6061 ≠ 7075);
/// otherwise most of the shorter name's words are in the other's, typos allowed.
pub fn similar(a: &MaterialName, b: &MaterialName) -> bool {
    if !a.grades.is_empty() && !b.grades.is_empty() {
        return !a.grades.is_disjoint(&b.grades);
    }
    let (short, long) = if a.words.len() <= b.words.len() { (&a.words, &b.words) } else { (&b.words, &a.words) };
    if short.is_empty() {
        return false;
    }
    let hits = short.iter().filter(|w| long.iter().any(|v| same_word(w, v))).count();
    hits * 2 > short.len() || hits == short.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sim(a: &str, b: &str) -> bool {
        similar(&material_name(a), &material_name(b))
    }

    #[test]
    fn raw_16_names_that_mean_the_same_material() {
        assert!(sim("Aluminum", "6061 Rectangular Stock"));
        assert!(sim("6061-T6 plate", "6061 Plate Stock"));
        assert!(sim("Aluminium", "aluminum"));
        assert!(sim("Alumnium", "Aluminum bar"));
        assert!(sim("AL 6061", "Aluminum 6061-T651"));
        assert!(sim("Chromoly tube", "4130 tubing"));
        assert!(sim("Delrin", "Acetal (POM)"));
        assert!(sim("Plexiglass", "Clear acrylic"));
        assert!(sim("Carbon fibre sheet", "CF sheet"));
        assert!(sim("1/4\" 6061 plate", "6061"));
        assert!(sim("Stainless 304", "SS"));
        assert!(sim("West System epoxy", "Epoxy resin"));
        assert!(sim("6061-T6511 extrusion", "6061 Rectangular Stock"));
        assert!(sim("6061T6511", "Aluminum bar"));
        assert!(sim("AL6061-T651", "6061 plate"));
        assert!(sim("7075-T7351", "7075"));
        assert!(sim("5052-H32 sheet", "Aluminum 5052"));
        assert!(sim("304L stainless", "SS304"));
    }

    #[test]
    fn raw_16_names_that_are_different_materials() {
        assert!(!sim("6061", "7075"));
        assert!(!sim("Aluminum 6061", "Aluminum 7075"));
        assert!(!sim("304 stainless", "4130 steel"));
        assert!(!sim("Brass", "Copper"));
        assert!(!sim("Acrylic", "Polycarbonate"));
        assert!(!sim("Aluminum", "Steel"));
        assert!(!sim("Plate stock", "Bar stock"));
        assert!(!sim("G10", "Acetal"));
        assert!(!sim("Epoxy resin", "Isopropyl alcohol"));
        assert!(!sim("Clear acrylic", "Clear polycarbonate"));
        assert!(!sim("6061-T6511", "7075-T6"));
        assert!(!sim("2024-T3", "6061T6"));
    }

    #[test]
    fn raw_16_sizes_and_shape_words_are_left_out() {
        let n = material_name("0.25 x 12 in 6061-T6 Rectangular Bar 3x4");
        assert_eq!(n.grades, ["6061".to_string()].into());
        assert_eq!(n.words, ["aluminum".to_string()].into());
        assert_eq!(distance("alumnium", "aluminum"), 1);
    }
}
