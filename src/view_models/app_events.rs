//! The bounded list of app events (ADR 0101 Decision 7, task 008).
//!
//! The status bar shows the latest event of this list. The list holds three
//! kinds of event. The first kind is a show event report (ADRs 0113 and
//! 0063). The second kind is an event with no visible action, as musicindex
//! ADR 0026 R-NOTICE-1 item 2 names it: a feed check, a download or a tag
//! write that fails. The third kind is a removal with its undo (ADR 0131).
//! `RemovalWords` makes the words of a removal. Each other event keeps the
//! words of its owner. Each event keeps its recorded time.

#![warn(clippy::pedantic)]

use std::collections::VecDeque;

use chrono::{DateTime, Utc};

use crate::db::removal_undo::{RemovedRows, UndoResult};
use crate::view_models::show::EventSectionInput;

/// The most events that the list keeps. The oldest event goes first.
pub(crate) const APP_EVENT_LIMIT: usize = 50;

/// The part of the app that owns the words of an event.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AppEventOwner {
    /// A show event report (ADRs 0113 and 0063).
    ShowEventReport,
    /// A Studio connection report (ADR 0123 Decision 2).
    Studio,
    /// The node service list (ADR 0130).
    NodeServices,
    /// A feed check of a playlist that fails (ADR 0076).
    FeedCheck,
    /// A download that fails (ADR 0084 Decision 10).
    Download,
    /// A tag write that fails (ADR 0076 Decision 8).
    TagWrite,
    Removal,
}

/// One event of the list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AppEvent {
    pub(crate) owner: AppEventOwner,
    /// The words of the owner.
    pub(crate) words: String,
    /// The time when the owner recorded the event.
    pub(crate) at: DateTime<Utc>,
    pub(crate) undo_id: Option<u64>,
}

impl AppEvent {
    /// The Studio report in the Inbox (ADR 0123 Decision 2).
    pub(crate) fn studio_inbox_item(&self) -> Option<super::inbox::InboxUpdateItem> {
        let time = crate::view_models::format::fmt_date_time_zone(self.at.timestamp())
            .unwrap_or_else(|| self.at.to_rfc3339());
        (self.owner == AppEventOwner::Studio).then(|| super::inbox::InboxUpdateItem {
            kind: super::inbox::InboxUpdateKind::StudioReport,
            text: if self.words.starts_with(&time) {
                self.words.clone()
            } else {
                format!("{time} {}", self.words)
            },
            count: 1,
            button_label: "Dismiss".into(),
            a11y_label: "Dismiss the Studio report".into(),
            disabled: false,
            report: None,
        })
    }

    /// An event that the owner records now.
    #[must_use]
    pub(crate) fn now(owner: AppEventOwner, words: impl Into<String>) -> Self {
        Self::at(owner, words, Utc::now())
    }

    /// An event that the owner records at a given time.
    #[must_use]
    pub(crate) fn at(owner: AppEventOwner, words: impl Into<String>, at: DateTime<Utc>) -> Self {
        Self {
            owner,
            words: words.into(),
            undo_id: None,
            at,
        }
    }
}

/// The status messages of one removal (ADR 0131).
#[derive(Clone)]
pub(crate) struct RemovalWords {
    pub(crate) removed: String,
    pub(crate) restored: String,
}

impl RemovalWords {
    pub(crate) fn for_rows(rows: &RemovedRows, from_all_playlists: bool) -> Self {
        match rows {
            RemovedRows::Playlists(removal) => {
                let track = removal
                    .track_title
                    .as_deref()
                    .filter(|title| !title.trim().is_empty())
                    .map_or_else(|| "this track".to_owned(), |title| format!("\"{title}\""));
                let (subject, place) = if let [playlist] = removal.playlists.as_slice() {
                    let count = playlist.removed_count();
                    let subject = if count == 1 || from_all_playlists {
                        track
                    } else {
                        format!("{count} tracks")
                    };
                    (subject, format!("\"{}\"", playlist.name))
                } else {
                    (track, format!("{} playlists", removal.playlists.len()))
                };
                Self {
                    removed: format!("Removed {subject} from {place}."),
                    restored: format!("Put back {subject} in {place}."),
                }
            }
            RemovedRows::SavedSearch(removal) => {
                let name = &removal.search.name;
                Self {
                    removed: format!("Deleted the saved search \"{name}\"."),
                    restored: format!("Put back the saved search \"{name}\"."),
                }
            }
        }
    }

    pub(crate) fn undo_result(&self, result: Result<UndoResult, String>) -> String {
        match result {
            Ok(UndoResult::Restored) => self.restored.clone(),
            Ok(UndoResult::PlaylistChanged(name)) => {
                format!("Undo changed nothing. The playlist \"{name}\" changed after the removal.")
            }
            Ok(UndoResult::SavedSearchChanged) => {
                "Undo changed nothing. The saved searches changed after the deletion.".into()
            }
            Err(error) => format!("Undo changed nothing. {error}"),
        }
    }
}

