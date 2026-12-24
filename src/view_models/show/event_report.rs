//! Timestamped Event reports with concrete subjects and outcomes (ADRs 0113/0063).

use chrono::{DateTime, Utc};

use crate::localization::{label, message, Value};

use super::{
    feed_tag_for_event, EventCommandState, EventControlIntent, EventRegistryStatus,
    EventSectionInput, EventSelectionInput, EventState, EventTargetListInput,
};

/// Response facts supplied by the command boundary, never parsed from error text.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum EventCheckResponse {
    #[default]
    Unclassified,
    NoResponse,
    Http(u16),
    SaveFailed(EventState),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EventReportOperation {
    Registration,
    Selection,
    Check,
    TargetRead,
    TargetMutation,
}

/// Only the latest recorded result per operation, retained within this app session.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(super) struct EventReport {
    entries: Vec<EventReportEntry>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct EventReportEntry {
    at: DateTime<Utc>,
    operation: EventReportOperation,
    result: EventCommandState,
    event: Option<EventSelectionInput>,
    response: EventCheckResponse,
    publisher: String,
    target: String,
    target_detail: String,
    intent: Option<EventControlIntent>,
}

impl EventSectionInput {
    pub(crate) fn record_event_report(
        &mut self,
        operation: EventReportOperation,
        at: DateTime<Utc>,
    ) {
        self.record_event_report_for(operation, at, self.selected_event.clone());
    }

    pub(crate) fn record_event_report_for(
        &mut self,
        operation: EventReportOperation,
        at: DateTime<Utc>,
        event: Option<EventSelectionInput>,
    ) {
        let result = match operation {
            EventReportOperation::Registration => &self.feedback.registration,
            EventReportOperation::Selection => &self.feedback.selection,
            EventReportOperation::Check => &self.feedback.check,
            EventReportOperation::TargetRead => &self.feedback.target_read,
            EventReportOperation::TargetMutation => &self.feedback.target_mutation,
        };
        let entry = EventReportEntry {
            at,
            operation,
            result: result.clone(),
            event,
            response: self.feedback.check_response,
            publisher: self.context.clone(),
            target: self.attach_target_name.clone(),
            target_detail: target_description(self),
            intent: self.feedback.active_action,
        };
        self.feedback
            .report
            .entries
            .retain(|entry| entry.operation != operation);
        if entry.result != EventCommandState::Idle {
            self.feedback.report.entries.push(entry);
        }
    }
}

impl EventSectionInput {
    /// The time and the words of each recorded report, the oldest first.
    /// The words are the sentences of the report. The status bar shows
    /// them as the app event list gets them (ADR 0101 Decision 7).
    pub(crate) fn report_events(&self) -> Vec<(DateTime<Utc>, String)> {
        let mut events: Vec<_> = self
            .feedback
            .report
            .entries
            .iter()
            .map(|entry| (entry.at, entry.sentences().join(" ")))
            .filter(|(_, words)| !words.is_empty())
            .collect();
        events.sort_by_key(|(at, _)| *at);
        events
    }
}

fn time(at: DateTime<Utc>) -> String {
    at.format("%Y-%m-%d %H:%M:%S UTC").to_string()
}

fn stored_time(timestamp: i64) -> String {
    DateTime::from_timestamp(timestamp, 0)
        .map_or_else(|| label("show-report-time-unavailable").to_owned(), time)
}

fn state_key(state: EventState) -> &'static str {
    match state {
        EventState::None => "none",
        EventState::Unknown => "unknown",
        EventState::Live => "live",
        EventState::Dead => "dead",
    }
}

