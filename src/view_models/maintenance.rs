//! Page navigation and layout contracts for repair and diagnostics (ADR 0074).

#![warn(clippy::pedantic)]

use super::startup::StartupAvailability;
use crate::localization::{label, message};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum MaintenanceView {
    #[default]
    Instructions,
    Report,
}

impl MaintenanceView {
    pub(crate) fn toggle(self) -> PageChoice<Self> {
        let (value, label) = match self {
            Self::Instructions => (Self::Report, label("startup-maintenance-show-report")),
            Self::Report => (
                Self::Instructions,
                label("startup-maintenance-show-instructions"),
            ),
        };
        PageChoice {
            value,
            id: "maintenance-view-toggle",
            label,
            a11y_label: label.into(),
            selected: false,
            availability: StartupAvailability::Available,
        }
    }
}

#[derive(Clone)]
pub(crate) struct PageChoice<T> {
    pub(crate) value: T,
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    pub(crate) a11y_label: String,
    pub(crate) selected: bool,
    pub(crate) availability: StartupAvailability,
}

impl<T> PageChoice<T> {
    pub(crate) fn new(value: T, id: &'static str, label: &'static str, selected: bool) -> Self {
        let values = [("page", label.into())];
        let a11y_label = if selected {
            message("startup-maintenance-open-selected-accessible", &values)
        } else {
            message("startup-maintenance-open-accessible", &values)
        };
        Self {
            value,
            id,
            label,
            a11y_label,
            selected,
            availability: StartupAvailability::Available,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MaintenanceLayout {
    Columns,
    Stacked,
}

impl MaintenanceLayout {
    pub(crate) const fn for_width(width: f32) -> Self {
        if width < 760.0 {
            Self::Stacked
        } else {
            Self::Columns
        }
    }

    /// The display sequence of the action controls of a maintenance page.
    /// `destructive` gives one flag for each control, in the sequence of the
    /// page. The result gives the indices of the controls in display
    /// sequence.
    ///
    /// In the vertical column, the destructive controls are last, as in a
    /// menu (ADR 0020 R-ACT-3 item 2). In the horizontal band, they are first
    /// (musicindex ADR 0064 R-ACT-11 and R-ACT-8). The other controls keep their sequence.
    #[must_use]
    pub(crate) fn action_sequence(self, destructive: &[bool]) -> Vec<usize> {
        let (first, last) = match self {
            Self::Columns => (false, true),
            Self::Stacked => (true, false),
        };
        let pick = |wanted: bool| {
            destructive
                .iter()
                .enumerate()
                .filter(move |(_, flag)| **flag == wanted)
                .map(|(index, _)| index)
        };
        pick(first).chain(pick(last)).collect()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum RecoveryPage {
    #[default]
    Startup,
    Configuration,
    Database,
}

impl RecoveryPage {
    pub(crate) fn menu_label() -> &'static str {
        label("startup-recovery-menu")
    }

    pub(crate) fn choices(self) -> Vec<PageChoice<Self>> {
        use super::settings::DiagnosticPage;
        [
            (Self::Startup, "startup", label("startup-recovery-page")),
            (
                Self::Configuration,
                "configuration",
                DiagnosticPage::Configuration.label(),
            ),
            (Self::Database, "database", DiagnosticPage::Database.label()),
        ]
        .into_iter()
        .map(|(page, id, label)| PageChoice::new(page, id, label, self == page))
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr_0162_recovery_choices_keep_stable_ids_and_full_accessible_names() {
        let choices = RecoveryPage::Configuration.choices();
        let display = choices
            .iter()
            .map(|choice| (choice.id, choice.label, choice.a11y_label.as_str()))
            .collect::<Vec<_>>();
        assert_eq!(
            display,
            [
                ("startup", "Startup", "Open Startup"),
                (
                    "configuration",
                    "Configuration",
                    "Open Configuration, selected"
                ),
                ("database", "Database", "Open Database"),
            ]
        );
    }
}
