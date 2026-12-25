//! Background-tool reports and retries (ADR 0066), with a full tool page (ADR 0074).

use std::fmt::Write as _;
use std::time::SystemTime;

use super::StartupAvailability;
pub(crate) use crate::application::capability::configuration_dependency;
pub(crate) use crate::application::capability::CapabilityAction;
use crate::application::capability::{
    CapabilityFailure, CapabilityObservation, CapabilitySnapshot, Dependency,
};
use crate::application::capability_recovery::{RecoveryAction, RecoveryIntent, RecoveryIntents};
use crate::application::conversion_recovery::FailureClass;
use crate::localization::{label, message};
use crate::view_models::inbox::InboxSetupItem;
use crate::view_models::show::show_card_for_dependency;

#[derive(Clone, Debug)]
pub struct CapabilityActionDisplay {
    pub action: CapabilityAction,
    pub label: &'static str,
    pub a11y_label: String,
    pub availability: StartupAvailability,
}

impl CapabilityAction {
    /// Whether the command writes stored data. Only "Run original action"
    /// (and its other `run_label` labels) does. The renderer maps the result
    /// to a role through `ControlStyle::by_result` (musicindex ADR 0042
    /// R-ACT-4).
    #[must_use]
    pub const fn changes_stored_data(self) -> bool {
        matches!(self, Self::Retry(_))
    }
}

pub struct CapabilityRowDisplay {
    pub label: String,
    pub help: Option<String>,
    pub actions: Vec<CapabilityActionDisplay>,
}

#[derive(Clone, Debug)]
pub struct CapabilityReportVm {
    pub(crate) pending: RecoveryIntents,
    pub(crate) queued: std::collections::VecDeque<Dependency>,
    pub(crate) check_message: Option<String>,
    pub(crate) repair_blocked: Vec<Dependency>,
    pub observations: CapabilitySnapshot,
    pub worker_available: bool,
    generation: u64,
    running: Option<(Dependency, u64)>,
    last_check: Option<(Dependency, u64, SystemTime)>,
}

impl CapabilityReportVm {
    /// Display-ready fixture for shared-report geometry tests (ADR 0066).
    #[cfg(test)]
    pub(crate) fn setup_failures_fixture() -> Self {
        let observations = [
            Dependency::MusicIndex,
            Dependency::Playback,
            Dependency::Converter,
        ]
        .map(|dependency| {
            (
                dependency,
                CapabilityObservation::new(dependency, Some(CapabilityFailure::Preparation)),
            )
        })
        .into_iter()
        .collect();
        Self::new(observations, true)
    }

    pub(crate) fn running_dependency(&self) -> Option<Dependency> {
        self.running.map(|(dependency, _)| dependency)
    }

    pub(crate) fn is_working(&self) -> bool {
        self.running.is_some()
    }

    #[must_use]
    pub fn title() -> &'static str {
        super::super::settings::DiagnosticPage::Background.label()
    }

    const TOOLS: [Dependency; 9] = [
        Dependency::BackgroundRuntime,
        Dependency::ThumbnailMaintenance,
        Dependency::MusicIndex,
        Dependency::Playback,
        Dependency::Publisher,
        Dependency::Producer,
        Dependency::Encoder,
        Dependency::Converter,
        Dependency::Presentation,
    ];

    #[must_use]
    pub fn notice_summary(&self) -> String {
        match (self.issues().count(), self.pending.entries().len()) {
            (0, 0) => String::new(),
            (issues, 0) => message("startup-tools-notice-issues", &[("issues", issues.into())]),
            (0, actions) => message(
                "startup-tools-notice-actions",
                &[("actions", actions.into())],
            ),
            (issues, actions) => message(
                "startup-tools-notice-issues-and-actions",
                &[("issues", issues.into()), ("actions", actions.into())],
            ),
        }
    }

    /// The number of reports: each setup issue and each retained action.
    /// The status bar shows it, and the notice summary counts the same
    /// items (ADR 0101 Decision 7).
    #[must_use]
    pub fn report_count(&self) -> usize {
        self.issues().count() + self.pending.entries().len()
    }

    #[must_use]
    pub fn new(observations: CapabilitySnapshot, worker_available: bool) -> Self {
        Self {
            pending: RecoveryIntents::default(),
            queued: std::collections::VecDeque::new(),
            check_message: None,
            repair_blocked: Vec::new(),
            observations,
            worker_available,
            generation: 0,
            running: None,
            last_check: None,
        }
    }

    pub fn issues(&self) -> impl Iterator<Item = &CapabilityObservation> {
        self.observations
            .values()
            .filter(|observation| observation.failure.is_some())
    }

    /// The Setup items of the Inbox (ADR 0089 Decision 3): each issue whose
    /// dependency a show needs, with its existing repair action (ADR 0066).
    /// An issue that no show card names stays out.
    #[must_use]
    pub(crate) fn show_setup_items(&self) -> Vec<InboxSetupItem> {
        self.issues()
            .filter_map(|issue| {
                let dependency = match issue.dependency {
                    Dependency::Configuration(field) => configuration_dependency(field),
                    dependency => dependency,
                };
                show_card_for_dependency(dependency)?;
                Some(InboxSetupItem {
                    text: observation_text(issue),
                    action: self.action(CapabilityAction::Configure(issue.dependency)),
                })
            })
            .collect()
    }

    #[must_use]
    pub fn rows(&self, expanded: bool) -> Vec<CapabilityRowDisplay> {
        let mut rows: Vec<_> = self
            .issues()
            .map(|issue| {
                if expanded {
                    return self.tool_row(issue.dependency);
                }
                let dependency = canonical_dependency(issue.dependency);
                let mut intents = vec![CapabilityAction::Configure(issue.dependency)];
                if dependency != Dependency::LibraryPaths {
                    intents.push(CapabilityAction::CheckAgain(dependency));
                }
                CapabilityRowDisplay {
                    label: observation_text(issue),
                    help: Some(edit_help(issue.dependency).into()),
                    actions: intents
                        .into_iter()
                        .map(|intent| self.action(intent))
                        .collect(),
                }
            })
            .collect();
        rows.extend(self.pending.entries().iter().map(|entry| {
            CapabilityRowDisplay {
                label: recovery_summary(entry),
                help: if entry.completed() {
                    None
                } else if expanded && !entry.action.requires_check() {
                    Some(run_help(&entry.action))
                } else if expanded {
                    Some(
                        [
                            edit_help(entry.dependency),
                            check_help(entry.dependency),
                            &run_help(&entry.action),
                        ]
                        .join(" "),
                    )
                } else if entry.checked.is_some() || !entry.action.requires_check() {
                    Some(label("startup-tools-review-help").into())
                } else {
                    Some(
                        [
                            edit_help(entry.dependency),
                            label("startup-tools-repair-help"),
                        ]
                        .join(" "),
                    )
                },
                // ADR 0066 task 014: each row of the notice and of Settings has Dismiss.
                actions: if entry.completed() {
                    vec![CapabilityAction::Dismiss(entry.id)]
                } else if expanded && !entry.action.requires_check() {
                    vec![
                        CapabilityAction::Retry(entry.id),
                        CapabilityAction::Dismiss(entry.id),
                    ]
                } else if expanded {
                    vec![
                        CapabilityAction::Repair(entry.id),
                        CapabilityAction::Verify(entry.id),
                        CapabilityAction::Retry(entry.id),
                        CapabilityAction::Dismiss(entry.id),
                    ]
                } else if entry.checked.is_some() || !entry.action.requires_check() {
                    vec![
                        CapabilityAction::Review(entry.id),
                        CapabilityAction::Dismiss(entry.id),
                    ]
                } else {
                    vec![
                        CapabilityAction::Repair(entry.id),
                        CapabilityAction::Dismiss(entry.id),
                    ]
                }
                .into_iter()
                .map(|action| self.action(action))
                .collect(),
            }
        }));
        if expanded {
            rows.extend(
                Self::TOOLS
                    .into_iter()
                    .filter(|dependency| {
                        !self
                            .issues()
                            .any(|issue| canonical_dependency(issue.dependency) == *dependency)
                    })
                    .map(|dependency| self.tool_row(dependency)),
            );
        }
        rows
    }

    fn tool_row(&self, source: Dependency) -> CapabilityRowDisplay {
        let dependency = canonical_dependency(source);
        let mut actions = Vec::new();
        let mut help = String::new();
        if correction_field(source).is_some() || dependency == Dependency::LibraryPaths {
            actions.push(self.action(CapabilityAction::Configure(source)));
            help.push_str(edit_help(source));
            help.push(' ');
        }
        if dependency != Dependency::LibraryPaths {
            actions.push(self.action(CapabilityAction::CheckAgain(dependency)));
        }
        help.push_str(check_help(dependency));
        CapabilityRowDisplay {
            label: dependency_title(source).into(),
            help: Some(help),
            actions,
        }
    }

    #[must_use]
    pub fn action(&self, action: CapabilityAction) -> CapabilityActionDisplay {
        let (label, a11y_label, availability) = match action {
            CapabilityAction::OpenReport => (
                label("startup-tools-open-report"),
                label("startup-tools-open-report-accessible").into(),
                StartupAvailability::Available,
            ),
            CapabilityAction::Configure(dependency) => (
                edit_label(dependency),
                edit_help(dependency).into(),
                StartupAvailability::Available,
            ),
            CapabilityAction::Repair(id)
            | CapabilityAction::Review(id)
            | CapabilityAction::Verify(id)
            | CapabilityAction::Retry(id)
            | CapabilityAction::Dismiss(id) => {
                let entry = self.pending.entries().iter().find(|entry| entry.id == id);
                let label = match action {
                    CapabilityAction::Repair(_) => entry
                        .map_or(label("startup-tools-open-settings"), |entry| {
                            edit_label(entry.dependency)
                        }),
                    CapabilityAction::Review(_) => entry
                        .map_or(label("startup-tools-review"), |entry| {
                            review_label(&entry.action)
                        }),
                    CapabilityAction::Verify(_) => entry
                        .map_or(label("startup-tools-verify"), |entry| {
                            check_label(entry.dependency)
                        }),
                    CapabilityAction::Retry(_) => entry
                        .map_or(label("startup-tools-retry"), |entry| {
                            run_label(&entry.action)
                        }),
                    _ => label("startup-tools-dismiss"),
                };
                let allowed = entry.is_some_and(|entry| {
                    !entry.running
                        && (!entry.completed() || matches!(action, CapabilityAction::Dismiss(_)))
                        && match action {
                            CapabilityAction::Verify(_) => {
                                self.worker_available
                                    && self.running.is_none()
                                    && !self.repair_blocked.contains(&entry.dependency)
                            }
                            CapabilityAction::Retry(_) => {
                                (entry.checked.is_some() || !entry.action.requires_check())
                                    && self.running.is_none()
                            }
                            _ => true,
                        }
                });
                (
                    label,
                    recovery_action_accessible(label, entry),
                    if allowed {
                        StartupAvailability::Available
                    } else {
                        StartupAvailability::Unavailable
                    },
                )
            }
            CapabilityAction::CopyReport => (
                label("search-failure-copy-report"),
                label("startup-tools-copy-report-accessible").into(),
                StartupAvailability::Available,
            ),
            CapabilityAction::CheckAgain(dependency) => {
                let availability = if self.running.is_some_and(|(active, _)| active == dependency) {
                    StartupAvailability::Working
                } else if !self.repair_blocked.contains(&dependency)
                    && dependency != Dependency::LibraryPaths
                    && self.running.is_none()
                    && self.worker_available
                {
                    StartupAvailability::Available
                } else {
                    StartupAvailability::Unavailable
                };
                (
                    if availability == StartupAvailability::Working {
                        label("startup-checking")
                    } else {
                        check_label(dependency)
                    },
                    check_help(dependency).into(),
                    availability,
                )
            }
        };
        CapabilityActionDisplay {
            action,
            label,
            a11y_label,
            availability,
        }
    }

    pub fn begin(&mut self, dependency: Dependency) -> Option<u64> {
        if self
            .action(CapabilityAction::CheckAgain(dependency))
            .availability
            != StartupAvailability::Available
        {
            return None;
        }
        self.pending.checking(dependency);
        self.generation += 1;
        self.running = Some((dependency, self.generation));
        Some(self.generation)
    }

    /// Call before installing a result; a stale completion never installs resources.
    pub fn complete(&mut self, dependency: Dependency, generation: u64) -> bool {
        if self.running != Some((dependency, generation)) {
            return false;
        }
        self.running = None;
        true
    }

    pub fn record_completion(&mut self, dependency: Dependency, generation: u64, at: SystemTime) {
        self.last_check = Some((dependency, generation, at));
    }

    #[must_use]
    pub fn feedback(&self) -> Option<String> {
        let (dependency, generation, at) = self.last_check?;
        let at: chrono::DateTime<chrono::Utc> = at.into();
        Some(message(
            "startup-tools-check-finished",
            &[
                ("request", generation.to_string().into()),
                ("tool", dependency_title(dependency).into()),
                (
                    "time",
                    at.format("%Y-%m-%d %H:%M:%S UTC").to_string().into(),
                ),
            ],
        ))
    }

    fn feedback_report(&self) -> Option<String> {
        let (dependency, generation, at) = self.last_check?;
        let at: chrono::DateTime<chrono::Utc> = at.into();
        Some(format!(
            "App finished check {generation} for {} at {}.",
            dependency_title_report(dependency),
            at.format("%Y-%m-%d %H:%M:%S UTC")
        ))
    }

    #[must_use]
    pub fn report(&self) -> String {
        let mut text = String::from("Background tools\n");
        if let Some(feedback) = self.feedback_report() {
            let _ = writeln!(text, "{feedback}");
        }
        if let Some(message) = &self.check_message {
            let _ = writeln!(text, "{message}");
        }
        for entry in self.pending.entries() {
            let _ = writeln!(text, "\n{}", recovery_summary_report(entry));
        }
        for observation in self.observations.values() {
            let at: chrono::DateTime<chrono::Utc> = observation.observed_at.into();
            let _ = writeln!(
                text,
                "\n[{}] {}",
                at.format("%Y-%m-%d %H:%M:%S UTC"),
                observation_text_report(observation)
            );
            if observation.failure.is_some() {
                let _ = writeln!(
                    text,
                    "{}\nNext: {}",
                    consequence_report(observation.dependency),
                    recovery_report(observation)
                );
            }
            if let Some(path) = &observation.resource {
                let _ = writeln!(text, "Location: {}", path.display());
            }
        }
        if !self.worker_available {
            text.push_str("\nApp cannot run checks because its independent maintenance worker is unavailable. Copy this report, free system resources and relaunch the app.\n");
        }
        text
    }
}