pub(super) fn render(input: &EventSectionInput) -> String {
    let mut lines = vec![label("show-report-saved-details").to_owned()];
    if let Some(event) = &input.selected_event {
        let event_id = event.event_id.as_str();
        let event_values = [("event", event_id.into())];
        let relay_values = [("relay", event.endpoint.as_str().into())];
        lines.push(message("show-report-selected", &event_values));
        if let Some(name) = &event.label {
            lines.push(message(
                "show-report-event-name",
                &[("name", name.as_str().into())],
            ));
        }
        let stamp = stored_time(event.created_at);
        let stored = message("show-report-stored", &event_values);
        lines.extend([
            format!("[{stamp}] {stored}"),
            message("show-report-check-endpoint", &relay_values),
            message(
                "show-report-token-location",
                &[("path", event.token_path.as_str().into())],
            ),
        ]);

        if let Some(checked) = event.last_checked_at {
            let stamp = stored_time(checked);
            let saved = message(
                "show-report-last-saved",
                &[
                    ("event", event_id.into()),
                    ("state", state_key(event.state).into()),
                ],
            );
            lines.push(format!("[{stamp}] {saved}"));
        } else {
            lines.push(message(
                "show-report-no-saved-answer",
                &[
                    ("event", event_id.into()),
                    ("relay", event.endpoint.as_str().into()),
                ],
            ));
        }
        if let Some(feed_tag) = feed_tag_for_event(event) {
            lines.push(message("show-report-feed-tag", &event_values));
            lines.push(feed_tag);
        } else {
            lines.push(message(
                "show-report-feed-tag-unavailable",
                &[
                    ("event", event_id.into()),
                    ("relay", event.endpoint.as_str().into()),
                ],
            ));
        }
    } else {
        lines.push(label("show-report-no-selection").to_owned());
    }
    lines.push(message(
        "show-report-relay-configuration",
        &[("publisher", input.context.as_str().into())],
    ));
    lines.push(message(
        "show-report-relay-target",
        &[("target", input.attach_target_name.as_str().into())],
    ));
    lines.push(target_description(input));
    if let EventRegistryStatus::Failed(detail) = &input.registry.status {
        lines.push(label("show-report-registry-failed").to_owned());
        lines.push(message(
            "show-report-technical-detail",
            &[("detail", detail.as_str().into())],
        ));
    }
    lines.push(String::new());
    if input.feedback.report.entries.is_empty() {
        lines.push(label("show-report-no-actions").to_owned());
    } else {
        lines.push(label("show-report-latest-results").to_owned());
        for entry in &input.feedback.report.entries {
            let stamp = time(entry.at);
            for sentence in entry.sentences() {
                lines.push(format!("[{stamp}] {sentence}"));
            }
            if let EventCommandState::Failed { detail } = &entry.result {
                let detail = message(
                    "show-report-technical-detail",
                    &[("detail", detail.as_str().into())],
                );
                lines.push(format!("[{stamp}] {detail}"));
            }
        }
    }
    lines.join("\n")
}

fn target_description(input: &EventSectionInput) -> String {
    let name = input.attach_target_name.trim();
    if name.is_empty() {
        return label("show-report-target-not-configured").to_owned();
    }
    let values = [("target", name.into())];
    match &input.targets {
        EventTargetListInput::Loaded { targets } => {
            let mut matching = targets.iter().filter(|target| target.name == name);
            match (matching.next(), matching.next()) {
                (Some(target), None) => message(
                    "show-report-target-event",
                    &[
                        ("target", name.into()),
                        ("event", target.event_id.as_str().into()),
                    ],
                ),
                (None, _) => message("show-report-target-missing", &values),
                (Some(_), Some(_)) => message("show-report-target-duplicate", &values),
            }
        }
        EventTargetListInput::Unknown => message("show-report-target-unknown", &values),
        EventTargetListInput::CommandsUnavailable => {
            message("show-report-target-commands-unavailable", &values)
        }
        EventTargetListInput::NotReachable => message("show-report-target-unreachable", &values),
        EventTargetListInput::Failed { .. } => message("show-report-target-failed", &values),
    }
}

impl EventReportEntry {
    fn subject_values(&self) -> [(&'static str, Value<'_>); 3] {
        let (subject, event, relay) = match &self.event {
            Some(event) => ("event", event.event_id.as_str(), event.endpoint.as_str()),
            None => ("none", "", ""),
        };
        [
            ("subject", subject.into()),
            ("event", event.into()),
            ("relay", relay.into()),
        ]
    }

