//! The Inbox page view model (ADR 0089 Decision 3).
//!
//! The Inbox holds what needs a decision before a show. It has three
//! sections, in this sequence: Tracks, Updates and Setup. A section with no
//! item is absent. The Tracks rows are projected by `library.rs`, because
//! they keep their selection and row actions. This module owns the section
//! order, the counts, the Updates and Setup items, and the order of the
//! problem tracks. It carries no renderer type.

#![warn(clippy::pedantic)]

use crate::application::queries::broadcast::BroadcastReadinessTrack;
use crate::localization;
use crate::runtime::TagUpdateSnapshot;
use crate::view_models::startup::capabilities::CapabilityActionDisplay;
use crate::view_models::tag_update::{self, TagUpdateReportLine};

/// One section of the Inbox (ADR 0089 Decision 3). The order of the
/// variants is the order of the sections.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum InboxSection {
    Tracks,
    Updates,
    Setup,
}

impl InboxSection {
    /// The visible section title.
    #[must_use]
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Tracks => localization::label("shell-inbox-tracks-title"),
            Self::Updates => localization::label("shell-inbox-updates-title"),
            Self::Setup => localization::label("shell-inbox-setup-title"),
        }
    }
}

/// A section that holds at least one item, with its item count.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct InboxSectionDisplay {
    pub(crate) section: InboxSection,
    pub(crate) title: &'static str,
    pub(crate) count: usize,
}

/// The kind of an Updates item. The kind names the existing action that the
/// item opens (ADR 0089 Decision 3, Updates).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum InboxUpdateKind {
    /// Feeds with changes. The item opens "Apply updates".
    FeedUpdates,
    /// Files whose tags differ from the stored metadata. The item opens the
    /// "Update n file(s)" popup (ADR 0076 Decision 8).
    TagUpdates,
    /// The full report of the last tag write.
    TagWriteReport,
    /// The Studio result reports (ADR 0123 Decisions 2 and 11).
    StudioReport,
}

impl InboxUpdateKind {
    /// Whether the command writes stored data. The renderer maps the result
    /// to a role through `ControlStyle::by_result` (musicindex ADR 0042
    /// R-ACT-4).
    #[must_use]
    pub(crate) const fn changes_stored_data(self) -> bool {
        matches!(self, Self::FeedUpdates)
    }
}

/// One item of the Updates section. Its count is the number of feeds, files or reports.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct InboxUpdateItem {
    pub(crate) kind: InboxUpdateKind,
    /// The visible sentence of the item.
    pub(crate) text: String,
    /// The number of feeds, files or reports of the item.
    pub(crate) count: usize,
    /// The label of the item's action button.
    pub(crate) button_label: String,
    /// The accessibility label of the action button.
    pub(crate) a11y_label: String,
    /// `true` while the source of the item runs its own action, so the
    /// button renders unavailable (ADR 0089 Decision 3).
    pub(crate) disabled: bool,
    pub(crate) report: Option<InboxTagWriteReport>,
}

/// The full report of the last tag write in the Inbox (ADR 0119 Decision 3).
/// The summary gives the recorded finish time.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct InboxTagWriteReport {
    pub(crate) summary: String,
    pub(crate) lines: Vec<TagUpdateReportLine>,
    /// The `writes_ended` count of the write. Dismiss keeps it.
    pub(crate) write_count: u64,
}

/// The report of the last tag write, or `None` when no write ended or the
/// operator dismissed the report of that write (ADR 0119 Decision 3). A
/// scan error gives no report.
#[must_use]
pub(crate) fn tag_write_report(
    snapshot: Option<&TagUpdateSnapshot>,
    dismissed_write_count: Option<u64>,
) -> Option<InboxTagWriteReport> {
    let snapshot = snapshot?;
    if snapshot.writes_ended == 0
        || dismissed_write_count == Some(snapshot.writes_ended)
        || (snapshot.last_write.is_none() && snapshot.write_error.is_none())
    {
        return None;
    }
    let display = tag_update::report(Some(snapshot), false)?;
    Some(InboxTagWriteReport {
        summary: display.summary,
        lines: display.lines,
        write_count: snapshot.writes_ended,
    })
}

/// One item of the Setup section: a capability issue that a show needs. Its
/// action is the existing repair action of that issue (ADR 0066).
#[derive(Clone, Debug)]
pub(crate) struct InboxSetupItem {
    /// The visible sentence of the item.
    pub(crate) text: String,
    /// The repair action, with its label and typed availability.
    pub(crate) action: CapabilityActionDisplay,
}

