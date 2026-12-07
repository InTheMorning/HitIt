//! Studio target display data (ADR 0122 Decisions 2 to 7).

use crate::broadcast::publisher_studio::{
    connect_command, StudioCode, StudioState, StudioStatusRead,
};

use super::{
    EventActionAvailability, EventActionDisplay, EventTargetInput, ShowCardStateKind, ShowItemBadge,
};

pub(crate) const STUDIO_END_CONFIRMATION: &str =
    "The show ends in Studio. This live item cannot go live again.";
pub(crate) const STUDIO_FEED_STAYS_LIVE: &str =
    "The Studio feed stays live until End show or End show in Studio.";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum StudioDisplayState {
    Available(StudioState),
    NotAvailable,
    NotReadable { detail: String },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct StudioStatusDisplay {
    pub(crate) state: StudioDisplayState,
    pub(crate) badge: ShowItemBadge,
    pub(crate) report: String,
    pub(crate) clock_warning: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct StudioTargetDisplay {
    pub(crate) title: &'static str,
    pub(crate) target_label: String,
    pub(crate) target: String,
    pub(crate) command_report: Option<String>,
    pub(crate) status: StudioStatusDisplay,
    pub(crate) connect: EventActionDisplay,
    pub(crate) connect_reason: Option<&'static str>,
    pub(crate) connect_command: String,
    pub(crate) end: EventActionDisplay,
    pub(crate) end_confirmation: &'static str,
    pub(crate) feed_stays_live: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StudioOperation {
    Connect,
    End,
}

#[derive(Clone, Debug)]
pub(crate) struct StudioCommandFeedback {
    pub(crate) operation: StudioOperation,
    pub(crate) running: bool,
    pub(crate) report: String,
}

impl StudioTargetDisplay {
    pub(crate) fn with_command_feedback(&mut self, feedback: &StudioCommandFeedback) {
        self.command_report = Some(feedback.report.clone());
        if feedback.running {
            self.connect.availability = EventActionAvailability::Unavailable;
            self.end.availability = EventActionAvailability::Unavailable;
            match feedback.operation {
                StudioOperation::Connect => self.connect.label = "Connecting to Studio…",
                StudioOperation::End => {
                    self.end.label = "Cancel End show in Studio";
                    self.end.a11y_label = format!(
                        "Cancel End show in Studio: publisher target {}",
                        self.target
                    );
                    self.end.availability = EventActionAvailability::Available;
                    self.status.state = StudioDisplayState::Available(StudioState::Ending);
                    self.status.badge = ShowItemBadge::new(ShowCardStateKind::Unknown, "Ending");
                }
            }
        }
    }

    pub(super) fn from_input(
        target: &EventTargetInput,
        remote: bool,
        instance: &str,
        live_item_guid: Option<&str>,
    ) -> Self {
        let has_guid = live_item_guid.is_some_and(|guid| !guid.trim().is_empty());
        let action = |id, label, available| EventActionDisplay {
            id,
            label,
            a11y_label: format!("{label}: publisher target {}", target.name),
            availability: if available {
                EventActionAvailability::Available
            } else {
                EventActionAvailability::Unavailable
            },
        };
        Self {
            title: "Studio",
            target_label: format!("Publisher target {}", target.name),
            target: target.name.clone(),
            command_report: None,
            status: StudioStatusDisplay::from_read(&target.name, &target.studio),
            connect: action("show-studio-connect", "Connect to Studio", !remote),
            connect_reason: remote
                .then_some("The publisher reads the clipboard of its own computer"),
            connect_command: connect_command(instance),
            end: action("show-studio-end", "End show in Studio", has_guid),
            end_confirmation: STUDIO_END_CONFIRMATION,
            feed_stays_live: has_guid.then_some(STUDIO_FEED_STAYS_LIVE),
        }
    }
}

impl StudioStatusDisplay {
    fn from_read(target: &str, read: &StudioStatusRead) -> Self {
        let clock_warning = match read {
            StudioStatusRead::Available(file) => file.clock_warning_secs.map(|seconds| format!("Publisher target {target}: Studio time minus publisher time is {seconds} seconds.")),
            _ => None,
        };
        let unavailable = |state, label, report| Self {
            state,
            badge: ShowItemBadge::new(ShowCardStateKind::Unknown, label),
            report,
            clock_warning: clock_warning.clone(),
        };
        let file = match read {
            StudioStatusRead::Available(file) => file,
            StudioStatusRead::NotAvailable => {
                return unavailable(
                    StudioDisplayState::NotAvailable,
                    "Studio state not available",
                    format!("Publisher target {target}: Studio state not available."),
                )
            }
            StudioStatusRead::NotReadable { detail } => {
                return unavailable(
                    StudioDisplayState::NotReadable {
                        detail: detail.clone(),
                    },
                    "Studio state not readable",
                    format!("Publisher target {target}: Studio state not readable. {detail}"),
                )
            }
        };
        let Some(row) = file.targets.get(target) else {
            return unavailable(
                StudioDisplayState::NotAvailable,
                "Studio state not available",
                format!("Publisher target {target}: Studio state not available."),
            );
        };
        let (kind, label) = match &row.state {
            StudioState::Live => (ShowCardStateKind::Ok, "Live"),
            StudioState::Ended => (ShowCardStateKind::Ok, "Ended"),
            StudioState::Starting => (ShowCardStateKind::Unknown, "Starting"),
            StudioState::Ending => (ShowCardStateKind::Unknown, "Ending"),
            StudioState::Failed => (ShowCardStateKind::Failed, "Failed"),
            StudioState::NotPaired => (ShowCardStateKind::Attention, "Not paired"),
            StudioState::NoGrant => (ShowCardStateKind::Attention, "No grant"),
            StudioState::Waiting => (ShowCardStateKind::Attention, "Waiting"),
            StudioState::Stopped => (ShowCardStateKind::Attention, "Stopped"),
            StudioState::Unknown(_) => (ShowCardStateKind::Unknown, "Unknown"),
        };
        let action = status_action(row.code.as_ref(), row.message.as_deref());
        let report =
            super::event_report::studio_status_report(target, row.updated_at, label, action);
        Self {
            state: StudioDisplayState::Available(row.state.clone()),
            badge: ShowItemBadge::new(kind, label),
            report,
            clock_warning,
        }
    }
}

fn status_action<'a>(code: Option<&StudioCode>, message: Option<&'a str>) -> &'a str {
    match code {
        Some(StudioCode::StreamNotLive) => {
            "Start the stream of this show. The publisher tries again each 30 seconds."
        }
        Some(StudioCode::Network | StudioCode::TooManyAttempts) => {
            "Restart the publisher service. The publisher stopped after 10 minutes of attempts."
        }
        Some(StudioCode::ClockWrong) => {
            "Correct the clock of the publisher computer, then restart the service."
        }
        Some(StudioCode::NotGranted | StudioCode::GrantEnded) => {
            "Approve the show again in Studio."
        }
        Some(StudioCode::VaultLocked) => "Unlock the vault in Studio.",
        Some(StudioCode::LiveValueInvalid) => "Pair again with the correct endpoint.",
        Some(StudioCode::AppSignatureInvalid) => "Correct the clock of the publisher computer.",
        Some(StudioCode::AppKeyRequired) => "Pair again.",
        Some(StudioCode::AppNotActive) => "Turn on the app in Studio.",
        Some(StudioCode::NoGrant) => {
            "Approve the show in Studio. The publisher reads the shows each 60 seconds."
        }
        None => message.unwrap_or(""),
        Some(_) => message.unwrap_or("Read the message of the publisher."),
    }
}

/// The report text after the operator cancels End show in Studio. It is not an
/// error (Operator choice on 2026-12-07 in task 020).
pub(crate) const STUDIO_END_CANCELLED: &str =
    "Cancelled. The Studio state stays waiting or ending. You can do End show in Studio again.";

/// The end of one Studio command, as the app gives it to the view model.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum StudioCommandOutcome {
    Finished(String),
    Cancelled,
    Failed(String),
}