    fn sentences(&self) -> Vec<String> {
        let subject = self.subject_values();
        let publisher = [("publisher", self.publisher.as_str().into())];
        match (&self.operation, &self.result) {
            (_, EventCommandState::Idle) => vec![],
            (EventReportOperation::Registration, EventCommandState::Working) => {
                vec![label("show-report-registration-working").to_owned()]
            }
            (EventReportOperation::Registration, EventCommandState::Succeeded) => {
                let mut lines = vec![message("show-report-registration-succeeded", &subject)];
                if let Some(event) = &self.event {
                    lines.push(message(
                        "show-report-registration-token-saved",
                        &[
                            ("event", event.event_id.as_str().into()),
                            ("path", event.token_path.as_str().into()),
                        ],
                    ));
                }
                lines
            }
            (EventReportOperation::Registration, EventCommandState::Failed { .. }) => {
                vec![label("show-report-registration-failed").to_owned()]
            }
            (EventReportOperation::Selection, EventCommandState::Working) => {
                vec![message("show-report-selection-working", &subject)]
            }
            (EventReportOperation::Selection, EventCommandState::Succeeded) => {
                vec![message("show-report-selection-succeeded", &subject)]
            }
            (EventReportOperation::Selection, EventCommandState::Failed { .. }) => {
                vec![message("show-report-selection-failed", &subject)]
            }
            (EventReportOperation::Check, EventCommandState::Working) => {
                vec![message("show-report-check-working", &subject)]
            }
            (EventReportOperation::Check, EventCommandState::Succeeded) => self.checked_event(),
            (EventReportOperation::Check, EventCommandState::Failed { .. }) => self.failed_check(),
            (EventReportOperation::TargetRead, EventCommandState::Working) => {
                vec![message("show-report-target-read-working", &publisher)]
            }
            (EventReportOperation::TargetRead, EventCommandState::Succeeded) => vec![
                message("show-report-target-read-succeeded", &publisher),
                self.target_detail.clone(),
            ],
            (EventReportOperation::TargetRead, EventCommandState::Failed { .. }) => vec![message(
                "show-report-target-read-failed",
                &[
                    ("target", self.target.as_str().into()),
                    ("publisher", self.publisher.as_str().into()),
                ],
            )],
            (EventReportOperation::TargetMutation, result) => self.target_action(result),
        }
    }

    fn checked_event(&self) -> Vec<String> {
        let Some(event) = &self.event else {
            return vec![];
        };
        let values = self.subject_values();
        let answer = match event.state {
            EventState::Live => message("show-report-check-live", &values),
            EventState::Dead => message("show-report-check-dead", &values),
            EventState::Unknown | EventState::None => {
                message("show-report-check-unconfirmed", &values)
            }
        };
        vec![
            answer,
            message(
                "show-report-check-saved",
                &[
                    ("event", event.event_id.as_str().into()),
                    ("state", state_key(event.state).into()),
                ],
            ),
        ]
    }

    fn failed_check(&self) -> Vec<String> {
        let values = self.subject_values();
        let answer = match self.response {
            EventCheckResponse::NoResponse => message("show-report-check-no-response", &values),
            EventCheckResponse::Http(status) => {
                let [subject, event, relay] = values;
                let http_values = [subject, event, relay, ("status", status.to_string().into())];
                if (200..300).contains(&status) {
                    message("show-report-check-unreadable", &http_values)
                } else {
                    message("show-report-check-http-failed", &http_values)
                }
            }
            EventCheckResponse::SaveFailed(EventState::Live) => {
                message("show-report-check-save-live-failed", &values)
            }
            EventCheckResponse::SaveFailed(EventState::Dead) => {
                message("show-report-check-save-dead-failed", &values)
            }
            EventCheckResponse::SaveFailed(EventState::None | EventState::Unknown) => {
                message("show-report-check-save-unconfirmed-failed", &values)
            }
            EventCheckResponse::Unclassified => message("show-report-check-incomplete", &values),
        };
        let mut lines = vec![answer];
        if matches!(
            self.response,
            EventCheckResponse::Http(_) | EventCheckResponse::NoResponse
        ) {
            if let Some(event) = &self.event {
                lines.push(message(
                    "show-report-check-kept",
                    &[
                        ("event", event.event_id.as_str().into()),
                        ("state", state_key(event.state).into()),
                    ],
                ));
            }
        }
        lines
    }

