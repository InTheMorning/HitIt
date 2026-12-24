//! Typed startup admission and one safe report formatter (ADR 0066).

use std::fmt::Write as _;
use std::time::SystemTime;

use crate::db::startup::DbStage;
use crate::localization::{label, message};
use crate::startup::{CoreCheckOutcome, IssueSeverity, StartupIssue, StartupStage};

pub(crate) mod capabilities;
pub(crate) mod converter;
pub(crate) mod correction;
pub(crate) mod database;
pub(crate) mod session;

/// Project residual normal-startup notices (ADR 0066).
/// Optional configuration issues already have a persistent capability report.
#[must_use]
pub(crate) fn normal_startup_status(notices: &[StartupIssue]) -> String {
    notices
        .iter()
        .filter(|issue| {
            !(issue.stage == StartupStage::ConfigField && issue.severity == IssueSeverity::Notice)
        })
        .map(|issue| issue.cause.as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartupAction {
    CopyReport,
    CheckAgain,
    OpenApp,
    Quit,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StartupAvailability {
    /// The required form values need correction (ADR 0120 Decision 8).
    LooksOff,
    Available,
    Working,
    Unavailable,
}
#[derive(Clone, Debug)]
pub struct StartupActionDisplay {
    pub action: StartupAction,
    pub label: &'static str,
    pub a11y_label: &'static str,
    pub availability: StartupAvailability,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StartupWork {
    Check,
    Open,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum StartupPhase {
    Idle,
    Running(StartupWork),
    Finished {
        work: StartupWork,
        completed_at: SystemTime,
    },
    Mounted,
    Closed,
}

enum StartupCompletion {
    CheckFailed,
    CheckFinished,
    RecoveryKeptOpen,
}

pub struct StartupReportVm {
    pub generation: u64,
    phase: StartupPhase,
    pub worker_available: bool,
    pub(crate) maintenance_busy: bool,
    pub(crate) view: crate::view_models::maintenance::MaintenanceView,
    pub(crate) page: crate::view_models::maintenance::RecoveryPage,
    pub outcome: CoreCheckOutcome,
    pub(crate) session_report: String,
}
impl StartupReportVm {
    pub(crate) fn page_title() -> &'static str {
        label("startup-page-title")
    }

    #[must_use]
    pub fn new(worker_available: bool) -> Self {
        Self {
            generation: 0,
            phase: StartupPhase::Idle,
            worker_available,
            maintenance_busy: false,
            view: crate::view_models::maintenance::MaintenanceView::Report,
            page: crate::view_models::maintenance::RecoveryPage::default(),
            outcome: CoreCheckOutcome::pending(),
            session_report: String::new(),
        }
    }
    pub(crate) fn return_to_recovery(&mut self, report: String) {
        self.generation += 1;
        self.phase = StartupPhase::Idle;
        self.outcome = CoreCheckOutcome::pending();
        self.session_report = report;
    }

    /// Transfer the mounted history into the next session drain (ADR 0075).
    pub(crate) fn drain_report(
        generation: u64,
        previous: &str,
        capabilities: &str,
    ) -> session::SessionReportVm {
        let mut report = session::SessionReportVm::new(generation);
        report.retain_previous(previous);
        report.retain_previous(capabilities);
        report
    }

    /// Transfer recovery history and the new preparation receipt into the mounted session.
    pub(crate) fn take_normal_session_report(
        &mut self,
        session: Option<&mut session::SessionReportVm>,
        generation: u64,
        preparation: &str,
    ) -> String {
        let mut report = std::mem::take(&mut self.session_report);
        if let Some(session) = session {
            session.report = report;
            session.resumed(generation);
            report = std::mem::take(&mut session.report);
        }
        for receipt in self.outcome.preparation_receipts.drain(..) {
            report.push_str(&preparation_report(&receipt));
        }
        if let Some(failure) = self.outcome.preparation_failure.take() {
            report.push_str(&preparation_failure_report(&failure));
        }
        report.push_str(preparation);
        report
    }

    pub fn begin(&mut self, action: StartupAction) -> Option<u64> {
        let work = match action {
            StartupAction::CheckAgain => StartupWork::Check,
            StartupAction::OpenApp => StartupWork::Open,
            _ => return None,
        };
        if self.action(action).availability != StartupAvailability::Available {
            return None;
        }
        self.generation += 1;
        self.phase = StartupPhase::Running(work);
        Some(self.generation)
    }
    #[must_use]
    pub fn accepts(&self, generation: u64) -> bool {
        matches!(self.phase, StartupPhase::Running(_)) && self.generation == generation
    }
    pub fn complete(&mut self, generation: u64, outcome: CoreCheckOutcome) -> bool {
        self.complete_at(generation, outcome, SystemTime::now())
    }
    fn complete_at(
        &mut self,
        generation: u64,
        outcome: CoreCheckOutcome,
        completed_at: SystemTime,
    ) -> bool {
        if !self.accepts(generation) {
            return false;
        }
        let StartupPhase::Running(work) = self.phase else {
            return false;
        };
        self.phase = StartupPhase::Finished { work, completed_at };
        for receipt in &self.outcome.preparation_receipts {
            self.session_report.push_str(&preparation_report(receipt));
        }
        if let Some(failure) = &self.outcome.preparation_failure {
            self.session_report
                .push_str(&preparation_failure_report(failure));
        }
        self.outcome = outcome;
        true
    }
    pub fn mount(&mut self, generation: u64) -> bool {
        if !self.accepts(generation) {
            return false;
        }
        self.phase = StartupPhase::Mounted;
        true
    }
    pub fn close(&mut self) {
        self.phase = StartupPhase::Closed;
        self.generation += 1;
    }
    #[must_use]
    pub fn title(&self) -> &'static str {
        if matches!(self.phase, StartupPhase::Running(_)) {
            label("startup-checking-title")
        } else if self.outcome.can_open() {
            label("startup-ready-title")
        } else {
            label("startup-needs-attention-title")
        }
    }
    #[must_use]
    pub fn summary(&self) -> String {
        if matches!(self.phase, StartupPhase::Running(_)) {
            return label("startup-summary-checking").into();
        }
        self.outcome
            .issues
            .iter()
            .find(|issue| issue.severity == IssueSeverity::Blocked)
            .map_or_else(|| label("startup-summary-passed").into(), issue_summary)
    }
    #[must_use]
    pub fn report(&self) -> String {
        let report = if self.session_report.is_empty() {
            format_report(&self.outcome)
        } else {
            format!("{}\n{}", self.session_report, format_report(&self.outcome))
        };
        match self.feedback_report() {
            Some(feedback) => format!("{feedback}\n\n{report}"),
            None => report,
        }
    }
    fn completion(&self, work: StartupWork) -> StartupCompletion {
        match work {
            StartupWork::Check
                if self
                    .outcome
                    .issues
                    .iter()
                    .any(|issue| issue.stage == StartupStage::Worker) =>
            {
                StartupCompletion::CheckFailed
            }
            StartupWork::Check => StartupCompletion::CheckFinished,
            StartupWork::Open => StartupCompletion::RecoveryKeptOpen,
        }
    }

    fn feedback_report(&self) -> Option<String> {
        let generation = self.generation;
        match self.phase {
            StartupPhase::Running(StartupWork::Check) => Some(format!(
                "App is checking startup requirements (check {generation})."
            )),
            StartupPhase::Running(StartupWork::Open) => {
                Some(format!("App is preparing to open (request {generation})."))
            }
            StartupPhase::Finished { work, completed_at } => {
                let subject = match self.completion(work) {
                    StartupCompletion::CheckFailed => "App could not complete check",
                    StartupCompletion::CheckFinished => "App finished check",
                    StartupCompletion::RecoveryKeptOpen => {
                        "App kept recovery open after open request"
                    }
                };
                let timestamp = feedback_timestamp(completed_at);
                Some(format!("{subject} {generation} at {timestamp}."))
            }
            StartupPhase::Idle | StartupPhase::Mounted | StartupPhase::Closed => None,
        }
    }

    /// Show when the app does a startup check or tries to open.
    #[must_use]
    pub fn feedback(&self) -> Option<String> {
        let request = self.generation.to_string();
        match self.phase {
            StartupPhase::Running(StartupWork::Check) => Some(message(
                "startup-feedback-checking",
                &[("request", request.into())],
            )),
            StartupPhase::Running(StartupWork::Open) => Some(message(
                "startup-feedback-opening",
                &[("request", request.into())],
            )),
            StartupPhase::Finished { work, completed_at } => {
                let values = [
                    ("request", request.into()),
                    ("time", feedback_timestamp(completed_at).into()),
                ];
                Some(match self.completion(work) {
                    StartupCompletion::CheckFailed => {
                        message("startup-feedback-check-failed", &values)
                    }
                    StartupCompletion::CheckFinished => {
                        message("startup-feedback-check-finished", &values)
                    }
                    StartupCompletion::RecoveryKeptOpen => {
                        message("startup-feedback-recovery-kept-open", &values)
                    }
                })
            }
            StartupPhase::Idle | StartupPhase::Mounted | StartupPhase::Closed => None,
        }
    }
    #[must_use]
    pub fn action(&self, action: StartupAction) -> StartupActionDisplay {
        let (label, a11y_label) = match action {
            StartupAction::CopyReport => (
                label("startup-copy-report"),
                label("startup-copy-report-accessible"),
            ),
            StartupAction::CheckAgain
                if self.phase == StartupPhase::Running(StartupWork::Check) =>
            {
                (
                    label("startup-checking"),
                    label("startup-checking-accessible"),
                )
            }
            StartupAction::CheckAgain => (
                label("startup-check-again"),
                label("startup-check-again-accessible"),
            ),
            StartupAction::OpenApp if self.phase == StartupPhase::Running(StartupWork::Open) => (
                label("startup-opening"),
                label("startup-opening-accessible"),
            ),
            StartupAction::OpenApp => (
                label("startup-open-app"),
                label("startup-open-app-accessible"),
            ),
            StartupAction::Quit => (label("startup-quit"), label("startup-quit-accessible")),
        };
        let availability = if matches!(self.phase, StartupPhase::Closed | StartupPhase::Mounted) {
            StartupAvailability::Unavailable
        } else if matches!(action, StartupAction::CheckAgain | StartupAction::OpenApp) {
            if let StartupPhase::Running(work) = self.phase {
                if matches!(
                    (action, work),
                    (StartupAction::CheckAgain, StartupWork::Check)
                        | (StartupAction::OpenApp, StartupWork::Open)
                ) {
                    StartupAvailability::Working
                } else {
                    StartupAvailability::Unavailable
                }
            } else if !self.worker_available
                || self.maintenance_busy
                || (action == StartupAction::OpenApp && !self.outcome.can_open())
            {
                StartupAvailability::Unavailable
            } else {
                StartupAvailability::Available
            }
        } else {
            StartupAvailability::Available
        };
        StartupActionDisplay {
            action,
            label,
            a11y_label,
            availability,
        }
    }
}

#[must_use]
pub fn format_report(outcome: &CoreCheckOutcome) -> String {
    let timestamp: chrono::DateTime<chrono::Utc> = outcome.observed_at.into();
    let mut text = format!(
        "[{}] App recorded this startup report.\n",
        timestamp.format("%Y-%m-%d %H:%M:%S UTC")
    );
    for receipt in &outcome.preparation_receipts {
        text.push_str(&preparation_report(receipt));
    }
    if let Some(failure) = &outcome.preparation_failure {
        text.push_str(&preparation_failure_report(failure));
    }
    for observation in &outcome.observations {
        let timestamp: chrono::DateTime<chrono::Utc> = observation.observed_at.into();
        let _ = write!(
            text,
            "\n[{}] {}\nLocation: {}\n",
            timestamp.format("%Y-%m-%d %H:%M:%S UTC"),
            observation.description,
            observation.resource.display()
        );
    }
    for issue in &outcome.issues {
        let timestamp: chrono::DateTime<chrono::Utc> = issue.observed_at.into();
        let resource = issue.resource.as_ref().map_or_else(
            || "Location could not be determined.".into(),
            |path| format!("Location: {}", path.display()),
        );
        let consequence = match issue.severity {
            IssueSeverity::Blocked => "App has not opened normal library or show operations.",
            IssueSeverity::NeedsPreparation => {
                "App needs explicit preparation before it can use this resource."
            }
            IssueSeverity::Notice => {
                "This issue affects its related optional operation; core checks remain independent."
            }
        };
        let _ = write!(
            text,
            "\n[{}] {}\n{}\n{}\n{}\nNext: {}\n",
            timestamp.format("%Y-%m-%d %H:%M:%S UTC"),
            subject_report(issue.stage),
            resource,
            issue.cause,
            consequence,
            issue.next_action
        );
    }
    if outcome.can_open() {
        text.push_str("\nCore checks permit Open app. App will revalidate before starting normal operations.\n");
    }
    text
}

/// Format recorded preparation facts for startup and CLI consumers (ADR 0075).
pub(crate) fn preparation_report(receipt: &crate::db::startup::PreparationReceipt) -> String {
    use crate::db::startup::PreparationState;
    let time = |recorded: std::time::SystemTime| {
        let utc: chrono::DateTime<chrono::Utc> = recorded.into();
        utc.format("%Y-%m-%d %H:%M:%S UTC").to_string()
    };
    let state = match receipt.state {
        PreparationState::Unchanged => "App verified the current database. No upgrade backup was needed.",
        PreparationState::Created => "App created and verified the current database.",
        PreparationState::Upgraded => "App upgraded the database and verified current readiness after reopening.",
        PreparationState::Stopped => "App stopped database preparation. Retain all completed artifacts.",
        PreparationState::RollbackVerified => "App verified rollback against the original schema, ledger, and records. Recovery remains open.",
        PreparationState::RollbackUnverified => "App could not verify rollback. Recovery remains open. Retain all artifacts.",
        PreparationState::VerificationFailed => "Migration committed, but verification failed. Recovery remains open. No rollback is claimed.",
    };
    let mut report = format!("[{}] App started database preparation.\nDatabase: {}\nTarget schema version: {}\n[{}] {}\n", time(receipt.started_at), receipt.source.display(), receipt.target, time(receipt.finished_at), state);
    for (label, path) in [
        ("Preservation directory", &receipt.preservation),
        ("File-preservation manifest", &receipt.manifest),
        ("Original snapshot candidate", &receipt.snapshot),
    ] {
        if let Some(path) = path {
            let _ = writeln!(report, "{label}: {}", path.display());
        }
    }
    if let Some(recorded) = receipt.preserved_at {
        let _ = writeln!(
            report,
            "[{}] App preserved the guarded database files.",
            time(recorded)
        );
    }
    if let Some(recorded) = receipt.snapshot_verified_at {
        let _ = writeln!(
            report,
            "[{}] App verified the original SQLite snapshot.",
            time(recorded)
        );
    }
    report
}

pub(crate) fn preparation_failure_report(error: &crate::db::startup::PreparationError) -> String {
    let mut report = preparation_report(&error.receipt);
    let _ = writeln!(
        report,
        "Failed operation: {}. Result: {:?}.",
        error.failure.operation, error.failure.kind
    );
    for path in &error.failure.remaining {
        let _ = writeln!(report, "Retained artifact: {}", path.display());
    }
    report
}

fn subject_report(stage: StartupStage) -> &'static str {
    match stage {
        StartupStage::ConfigPath => "App could not locate its configuration",
        StartupStage::ConfigRead => "App tried to read the configuration document",
        StartupStage::ConfigField => "App checked a configuration setting",
        StartupStage::MusicInspect => "App inspected the music directory",
        StartupStage::MusicList => "App tried to list the music directory",
        StartupStage::MusicCreateProbe => "App tried to create a music-storage probe",
        StartupStage::MusicWriteProbe => "App tried to write the music-storage probe",
        StartupStage::MusicReadProbe => "App tried to read back the music-storage probe",
        StartupStage::MusicRemoveProbe => "App tried to remove the music-storage probe",
        StartupStage::MusicSetup => "App checked first-run music setup",
        StartupStage::Artists => "App tried to prepare the music download directory",
        StartupStage::Database(DbStage::Inspect) => "App inspected the SQLite database path",
        StartupStage::Database(DbStage::Open) => "App tried to open the SQLite database",
        StartupStage::Database(DbStage::Configure) => {
            "App tried to configure the SQLite connection"
        }
        StartupStage::Database(DbStage::Schema) => "App checked the SQLite schema",
        StartupStage::Database(DbStage::Read) => "App tried to read the SQLite database",
        StartupStage::Database(DbStage::WriteProbe) => "App tested writing to the SQLite database",
        StartupStage::Database(DbStage::Rollback) => "App tried to roll back the SQLite probe",
        StartupStage::Database(DbStage::Initialize) => "App tried to prepare SQLite tables",
        StartupStage::Database(DbStage::Migrate) => "App tried to upgrade the SQLite schema",
        StartupStage::Worker => "App could not run the startup worker",
        StartupStage::Window => "App could not open the desktop window",
        StartupStage::Activation => "App could not activate the existing desktop window",
    }
}

fn feedback_timestamp(completed_at: SystemTime) -> String {
    let timestamp: chrono::DateTime<chrono::Utc> = completed_at.into();
    timestamp.format("%Y-%m-%d %H:%M:%S UTC").to_string()
}

fn issue_summary(issue: &StartupIssue) -> String {
    let values = [
        ("cause", issue.cause.as_str().into()),
        ("next_action", issue.next_action.into()),
    ];
    match issue.stage {
        StartupStage::ConfigPath => message("startup-summary-config-path", &values),
        StartupStage::ConfigRead => message("startup-summary-config-read", &values),
        StartupStage::ConfigField => message("startup-summary-config-field", &values),
        StartupStage::MusicInspect => message("startup-summary-music-inspect", &values),
        StartupStage::MusicList => message("startup-summary-music-list", &values),
        StartupStage::MusicCreateProbe => message("startup-summary-music-create-probe", &values),
        StartupStage::MusicWriteProbe => message("startup-summary-music-write-probe", &values),
        StartupStage::MusicReadProbe => message("startup-summary-music-read-probe", &values),
        StartupStage::MusicRemoveProbe => message("startup-summary-music-remove-probe", &values),
        StartupStage::MusicSetup => message("startup-summary-music-setup", &values),
        StartupStage::Artists => message("startup-summary-artists", &values),
        StartupStage::Database(DbStage::Inspect) => {
            message("startup-summary-database-inspect", &values)
        }
        StartupStage::Database(DbStage::Open) => message("startup-summary-database-open", &values),
        StartupStage::Database(DbStage::Configure) => {
            message("startup-summary-database-configure", &values)
        }
        StartupStage::Database(DbStage::Schema) => {
            message("startup-summary-database-schema", &values)
        }
        StartupStage::Database(DbStage::Read) => message("startup-summary-database-read", &values),
        StartupStage::Database(DbStage::WriteProbe) => {
            message("startup-summary-database-write-probe", &values)
        }
        StartupStage::Database(DbStage::Rollback) => {
            message("startup-summary-database-rollback", &values)
        }
        StartupStage::Database(DbStage::Initialize) => {
            message("startup-summary-database-initialize", &values)
        }
        StartupStage::Database(DbStage::Migrate) => {
            message("startup-summary-database-migrate", &values)
        }
        StartupStage::Worker => message("startup-summary-worker", &values),
        StartupStage::Window => message("startup-summary-window", &values),
        StartupStage::Activation => message("startup-summary-activation", &values),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startup::StartupIssue;
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn adr_0162_startup_feedback_has_complete_english_text() {
        let finished = |work| StartupPhase::Finished {
            work,
            completed_at: UNIX_EPOCH,
        };
        let mut vm = StartupReportVm::new(true);
        for (phase, worker_failed, expected) in [
            (
                StartupPhase::Running(StartupWork::Check),
                false,
                "App is checking startup requirements (check {request}).",
            ),
            (
                StartupPhase::Running(StartupWork::Open),
                false,
                "App is preparing to open (request {request}).",
            ),
            (
                finished(StartupWork::Check),
                true,
                "App could not complete check {request} at 1970-01-01 00:00:00 UTC.",
            ),
            (
                finished(StartupWork::Check),
                false,
                "App finished check {request} at 1970-01-01 00:00:00 UTC.",
            ),
            (
                finished(StartupWork::Open),
                false,
                "App kept recovery open after open request {request} at 1970-01-01 00:00:00 UTC.",
            ),
        ] {
            vm.phase = phase;
            vm.outcome = if worker_failed {
                CoreCheckOutcome::blocked(StartupIssue::new(
                    StartupStage::Worker,
                    None,
                    "The worker stopped.",
                    "Copy the report.",
                ))
            } else {
                CoreCheckOutcome::pending()
            };
            for request in [1, 2, 1_234] {
                vm.generation = request;
                let expected = expected.replace("{request}", &request.to_string());
                assert_eq!(vm.feedback().as_deref(), Some(expected.as_str()));
                assert_eq!(vm.feedback_report().as_deref(), Some(expected.as_str()));
            }
        }
    }

    #[test]
    fn adr_0162_recovery_summary_keeps_the_stage_cause_and_next_action() {
        let mut vm = StartupReportVm::new(true);
        for stage in [
            StartupStage::ConfigPath,
            StartupStage::ConfigRead,
            StartupStage::ConfigField,
            StartupStage::MusicInspect,
            StartupStage::MusicList,
            StartupStage::MusicCreateProbe,
            StartupStage::MusicWriteProbe,
            StartupStage::MusicReadProbe,
            StartupStage::MusicRemoveProbe,
            StartupStage::MusicSetup,
            StartupStage::Artists,
            StartupStage::Database(DbStage::Inspect),
            StartupStage::Database(DbStage::Open),
            StartupStage::Database(DbStage::Configure),
            StartupStage::Database(DbStage::Schema),
            StartupStage::Database(DbStage::Read),
            StartupStage::Database(DbStage::WriteProbe),
            StartupStage::Database(DbStage::Rollback),
            StartupStage::Database(DbStage::Initialize),
            StartupStage::Database(DbStage::Migrate),
            StartupStage::Worker,
            StartupStage::Window,
            StartupStage::Activation,
        ] {
            vm.outcome = CoreCheckOutcome::blocked(StartupIssue::new(
                stage,
                None,
                "The check failed.",
                "Check the path.",
            ));
            assert_eq!(
                vm.summary(),
                format!(
                    "{}: The check failed. Check the path.",
                    subject_report(stage)
                ),
            );
        }
    }

    #[test]
    fn adr_0162_startup_report_keeps_its_english_bytes() {
        let mut vm = StartupReportVm::new(true);
        let mut issue = StartupIssue::io(
            StartupStage::MusicInspect,
            std::path::Path::new("/fixture/music"),
            &std::io::ErrorKind::NotFound.into(),
        );
        issue.observed_at = UNIX_EPOCH;
        let generation = vm.begin(StartupAction::CheckAgain).unwrap();
        assert!(vm.complete_at(generation, CoreCheckOutcome::blocked(issue), UNIX_EPOCH));
        assert_eq!(
            vm.summary(),
            concat!(
                "App inspected the music directory: The configured location does not exist. ",
                "Check the path, mounted storage and permissions, then choose Check again.",
            )
        );
        assert_eq!(
            vm.report(),
            concat!(
                "App finished check 1 at 1970-01-01 00:00:00 UTC.\n\n",
                "[1970-01-01 00:00:00 UTC] App recorded this startup report.\n",
                "\n[1970-01-01 00:00:00 UTC] App inspected the music directory\n",
                "Location: /fixture/music\n",
                "The configured location does not exist.\n",
                "App has not opened normal library or show operations.\n",
                "Next: Check the path, mounted storage and permissions, then choose Check again.\n",
            )
        );
    }

    #[test]
    fn adr_0075_migration_receipts_keep_actual_times_and_survive_later_checks() {
        use crate::db::maintenance::{Failure, FailureKind};
        use crate::db::startup::{
            DbCheckError, DbStage, PreparationError, PreparationReceipt, PreparationState,
        };
        let receipt = PreparationReceipt {
            source: "/fixture/library.sqlite".into(),
            target: 12,
            started_at: SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(10),
            finished_at: SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(20),
            preserved_at: Some(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(11)),
            snapshot_verified_at: Some(SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(12)),
            preservation: Some("/fixture/preserved".into()),
            manifest: Some("/fixture/preserved/manifest.json".into()),
            snapshot: Some("/fixture/preserved/snapshot.sqlite".into()),
            state: PreparationState::VerificationFailed,
        };
        let mut outcome = CoreCheckOutcome::pending();
        outcome.preparation_failure = Some(Box::new(PreparationError {
            check: DbCheckError {
                stage: DbStage::Migrate,
                reason: "Recorded fixture failure",
            },
            receipt: Box::new(receipt),
            failure: Failure {
                operation: "Verify reopened database readiness",
                kind: FailureKind::Validation,
                remaining: vec!["/fixture/extra-evidence".into()],
            },
        }));
        let mut vm = StartupReportVm::new(true);
        let generation = vm.begin(StartupAction::CheckAgain).unwrap();
        assert!(vm.complete(generation, outcome));
        let generation = vm.begin(StartupAction::CheckAgain).unwrap();
        assert!(vm.complete(generation, CoreCheckOutcome::pending()));
        let report = vm.report();
        for expected in [
            "1970-01-01 00:00:10 UTC",
            "1970-01-01 00:00:11 UTC",
            "1970-01-01 00:00:12 UTC",
            "1970-01-01 00:00:20 UTC",
            "/fixture/preserved/snapshot.sqlite",
            "/fixture/preserved/manifest.json",
            "/fixture/extra-evidence",
            "No rollback is claimed",
        ] {
            assert!(
                report.contains(expected),
                "missing retained receipt evidence {expected}"
            );
        }
    }

    #[test]
    fn adr_0075_migration_receipt_survives_repeated_drain_and_resume_once() {
        use crate::db::startup::{PreparationReceipt, PreparationState};
        let mut receipt = PreparationReceipt {
            source: "/fixture/library.sqlite".into(),
            target: 12,
            started_at: UNIX_EPOCH + Duration::from_secs(10),
            finished_at: UNIX_EPOCH + Duration::from_secs(20),
            preserved_at: Some(UNIX_EPOCH + Duration::from_secs(11)),
            snapshot_verified_at: Some(UNIX_EPOCH + Duration::from_secs(12)),
            preservation: Some("/fixture/preserved".into()),
            manifest: Some("/fixture/preserved/manifest.json".into()),
            snapshot: Some("/fixture/preserved/snapshot.sqlite".into()),
            state: PreparationState::Upgraded,
        };
        let original = preparation_report(&receipt);
        let mut recovery = StartupReportVm::new(true);
        let mut mounted = recovery.take_normal_session_report(None, 1, &original);
        for generation in 1..=3 {
            let capabilities = format!("Capability report for session {generation}");
            let mut drain = StartupReportVm::drain_report(generation, &mounted, &capabilities);
            drain.released();
            recovery.return_to_recovery(drain.report.clone());
            let check = recovery.begin(StartupAction::CheckAgain).unwrap();
            assert!(recovery.complete(check, CoreCheckOutcome::pending()));
            assert_eq!(recovery.report().matches(&original).count(), 1);
            receipt.state = PreparationState::Unchanged;
            receipt.preservation = None;
            receipt.manifest = None;
            receipt.snapshot = None;
            receipt.preserved_at = None;
            receipt.snapshot_verified_at = None;
            receipt.started_at = UNIX_EPOCH + Duration::from_secs(100 + generation);
            receipt.finished_at = receipt.started_at;
            mounted = recovery.take_normal_session_report(
                Some(&mut drain),
                generation + 1,
                &preparation_report(&receipt),
            );
            assert!(recovery.session_report.is_empty());
            assert!(drain.report.is_empty());
            assert_eq!(mounted.matches(&original).count(), 1);
            assert_eq!(
                mounted.matches("App started ending this session").count(),
                usize::try_from(generation).unwrap()
            );
            assert_eq!(
                mounted.matches("App opened fresh session").count(),
                usize::try_from(generation).unwrap()
            );
            for prior in 1..=generation {
                assert_eq!(
                    mounted
                        .matches(&format!("Capability report for session {prior}"))
                        .count(),
                    1
                );
            }
        }
    }

    #[test]
    fn adr_0066_recovery_retains_session_report_and_rejects_old_mounts() {
        let mut vm = StartupReportVm::new(true);
        let old = vm.begin(StartupAction::CheckAgain).unwrap();
        assert!(vm.mount(old));
        let retained = "[2026-09-11 12:00:00 UTC] App closed session 1 resources.";
        vm.return_to_recovery(retained.into());
        assert!(!vm.mount(old));
        let current = vm.begin(StartupAction::CheckAgain).unwrap();
        let failure = CoreCheckOutcome::blocked(StartupIssue::new(
            StartupStage::MusicInspect,
            None,
            "Music storage is unavailable.",
            "Mount storage and check again.",
        ));
        assert!(vm.complete(current, failure));
        assert!(vm.report().contains(retained));
        assert!(vm.report().contains("Music storage is unavailable"));
        assert_eq!(
            vm.action(StartupAction::OpenApp).availability,
            StartupAvailability::Unavailable
        );
        assert!(!vm.mount(old));
    }

    #[test]
    fn adr_0066_identical_rechecks_keep_distinct_visible_completions() {
        let finished = UNIX_EPOCH + Duration::from_secs(1_000);
        let failed_check = || {
            let mut issue = StartupIssue::new(
                StartupStage::MusicInspect,
                Some(std::path::Path::new("/fixture/music")),
                "The music path is a file, not a directory.",
                "Correct the music folder and choose Check again.",
            );
            issue.observed_at = finished;
            CoreCheckOutcome::blocked(issue)
        };
        let mut vm = StartupReportVm::new(true);
        assert_eq!(vm.feedback(), None);
        let first = vm.begin(StartupAction::CheckAgain).unwrap();
        let button = vm.action(StartupAction::CheckAgain);
        assert_eq!(button.label, "Checking…");
        assert_eq!(button.availability, StartupAvailability::Working);
        assert_eq!(button.a11y_label, "App is checking startup requirements");
        assert_eq!(
            vm.action(StartupAction::OpenApp).availability,
            StartupAvailability::Unavailable
        );
        assert!(vm.begin(StartupAction::CheckAgain).is_none());
        assert!(vm.feedback().unwrap().contains("check 1"));
        assert!(vm.complete_at(first, failed_check(), finished));
        let first_feedback = vm.feedback().unwrap();
        assert_eq!(
            first_feedback,
            "App finished check 1 at 1970-01-01 00:16:40 UTC."
        );
        assert_eq!(vm.action(StartupAction::CheckAgain).label, "Check again");
        vm.view = crate::view_models::maintenance::MaintenanceView::Instructions;
        assert_eq!(vm.feedback().unwrap(), first_feedback);
        assert!(vm.report().starts_with(&first_feedback));

        // Identical failures in the same clock second must still acknowledge
        // each accepted click. Rendering/disclosure cannot change the receipt.
        let second = vm.begin(StartupAction::CheckAgain).unwrap();
        let running = vm.feedback().unwrap();
        assert!(!vm.complete_at(first, failed_check(), finished));
        assert_eq!(vm.feedback().unwrap(), running);
        assert!(vm.complete_at(second, failed_check(), finished));
        let second_feedback = vm.feedback().unwrap();
        assert_eq!(
            second_feedback,
            "App finished check 2 at 1970-01-01 00:16:40 UTC."
        );
        assert_ne!(first_feedback, second_feedback);
        assert_eq!(vm.feedback().unwrap(), second_feedback);
        assert!(vm.report().starts_with(&second_feedback));
        assert!(!vm.complete_at(first, failed_check(), finished));
        assert_eq!(vm.feedback().unwrap(), second_feedback);
        vm.close();
        assert_eq!(vm.feedback(), None);
        assert!(!vm.complete_at(second, failed_check(), finished));
    }

    #[test]
    fn adr_0066_worker_failure_does_not_claim_a_completed_check() {
        let mut vm = StartupReportVm::new(true);
        let generation = vm.begin(StartupAction::CheckAgain).unwrap();
        let outcome = CoreCheckOutcome::blocked(StartupIssue::new(
            StartupStage::Worker,
            None,
            "App could not run the startup worker.",
            "Copy this report and quit.",
        ));
        assert!(vm.complete_at(generation, outcome, UNIX_EPOCH));
        assert_eq!(
            vm.feedback().unwrap(),
            "App could not complete check 1 at 1970-01-01 00:00:00 UTC."
        );
        assert!(!vm.report().contains("App finished check"));
    }

    #[test]
    fn adr_0066_endpoint_credentials_are_removed_before_debug_or_reporting() {
        let issue = StartupIssue::new(StartupStage::ConfigField, None,
            "Publisher https://operator:private-password@relay.example/path?token=private-token failed.", "Check the publisher settings.");
        let outcome = CoreCheckOutcome::blocked(issue);
        for text in [format_report(&outcome), format!("{outcome:?}")] {
            for secret in ["operator", "private-password", "private-token"] {
                assert!(!text.contains(secret));
            }
            assert!(text.contains("https://relay.example/path"));
        }
    }

    #[test]
    fn adr_0066_stale_closed_and_repeated_results_cannot_mount() {
        let mut vm = StartupReportVm::new(true);
        let generation = vm.begin(StartupAction::CheckAgain).unwrap();
        assert!(vm.begin(StartupAction::CheckAgain).is_none());
        assert!(vm.begin(StartupAction::OpenApp).is_none());
        assert!(!vm.mount(generation + 1));
        assert!(vm.mount(generation));
        assert!(!vm.mount(generation));
        let mut vm = StartupReportVm::new(true);
        let generation = vm.begin(StartupAction::CheckAgain).unwrap();
        vm.close();
        assert!(!vm.mount(generation));
        assert!(!vm.accepts(generation));
    }

    #[test]
    fn adr_0066_worker_failure_leaves_copy_and_quit_available() {
        let vm = StartupReportVm::new(false);
        for action in [StartupAction::CopyReport, StartupAction::Quit] {
            assert_eq!(
                vm.action(action).availability,
                StartupAvailability::Available
            );
        }
        for action in [StartupAction::CheckAgain, StartupAction::OpenApp] {
            assert_eq!(
                vm.action(action).availability,
                StartupAvailability::Unavailable
            );
        }
    }

    #[test]
    fn adr_0066_report_uses_recorded_utc_and_keeps_full_path_and_action() {
        let mut issue = StartupIssue::new(
            StartupStage::MusicInspect,
            Some(std::path::Path::new("/fixture/a very long path/music")),
            "The configured location does not exist.",
            "Mount the storage and choose Check again.",
        );
        issue.observed_at = UNIX_EPOCH + Duration::from_secs(1_000);
        let report = format_report(&CoreCheckOutcome::blocked(issue));
        assert!(report.contains("1970-01-01 00:16:40 UTC"));
        assert!(report.contains("/fixture/a very long path/music"));
        assert!(report.contains("App has not opened normal library or show operations."));
        assert!(report.contains("Next: Mount the storage and choose Check again."));
        let unresolved = CoreCheckOutcome::blocked(StartupIssue::new(
            StartupStage::ConfigPath,
            None,
            "App could not resolve its configuration path.",
            "Correct the environment and relaunch.",
        ));
        assert!(format_report(&unresolved).contains("Location could not be determined."));
    }

    #[test]
    fn adr_0066_parse_report_omits_source_excerpts_and_debug_bytes() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        std::fs::write(&path, "musicindex_endpoint = \"https://secret-user:secret-pass@host\"\ninvalid = [\n# secret-token-canary").unwrap();
        let mut backend = crate::startup::StartupBackend::new(Some(path));
        let crate::startup::CoreResult::Checked(outcome) =
            backend.execute(crate::startup::CheckIntent::Check)
        else {
            panic!("expected failed parse");
        };
        let report = format_report(&outcome);
        assert!(report.contains("line"));
        assert!(report.contains("column"));
        for secret in ["secret-user", "secret-pass", "secret-token-canary"] {
            assert!(!report.contains(secret));
            assert!(!format!("{outcome:?}").contains(secret));
        }
    }
}
