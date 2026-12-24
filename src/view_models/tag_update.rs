//! View model of the "Update n file(s)" button, its popup and its report
//! (ADR 0076 Decision 8, packet 004).
//!
//! The Music section renders these displays. The view model decides the
//! count, the labels, the in-use mark and each report sentence. No renderer
//! decides which file is in use or if the button is available.

#![warn(clippy::pedantic)]

use std::collections::BTreeSet;

use crate::application::commands::tag_update::{TagUpdateWriteReport, TagUpdateWriteStatus};
use crate::application::queries::tag_update::{
    TagFrameChange, TagUpdateFile, TagUpdateFileContent, TagUpdateScan,
};
use crate::audio_tags::Id3v24Edit;
use crate::db::tag_update_skips::TagUpdateSkip;
use crate::localization::{label, message};
use crate::metadata::PODCAST_VALUE_ROUTES_FRAME;
use crate::runtime::TagUpdateSnapshot;

/// The longest file or stored value that a popup line shows, in
/// characters. A longer value ends with an ellipsis.
const VALUE_PREVIEW_CHARS: usize = 80;

/// The mark of a file that the show plays or holds.
pub(crate) fn in_use_mark() -> &'static str {
    label("tag-update-in-use-mark")
}

/// The mark of a file that the scan could not read.
fn unreadable_mark() -> &'static str {
    label("tag-update-unreadable-mark")
}

/// Availability of the "Update n file(s)" button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TagUpdateAvailability {
    /// The button opens the popup.
    Available,
    /// A confirm writes files. The button waits for its result.
    Writing,
}

/// Display contract of the "Update n file(s)" button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TagUpdateButtonDisplay {
    pub(crate) button_id: &'static str,
    pub(crate) label: String,
    pub(crate) a11y_label: String,
    pub(crate) availability: TagUpdateAvailability,
    pub(crate) enabled: bool,
}

/// The number of files that the scan lists, or zero with no scan.
#[must_use]
pub(crate) fn file_count(snapshot: Option<&TagUpdateSnapshot>) -> usize {
    snapshot
        .and_then(|snapshot| snapshot.scan.as_ref())
        .map_or(0, TagUpdateScan::count)
}

/// The number of skipped changes that the scan lists, or zero with no scan.
#[must_use]
pub(crate) fn skip_count(snapshot: Option<&TagUpdateSnapshot>) -> usize {
    snapshot
        .and_then(|snapshot| snapshot.scan.as_ref())
        .map_or(0, TagUpdateScan::skip_count)
}

/// The button, or `None` when the scan lists no file and no skip.
///
/// With no file and one or more skips, the button is the control for skips
/// only (ADR 0108 Decision 4). It has the label "Skipped tag changes (n)".
#[must_use]
pub(crate) fn button(snapshot: Option<&TagUpdateSnapshot>) -> Option<TagUpdateButtonDisplay> {
    let count = file_count(snapshot);
    let snapshot_ref = snapshot?;
    let availability = if snapshot_ref.writing {
        TagUpdateAvailability::Writing
    } else {
        TagUpdateAvailability::Available
    };
    if count == 0 {
        let skips = skip_count(snapshot);
        if skips == 0 {
            return None;
        }
        let a11y_label = match availability {
            TagUpdateAvailability::Available => {
                label("tag-update-skips-button-accessible").to_owned()
            }
            TagUpdateAvailability::Writing => label("tag-update-writing-accessible").to_owned(),
        };
        return Some(TagUpdateButtonDisplay {
            button_id: "library-tag-update",
            label: message("tag-update-skips-button", &[("count", skips.into())]),
            a11y_label,
            availability,
            enabled: availability == TagUpdateAvailability::Available,
        });
    }
    let (label, a11y_label) = match availability {
        TagUpdateAvailability::Available => (
            message("tag-update-button", &[("count", count.into())]),
            message("tag-update-button-accessible", &[("count", count.into())]),
        ),
        TagUpdateAvailability::Writing => (
            message("tag-update-writing", &[("count", count.into())]),
            label("tag-update-writing-accessible").to_owned(),
        ),
    };
    Some(TagUpdateButtonDisplay {
        button_id: "library-tag-update",
        label,
        a11y_label,
        availability,
        enabled: availability == TagUpdateAvailability::Available,
    })
}

/// The state of a popup check box. The renderer maps it to the check box
/// primitive (ADR 0084 Decision 10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TagUpdateCheckState {
    Checked,
    /// Some, but not each, group of the file is selected.
    Mixed,
    NotChecked,
}

/// The target of a popup check box. The id string of a box names its target,
/// so the click handler needs no other data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TagUpdateCheck {
    /// All groups of a file.
    File(i64),
    /// One change group of a file.
    Group(i64, usize),
    /// One skipped change group of a file.
    Skip(i64, usize),
}

impl TagUpdateCheck {
    /// The element id of the check box.
    #[must_use]
    pub(crate) fn id(self) -> String {
        match self {
            Self::File(track) => format!("tag-update-file-{track}"),
            Self::Group(track, group) => format!("tag-update-group-{track}-{group}"),
            Self::Skip(track, group) => format!("tag-update-skip-{track}-{group}"),
        }
    }

    /// The target that an element id names, or `None` for another id.
    #[must_use]
    pub(crate) fn parse(id: &str) -> Option<Self> {
        let pair = |rest: &str| -> Option<(i64, usize)> {
            let (track, group) = rest.split_once('-')?;
            Some((track.parse().ok()?, group.parse().ok()?))
        };
        if let Some(rest) = id.strip_prefix("tag-update-file-") {
            return rest.parse().ok().map(Self::File);
        }
        if let Some(rest) = id.strip_prefix("tag-update-group-") {
            return pair(rest).map(|(track, group)| Self::Group(track, group));
        }
        id.strip_prefix("tag-update-skip-")
            .and_then(pair)
            .map(|(track, group)| Self::Skip(track, group))
    }
}

/// The frames of a file that one stored key shares, in the order of the
/// scan. The scan gives each such frame the same group (ADR 0108).
fn frame_groups(frames: &[TagFrameChange]) -> Vec<(usize, Vec<&TagFrameChange>)> {
    let mut groups: Vec<(usize, Vec<&TagFrameChange>)> = Vec::new();
    for frame in frames {
        match groups.iter_mut().find(|(group, _)| *group == frame.group) {
            Some((_, members)) => members.push(frame),
            None => groups.push((frame.group, vec![frame])),
        }
    }
    groups
}

/// A change group that the host can select, and its skipped mark. A file in
/// use or unreadable has no group.
fn selectable_groups(file: &TagUpdateFile) -> Vec<(usize, bool)> {
    if file.in_use {
        return Vec::new();
    }
    match &file.content {
        TagUpdateFileContent::Differs { frames, .. } => frame_groups(frames)
            .into_iter()
            .map(|(group, members)| (group, members.iter().any(|frame| frame.skipped)))
            .collect(),
        TagUpdateFileContent::Unreadable { .. } => Vec::new(),
    }
}

/// The choice of the host in the popup (ADR 0108 Decisions 1, 2 and 4).
///
/// The selection is made from one scan and keeps it. The popup, the plan
/// and the confirm all read this scan, so a later scan does not change a
/// popup that is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TagUpdateSelection {
    scan: TagUpdateScan,
    /// Each (track, group) that is not skipped and that the host did not
    /// clear.
    selected: BTreeSet<(i64, usize)>,
    /// Each (track, group) that is skipped and that the host selected.
    selected_skips: BTreeSet<(i64, usize)>,
    skipped_folded: bool,
}