#[must_use]
fn dependency_title(dependency: Dependency) -> &'static str {
    match dependency {
        Dependency::BackgroundRuntime => label("startup-tools-name-background-runtime"),
        Dependency::ThumbnailMaintenance => label("startup-tools-name-thumbnail-maintenance"),
        Dependency::MusicIndex => label("settings-section-music-index"),
        Dependency::Playback => label("startup-tools-name-built-in-playback"),
        Dependency::Publisher => label("startup-tools-name-relay-sender-host"),
        Dependency::Producer => label("startup-tools-name-drop-file-publication"),
        Dependency::Encoder => label("startup-tools-name-stream-encoder"),
        Dependency::Converter => label("settings-field-converter-path"),
        Dependency::Presentation => label("startup-tools-name-presentation-settings"),
        Dependency::LibraryPaths => label("startup-tools-name-local-file-bindings"),
        Dependency::Configuration(field) => field,
    }
}

/// Gives the shown text for an issue.
#[must_use]
pub fn observation_text(observation: &CapabilityObservation) -> String {
    match observation.failure {
        Some(CapabilityFailure::RuntimeStart(kind)) => message(
            "startup-tools-runtime-failed",
            &[("cause", kind.to_string().into())],
        ),
        Some(CapabilityFailure::CacheWorker(kind)) => message(
            "startup-tools-cache-worker-failed",
            &[("cause", kind.to_string().into())],
        ),
        Some(CapabilityFailure::CachePrune(kind)) => message(
            "startup-tools-cache-prune-failed",
            &[("cause", kind.to_string().into())],
        ),
        Some(CapabilityFailure::MaintenanceUnavailable) => {
            label("startup-tools-worker-unavailable").into()
        }
        Some(CapabilityFailure::Configuration(issue)) => message(
            "startup-tools-configuration-failed",
            &[("cause", issue.to_string().into())],
        ),
        Some(CapabilityFailure::Preparation) => message(
            "startup-tools-preparation-failed",
            &[("tool", dependency_title(observation.dependency).into())],
        ),
        Some(CapabilityFailure::PlaybackProgramMissing) => {
            label("startup-tools-mpv-missing").into()
        }
        Some(CapabilityFailure::PathRepair) => label("startup-tools-paths-failed").into(),
        None => String::new(),
    }
}

pub(crate) fn canonical_dependency(dependency: Dependency) -> Dependency {
    match dependency {
        Dependency::Configuration(field) => configuration_dependency(field),
        dependency => dependency,
    }
}

pub(crate) fn correction_field(
    dependency: Dependency,
) -> Option<crate::config::correction::CorrectionField> {
    use crate::config::correction::CorrectionField;
    Some(CorrectionField(match dependency {
        Dependency::Configuration(field) => field,
        Dependency::MusicIndex => "musicindex_endpoint",
        Dependency::Playback => "playback.driver",
        Dependency::Publisher => "broadcast.hosts",
        Dependency::Producer => "broadcast.drop_directory",
        Dependency::Encoder => "broadcast.encoder",
        Dependency::Converter => "flac_path",
        Dependency::Presentation => "ui_scale",
        _ => return None,
    }))
}

fn recovery_action_accessible(label: &str, entry: Option<&RecoveryIntent>) -> String {
    match entry {
        Some(entry) => message(
            "startup-tools-action-accessible",
            &[
                ("action", label.into()),
                ("original", recovery_title(entry).into()),
            ],
        ),
        None => message(
            "startup-tools-action-unavailable-accessible",
            &[("action", label.into())],
        ),
    }
}