/// The Inbox page view model (ADR 0089 Decision 3).
#[derive(Clone, Debug, Default)]
pub(crate) struct InboxPageVm {
    track_count: usize,
    updates: Vec<InboxUpdateItem>,
    setup: Vec<InboxSetupItem>,
}

impl InboxPageVm {
    /// Gives the page from its three parts.
    #[must_use]
    pub(crate) fn new(
        track_count: usize,
        updates: Vec<InboxUpdateItem>,
        setup: Vec<InboxSetupItem>,
    ) -> Self {
        Self {
            track_count,
            updates,
            setup,
        }
    }

    /// The sections that hold an item, in sequence. A section with no item
    /// is absent.
    #[must_use]
    pub(crate) fn sections(&self) -> Vec<InboxSectionDisplay> {
        [
            (InboxSection::Tracks, self.track_count),
            (InboxSection::Updates, self.update_count()),
            (InboxSection::Setup, self.setup.len()),
        ]
        .into_iter()
        .filter(|(_, count)| *count > 0)
        .map(|(section, count)| InboxSectionDisplay {
            section,
            title: section.title(),
            count,
        })
        .collect()
    }

    /// The number of items that need a decision. Each track is one item, each
    /// setup issue is one item. Tag reports count as one update item.
    /// The sidebar count is this number (ADR 0089 Decision 3).
    #[must_use]
    pub(crate) fn item_count(&self) -> usize {
        self.track_count + self.update_count() + self.setup.len()
    }

    /// The Updates items.
    #[must_use]
    pub(crate) fn updates(&self) -> &[InboxUpdateItem] {
        &self.updates
    }

    /// The Setup items.
    #[must_use]
    pub(crate) fn setup(&self) -> &[InboxSetupItem] {
        &self.setup
    }

    fn update_count(&self) -> usize {
        self.updates.iter().map(|item| item.count).sum()
    }
}

/// The Updates items of the feed updates and the tag updates. A source with
/// no change gives no item. `feed_busy` is `true` while a feed check or an
/// update runs. `tag_writing` is `true` while a tag confirm writes files.
#[must_use]
pub(crate) fn update_items(
    stale_feed_count: usize,
    feed_busy: bool,
    tag_file_count: usize,
    tag_writing: bool,
    tag_report: Option<InboxTagWriteReport>,
) -> Vec<InboxUpdateItem> {
    let mut items = Vec::new();
    if stale_feed_count > 0 {
        let values = [("count", stale_feed_count.into())];
        items.push(InboxUpdateItem {
            kind: InboxUpdateKind::FeedUpdates,
            text: localization::message("shell-inbox-feed-updates-text", &values),
            count: stale_feed_count,
            button_label: localization::label("shell-inbox-feed-updates-button").to_owned(),
            a11y_label: localization::message("shell-inbox-feed-updates-accessible", &values),
            disabled: feed_busy,
            report: None,
        });
    }
    if tag_file_count > 0 {
        let values = [("count", tag_file_count.into())];
        items.push(InboxUpdateItem {
            kind: InboxUpdateKind::TagUpdates,
            text: localization::message("shell-inbox-tag-updates-text", &values),
            count: tag_file_count,
            button_label: localization::message("shell-inbox-tag-updates-button", &values),
            a11y_label: localization::message("shell-inbox-tag-updates-accessible", &values),
            disabled: tag_writing,
            report: None,
        });
    }
    if let Some(report) = tag_report {
        items.push(InboxUpdateItem {
            kind: InboxUpdateKind::TagWriteReport,
            text: report.summary.clone(),
            count: 1,
            button_label: localization::label("shell-inbox-tag-report-button").to_owned(),
            a11y_label: localization::label("shell-inbox-tag-report-accessible").to_owned(),
            disabled: false,
            report: Some(report),
        });
    }
    items
}

