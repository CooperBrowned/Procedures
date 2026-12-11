//! Minimal RFC 4180 CSV, for BOM export (BOM-07) and KiCad import (BOM-08).

/// One field, quoted when needed. A leading `= + - @` (or tab/CR) is prefixed with `'` so a
/// spreadsheet never runs a cell as a formula (CSV injection).
pub fn field(s: &str) -> String {
    let guarded = match s.chars().next() {
        Some('=' | '+' | '-' | '@' | '\t' | '\r') if s.parse::<f64>().is_err() => format!("'{s}"),
        _ => s.to_string(),
    };
    if guarded.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

pub fn row(cells: &[String]) -> String {
    let mut out = cells.iter().map(|c| field(c)).collect::<Vec<_>>().join(",");
    out.push_str("\r\n");
    out
}

/// Parse CSV text into rows. Accepts `,` or `;` (whichever the first line has more of), quoted
/// fields with doubled quotes and embedded newlines, CRLF or LF, and a UTF-8 BOM.
pub fn parse(text: &str) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let first = text.lines().next().unwrap_or("");
    let sep = if first.matches(';').count() > first.matches(',').count() { ';' } else { ',' };
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    cell.push('"');
                    chars.next();
                }
                '"' => quoted = false,
                _ => cell.push(c),
            }
            continue;
        }
        match c {
            '"' if cell.is_empty() => quoted = true,
            c if c == sep => row.push(std::mem::take(&mut cell)),
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            _ => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows.retain(|r| r.iter().any(|c| !c.trim().is_empty()));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quoting_and_formula_guard() {
        assert_eq!(field("plain"), "plain");
        assert_eq!(field("a,b"), "\"a,b\"");
        assert_eq!(field("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(field("=HYPERLINK(\"x\")"), "\"'=HYPERLINK(\"\"x\"\")\"");
        assert_eq!(field("-5"), "-5");
        assert_eq!(field("-cmd"), "'-cmd");
    }

    #[test]
    fn parses_quotes_newlines_and_semicolons() {
        let rows = parse("\u{feff}\"Refs\",\"Value\"\r\n\"R1,R2\",\"10k\"\n\"C1\",\"line\nbreak \"\"q\"\"\"\n\n");
        assert_eq!(rows, vec![vec!["Refs", "Value"], vec!["R1,R2", "10k"], vec!["C1", "line\nbreak \"q\""]]);
        assert_eq!(parse("a;b\n1;2"), vec![vec!["a", "b"], vec!["1", "2"]]);
    }
}
