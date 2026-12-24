//! The shared Library state and tap (ADR 0124 Decision 6).

#![warn(clippy::pedantic)]

use crate::localization::{label, message};
use crate::view_models::release_page::DownloadSlotState;

/// The download state of a release row (ADR 0101 Decision 6, amended
/// 2026-10-22).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ReleaseDownloadState {
    /// No track of the release is downloaded, or the release has no
    /// track.
    NotDownloaded,
    /// The Library item has no file (ADR 0124 Decision 6).
    InLibrary,
    /// A download job of the release waits in the queue.
    Queued,
    /// A download job of the release runs.
    Downloading,
    /// Some, but not every, track of the release is downloaded.
    Partial { downloaded: usize, total: usize },
    /// Each track of the release is downloaded.
    Downloaded,
    /// The latest download job of the release failed, and no later job
    /// succeeded (ADR 0124 Decision 6). Session state only.
    Failed,
}

impl ReleaseDownloadState {
    /// Maps shared membership and file facts (ADR 0124 Decision 6).
    #[must_use]
    pub(crate) const fn of_membership_and_file(in_library: bool, downloaded: bool) -> Self {
        match (in_library, downloaded) {
            (false, _) => Self::NotDownloaded,
            (true, false) => Self::InLibrary,
            (true, true) => Self::Downloaded,
        }
    }

    /// The state of a release with `downloaded` of `total` tracks in the
    /// Library, and no download job queued or running.
    #[must_use]
    pub(crate) const fn of_tracks(downloaded: usize, total: usize) -> Self {
        if downloaded == 0 || total == 0 {
            Self::NotDownloaded
        } else if downloaded >= total {
            Self::Downloaded
        } else {
            Self::Partial { downloaded, total }
        }
    }

    /// The word that names the state. It is the tooltip and the start of
    /// the accessibility label of the icon, so color is never the only
    /// signal.
    #[must_use]
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::NotDownloaded => label("library-download-not-in-library"),
            Self::InLibrary => label("library-download-in-library"),
            Self::Queued => label("library-download-queued"),
            Self::Downloading => label("library-download-downloading"),
            Self::Partial { .. } => label("library-download-partial"),
            Self::Downloaded => label("library-download-downloaded"),
            Self::Failed => label("library-download-failed"),
        }
    }

    /// The short count beside the icon, for example "3 of 9". `None`
    /// when the state carries no count.
    #[must_use]
    pub(crate) fn count_text(self) -> Option<String> {
        match self {
            Self::Partial { downloaded, total } => Some(message(
                "library-download-count",
                &[("downloaded", downloaded.into()), ("total", total.into())],
            )),
            Self::NotDownloaded
            | Self::InLibrary
            | Self::Queued
            | Self::Downloading
            | Self::Downloaded
            | Self::Failed => None,
        }
    }
}

/// The tap of the Library icon (ADR 0124 Decision 6).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DownloadTap {
    Add,
    Stop,
    Retry,
    Menu,
}

/// The shape of the Library icon (ADR 0124 Decision 6).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LibraryIcon {
    CirclePlus,
    CircleCheck,
    CircleDashed,
    Ring,
    CircleArrowDown,
    CircleAlert,
}

/// The color role of the Library icon (ADR 0124 Decision 6).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LibraryIconColor {
    SecondaryLabel,
    Accent,
    WarningLabel,
}

/// The shared Library icon, count, ring, and tap (ADR 0124 Decision 6).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ReleaseDownloadStateVm {
    pub(crate) stop_target: Option<crate::view_models::download_progress::JobIdentity>,
    pub(crate) state: ReleaseDownloadState,
    pub(crate) icon: LibraryIcon,
    pub(crate) color: LibraryIconColor,
    pub(crate) tap: DownloadTap,
    pub(crate) ring_count: (usize, usize),
    pub(crate) bytes: Option<crate::track_compare::DownloadBytes>,
    pub(crate) count_text: Option<String>,
    pub(crate) tooltip: &'static str,
    pub(crate) a11y_label: String,
}