/// Orders the problem tracks of the Inbox (ADR 0089 Decision 3, Answer 3).
/// The tracks of the show playlist come first, in the playlist sequence
/// `source_track_ids`. The other tracks follow in their present sequence.
/// With no session, `source_track_ids` is empty and the present sequence holds.
#[must_use]
pub(crate) fn order_problem_tracks<'a>(
    tracks: Vec<&'a BroadcastReadinessTrack>,
    source_track_ids: &[i64],
) -> Vec<&'a BroadcastReadinessTrack> {
    let mut first = Vec::new();
    for id in source_track_ids {
        if let Some(track) = tracks.iter().find(|track| track.track_id == *id) {
            if !first
                .iter()
                .any(|known: &&BroadcastReadinessTrack| known.track_id == *id)
            {
                first.push(*track);
            }
        }
    }
    let rest = tracks
        .into_iter()
        .filter(|track| !first.iter().any(|known| known.track_id == track.track_id));
    first.iter().copied().chain(rest).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Musicindex ADR 0042 R-ACT-4: applying feed updates writes data. The
    /// tag update opens a confirmation first.
    #[test]
    fn adr_0042_feed_updates_change_stored_data_and_tag_updates_do_not() {
        assert!(InboxUpdateKind::FeedUpdates.changes_stored_data());
        assert!(!InboxUpdateKind::TagUpdates.changes_stored_data());
    }
    use crate::application::queries::broadcast::BroadcastReadinessState;

    fn track(track_id: i64, title: &str) -> BroadcastReadinessTrack {
        BroadcastReadinessTrack {
            track_id,
            title: title.to_owned(),
            artist: None,
            album: None,
            path: None,
            state: BroadcastReadinessState::NoRouteTag,
            reason: String::new(),
        }
    }

    fn ids(tracks: &[&BroadcastReadinessTrack]) -> Vec<i64> {
        tracks.iter().map(|track| track.track_id).collect()
    }

    /// ADR 0089 Decision 3, Answer 3: the tracks of the session playlist come
    /// first, in the playlist sequence.
    #[test]
    fn adr_0089_inbox_tracks_of_the_source_playlist_come_first_in_its_sequence() {
        let problems = [track(1, "a"), track(2, "b"), track(3, "c"), track(4, "d")];
        let ordered = order_problem_tracks(problems.iter().collect(), &[4, 2]);
        assert_eq!(ids(&ordered), [4, 2, 1, 3]);
    }

    /// ADR 0089 Decision 3, Answer 3: with no session, the present sequence
    /// holds, and no track has the priority.
    #[test]
    fn adr_0089_inbox_with_no_session_keeps_the_present_sequence() {
        let problems = [track(1, "a"), track(2, "b"), track(3, "c")];
        let ordered = order_problem_tracks(problems.iter().collect(), &[]);
        assert_eq!(ids(&ordered), [1, 2, 3]);
    }

    #[test]
    fn adr_0089_inbox_ignores_source_ids_that_are_not_problem_tracks() {
        let problems = [track(1, "a"), track(2, "b")];
        let ordered = order_problem_tracks(problems.iter().collect(), &[9, 2]);
        assert_eq!(ids(&ordered), [2, 1]);
    }

    /// ADR 0089 Decision 3: a section with no item is absent, and an empty
    /// Inbox has no section.
    #[test]
    fn adr_0089_inbox_sections_are_absent_when_empty() {
        let empty = InboxPageVm::default();
        assert!(empty.sections().is_empty());
        assert_eq!(empty.item_count(), 0);

        let tracks_only = InboxPageVm::new(2, Vec::new(), Vec::new());
        let sections = tracks_only.sections();
        assert_eq!(sections.len(), 1);
        assert_eq!(sections[0].section, InboxSection::Tracks);
        assert_eq!(sections[0].count, 2);
    }

    /// ADR 0089 Decision 3: the sections keep their sequence, Tracks, Updates
    /// and Setup, and the count is the sum of the items.
    #[test]
    fn adr_0089_inbox_sections_keep_sequence_and_sum_the_items() {
        let updates = update_items(2, false, 3, false, None);
        let page = InboxPageVm::new(1, updates, Vec::new());
        let sections: Vec<_> = page.sections().iter().map(|s| s.section).collect();
        assert_eq!(sections, [InboxSection::Tracks, InboxSection::Updates]);
        assert_eq!(page.item_count(), 1 + 2 + 3);
    }

    #[test]
    fn adr_0089_inbox_update_items_name_the_existing_actions() {
        let items = update_items(1, false, 1, false, None);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].kind, InboxUpdateKind::FeedUpdates);
        assert_eq!(items[0].button_label, "Apply updates");
        assert_eq!(items[0].count, 1);
        assert_eq!(items[1].kind, InboxUpdateKind::TagUpdates);
        assert_eq!(items[1].button_label, "Update 1 file");
        assert!(update_items(0, false, 0, false, None).is_empty());
        assert!(update_items(1, true, 0, false, None)[0].disabled);
    }

    #[test]
    fn adr_0162_inbox_section_titles() {
        assert_eq!(InboxSection::Tracks.title(), "Tracks");
        assert_eq!(InboxSection::Updates.title(), "Updates");
        assert_eq!(InboxSection::Setup.title(), "Setup");
    }

    #[test]
    fn adr_0162_inbox_messages_use_full_singular_and_plural_text() {
        for (count, feed, tags) in [
            (
                1,
                [
                    "1 feed has updates from Music Index.",
                    "Apply updates",
                    "Apply updates to 1 feed",
                ],
                [
                    "1 file has tags that differ from the stored metadata.",
                    "Update 1 file",
                    "Show the 1 file whose tags differ from the stored metadata",
                ],
            ),
            (
                2,
                [
                    "2 feeds have updates from Music Index.",
                    "Apply updates",
                    "Apply updates to 2 feeds",
                ],
                [
                    "2 files have tags that differ from the stored metadata.",
                    "Update 2 files",
                    "Show the 2 files whose tags differ from the stored metadata",
                ],
            ),
        ] {
            let items = update_items(count, false, count, false, None);
            assert_eq!(items.len(), 2);
            for (item, expected) in items.iter().zip([feed, tags]) {
                let actual = [
                    item.text.as_str(),
                    item.button_label.as_str(),
                    item.a11y_label.as_str(),
                ];
                assert_eq!(actual, expected);
                assert!(actual
                    .iter()
                    .all(|text| !text.contains(['\u{2068}', '\u{2069}'])));
            }
        }
    }

    /// ADR 0119 Decision 3: the tag report is one dismissible Inbox item.
    #[test]
    fn adr_0119_inbox_counts_and_projects_the_tag_report() {
        let report = InboxTagWriteReport {
            summary: "Tag update finished.".to_owned(),
            lines: vec![TagUpdateReportLine {
                text: "Wrote 1 frame to Song.".to_owned(),
                role: crate::view_models::tag_update::TagUpdateReportRole::Written,
            }],
            write_count: 1,
        };
        let items = update_items(0, false, 0, false, Some(report));

        assert_eq!(items.len(), 1);
        assert_eq!(items[0].kind, InboxUpdateKind::TagWriteReport);
        assert_eq!(items[0].count, 1);
        assert_eq!(items[0].button_label, "Dismiss");
        assert_eq!(items[0].a11y_label, "Dismiss the tag update report");
        assert!(!items[0].kind.changes_stored_data());
        assert_eq!(items[0].report.as_ref().unwrap().lines.len(), 1);
        let page = InboxPageVm::new(0, items, Vec::new());
        assert_eq!(page.item_count(), 1);
    }

    fn ended_write(writes_ended: u64) -> TagUpdateSnapshot {
        use crate::application::commands::tag_update::{
            TagUpdateWriteReport, TagUpdateWriteResult, TagUpdateWriteStatus,
        };
        TagUpdateSnapshot {
            last_write: Some(TagUpdateWriteReport {
                results: vec![TagUpdateWriteResult {
                    track_id: 1,
                    title: "Song".to_owned(),
                    status: TagUpdateWriteStatus::Written {
                        frames: 1,
                        skipped: Vec::new(),
                    },
                }],
                finished_at_us: 1_000_000_000,
            }),
            writes_ended,
            ..TagUpdateSnapshot::default()
        }
    }

    /// ADR 0119 Decision 3: Dismiss removes the report of that write, and a
    /// new write gives a new report. A scan error gives no report.
    #[test]
    fn adr_0119_dismiss_hides_the_report_until_a_new_write() {
        let first = ended_write(1);
        let report = tag_write_report(Some(&first), None).expect("a report");
        assert_eq!(report.write_count, 1);
        assert_eq!(report.lines.len(), 1);
        assert!(report.summary.contains("the app wrote 1 file"));

        assert_eq!(tag_write_report(Some(&first), Some(1)), None);
        assert!(tag_write_report(Some(&ended_write(2)), Some(1)).is_some());

        let scan_only = TagUpdateSnapshot {
            scan_error: Some("The folder is missing.".to_owned()),
            ..TagUpdateSnapshot::default()
        };
        assert_eq!(tag_write_report(Some(&scan_only), None), None);
        assert_eq!(tag_write_report(None, None), None);
    }
}
