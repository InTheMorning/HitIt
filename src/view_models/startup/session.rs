//! Session-maintenance intent, availability and recorded reports (ADR 0066).

use std::fmt::Write;
use std::time::SystemTime;

use super::StartupAvailability;
use crate::localization::{label, message};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SessionAction {
    EndSession,
    RetryDrain,
    CopyReport,
    Quit,
}

impl SessionAction {
    /// Whether the command writes stored data. The renderer maps the result
    /// to a role through `ControlStyle::by_result` (musicindex ADR 0042
    /// R-ACT-4).
    #[must_use]
    pub(crate) const fn changes_stored_data(self) -> bool {
        matches!(self, Self::EndSession)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SessionActionDisplay {
    pub(crate) action: SessionAction,
    pub(crate) label: &'static str,
    pub(crate) a11y_label: &'static str,
    pub(crate) availability: StartupAvailability,
}

#[derive(Debug)]
pub(crate) struct SessionReportVm {
    pub(crate) generation: u64,
    pub(crate) working: bool,
    pub(crate) report: String,
}

pub(crate) fn end_session_label() -> &'static str {
    label("startup-session-end")
}

impl SessionReportVm {
    pub(crate) fn explanation() -> &'static str {
        label("startup-session-explanation")
    }

    pub(crate) fn waiting() -> &'static str {
        label("startup-session-waiting")
    }

    pub(crate) fn new(generation: u64) -> Self {
        let mut vm = Self {
            generation,
            working: true,
            report: String::new(),
        };
        vm.record_report("App started ending this session. New commands are blocked; admitted work is still tracked.");
        vm
    }

    pub(crate) fn generation_label(generation: u64) -> String {
        message(
            "startup-session-generation",
            &[("session", generation.to_string().into())],
        )
    }

    pub(crate) fn retain_previous(&mut self, report: &str) {
        if !report.is_empty() {
            self.report.push_str("\nPrevious recorded report:\n");
            self.report.push_str(report);
            self.report.push('\n');
        }
    }

    pub(crate) fn entry(available: bool) -> SessionActionDisplay {
        SessionActionDisplay {
            action: SessionAction::EndSession,
            label: end_session_label(),
            a11y_label: label("startup-session-end-accessible"),
            availability: if available {
                StartupAvailability::Available
            } else {
                StartupAvailability::Unavailable
            },
        }
    }

    pub(crate) fn action(&self, action: SessionAction) -> SessionActionDisplay {
        let (label, a11y_label) = match action {
            SessionAction::EndSession => return Self::entry(false),
            SessionAction::RetryDrain if self.working => (
                label("startup-session-retrying"),
                label("startup-session-retrying-accessible"),
            ),
            SessionAction::RetryDrain => (
                label("startup-session-retry"),
                label("startup-session-retry-accessible"),
            ),
            SessionAction::CopyReport => (
                label("startup-session-copy-report"),
                label("startup-session-copy-report-accessible"),
            ),
            SessionAction::Quit => (
                label("startup-quit"),
                label("startup-session-quit-accessible"),
            ),
        };
        SessionActionDisplay {
            action,
            label,
            a11y_label,
            availability: if action == SessionAction::RetryDrain && self.working {
                StartupAvailability::Working
            } else {
                StartupAvailability::Available
            },
        }
    }

    pub(crate) fn failed(&mut self, remaining: &[String]) {
        self.working = false;
        self.record_report(&format!("App could not finish ending this session. Maintenance is not available. Let the named work finish, then choose Retry drain.\nRemaining: {}", remaining.join("; ")));
    }

    pub(crate) fn released(&mut self) {
        self.working = false;
        self.record_report("App finished its work, stopped built-in playback and closed its configured database connections. Recovery is available. Ending the app session sent no stop command to external relay sender or encoder services.");
    }

    pub(crate) fn resumed(&mut self, generation: u64) {
        self.record_report(&format!("App opened fresh session {generation} after verifying configuration, music storage and SQLite."));
    }

    fn record_report(&mut self, message: &str) {
        let at: chrono::DateTime<chrono::Utc> = SystemTime::now().into();
        let _ = writeln!(
            self.report,
            "[{}] Session {}: {}",
            at.format("%Y-%m-%d %H:%M:%S UTC"),
            self.generation,
            message
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr_0162_session_generation_is_an_identifier() {
        assert_eq!(
            SessionReportVm::generation_label(12345),
            "Current app session: 12345"
        );
    }

    /// Musicindex ADR 0042 R-ACT-4: End app session writes data. Copy report
    /// writes nothing.
    #[test]
    fn adr_0042_session_end_changes_stored_data_and_copy_report_does_not() {
        assert!(SessionAction::EndSession.changes_stored_data());
        assert!(!SessionAction::CopyReport.changes_stored_data());
    }

    #[test]
    fn adr_0066_session_actions_explain_playback_and_keep_retry_report_available() {
        let entry = SessionReportVm::entry(true);
        assert_eq!(entry.action, SessionAction::EndSession);
        assert_eq!(entry.availability, StartupAvailability::Available);
        assert!(entry.a11y_label.contains("built-in playback"));
        assert!(SessionReportVm::explanation().contains("Unsaved Settings edits"));
        assert!(SessionReportVm::explanation().contains("External relay sender and encoder"));
        let mut vm = SessionReportVm::new(7);
        assert_eq!(
            vm.action(SessionAction::RetryDrain).availability,
            StartupAvailability::Working
        );
        assert_eq!(
            vm.action(SessionAction::RetryDrain).label,
            "Retrying drain…"
        );
        vm.failed(&["Held fixture command: 1".into()]);
        assert!(vm.report.contains("Maintenance is not available"));
        assert!(vm.report.contains("Held fixture command: 1"));
        for action in [
            SessionAction::RetryDrain,
            SessionAction::CopyReport,
            SessionAction::Quit,
        ] {
            assert_eq!(
                vm.action(action).availability,
                StartupAvailability::Available
            );
        }
        let original = vm.report.clone();
        assert_eq!(
            SessionReportVm::generation_label(vm.generation),
            "Current app session: 7"
        );
        assert_eq!(vm.action(SessionAction::CopyReport).label, "Copy report");
        assert_eq!(vm.report, original);
        vm.released();
        vm.resumed(8);
        assert!(vm.report.starts_with(&original));
        assert!(vm.report.contains("Recovery is available"));
        assert!(vm.report.contains("opened fresh session 8"));
    }
}