    fn target_action(&self, result: &EventCommandState) -> Vec<String> {
        let [subject, event, _] = self.subject_values();
        let values = [
            subject,
            event,
            ("target", self.target.as_str().into()),
            ("publisher", self.publisher.as_str().into()),
        ];
        let detach = self.intent == Some(EventControlIntent::Detach);
        let sentence = match (detach, result) {
            (false, EventCommandState::Working) => message("show-report-attach-working", &values),
            (false, EventCommandState::Succeeded) => {
                message("show-report-attach-succeeded", &values)
            }
            (false, EventCommandState::Failed { .. }) => {
                message("show-report-attach-failed", &values)
            }
            (true, EventCommandState::Working) => message("show-report-detach-working", &values),
            (true, EventCommandState::Succeeded) => {
                message("show-report-detach-succeeded", &values)
            }
            (true, EventCommandState::Failed { .. }) => {
                message("show-report-detach-failed", &values)
            }
            (_, EventCommandState::Idle) => return vec![],
        };
        vec![sentence]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view_models::show::{
        EventCommandFeedback, EventKind, EventRegistryInput, EventTargetInput,
    };

    fn example() -> EventSectionInput {
        EventSectionInput {
            publisher_instance: String::new(),
            liveness_confirmed: true,
            registry: EventRegistryInput::default(),
            context: "Fixture publisher".to_owned(),
            request: 0,
            feedback: EventCommandFeedback::default(),
            selected_event: Some(EventSelectionInput {
                show_feed_guid: None,
                kind: EventKind::Created,
                created_at: 1,
                last_checked_at: Some(2),
                label: None,
                event_id: "event-one".to_owned(),
                endpoint: "https://relay.example".to_owned(),
                token_path: "/tmp/event-one.token".to_owned(),
                state: EventState::Live,
                token_file_missing: false,
            }),
            targets: EventTargetListInput::Loaded {
                targets: vec![EventTargetInput {
                    name: "default".to_owned(),
                    event_id: "event-one".to_owned(),
                }],
            },
            attach_target_name: "default".to_owned(),
            remote_host: false,
        }
    }

    fn at(second: u32) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(&format!("2026-09-10T14:23:{second:02}Z"))
            .unwrap()
            .with_timezone(&Utc)
    }

    #[test]
    fn adr_0162_event_report_uses_complete_sentences_for_each_subject() {
        let failure = || EventCommandState::Failed {
            detail: "fixture".to_owned(),
        };
        let cases = [
            (
                EventReportOperation::Registration,
                EventCommandState::Succeeded,
                vec![
                    "App created event event-one at relay https://relay.example.",
                    "App saved the token for event event-one at /tmp/event-one.token.",
                ],
                "App created an event at the configured relay.",
            ),
            (
                EventReportOperation::Selection,
                EventCommandState::Working,
                vec!["App is saving event event-one as your selected event."],
                "App is saving your event selection.",
            ),
            (
                EventReportOperation::Selection,
                EventCommandState::Succeeded,
                vec!["App saved event event-one as your selected event."],
                "App saved your event selection.",
            ),
            (
                EventReportOperation::Selection,
                failure(),
                vec!["App could not save event event-one as your selected event."],
                "App could not save your event selection.",
            ),
            (
                EventReportOperation::Check,
                EventCommandState::Working,
                vec!["App started checking whether relay https://relay.example still has event event-one. App is waiting for the result."],
                "App started checking whether the configured relay still has the selected event. App is waiting for the result.",
            ),
        ];
        for (operation, result, with_event, without_event) in cases {
            let mut input = example();
            match operation {
                EventReportOperation::Registration => input.feedback.registration = result,
                EventReportOperation::Selection => input.feedback.selection = result,
                EventReportOperation::Check => input.feedback.check = result,
                _ => unreachable!(),
            }
            input.record_event_report(operation, at(1));
            assert_eq!(input.feedback.report.entries[0].sentences(), with_event);
            input.record_event_report_for(operation, at(2), None);
            assert_eq!(
                input.feedback.report.entries[0].sentences(),
                [without_event]
            );
        }
    }

