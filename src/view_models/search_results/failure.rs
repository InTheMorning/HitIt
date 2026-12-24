//! Readable Index failures and diagnostic disclosure (ADR 0066). The
//! report shows in one fold with the label "Details", closed at the start
//! (musicindex ADR 0085 R-MSG-1 item 4).

#![warn(clippy::pedantic)]

use crate::localization;
use std::time::SystemTime;

use crate::application::capability::Dependency;
use crate::application::CommandError;
use crate::diagnostics::{endpoint_for_report, redact_endpoint_details};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SearchFailureAction {
    ToggleDetails,
    CopyReport,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SearchFailureAvailability {
    Available,
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SearchFailureActionDisplay {
    pub action: SearchFailureAction,
    pub label: &'static str,
    pub a11y_label: &'static str,
    pub availability: SearchFailureAvailability,
    /// The open condition of the "Details" fold. `None` for an action
    /// that is not a fold.
    pub fold_open: Option<bool>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SearchFailureDisplay {
    pub summary: String,
    report: String,
    display_report: String,
    expanded: bool,
}

impl SearchFailureDisplay {
    /// The failure of a query that `MusicIndex` did not accept: an HTTP
    /// `400` reply (walk of 2026-10-21). The summary tells the operator to
    /// change the query. The report keeps the redacted reply of the
    /// server.
    pub(super) fn query_rejected(
        query: &str,
        error: &CommandError,
        endpoint: &str,
        observed_at: SystemTime,
    ) -> Self {
        let display_summary =
            localization::message("search-failure-query-rejected", &[("query", query.into())]);
        let summary = format!(
            "Music Index did not accept the query \"{query}\". Change the query, then search again."
        );
        Self::with_summary(display_summary, &summary, error, endpoint, observed_at)
    }

    pub(super) fn new(error: &CommandError, endpoint: &str, observed_at: SystemTime) -> Self {
        let (display_summary, summary, next) = match error {
            CommandError::Unavailable(reason) if reason.dependency == Dependency::BackgroundRuntime => (
                localization::label("search-failure-runtime-summary"),
                "App could not start the Music Index search because its background runtime is unavailable. No search request was sent.",
                "Open Background tools in Settings and choose Check again, then repeat your search.",
            ),
            CommandError::Unavailable(reason) if matches!(reason.dependency, Dependency::MusicIndex | Dependency::Configuration("musicindex_endpoint")) => (
                localization::label("search-failure-endpoint-summary"),
                "App could not start the Music Index search because its endpoint configuration or setup is unavailable. No search request was sent.",
                "Choose Edit endpoint to open musicindex_endpoint in Settings. Save the correction. Check endpoint validates the saved URL. Run search again sends the original query.",
            ),
            CommandError::Unavailable(_) => (
                localization::label("search-failure-tool-summary"),
                "App could not start the Music Index search because a required tool is unavailable. No search request was sent.",
                "Open Background tools in Settings, resolve the reported dependency and check it again before Retry.",
            ),
            CommandError::Cancelled => (
                localization::label("search-failure-cancelled-summary"),
                "App cancelled the Music Index search before it completed.",
                "Run the search again when you are ready.",
            ),
            _ => (
                localization::label("search-failure-request-summary"),
                "App could not get search results from Music Index.",
                "Check your connection and the node address in Settings, then run the search again.",
            ),
        };
        let display_summary = display_summary.to_owned();
        let summary = format!("{summary}\nYour local library remains available.\n{next}");
        Self::with_summary(display_summary, &summary, error, endpoint, observed_at)
    }

    fn with_summary(
        display_summary: String,
        summary: &str,
        error: &CommandError,
        endpoint: &str,
        observed_at: SystemTime,
    ) -> Self {
        // Parse the configured address before displaying it; rejected values may
        // contain secrets. All report URLs share startup's redaction policy.
        let endpoint = endpoint_for_report(endpoint);
        let at: chrono::DateTime<chrono::Utc> = observed_at.into();
        let time = at.format("%Y-%m-%d %H:%M:%S UTC").to_string();
        let error = redact_endpoint_details(&error.to_string());
        let report = format!(
            "[{time}] {summary}\nResolved index base: {endpoint}\n\nTechnical details\n{error}"
        );
        let display_report = localization::message(
            "search-failure-report-display",
            &[
                ("time", time.into()),
                ("summary", display_summary.as_str().into()),
                ("endpoint", endpoint.into()),
                ("error", error.into()),
            ],
        );
        Self {
            summary: display_summary,
            report,
            display_report,
            expanded: false,
        }
    }

    pub(crate) fn action(&self, action: SearchFailureAction) -> SearchFailureActionDisplay {
        let (label, a11y_label) = match action {
            SearchFailureAction::ToggleDetails if self.expanded => (
                localization::label("search-failure-details"),
                localization::label("search-failure-details-open"),
            ),
            SearchFailureAction::ToggleDetails => (
                localization::label("search-failure-details"),
                localization::label("search-failure-details-closed"),
            ),
            SearchFailureAction::CopyReport => (
                localization::label("search-failure-copy-report"),
                localization::label("search-failure-copy-report-accessible"),
            ),
        };
        SearchFailureActionDisplay {
            action,
            label,
            a11y_label,
            availability: if self.report.is_empty() {
                SearchFailureAvailability::Unavailable
            } else {
                SearchFailureAvailability::Available
            },
            fold_open: (action == SearchFailureAction::ToggleDetails).then_some(self.expanded),
        }
    }

    pub(crate) fn visible_report(&self) -> Option<&str> {
        self.expanded.then_some(self.display_report.as_str())
    }

    pub(super) fn activate(&mut self, action: SearchFailureAction) -> Option<String> {
        if self.action(action).availability != SearchFailureAvailability::Available {
            return None;
        }
        match action {
            SearchFailureAction::ToggleDetails => {
                self.expanded = !self.expanded;
                None
            }
            SearchFailureAction::CopyReport => Some(self.report.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::capability::ExecutionUnavailable;

    #[test]
    fn adr_0066_search_endpoint_failure_does_not_blame_the_runtime() {
        for dependency in [
            Dependency::MusicIndex,
            Dependency::Configuration("musicindex_endpoint"),
        ] {
            let mut failure = SearchFailureDisplay::new(
                &CommandError::Unavailable(ExecutionUnavailable::configured(dependency)),
                "Invalid musicindex_endpoint setting",
                SystemTime::UNIX_EPOCH,
            );
            assert!(failure
                .summary
                .contains("endpoint configuration or setup is unavailable"));
            assert!(failure.summary.contains("No search request was sent."));
            assert!(failure.summary.contains("Edit endpoint"));
            assert!(failure.summary.contains("musicindex_endpoint in Settings"));
            let report = failure.activate(SearchFailureAction::CopyReport).unwrap();
            assert!(report.contains(&failure.summary));
            assert!(!report.contains("background runtime"));
            assert!(!report.contains("unreachable"));
        }
        let runtime = SearchFailureDisplay::new(
            &CommandError::Unavailable(ExecutionUnavailable::RUNTIME),
            "https://index.test",
            SystemTime::UNIX_EPOCH,
        );
        assert!(runtime
            .summary
            .contains("background runtime is unavailable"));
        assert!(!runtime
            .summary
            .contains("endpoint configuration or setup is unavailable"));
    }

    #[test]
    fn adr_0066_search_failure_reports_the_dependency_without_inventing_a_network_answer() {
        let unavailable = SearchFailureDisplay::new(
            &CommandError::Unavailable(ExecutionUnavailable::RUNTIME),
            "http://127.0.0.1:9",
            SystemTime::UNIX_EPOCH,
        );
        assert!(unavailable.summary.contains("No search request was sent."));
        assert!(unavailable.summary.contains("Background tools in Settings"));
        let query = SearchFailureDisplay::new(
            &CommandError::Query("response could not be decoded".into()),
            "http://127.0.0.1:9",
            SystemTime::UNIX_EPOCH,
        );
        assert!(query.summary.contains("could not get search results"));
        assert!(!query.summary.contains("background runtime"));
        assert!(!query.summary.contains("unreachable"));
        assert!(!query.summary.contains("response could not be decoded"));
        assert!(query.report.contains("response could not be decoded"));
        let cancelled = SearchFailureDisplay::new(
            &CommandError::Cancelled,
            "http://127.0.0.1:9",
            SystemTime::UNIX_EPOCH,
        );
        assert!(cancelled.summary.contains("cancelled"));
        assert!(!cancelled.summary.contains("Check your connection"));
    }

    #[test]
    fn adr_0066_search_report_copy_is_complete_recorded_and_safe_before_disclosure() {
        let long = "diagnostic ".repeat(1000);
        let mut failure = SearchFailureDisplay::new(
            &CommandError::Query(format!("feed search failed: error for url (https://user:password@example.org/v1/search?token=secret); track search failed: {long}END")),
            "https://user:password@example.org/base?token=secret#private",
            SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(10),
        );
        assert!(failure.visible_report().is_none());
        for intent in [
            SearchFailureAction::ToggleDetails,
            SearchFailureAction::CopyReport,
        ] {
            let action = failure.action(intent);
            assert_eq!(action.availability, SearchFailureAvailability::Available);
            assert!(!action.a11y_label.is_empty());
        }
        let report = failure.activate(SearchFailureAction::CopyReport).unwrap();
        assert!(report.starts_with("[1970-01-01 00:00:10 UTC]"));
        assert!(report.contains("https://example.org/base"));
        assert!(report.contains("https://example.org/v1/search"));
        assert!(report.ends_with(&format!("{long}END")));
        for secret in ["password", "token=secret", "user:", "#private"] {
            assert!(!report.contains(secret));
            assert!(!format!("{failure:?}").contains(secret));
        }
        failure.activate(SearchFailureAction::ToggleDetails);
        assert_eq!(failure.visible_report(), Some(report.as_str()));
        failure.activate(SearchFailureAction::ToggleDetails);
        assert!(failure.visible_report().is_none());
        assert_eq!(
            failure.activate(SearchFailureAction::CopyReport),
            Some(report)
        );
    }

    /// musicindex ADR 0085 R-MSG-1 item 4: the report is in one fold with
    /// the label "Details". The fold is closed at the start.
    #[test]
    fn musicindex_adr_0085_r_msg_1_report_is_a_closed_details_fold() {
        let mut failure = SearchFailureDisplay::new(
            &CommandError::Query("response could not be decoded".into()),
            "https://index.test",
            SystemTime::UNIX_EPOCH,
        );
        let closed = failure.action(SearchFailureAction::ToggleDetails);
        assert_eq!(closed.label, "Details");
        assert_eq!(closed.a11y_label, "Details, closed");
        assert_eq!(closed.fold_open, Some(false));
        assert!(failure.visible_report().is_none());

        failure.activate(SearchFailureAction::ToggleDetails);
        let open = failure.action(SearchFailureAction::ToggleDetails);
        assert_eq!(open.label, "Details");
        assert_eq!(open.a11y_label, "Details, open");
        assert_eq!(open.fold_open, Some(true));
        assert!(failure
            .visible_report()
            .is_some_and(|report| report.contains("response could not be decoded")));

        assert_eq!(
            failure.action(SearchFailureAction::CopyReport).fold_open,
            None
        );
    }
}

#[cfg(test)]
#[test]
fn adr_0162_copied_search_report_keeps_the_complete_english_text() {
    let mut failure = SearchFailureDisplay::new(
        &CommandError::Query("connection refused".into()),
        "https://index.test",
        SystemTime::UNIX_EPOCH,
    );
    let expected = concat!(
        "[1970-01-01 00:00:00 UTC] App could not get search results from Music Index.\n",
        "Your local library remains available.\n",
        "Check your connection and the node address in Settings, then run the search again.\n",
        "Resolved index base: https://index.test/\n\n",
        "Technical details\n",
        "query refresh failed: connection refused",
    );
    failure.activate(SearchFailureAction::ToggleDetails);
    assert_eq!(failure.visible_report(), Some(expected));
    assert_eq!(
        failure.activate(SearchFailureAction::CopyReport).as_deref(),
        Some(expected)
    );

    let mut failure = SearchFailureDisplay::with_summary(
        "Localized summary".into(),
        "English summary",
        &CommandError::Query("connection refused".into()),
        "https://index.test",
        SystemTime::UNIX_EPOCH,
    );
    failure.activate(SearchFailureAction::ToggleDetails);
    assert!(failure
        .visible_report()
        .unwrap()
        .contains("Localized summary"));
    assert_eq!(
        failure.activate(SearchFailureAction::CopyReport).as_deref(),
        Some(concat!(
            "[1970-01-01 00:00:00 UTC] English summary\n",
            "Resolved index base: https://index.test/\n\n",
            "Technical details\n",
            "query refresh failed: connection refused",
        ))
    );
}