impl TagUpdateSelection {
    /// Selects each group that is not skipped. Clears each skip. The section
    /// of the skips is folded, unless the scan lists no file to update.
    #[must_use]
    pub(crate) fn new(scan: &TagUpdateScan) -> Self {
        let selected = scan
            .files
            .iter()
            .flat_map(|file| {
                selectable_groups(file)
                    .into_iter()
                    .filter(|(_, skipped)| !skipped)
                    .map(|(group, _)| (file.track_id, group))
            })
            .collect();
        Self {
            skipped_folded: scan.count() > 0,
            scan: scan.clone(),
            selected,
            selected_skips: BTreeSet::new(),
        }
    }

    /// `true` when the section "Skipped (n)" is folded.
    #[must_use]
    pub(crate) fn skipped_folded(&self) -> bool {
        self.skipped_folded
    }

    pub(crate) fn toggle_skipped_folded(&mut self) {
        self.skipped_folded = !self.skipped_folded;
    }

    fn file(&self, track_id: i64) -> Option<&TagUpdateFile> {
        self.scan
            .files
            .iter()
            .find(|file| file.track_id == track_id)
    }

    /// The groups of a file that are not skipped.
    fn open_groups(&self, track_id: i64) -> Vec<usize> {
        self.file(track_id)
            .map(|file| {
                selectable_groups(file)
                    .into_iter()
                    .filter(|(_, skipped)| !skipped)
                    .map(|(group, _)| group)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Applies the click on a check box.
    pub(crate) fn toggle(&mut self, check: TagUpdateCheck) {
        match check {
            TagUpdateCheck::File(track_id) => self.toggle_file(track_id),
            TagUpdateCheck::Group(track_id, group) => self.toggle_group(track_id, group),
            TagUpdateCheck::Skip(track_id, group) => self.toggle_skip(track_id, group),
        }
    }

    pub(crate) fn toggle_group(&mut self, track_id: i64, group: usize) {
        if !self.open_groups(track_id).contains(&group) {
            return;
        }
        if !self.selected.remove(&(track_id, group)) {
            self.selected.insert((track_id, group));
        }
    }

    /// Selects each group of the file when one or more groups are cleared.
    /// In the other condition, it clears each group.
    pub(crate) fn toggle_file(&mut self, track_id: i64) {
        let groups = self.open_groups(track_id);
        if self.file_state(track_id) == TagUpdateCheckState::Checked {
            for group in groups {
                self.selected.remove(&(track_id, group));
            }
        } else {
            for group in groups {
                self.selected.insert((track_id, group));
            }
        }
    }

    pub(crate) fn toggle_skip(&mut self, track_id: i64, group: usize) {
        let skipped = self
            .file(track_id)
            .is_some_and(|file| selectable_groups(file).contains(&(group, true)));
        if !skipped {
            return;
        }
        if !self.selected_skips.remove(&(track_id, group)) {
            self.selected_skips.insert((track_id, group));
        }
    }

    /// The state of the box of a file. It covers only the groups that are
    /// not skipped.
    #[must_use]
    pub(crate) fn file_state(&self, track_id: i64) -> TagUpdateCheckState {
        let groups = self.open_groups(track_id);
        let chosen = groups
            .iter()
            .filter(|group| self.selected.contains(&(track_id, **group)))
            .count();
        if chosen == 0 {
            TagUpdateCheckState::NotChecked
        } else if chosen == groups.len() {
            TagUpdateCheckState::Checked
        } else {
            TagUpdateCheckState::Mixed
        }
    }

    #[must_use]
    pub(crate) fn group_state(&self, track_id: i64, group: usize) -> TagUpdateCheckState {
        if self.selected.contains(&(track_id, group)) {
            TagUpdateCheckState::Checked
        } else {
            TagUpdateCheckState::NotChecked
        }
    }

    #[must_use]
    pub(crate) fn skip_state(&self, track_id: i64, group: usize) -> TagUpdateCheckState {
        if self.selected_skips.contains(&(track_id, group)) {
            TagUpdateCheckState::Checked
        } else {
            TagUpdateCheckState::NotChecked
        }
    }

    /// `true` when the file has one or more groups that are not skipped, or
    /// when one or more skips are selected (ADR 0108 Decision 2.2).
    #[must_use]
    pub(crate) fn confirm_enabled(&self) -> bool {
        !self.selected_skips.is_empty()
            || self
                .scan
                .files
                .iter()
                .any(|file| selectable_groups(file).iter().any(|(_, skipped)| !skipped))
    }

    /// The files to write and the skips to record. A file in use or
    /// unreadable is not in the plan.
    #[must_use]
    pub(crate) fn confirm_plan(&self) -> (Vec<TagUpdateFile>, Vec<TagUpdateSkip>) {
        let mut files = Vec::new();
        let mut skips = Vec::new();
        for file in &self.scan.files {
            let track_id = file.track_id;
            let mut keep = BTreeSet::new();
            let mut cleared = BTreeSet::new();
            for (group, skipped) in selectable_groups(file) {
                if skipped {
                    if self.selected_skips.contains(&(track_id, group)) {
                        keep.insert(group);
                    }
                } else if self.selected.contains(&(track_id, group)) {
                    keep.insert(group);
                } else {
                    cleared.insert(group);
                }
            }
            files.extend(file.with_groups(&keep));
            skips.extend(file.skips_for_groups(&cleared));
        }
        (files, skips)
    }
}

/// Role of the mark of one popup file. The mark text states the reason, so
/// the role is never the only signal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TagUpdateMarkRole {
    InUse,
    Unreadable,
}

/// A check box of the popup. The accessible label names the file and the
/// frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TagUpdateCheckDisplay {
    /// The element id. [`TagUpdateCheck::parse`] reads it.
    pub(crate) id: String,
    pub(crate) state: TagUpdateCheckState,
    pub(crate) a11y_label: String,
}

/// One line of a popup file, with an optional check box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TagUpdateLineDisplay {
    pub(crate) text: String,
    pub(crate) check: Option<TagUpdateCheckDisplay>,
}

/// One file of the popup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TagUpdateFileDisplay {
    pub(crate) title: String,
    pub(crate) album: Option<String>,
    /// One line for each change group to write, or the read error.
    pub(crate) lines: Vec<TagUpdateLineDisplay>,
    pub(crate) mark: Option<(&'static str, TagUpdateMarkRole)>,
    /// The box of the file. A file in use or unreadable has none.
    pub(crate) check: Option<TagUpdateCheckDisplay>,
}

/// The section "Skipped (n)" of the popup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TagUpdateSkippedDisplay {
    pub(crate) id: &'static str,
    pub(crate) label: String,
    pub(crate) a11y_label: String,
    pub(crate) folded: bool,
    /// The count of skipped change groups.
    pub(crate) count: usize,
    /// One item for each file. One line for each skipped group.
    pub(crate) files: Vec<TagUpdateFileDisplay>,
}

/// Display contract of the popup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TagUpdatePopupDisplay {
    pub(crate) title: String,
    pub(crate) message: String,
    pub(crate) cancel_button_id: &'static str,
    pub(crate) cancel_label: &'static str,
    pub(crate) cancel_a11y_label: &'static str,
    pub(crate) confirm_button_id: &'static str,
    pub(crate) confirm_label: &'static str,
    pub(crate) confirm_a11y_label: String,
    pub(crate) confirm_enabled: bool,
    pub(crate) files: Vec<TagUpdateFileDisplay>,
    pub(crate) skipped: Option<TagUpdateSkippedDisplay>,
}