    #[test]
    fn adr_0162_event_report_check_failures_use_complete_subjects_and_http_codes() {
        for (response, with_event, without_event) in [
            (
                EventCheckResponse::NoResponse,
                "App received no HTTP response from relay https://relay.example for event event-one.",
                "App received no HTTP response from the configured relay for the selected event.",
            ),
            (
                EventCheckResponse::Http(200),
                "Relay https://relay.example answered HTTP 200 for event event-one, but the app could not read its metadata.",
                "The configured relay answered HTTP 200 for the selected event, but the app could not read its metadata.",
            ),
            (
                EventCheckResponse::Http(1000),
                "Relay https://relay.example answered HTTP 1000 for event event-one. App could not confirm whether the relay still has this event.",
                "The configured relay answered HTTP 1000 for the selected event. App could not confirm whether the relay still has this event.",
            ),
            (
                EventCheckResponse::SaveFailed(EventState::Live),
                "Relay https://relay.example returned metadata for event event-one. App could not finish saving that answer.",
                "The configured relay returned metadata for the selected event. App could not finish saving that answer.",
            ),
            (
                EventCheckResponse::SaveFailed(EventState::Dead),
                "Relay https://relay.example reported event event-one missing (HTTP 404). App could not finish saving that answer.",
                "The configured relay reported the selected event missing (HTTP 404). App could not finish saving that answer.",
            ),
            (
                EventCheckResponse::SaveFailed(EventState::Unknown),
                "App could not save the relay answer for event event-one.",
                "App could not save the relay answer for the selected event.",
            ),
            (
                EventCheckResponse::Unclassified,
                "App could not complete the check for event event-one at relay https://relay.example.",
                "App could not complete the check for the selected event at the configured relay.",
            ),
        ] {
            let mut input = example();
            input.feedback.check = EventCommandState::Failed {
                detail: "fixture".to_owned(),
            };
            input.feedback.check_response = response;
            input.record_event_report(EventReportOperation::Check, at(1));
            assert_eq!(input.feedback.report.entries[0].sentences()[0], with_event);
            input.record_event_report_for(EventReportOperation::Check, at(2), None);
            assert_eq!(input.feedback.report.entries[0].sentences(), [without_event]);
        }
    }

    #[test]
    fn adr_0162_event_report_uses_each_state_in_complete_sentences() {
        for (state, expected) in [
            (EventState::None, "No event"),
            (EventState::Unknown, "Unknown"),
            (EventState::Live, "Live"),
            (EventState::Dead, "Dead"),
        ] {
            let mut input = example();
            input.selected_event.as_mut().unwrap().state = state;
            input.feedback.check = EventCommandState::Succeeded;
            input.record_event_report(EventReportOperation::Check, at(3));
            let report = render(&input);
            assert!(report.lines().any(|line| line
                == format!(
                    "[1970-01-01 00:00:02 UTC] App last saved event event-one as {expected}."
                )));
            assert_eq!(
                input.feedback.report.entries[0].sentences()[1],
                format!("App saved event event-one as {expected}."),
            );
            input.feedback.check = EventCommandState::Failed {
                detail: "fixture".to_owned(),
            };
            input.feedback.check_response = EventCheckResponse::NoResponse;
            input.record_event_report(EventReportOperation::Check, at(4));
            assert_eq!(
                input.feedback.report.entries[0].sentences()[1],
                format!("App kept the saved status of event event-one as {expected}."),
            );
        }
    }