fn recovery_title(entry: &RecoveryIntent) -> String {
    use crate::diagnostics::redact_endpoint_details;

    match &entry.action {
        RecoveryAction::Conversion {
            title,
            track_id,
            failure,
            ..
        } => message(
            "startup-tools-retained-conversion",
            &[
                ("failure", failure_title(*failure).into()),
                ("title", title.as_str().into()),
                ("track", track_id.to_string().into()),
            ],
        ),
        RecoveryAction::IndexSearch { query } => message(
            "startup-tools-retained-search",
            &[("query", redact_endpoint_details(query).into())],
        ),
        RecoveryAction::Playback {
            operation,
            track_id,
            ..
        } => {
            let track = track_id.map_or_else(
                || label("startup-tools-original-track-unavailable").into(),
                |id| id.to_string(),
            );
            message(
                "startup-tools-retained-playback",
                &[
                    ("operation", format!("{operation:?}").into()),
                    ("track", track.into()),
                ],
            )
        }
        RecoveryAction::Publisher {
            role,
            operation,
            host,
            event_id,
        } => message(
            "startup-tools-retained-service",
            &[
                ("operation", format!("{operation:?}").into()),
                ("role", format!("{role:?}").into()),
                ("host", recovery_host(host.as_ref()).into()),
                (
                    "event",
                    event_id
                        .as_deref()
                        .unwrap_or_else(|| label("startup-tools-original-event-none"))
                        .into(),
                ),
            ],
        ),
        RecoveryAction::Event {
            operation,
            event_id,
            host,
            target,
            ..
        } => {
            let event = event_id
                .as_deref()
                .unwrap_or_else(|| label("startup-tools-original-event-new"));
            let target = target.as_deref().map_or_else(
                || label("startup-tools-original-target-none").into(),
                redact_endpoint_details,
            );
            message(
                "startup-tools-retained-event",
                &[
                    ("operation", format!("{operation:?}").into()),
                    ("event", event.into()),
                    ("host", recovery_host(host.as_ref()).into()),
                    ("target", target.into()),
                ],
            )
        }
        RecoveryAction::Encoder { operation, target } => {
            let server = target
                .as_ref()
                .and_then(|target| target.default_server_name.as_deref())
                .map_or_else(
                    || label("startup-tools-original-server-selected").into(),
                    redact_endpoint_details,
                );
            message(
                "startup-tools-retained-stream",
                &[
                    ("operation", format!("{operation:?}").into()),
                    ("server", server.into()),
                ],
            )
        }
    }
}

fn failure_title(failure: FailureClass) -> &'static str {
    match failure {
        FailureClass::Download => label("startup-tools-retained-kind-download"),
        FailureClass::Conversion => label("startup-tools-retained-kind-conversion"),
        FailureClass::Storage(_) => label("startup-tools-retained-kind-storage"),
    }
}

fn recovery_host(host: Option<&crate::config::BroadcastHostConfig>) -> String {
    host.map_or_else(
        || label("startup-tools-original-host-unavailable").into(),
        |host| {
            crate::diagnostics::redact_endpoint_details(&message(
                "startup-tools-original-host",
                &[
                    ("name", host.name.as_str().into()),
                    ("instance", host.instance_name.as_str().into()),
                ],
            ))
        },
    )
}

fn recovery_summary(entry: &RecoveryIntent) -> String {
    let at: chrono::DateTime<chrono::Utc> = entry.recorded_at.into();
    let time = at.format("%Y-%m-%d %H:%M:%S UTC").to_string();
    let title = recovery_title(entry);
    match &entry.result {
        Some(result) => message(
            "startup-tools-retained-result",
            &[
                ("time", time.into()),
                ("title", title.into()),
                ("result", result.message().into()),
            ],
        ),
        None if entry.running => message(
            "startup-tools-retained-running",
            &[("time", time.into()), ("title", title.into())],
        ),
        None if entry.checked.is_some() => message(
            "startup-tools-retained-checked",
            &[
                ("time", time.into()),
                ("title", title.into()),
                ("action", run_label(&entry.action).into()),
            ],
        ),
        None => message(
            "startup-tools-retained-waiting",
            &[("time", time.into()), ("title", title.into())],
        ),
    }
}

fn edit_label(dependency: Dependency) -> &'static str {
    match canonical_dependency(dependency) {
        Dependency::MusicIndex => label("startup-tools-edit-node-settings"),
        Dependency::Playback => label("startup-tools-edit-player-settings"),
        Dependency::Publisher => label("startup-tools-edit-relay-sender-settings"),
        Dependency::Producer => label("startup-tools-edit-publication-settings"),
        Dependency::Encoder => label("startup-tools-edit-encoder-settings"),
        Dependency::Converter => label("startup-tools-edit-converter-setting"),
        Dependency::Presentation => label("startup-tools-edit-display-settings"),
        _ => label("startup-tools-open-report-in-settings"),
    }
}

fn edit_help(dependency: Dependency) -> &'static str {
    match canonical_dependency(dependency) {
        Dependency::MusicIndex => label("startup-tools-help-edit-node"),
        Dependency::Playback => label("startup-tools-help-edit-player"),
        Dependency::Publisher => label("startup-tools-help-edit-relay-sender"),
        Dependency::Producer => label("startup-tools-help-edit-publication"),
        Dependency::Encoder => label("startup-tools-help-edit-encoder"),
        Dependency::Converter => label("startup-tools-help-edit-converter"),
        Dependency::Presentation => label("startup-tools-help-edit-display"),
        _ => label("startup-tools-help-edit-report"),
    }
}

fn check_label(dependency: Dependency) -> &'static str {
    match canonical_dependency(dependency) {
        Dependency::MusicIndex => label("startup-tools-check-endpoint"),
        Dependency::Playback => label("startup-tools-check-player"),
        Dependency::Publisher => label("startup-tools-check-relay-sender"),
        Dependency::Producer => label("startup-tools-check-publication-folder"),
        Dependency::Encoder => label("startup-tools-check-encoder"),
        Dependency::Converter => label("startup-tools-check-converter-setting"),
        Dependency::Presentation => label("startup-tools-check-display-settings"),
        _ => label("startup-check-again"),
    }
}

fn check_help(dependency: Dependency) -> &'static str {
    match canonical_dependency(dependency) {
        Dependency::MusicIndex => label("startup-tools-help-check-endpoint"),
        Dependency::Playback => label("startup-tools-help-check-player"),
        Dependency::Publisher => label("startup-tools-help-check-relay-sender"),
        Dependency::Producer => label("startup-tools-help-check-publication"),
        Dependency::Encoder => label("startup-tools-help-check-encoder"),
        Dependency::Converter => label("startup-tools-help-check-converter"),
        Dependency::Presentation => label("startup-tools-help-check-display"),
        Dependency::BackgroundRuntime => label("startup-tools-help-check-runtime"),
        Dependency::ThumbnailMaintenance => label("startup-tools-help-check-thumbnails"),
        _ => label("startup-tools-help-check-report"),
    }
}

fn review_label(action: &RecoveryAction) -> &'static str {
    match action {
        RecoveryAction::Conversion {
            failure: FailureClass::Conversion,
            ..
        } => label("startup-tools-view-conversion-actions"),
        RecoveryAction::Conversion {
            failure: FailureClass::Download,
            ..
        } => label("startup-tools-view-download-actions"),
        RecoveryAction::Conversion { .. } => label("startup-tools-view-storage-actions"),
        RecoveryAction::IndexSearch { .. } => label("startup-tools-view-search-actions"),
        RecoveryAction::Playback { .. } => label("startup-tools-view-playback-actions"),
        RecoveryAction::Publisher { .. } => label("startup-tools-view-service-actions"),
        RecoveryAction::Event { .. } => label("startup-tools-view-event-actions"),
        RecoveryAction::Encoder { .. } => label("startup-tools-view-stream-actions"),
    }
}

fn run_label(action: &RecoveryAction) -> &'static str {
    use crate::application::capability_recovery::{
        PlaybackOperation, PublisherServiceOperation, StreamEncoderOperation,
    };
    use crate::runtime::BroadcastServiceRole;
    use crate::view_models::show::EventControlIntent;
    match action {
        RecoveryAction::Conversion {
            redownload: true, ..
        } => label("startup-tools-redownload-original-track"),
        RecoveryAction::Conversion {
            redownload: false,
            failure: FailureClass::Conversion,
            ..
        } => label("startup-tools-retry-original-conversion"),
        RecoveryAction::Conversion {
            redownload: false, ..
        } => label("startup-tools-retry-original-track"),
        RecoveryAction::IndexSearch { .. } => label("startup-tools-run-search-again"),
        RecoveryAction::Playback { operation, .. } => match operation {
            PlaybackOperation::Start => label("startup-tools-start-selected-show-cue-entry"),
            PlaybackOperation::Stop => label("playlist-player-stop-accessible"),
            PlaybackOperation::Pause => label("startup-tools-pause-original-track"),
            PlaybackOperation::Resume => label("startup-tools-resume-original-track"),
            PlaybackOperation::Next => label("startup-tools-play-next-track"),
            PlaybackOperation::Previous => label("startup-tools-play-previous-track"),
        },
        RecoveryAction::Publisher {
            operation, role, ..
        } => match (operation, role) {
            (PublisherServiceOperation::Start, BroadcastServiceRole::Publisher) => {
                label("startup-tools-start-relay-sender")
            }
            (PublisherServiceOperation::Stop, BroadcastServiceRole::Publisher) => {
                label("startup-tools-stop-relay-sender")
            }
            (PublisherServiceOperation::Reset, BroadcastServiceRole::Publisher) => {
                label("startup-tools-clear-relay-sender-failure")
            }
            (PublisherServiceOperation::Start, BroadcastServiceRole::Producer) => {
                label("startup-tools-start-producer")
            }
            (PublisherServiceOperation::Stop, BroadcastServiceRole::Producer) => {
                label("startup-tools-stop-producer")
            }
            (PublisherServiceOperation::Reset, BroadcastServiceRole::Producer) => {
                label("startup-tools-clear-producer-failure")
            }
        },
        RecoveryAction::Event { operation, .. } => match operation {
            EventControlIntent::Create => label("startup-tools-create-event"),
            EventControlIntent::Replace => label("startup-tools-replace-event"),
            EventControlIntent::Attach => label("startup-tools-attach-event"),
            EventControlIntent::Detach => label("startup-tools-detach-event"),
            EventControlIntent::Check => label("startup-tools-check-event"),
            EventControlIntent::ReadTargets => label("startup-tools-read-event-targets"),
            EventControlIntent::Refresh => label("startup-tools-refresh-event"),
            EventControlIntent::CopyFeedTag => label("show-event-copy-tag"),
            EventControlIntent::AddReserved => label("show-event-add-reserved"),
        },
        RecoveryAction::Encoder { operation, .. } => match operation {
            StreamEncoderOperation::Connect => label("startup-tools-connect-stream"),
            StreamEncoderOperation::Disconnect => label("startup-tools-disconnect-stream"),
        },
    }
}

