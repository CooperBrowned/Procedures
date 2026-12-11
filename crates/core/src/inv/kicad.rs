//! BOM-08: read a KiCad BOM export (the schematic editor's or `kicad-cli sch export bom`, or
//! the older python BOM scripts) into grouped lines: one per MPN, or per value + footprint
//! when there's no MPN. Do-not-populate rows are skipped.

use super::csv;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use thiserror::Error;

pub const MAX_ROWS: usize = 5_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct KicadLine {
    /// Natural-sorted, e.g. ["C1", "C2", "C10"].
    pub refs: Vec<String>,
    pub qty: u32,
    pub value: String,
    pub footprint: String,
    pub manufacturer: String,
    pub mpn: String,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum KicadError {
    #[error("that doesn't look like a KiCad BOM: no Reference/Refs column")]
    NoReferenceColumn,
    #[error("the file has no component rows")]
    Empty,
    #[error("the BOM has more than {MAX_ROWS} rows")]
    TooLarge,
}

fn find(header: &[String], names: &[&str]) -> Option<usize> {
    let norm = |s: &str| s.trim().to_lowercase().replace(['_', '-', '.'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
    header.iter().position(|h| names.contains(&norm(h).as_str()))
}

/// "R1-R4" → R1, R2, R3, R4; anything else as written.
fn expand(token: &str, out: &mut Vec<String>) {
    let split = |s: &str| {
        let i = s.find(|c: char| c.is_ascii_digit())?;
        let (p, n) = s.split_at(i);
        Some((p.to_string(), n.parse::<u32>().ok()?))
    };
    if let Some((a, b)) = token.split_once('-') {
        if let (Some((pa, na)), Some((pb, nb))) = (split(a), split(b)) {
            if pa == pb && na <= nb && nb - na < 1_000 {
                out.extend((na..=nb).map(|n| format!("{pa}{n}")));
                return;
            }
        }
    }
    out.push(token.to_string());
}

fn natural_key(s: &str) -> (String, u32, String) {
    let i = s.find(|c: char| c.is_ascii_digit()).unwrap_or(s.len());
    let (p, rest) = s.split_at(i);
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    (p.to_string(), digits.parse().unwrap_or(0), rest[digits.len()..].to_string())
}

fn truthy(s: &str) -> bool {
    matches!(s.trim().to_lowercase().as_str(), "dnp" | "yes" | "y" | "1" | "x" | "true" | "excluded")
}

pub fn parse(text: &str) -> Result<Vec<KicadLine>, KicadError> {
    let rows = csv::parse(text);
    if rows.len() > MAX_ROWS + 1 {
        return Err(KicadError::TooLarge);
    }
    // Skip any preamble (the python scripts write a few lines first) up to the header row.
    let refs_names = ["reference", "references", "refs", "ref", "designator", "designators", "ref des"];
    let start = rows.iter().position(|r| find(r, &refs_names).is_some()).ok_or(KicadError::NoReferenceColumn)?;
    let header = &rows[start];
    let refs_i = find(header, &refs_names).ok_or(KicadError::NoReferenceColumn)?;
    let value_i = find(header, &["value", "val", "comment"]);
    let fp_i = find(header, &["footprint", "package"]);
    let qty_i = find(header, &["qty", "quantity", "quantity per pcb", "count"]);
    let mpn_i =
        find(header, &["mpn", "manufacturer part number", "mfr part number", "mfr pn", "mfr no", "part number", "manufacturer pn", "pn"]);
    let mfr_i = find(header, &["manufacturer", "mfr", "manufacturer name"]);
    let dnp_i = find(header, &["dnp", "do not populate", "exclude from bom", "exclude from board"]);
    let cell = |r: &Vec<String>, i: Option<usize>| i.and_then(|i| r.get(i)).map(|s| s.trim().to_string()).unwrap_or_default();

    let mut groups: BTreeMap<(String, String, String), KicadLine> = BTreeMap::new();
    for r in &rows[start + 1..] {
        if dnp_i.is_some() && truthy(&cell(r, dnp_i)) {
            continue;
        }
        let mut refs = Vec::new();
        for t in cell(r, Some(refs_i)).split([',', ' ', ';']).map(str::trim).filter(|t| !t.is_empty()) {
            expand(t, &mut refs);
        }
        let (value, footprint, mpn) = (cell(r, value_i), cell(r, fp_i), cell(r, mpn_i));
        if refs.is_empty() && value.is_empty() && mpn.is_empty() {
            continue;
        }
        let qty = if refs.is_empty() { cell(r, qty_i).parse().unwrap_or(1) } else { refs.len() as u32 };
        let key = if mpn.is_empty() {
            (String::new(), value.to_lowercase(), footprint.to_lowercase())
        } else {
            (mpn.to_uppercase(), String::new(), String::new())
        };
        let g = groups.entry(key).or_insert_with(|| KicadLine {
            refs: vec![],
            qty: 0,
            value: value.clone(),
            footprint: footprint.clone(),
            manufacturer: cell(r, mfr_i),
            mpn: mpn.clone(),
        });
        g.refs.extend(refs);
        g.qty += qty;
    }
    if groups.is_empty() {
        return Err(KicadError::Empty);
    }
    let mut out: Vec<KicadLine> = groups.into_values().collect();
    for l in &mut out {
        l.refs.sort_by_key(|r| natural_key(r));
        l.refs.dedup();
    }
    out.sort_by_key(|l| l.refs.first().map(|r| natural_key(r)));
    Ok(out)
}

/// A name for a part created from a KiCad line: "10k 0603" or the MPN.
pub fn suggested_name(l: &KicadLine) -> String {
    let fp = l.footprint.rsplit(':').next().unwrap_or("").to_string();
    let base = match (l.value.is_empty(), fp.is_empty()) {
        (false, false) => format!("{} {}", l.value, fp),
        (false, true) => l.value.clone(),
        _ => l.mpn.clone(),
    };
    base.chars().take(200).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // `kicad-cli sch export bom` with grouping and an MPN field.
    const FIXTURE: &str = "\"Refs\",\"Value\",\"Footprint\",\"Qty\",\"DNP\",\"MPN\",\"Manufacturer\"
\"R1,R2,R10\",\"10k\",\"Resistor_SMD:R_0603_1608Metric\",\"3\",\"\",\"\",\"\"
\"R3\",\"10K\",\"Resistor_SMD:R_0603_1608Metric\",\"1\",\"\",\"\",\"\"
\"C1-C3\",\"100n\",\"Capacitor_SMD:C_0402_1005Metric\",\"3\",\"\",\"GRM155R71C104KA88D\",\"Murata\"
\"C9\",\"100n\",\"Capacitor_SMD:C_0402_1005Metric\",\"1\",\"\",\"grm155r71c104ka88d\",\"Murata\"
\"U1\",\"STM32H743\",\"Package_QFP:LQFP-100_14x14mm_P0.5mm\",\"1\",\"\",\"STM32H743VIT6\",\"ST\"
\"J2\",\"Conn\",\"Connector:USB_C\",\"1\",\"DNP\",\"\",\"\"
";

    #[test]
    fn bom_08_groups_by_mpn_then_value_and_footprint() {
        let lines = parse(FIXTURE).unwrap();
        assert_eq!(lines.len(), 3);
        let caps = lines.iter().find(|l| l.mpn.eq_ignore_ascii_case("GRM155R71C104KA88D")).unwrap();
        assert_eq!(caps.refs, ["C1", "C2", "C3", "C9"]);
        assert_eq!(caps.qty, 4);
        let res = lines.iter().find(|l| l.value.eq_ignore_ascii_case("10k")).unwrap();
        assert_eq!(res.refs, ["R1", "R2", "R3", "R10"]);
        assert_eq!(suggested_name(res), "10k R_0603_1608Metric");
        assert!(!lines.iter().any(|l| l.refs.contains(&"J2".to_string())), "DNP skipped");
    }

    #[test]
    fn older_script_format_with_preamble() {
        let text =
            "Source:,board.kicad_sch\nComponent Count:,2\n\nReference, Value, Footprint, Quantity Per PCB\nD1 D2, LED, LED_0603, 2\n";
        let lines = parse(text).unwrap();
        assert_eq!(lines[0].refs, ["D1", "D2"]);
        assert_eq!(lines[0].qty, 2);
        assert_eq!(parse("Name,Value\nx,y\n"), Err(KicadError::NoReferenceColumn));
    }
}