    #[test]
    fn adr_0162_event_report_target_mutations_use_complete_sentences() {
        let failure = EventCommandState::Failed {
            detail: "restart failed".to_owned(),
        };
        for (intent, result, with_event, without_event) in [
            (
                EventControlIntent::Attach,
                EventCommandState::Working,
                "App asked to attach event event-one to target default on relay sender Fixture publisher and restart the relay sender. App is waiting for the result.",
                "App asked to attach the selected event to target default on relay sender Fixture publisher and restart the relay sender. App is waiting for the result.",
            ),
            (
                EventControlIntent::Attach,
                EventCommandState::Succeeded,
                "Relay sender accepted the request to attach event event-one to target default on relay sender Fixture publisher and restart. Its current service badge reports whether it is running.",
                "Relay sender accepted the request to attach the selected event to target default on relay sender Fixture publisher and restart. Its current service badge reports whether it is running.",
            ),
            (
                EventControlIntent::Attach,
                failure.clone(),
                "App could not finish the request to attach event event-one to target default on relay sender Fixture publisher and restart the relay sender. The target may already have changed.",
                "App could not finish the request to attach the selected event to target default on relay sender Fixture publisher and restart the relay sender. The target may already have changed.",
            ),
            (
                EventControlIntent::Detach,
                EventCommandState::Working,
                "App asked to remove event event-one from target default on relay sender Fixture publisher and restart the relay sender. App is waiting for the result.",
                "App asked to remove the selected event from target default on relay sender Fixture publisher and restart the relay sender. App is waiting for the result.",
            ),
            (
                EventControlIntent::Detach,
                EventCommandState::Succeeded,
                "Relay sender accepted the request to remove event event-one from target default on relay sender Fixture publisher and restart. Its current service badge reports whether it is running.",
                "Relay sender accepted the request to remove the selected event from target default on relay sender Fixture publisher and restart. Its current service badge reports whether it is running.",
            ),
            (
                EventControlIntent::Detach,
                failure,
                "App could not finish the request to remove event event-one from target default on relay sender Fixture publisher and restart the relay sender. The target may already have changed.",
                "App could not finish the request to remove the selected event from target default on relay sender Fixture publisher and restart the relay sender. The target may already have changed.",
            ),
        ] {
            let mut input = example();
            input.feedback.active_action = Some(intent);
            input.feedback.target_mutation = result;
            input.record_event_report(EventReportOperation::TargetMutation, at(1));
            assert_eq!(input.feedback.report.entries[0].sentences(), [with_event]);
            input.record_event_report_for(EventReportOperation::TargetMutation, at(2), None);
            assert_eq!(input.feedback.report.entries[0].sentences(), [without_event]);
        }
    }

    /// R19-06: the diagnostics show the two tags, Socket.IO first, on the lines after the heading.
    #[test]
    fn adr_0059_task_019_diagnostics_show_url_tag_after_heading() {
        let mut input = example();
        input.selected_event.as_mut().unwrap().event_id = "event&one".to_owned();
        let report = render(&input);
        let lines: Vec<&str> = report.lines().collect();
        let heading = lines
            .iter()
            .position(|line| *line == "Feed tag for event event&one:")
            .expect("feed tag heading");
        assert_eq!(
            lines[heading + 1],
            "<podcast:liveValue uri=\"https://relay.example/event?event_id=event%26one\" \
             protocol=\"socket.io\"/>"
        );
        assert_eq!(
            lines[heading + 2],
            "<podcast:liveValue uri=\"https://relay.example/v1/liveitems/event&amp;one\" \
             protocol=\"musicindex\"/>"
        );
    }

    /// Situational ADR 0063: recorded times and subjects survive later projection and copying.
    #[test]
    fn event_report_times_subjects_and_idle_rows_are_honest() {
        let mut input = example();
        let empty = render(&input);
        assert!(!empty.contains("Not requested") && !empty.contains("Liveness"));
        input.feedback.registration = EventCommandState::Succeeded;
        input.record_event_report(EventReportOperation::Registration, at(1));
        input.feedback.selection = EventCommandState::Succeeded;
        input.record_event_report(EventReportOperation::Selection, at(2));
        input.feedback.check = EventCommandState::Working;
        input.record_event_report(EventReportOperation::Check, at(3));
        input.feedback.check = EventCommandState::Failed {
            detail: "fixture HTTP body".to_owned(),
        };
        input.feedback.check_response = EventCheckResponse::Http(503);
        input.record_event_report(EventReportOperation::Check, at(5));
        let report = render(&input);
        assert!(report.contains("[2026-09-10 14:23:01 UTC] App created event event-one at relay"));
        assert!(report.contains(
            "[2026-09-10 14:23:02 UTC] App saved event event-one as your selected event."
        ));
        assert!(report.contains("[2026-09-10 14:23:05 UTC] Relay"));
        assert!(!report.contains("14:23:03"));
        assert_eq!(input.feedback.report.entries.len(), 3);
        assert_eq!(render(&input), report);
        assert!(report.contains(
            "<podcast:liveValue uri=\"https://relay.example/event?event_id=event-one\" \
             protocol=\"socket.io\"/>"
        ));
        input.selected_event.as_mut().unwrap().event_id = "event-two".to_owned();
        let later = render(&input);
        assert!(later.contains("App selected event event-two."));
        assert!(later.contains("14:23:01 UTC] App created event event-one"));
        input.feedback = EventCommandFeedback::default();
        let restarted = render(&input);
        assert!(!restarted.contains("App created") && !restarted.contains("Not requested"));
        assert!(restarted.contains("no recorded event actions"));
    }

