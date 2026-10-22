//! Server-side text validation (SEC-01): NFC normalisation and per-field length limits.
//! Lengths are counted in Unicode scalar values after normalisation.

use thiserror::Error;
use unicode_normalization::UnicodeNormalization;

/// Field limits from the spec. Values marked [ASSUMED] are not stated there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    /// EDIT-02
    NodeTitle,
    /// EDIT-02
    Instructions,
    /// RUN-17
    TextVerification,
    /// RUN-20
    Comment,
    /// RUN-13
    SkipReason,
    /// [ASSUMED]
    ProcedureTitle,
    /// [ASSUMED]
    ProcedureDescription,
    /// [ASSUMED]
    VerificationLabel,
    /// [ASSUMED]
    UnitLabel,
    /// [ASSUMED]
    DisplayName,
    /// [ASSUMED]
    RunName,
    /// [ASSUMED]
    FolderName,
    /// [ASSUMED]
    OrgName,
}

impl Field {
    pub const fn max_chars(self) -> usize {
        match self {
            Field::NodeTitle => 200,
            Field::Instructions => 50_000,
            Field::TextVerification => 10_000,
            Field::Comment => 5_000,
            Field::SkipReason => 2_000,
            Field::ProcedureTitle => 200,
            Field::ProcedureDescription => 2_000,
            Field::VerificationLabel => 200,
            Field::UnitLabel => 32,
            Field::DisplayName => 100,
            Field::RunName => 200,
            Field::FolderName => 200,
            Field::OrgName => 200,
        }
    }

    /// Single-line fields reject line breaks.
    const fn single_line(self) -> bool {
        !matches!(self, Field::Instructions | Field::TextVerification | Field::Comment | Field::SkipReason | Field::ProcedureDescription)
    }

    /// Fields that must contain at least one non-whitespace character.
    const fn required(self) -> bool {
        matches!(
            self,
            Field::SkipReason
                | Field::Comment
                | Field::ProcedureTitle
                | Field::DisplayName
                | Field::FolderName
                | Field::OrgName
                | Field::RunName
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TextError {
    #[error("{field:?} is longer than {max} characters")]
    TooLong { field: Field, max: usize },
    #[error("{0:?} must not be empty")]
    Empty(Field),
    #[error("{0:?} must be a single line")]
    LineBreak(Field),
    #[error("{0:?} contains a control character")]
    ControlChar(Field),
}

/// Normalise to NFC and enforce the field's rules. Returns the string to store.
/// Input is a `&str`, so UTF-8 validity is already guaranteed by the decoder.
pub fn clean(field: Field, input: &str) -> Result<String, TextError> {
    // Bound work before normalising: NFC can expand, but never by more than a small factor.
    if input.len() > field.max_chars() * 4 * 3 {
        return Err(TextError::TooLong { field, max: field.max_chars() });
    }
    let s: String = input.nfc().collect();
    let s = if field == Field::SkipReason || field.single_line() { s.trim().to_string() } else { s };
    for ch in s.chars() {
        if ch == '\n' || ch == '\r' {
            if field.single_line() {
                return Err(TextError::LineBreak(field));
            }
        } else if ch.is_control() && ch != '\t' {
            return Err(TextError::ControlChar(field));
        }
    }
    if s.chars().count() > field.max_chars() {
        return Err(TextError::TooLong { field, max: field.max_chars() });
    }
    if field.required() && s.trim().is_empty() {
        return Err(TextError::Empty(field));
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sec_01_nfc_normalises() {
        // "é" as e + combining acute becomes the single precomposed code point.
        assert_eq!(clean(Field::NodeTitle, "Cafe\u{301}").unwrap(), "Caf\u{e9}");
    }

    #[test]
    fn run_17_text_limit() {
        assert!(clean(Field::TextVerification, &"x".repeat(10_000)).is_ok());
        assert_eq!(
            clean(Field::TextVerification, &"x".repeat(10_001)),
            Err(TextError::TooLong { field: Field::TextVerification, max: 10_000 })
        );
        // Counted in characters, not bytes.
        assert!(clean(Field::TextVerification, &"é".repeat(10_000)).is_ok());
    }

    #[test]
    fn run_13_skip_reason_needs_non_whitespace() {
        assert_eq!(clean(Field::SkipReason, "  \n\t "), Err(TextError::Empty(Field::SkipReason)));
        assert_eq!(clean(Field::SkipReason, "  no meter  ").unwrap(), "no meter");
        assert!(clean(Field::SkipReason, &"r".repeat(2_001)).is_err());
    }

    #[test]
    fn titles_are_single_line_and_control_free() {
        assert_eq!(clean(Field::NodeTitle, "a\nb"), Err(TextError::LineBreak(Field::NodeTitle)));
        assert_eq!(clean(Field::NodeTitle, "a\u{0}b"), Err(TextError::ControlChar(Field::NodeTitle)));
        assert!(clean(Field::Instructions, "line1\nline2\ttabbed").is_ok());
        assert!(clean(Field::NodeTitle, &"t".repeat(201)).is_err());
    }
}
