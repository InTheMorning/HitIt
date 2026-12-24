//! Display data for a labeled form field (`HitIt` ADR 0120).

use std::ops::Range;

use crate::localization;

/// The label and required state of one form field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FormFieldLabel {
    pub(crate) text: String,
    pub(crate) required: bool,
    pub(crate) error_line: &'static str,
}

impl FormFieldLabel {
    pub(crate) const ASTERISK: &'static str = "*";

    /// A required field. The owner of the form gives the words of its error
    /// line (ADR 0120 Decision 6 item 6).
    #[must_use]
    pub(crate) fn required(text: impl Into<String>, error_line: &'static str) -> Self {
        Self {
            text: text.into(),
            required: true,
            error_line,
        }
    }

    /// An optional field. It has no mark and no error line.
    #[must_use]
    pub(crate) fn optional(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            required: false,
            error_line: "",
        }
    }

    #[must_use]
    pub(crate) fn shows_marks(fields: &[Self]) -> bool {
        fields.len() >= 2 && fields.iter().any(|field| field.required)
    }

    #[must_use]
    pub(crate) fn marked_label(&self, marks: bool) -> (String, Option<Range<usize>>) {
        if marks && self.required {
            let mut text = self.text.clone();
            text.push(' ');
            let start = text.len();
            text.push_str(Self::ASTERISK);
            let end = text.len();
            (text, Some(start..end))
        } else {
            (self.text.clone(), None)
        }
    }

    /// The accessibility label: the label words with no asterisk. A required
    /// field of a form with marks adds ", required", and a missing field adds
    /// its error line (ADR 0120 Decision 4 item 2 and Decision 6 item 7).
    #[must_use]
    pub(crate) fn accessibility_label(&self, marks: bool, missing: bool) -> String {
        match (marks && self.required, missing) {
            (true, true) => localization::message(
                "shell-field-required-missing-accessible",
                &[
                    ("field", self.text.as_str().into()),
                    ("error", self.error_line.into()),
                ],
            ),
            (true, false) => localization::message(
                "shell-field-required-accessible",
                &[("field", self.text.as_str().into())],
            ),
            (false, true) => localization::message(
                "shell-field-missing-accessible",
                &[
                    ("field", self.text.as_str().into()),
                    ("error", self.error_line.into()),
                ],
            ),
            (false, false) => self.text.clone(),
        }
    }
}

/// The touched flag of one required field (ADR 0120 Decision 6 item 2).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RequiredFieldState {
    touched: bool,
}

impl RequiredFieldState {
    /// A submit press touches the field (ADR 0120 Decision 8).
    pub(crate) fn touch(&mut self) {
        self.touched = true;
    }

    /// The focus leaves the field. An empty value touches the field.
    pub(crate) fn on_blur(&mut self, value: &str) {
        if value.trim().is_empty() {
            self.touched = true;
        }
    }

    /// A change that removes the value touches the field (ADR 0120 Decision
    /// 6 item 2). A change that gives a value keeps the flag.
    pub(crate) fn on_change(&mut self, value: &str) {
        if value.trim().is_empty() {
            self.touched = true;
        }
    }

    #[must_use]
    pub(crate) fn is_missing(self, value: &str) -> bool {
        self.touched && value.trim().is_empty()
    }

    /// The form opens again or changes its fields. No field is touched.
    pub(crate) fn reset(&mut self) {
        self.touched = false;
    }
}

/// The first empty required field in form order (ADR 0120 Decision 8).
#[must_use]
pub(crate) fn first_missing(fields: &[FormFieldLabel], values: &[String]) -> Option<usize> {
    fields.iter().enumerate().find_map(|(index, field)| {
        (field.required
            && values
                .get(index)
                .is_none_or(|value| value.trim().is_empty()))
        .then_some(index)
    })
}

/// False while a required field is empty (ADR 0120 Decision 6 item 1).
#[must_use]
pub(crate) fn form_can_submit(fields: &[FormFieldLabel], values: &[String]) -> bool {
    fields.len() == values.len()
        && fields
            .iter()
            .zip(values)
            .all(|(field, value)| !field.required || !value.trim().is_empty())
}

/// The submit state of a form (ADR 0120 Decision 8).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FormSubmitState {
    On,
    LooksOff,
    Disabled,
    /// An invalid field disables submit and keeps the fields editable (ADR 0128 Decision 1).
    Invalid,
}

impl FormSubmitState {
    pub(crate) const fn disables_submit(self) -> bool {
        matches!(self, Self::Disabled | Self::Invalid)
    }

    pub(crate) const fn disables_fields(self) -> bool {
        matches!(self, Self::Disabled)
    }