/// The events of one app session, newest first.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct AppEventList {
    events: VecDeque<AppEvent>,
    /// The time of the newest show report that the list recorded, with the
    /// words of each report at that time. An older or equal report does not
    /// enter the list again after the list drops it.
    newest_show_report: Option<(DateTime<Utc>, Vec<String>)>,
}

impl AppEventList {
    /// Keep the write result after the next list read (ADR 0123 Decision 11).
    pub(crate) fn studio_inbox_item(&self) -> Option<super::inbox::InboxUpdateItem> {
        let items: Vec<_> = self
            .events
            .iter()
            .filter_map(AppEvent::studio_inbox_item)
            .collect();
        let mut item = items.first()?.clone();
        item.text = items
            .iter()
            .map(|item| item.text.as_str())
            .collect::<Vec<_>>()
            .join("\n\n");
        item.count = items.len();
        if items.len() > 1 {
            item.button_label = "Dismiss reports".into();
            item.a11y_label = "Dismiss the Studio reports".into();
        }
        Some(item)
    }

    /// Puts `event` first. A list of [`APP_EVENT_LIMIT`] events drops its
    /// oldest event.
    pub(crate) fn record(&mut self, event: AppEvent) {
        self.events.push_front(event);
        self.events.truncate(APP_EVENT_LIMIT);
    }

    /// Records each report of `input` that the list does not hold yet, the
    /// oldest report first. Returns the number of new events.
    pub(crate) fn record_show_reports(&mut self, input: &EventSectionInput) -> usize {
        let mut recorded = 0;
        for (at, words) in input.report_events() {
            let event = AppEvent::at(AppEventOwner::ShowEventReport, words, at);
            let seen = self
                .newest_show_report
                .as_ref()
                .is_some_and(|(newest, seen)| {
                    at < *newest || (at == *newest && seen.contains(&event.words))
                });
            if seen || self.events.contains(&event) {
                continue;
            }
            match &mut self.newest_show_report {
                Some((newest, seen)) if *newest == at => seen.push(event.words.clone()),
                _ => self.newest_show_report = Some((at, vec![event.words.clone()])),
            }
            self.record(event);
            recorded += 1;
        }
        recorded
    }

    /// The newest event.
    #[must_use]
    pub(crate) fn latest(&self) -> Option<&AppEvent> {
        self.events.front()
    }

    /// The events, newest first.
    #[cfg(test)]
    pub(crate) fn iter(&self) -> impl Iterator<Item = &AppEvent> {
        self.events.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view_models::show::{
        EventCommandFeedback, EventCommandState, EventRegistryInput, EventReportOperation,
        EventSectionInput, EventTargetListInput,
    };

    fn at(second: i64) -> DateTime<Utc> {
        DateTime::from_timestamp(1_800_000_000 + second, 0).expect("a valid time")
    }

    fn input() -> EventSectionInput {
        EventSectionInput {
            publisher_instance: String::new(),
            liveness_confirmed: true,
            registry: EventRegistryInput::default(),
            context: "Fixture publisher".to_owned(),
            request: 0,
            feedback: EventCommandFeedback::default(),
            selected_event: None,
            targets: EventTargetListInput::Unknown,
            attach_target_name: "default".to_owned(),
            remote_host: false,
        }
    }

    /// M2a: the list keeps at most 50 events, newest first.
    #[test]
    fn adr_0101_task_008_list_keeps_fifty_events_newest_first() {
        let mut list = AppEventList::default();
        for second in 0..60 {
            list.record(AppEvent {
                undo_id: None,
                owner: AppEventOwner::Download,
                words: format!("event {second}"),
                at: at(second),
            });
        }
        assert_eq!(list.iter().count(), APP_EVENT_LIMIT);
        assert_eq!(
            list.latest().map(|event| event.words.as_str()),
            Some("event 59")
        );
        let words: Vec<_> = list.iter().map(|event| event.words.clone()).collect();
        assert_eq!(words.first().map(String::as_str), Some("event 59"));
        assert_eq!(words.last().map(String::as_str), Some("event 10"));
    }

    /// M2a: a show report and a failed feed check both go into the list.
    #[test]
    fn adr_0101_task_008_show_report_and_failed_feed_check_enter_the_list() {
        let mut list = AppEventList::default();
        let mut section = input();
        section.feedback.selection = EventCommandState::Succeeded;
        section.record_event_report(EventReportOperation::Selection, at(1));
        assert_eq!(list.record_show_reports(&section), 1);
        // The same report does not enter the list a second time.
        assert_eq!(list.record_show_reports(&section), 0);
        list.record(AppEvent {
            undo_id: None,
            owner: AppEventOwner::FeedCheck,
            words: "The request to relay.test failed.".to_owned(),
            at: at(2),
        });
        let owners: Vec<_> = list.iter().map(|event| event.owner).collect();
        assert_eq!(
            owners,
            vec![AppEventOwner::FeedCheck, AppEventOwner::ShowEventReport]
        );
    }

    /// A show report that the list dropped does not enter the list again
    /// (review finding of 2026-11-16).
    #[test]
    fn adr_0101_task_008_a_dropped_show_report_does_not_enter_again() {
        let mut list = AppEventList::default();
        let mut section = input();
        section.feedback.selection = EventCommandState::Succeeded;
        section.record_event_report(EventReportOperation::Selection, at(1));
        assert_eq!(list.record_show_reports(&section), 1);
        for second in 0..60 {
            list.record(AppEvent {
                undo_id: None,
                owner: AppEventOwner::Download,
                words: format!("event {second}"),
                at: at(100 + second),
            });
        }
        assert!(list
            .iter()
            .all(|event| event.owner != AppEventOwner::ShowEventReport));
        assert_eq!(list.record_show_reports(&section), 0);
        assert_eq!(
            list.latest().map(|event| event.words.as_str()),
            Some("event 59")
        );
    }

    /// M2: the latest event gives the words of its owner and its recorded
    /// time.
    #[test]
    fn adr_0101_task_008_latest_event_keeps_owner_words_and_time() {
        let mut list = AppEventList::default();
        let mut section = input();
        section.feedback.selection = EventCommandState::Succeeded;
        section.record_event_report(EventReportOperation::Selection, at(5));
        list.record_show_reports(&section);
        let latest = list.latest().expect("an event");
        assert_eq!(latest.at, at(5));
        assert_eq!(
            latest.words,
            "App saved event the selected event as your selected event."
        );
    }

    /// ADR 0119 Decision 2: a tag write event keeps its finish time.
    #[test]
    fn adr_0119_tag_write_event_keeps_the_given_time() {
        let event = AppEvent::at(AppEventOwner::TagWrite, "The Inbox has the report.", at(12));
        assert_eq!(event.at, at(12));
    }
}

#[cfg(test)]
mod studio_tests {
    use super::*;

