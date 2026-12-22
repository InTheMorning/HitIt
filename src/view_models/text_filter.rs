//! Shared text-filter helpers for view-models.
//!
//! This module keeps normalization and containment in one place so per-VM
//! matchers can focus on field selection. The text fold is the one of the
//! crate `musicindex-search` (musicindex ADR 0117 R-CORE-1).

#![warn(clippy::pedantic)]

use musicindex_search::name_order::fold_marks;

#[must_use]
pub(crate) fn normalize(filter: Option<String>) -> Option<String> {
    filter
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// Tells if `value` holds `filter`. The compare ignores the letter case and
/// the marks of a letter, so "o" finds "Øystein".
#[must_use]
pub(crate) fn contains_normalized(value: &str, filter: &str) -> bool {
    fold_marks(value).contains(&fold_marks(filter))
}

#[cfg(test)]
mod tests {
    use super::{contains_normalized, normalize};

    #[test]
    fn normalize_trims_and_drops_blank_filters() {
        assert_eq!(normalize(None), None);
        assert_eq!(
            normalize(Some("  Lead Singer  ".to_string())),
            Some("Lead Singer".into())
        );
        assert_eq!(normalize(Some("   ".to_string())), None);
    }

    #[test]
    fn contains_normalized_is_case_insensitive() {
        assert!(contains_normalized("Lead Singer", "lead"));
        assert!(contains_normalized("Lead Singer", "singer"));
        assert!(contains_normalized("Lead Singer", "LEAD"));
        assert!(!contains_normalized("Lead Singer", "drummer"));
    }

    #[test]
    fn contains_normalized_ignores_the_marks_of_a_letter() {
        assert!(contains_normalized("Øystein Élan", "oystein e"));
        assert!(contains_normalized("Oystein Elan", "ØYSTEIN É"));
        assert!(contains_normalized("ЖУК", "жук"));
    }
}