/// The popup of the selection, or `None` when the scan lists no file and no
/// skip. The popup reads the scan that the selection keeps.
#[must_use]
pub(crate) fn popup(selection: &TagUpdateSelection) -> Option<TagUpdatePopupDisplay> {
    let scan = &selection.scan;
    let skip_total = scan.skip_count();
    if scan.count() == 0 && skip_total == 0 {
        return None;
    }
    let visible = scan
        .files
        .iter()
        .filter(|file| match &file.content {
            TagUpdateFileContent::Unreadable { .. } => true,
            TagUpdateFileContent::Differs { frames, .. } => {
                frames.iter().any(|frame| !frame.skipped)
            }
        })
        .collect::<Vec<_>>();
    let writable = visible
        .iter()
        .filter(|file| file.has_write_action() && !file.in_use)
        .count();
    let held = visible.len() - writable;
    let skips_only = scan.count() == 0;
    let (title, mut description) = if skips_only {
        (
            label("tag-update-dialog-skips-title").to_owned(),
            label("tag-update-dialog-skips-message").to_owned(),
        )
    } else {
        (
            message("tag-update-dialog-title", &[("count", scan.count().into())]),
            message("tag-update-dialog-write", &[("count", writable.into())]),
        )
    };
    if held > 0 {
        description.push(' ');
        description.push_str(&message(
            "tag-update-dialog-held",
            &[("count", held.into())],
        ));
    }
    let planned = selection.confirm_plan().0.len();
    let skipped = (skip_total > 0).then(|| skipped_display(selection, skip_total));
    Some(TagUpdatePopupDisplay {
        title,
        message: description,
        cancel_button_id: "library-tag-update-cancel",
        cancel_label: label("show-dialog-cancel"),
        cancel_a11y_label: label("tag-update-dialog-cancel-accessible"),
        confirm_button_id: "library-tag-update-confirm",
        confirm_label: label("tag-update-dialog-confirm"),
        confirm_a11y_label: message(
            "tag-update-dialog-confirm-accessible",
            &[("count", planned.into())],
        ),
        confirm_enabled: selection.confirm_enabled(),
        files: visible
            .into_iter()
            .map(|file| file_display(selection, file))
            .collect(),
        skipped,
    })
}

fn frame_names(members: &[&TagFrameChange]) -> String {
    members
        .iter()
        .map(|frame| frame.frame_label.clone())
        .reduce(|first, next| {
            message(
                "tag-update-frame-name-pair",
                &[("first", first.into()), ("next", next.into())],
            )
        })
        .unwrap_or_default()
}

fn check_display(
    check: TagUpdateCheck,
    state: TagUpdateCheckState,
    a11y_label: String,
) -> TagUpdateCheckDisplay {
    TagUpdateCheckDisplay {
        id: check.id(),
        state,
        a11y_label,
    }
}

fn mark_of(file: &TagUpdateFile) -> Option<(&'static str, TagUpdateMarkRole)> {
    if file.in_use {
        Some((in_use_mark(), TagUpdateMarkRole::InUse))
    } else if matches!(file.content, TagUpdateFileContent::Unreadable { .. }) {
        Some((unreadable_mark(), TagUpdateMarkRole::Unreadable))
    } else {
        None
    }
}

fn file_display(selection: &TagUpdateSelection, file: &TagUpdateFile) -> TagUpdateFileDisplay {
    let track_id = file.track_id;
    let selectable = !selectable_groups(file).is_empty();
    let lines = match &file.content {
        TagUpdateFileContent::Differs {
            frames,
            shared_key_edits,
        } => frame_groups(frames)
            .into_iter()
            .filter(|(_, members)| members.iter().any(|frame| !frame.skipped))
            .map(|(group, members)| TagUpdateLineDisplay {
                text: members
                    .iter()
                    .map(|frame| frame_line(frame, shared_key_edits))
                    .collect::<Vec<_>>()
                    .join("\n"),
                check: selectable.then(|| {
                    check_display(
                        TagUpdateCheck::Group(track_id, group),
                        selection.group_state(track_id, group),
                        message(
                            "tag-update-group-check-accessible",
                            &[
                                ("frames", frame_names(&members).into()),
                                ("title", file.title.as_str().into()),
                            ],
                        ),
                    )
                }),
            })
            .collect(),
        TagUpdateFileContent::Unreadable { error } => vec![TagUpdateLineDisplay {
            text: message(
                "tag-update-unreadable-file",
                &[("error", error.as_str().into())],
            ),
            check: None,
        }],
    };
    TagUpdateFileDisplay {
        title: file.title.clone(),
        album: file.album.clone(),
        lines,
        mark: mark_of(file),
        check: selectable.then(|| {
            check_display(
                TagUpdateCheck::File(track_id),
                selection.file_state(track_id),
                message(
                    "tag-update-file-check-accessible",
                    &[("title", file.title.as_str().into())],
                ),
            )
        }),
    }
}

fn skipped_display(selection: &TagUpdateSelection, count: usize) -> TagUpdateSkippedDisplay {
    let files = selection
        .scan
        .files
        .iter()
        .filter_map(|file| {
            let TagUpdateFileContent::Differs {
                frames,
                shared_key_edits,
            } = &file.content
            else {
                return None;
            };
            let selectable = !selectable_groups(file).is_empty();
            let lines = frame_groups(frames)
                .into_iter()
                .filter(|(_, members)| members.iter().any(|frame| frame.skipped))
                .map(|(group, members)| TagUpdateLineDisplay {
                    text: members
                        .iter()
                        .map(|frame| frame_line(frame, shared_key_edits))
                        .collect::<Vec<_>>()
                        .join("\n"),
                    check: selectable.then(|| {
                        check_display(
                            TagUpdateCheck::Skip(file.track_id, group),
                            selection.skip_state(file.track_id, group),
                            message(
                                "tag-update-skip-check-accessible",
                                &[
                                    ("frames", frame_names(&members).into()),
                                    ("title", file.title.as_str().into()),
                                ],
                            ),
                        )
                    }),
                })
                .collect::<Vec<_>>();
            (!lines.is_empty()).then(|| TagUpdateFileDisplay {
                title: file.title.clone(),
                album: file.album.clone(),
                lines,
                mark: mark_of(file),
                check: None,
            })
        })
        .collect();
    TagUpdateSkippedDisplay {
        id: "library-tag-update-skipped",
        label: message("tag-update-skips-section", &[("count", count.into())]),
        a11y_label: message(
            "tag-update-skips-section-accessible",
            &[("count", count.into())],
        ),
        folded: selection.skipped_folded(),
        count,
        files,
    }
}