    #[must_use]
    pub(crate) const fn for_form(disabled: bool, complete: bool) -> Self {
        if disabled {
            Self::Disabled
        } else if complete {
            Self::On
        } else {
            Self::LooksOff
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn adr_0162_missing_field_label_without_a_required_mark_gives_the_error() {
        let field = FormFieldLabel::required("Event ID", "Add the event ID.");
        assert_eq!(
            field.accessibility_label(false, true),
            "Event ID. Add the event ID."
        );
    }

    #[test]
    fn adr_0128_invalid_submit_keeps_fields_editable() {
        use super::FormSubmitState;
        assert!(FormSubmitState::Invalid.disables_submit());
        assert!(!FormSubmitState::Invalid.disables_fields());
        assert!(FormSubmitState::Disabled.disables_submit());
        assert!(FormSubmitState::Disabled.disables_fields());
        for state in [FormSubmitState::On, FormSubmitState::LooksOff] {
            assert!(!state.disables_submit());
            assert!(!state.disables_fields());
        }
    }

    #[test]
    fn adr_0120_press_touches_fields_and_finds_the_first_required_value() {
        let mut state = super::RequiredFieldState::default();
        state.touch();
        assert!(state.is_missing("  "));
        assert!(!state.is_missing("value"));
        let fields = [
            super::FormFieldLabel::optional("Label"),
            super::FormFieldLabel::required("ID", "Add the event ID."),
            super::FormFieldLabel::required("Path", "Add the token file path."),
        ];
        assert_eq!(
            super::first_missing(&fields, &[String::new(), " ".into(), String::new()]),
            Some(1)
        );
        assert_eq!(
            super::first_missing(&fields, &[String::new(), "id".into(), String::new()]),
            Some(2)
        );
        assert_eq!(
            super::first_missing(&fields, &[String::new(), "id".into(), "/token".into()]),
            None
        );
    }

    use super::{form_can_submit, FormFieldLabel, RequiredFieldState};

    fn field(text: &str, required: bool) -> FormFieldLabel {
        if required {
            FormFieldLabel::required(text, "Add the event ID.")
        } else {
            FormFieldLabel::optional(text)
        }
    }

    #[test]
    fn marks_require_multiple_fields_and_one_required_field() {
        assert!(!FormFieldLabel::shows_marks(&[field("Event ID", true)]));
        assert!(!FormFieldLabel::shows_marks(&[
            field("Name", false),
            field("Label", false),
        ]));
        assert!(FormFieldLabel::shows_marks(&[
            field("Event ID", true),
            field("Label", false),
        ]));
    }

    #[test]
    fn marked_label_gives_the_asterisk_range_only_for_required_fields() {
        let required = field("Event ID", true);
        let (text, range) = required.marked_label(true);
        assert_eq!(text, "Event ID *");
        assert_eq!(range.map(|range| &text[range]), Some("*"));

        let (text, range) = field("Label", false).marked_label(true);
        assert_eq!(text, "Label");
        assert_eq!(range, None);
    }

    #[test]
    fn accessibility_label_adds_required_only_when_marks_show() {
        assert_eq!(
            field("Event ID", true).accessibility_label(true, false),
            "Event ID, required"
        );
        assert_eq!(
            field("Event ID", true).accessibility_label(false, false),
            "Event ID"
        );
    }

    #[test]
    fn required_field_state_tracks_blur_and_emptying_changes() {
        let mut state = RequiredFieldState::default();
        assert!(!state.is_missing(""));
        state.on_blur("");
        assert!(state.is_missing(""));
        state.on_change("a");
        assert!(!state.is_missing("a"));
        state.on_change("");
        assert!(state.is_missing(""));
        state.reset();
        assert!(!state.is_missing(""));
    }

    #[test]
    fn required_field_change_without_blur_does_not_touch_field() {
        let mut state = RequiredFieldState::default();
        state.on_change("a");
        assert!(!state.is_missing("a"));
    }

    #[test]
    fn required_field_blur_treats_spaces_as_empty() {
        let mut state = RequiredFieldState::default();
        state.on_blur("   ");
        assert!(state.is_missing("   "));
    }

    #[test]
    fn form_can_submit_checks_required_values_only() {
        let fields = [field("Event ID", true), field("Label", false)];
        assert!(!form_can_submit(&fields, &[String::new(), String::new()]));
        assert!(form_can_submit(&fields, &["id".into(), String::new()]));
    }

    #[test]
    fn missing_accessibility_label_names_error() {
        let label = field("Event ID", true);
        assert_eq!(
            label.accessibility_label(true, true),
            "Event ID, required. Add the event ID."
        );
    }
}