fn run_help(action: &RecoveryAction) -> String {
    let values = &[("action", run_label(action).into())];
    match action {
        RecoveryAction::Conversion {
            redownload: true, ..
        } if !action.requires_check() => message("startup-tools-run-help-redownload", values),
        RecoveryAction::Conversion {
            redownload: true, ..
        } => message("startup-tools-run-help-redownload-checked", values),
        RecoveryAction::Conversion {
            redownload: false, ..
        } if !action.requires_check() => message("startup-tools-run-help-reuse-input", values),
        RecoveryAction::Conversion {
            redownload: false, ..
        } => message("startup-tools-run-help-reuse-input-checked", values),
        RecoveryAction::IndexSearch { .. } => {
            message("startup-tools-run-help-search-checked", values)
        }
        RecoveryAction::Playback { .. } => {
            message("startup-tools-run-help-playback-checked", values)
        }
        RecoveryAction::Publisher { .. } => {
            message("startup-tools-run-help-service-checked", values)
        }
        RecoveryAction::Event { .. } => message("startup-tools-run-help-event-checked", values),
        RecoveryAction::Encoder { .. } => message("startup-tools-run-help-stream-checked", values),
    }
}

pub(crate) fn dependency_title_report(dependency: Dependency) -> &'static str {
    match dependency {
        Dependency::BackgroundRuntime => "Background runtime",
        Dependency::ThumbnailMaintenance => "Thumbnail maintenance",
        Dependency::MusicIndex => "Music Index",
        Dependency::Playback => "Built-in playback",
        Dependency::Publisher => "Relay sender host",
        Dependency::Producer => "Drop-file publication",
        Dependency::Encoder => "Stream encoder",
        Dependency::Converter => "Audio converter",
        Dependency::Presentation => "Presentation settings",
        Dependency::LibraryPaths => "Local file bindings",
        Dependency::Configuration(field) => field,
    }
}

fn observation_text_report(observation: &CapabilityObservation) -> String {
    let (subject, kind) = match observation.failure {
        Some(CapabilityFailure::RuntimeStart(kind)) => ("App could not start its background runtime", Some(kind)),
        Some(CapabilityFailure::CacheWorker(kind)) => ("App could not start its thumbnail cleanup worker", Some(kind)),
        Some(CapabilityFailure::CachePrune(kind)) => ("App could not finish scanning or removing old thumbnail files", Some(kind)),
        Some(CapabilityFailure::MaintenanceUnavailable) => ("App could not run this check on its independent maintenance worker", None),
        Some(CapabilityFailure::Configuration(issue)) => return format!("{issue}. App did not change this setting. Ordinary configuration saves remain paused."),
        Some(CapabilityFailure::Preparation) => return format!("App could not prepare {} from its configured resource.", dependency_title_report(observation.dependency)),
        Some(CapabilityFailure::PlaybackProgramMissing) => return "mpv is not installed. Install mpv, then choose Check player in Settings.".into(),
        Some(CapabilityFailure::PathRepair) => ("App could not finish repairing local file paths. App rechecked music storage and SQLite and kept the library open", None),
        None => return match observation.dependency {
            Dependency::BackgroundRuntime => "App started its background runtime. This does not confirm that any external service is reachable.".into(),
            Dependency::ThumbnailMaintenance => "App completed its thumbnail cleanup scan.".into(),
            Dependency::Publisher => "App read the configured relay sender state and refreshed its setup. App sent no service command.".into(),
            Dependency::Encoder => "App read the configured encoder status and refreshed its setup. App sent no connect or disconnect command.".into(),
            _ => format!("App verified {} configuration and local setup. No external service response was checked.", dependency_title_report(observation.dependency)),
        },
    };
    match kind {
        Some(kind) => format!("{subject}. Operating system error: {kind}."),
        None => format!("{subject}."),
    }
}

fn consequence_report(dependency: Dependency) -> &'static str {
    match dependency {
        Dependency::BackgroundRuntime => "App cannot run background library loads, online searches, playback commands or broadcast checks. Navigation, local search, existing playlist browsing and these repair tools remain available.",
        Dependency::ThumbnailMaintenance => "App keeps its image cache usable, but cannot finish removing old thumbnail files.",
        Dependency::MusicIndex => "App cannot send MusicIndex requests. Local library work and known RSS URLs remain available.",
        Dependency::Playback => "App cannot use built-in playback. Library work and independent external broadcast controls remain available.",
        Dependency::Publisher => "App cannot use this relay sender host. Independent audio playback, drop-file publication and encoder controls remain available.",
        Dependency::Producer => "App cannot publish built-in playback metadata to this drop file. Audio playback and external relay sender controls remain available.",
        Dependency::Encoder => "App cannot use this stream encoder. Relay sender controls and library work remain available.",
        Dependency::Converter => "App cannot use this converter setting. Other audio formats remain usable; WAV results report whether conversion succeeded or the WAV was retained.",
        Dependency::Presentation => "App uses its documented presentation defaults. App leaves the configuration unchanged and pauses ordinary configuration saves.",
        Dependency::LibraryPaths => "App retained completed path changes and remaining bindings. Only validated relative paths can drive file operations; unvalidated bindings remain stored.",
        Dependency::Configuration("broadcast") => "App cannot use the malformed broadcast table for relay sender controls, drop-file publication or encoder controls. Music and built-in playback remain available.",
        Dependency::Configuration("playback.mpv_path") => "App cannot use this player path setting. Explicit or default Null playback does not depend on that path. Ordinary configuration saves remain paused.",
        Dependency::Configuration(field) => consequence_report(configuration_dependency(field)),
    }
}

fn recovery_report(observation: &CapabilityObservation) -> &'static str {
    match observation.failure {
        Some(CapabilityFailure::CachePrune(_)) => "Check thumbnail-cache permissions and available storage, then choose Check again.",
        Some(CapabilityFailure::Configuration(_)) => "Use Edit to open the named setting in Settings. Save the correction. Use Check to test the saved setup.",
        Some(CapabilityFailure::Preparation) => "Check the configured path, permissions and tool settings. Use Edit to open Settings. Use Check to test the saved setup. Other tools stay available.",
        Some(CapabilityFailure::PlaybackProgramMissing) => "Install mpv, then choose Check player in Settings.",
        Some(CapabilityFailure::PathRepair) => "Inspect the music folder and preserved bindings before explicitly running local path repair. App has not rolled back completed statements.",
        _ => "Free system resources if necessary, then choose Check again. App will make a fresh attempt.",
    }
}

fn recovery_title_report(entry: &RecoveryIntent) -> String {
    match &entry.action {
        RecoveryAction::Conversion {
            title,
            track_id,
            failure,
            ..
        } => format!(
            "{}: {title} (track {track_id})",
            failure_title_report(*failure)
        ),
        RecoveryAction::IndexSearch { query } => format!(
            "Index search: {}",
            crate::diagnostics::redact_endpoint_details(query)
        ),
        RecoveryAction::Playback {
            operation,
            track_id,
            ..
        } => format!(
            "Playback {operation:?}, original track {}",
            track_id.map_or_else(|| "unavailable".into(), |id| id.to_string())
        ),
        RecoveryAction::Publisher {
            role,
            operation,
            host,
            event_id,
        } => format!(
            "{operation:?} {role:?} on {}, original event {}",
            recovery_host_report(host.as_ref()),
            event_id.as_deref().unwrap_or("none")
        ),
        RecoveryAction::Event {
            operation,
            event_id,
            host,
            target,
            ..
        } => format!(
            "{operation:?} original event {}, relay sender {}, target {}",
            event_id.as_deref().unwrap_or("new event"),
            recovery_host_report(host.as_ref()),
            target.as_deref().map_or_else(
                || "not applicable".into(),
                crate::diagnostics::redact_endpoint_details
            )
        ),
        RecoveryAction::Encoder { operation, target } => format!(
            "{operation:?} stream encoder, original server {}",
            target
                .as_ref()
                .and_then(|target| target.default_server_name.as_deref())
                .map_or_else(
                    || "encoder's selected server".into(),
                    crate::diagnostics::redact_endpoint_details
                )
        ),
    }
}