/// The dialog line of one frame change.
///
/// A frame can share a storage key with another frame, for example TYER
/// and TDRC share the Vorbis key DATE (ADR 0080 Decision 6). When a shared
/// key edit writes the file value again, the write keeps that value and
/// adds the expected value. The line then says "add" and "file keeps".
fn frame_line(frame: &TagFrameChange, shared_key_edits: &[(usize, Id3v24Edit)]) -> String {
    let name = if frame.frame_label == PODCAST_VALUE_ROUTES_FRAME {
        message(
            "tag-update-payment-frame-name",
            &[("frame", frame.frame_label.as_str().into())],
        )
    } else {
        frame.frame_label.clone()
    };
    let name = name.as_str();
    match (frame.expected_value.as_deref(), frame.file_value.as_deref()) {
        (None, None) => message("tag-update-frame-remove-no-value", &[("name", name.into())]),
        (None, Some(value)) => message(
            "tag-update-frame-remove",
            &[("name", name.into()), ("value", preview(value).into())],
        ),
        (Some(expected), None) => message(
            "tag-update-frame-add-no-value",
            &[
                ("name", name.into()),
                ("expected", preview(expected).into()),
            ],
        ),
        (Some(expected), Some(value)) => {
            let values = [
                ("name", name.into()),
                ("expected", preview(expected).into()),
                ("value", preview(value).into()),
            ];
            if shared_key_edits
                .iter()
                .any(|(group, edit)| *group == frame.group && edit.value == value)
            {
                message("tag-update-frame-add", &values)
            } else {
                message("tag-update-frame-change", &values)
            }
        }
    }
}

fn preview(value: &str) -> String {
    let value = value.trim();
    if value.chars().count() <= VALUE_PREVIEW_CHARS {
        return value.to_owned();
    }
    let mut short = value.chars().take(VALUE_PREVIEW_CHARS).collect::<String>();
    short.push('\u{2026}');
    short
}

/// Role of one report line. The line text states the result, so the role is
/// never the only signal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TagUpdateReportRole {
    Written,
    NotWritten,
    Failed,
}

/// One line of the report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TagUpdateReportLine {
    pub(crate) text: String,
    pub(crate) role: TagUpdateReportRole,
}

/// The report of the latest confirm and the latest scan error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TagUpdateReportDisplay {
    pub(crate) summary: String,
    pub(crate) lines: Vec<TagUpdateReportLine>,
}

/// The report, or `None` when no confirm ran and the scan had no error.
/// `request_failed` is `true` when the runtime did not accept the latest
/// confirm.
#[must_use]
pub(crate) fn report(
    snapshot: Option<&TagUpdateSnapshot>,
    request_failed: bool,
) -> Option<TagUpdateReportDisplay> {
    if request_failed {
        return Some(TagUpdateReportDisplay {
            summary: request_failure_words(),
            lines: Vec::new(),
        });
    }
    let snapshot = snapshot?;
    if let Some(error) = &snapshot.write_error {
        return Some(TagUpdateReportDisplay {
            summary: write_error_words(error),
            lines: Vec::new(),
        });
    }
    if let Some(write) = &snapshot.last_write {
        return Some(write_report(write));
    }
    scan_error_words(snapshot).map(|summary| TagUpdateReportDisplay {
        summary,
        lines: Vec::new(),
    })
}

fn write_error_words(error: &str) -> String {
    message("tag-update-write-error", &[("error", error.into())])
}

fn not_written_words(count: usize) -> String {
    message("tag-update-not-written", &[("count", count.into())])
}

/// Gives the status bar text for the latest tag write (ADR 0119 Decision 2).
/// A write error has priority over an earlier write result.
#[must_use]
pub(crate) fn event_words(snapshot: &TagUpdateSnapshot) -> Option<String> {
    let mut words = if let Some(error) = &snapshot.write_error {
        write_error_words(error)
    } else {
        let write = snapshot.last_write.as_ref()?;
        let written = write.written_count();
        let not_written = write.results.len() - written;
        let mut words = message("tag-update-event-written", &[("count", written.into())]);
        if not_written > 0 {
            words.push(' ');
            words.push_str(&not_written_words(not_written));
        }
        words
    };
    words.push(' ');
    words.push_str(label("tag-update-inbox-has-report"));
    Some(words)
}

/// The recorded finish time of the write that ended last, or `None` for a
/// write error, which has no recorded time (ADR 0119 Decision 2).
#[must_use]
pub(crate) fn event_time(snapshot: &TagUpdateSnapshot) -> Option<chrono::DateTime<chrono::Utc>> {
    if snapshot.write_error.is_some() {
        return None;
    }
    let write = snapshot.last_write.as_ref()?;
    chrono::DateTime::from_timestamp_micros(write.finished_at_us)
}

/// The status bar words of a scan error (ADR 0119 Decision 2 item 4). The
/// Inbox holds no report of a scan, so the words do not name the Inbox.
#[must_use]
pub(crate) fn scan_error_words(snapshot: &TagUpdateSnapshot) -> Option<String> {
    snapshot
        .scan_error
        .as_ref()
        .map(|error| message("tag-update-scan-error", &[("error", error.as_str().into())]))
}

/// The words of a confirm that the runtime did not accept.
#[must_use]
pub(crate) fn request_failure_words() -> String {
    label("tag-update-request-failed").to_owned()
}

fn write_report(write: &TagUpdateWriteReport) -> TagUpdateReportDisplay {
    let written = write.written_count();
    let not_written = write.results.len() - written;
    let mut summary = match chrono::DateTime::from_timestamp_micros(write.finished_at_us) {
        Some(at) => message(
            "tag-update-report-written",
            &[
                ("at", at.format("%Y-%m-%d %H:%M:%S UTC").to_string().into()),
                ("count", written.into()),
            ],
        ),
        None => message(
            "tag-update-report-written-time-unknown",
            &[("count", written.into())],
        ),
    };
    if not_written > 0 {
        summary.push(' ');
        summary.push_str(&not_written_words(not_written));
        summary.push(' ');
        summary.push_str(label("tag-update-report-button-count"));
    }
    let lines = write
        .results
        .iter()
        .map(|result| {
            let title = result.title.as_str();
            match &result.status {
                TagUpdateWriteStatus::Written { frames, skipped } => TagUpdateReportLine {
                    text: written_file_words(title, *frames, skipped),
                    role: TagUpdateReportRole::Written,
                },
                TagUpdateWriteStatus::InUse => TagUpdateReportLine {
                    text: message("tag-update-report-file-in-use", &[("title", title.into())]),
                    role: TagUpdateReportRole::NotWritten,
                },
                TagUpdateWriteStatus::Unreadable => TagUpdateReportLine {
                    text: message(
                        "tag-update-report-file-unreadable",
                        &[("title", title.into())],
                    ),
                    role: TagUpdateReportRole::NotWritten,
                },
                TagUpdateWriteStatus::Failed { error } => TagUpdateReportLine {
                    text: message(
                        "tag-update-report-file-failed",
                        &[("title", title.into()), ("error", error.as_str().into())],
                    ),
                    role: TagUpdateReportRole::Failed,
                },
            }
        })
        .collect();
    TagUpdateReportDisplay { summary, lines }
}