/// The report of one Studio command. `is_error` is true only for a failure.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct StudioCommandResult {
    pub(crate) words: String,
    pub(crate) is_error: bool,
}

/// Give the report of a Studio command. Each report names the action and the
/// target (ADR 0122).
pub(crate) fn studio_command_result(
    target: &str,
    operation: StudioOperation,
    outcome: StudioCommandOutcome,
) -> StudioCommandResult {
    let action = match operation {
        StudioOperation::Connect => "Connect to Studio",
        StudioOperation::End => "End show in Studio",
    };
    let (text, is_error) = match outcome {
        StudioCommandOutcome::Finished(text) => (text, false),
        StudioCommandOutcome::Cancelled => (STUDIO_END_CANCELLED.to_owned(), false),
        StudioCommandOutcome::Failed(error) => (format!("failed. {error}"), true),
    };
    StudioCommandResult {
        words: format!("Publisher target {target}: {action}: {text}"),
        is_error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::broadcast::publisher_studio::{StudioStatusFile, StudioTargetStatus};
    use std::collections::BTreeMap;

    #[test]
    fn adr_0122_studio_failure_report_names_each_action_and_target() {
        for (operation, action) in [
            (StudioOperation::Connect, "Connect to Studio"),
            (StudioOperation::End, "End show in Studio"),
        ] {
            let result = studio_command_result(
                "show-target",
                operation,
                StudioCommandOutcome::Failed("Connection refused".into()),
            );
            assert_eq!(
                result.words,
                format!("Publisher target show-target: {action}: failed. Connection refused")
            );
            assert!(result.is_error);
        }
    }

    /// Operator choice on 2026-12-07 in task 020: a cancel is not a failure.
    #[test]
    fn t20_cancelled_end_show_in_studio_is_not_an_error() {
        let cancelled = studio_command_result(
            "show-target",
            StudioOperation::End,
            StudioCommandOutcome::Cancelled,
        );
        let failed = studio_command_result(
            "show-target",
            StudioOperation::End,
            StudioCommandOutcome::Failed("Command cancelled.".into()),
        );
        assert_ne!(
            cancelled, failed,
            "Task 020 operator choice: give a cancel its own result. \
             Use StudioCommandOutcome::Cancelled when the cancel token is set."
        );
        assert!(!cancelled.is_error, "A cancel uses the normal text color.");
        assert!(!cancelled.words.contains("failed"));
        assert_eq!(
            cancelled.words,
            format!("Publisher target show-target: End show in Studio: {STUDIO_END_CANCELLED}")
        );
    }

    fn target(studio: StudioStatusRead) -> EventTargetInput {
        EventTargetInput {
            name: "target".into(),
            event_id: "event".into(),
            studio,
        }
    }

    #[test]
    fn t20_09_connect_availability_reason_and_remote_command() {
        let row = target(StudioStatusRead::NotAvailable);
        let local = StudioTargetDisplay::from_input(&row, false, "show-1", None);
        assert_eq!(
            local.connect.availability,
            EventActionAvailability::Available
        );
        assert_eq!(local.connect_reason, None);
        assert_eq!(local.end.availability, EventActionAvailability::Unavailable);
        let remote = StudioTargetDisplay::from_input(&row, true, "show-1", Some("guid"));
        assert_eq!(
            remote.connect.availability,
            EventActionAvailability::Unavailable
        );
        assert_eq!(
            remote.connect_reason,
            Some("The publisher reads the clipboard of its own computer")
        );
        // The command text belongs to the broadcast boundary (ADR 0122 Decision 1).
        assert_eq!(remote.connect_command, connect_command("show-1"));
        assert!(remote
            .connect_command
            .contains("~/.config/musicindex-live-publisher/show-1/config.toml"));
        assert_eq!(remote.end.availability, EventActionAvailability::Available);
        assert_eq!(remote.end_confirmation, STUDIO_END_CONFIRMATION);
        assert_eq!(remote.feed_stays_live, Some(STUDIO_FEED_STAYS_LIVE));
        assert!(remote.connect.a11y_label.contains("target"));
    }

    #[test]
    fn t20_11_draft_message_and_clock_warning_preserve_publisher_facts() {
        let message = "Write or discard the draft of THIS feed in Studio.  Keep this text.";
        let row = StudioTargetStatus {
            item_guid: "guid".into(),
            state: StudioState::Waiting,
            code: Some(StudioCode::DraftOpen),
            message: Some(message.into()),
            updated_at: "2026-12-07T20:00:00.000Z".parse().unwrap(),
        };
        let target = target(StudioStatusRead::Available(StudioStatusFile {
            version: 1,
            clock_warning_secs: Some(-41),
            targets: BTreeMap::from([("target".into(), row)]),
        }));
        let display = StudioTargetDisplay::from_input(&target, false, "show-1", Some("guid"));
        assert!(display.status.report.ends_with(message));
        assert!(display.status.report.contains(
            "[2026-12-07 20:00:00 UTC] Publisher target target reported Studio state Waiting."
        ));
        assert_eq!(
            display.status.clock_warning.as_deref(),
            Some("Publisher target target: Studio time minus publisher time is -41 seconds.")
        );
        assert_eq!(display.status.badge.kind, ShowCardStateKind::Attention);
        assert_eq!(
            display.status.state,
            StudioDisplayState::Available(StudioState::Waiting)
        );
    }

    #[test]
    fn t20_status_read_failures_have_distinct_display_states() {
        let missing_row = StudioStatusDisplay::from_read(
            "target",
            &StudioStatusRead::Available(StudioStatusFile {
                version: 1,
                clock_warning_secs: Some(45),
                targets: BTreeMap::new(),
            }),
        );
        assert_eq!(missing_row.state, StudioDisplayState::NotAvailable);
        assert!(missing_row.clock_warning.unwrap().contains("45 seconds"));
        let missing = StudioStatusDisplay::from_read("target", &StudioStatusRead::NotAvailable);
        assert_eq!(missing.state, StudioDisplayState::NotAvailable);
        assert!(missing.report.contains("Studio state not available"));
        let invalid = StudioStatusDisplay::from_read(
            "target",
            &StudioStatusRead::NotReadable {
                detail: "invalid JSON".into(),
            },
        );
        assert_eq!(
            invalid.state,
            StudioDisplayState::NotReadable {
                detail: "invalid JSON".into()
            }
        );
        assert!(invalid
            .report
            .contains("Studio state not readable. invalid JSON"));
    }

    #[test]
    fn t20_status_codes_give_operator_actions() {
        for (code, action) in [
            (StudioCode::StreamNotLive, "Start the stream"),
            (StudioCode::Network, "Restart the publisher"),
            (StudioCode::TooManyAttempts, "Restart the publisher"),
            (StudioCode::ClockWrong, "Correct the clock"),
            (StudioCode::NotGranted, "Approve the show again"),
            (StudioCode::GrantEnded, "Approve the show again"),
            (StudioCode::VaultLocked, "Unlock the vault"),
            (
                StudioCode::LiveValueInvalid,
                "Pair again with the correct endpoint",
            ),
            (StudioCode::AppSignatureInvalid, "Correct the clock"),
            (StudioCode::AppKeyRequired, "Pair again"),
            (StudioCode::AppNotActive, "Turn on the app"),
            (StudioCode::NoGrant, "Approve the show in Studio"),
        ] {
            assert!(status_action(Some(&code), None).starts_with(action));
        }
        assert_eq!(
            status_action(Some(&StudioCode::BadStatus), Some("publisher detail")),
            "publisher detail"
        );
        assert_eq!(
            status_action(
                Some(&StudioCode::Other("future".into())),
                Some("future detail")
            ),
            "future detail"
        );
    }
}

#[cfg(test)]
mod command_tests {
    use super::*;

    #[test]
    fn t20_studio_commands_show_running_actions_and_keep_status_reports() {
        let input = EventTargetInput {
            name: "target".into(),
            event_id: "event".into(),
            studio: StudioStatusRead::NotAvailable,
        };
        for operation in [StudioOperation::Connect, StudioOperation::End] {
            let mut row = StudioTargetDisplay::from_input(&input, false, "show-1", Some("guid"));
            assert_eq!(row.title, "Studio");
            assert_eq!(row.target_label, "Publisher target target");
            let report = row.status.report.clone();
            row.with_command_feedback(&StudioCommandFeedback {
                operation,
                running: true,
                report: "Command started.".into(),
            });
            assert!(row.connect.disabled());
            assert_eq!(row.end.disabled(), operation != StudioOperation::End);
            assert_eq!(row.status.report, report);
            assert_eq!(row.command_report.as_deref(), Some("Command started."));
            if operation == StudioOperation::End {
                assert_eq!(
                    row.status.state,
                    StudioDisplayState::Available(StudioState::Ending)
                );
                assert_eq!(row.status.badge.label, "Ending");
                assert_eq!(row.end.label, "Cancel End show in Studio");
                assert_eq!(
                    row.end.a11y_label,
                    "Cancel End show in Studio: publisher target target"
                );
            } else {
                assert_eq!(row.connect.label, "Connecting to Studio…");
            }
        }
    }
}