fn failure_title_report(failure: FailureClass) -> &'static str {
    match failure {
        FailureClass::Download => "Download",
        FailureClass::Conversion => "Conversion",
        FailureClass::Storage(_) => "Storage",
    }
}

fn recovery_host_report(host: Option<&crate::config::BroadcastHostConfig>) -> String {
    host.map_or_else(
        || "unavailable original host".into(),
        |host| {
            crate::diagnostics::redact_endpoint_details(&format!(
                "{} ({})",
                host.name, host.instance_name
            ))
        },
    )
}

fn recovery_summary_report(entry: &RecoveryIntent) -> String {
    let at: chrono::DateTime<chrono::Utc> = entry.recorded_at.into();
    let state;
    let result = if let Some(result) = &entry.result {
        result.report_text()
    } else if entry.running {
        "App is running the original action."
    } else if entry.checked.is_some() {
        state = format!(
            "Setup check passed. {} is available in Settings.",
            run_label_report(&entry.action)
        );
        &state
    } else {
        "App retained the original action. Its setup needs a successful check before it can run."
    };
    format!(
        "[{}] {}. {result}",
        at.format("%Y-%m-%d %H:%M:%S UTC"),
        recovery_title_report(entry)
    )
}

fn run_label_report(action: &RecoveryAction) -> &'static str {
    use crate::application::capability_recovery::{
        PlaybackOperation, PublisherServiceOperation, StreamEncoderOperation,
    };
    use crate::runtime::BroadcastServiceRole;
    use crate::view_models::show::EventControlIntent;
    match action {
        RecoveryAction::Conversion {
            redownload: true, ..
        } => "Redownload original track",
        RecoveryAction::Conversion {
            redownload: false,
            failure: FailureClass::Conversion,
            ..
        } => "Retry original conversion",
        RecoveryAction::Conversion {
            redownload: false, ..
        } => "Retry original track",
        RecoveryAction::IndexSearch { .. } => "Run search again",
        RecoveryAction::Playback { operation, .. } => match operation {
            PlaybackOperation::Start => "Start selected Show cue entry",
            PlaybackOperation::Stop => "Stop Show",
            PlaybackOperation::Pause => "Pause original track",
            PlaybackOperation::Resume => "Resume original track",
            PlaybackOperation::Next => "Play next track",
            PlaybackOperation::Previous => "Play previous track",
        },
        RecoveryAction::Publisher {
            operation, role, ..
        } => match (operation, role) {
            (PublisherServiceOperation::Start, BroadcastServiceRole::Publisher) => {
                "Start relay sender"
            }
            (PublisherServiceOperation::Stop, BroadcastServiceRole::Publisher) => {
                "Stop relay sender"
            }
            (PublisherServiceOperation::Reset, BroadcastServiceRole::Publisher) => {
                "Clear relay sender failure"
            }
            (PublisherServiceOperation::Start, BroadcastServiceRole::Producer) => "Start producer",
            (PublisherServiceOperation::Stop, BroadcastServiceRole::Producer) => "Stop producer",
            (PublisherServiceOperation::Reset, BroadcastServiceRole::Producer) => {
                "Clear producer failure"
            }
        },
        RecoveryAction::Event { operation, .. } => match operation {
            EventControlIntent::Create => "Create event",
            EventControlIntent::Replace => "Replace event",
            EventControlIntent::Attach => "Attach event",
            EventControlIntent::Detach => "Detach event",
            EventControlIntent::Check => "Check event",
            EventControlIntent::ReadTargets => "Read event targets",
            EventControlIntent::Refresh => "Refresh event",
            EventControlIntent::CopyFeedTag => "Copy feed tag",
            EventControlIntent::AddReserved => "Add reserved event",
        },
        RecoveryAction::Encoder { operation, .. } => match operation {
            StreamEncoderOperation::Connect => "Connect stream",
            StreamEncoderOperation::Disconnect => "Disconnect stream",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_mpv_report_names_the_program_and_attempted_path() {
        let path = std::path::Path::new("/custom/bin/mpv");
        let observation = CapabilityObservation::new(
            Dependency::Playback,
            Some(CapabilityFailure::PlaybackProgramMissing),
        )
        .at_path(path);
        let vm = CapabilityReportVm::new(
            [(Dependency::Playback, observation)].into_iter().collect(),
            true,
        );

        let report = vm.report();

        assert!(report.contains("mpv is not installed"));
        assert!(report.contains("/custom/bin/mpv"));
    }

    /// Musicindex ADR 0042 R-ACT-4: the original action of a pending entry
    /// writes data. Copy report writes nothing.
    #[test]
    fn adr_0042_capability_retry_changes_stored_data_and_copy_report_does_not() {
        assert!(CapabilityAction::Retry(1).changes_stored_data());
        assert!(!CapabilityAction::CopyReport.changes_stored_data());
    }
    use std::io;
    use std::time::{Duration, SystemTime};

    /// ADR 0089 Decision 3: the Inbox Setup section lists only the issues
    /// that a show needs (the Show cards), each with its existing repair
    /// action. A tool that no show card names stays out.
    #[test]
    fn adr_0089_inbox_setup_lists_only_the_issues_a_show_needs() {
        let observations: CapabilitySnapshot = [
            Dependency::Publisher,
            Dependency::MusicIndex,
            Dependency::Converter,
            Dependency::Playback,
        ]
        .map(|dependency| {
            (
                dependency,
                CapabilityObservation::new(dependency, Some(CapabilityFailure::Preparation)),
            )
        })
        .into_iter()
        .collect();
        let vm = CapabilityReportVm::new(observations, true);

        let items = vm.show_setup_items();

        let repairs: Vec<_> = items.iter().map(|item| item.action.action).collect();
        assert_eq!(
            repairs,
            [
                CapabilityAction::Configure(Dependency::Playback),
                CapabilityAction::Configure(Dependency::Publisher),
            ]
        );
    }

    /// Situational ADR 0074: the full page must not reuse the failure-only notice.
    #[test]
    fn adr_0074_background_tools_remain_visible_without_failures() {
        let mut vm = CapabilityReportVm::new(std::collections::BTreeMap::default(), true);
        let before = vm.report();
        let rows = vm.rows(true);
        let labels: Vec<_> = rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Background runtime",
                "Thumbnail maintenance",
                "Music Index",
                "Built-in playback",
                "Relay sender host",
                "Drop-file publication",
                "Stream encoder",
                "Audio converter",
                "Presentation settings",
            ]
        );
        for row in &rows {
            assert!(!row.help.as_ref().unwrap().is_empty());
            assert!(row
                .actions
                .iter()
                .any(|action| matches!(action.action, CapabilityAction::CheckAgain(_))));
            assert!(row.actions.iter().all(|action| action.availability
                == StartupAvailability::Available
                && !action.a11y_label.is_empty()));
        }
        assert!(vm.rows(false).is_empty());
        assert!(vm.observations.is_empty());
        assert_eq!(vm.report(), before);
        assert!(vm.running_dependency().is_none());

        // A recorded success must not remove a tool or imply checks of other tools.
        vm.observations.insert(
            Dependency::BackgroundRuntime,
            CapabilityObservation {
                dependency: Dependency::BackgroundRuntime,
                observed_at: SystemTime::UNIX_EPOCH + Duration::from_secs(10),
                failure: None,
                resource: None,
            },
        );
        let before = vm.observations.clone();
        assert_eq!(
            vm.rows(true)
                .iter()
                .map(|row| row.label.as_str())
                .collect::<Vec<_>>(),
            labels
        );
        assert!(vm.rows(false).is_empty());
        assert_eq!(vm.observations, before);
        let report = vm.report();
        assert!(report.contains("1970-01-01 00:00:10 UTC"));
        assert!(report.contains("does not confirm that any external service is reachable"));
        assert!(!report.contains("App verified MusicIndex"));
    }

    /// Situational ADR 0074: failures keep their routes and command availability.
    #[test]
    fn adr_0074_background_tools_keep_failure_routes_and_check_gates() {
        let source = Dependency::Configuration("musicindex_endpoint");
        let mut vm = CapabilityReportVm::new(
            [(
                source,
                CapabilityObservation::new(source, Some(CapabilityFailure::Preparation)),
            )]
            .into_iter()
            .collect(),
            true,
        );
        let rows = vm.rows(true);
        assert_eq!(rows[0].label, "musicindex_endpoint");
        assert_eq!(
            rows[0].actions[0].action,
            CapabilityAction::Configure(source)
        );
        assert_eq!(
            rows.iter()
                .flat_map(|row| &row.actions)
                .filter(
                    |action| action.action == CapabilityAction::CheckAgain(Dependency::MusicIndex)
                )
                .count(),
            1
        );
        assert_eq!(vm.rows(false).len(), 1);

        let generation = vm.begin(Dependency::MusicIndex).unwrap();
        for action in vm.rows(true).iter().flat_map(|row| &row.actions) {
            match action.action {
                CapabilityAction::CheckAgain(Dependency::MusicIndex) => {
                    assert_eq!(action.availability, StartupAvailability::Working);
                    assert_eq!(action.label, "Checking…");
                }
                CapabilityAction::CheckAgain(_) => {
                    assert_eq!(action.availability, StartupAvailability::Unavailable);
                }
                _ => {}
            }
        }
        assert!(vm.complete(Dependency::MusicIndex, generation));
        vm.observations.get_mut(&source).unwrap().failure = None;
        vm.worker_available = false;
        let rows = vm.rows(true);
        assert!(rows.iter().any(|row| row.label == "Music Index"));
        assert!(vm.rows(false).is_empty());
        for action in rows.iter().flat_map(|row| &row.actions) {
            assert_eq!(
                action.availability,
                if matches!(action.action, CapabilityAction::CheckAgain(_)) {
                    StartupAvailability::Unavailable
                } else {
                    StartupAvailability::Available
                }
            );
        }
    }

    #[test]
    fn adr_0162_background_tools_copy_uses_the_conversion_report() {
        use crate::application::conversion_recovery::{ConversionReport, ConversionState};
        let mut vm = CapabilityReportVm::new(CapabilitySnapshot::default(), true);
        let report = ConversionReport {
            id: 1_001,
            track_id: 2_002,
            title: "Original track".into(),
            state: ConversionState::Running,
            failure: FailureClass::Conversion,
            report_text: "App is retrying the original track with its retained edits.".into(),
            view_text: "Displayed retry text.".into(),
            recorded_at: SystemTime::UNIX_EPOCH,
        };
        vm.pending.sync_conversions(&[report], 1);
        let entry = &vm.pending.entries()[0];
        assert_eq!(
            recovery_summary(entry),
            "[1970-01-01 00:00:00 UTC] Conversion: Original track (track 2002). Displayed retry text."
        );
        let copied = vm.report();
        assert!(copied.contains(
            "[1970-01-01 00:00:00 UTC] Conversion: Original track (track 2002). App is retrying the original track with its retained edits."
        ));
        assert!(!copied.contains("Displayed retry text."));
    }

    #[test]
    fn adr_0066_conversion_controls_preserve_subject_and_explain_explicit_redownload() {
        use crate::application::conversion_recovery::{ConversionReport, ConversionState};
        let mut vm = CapabilityReportVm::new(std::collections::BTreeMap::default(), true);
        let mut report = ConversionReport {
            id: 7,
            track_id: 41,
            title: "Original track".into(),
            state: ConversionState::WavRetained,
            failure: crate::application::conversion_recovery::FailureClass::Conversion,
            report_text: "App kept usable WAV input in the library.".into(),
            view_text: "App kept usable WAV input in the library.".into(),
            recorded_at: SystemTime::now(),
        };
        vm.pending.sync_conversions(&[report.clone()], 1);
        let id = vm.pending.entries()[0].id;
        assert!(vm.rows(true)[0].label.contains("Original track (track 41)"));
        assert_eq!(
            vm.action(CapabilityAction::Retry(id)).label,
            "Retry original conversion"
        );
        assert_eq!(
            vm.action(CapabilityAction::Retry(id)).availability,
            StartupAvailability::Unavailable
        );
        let snapshot = crate::config::ConfigSnapshot::from_bytes(
            std::path::Path::new("config.toml"),
            Vec::new(),
        )
        .unwrap();
        vm.pending.checked(Dependency::Converter, &snapshot);
        vm.pending.sync_conversions(&[report.clone()], 1);
        assert_eq!(
            vm.action(CapabilityAction::Retry(id)).availability,
            StartupAvailability::Available
        );
        vm.pending.saved();
        assert_eq!(
            vm.action(CapabilityAction::Retry(id)).availability,
            StartupAvailability::Unavailable
        );
        report.state = ConversionState::RedownloadRequired;
        report.report_text = "App could not find retained input /music/original.wav.".into();
        report.recorded_at += Duration::from_secs(1);
        vm.pending.sync_conversions(&[report], 1);
        assert_eq!(vm.pending.entries().len(), 1);
        assert_eq!(
            vm.action(CapabilityAction::Retry(id)).label,
            "Redownload original track"
        );
        assert!(vm.rows(true)[0]
            .help
            .as_ref()
            .unwrap()
            .contains("same original enclosure"));
        assert!(vm.report().contains("/music/original.wav"));
    }

    /// R66-14-05: the collapsed notice gives Dismiss to a failed row and to a completed row.
    #[test]
    fn adr_0066_download_failure_collapsed_notice_dismisses_each_row() {
        use crate::application::conversion_recovery::{
            ConversionReport, ConversionState, StorageOperation,
        };
        let row = |id, state, failure| ConversionReport {
            id,
            track_id: 40 + i64::try_from(id).unwrap(),
            title: format!("Track {id}"),
            state,
            failure,
            report_text: "App recorded the fixture result.".into(),
            view_text: "App recorded the fixture result.".into(),
            recorded_at: SystemTime::now(),
        };
        let mut vm = CapabilityReportVm::new(CapabilitySnapshot::default(), true);
        vm.pending.sync_conversions(
            &[
                row(
                    1,
                    ConversionState::RedownloadRequired,
                    FailureClass::Download,
                ),
                row(2, ConversionState::WavRetained, FailureClass::Conversion),
                row(
                    3,
                    ConversionState::Failed,
                    FailureClass::Storage(StorageOperation::File),
                ),
                row(4, ConversionState::Completed, FailureClass::Conversion),
            ],
            1,
        );
        let rows = vm.rows(false);
        assert_eq!(rows.len(), 4);
        for (row, entry) in rows.iter().zip(vm.pending.entries()) {
            let dismiss = row
                .actions
                .iter()
                .find(|action| action.action == CapabilityAction::Dismiss(entry.id))
                .expect("each collapsed row has Dismiss");
            assert_eq!(dismiss.label, "Dismiss");
            assert_eq!(dismiss.availability, StartupAvailability::Available);
        }
        assert!(rows[0].label.contains("Download: Track 1 (track 41)"));
        assert_eq!(rows[0].actions[0].label, "View download actions");
        assert_eq!(rows[1].actions[0].label, "Edit converter setting");
        assert!(rows[2].label.contains("Storage: Track 3 (track 43)"));
    }

    #[test]
    fn adr_0066_search_controls_explain_edit_check_and_execution() {
        let mut vm = CapabilityReportVm::new(std::collections::BTreeMap::default(), true);
        let id = vm.pending.retain(
            RecoveryAction::IndexSearch {
                query: "original query".into(),
            },
            Dependency::MusicIndex,
            1,
        );
        assert_eq!(
            vm.action(CapabilityAction::Repair(id)).label,
            "Edit node settings"
        );
        assert_eq!(
            vm.action(CapabilityAction::Verify(id)).label,
            "Check endpoint"
        );
        assert_eq!(
            vm.action(CapabilityAction::Retry(id)).label,
            "Run search again"
        );
        assert!(vm.rows(false)[0]
            .help
            .as_ref()
            .unwrap()
            .contains("opens Configuration repair"));
        let help = vm.rows(true)[0].help.clone().unwrap();
        assert!(help.contains("without sending a search"));
        assert!(help.contains("Run search again sends this original query"));
        let snapshot = crate::config::ConfigSnapshot::from_bytes(
            std::path::Path::new("config.toml"),
            Vec::new(),
        )
        .unwrap();
        vm.pending.checked(Dependency::MusicIndex, &snapshot);
        let ready = vm.rows(false);
        assert_eq!(ready[0].actions[0].action, CapabilityAction::Review(id));
        assert_eq!(ready[0].actions[0].label, "View search actions");
        assert!(ready[0]
            .help
            .as_ref()
            .unwrap()
            .contains("does not run the action"));
        assert_eq!(
            vm.action(CapabilityAction::Retry(id)).availability,
            StartupAvailability::Available
        );
        vm.pending
            .succeed(id, "App completed the original search.".into());
        for expanded in [false, true] {
            let rows = vm.rows(expanded);
            assert_eq!(rows[0].actions.len(), 1);
            assert_eq!(rows[0].actions[0].action, CapabilityAction::Dismiss(id));
            assert!(rows[0].label.contains("completed the original search"));
            assert!(!rows[0].label.contains("needs a successful check"));
        }
        for action in [
            CapabilityAction::Repair(id),
            CapabilityAction::Review(id),
            CapabilityAction::Verify(id),
            CapabilityAction::Retry(id),
        ] {
            assert_eq!(
                vm.action(action).availability,
                StartupAvailability::Unavailable
            );
        }
    }

    #[test]
    fn adr_0066_service_controls_distinguish_observation_from_mutation() {
        let mut vm = CapabilityReportVm::new(std::collections::BTreeMap::default(), true);
        let id = vm.pending.retain(
            RecoveryAction::Publisher {
                role: crate::runtime::BroadcastServiceRole::Publisher,
                operation:
                    crate::application::capability_recovery::PublisherServiceOperation::Start,
                host: Some(crate::config::BroadcastHostConfig::default_local()),
                event_id: None,
            },
            Dependency::Publisher,
            1,
        );
        assert_eq!(
            vm.action(CapabilityAction::Repair(id)).label,
            "Edit relay sender settings"
        );
        assert_eq!(
            vm.action(CapabilityAction::Verify(id)).label,
            "Check relay sender"
        );
        assert_eq!(
            vm.action(CapabilityAction::Retry(id)).label,
            "Start relay sender"
        );
        let rows = vm.rows(true);
        let help = rows[0].help.as_ref().unwrap();
        assert!(help.contains("without starting or stopping a service"));
        assert!(help.contains("Start relay sender sends the original service command"));
        vm.pending
            .finish(id, "App could not start the original publisher.".into());
        assert_eq!(vm.rows(true)[0].actions.len(), 4);
        assert_eq!(
            vm.action(CapabilityAction::Repair(id)).availability,
            StartupAvailability::Available
        );
        assert_eq!(
            vm.action(CapabilityAction::Retry(id)).availability,
            StartupAvailability::Unavailable
        );
    }

    #[test]
    fn adr_0066_repair_routes_keep_subjects_actions_and_failed_checks_separate() {
        let mut vm = CapabilityReportVm::new(std::collections::BTreeMap::default(), true);
        let first = vm.pending.retain(
            RecoveryAction::IndexSearch {
                query: "original search".into(),
            },
            Dependency::MusicIndex,
            7,
        );
        let second = vm.pending.retain(
            RecoveryAction::Playback {
                operation: crate::application::capability_recovery::PlaybackOperation::Pause,
                track_id: Some(44),
                queue: vec![44],
            },
            Dependency::Playback,
            7,
        );
        for id in [first, second] {
            assert_eq!(
                vm.action(CapabilityAction::Repair(id)).availability,
                StartupAvailability::Available
            );
            assert_eq!(
                vm.action(CapabilityAction::Verify(id)).availability,
                StartupAvailability::Available
            );
            assert_eq!(
                vm.action(CapabilityAction::Retry(id)).availability,
                StartupAvailability::Unavailable
            );
        }
        let snapshot = crate::config::ConfigSnapshot::from_bytes(
            std::path::Path::new("config.toml"),
            Vec::new(),
        )
        .unwrap();
        vm.pending.checked(Dependency::MusicIndex, &snapshot);
        assert_eq!(
            vm.action(CapabilityAction::Retry(first)).availability,
            StartupAvailability::Available
        );
        let generation = vm.begin(Dependency::MusicIndex).unwrap();
        assert!(vm.complete(Dependency::MusicIndex, generation));
        // A failed check supplies no new verified revision.
        assert_eq!(
            vm.action(CapabilityAction::Retry(first)).availability,
            StartupAvailability::Unavailable
        );
        assert_eq!(
            vm.rows(true)
                .iter()
                .filter(|row| row
                    .actions
                    .iter()
                    .any(|action| matches!(action.action, CapabilityAction::Verify(_))))
                .count(),
            2
        );
        assert!(vm.report().contains("original search"));
        assert!(vm.report().contains("original track 44"));
        for dependency in [
            Dependency::MusicIndex,
            Dependency::Playback,
            Dependency::Publisher,
            Dependency::Producer,
            Dependency::Encoder,
            Dependency::Presentation,
            Dependency::Converter,
        ] {
            assert!(correction_field(dependency).is_some());
            assert_eq!(
                vm.action(CapabilityAction::Configure(dependency))
                    .availability,
                StartupAvailability::Available
            );
        }
        assert!(correction_field(Dependency::BackgroundRuntime).is_none());
    }

    fn vm() -> CapabilityReportVm {
        let entries = [
            (
                Dependency::BackgroundRuntime,
                CapabilityFailure::RuntimeStart(io::ErrorKind::Other),
            ),
            (
                Dependency::ThumbnailMaintenance,
                CapabilityFailure::CacheWorker(io::ErrorKind::PermissionDenied),
            ),
        ]
        .map(|(dependency, failure)| {
            (
                dependency,
                CapabilityObservation {
                    dependency,
                    failure: Some(failure),
                    observed_at: SystemTime::UNIX_EPOCH + Duration::from_secs(10),
                    resource: None,
                },
            )
        });
        CapabilityReportVm::new(entries.into_iter().collect(), true)
    }

    #[test]
    fn adr_0162_tools_notice_count_forms() {
        for (issues, expected) in [
            (0, ["", "1 retained action", "2 retained actions"]),
            (
                1,
                [
                    "1 setup issue",
                    "1 setup issue; 1 retained action",
                    "1 setup issue; 2 retained actions",
                ],
            ),
            (
                2,
                [
                    "2 setup issues",
                    "2 setup issues; 1 retained action",
                    "2 setup issues; 2 retained actions",
                ],
            ),
        ] {
            let mut vm = vm();
            vm.observations = vm.observations.into_iter().take(issues).collect();
            for (actions, expected) in expected.into_iter().enumerate() {
                if actions > 0 {
                    vm.pending.retain(
                        RecoveryAction::IndexSearch {
                            query: actions.to_string(),
                        },
                        Dependency::MusicIndex,
                        1,
                    );
                }
                assert_eq!(vm.notice_summary(), expected);
            }
        }
    }

    #[test]
    fn adr_0162_tools_conversion_retry_help_forms() {
        for (failure, redownload, expected) in [
            (
                FailureClass::Download,
                true,
                "Redownload original track downloads the same original enclosure again because retained input could not be reused; it preserves the original edits and library entry.",
            ),
            (
                FailureClass::Conversion,
                true,
                "Redownload original track downloads the same original enclosure again because retained input could not be reused; it preserves the original edits and library entry after a successful setup check.",
            ),
            (
                FailureClass::Download,
                false,
                "Retry original track validates and reuses the original track's input, preserves its edits, and updates its existing library entry.",
            ),
            (
                FailureClass::Conversion,
                false,
                "Retry original conversion validates and reuses the original track's input, preserves its edits, and updates its existing library entry after a successful setup check.",
            ),
        ] {
            let action = RecoveryAction::Conversion {
                operation_id: 1,
                track_id: 1234,
                title: "Track".into(),
                redownload,
                failure,
            };
            assert_eq!(run_help(&action), expected);
        }
    }

    #[test]
    fn adr_0162_tools_command_retry_help_and_title_forms() {
        use crate::application::capability_recovery::{
            PlaybackOperation, PublisherServiceOperation, StreamEncoderOperation,
        };
        use crate::runtime::BroadcastServiceRole;
        use crate::view_models::show::EventControlIntent;

        for (action, help, title) in [
            (
                RecoveryAction::IndexSearch { query: "original query".into() },
                "Run search again sends this original query after a successful setup check.",
                "Index search: original query",
            ),
            (
                RecoveryAction::Playback {
                    operation: PlaybackOperation::Pause,
                    track_id: Some(1234),
                    queue: vec![1234],
                },
                "Pause original track runs the original playback command after a successful setup check.",
                "Playback Pause, original track 1234",
            ),
            (
                RecoveryAction::Publisher {
                    role: BroadcastServiceRole::Publisher,
                    operation: PublisherServiceOperation::Start,
                    host: None,
                    event_id: None,
                },
                "Start relay sender sends the original service command after a successful setup check.",
                "Start Publisher on unavailable original host, original event none",
            ),
            (
                RecoveryAction::Event {
                    operation: EventControlIntent::Create,
                    event_id: None,
                    selection_revision: 1,
                    host: None,
                    target: None,
                },
                "Create event runs the original event command after a successful setup check.",
                "Create original event new event, relay sender unavailable original host, target not applicable",
            ),
            (
                RecoveryAction::Encoder { operation: StreamEncoderOperation::Connect, target: None },
                "Connect stream sends the original stream command after a successful setup check.",
                "Connect stream encoder, original server encoder's selected server",
            ),
        ] {
            assert_eq!(run_help(&action), help);
            let mut pending = RecoveryIntents::default();
            let dependency = action.dependency();
            pending.retain(action, dependency, 1);
            assert_eq!(recovery_title(&pending.entries()[0]), title);
            assert_eq!(recovery_title_report(&pending.entries()[0]), title);
        }
    }

    #[test]
    fn adr_0162_tools_retained_action_summary_forms() {
        use crate::application::capability_recovery::RecoveryResult;

        let mut pending = RecoveryIntents::default();
        pending.retain(
            RecoveryAction::IndexSearch {
                query: "original query".into(),
            },
            Dependency::MusicIndex,
            1,
        );
        let mut entry = pending.entries()[0].clone();
        entry.recorded_at = SystemTime::UNIX_EPOCH;
        let prefix = "[1970-01-01 00:00:00 UTC] Index search: original query.";
        for (running, result, text) in [
            (
                false,
                None,
                "App retained the original action. Its setup needs a successful check before it can run.",
            ),
            (true, None, "App is running the original action."),
            (
                false,
                Some(RecoveryResult::Completed("App completed the original search.".into())),
                "App completed the original search.",
            ),
        ] {
            entry.running = running;
            entry.result = result;
            assert_eq!(recovery_summary(&entry), format!("{prefix} {text}"));
            assert_eq!(recovery_summary_report(&entry), format!("{prefix} {text}"));
        }
        let snapshot = crate::config::ConfigSnapshot::from_bytes(
            std::path::Path::new("config.toml"),
            Vec::new(),
        )
        .unwrap();
        pending.checked(Dependency::MusicIndex, &snapshot);
        entry.result = None;
        entry.checked.clone_from(&pending.entries()[0].checked);
        let expected =
            format!("{prefix} Setup check passed. Run search again is available in Settings.");
        assert_eq!(recovery_summary(&entry), expected);
        assert_eq!(recovery_summary_report(&entry), expected);
    }

    #[test]
    fn adr_0162_tools_report_keeps_its_english_bytes() {
        let observation = CapabilityObservation {
            dependency: Dependency::Playback,
            observed_at: SystemTime::UNIX_EPOCH,
            failure: Some(CapabilityFailure::PlaybackProgramMissing),
            resource: Some("/custom/bin/mpv".into()),
        };
        let mut vm = CapabilityReportVm::new(
            [(observation.dependency, observation)]
                .into_iter()
                .collect(),
            false,
        );
        vm.record_completion(Dependency::Playback, 1234, SystemTime::UNIX_EPOCH);
        vm.check_message = Some("[1970-01-01 00:00:00 UTC] Recorded check detail.".into());
        let feedback = "App finished check 1234 for Built-in playback at 1970-01-01 00:00:00 UTC.";
        assert_eq!(vm.feedback().as_deref(), Some(feedback));
        assert_eq!(
            vm.report(),
            concat!(
                "Background tools\n",
                "App finished check 1234 for Built-in playback at 1970-01-01 00:00:00 UTC.\n",
                "[1970-01-01 00:00:00 UTC] Recorded check detail.\n\n",
                "[1970-01-01 00:00:00 UTC] mpv is not installed. Install mpv, then choose Check player in Settings.\n",
                "App cannot use built-in playback. Library work and independent external broadcast controls remain available.\n",
                "Next: Install mpv, then choose Check player in Settings.\n",
                "Location: /custom/bin/mpv\n\n",
                "App cannot run checks because its independent maintenance worker is unavailable. Copy this report, free system resources and relaunch the app.\n",
            ),
        );
    }

    #[test]
    fn adr_0162_tools_observations_keep_the_complete_text() {
        use crate::config::{ConfigFieldIssue, ConfigIssueKind};
        use CapabilityFailure::{CachePrune, CacheWorker, Configuration, RuntimeStart};

        for (failure, expected) in [
            (
                RuntimeStart(io::ErrorKind::PermissionDenied),
                "App could not start its background runtime. Operating system error: permission denied.",
            ),
            (
                CacheWorker(io::ErrorKind::PermissionDenied),
                "App could not start its thumbnail cleanup worker. Operating system error: permission denied.",
            ),
            (
                CachePrune(io::ErrorKind::PermissionDenied),
                "App could not finish scanning or removing old thumbnail files. Operating system error: permission denied.",
            ),
            (
                Configuration(ConfigFieldIssue {
                    field: "playback.driver",
                    kind: ConfigIssueKind::InvalidValue,
                    explanation: "the driver is unknown",
                }),
                "App cannot use playback.driver: the driver is unknown. App did not change this setting. Ordinary configuration saves remain paused.",
            ),
            (
                CapabilityFailure::Preparation,
                "App could not prepare Built-in playback from its configured resource.",
            ),
        ] {
            let observation = CapabilityObservation::new(Dependency::Playback, Some(failure));
            assert_eq!(observation_text(&observation), expected);
            assert_eq!(observation_text_report(&observation), expected);
        }
    }

    #[test]
    fn adr_0162_tools_retained_action_accessible_names() {
        let mut vm = CapabilityReportVm::new(CapabilitySnapshot::default(), true);
        let id = vm.pending.retain(
            RecoveryAction::IndexSearch {
                query: "original query".into(),
            },
            Dependency::MusicIndex,
            1,
        );
        assert_eq!(
            vm.action(CapabilityAction::Retry(id)).a11y_label,
            "Run search again: Index search: original query",
        );
        assert_eq!(
            vm.action(CapabilityAction::Retry(id + 1)).a11y_label,
            "Run original action: Unavailable original action",
        );
        assert_eq!(
            vm.rows(false)[0].help.as_deref(),
            Some("Edit node settings opens Configuration repair. It does not run the original action."),
        );
        assert_eq!(
            vm.rows(true)[0].help.as_deref(),
            Some(concat!(
                "Edit node settings opens Configuration repair. ",
                "Check endpoint validates the saved URL without sending a search. ",
                "Run search again sends this original query after a successful setup check.",
            )),
        );
    }

    #[test]
    fn adr_0066_notice_summary_counts_issues_and_retained_actions_without_running_them() {
        let mut vm = vm();
        assert_eq!(vm.notice_summary(), "2 setup issues");
        vm.pending.retain(
            RecoveryAction::IndexSearch {
                query: "original query".into(),
            },
            Dependency::MusicIndex,
            1,
        );
        assert_eq!(vm.notice_summary(), "2 setup issues; 1 retained action");
        let display = vm.action(CapabilityAction::OpenReport);
        assert_eq!(display.availability, StartupAvailability::Available);
        assert_eq!(display.label, "View tools in Settings");
        assert!(display.a11y_label.contains("without checking or retrying"));
        assert_eq!(vm.pending.entries().len(), 1);
        assert!(vm.running_dependency().is_none());
    }

    #[test]
    fn adr_0066_independent_issues_keep_typed_remedies_and_recorded_times() {
        let mut vm = vm();
        assert_eq!(vm.issues().count(), 2);
        for row in vm.rows(false) {
            assert!(!row.label.is_empty());
            assert_eq!(row.actions.len(), 2);
            assert!(row.actions.iter().all(|action| action.availability
                == StartupAvailability::Available
                && !action.a11y_label.is_empty()));
        }
        assert!(vm.rows(true).iter().all(|row| row
            .actions
            .iter()
            .any(|action| matches!(action.action, CapabilityAction::CheckAgain(_)))));
        let report = vm.report();
        assert!(report.contains("1970-01-01 00:00:10 UTC"));
        assert!(report.contains("App could not start its background runtime"));
        for issue in vm.issues() {
            assert_eq!(
                vm.action(CapabilityAction::CheckAgain(issue.dependency))
                    .availability,
                StartupAvailability::Available
            );
            assert_eq!(
                vm.action(CapabilityAction::Configure(issue.dependency))
                    .availability,
                StartupAvailability::Available
            );
        }
        vm.observations
            .get_mut(&Dependency::BackgroundRuntime)
            .unwrap()
            .failure = None;
        assert_eq!(vm.issues().count(), 1);
        assert!(vm
            .report()
            .contains("does not confirm that any external service is reachable"));
        vm.worker_available = false;
        assert_eq!(
            vm.action(CapabilityAction::CopyReport).availability,
            StartupAvailability::Available
        );
        assert_eq!(
            vm.action(CapabilityAction::Configure(
                Dependency::ThumbnailMaintenance
            ))
            .availability,
            StartupAvailability::Available
        );
    }

    #[test]
    fn adr_0066_retry_generation_admits_one_install_and_rejects_stale_results() {
        let mut vm = vm();
        let dependency = Dependency::BackgroundRuntime;
        let generation = vm.begin(dependency).unwrap();
        assert!(vm.begin(dependency).is_none());
        assert!(vm.begin(Dependency::ThumbnailMaintenance).is_none());
        assert!(!vm.complete(dependency, generation + 1));
        assert!(!vm.complete(Dependency::ThumbnailMaintenance, generation));
        let mut installs = 0;
        for _ in 0..2 {
            if vm.complete(dependency, generation) {
                installs += 1;
            }
        }
        assert_eq!(installs, 1);
        assert!(vm
            .issues()
            .any(|issue| issue.dependency == Dependency::ThumbnailMaintenance));
    }

    #[test]
    fn adr_0066_repeated_tool_failures_keep_distinct_recorded_feedback() {
        let mut vm = vm();
        let dependency = Dependency::BackgroundRuntime;
        for expected in 1..=2 {
            let generation = vm.begin(dependency).unwrap();
            assert!(vm.complete(dependency, generation));
            vm.record_completion(dependency, generation, SystemTime::UNIX_EPOCH);
            assert!(vm
                .feedback()
                .unwrap()
                .contains(&format!("check {expected}")));
            assert!(vm.report().contains("1970-01-01 00:00:00 UTC"));
        }
    }

    #[test]
    fn adr_0069_report_navigation_preserves_issues_times_and_retry_result() {
        use crate::view_models::settings::{SettingsAction, SettingsGroup, SettingsVm};

        let mut report = vm();
        let generation = report.begin(Dependency::BackgroundRuntime).unwrap();
        assert!(report.complete(Dependency::BackgroundRuntime, generation));
        report.record_completion(
            Dependency::BackgroundRuntime,
            generation,
            SystemTime::UNIX_EPOCH,
        );
        let before = report.report();
        let mut settings = SettingsVm::default();
        for group in SettingsGroup::ALL {
            settings.dispatch(SettingsAction::SelectGroup(group));
            settings.dispatch(SettingsAction::OpenReport);
            assert_eq!(settings.selected(), SettingsGroup::Diagnostics);
            assert_eq!(report.issues().count(), 2);
            assert_eq!(report.report(), before);
            assert_eq!(
                report.action(CapabilityAction::CopyReport).availability,
                StartupAvailability::Available
            );
        }
    }
}