fn written_file_words(title: &str, frames: usize, skipped: &[String]) -> String {
    let mut words = message(
        "tag-update-report-file-written",
        &[("title", title.into()), ("count", frames.into())],
    );
    if !skipped.is_empty() {
        words.push(' ');
        words.push_str(&message(
            "tag-update-report-file-skipped",
            &[("reasons", skipped.join("; ").into())],
        ));
    }
    words
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::application::commands::tag_update::TagUpdateWriteResult;

    fn differs(track_id: i64, in_use: bool) -> TagUpdateFile {
        TagUpdateFile {
            track_id,
            title: format!("Song {track_id}"),
            album: Some("Album One".into()),
            path: PathBuf::from(format!("/music/song-{track_id}.mp3")),
            in_use,
            content: TagUpdateFileContent::Differs {
                frames: vec![TagFrameChange {
                    group: 0,
                    skipped: false,
                    frame_label: "TIT2".into(),
                    file_value: Some("Old title".into()),
                    expected_value: Some(format!("Song {track_id}")),
                }],
                shared_key_edits: Vec::new(),
            },
        }
    }

    fn snapshot(files: Vec<TagUpdateFile>) -> TagUpdateSnapshot {
        TagUpdateSnapshot {
            scan: Some(TagUpdateScan {
                files,
                stale_skips: Vec::new(),
            }),
            ..TagUpdateSnapshot::default()
        }
    }

    fn selection_of(files: Vec<TagUpdateFile>) -> TagUpdateSelection {
        TagUpdateSelection::new(&TagUpdateScan {
            files,
            stale_skips: Vec::new(),
        })
    }

    fn frame(group: usize, label: &str, skipped: bool) -> TagFrameChange {
        TagFrameChange {
            group,
            skipped,
            frame_label: label.into(),
            file_value: Some("Old".into()),
            expected_value: Some(format!("New {label}")),
        }
    }

    /// A file with one frame in each given (group, label, skipped) entry.
    fn grouped(track_id: i64, frames: &[(usize, &str, bool)]) -> TagUpdateFile {
        let mut file = differs(track_id, false);
        file.content = TagUpdateFileContent::Differs {
            frames: frames
                .iter()
                .map(|(group, label, skipped)| frame(*group, label, *skipped))
                .collect(),
            shared_key_edits: Vec::new(),
        };
        file
    }

    fn written_labels(plan: &(Vec<TagUpdateFile>, Vec<TagUpdateSkip>)) -> Vec<(i64, Vec<String>)> {
        plan.0
            .iter()
            .map(|file| {
                let TagUpdateFileContent::Differs { frames, .. } = &file.content else {
                    panic!("a planned file has frames");
                };
                (
                    file.track_id,
                    frames
                        .iter()
                        .map(|frame| frame.frame_label.clone())
                        .collect(),
                )
            })
            .collect()
    }

    #[test]
    fn adr_0162_tag_update_button_and_confirmation_use_complete_counts() {
        for (count, ready, accessible, busy, title, description, confirm) in [
            (
                1,
                "Update 1 file",
                "Show the 1 file whose tags differ from the stored metadata",
                "Updating 1 file",
                "Update 1 file?",
                "The app writes the stored metadata to the tags of 1 file. Each file below shows the frames to write.",
                "Write the stored metadata to the tags of 1 file",
            ),
            (
                2,
                "Update 2 files",
                "Show the 2 files whose tags differ from the stored metadata",
                "Updating 2 files",
                "Update 2 files?",
                "The app writes the stored metadata to the tags of 2 files. Each file below shows the frames to write.",
                "Write the stored metadata to the tags of 2 files",
            ),
        ] {
            let mut state = snapshot((1..=count).map(|id| differs(id, false)).collect());
            let available = button(Some(&state)).unwrap();
            assert_eq!(available.label, ready);
            assert_eq!(available.a11y_label, accessible);
            state.writing = true;
            let writing = button(Some(&state)).unwrap();
            assert_eq!(writing.label, busy);
            assert_eq!(writing.a11y_label, "The app writes the tags. Wait for the result");

            let selection = TagUpdateSelection::new(state.scan.as_ref().unwrap());
            let dialog = popup(&selection).unwrap();
            assert_eq!(dialog.title, title);
            assert_eq!(dialog.message, description);
            assert_eq!(dialog.confirm_a11y_label, confirm);
            assert_eq!(dialog.cancel_a11y_label, "Close the list and write no file");
        }
    }

    #[test]
    fn adr_0162_tag_update_confirmation_counts_held_files_and_zero_writes() {
        for (files, expected) in [
            (
                vec![differs(1, true)],
                "The app writes the stored metadata to the tags of 0 files. Each file below shows the frames to write. The app does not write 1 file: each one is in use by the show or cannot be read.",
            ),
            (
                vec![differs(1, true), differs(2, true)],
                "The app writes the stored metadata to the tags of 0 files. Each file below shows the frames to write. The app does not write 2 files: each one is in use by the show or cannot be read.",
            ),
        ] {
            let dialog = popup(&selection_of(files)).unwrap();
            assert_eq!(dialog.message, expected);
            assert_eq!(
                dialog.confirm_a11y_label,
                "Write the stored metadata to the tags of 0 files"
            );
        }
    }

    #[test]
    fn adr_0162_tag_update_skips_show_the_count_and_accessible_names() {
        for (groups, button_label, section_label, accessible) in [
            (
                &[(0, "TIT2", true)][..],
                "Skipped tag changes (1)",
                "Skipped (1)",
                "Show or hide the 1 skipped tag change. Select a change to write it",
            ),
            (
                &[(0, "TIT2", true), (1, "TCOP", true)][..],
                "Skipped tag changes (2)",
                "Skipped (2)",
                "Show or hide the 2 skipped tag changes. Select a change to write it",
            ),
        ] {
            let state = snapshot(vec![grouped(1, groups)]);
            let button = button(Some(&state)).unwrap();
            assert_eq!(button.label, button_label);
            assert_eq!(
                button.a11y_label,
                "Show the skipped tag changes. Select a change to write it"
            );

            let dialog = popup(&TagUpdateSelection::new(state.scan.as_ref().unwrap())).unwrap();
            assert_eq!(
                dialog.message,
                "Each change below is skipped. Select a change to write its stored value to the tag."
            );
            let skipped = dialog.skipped.unwrap();
            assert_eq!(skipped.label, section_label);
            assert_eq!(skipped.a11y_label, accessible);
        }
    }

    #[test]
    fn adr_0162_tag_update_frame_lines_keep_each_value_form() {
        let mut change = frame(0, "TYER", false);
        let shared = [(
            0,
            Id3v24Edit {
                frame_label: "TDRC".into(),
                value: "Old".into(),
            },
        )];
        assert_eq!(frame_line(&change, &[]), "TYER: New TYER (file: Old)");
        assert_eq!(
            frame_line(&change, &shared),
            "TYER: add New TYER (file keeps Old)"
        );
        change.file_value = None;
        assert_eq!(
            frame_line(&change, &shared),
            "TYER: New TYER (file: no value)"
        );

        let mut removal = frame(0, PODCAST_VALUE_ROUTES_FRAME, false);
        removal.expected_value = None;
        assert_eq!(
            frame_line(&removal, &[]),
            "Payment route (TXXX:Podcast Value Routes): remove (file: Old)"
        );
        removal.file_value = None;
        assert_eq!(
            frame_line(&removal, &[]),
            "Payment route (TXXX:Podcast Value Routes): remove (file: no value)"
        );
    }

    #[test]
    fn adr_0162_tag_update_checks_name_one_two_or_three_frames() {
        let selection = selection_of(vec![grouped(
            1,
            &[
                (0, "TIT2", false),
                (1, "TCOP", false),
                (1, "WCOP", false),
                (2, "TYER", true),
                (2, "TDOR", true),
                (2, "TDRC", true),
            ],
        )]);
        let dialog = popup(&selection).unwrap();
        let file = &dialog.files[0];
        assert_eq!(
            file.check.as_ref().unwrap().a11y_label,
            "Write all changes of Song 1"
        );
        assert_eq!(
            file.lines[0].check.as_ref().unwrap().a11y_label,
            "Write TIT2 of Song 1"
        );
        assert_eq!(
            file.lines[1].check.as_ref().unwrap().a11y_label,
            "Write TCOP and WCOP of Song 1"
        );
        let skipped = dialog.skipped.unwrap();
        assert_eq!(
            skipped.files[0].lines[0].check.as_ref().unwrap().a11y_label,
            "Write the skipped TYER and TDOR and TDRC of Song 1"
        );
    }

    #[test]
    fn adr_0162_tag_update_reports_name_each_count_and_time_form() {
        for (count, dated, undated, event, unwritten, frame_line) in [
            (
                0,
                "Tag update at 1970-01-01 00:00:00 UTC: the app wrote 0 files.",
                "Tag update at an unknown time: the app wrote 0 files.",
                "The app wrote tags to 0 files. The Inbox has the report.",
                "",
                "Wrote 0 frames to Song. Skipped: First reason; Second reason.",
            ),
            (
                1,
                "Tag update at 1970-01-01 00:00:00 UTC: the app wrote 1 file.",
                "Tag update at an unknown time: the app wrote 1 file.",
                "The app wrote tags to 1 file. The Inbox has the report.",
                "It did not write 1 file.",
                "Wrote 1 frame to Song. Skipped: First reason; Second reason.",
            ),
            (
                2,
                "Tag update at 1970-01-01 00:00:00 UTC: the app wrote 2 files.",
                "Tag update at an unknown time: the app wrote 2 files.",
                "The app wrote tags to 2 files. The Inbox has the report.",
                "It did not write 2 files.",
                "Wrote 2 frames to Song. Skipped: First reason; Second reason.",
            ),
        ] {
            let write = TagUpdateWriteReport {
                results: (0..count)
                    .map(|track_id| TagUpdateWriteResult {
                        track_id,
                        title: "Song".into(),
                        status: TagUpdateWriteStatus::Written {
                            frames: usize::try_from(count).unwrap(),
                            skipped: vec!["First reason".into(), "Second reason".into()],
                        },
                    })
                    .collect(),
                finished_at_us: 0,
            };
            let mut state = TagUpdateSnapshot {
                last_write: Some(write),
                ..TagUpdateSnapshot::default()
            };
            let dated_report = report(Some(&state), false).unwrap();
            assert_eq!(dated_report.summary, dated);
            assert_eq!(event_words(&state).as_deref(), Some(event));
            assert_eq!(
                written_file_words(
                    "Song",
                    usize::try_from(count).unwrap(),
                    &["First reason".into(), "Second reason".into()]
                ),
                frame_line
            );

            let write = state.last_write.as_mut().unwrap();
            write.finished_at_us = i64::MAX;
            assert_eq!(report(Some(&state), false).unwrap().summary, undated);

            if count > 0 {
                assert_eq!(
                    not_written_words(usize::try_from(count).unwrap()),
                    unwritten
                );
            }
        }
    }

    #[test]
    fn adr_0162_tag_update_reports_keep_read_errors_and_request_failure() {
        let mut file = differs(1, false);
        file.content = TagUpdateFileContent::Unreadable {
            error: "probe failed".into(),
        };
        let dialog = popup(&selection_of(vec![file])).unwrap();
        assert_eq!(
            dialog.files[0].lines[0].text,
            "The app cannot read the tags of this file: probe failed"
        );
        let write = TagUpdateWriteReport {
            results: vec![TagUpdateWriteResult {
                track_id: 1,
                title: "Song 1".into(),
                status: TagUpdateWriteStatus::Unreadable,
            }],
            finished_at_us: 0,
        };
        assert_eq!(
            write_report(&write).lines[0].text,
            "Did not write Song 1. The app cannot read its tags."
        );
        assert_eq!(
            report(None, true).unwrap().summary,
            "The tag update wrote no file. The background runtime did not accept the request."
        );
    }

    /// R4-05: the button exists only when the count is above 0. Its label
    /// carries the count, and it has an accessibility label.
    #[test]
    fn adr_0076_tag_update_button_shows_only_above_zero_with_count() {
        assert_eq!(button(None), None);
        assert_eq!(button(Some(&TagUpdateSnapshot::default())), None);
        assert_eq!(button(Some(&snapshot(Vec::new()))), None);

        let one = button(Some(&snapshot(vec![differs(1, false)]))).unwrap();
        assert_eq!(one.label, "Update 1 file");
        assert!(one.enabled);

        let three = button(Some(&snapshot(vec![
            differs(1, false),
            differs(2, true),
            differs(3, false),
        ])))
        .unwrap();
        assert_eq!(three.label, "Update 3 files");
        assert_eq!(
            three.a11y_label,
            "Show the 3 files whose tags differ from the stored metadata"
        );
        assert_eq!(three.availability, TagUpdateAvailability::Available);

        let mut writing = snapshot(vec![differs(1, false)]);
        writing.writing = true;
        let busy = button(Some(&writing)).unwrap();
        assert_eq!(busy.availability, TagUpdateAvailability::Writing);
        assert!(!busy.enabled);
    }

    /// The popup lists each file with its title, album, frames and in-use
    /// mark. It has one confirm and one cancel button.
    #[test]
    fn adr_0076_tag_update_popup_lists_files_with_frames_and_marks() {
        let mut unreadable = differs(3, false);
        unreadable.content = TagUpdateFileContent::Unreadable {
            error: "probe failed".into(),
        };
        let popup = popup(&selection_of(vec![
            differs(1, false),
            differs(2, true),
            unreadable,
        ]))
        .unwrap();

        assert_eq!(popup.title, "Update 3 files?");
        assert_eq!(popup.confirm_label, "Write Tags");
        assert_eq!(popup.cancel_label, "Cancel");
        assert_eq!(
            popup.confirm_a11y_label,
            "Write the stored metadata to the tags of 1 file"
        );
        assert_eq!(popup.files.len(), 3);
        assert_eq!(popup.files[0].title, "Song 1");
        assert_eq!(popup.files[0].album.as_deref(), Some("Album One"));
        assert_eq!(
            popup.files[0].lines[0].text,
            "TIT2: Song 1 (file: Old title)"
        );
        assert_eq!(popup.files[0].mark, None);
        assert_eq!(
            popup.files[1].mark,
            Some(("In use by the show", TagUpdateMarkRole::InUse))
        );
        assert_eq!(
            popup.files[2].mark,
            Some(("Cannot read", TagUpdateMarkRole::Unreadable))
        );
        assert!(popup.files[2].lines[0].text.contains("probe failed"));
    }

    #[test]
    fn adr_0108_tag_update_popup_omits_a_file_with_only_skipped_changes() {
        let mut skipped = differs(2, false);
        if let TagUpdateFileContent::Differs { frames, .. } = &mut skipped.content {
            frames[0].skipped = true;
        }
        let state = snapshot(vec![differs(1, false), skipped]);
        let display = popup(&TagUpdateSelection::new(state.scan.as_ref().unwrap())).unwrap();
        assert_eq!(file_count(Some(&state)), 1);
        assert_eq!(display.title, "Update 1 file?");
        assert_eq!(display.files.len(), 1);
        assert_eq!(display.files[0].title, "Song 1");
    }

    /// ADR 0108 task 002 criterion 1.
    #[test]
    fn adr_0108_selection_starts_with_each_open_group_selected_and_each_skip_cleared() {
        let selection = selection_of(vec![grouped(
            1,
            &[(0, "TIT2", false), (1, "TPE1", false), (2, "TALB", true)],
        )]);
        assert_eq!(selection.file_state(1), TagUpdateCheckState::Checked);
        assert_eq!(selection.group_state(1, 0), TagUpdateCheckState::Checked);
        assert_eq!(selection.group_state(1, 1), TagUpdateCheckState::Checked);
        assert_eq!(selection.skip_state(1, 2), TagUpdateCheckState::NotChecked);
        assert!(selection.skipped_folded());
    }

    /// ADR 0108 task 002 criterion 2.
    #[test]
    fn adr_0108_selection_file_box_is_mixed_when_one_group_is_cleared() {
        let mut selection =
            selection_of(vec![grouped(1, &[(0, "TIT2", false), (1, "TPE1", false)])]);
        selection.toggle_group(1, 0);
        assert_eq!(selection.file_state(1), TagUpdateCheckState::Mixed);
        selection.toggle_group(1, 1);
        assert_eq!(selection.file_state(1), TagUpdateCheckState::NotChecked);
        selection.toggle_file(1);
        assert_eq!(selection.file_state(1), TagUpdateCheckState::Checked);
        assert_eq!(selection.group_state(1, 0), TagUpdateCheckState::Checked);
        assert_eq!(selection.group_state(1, 1), TagUpdateCheckState::Checked);
        selection.toggle_group(1, 0);
        selection.toggle_file(1);
        assert_eq!(selection.file_state(1), TagUpdateCheckState::Checked);
        selection.toggle_file(1);
        assert_eq!(selection.file_state(1), TagUpdateCheckState::NotChecked);
    }

    /// ADR 0108 task 002 criterion 3.
    #[test]
    fn adr_0108_selection_plan_writes_selected_groups_and_skips_cleared_ones() {
        let mut selection = selection_of(vec![
            grouped(1, &[(0, "TIT2", false), (1, "TPE1", false)]),
            grouped(2, &[(0, "TIT2", false)]),
        ]);
        selection.toggle_group(1, 1);
        let plan = selection.confirm_plan();
        assert_eq!(
            written_labels(&plan),
            vec![(1, vec!["TIT2".to_owned()]), (2, vec!["TIT2".to_owned()])]
        );
        assert_eq!(plan.1.len(), 1);
        assert_eq!(plan.1[0].track_id, 1);
        assert_eq!(plan.1[0].frame_label, "TPE1");
        assert_eq!(plan.1[0].stored_value, "New TPE1");
    }

    /// ADR 0108 task 002 criterion 4.
    #[test]
    fn adr_0108_selection_with_all_groups_cleared_confirms_only_the_skips() {
        let mut selection =
            selection_of(vec![grouped(1, &[(0, "TIT2", false), (1, "TPE1", false)])]);
        selection.toggle_file(1);
        assert!(selection.confirm_enabled());
        let plan = selection.confirm_plan();
        assert!(plan.0.is_empty());
        assert_eq!(plan.1.len(), 2);
    }

    /// ADR 0108 task 002 criterion 5.
    #[test]
    fn adr_0108_selection_with_only_skips_needs_a_selected_skip() {
        let mut selection = selection_of(vec![grouped(1, &[(0, "TIT2", true)])]);
        assert!(!selection.confirm_enabled());
        assert!(!selection.skipped_folded());
        selection.toggle_skip(1, 0);
        assert!(selection.confirm_enabled());
        let plan = selection.confirm_plan();
        assert_eq!(written_labels(&plan), vec![(1, vec!["TIT2".to_owned()])]);
        assert!(plan.1.is_empty());
    }

    /// ADR 0108 task 002 criterion 6.
    #[test]
    fn adr_0108_selection_two_changes_of_one_group_are_one_line() {
        let selection = selection_of(vec![grouped(1, &[(0, "TCOP", false), (0, "WCOP", false)])]);
        let display = popup(&selection).unwrap();
        assert_eq!(display.files[0].lines.len(), 1);
        let line = &display.files[0].lines[0];
        assert!(line.text.contains("TCOP") && line.text.contains("WCOP"));
        assert_eq!(
            line.check.as_ref().unwrap().a11y_label,
            "Write TCOP and WCOP of Song 1"
        );
        assert_eq!(selection.confirm_plan().0.len(), 1);
    }

    /// ADR 0108 task 002 criterion 7.
    #[test]
    fn adr_0108_popup_gives_no_check_box_to_a_file_in_use_or_unreadable() {
        let mut unreadable = differs(3, false);
        unreadable.content = TagUpdateFileContent::Unreadable {
            error: "probe failed".into(),
        };
        let selection = selection_of(vec![differs(1, false), differs(2, true), unreadable]);
        let display = popup(&selection).unwrap();
        assert!(display.files[0].check.is_some());
        assert!(display.files[0].lines[0].check.is_some());
        for held in &display.files[1..] {
            assert!(held.check.is_none());
            assert!(held.lines.iter().all(|line| line.check.is_none()));
        }
        let plan = selection.confirm_plan();
        assert_eq!(plan.0.len(), 1);
        assert_eq!(plan.0[0].track_id, 1);
    }

    /// ADR 0080 Decision 6: on a FLAC file, TYER and TDRC share the key
    /// DATE. The write keeps the full date through a shared key edit and
    /// adds the year. The line says so, and does not say that the year
    /// replaces the date.
    #[test]
    fn adr_0080_line_says_add_when_a_shared_key_edit_keeps_the_file_value() {
        let mut file = differs(1, false);
        file.content = TagUpdateFileContent::Differs {
            frames: vec![TagFrameChange {
                group: 0,
                skipped: false,
                frame_label: "TYER".into(),
                file_value: Some("2023-09-11".into()),
                expected_value: Some("2023".into()),
            }],
            shared_key_edits: vec![(
                0,
                Id3v24Edit {
                    frame_label: "TDRC".into(),
                    value: "2023-09-11".into(),
                },
            )],
        };
        let display = popup(&selection_of(vec![file, differs(2, false)])).unwrap();
        assert_eq!(
            display.files[0].lines[0].text,
            "TYER: add 2023 (file keeps 2023-09-11)"
        );
        assert_eq!(
            display.files[1].lines[0].text,
            "TIT2: Song 2 (file: Old title)"
        );
    }

    /// ADR 0076 Decision 9: the line of a route that the confirm removes.
    #[test]
    fn adr_0076_line_says_remove_for_a_track_with_no_route() {
        let mut change = frame(0, PODCAST_VALUE_ROUTES_FRAME, false);
        change.expected_value = None;
        assert_eq!(
            frame_line(&change, &[]),
            "Payment route (TXXX:Podcast Value Routes): remove (file: Old)"
        );
    }

    /// ADR 0108 task 002 criterion 8.
    #[test]
    fn adr_0108_popup_skipped_section_counts_groups_and_shows_values() {
        let mut selection = selection_of(vec![
            differs(1, false),
            grouped(2, &[(0, "TIT2", true), (1, "TPE1", true)]),
        ]);
        let display = popup(&selection).unwrap();
        let skipped = display.skipped.unwrap();
        assert_eq!(skipped.label, "Skipped (2)");
        assert_eq!(skipped.count, 2);
        assert!(skipped.folded);
        assert_eq!(skipped.files.len(), 1);
        assert_eq!(skipped.files[0].lines.len(), 2);
        assert_eq!(skipped.files[0].lines[0].text, "TIT2: New TIT2 (file: Old)");
        assert_eq!(
            skipped.files[0].lines[0].check.as_ref().unwrap().a11y_label,
            "Write the skipped TIT2 of Song 2"
        );
        selection.toggle_skipped_folded();
        assert!(!popup(&selection).unwrap().skipped.unwrap().folded);
        let none = popup(&selection_of(vec![differs(1, false)])).unwrap();
        assert!(none.skipped.is_none());
    }

    #[test]
    fn adr_0108_check_id_names_its_target() {
        for check in [
            TagUpdateCheck::File(7),
            TagUpdateCheck::Group(7, 2),
            TagUpdateCheck::Skip(7, 3),
        ] {
            assert_eq!(TagUpdateCheck::parse(&check.id()), Some(check));
        }
        assert_eq!(TagUpdateCheck::parse("other"), None);
    }

    /// ADR 0108 task 002 criterion 9.
    #[test]
    fn adr_0108_button_for_skips_only_shows_the_skip_count() {
        let skips_only = snapshot(vec![grouped(1, &[(0, "TIT2", true), (1, "TPE1", true)])]);
        let button = button(Some(&skips_only)).unwrap();
        assert_eq!(button.label, "Skipped tag changes (2)");
        assert!(button.enabled);
        let display = popup(&TagUpdateSelection::new(skips_only.scan.as_ref().unwrap())).unwrap();
        assert_eq!(display.title, "Skipped tag changes");
        assert!(display.files.is_empty());
        assert!(!display.skipped.unwrap().folded);
        assert!(!display.confirm_enabled);
        assert!(super::button(Some(&snapshot(vec![differs(1, false)])))
            .unwrap()
            .label
            .starts_with("Update"));
        assert_eq!(super::button(Some(&snapshot(Vec::new()))), None);
    }

    /// Each result has its own report line, and the summary gives the
    /// recorded time.
    #[test]
    fn adr_0076_tag_update_report_names_each_result_and_its_time() {
        let state = TagUpdateSnapshot {
            last_write: Some(TagUpdateWriteReport {
                results: vec![
                    TagUpdateWriteResult {
                        track_id: 1,
                        title: "Song 1".into(),
                        status: TagUpdateWriteStatus::Written {
                            frames: 2,
                            skipped: Vec::new(),
                        },
                    },
                    TagUpdateWriteResult {
                        track_id: 2,
                        title: "Song 2".into(),
                        status: TagUpdateWriteStatus::InUse,
                    },
                    TagUpdateWriteResult {
                        track_id: 3,
                        title: "Song 3".into(),
                        status: TagUpdateWriteStatus::Failed {
                            error: "disk full".into(),
                        },
                    },
                ],
                finished_at_us: 1_000_000_000,
            }),
            ..TagUpdateSnapshot::default()
        };

        let report = report(Some(&state), false).unwrap();

        assert_eq!(
            report.summary,
            "Tag update at 1970-01-01 00:16:40 UTC: the app wrote 1 file. It did not write 2 files. The button keeps their count."
        );
        let lines = report
            .lines
            .iter()
            .map(|line| (line.text.as_str(), line.role))
            .collect::<Vec<_>>();
        assert_eq!(
            lines,
            vec![
                ("Wrote 2 frames to Song 1.", TagUpdateReportRole::Written),
                (
                    "Did not write Song 2. The file is in use by the show.",
                    TagUpdateReportRole::NotWritten
                ),
                (
                    "Could not write Song 3. disk full",
                    TagUpdateReportRole::Failed
                ),
            ]
        );
    }

    /// ADR 0119 Decision 2: the status event names the report without file lines.
    #[test]
    fn adr_0119_tag_write_event_words_summarize_the_write() {
        let write = TagUpdateWriteReport {
            results: (0..72)
                .map(|track_id| TagUpdateWriteResult {
                    track_id,
                    title: format!("Song {track_id}"),
                    status: TagUpdateWriteStatus::Written {
                        frames: 1,
                        skipped: Vec::new(),
                    },
                })
                .collect(),
            finished_at_us: 1_000_000_000,
        };
        let snapshot = TagUpdateSnapshot {
            last_write: Some(write),
            ..TagUpdateSnapshot::default()
        };

        assert_eq!(
            event_words(&snapshot).as_deref(),
            Some("The app wrote tags to 72 files. The Inbox has the report.")
        );
    }

    /// ADR 0119 Decision 2: the event names the number of files not written.
    #[test]
    fn adr_0119_tag_write_event_words_count_files_not_written() {
        let snapshot = TagUpdateSnapshot {
            last_write: Some(TagUpdateWriteReport {
                results: vec![
                    TagUpdateWriteResult {
                        track_id: 1,
                        title: "Song One".to_owned(),
                        status: TagUpdateWriteStatus::Written {
                            frames: 1,
                            skipped: Vec::new(),
                        },
                    },
                    TagUpdateWriteResult {
                        track_id: 2,
                        title: "Song Two".to_owned(),
                        status: TagUpdateWriteStatus::Written {
                            frames: 1,
                            skipped: Vec::new(),
                        },
                    },
                    TagUpdateWriteResult {
                        track_id: 3,
                        title: "Song Three".to_owned(),
                        status: TagUpdateWriteStatus::InUse,
                    },
                ],
                finished_at_us: 1_000_000_000,
            }),
            ..TagUpdateSnapshot::default()
        };

        assert_eq!(
            event_words(&snapshot).as_deref(),
            Some(
                "The app wrote tags to 2 files. It did not write 1 file. The Inbox has the report."
            )
        );
    }

    /// ADR 0119 Decision 2: write errors use the report summary.
    #[test]
    fn adr_0119_tag_write_event_words_include_write_error() {
        let snapshot = TagUpdateSnapshot {
            write_error: Some("The disk is full.".to_owned()),
            ..TagUpdateSnapshot::default()
        };

        assert_eq!(
            event_words(&snapshot).as_deref(),
            Some("The tag update wrote no file. The disk is full. The Inbox has the report.")
        );
    }

    /// ADR 0119 Decision 2: a scan error gives its own words, which do not
    /// name the Inbox. A scan error does not replace the words of a write.
    #[test]
    fn adr_0119_tag_scan_event_words_include_scan_error() {
        let snapshot = TagUpdateSnapshot {
            scan_error: Some("The file could not be read.".to_owned()),
            ..TagUpdateSnapshot::default()
        };

        assert_eq!(
            scan_error_words(&snapshot).as_deref(),
            Some(
                "The app could not compare the file tags with the stored metadata. The file could not be read."
            )
        );
        assert_eq!(event_words(&snapshot), None);
    }

    /// ADR 0119 Decision 2: the event time is the recorded finish time of
    /// the write. A write error has no recorded time.
    #[test]
    fn adr_0119_tag_write_event_time_is_the_finish_time() {
        let mut snapshot = TagUpdateSnapshot {
            last_write: Some(TagUpdateWriteReport {
                results: Vec::new(),
                finished_at_us: 1_000_000_000,
            }),
            ..TagUpdateSnapshot::default()
        };
        assert_eq!(
            event_time(&snapshot),
            chrono::DateTime::from_timestamp_micros(1_000_000_000)
        );
        snapshot.write_error = Some("The disk is full.".to_owned());
        assert_eq!(event_time(&snapshot), None);
    }
}