    #[test]
    fn adr_0123_inbox_shows_the_recorded_time_once() {
        let at = DateTime::from_timestamp(1234, 0).unwrap();
        let time = crate::view_models::format::fmt_date_time_zone(at.timestamp()).unwrap();
        let event = AppEvent::at(
            AppEventOwner::Studio,
            format!("{time}: FEED — TITLE. Refresh: Studio completed the request."),
            at,
        );
        assert_eq!(
            event
                .studio_inbox_item()
                .unwrap()
                .text
                .matches(&time)
                .count(),
            1
        );
    }

    #[test]
    fn adr_0123_inbox_keeps_a_failed_write_after_a_successful_list_read() {
        let write = AppEvent::at(
            AppEventOwner::Studio,
            "FEED — TITLE. Delete: Studio refused the change.",
            DateTime::from_timestamp(1234, 0).unwrap(),
        );
        let read = AppEvent::at(
            AppEventOwner::Studio,
            "FEED — Live item list. Refresh: Studio completed the request.",
            DateTime::from_timestamp(5678, 0).unwrap(),
        );
        let mut reports = AppEventList::default();
        reports.record(write.clone());
        assert_eq!(reports.studio_inbox_item(), write.studio_inbox_item());
        reports.record(read.clone());
        let item = reports.studio_inbox_item().unwrap();
        assert_eq!(item.count, 2);
        assert!(item.text.contains(&write.words));
        assert!(item.text.contains(&read.words));
        for at in [1234, 5678] {
            assert!(item
                .text
                .contains(&crate::view_models::format::fmt_date_time_zone(at).unwrap()));
        }
        assert!(item.text.find(&read.words).unwrap() < item.text.find(&write.words).unwrap());
        assert_eq!(item.button_label, "Dismiss reports");
        let mut library = crate::view_models::library::LibraryViewModel::new();
        library.studio_reports = reports;
        let inbox = library.inbox_page(None, None);
        assert!(inbox.updates().iter().any(|update| update == &item));
    }

    #[test]
    fn adr_0123_disconnect_report_keeps_its_words_and_time_in_the_inbox() {
        let at = DateTime::from_timestamp(1234, 0).unwrap();
        let event = AppEvent::at(
            AppEventOwner::Studio,
            super::super::show::studio::StudioSettingsVm::DISCONNECTED,
            at,
        );
        let item = event.studio_inbox_item().unwrap();
        assert!(item.text.contains("Connected apps"));
        assert!(item
            .text
            .contains(&crate::view_models::format::fmt_date_time_zone(1234).unwrap()));
        assert!(item.text.contains(&event.words));
        let mut list = AppEventList::default();
        list.record(event.clone());
        assert_eq!(list.latest(), Some(&event));
    }
}