    /// Situational ADR 0113: HTTP replies, missing replies, invalid data, and save failures differ.
    #[test]
    fn event_report_check_failures_use_typed_response_facts() {
        for (response, expected, unchanged) in [
            (EventCheckResponse::Http(503), "answered HTTP 503", true),
            (
                EventCheckResponse::NoResponse,
                "received no HTTP response",
                true,
            ),
            (
                EventCheckResponse::Http(200),
                "could not read its metadata",
                true,
            ),
            (
                EventCheckResponse::SaveFailed(EventState::Live),
                "returned metadata",
                false,
            ),
            (
                EventCheckResponse::SaveFailed(EventState::Dead),
                "missing (HTTP 404)",
                false,
            ),
            (
                EventCheckResponse::Unclassified,
                "could not complete the check",
                false,
            ),
        ] {
            let mut input = example();
            input.feedback.check = EventCommandState::Failed {
                detail: "misleading HTTP 999 technical detail".to_owned(),
            };
            input.feedback.check_response = response;
            input.record_event_report(EventReportOperation::Check, at(7));
            let report = render(&input);
            assert!(report.contains(expected), "{report}");
            assert_eq!(report.contains("App kept the saved status"), unchanged);
            assert!(!report.contains("answered HTTP 999"));
            assert!(report.contains("Technical detail: misleading HTTP 999"));
            assert!(report.find(expected).unwrap() < report.find("Technical detail:").unwrap());
        }
    }

    /// Situational ADR 0113: a missing event is a successful answer, not an unreachable relay.
    #[test]
    fn event_report_success_names_the_answer_and_saved_state() {
        for (state, answer, saved) in [
            (
                EventState::Live,
                "returned metadata for event event-one",
                "as Live",
            ),
            (
                EventState::Dead,
                "reported event event-one missing (HTTP 404)",
                "as Dead",
            ),
        ] {
            let mut input = example();
            input.selected_event.as_mut().unwrap().state = state;
            input.feedback.check = EventCommandState::Succeeded;
            input.record_event_report(EventReportOperation::Check, at(8));
            let report = render(&input);
            assert!(report.contains(answer) && report.contains(saved));
            assert!(!report.contains("could not") && !report.contains("HTTP 503"));
        }
    }

    /// Situational ADR 0113: reports name the configured target and explain partial command failures.
    #[test]
    fn event_report_target_results_name_configuration_and_consequences() {
        let mut input = example();
        input.targets = EventTargetListInput::Loaded {
            targets: vec![EventTargetInput {
                name: "unused".to_owned(),
                event_id: "event-one".to_owned(),
            }],
        };
        input.feedback.target_read = EventCommandState::Succeeded;
        input.record_event_report(EventReportOperation::TargetRead, at(9));
        assert!(render(&input).contains("Relay sender has no target named default."));
        input.feedback.active_action = Some(EventControlIntent::Attach);
        input.feedback.target_mutation = EventCommandState::Failed {
            detail: "restart failed".to_owned(),
        };
        input.record_event_report(EventReportOperation::TargetMutation, at(10));
        let report = render(&input);
        assert!(report.contains("attach event event-one to target default"));
        assert!(report.contains("target may already have changed"));
        input.feedback.active_action = Some(EventControlIntent::Detach);
        input.feedback.target_mutation = EventCommandState::Succeeded;
        input.record_event_report(EventReportOperation::TargetMutation, at(11));
        assert!(render(&input).contains("remove event event-one from target default"));
    }
}