impl ReleaseDownloadStateVm {
    /// Gives the prepared page command (ADR 0124 Decision 6).
    pub(crate) fn release_command(
        &self,
    ) -> Option<crate::view_models::release_page::ReleasePageCommand> {
        use crate::view_models::release_page::ReleasePageCommand;
        match self.tap {
            DownloadTap::Add => Some(ReleasePageCommand::DownloadRelease),
            DownloadTap::Stop => Some(ReleasePageCommand::StopReleaseDownload),
            DownloadTap::Retry => Some(ReleasePageCommand::RetryReleaseDownload),
            DownloadTap::Menu => None,
        }
    }

    /// The release ring uses complete tracks (ADR 0124 Decision 6).
    #[must_use]
    pub(crate) fn with_tracks(mut self, downloaded: usize, total: usize) -> Self {
        self.ring_count = (downloaded.min(total), total);
        self
    }

    /// The fraction stays zero when the total is unknown.
    #[must_use]
    #[expect(
        clippy::cast_precision_loss,
        reason = "the ring uses display precision"
    )]
    pub(crate) fn ring_fraction(&self) -> f32 {
        if let Some(bytes) = self.bytes {
            return bytes.fraction();
        }
        let (done, total) = self.ring_count;
        if total == 0 {
            0.0
        } else {
            (done as f32 / total as f32).clamp(0.0, 1.0)
        }
    }

    /// Adds the item title to the accessibility label.
    #[must_use]
    pub(crate) fn with_title(mut self, title: &str) -> Self {
        self.a11y_label = message(
            "library-download-titled-accessible",
            &[
                ("state", self.a11y_label.as_str().into()),
                ("title", title.into()),
            ],
        );
        self
    }

    /// The state of a release with `downloaded` of `total` tracks in the
    /// Library, and no download job queued or running.
    #[must_use]
    pub(crate) fn of_tracks(downloaded: usize, total: usize) -> Self {
        Self::of_state(ReleaseDownloadState::of_tracks(downloaded, total))
    }

    /// A download job of the release waits in the queue.
    #[must_use]
    pub(crate) fn queued() -> Self {
        Self::of_state(ReleaseDownloadState::Queued)
    }

    /// A download job of the release runs.
    #[must_use]
    pub(crate) fn downloading() -> Self {
        Self::of_state(ReleaseDownloadState::Downloading)
    }

    /// The latest download job of the release failed (ADR 0124 Decision 6).
    #[must_use]
    pub(crate) fn failed() -> Self {
        Self::of_state(ReleaseDownloadState::Failed)
    }

    /// Shows the failed state when `failed` is true and no job of the
    /// release is queued or running. A running job wins over the failure
    /// of an earlier job (ADR 0124 Decision 6).
    #[must_use]
    pub(crate) fn with_failure(self, failed: bool) -> Self {
        match self.state {
            ReleaseDownloadState::Queued | ReleaseDownloadState::Downloading => self,
            ReleaseDownloadState::NotDownloaded
            | ReleaseDownloadState::InLibrary
            | ReleaseDownloadState::Partial { .. }
            | ReleaseDownloadState::Downloaded
            | ReleaseDownloadState::Failed => {
                if failed {
                    Self::failed()
                } else {
                    self
                }
            }
        }
    }

    /// The binary state of a release row with no per-track count and no
    /// live queue fact, for example the feed page and the name page
    /// (ADR 0101 Decision 6, amended 2026-10-22, Flag: these pages hold
    /// only a release-level `in_library` fact, so they show
    /// [`ReleaseDownloadState::Downloaded`] or
    /// [`ReleaseDownloadState::NotDownloaded`], never a partial count nor
    /// a queued or downloading phase).
    #[must_use]
    pub(crate) fn in_library(in_library: bool) -> Self {
        // HitIt holds a Library item only when its file exists (ADR 0124 Decision 6).
        Self::of_state(ReleaseDownloadState::of_membership_and_file(
            in_library, in_library,
        ))
    }

    /// The state of a tile from the download slot of its row, so a tile
    /// on a group page shows the same fact as its row (ADR 0101 Decision
    /// 6, musicindex ADR 0053 R-LIST-9). A removal gives no icon, as the
    /// row slot is empty.
    #[must_use]
    pub(crate) fn of_slot(slot: DownloadSlotState) -> Option<Self> {
        let state = match slot {
            DownloadSlotState::Download => ReleaseDownloadState::NotDownloaded,
            DownloadSlotState::Queued => ReleaseDownloadState::Queued,
            DownloadSlotState::Downloading => ReleaseDownloadState::Downloading,
            DownloadSlotState::Failed => ReleaseDownloadState::Failed,
            DownloadSlotState::Downloaded => ReleaseDownloadState::Downloaded,
            DownloadSlotState::Empty => return None,
        };
        Some(Self::of_state(state))
    }

    pub(crate) fn of_state(state: ReleaseDownloadState) -> Self {
        let word = state.word();
        let count_text = state.count_text();
        let a11y_label = match state {
            ReleaseDownloadState::Partial { downloaded, total } => message(
                "library-download-partial-accessible",
                &[("downloaded", downloaded.into()), ("total", total.into())],
            ),
            _ => word.to_owned(),
        };
        let (icon, color, tap) = match state {
            ReleaseDownloadState::NotDownloaded => (
                LibraryIcon::CirclePlus,
                LibraryIconColor::SecondaryLabel,
                DownloadTap::Add,
            ),
            ReleaseDownloadState::InLibrary => (
                LibraryIcon::CircleCheck,
                LibraryIconColor::Accent,
                DownloadTap::Menu,
            ),
            ReleaseDownloadState::Queued => (
                LibraryIcon::CircleDashed,
                LibraryIconColor::Accent,
                DownloadTap::Stop,
            ),
            ReleaseDownloadState::Downloading => (
                LibraryIcon::Ring,
                LibraryIconColor::Accent,
                DownloadTap::Stop,
            ),
            ReleaseDownloadState::Partial { .. } => (
                LibraryIcon::Ring,
                LibraryIconColor::Accent,
                DownloadTap::Menu,
            ),
            ReleaseDownloadState::Downloaded => (
                LibraryIcon::CircleArrowDown,
                LibraryIconColor::Accent,
                DownloadTap::Menu,
            ),
            ReleaseDownloadState::Failed => (
                LibraryIcon::CircleAlert,
                LibraryIconColor::WarningLabel,
                DownloadTap::Retry,
            ),
        };
        let ring_count = match state {
            ReleaseDownloadState::Partial { downloaded, total } => (downloaded, total),
            _ => (0, 0),
        };
        Self {
            stop_target: None,
            state,
            icon,
            color,
            tap,
            ring_count,
            bytes: None,
            count_text,
            tooltip: word,
            a11y_label,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Musicindex ADR 0053 R-LIST-9: a group tile shows the download fact
    /// of its row, and a removal shows no icon.
    #[test]
    fn adr_0053_r9_group_tile_state_follows_the_row_slot() {
        let state = |slot| ReleaseDownloadStateVm::of_slot(slot).map(|vm| vm.state);
        assert_eq!(
            state(DownloadSlotState::Download),
            Some(ReleaseDownloadState::NotDownloaded)
        );
        assert_eq!(
            state(DownloadSlotState::Queued),
            Some(ReleaseDownloadState::Queued)
        );
        assert_eq!(
            state(DownloadSlotState::Downloading),
            Some(ReleaseDownloadState::Downloading)
        );
        assert_eq!(
            state(DownloadSlotState::Downloaded),
            Some(ReleaseDownloadState::Downloaded)
        );
        assert_eq!(state(DownloadSlotState::Empty), None);
    }

    #[test]
    fn of_tracks_gives_not_downloaded_for_zero_of_zero_or_zero_downloaded() {
        assert_eq!(
            ReleaseDownloadState::of_tracks(0, 0),
            ReleaseDownloadState::NotDownloaded
        );
        assert_eq!(
            ReleaseDownloadState::of_tracks(0, 7),
            ReleaseDownloadState::NotDownloaded
        );
    }

    #[test]
    fn of_tracks_gives_downloaded_when_each_track_is_downloaded() {
        assert_eq!(
            ReleaseDownloadState::of_tracks(7, 7),
            ReleaseDownloadState::Downloaded
        );
    }

    #[test]
    fn of_tracks_gives_partial_with_its_count_otherwise() {
        assert_eq!(
            ReleaseDownloadState::of_tracks(3, 7),
            ReleaseDownloadState::Partial {
                downloaded: 3,
                total: 7
            }
        );
    }

    #[test]
    fn only_partial_carries_a_count_text() {
        assert_eq!(
            ReleaseDownloadState::Partial {
                downloaded: 3,
                total: 7
            }
            .count_text(),
            Some("3 of 7".to_owned())
        );
        for state in [
            ReleaseDownloadState::NotDownloaded,
            ReleaseDownloadState::Queued,
            ReleaseDownloadState::Downloading,
            ReleaseDownloadState::Downloaded,
            ReleaseDownloadState::Failed,
        ] {
            assert_eq!(state.count_text(), None, "{state:?}");
        }
    }

    #[test]
    fn vm_of_tracks_carries_the_word_and_the_count_in_its_a11y_label() {
        let vm = ReleaseDownloadStateVm::of_tracks(3, 7);
        assert_eq!(vm.tooltip, "Partly downloaded");
        assert_eq!(vm.count_text.as_deref(), Some("3 of 7"));
        assert_eq!(vm.a11y_label, "Partly downloaded, 3 of 7");
    }

    #[test]
    fn vm_queued_and_downloading_carry_no_count() {
        let queued = ReleaseDownloadStateVm::queued();
        assert_eq!(queued.state, ReleaseDownloadState::Queued);
        assert_eq!(queued.tooltip, "Queued");
        assert_eq!(queued.count_text, None);
        assert_eq!(queued.a11y_label, "Queued");

        let downloading = ReleaseDownloadStateVm::downloading();
        assert_eq!(downloading.state, ReleaseDownloadState::Downloading);
        assert_eq!(downloading.tooltip, "Downloading");
    }

    /// ADR 0124 Decision 6: a failed job shows the failed state, and a job
    /// that runs wins over the failure of an earlier job.
    #[test]
    fn adr_0089_list_page_with_failure_shows_failed_unless_a_job_runs() {
        let failed = ReleaseDownloadStateVm::of_tracks(7, 7).with_failure(true);
        assert_eq!(failed.state, ReleaseDownloadState::Failed);
        assert_eq!(failed.tooltip, "Download failed");
        assert_eq!(failed.count_text, None);

        let unchanged = ReleaseDownloadStateVm::of_tracks(3, 7).with_failure(false);
        assert_eq!(
            unchanged.state,
            ReleaseDownloadState::Partial {
                downloaded: 3,
                total: 7
            }
        );

        let running = ReleaseDownloadStateVm::downloading().with_failure(true);
        assert_eq!(running.state, ReleaseDownloadState::Downloading);
        let queued = ReleaseDownloadStateVm::queued().with_failure(true);
        assert_eq!(queued.state, ReleaseDownloadState::Queued);
    }

    #[test]
    fn vm_in_library_gives_the_binary_state_with_no_count() {
        let in_library = ReleaseDownloadStateVm::in_library(true);
        assert_eq!(in_library.state, ReleaseDownloadState::Downloaded);
        assert_eq!(in_library.count_text, None);

        let not_in_library = ReleaseDownloadStateVm::in_library(false);
        assert_eq!(not_in_library.state, ReleaseDownloadState::NotDownloaded);
        assert_eq!(not_in_library.count_text, None);
    }
}

#[cfg(test)]
mod adr_0124_tests {
    use super::*;

    #[test]
    fn adr_0124_m1_seven_states_give_shape_color_tap_and_word() {
        for (state, icon, color, tap, word) in [
            (
                ReleaseDownloadState::NotDownloaded,
                LibraryIcon::CirclePlus,
                LibraryIconColor::SecondaryLabel,
                DownloadTap::Add,
                "Not in the Library",
            ),
            (
                ReleaseDownloadState::InLibrary,
                LibraryIcon::CircleCheck,
                LibraryIconColor::Accent,
                DownloadTap::Menu,
                "In the Library",
            ),
            (
                ReleaseDownloadState::Queued,
                LibraryIcon::CircleDashed,
                LibraryIconColor::Accent,
                DownloadTap::Stop,
                "Queued",
            ),
            (
                ReleaseDownloadState::Downloading,
                LibraryIcon::Ring,
                LibraryIconColor::Accent,
                DownloadTap::Stop,
                "Downloading",
            ),
            (
                ReleaseDownloadState::Partial {
                    downloaded: 2,
                    total: 3,
                },
                LibraryIcon::Ring,
                LibraryIconColor::Accent,
                DownloadTap::Menu,
                "Partly downloaded",
            ),
            (
                ReleaseDownloadState::Downloaded,
                LibraryIcon::CircleArrowDown,
                LibraryIconColor::Accent,
                DownloadTap::Menu,
                "Downloaded",
            ),
            (
                ReleaseDownloadState::Failed,
                LibraryIcon::CircleAlert,
                LibraryIconColor::WarningLabel,
                DownloadTap::Retry,
                "Download failed",
            ),
        ] {
            let vm = ReleaseDownloadStateVm::of_state(state);
            assert_eq!(
                (vm.icon, vm.color, vm.tap, vm.tooltip),
                (icon, color, tap, word)
            );
        }
    }

    #[test]
    fn adr_0124_m2_files_give_downloaded_and_never_in_library() {
        assert_eq!(
            ReleaseDownloadState::of_membership_and_file(true, false),
            ReleaseDownloadState::InLibrary
        );
        assert_eq!(
            ReleaseDownloadState::of_membership_and_file(false, true),
            ReleaseDownloadState::NotDownloaded
        );

        assert_eq!(
            ReleaseDownloadStateVm::of_tracks(3, 3).state,
            ReleaseDownloadState::Downloaded
        );
        assert_eq!(
            ReleaseDownloadStateVm::in_library(true).tooltip,
            "Downloaded"
        );
        assert_eq!(
            ReleaseDownloadStateVm::of_tracks(0, 3).tooltip,
            "Not in the Library"
        );
    }

    #[test]
    fn adr_0124_m3_track_slots_use_the_shared_state() {
        use crate::view_models::library::TrackRowWork;
        use crate::view_models::release_page::DownloadSlotVm;
        for (in_library, work, state) in [
            (
                false,
                TrackRowWork::Idle,
                ReleaseDownloadState::NotDownloaded,
            ),
            (true, TrackRowWork::Idle, ReleaseDownloadState::Downloaded),
            (false, TrackRowWork::Queued, ReleaseDownloadState::Queued),
            (
                false,
                TrackRowWork::Downloading,
                ReleaseDownloadState::Downloading,
            ),
            (false, TrackRowWork::Failed, ReleaseDownloadState::Failed),
        ] {
            let slot = DownloadSlotVm::project("slot".into(), "Night Drive", in_library, work);
            let vm = ReleaseDownloadStateVm::of_slot(slot.state).unwrap();
            assert_eq!(vm, ReleaseDownloadStateVm::of_state(state));
            assert_eq!(slot.tooltip, Some(vm.tooltip));
            assert_eq!(
                slot.a11y_label,
                Some(vm.with_title("Night Drive").a11y_label)
            );
        }
        assert!(ReleaseDownloadStateVm::of_slot(DownloadSlotState::Empty).is_none());
    }

    #[test]
    fn adr_0124_m4_release_ring_uses_tracks_and_track_ring_stays_empty() {
        let release = ReleaseDownloadStateVm::downloading().with_tracks(2, 3);
        assert!((release.ring_fraction() - 2.0 / 3.0).abs() < f32::EPSILON);
        assert!((release.with_tracks(5, 3).ring_fraction() - 1.0).abs() < f32::EPSILON);
        assert!(ReleaseDownloadStateVm::downloading().ring_fraction().abs() < f32::EPSILON);
        let partial = ReleaseDownloadStateVm::of_tracks(2, 3).with_title("Night Drive");
        assert_eq!(partial.count_text.as_deref(), Some("2 of 3"));
        assert_eq!(partial.a11y_label, "Partly downloaded, 2 of 3, Night Drive");
        assert_ne!(partial.state, ReleaseDownloadState::Downloading);
    }
}
