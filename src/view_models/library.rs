//! Library screen view-models.
//!
//! Pure projections of [`db::TrackRow`] + library-screen-owned state
//! ([`MbTrackStatus`]) into the strings the library inspector and album
//! detail rows render. Same layer rules as [`super`]: no GPUI imports,
//! no service mutation; constructed fresh each render.
//!
//! The album detail track row was the first call site to migrate, so
//! its projection ([`LibraryTrackRowVm`]) lives here. Future entries
//! (artist node summary, playlist row, `MusicBrainz` panel header) will
//! join as `library.rs` is whittled down.
//!
//! Per ADR 0023, this layer must not import screen modules. The
//! per-track `MusicBrainz` lookup state therefore lives here as
//! [`MbTrackStatus`]; the library screen depends on the view-model for
//! the type, not the other way around.

#![warn(clippy::pedantic)]

use crate::view_models::detail_selection::DetailRowKey;

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use musicindex_search::window_groups::WindowLength;

#[cfg(test)]
use crate::application::library_removal::LibraryRemovalImpact;
use crate::application::library_removal::{LibraryRemovalPlan, LibraryRemovalTarget};
use crate::application::queries::broadcast::{
    BroadcastReadinessReport, BroadcastReadinessState, BroadcastReadinessTrack,
};
use crate::application::queries::stored_values::FeedStoredValues;
use crate::db::{self, TrackRow};
use crate::feed_service;
use crate::localization::{self, label, message};
use crate::metadata::MusicBrainzLookupResult;
use crate::runtime::TagUpdateSnapshot;
use crate::view_models::album_page::AlbumNameLinkVm;
use crate::view_models::artist_groups::{
    artist_sections, ArtistGroup, ArtistGroupHeadingVm, ArtistGroupPages, ArtistSection,
    ArtistSectionsInput,
};
use crate::view_models::artist_identity::{
    name_feed_matches, name_label, unknown_artist_label, ArtistIdentity, ArtistNameKey,
    NameFeedEntry, NameFeedMatch, NameFeedMatches, UNKNOWN_ARTIST_TEXT,
};
use crate::view_models::artists_everything::{ArtistOrderKey, LibraryArtistRow};
use crate::view_models::collection_art::{CollectionArtVm, CollectionKind};
use crate::view_models::detail_selection::{LibraryReleaseFacts, ReleaseDownloaded};
use crate::view_models::download_progress::{DownloadActivity, DownloadPhase, FeedKey};
use crate::view_models::entity_detail::{
    EntityActionTarget, EntityActionVm, ReleaseMembershipState, TrackActionState,
    TrackMembershipState,
};
use crate::view_models::format::{fmt_date, fmt_duration, fmt_total_time};
use crate::view_models::inbox::{
    order_problem_tracks, update_items, InboxPageVm, InboxSetupItem, InboxTagWriteReport,
};
use crate::view_models::index_feed_singles::IndexFeedSingles;
use crate::view_models::index_name_list::{
    name_sort_key, recent_releases_status_row, IndexListStatusRowVm, IndexNameList,
    IndexNameListPage,
};
use crate::view_models::letter_bar::LetterKey;
pub(crate) use crate::view_models::library_removal::RemovalConfirmation;
use crate::view_models::library_removal::{
    LibraryRemovalConfirmationDisplay, LibraryRemovalConfirmationState,
};
use crate::view_models::library_search_facts::LibrarySearchFacts;
use crate::view_models::list_page::{
    ListPageHeadVm, ListPageKey, ListPageState, ListPages, ListScope, ListSort, ListView, NodeSorts,
};
#[cfg(test)]
use crate::view_models::list_selection::RowCheckState;
use crate::view_models::list_selection::{
    ListSelection, RowSelectionVm, SelectionMode, SelectionRow,
};
use crate::view_models::name_level_page::NameLevelLibraryRelease;
use crate::view_models::named_feeds::{FeedImages, NamedFeed};
use crate::view_models::pagination::pending_skeleton_count;
use crate::view_models::playlist_curation::{self, PlaylistRowDragVm};
use crate::view_models::playlist_detail::PlaylistDetailPageVm;
use crate::view_models::recent_feeds::{RecentFeedResultRow, RecentFeedsPageVm};
use crate::view_models::release_download_state::ReleaseDownloadStateVm;
use crate::view_models::release_kind::ReleaseKind;
use crate::view_models::release_page::{
    track_row_playlist_level, LibraryTrackMenuAvailability, TrackRowMenuAction, TrackRowMenuFacts,
    TrackRowMenuItemVm, TrackRowMenuVm, TrackRowRemoveLabel,
};
use crate::view_models::release_row_actions::{
    release_row_menu, ReleaseActionCounts, ReleaseRowActionFacts, ReleaseRowMenuVm, ReleaseRowState,
};
use crate::view_models::releases_everything::{
    self, loaded_index_release_title, recent_release_row, LastLoadedDate, LibraryReleaseEntry,
    ReleaseOrderKey, ReleasesDownloadPlan, ReleasesListCache, ReleasesListKey, ReleasesListRows,
    Revision,
};
use crate::view_models::role_words::{known_roles, type_label, KnownRole};
use crate::view_models::search_field_values::LibraryFieldValues;
use crate::view_models::search_results::{
    saved_search_window_page, FeedResultDisplay, IndexDetailDisplay, SearchLibraryLookup,
    SearchLibraryRelease, SearchLibraryTrack, SearchReleaseWindowFacts, SearchResultOrigin,
    TrackResultDisplay,
};
use crate::view_models::selection_action_bar::{
    SelectionActionBarInput, SelectionActionBarVm, SelectionActionCounts, SelectionItem,
};
use crate::view_models::sidebar::{SidebarCounts, SidebarDestination, SidebarVm};
use crate::view_models::singles_group::{
    library_single_artist_feeds, release_page_name_links, singles_groups,
    singles_groups_everything, SinglesGroup, SinglesGroupKey, SinglesGroupPageVm,
    SinglesGroupRowVm,
};
use crate::view_models::text_filter::contains_normalized;
#[cfg(test)]
use crate::view_models::text_filter::normalize;
use crate::view_models::window_group_page::WindowGroupPageVm;
use crate::view_models::window_groups::{
    group_key as window_group_key, NewReleasesLayout, NewReleasesLayoutItem, ReleasesWindowRows,
    WindowGroupKey, WindowGroupSource, WindowGroupTileVm,
};
use crate::view_models::workspace::{
    FrameHeaderActionDisplay, FrameNavigationEntry, MusicDestination, NavigationPathStart,
    ReleaseKey, TrackKey,
};
use crate::view_models::ActionStatusMessageDisplay;
use crate::view_models::TrackActionMessage;
use crate::views::{FeedMetadataFacts, LocalIdentityFacts, TrackRef};

fn new_release_label() -> &'static str {
    label("library-window-status-new")
}

/// Rendered-line threshold before descriptions start collapsed.
pub(crate) const DESCRIPTION_AUTO_COLLAPSE_LINES: usize = 5;

/// Estimated characters of one wrapped line, used to turn a source
/// line's character count into its estimated number of wrapped lines
/// (ADR 0047 item 8, amended 2026-10-16). The number is an estimate
/// before layout measurement exists, not a rendered character count.
pub(crate) const DESCRIPTION_CHARS_PER_LINE: usize = 90;

/// Tooltip shown when a track must be downloaded before metadata actions.
fn download_required_metadata_tooltip() -> &'static str {
    label("library-metadata-download-required")
}

/// Explicit disclosure state for long feed and track descriptions.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum DescriptionState {
    /// Description exceeds [`DESCRIPTION_AUTO_COLLAPSE_LINES`] before user input.
    AutoCollapsed,
    /// Description fits within [`DESCRIPTION_AUTO_COLLAPSE_LINES`] before user input.
    #[default]
    AutoExpanded,
    /// User explicitly collapsed the description.
    UserCollapsed,
    /// User explicitly expanded the description.
    UserExpanded,
}

impl DescriptionState {
    /// Project automatic disclosure from an estimated rendered line count.
    #[must_use]
    pub(crate) const fn project(line_count: usize) -> Self {
        if line_count > DESCRIPTION_AUTO_COLLAPSE_LINES {
            Self::AutoCollapsed
        } else {
            Self::AutoExpanded
        }
    }

    /// Re-project automatic states while preserving explicit user choices.
    #[must_use]
    pub(crate) const fn project_sticky(self, line_count: usize) -> Self {
        match self {
            Self::AutoCollapsed | Self::AutoExpanded => Self::project(line_count),
            Self::UserCollapsed | Self::UserExpanded => self,
        }
    }

    /// Toggle disclosure, converting automatic state to sticky user state.
    #[must_use]
    pub(crate) const fn toggle(self) -> Self {
        match self {
            Self::AutoCollapsed | Self::UserCollapsed => Self::UserExpanded,
            Self::AutoExpanded | Self::UserExpanded => Self::UserCollapsed,
        }
    }

    /// Whether the full description body should be visible.
    #[must_use]
    pub(crate) const fn is_visible(self) -> bool {
        matches!(self, Self::AutoExpanded | Self::UserExpanded)
    }
}

/// Estimate rendered description lines before layout measurement exists.
///
/// Each source line counts as its own estimated number of wrapped lines:
/// `ceil(chars / DESCRIPTION_CHARS_PER_LINE)`, with a minimum of one line
/// (ADR 0047 item 8, amended 2026-10-16). A long paragraph with no line
/// break thus collapses too, where a plain count of source lines never
/// would.
#[must_use]
pub(crate) fn description_line_count(description: Option<&str>) -> usize {
    let Some(description) = display_description_text(description) else {
        return 0;
    };
    description
        .lines()
        .map(|line| {
            line.chars()
                .count()
                .div_ceil(DESCRIPTION_CHARS_PER_LINE)
                .max(1)
        })
        .sum()
}

/// Return description text that is meaningful enough to display.
#[must_use]
pub(crate) fn display_description_text(description: Option<&str>) -> Option<&str> {
    description.map(str::trim).filter(|value| !value.is_empty())
}

/// "Show more" control of a collapsed, long description panel (ADR 0047
/// item 8, amended 2026-10-16).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct DescriptionShowMoreDisplay {
    /// "Show more".
    pub(crate) label: &'static str,
    /// "Show the full description".
    pub(crate) a11y_label: &'static str,
}

/// What a description panel shows (ADR 0047 item 8, amended 2026-10-16).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct DescriptionDisclosureDisplay {
    /// The header shows the closed chevron and "show".
    pub(crate) collapsed: bool,
    /// The text to show. `None` shows no body.
    pub(crate) body: Option<String>,
    /// "Show more" at the end of a preview. `None` when the full text
    /// shows.
    pub(crate) show_more: Option<DescriptionShowMoreDisplay>,
}

impl DescriptionDisclosureDisplay {
    /// Project what a description panel shows, from its full text and its
    /// disclosure state (ADR 0047 item 8, amended 2026-10-16).
    ///
    /// A visible state (`AutoExpanded`, `UserExpanded`) always shows the
    /// full text, with an open header and no "Show more". A collapsed
    /// state (`AutoCollapsed`, `UserCollapsed`) shows a preview and "Show
    /// more" for a long description, or no body at all for a short one.
    #[must_use]
    pub(crate) fn project(text: &str, state: DescriptionState) -> Self {
        if state.is_visible() {
            return Self {
                collapsed: false,
                body: Some(text.to_string()),
                show_more: None,
            };
        }
        if description_line_count(Some(text)) > DESCRIPTION_AUTO_COLLAPSE_LINES {
            return Self {
                collapsed: true,
                body: Some(description_preview(text)),
                show_more: Some(DescriptionShowMoreDisplay {
                    label: label("library-description-show-more"),
                    a11y_label: label("library-description-show-more-accessible"),
                }),
            };
        }
        Self {
            collapsed: true,
            body: None,
            show_more: None,
        }
    }
}

/// Cut `text` to its first [`DESCRIPTION_AUTO_COLLAPSE_LINES`] estimated
/// wrapped lines (ADR 0047 item 8, amended 2026-10-16).
///
/// The cut falls at the last word boundary inside that budget, and the
/// result ends with "…". The cut never falls inside a word, and it never
/// falls inside a multi-byte character: both the line budget and the
/// character budget walk `char` boundaries, never byte offsets.
fn description_preview(text: &str) -> String {
    let mut budget_lines = DESCRIPTION_AUTO_COLLAPSE_LINES;
    let mut kept_lines: Vec<&str> = Vec::new();
    for line in text.lines() {
        let wrapped = line
            .chars()
            .count()
            .div_ceil(DESCRIPTION_CHARS_PER_LINE)
            .max(1);
        if wrapped <= budget_lines {
            kept_lines.push(line);
            budget_lines -= wrapped;
            if budget_lines == 0 {
                break;
            }
            continue;
        }
        let char_budget = budget_lines * DESCRIPTION_CHARS_PER_LINE;
        let end_byte = line
            .char_indices()
            .nth(char_budget)
            .map_or(line.len(), |(byte_index, _)| byte_index);
        let candidate = &line[..end_byte];
        let cut_at = candidate
            .rfind(char::is_whitespace)
            .unwrap_or(candidate.len());
        kept_lines.push(candidate[..cut_at].trim_end());
        break;
    }
    message(
        "library-description-preview",
        &[("text", kept_lines.join("\n").trim_end().into())],
    )
}

/// Read the disclosure state of a keyed description, by its stored
/// toggle, or its auto projection when no toggle is stored yet (ADR 0084
/// Decision 4, ADR 0047 item 8 amended 2026-10-16).
///
/// The Index release and the Index track pages each keep one map of this
/// shape, for the session only. This function and
/// [`toggle_keyed_description_state`] carry no GPUI type, so a test calls
/// them directly, with a plain map.
#[must_use]
pub(crate) fn keyed_description_state<K, Q>(
    states: &BTreeMap<K, DescriptionState>,
    key: &Q,
    description: &str,
) -> DescriptionState
where
    K: Ord + std::borrow::Borrow<Q>,
    Q: Ord + ?Sized,
{
    states
        .get(key)
        .copied()
        .unwrap_or_else(|| DescriptionState::project(description_line_count(Some(description))))
}

/// Toggle the disclosure state of a keyed description, in place (ADR 0084
/// Decision 4). The caller's map holds the result for the session.
pub(crate) fn toggle_keyed_description_state<K, Q>(
    states: &mut BTreeMap<K, DescriptionState>,
    key: &Q,
    description: &str,
) where
    K: Ord + std::borrow::Borrow<Q>,
    Q: Ord + ToOwned<Owned = K> + ?Sized,
{
    let current = keyed_description_state(states, key, description);
    states.insert(key.to_owned(), current.toggle());
}

/// Library track inspector panels that require explicit disclosure.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum InspectorPanelKind {
    /// Embedded-tag comparison panel.
    CompareId3,
    /// `MusicBrainz` lookup result panel.
    MusicBrainz,
    /// The Inspect Sources sheet of the track page (ADR 0089 Decision 8,
    /// ADR 0101 Decision 8). It is closed by default.
    Sources,
}

/// Whether Compare ID3 controls are available for the track.
#[must_use]
pub(crate) const fn compare_id3_enabled(is_downloaded: bool) -> bool {
    is_downloaded
}

/// Whether `MusicBrainz` controls are available for the track.
#[must_use]
pub(crate) const fn musicbrainz_enabled(is_downloaded: bool) -> bool {
    is_downloaded
}

/// Stateful, GPUI-free track-inspector disclosure contract.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LibraryTrackInspectorState {
    pub(crate) inspector_expanded_panels: BTreeSet<InspectorPanelKind>,
    pub(crate) description_state: DescriptionState,
}

impl LibraryTrackInspectorState {
    /// Construct inspector state from an estimated description line count.
    #[must_use]
    pub(crate) fn new(description_line_count: usize) -> Self {
        Self {
            inspector_expanded_panels: BTreeSet::new(),
            description_state: DescriptionState::project(description_line_count),
        }
    }

    /// Mark an advanced panel as expanded.
    pub(crate) fn expand_panel(&mut self, kind: InspectorPanelKind) {
        self.inspector_expanded_panels.insert(kind);
    }

    /// Mark an advanced panel as collapsed.
    pub(crate) fn collapse_panel(&mut self, kind: InspectorPanelKind) {
        self.inspector_expanded_panels.remove(&kind);
    }

    /// Toggle an advanced panel.
    pub(crate) fn toggle_panel(&mut self, kind: InspectorPanelKind) {
        if self.is_panel_expanded(kind) {
            self.collapse_panel(kind);
        } else {
            self.expand_panel(kind);
        }
    }

    /// Return whether an advanced panel is expanded.
    #[must_use]
    pub(crate) fn is_panel_expanded(&self, kind: InspectorPanelKind) -> bool {
        self.inspector_expanded_panels.contains(&kind)
    }

    /// Toggle the track description disclosure state.
    pub(crate) fn toggle_description(&mut self) {
        self.description_state = self.description_state.toggle();
    }

    /// Re-project auto description state while preserving user choices.
    pub(crate) fn project_description(&mut self, line_count: usize) {
        self.description_state = self.description_state.project_sticky(line_count);
    }

    /// Display projection consumed by later inspector rendering tasks.
    #[must_use]
    pub(crate) fn display(&self, is_downloaded: bool) -> LibraryTrackInspectorDisplay {
        LibraryTrackInspectorDisplay {
            inspector_expanded_panels: self.inspector_expanded_panels.clone(),
            description_state: self.description_state,
            compare_id3_enabled: compare_id3_enabled(is_downloaded),
            musicbrainz_enabled: musicbrainz_enabled(is_downloaded),
        }
    }
}

impl Default for LibraryTrackInspectorState {
    fn default() -> Self {
        Self::new(0)
    }
}

/// Takes the pending Inspect Sources request when `track_id` mounts. It
/// returns `true` once, for the track of the request (ADR 0089 Decision 8).
#[must_use]
pub(crate) fn take_inspect_sources_request(pending: &mut Option<i64>, track_id: i64) -> bool {
    if *pending == Some(track_id) {
        *pending = None;
        true
    } else {
        false
    }
}

/// Display contract for track-inspector disclosure and panel availability.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LibraryTrackInspectorDisplay {
    pub(crate) inspector_expanded_panels: BTreeSet<InspectorPanelKind>,
    pub(crate) description_state: DescriptionState,
    pub(crate) compare_id3_enabled: bool,
    pub(crate) musicbrainz_enabled: bool,
}

impl LibraryTrackInspectorDisplay {
    /// Returns whether the Compare ID3 panel should be visible.
    #[must_use]
    pub(crate) fn show_compare_id3_panel(&self) -> bool {
        self.compare_id3_enabled
            && self
                .inspector_expanded_panels
                .contains(&InspectorPanelKind::CompareId3)
    }

    /// Returns whether the `MusicBrainz` panel should be visible.
    #[must_use]
    pub(crate) fn show_musicbrainz_panel(&self) -> bool {
        self.musicbrainz_enabled
            && self
                .inspector_expanded_panels
                .contains(&InspectorPanelKind::MusicBrainz)
    }

    /// Returns whether the Inspect Sources sheet is open (ADR 0089
    /// Decision 8).
    #[must_use]
    pub(crate) fn inspect_sources_open(&self) -> bool {
        self.inspector_expanded_panels
            .contains(&InspectorPanelKind::Sources)
    }

    /// Tooltip for disabled Compare ID3 controls.
    #[must_use]
    pub(crate) fn compare_id3_tooltip_text(&self) -> Option<&'static str> {
        if self.compare_id3_enabled {
            None
        } else {
            Some(download_required_metadata_tooltip())
        }
    }

    /// Tooltip for disabled `MusicBrainz` controls.
    #[must_use]
    pub(crate) fn musicbrainz_tooltip_text(&self) -> Option<&'static str> {
        if self.musicbrainz_enabled {
            None
        } else {
            Some(download_required_metadata_tooltip())
        }
    }
}

/// Per-track `MusicBrainz` lookup state owned by the library screen and
/// projected into display by [`LibraryTrackRowVm`].
#[derive(Clone, Debug)]
pub(crate) enum MbTrackStatus {
    Pending,
    Processing,
    Done(usize),
    Skipped,
}

/// Display-ready projection of a [`TrackRow`] in the library album
/// detail listing.
///
/// Borrow-only — constructed fresh each render and dropped before the
/// element tree is painted.
pub(crate) struct LibraryTrackRowVm<'a> {
    track: &'a TrackRow,
    mb: Option<&'a MbTrackStatus>,
}

/// One artist node in the library sidebar tree. Owns a flat list of
/// album nodes; the screen handles expansion and rendering.
#[derive(Clone, Debug)]
pub(crate) struct ArtistNode {
    pub(crate) name: String,
    pub(crate) albums: Vec<AlbumNode>,
}

/// One album node — a feed in podcast terms — under an artist. Holds
/// the embedded track rows so the album-detail panel can render
/// without re-querying the DB.
#[derive(Clone, Debug)]
pub(crate) struct AlbumNode {
    pub(crate) name: String,
    pub(crate) feed_id: Option<i64>,
    pub(crate) feed_guid: Option<String>,
    pub(crate) feed_url: Option<String>,
    pub(crate) language: Option<String>,
    pub(crate) description: Option<String>,
    pub(crate) image_href: Option<String>,
    /// The feeds that this album names, in their RSS sequence (ADR 0085
    /// Decisions 5 and 6, carries ADR 0077 Decision 2, packet 004). Empty
    /// when the album names no feed.
    pub(crate) named_feeds: Vec<NamedFeed>,
    pub(crate) identity_facts: LocalIdentityFacts,
    pub(crate) metadata_facts: Box<FeedMetadataFacts>,
    /// The stored values of the feed from the stored value projection
    /// (ADR 0075 packet 020). `None` for an album without a feed row.
    pub(crate) stored_values: Option<Box<FeedStoredValues>>,
    pub(crate) tracks: Vec<TrackRow>,
}

/// Top-level structure of the library sidebar — a list of artist
/// nodes, each with their albums.
#[derive(Clone, Debug, Default)]
pub(crate) struct LibraryTree {
    pub(crate) artists: Vec<ArtistNode>,
}

impl LibraryTree {
    /// The channel image of each feed that an album of the tree names
    /// (ADR 0084 Decision 12), in tree order. The Artists rows and the
    /// singles groups read the image of a feed from this one map.
    #[must_use]
    pub(crate) fn feed_images(&self) -> FeedImages<'_> {
        FeedImages::from_feeds(
            self.artists
                .iter()
                .flat_map(|artist| artist.albums.iter())
                .flat_map(|album| album.named_feeds.iter()),
        )
    }
}

/// Pure data snapshots loaded by the library screen.
///
/// This groups DB-derived read models and in-flight metadata/feed state
/// behind the view-model boundary. It intentionally carries no GPUI
/// framework values; image caches and subscriptions stay in `LibraryApp`.
#[derive(Clone, Debug, Default)]
pub(crate) struct LibrarySnapshot {
    tree: LibraryTree,
    playlists: Vec<db::Playlist>,
    /// The first four images of each playlist, by playlist id (ADR 0084
    /// Decision 12).
    playlist_covers: BTreeMap<i64, Vec<String>>,
    playlist_tracks: Vec<TrackRow>,
    mb_status: BTreeMap<i64, MbTrackStatus>,
    staged_musicbrainz: BTreeMap<i64, MusicBrainzLookupResult>,
    in_flight_feed_checks: HashSet<i64>,
    feed_update_state: FeedUpdateState,
}

/// Display-ready projection for the Playlists destination list (ADR 0084
/// Decision 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlaylistSidebarVm {
    pub(crate) header_id: &'static str,
    pub(crate) add_button_id: &'static str,
    pub(crate) new_playlist_input_id: &'static str,
    pub(crate) new_playlist_add_button_id: &'static str,
    pub(crate) heading: &'static str,
    pub(crate) add_label: &'static str,
    pub(crate) new_playlist_add_label: &'static str,
    pub(crate) creating_playlist: bool,
    pub(crate) rows: Vec<PlaylistSidebarRowVm>,
}

impl PlaylistSidebarVm {
    /// Gives each playlist row its mark: a row is marked when it opens
    /// `entry`, the playlist page that Back left open (R-NAV-2 item 2).
    #[must_use]
    pub(crate) fn with_marked(mut self, entry: Option<&FrameNavigationEntry>) -> Self {
        for row in &mut self.rows {
            row.marked = matches!(
                entry,
                Some(FrameNavigationEntry::PlaylistDetail(id)) if *id == row.id
            );
            // R-NAV-2 item 2: the page that Back left open is marked, not
            // selected. The list is the open page now, so only the mark shows.
            if row.marked {
                row.selected = false;
            }
        }
        self
    }
}

/// One playlist row in the library sidebar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlaylistSidebarRowVm {
    pub(crate) id: i64,
    pub(crate) element_id: String,
    pub(crate) name: String,
    pub(crate) track_count_label: String,
    /// The type dot and word of the row (ADR 0089 Decision 6).
    pub(crate) type_tag: RowTypeTag,
    pub(crate) selected: bool,
    /// The art of the playlist in the logo frame (ADR 0084 Decision 12).
    pub(crate) art: CollectionArtVm,
    /// `true` when this row opens the page that Back left open over the
    /// Playlists list (R-NAV-2 item 2).
    pub(crate) marked: bool,
    /// `true` when the row has the keyboard cursor and the list shows it
    /// (ADR 0092 Decision 1).
    pub(crate) focused: bool,
    /// The item menu of the row: Rename and Delete (ADR 0089 Decision 6).
    pub(crate) menu: TrackRowMenuVm,
    /// The delete confirmation of the playlist page. "Delete…" in the menu
    /// opens the same one (ADR 0101 Decision 5).
    pub(crate) delete_confirmation: PlaylistDeleteConfirmation,
    /// The drag fact of the row. It is `Some` only with the sort Curator
    /// Order, not reversed, in the Rows view (ADR 0089 amendment of
    /// 2026-11-08).
    pub(crate) drag: Option<PlaylistRowDragVm>,
    /// The place of the row in the shown list, from 0. A drop on the row
    /// moves the dragged playlist to this place.
    pub(crate) shown_index: usize,
}

/// The item menu of a playlist row of the My playlists list (ADR 0089
/// Decision 6). Its items are the page actions Rename and Delete, and, when
/// the curator can move the row (ADR 0089 amendment of 2026-11-08), Move Up
/// and Move Down. They are the keyboard way to move a playlist, so a row that
/// is first has no Move Up, and a row that is last has no Move Down. The order
/// of the items is Rename, Move Up, Move Down, Delete. A destructive item is
/// last.
#[must_use]
pub(crate) fn playlist_row_menu_with_moves(
    playlist_id: i64,
    name: &str,
    can_move_up: bool,
    can_move_down: bool,
) -> TrackRowMenuVm {
    let item =
        |action, id: &str, label: &str, a11y_label: String, destructive| TrackRowMenuItemVm {
            action,
            id: format!("playlist-row-{playlist_id}-{id}"),
            label: label.to_owned(),
            a11y_label,
            destructive,
            disabled: false,
        };
    TrackRowMenuVm {
        id: format!("playlist-row-{playlist_id}-menu"),
        trigger_tooltip: label("library-release-menu-more"),
        trigger_a11y_label: message(
            "library-release-menu-more-accessible",
            &[("title", name.into())],
        ),
        items: [
            Some(item(
                TrackRowMenuAction::RenamePlaylist,
                "rename",
                label("library-playlist-rename"),
                message(
                    "library-playlist-row-rename-accessible",
                    &[("name", name.into())],
                ),
                false,
            )),
            can_move_up.then(|| {
                item(
                    TrackRowMenuAction::MoveUp,
                    "move-up",
                    label("library-playlist-move-up"),
                    message(
                        "library-playlist-row-move-up-accessible",
                        &[("name", name.into())],
                    ),
                    false,
                )
            }),
            can_move_down.then(|| {
                item(
                    TrackRowMenuAction::MoveDown,
                    "move-down",
                    label("library-playlist-move-down"),
                    message(
                        "library-playlist-row-move-down-accessible",
                        &[("name", name.into())],
                    ),
                    false,
                )
            }),
            Some(item(
                TrackRowMenuAction::DeletePlaylist,
                "delete",
                label("library-playlist-delete-open"),
                message(
                    "library-playlist-row-delete-accessible",
                    &[("name", name.into())],
                ),
                true,
            )),
        ]
        .into_iter()
        .flatten()
        .collect(),
        playlist_level: track_row_playlist_level(),
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ShowCueMenuState {
    #[default]
    Empty,
    ReplaceAvailable,
    ReplaceUnavailable,
}

#[must_use]
pub(crate) fn playlist_row_menu_with_cue(
    playlist_id: i64,
    name: &str,
    can_move_up: bool,
    can_move_down: bool,
    cue_state: ShowCueMenuState,
) -> TrackRowMenuVm {
    let mut menu = playlist_row_menu_with_moves(playlist_id, name, can_move_up, can_move_down);
    let cue_item = TrackRowMenuItemVm {
        action: TrackRowMenuAction::LoadShowCue,
        id: format!("playlist-row-{playlist_id}-show-cue"),
        label: if cue_state == ShowCueMenuState::Empty {
            label("library-playlist-load-show-cue")
        } else {
            label("library-playlist-replace-show-cue")
        }
        .to_owned(),
        a11y_label: if cue_state == ShowCueMenuState::Empty {
            message(
                "library-playlist-load-show-cue-accessible",
                &[("name", name.into())],
            )
        } else {
            message(
                "library-playlist-replace-show-cue-accessible",
                &[("name", name.into())],
            )
        },
        destructive: false,
        disabled: cue_state == ShowCueMenuState::ReplaceUnavailable,
    };
    menu.items.insert(1, cue_item);
    menu
}

/// The drag fact of a track row (ADR 0101 Decision 6, task 008). A row
/// with this fact starts a drag of its tracks. The drop adds each track to
/// a playlist, in this order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TrackDragVm {
    /// The Library track ids, in list order. Outside selection mode, the
    /// list holds the one track of the row.
    pub(crate) track_ids: Vec<i64>,
    /// The text that the drag preview shows: the title of one track, or
    /// the count of a selection, for example "3 tracks".
    pub(crate) label: String,
}

impl TrackDragVm {
    /// The drag of one track outside selection mode. The preview shows its
    /// title (ADR 0084 task 031, decision D9).
    #[must_use]
    pub(crate) fn one(track_id: i64, title: &str) -> Self {
        Self {
            track_ids: vec![track_id],
            label: title.to_owned(),
        }
    }

    /// The drag of a row in selection mode (ADR 0101 Decision 6, amended
    /// 2026-10-21). A checked row carries each checked Library track of
    /// `checked_track_ids`, in list order, and the preview shows the
    /// count. A row that is not checked, and an empty list, give `None`.
    #[must_use]
    pub(crate) fn selection(checked: bool, checked_track_ids: &[i64]) -> Option<Self> {
        if !checked || checked_track_ids.is_empty() {
            return None;
        }
        let count = checked_track_ids.len();
        Some(Self {
            track_ids: checked_track_ids.to_vec(),
            label: message("library-playlist-track-count", &[("count", count.into())]),
        })
    }
}

/// Whether a playlist row accepts a dropped track (ADR 0083 task 008,
/// decision D7). `source_playlist` is the playlist of a dragged playlist
/// entry, and `None` for a track row. The row of the playlist that holds
/// the entry does not accept it.
#[must_use]
pub(crate) fn playlist_accepts_drop(source_playlist: Option<i64>, target_playlist: i64) -> bool {
    source_playlist != Some(target_playlist)
}

/// Whether the sidebar row of `destination` is spring-loaded (ADR 0101
/// Decision 6, as amended on 2026-10-20). Only "Playlists" opens while a
/// dragged track stays over it.
#[must_use]
pub(crate) const fn destination_is_spring_loaded(destination: MusicDestination) -> bool {
    matches!(destination, MusicDestination::Playlists)
}

/// The navigation of a spring-load open (ADR 0083 task 008, decision D1).
/// It is the same navigation as a click on the sidebar row: a new path
/// starts at the destination (ADR 0084 Decision 9).
#[must_use]
pub(crate) const fn spring_load_navigation(
    destination: MusicDestination,
) -> (FrameNavigationEntry, NavigationPathStart) {
    (
        FrameNavigationEntry::Destination(destination),
        NavigationPathStart::NewPath,
    )
}

/// The generation of one spring-load timer. A timer of an earlier
/// generation opens nothing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SpringLoadGeneration(u64);

/// The spring-load state of the sidebar (ADR 0083 task 008, decision D1).
///
/// The state holds no GPUI type and reads no clock. The host gives the
/// time to each call, and the host starts one timer for each generation.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct SpringLoadVm {
    generation: u64,
    /// The destination of the running timer and the time it started.
    armed: Option<(MusicDestination, Instant)>,
}

impl SpringLoadVm {
    /// The pointer of a drag comes onto the sidebar row of `destination`.
    /// This starts a timer only for a spring-loaded destination that the
    /// list column does not show, and only when no timer runs. The return
    /// value is the generation of the new timer.
    pub(crate) fn enter(
        &mut self,
        destination: MusicDestination,
        active_destination: MusicDestination,
        page_open: bool,
        now: Instant,
    ) -> Option<SpringLoadGeneration> {
        if !destination_is_spring_loaded(destination)
            || (destination == active_destination && !page_open)
            || self.armed.is_some()
        {
            return None;
        }
        self.generation = self.generation.wrapping_add(1);
        self.armed = Some((destination, now));
        Some(SpringLoadGeneration(self.generation))
    }

    /// The pointer goes off the row. The timer stops.
    pub(crate) fn leave(&mut self) {
        self.armed = None;
    }

    /// The drag ends, with a drop or with no drop. The timer stops.
    pub(crate) fn end_drag(&mut self) {
        self.armed = None;
    }

    /// The timer of `generation` ends at `now`. This gives the destination
    /// to open one time, when the generation is the current one and the
    /// pointer stayed on the row for `delay`. Then the state stops.
    pub(crate) fn fire(
        &mut self,
        generation: SpringLoadGeneration,
        now: Instant,
        delay: Duration,
    ) -> Option<MusicDestination> {
        let (destination, started) = self.armed?;
        if generation.0 != self.generation || now.saturating_duration_since(started) < delay {
            return None;
        }
        self.armed = None;
        Some(destination)
    }
}

/// Static labels for the Library shell chrome.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LibraryChromeDisplay {
    pub(crate) search_button_id: &'static str,
    pub(crate) playlist_detail_scroll_id: &'static str,
    pub(crate) track_detail_scroll_id: &'static str,
    pub(crate) search_placeholder: &'static str,
    pub(crate) new_playlist_placeholder: &'static str,
    pub(crate) search_heading: &'static str,
    pub(crate) search_button_label: &'static str,
}

impl LibraryChromeDisplay {
    fn new() -> Self {
        Self {
            search_button_id: "lib-search-btn",
            playlist_detail_scroll_id: "playlist-detail-scroll",
            track_detail_scroll_id: "track-detail-scroll",
            search_placeholder: label("library-search-placeholder"),
            new_playlist_placeholder: label("library-playlist-create-placeholder"),
            search_heading: label("library-search-heading"),
            search_button_label: crate::localization::label("shell-toolbar-search-submit"),
        }
    }
}

/// Status text plus severity for the Library shell.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct LibraryStatusSnapshot {
    pub(crate) text: String,
    pub(crate) is_error: bool,
}

impl LibraryStatusSnapshot {
    #[must_use]
    fn new(text: impl Into<String>, is_error: bool) -> Self {
        Self {
            text: text.into(),
            is_error,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AlbumThumbDisplay {
    pub(crate) fallback_icon: &'static str,
}

/// Action kind for the feed-update toolbar.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FeedUpdateActionKind {
    ApplyUpdates,
    CheckAllFeeds,
}

/// Display contract for the feed-update toolbar action.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct FeedUpdateActionDisplay {
    pub(crate) kind: FeedUpdateActionKind,
    pub(crate) button_id: &'static str,
    pub(crate) label: String,
    pub(crate) disabled: bool,
}

/// Display contract for the feed-update toolbar row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct FeedUpdateDisplay {
    pub(crate) state_label: Option<&'static str>,
    pub(crate) status_message: Option<String>,
    pub(crate) action: FeedUpdateActionDisplay,
}

/// Pure counts from a `Check all feeds` plus route-repair run.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct FeedCheckRouteRepairOutcome {
    /// Subscribed feeds checked for `MusicIndex` staleness.
    pub(crate) feeds_checked: usize,
    /// Feeds whose updates were applied before route repair.
    pub(crate) feeds_changed: usize,
    /// Feed or tag-write errors from applying feed updates.
    pub(crate) feed_update_failures: usize,
    /// Tracks whose route tag was written.
    pub(crate) route_tags_repaired: usize,
    /// Tracks that need the publisher to add routes upstream.
    pub(crate) route_tags_no_routes_upstream: usize,
    /// Tracks whose repair failed.
    pub(crate) route_tag_failures: usize,
}

impl FeedCheckRouteRepairOutcome {
    /// Creates route-repair counts for the feed-update status row.
    #[must_use]
    pub(crate) const fn new(
        feeds_checked: usize,
        feeds_changed: usize,
        feed_update_failures: usize,
        route_tags_repaired: usize,
        route_tags_no_routes_upstream: usize,
        route_tag_failures: usize,
    ) -> Self {
        Self {
            feeds_checked,
            feeds_changed,
            feed_update_failures,
            route_tags_repaired,
            route_tags_no_routes_upstream,
            route_tag_failures,
        }
    }
}

/// Completion state for one readiness-row route repair.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BroadcastRouteRepairCompletion {
    /// Local track database id.
    pub(crate) track_id: i64,
    /// Best available track title.
    pub(crate) title: Option<String>,
    /// Completion status.
    pub(crate) status: BroadcastRouteRepairCompletionStatus,
}

impl BroadcastRouteRepairCompletion {
    /// Creates a completion state for one row repair.
    #[must_use]
    pub(crate) fn new(
        track_id: i64,
        title: Option<String>,
        status: BroadcastRouteRepairCompletionStatus,
    ) -> Self {
        Self {
            track_id,
            title,
            status,
        }
    }
}

/// Typed completion status for one readiness-row route repair.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum BroadcastRouteRepairCompletionStatus {
    /// The tag was written.
    Repaired,
    /// `MusicIndex` still has no routes for the track or feed.
    NoRoutesUpstream,
    /// The file was already ready when the command checked it.
    Skipped,
    /// The command failed before it could repair the row.
    Failed {
        /// Failure reason from the command.
        reason: String,
    },
}

/// Pure command intent for appending one or more library tracks to a playlist.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PlaylistAppendIntent {
    playlist_id: i64,
    track_ids: Vec<i64>,
    playlist_name: String,
}

/// Pure result counts for a completed playlist append command.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct PlaylistAppendOutcome {
    appended: usize,
    downloaded: usize,
    failed: usize,
}

impl PlaylistAppendOutcome {
    #[must_use]
    pub(crate) fn new(appended: usize, downloaded: usize, failed: usize) -> Self {
        Self {
            appended,
            downloaded,
            failed,
        }
    }
}

/// Pure result data for a completed library track subscription.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TrackSubscribeOutcome {
    path_label: String,
    format_warning: Option<String>,
}

impl TrackSubscribeOutcome {
    #[must_use]
    pub(crate) fn new(path_label: impl Into<String>, format_warning: Option<String>) -> Self {
        Self {
            path_label: path_label.into(),
            format_warning,
        }
    }
}

/// Display/status projection for the library track action row.
///
/// The screen owns click handlers and panel rendering; this VM owns the
/// button labels and subscription-message classification.
pub(crate) struct LibraryTrackActionVm<'a> {
    subscription_message: Option<&'a TrackActionMessage>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LibraryTrackPlaylistDisplay {
    pub(crate) popover_id: String,
    pub(crate) trigger_label: &'static str,
}

/// Display contract for a track row inside an album detail list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LibraryTrackRowDisplay {
    pub(crate) row_id: String,
    pub(crate) toggle_button_id: String,
    pub(crate) state_label: Option<&'static str>,
}

/// Source bucket for a row in the workspace content-list frame.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ContentListRowSource {
    /// Row belongs to the local library.
    Library,
    /// Row is available from the remote index but is not local.
    Index,
}

impl ContentListRowSource {
    const fn from_search_result_origin(origin: SearchResultOrigin) -> Self {
        match origin {
            SearchResultOrigin::Library => Self::Library,
            SearchResultOrigin::Index => Self::Index,
        }
    }

    const fn as_search_result_origin(self) -> SearchResultOrigin {
        match self {
            Self::Library => SearchResultOrigin::Library,
            Self::Index => SearchResultOrigin::Index,
        }
    }
}

fn row_state_label_for_source(source: ContentListRowSource) -> Option<&'static str> {
    match source {
        ContentListRowSource::Library => None,
        ContentListRowSource::Index => Some(new_release_label()),
    }
}

/// Entity kind carried by a mixed Music content row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ContentListEntityKind {
    /// Release row.
    Release,
    /// Track row.
    Track,
}

impl ContentListEntityKind {
    fn a11y_label(self) -> &'static str {
        match self {
            Self::Release => label("library-row-kind-release-accessible"),
            Self::Track => label("library-row-kind-track-accessible"),
        }
    }
}

/// Display-ready entity badge for a mixed Music content row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ContentListEntityBadgeDisplay {
    /// Entity kind represented by the badge.
    pub(crate) kind: ContentListEntityKind,
    /// Visible badge label.
    pub(crate) label: &'static str,
    /// Accessibility label for assistive technologies and tooltips.
    pub(crate) a11y_label: &'static str,
}

impl ContentListEntityBadgeDisplay {
    /// The entity badge of one mixed content-list row. A release row's
    /// label names its resolved kind (ADR 0084 Decision 5): "Album", "EP"
    /// or "Single", in place of "Release". The badge kind, its color and
    /// its icon stay the row's entity type.
    fn for_kind(kind: &ContentListRowKind) -> Self {
        let entity_kind = kind.entity_kind();
        Self {
            kind: entity_kind,
            label: kind.badge_label(),
            a11y_label: entity_kind.a11y_label(),
        }
    }
}

/// Library-membership state for a mixed Music content row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ContentListLibraryBadgeState {
    /// Row is already in the local library.
    InLibrary,
    /// Row is available from the index and is not local.
    NotInLibrary,
}

impl ContentListLibraryBadgeState {
    const fn from_source(source: ContentListRowSource) -> Self {
        match source {
            ContentListRowSource::Library => Self::InLibrary,
            ContentListRowSource::Index => Self::NotInLibrary,
        }
    }

    /// The visible word. ADR 0084 Decision 8 gives the state word to each
    /// Library item only, so an Index item shows no word. The operator
    /// confirmed this on 2026-10-16: no word makes a Library item easy to
    /// see.
    fn label(self) -> Option<&'static str> {
        match self {
            Self::InLibrary => Some(label("library-window-status-in-library")),
            Self::NotInLibrary => None,
        }
    }

    fn a11y_label(self) -> &'static str {
        match self {
            Self::InLibrary => label("library-row-in-library-accessible"),
            Self::NotInLibrary => label("library-row-not-in-library-accessible"),
        }
    }
}

/// Display-ready library badge for a mixed Music content row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ContentListLibraryBadgeDisplay {
    /// Library-membership state represented by the badge.
    pub(crate) state: ContentListLibraryBadgeState,
    /// Visible badge label. `None` shows no word (ADR 0084 Decision 8).
    pub(crate) label: Option<&'static str>,
    /// Accessibility label for assistive technologies and tooltips.
    pub(crate) a11y_label: &'static str,
}

impl ContentListLibraryBadgeDisplay {
    fn for_source(source: ContentListRowSource) -> Self {
        let state = ContentListLibraryBadgeState::from_source(source);
        Self {
            state,
            label: state.label(),
            a11y_label: state.a11y_label(),
        }
    }
}

/// Typed activation for a mixed Music content row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ContentListRowActivation {
    /// The whole row activates its default drill-down.
    OpenContentRow,
    /// The row has no whole-row click target.
    None,
}

impl ContentListRowActivation {
    const fn accepts_click(self) -> bool {
        matches!(self, Self::OpenContentRow)
    }
}

/// Typed action available from one mixed Music content row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ContentListRowActionKind {
    /// Retry the payment-route tag repair for one local track.
    RepairBroadcastRoutes {
        /// Local track database id.
        track_id: i64,
    },
    /// Confirm that the show plays a track with the "removed from feed" mark
    /// (ADR 0076 Decision 7).
    ConfirmRemovedFromFeed {
        /// Local track database id.
        track_id: i64,
    },
}

/// Typed availability for a mixed Music content row action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ContentListRowActionAvailability {
    /// The action can be run.
    Available,
    /// The row already has this action in flight.
    Working,
}

impl ContentListRowActionAvailability {
    /// Returns whether a renderer should disable the control.
    #[must_use]
    pub(crate) const fn disabled(self) -> bool {
        matches!(self, Self::Working)
    }
}

/// Display-ready action for one mixed Music content row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ContentListRowActionDisplay {
    /// Typed action identity and target.
    pub(crate) kind: ContentListRowActionKind,
    /// Stable renderer id.
    pub(crate) id: String,
    /// Visible action label.
    pub(crate) label: String,
    /// Accessibility label for the action.
    pub(crate) a11y_label: String,
    /// Typed action availability.
    pub(crate) availability: ContentListRowActionAvailability,
}

impl ContentListRowActionDisplay {
    fn repair_broadcast_routes(track_id: i64, title: &str, working: bool) -> Self {
        let availability = if working {
            ContentListRowActionAvailability::Working
        } else {
            ContentListRowActionAvailability::Available
        };
        Self {
            kind: ContentListRowActionKind::RepairBroadcastRoutes { track_id },
            id: format!("broadcast-readiness-fix-routes-{track_id}"),
            label: if working {
                label("library-readiness-repair-working")
            } else {
                label("library-readiness-fix-routes")
            }
            .to_owned(),
            a11y_label: if working {
                message(
                    "library-readiness-repair-working-accessible",
                    &[("title", title.into())],
                )
            } else {
                message(
                    "library-readiness-fix-routes-accessible",
                    &[("title", title.into())],
                )
            },
            availability,
        }
    }

    fn confirm_removed_from_feed(track_id: i64, title: &str) -> Self {
        Self {
            kind: ContentListRowActionKind::ConfirmRemovedFromFeed { track_id },
            id: format!("broadcast-readiness-confirm-removed-{track_id}"),
            label: label("library-readiness-confirm-removed").to_owned(),
            a11y_label: message(
                "library-readiness-confirm-removed-accessible",
                &[("title", title.into())],
            ),
            availability: ContentListRowActionAvailability::Available,
        }
    }

    /// Returns whether a renderer should disable the control.
    #[must_use]
    pub(crate) const fn disabled(&self) -> bool {
        self.availability.disabled()
    }
}

/// Existing entity display carried by a mixed Music content row.
///
/// ADR 0062 scoped this to Release and Track rows. Artist rows, and the
/// expansion affordance both row kinds once carried, are deferred until the
/// index recency source exposes artist rows; see
/// `docs/adr/0062-content-list-tri-state-and-recency-rows.md`.
#[derive(Clone, Debug)]
pub(crate) enum ContentListRowKind {
    /// Release/feed search-result display. Boxed: the feed display carries
    /// its optional remote feed view and is much larger than a track row.
    Release(Box<FeedResultDisplay>),
    /// Track search-result display.
    Track(TrackResultDisplay),
}

impl ContentListRowKind {
    /// Returns the entity kind for this row.
    #[must_use]
    pub(crate) const fn entity_kind(&self) -> ContentListEntityKind {
        match self {
            Self::Release(_) => ContentListEntityKind::Release,
            Self::Track(_) => ContentListEntityKind::Track,
        }
    }

    fn id(&self) -> &str {
        match self {
            Self::Release(display) => &display.id,
            Self::Track(display) => &display.id,
        }
    }

    fn label(&self) -> &str {
        match self {
            Self::Release(display) => &display.label,
            Self::Track(display) => &display.label,
        }
    }

    fn secondary_text(&self) -> &str {
        match self {
            Self::Release(display) => &display.secondary_text,
            Self::Track(display) => &display.secondary_text,
        }
    }

    fn thumbnail_href(&self) -> Option<&str> {
        match self {
            Self::Release(display) => display.thumbnail_href.as_deref(),
            Self::Track(display) => display.thumbnail_href.as_deref(),
        }
    }

    fn a11y_label(&self) -> &str {
        match self {
            Self::Release(display) => &display.a11y_label,
            Self::Track(display) => &display.a11y_label,
        }
    }

    const fn source(&self) -> ContentListRowSource {
        match self {
            Self::Release(display) => {
                ContentListRowSource::from_search_result_origin(display.origin)
            }
            Self::Track(display) => ContentListRowSource::from_search_result_origin(display.origin),
        }
    }

    /// The visible entity-badge label (ADR 0084 Decision 5): a release
    /// row names its resolved kind, and a track row names "Track".
    fn badge_label(&self) -> &'static str {
        match self {
            Self::Release(display) => localization::shared_label(
                release_kind_of_feed_result(display).label(localization::language()),
            ),
            Self::Track(_) => label("library-row-kind-track"),
        }
    }
}

/// The kind of a release result row (ADR 0084 Decision 5). A row with no
/// loaded feed detail, for example a bare search fixture, resolves with
/// no stated value and no loaded track, which gives Album.
pub(crate) fn release_kind_of_feed_result(display: &FeedResultDisplay) -> ReleaseKind {
    match &display.remote_feed {
        Some(feed) => ReleaseKind::resolve(feed.release_kind.as_deref(), feed.track_count()),
        None => ReleaseKind::resolve(None, 0),
    }
}

/// The selection that a click on a content row or tile changes (ADR 0084
/// Decision 10, packet 020).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ContentListSelectionTarget {
    /// The Tracks or Inbox list of the list column.
    ListColumn,
}

/// Display row cached by the GPUI-free content-list page VM.
#[derive(Clone, Debug)]
pub(crate) struct ContentListRowDisplay {
    /// Stable row identifier.
    pub(crate) id: String,
    /// Existing entity display and kind represented by this row.
    pub(crate) kind: ContentListRowKind,
    /// Entity-type badge display.
    pub(crate) entity_badge: ContentListEntityBadgeDisplay,
    /// Library membership badge display.
    pub(crate) library_badge: ContentListLibraryBadgeDisplay,
    /// Local-vs-index provenance used by per-frame filtering.
    pub(crate) source: ContentListRowSource,
    /// Optional curator-facing state label for the row.
    pub(crate) state_label: Option<&'static str>,
    /// Whole-row activation behavior.
    pub(crate) activation: ContentListRowActivation,
    /// The one main fix of an Inbox row. It shows at all times,
    /// outside the menu (ADR 0083 task 007, decision D10). `None` for each
    /// other row and in selection mode.
    pub(crate) fix: Option<ContentListRowActionDisplay>,
    /// The "⋯" menu and the right-click menu of a Tracks or Inbox
    /// row (ADR 0083 task 007, decisions D9 and D10).
    /// [`LibraryViewModel::content_list_rows_with_selection`] fills it.
    /// `None` in selection mode.
    pub(crate) menu: Option<TrackRowMenuVm>,
    /// The readiness state of an Inbox row. `None` for each other
    /// row.
    pub(crate) readiness_state: Option<BroadcastReadinessState>,
    /// The drag fact of a Tracks list row of a Library track in `Normal`
    /// (ADR 0083 task 008, decision D4). `None` for an Inbox row,
    /// for a row with no track key and in selection mode.
    pub(crate) drag: Option<TrackDragVm>,
    /// The checkbox facts of the row (ADR 0084 Decision 10). Every row
    /// constructs with no selection; [`LibraryViewModel::content_list_rows_with_selection`]
    /// fills it for the Tracks and Inbox lists.
    pub(crate) selection: RowSelectionVm,
    /// `true` when this row opens the page that Back left open over the
    /// Inbox (ADR 0089 Decision 9, R-NAV-2 item 2). At most one row of a
    /// list is marked.
    pub(crate) marked: bool,
}

impl ContentListRowDisplay {
    /// Creates a track content-list row display from legacy row facts.
    #[must_use]
    #[cfg(test)]
    pub(crate) fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        secondary_text: impl Into<String>,
        source: ContentListRowSource,
    ) -> Self {
        Self::from_track_result(
            TrackResultDisplay::new(id, title, source.as_search_result_origin())
                .with_secondary_text(secondary_text),
        )
    }

    /// Projects a release/feed display into the mixed content-list row contract.
    #[must_use]
    pub(crate) fn from_release_result(display: FeedResultDisplay) -> Self {
        Self::from_kind(ContentListRowKind::Release(Box::new(display)))
    }

    /// Projects a track display into the mixed content-list row contract.
    #[must_use]
    pub(crate) fn from_track_result(display: TrackResultDisplay) -> Self {
        Self::from_kind(ContentListRowKind::Track(display))
    }

    /// Projects a database track row into content-list display data.
    #[must_use]
    #[cfg(test)]
    pub(crate) fn from_track(track: &TrackRow) -> Self {
        Self::from_track_with_album_image(track, track.album_image_href.as_deref())
    }

    /// Projects a database track row into content-list display data with album artwork.
    #[must_use]
    pub(crate) fn from_track_with_album_image(
        track: &TrackRow,
        album_image_href: Option<&str>,
    ) -> Self {
        let source = if track.is_in_library {
            ContentListRowSource::Library
        } else {
            ContentListRowSource::Index
        };
        let thumbnail_href = track
            .track_image_href
            .clone()
            .or_else(|| track.album_image_href.clone())
            .or_else(|| album_image_href.map(str::to_owned));
        let mut display = TrackResultDisplay::new(
            track.id.to_string(),
            track
                .track_title
                .clone()
                .or_else(|| track.feed_title.clone())
                .unwrap_or_else(|| label("library-track-untitled").to_owned()),
            source.as_search_result_origin(),
        )
        .with_secondary_text(
            track
                .album_artist_name
                .clone()
                .or_else(|| track.artist_name.clone())
                .or_else(|| track.album_title.clone())
                .unwrap_or_else(|| unknown_artist_label().to_owned()),
        );
        if let Some(thumbnail_href) = thumbnail_href {
            display = display.with_thumbnail_href(thumbnail_href);
        }
        Self::from_track_result(display)
    }

    /// Projects a broadcast-readiness problem into a local Music content row.
    #[must_use]
    pub(crate) fn from_broadcast_readiness_track(
        track: &BroadcastReadinessTrack,
        repairing: bool,
    ) -> Self {
        let artist = track
            .artist
            .as_deref()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| unknown_artist_label());
        let reason = broadcast_readiness_row_reason(track, repairing);
        let mut display = TrackResultDisplay::new(
            track.track_id.to_string(),
            track.title.clone(),
            SearchResultOrigin::Library,
        )
        .with_secondary_text(message(
            "library-readiness-row-detail",
            &[("artist", artist.into()), ("reason", reason.into())],
        ));
        display.a11y_label = message(
            "library-readiness-row-accessible",
            &[
                ("title", track.title.as_str().into()),
                ("reason", reason.into()),
            ],
        );

        let mut row = Self::from_track_result(display);
        row.state_label = Some(broadcast_readiness_row_state_label(track.state, repairing));
        row.activation = ContentListRowActivation::None;
        row.fix = broadcast_readiness_row_actions(track, repairing);
        row.readiness_state = Some(track.state);
        row
    }

    /// Returns the primary visible row title.
    #[must_use]
    pub(crate) fn title(&self) -> &str {
        self.kind.label()
    }

    /// Returns the secondary visible row text.
    #[must_use]
    pub(crate) fn secondary_text(&self) -> &str {
        self.kind.secondary_text()
    }

    /// Returns the entity kind represented by this row.
    #[must_use]
    pub(crate) const fn entity_kind(&self) -> ContentListEntityKind {
        self.kind.entity_kind()
    }

    /// Returns the accessibility label owned by the underlying entity display.
    #[must_use]
    pub(crate) fn a11y_label(&self) -> &str {
        self.kind.a11y_label()
    }

    /// Returns the optional thumbnail href owned by the underlying entity display.
    #[must_use]
    pub(crate) fn thumbnail_href(&self) -> Option<&str> {
        self.kind.thumbnail_href()
    }

    /// Returns a stable renderer id for this row.
    #[must_use]
    pub(crate) fn element_id(&self) -> String {
        format!("music-content-row-{}", self.id)
    }

    /// Returns whether the row should receive a whole-row click handler.
    #[must_use]
    pub(crate) const fn accepts_row_click(&self) -> bool {
        self.activation.accepts_click()
    }

    fn from_kind(kind: ContentListRowKind) -> Self {
        let source = kind.source();
        let entity_badge = ContentListEntityBadgeDisplay::for_kind(&kind);
        Self {
            id: kind.id().to_string(),
            entity_badge,
            library_badge: ContentListLibraryBadgeDisplay::for_source(source),
            source,
            state_label: row_state_label_for_source(source),
            activation: ContentListRowActivation::OpenContentRow,
            kind,
            fix: None,
            menu: None,
            readiness_state: None,
            drag: None,
            selection: RowSelectionVm::none(),
            marked: false,
        }
    }

    /// Shows this row as a Library item: "In library", and no "New" mark
    /// (ADR 0084 Decision 8).
    fn mark_in_library(&mut self) {
        self.library_badge =
            ContentListLibraryBadgeDisplay::for_source(ContentListRowSource::Library);
        self.state_label = None;
    }

    #[must_use]
    fn matches_text_filter(&self, filter: &str) -> bool {
        filter.is_empty()
            || contains_normalized(self.title(), filter)
            || contains_normalized(self.secondary_text(), filter)
    }

    fn has_available_broadcast_route_repair(&self, track_id: i64) -> bool {
        self.fix.as_ref().is_some_and(|action| {
            action.kind == (ContentListRowActionKind::RepairBroadcastRoutes { track_id })
                && !action.disabled()
        })
    }

    fn set_broadcast_route_repairing(&mut self, track_id: i64, repairing: bool) {
        if self.id != track_id.to_string() {
            return;
        }
        let repair = ContentListRowActionKind::RepairBroadcastRoutes { track_id };
        if self.fix.as_ref().is_none_or(|action| action.kind != repair) {
            return;
        }
        let title = self.title().to_owned();
        self.fix = Some(ContentListRowActionDisplay::repair_broadcast_routes(
            track_id, &title, repairing,
        ));
        self.state_label = Some(if repairing {
            label("library-readiness-repair-state")
        } else {
            BroadcastReadinessState::NoRouteTag.label()
        });
    }
}

fn broadcast_readiness_row_reason(track: &BroadcastReadinessTrack, repairing: bool) -> &str {
    if repairing {
        label("library-readiness-repair-reason")
    } else if track.state == BroadcastReadinessState::NoRoutesUpstream {
        label("library-readiness-publisher-detail")
    } else if track.state == BroadcastReadinessState::RouteOutOfDate {
        label("library-readiness-out-of-date")
    } else {
        &track.reason
    }
}

fn broadcast_readiness_row_state_label(
    state: BroadcastReadinessState,
    repairing: bool,
) -> &'static str {
    if repairing {
        label("library-readiness-repair-state")
    } else {
        state.label()
    }
}

fn broadcast_readiness_row_actions(
    track: &BroadcastReadinessTrack,
    repairing: bool,
) -> Option<ContentListRowActionDisplay> {
    // ADR 0076: a RouteOutOfDate row has no repair action, because packet
    // 004 owns that file write. ADR 0083 task 007, decision D10: a row
    // shows at most its one main fix. "Remove from Library…" of a removed
    // track is an item of the row menu.
    match track.state {
        BroadcastReadinessState::NoRouteTag => {
            Some(ContentListRowActionDisplay::repair_broadcast_routes(
                track.track_id,
                &track.title,
                repairing,
            ))
        }
        BroadcastReadinessState::RemovedFromFeed => Some(
            ContentListRowActionDisplay::confirm_removed_from_feed(track.track_id, &track.title),
        ),
        BroadcastReadinessState::Ready
        | BroadcastReadinessState::NoRoutesUpstream
        | BroadcastReadinessState::NotDownloaded
        | BroadcastReadinessState::FileMissing
        | BroadcastReadinessState::RouteOutOfDate => None,
    }
}

/// The drag fact of a Tracks list row that has a track key (ADR 0083 task
/// 008, decision D4). A Inbox row has no drag, because its menu
/// has no "Add to playlist" item.
fn content_list_row_drag(row: &ContentListRowDisplay) -> Option<TrackDragVm> {
    if row.readiness_state.is_some() {
        return None;
    }
    Some(TrackDragVm::one(row.id.parse().ok()?, row.title()))
}

/// The menu of a Library track row of the Tracks list or of the Needs
/// attention list (ADR 0083 task 007).
///
/// - A Tracks list row gets the items of task 006 decision D2 (D9).
/// - A Inbox row gets "Inspect sources", and "Remove from
///   Library…" when its state is `RemovedFromFeed` (D10). The menu never
///   holds the fix of the row.
///
/// "Remove…" shows only for a downloaded track with no work in progress
/// (D7).
#[must_use]
pub(crate) fn content_list_track_menu(
    row_id: &str,
    title: &str,
    track: &TrackRow,
    work: TrackRowWork,
    readiness_state: Option<BroadcastReadinessState>,
) -> Option<TrackRowMenuVm> {
    let availability = LibraryTrackMenuAvailability::of(track, work);
    let row_id = format!("content-list-{row_id}");
    let facts = match readiness_state {
        None => TrackRowMenuFacts {
            add_to_playlist: true,
            download: availability.download,
            inspect_sources: true,
            remove: availability.remove.then_some(TrackRowRemoveLabel::Remove),
            ..TrackRowMenuFacts::new(&row_id, title, false)
        },
        Some(state) => TrackRowMenuFacts {
            inspect_sources: true,
            remove: (state == BroadcastReadinessState::RemovedFromFeed && availability.remove)
                .then_some(TrackRowRemoveLabel::RemoveFromLibrary),
            ..TrackRowMenuFacts::new(&row_id, title, false)
        },
    };
    TrackRowMenuVm::project(&facts)
}

/// Empty-state display for the content-list frame.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ContentListEmptyStateDisplay {
    /// Primary empty-state title.
    pub(crate) title: &'static str,
    /// Secondary empty-state explanation.
    pub(crate) secondary: &'static str,
}

impl ContentListEmptyStateDisplay {
    /// ADR 0084 Decision 8 deleted the three-state filter: the
    /// content-list frame has no filter left to report an empty state
    /// for. This is the generic "no rows" fallback.
    #[must_use]
    fn for_no_rows() -> Self {
        Self {
            title: label("library-content-empty-title"),
            secondary: label("library-content-empty-detail"),
        }
    }

    fn for_broadcast_readiness() -> Self {
        Self {
            title: label("library-readiness-empty-title"),
            secondary: label("library-readiness-empty-detail"),
        }
    }
}

/// Row population source currently projected into the content-list frame.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ContentListPageSource {
    /// Rows projected from the local source tree.
    Tree,
    /// Rows projected from the broadcast readiness report.
    BroadcastReadiness,
}

/// Load state for the content-list frame.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ContentListPageLoadState {
    /// Rows are available.
    Loaded,
    /// The active source returned no rows.
    Empty,
}

/// Loading display for the content-list frame.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ContentListLoadingStateDisplay {
    /// Stable accessibility/status label.
    pub(crate) label: &'static str,
    /// Placeholder row count to render.
    pub(crate) skeleton_count: usize,
}

/// Current page-state display for the content-list frame.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ContentListPageStateDisplay {
    /// The content list has no rows to show.
    Empty(ContentListEmptyStateDisplay),
}

/// Load-more control display for the content-list frame.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ContentListLoadMoreDisplay {
    /// Stable button id.
    pub(crate) button_id: &'static str,
    /// Visible button label.
    pub(crate) label: &'static str,
    /// Accessibility label for the load-more action.
    pub(crate) a11y_label: &'static str,
    /// Whether the action is currently unavailable.
    pub(crate) disabled: bool,
}

/// Index feed activation selected from the Music content list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ContentListIndexFeedSelection {
    /// Remote feed GUID parsed from the index row id.
    pub(crate) feed_guid: String,
    /// Display label captured from the selected row.
    pub(crate) label: String,
}

/// The navigation entry a destination-list row opens (ADR 0084 Decision 2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum DestinationListRowTarget {
    Release(ReleaseKey),
    /// The name level page of a Library name row or a `MusicIndex` name
    /// row, by its name key (ADR 0084 Decision 7, packet 017).
    ArtistName(ArtistNameKey),
    /// The feed level, by feed GUID (ADR 0085 Decisions 2, 6 and 7). The
    /// row opens the feed page; it names no "publisher" word.
    Publisher(String),
    /// A `MusicIndex` feed that the Library does not hold, by feed GUID
    /// (ADR 0084 packet 016 decision D14). The row opens the feed page
    /// with the `MusicIndex` context.
    IndexPublisher(String),
    /// A public playlist of the Index, by feed GUID (ADR 0089 packet 009).
    PublicPlaylist(String),
}

/// One row of the Releases or Artists destination list (ADR 0084 Decision
/// 2). The Library already holds this data in its loaded tree; giving
/// these rows runs no new database query.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct DestinationListRowVm {
    /// Stable element id.
    pub(crate) element_id: String,
    /// The primary row label: the release or artist name.
    pub(crate) label: String,
    /// The secondary row text.
    pub(crate) secondary_text: String,
    /// The accessibility label for the row.
    pub(crate) a11y_label: String,
    /// The row's thumbnail href, when it has one.
    pub(crate) thumbnail_href: Option<String>,
    /// The art of a collection row in the logo frame (ADR 0084 Decision
    /// 12). `None` for a release row, which shows its cover.
    pub(crate) art: Option<CollectionArtVm>,
    /// The entry the row opens.
    pub(crate) open: DestinationListRowTarget,
    /// The checkbox facts of the row (ADR 0084 Decision 10). The
    /// Artists list, which has no selection model, keeps this at
    /// [`RowSelectionVm::none`].
    /// [`LibraryViewModel::releases_item_with_selection`] fills it for the
    /// Releases list.
    pub(crate) selection: RowSelectionVm,
    /// The kind of a release row (ADR 0084 Decision 5). `None` for an
    /// artist row.
    pub(crate) release_kind: Option<ReleaseKind>,
    /// The "⋯" menu and the right-click menu of a release row (ADR 0084
    /// task 031). `None` for an artist row, and in selection mode.
    /// [`LibraryViewModel::releases_list_rows`] fills it, and
    /// [`LibraryViewModel::releases_item_with_selection`] clears it in
    /// selection mode.
    pub(crate) menu: Option<ReleaseRowMenuVm>,
    /// The download-state icon of a release row (ADR 0101 Decision 6,
    /// amended 2026-10-22; ADR 0084 task 033). `None` for an artist row.
    pub(crate) download_state: Option<ReleaseDownloadStateVm>,
    /// `true` when this row opens the page that Back left open over the
    /// current list root (R-NAV-2 item 2). At most one row of a list is
    /// marked.
    pub(crate) marked: bool,
    /// The total duration of a Library release, as text, when the row knows
    /// it (ADR 0089 Decision 6). `None` keeps the time column empty.
    pub(crate) duration_label: Option<String>,
    /// The confirmed roles of a feed row, each with a capital first letter
    /// (ADR 0085 Decision 7, musicindex ADR 0102 R-WORD-7). Empty for a name
    /// row and for a feed with no confirmed role.
    pub(crate) feed_roles: Vec<KnownRole>,
    /// The inferred artist state (ADR 0126 Decision 11.8).
    pub(crate) role_from_release: bool,
}

/// The kind of a list row, for its type dot (musicindex ADR 0032 R-DOT-1).
/// The renderer maps each kind to its entity color.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RowTypeKind {
    Release,
    Track,
    Artist,
    Playlist,
}

/// The inferred artist type word (ADR 0126 Decision 11.8).
pub(crate) fn artist_from_release_word() -> &'static str {
    label("library-artist-row-inferred")
}

/// The type dot and word of a list row (ADR 0126 Decision 11.8).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RowTypeTag {
    /// `true` for a hollow dot: nothing confirms the role (musicindex ADR
    /// 0143 R-LINKSTATE-3).
    pub(crate) hollow: bool,
    pub(crate) kind: RowTypeKind,
    pub(crate) word: String,
}

/// The type of a singles group row (ADR 0084 Decision 6): the release color
/// and the word "Singles".
#[must_use]
pub(crate) fn singles_type_tag() -> RowTypeTag {
    RowTypeTag {
        hollow: false,
        kind: RowTypeKind::Release,
        word: label("library-row-kind-singles").to_owned(),
    }
}

impl DestinationListRowVm {
    /// The Library icon acts on a row with no menu items (ADR 0124 Decision 6).
    pub(crate) fn library_icon_target(
        &self,
    ) -> Option<crate::view_models::release_row_actions::ReleaseRowTarget> {
        self.menu
            .as_ref()
            .map(|menu| menu.target.clone())
            .or_else(|| {
                let DestinationListRowTarget::Release(key) = &self.open else {
                    return None;
                };
                Some(crate::view_models::release_row_actions::ReleaseRowTarget {
                    key: key.clone(),
                    title: self.label.clone(),
                    feed_id: match key {
                        ReleaseKey::LibraryFeed(id) => Some(*id),
                        ReleaseKey::FeedGuid(_) => None,
                    },
                })
            })
    }

    /// The type of the row. A release row has the word of its release kind,
    /// and `None` when the kind is not known. An artist row has the word
    /// "Artist", or the confirmed roles of its feed joined by " \u{b7} "
    /// (ADR 0085 Decision 7). A public playlist row has the word "Playlist".
    #[must_use]
    pub(crate) fn type_tag(&self) -> Option<RowTypeTag> {
        match &self.open {
            DestinationListRowTarget::Release(_) => self.release_kind.map(|kind| RowTypeTag {
                hollow: false,
                kind: RowTypeKind::Release,
                word: kind.label(localization::language()),
            }),
            DestinationListRowTarget::ArtistName(_)
            | DestinationListRowTarget::Publisher(_)
            | DestinationListRowTarget::IndexPublisher(_) => Some(RowTypeTag {
                hollow: self.role_from_release,
                kind: RowTypeKind::Artist,
                word: if self.role_from_release {
                    artist_from_release_word().to_owned()
                } else if self.feed_roles.is_empty() {
                    label("library-row-kind-artist").to_owned()
                } else {
                    type_label(&self.feed_roles)
                },
            }),
            DestinationListRowTarget::PublicPlaylist(_) => Some(RowTypeTag {
                hollow: false,
                kind: RowTypeKind::Playlist,
                word: label("library-row-kind-playlist").to_owned(),
            }),
        }
    }

    /// Gives this row its mark: `true` when it opens `entry`, the page that
    /// Back left open over the list root (R-NAV-2 item 2).
    #[must_use]
    pub(crate) fn with_marked(mut self, entry: Option<&FrameNavigationEntry>) -> Self {
        self.marked = entry.is_some_and(|entry| self.open.opens(entry));
        self
    }
}

impl DestinationListRowTarget {
    /// Returns whether this target opens the page `entry` (R-NAV-2 item 2).
    #[must_use]
    fn opens(&self, entry: &FrameNavigationEntry) -> bool {
        match (self, entry) {
            (Self::Release(key), FrameNavigationEntry::Release(open)) => key == open,
            (Self::ArtistName(key), FrameNavigationEntry::ArtistName(open)) => key == open,
            (
                Self::Publisher(guid) | Self::IndexPublisher(guid),
                FrameNavigationEntry::PublisherDetail(open),
            ) => guid == open,
            (Self::PublicPlaylist(guid), FrameNavigationEntry::PublicPlaylist(open)) => {
                guid == open
            }
            _ => false,
        }
    }
}

/// One entry of the Releases destination list (ADR 0084 Decisions 2 and
/// 6).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ReleasesListEntryVm {
    /// A release that is not in a singles group.
    Release(DestinationListRowVm),
    /// A Library singles group.
    SinglesGroup(SinglesGroupRowVm),
}

impl ReleasesListEntryVm {
    /// The label: the release name or the display artist.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn label(&self) -> &str {
        match self {
            Self::Release(row) => &row.label,
            Self::SinglesGroup(row) => &row.label,
        }
    }
}

/// One item of the virtual Releases list (ADR 0084 task 037, Design step
/// 6). The items come in the order of [`releases_selection_rows`], with
/// each status row at its end of the list. A group row and each single
/// of an open group are separate items, so the list renders only the
/// items in view.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ReleasesListItemVm {
    /// The loading row or the error row of page 1 (packet 016 decision D8).
    LeadingStatus(IndexListStatusRowVm),
    /// A release that is not in a singles group.
    Release(DestinationListRowVm),
    /// A singles group row. Its `singles` is empty: each single of an open
    /// group is a [`Self::Single`] item after it.
    Group(SinglesGroupRowVm),
    /// A single of an open group.
    Single(DestinationListRowVm),
    /// A window group of the sort Newest (ADR 0086 Decision 3, ADR 0089
    /// Decision 5). Its row opens the group page.
    WindowGroup(Box<WindowGroupTileVm>),
    /// "Load more" or the error row of a later page.
    TrailingStatus(IndexListStatusRowVm),
}

impl ReleasesListItemVm {
    /// Gives the row of this item its mark (R-NAV-2 item 2). A status row
    /// carries no mark.
    #[must_use]
    pub(crate) fn with_marked(self, entry: Option<&FrameNavigationEntry>) -> Self {
        match self {
            Self::Release(row) => Self::Release(row.with_marked(entry)),
            Self::Single(row) => Self::Single(row.with_marked(entry)),
            Self::Group(group) => Self::Group(group.with_marked(entry)),
            Self::WindowGroup(tile) => Self::WindowGroup(Box::new(tile.with_marked(entry))),
            other @ (Self::LeadingStatus(_) | Self::TrailingStatus(_)) => other,
        }
    }

    /// Returns whether this item carries the Back mark.
    #[must_use]
    pub(crate) fn is_marked(&self) -> bool {
        match self {
            Self::Release(row) | Self::Single(row) => row.marked,
            Self::Group(group) => group.marked,
            Self::WindowGroup(tile) => tile.marked,
            Self::LeadingStatus(_) | Self::TrailingStatus(_) => false,
        }
    }

    /// The element id of the row. The virtual list keys its measured
    /// sizes by this id (Design step 8).
    #[must_use]
    pub(crate) fn element_id(&self) -> &str {
        match self {
            Self::LeadingStatus(row) | Self::TrailingStatus(row) => row.element_id(),
            Self::Release(row) | Self::Single(row) => &row.element_id,
            Self::Group(group) => &group.element_id,
            Self::WindowGroup(tile) => &tile.element_id,
        }
    }

    /// The cover URL of a release row or of a single row.
    #[must_use]
    pub(crate) fn thumbnail_href(&self) -> Option<&str> {
        match self {
            Self::Release(row) | Self::Single(row) => row.thumbnail_href.as_deref(),
            Self::LeadingStatus(_)
            | Self::Group(_)
            | Self::WindowGroup(_)
            | Self::TrailingStatus(_) => None,
        }
    }

    /// The label of a row: the release name or the display artist. A
    /// status row has none.
    #[must_use]
    pub(crate) fn label(&self) -> Option<&str> {
        match self {
            Self::Release(row) | Self::Single(row) => Some(&row.label),
            Self::Group(group) => Some(&group.label),
            Self::WindowGroup(tile) => Some(&tile.title),
            Self::LeadingStatus(_) | Self::TrailingStatus(_) => None,
        }
    }
}

/// One item of the virtual Artists list (ADR 0084 task 037, operator
/// answer Q1 option B): the heading of a group, an Artists row, or a status
/// row of a group of the scope "All" (musicindex ADR 0057 R-ARTIST-1).
#[derive(Clone, Debug, Eq, PartialEq)]
#[expect(
    clippy::large_enum_variant,
    reason = "the list holds at most one status item for each group; a box for each row adds one allocation for each row"
)]
pub(crate) enum ArtistsListItemVm {
    /// The heading of a group.
    Heading(ArtistGroupHeadingVm),
    /// An Artists row.
    Row(DestinationListRowVm),
    /// The loading row, the error row, "Load more" or "Show more" of a
    /// group.
    Status(ArtistGroup, IndexListStatusRowVm),
}

impl ArtistsListItemVm {
    /// The label of a row: the artist name. A heading and a status row have
    /// none.
    #[must_use]
    pub(crate) fn label(&self) -> Option<&str> {
        match self {
            Self::Row(row) => Some(&row.label),
            Self::Heading(_) | Self::Status(..) => None,
        }
    }

    /// Gives the row of this item its mark (R-NAV-2 item 2). A heading and a
    /// status row carry no mark.
    #[must_use]
    pub(crate) fn with_marked(self, entry: Option<&FrameNavigationEntry>) -> Self {
        match self {
            Self::Row(row) => Self::Row(row.with_marked(entry)),
            other @ (Self::Heading(_) | Self::Status(..)) => other,
        }
    }
}

impl ArtistsListItemVm {
    /// Gives the keyboard cursor to the row `focused` (ADR 0092 Decision 1).
    /// A list that does not have the keyboard focus (`shows` false) shows no
    /// cursor. A heading and a status row carry no cursor.
    #[must_use]
    pub(crate) fn with_focus(self, focused: Option<&str>, shows: bool) -> Self {
        match self {
            Self::Row(mut row) => {
                row.selection.focused = shows && focused == Some(row.element_id.as_str());
                Self::Row(row)
            }
            other @ (Self::Heading(_) | Self::Status(..)) => other,
        }
    }

    /// The items of `sections`: for each group, its heading, then its rows,
    /// then its status row. The loading row or the error row of page 1
    /// comes first in its section (packet 016 decision D8).
    #[must_use]
    pub(crate) fn of_sections(sections: Vec<ArtistSection>) -> Vec<Self> {
        let mut items = Vec::new();
        for section in sections {
            let (leading, trailing) = match section.status {
                Some(row) if row.at_list_start() => (Some(row), None),
                other => (None, other),
            };
            items.extend(section.heading.map(Self::Heading));
            items.extend(leading.map(|row| Self::Status(section.group, row)));
            items.extend(section.rows.into_iter().map(Self::Row));
            items.extend(trailing.map(|row| Self::Status(section.group, row)));
        }
        items
    }

    /// The element id of the item.
    #[must_use]
    pub(crate) fn element_id(&self) -> &str {
        match self {
            Self::Heading(heading) => &heading.element_id,
            Self::Row(row) => &row.element_id,
            Self::Status(_, row) => row.element_id(),
        }
    }
}

/// The row identity of the Releases list (Required correction item 2,
/// 2026-10-18): a release row, or a singles group row. Each is its own
/// keyboard focus row and its own Shift+click range endpoint. The
/// selected set holds [`ReleaseKey`] members, not this type: a release
/// row has one member, and a group row has each single of its group
/// (ADR 0084 Decision 6).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ReleasesRowId {
    /// A release row. An open group also gives this row for each of its
    /// singles, after the group row (Required correction item 1).
    Release(ReleaseKey),
    /// A singles group row, closed or open.
    Group(SinglesGroupKey),
    /// A window group of the sort Newest, named by the row id of its anchor
    /// (ADR 0089 packet 005 Part C). The members are the group's releases.
    Window(String),
}

/// The selection rows of the window groups and the release rows of the
/// sort Newest, in the order of `items` (ADR 0086 Decision 3, ADR 0089
/// packet 005 Part C). A release row has its own key. A window group row
/// has each member key, so its checkbox selects each member.
#[must_use]
pub(crate) fn newest_selection_rows(
    items: &[ReleasesListItemVm],
) -> Vec<SelectionRow<ReleasesRowId, ReleaseKey>> {
    items
        .iter()
        .filter_map(|item| match item {
            ReleasesListItemVm::Release(row) => match &row.open {
                DestinationListRowTarget::Release(key) => Some(SelectionRow::new(
                    ReleasesRowId::Release(key.clone()),
                    vec![key.clone()],
                )),
                DestinationListRowTarget::ArtistName(_)
                | DestinationListRowTarget::Publisher(_)
                | DestinationListRowTarget::IndexPublisher(_)
                | DestinationListRowTarget::PublicPlaylist(_) => None,
            },
            ReleasesListItemVm::WindowGroup(tile) => Some(SelectionRow::new(
                ReleasesRowId::Window(tile.open_row_id.clone()),
                tile.member_keys.clone(),
            )),
            ReleasesListItemVm::LeadingStatus(_)
            | ReleasesListItemVm::Group(_)
            | ReleasesListItemVm::Single(_)
            | ReleasesListItemVm::TrailingStatus(_) => None,
        })
        .collect()
}

/// The selection rows of the Releases `entries`, in their render sequence
/// (ADR 0084 Decision 10, Required correction item 1, 2026-10-18): a
/// release row, or a singles group row, and, for an open group, one row
/// for each of its singles, after the group row. Ctrl+A thus selects the
/// shown rows only (packet 016 decision D15).
#[must_use]
pub(crate) fn releases_selection_rows(
    entries: &[ReleasesListEntryVm],
) -> Vec<SelectionRow<ReleasesRowId, ReleaseKey>> {
    entries
        .iter()
        .flat_map(|entry| match entry {
            ReleasesListEntryVm::Release(row) => match &row.open {
                DestinationListRowTarget::Release(key) => vec![SelectionRow::new(
                    ReleasesRowId::Release(key.clone()),
                    vec![key.clone()],
                )],
                DestinationListRowTarget::ArtistName(_)
                | DestinationListRowTarget::Publisher(_)
                | DestinationListRowTarget::IndexPublisher(_)
                | DestinationListRowTarget::PublicPlaylist(_) => Vec::new(),
            },
            ReleasesListEntryVm::SinglesGroup(group) => {
                let mut group_rows = vec![SelectionRow::new(
                    ReleasesRowId::Group(group.open.clone()),
                    group.single_keys.clone(),
                )];
                group_rows.extend(group.singles.iter().filter_map(|single_row| {
                    match &single_row.open {
                        DestinationListRowTarget::Release(key) => Some(SelectionRow::new(
                            ReleasesRowId::Release(key.clone()),
                            vec![key.clone()],
                        )),
                        DestinationListRowTarget::ArtistName(_)
                        | DestinationListRowTarget::Publisher(_)
                        | DestinationListRowTarget::IndexPublisher(_)
                        | DestinationListRowTarget::PublicPlaylist(_) => None,
                    }
                }));
                group_rows
            }
        })
        .collect()
}

/// What Right or Left does on the focused Releases row (ADR 0084
/// Decisions 6 and 10, operator check of 2026-10-19: a group opened only
/// with a click on its chevron).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ReleasesDisclosureStep {
    /// Right on a closed group row opens the group.
    Open(SinglesGroupKey),
    /// Left on an open group row closes the group.
    Close(SinglesGroupKey),
    /// Left on a single row of an open group moves the focus to the group
    /// row.
    FocusGroup(SinglesGroupKey),
    /// Each other case changes nothing.
    None,
}

/// The disclosure step of Right (`open` true) or Left (`open` false) on
/// the `focused` row. `items` are the items of the present Releases list.
#[must_use]
pub(crate) fn releases_disclosure_step(
    focused: Option<&ReleasesRowId>,
    open: bool,
    items: &[ReleasesListItemVm],
) -> ReleasesDisclosureStep {
    let groups = items.iter().filter_map(|item| match item {
        ReleasesListItemVm::Group(group) => Some(group),
        ReleasesListItemVm::LeadingStatus(_)
        | ReleasesListItemVm::Release(_)
        | ReleasesListItemVm::Single(_)
        | ReleasesListItemVm::WindowGroup(_)
        | ReleasesListItemVm::TrailingStatus(_) => None,
    });
    match focused {
        Some(ReleasesRowId::Group(key)) => {
            let Some(group) = groups.into_iter().find(|group| &group.open == key) else {
                return ReleasesDisclosureStep::None;
            };
            match (open, group.expanded) {
                (true, false) => ReleasesDisclosureStep::Open(key.clone()),
                (false, true) => ReleasesDisclosureStep::Close(key.clone()),
                _ => ReleasesDisclosureStep::None,
            }
        }
        Some(ReleasesRowId::Release(release)) if !open => groups
            .into_iter()
            .find(|group| group.expanded && group.single_keys.contains(release))
            .map_or(ReleasesDisclosureStep::None, |group| {
                ReleasesDisclosureStep::FocusGroup(group.open.clone())
            }),
        _ => ReleasesDisclosureStep::None,
    }
}

/// The Music list column's trailing header action (ADR 0084 Decision 10
/// Amendment, 2026-10-19): "Select" in [`SelectionMode::Normal`], "Done"
/// in [`SelectionMode::Selecting`]. Gives `None` for a destination with
/// no selection model, and for an empty list.
#[must_use]
pub(crate) fn list_column_header_action(
    destination: MusicDestination,
    mode: SelectionMode,
    list_has_rows: bool,
) -> Option<FrameHeaderActionDisplay> {
    if !list_has_rows {
        return None;
    }
    let (element_id, accessible) = match destination {
        MusicDestination::Releases => (
            "music-list-column-select-releases",
            match mode {
                SelectionMode::Normal => label("library-list-select-releases-accessible"),
                SelectionMode::Selecting => label("library-list-done-releases-accessible"),
            },
        ),
        MusicDestination::Inbox => (
            "music-list-column-select-inbox",
            match mode {
                SelectionMode::Normal => label("library-list-select-tracks-accessible"),
                SelectionMode::Selecting => label("library-list-done-tracks-accessible"),
            },
        ),
        MusicDestination::Search
        | MusicDestination::Artists
        | MusicDestination::Playlists
        | MusicDestination::PublicPlaylists
        | MusicDestination::Live => return None,
    };
    let title = match mode {
        SelectionMode::Normal => label("library-list-select"),
        SelectionMode::Selecting => label("library-list-done"),
    };
    Some(FrameHeaderActionDisplay::new(element_id, title, accessible))
}

/// The release row of one Library album in the Releases list (ADR 0084
/// Decisions 2 and 5). `None` when the album has no release key.
#[must_use]
pub(crate) fn destination_release_row(
    artist: &ArtistNode,
    album: &AlbumNode,
) -> Option<DestinationListRowVm> {
    let key = album.release_key()?;
    Some(DestinationListRowVm {
        marked: false,
        element_id: format!("music-release-row-{}", release_row_slug(&key)),
        label: album.name.clone(),
        // ADR 0089 Decision 6: the row names the artist, and its type badge
        // names the kind (ADR 0084 Decision 5).
        secondary_text: artist.name.clone(),
        a11y_label: message(
            "library-release-row-accessible",
            &[("title", album.name.as_str().into())],
        ),
        thumbnail_href: album.image_href.clone(),
        art: None,
        open: DestinationListRowTarget::Release(key),
        selection: RowSelectionVm::none(),
        release_kind: Some(album.release_kind()),
        duration_label: album_total_duration_label(album),
        role_from_release: false,
        feed_roles: Vec::new(),
        menu: None,
        download_state: None,
    })
}

/// The total duration of a Library album as text (ADR 0089 Decision 6). It
/// sums the tracks that name a duration, and it is `None` when no track has
/// one. The tracks are already loaded, so the row runs no query.
fn album_total_duration_label(album: &AlbumNode) -> Option<String> {
    let seconds: i64 = album
        .tracks
        .iter()
        .filter_map(|track| track.duration_seconds)
        .sum();
    fmt_total_time(seconds)
}

/// The release row of one Library album, with its download-state icon
/// (ADR 0101 Decision 6, amended 2026-10-22; ADR 0084 task 033). `phase`
/// is the release's own download job, when one is queued or running
/// ([`BusyItems::release_download_phase`]); it wins over the track count.
/// `None` when the album has no release key.
///
/// The icon shows at all times, in the scope "Library" and in the scope
/// "Everything" alike: this supersedes packet 016 decision D13, which hid
/// the state word of a fully downloaded release in the scope "Library".
/// That rule existed because the word was a few characters of text; the
/// icon is compact enough that the suppression buys nothing.
fn library_release_row(
    artist: &ArtistNode,
    album: &AlbumNode,
    phase: Option<DownloadPhase>,
    failed: bool,
) -> Option<DestinationListRowVm> {
    let mut row = destination_release_row(artist, album)?;
    row.download_state = Some(library_download_state(album, phase, failed));
    Some(row)
}

/// The download state of a Library release (ADR 0124
/// Decision 6). A job that runs or waits wins. Else the tracks give the
/// state, and a failed latest job gives `Failed`.
fn library_download_state(
    album: &AlbumNode,
    phase: Option<DownloadPhase>,
    failed: bool,
) -> ReleaseDownloadStateVm {
    let downloaded = album
        .tracks
        .iter()
        .filter(|track| track.is_in_library)
        .count();
    match phase {
        Some(DownloadPhase::Queued | DownloadPhase::WaitingForHost { .. }) => {
            ReleaseDownloadStateVm::queued()
        }
        Some(DownloadPhase::InFlight) => {
            ReleaseDownloadStateVm::downloading().with_tracks(downloaded, album.tracks.len())
        }
        None => ReleaseDownloadStateVm::of_tracks(downloaded, album.tracks.len()),
    }
    .with_failure(failed)
}

/// The art of an Artists row in the logo frame (ADR 0084 Decision 12).
/// `provided` is the channel image of the artist feed. A name row gives
/// `None`. `covers` are the images of the member releases, newest first.
fn artist_row_art<'a>(
    provided: Option<&str>,
    covers: impl IntoIterator<Item = &'a str>,
) -> CollectionArtVm {
    CollectionArtVm::resolve(provided, covers, CollectionKind::Artist)
}

/// The images of `albums`, newest first. The date of an album is the
/// latest `pub_date` of its tracks, and an album with no date comes last.
fn newest_album_images<'a>(albums: &[&'a AlbumNode]) -> Vec<&'a str> {
    let mut albums = albums.to_vec();
    albums.sort_by_key(|album| {
        std::cmp::Reverse(album.tracks.iter().filter_map(|track| track.pub_date).max())
    });
    albums
        .iter()
        .filter_map(|album| album.image_href.as_deref())
        .collect()
}

/// The count text of an Artists row. In the scope "Everything", it is "n in
/// Library" (packet 016 decision D12). In the scope "Library", it is "n
/// release(s)".
fn artist_row_count_text(count: usize, scope: ListScope) -> String {
    match scope {
        ListScope::InLibrary => message("library-release-count-total", &[("count", count.into())]),
        ListScope::All => message(
            "library-artist-row-in-library-count",
            &[("count", count.into())],
        ),
    }
}

/// The row of one name level identity of the Library, with its order
/// position (ADR 0084 Decision 7, packet 016 decision D6). `members` comes
/// from [`LibraryViewModel::name_level_members`], so the row count is the
/// "In Library" fact of the name level page. The label follows the label
/// rule of [`name_label`].
fn artist_name_row(
    key: &str,
    members: &[NameLevelLibraryRelease],
    scope: ListScope,
) -> LibraryArtistRow {
    let name = name_label(members.iter().map(|member| member.artist_text.as_str()))
        .unwrap_or_else(|| key.to_owned());
    let display_name = if name == UNKNOWN_ARTIST_TEXT {
        unknown_artist_label()
    } else {
        name.as_str()
    };
    LibraryArtistRow {
        group: ArtistGroup::Names,
        order: ArtistOrderKey::name(key.to_owned()),
        newest_at: members.iter().filter_map(|member| member.newest_date).max(),
        row: DestinationListRowVm {
            marked: false,
            element_id: format!("music-artist-row-name:{}", release_row_slug_text(key)),
            label: display_name.to_owned(),
            secondary_text: match scope {
                ListScope::InLibrary => message(
                    "library-artist-row-library-by-name",
                    &[("count", members.len().into())],
                ),
                ListScope::All => message(
                    "library-artist-row-all-by-name",
                    &[("count", members.len().into())],
                ),
            },
            a11y_label: message(
                "library-artist-row-by-name-accessible",
                &[("name", display_name.into())],
            ),
            thumbnail_href: None,
            art: Some(name_level_art(members)),
            open: DestinationListRowTarget::ArtistName(ArtistNameKey::new(key, name)),
            // ADR 0084 Decision 10 Exclusions: the Artists list has no
            // selection model, so its row never shows a checkbox.
            selection: RowSelectionVm::none(),
            release_kind: None,
            duration_label: None,
            role_from_release: false,
            feed_roles: Vec::new(),
            menu: None,
            download_state: None,
        },
    }
}

/// The logo frame art of a name row: the newest images of its Library
/// releases (ADR 0084 Decision 12). The Artists list and the search use
/// this one function, so the two rows show the same art (packet 028 D3).
#[must_use]
pub(crate) fn name_level_art(members: &[NameLevelLibraryRelease]) -> CollectionArtVm {
    artist_row_art(None, newest_name_level_images(members))
}

/// The images of `members`, newest first. A release with no date comes
/// last.
fn newest_name_level_images(members: &[NameLevelLibraryRelease]) -> Vec<&str> {
    let mut members: Vec<&NameLevelLibraryRelease> = members.iter().collect();
    members.sort_by_key(|member| std::cmp::Reverse(member.newest_date));
    members
        .into_iter()
        .filter_map(|member| member.image_url.as_deref())
        .collect()
}

/// The facts of one Library release of a name level identity (ADR 0084
/// Decision 7). `artist_text` is the name of the [`ArtistNode`] that holds
/// the album: its `display_artist`.
fn name_level_library_release(artist_text: &str, album: &AlbumNode) -> NameLevelLibraryRelease {
    NameLevelLibraryRelease {
        release_key: album.release_key(),
        feed_guid: album.feed_guid.clone(),
        title: album.name.clone(),
        image_url: album.image_href.clone(),
        artist_text: artist_text.to_owned(),
        kind: album.release_kind(),
        newest_date: album.tracks.iter().filter_map(|track| track.pub_date).max(),
        in_library: true,
    }
}

/// The match of each name key to the artist feeds of `tree` (ADR 0084
/// Decision 7, packet 017 decision D14). Only a release with one artist
/// page supplies a match. Its feed title and its credit supply the keys
/// (ADR 0126 Decision 10).
///
/// [`LibraryViewModel::name_feed_matches`] calls this function with
/// `self.snapshot.tree`. The Releases list singles groups also call it,
/// with the same tree (ADR 0084 Decision 6, amended 2026-10-22, packet
/// 032), so a name matches one group at most.
#[must_use]
pub(crate) fn tree_name_feed_matches(tree: &LibraryTree) -> NameFeedMatches {
    let mut feeds: BTreeMap<String, NameFeedEntry> = BTreeMap::new();
    for artist in &tree.artists {
        for album in &artist.albums {
            let Some(ArtistIdentity::Publisher(feed_guid)) = album.group_identity(&artist.name)
            else {
                continue;
            };
            let entry = feeds
                .entry(feed_guid.clone())
                .or_insert_with(|| NameFeedEntry {
                    feed_guid: feed_guid.clone(),
                    ..NameFeedEntry::default()
                });
            if entry.title.is_none() {
                entry.title = album
                    .named_feeds
                    .iter()
                    .find(|feed| feed.feed_guid == feed_guid)
                    .and_then(|feed| feed.title.clone());
                if let Some(title) = &entry.title {
                    entry.keys.insert(name_sort_key(title));
                }
            }
            entry.keys.insert(name_sort_key(&artist.name));
        }
    }
    name_feed_matches(feeds.into_values())
}

/// The row of one artist feed of the Library, with its order position
/// (ADR 0085 Decisions 2 and 6, packet 016 decision D6). `members` is each
/// album of the feed. `matched_count` is the count of the Library releases
/// of the names that match this feed (ADR 0084 Decision 7, "Matched by
/// name"). The label is the feed title, from the named feed of one of its
/// members. With no stored title, it is the feed GUID. The element id comes
/// from the feed GUID, so a feed row and a name row with the same label
/// stay two rows.
/// The confirmed roles of one feed in the Artists list (ADR 0085 Decision 7,
/// musicindex ADR 0102 R-WORD-7). A role counts when both sides agree on it.
/// The list has the known roles only, each one time, in the sequence of
/// musicindex ADR 0097 R-ROLE-1.
fn confirmed_feed_roles(members: &[&AlbumNode], feed_guid: &str) -> Vec<KnownRole> {
    let mut roles: Vec<KnownRole> = members
        .iter()
        .flat_map(|album| album.named_feeds.iter())
        .filter(|link| {
            link.feed_guid == feed_guid && link.role_agreement.as_deref() == Some("both")
        })
        .flat_map(|link| known_roles(link.role.as_deref()))
        .collect();
    roles.sort();
    roles.dedup();
    roles
}

/// The Library releases of the names that match one artist feed (ADR 0084
/// Decision 7, "Matched by name"): their count and their newest date.
#[derive(Clone, Copy, Debug, Default)]
struct MatchedNames {
    count: usize,
    newest_at: Option<i64>,
}

fn artist_feed_row(
    feed_guid: String,
    members: &[&AlbumNode],
    matched: MatchedNames,
    feed_images: &FeedImages<'_>,
    scope: ListScope,
) -> LibraryArtistRow {
    let title = members
        .iter()
        .flat_map(|album| album.named_feeds.iter())
        .find_map(|feed| {
            (feed.feed_guid == feed_guid)
                .then(|| feed.title.clone())
                .flatten()
        })
        .unwrap_or_else(|| feed_guid.clone());
    let art = Some(artist_row_art(
        feed_images.get(&feed_guid),
        newest_album_images(members),
    ));
    let feed_roles = confirmed_feed_roles(members, &feed_guid);
    let matched_count = matched.count;
    let newest_at = members
        .iter()
        .filter_map(|album| album.tracks.iter().filter_map(|track| track.pub_date).max())
        .chain(matched.newest_at)
        .max();
    // Musicindex ADR 0057 R-ARTIST-1: a feed whose confirmed roles hold
    // `artist` is a stated artist. Each other feed of the list is an
    // inferred artist.
    let group = if feed_roles.contains(&KnownRole::Artist) {
        ArtistGroup::Stated
    } else {
        ArtistGroup::Inferred
    };
    LibraryArtistRow {
        group,
        newest_at,
        order: ArtistOrderKey::feed(name_sort_key(&title), &feed_guid),
        row: DestinationListRowVm {
            marked: false,
            element_id: format!("music-artist-row-publisher:{feed_guid}"),
            label: title.clone(),
            secondary_text: artist_row_count_text(members.len() + matched_count, scope),
            a11y_label: if group == ArtistGroup::Inferred {
                message(
                    "library-artist-row-inferred-accessible",
                    &[("name", title.as_str().into())],
                )
            } else {
                message(
                    "library-artist-row-accessible",
                    &[("name", title.as_str().into())],
                )
            },
            thumbnail_href: None,
            art,
            open: DestinationListRowTarget::Publisher(feed_guid),
            selection: RowSelectionVm::none(),
            release_kind: None,
            duration_label: None,
            role_from_release: group == ArtistGroup::Inferred,
            feed_roles,
            menu: None,
            download_state: None,
        },
    }
}

/// GPUI-free page VM for a workspace content-list frame.
#[derive(Clone, Debug)]
pub(crate) struct ContentListPageVm {
    text_filter: Option<String>,
    cached_rows: Vec<ContentListRowDisplay>,
    library_rows: Vec<ContentListRowDisplay>,
    source: ContentListPageSource,
    load_state: ContentListPageLoadState,
    loading: bool,
    has_more: bool,
}

impl ContentListPageVm {
    const PAGE_ID: &'static str = "music-content-list-page";
    const ROWS_ID: &'static str = "music-content-list-rows";
    const LOAD_MORE_BUTTON_ID: &'static str = "music-content-list-load-more";
    pub(crate) const INDEX_FEED_PREFIX: &'static str = "index-feed:";

    /// Creates a content-list page VM with cached rows and the default filter.
    #[must_use]
    pub(crate) fn new(cached_rows: Vec<ContentListRowDisplay>) -> Self {
        let library_rows = cached_rows.clone();
        let load_state = if cached_rows.is_empty() {
            ContentListPageLoadState::Empty
        } else {
            ContentListPageLoadState::Loaded
        };
        Self {
            text_filter: None,
            cached_rows,
            library_rows,
            source: ContentListPageSource::Tree,
            load_state,
            loading: false,
            has_more: false,
        }
    }

    /// Projects database track rows into a content-list page VM.
    #[must_use]
    #[cfg(test)]
    pub(crate) fn from_tracks(tracks: &[TrackRow]) -> Self {
        Self::new(
            tracks
                .iter()
                .map(ContentListRowDisplay::from_track)
                .collect(),
        )
    }

    /// Replaces tree-derived rows when the tree source is active.
    /// Returns whether `row_id` names a Library track row of this page
    /// (ADR 0084 Decision 4). Only such a row opens a track page by its
    /// Library track id.
    #[must_use]
    pub(crate) fn is_library_track_row(&self, row_id: &str) -> bool {
        self.cached_rows
            .iter()
            .chain(&self.library_rows)
            .any(|row| {
                row.id == row_id
                    && row.source == ContentListRowSource::Library
                    && matches!(row.kind, ContentListRowKind::Track(_))
            })
    }

    pub(crate) fn replace_tree_rows(&mut self, cached_rows: Vec<ContentListRowDisplay>) {
        if self.source == ContentListPageSource::Tree {
            self.replace_rows(cached_rows);
        } else {
            self.library_rows = cached_rows;
        }
    }

    /// Replaces the cached rows while preserving the frame-local filter.
    pub(crate) fn replace_rows(&mut self, cached_rows: Vec<ContentListRowDisplay>) {
        self.library_rows.clone_from(&cached_rows);
        self.cached_rows = cached_rows;
        self.source = ContentListPageSource::Tree;
        self.load_state = if self.cached_rows.is_empty() {
            ContentListPageLoadState::Empty
        } else {
            ContentListPageLoadState::Loaded
        };
        self.loading = false;
        self.has_more = false;
    }

    /// Replaces the page with broadcast-readiness problem rows.
    pub(crate) fn replace_broadcast_readiness_rows(&mut self, rows: Vec<ContentListRowDisplay>) {
        self.library_rows.clone_from(&rows);
        self.cached_rows = rows;
        self.source = ContentListPageSource::BroadcastReadiness;
        self.text_filter = None;
        self.load_state = if self.cached_rows.is_empty() {
            ContentListPageLoadState::Empty
        } else {
            ContentListPageLoadState::Loaded
        };
        self.loading = false;
        self.has_more = false;
    }

    /// Returns every cached row before filtering.
    #[must_use]
    #[cfg(test)]
    pub(crate) fn cached_rows(&self) -> &[ContentListRowDisplay] {
        &self.cached_rows
    }

    /// Returns the active row population source.
    #[must_use]
    #[cfg(test)]
    pub(crate) const fn source(&self) -> ContentListPageSource {
        self.source
    }

    /// Returns whether the active source is loading.
    #[must_use]
    pub(crate) const fn is_loading(&self) -> bool {
        self.loading
    }

    /// Returns whether the active source reports another page.
    #[must_use]
    pub(crate) const fn has_more(&self) -> bool {
        self.has_more
    }

    /// Returns every visible row. ADR 0084 Decision 3: "New releases" (the
    /// `RecentMusic` source) shows the Index releases only, newest first.
    /// Decision 8: a release that is also in the Library shows its state
    /// word, through `mark_library_releases`. The Library tracks do not
    /// join the recency page.
    #[must_use]
    pub(crate) fn visible_rows(&self) -> Vec<&ContentListRowDisplay> {
        let mut rows = Vec::new();
        let mut seen_ids = BTreeSet::new();
        Self::push_rows(&mut rows, &mut seen_ids, &self.cached_rows);

        rows.into_iter()
            .filter(|row| {
                self.text_filter
                    .as_deref()
                    .is_none_or(|filter| row.matches_text_filter(filter))
            })
            .collect()
    }

    fn push_rows<'a>(
        target: &mut Vec<&'a ContentListRowDisplay>,
        seen_ids: &mut BTreeSet<&'a str>,
        source_rows: &'a [ContentListRowDisplay],
    ) {
        for row in source_rows {
            if seen_ids.insert(row.id.as_str()) {
                target.push(row);
            }
        }
    }

    /// Returns stable row identifiers visible under the current filter.
    #[must_use]
    #[cfg(test)]
    pub(crate) fn visible_row_ids(&self) -> Vec<&str> {
        self.visible_rows()
            .into_iter()
            .map(|row| row.id.as_str())
            .collect()
    }

    /// Returns loading placeholders for the active content-list load.
    #[must_use]
    pub(crate) fn loading_display(&self) -> Option<ContentListLoadingStateDisplay> {
        self.is_loading().then(|| ContentListLoadingStateDisplay {
            label: label("library-content-loading"),
            skeleton_count: pending_skeleton_count(self.is_loading(), !self.cached_rows.is_empty()),
        })
    }

    /// Returns the current content-list state display, when one should render.
    #[must_use]
    pub(crate) fn page_state_display(&self) -> Option<ContentListPageStateDisplay> {
        match &self.load_state {
            ContentListPageLoadState::Loaded | ContentListPageLoadState::Empty => {
                self.visible_rows().is_empty().then(|| {
                    let empty = if self.source == ContentListPageSource::BroadcastReadiness
                        && self.cached_rows.is_empty()
                    {
                        ContentListEmptyStateDisplay::for_broadcast_readiness()
                    } else {
                        ContentListEmptyStateDisplay::for_no_rows()
                    };
                    ContentListPageStateDisplay::Empty(empty)
                })
            }
        }
    }

    /// Returns the load-more control display when the active source has another page.
    #[must_use]
    pub(crate) fn load_more_display(&self) -> Option<ContentListLoadMoreDisplay> {
        if self.has_more() {
            Some(ContentListLoadMoreDisplay {
                button_id: Self::LOAD_MORE_BUTTON_ID,
                label: label("library-index-load-more"),
                a11y_label: label("library-content-load-more-accessible"),
                disabled: self.loading,
            })
        } else {
            None
        }
    }

    /// Returns row thumbnail URLs keyed by content-list row id.
    #[must_use]
    pub(crate) fn thumbnail_sources(&self) -> Vec<(String, String)> {
        let mut sources = Vec::new();
        let mut seen_ids = BTreeSet::new();
        Self::push_thumbnail_sources(&mut sources, &mut seen_ids, &self.cached_rows);
        sources
    }

    fn push_thumbnail_sources<'a>(
        target: &mut Vec<(String, String)>,
        seen_ids: &mut BTreeSet<&'a str>,
        rows: &'a [ContentListRowDisplay],
    ) {
        for row in rows {
            if !seen_ids.insert(row.id.as_str()) {
                continue;
            }
            if let Some(href) = row.thumbnail_href() {
                target.push((row.id.clone(), href.to_string()));
            }
        }
    }

    fn has_available_broadcast_route_repair(&self, track_id: i64) -> bool {
        self.cached_rows
            .iter()
            .chain(self.library_rows.iter())
            .any(|row| row.has_available_broadcast_route_repair(track_id))
    }

    fn set_broadcast_route_repairing(&mut self, track_id: i64, repairing: bool) {
        for row in &mut self.cached_rows {
            row.set_broadcast_route_repairing(track_id, repairing);
        }
        for row in &mut self.library_rows {
            row.set_broadcast_route_repairing(track_id, repairing);
        }
    }

    /// Returns an Index feed selection for a release row, when present.
    #[must_use]
    pub(crate) fn index_feed_selection(
        &self,
        row_id: &str,
    ) -> Option<ContentListIndexFeedSelection> {
        let row = self.cached_rows.iter().find(|row| row.id == row_id)?;
        let ContentListRowKind::Release(release) = &row.kind else {
            return None;
        };
        let feed_guid = row_id.strip_prefix(Self::INDEX_FEED_PREFIX)?.to_string();
        Some(ContentListIndexFeedSelection {
            feed_guid,
            label: release.label.clone(),
        })
    }

    /// Projects a selected recency row into remote Index feed detail.
    #[must_use]
    pub(crate) fn index_feed_detail(
        &self,
        activation_id: &str,
        fallback_id: &str,
        fallback_label: &str,
    ) -> Option<IndexDetailDisplay> {
        let row = self.cached_rows.iter().find_map(|row| match &row.kind {
            ContentListRowKind::Release(release) if row.id == activation_id => {
                Some(release.as_ref())
            }
            ContentListRowKind::Release(_) | ContentListRowKind::Track(_) => None,
        })?;
        Some(IndexDetailDisplay::feed_or_fallback(
            Some(row),
            fallback_id,
            fallback_label,
        ))
    }

    /// Stable page element id for the renderer.
    #[must_use]
    pub(crate) const fn page_id() -> &'static str {
        Self::PAGE_ID
    }

    /// Stable scroll/list element id for the renderer.
    #[must_use]
    pub(crate) const fn rows_id() -> &'static str {
        Self::ROWS_ID
    }

    /// Stable skeleton row element id for the renderer.
    #[must_use]
    pub(crate) const fn skeleton_row_id(index: usize) -> (&'static str, usize) {
        ("music-content-loading-row", index)
    }
}

/// `set_text_filter` and `text_filter` are ADR 0048 active-frame text-filter
/// infrastructure with no production caller: no screen wires a frame-local
/// search box to this page yet. Several of this type's own tests need them
/// as direct helpers to exercise the live `replace_rows`
/// composition, so they stay here, compiled only for tests.
#[cfg(test)]
impl ContentListPageVm {
    pub(crate) fn set_text_filter(&mut self, filter: Option<String>) {
        self.text_filter = normalize(filter);
    }

    /// Returns the active text filter, when set.
    #[must_use]
    pub(crate) fn text_filter(&self) -> Option<&str> {
        self.text_filter.as_deref()
    }
}

impl<'a> LibraryTrackActionVm<'a> {
    #[must_use]
    pub(crate) const fn new(subscription_message: Option<&'a TrackActionMessage>) -> Self {
        Self {
            subscription_message,
        }
    }

    #[must_use]
    pub(crate) fn subscription_busy_message(subscribe: bool) -> &'static str {
        if subscribe {
            label("library-track-downloading")
        } else {
            label("library-track-removing")
        }
    }

    #[must_use]
    pub(crate) fn subscription_error_message(
        subscribe: bool,
        error: impl std::fmt::Display,
    ) -> TrackActionMessage {
        let error = format!("{error:#}");
        let text = if subscribe {
            message("item-track-download-error", &[("error", error.into())])
        } else {
            message("item-track-remove-error", &[("error", error.into())])
        };
        TrackActionMessage::Error(text)
    }

    #[must_use]
    pub(crate) fn track_subscribe_success_message() -> &'static str {
        label("library-download-track-success")
    }

    #[must_use]
    pub(crate) fn add_to_playlist_label() -> &'static str {
        label("library-track-add-to-playlist")
    }

    #[must_use]
    pub(crate) fn playlist_display(track_id: i64) -> LibraryTrackPlaylistDisplay {
        LibraryTrackPlaylistDisplay {
            popover_id: format!("track-inspector-add:{track_id}"),
            trigger_label: Self::add_to_playlist_label(),
        }
    }

    #[must_use]
    pub(crate) fn subscription_message_display(&self) -> Option<ActionStatusMessageDisplay> {
        self.subscription_message
            .map(ActionStatusMessageDisplay::subscription)
    }
}

impl PlaylistAppendIntent {
    #[must_use]
    pub(crate) fn playlist_id(&self) -> i64 {
        self.playlist_id
    }

    #[must_use]
    pub(crate) fn playlist_name(&self) -> &str {
        &self.playlist_name
    }

    #[must_use]
    pub(crate) fn total_tracks(&self) -> usize {
        self.track_ids.len()
    }

    #[must_use]
    pub(crate) fn track_ids(&self) -> &[i64] {
        &self.track_ids
    }
}

/// Snapshot of the multi-feed update workflow exposed by
/// `feed_service`. Owned by the library view-model; the screen reads
/// `phase` to decide whether to show progress vs. results.
#[derive(Clone, Debug, Default)]
pub struct FeedUpdateState {
    pub phase: FeedUpdatePhase,
    pub status_message: Option<String>,
    pub stale: Vec<feed_service::StaleFeed>,
}

/// Lifecycle of a feed-update workflow.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum FeedUpdatePhase {
    #[default]
    Idle,
    Checking,
    Applying,
}

/// Stateful screen view-model for the library tab.
///
/// `LibraryViewModel` is the [SwiftUI `@Observable`-style](https://developer.apple.com/documentation/observation)
/// adapter between the GPUI `LibraryApp` and the rest of the layered
/// architecture: it owns the screen's *pure* UI state (selection,
/// expansion sets, sort orders, picker toggles) so the screen file
/// shrinks to event wiring and `Render` glue.
///
/// Per ADR 0023 this struct must remain GPUI-free. Anything that
/// requires `gpui::Image`, `gpui::Entity`, or other framework types
/// stays in `LibraryApp` for now.
///
/// Fields move from `LibraryApp` into this VM in phases as the legacy
/// renderer migrates to projection VMs.
#[derive(Clone, Debug)]
pub(crate) struct LibraryViewModel {
    // Loaded snapshots — owned here so the screen can become a thin
    // Render impl. None of these carry GPUI types.
    snapshot: LibrarySnapshot,
    content_list_page: ContentListPageVm,
    /// The sort, view and scope of each list page (ADR 0089 Decision 5).
    list_pages: ListPages,
    /// The destination whose list the list column currently shows (ADR
    /// 0084 Decision 2). The top app sets this once, when a destination
    /// becomes the current location; it carries no history, so it is not
    /// the navigation stack `adr_0084_nav_library_screens_keep_no_navigation_stack`
    /// forbids.
    active_destination: MusicDestination,
    /// The problem tracks of the Inbox (ADR 0089 Decision 3), kept off the
    /// render path: the Library stores it from `show_inbox_report` and
    /// `refresh_inbox_report`, at the load, feed-check, repair, download,
    /// and removal events "Design" names.
    inbox_track_count: usize,
    pub(crate) studio_reports: super::app_events::AppEventList,
    /// The setup items of the Inbox (ADR 0089 Decision 3): the capability
    /// issues that a show needs. The top app stores them.
    inbox_setup: Vec<InboxSetupItem>,
    /// The tracks with the state `Ready` in the last readiness report (ADR
    /// 0087 packet 002 decision D10). The Library stores it at the same
    /// events as `inbox_track_count`. `None` before the first report.
    ready_track_ids: Option<BTreeSet<i64>>,
    album_description_states: BTreeMap<i64, DescriptionState>,
    track_description_states: BTreeMap<i64, DescriptionState>,
    // Selection / focus.
    selected_id: Option<i64>,
    selected_playlist_id: Option<i64>,
    hovered_thumb_url: Option<String>,
    // Operation state.
    busy: BusyItems,
    /// Each change of the tree or of `busy` gives a new revision, for the
    /// cache of the Releases list (ADR 0084 task 037).
    releases_revision: Revision,
    /// The loaded `MusicIndex` singles of each artist feed, and the
    /// request of the group page or of the single page for each feed
    /// (ADR 0084 packet 026). They stay until the app stops.
    index_feed_singles: IndexFeedSingles,
    /// The window length of the New releases groups (ADR 0086 Decision 7).
    window_length: WindowLength,
    in_flight_broadcast_route_repairs: BTreeSet<i64>,
    library_removal: LibraryRemovalConfirmationState,
    status: LibraryStatusSnapshot,
    observation_receipts: BTreeMap<i64, crate::provider_observation::ObservationReceipt>,
    observation_failures:
        BTreeMap<i64, std::sync::Arc<crate::provider_observation::ObservationWriteFailure>>,
    library_loading: bool,
    // Playlist creation.
    creating_playlist: bool,
    renaming_playlist_id: Option<i64>,
    show_cue_state: ShowCueMenuState,
    /// The values of `artist:`, `release:` and `playlist:` for the field
    /// list (ADR 0087 Decision 3, packet 005). `replace_tree` and
    /// `replace_playlists` build it again.
    field_values: Arc<LibraryFieldValues>,
}

impl LibraryViewModel {
    /// Uses the Releases projection for a section row (ADR 0124 Decision 6).
    pub(crate) fn release_icon_state(&self, key: &ReleaseKey) -> ReleaseDownloadStateVm {
        if let Some(album) = self.album_for_release_key(key) {
            return library_download_state(
                album,
                self.busy.release_download_phase(album),
                album
                    .feed_key()
                    .is_some_and(|key| self.busy.feed_key_failed(&key)),
            );
        }
        let state = releases_everything::download_state_of_phase(
            self.busy.index_release_download_phase(key),
        );
        state.with_failure(self.busy.index_release_failed(key))
    }

    /// Construct a view-model with the legacy `LibraryApp::new`
    /// defaults: empty tree + snapshots, the sidebar auto-collapsing,
    /// sort by name, no selection, no operation in flight.
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            snapshot: LibrarySnapshot::default(),
            content_list_page: ContentListPageVm::new(Vec::new()),
            list_pages: ListPages::default(),
            // ADR 0089: Releases is the start page, the same page as
            // `WorkspaceLayout::default_layout`.
            active_destination: MusicDestination::Releases,
            inbox_track_count: 0,
            studio_reports: super::app_events::AppEventList::default(),
            inbox_setup: Vec::new(),
            ready_track_ids: None,
            album_description_states: BTreeMap::new(),
            track_description_states: BTreeMap::new(),
            selected_id: None,
            selected_playlist_id: None,
            hovered_thumb_url: None,
            busy: BusyItems::default(),
            releases_revision: Revision::default(),
            index_feed_singles: IndexFeedSingles::default(),
            window_length: WindowLength::DEFAULT,
            in_flight_broadcast_route_repairs: BTreeSet::new(),
            library_removal: LibraryRemovalConfirmationState::new(),
            status: LibraryStatusSnapshot::default(),
            observation_failures: BTreeMap::new(),
            observation_receipts: BTreeMap::new(),
            library_loading: false,
            creating_playlist: false,
            renaming_playlist_id: None,
            show_cue_state: ShowCueMenuState::Empty,
            field_values: Arc::default(),
        }
    }

    #[must_use]
    pub(crate) fn tree(&self) -> &LibraryTree {
        &self.snapshot.tree
    }

    /// The loaded `MusicIndex` singles of each artist feed (ADR 0084
    /// packet 026).
    #[must_use]
    pub(crate) fn index_feed_singles(&self) -> &IndexFeedSingles {
        &self.index_feed_singles
    }

    /// The loaded `MusicIndex` singles of each artist feed, to change.
    pub(crate) fn index_feed_singles_mut(&mut self) -> &mut IndexFeedSingles {
        &mut self.index_feed_singles
    }

    /// The revision of the Library tree and of the busy state (ADR 0084
    /// task 037, Design step 2). Each change of either one gives a new
    /// revision.
    #[must_use]
    pub(crate) const fn releases_revision(&self) -> Revision {
        self.releases_revision
    }

    pub(crate) fn replace_tree(&mut self, tree: LibraryTree) {
        self.content_list_page
            .replace_tree_rows(content_list_rows_from_tree(&tree));
        self.snapshot.tree = tree;
        self.releases_revision.bump();
        self.rebuild_field_values();
    }

    /// Builds the values of the field list again from the tree and the
    /// playlists (ADR 0087 packet 005 decision D2).
    fn rebuild_field_values(&mut self) {
        self.field_values = Arc::new(LibraryFieldValues::from_library(
            &self.snapshot.tree,
            &self.snapshot.playlists,
        ));
    }

    /// The values of `artist:`, `release:` and `playlist:` for the field
    /// list (ADR 0087 Decision 3).
    #[must_use]
    pub(crate) fn field_values(&self) -> Arc<LibraryFieldValues> {
        Arc::clone(&self.field_values)
    }

    /// True when a group of the loaded rows and the staged rows of `page`
    /// has an open window (ADR 0086 Decision 5). It reads the pager rows,
    /// not the content list, so it gives the same answer in each view.
    #[must_use]
    pub(crate) fn recent_music_windows_open(&self, page: &RecentFeedsPageVm) -> bool {
        let rows: Vec<ContentListRowDisplay> = page
            .chain_rows()
            .map(content_list_row_from_recent_feed)
            .collect();
        let rows: Vec<&ContentListRowDisplay> = rows.iter().collect();
        // The pager asks while its chain runs, so no list end is known yet.
        NewReleasesLayout::for_list(&rows, &self.snapshot.tree, self.window_length, true)
            .any_window_open()
    }

    /// The window length of the New releases groups (ADR 0086 Decision 7).
    /// A saved search groups by the same length (packet 005 decision D13).
    #[must_use]
    pub(crate) const fn window_length(&self) -> WindowLength {
        self.window_length
    }

    /// The page of the window `key` (ADR 0086 Decision 4). It reads the
    /// cached layout, the tree, the loaded `MusicIndex` singles and the
    /// busy items at each call, so a download or a removal changes the
    /// page in place (packet 004 decision D13).
    #[must_use]
    ///
    /// A key from a saved search carries the rows of its members. The page
    /// makes their layout from these rows and the Library facts of this
    /// call (ADR 0086 packet 005).
    pub(crate) fn window_group_page(&self, key: &WindowGroupKey) -> WindowGroupPageVm {
        let saved_search_page;
        let releases_layout;
        let (layout, rows): (&NewReleasesLayout, Vec<&ContentListRowDisplay>) = match &key.source {
            WindowGroupSource::SavedSearch(rows) => {
                saved_search_page = saved_search_window_page(rows, &self.search_lookup());
                (&saved_search_page.0, saved_search_page.1.iter().collect())
            }
            WindowGroupSource::Releases(list) => {
                let rows: Vec<&ContentListRowDisplay> = list.rows.iter().collect();
                releases_layout = NewReleasesLayout::for_rows(
                    &rows,
                    &self.snapshot.tree,
                    self.window_length,
                    !list.closed,
                );
                (&releases_layout, rows)
            }
        };
        let (sort, reversed) = self.group_list_order(ListPageKey::WindowGroup);
        WindowGroupPageVm::build(
            key,
            layout,
            &rows,
            &self.snapshot.tree,
            &self.index_feed_singles,
            &self.busy,
        )
        .ordered(sort, reversed)
    }

    /// The destination whose list the list column currently shows (ADR
    /// 0084 Decision 2).
    #[must_use]
    pub(crate) const fn active_destination(&self) -> MusicDestination {
        self.active_destination
    }

    /// Records the destination whose list the list column now shows (ADR
    /// 0084 Decision 2).
    pub(crate) fn set_active_destination(&mut self, destination: MusicDestination) {
        self.active_destination = destination;
    }

    /// Sets the list destination from the navigation root (ADR 0116 task 005).
    pub(crate) fn restore_destination(&mut self, root: &FrameNavigationEntry) {
        match root {
            FrameNavigationEntry::Destination(destination) => {
                self.set_active_destination(*destination);
            }
            FrameNavigationEntry::SavedSearch { .. } | FrameNavigationEntry::Search(_) => {
                self.set_active_destination(MusicDestination::Search);
            }
            _ => {}
        }
    }

    /// Always shows the Inbox track rows of `report`, whatever the
    /// previously active destination list (ADR 0084 Decision 2: opening
    /// the Inbox, from the sidebar or from Show). The tracks of the show
    /// playlist, `source_track_ids` in its sequence, come first (ADR 0089
    /// Decision 3).
    pub(crate) fn show_inbox_report(
        &mut self,
        report: &BroadcastReadinessReport,
        source_track_ids: &[i64],
    ) {
        self.inbox_track_count = report.problem_tracks().len();
        self.ready_track_ids = Some(ready_track_ids(report));
        self.content_list_page.replace_broadcast_readiness_rows(
            self.broadcast_readiness_rows(report, source_track_ids),
        );
    }

    /// Keeps the Inbox count current at the ADR 0084 Decision 2 events: on
    /// load, after a feed check or a repair, and after a download or a
    /// removal. Only replaces the active list rows when the Inbox is
    /// already open, so this never hijacks another open destination's list.
    pub(crate) fn refresh_inbox_report(
        &mut self,
        report: &BroadcastReadinessReport,
        source_track_ids: &[i64],
    ) {
        self.inbox_track_count = report.problem_tracks().len();
        self.ready_track_ids = Some(ready_track_ids(report));
        if self.shows_broadcast_readiness_list() {
            self.content_list_page.replace_broadcast_readiness_rows(
                self.broadcast_readiness_rows(report, source_track_ids),
            );
        }
    }

    /// Stores the setup items of the Inbox (ADR 0089 Decision 3).
    pub(crate) fn set_inbox_setup(&mut self, setup: Vec<InboxSetupItem>) {
        self.inbox_setup = setup;
    }

    /// Marks the Inbox track row that opens the page Back left open (ADR 0089
    /// Decision 9, R-NAV-2 item 2). A row of another kind, or no open track,
    /// gets no mark.
    #[must_use]
    pub(crate) fn content_list_rows_with_marked(
        &self,
        rows: Vec<ContentListRowDisplay>,
        entry: Option<&FrameNavigationEntry>,
    ) -> Vec<ContentListRowDisplay> {
        let open = match entry {
            Some(FrameNavigationEntry::Track(key)) => Some(key),
            _ => None,
        };
        rows.into_iter()
            .map(|mut row| {
                row.marked = open.is_some_and(|open| {
                    self.content_list_track_row_key(&row.id).as_ref() == Some(open)
                });
                row
            })
            .collect()
    }

    /// The Inbox page (ADR 0089 Decision 3). `tag_update` is the tag update
    /// snapshot that the Library holds (ADR 0076 Decision 8): its files are
    /// the Updates items of the tags.
    #[must_use]
    pub(crate) fn inbox_page(
        &self,
        tag_update: Option<&TagUpdateSnapshot>,
        tag_report: Option<InboxTagWriteReport>,
    ) -> InboxPageVm {
        let mut updates = update_items(
            self.snapshot.feed_update_state.stale.len(),
            self.snapshot.feed_update_state.phase != FeedUpdatePhase::Idle,
            crate::view_models::tag_update::file_count(tag_update),
            tag_update.is_some_and(|snapshot| snapshot.writing),
            tag_report,
        );
        updates.extend(self.studio_reports.studio_inbox_item());
        InboxPageVm::new(self.inbox_track_count, updates, self.inbox_setup.clone())
    }

    /// The Library search facts of one run (ADR 0087 packet 002): the facts
    /// of each tree track and the ready set of the last readiness report.
    #[must_use]
    pub(crate) fn library_search_facts(&self) -> LibrarySearchFacts {
        LibrarySearchFacts::from_tree(self.tree(), self.ready_track_ids.as_ref())
    }

    fn broadcast_readiness_rows(
        &self,
        report: &BroadcastReadinessReport,
        source_track_ids: &[i64],
    ) -> Vec<ContentListRowDisplay> {
        order_problem_tracks(report.problem_tracks(), source_track_ids)
            .into_iter()
            .map(|track| {
                ContentListRowDisplay::from_broadcast_readiness_track(
                    track,
                    self.in_flight_broadcast_route_repairs
                        .contains(&track.track_id),
                )
            })
            .collect()
    }

    pub(crate) fn update_album_identity_facts(
        &mut self,
        feed_id: i64,
        facts: &LocalIdentityFacts,
    ) -> bool {
        let mut updated = false;
        for album in self
            .snapshot
            .tree
            .artists
            .iter_mut()
            .flat_map(|artist| artist.albums.iter_mut())
            .filter(|album| album.feed_id == Some(feed_id))
        {
            album.identity_facts = facts.clone();
            updated = true;
        }
        if updated {
            self.releases_revision.bump();
        }
        updated
    }

    pub(crate) fn update_album_metadata_facts(
        &mut self,
        feed_id: i64,
        facts: &FeedMetadataFacts,
    ) -> bool {
        let mut updated = false;
        for album in self
            .snapshot
            .tree
            .artists
            .iter_mut()
            .flat_map(|artist| artist.albums.iter_mut())
            .filter(|album| album.feed_id == Some(feed_id))
        {
            *album.metadata_facts = facts.clone();
            updated = true;
        }
        if updated {
            self.releases_revision.bump();
        }
        updated
    }

    /// Replace the projected stored values of each album of one feed.
    pub(crate) fn update_album_stored_values(
        &mut self,
        feed_id: i64,
        values: &FeedStoredValues,
    ) -> bool {
        let mut updated = false;
        for album in self
            .snapshot
            .tree
            .artists
            .iter_mut()
            .flat_map(|artist| artist.albums.iter_mut())
            .filter(|album| album.feed_id == Some(feed_id))
        {
            album.stored_values = Some(Box::new(values.clone()));
            updated = true;
        }
        if updated {
            self.releases_revision.bump();
        }
        updated
    }

    pub(crate) fn update_album_description(
        &mut self,
        feed_id: i64,
        description: Option<&str>,
    ) -> bool {
        let mut updated = false;
        let description = description.map(str::to_owned);
        for album in self
            .snapshot
            .tree
            .artists
            .iter_mut()
            .flat_map(|artist| artist.albums.iter_mut())
            .filter(|album| album.feed_id == Some(feed_id))
        {
            album.description.clone_from(&description);
            updated = true;
        }
        if updated {
            self.releases_revision.bump();
        }
        updated
    }

    /// Replaces the named feeds of each tree album of one feed id (ADR
    /// 0084 task 034). The singles join rule and the Artists list image
    /// both read `AlbumNode::named_feeds`, so a hydration result must
    /// reach this field, not only `identity_facts`.
    pub(crate) fn update_album_named_feeds(
        &mut self,
        feed_id: i64,
        named_feeds: &[crate::view_models::named_feeds::NamedFeed],
    ) -> bool {
        let mut updated = false;
        for album in self
            .snapshot
            .tree
            .artists
            .iter_mut()
            .flat_map(|artist| artist.albums.iter_mut())
            .filter(|album| album.feed_id == Some(feed_id))
        {
            album.named_feeds = named_feeds.to_vec();
            updated = true;
        }
        if updated {
            self.releases_revision.bump();
        }
        updated
    }

    /// Whether the latest download job of the album's feed failed (ADR 0124
    /// Decision 6).
    fn album_failed(&self, album: &AlbumNode) -> bool {
        album
            .feed_key()
            .is_some_and(|key| self.busy.feed_key_failed(&key))
    }

    /// The count of the Library releases in the scope "In Library" (ADR
    /// 0089 Decision 5). Each album with a release key counts once, so a
    /// singles group of five counts five. An album that the scope does not
    /// hold, for example one with no downloaded track, is not counted.
    #[must_use]
    pub(crate) fn library_release_count(&self) -> usize {
        self.snapshot
            .tree
            .artists
            .iter()
            .flat_map(|artist| artist.albums.iter())
            .filter(|album| album.release_key().is_some())
            .filter(|album| {
                let phase = self.busy.release_download_phase(album);
                let state = library_download_state(album, phase, self.album_failed(album));
                ListScope::InLibrary.holds(Some(state.state))
            })
            .count()
    }

    pub(crate) fn finish_library_reload(&mut self, track_count: usize) {
        self.library_loading = false;
        self.status = LibraryStatusSnapshot::new(
            message("library-track-count", &[("count", track_count.into())]),
            false,
        );
    }

    /// Mark the library tree as actively reloading.
    ///
    /// Render code consults [`Self::is_library_loading`] to decide
    /// whether to paint skeleton placeholders while the background
    /// reload is in flight. The status string is updated so the
    /// existing chrome reflects the in-progress state.
    pub(crate) fn begin_library_reload(&mut self) {
        self.library_loading = true;
        self.library_removal.cancel();
        self.status = LibraryStatusSnapshot::new(label("library-loading"), false);
    }

    /// No screen reads this since the sidebar tree's loading skeleton went
    /// with ADR 0084 Decision 2. This type's own tests still read it
    /// directly.
    #[must_use]
    pub(crate) fn is_library_loading(&self) -> bool {
        self.library_loading
    }

    /// The scope of the list page `key` (ADR 0089 Decision 5). A page with
    /// no scope gives `All`.
    #[must_use]
    pub(crate) fn list_scope(&self, key: ListPageKey) -> ListScope {
        self.list_pages.get(key).scope.unwrap_or_default()
    }

    /// Sets the scope of the list page `key`. The other pages keep theirs.
    pub(crate) fn set_list_scope(&mut self, key: ListPageKey, scope: ListScope) {
        self.list_pages.set_scope(key, scope);
    }

    /// The sort of the list page `key`, or `None` when the page has no sort.
    #[must_use]
    pub(crate) fn list_sort(&self, key: ListPageKey) -> Option<ListSort> {
        self.list_pages.get(key).sort
    }

    /// Sets the sort of the list page `key` (ADR 0089 Decision 5). The
    /// letter of that page is cleared.
    pub(crate) fn set_list_sort(&mut self, key: ListPageKey, sort: ListSort) {
        self.list_pages.set_sort(key, sort);
    }

    /// Sets the reversed state of the list page `key` (musicindex ADR 0043
    /// R-LIST-7 item 6). The letter and the selection stay.
    pub(crate) fn set_list_reversed(&mut self, key: ListPageKey, reversed: bool) {
        self.list_pages.set_reversed(key, reversed);
    }

    /// Sets whether the node lists `sort` (musicindex ADR 0053 R-LIST-8
    /// item 4). The reversed entries of each Index list follow it.
    pub(crate) fn set_index_sorts(&mut self, node: NodeSorts) {
        self.list_pages.set_index_sorts(node);
    }

    /// The search options from the current node capabilities.
    pub(crate) fn search_options(&self) -> musicindex_search::plan::PlanOptions {
        self.list_pages
            .get(ListPageKey::Releases)
            .index_sorts
            .search_options()
    }

    /// Whether the node lists `host_list` (ADR 0126 Decision 23).
    #[must_use]
    pub(crate) fn index_lists_hosts(&self) -> bool {
        self.list_pages
            .get(ListPageKey::Releases)
            .index_sorts
            .host_list
    }

    /// Whether the node lists `playlist_links` (Stophammer ADR 0102 §7).
    #[must_use]
    pub(crate) fn index_lists_playlist_links(&self) -> bool {
        self.list_pages
            .get(ListPageKey::PublicPlaylists)
            .index_sorts
            .playlist_links
    }

    /// Whether the Index request of the list page `key` sends
    /// `reverse=true` now (musicindex ADR 0053 R-LIST-8 item 4).
    #[must_use]
    pub(crate) fn list_index_reversed(&self, key: ListPageKey) -> bool {
        self.list_pages.get(key).index_reversed(key)
    }

    /// The sort that the node request of the Artists list sends now
    /// (musicindex ADR 0053 R-LIST-9, Stophammer ADR 0089).
    #[must_use]
    pub(crate) fn artist_node_sort(&self) -> crate::api::ArtistNameSort {
        self.list_pages
            .get(ListPageKey::Artists)
            .artist_node_sort(ListPageKey::Artists)
    }

    /// The stored state of the list page `key`.
    #[must_use]
    pub(crate) fn list_page_state(&self, key: ListPageKey) -> ListPageState {
        *self.list_pages.get(key)
    }

    /// Whether the tracks of a release page, `rows` of them, come in the
    /// reversed order now. A list below the count of its controls is never
    /// reversed (musicindex ADR 0053 R-LIST-9).
    #[must_use]
    pub(crate) fn release_tracks_reversed(&self, rows: usize) -> bool {
        self.list_pages
            .get(ListPageKey::ReleaseTracks)
            .reversed_for_rows(ListPageKey::ReleaseTracks, rows)
    }

    /// The stored reversed state of the list page `key`, whatever its scope.
    #[must_use]
    pub(crate) fn list_page_reversed_state(&self, key: ListPageKey) -> bool {
        self.list_pages.get(key).reversed
    }

    /// Whether the rows of the list page `key` come in the reversed order
    /// now. A list that cannot reverse in its scope is never reversed. The
    /// stored state stays for the scope In Library.
    #[must_use]
    #[cfg(test)]
    pub(crate) fn list_reversed(&self, key: ListPageKey) -> bool {
        self.list_pages
            .get(key)
            .reversed_in(key, self.list_scope(key))
    }

    /// Sets the letter of the list page `key` (ADR 0089 Decision 6).
    pub(crate) fn set_list_letter(&mut self, key: ListPageKey, letter: Option<LetterKey>) {
        self.list_pages.set_letter(key, letter);
    }

    /// The view of the list page `key` (ADR 0089 Decision 5). Each page
    /// keeps its own view. The view is not an input of the Releases list
    /// build, so a view change builds no merge.
    #[must_use]
    pub(crate) fn list_view(&self, key: ListPageKey) -> ListView {
        self.list_pages.get(key).view
    }

    /// Sets the view of the list page `key` (ADR 0089 Decision 5).
    pub(crate) fn set_list_view(&mut self, key: ListPageKey, view: ListView) {
        self.list_pages.set_view(key, view);
    }

    /// The stored state of the release section with the heading `heading`
    /// (musicindex ADR 0053 R-LIST-9). Each heading keeps its own state.
    #[must_use]
    pub(crate) fn release_section_state(&self, heading: &str) -> ListPageState {
        self.list_pages.section_state(heading)
    }

    /// Sets the sort of the release section `heading`.
    pub(crate) fn set_release_section_sort(&mut self, heading: &str, sort: ListSort) {
        self.list_pages.set_section_sort(heading, sort);
    }

    /// Sets the view of the release section `heading`.
    pub(crate) fn set_release_section_view(&mut self, heading: &str, view: ListView) {
        self.list_pages.set_section_view(heading, view);
    }

    /// Sets the reversed state of the release section `heading`. The sort
    /// menu of the section gives the sort and the direction together
    /// (musicindex ADR 0054 R-LIST-13).
    pub(crate) fn set_release_section_reversed(&mut self, heading: &str, reversed: bool) {
        self.list_pages.set_section_reversed(heading, reversed);
    }

    /// The title row of the list page `key` (ADR 0089 Decision 6).
    /// `library_count` and `select` are the facts that the view model does
    /// not read itself.
    #[must_use]
    pub(crate) fn list_page_head(
        &self,
        key: ListPageKey,
        library_count: Option<usize>,
        select: Option<FrameHeaderActionDisplay>,
    ) -> ListPageHeadVm {
        ListPageHeadVm::new(key, *self.list_pages.get(key), library_count, select)
    }

    #[must_use]
    pub(crate) const fn content_list_page(&self) -> &ContentListPageVm {
        &self.content_list_page
    }

    #[must_use]
    pub(crate) fn shows_broadcast_readiness_list(&self) -> bool {
        self.content_list_page.source == ContentListPageSource::BroadcastReadiness
    }

    #[must_use]
    pub(crate) fn content_list_thumbnail_sources(&self) -> Vec<(String, String)> {
        self.content_list_page.thumbnail_sources()
    }

    #[must_use]
    pub(crate) fn content_list_index_feed_selection(
        &self,
        row_id: &str,
    ) -> Option<ContentListIndexFeedSelection> {
        self.content_list_page.index_feed_selection(row_id)
    }

    /// The track key of a content-list track row, when the row id names a
    /// Library track (ADR 0084 Decision 4, Required Change 5). An Index
    /// release row's id does not parse as a track id, so this gives `None`
    /// for it.
    #[must_use]
    pub(crate) fn content_list_track_row_key(&self, row_id: &str) -> Option<TrackKey> {
        if !self.content_list_page.is_library_track_row(row_id) {
            return None;
        }
        track_row_key_in_tree(self.tree(), row_id)
    }

    #[must_use]
    pub(crate) fn content_list_index_feed_detail(
        &self,
        activation_id: &str,
        fallback_id: &str,
        fallback_label: &str,
    ) -> Option<IndexDetailDisplay> {
        self.content_list_page
            .index_feed_detail(activation_id, fallback_id, fallback_label)
    }

    #[must_use]
    pub(crate) fn playlists(&self) -> &[db::Playlist] {
        &self.snapshot.playlists
    }

    pub(crate) fn replace_playlists(&mut self, mut playlists: Vec<db::Playlist>) {
        Self::sort_playlists_by_position(&mut playlists);
        self.snapshot.playlists = playlists;
        self.rebuild_field_values();
    }

    pub(crate) fn set_show_cue_state(&mut self, exists: bool, replace_available: bool) {
        self.show_cue_state = match (exists, replace_available) {
            (false, _) => ShowCueMenuState::Empty,
            (true, true) => ShowCueMenuState::ReplaceAvailable,
            (true, false) => ShowCueMenuState::ReplaceUnavailable,
        };
    }

    pub(crate) const fn show_cue_exists(&self) -> bool {
        !matches!(self.show_cue_state, ShowCueMenuState::Empty)
    }

    pub(crate) const fn show_cue_menu_state(&self) -> ShowCueMenuState {
        self.show_cue_state
    }

    /// Replaces the first four images of each playlist (ADR 0084
    /// Decision 12). One database read gives them for each playlist.
    pub(crate) fn replace_playlist_covers(&mut self, covers: BTreeMap<i64, Vec<String>>) {
        self.snapshot.playlist_covers = covers;
    }

    pub(crate) fn fail_playlist_load(&mut self, error: impl std::fmt::Display) {
        self.status = LibraryStatusSnapshot::new(
            message(
                "library-playlist-load-error",
                &[("error", format!("{error:#}").into())],
            ),
            false,
        );
    }

    /// Reports a Load or a Replace of the Show cue that did not change it
    /// (ADR 0068 task 002).
    pub(crate) fn fail_show_cue_change(&mut self, error: impl std::fmt::Display) {
        self.status = LibraryStatusSnapshot::new(
            message(
                "library-playlist-show-cue-error",
                &[("error", format!("{error:#}").into())],
            ),
            false,
        );
    }

    /// The status line of the Library.
    #[must_use]
    pub(crate) fn status_text(&self) -> &str {
        &self.status.text
    }

    pub(crate) fn report_empty_show_cue_load(&mut self) {
        self.status = LibraryStatusSnapshot::new(label("library-playlist-show-cue-empty"), false);
    }

    #[must_use]
    pub(crate) fn playlist_by_id(&self, playlist_id: i64) -> Option<db::Playlist> {
        self.snapshot
            .playlists
            .iter()
            .find(|playlist| playlist.id == playlist_id)
            .cloned()
    }

    /// The My playlists list in the Curator Order (ADR 0116 Decision 5,
    /// musicindex ADR 0098 R-LIST-15). The view decides the drag.
    #[must_use]
    pub(crate) fn playlist_sidebar(&self) -> PlaylistSidebarVm {
        let state = self.list_page_state(ListPageKey::MyPlaylists);
        let reorders = playlist_curation::can_reorder(state.view);
        let ordered = playlist_curation::ordered_playlists(&self.snapshot.playlists);
        let last = ordered.len().saturating_sub(1);
        PlaylistSidebarVm {
            header_id: "playlists-header",
            add_button_id: "playlists-add",
            new_playlist_input_id: "playlist-new-input",
            new_playlist_add_button_id: "playlist-add-btn",
            heading: label("library-playlists-heading"),
            add_label: label("library-playlist-create"),
            new_playlist_add_label: label("library-playlist-create-confirm"),
            creating_playlist: self.creating_playlist,
            rows: ordered
                .into_iter()
                .enumerate()
                .map(|(index, playlist)| PlaylistSidebarRowVm {
                    id: playlist.id,
                    element_id: format!("playlist-{}", playlist.id),
                    name: playlist.name.clone(),
                    track_count_label: message(
                        "library-playlist-track-count",
                        &[(
                            "count",
                            usize::try_from(playlist.track_count).unwrap_or(0).into(),
                        )],
                    ),
                    type_tag: RowTypeTag {
                        hollow: false,
                        kind: RowTypeKind::Playlist,
                        word: label("library-row-kind-playlist").to_owned(),
                    },
                    selected: self.selected_playlist_id == Some(playlist.id),
                    marked: false,
                    focused: false,
                    menu: playlist_row_menu_with_cue(
                        playlist.id,
                        &playlist.name,
                        reorders && index > 0,
                        reorders && index < last,
                        self.show_cue_state,
                    ),
                    delete_confirmation: playlist_delete_confirmation(
                        &playlist.name,
                        usize::try_from(playlist.track_count).unwrap_or(0),
                    ),
                    art: CollectionArtVm::resolve(
                        None,
                        self.snapshot
                            .playlist_covers
                            .get(&playlist.id)
                            .into_iter()
                            .flatten(),
                        CollectionKind::Playlist,
                    ),
                    drag: reorders
                        .then(|| PlaylistRowDragVm::new(playlist.id, index, &playlist.name)),
                    shown_index: index,
                })
                .collect(),
        }
    }

    /// Entries of the Releases destination list (ADR 0084 Decisions 2, 6
    /// and 8). The Library entries reuse the already-loaded tree: no new
    /// query.
    ///
    /// Each Library singles group gives one group entry, and its singles
    /// give no release entry. Each other release gives one release entry.
    /// `expanded` is the set of group keys whose rows show their singles.
    /// The entries come in the order of the Stophammer sort key of the
    /// release name or of the display artist of a group (packet 016
    /// decision D6). A Library release row shows its download-state icon
    /// at all times (ADR 0101 Decision 6, amended 2026-10-22; ADR 0084
    /// task 033, which supersedes packet 016 decision D13).
    ///
    /// In the scope "Everything", `page` adds the `MusicIndex` releases
    /// ([`releases_everything::everything_entries`]). A `MusicIndex` release
    /// that the Library holds, also as a grouped single, gives no second
    /// row (decision D4). The groups of "Everything" also hold the loaded
    /// `MusicIndex` singles of each artist feed in `fills`, and a
    /// `MusicIndex` single in a group gives no row of its own. In both
    /// scopes, a group row takes the order position of its label (packet
    /// 026 decision D5, operator answer of 2026-10-24, and packet 036).
    #[must_use]
    pub(crate) fn releases_list(
        &self,
        scope: ListScope,
        page: &IndexNameListPage<crate::api::Feed>,
        fills: &IndexFeedSingles,
        expanded: &BTreeSet<SinglesGroupKey>,
    ) -> Vec<ReleasesListEntryVm> {
        let tree = &self.snapshot.tree;
        let groups: Vec<SinglesGroup<'_>> = match scope {
            ListScope::InLibrary => singles_groups(tree),
            ListScope::All => singles_groups_everything(tree, fills),
        };
        let mut hidden_keys: BTreeSet<ReleaseKey> = tree
            .artists
            .iter()
            .flat_map(|artist| artist.albums.iter())
            .filter_map(AlbumNode::release_key)
            .collect();
        hidden_keys.extend(
            groups
                .iter()
                .flat_map(|group| group.index_singles.iter().map(|single| single.key.clone())),
        );
        // ADR 0124 Decision 6: a Library release whose latest job failed
        // shows the failed state, unless a job of it runs.
        let release_row = |artist: &ArtistNode, album: &AlbumNode| {
            library_release_row(
                artist,
                album,
                self.busy.release_download_phase(album),
                self.album_failed(album),
            )
        };
        // The Library releases whose latest job failed, by release key. A
        // singles group reads it for each of its members (ADR 0124 Decision 6).
        let failed_releases: BTreeSet<ReleaseKey> = tree
            .artists
            .iter()
            .flat_map(|artist| artist.albums.iter())
            .filter(|album| self.album_failed(album))
            .filter_map(AlbumNode::release_key)
            .collect();
        let mut entries: Vec<LibraryReleaseEntry> = tree
            .artists
            .iter()
            .flat_map(|artist| artist.albums.iter().map(move |album| (artist, album)))
            .filter_map(|(artist, album)| release_row(artist, album))
            .filter_map(|row| match &row.open {
                DestinationListRowTarget::Release(key)
                    if !groups.iter().any(|group| group.contains(key)) =>
                {
                    Some(LibraryReleaseEntry {
                        order: ReleaseOrderKey::release(&row.label, key.clone()),
                        entry: ReleasesListEntryVm::Release(row),
                    })
                }
                DestinationListRowTarget::Release(_)
                | DestinationListRowTarget::ArtistName(_)
                | DestinationListRowTarget::Publisher(_)
                | DestinationListRowTarget::IndexPublisher(_)
                | DestinationListRowTarget::PublicPlaylist(_) => None,
            })
            // ADR 0089 Decision 5: the scope decides which Library rows show.
            .filter(|entry| match &entry.entry {
                ReleasesListEntryVm::Release(row) => {
                    scope.holds(row.download_state.as_ref().map(|state| state.state))
                }
                ReleasesListEntryVm::SinglesGroup(_) => true,
            })
            .collect();
        entries.extend(groups.iter().map(|group| {
            let row = SinglesGroupRowVm::new(
                group,
                expanded.contains(&group.key()),
                release_row,
                |key| self.busy.index_release_download_phase(key),
                |key| failed_releases.contains(key) || self.busy.index_release_failed(key),
            );
            LibraryReleaseEntry {
                order: ReleaseOrderKey::group(&row.label, group.key()),
                entry: ReleasesListEntryVm::SinglesGroup(row),
            }
        }));
        match scope {
            ListScope::InLibrary => releases_everything::library_entries(entries),
            ListScope::All => releases_everything::everything_entries(
                entries,
                &hidden_keys,
                page,
                |key| self.busy.index_release_download_phase(key),
                |key| self.busy.index_release_failed(key),
                // The node direction of the Index rows (musicindex ADR 0053
                // R-LIST-8 item 4). The local reverse does not apply here.
                self.list_index_reversed(ListPageKey::Releases),
            ),
        }
    }

    /// The GUID of each artist feed with one or more Library singles (ADR
    /// 0084 packet 026). Page 1 of the Releases scope "Everything" reads
    /// the `MusicIndex` singles of each of these feeds.
    #[must_use]
    pub(crate) fn library_single_artist_feeds(&self) -> Vec<String> {
        library_single_artist_feeds(&self.snapshot.tree)
    }

    /// The status row of the Releases list (ADR 0084 packet 016 decision
    /// D8). The scope "Library" has none.
    #[must_use]
    pub(crate) fn releases_list_status(
        scope: ListScope,
        page: &IndexNameListPage<crate::api::Feed>,
    ) -> Option<IndexListStatusRowVm> {
        match scope {
            ListScope::InLibrary => None,
            ListScope::All => page.status_row(IndexNameList::Releases),
        }
    }

    /// The cache key of the Releases list in `scope` and `sort` (ADR 0084
    /// task 037, decision D2; ADR 0089 Decision 5). `page` is the release
    /// name page, and `expanded` is the set of open groups.
    #[must_use]
    pub(crate) fn releases_list_key(
        &self,
        scope: ListScope,
        sort: ListSort,
        page: &IndexNameListPage<crate::api::Feed>,
        recent: &RecentFeedsPageVm,
        expanded: &BTreeSet<SinglesGroupKey>,
    ) -> ReleasesListKey {
        ReleasesListKey {
            scope,
            sort,
            reversed: self
                .list_pages
                .get(ListPageKey::Releases)
                .reversed_in(ListPageKey::Releases, scope),
            index_reversed: scope == ListScope::All
                && self.list_index_reversed(ListPageKey::Releases),
            page: page.revision(),
            // The sort Newest reads the recent pager (ADR 0089 Decision 5).
            recent: (sort == ListSort::Newest).then(|| recent.revision()),
            singles: self.index_feed_singles.revision(),
            library: self.releases_revision(),
            expanded: expanded.clone(),
        }
    }

    /// The album of each release key of the tree (ADR 0084 task 037). One
    /// map serves a whole build.
    fn release_album_map(&self) -> BTreeMap<ReleaseKey, &AlbumNode> {
        let mut albums: BTreeMap<ReleaseKey, &AlbumNode> = BTreeMap::new();
        for album in self
            .snapshot
            .tree
            .artists
            .iter()
            .flat_map(|artist| artist.albums.iter())
        {
            if let Some(key) = album.release_key() {
                albums.entry(key).or_insert(album);
            }
        }
        albums
    }

    /// The state of the row `key` (ADR 0084 task 037).
    fn row_state_of(
        &self,
        albums: &BTreeMap<ReleaseKey, &AlbumNode>,
        key: &ReleaseKey,
    ) -> Option<ReleaseRowState> {
        self.release_row_state_in(key, albums.get(key).copied())
    }

    /// The `Normal` menu of a release row (ADR 0084 task 031).
    fn row_menu_of(
        &self,
        albums: &BTreeMap<ReleaseKey, &AlbumNode>,
        row: &DestinationListRowVm,
    ) -> Option<ReleaseRowMenuVm> {
        let DestinationListRowTarget::Release(key) = &row.open else {
            return None;
        };
        self.release_row_menu_in(
            &row.element_id,
            key,
            &row.label,
            row.release_kind?,
            false,
            albums.get(key).copied(),
        )
    }

    /// One build of the Releases list (ADR 0084 task 037, Design step 3):
    /// [`Self::releases_list`] and its status row, as flat items. Each
    /// release row holds its `Normal` menu, and the rows hold the state of
    /// each row key. Only [`ReleasesListCache::read`] calls this, through
    /// [`Self::cached_releases_rows`].
    #[must_use]
    pub(crate) fn releases_list_rows(
        &self,
        scope: ListScope,
        sort: ListSort,
        page: &IndexNameListPage<crate::api::Feed>,
        recent: &RecentFeedsPageVm,
        expanded: &BTreeSet<SinglesGroupKey>,
    ) -> ReleasesListRows {
        let reversed = self
            .list_pages
            .get(ListPageKey::Releases)
            .reversed_in(ListPageKey::Releases, scope);
        if sort == ListSort::Newest {
            // The node direction of the pager rows applies in the scope All
            // only (musicindex ADR 0053 R-LIST-8 item 4).
            let index_reversed = scope == ListScope::All
                && self
                    .list_pages
                    .get(ListPageKey::Releases)
                    .index_reversed(ListPageKey::Releases);
            return self.newest_releases_rows(scope, recent, reversed, index_reversed);
        }
        let mut entries = self.releases_list(scope, page, &self.index_feed_singles, expanded);
        // R-LIST-7 item 9: the whole list reverses. A group keeps its singles
        // after its own row, because they are part of the entry.
        if reversed {
            entries.reverse();
        }
        // One map of the tree albums for the whole build. A search of the
        // tree for each row costs the row count multiplied by the album
        // count (task 037 Recorded Facts).
        let albums = self.release_album_map();
        ReleasesListRows::new(
            entries,
            Self::releases_list_status(scope, page),
            |key| self.row_state_of(&albums, key),
            |row| self.row_menu_of(&albums, row),
        )
    }

    /// The rows of the Releases list in the sort Newest (ADR 0089 Decision
    /// 5, ADR 0086 Decisions 1, 2 and 5). The scope "In Library" holds the
    /// Library releases. The scope "All" also holds the recent pager rows.
    /// A pager row whose release the Library holds gives no row, so the
    /// Library row keeps its state. The rows come newest first, and the
    /// window groups come from [`NewReleasesLayout::for_list`].
    /// The Library releases of the sort Newest that the scope holds, in
    /// the order of the tree (ADR 0089 Decision 5). `seen` gets each key.
    fn newest_library_rows(
        &self,
        scope: ListScope,
        seen: &mut BTreeSet<ReleaseKey>,
    ) -> Vec<NewestRow> {
        let mut rows = Vec::new();
        for artist in &self.snapshot.tree.artists {
            for album in &artist.albums {
                let Some(key) = album.release_key() else {
                    continue;
                };
                if seen.contains(&key) {
                    continue;
                }
                let Some(row) = library_release_row(
                    artist,
                    album,
                    self.busy.release_download_phase(album),
                    self.album_failed(album),
                ) else {
                    continue;
                };
                if !scope.holds(row.download_state.as_ref().map(|state| state.state)) {
                    continue;
                }
                let display = library_album_display(artist, &row, album, &key);
                seen.insert(key);
                rows.push(NewestRow {
                    row,
                    display,
                    in_library: true,
                });
            }
        }
        rows
    }

    /// The loaded rows of the recent pager that the Library does not hold
    /// (ADR 0089 Decision 5). `seen` holds the Library keys, and gets each
    /// pager key that it adds.
    fn newest_pager_rows(
        &self,
        recent: &RecentFeedsPageVm,
        seen: &mut BTreeSet<ReleaseKey>,
    ) -> Vec<NewestRow> {
        let mut rows = Vec::new();
        for (_, display) in recent.loaded_rows() {
            let key = display.key.clone().unwrap_or_else(|| {
                // The row id of the pager is "index-feed:{guid}". The
                // key holds the GUID, because the page sends it to
                // `GET /v1/feeds/{guid}` (walk of 2026-11-06).
                let guid = display
                    .id
                    .strip_prefix(ContentListPageVm::INDEX_FEED_PREFIX);
                ReleaseKey::from_index_feed_guid(guid.unwrap_or(&display.id))
            });
            if !seen.insert(key.clone()) {
                continue;
            }
            let row = recent_release_row(
                &key,
                display,
                self.busy.index_release_download_phase(&key),
                self.busy.index_release_failed(&key),
            );
            let mut display = display.clone();
            display.id.clone_from(&row.element_id);
            display.key = Some(key);
            rows.push(NewestRow {
                row,
                display,
                in_library: false,
            });
        }
        rows
    }

    fn newest_releases_rows(
        &self,
        scope: ListScope,
        recent: &RecentFeedsPageVm,
        reversed: bool,
        index_reversed: bool,
    ) -> ReleasesListRows {
        let tree = &self.snapshot.tree;
        let albums = self.release_album_map();
        let mut seen: BTreeSet<ReleaseKey> = BTreeSet::new();
        let mut merged = self.newest_library_rows(scope, &mut seen);
        if scope == ListScope::All {
            merged.extend(self.newest_pager_rows(recent, &mut seen));
        }
        let has_more = scope == ListScope::All && recent.has_more();
        // The date of the last loaded pager row is the watermark of the
        // reversed list (musicindex ADR 0053 R-LIST-8 item 4).
        let last_row = recent.loaded_rows().last();
        let last_loaded = LastLoadedDate::of(
            last_row.is_some(),
            last_row.and_then(|(_, display)| display.newest_item_at),
        );
        let mut merged = releases_everything::newest_merge_order(
            merged,
            |item| item.display.newest_item_at,
            last_loaded,
            has_more,
            index_reversed,
        );
        let undated_ids: BTreeSet<String> = merged
            .iter()
            .filter(|item| item.display.newest_item_at.is_none())
            .map(|item| item.row.element_id.clone())
            .collect();
        if index_reversed {
            // The window logic reads the rows newest first, with the rows
            // that have no date last. The dated rows come oldest first here.
            let dated = merged.len() - undated_ids.len();
            merged[..dated].reverse();
        }

        let contents: Vec<ContentListRowDisplay> = merged
            .iter()
            .map(|item| {
                let mut content = ContentListRowDisplay::from_release_result(item.display.clone());
                if item.in_library {
                    content.mark_in_library();
                }
                content
            })
            .collect();
        let refs: Vec<&ContentListRowDisplay> = contents.iter().collect();
        let mut layout = NewReleasesLayout::for_list(&refs, tree, self.window_length, has_more);
        let source = WindowGroupSource::Releases(Rc::new(ReleasesWindowRows {
            rows: contents,
            closed: !has_more,
        }));
        layout.attach_source(&source);

        let mut rows_by_id: BTreeMap<String, DestinationListRowVm> = merged
            .into_iter()
            .map(|item| (item.row.element_id.clone(), item.row))
            .collect();
        let mut items: Vec<ReleasesListItemVm> = Vec::new();
        for item in layout.into_items() {
            match item {
                NewReleasesLayoutItem::Release { row_id } => {
                    let Some(mut row) = rows_by_id.remove(&row_id) else {
                        continue;
                    };
                    row.menu = self.row_menu_of(&albums, &row);
                    items.push(ReleasesListItemVm::Release(row));
                }
                NewReleasesLayoutItem::WindowGroup(tile) => {
                    items.push(ReleasesListItemVm::WindowGroup(tile));
                }
            }
        }
        let status = if scope == ListScope::All {
            recent_releases_status_row(recent)
        } else {
            None
        };
        // R-LIST-7 item 9: the whole list reverses. A window group is one
        // item, so it keeps its members.
        if reversed {
            items.reverse();
        }
        // The window logic reads the rows newest first, so the node reverse
        // reverses the finished items. A row with no date stays last in both
        // directions (musicindex ADR 0053 R-LIST-8 item 4).
        if index_reversed {
            items.reverse();
            let (dated, undated): (Vec<_>, Vec<_>) = items.into_iter().partition(|item| {
                !matches!(item, ReleasesListItemVm::Release(row)
                    if undated_ids.contains(row.element_id.as_str()))
            });
            items = dated;
            items.extend(undated);
        }
        // ADR 0086 Decision 3 and ADR 0089 packet 005 Part C: a window group
        // has one selection row, whose members are the group's releases.
        let selection_rows = newest_selection_rows(&items);
        ReleasesListRows::from_parts(items, selection_rows, status, |key| {
            self.row_state_of(&albums, key)
        })
    }

    /// The rows of the Releases list from `cache` (ADR 0084 task 037,
    /// Design step 5). The list builds again only when its key changes, so
    /// two reads in one frame give one build.
    #[must_use]
    pub(crate) fn cached_releases_rows(
        &self,
        cache: &mut ReleasesListCache,
        scope: ListScope,
        sort: ListSort,
        page: &IndexNameListPage<crate::api::Feed>,
        recent: &RecentFeedsPageVm,
        expanded: &BTreeSet<SinglesGroupKey>,
    ) -> Rc<ReleasesListRows> {
        cache.read(
            self.releases_list_key(scope, sort, page, recent, expanded),
            || self.releases_list_rows(scope, sort, page, recent, expanded),
        )
    }

    /// `item`, with the Decision 10 checkbox facts of `selection` applied
    /// (ADR 0084 task 037, Design step 10, Required correction items 1,
    /// 2, 4 and 5 of 2026-10-18). A singles group row's own checkbox
    /// reads checked, mixed, or clear, from each of its singles. A single
    /// of an open group gets its own checkbox and its own keyboard-focus
    /// fact, the same as a release row. `mode` decides whether a checkbox
    /// shows at all (ADR 0084 Decision 10 Amendment, 2026-10-19), and
    /// selection mode gives no row menu (task 031 decision D7).
    #[must_use]
    pub(crate) fn releases_item_with_selection(
        item: &ReleasesListItemVm,
        selection: &ListSelection<ReleaseKey, ReleasesRowId>,
        mode: SelectionMode,
        show_focus: bool,
    ) -> ReleasesListItemVm {
        let selecting = mode.is_selecting();
        let focused_row = selection.focused().filter(|_| show_focus);
        let with_selection = |mut row: DestinationListRowVm| {
            if let DestinationListRowTarget::Release(key) = &row.open {
                let focused = focused_row == Some(&ReleasesRowId::Release(key.clone()));
                row.selection = RowSelectionVm::for_row(
                    &row.label,
                    selection.is_selected(key),
                    focused,
                    selecting,
                );
            }
            if selecting {
                row.menu = None;
            }
            row
        };
        match item.clone() {
            ReleasesListItemVm::Release(row) => ReleasesListItemVm::Release(with_selection(row)),
            ReleasesListItemVm::Single(row) => ReleasesListItemVm::Single(with_selection(row)),
            ReleasesListItemVm::Group(mut group) => {
                let check_state = selection.row_check_state(&group.single_keys);
                let group_focused = focused_row == Some(&ReleasesRowId::Group(group.open.clone()));
                group.selection = RowSelectionVm::for_group_row(
                    &group.label,
                    check_state,
                    group_focused,
                    selecting,
                );
                ReleasesListItemVm::Group(group)
            }
            ReleasesListItemVm::WindowGroup(mut tile) => {
                // ADR 0086 Decision 3 and ADR 0089 packet 005 Part C: the
                // checkbox of a window group selects each member, the same
                // as the checkbox of a singles group row.
                let check_state = selection.row_check_state(&tile.member_keys);
                let focused = focused_row == Some(&ReleasesRowId::Window(tile.open_row_id.clone()));
                tile.selection =
                    RowSelectionVm::for_group_row(&tile.title, check_state, focused, selecting);
                ReleasesListItemVm::WindowGroup(tile)
            }
            status @ (ReleasesListItemVm::LeadingStatus(_)
            | ReleasesListItemVm::TrailingStatus(_)) => status,
        }
    }

    /// The release of `key`, when the tree still holds it.
    fn album_for_release_key(&self, key: &ReleaseKey) -> Option<&AlbumNode> {
        self.snapshot
            .tree
            .artists
            .iter()
            .flat_map(|artist| artist.albums.iter())
            .find(|album| album.release_key().as_ref() == Some(key))
    }

    /// The Library facts of the release `key`, for the detail column
    /// selection (ADR 0084 packet 018). `None` when the tree does not hold
    /// the release, or when the release has no Library feed id.
    #[must_use]
    pub(crate) fn library_release_facts(&self, key: &ReleaseKey) -> Option<LibraryReleaseFacts> {
        self.library_release_facts_of(self.album_for_release_key(key)?)
    }

    /// The Library facts of the tree release `album`. `None` when it has
    /// no Library feed id.
    fn library_release_facts_of(&self, album: &AlbumNode) -> Option<LibraryReleaseFacts> {
        Some(LibraryReleaseFacts {
            feed_id: album.feed_id?,
            downloaded: ReleaseDownloaded::of(album.tracks.iter().map(|track| track.is_in_library)),
            download_active: self.busy.release_downloading(album),
            removing: self.busy.removing(album),
        })
    }

    /// Tells if "Remove" can act on the release `key`: one or more tracks
    /// of the release are downloaded, and no download job of its key is
    /// queued or in flight (orchestrator correction of 2026-10-20). No
    /// removal of it runs (ADR 0084 task 031).
    #[must_use]
    fn release_is_removable(&self, key: &ReleaseKey) -> bool {
        self.library_release_facts(key)
            .is_some_and(LibraryReleaseFacts::removable)
    }

    /// The release that holds the Library track `track_id`, when the tree
    /// holds it.
    fn album_for_track_id(&self, track_id: i64) -> Option<&AlbumNode> {
        self.snapshot
            .tree
            .artists
            .iter()
            .flat_map(|artist| artist.albums.iter())
            .find(|album| album.tracks.iter().any(|track| track.id == track_id))
    }

    /// `true` while a download job of the release of the Library track
    /// `track_id` is queued or in flight. "Remove" of the track is then
    /// absent (orchestrator correction of 2026-10-20).
    #[must_use]
    pub(crate) fn track_release_download_active(&self, track_id: i64) -> bool {
        self.album_for_track_id(track_id)
            .is_some_and(|album| self.busy.release_downloading(album))
    }

    /// The Library track ids of each release with a queued or running
    /// download job (ADR 0084 packet 025). The playlist page reads this
    /// set one time for each render, not one tree search for each entry.
    #[must_use]
    pub(crate) fn release_download_active_track_ids(&self) -> BTreeSet<i64> {
        self.snapshot
            .tree
            .artists
            .iter()
            .flat_map(|artist| artist.albums.iter())
            .filter(|album| self.busy.release_downloading(album))
            .flat_map(|album| album.tracks.iter().map(|track| track.id))
            .collect()
    }

    /// The action bar of the Releases list selection (ADR 0084 Decision
    /// 10), or `None` outside [`SelectionMode::Selecting`] (Amendment,
    /// 2026-10-19). Each action has its own count (packet 018 R18-06,
    /// packet 016 decision D15):
    ///
    /// - A key that the tree does not hold is a `MusicIndex` release. It
    ///   counts in "Download" only.
    /// - A Library release counts in "Add to playlist". It also counts in
    ///   "Download" when [`LibraryReleaseFacts::downloadable`] is true, and
    ///   in "Remove" when [`LibraryReleaseFacts::removable`] is true.
    ///
    /// The bar reads the state of each selected key from `rows`, the
    /// cached rows of the list (ADR 0084 task 037). Only a key that no row
    /// of `rows` holds reads the tree.
    #[must_use]
    pub(crate) fn releases_selection_action_bar(
        &self,
        selection: &ListSelection<ReleaseKey, ReleasesRowId>,
        mode: SelectionMode,
        rows: &ReleasesListRows,
    ) -> Option<SelectionActionBarVm> {
        // ADR 0084 task 031: the release row menu and this bar count
        // through the one availability rule.
        let counts = ReleaseActionCounts::of(
            selection
                .selected_keys()
                .filter_map(|key| rows.row_state(key).or_else(|| self.release_row_state(key))),
        );
        SelectionActionBarVm::from_counts(
            mode,
            SelectionActionCounts {
                selected_count: selection.selected_count(),
                visible_count: rows
                    .selection_rows()
                    .iter()
                    .map(|row| row.members.len())
                    .sum(),
                item_noun: SelectionItem::Release,
                download_count: counts.download,
                add_count: counts.add_to_playlist,
                remove_count: counts.remove,
            },
        )
    }

    /// The state of the release `key` for its row actions (ADR 0084 task
    /// 031). A key that the tree does not hold is a `MusicIndex` release,
    /// with the job state of its key. `None` for a Library key that the
    /// tree no longer holds, and for a Library release with no feed id.
    #[must_use]
    pub(crate) fn release_row_state(&self, key: &ReleaseKey) -> Option<ReleaseRowState> {
        self.release_row_state_in(key, self.album_for_release_key(key))
    }

    /// [`Self::release_row_state`], with `album`, the tree release of
    /// `key` when the tree holds it.
    fn release_row_state_in(
        &self,
        key: &ReleaseKey,
        album: Option<&AlbumNode>,
    ) -> Option<ReleaseRowState> {
        match album {
            Some(album) => self
                .library_release_facts_of(album)
                .map(ReleaseRowState::Library),
            None => matches!(key, ReleaseKey::FeedGuid(_)).then(|| ReleaseRowState::Index {
                job_active: self.busy.index_release_downloading(key),
            }),
        }
    }

    /// The menu of one release row (ADR 0084 task 031): the Releases list
    /// row, the feed page row and the name page row use it. A Library
    /// release names its kind from the Library. `kind` is the kind of an
    /// Index release. `None` in selection mode and for a row with no
    /// available action.
    #[must_use]
    pub(crate) fn release_row_menu(
        &self,
        row_id: &str,
        key: &ReleaseKey,
        title: &str,
        kind: ReleaseKind,
        selecting: bool,
    ) -> Option<ReleaseRowMenuVm> {
        self.release_row_menu_in(
            row_id,
            key,
            title,
            kind,
            selecting,
            self.album_for_release_key(key),
        )
    }

    /// [`Self::release_row_menu`], with `album`, the tree release of `key`
    /// when the tree holds it.
    fn release_row_menu_in(
        &self,
        row_id: &str,
        key: &ReleaseKey,
        title: &str,
        kind: ReleaseKind,
        selecting: bool,
        album: Option<&AlbumNode>,
    ) -> Option<ReleaseRowMenuVm> {
        let state = self.release_row_state_in(key, album)?;
        let kind = album.map_or(kind, AlbumNode::release_kind);
        release_row_menu(&ReleaseRowActionFacts {
            row_id,
            key,
            title,
            kind,
            state,
            selecting,
        })
    }

    /// The plan of "Download" of the Releases selection (ADR 0084 packet
    /// 016 Required Change 15). A Library release that is not fully
    /// downloaded gives its feed id. A key that the tree does not hold
    /// gives a `MusicIndex` release, with the title of its loaded row. The
    /// title of a `MusicIndex` single of a group comes from `fills` when no
    /// loaded page holds it (packet 026).
    #[must_use]
    pub(crate) fn releases_download_plan(
        &self,
        selection: &ListSelection<ReleaseKey, ReleasesRowId>,
        page: &IndexNameListPage<crate::api::Feed>,
        fills: &IndexFeedSingles,
    ) -> ReleasesDownloadPlan {
        let mut library_feed_ids = self.releases_downloadable_feed_ids(selection);
        let mut seen_feed_ids = BTreeSet::new();
        library_feed_ids.retain(|feed_id| seen_feed_ids.insert(*feed_id));
        let index_releases = selection
            .selected_keys()
            .filter(|key| self.album_for_release_key(key).is_none())
            // ADR 0084 task 031: the bar count leaves out an Index release
            // with a job, so the plan leaves it out too.
            .filter(|key| !self.busy.index_release_downloading(key))
            .filter_map(|key| match key {
                ReleaseKey::FeedGuid(feed_guid) => Some(feed_guid),
                ReleaseKey::LibraryFeed(_) => None,
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .map(|feed_guid| {
                (
                    feed_guid.clone(),
                    loaded_index_release_title(page, fills, feed_guid),
                )
            })
            .collect();
        ReleasesDownloadPlan {
            library_feed_ids,
            index_releases,
        }
    }

    /// The Library feed id of each selected release, for "Add to
    /// playlist" (ADR 0084 Decision 10), which adds every selected
    /// release whatever its download state. Skips a key the tree no
    /// longer holds.
    #[must_use]
    pub(crate) fn releases_selected_feed_ids(
        &self,
        selection: &ListSelection<ReleaseKey, ReleasesRowId>,
    ) -> Vec<i64> {
        selection
            .selected_keys()
            .filter_map(|key| {
                self.album_for_release_key(key)
                    .and_then(|album| album.feed_id)
            })
            .collect()
    }

    /// The feed id and the release name of each selected release with one
    /// or more downloaded tracks, for "Remove…" (ADR 0084 Decision 10:
    /// "Remove" removes only an item that is in the Library). A release
    /// with a queued or running download or a removal is not in the list.
    #[must_use]
    pub(crate) fn releases_removable_feed_ids(
        &self,
        selection: &ListSelection<ReleaseKey, ReleasesRowId>,
    ) -> Vec<(i64, String)> {
        selection
            .selected_keys()
            .filter(|key| self.release_is_removable(key))
            .filter_map(|key| {
                let album = self.album_for_release_key(key)?;
                Some((album.feed_id?, album.name.clone()))
            })
            .collect()
    }

    /// The feed id of each selected Library release that "Download" can
    /// act on, newest first, for "Download n releases" (ADR 0084 Decision
    /// 10). The rule is [`LibraryReleaseFacts::downloadable`], the rule of
    /// the bar count (ADR 0084 task 031). Thus a release with a job or a
    /// removal is not in the list.
    #[must_use]
    pub(crate) fn releases_downloadable_feed_ids(
        &self,
        selection: &ListSelection<ReleaseKey, ReleasesRowId>,
    ) -> Vec<i64> {
        let mut dated: Vec<(Option<i64>, i64)> = selection
            .selected_keys()
            .filter(|key| {
                self.library_release_facts(key)
                    .is_some_and(LibraryReleaseFacts::downloadable)
            })
            .filter_map(|key| {
                let album = self.album_for_release_key(key)?;
                let feed_id = album.feed_id?;
                let newest = album.tracks.iter().filter_map(|track| track.pub_date).max();
                Some((newest, feed_id))
            })
            .collect();
        // Newest first; a release with no dated track sorts last.
        dated.sort_by(|left, right| match (left.0, right.0) {
            (Some(left), Some(right)) => right.cmp(&left),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        });
        dated.into_iter().map(|(_, feed_id)| feed_id).collect()
    }

    /// [`ContentListPageVm::visible_rows`], with the Decision 10
    /// checkbox facts of `selection` applied to each Library track row.
    /// A row with no track key, for example an Index row, keeps
    /// [`RowSelectionVm::none`]. `mode` decides whether a checkbox shows
    /// at all (Amendment, 2026-10-19).
    #[must_use]
    pub(crate) fn content_list_rows_with_selection(
        &self,
        selection: &ListSelection<TrackKey>,
        mode: SelectionMode,
        show_focus: bool,
    ) -> Vec<ContentListRowDisplay> {
        let selecting = mode.is_selecting();
        // The checked Library tracks that a Tracks list row can drag, in
        // list order (ADR 0084 task 031). A Inbox row starts no
        // drag (ADR 0083 task 008, decision D4).
        let checked_track_ids: Vec<i64> = if selecting {
            self.content_list_page
                .visible_rows()
                .into_iter()
                .filter(|row| {
                    self.content_list_track_row_key(&row.id)
                        .is_some_and(|key| selection.is_selected(&key))
                })
                .filter_map(content_list_row_drag)
                .flat_map(|drag| drag.track_ids)
                .collect()
        } else {
            Vec::new()
        };
        self.content_list_page
            .visible_rows()
            .into_iter()
            .cloned()
            .map(|mut row| {
                if let Some(key) = self.content_list_track_row_key(&row.id) {
                    let focused = selection.focused().filter(|_| show_focus) == Some(&key);
                    row.selection = RowSelectionVm::for_row(
                        row.title(),
                        selection.is_selected(&key),
                        focused,
                        selecting,
                    );
                    // ADR 0083 task 007, decision D12: selection mode shows
                    // no menu and no fix button.
                    if !selecting {
                        row.menu = self.content_list_row_menu(&row);
                        row.drag = content_list_row_drag(&row);
                    } else if content_list_row_drag(&row).is_some() {
                        // ADR 0101 Decision 6, amended 2026-10-21: a checked
                        // row carries each checked track, in list order.
                        row.drag =
                            TrackDragVm::selection(selection.is_selected(&key), &checked_track_ids);
                    }
                }
                if selecting {
                    row.menu = None;
                    row.fix = None;
                }
                row
            })
            .collect()
    }

    /// The menu of a Library track row of the Tracks or Inbox
    /// list (ADR 0083 task 007, decisions D9 and D10). The work of the row
    /// comes from [`BusyItems`]. A row whose track is not in the tree gets
    /// no menu.
    fn content_list_row_menu(&self, row: &ContentListRowDisplay) -> Option<TrackRowMenuVm> {
        let track_id: i64 = row.id.parse().ok()?;
        let album = self.album_for_track_id(track_id)?;
        let track = album.tracks.iter().find(|track| track.id == track_id)?;
        let work = self.busy.track_row_work(album, track);
        content_list_track_menu(&row.id, row.title(), track, work, row.readiness_state)
    }

    /// The work in progress on each Library track that has work, by track
    /// id (ADR 0083 task 007). The playlist page reads it one time for each
    /// render. A track that is absent has no work.
    #[must_use]
    pub(crate) fn library_track_works(&self) -> BTreeMap<i64, TrackRowWork> {
        self.snapshot
            .tree
            .artists
            .iter()
            .flat_map(|artist| artist.albums.iter())
            .flat_map(|album| {
                album
                    .tracks
                    .iter()
                    .map(move |track| (track.id, self.busy.track_row_work(album, track)))
            })
            .filter(|(_, work)| *work != TrackRowWork::Idle)
            .collect()
    }

    /// The track key of the Library track `track_id`, when the tree holds
    /// it. "Inspect sources" of a list row opens this track page.
    #[must_use]
    pub(crate) fn library_track_key(&self, track_id: i64) -> Option<TrackKey> {
        self.album_for_track_id(track_id)?
            .tracks
            .iter()
            .find(|track| track.id == track_id)
            .map(TrackRow::track_key)
    }

    /// The action bar of the Tracks or Inbox list selection
    /// (ADR 0084 Decision 10), or `None` outside [`SelectionMode::Selecting`]
    /// (Amendment, 2026-10-19). Only a Library track row resolves a track
    /// key (`content_list_track_row_key`), so a selected track is always
    /// already in the Library, and "Download" is always absent. "Remove"
    /// counts only the tracks with no queued or running download of their
    /// release.
    #[must_use]
    pub(crate) fn content_list_selection_action_bar(
        &self,
        selection: &ListSelection<TrackKey>,
        mode: SelectionMode,
        visible_count: usize,
    ) -> Option<SelectionActionBarVm> {
        SelectionActionBarVm::new(
            mode,
            SelectionActionBarInput {
                selected_count: selection.selected_count(),
                visible_count,
                item_noun: SelectionItem::Track,
                not_in_library_count: 0,
                in_library_count: self.content_list_removable_tracks(selection).len(),
            },
        )
    }

    /// The selected tracks of [`Self::content_list_selected_tracks`] that
    /// "Remove…" can act on: each track with no queued or running download
    /// of its release (orchestrator correction of 2026-10-20).
    #[must_use]
    pub(crate) fn content_list_removable_tracks(
        &self,
        selection: &ListSelection<TrackKey>,
    ) -> Vec<(i64, String)> {
        self.content_list_selected_tracks(selection)
            .into_iter()
            .filter(|(track_id, _)| !self.track_release_download_active(*track_id))
            .collect()
    }

    /// The Library track id and the title of each selected row, in their
    /// visible sequence, for "Add to playlist" and "Remove…" (ADR 0084
    /// Decision 10).
    #[must_use]
    pub(crate) fn content_list_selected_tracks(
        &self,
        selection: &ListSelection<TrackKey>,
    ) -> Vec<(i64, String)> {
        self.content_list_page
            .visible_rows()
            .into_iter()
            .filter_map(|row| {
                let key = self.content_list_track_row_key(&row.id)?;
                if !selection.is_selected(&key) {
                    return None;
                }
                let track_id = row.id.parse::<i64>().ok()?;
                Some((track_id, row.title().to_owned()))
            })
            .collect()
    }

    /// The name links of a release page with the link to the singles
    /// group of the release, when its `key` is in one (ADR 0084 Decision
    /// 6). The link is not scoped: a group with `MusicIndex` singles gives
    /// its full count (packet 026 decision D14).
    #[must_use]
    pub(crate) fn release_page_name_links(
        &self,
        base: Vec<AlbumNameLinkVm>,
        key: Option<&ReleaseKey>,
    ) -> Vec<AlbumNameLinkVm> {
        release_page_name_links(
            base,
            &singles_groups_everything(&self.snapshot.tree, &self.index_feed_singles),
            key,
        )
    }

    /// The page of a singles group, from the current tree and the loaded
    /// `MusicIndex` singles (ADR 0084 Decision 6, packet 026 decision
    /// D12). A download or a removal in progress makes the main action not
    /// available.
    #[must_use]
    pub(crate) fn singles_group_page(&self, key: &SinglesGroupKey) -> SinglesGroupPageVm {
        let (sort, reversed) = self.group_list_order(ListPageKey::SinglesGroup);
        SinglesGroupPageVm::from_tree(
            &self.snapshot.tree,
            &self.index_feed_singles,
            key,
            &self.busy,
        )
        .ordered(sort, reversed)
    }

    /// The sort and the reversed state of a group page list (ADR 0090
    /// Decision 2, musicindex ADR 0053 R-LIST-9). `key` is
    /// `ListPageKey::SinglesGroup` or `ListPageKey::WindowGroup`.
    fn group_list_order(&self, key: ListPageKey) -> (ListSort, bool) {
        let state = self.list_pages.get(key);
        (
            state.sort.unwrap_or(ListSort::Newest),
            state.reversed_in(key, ListScope::All),
        )
    }

    /// Rows of the Artists destination list (ADR 0084 Decision 2, ADR 0085
    /// Decisions 2 and 6). It reuses the already-loaded tree: no new
    /// query.
    ///
    /// An album counts in the row of each of its artist pages (ADR 0126 Decision 11.6).
    /// An album with no artist page has a name identity.
    /// Inferred rows show their level (ADR 0126 Decision 11.8).
    ///
    /// [`Self::name_level_members_by_key`] gives the members of each name,
    /// and [`Self::name_feed_matches`] gives its match. A name that matches
    /// exactly one feed has no row: its releases count in the row of that
    /// feed (ADR 0084 Decision 7, amendment of 2026-10-20).
    ///
    /// The rows come in three groups (musicindex ADR 0057 R-ARTIST-1), each
    /// in the order of the Stophammer sort key, in each scope (ADR 0084
    /// packet 016 decision D6). In the scope "All", `pages` adds the
    /// `MusicIndex` rows of each group. [`Self::artists_sections`] gives the
    /// groups, and this method gives their rows in one sequence.
    #[must_use]
    pub(crate) fn artists_list(
        &self,
        scope: ListScope,
        pages: &ArtistGroupPages,
    ) -> Vec<DestinationListRowVm> {
        self.artists_sections(scope, pages)
            .into_iter()
            .flat_map(|section| section.rows)
            .collect()
    }

    /// The groups of the Artists list: the stated artists, the inferred
    /// artists and the artist names with no feed, in this sequence
    /// (musicindex ADR 0057 R-ARTIST-1). The sort and the letter apply in
    /// each group, and a group with no row is absent.
    #[must_use]
    pub(crate) fn artists_sections(
        &self,
        scope: ListScope,
        pages: &ArtistGroupPages,
    ) -> Vec<ArtistSection> {
        let matches = self.name_feed_matches();
        let mut feed_members: BTreeMap<String, Vec<&AlbumNode>> = BTreeMap::new();
        for artist in &self.snapshot.tree.artists {
            for album in &artist.albums {
                for identity in album.artist_identities(&artist.name) {
                    if let ArtistIdentity::Publisher(feed_guid) = identity {
                        feed_members.entry(feed_guid).or_default().push(album);
                    }
                }
            }
        }

        let mut matched_names: BTreeMap<String, MatchedNames> = BTreeMap::new();
        let mut rows: Vec<LibraryArtistRow> = Vec::new();
        for (key, members) in self.name_level_members_by_key() {
            match matches.get(&key) {
                NameFeedMatch::MatchedFeed(feed_guid) => {
                    let names = matched_names.entry(feed_guid).or_default();
                    names.count += members.len();
                    names.newest_at = names
                        .newest_at
                        .max(members.iter().filter_map(|member| member.newest_date).max());
                }
                NameFeedMatch::Ambiguous | NameFeedMatch::NoFeed => {
                    rows.push(artist_name_row(&key, &members, scope));
                }
            }
        }

        let feed_images = self.snapshot.tree.feed_images();
        rows.extend(feed_members.into_iter().map(|(feed_guid, members)| {
            let names = matched_names.get(&feed_guid).copied().unwrap_or_default();
            artist_feed_row(feed_guid, &members, names, &feed_images, scope)
        }));
        let state = self.list_pages.get(ListPageKey::Artists);
        // Musicindex ADR 0053 R-LIST-9 item 1: a stored Newest that the scope
        // cannot give reads as A to Z.
        let newest = state.effective_sort(ListPageKey::Artists, scope) == Some(ListSort::Newest);
        // R-LIST-7 item 9: the whole local list reverses. The node direction
        // of the Index rows is its own (musicindex ADR 0053 R-LIST-8 item 4).
        artist_sections(&ArtistSectionsInput {
            scope,
            newest,
            local_reversed: state.reversed_in(ListPageKey::Artists, scope),
            index_reversed: self.list_index_reversed(ListPageKey::Artists),
            library: rows,
            pages,
            matches: &matches,
        })
    }

    /// The Library releases of each name level identity, by name key (ADR
    /// 0084 Decision 7). This is the one grouping of the name level: the
    /// Artists rows, the name level page and the feed page section
    /// "Matched by name" all read it. It reads the tree at each call, so a
    /// download or a removal changes each of them in place.
    #[must_use]
    pub(crate) fn name_level_members_by_key(
        &self,
    ) -> BTreeMap<String, Vec<NameLevelLibraryRelease>> {
        let mut by_key: BTreeMap<String, Vec<NameLevelLibraryRelease>> = BTreeMap::new();
        for artist in &self.snapshot.tree.artists {
            for album in &artist.albums {
                if let Some(ArtistIdentity::Name(key)) = album.group_identity(&artist.name) {
                    by_key
                        .entry(key)
                        .or_default()
                        .push(name_level_library_release(&artist.name, album));
                }
            }
        }
        by_key
    }

    /// The Library releases of the name `key` (ADR 0084 Decision 7). The
    /// count of this list is the count of the Artists name row and the "In
    /// Library" fact of the name level page.
    #[must_use]
    pub(crate) fn name_level_members(&self, key: &str) -> Vec<NameLevelLibraryRelease> {
        self.name_level_members_by_key()
            .remove(key)
            .unwrap_or_default()
    }

    /// The match of each name key to the artist feeds of the Library (ADR
    /// 0084 Decision 7, packet 017 decision D14). It reads `self.snapshot
    /// .tree` through [`tree_name_feed_matches`], the one function that
    /// builds this match from a Library tree. The Releases list singles
    /// groups read that same function (ADR 0084 Decision 6, amended
    /// 2026-10-22, packet 032), so a name never matches a feed one way on
    /// the Artists list and another way on the group page.
    #[must_use]
    pub(crate) fn name_feed_matches(&self) -> NameFeedMatches {
        tree_name_feed_matches(&self.snapshot.tree)
    }

    /// The Library facts of the search rows for one render (ADR 0084
    /// packet 010). It reads the artist feeds of the tree one time.
    #[must_use]
    pub(crate) fn search_lookup(&self) -> LibrarySearchLookup<'_> {
        let artist_feeds = self
            .snapshot
            .tree
            .artists
            .iter()
            .flat_map(|artist| {
                artist
                    .albums
                    .iter()
                    .flat_map(move |album| album.artist_identities(&artist.name))
            })
            .filter_map(|identity| match identity {
                ArtistIdentity::Publisher(feed_guid) => Some(feed_guid),
                ArtistIdentity::Name(_) => None,
            })
            .collect();
        let named_feeds = self
            .snapshot
            .tree
            .artists
            .iter()
            .flat_map(|artist| &artist.albums)
            .flat_map(|album| &album.named_feeds)
            .map(|named| named.feed_guid.clone())
            .collect();
        LibrarySearchLookup {
            vm: self,
            artist_feeds,
            named_feeds,
            window_facts: OnceCell::new(),
            name_matches: OnceCell::new(),
        }
    }

    /// The name keys that match exactly the feed `feed_guid`, in key
    /// order (ADR 0084 Decision 7, "Matched by name"). The label of each
    /// key follows the label rule of its Library releases.
    #[must_use]
    pub(crate) fn matched_name_keys(&self, feed_guid: &str) -> Vec<ArtistNameKey> {
        let keys = self.name_feed_matches().matched_keys(feed_guid);
        if keys.is_empty() {
            return Vec::new();
        }
        let members = self.name_level_members_by_key();
        keys.into_iter()
            .map(|key| {
                let label = members
                    .get(&key)
                    .and_then(|releases| {
                        name_label(releases.iter().map(|release| release.artist_text.as_str()))
                    })
                    .unwrap_or_else(|| key.clone());
                ArtistNameKey::new(key, label)
            })
            .collect()
    }

    /// The feed GUID of each Library release whose identity is not one of
    /// the names `keys` (ADR 0085 Decision 6, packet 017 decision D9). A
    /// `MusicIndex` row of such a release is absent from a name level list.
    #[must_use]
    pub(crate) fn other_identity_feed_guids(&self, keys: &[ArtistNameKey]) -> BTreeSet<String> {
        let mut guids = BTreeSet::new();
        for artist in &self.snapshot.tree.artists {
            for album in &artist.albums {
                let is_member = matches!(
                    album.group_identity(&artist.name),
                    Some(ArtistIdentity::Name(key)) if keys.iter().any(|name| name.key == key)
                );
                if let (false, Some(feed_guid)) = (is_member, &album.feed_guid) {
                    guids.insert(feed_guid.clone());
                }
            }
        }
        guids
    }

    /// The sidebar of the Library's counts (ADR 0089 Decision 1). The
    /// counts come from the state that the Library already holds, so the
    /// render path runs no query.
    #[must_use]
    pub(crate) fn sidebar(
        &self,
        selected: Option<SidebarDestination>,
        tag_update: Option<&TagUpdateSnapshot>,
        has_tag_report: bool,
    ) -> SidebarVm {
        SidebarVm::new(
            SidebarCounts {
                inbox: self.inbox_page(tag_update, None).item_count() + usize::from(has_tag_report),
                playlists: self.snapshot.playlists.len(),
            },
            selected,
        )
    }

    #[must_use]
    pub(crate) fn display_description_text(description: Option<&str>) -> Option<&str> {
        display_description_text(description)
    }

    #[must_use]
    pub(crate) fn album_description_state(
        &self,
        feed_id: i64,
        description: Option<&str>,
    ) -> DescriptionState {
        self.album_description_states
            .get(&feed_id)
            .copied()
            .unwrap_or_else(|| DescriptionState::project(description_line_count(description)))
    }

    #[must_use]
    pub(crate) fn track_description_state(
        &self,
        track_id: i64,
        description: Option<&str>,
    ) -> DescriptionState {
        self.track_description_states
            .get(&track_id)
            .copied()
            .unwrap_or_else(|| DescriptionState::project(description_line_count(description)))
    }

    pub(crate) fn set_track_description_state(&mut self, track_id: i64, state: DescriptionState) {
        self.track_description_states.insert(track_id, state);
    }

    pub(crate) fn toggle_album_description(&mut self, feed_id: i64, description: Option<&str>) {
        let current = self.album_description_state(feed_id, description);
        self.album_description_states
            .insert(feed_id, current.toggle());
    }

    #[must_use]
    pub(crate) fn chrome_display() -> LibraryChromeDisplay {
        LibraryChromeDisplay::new()
    }

    #[must_use]
    pub(crate) fn deferred_panel_error_message(error: impl std::fmt::Display) -> String {
        message(
            "library-operation-error",
            &[("error", error.to_string().into())],
        )
    }

    #[must_use]
    pub(crate) const fn album_thumb_display() -> AlbumThumbDisplay {
        AlbumThumbDisplay {
            fallback_icon: "\u{1F3B5}",
        }
    }

    #[must_use]
    pub(crate) fn status_snapshot(&self) -> LibraryStatusSnapshot {
        self.status.clone()
    }

    #[must_use]
    pub(crate) fn feed_update_display(&self) -> FeedUpdateDisplay {
        let state = &self.snapshot.feed_update_state;
        let has_stale = !state.stale.is_empty();
        let disabled = state.phase != FeedUpdatePhase::Idle;
        let action = if has_stale {
            FeedUpdateActionDisplay {
                kind: FeedUpdateActionKind::ApplyUpdates,
                button_id: "apply-feed-updates",
                label: message(
                    "library-feed-update-apply",
                    &[("count", state.stale.len().into())],
                ),
                disabled,
            }
        } else {
            FeedUpdateActionDisplay {
                kind: FeedUpdateActionKind::CheckAllFeeds,
                button_id: "check-all-feeds",
                label: if state.phase == FeedUpdatePhase::Checking {
                    label("library-feed-update-checking").into()
                } else {
                    label("library-feed-update-check-all").into()
                },
                disabled,
            }
        };
        FeedUpdateDisplay {
            state_label: has_stale.then(|| label("library-feed-update-available")),
            status_message: state.status_message.clone(),
            action,
        }
    }

    pub(crate) fn replace_playlist_tracks(&mut self, tracks: Vec<TrackRow>) {
        self.snapshot.playlist_tracks = tracks;
    }

    pub(crate) fn fail_playlist_create(&mut self, error: impl std::fmt::Display) {
        self.status = LibraryStatusSnapshot::new(
            message(
                "library-playlist-create-error",
                &[("error", format!("{error:#}").into())],
            ),
            false,
        );
    }

    pub(crate) fn fail_playlist_rename(&mut self, error: impl std::fmt::Display) {
        self.status = LibraryStatusSnapshot::new(
            message(
                "library-playlist-rename-error",
                &[("error", format!("{error:#}").into())],
            ),
            false,
        );
    }

    pub(crate) fn fail_playlist_delete(&mut self, error: impl std::fmt::Display) {
        self.status = LibraryStatusSnapshot::new(
            message(
                "library-playlist-delete-error",
                &[("error", format!("{error:#}").into())],
            ),
            false,
        );
    }

    pub(crate) fn fail_playlist_track_remove(&mut self, error: impl std::fmt::Display) {
        self.status = LibraryStatusSnapshot::new(
            message(
                "library-playlist-track-remove-error",
                &[("error", format!("{error:#}").into())],
            ),
            false,
        );
    }

    /// The move of a playlist in the curator order did not write.
    pub(crate) fn fail_playlist_move(&mut self, error: impl std::fmt::Display) {
        self.status = LibraryStatusSnapshot::new(
            message(
                "library-playlist-move-error",
                &[("error", format!("{error:#}").into())],
            ),
            false,
        );
    }

    pub(crate) fn fail_playlist_track_reorder(&mut self, error: impl std::fmt::Display) {
        self.status = LibraryStatusSnapshot::new(
            message(
                "library-playlist-track-reorder-error",
                &[("error", format!("{error:#}").into())],
            ),
            false,
        );
    }

    /// ADR 0076 Decision 2: the RSS check command did not start a check.
    pub(crate) fn fail_playlist_rss_check(&mut self, error: impl std::fmt::Display) {
        self.status = LibraryStatusSnapshot::new(
            message(
                "library-playlist-rss-check-error",
                &[("error", format!("{error:#}").into())],
            ),
            false,
        );
    }

    #[must_use]
    pub(crate) fn confirm_library_removal(
        &mut self,
        plan: LibraryRemovalPlan,
        confirmation: RemovalConfirmation,
    ) -> bool {
        self.library_removal.confirm_or_defer(plan, confirmation)
    }

    #[must_use]
    pub(crate) fn pending_library_removal_confirmation(
        &self,
    ) -> Option<LibraryRemovalConfirmationDisplay> {
        self.library_removal.pending_display()
    }

    pub(crate) fn cancel_pending_library_removal(&mut self) {
        self.library_removal.cancel();
    }

    pub(crate) fn take_pending_library_removal(&mut self) -> Option<LibraryRemovalTarget> {
        self.library_removal.take_pending_target()
    }

    pub(crate) fn fail_album_tracks_load(&mut self, error: impl std::fmt::Display) {
        self.status = LibraryStatusSnapshot::new(
            message(
                "library-album-tracks-error",
                &[("error", format!("{error:#}").into())],
            ),
            false,
        );
    }

    pub(crate) fn set_album_has_no_tracks(&mut self) {
        self.status = LibraryStatusSnapshot::new(label("library-album-empty-status"), false);
    }

    #[must_use]
    pub(crate) fn begin_playlist_append(
        &mut self,
        playlist_id: i64,
        track_ids: Vec<i64>,
    ) -> Option<PlaylistAppendIntent> {
        if track_ids.is_empty() {
            return None;
        }
        let playlist_name = self
            .playlist_by_id(playlist_id)
            .map(|playlist| playlist.name)
            .unwrap_or_default();
        self.status = LibraryStatusSnapshot::new(
            message(
                "library-playlist-append-progress",
                &[("count", track_ids.len().into())],
            ),
            false,
        );
        Some(PlaylistAppendIntent {
            playlist_id,
            track_ids,
            playlist_name,
        })
    }

    pub(crate) fn finish_playlist_append(
        &mut self,
        intent: &PlaylistAppendIntent,
        outcome: PlaylistAppendOutcome,
    ) {
        self.status = LibraryStatusSnapshot::new(
            message(
                "library-playlist-append-result",
                &[
                    ("added", outcome.appended.into()),
                    ("total", intent.total_tracks().into()),
                    ("name", intent.playlist_name().into()),
                    ("downloaded", outcome.downloaded.into()),
                    ("failed", outcome.failed.into()),
                ],
            ),
            false,
        );
    }

    pub(crate) fn fail_playlist_append(&mut self, error: impl std::fmt::Display) {
        self.status = LibraryStatusSnapshot::new(
            message(
                "library-playlist-append-error",
                &[("error", format!("{error:#}").into())],
            ),
            false,
        );
    }

    /// Only this type's own tests read the selection back; the live screen
    /// uses the playlist selection helpers below instead.
    #[must_use]
    #[cfg(test)]
    pub(crate) fn selected_playlist_id(&self) -> Option<i64> {
        self.selected_playlist_id
    }

    #[must_use]
    pub(crate) fn hovered_thumb_url(&self) -> Option<&str> {
        self.hovered_thumb_url.as_deref()
    }

    pub(crate) fn set_hovered_thumb_url(&mut self, url: Option<String>) -> bool {
        if self.hovered_thumb_url == url {
            return false;
        }
        self.hovered_thumb_url = url;
        true
    }

    /// The downloads and the removals that are in progress (ADR 0084
    /// Decision 10).
    #[must_use]
    pub(crate) fn busy_items(&self) -> &BusyItems {
        &self.busy
    }

    /// Replaces the download part of the busy state with the queue state
    /// (ADR 0084 Decision 10, packet 022).
    pub(crate) fn set_download_activity(&mut self, activity: DownloadActivity) {
        if self.busy.downloads != activity {
            self.busy.downloads = activity;
            self.releases_revision.bump();
        }
    }

    /// Marks the Library feed `feed_id` as being removed.
    pub(crate) fn begin_feed_removal(&mut self, feed_id: i64) {
        self.busy.removing_feeds.insert(feed_id);
        self.releases_revision.bump();
        self.library_removal.cancel();
        self.status = LibraryStatusSnapshot::new(label("library-feed-removing"), false);
    }

    /// Clears the removal mark of the Library feed `feed_id`.
    pub(crate) fn finish_feed_removal(&mut self, feed_id: i64) {
        self.busy.removing_feeds.remove(&feed_id);
        self.releases_revision.bump();
    }

    /// Sets a report text in the status line.
    pub(crate) fn set_status(&mut self, text: impl Into<String>) {
        let text = text.into();
        let is_error = text.starts_with("Error:");
        self.status = LibraryStatusSnapshot::new(text, is_error);
    }

    pub(crate) fn finish_track_subscribe(&mut self, outcome: TrackSubscribeOutcome) {
        self.status = LibraryStatusSnapshot::new(
            match outcome.format_warning {
                Some(warning) => message(
                    "library-download-track-path-warning",
                    &[
                        ("path", outcome.path_label.into()),
                        ("warning", warning.into()),
                    ],
                ),
                None => message(
                    "library-download-track-path",
                    &[("path", outcome.path_label.into())],
                ),
            },
            false,
        );
    }

    /// Only this type's own tests read status text back directly; the
    /// screen renders status through the typed report views instead.
    #[must_use]
    #[cfg(test)]
    pub(crate) fn status(&self) -> &str {
        &self.status.text
    }

    pub(crate) fn set_error_status(&mut self, error: impl std::fmt::Display) {
        self.library_loading = false;
        self.library_removal.cancel();
        self.status = LibraryStatusSnapshot::new(
            message(
                "library-operation-error",
                &[("error", format!("{error:#}").into())],
            ),
            true,
        );
    }

    #[cfg(test)]
    pub(crate) fn retained_observation_evidence_counts(&self) -> (usize, usize) {
        (
            self.observation_receipts.len(),
            self.observation_failures.len(),
        )
    }

    /// ADR 0075 retains all failed generations independently from track navigation.
    pub(crate) fn retain_observation_failure(
        &mut self,
        error: &crate::application::errors::command::CommandError,
    ) {
        self.status = LibraryStatusSnapshot::new(
            message(
                "library-operation-error",
                &[("error", error.to_string().into())],
            ),
            true,
        );
        self.retain_query_evidence(error);
    }

    /// ADR 0075 retains receipts without changing presentation or operation state.
    pub(crate) fn retain_observation_receipts(
        &mut self,
        receipts: &[crate::provider_observation::ObservationReceipt],
    ) {
        self.observation_receipts.extend(
            receipts
                .iter()
                .map(|receipt| (receipt.generation, receipt.clone())),
        );
    }

    /// ADR 0075 keeps ordinary query evidence separate from error presentation.
    pub(crate) fn retain_query_evidence(
        &mut self,
        error: &crate::application::errors::command::CommandError,
    ) {
        if let crate::application::errors::command::CommandError::ObservedQueryFailure(failure) =
            error
        {
            self.retain_observation_receipts(failure.receipts());
        }
        if let crate::application::errors::command::CommandError::ObservedCommandFailure(failure) =
            error
        {
            self.retain_observation_receipts(failure.receipts());
        }
        if let crate::application::errors::command::CommandError::ObservationWriteFailure(failure) =
            error
        {
            self.retain_observation_receipts(&failure.receipts);
            if let Some(capsule) = &failure.write_failure {
                self.observation_failures
                    .insert(capsule.token.generation(), std::sync::Arc::clone(capsule));
            }
        }
    }

    pub(crate) fn select_library_item(&mut self, id: i64) {
        self.selected_id = Some(id);
        self.selected_playlist_id = None;
        self.renaming_playlist_id = None;
    }

    pub(crate) fn clear_library_selection(&mut self) {
        self.selected_id = None;
    }

    pub(crate) fn select_playlist(&mut self, playlist_id: i64) {
        self.selected_id = None;
        self.selected_playlist_id = Some(playlist_id);
        if self.renaming_playlist_id != Some(playlist_id) {
            self.renaming_playlist_id = None;
        }
    }

    pub(crate) fn clear_playlist_selection_if(&mut self, playlist_id: i64) -> bool {
        if self.selected_playlist_id == Some(playlist_id) {
            self.selected_playlist_id = None;
            self.renaming_playlist_id = None;
            return true;
        }
        false
    }

    #[must_use]
    pub(crate) fn is_playlist_selected(&self, playlist_id: i64) -> bool {
        self.selected_playlist_id == Some(playlist_id)
    }

    #[must_use]
    pub(crate) fn mb_status(&self) -> &BTreeMap<i64, MbTrackStatus> {
        &self.snapshot.mb_status
    }

    pub(crate) fn set_mb_status(&mut self, track_id: i64, status: MbTrackStatus) {
        self.snapshot.mb_status.insert(track_id, status);
    }

    pub(crate) fn mark_musicbrainz_pending(&mut self, track_ids: impl IntoIterator<Item = i64>) {
        for track_id in track_ids {
            self.set_mb_status(track_id, MbTrackStatus::Pending);
        }
    }

    pub(crate) fn clear_mb_status(&mut self) {
        self.snapshot.mb_status.clear();
    }

    pub(crate) fn begin_musicbrainz_album_lookup(
        &mut self,
        track_ids: impl IntoIterator<Item = i64>,
    ) -> bool {
        let track_ids: Vec<i64> = track_ids.into_iter().collect();
        if track_ids.is_empty() {
            self.status = LibraryStatusSnapshot::new(label("library-musicbrainz-empty"), false);
            return false;
        }
        self.mark_musicbrainz_pending(track_ids.iter().copied());
        self.status = LibraryStatusSnapshot::new(
            message(
                "library-musicbrainz-lookup-progress",
                &[("count", track_ids.len().into())],
            ),
            false,
        );
        true
    }

    pub(crate) fn fail_musicbrainz_album_lookup_with_fallback(
        &mut self,
        error: impl std::fmt::Display,
    ) {
        self.status = LibraryStatusSnapshot::new(
            message(
                "library-musicbrainz-lookup-error",
                &[("error", format!("{error:#}").into())],
            ),
            false,
        );
    }

    pub(crate) fn fallback_empty_musicbrainz_album_lookup(&mut self) {
        self.status = LibraryStatusSnapshot::new(label("library-musicbrainz-lookup-empty"), false);
    }

    pub(crate) fn begin_musicbrainz_album_track_stage(
        &mut self,
        track_id: i64,
        progress: usize,
        total_count: usize,
    ) {
        self.set_mb_status(track_id, MbTrackStatus::Processing);
        self.status = LibraryStatusSnapshot::new(
            message(
                "library-musicbrainz-stage-progress",
                &[("progress", progress.into()), ("total", total_count.into())],
            ),
            false,
        );
    }

    pub(crate) fn finish_musicbrainz_album_track_stage(
        &mut self,
        track_id: i64,
        status: MbTrackStatus,
    ) {
        self.set_mb_status(track_id, status);
    }

    pub(crate) fn finish_musicbrainz_album_lookup(&mut self, total_edits: usize, processed: usize) {
        self.status = LibraryStatusSnapshot::new(
            message(
                "library-musicbrainz-stage-result",
                &[("edits", total_edits.into()), ("tracks", processed.into())],
            ),
            false,
        );
    }

    #[must_use]
    pub(crate) fn staged_musicbrainz(&self, track_id: i64) -> Option<&MusicBrainzLookupResult> {
        self.snapshot.staged_musicbrainz.get(&track_id)
    }

    pub(crate) fn stage_musicbrainz(&mut self, track_id: i64, lookup: MusicBrainzLookupResult) {
        self.snapshot.staged_musicbrainz.insert(track_id, lookup);
    }

    #[must_use]
    pub(crate) fn feed_update_state(&self) -> &FeedUpdateState {
        &self.snapshot.feed_update_state
    }

    pub(crate) fn begin_feed_view_check(&mut self, feed_id: i64) -> bool {
        if self.snapshot.feed_update_state.phase == FeedUpdatePhase::Applying
            || self
                .snapshot
                .feed_update_state
                .stale
                .iter()
                .any(|entry| entry.feed_id == feed_id)
            || !self.snapshot.in_flight_feed_checks.insert(feed_id)
        {
            return false;
        }
        self.snapshot.feed_update_state.status_message =
            Some(label("library-feed-check-single").into());
        true
    }

    pub(crate) fn finish_feed_view_check(
        &mut self,
        feed_id: i64,
        result: Result<Option<feed_service::StaleFeed>, String>,
    ) {
        self.snapshot.in_flight_feed_checks.remove(&feed_id);
        match result {
            Ok(Some(entry)) => {
                if !self
                    .snapshot
                    .feed_update_state
                    .stale
                    .iter()
                    .any(|existing| existing.feed_id == entry.feed_id)
                {
                    self.snapshot.feed_update_state.stale.push(entry);
                }
                self.snapshot.feed_update_state.status_message = Some(
                    Self::pending_feed_update_label(self.snapshot.feed_update_state.stale.len()),
                );
            }
            Ok(None) => {
                if self.snapshot.feed_update_state.stale.is_empty()
                    && self.snapshot.in_flight_feed_checks.is_empty()
                {
                    self.snapshot.feed_update_state.status_message =
                        Some(label("library-feed-check-current").into());
                }
            }
            Err(err) => {
                self.snapshot.feed_update_state.status_message = Some(message(
                    "library-feed-check-error",
                    &[("error", err.into())],
                ));
            }
        }
    }

    pub(crate) fn finish_feed_view_check_error(
        &mut self,
        feed_id: i64,
        error: impl std::fmt::Display,
    ) {
        self.finish_feed_view_check(feed_id, Err(format!("{error:#}")));
    }

    pub(crate) fn set_feed_check_error(&mut self, error: impl std::fmt::Display) {
        self.snapshot.feed_update_state.phase = FeedUpdatePhase::Idle;
        self.snapshot.feed_update_state.status_message = Some(message(
            "library-feed-check-error",
            &[("error", format!("{error:#}").into())],
        ));
    }

    pub(crate) fn begin_all_feed_check(&mut self, feed_count: usize) {
        self.snapshot.feed_update_state.phase = FeedUpdatePhase::Checking;
        self.snapshot.feed_update_state.stale.clear();
        self.snapshot.feed_update_state.status_message = Some(message(
            "library-feed-check-progress",
            &[("count", feed_count.into())],
        ));
    }

    pub(crate) fn finish_all_feed_check_with_route_repair(
        &mut self,
        outcome: FeedCheckRouteRepairOutcome,
    ) {
        self.snapshot.feed_update_state.phase = FeedUpdatePhase::Idle;
        self.snapshot.feed_update_state.stale.clear();
        self.snapshot.feed_update_state.status_message =
            Some(feed_check_route_repair_message(outcome));
    }

    pub(crate) fn begin_apply_feed_updates(&mut self) -> Option<Vec<feed_service::StaleFeed>> {
        if self.snapshot.feed_update_state.phase != FeedUpdatePhase::Idle
            || self.snapshot.feed_update_state.stale.is_empty()
        {
            return None;
        }
        let stale = self.snapshot.feed_update_state.stale.clone();
        self.snapshot.feed_update_state.phase = FeedUpdatePhase::Applying;
        self.snapshot.feed_update_state.status_message = Some(message(
            "library-feed-update-progress",
            &[("count", stale.len().into())],
        ));
        Some(stale)
    }

    pub(crate) fn finish_apply_feed_updates(&mut self, message: String) {
        self.snapshot.feed_update_state.phase = FeedUpdatePhase::Idle;
        self.snapshot.feed_update_state.stale.clear();
        self.snapshot.feed_update_state.status_message = Some(message);
    }

    pub(crate) fn finish_apply_feed_updates_error(&mut self, error: impl std::fmt::Display) {
        self.finish_apply_feed_updates(message(
            "library-feed-update-error",
            &[("error", format!("{error:#}").into())],
        ));
    }

    #[must_use]
    pub(crate) fn begin_broadcast_route_repair(&mut self, track_id: i64) -> bool {
        if !self
            .content_list_page
            .has_available_broadcast_route_repair(track_id)
            || !self.in_flight_broadcast_route_repairs.insert(track_id)
        {
            return false;
        }

        self.content_list_page
            .set_broadcast_route_repairing(track_id, true);
        self.status =
            LibraryStatusSnapshot::new(broadcast_route_repair_started_message(track_id), false);
        true
    }

    pub(crate) fn finish_broadcast_route_repair(
        &mut self,
        completion: &BroadcastRouteRepairCompletion,
    ) {
        self.in_flight_broadcast_route_repairs
            .remove(&completion.track_id);
        self.content_list_page
            .set_broadcast_route_repairing(completion.track_id, false);
        self.status = LibraryStatusSnapshot::new(
            broadcast_route_repair_completion_message(completion),
            false,
        );
    }

    pub(crate) fn fail_broadcast_route_repair(
        &mut self,
        track_id: i64,
        error: impl std::fmt::Display,
    ) {
        let completion = BroadcastRouteRepairCompletion::new(
            track_id,
            None,
            BroadcastRouteRepairCompletionStatus::Failed {
                reason: format!("{error:#}"),
            },
        );
        self.finish_broadcast_route_repair(&completion);
    }

    pub(crate) fn toggle_creating_playlist(&mut self) {
        self.creating_playlist = !self.creating_playlist;
    }

    pub(crate) fn close_creating_playlist(&mut self) {
        self.creating_playlist = false;
    }

    pub(crate) fn begin_playlist_rename(&mut self, playlist_id: i64) {
        self.renaming_playlist_id = Some(playlist_id);
        self.creating_playlist = false;
    }

    pub(crate) fn cancel_playlist_rename(&mut self) {
        self.renaming_playlist_id = None;
    }

    #[must_use]
    pub(crate) fn renaming_playlist_id(&self) -> Option<i64> {
        self.renaming_playlist_id
    }

    /// Only this type's own tests call this directly; the live screen reads
    /// `renaming_playlist_id` instead.
    #[must_use]
    #[cfg(test)]
    pub(crate) fn is_renaming_playlist(&self, playlist_id: i64) -> bool {
        self.renaming_playlist_id == Some(playlist_id)
    }

    /// Sorts the stored playlists by `position`, the Curator Order of My
    /// playlists (ADR 0116 Decision 5). The "Add to playlist" menus read this order. A
    /// tie falls to the name, A to Z in the language of the reader (musicindex
    /// ADR 0053 R-LIST-12), then to the id. The values of the field
    /// `playlist:` sort by name in `LibraryFieldValues`.
    fn sort_playlists_by_position(playlists: &mut [db::Playlist]) {
        playlists.sort_by(|a, b| {
            a.position
                .cmp(&b.position)
                .then_with(|| crate::view_models::name_order::compare_names(&a.name, &b.name))
                .then_with(|| a.id.cmp(&b.id))
        });
    }

    fn pending_feed_update_label(count: usize) -> String {
        feed_change_count_label(count)
    }
}

fn feed_change_count_label(count: usize) -> String {
    message("library-feed-change-count", &[("count", count.into())])
}

fn feed_check_route_repair_message(outcome: FeedCheckRouteRepairOutcome) -> String {
    let repair = if outcome.route_tags_repaired == 0
        && outcome.route_tags_no_routes_upstream == 0
        && outcome.route_tag_failures == 0
    {
        "none"
    } else {
        "attempted"
    };
    message(
        "library-feed-check-completion",
        &[
            ("checked", outcome.feeds_checked.into()),
            ("changed", outcome.feeds_changed.into()),
            ("issues", outcome.feed_update_failures.into()),
            ("repair", repair.into()),
            ("repaired", outcome.route_tags_repaired.into()),
            ("needs_routes", outcome.route_tags_no_routes_upstream.into()),
            ("failed", outcome.route_tag_failures.into()),
        ],
    )
}

fn broadcast_route_repair_started_message(track_id: i64) -> String {
    message(
        "library-readiness-repair-started",
        &[("id", track_id.to_string().into())],
    )
}

fn broadcast_route_repair_completion_message(
    completion: &BroadcastRouteRepairCompletion,
) -> String {
    let title = completion
        .title
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .map_or_else(
            || {
                message(
                    "library-readiness-track-fallback",
                    &[("id", completion.track_id.to_string().into())],
                )
            },
            str::to_owned,
        );
    match &completion.status {
        BroadcastRouteRepairCompletionStatus::Repaired => message(
            "library-readiness-repair-success",
            &[("title", title.into())],
        ),
        BroadcastRouteRepairCompletionStatus::NoRoutesUpstream => message(
            "library-readiness-repair-no-upstream",
            &[("title", title.into())],
        ),
        BroadcastRouteRepairCompletionStatus::Skipped => message(
            "library-readiness-repair-skipped",
            &[("title", title.into())],
        ),
        BroadcastRouteRepairCompletionStatus::Failed { reason } => message(
            "library-readiness-repair-failed",
            &[("title", title.into()), ("reason", reason.as_str().into())],
        ),
    }
}

fn track_row_matches_text_filter(track: &TrackRow, filter: &str) -> bool {
    [
        track.track_title.as_deref(),
        track.artist_name.as_deref(),
        track.album_artist_name.as_deref(),
        track.album_title.as_deref(),
        track.feed_title.as_deref(),
    ]
    .into_iter()
    .flatten()
    .any(|value| contains_normalized(value, filter))
}

/// One row of the Releases list in the sort Newest, before the window
/// layout (ADR 0089 Decision 5). `display` is the row as the window
/// logic reads it, and its id is the element id of `row`.
struct NewestRow {
    row: DestinationListRowVm,
    display: FeedResultDisplay,
    in_library: bool,
}

/// The window input of a Library release (ADR 0086 Decision 1). The feed
/// GUID names the album, so the window logic reads its kind, its artist
/// and its date from the tree (packet 002 decision D3).
fn library_album_display(
    artist: &ArtistNode,
    row: &DestinationListRowVm,
    album: &AlbumNode,
    key: &ReleaseKey,
) -> FeedResultDisplay {
    let mut display = FeedResultDisplay::new(
        row.element_id.clone(),
        row.label.clone(),
        SearchResultOrigin::Library,
    )
    .with_release_key(key.clone(), album.release_kind())
    .with_secondary_text(row.secondary_text.clone());
    display.thumbnail_href.clone_from(&row.thumbnail_href);
    display.newest_item_at = album.tracks.iter().filter_map(|track| track.pub_date).max();
    // A window group page keeps this row when its album leaves the Library, so
    // the row holds each fact that places it in its group (ADR 0086 Decision 4).
    display.remote_feed = album
        .feed_guid
        .as_ref()
        .map(|feed_guid| crate::views::FeedView {
            feed_guid: Some(feed_guid.clone()),
            artist: Some(artist.name.clone()),
            named_feeds: album.named_feeds.clone(),
            release_kind: album.metadata_facts.release_kind.clone(),
            episode_count: i32::try_from(album.tracks.len()).ok(),
            ..crate::views::FeedView::default()
        });
    display
}

fn content_list_rows_from_tree(tree: &LibraryTree) -> Vec<ContentListRowDisplay> {
    tree.artists
        .iter()
        .flat_map(|artist| &artist.albums)
        .flat_map(|album| {
            let album_image_href = album.image_href.as_deref();
            album.tracks.iter().map(move |track| {
                ContentListRowDisplay::from_track_with_album_image(track, album_image_href)
            })
        })
        .collect()
}

fn content_list_row_from_recent_feed((_id, row): &RecentFeedResultRow) -> ContentListRowDisplay {
    ContentListRowDisplay::from_release_result(row.clone())
}

/// A stable element-id fragment for a release key (ADR 0084 Decision 2).
pub(crate) fn release_row_slug(key: &ReleaseKey) -> String {
    match key {
        ReleaseKey::FeedGuid(feed_guid) => format!("guid-{}", release_row_slug_text(feed_guid)),
        ReleaseKey::LibraryFeed(feed_id) => format!("feed-{feed_id}"),
    }
}

/// A stable element-id fragment from free text (ADR 0084 Decision 2).
pub(crate) fn release_row_slug_text(value: &str) -> String {
    value
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect()
}

/// The track key of a content-list track row, keyed by the Library track
/// id a row's own id carries (ADR 0084 Decision 4, Required Change 5).
/// `None` when `row_id` does not parse as a track id, or no track in
/// `tree` has that id.
fn track_row_key_in_tree(tree: &LibraryTree, row_id: &str) -> Option<TrackKey> {
    let track_id: i64 = row_id.parse().ok()?;
    tree.artists
        .iter()
        .flat_map(|artist| &artist.albums)
        .flat_map(|album| &album.tracks)
        .find(|track| track.id == track_id)
        .map(TrackRow::track_key)
}

impl Default for LibraryViewModel {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> LibraryTrackRowVm<'a> {
    #[must_use]
    pub(crate) fn new(track: &'a TrackRow, mb: Option<&'a MbTrackStatus>) -> Self {
        Self { track, mb }
    }

    #[must_use]
    pub(crate) fn display_title(&self) -> String {
        self.stated_title()
            .unwrap_or_else(|| label("library-track-untitled"))
            .to_owned()
    }

    fn stated_title(&self) -> Option<&str> {
        self.track
            .track_title
            .as_deref()
            .or(self.track.feed_title.as_deref())
    }

    /// Compact row title used by tree-style rows. Kept distinct from
    /// [`Self::display_title`] to preserve the legacy bracketed empty state.
    #[must_use]
    pub(crate) fn compact_title(&self) -> String {
        self.track
            .track_title
            .as_deref()
            .unwrap_or(label("library-track-untitled-compact"))
            .to_string()
    }

    #[must_use]
    pub(crate) fn display_artist(&self) -> String {
        self.artist_name()
            .unwrap_or_else(|| unknown_artist_label())
            .to_owned()
    }

    fn artist_name(&self) -> Option<&str> {
        self.track
            .album_artist_name
            .as_deref()
            .or(self.track.artist_name.as_deref())
    }

    /// Artist grouping label:
    /// `album_artist_name -> artist_name -> "Unknown Artist"`.
    #[must_use]
    pub(crate) fn artist_group_name(&self) -> String {
        self.artist_name().unwrap_or(UNKNOWN_ARTIST_TEXT).to_owned()
    }

    /// Album grouping label: `album_title -> feed_title -> "Unknown Album"`.
    #[must_use]
    pub(crate) fn display_album(&self) -> String {
        self.track
            .album_title
            .clone()
            .or_else(|| self.track.feed_title.clone())
            .unwrap_or_else(|| "Unknown Album".to_string())
    }

    /// Leading `"{n}. "` segment, empty when there is no track number.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn number_prefix(&self) -> String {
        self.track
            .track_number
            .map(|n| format!("{n}. "))
            .unwrap_or_default()
    }

    /// Trailing `"  (m:ss)"` segment, empty when there is no
    /// duration.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn duration_suffix(&self) -> String {
        self.track
            .duration_seconds
            .map(|s| format!("  ({})", fmt_duration(s)))
            .unwrap_or_default()
    }

    #[must_use]
    pub(crate) fn primary_action_vm(&self, work: TrackRowWork) -> EntityActionVm {
        self.track_action_state(work)
            .primary_action(EntityActionTarget::Track(self.track_ref()))
    }

    #[must_use]
    pub(crate) fn row_display(&self) -> LibraryTrackRowDisplay {
        let track_id = self.track.id;
        LibraryTrackRowDisplay {
            row_id: format!("album-track-{track_id}"),
            toggle_button_id: format!("lib-toggle-{track_id}"),
            state_label: (!self.track.is_in_library).then(new_release_label),
        }
    }

    /// The action state of the row. A download of the row, or of its
    /// release, gives `Queued` or `Downloading` and no "Remove" (orchestrator
    /// correction of 2026-10-20).
    #[must_use]
    pub(crate) fn track_action_state(&self, work: TrackRowWork) -> TrackActionState {
        let membership = match (self.track.is_in_library, work) {
            (_, TrackRowWork::Removing) => TrackMembershipState::Removing,
            (_, TrackRowWork::Queued) => TrackMembershipState::Queued,
            (_, TrackRowWork::Downloading) => TrackMembershipState::Downloading,
            (true, TrackRowWork::Idle | TrackRowWork::Failed) => TrackMembershipState::InLibrary,
            (false, TrackRowWork::Idle | TrackRowWork::Failed) => TrackMembershipState::RemoteOnly,
        };
        TrackActionState::new(membership)
    }

    /// The `MusicBrainz` status of the row, or `None` when no lookup
    /// started for this track.
    #[must_use]
    pub(crate) const fn mb_status(&self) -> Option<&'a MbTrackStatus> {
        self.mb
    }

    #[must_use]
    fn track_ref(&self) -> TrackRef {
        TrackRef::LocalTrackId(self.track.id)
    }
}

/// The downloads and the removals in progress (ADR 0084 Decision 10,
/// packet 022). The download queue gives the download part. The removal
/// part holds each Library feed whose removal runs.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct BusyItems {
    downloads: DownloadActivity,
    removing_feeds: BTreeSet<i64>,
}

impl BusyItems {
    pub(crate) fn download_activity(&self) -> &DownloadActivity {
        &self.downloads
    }

    pub(crate) fn download_bytes(
        &self,
        target: Option<&crate::view_models::download_progress::JobIdentity>,
    ) -> Option<crate::track_compare::DownloadBytes> {
        self.downloads.bytes.get(target?).copied()
    }

    pub(crate) fn library_track_bytes(
        &self,
        id: i64,
    ) -> Option<crate::track_compare::DownloadBytes> {
        self.download_bytes(Some(
            &crate::view_models::download_progress::JobIdentity::LibraryTrack(id),
        ))
    }

    pub(crate) fn index_track_bytes(
        &self,
        key: &FeedKey,
        guid: &str,
    ) -> Option<crate::track_compare::DownloadBytes> {
        self.download_bytes(Some(
            &crate::view_models::download_progress::JobIdentity::IndexTrack {
                feed_key: key.clone(),
                track: crate::view_models::download_progress::IndexTrackIdentity::Guid(
                    guid.to_owned(),
                ),
            },
        ))
    }

    /// The busy state of `downloads` and `removing_feeds`. Only tests
    /// build it directly. The view model changes each part in place.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn new(downloads: DownloadActivity, removing_feeds: BTreeSet<i64>) -> Self {
        Self {
            downloads,
            removing_feeds,
        }
    }

    /// `true` while any job of the album key is queued or in flight. The
    /// singles group page and the removal availability read it.
    #[must_use]
    pub(crate) fn release_downloading(&self, album: &AlbumNode) -> bool {
        self.release_download_phase(album).is_some()
    }

    pub(crate) fn key_download_phase(&self, key: &FeedKey) -> Option<DownloadPhase> {
        self.downloads.key_phase(key)
    }

    /// The phase of the jobs of the album key. `InFlight` when a job of the
    /// key runs, `Queued` when a job of the key only waits. The membership
    /// of the album reads it.
    #[must_use]
    pub(crate) fn release_download_phase(&self, album: &AlbumNode) -> Option<DownloadPhase> {
        album
            .feed_key()
            .and_then(|key| self.downloads.key_phase(&key))
    }

    /// The phase of the jobs of the `MusicIndex` release `key` (ADR 0084
    /// task 033): `InFlight` when a job of the key runs, `Queued` when a
    /// job of the key only waits. `None` for a Library release key. The
    /// Releases list row of a `MusicIndex` release, and the matching row
    /// of a singles group disclosure, read it.
    #[must_use]
    pub(crate) fn index_release_download_phase(&self, key: &ReleaseKey) -> Option<DownloadPhase> {
        match key {
            ReleaseKey::FeedGuid(guid) => self.downloads.key_phase(&FeedKey::Guid(guid.clone())),
            ReleaseKey::LibraryFeed(_) => None,
        }
    }

    /// Whether the latest download job of the `MusicIndex` release `key`
    /// failed (ADR 0124 Decision 6). A `LibraryFeed` key gives `false`.
    #[must_use]
    pub(crate) fn index_release_failed(&self, key: &ReleaseKey) -> bool {
        match key {
            ReleaseKey::FeedGuid(guid) => self.feed_key_failed(&FeedKey::Guid(guid.clone())),
            ReleaseKey::LibraryFeed(_) => false,
        }
    }

    /// Whether the latest download job of the feed `key` failed (ADR 0124
    /// Decision 6).
    #[must_use]
    pub(crate) fn feed_key_failed(&self, key: &FeedKey) -> bool {
        self.downloads.key_failed(key)
    }

    /// The work in progress on the row of the `MusicIndex` single `key`
    /// (ADR 0084 packet 032). It reads
    /// [`Self::index_release_download_phase`], so the two methods always
    /// agree. The group page track row of a `MusicIndex` single reads it.
    #[must_use]
    pub(crate) fn index_release_work(&self, key: &ReleaseKey) -> TrackRowWork {
        TrackRowWork::from_phase(self.index_release_download_phase(key))
    }

    /// `true` while a job of the `MusicIndex` release `key` is queued or in
    /// flight (packet 026 Part B). The singles group page's main action
    /// reads it.
    #[must_use]
    pub(crate) fn index_release_downloading(&self, key: &ReleaseKey) -> bool {
        self.index_release_work(key) != TrackRowWork::Idle
    }

    /// `true` while the removal of the album runs.
    #[must_use]
    pub(crate) fn removing(&self, album: &AlbumNode) -> bool {
        album
            .feed_id
            .is_some_and(|feed_id| self.removing_feeds.contains(&feed_id))
    }

    /// The work in progress on the row of `track` in `album` (ADR 0084
    /// Decision 10, orchestrator correction of 2026-10-20).
    ///
    /// - A removal of the album gives `Removing` to each track that the
    ///   removal changes.
    /// - A job of the track gives its own phase.
    /// - The Library icon reads its own job or the release job through `track_row_download`.
    /// - Other actions stay locked while a job of the Library track's release key is active.
    #[must_use]
    pub(crate) fn track_row_work(&self, album: &AlbumNode, track: &TrackRow) -> TrackRowWork {
        let work = self.track_row_download(album, track).0;
        if track.is_in_library && work == TrackRowWork::Idle {
            return TrackRowWork::from_phase(
                album
                    .feed_key()
                    .and_then(|key| self.downloads.key_phase(&key)),
            );
        }
        work
    }

    /// Gives the phase and its job target (ADR 0124 Decision 6).
    pub(crate) fn track_row_download(
        &self,
        album: &AlbumNode,
        track: &TrackRow,
    ) -> (
        TrackRowWork,
        Option<crate::view_models::download_progress::JobIdentity>,
    ) {
        use crate::view_models::download_progress::JobIdentity;
        let has_library_tracks = album.tracks.iter().any(|t| t.is_in_library);
        if self.removing(album) && (!has_library_tracks || track.is_in_library) {
            return (TrackRowWork::Removing, None);
        }
        let own = self.downloads.track_phase(track.id);
        let release = album.feed_key().and_then(|key| {
            self.downloads
                .release_phase(&key)
                .map(|phase| (phase, JobIdentity::Release(key)))
        });
        let (phase, target) = if let Some(phase) = own {
            (Some(phase), Some(JobIdentity::LibraryTrack(track.id)))
        } else if let Some((phase, target)) = release {
            (Some(phase), Some(target))
        } else {
            (None, None)
        };
        let failed = !track.is_in_library
            && (self.downloads.failed_tracks.contains(&track.id)
                || album.feed_key().is_some_and(|key| {
                    self.downloads
                        .failed_index_tracks
                        .contains(&(key, track.item_guid.clone()))
                }));
        let work = if phase.is_none() && failed {
            TrackRowWork::Failed
        } else {
            TrackRowWork::from_phase(phase)
        };
        (work, target)
    }

    /// Gives the Index phase and its job target (ADR 0124 Decision 6).
    pub(crate) fn index_track_download(
        &self,
        key: &FeedKey,
        track_guid: &str,
    ) -> (
        TrackRowWork,
        Option<crate::view_models::download_progress::JobIdentity>,
    ) {
        use crate::view_models::download_progress::{IndexTrackIdentity, JobIdentity};
        let own = self.downloads.index_track_phase(key, track_guid);
        let (phase, target) = if let Some(phase) = own {
            (
                Some(phase),
                Some(JobIdentity::IndexTrack {
                    feed_key: key.clone(),
                    track: IndexTrackIdentity::Guid(track_guid.to_owned()),
                }),
            )
        } else if let Some(phase) = self.downloads.release_phase(key) {
            (Some(phase), Some(JobIdentity::Release(key.clone())))
        } else {
            (None, None)
        };
        let work = if phase.is_none()
            && self
                .downloads
                .failed_index_tracks
                .contains(&(key.clone(), track_guid.to_owned()))
        {
            TrackRowWork::Failed
        } else {
            TrackRowWork::from_phase(phase)
        };
        (work, target)
    }

    /// The Index track phase (ADR 0083 Decision 8).
    #[must_use]
    pub(crate) fn index_track_work(&self, key: &FeedKey, track_guid: &str) -> TrackRowWork {
        self.index_track_download(key, track_guid).0
    }
}

/// The work in progress on one Library track row (ADR 0084 Decision 10).
/// It selects the state word and the primary action of the row.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum TrackRowWork {
    /// No work.
    #[default]
    Idle,
    /// A download job waits in the queue.
    Queued,
    /// A download job runs.
    Downloading,
    /// The latest track job failed (ADR 0124 Decision 6).
    Failed,
    /// A removal runs.
    Removing,
}

impl TrackRowWork {
    /// The queue word of a release page track row (ADR 0084 task 030, decision D8).
    /// `None` when no download job waits or runs.
    #[must_use]
    pub(crate) fn queue_word(self) -> Option<&'static str> {
        match self {
            Self::Queued => Some(label("library-download-queued")),
            Self::Downloading => Some(label("library-track-downloading")),
            Self::Idle | Self::Failed | Self::Removing => None,
        }
    }

    /// The work of a download phase. `None` gives `Idle`.
    #[must_use]
    pub(crate) const fn from_phase(phase: Option<DownloadPhase>) -> Self {
        match phase {
            None => Self::Idle,
            Some(DownloadPhase::Queued | DownloadPhase::WaitingForHost { .. }) => Self::Queued,
            Some(DownloadPhase::InFlight) => Self::Downloading,
        }
    }
}

/// Display-ready action projection for a library album detail panel.
///
/// Borrow-only — constructed fresh each render and dropped before the element
/// tree is painted. ADR 0031 moved title, summary facts, and description
/// placement into the shared release-detail contract; this VM keeps only the
/// action-state projections the Library screen needs to bind handlers.
pub(crate) struct LibraryAlbumDetailVm<'a> {
    mb_status: &'a BTreeMap<i64, MbTrackStatus>,
    has_library_tracks: bool,
}

impl<'a> LibraryAlbumDetailVm<'a> {
    #[must_use]
    pub(crate) fn new(tracks: &'a [TrackRow], mb_status: &'a BTreeMap<i64, MbTrackStatus>) -> Self {
        Self {
            mb_status,
            has_library_tracks: tracks.iter().any(|track| track.is_in_library),
        }
    }

    /// `true` when any track has an in-flight `MusicBrainz` lookup —
    /// used by the screen to disable the `MusicBrainz` action button.
    #[must_use]
    pub(crate) fn has_active_musicbrainz(&self) -> bool {
        self.mb_status
            .values()
            .any(|s| matches!(s, MbTrackStatus::Pending | MbTrackStatus::Processing))
    }

    /// The Library membership of the album. `download` is the phase of a
    /// download of the album key (ADR 0084 Decision 10): a job that only
    /// waits gives `Queued`, and a job that runs gives `Downloading`.
    /// `removing` is a removal of the album in progress.
    #[must_use]
    pub(crate) fn membership(
        &self,
        download: Option<DownloadPhase>,
        removing: bool,
    ) -> ReleaseMembershipState {
        if removing {
            ReleaseMembershipState::Removing
        } else if let Some(phase) = download {
            match phase {
                DownloadPhase::Queued | DownloadPhase::WaitingForHost { .. } => {
                    ReleaseMembershipState::Queued
                }
                DownloadPhase::InFlight => ReleaseMembershipState::Downloading,
            }
        } else if self.has_library_tracks {
            ReleaseMembershipState::InLibrary
        } else {
            ReleaseMembershipState::RemoteOnly
        }
    }
}

/// The Library facts of the search rows for one render (ADR 0084 packet
/// 010). [`LibraryViewModel::search_lookup`] makes it.
pub(crate) struct LibrarySearchLookup<'a> {
    vm: &'a LibraryViewModel,
    artist_feeds: BTreeSet<String>,
    named_feeds: BTreeSet<String>,
    /// The window facts of each Library release (ADR 0086 packet 005). The
    /// first call makes them, so the toolbar search does not pay for them.
    window_facts: OnceCell<BTreeMap<ReleaseKey, SearchReleaseWindowFacts>>,
    /// The name matches of the tree, made at the first call.
    name_matches: OnceCell<NameFeedMatches>,
}

impl LibrarySearchLookup<'_> {
    fn name_matches(&self) -> &NameFeedMatches {
        self.name_matches
            .get_or_init(|| tree_name_feed_matches(&self.vm.snapshot.tree))
    }

    /// The window facts of each album of the tree, by its release key
    /// (ADR 0086 Decision 1, packet 002 decisions D3 and D4).
    fn window_facts(&self) -> &BTreeMap<ReleaseKey, SearchReleaseWindowFacts> {
        self.window_facts.get_or_init(|| {
            let matches = self.name_matches();
            let mut facts = BTreeMap::new();
            for artist in &self.vm.snapshot.tree.artists {
                for album in &artist.albums {
                    let Some(key) = album.release_key() else {
                        continue;
                    };
                    let (group_key, joined_by_name) =
                        window_group_key(album.group_identity(&artist.name), matches);
                    facts
                        .entry(key)
                        .or_insert_with(|| SearchReleaseWindowFacts {
                            kind: album.release_kind(),
                            group_key,
                            joined_by_name,
                            release_date: album
                                .tracks
                                .iter()
                                .filter_map(|track| track.pub_date)
                                .max(),
                            artist_title: artist.name.clone(),
                        });
                }
            }
            facts
        })
    }
}

impl LibrarySearchLookup<'_> {
    /// True when one or more albums of the Library tree name the feed
    /// `feed_guid`, with each role. A search feed row then opens its feed
    /// page in the Library context (packet 010 Required Change 7).
    #[must_use]
    pub(crate) fn names_feed(&self, feed_guid: &str) -> bool {
        self.named_feeds.contains(feed_guid)
    }
}

impl SearchLibraryLookup for LibrarySearchLookup<'_> {
    fn library_icon(&self, key: &DetailRowKey) -> Option<ReleaseDownloadStateVm> {
        match key {
            DetailRowKey::Release(key) => {
                if let Some(row) = self.release(key) {
                    return (!row.facts.removing).then_some(row.download_state);
                }
                Some(self.vm.release_icon_state(key))
            }
            DetailRowKey::Track(key) => {
                if let Some(row) = self.track(key) {
                    return row.download_state;
                }
                let (work, target) =
                    key.index_feed_guid()
                        .map_or((TrackRowWork::Idle, None), |guid| {
                            self.vm.busy.index_track_download(
                                &FeedKey::Guid(guid.to_owned()),
                                &key.item_guid,
                            )
                        });
                crate::view_models::release_page::DownloadSlotVm::project(
                    String::new(),
                    "",
                    false,
                    work,
                )
                .with_bytes(key.index_feed_guid().and_then(|guid| {
                    self.vm
                        .busy
                        .index_track_bytes(&FeedKey::Guid(guid.to_owned()), &key.item_guid)
                }))
                .with_stop_target(target)
                .shared
            }
            _ => None,
        }
    }
    /// The download-state icon of the release (ADR 0101 Decision 6,
    /// amended 2026-10-22; ADR 0084 task 033): the queue state while a
    /// job of its key is queued or in flight, else its track count.
    fn release(&self, key: &ReleaseKey) -> Option<SearchLibraryRelease> {
        let album = self.vm.album_for_release_key(key)?;
        let facts = self.vm.library_release_facts(key)?;
        let download_state = library_download_state(
            album,
            self.vm.busy.release_download_phase(album),
            album
                .feed_key()
                .is_some_and(|key| self.vm.busy.feed_key_failed(&key)),
        );
        Some(SearchLibraryRelease {
            facts,
            download_state,
            kind: album.release_kind(),
        })
    }

    /// The state word of the track: the queue word while a job of the
    /// track is queued or in flight, else "In Library" or "Not
    /// downloaded".
    fn track(&self, key: &TrackKey) -> Option<SearchLibraryTrack> {
        let album = self.vm.album_for_release_key(key.release.as_ref()?)?;
        let track = album
            .tracks
            .iter()
            .find(|track| track.item_guid == key.item_guid)?;

        Some(SearchLibraryTrack {
            download_state: {
                let (work, target) = self.vm.busy.track_row_download(album, track);
                crate::view_models::release_page::DownloadSlotVm::project(
                    String::new(),
                    "",
                    track.is_in_library,
                    work,
                )
                .with_bytes(self.vm.busy.library_track_bytes(track.id))
                .with_stop_target(target)
                .shared
            },
            track_id: track.id,
            downloaded: track.is_in_library,
            download_active: self.vm.busy.release_downloading(album),
        })
    }

    fn is_artist_feed(&self, feed_guid: &str) -> bool {
        self.artist_feeds.contains(feed_guid)
    }

    fn release_window_facts(&self, key: &ReleaseKey) -> Option<SearchReleaseWindowFacts> {
        self.window_facts().get(key).cloned()
    }

    fn window_key_for_name(&self, artist_text: &str) -> Option<SinglesGroupKey> {
        window_group_key(
            Some(ArtistIdentity::Name(name_sort_key(artist_text))),
            self.name_matches(),
        )
        .0
    }

    fn window_feed_title(&self, feed_guid: &str) -> String {
        self.name_matches().feed_title(feed_guid)
    }

    fn window_length(&self) -> WindowLength {
        self.vm.window_length()
    }
}

/// The ids of the tracks with the state `Ready` in `report` (ADR 0087
/// packet 002 decision D10).
fn ready_track_ids(report: &BroadcastReadinessReport) -> BTreeSet<i64> {
    report
        .tracks
        .iter()
        .filter(|track| track.state == BroadcastReadinessState::Ready)
        .map(|track| track.track_id)
        .collect()
}

impl AlbumNode {
    /// The lowercase host of the feed URL of this album, or `None` when the
    /// album has no HTTP or HTTPS feed URL (musicindex ADR 0062 R-QUERY-16
    /// item 4: the app gives the host).
    #[must_use]
    pub(crate) fn feed_host(&self) -> Option<String> {
        self.feed_url.as_deref().and_then(crate::rss::feed_host)
    }

    /// The download queue key of this album (ADR 0084 Decision 10): the
    /// feed GUID, then the feed URL, then the Library feed id.
    #[must_use]
    pub(crate) fn feed_key(&self) -> Option<FeedKey> {
        FeedKey::new(
            self.feed_guid.as_deref(),
            self.feed_url.as_deref(),
            self.feed_id,
        )
    }

    /// Feed URL string required by the shared release-detail projection.
    /// Absence is centralized here so screens do not call `unwrap_or_default`
    /// on `feed_url`.
    #[must_use]
    pub(crate) fn feed_url_for_detail(&self) -> String {
        self.feed_url.clone().unwrap_or_default()
    }

    /// The release key of this album (ADR 0084 Decision 4). An album with a
    /// feed GUID uses it, so the same release opened from the Index keys to
    /// the same navigation entry. An album with no feed GUID uses its
    /// Library feed id. `None` when the album has neither.
    #[must_use]
    pub(crate) fn release_key(&self) -> Option<ReleaseKey> {
        if let Some(feed_guid) = self.feed_guid.clone() {
            return Some(ReleaseKey::FeedGuid(feed_guid));
        }
        self.feed_id.map(ReleaseKey::LibraryFeed)
    }

    /// The release page's track rows (ADR 0084 Decisions 4 and 8,
    /// operator decision of 2026-10-16). The release page reads no list
    /// filter: it always shows each track of the release, each with its
    /// own state word.
    #[must_use]
    pub(crate) fn release_track_rows(&self) -> &[TrackRow] {
        &self.tracks
    }

    /// The kind of this release (ADR 0084 Decision 5).
    #[must_use]
    pub(crate) fn release_kind(&self) -> ReleaseKind {
        ReleaseKind::resolve(
            self.metadata_facts.release_kind.as_deref(),
            self.tracks.len(),
        )
    }

    /// The release date of this release: the latest `pub_date` of its
    /// tracks (ADR 0086 Decision 1). `None` when no track has a date.
    #[must_use]
    pub(crate) fn release_date(&self) -> Option<i64> {
        self.tracks.iter().filter_map(|track| track.pub_date).max()
    }

    /// The artist identities of this release (ADR 0126 Decision 10)
    #[must_use]
    pub(crate) fn artist_identities(&self, artist_text: &str) -> Vec<ArtistIdentity> {
        ArtistIdentity::for_release(&self.named_feeds, artist_text)
    }

    /// The identity for grouping this release (ADR 0126 Decision 8)
    #[must_use]
    pub(crate) fn group_identity(&self, artist_text: &str) -> Option<ArtistIdentity> {
        ArtistIdentity::for_group(&self.named_feeds, artist_text)
    }
}

impl TrackRow {
    /// The track key of this row (ADR 0084 Decision 4). A track with a
    /// feed GUID uses it, so the same track opened from the Index keys to
    /// the same navigation entry. A track in a feed with no feed GUID uses
    /// its Library feed id.
    #[must_use]
    pub(crate) fn track_key(&self) -> TrackKey {
        let release = match self.feed_guid.clone() {
            Some(feed_guid) => ReleaseKey::from_index_feed_guid(feed_guid),
            None => ReleaseKey::LibraryFeed(self.feed_id),
        };
        TrackKey {
            release: Some(release),
            item_guid: self.item_guid.clone(),
        }
    }
}

#[cfg(test)]
mod track_row_track_key_tests {
    use super::{ReleaseKey, TrackKey, TrackRow};

    fn track(feed_id: i64, feed_guid: Option<&str>, item_guid: &str) -> TrackRow {
        TrackRow {
            feed_id,
            feed_guid: feed_guid.map(str::to_string),
            item_guid: item_guid.to_string(),
            ..TrackRow::default()
        }
    }

    /// R3-01: the track key of a Library track with a feed GUID equals the
    /// track key of an Index target with the same feed GUID and item GUID.
    #[test]
    fn adr_0084_track_key_of_library_track_with_feed_guid_matches_the_index_key() {
        let key = track(10, Some("saw-guid"), "item-1").track_key();

        assert_eq!(
            key,
            TrackKey::from_index_track_target(Some("saw-guid"), "item-1"),
            "a Library track with a feed GUID must key the same as an Index target with that feed GUID and item GUID"
        );
    }

    /// R3-02: the track key of a Library track in a feed with no feed GUID
    /// carries `ReleaseKey::LibraryFeed`.
    #[test]
    fn adr_0084_track_key_of_library_track_with_no_feed_guid_uses_its_feed_id() {
        let key = track(20, None, "item-2").track_key();

        assert_eq!(
            key,
            TrackKey {
                release: Some(ReleaseKey::LibraryFeed(20)),
                item_guid: "item-2".to_string(),
            }
        );
    }
}

#[cfg(test)]
mod album_node_release_key_tests {
    use super::{AlbumNode, FeedMetadataFacts, LocalIdentityFacts, ReleaseKey};

    fn album(feed_id: Option<i64>, feed_guid: Option<&str>) -> AlbumNode {
        AlbumNode {
            name: "Selected Ambient Works".to_string(),
            feed_id,
            feed_guid: feed_guid.map(str::to_string),
            feed_url: None,
            language: None,
            description: None,
            image_href: None,
            named_feeds: Vec::new(),
            identity_facts: LocalIdentityFacts::default(),
            metadata_facts: Box::<FeedMetadataFacts>::default(),
            stored_values: None,
            tracks: Vec::new(),
        }
    }

    /// R2-02: the release key of a Library album with no feed GUID is
    /// `LibraryFeed` with its feed id.
    #[test]
    fn adr_0084_release_key_of_album_with_no_feed_guid_uses_its_feed_id() {
        let key = album(Some(20), None).release_key();

        assert_eq!(key, Some(ReleaseKey::LibraryFeed(20)));
    }

    /// A Library album with a feed GUID has the same release key as the
    /// Index row with that GUID.
    #[test]
    fn adr_0084_release_key_of_album_with_feed_guid_matches_the_index_key() {
        let key = album(Some(10), Some("saw-guid")).release_key();

        assert_eq!(
            key,
            Some(ReleaseKey::from_index_feed_guid("saw-guid")),
            "a Library album with a feed GUID must key the same as an Index row with that GUID"
        );
    }

    /// An album with neither a feed GUID nor a feed id has no release key.
    #[test]
    fn adr_0084_release_key_of_album_with_neither_is_none() {
        let key = album(None, None).release_key();

        assert_eq!(key, None);
    }
}

/// Display-ready projection of a single row inside a playlist detail
/// listing. The screen owns the click handlers and control rendering;
/// the VM owns text fallbacks, duration formatting, and the reorder
/// availability contract.
pub(crate) struct PlaylistTrackRowVm<'a> {
    track: &'a TrackRow,
    position: usize,
    last_position: usize,
    /// The work in progress on the track. The host gives it from
    /// [`BusyItems`] (ADR 0083 task 007).
    work: TrackRowWork,
}

/// The "Add to playlist" choices of a playlist row: each playlist but the
/// open playlist (ADR 0083 task 007, decision D8). The bar of packet 025
/// uses the same rule.
#[must_use]
pub(crate) fn playlist_row_add_choices(
    playlists: &[db::Playlist],
    open_playlist_id: i64,
) -> Vec<crate::view_models::PlaylistOptionDisplayVm> {
    crate::view_models::playlist_option_displays(playlists)
        .into_iter()
        .filter(|option| option.id != open_playlist_id)
        .collect()
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PlaylistTrackControlsDisplay {
    pub(crate) row_id: String,
    pub(crate) row_body_id: String,
    pub(crate) drag_handle_id: String,
    pub(crate) drag_handle_a11y_label: &'static str,
    /// The "⋯" menu and the right-click menu of the row (ADR 0083 task
    /// 007, decision D5). `None` in selection mode.
    pub(crate) menu: Option<TrackRowMenuVm>,
    /// The id of the row checkbox of selection mode (packet 025).
    pub(crate) checkbox_id: String,
    /// The drag handle and the drop target show (ADR 0084 Decision 10,
    /// packet 025). True in `Normal` only. In `Selecting`, the checkbox
    /// takes the place of the drag handle.
    pub(crate) reorder_visible: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PlaylistTrackRowDisplay {
    /// The id of the track of the entry. The drag payload of the entry
    /// holds it (ADR 0083 task 008).
    pub(crate) track_id: i64,
    pub(crate) is_available: bool,
    pub(crate) position: i64,
    pub(crate) position_label: String,
    pub(crate) title: String,
    pub(crate) artist: String,
    pub(crate) availability_label: Option<&'static str>,
    /// ADR 0076 Decision 7: the row error and the two removal actions of a
    /// track with an unconfirmed "removed from feed" mark.
    pub(crate) removed_from_feed: Option<super::playlist_rss_check::PlaylistRemovedFromFeedDisplay>,
    pub(crate) duration_label: String,
    pub(crate) thumb_url: Option<String>,
    pub(crate) controls: PlaylistTrackControlsDisplay,
    /// The selection facts of the row (ADR 0084 Decision 10, packet 025).
    pub(crate) selection: RowSelectionVm,
}

impl PlaylistTrackRowDisplay {
    /// Applies the selection facts of the row (packet 025). In
    /// `Selecting`, the checkbox shows, and the drag handle, the drop
    /// target and the row menu hide (ADR 0083 task 007, decision D12).
    #[must_use]
    pub(crate) fn with_selection(mut self, selection: RowSelectionVm) -> Self {
        self.controls.reorder_visible = !selection.checkbox_visible;
        if selection.checkbox_visible {
            self.controls.menu = None;
        }
        self.selection = selection;
        self
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PlaylistDetailActionsDisplay {
    pub(crate) rename_button_id: String,
    pub(crate) rename_label: &'static str,
    pub(crate) rename_a11y_label: &'static str,
    pub(crate) rename_input_id: String,
    pub(crate) rename_input_placeholder: &'static str,
    pub(crate) rename_save_button_id: String,
    pub(crate) rename_save_label: &'static str,
    pub(crate) rename_save_a11y_label: &'static str,
    pub(crate) rename_cancel_button_id: String,
    pub(crate) rename_cancel_label: &'static str,
    pub(crate) rename_cancel_a11y_label: &'static str,
    pub(crate) delete_button_id: String,
    pub(crate) delete_label: &'static str,
    pub(crate) delete_a11y_label: &'static str,
    /// The confirmation that "Delete…" opens (ADR 0101 Decision 5, ADR 0084
    /// task 030 decision D3).
    pub(crate) delete_confirmation: PlaylistDeleteConfirmation,
    /// ADR 0076 Decision 2: the "Check RSS" action with typed availability.
    pub(crate) check_rss: super::playlist_rss_check::PlaylistCheckRssActionDisplay,
    pub(crate) show_cue: crate::view_models::release_page::TrackRowMenuItemVm,
}

impl PlaylistDetailActionsDisplay {
    pub(crate) fn rename_input_placeholder() -> &'static str {
        label("library-playlist-rename-placeholder")
    }

    /// The buttons of the page bar from left to right. "Delete…" is the
    /// leftmost button, and a larger space follows it (musicindex ADR 0064
    /// R-ACT-8).
    pub(crate) const PAGE_BAR_ORDER: [PlaylistPageBarAction; 4] = [
        PlaylistPageBarAction::Delete,
        PlaylistPageBarAction::Rename,
        PlaylistPageBarAction::CheckRss,
        PlaylistPageBarAction::ShowCue,
    ];
}

/// One button of the page bar of a playlist.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PlaylistPageBarAction {
    /// "Delete…". It opens the delete confirmation.
    Delete,
    /// "Rename".
    Rename,
    /// "Check RSS" (ADR 0076 Decision 2).
    CheckRss,
    /// Loads or replaces the stored Show cue.
    ShowCue,
}

#[cfg(test)]
mod playlist_page_bar_tests {
    use super::{PlaylistDetailActionsDisplay, PlaylistPageBarAction};
    use crate::view_models::button_row::{adr_0064_violation, ButtonRowRole};

    /// musicindex ADR 0064 R-ACT-8: "Delete…" is the leftmost button of the
    /// page bar of a playlist.
    #[test]
    fn adr_0064_r_act_8_playlist_page_bar_puts_delete_first() {
        let roles: Vec<ButtonRowRole> = PlaylistDetailActionsDisplay::PAGE_BAR_ORDER
            .iter()
            .map(|action| match action {
                PlaylistPageBarAction::Delete => ButtonRowRole::Destructive,
                PlaylistPageBarAction::Rename
                | PlaylistPageBarAction::CheckRss
                | PlaylistPageBarAction::ShowCue => ButtonRowRole::Other,
            })
            .collect();
        if let Some(violation) = adr_0064_violation(&roles) {
            panic!("{violation} Change `PlaylistDetailActionsDisplay::PAGE_BAR_ORDER`.");
        }
    }
}

/// The texts of the delete confirmation of a playlist (ADR 0101 Decision 5,
/// ADR 0084 task 030 decision D3).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PlaylistDeleteConfirmation {
    pub(crate) title: String,
    pub(crate) message: String,
    pub(crate) cancel_button_id: &'static str,
    pub(crate) cancel_label: &'static str,
    pub(crate) cancel_a11y_label: &'static str,
    pub(crate) confirm_button_id: &'static str,
    pub(crate) confirm_label: &'static str,
    pub(crate) confirm_a11y_label: String,
}

/// The delete confirmation of the playlist `name` with `entries` entries.
#[must_use]
pub(crate) fn playlist_delete_confirmation(
    name: &str,
    entries: usize,
) -> PlaylistDeleteConfirmation {
    PlaylistDeleteConfirmation {
        title: message("library-playlist-delete-title", &[("name", name.into())]),
        message: message(
            "library-playlist-delete-detail",
            &[("count", entries.into())],
        ),
        cancel_button_id: "playlist-delete-cancel",
        cancel_label: label("library-removal-cancel"),
        cancel_a11y_label: label("library-playlist-delete-cancel-accessible"),
        confirm_button_id: "playlist-delete-confirm",
        confirm_label: label("library-playlist-delete-confirm"),
        confirm_a11y_label: message(
            "library-playlist-row-delete-accessible",
            &[("name", name.into())],
        ),
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PlaylistDetailHeaderDisplay {
    pub(crate) title: String,
}

impl<'a> PlaylistTrackRowVm<'a> {
    /// Construct a row VM from a borrowed track and its position in
    /// the surrounding playlist.
    ///
    /// Used by both the eager projection (`PlaylistDetailVm::track_rows`)
    /// and the paged screen path which materialises one row at a time
    /// from a [`super::paged_playlist_detail::PagedPlaylistDetailVm`].
    #[must_use]
    pub(crate) const fn new(track: &'a TrackRow, position: usize, last_position: usize) -> Self {
        Self {
            track,
            position,
            last_position,
            work: TrackRowWork::Idle,
        }
    }

    /// The row with the work in progress on its track (ADR 0083 task 007).
    /// The work selects "Download" and "Remove from Library…" of the menu.
    #[must_use]
    pub(crate) const fn with_work(mut self, work: TrackRowWork) -> Self {
        self.work = work;
        self
    }

    #[must_use]
    pub(crate) fn track(&self) -> &TrackRow {
        self.track
    }

    #[must_use]
    pub(crate) fn position(&self) -> i64 {
        i64::try_from(self.position).unwrap_or(i64::MAX)
    }

    /// `"{n}."` where `n` is the 1-indexed position.
    #[must_use]
    pub(crate) fn position_label(&self) -> String {
        message(
            "library-playlist-track-position",
            &[("position", (self.position + 1).into())],
        )
    }

    /// Title with the legacy `"[untitled]"` fallback.
    #[must_use]
    pub(crate) fn title(&self) -> String {
        self.track
            .track_title
            .as_deref()
            .unwrap_or(label("library-track-untitled-compact"))
            .to_string()
    }

    /// Artist with the legacy `"Unknown"` fallback.
    #[must_use]
    pub(crate) fn artist(&self) -> String {
        self.track
            .artist_name
            .as_deref()
            .unwrap_or(label("library-playlist-track-unknown"))
            .to_string()
    }

    /// `"m:ss"` formatted duration, or `""` when the track has none.
    #[must_use]
    pub(crate) fn duration_label(&self) -> String {
        self.track
            .duration_seconds
            .map(fmt_duration)
            .unwrap_or_default()
    }

    /// Preferred thumbnail URL — `track_image_href` first, then
    /// `album_image_href`. Matches the legacy renderer's lookup order.
    #[must_use]
    pub(crate) fn thumb_url(&self) -> Option<&str> {
        self.track
            .track_image_href
            .as_deref()
            .or(self.track.album_image_href.as_deref())
    }

    #[must_use]
    pub(crate) fn is_available(&self) -> bool {
        self.track.is_in_library && self.track.local_path.is_some()
    }

    #[must_use]
    pub(crate) fn availability_label(&self) -> Option<&'static str> {
        (!self.is_available()).then_some(label("library-playlist-track-unavailable"))
    }

    #[must_use]
    pub(crate) fn can_move_up(&self) -> bool {
        self.position > 0
    }

    #[must_use]
    pub(crate) fn can_move_down(&self) -> bool {
        self.position < self.last_position
    }

    #[must_use]
    pub(crate) fn controls_display(&self, playlist_id: i64) -> PlaylistTrackControlsDisplay {
        let position = self.position;
        let track_id = self.track.id;
        PlaylistTrackControlsDisplay {
            row_id: format!("playlist-track-{track_id}-{position}"),
            row_body_id: format!("playlist-row-body-{playlist_id}-{position}"),
            drag_handle_id: format!("playlist-drag-handle-{playlist_id}-{position}"),
            drag_handle_a11y_label: label("library-playlist-track-drag-accessible"),
            menu: self.menu(playlist_id),
            checkbox_id: format!("playlist-checkbox-{playlist_id}-{position}"),
            reorder_visible: true,
        }
    }

    /// The row menu in the order of ADR 0083 task 007 decision D5. An item
    /// that cannot act is absent. "Remove from playlist" is not
    /// destructive (decision D6). "Remove from Library…" is last and
    /// destructive (decision D7).
    fn menu(&self, playlist_id: i64) -> Option<TrackRowMenuVm> {
        let row_id = format!("playlist-actions-{playlist_id}-{}", self.position);
        let title = self.title();
        let availability = LibraryTrackMenuAvailability::of(self.track, self.work);
        TrackRowMenuVm::project(&TrackRowMenuFacts {
            add_to_playlist: true,
            download: availability.download,
            inspect_sources: true,
            move_up: self.can_move_up(),
            move_down: self.can_move_down(),
            remove_from_playlist: true,
            remove: availability
                .remove
                .then_some(TrackRowRemoveLabel::RemoveFromLibrary),
            ..TrackRowMenuFacts::new(&row_id, &title, false)
        })
    }

    #[must_use]
    pub(crate) fn display(&self, playlist_id: i64) -> PlaylistTrackRowDisplay {
        let position = i64::try_from(self.position).unwrap_or(i64::MAX);
        PlaylistTrackRowDisplay {
            track_id: self.track.id,
            is_available: self.is_available(),
            position,
            position_label: self.position_label(),
            title: self.title(),
            artist: self.artist(),
            availability_label: self.availability_label(),
            removed_from_feed: None,
            duration_label: self.duration_label(),
            thumb_url: self.thumb_url().map(str::to_string),
            controls: self.controls_display(playlist_id),
            selection: RowSelectionVm::none(),
        }
    }
}

/// Display-ready projection of a playlist detail panel.
///
/// Borrow-only — constructed fresh each render and dropped before the
/// element tree is painted. The VM owns the duration roll-up,
/// detail-row composition, and per-track projections.
pub(crate) struct PlaylistDetailVm<'a> {
    playlist: &'a db::Playlist,
    tracks: &'a [TrackRow],
    text_filter: Option<String>,
    rss_check: Option<&'a crate::runtime::PlaylistRssCheckSnapshot>,
    show_cue_state: ShowCueMenuState,
}

impl<'a> PlaylistDetailVm<'a> {
    #[must_use]
    pub(crate) fn new(playlist: &'a db::Playlist, tracks: &'a [TrackRow]) -> Self {
        Self {
            playlist,
            tracks,
            text_filter: None,
            rss_check: None,
            show_cue_state: ShowCueMenuState::Empty,
        }
    }

    /// The header art of the playlist in the logo frame (ADR 0084 Decision
    /// 12): the first four images in playlist order. The image of a track
    /// is its own image, else its album image. A playlist gives no image of
    /// its own.
    #[must_use]
    pub(crate) fn collection_art(&self) -> CollectionArtVm {
        CollectionArtVm::resolve(
            None,
            self.tracks.iter().filter_map(|track| {
                track
                    .track_image_href
                    .as_deref()
                    .or(track.album_image_href.as_deref())
            }),
            CollectionKind::Playlist,
        )
    }

    /// Attach the playlist RSS check snapshot (ADR 0076 Decision 2).
    /// `None` means that the check actor is not available.
    #[must_use]
    pub(crate) fn with_rss_check(
        mut self,
        snapshot: Option<&'a crate::runtime::PlaylistRssCheckSnapshot>,
    ) -> Self {
        self.rss_check = snapshot;
        self
    }

    #[must_use]
    pub(crate) fn with_show_cue_state(mut self, state: ShowCueMenuState) -> Self {
        self.show_cue_state = state;
        self
    }

    /// The report of the latest RSS check of this playlist.
    #[must_use]
    pub(crate) fn rss_check_report(
        &self,
    ) -> Option<super::playlist_rss_check::PlaylistRssCheckReportDisplay> {
        super::playlist_rss_check::report(self.playlist.id, self.rss_check)
    }

    #[must_use]
    pub(crate) fn playlist_id(&self) -> i64 {
        self.playlist.id
    }

    #[must_use]
    pub(crate) fn page(self, scroll_id: &'static str) -> PlaylistDetailPageVm<'a> {
        PlaylistDetailPageVm::new(self, scroll_id)
    }

    #[must_use]
    pub(crate) fn header_display(&self) -> PlaylistDetailHeaderDisplay {
        PlaylistDetailHeaderDisplay {
            title: self.playlist.name.clone(),
        }
    }

    #[must_use]
    pub(crate) fn track_count(&self) -> usize {
        self.visible_tracks().len()
    }

    /// Sum of all track durations in seconds.
    #[must_use]
    pub(crate) fn total_duration_seconds(&self) -> i64 {
        self.visible_tracks()
            .into_iter()
            .filter_map(|(_, track)| track.duration_seconds)
            .sum()
    }

    /// `"41 min"`, or `"1 h 12 min"` from one hour (R-DATE-1 item 3), or
    /// `None` when the total is zero (no track has a known duration).
    #[must_use]
    pub(crate) fn total_duration_label(&self) -> Option<String> {
        fmt_total_time(self.total_duration_seconds())
    }

    /// Detail-grid rows in display order.
    #[must_use]
    pub(crate) fn detail_rows(&self) -> Vec<(String, String)> {
        let mut rows = vec![(
            label("library-playlist-detail-tracks").to_owned(),
            message(
                "library-playlist-detail-track-count",
                &[("count", self.track_count().into())],
            ),
        )];
        if let Some(duration) = self.total_duration_label() {
            rows.push((
                label("library-playlist-detail-duration").to_owned(),
                duration,
            ));
        }
        if self.playlist.created_at > 0 {
            if let Some(date) = fmt_date(self.playlist.created_at) {
                rows.push((label("library-playlist-detail-created").to_owned(), date));
            }
        }
        if self.playlist.updated_at > 0 {
            if let Some(date) = fmt_date(self.playlist.updated_at) {
                rows.push((label("library-playlist-detail-modified").to_owned(), date));
            }
        }
        if let Some(description) = self.playlist.description.as_deref().map(str::trim) {
            if !description.is_empty() {
                rows.push((
                    label("library-playlist-detail-description").to_owned(),
                    description.to_string(),
                ));
            }
        }
        rows
    }

    /// Empty-state message rendered in place of the track list.
    #[expect(
        clippy::unused_self,
        reason = "kept as a method for API symmetry with the other accessors"
    )]
    #[must_use]
    pub(crate) fn empty_message(&self) -> &'static str {
        label("library-playlist-empty")
    }

    #[must_use]
    pub(crate) fn actions_display(&self) -> PlaylistDetailActionsDisplay {
        let playlist_id = self.playlist_id();
        PlaylistDetailActionsDisplay {
            rename_button_id: format!("playlist-rename-{playlist_id}"),
            rename_label: label("library-playlist-rename"),
            rename_a11y_label: label("library-playlist-rename-accessible"),
            rename_input_id: format!("playlist-rename-input-{playlist_id}"),
            rename_input_placeholder: PlaylistDetailActionsDisplay::rename_input_placeholder(),
            rename_save_button_id: format!("playlist-rename-save-{playlist_id}"),
            rename_save_label: label("library-playlist-rename-save"),
            rename_save_a11y_label: label("library-playlist-rename-save-accessible"),
            rename_cancel_button_id: format!("playlist-rename-cancel-{playlist_id}"),
            rename_cancel_label: label("library-playlist-rename-cancel"),
            rename_cancel_a11y_label: label("library-playlist-rename-cancel-accessible"),
            delete_button_id: format!("playlist-delete-{playlist_id}"),
            delete_label: label("library-playlist-delete-open"),
            delete_a11y_label: label("library-playlist-delete-accessible"),
            delete_confirmation: playlist_delete_confirmation(
                &self.playlist.name,
                usize::try_from(self.playlist.track_count)
                    .unwrap_or(0)
                    .max(self.tracks.len()),
            ),
            check_rss: super::playlist_rss_check::PlaylistCheckRssActionDisplay::new(
                playlist_id,
                super::playlist_rss_check::availability(
                    playlist_id,
                    self.tracks.len(),
                    self.rss_check,
                ),
            ),
            show_cue: playlist_row_menu_with_cue(
                playlist_id,
                &self.playlist.name,
                false,
                false,
                self.show_cue_state,
            )
            .items
            .into_iter()
            .find(|item| item.action == TrackRowMenuAction::LoadShowCue)
            .expect("playlist cue action exists"),
        }
    }

    /// One [`PlaylistTrackRowVm`] per track, in stored order. Returns
    /// an empty vec when the playlist has no tracks (callers can use
    /// [`Self::is_empty`] to branch on the empty-state message).
    #[must_use]
    pub(crate) fn track_rows(&self) -> Vec<PlaylistTrackRowVm<'a>> {
        let last_position = self.tracks.len().saturating_sub(1);
        self.visible_tracks()
            .into_iter()
            .map(|(position, track)| PlaylistTrackRowVm::new(track, position, last_position))
            .collect()
    }

    /// Each visible track with its position, in stored order. The detail
    /// selection reads its rows in this order (packet 025).
    pub(crate) fn visible_tracks(&self) -> Vec<(usize, &'a TrackRow)> {
        self.tracks
            .iter()
            .enumerate()
            .filter(|(_, track)| {
                self.text_filter
                    .as_deref()
                    .is_none_or(|filter| track_row_matches_text_filter(track, filter))
            })
            .collect()
    }
}

/// `is_empty` has no caller outside tests of this type and its
/// `PlaylistDetailPageVm` wrapper: the playlist screen checks slot
/// emptiness instead. Compiled only for tests.
#[cfg(test)]
impl PlaylistDetailVm<'_> {
    #[must_use]
    pub(crate) fn is_empty(&self) -> bool {
        self.visible_tracks().is_empty()
    }
}

#[cfg(test)]
mod tests {
    /// The items of `rows`, with no heading and no status row.
    fn row_items(rows: Vec<DestinationListRowVm>) -> Vec<ArtistsListItemVm> {
        rows.into_iter().map(ArtistsListItemVm::Row).collect()
    }

    use super::*;
    use crate::view_models::name_level_page::NameLevelIndexState;
    use crate::view_models::publisher_page::{MatchedByNameFacts, PublisherPageVm};
    use crate::view_models::release_download_state::ReleaseDownloadState;

    #[test]
    fn adr_0162_library_count_messages_give_full_english_text() {
        let cases = [
            (
                "library-track-count",
                ["0 library tracks", "1 library track", "2 library tracks"],
            ),
            (
                "library-playlist-track-count",
                ["0 tracks", "1 track", "2 tracks"],
            ),
            ("library-playlist-detail-track-count", ["0", "1", "2"]),
            (
                "library-artist-row-in-library-count",
                ["0 in Library", "1 in Library", "2 in Library"],
            ),
            (
                "library-artist-row-library-by-name",
                [
                    "0 releases · by name",
                    "1 release · by name",
                    "2 releases · by name",
                ],
            ),
            (
                "library-artist-row-all-by-name",
                [
                    "0 in Library · by name",
                    "1 in Library · by name",
                    "2 in Library · by name",
                ],
            ),
            (
                "library-feed-update-apply",
                [
                    "Apply updates (0)",
                    "Apply updates (1)",
                    "Apply updates (2)",
                ],
            ),
            (
                "library-feed-change-count",
                ["0 feeds changed", "1 feed changed", "2 feeds changed"],
            ),
            (
                "library-feed-check-progress",
                [
                    "Checking 0 feeds...",
                    "Checking 1 feeds...",
                    "Checking 2 feeds...",
                ],
            ),
            (
                "library-feed-update-progress",
                [
                    "Applying updates to 0 feed(s)...",
                    "Applying updates to 1 feed(s)...",
                    "Applying updates to 2 feed(s)...",
                ],
            ),
            (
                "library-musicbrainz-lookup-progress",
                [
                    "MusicBrainz: album lookup for 0 tracks...",
                    "MusicBrainz: album lookup for 1 tracks...",
                    "MusicBrainz: album lookup for 2 tracks...",
                ],
            ),
            (
                "library-playlist-append-progress",
                [
                    "Downloading 0 tracks...",
                    "Downloading 1 track...",
                    "Downloading 2 tracks...",
                ],
            ),
            (
                "library-playlist-delete-detail",
                [
                    "It has 0 entries. The tracks stay in the Library.",
                    "It has 1 entry. The tracks stay in the Library.",
                    "It has 2 entries. The tracks stay in the Library.",
                ],
            ),
        ];
        for (key, texts) in cases {
            for (count, expected) in texts.into_iter().enumerate() {
                assert_eq!(message(key, &[("count", count.into())]), expected, "{key}");
            }
        }
        assert_eq!(feed_change_count_label(1_000), "1,000 feeds changed");
        for (position, expected) in [(0, "1."), (1, "2.")] {
            assert_eq!(
                PlaylistTrackRowVm::new(&row(), position, 1).position_label(),
                expected
            );
        }
    }

    #[test]
    fn adr_0162_library_reports_give_each_english_form() {
        let mut vm = LibraryViewModel::new();
        let intent = PlaylistAppendIntent {
            playlist_id: 1,
            track_ids: vec![7, 8],
            playlist_name: "Focus".to_owned(),
        };
        for (appended, downloaded, failed, expected) in [
            (0, 0, 2, "Added 0 of 2 to Focus; 2 failed"),
            (2, 0, 0, "Added 2 of 2 to Focus"),
            (2, 2, 0, "Added 2 of 2 to Focus (downloaded 2)"),
            (1, 1, 1, "Added 1 of 2 to Focus (downloaded 1); 1 failed"),
        ] {
            vm.finish_playlist_append(
                &intent,
                PlaylistAppendOutcome::new(appended, downloaded, failed),
            );
            assert_eq!(vm.status(), expected);
        }
        for (warning, expected) in [
            (None, "Downloaded track: song.mp3"),
            (
                Some("conversion failed"),
                "Downloaded track: song.mp3 — conversion failed",
            ),
        ] {
            vm.finish_track_subscribe(TrackSubscribeOutcome::new(
                "song.mp3",
                warning.map(str::to_owned),
            ));
            assert_eq!(vm.status(), expected);
        }
        for (count, expected) in [
            (0, "MusicBrainz: staged 0 edits across 0 tracks"),
            (1, "MusicBrainz: staged 1 edit across 1 tracks"),
            (2, "MusicBrainz: staged 2 edits across 2 tracks"),
        ] {
            vm.finish_musicbrainz_album_lookup(count, count);
            assert_eq!(vm.status(), expected);
            vm.begin_musicbrainz_album_track_stage(7, count, count);
            assert_eq!(
                vm.status(),
                format!("MusicBrainz: staging track {count}/{count} ...")
            );
        }
        for (outcome, expected) in [
            (FeedCheckRouteRepairOutcome::new(0, 0, 0, 0, 0, 0),
             "Checked 0 feeds; all feeds up to date; no route repairs needed"),
            (FeedCheckRouteRepairOutcome::new(1, 1, 1, 1, 1, 1),
             "Checked 1 feed; 1 feed changed; 1 feed update issue; repaired 1 route tag; 1 track needs payment routes from the feed owner; 1 failed"),
            (FeedCheckRouteRepairOutcome::new(2, 2, 2, 2, 2, 2),
             "Checked 2 feeds; 2 feeds changed; 2 feed update issues; repaired 2 route tags; 2 tracks need payment routes from the feed owner; 2 failed"),
            (FeedCheckRouteRepairOutcome::new(2, 0, 0, 0, 0, 2),
             "Checked 2 feeds; all feeds up to date; repaired 0 route tags; 0 tracks need payment routes from the feed owner; 2 failed"),
        ] {
            assert_eq!(feed_check_route_repair_message(outcome), expected);
        }
    }

    #[test]
    fn adr_0162_route_repair_reports_name_the_track_and_cause() {
        use BroadcastRouteRepairCompletionStatus::{Failed, NoRoutesUpstream, Repaired, Skipped};

        for (status, expected) in [
            (Repaired, "Repaired payment routes for track 7"),
            (
                NoRoutesUpstream,
                "The feed owner must add payment routes for track 7",
            ),
            (Skipped, "Payment routes already ready for track 7"),
            (
                Failed {
                    reason: "File is missing".to_owned(),
                },
                "Route repair failed for track 7: File is missing",
            ),
        ] {
            let completion = BroadcastRouteRepairCompletion::new(7, None, status);
            assert_eq!(
                broadcast_route_repair_completion_message(&completion),
                expected
            );
        }

        let row = ContentListRowDisplay::from_broadcast_readiness_track(
            &broadcast_readiness_track(
                7,
                "Night Drive",
                BroadcastReadinessState::NoRoutesUpstream,
                "No routes",
            ),
            false,
        );
        assert_eq!(
            row.secondary_text(),
            "Artist - The feed owner must add payment routes."
        );
        assert_eq!(
            row.a11y_label(),
            "Track: Night Drive. The feed owner must add payment routes."
        );
    }

    #[test]
    fn empty_show_cue_load_reports_that_the_cue_did_not_change() {
        let mut vm = LibraryViewModel::new();
        vm.report_empty_show_cue_load();
        assert_eq!(
            vm.status(),
            "The playlist has no tracks. The Show cue did not change."
        );
    }

    /// ADR 0089: the sidebar and the page read the view model, and the
    /// toolbar title reads the layout. The start page must be the same in
    /// both, or the sidebar shows Search under the title "Releases".
    #[test]
    fn adr_0089_view_model_starts_on_the_start_page_of_the_layout() {
        use crate::view_models::workspace::{
            FrameNavigationEntry, WorkspaceFrameKind, WorkspaceLayout,
        };

        let layout = WorkspaceLayout::default_layout();
        let content_list = layout
            .frames()
            .iter()
            .find(|frame| matches!(frame.kind(), WorkspaceFrameKind::ContentList))
            .expect("the default layout has a content list frame");
        let nav = layout
            .frame_nav(content_list.id())
            .expect("the content list frame has navigation");
        assert_eq!(
            nav.current(),
            &FrameNavigationEntry::Destination(LibraryViewModel::new().active_destination()),
        );
    }

    fn row() -> TrackRow {
        TrackRow {
            id: 0,
            feed_id: 0,
            feed_guid: None,
            item_guid: String::new(),
            track_title: None,
            artist_name: None,
            album_title: None,
            album_artist_name: None,
            track_number: None,
            disc_number: None,
            duration_seconds: None,
            enclosure_url: None,
            enclosure_type: None,
            track_image_href: None,
            is_in_library: false,
            feed_title: None,
            album_image_href: None,
            local_path: None,
            pub_date: None,
            explicit: None,
            transcript_url: None,
            media_candidates: Vec::new(),
        }
    }

    fn content_row(id: &str, source: ContentListRowSource) -> ContentListRowDisplay {
        ContentListRowDisplay::new(id, format!("{id} title"), format!("{id} secondary"), source)
    }

    fn broadcast_readiness_track(
        id: i64,
        title: &str,
        state: crate::application::queries::broadcast::BroadcastReadinessState,
        reason: &str,
    ) -> BroadcastReadinessTrack {
        BroadcastReadinessTrack {
            track_id: id,
            title: title.to_owned(),
            artist: Some("Artist".to_owned()),
            album: Some("Album".to_owned()),
            path: Some("/tmp/track.mp3".to_owned()),
            state,
            reason: reason.to_owned(),
        }
    }

    fn release_result(id: &str, label: &str, origin: SearchResultOrigin) -> FeedResultDisplay {
        FeedResultDisplay::new(id, label, origin).with_secondary_text("12 tracks")
    }

    fn track_result(id: &str, label: &str, origin: SearchResultOrigin) -> TrackResultDisplay {
        TrackResultDisplay::new(id, label, origin).with_secondary_text("Artist")
    }

    #[test]
    fn content_list_row_projects_release_result_contract() {
        let row = ContentListRowDisplay::from_release_result(release_result(
            "release-1",
            "Release",
            SearchResultOrigin::Index,
        ));

        assert_eq!(row.id, "release-1");
        assert_eq!(row.title(), "Release");
        assert_eq!(row.secondary_text(), "12 tracks");
        assert_eq!(row.entity_kind(), ContentListEntityKind::Release);
        // ADR 0084 Decision 5: with no loaded feed detail, the resolved
        // kind has no stated value and no loaded track, so it is Album.
        assert_eq!(
            row.entity_badge,
            ContentListEntityBadgeDisplay {
                kind: ContentListEntityKind::Release,
                label: "Album",
                a11y_label: "Entity type: Release",
            }
        );
        assert_eq!(
            row.library_badge,
            ContentListLibraryBadgeDisplay {
                state: ContentListLibraryBadgeState::NotInLibrary,
                label: None,
                a11y_label: "Library status: Not in library",
            }
        );
    }

    /// R7-03 (ADR 0084 Decision 5): a release row with one loaded track
    /// shows the badge label "Single". The badge kind, used for its color
    /// and its icon, stays `Release`.
    #[test]
    fn adr_0084_release_kind_r7_03_content_list_release_badge_names_the_kind() {
        let remote_feed = crate::views::FeedView {
            tracks: vec![crate::views::TrackView::default()],
            ..crate::views::FeedView::default()
        };
        let row = ContentListRowDisplay::from_release_result(
            release_result("release-1", "Release", SearchResultOrigin::Index)
                .with_remote_feed(remote_feed),
        );

        assert_eq!(
            row.entity_badge,
            ContentListEntityBadgeDisplay {
                kind: ContentListEntityKind::Release,
                label: "Single",
                a11y_label: "Entity type: Release",
            }
        );
    }

    #[test]
    fn content_list_row_projects_track_result_contract() {
        let row = ContentListRowDisplay::from_track_result(track_result(
            "track-1",
            "Track",
            SearchResultOrigin::Index,
        ));

        assert_eq!(row.id, "track-1");
        assert_eq!(row.title(), "Track");
        assert_eq!(row.secondary_text(), "Artist");
        assert_eq!(row.entity_kind(), ContentListEntityKind::Track);
        assert_eq!(
            row.entity_badge,
            ContentListEntityBadgeDisplay {
                kind: ContentListEntityKind::Track,
                label: "Track",
                a11y_label: "Entity type: Track",
            }
        );
        assert_eq!(
            row.library_badge,
            ContentListLibraryBadgeDisplay {
                state: ContentListLibraryBadgeState::NotInLibrary,
                label: None,
                a11y_label: "Library status: Not in library",
            }
        );
    }

    /// ADR 0084 Decision 8 (operator decision of 2026-10-16): with the
    /// three-state filter gone, every mixed row kind shows regardless of
    /// its source.
    #[test]
    fn adr_0084_discover_r6_05_shows_every_row_regardless_of_source() {
        let page = ContentListPageVm::new(vec![
            ContentListRowDisplay::from_release_result(release_result(
                "release",
                "Release",
                SearchResultOrigin::Library,
            )),
            ContentListRowDisplay::from_track_result(track_result(
                "track",
                "Track",
                SearchResultOrigin::Index,
            )),
        ]);

        assert_eq!(
            page.visible_row_ids(),
            ["release", "track"],
            "every mixed row kind must show, library and index alike"
        );
    }

    #[test]
    fn content_list_page_vm_shows_library_and_index_rows_with_state_labels() {
        let page = ContentListPageVm::new(vec![
            content_row("library", ContentListRowSource::Library),
            content_row("index", ContentListRowSource::Index),
        ]);

        assert_eq!(
            page.cached_rows().len(),
            2,
            "cached rows should preserve every row"
        );
        assert_eq!(
            page.visible_rows()
                .iter()
                .map(|row| (row.id.as_str(), row.state_label))
                .collect::<Vec<_>>(),
            [("library", None), ("index", Some("New"))],
            "every row should show with VM-owned state labels"
        );
    }

    #[test]
    fn content_list_page_vm_set_text_filter_updates_visible_rows() {
        let mut page = ContentListPageVm::new(vec![
            ContentListRowDisplay::new(
                "library",
                "Local Mix",
                "Aphex Twin",
                ContentListRowSource::Library,
            ),
            ContentListRowDisplay::new(
                "index",
                "Remote Feed",
                "Detroit Techno",
                ContentListRowSource::Index,
            ),
        ]);

        page.set_text_filter(Some("  techno  ".to_string()));

        assert_eq!(page.text_filter(), Some("techno"));
        assert_eq!(
            page.visible_row_ids(),
            ["index"],
            "text filter should match display-owned secondary row text"
        );

        page.set_text_filter(Some("   ".to_string()));

        assert_eq!(page.text_filter(), None);
        assert_eq!(
            page.visible_row_ids(),
            ["library", "index"],
            "whitespace-only text filter should clear filtering"
        );
    }

    #[test]
    fn content_list_page_vm_replace_rows_preserves_text_filter() {
        let mut page =
            ContentListPageVm::new(vec![content_row("library", ContentListRowSource::Library)]);
        page.set_text_filter(Some("next".to_string()));

        page.replace_rows(vec![
            content_row("next-library", ContentListRowSource::Library),
            content_row("next-index", ContentListRowSource::Index),
        ]);

        assert_eq!(page.text_filter(), Some("next"));
        assert_eq!(
            page.visible_row_ids(),
            ["next-library", "next-index"],
            "row refresh should preserve the frame-local text filter"
        );
    }

    #[test]
    fn content_list_page_vm_projects_track_rows_from_membership_source() {
        let mut local = row();
        local.id = 1;
        local.track_title = Some("Local Track".into());
        local.artist_name = Some("Local Artist".into());
        local.is_in_library = true;
        let mut remote = row();
        remote.id = 2;
        remote.feed_title = Some("Remote Feed".into());
        remote.album_title = Some("Remote Album".into());

        let tracks = vec![local, remote];
        let page = ContentListPageVm::from_tracks(&tracks);

        let visible_rows = page.visible_rows();
        assert_eq!(visible_rows.len(), 2, "both tracks must show together");
        assert_eq!(visible_rows[0].id, "1");
        assert_eq!(visible_rows[0].title(), "Local Track");
        assert_eq!(visible_rows[0].secondary_text(), "Local Artist");
        assert_eq!(visible_rows[0].entity_kind(), ContentListEntityKind::Track);
        assert_eq!(visible_rows[0].source, ContentListRowSource::Library);
        assert_eq!(
            visible_rows[0].library_badge.state,
            ContentListLibraryBadgeState::InLibrary,
            "TrackRow.is_in_library should project local rows as library content"
        );

        assert_eq!(visible_rows[1].id, "2");
        assert_eq!(visible_rows[1].title(), "Remote Feed");
        assert_eq!(visible_rows[1].secondary_text(), "Remote Album");
        assert_eq!(visible_rows[1].entity_kind(), ContentListEntityKind::Track);
        assert_eq!(visible_rows[1].source, ContentListRowSource::Index);
        assert_eq!(
            visible_rows[1].library_badge.state,
            ContentListLibraryBadgeState::NotInLibrary,
            "non-library TrackRow values should project remote rows as index content"
        );
    }

    #[test]
    fn content_list_rows_from_tree_carry_album_artwork() {
        let rows = content_list_rows_from_tree(&library_tree());
        let row = rows
            .iter()
            .find(|row| row.id == "1")
            .expect("projected row with album artwork");

        assert_eq!(
            row.thumbnail_href(),
            Some("https://img.test/saw.jpg"),
            "Situational ADR 0062 content-list artwork guard: tree-derived rows should carry AlbumNode image_href into the shared row contract"
        );
    }

    /// R6a (ADR 0084 Decisions 4 and 8, operator decision of 2026-10-16):
    /// the release page's row projection gives every track of the
    /// release, library and index alike. The release page reads no list
    /// filter.
    #[test]
    fn adr_0084_discover_r6a_release_page_shows_every_track() {
        let mut local = row();
        local.id = 1;
        local.is_in_library = true;
        let mut remote = row();
        remote.id = 2;
        remote.is_in_library = false;
        let album = AlbumNode {
            name: "Selected Ambient Works".into(),
            feed_id: Some(10),
            feed_guid: Some("saw-guid".into()),
            feed_url: Some("https://example.test/saw.xml".into()),
            language: None,
            description: None,
            image_href: None,
            named_feeds: Vec::new(),
            identity_facts: LocalIdentityFacts::default(),
            metadata_facts: Box::<FeedMetadataFacts>::default(),
            stored_values: None,
            tracks: vec![local, remote],
        };

        assert_eq!(
            album.release_track_rows().len(),
            2,
            "the release page must show every track, library and index alike"
        );
    }

    #[test]
    fn number_prefix_renders_only_when_present() {
        assert_eq!(LibraryTrackRowVm::new(&row(), None).number_prefix(), "");
        let mut r = row();
        r.track_number = Some(7);
        assert_eq!(LibraryTrackRowVm::new(&r, None).number_prefix(), "7. ");
    }

    #[test]
    fn duration_suffix_pads_seconds_below_ten() {
        let mut r = row();
        r.duration_seconds = Some(65);
        assert_eq!(
            LibraryTrackRowVm::new(&r, None).duration_suffix(),
            "  (1:05)"
        );
    }

    #[test]
    fn duration_suffix_is_empty_when_absent() {
        assert_eq!(LibraryTrackRowVm::new(&row(), None).duration_suffix(), "");
    }

    #[test]
    fn description_state_projects_auto_threshold_boundary() {
        assert_eq!(
            DescriptionState::project(DESCRIPTION_AUTO_COLLAPSE_LINES),
            DescriptionState::AutoExpanded
        );
        assert!(DescriptionState::project(DESCRIPTION_AUTO_COLLAPSE_LINES).is_visible());
        assert_eq!(
            DescriptionState::project(DESCRIPTION_AUTO_COLLAPSE_LINES + 1),
            DescriptionState::AutoCollapsed
        );
        assert!(!DescriptionState::project(DESCRIPTION_AUTO_COLLAPSE_LINES + 1).is_visible());
    }

    #[test]
    fn display_description_text_trims_empty_without_inference() {
        assert_eq!(display_description_text(None), None);
        assert_eq!(display_description_text(Some("   ")), None);
        assert_eq!(display_description_text(Some("...")), Some("..."));
        assert_eq!(
            display_description_text(Some("  real description  ")),
            Some("real description")
        );
        assert_eq!(description_line_count(Some("...")), 1);
    }

    #[test]
    fn description_state_toggle_moves_to_user_variants() {
        assert_eq!(
            DescriptionState::AutoCollapsed.toggle(),
            DescriptionState::UserExpanded
        );
        assert_eq!(
            DescriptionState::AutoExpanded.toggle(),
            DescriptionState::UserCollapsed
        );
        assert_eq!(
            DescriptionState::UserCollapsed.toggle(),
            DescriptionState::UserExpanded
        );
        assert_eq!(
            DescriptionState::UserExpanded.toggle(),
            DescriptionState::UserCollapsed
        );
    }

    #[test]
    fn description_state_user_variants_are_sticky_on_reproject() {
        assert_eq!(
            DescriptionState::UserCollapsed.project_sticky(1),
            DescriptionState::UserCollapsed
        );
        assert_eq!(
            DescriptionState::UserExpanded.project_sticky(20),
            DescriptionState::UserExpanded
        );
        assert_eq!(
            DescriptionState::AutoExpanded.project_sticky(6),
            DescriptionState::AutoCollapsed
        );
    }

    /// R13-01 (ADR 0084 task 013): `DescriptionDisclosureDisplay::project`
    /// gives the four cases of the design table.
    #[test]
    fn adr_0084_index_page_r13_01_description_disclosure_display_projects_four_cases() {
        let long = "word ".repeat(100);
        let short = "A short description.";

        let long_visible =
            DescriptionDisclosureDisplay::project(&long, DescriptionState::AutoExpanded);
        assert!(!long_visible.collapsed);
        assert_eq!(long_visible.body, Some(long.clone()));
        assert!(long_visible.show_more.is_none());

        let long_collapsed =
            DescriptionDisclosureDisplay::project(&long, DescriptionState::AutoCollapsed);
        assert!(long_collapsed.collapsed);
        let preview = long_collapsed
            .body
            .expect("a long, collapsed description shows a preview");
        assert!(preview.len() < long.len());
        assert_eq!(
            long_collapsed.show_more,
            Some(DescriptionShowMoreDisplay {
                label: "Show more",
                a11y_label: "Show the full description",
            })
        );

        let short_visible =
            DescriptionDisclosureDisplay::project(short, DescriptionState::UserExpanded);
        assert!(!short_visible.collapsed);
        assert_eq!(short_visible.body, Some(short.to_string()));
        assert!(short_visible.show_more.is_none());

        let short_collapsed =
            DescriptionDisclosureDisplay::project(short, DescriptionState::UserCollapsed);
        assert!(short_collapsed.collapsed);
        assert_eq!(short_collapsed.body, None);
        assert!(short_collapsed.show_more.is_none());
    }

    /// R13-02 (ADR 0084 task 013): the preview of a long description ends
    /// with "…", cuts at a word boundary, keeps a multi-byte character
    /// whole, and is shorter than the full text.
    #[test]
    fn adr_0084_index_page_r13_02_preview_cuts_at_word_boundary_and_keeps_multi_byte_chars() {
        // "é" is a two-byte UTF-8 character. The budget cut must fall on a
        // character boundary and on a word boundary, never inside "é".
        let long = "é ".repeat(300);

        let display = DescriptionDisclosureDisplay::project(&long, DescriptionState::AutoCollapsed);
        let body = display
            .body
            .expect("a long, collapsed description shows a preview");

        assert!(body.ends_with('…'), "preview must end with an ellipsis");
        assert!(
            body.chars().count() < long.chars().count(),
            "preview must be shorter than the full text"
        );
        let without_ellipsis = body.trim_end_matches('…');
        assert!(
            long.starts_with(without_ellipsis),
            "preview must be a prefix of the full text"
        );
        assert!(
            without_ellipsis.ends_with('é'),
            "preview must keep a multi-byte character whole, not split"
        );
    }

    /// R13-03 (ADR 0084 task 013): `description_line_count` counts a
    /// single 600-character paragraph as more than
    /// `DESCRIPTION_AUTO_COLLAPSE_LINES` lines, and a short paragraph as 1.
    #[test]
    fn adr_0084_index_page_r13_03_description_line_count_estimates_wrapped_lines() {
        let long = "a".repeat(600);
        assert!(description_line_count(Some(&long)) > DESCRIPTION_AUTO_COLLAPSE_LINES);

        let short = "a".repeat(10);
        assert_eq!(description_line_count(Some(&short)), 1);
    }

    /// R13-04 (ADR 0084 task 013): the Index description state of a feed
    /// GUID starts from `DescriptionState::project` and changes with each
    /// toggle, through a pure function with no GPUI.
    #[test]
    fn adr_0084_index_page_r13_04_keyed_description_state_is_sticky_per_key() {
        let mut states: BTreeMap<String, DescriptionState> = BTreeMap::new();
        let long = "a".repeat(600);

        assert_eq!(
            keyed_description_state(&states, "feed-a", &long),
            DescriptionState::AutoCollapsed
        );

        toggle_keyed_description_state(&mut states, "feed-a", &long);
        assert_eq!(
            keyed_description_state(&states, "feed-a", "short"),
            DescriptionState::UserExpanded
        );
        assert_eq!(
            keyed_description_state(&states, "feed-b", "short"),
            DescriptionState::AutoExpanded
        );
    }

    #[test]
    fn track_inspector_state_starts_with_no_expanded_panels() {
        let state = LibraryTrackInspectorState::default();

        assert!(state.inspector_expanded_panels.is_empty());
        assert_eq!(state.description_state, DescriptionState::AutoExpanded);
        assert!(!state.is_panel_expanded(InspectorPanelKind::CompareId3));
        assert!(!state.is_panel_expanded(InspectorPanelKind::MusicBrainz));
    }

    #[test]
    fn track_inspector_state_expands_collapses_and_toggles_panels() {
        let mut state = LibraryTrackInspectorState::new(6);

        assert_eq!(state.description_state, DescriptionState::AutoCollapsed);
        state.expand_panel(InspectorPanelKind::CompareId3);
        assert!(state.is_panel_expanded(InspectorPanelKind::CompareId3));
        state.collapse_panel(InspectorPanelKind::CompareId3);
        assert!(!state.is_panel_expanded(InspectorPanelKind::CompareId3));

        state.toggle_panel(InspectorPanelKind::MusicBrainz);
        assert!(state.is_panel_expanded(InspectorPanelKind::MusicBrainz));
        state.toggle_panel(InspectorPanelKind::MusicBrainz);
        assert!(!state.is_panel_expanded(InspectorPanelKind::MusicBrainz));

        state.project_description(1);
        assert_eq!(state.description_state, DescriptionState::AutoExpanded);
    }

    /// R83-46 and ADR 0089 Decision 8: the Inspect Sources sheet is closed
    /// by default. It opens, stays open through an update of the track
    /// state, and closes.
    /// ADR 0089 Decision 8: a pending request opens the sheet once, when its
    /// own track mounts.
    #[test]
    fn inspect_sources_request_opens_the_sheet_once_on_its_mount() {
        let mut pending = Some(5);
        assert!(!take_inspect_sources_request(&mut pending, 6));
        assert_eq!(pending, Some(5));
        assert!(take_inspect_sources_request(&mut pending, 5));
        assert_eq!(pending, None);
        assert!(!take_inspect_sources_request(&mut pending, 5));
    }

    #[test]
    fn inspect_sources_sheet_opens_closes_and_stays_open_on_update() {
        let mut state = LibraryTrackInspectorState::default();
        assert!(!state.display(true).inspect_sources_open());

        state.expand_panel(InspectorPanelKind::Sources);
        assert!(state.display(true).inspect_sources_open());

        // An update of the track state while the sheet is open keeps it open.
        state.toggle_description();
        state.project_description(4);
        state.expand_panel(InspectorPanelKind::MusicBrainz);
        assert!(state.display(true).inspect_sources_open());

        state.collapse_panel(InspectorPanelKind::Sources);
        assert!(!state.display(true).inspect_sources_open());
    }

    #[test]
    fn track_inspector_predicates_follow_download_state() {
        assert!(!compare_id3_enabled(false));
        assert!(!musicbrainz_enabled(false));
        assert!(compare_id3_enabled(true));
        assert!(musicbrainz_enabled(true));

        let mut state = LibraryTrackInspectorState::default();
        state.expand_panel(InspectorPanelKind::CompareId3);
        state.toggle_description();
        let display = state.display(false);

        assert_eq!(
            display.inspector_expanded_panels,
            [InspectorPanelKind::CompareId3].into()
        );
        assert_eq!(display.description_state, DescriptionState::UserCollapsed);
        assert!(!display.compare_id3_enabled);
        assert!(!display.musicbrainz_enabled);
        assert!(!display.show_compare_id3_panel());
        assert!(!display.show_musicbrainz_panel());
        assert_eq!(
            display.compare_id3_tooltip_text(),
            Some("Download track to enable")
        );
        assert_eq!(
            display.musicbrainz_tooltip_text(),
            Some("Download track to enable")
        );

        let downloaded = state.display(true);
        assert!(downloaded.show_compare_id3_panel());
        assert_eq!(downloaded.compare_id3_tooltip_text(), None);
    }

    #[test]
    fn library_track_row_vm_owns_title_artist_and_album_fallbacks() {
        let mut r = row();
        let vm = LibraryTrackRowVm::new(&r, None);
        assert_eq!(vm.display_title(), "Untitled");
        assert_eq!(vm.compact_title(), "[untitled]");
        assert_eq!(vm.display_artist(), "Unknown Artist");
        assert_eq!(vm.display_album(), "Unknown Album");

        r.feed_title = Some("Feed Title".into());
        let vm = LibraryTrackRowVm::new(&r, None);
        assert_eq!(vm.display_title(), "Feed Title");
        assert_eq!(vm.display_album(), "Feed Title");

        r.track_title = Some("Track Title".into());
        r.artist_name = Some("Artist".into());
        r.album_artist_name = Some("Album Artist".into());
        r.album_title = Some("Album".into());
        let vm = LibraryTrackRowVm::new(&r, None);
        assert_eq!(vm.display_title(), "Track Title");
        assert_eq!(vm.compact_title(), "Track Title");
        assert_eq!(vm.display_artist(), "Album Artist");
        assert_eq!(vm.display_album(), "Album");
    }

    #[test]
    fn library_track_row_vm_primary_action_follows_membership_and_busy_state() {
        let mut r = row();
        let vm = LibraryTrackRowVm::new(&r, None);
        let action = vm.primary_action_vm(TrackRowWork::Idle);
        assert_eq!(
            action.kind,
            crate::view_models::entity_detail::EntityActionKind::Download
        );
        assert_eq!(action.label, "Download");
        assert!(action.enabled);

        let action = vm.primary_action_vm(TrackRowWork::Downloading);
        assert_eq!(action.label, "Downloading...");
        assert!(!action.enabled);

        r.is_in_library = true;
        let vm = LibraryTrackRowVm::new(&r, None);
        let action = vm.primary_action_vm(TrackRowWork::Idle);
        assert_eq!(
            action.kind,
            crate::view_models::entity_detail::EntityActionKind::Remove
        );
        assert_eq!(action.label, "Remove");
        assert!(action.enabled);

        let action = vm.primary_action_vm(TrackRowWork::Removing);
        assert_eq!(action.label, "Removing...");
        assert!(!action.enabled);
    }

    #[test]
    fn library_track_row_vm_projects_row_and_toggle_ids() {
        let mut r = row();
        r.id = 42;

        assert_eq!(
            LibraryTrackRowVm::new(&r, None).row_display(),
            LibraryTrackRowDisplay {
                row_id: "album-track-42".into(),
                toggle_button_id: "lib-toggle-42".into(),
                state_label: Some("New"),
            }
        );

        r.is_in_library = true;
        assert_eq!(
            LibraryTrackRowVm::new(&r, None).row_display().state_label,
            None
        );
    }

    #[test]
    fn library_track_row_vm_projects_shared_primary_action() {
        let mut r = row();
        r.id = 42;
        let vm = LibraryTrackRowVm::new(&r, None);
        let action = vm.primary_action_vm(TrackRowWork::Idle);
        assert_eq!(
            action.target,
            EntityActionTarget::Track(TrackRef::LocalTrackId(42))
        );
        assert_eq!(
            action.kind,
            crate::view_models::entity_detail::EntityActionKind::Download
        );
        assert_eq!(
            action.tone,
            crate::view_models::entity_detail::EntityActionTone::Secondary
        );

        r.is_in_library = true;
        let vm = LibraryTrackRowVm::new(&r, None);
        let action = vm.primary_action_vm(TrackRowWork::Idle);
        assert_eq!(
            action.kind,
            crate::view_models::entity_detail::EntityActionKind::Remove
        );
        assert_eq!(
            action.tone,
            crate::view_models::entity_detail::EntityActionTone::DestructiveQuiet
        );
        assert!(action.enabled);

        let action = vm.primary_action_vm(TrackRowWork::Removing);
        assert_eq!(action.label, "Removing...");
        assert!(!action.enabled);
    }

    #[test]
    fn library_track_row_vm_local_path_does_not_change_row_action_text() {
        let mut r = row();
        r.local_path = Some(crate::library_path::LibraryRelativePath::for_test(
            "music/track.mp3",
        ));
        let vm = LibraryTrackRowVm::new(&r, None);
        assert_eq!(vm.primary_action_vm(TrackRowWork::Idle).label, "Download");
    }

    fn playlist(name: &str) -> db::Playlist {
        db::Playlist {
            id: 1,
            name: name.into(),
            description: None,
            track_count: 0,
            created_at: 0,
            updated_at: 0,
            position: 0,
        }
    }

    #[test]
    fn playlist_detail_vm_reports_empty_state() {
        let pl = playlist("Mix");
        let vm = PlaylistDetailVm::new(&pl, &[]);
        assert!(vm.is_empty());
        assert_eq!(vm.track_count(), 0);
        assert_eq!(vm.total_duration_seconds(), 0);
        assert_eq!(vm.total_duration_label(), None);
        assert_eq!(vm.detail_rows(), vec![("Tracks".into(), "0".into())]);
        assert_eq!(
            vm.header_display(),
            PlaylistDetailHeaderDisplay {
                title: "Mix".into()
            }
        );
    }

    #[test]
    fn playlist_detail_vm_projects_rename_and_delete_controls() {
        let mut pl = playlist("Mix");
        pl.id = 42;
        let vm = PlaylistDetailVm::new(&pl, &[]);

        assert_eq!(
            vm.actions_display(),
            PlaylistDetailActionsDisplay {
                rename_button_id: "playlist-rename-42".into(),
                rename_label: "Rename",
                rename_a11y_label: "Rename playlist",
                rename_input_id: "playlist-rename-input-42".into(),
                rename_input_placeholder: "Playlist name",
                rename_save_button_id: "playlist-rename-save-42".into(),
                rename_save_label: "Save",
                rename_save_a11y_label: "Save playlist name",
                rename_cancel_button_id: "playlist-rename-cancel-42".into(),
                rename_cancel_label: "Cancel",
                rename_cancel_a11y_label: "Cancel playlist rename",
                delete_button_id: "playlist-delete-42".into(),
                delete_label: "Delete…",
                delete_a11y_label: "Delete playlist",
                delete_confirmation: playlist_delete_confirmation("Mix", 0),
                check_rss: crate::view_models::playlist_rss_check::PlaylistCheckRssActionDisplay {
                    button_id: "playlist-check-rss-42".into(),
                    label: "Check RSS",
                    a11y_label: "The RSS check is not available because the background runtime did not start",
                    availability: crate::view_models::playlist_rss_check::PlaylistRssCheckAvailability::RuntimeUnavailable,
                    enabled: false,
                },
                show_cue: playlist_row_menu_with_cue(
                    42,
                    "Mix",
                    false,
                    false,
                    ShowCueMenuState::Empty,
                )
                .items
                .into_iter()
                .find(|item| item.action == TrackRowMenuAction::LoadShowCue)
                .expect("cue action"),
            }
        );
        let actions = PlaylistDetailVm::new(&pl, &[])
            .with_show_cue_state(ShowCueMenuState::ReplaceUnavailable)
            .actions_display();
        assert_eq!(actions.show_cue.label, "Replace Show Cue");
        assert!(actions.show_cue.disabled);
    }

    /// R30-05 (ADR 0101 Decision 5): "Delete…" opens a confirmation. The
    /// title holds the playlist name, and the body holds the entry count.
    #[test]
    fn adr_0084_music_open_defects_r30_05_playlist_delete_confirmation() {
        let mut pl = playlist("Road mix");
        pl.id = 42;
        pl.track_count = 12;
        let actions = PlaylistDetailVm::new(&pl, &[]).actions_display();
        assert_eq!(actions.delete_label, "Delete…");
        assert_eq!(actions.delete_a11y_label, "Delete playlist");
        let confirmation = actions.delete_confirmation;
        assert_eq!(confirmation.title, "Delete the playlist \"Road mix\"?");
        assert_eq!(
            confirmation.message,
            "It has 12 entries. The tracks stay in the Library."
        );
        assert_eq!(confirmation.confirm_label, "Delete");
        assert_eq!(confirmation.cancel_label, "Cancel");
        assert_eq!(
            playlist_delete_confirmation("One", 1).message,
            "It has 1 entry. The tracks stay in the Library."
        );
    }

    /// R1-13: the "Check RSS" action is unavailable during a run and for an
    /// empty playlist (ADR 0076 Decision 2).
    #[test]
    fn adr_0076_playlist_check_action_unavailable_while_running_or_empty() {
        use crate::runtime::playlist_rss_check::test_support::running_snapshot;
        use crate::view_models::playlist_rss_check::PlaylistRssCheckAvailability;

        let mut pl = playlist("Show");
        pl.id = 7;
        let tracks = vec![row()];
        let idle = crate::runtime::PlaylistRssCheckSnapshot::default();
        let running = running_snapshot(7);

        let action = PlaylistDetailVm::new(&pl, &tracks)
            .with_rss_check(Some(&idle))
            .actions_display()
            .check_rss;
        assert_eq!(action.availability, PlaylistRssCheckAvailability::Available);
        assert!(action.enabled);

        let vm = PlaylistDetailVm::new(&pl, &tracks).with_rss_check(Some(&running));
        let action = vm.actions_display().check_rss;
        assert_eq!(action.availability, PlaylistRssCheckAvailability::Running);
        assert!(!action.enabled);
        let report = vm.rss_check_report().expect("running report");
        assert!(report.running);
        assert_eq!(report.rows.len(), 1);

        let action = PlaylistDetailVm::new(&pl, &[])
            .with_rss_check(Some(&idle))
            .actions_display()
            .check_rss;
        assert_eq!(
            action.availability,
            PlaylistRssCheckAvailability::EmptyPlaylist
        );
        assert!(!action.enabled);
    }

    #[test]
    fn playlist_detail_vm_total_duration_uses_minutes_below_an_hour() {
        let pl = playlist("Mix");
        let mut t1 = row();
        t1.duration_seconds = Some(125); // 2:05
        let mut t2 = row();
        t2.duration_seconds = Some(180); // 3:00
        let tracks = [t1, t2];
        let vm = PlaylistDetailVm::new(&pl, &tracks);
        assert_eq!(vm.total_duration_seconds(), 305);
        assert_eq!(vm.total_duration_label().as_deref(), Some("5 min"));
    }

    #[test]
    fn playlist_detail_vm_total_duration_switches_to_hours_after_60_minutes() {
        let pl = playlist("Mix");
        let mut t = row();
        // 1h 23m == 4980 sec
        t.duration_seconds = Some(4980);
        let tracks = [t];
        let vm = PlaylistDetailVm::new(&pl, &tracks);
        assert_eq!(vm.total_duration_label().as_deref(), Some("1 h 23 min"));
    }

    #[test]
    fn playlist_detail_vm_total_duration_is_none_when_no_track_has_seconds() {
        let pl = playlist("Mix");
        let tracks = [row(), row()];
        let vm = PlaylistDetailVm::new(&pl, &tracks);
        assert_eq!(vm.total_duration_label(), None);
        assert_eq!(vm.detail_rows().len(), 1);
    }

    #[test]
    fn playlist_detail_vm_detail_rows_include_duration_when_known() {
        let pl = playlist("Mix");
        let mut t = row();
        t.duration_seconds = Some(60);
        let tracks = [t];
        let vm = PlaylistDetailVm::new(&pl, &tracks);
        let rows = vm.detail_rows();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0], ("Tracks".into(), "1".into()));
        assert_eq!(rows[1], ("Duration".into(), "1 min".into()));
    }

    #[test]
    fn playlist_detail_vm_detail_rows_omit_sentinel_dates_and_blank_description() {
        let mut pl = playlist("Mix");
        pl.created_at = 0;
        pl.updated_at = -1;
        pl.description = Some("   ".into());
        let vm = PlaylistDetailVm::new(&pl, &[]);

        assert_eq!(vm.detail_rows(), vec![("Tracks".into(), "0".into())]);
    }

    #[test]
    fn playlist_detail_vm_detail_rows_include_formatted_local_metadata() {
        let mut pl = playlist("Mix");
        pl.created_at = 1_712_275_200;
        pl.updated_at = 1_715_040_000;
        pl.description = Some("  Weekend listening  ".into());
        let vm = PlaylistDetailVm::new(&pl, &[]);

        assert_eq!(
            vm.detail_rows(),
            vec![
                ("Tracks".into(), "0".into()),
                ("Created".into(), "Apr 5, 2024".into()),
                ("Modified".into(), "May 7, 2024".into()),
                ("Description".into(), "Weekend listening".into()),
            ]
        );
    }

    #[test]
    fn playlist_track_row_vm_applies_title_and_artist_fallbacks() {
        let pl = playlist("Mix");
        let tracks = [row()];
        let vm = PlaylistDetailVm::new(&pl, &tracks);
        let rows = vm.track_rows();
        assert_eq!(rows[0].title(), "[untitled]");
        assert_eq!(rows[0].artist(), "Unknown");
        assert_eq!(rows[0].duration_label(), "");
        assert_eq!(rows[0].position_label(), "1.");
    }

    #[test]
    fn playlist_track_row_vm_move_enable_rules_at_boundaries() {
        let pl = playlist("Mix");
        let tracks = [row(), row(), row()];
        let vm = PlaylistDetailVm::new(&pl, &tracks);
        let rows = vm.track_rows();
        assert!(!rows[0].can_move_up());
        assert!(rows[0].can_move_down());
        assert!(rows[1].can_move_up());
        assert!(rows[1].can_move_down());
        assert!(rows[2].can_move_up());
        assert!(!rows[2].can_move_down());
    }

    fn playlist_menu_actions(
        controls: &PlaylistTrackControlsDisplay,
    ) -> Vec<crate::view_models::release_page::TrackRowMenuAction> {
        controls
            .menu
            .as_ref()
            .map(|menu| menu.items.iter().map(|item| item.action).collect())
            .unwrap_or_default()
    }

    #[test]
    fn playlist_track_row_vm_reorder_menu_availability_tracks_boundaries() {
        use crate::view_models::release_page::TrackRowMenuAction::{MoveDown, MoveUp};
        let pl = playlist("Mix");
        let tracks = [row(), row(), row()];
        let vm = PlaylistDetailVm::new(&pl, &tracks);
        let rows = vm.track_rows();

        let first = playlist_menu_actions(&rows[0].controls_display(pl.id));
        assert!(!first.contains(&MoveUp));
        assert!(first.contains(&MoveDown));

        let middle = playlist_menu_actions(&rows[1].controls_display(pl.id));
        assert!(middle.contains(&MoveUp));
        assert!(middle.contains(&MoveDown));

        let last = playlist_menu_actions(&rows[2].controls_display(pl.id));
        assert!(last.contains(&MoveUp));
        assert!(!last.contains(&MoveDown));
    }

    #[test]
    fn playlist_track_row_vm_controls_display_projects_ids_labels_and_availability() {
        let pl = playlist("Mix");
        let mut t1 = row();
        t1.id = 42;
        t1.is_in_library = true;
        t1.local_path = Some(crate::library_path::LibraryRelativePath::for_test("x"));
        let mut t2 = row();
        t2.id = 43;
        let tracks = [t1, t2];
        let vm = PlaylistDetailVm::new(&pl, &tracks);
        let rows = vm.track_rows();

        let controls = rows[0].controls_display(7);
        assert_eq!(controls.row_id, "playlist-track-42-0");
        assert_eq!(controls.row_body_id, "playlist-row-body-7-0");
        assert_eq!(controls.drag_handle_id, "playlist-drag-handle-7-0");
        assert_eq!(
            controls.drag_handle_a11y_label,
            "Drag to reorder playlist track"
        );
        assert_eq!(controls.checkbox_id, "playlist-checkbox-7-0");
        assert!(controls.reorder_visible);
        let menu = controls.menu.expect("a row in Normal has a menu");
        assert_eq!(menu.id, "playlist-actions-7-0-menu");

        let second = rows[1].controls_display(7);
        let actions = playlist_menu_actions(&second);
        assert!(actions.contains(&crate::view_models::release_page::TrackRowMenuAction::MoveUp));
        assert!(!actions.contains(&crate::view_models::release_page::TrackRowMenuAction::MoveDown));
    }

    #[test]
    fn playlist_track_row_vm_display_projects_row_text_media_and_controls() {
        let mut pl = playlist("Mix");
        pl.id = 7;
        let mut t = row();
        t.id = 42;
        t.is_in_library = true;
        t.track_title = Some("Song".into());
        t.artist_name = Some("Artist".into());
        t.duration_seconds = Some(125);
        t.track_image_href = Some("track".into());
        t.local_path = Some(crate::library_path::LibraryRelativePath::for_test("x"));
        let tracks = [t, row()];
        let vm = PlaylistDetailVm::new(&pl, &tracks);
        let rows = vm.track_rows();
        let display = rows[0].display(pl.id);

        assert_eq!(
            display,
            PlaylistTrackRowDisplay {
                track_id: rows[0].track().id,
                is_available: true,
                position: 0,
                position_label: "1.".into(),
                title: "Song".into(),
                artist: "Artist".into(),
                availability_label: None,
                removed_from_feed: None,
                duration_label: "2:05".into(),
                thumb_url: Some("track".into()),
                controls: rows[0].controls_display(pl.id),
                selection: RowSelectionVm::none(),
            }
        );
    }

    /// R25-09: in `Selecting`, the checkbox shows and `reorder_visible` is
    /// false. In `Normal`, the opposite.
    #[test]
    fn adr_0084_playlist_selection_r25_09_reorder_follows_the_mode() {
        let pl = playlist("Mix");
        let tracks = [row()];
        let vm = PlaylistDetailVm::new(&pl, &tracks);
        let display = || vm.track_rows()[0].display(pl.id);

        let selecting =
            display().with_selection(RowSelectionVm::for_row("Song", true, false, true));
        assert!(selecting.selection.checkbox_visible);
        assert!(!selecting.controls.reorder_visible);

        let normal = display().with_selection(RowSelectionVm::for_row("Song", false, false, false));
        assert!(!normal.selection.checkbox_visible);
        assert!(normal.controls.reorder_visible);
        assert!(display().controls.reorder_visible);
    }

    #[test]
    fn playlist_track_row_vm_marks_out_of_library_rows_unavailable() {
        let pl = playlist("Mix");
        let mut t = row();
        t.id = 42;
        t.local_path = Some(crate::library_path::LibraryRelativePath::for_test("x"));
        let tracks = [t];
        let vm = PlaylistDetailVm::new(&pl, &tracks);
        let row = &vm.track_rows()[0];
        let display = row.display(pl.id);

        assert!(!row.is_available());
        assert_eq!(row.availability_label(), Some("Unavailable"));
        assert!(!display.is_available);
        assert_eq!(display.availability_label, Some("Unavailable"));
    }

    #[test]
    fn playlist_track_row_vm_marks_missing_local_files_unavailable() {
        let pl = playlist("Mix");
        let mut t = row();
        t.id = 42;
        t.is_in_library = true;
        let tracks = [t];
        let vm = PlaylistDetailVm::new(&pl, &tracks);
        let row = &vm.track_rows()[0];
        let display = row.display(pl.id);

        assert!(!row.is_available());
        assert_eq!(row.availability_label(), Some("Unavailable"));
        assert!(!display.is_available);
        assert_eq!(display.availability_label, Some("Unavailable"));
    }

    #[test]
    fn playlist_track_row_vm_thumb_prefers_track_image_then_album_image() {
        let pl = playlist("Mix");
        let mut t1 = row();
        t1.track_image_href = Some("track".into());
        t1.album_image_href = Some("album".into());
        let mut t2 = row();
        t2.album_image_href = Some("album-only".into());
        let tracks = [t1, t2];
        let vm = PlaylistDetailVm::new(&pl, &tracks);
        let rows = vm.track_rows();
        assert_eq!(rows[0].thumb_url(), Some("track"));
        assert_eq!(rows[1].thumb_url(), Some("album-only"));
    }

    fn library_tree() -> LibraryTree {
        let mut rhubarb = row();
        rhubarb.id = 1;
        rhubarb.track_title = Some("Rhubarb".into());
        rhubarb.is_in_library = true;
        let mut cliffs = row();
        cliffs.id = 2;
        cliffs.track_title = Some("Cliffs".into());
        cliffs.is_in_library = true;
        let mut windowlicker = row();
        windowlicker.id = 3;
        windowlicker.track_title = Some("Windowlicker".into());
        windowlicker.is_in_library = true;
        let mut tri_repetae = row();
        tri_repetae.id = 4;
        tri_repetae.is_in_library = true;

        LibraryTree {
            artists: vec![
                ArtistNode {
                    name: "Aphex Twin".into(),
                    albums: vec![
                        AlbumNode {
                            name: "Selected Ambient Works".into(),
                            feed_id: Some(10),
                            feed_guid: Some("saw-guid".into()),
                            feed_url: Some("https://example.test/saw.xml".into()),
                            language: None,
                            description: None,
                            image_href: Some("https://img.test/saw.jpg".into()),
                            named_feeds: Vec::new(),
                            identity_facts: LocalIdentityFacts::default(),
                            metadata_facts: Box::<FeedMetadataFacts>::default(),
                            stored_values: None,
                            tracks: vec![rhubarb, cliffs],
                        },
                        AlbumNode {
                            name: "Windowlicker".into(),
                            feed_id: Some(20),
                            feed_guid: None,
                            feed_url: None,
                            language: None,
                            description: None,
                            image_href: None,
                            named_feeds: Vec::new(),
                            identity_facts: LocalIdentityFacts::default(),
                            metadata_facts: Box::<FeedMetadataFacts>::default(),
                            stored_values: None,
                            tracks: vec![windowlicker],
                        },
                    ],
                },
                ArtistNode {
                    name: "Autechre".into(),
                    albums: vec![AlbumNode {
                        name: "Tri Repetae".into(),
                        feed_id: Some(30),
                        feed_guid: None,
                        feed_url: None,
                        language: None,
                        description: None,
                        image_href: None,
                        named_feeds: Vec::new(),
                        identity_facts: LocalIdentityFacts::default(),
                        metadata_facts: Box::<FeedMetadataFacts>::default(),
                        stored_values: None,
                        tracks: vec![tri_repetae],
                    }],
                },
            ],
        }
    }

    #[test]
    fn album_detail_vm_has_active_musicbrainz_when_any_track_pending_or_processing() {
        let mut tracks = [row(), row(), row()];
        tracks[0].id = 10;
        tracks[1].id = 20;
        tracks[2].id = 30;
        let mut mb: BTreeMap<i64, MbTrackStatus> = BTreeMap::new();
        mb.insert(10, MbTrackStatus::Done(2));
        let vm = LibraryAlbumDetailVm::new(&tracks, &mb);
        assert!(!vm.has_active_musicbrainz());
        mb.insert(20, MbTrackStatus::Pending);
        let vm = LibraryAlbumDetailVm::new(&tracks, &mb);
        assert!(vm.has_active_musicbrainz());
        mb.insert(20, MbTrackStatus::Processing);
        let vm = LibraryAlbumDetailVm::new(&tracks, &mb);
        assert!(vm.has_active_musicbrainz());
        mb.insert(20, MbTrackStatus::Skipped);
        let vm = LibraryAlbumDetailVm::new(&tracks, &mb);
        assert!(!vm.has_active_musicbrainz());
    }

    #[test]
    fn library_view_model_updates_album_identity_facts_by_feed_id() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(library_tree());
        let facts = LocalIdentityFacts {
            source_links: vec![crate::views::IdentityLinkFact {
                link_type: Some("website".into()),
                url: Some("https://example.test/saw".into()),
                ..crate::views::IdentityLinkFact::default()
            }],
            source_ids: vec![crate::views::IdentityIdFact {
                scheme: Some("nostr_npub".into()),
                value: Some("npub1saw".into()),
                ..crate::views::IdentityIdFact::default()
            }],
        };

        assert!(vm.update_album_identity_facts(10, &facts));
        let album = &vm.tree().artists[0].albums[0];
        assert_eq!(
            album.identity_facts.source_links[0].url.as_deref(),
            Some("https://example.test/saw")
        );
        assert_eq!(
            album.identity_facts.source_ids[0].value.as_deref(),
            Some("npub1saw")
        );
    }

    #[test]
    fn library_view_model_updates_album_metadata_facts_by_feed_id() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(library_tree());
        let facts = FeedMetadataFacts {
            publisher_text: Some("Example Publisher".into()),
            release_kind: Some("album".into()),
            release_date: Some(1_700_000_000),
            language: Some("en".into()),
            explicit: Some(true),
            description: Some("Fact description".into()),
            ..FeedMetadataFacts::default()
        };

        assert!(vm.update_album_metadata_facts(10, &facts));
        let album = &vm.tree().artists[0].albums[0];
        assert_eq!(
            album.metadata_facts.publisher_text.as_deref(),
            Some("Example Publisher")
        );
        assert_eq!(album.metadata_facts.release_kind.as_deref(), Some("album"));
        assert_eq!(album.metadata_facts.release_date, Some(1_700_000_000));
        assert_eq!(album.metadata_facts.language.as_deref(), Some("en"));
        assert_eq!(album.metadata_facts.explicit, Some(true));
        assert_eq!(
            album.metadata_facts.description.as_deref(),
            Some("Fact description")
        );
    }

    #[test]
    fn library_view_model_updates_album_description_by_feed_id() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(library_tree());

        assert!(vm.update_album_description(10, Some("Source description")));
        let album = &vm.tree().artists[0].albums[0];
        assert_eq!(album.description.as_deref(), Some("Source description"));
    }

    /// R34-03 (ADR 0084 task 034): the hydration result reaches
    /// `AlbumNode::named_feeds` of the matching tree album, the field the
    /// singles join rule and the Artists list image read.
    #[test]
    fn adr_0084_task_034_update_album_named_feeds_by_feed_id() {
        use crate::view_models::named_feeds::NamedFeed;
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(library_tree());
        let named_feeds = vec![NamedFeed {
            feed_guid: "haleen-guid".into(),
            title: Some("Haleen".into()),
            position: Some(0),
            role: Some("artist".into()),
            role_agreement: Some("both".into()),
            feed_rel: None,
            album_rel: None,
            confirmed: true,
            image_url: Some("https://example.test/haleen.jpg".into()),
        }];

        assert!(vm.update_album_named_feeds(10, &named_feeds));
        let album = &vm.tree().artists[0].albums[0];
        assert_eq!(album.named_feeds, named_feeds);
        assert!(!vm.update_album_named_feeds(999, &named_feeds));
    }

    /// R3-04 (ADR 0084 Decision 4): the content-list view model gives a
    /// `TrackKey` open target for a Library track row, and gives no track
    /// key for an Index release row's id.
    #[test]
    fn adr_0084_track_r3_04_content_list_track_row_key_is_typed_by_row_kind() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(library_tree());

        let rhubarb = &vm.tree().artists[0].albums[0].tracks[0];
        let rhubarb_key = rhubarb.track_key();
        assert_eq!(
            vm.content_list_track_row_key(&rhubarb.id.to_string()),
            Some(rhubarb_key),
            "a Library track row must give its TrackKey"
        );
        assert_eq!(
            vm.content_list_track_row_key("index-feed:saw-guid"),
            None,
            "an Index release row id must not parse as a track id"
        );

        // A release row with a numeric id is never a track row, even when a
        // Library track has that id (orchestrator review, 2026-10-11).
        let page = ContentListPageVm::new(vec![ContentListRowDisplay::from_release_result(
            release_result(
                &rhubarb.id.to_string(),
                "Release",
                SearchResultOrigin::Library,
            ),
        )]);
        assert!(
            !page.is_library_track_row(&rhubarb.id.to_string()),
            "a release row must not open a track page"
        );
    }

    // ADR 0083 task 007: the list and playlist row actions.

    fn menu_items(
        menu: Option<&TrackRowMenuVm>,
    ) -> Vec<crate::view_models::release_page::TrackRowMenuAction> {
        menu.map(|menu| menu.items.iter().map(|item| item.action).collect())
            .unwrap_or_default()
    }

    fn downloaded_track(id: i64, title: &str) -> TrackRow {
        let mut track = row();
        track.id = id;
        track.track_title = Some(title.into());
        track.is_in_library = true;
        track.local_path = Some(crate::library_path::LibraryRelativePath::for_test("x"));
        track
    }

    const ALL_WORK: [TrackRowWork; 4] = [
        TrackRowWork::Idle,
        TrackRowWork::Queued,
        TrackRowWork::Downloading,
        TrackRowWork::Removing,
    ];

    /// R83-7-01 (ADR 0101 Decision 6, task 007 decision D5): a downloaded
    /// idle track in the middle of a playlist gives each item in order.
    #[test]
    fn adr_0083_list_row_actions_r83_7_01_playlist_menu_order() {
        use crate::view_models::release_page::TrackRowMenuAction::{
            AddToPlaylist, InspectSources, MoveDown, MoveUp, Remove, RemoveFromPlaylist,
        };
        let track = downloaded_track(42, "Face Pale");
        let controls = PlaylistTrackRowVm::new(&track, 1, 2).controls_display(7);
        assert_eq!(
            menu_items(controls.menu.as_ref()),
            vec![
                AddToPlaylist,
                InspectSources,
                MoveUp,
                MoveDown,
                RemoveFromPlaylist,
                Remove
            ]
        );
        let labels: Vec<_> = controls
            .menu
            .expect("a row in Normal has a menu")
            .items
            .iter()
            .map(|item| item.label.clone())
            .collect();
        assert_eq!(
            labels,
            vec![
                "Add to Playlist",
                "Inspect Sources",
                "Move Up",
                "Move Down",
                "Remove from Playlist",
                "Remove from Library\u{2026}",
            ]
        );
    }

    /// ADR 0089 packet 010: a row that a copy of a public playlist made has
    /// no file, so its menu keeps "Download" (ADR 0101 Decision 6), and it
    /// has no "Remove from Library…".
    #[test]
    fn adr_0089_copy_to_my_playlists_copied_row_keeps_download() {
        use crate::view_models::release_page::TrackRowMenuAction::{Download, Remove};
        let mut copied = row();
        copied.id = 77;
        copied.is_in_library = false;
        copied.local_path = None;
        copied.track_title = Some("Copied".into());
        let items = menu_items(
            PlaylistTrackRowVm::new(&copied, 0, 1)
                .controls_display(7)
                .menu
                .as_ref(),
        );
        assert!(items.contains(&Download));
        assert!(!items.contains(&Remove));
    }

    /// R83-7-02 (decision D5): the first row has no "Move up", the last row
    /// has no "Move down", and a track that is not downloaded gives
    /// "Download" and no "Remove from Library…".
    #[test]
    fn adr_0083_list_row_actions_r83_7_02_playlist_menu_absent_items() {
        use crate::view_models::release_page::TrackRowMenuAction::{
            Download, MoveDown, MoveUp, Remove,
        };
        let track = downloaded_track(42, "Face Pale");
        let first = menu_items(
            PlaylistTrackRowVm::new(&track, 0, 2)
                .controls_display(7)
                .menu
                .as_ref(),
        );
        assert!(!first.contains(&MoveUp));
        assert!(first.contains(&MoveDown));
        let last = menu_items(
            PlaylistTrackRowVm::new(&track, 2, 2)
                .controls_display(7)
                .menu
                .as_ref(),
        );
        assert!(last.contains(&MoveUp));
        assert!(!last.contains(&MoveDown));

        let mut remote = row();
        remote.id = 43;
        remote.track_title = Some("Remote".into());
        let remote = menu_items(
            PlaylistTrackRowVm::new(&remote, 1, 2)
                .controls_display(7)
                .menu
                .as_ref(),
        );
        assert!(remote.contains(&Download));
        assert!(!remote.contains(&Remove));
    }

    /// R83-7-03 (decisions D6 and D7): "Remove from playlist" is not
    /// destructive. "Remove from Library…" is last and destructive, and
    /// its accessibility label names the track.
    #[test]
    fn adr_0083_list_row_actions_r83_7_03_remove_items() {
        use crate::view_models::release_page::TrackRowMenuAction::{Remove, RemoveFromPlaylist};
        let track = downloaded_track(42, "Face Pale");
        let menu = PlaylistTrackRowVm::new(&track, 1, 2)
            .controls_display(7)
            .menu
            .expect("a row in Normal has a menu");
        let from_playlist = menu
            .items
            .iter()
            .find(|item| item.action == RemoveFromPlaylist)
            .expect("\"Remove from playlist\" shows");
        assert!(!from_playlist.destructive);
        assert!(!from_playlist.label.ends_with('\u{2026}'));
        let last = menu.items.last().expect("the menu has items");
        assert_eq!(last.action, Remove);
        assert!(last.destructive);
        assert!(last.label.ends_with('\u{2026}'));
        assert_eq!(last.a11y_label, "Remove Face Pale from the Library\u{2026}");
        assert_eq!(
            menu.items.iter().filter(|item| item.destructive).count(),
            1,
            "only \"Remove from Library…\" is destructive"
        );
    }

    /// R83-7-04 (decision D7): "Remove from Library…" and "Download" are
    /// absent while a job or a removal runs.
    #[test]
    fn adr_0083_list_row_actions_r83_7_04_work_hides_download_and_remove() {
        use crate::view_models::release_page::TrackRowMenuAction::{Download, Remove};
        let downloaded = downloaded_track(42, "Face Pale");
        let mut remote = row();
        remote.id = 43;
        for work in [
            TrackRowWork::Queued,
            TrackRowWork::Downloading,
            TrackRowWork::Removing,
        ] {
            for track in [&downloaded, &remote] {
                let items = menu_items(
                    PlaylistTrackRowVm::new(track, 1, 2)
                        .with_work(work)
                        .controls_display(7)
                        .menu
                        .as_ref(),
                );
                assert!(!items.contains(&Download), "{work:?}");
                assert!(!items.contains(&Remove), "{work:?}");
            }
        }
    }

    /// R83-7-05 (decision D8): the "Add to playlist" choices of a playlist
    /// row do not hold the open playlist.
    #[test]
    fn adr_0083_list_row_actions_r83_7_05_choices_leave_out_open_playlist() {
        let mut open = playlist("Open");
        open.id = 7;
        let mut other = playlist("Other");
        other.id = 8;
        let ids: Vec<_> = playlist_row_add_choices(&[open, other], 7)
            .into_iter()
            .map(|option| option.id)
            .collect();
        assert_eq!(ids, vec![8]);
    }

    /// R83-7-07 (decision D12): in `Selecting`, the playlist row has no
    /// menu and no drag handle. In `Normal`, it has a menu.
    #[test]
    fn adr_0083_list_row_actions_r83_7_07_selection_mode_hides_the_menu() {
        let track = downloaded_track(42, "Face Pale");
        let display = || PlaylistTrackRowVm::new(&track, 0, 1).display(7);
        let selecting =
            display().with_selection(RowSelectionVm::for_row("Face Pale", true, false, true));
        assert!(selecting.controls.menu.is_none());
        assert!(!selecting.controls.reorder_visible);
        let normal =
            display().with_selection(RowSelectionVm::for_row("Face Pale", false, false, false));
        assert!(normal.controls.menu.is_some());
        assert!(normal.controls.reorder_visible);
    }

    /// R83-7-08 (decision D9): a Tracks list row gives the items of task
    /// 006 decision D2 for each pair of `is_in_library` and the work. A row
    /// with no track key gives no menu.
    #[test]
    fn adr_0083_list_row_actions_r83_7_08_tracks_list_menu() {
        use crate::view_models::release_page::TrackRowMenuAction::{
            AddToPlaylist, Download, InspectSources, Remove,
        };
        for in_library in [true, false] {
            for work in ALL_WORK {
                let mut track = downloaded_track(42, "Face Pale");
                track.is_in_library = in_library;
                let menu = content_list_track_menu("42", "Face Pale", &track, work, None);
                let idle = work == TrackRowWork::Idle;
                let mut expected = vec![AddToPlaylist];
                if !in_library && idle {
                    expected.push(Download);
                }
                expected.push(InspectSources);
                if in_library && idle {
                    expected.push(Remove);
                }
                assert_eq!(
                    menu_items(menu.as_ref()),
                    expected,
                    "in_library {in_library}, {work:?}"
                );
                if let Some(remove) = menu
                    .iter()
                    .flat_map(|menu| &menu.items)
                    .find(|item| item.action == Remove)
                {
                    assert_eq!(remove.label, "Remove\u{2026}");
                    assert!(remove.destructive);
                }
            }
        }

        let mut vm = LibraryViewModel::new();
        vm.replace_tree(library_tree());
        vm.content_list_page = ContentListPageVm::new(vec![
            ContentListRowDisplay::from_track(&vm.tree().artists[0].albums[0].tracks[0]),
            ContentListRowDisplay::from_release_result(release_result(
                "index-feed:saw-guid",
                "Release",
                SearchResultOrigin::Index,
            )),
        ]);
        let rows =
            vm.content_list_rows_with_selection(&ListSelection::new(), SelectionMode::Normal, true);
        assert!(rows[0].menu.is_some(), "a Library track row has a menu");
        assert!(
            rows[1].menu.is_none(),
            "a row with no track key has no menu"
        );
        assert!(rows.iter().all(|row| row.fix.is_none()));
    }

    /// R83-7-09 (decision D10): each Inbox row gives its one fix
    /// and its menu. The menu never holds a fix.
    #[test]
    fn adr_0083_list_row_actions_r83_7_09_inbox_row_fix_and_menu() {
        use crate::application::queries::broadcast::BroadcastReadinessState as State;
        use crate::view_models::release_page::TrackRowMenuAction::{InspectSources, Remove};
        let track = downloaded_track(9, "Gone Song");
        for state in [
            State::Ready,
            State::NoRouteTag,
            State::NoRoutesUpstream,
            State::NotDownloaded,
            State::FileMissing,
            State::RouteOutOfDate,
            State::RemovedFromFeed,
        ] {
            let row = ContentListRowDisplay::from_broadcast_readiness_track(
                &broadcast_readiness_track(9, "Gone Song", state, "Reason."),
                false,
            );
            let fix = row.fix.as_ref().map(|fix| (fix.kind, fix.label.as_str()));
            let expected_fix = match state {
                State::NoRouteTag => Some((
                    ContentListRowActionKind::RepairBroadcastRoutes { track_id: 9 },
                    "Fix routes",
                )),
                State::RemovedFromFeed => Some((
                    ContentListRowActionKind::ConfirmRemovedFromFeed { track_id: 9 },
                    "Confirm",
                )),
                _ => None,
            };
            assert_eq!(fix, expected_fix, "{state:?}");

            let menu = content_list_track_menu(
                &row.id,
                row.title(),
                &track,
                TrackRowWork::Idle,
                Some(state),
            );
            let expected_menu = if state == State::RemovedFromFeed {
                vec![InspectSources, Remove]
            } else {
                vec![InspectSources]
            };
            assert_eq!(menu_items(menu.as_ref()), expected_menu, "{state:?}");
            if let Some(remove) = menu
                .iter()
                .flat_map(|menu| &menu.items)
                .find(|item| item.action == Remove)
            {
                assert_eq!(remove.label, "Remove from Library\u{2026}");
                assert!(remove.destructive);
            }
        }
    }

    /// R83-7-11 (decision D12): in `Selecting`, each Tracks and Needs
    /// attention row has no menu and no fix.
    #[test]
    fn adr_0083_list_row_actions_r83_7_11_selection_mode_hides_menu_and_fix() {
        use crate::application::queries::broadcast::BroadcastReadinessState as State;
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(library_tree());
        let rhubarb = vm.tree().artists[0].albums[0].tracks[0].clone();
        let cliffs = vm.tree().artists[0].albums[0].tracks[1].clone();
        let mut inbox_row = ContentListRowDisplay::from_broadcast_readiness_track(
            &broadcast_readiness_track(cliffs.id, "Cliffs", State::NoRouteTag, "Reason."),
            false,
        );
        inbox_row.source = ContentListRowSource::Library;
        vm.content_list_page =
            ContentListPageVm::new(vec![ContentListRowDisplay::from_track(&rhubarb), inbox_row]);
        let normal =
            vm.content_list_rows_with_selection(&ListSelection::new(), SelectionMode::Normal, true);
        assert!(normal.iter().all(|row| row.menu.is_some()));
        assert!(normal[1].fix.is_some());
        let selecting = vm.content_list_rows_with_selection(
            &ListSelection::new(),
            SelectionMode::Selecting,
            true,
        );
        for row in &selecting {
            assert!(row.menu.is_none(), "{}", row.id);
            assert!(row.fix.is_none(), "{}", row.id);
        }
    }

    #[test]
    fn library_view_model_starts_with_no_selection_or_operation_in_flight() {
        let vm = LibraryViewModel::new();
        assert_eq!(vm.selected_id, None);
        assert_eq!(vm.selected_playlist_id, None);
        assert_eq!(vm.hovered_thumb_url, None);
        assert_eq!(vm.busy, BusyItems::default());
        assert!(vm.status().is_empty());
        assert!(!vm.creating_playlist);
    }

    #[test]
    fn library_view_model_starts_with_empty_snapshots_and_idle_feed_update() {
        let vm = LibraryViewModel::new();
        assert!(vm.tree().artists.is_empty());
        assert!(vm.playlists().is_empty());
        assert!(vm.snapshot.playlist_tracks.is_empty());
        assert!(vm.mb_status().is_empty());
        assert!(vm.snapshot.staged_musicbrainz.is_empty());
        assert!(vm.snapshot.in_flight_feed_checks.is_empty());
        assert_eq!(vm.feed_update_state().phase, FeedUpdatePhase::Idle);
        assert!(vm.feed_update_state().status_message.is_none());
        assert!(vm.feed_update_state().stale.is_empty());
    }

    /// ADR 0089 Decision 3: the Inbox shows the readiness track rows, and the
    /// sidebar count sums its items (tracks, then the tag update files).
    #[test]
    fn adr_0089_inbox_report_replaces_the_track_rows_and_counts_them() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(library_tree());
        let report = BroadcastReadinessReport {
            summary: crate::application::queries::broadcast::BroadcastReadinessSummary {
                ready: 1,
                no_route_tag: 1,
                no_routes_upstream: 0,
                file_missing: 1,
                not_downloaded: 0,
                ..Default::default()
            },
            tracks: vec![
                broadcast_readiness_track(
                    7,
                    "Missing Routes",
                    crate::application::queries::broadcast::BroadcastReadinessState::NoRouteTag,
                    "Embedded Podcast Value Routes tag is missing.",
                ),
                broadcast_readiness_track(
                    8,
                    "Missing File",
                    crate::application::queries::broadcast::BroadcastReadinessState::FileMissing,
                    "Recorded local file is missing.",
                ),
            ],
        };

        vm.show_inbox_report(&report, &[]);

        assert_eq!(
            vm.content_list_page.source(),
            ContentListPageSource::BroadcastReadiness
        );
        let rows = vm.content_list_page.visible_rows();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].title(), "Missing Routes");
        assert_eq!(rows[0].state_label, Some("Missing routes"));
        assert!(rows[0].fix.is_some());
        assert!(!rows[0].accepts_row_click());
        assert_eq!(rows[1].title(), "Missing File");
        assert_eq!(rows[1].state_label, Some("Missing file"));
        assert!(rows[1].fix.is_none());
        assert!(!rows[1].accepts_row_click());
    }

    /// ADR 0089 Decision 3, Answer 3: the tracks of the show playlist come
    /// first, in its sequence, and the other tracks follow in their present
    /// sequence.
    #[test]
    fn adr_0089_inbox_rows_put_the_show_playlist_tracks_first() {
        let mut vm = LibraryViewModel::new();
        let report = inbox_report(&[(1, "Rhubarb"), (2, "Cliffs"), (3, "Windowlicker")]);

        vm.show_inbox_report(&report, &[3, 1]);

        assert_eq!(vm.content_list_page.visible_row_ids(), ["3", "1", "2"]);
    }

    /// ADR 0089 Decision 3, Answer 3: with no session, no track has the
    /// priority, and the present sequence holds.
    #[test]
    fn adr_0089_inbox_rows_keep_the_present_sequence_with_no_session() {
        let mut vm = LibraryViewModel::new();
        let report = inbox_report(&[(1, "Rhubarb"), (2, "Cliffs"), (3, "Windowlicker")]);

        vm.show_inbox_report(&report, &[]);

        assert_eq!(vm.content_list_page.visible_row_ids(), ["1", "2", "3"]);
    }

    /// ADR 0089 Decision 3: the sidebar count is the sum of the Inbox items.
    /// Each track is one item. The sum of the update items is held by
    /// `update_items` in `inbox.rs`.
    #[test]
    fn adr_0089_inbox_sidebar_count_sums_tracks_updates_and_setup() {
        let mut vm = LibraryViewModel::new();
        vm.show_inbox_report(&inbox_report(&[(1, "Rhubarb"), (2, "Cliffs")]), &[]);
        assert_eq!(vm.inbox_page(None, None).item_count(), 2);
        assert_eq!(inbox_count(&vm.sidebar(None, None, false)), 2);

        vm.set_inbox_setup(Vec::new());
        assert_eq!(vm.inbox_page(None, None).sections().len(), 1);
    }

    /// ADR 0089 Decision 9, R-NAV-2 item 2: the Inbox row that opens the page
    /// Back left open is the only marked row.
    #[test]
    fn adr_0089_inbox_marks_the_track_row_of_the_open_page() {
        let mut vm = LibraryViewModel::new();
        let mut tree = library_tree();
        for track in tree
            .artists
            .iter_mut()
            .flat_map(|artist| artist.albums.iter_mut())
            .flat_map(|album| album.tracks.iter_mut())
        {
            track.item_guid = format!("guid-{}", track.id);
        }
        vm.replace_tree(tree);
        let report = inbox_report(&[(1, "Rhubarb"), (2, "Cliffs")]);
        vm.show_inbox_report(&report, &[]);
        let rows: Vec<ContentListRowDisplay> = vm
            .content_list_page
            .visible_rows()
            .into_iter()
            .cloned()
            .collect();
        let open = FrameNavigationEntry::Track(vm.library_track_key(2).expect("track 2"));

        let marked: Vec<bool> = vm
            .content_list_rows_with_marked(rows, Some(&open))
            .iter()
            .map(|row| row.marked)
            .collect();

        assert_eq!(marked, [false, true]);
    }

    fn inbox_report(tracks: &[(i64, &str)]) -> BroadcastReadinessReport {
        use crate::application::queries::broadcast::BroadcastReadinessState;
        BroadcastReadinessReport {
            summary: crate::application::queries::broadcast::BroadcastReadinessSummary {
                no_route_tag: tracks.len(),
                ..Default::default()
            },
            tracks: tracks
                .iter()
                .map(|(id, title)| {
                    broadcast_readiness_track(
                        *id,
                        title,
                        BroadcastReadinessState::NoRouteTag,
                        "Embedded Podcast Value Routes tag is missing.",
                    )
                })
                .collect(),
        }
    }

    fn inbox_count(vm: &SidebarVm) -> usize {
        vm.entries()
            .iter()
            .find_map(|entry| match entry {
                crate::view_models::sidebar::SidebarEntryVm::Row(row)
                    if row.destination == SidebarDestination::Inbox =>
                {
                    row.count
                }
                _ => None,
            })
            .unwrap_or(0)
    }

    #[test]
    fn broadcast_readiness_no_route_tag_row_carries_available_action() {
        let row = ContentListRowDisplay::from_broadcast_readiness_track(
            &broadcast_readiness_track(
                7,
                "Missing Routes",
                crate::application::queries::broadcast::BroadcastReadinessState::NoRouteTag,
                "Embedded Podcast Value Routes tag is missing.",
            ),
            false,
        );

        let action = row
            .fix
            .as_ref()
            .expect("NoRouteTag row carries a repair action");
        assert_eq!(
            action.kind,
            ContentListRowActionKind::RepairBroadcastRoutes { track_id: 7 }
        );
        assert_eq!(action.id, "broadcast-readiness-fix-routes-7");
        assert_eq!(action.label, "Fix routes");
        assert_eq!(action.a11y_label, "Fix payment routes for Missing Routes");
        assert!(!action.disabled());
        assert!(!row.accepts_row_click());
    }

    /// R3-10: the row of a removed track exposes a typed confirm action
    /// with an accessibility label. ADR 0083 task 007, decision D10: the
    /// confirm action is the one fix button, and "Remove from Library…"
    /// is an item of the row menu. The row of a `RouteOutOfDate` track
    /// exposes no repair action, and it names the "Update n file(s)"
    /// button.
    #[test]
    fn adr_0076_route_readiness_rows_expose_confirm_and_no_repair() {
        use crate::application::queries::broadcast::BroadcastReadinessState;

        let removed = ContentListRowDisplay::from_broadcast_readiness_track(
            &broadcast_readiness_track(
                9,
                "Gone Song",
                BroadcastReadinessState::RemovedFromFeed,
                "Removed from feed on 2026-09-24 10:00 UTC. Confirm to play it, or remove it from the playlist.",
            ),
            false,
        );
        assert_eq!(removed.state_label, Some("Removed from feed"));
        let confirm = removed.fix.as_ref().expect("confirm action");
        assert_eq!(
            confirm.kind,
            ContentListRowActionKind::ConfirmRemovedFromFeed { track_id: 9 }
        );
        assert_eq!(confirm.id, "broadcast-readiness-confirm-removed-9");
        assert_eq!(confirm.label, "Confirm");
        assert_eq!(
            confirm.a11y_label,
            "Confirm that the show plays Gone Song, which was removed from its feed"
        );
        assert!(!confirm.disabled());
        assert!(removed
            .secondary_text()
            .contains("Removed from feed on 2026-09-24"));
        assert!(!removed.accepts_row_click());

        let old = ContentListRowDisplay::from_broadcast_readiness_track(
            &broadcast_readiness_track(
                10,
                "Old Route",
                BroadcastReadinessState::RouteOutOfDate,
                "Payment route in file is out of date.",
            ),
            false,
        );
        assert_eq!(old.state_label, Some("Route out of date"));
        assert!(old.fix.is_none());
        assert!(old
            .secondary_text()
            .contains("Payment route in file is out of date."));
        assert!(old.secondary_text().contains("\"Update n file(s)\""));
    }

    #[test]
    fn broadcast_readiness_no_routes_upstream_row_names_the_feed_owner_without_action() {
        let row = ContentListRowDisplay::from_broadcast_readiness_track(
            &broadcast_readiness_track(
                8,
                "Feed Owner Work",
                crate::application::queries::broadcast::BroadcastReadinessState::NoRoutesUpstream,
                "MusicIndex has no payment routes.",
            ),
            false,
        );

        assert_eq!(row.state_label, Some("No upstream routes"));
        assert!(row.fix.is_none());
        assert!(
            row.secondary_text()
                .contains("The feed owner must add payment routes."),
            "NoRoutesUpstream rows must name the feed owner action"
        );
        assert!(!row.accepts_row_click());
    }

    #[test]
    fn broadcast_readiness_row_reports_repair_running() {
        let mut vm = LibraryViewModel::new();
        let report = BroadcastReadinessReport {
            summary: crate::application::queries::broadcast::BroadcastReadinessSummary {
                ready: 0,
                no_route_tag: 1,
                no_routes_upstream: 0,
                file_missing: 0,
                not_downloaded: 0,
                ..Default::default()
            },
            tracks: vec![broadcast_readiness_track(
                7,
                "Missing Routes",
                crate::application::queries::broadcast::BroadcastReadinessState::NoRouteTag,
                "Embedded Podcast Value Routes tag is missing.",
            )],
        };
        vm.show_inbox_report(&report, &[]);

        assert!(vm.begin_broadcast_route_repair(7));

        let rows = vm.content_list_page.visible_rows();
        assert_eq!(rows[0].state_label, Some("Repairing routes"));
        let action = rows[0].fix.as_ref().expect("repair action remains visible");
        // ADR 0083 task 007, decision D11: the working label.
        assert_eq!(action.label, "Repairing\u{2026}");
        assert!(action.disabled());
        assert_eq!(vm.status(), "Repairing payment routes for track 7...");
        assert!(
            !vm.begin_broadcast_route_repair(7),
            "running repair cannot be started again"
        );
    }

    #[test]
    fn feed_check_route_repair_status_reports_counts_separately() {
        let mut vm = LibraryViewModel::new();

        vm.finish_all_feed_check_with_route_repair(FeedCheckRouteRepairOutcome::new(
            3, 1, 0, 2, 1, 0,
        ));

        assert_eq!(vm.feed_update_state().phase, FeedUpdatePhase::Idle);
        assert_eq!(
            vm.feed_update_state().status_message.as_deref(),
            Some(
                "Checked 3 feeds; 1 feed changed; repaired 2 route tags; 1 track needs payment routes from the feed owner; 0 failed"
            )
        );

        vm.finish_all_feed_check_with_route_repair(FeedCheckRouteRepairOutcome::new(
            3, 0, 0, 0, 0, 0,
        ));

        assert_eq!(
            vm.feed_update_state().status_message.as_deref(),
            Some("Checked 3 feeds; all feeds up to date; no route repairs needed")
        );
    }

    /// Musicindex ADR 0053 R-LIST-12: the My playlists list reads a number
    /// as a number and ignores case.
    #[test]
    fn adr_0053_r12_my_playlists_read_numbers_and_ignore_case() {
        let mut vm = LibraryViewModel::new();
        vm.replace_playlists(vec![
            playlist("Mix 10"),
            playlist("mix 2"),
            playlist("Alpha"),
        ]);
        let names: Vec<&str> = vm.playlists().iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Alpha", "mix 2", "Mix 10"]);
    }

    /// The decision of 2026-11-08 under musicindex ADR 0054: the stored
    /// playlists, which the "Add to playlist" menus list, follow `position`,
    /// the Curator Order of My playlists (ADR 0116 Decision 5). The values of
    /// the field `playlist:` stay A to Z.
    #[test]
    fn adr_0054_add_to_playlist_list_follows_position() {
        let mut vm = LibraryViewModel::new();
        let mut alpha = playlist("Alpha");
        alpha.id = 10;
        alpha.position = 2;
        let mut zed = playlist("zed");
        zed.id = 20;
        zed.position = 0;
        let mut mid = playlist("Mid");
        mid.id = 30;
        mid.position = 1;
        vm.replace_playlists(vec![alpha, zed, mid]);
        let names = |vm: &LibraryViewModel| -> Vec<String> {
            vm.playlists().iter().map(|p| p.name.clone()).collect()
        };
        assert_eq!(names(&vm), ["zed", "Mid", "Alpha"]);
        // A reversed My playlists list does not reverse the menu.
        vm.set_list_reversed(ListPageKey::MyPlaylists, true);
        assert_eq!(names(&vm), ["zed", "Mid", "Alpha"]);
        let field_values = vm.field_values();
        let values: Vec<&str> = field_values
            .matching(
                crate::view_models::search_query::QueryFieldName::Playlist,
                "",
            )
            .into_iter()
            .map(|entry| entry.text.as_str())
            .collect();
        assert_eq!(
            values,
            ["Alpha", "Mid", "zed"],
            "the field values are A to Z"
        );
    }

    #[test]
    fn library_view_model_replaces_and_sorts_playlists_by_active_sort() {
        let mut vm = LibraryViewModel::new();
        let mut alpha = playlist("Alpha");
        alpha.id = 10;
        alpha.track_count = 3;
        alpha.updated_at = 1;
        let mut zed = playlist("zed");
        zed.id = 20;
        zed.track_count = 9;
        zed.updated_at = 5;

        vm.replace_playlists(vec![zed.clone(), alpha.clone()]);
        assert_eq!(vm.playlists()[0].id, alpha.id);
        assert_eq!(
            vm.playlist_by_id(zed.id).map(|playlist| playlist.name),
            Some("zed".into())
        );
    }

    /// ADR 0089 Decision 6 and ADR 0068 task 002: the playlist menu has cue,
    /// rename, and delete actions with the page delete confirmation.
    #[test]
    fn adr_0089_playlist_row_menu_gives_rename_and_delete_with_the_page_confirmation() {
        let mut vm = LibraryViewModel::new();
        let mut alpha = playlist("Alpha");
        alpha.id = 10;
        alpha.track_count = 3;
        vm.replace_playlists(vec![alpha]);
        let row = &vm.playlist_sidebar().rows[0];

        let actions: Vec<TrackRowMenuAction> =
            row.menu.items.iter().map(|item| item.action).collect();
        assert_eq!(
            actions,
            [
                TrackRowMenuAction::RenamePlaylist,
                TrackRowMenuAction::LoadShowCue,
                TrackRowMenuAction::DeletePlaylist
            ]
        );
        assert_eq!(row.menu.items[1].label, "Load into Show Cue");
        assert!(
            row.menu.items.last().is_some_and(|item| item.destructive),
            "Delete is the destructive item, and it is last"
        );
        assert_eq!(
            row.delete_confirmation,
            playlist_delete_confirmation("Alpha", 3),
            "the row confirms with the text of the playlist page"
        );

        vm.set_show_cue_state(true, false);
        let row = &vm.playlist_sidebar().rows[0];
        assert_eq!(row.menu.items[1].label, "Replace Show Cue");
        assert!(row.menu.items[1].disabled);
    }

    /// ADR 0089 Decision 6 and R-NAV-2 item 2: after Back, the playlist page
    /// that Back left open is marked, and its row shows no selected fill.
    #[test]
    fn adr_0089_playlist_row_left_open_by_back_is_marked_not_selected() {
        let mut vm = LibraryViewModel::new();
        let mut alpha = playlist("Alpha");
        alpha.id = 10;
        let mut zed = playlist("zed");
        zed.id = 20;
        vm.replace_playlists(vec![alpha, zed]);
        vm.select_playlist(10);

        let entry = FrameNavigationEntry::PlaylistDetail(10);
        let sidebar = vm.playlist_sidebar().with_marked(Some(&entry));
        let shown: Vec<(i64, bool, bool)> = sidebar
            .rows
            .iter()
            .map(|row| (row.id, row.selected, row.marked))
            .collect();
        assert_eq!(shown, [(10, false, true), (20, false, false)]);

        let open = vm.playlist_sidebar().with_marked(None);
        assert!(
            open.rows[0].selected,
            "without a mark, the open playlist keeps its selected fill"
        );
    }

    /// ADR 0106 Decision 4: a load that fails keeps its error in the Library
    /// status, so Music shows it.
    #[test]
    fn adr_0106_a_failed_show_cue_load_gives_the_error() {
        let mut vm = LibraryViewModel::new();
        vm.fail_show_cue_change("The Show plays.");
        assert_eq!(
            vm.status_text(),
            "The Show cue did not change: The Show plays."
        );

        vm.report_empty_show_cue_load();
        assert_eq!(
            vm.status_text(),
            "The playlist has no tracks. The Show cue did not change."
        );
    }

    #[test]
    fn library_view_model_playlist_sidebar_projects_rows_and_header_state() {
        let mut vm = LibraryViewModel::new();
        let mut alpha = playlist("Alpha");
        alpha.id = 10;
        alpha.track_count = 3;
        let mut zed = playlist("zed");
        zed.id = 20;
        zed.track_count = 9;
        vm.select_playlist(20);
        vm.toggle_creating_playlist();

        vm.replace_playlists(vec![zed, alpha]);
        let sidebar = vm.playlist_sidebar();

        assert_eq!(sidebar.header_id, "playlists-header");
        assert_eq!(sidebar.add_button_id, "playlists-add");
        assert_eq!(sidebar.new_playlist_input_id, "playlist-new-input");
        assert_eq!(sidebar.new_playlist_add_button_id, "playlist-add-btn");
        assert_eq!(sidebar.heading, "Playlists");
        assert_eq!(sidebar.add_label, "New Playlist");
        assert_eq!(sidebar.new_playlist_add_label, "Add");
        assert!(sidebar.creating_playlist);
        assert_eq!(sidebar.rows.len(), 2);
        assert_eq!(sidebar.rows[0].id, 10);
        assert_eq!(sidebar.rows[0].element_id, "playlist-10");
        assert_eq!(sidebar.rows[0].name, "Alpha");
        assert_eq!(sidebar.rows[0].track_count_label, "3 tracks");
        assert_eq!(sidebar.rows[0].type_tag.word, "Playlist");
        assert!(!sidebar.rows[0].selected);
        assert!(sidebar.rows[1].selected);
    }

    /// The release rows of a Releases list with no singles group.
    fn release_rows(entries: Vec<ReleasesListEntryVm>) -> Vec<DestinationListRowVm> {
        entries
            .into_iter()
            .map(|entry| match entry {
                ReleasesListEntryVm::Release(row) => row,
                ReleasesListEntryVm::SinglesGroup(group) => {
                    panic!("the fixture has no singles group: {group:?}")
                }
            })
            .collect()
    }

    /// A tree with three singles of "Haleen", two in the Library, and one
    /// album of "Aphex Twin" (ADR 0084 Decision 6).
    fn singles_tree() -> LibraryTree {
        let single = |name: &str, feed_id: i64, pub_date: i64, in_library: bool| {
            let mut track = row();
            track.id = feed_id * 10;
            track.feed_id = feed_id;
            track.pub_date = Some(pub_date);
            track.is_in_library = in_library;
            AlbumNode {
                name: name.into(),
                feed_id: Some(feed_id),
                feed_guid: Some(format!("guid-{feed_id}")),
                feed_url: None,
                language: None,
                description: None,
                image_href: Some(format!("https://img.test/{feed_id}.jpg")),
                named_feeds: Vec::new(),
                identity_facts: LocalIdentityFacts::default(),
                metadata_facts: Box::<FeedMetadataFacts>::default(),
                stored_values: None,
                tracks: vec![track],
            }
        };
        let mut album = library_tree().artists.remove(0);
        album.albums.truncate(1);
        LibraryTree {
            artists: vec![
                album,
                ArtistNode {
                    name: "Haleen".into(),
                    albums: vec![
                        single("Middle", 1, 200, true),
                        single("Newest", 2, 300, false),
                        single("Oldest", 3, 100, true),
                    ],
                },
            ],
        }
    }

    use crate::view_models::recent_feeds::RecentFeedsPageBatch;
    use crate::views::FeedView;

    /// The Haleen singles of `singles_tree`, without the album of the
    /// first artist. That album has no track date, and a row with no date
    /// closes each window (ADR 0086 Decision 5).
    fn singles_only_tree() -> LibraryTree {
        let mut tree = singles_tree();
        tree.artists.remove(0);
        tree
    }

    /// One pager row of the sort Newest: a `MusicIndex` single of the
    /// feed `guid` by `artist`, dated `date`.
    fn newest_pager_single(guid: &str, artist: &str, date: i64) -> RecentFeedResultRow {
        let feed = FeedView {
            feed_guid: Some(guid.to_owned()),
            artist: Some(artist.to_owned()),
            release_kind: Some("single".to_owned()),
            ..FeedView::default()
        };
        (
            0,
            FeedResultDisplay::new(
                format!("index-feed:{guid}"),
                format!("Index {guid}"),
                SearchResultOrigin::Index,
            )
            .with_release_key(ReleaseKey::FeedGuid(guid.to_owned()), ReleaseKind::Single)
            .with_remote_feed(feed)
            .with_newest_item_at(Some(date)),
        )
    }

    /// A pager of one loaded page with these rows.
    fn loaded_pager(rows: Vec<RecentFeedResultRow>, has_more: bool) -> RecentFeedsPageVm {
        let mut pager = RecentFeedsPageVm::loading();
        pager.load_recorded_page(
            RecentFeedsPageBatch {
                rows,
                cursor: has_more.then(|| "next".to_owned()),
                has_more,
            },
            false,
        );
        pager
    }

    /// The window group tiles of the Releases items, in order.
    fn releases_window_tiles(items: &[ReleasesListItemVm]) -> Vec<&WindowGroupTileVm> {
        items
            .iter()
            .filter_map(|item| match item {
                ReleasesListItemVm::WindowGroup(tile) => Some(tile.as_ref()),
                _ => None,
            })
            .collect()
    }

    /// ADR 0089 Decision 5 with ADR 0086 Decisions 1 and 5: the sort Newest
    /// in the scope "All" gives window groups. The recent pager is open,
    /// so the window is open, and the pager row joins the Library group.
    #[test]
    fn adr_0089_task_005_newest_all_gives_window_groups() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(singles_only_tree());
        let pager = loaded_pager(vec![newest_pager_single("guid-9", "Haleen", 250)], true);

        let rows = vm.releases_list_rows(
            ListScope::All,
            ListSort::Newest,
            &IndexNameListPage::default(),
            &pager,
            &BTreeSet::new(),
        );
        let tiles = releases_window_tiles(rows.items());
        assert_eq!(tiles.len(), 1, "the Haleen singles give one window group");
        assert_eq!(
            tiles[0].count, 4,
            "the pager single joins the Library singles"
        );
        assert!(!tiles[0].window_closed, "the pager has more pages");
        assert!(
            !rows
                .items()
                .iter()
                .any(|item| matches!(item, ReleasesListItemVm::Group(_))),
            "the sort Newest gives no ADR 0084 singles group"
        );
    }

    /// ADR 0089 Decision 5: the sort Newest in the scope "In Library" gives
    /// window groups from the Library tree alone, with each window closed.
    #[test]
    fn adr_0089_task_005_newest_in_library_gives_window_groups() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(singles_only_tree());
        let pager = loaded_pager(vec![newest_pager_single("guid-9", "Haleen", 250)], true);

        let rows = vm.releases_list_rows(
            ListScope::InLibrary,
            ListSort::Newest,
            &IndexNameListPage::default(),
            &pager,
            &BTreeSet::new(),
        );
        let tiles = releases_window_tiles(rows.items());
        assert_eq!(tiles.len(), 1, "the Haleen singles give one window group");
        // The scope "In Library" shows the downloaded singles only: Middle
        // and Oldest. The pager row is not in the Library.
        assert_eq!(tiles[0].count, 2);
        assert!(tiles[0].window_closed, "the Library list has no more pages");
    }

    /// ADR 0084 Decision 6 under the sort A to Z: the scope "All" keeps the
    /// singles group row, and gives no window group.
    #[test]
    fn adr_0089_task_005_a_to_z_all_keeps_singles_groups() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(singles_tree());
        let pager = loaded_pager(vec![newest_pager_single("guid-9", "Haleen", 250)], true);

        let rows = vm.releases_list_rows(
            ListScope::All,
            ListSort::AToZ,
            &IndexNameListPage::default(),
            &pager,
            &BTreeSet::new(),
        );
        assert!(
            rows.items()
                .iter()
                .any(|item| matches!(item, ReleasesListItemVm::Group(_))),
            "A to Z gives the singles group row"
        );
        assert!(releases_window_tiles(rows.items()).is_empty());
    }

    /// ADR 0084 Decision 6 under the sort A to Z in the scope "In Library".
    #[test]
    fn adr_0089_task_005_a_to_z_in_library_keeps_singles_groups() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(singles_tree());

        let rows = vm.releases_list_rows(
            ListScope::InLibrary,
            ListSort::AToZ,
            &IndexNameListPage::default(),
            &RecentFeedsPageVm::loading(),
            &BTreeSet::new(),
        );
        assert!(
            rows.items()
                .iter()
                .any(|item| matches!(item, ReleasesListItemVm::Group(_))),
            "A to Z gives the singles group row"
        );
        assert!(releases_window_tiles(rows.items()).is_empty());
    }

    /// ADR 0089 Decision 5: an Index row that the Library holds keeps the
    /// Library state. The pager row of the Library single `guid-2` gives
    /// no second member, so the window holds the three Library singles.
    #[test]
    fn adr_0089_task_005_newest_all_library_row_keeps_its_state() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(singles_only_tree());
        let pager = loaded_pager(vec![newest_pager_single("guid-2", "Haleen", 300)], false);

        let rows = vm.releases_list_rows(
            ListScope::All,
            ListSort::Newest,
            &IndexNameListPage::default(),
            &pager,
            &BTreeSet::new(),
        );
        let tiles = releases_window_tiles(rows.items());
        assert_eq!(tiles.len(), 1);
        assert_eq!(tiles[0].count, 3, "the Library single is one member");
        assert!(tiles[0].window_closed, "the pager has no more pages");
    }

    /// R15-05 (ADR 0084 Decision 6): the singles of a group give one group
    /// entry and no release entry. The group entry sorts by the display
    /// artist and names the count and the Library state.
    /// ADR 0089 packet 005 Part C: the checkbox of a window group selects
    /// each member of the group, the same as a singles group row. The tile
    /// shows the checked state in selection mode only.
    #[test]
    fn adr_0089_task_005_part_c_window_group_checkbox_selects_each_member() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(singles_only_tree());
        let pager = loaded_pager(vec![newest_pager_single("guid-9", "Haleen", 250)], true);
        let rows = vm.releases_list_rows(
            ListScope::All,
            ListSort::Newest,
            &IndexNameListPage::default(),
            &pager,
            &BTreeSet::new(),
        );
        let tile = releases_window_tiles(rows.items())[0].clone();
        let row_id = ReleasesRowId::Window(tile.open_row_id.clone());
        let row = rows
            .selection_rows()
            .iter()
            .find(|row| row.id == row_id)
            .expect("the window group has a selection row");
        assert_eq!(row.members, tile.member_keys, "each member of the group");

        let mut selection = ListSelection::new();
        selection.toggle(row);
        assert_eq!(selection.selected_count(), 4, "each member is selected");
        for key in &tile.member_keys {
            assert!(selection.is_selected(key));
        }

        let item = ReleasesListItemVm::WindowGroup(Box::new(tile));
        let selecting = LibraryViewModel::releases_item_with_selection(
            &item,
            &selection,
            SelectionMode::Selecting,
            true,
        );
        let ReleasesListItemVm::WindowGroup(shown) = selecting else {
            panic!("a window group stays a window group");
        };
        assert_eq!(shown.selection.check_state, RowCheckState::Checked);
        assert!(shown.selection.checkbox_visible);

        let normal = LibraryViewModel::releases_item_with_selection(
            &item,
            &selection,
            SelectionMode::Normal,
            true,
        );
        let ReleasesListItemVm::WindowGroup(normal) = normal else {
            panic!("a window group stays a window group");
        };
        assert!(
            !normal.selection.checkbox_visible,
            "no checkbox in Normal mode"
        );
    }

    /// ADR 0089 packet 005 Part C: Select covers each item kind of the
    /// Releases list. The sort Newest gives window groups and release rows,
    /// and the sort A to Z gives singles groups and release rows. Each
    /// member of each row is selected.
    #[test]
    fn adr_0089_task_005_part_c_select_all_covers_each_item_kind() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(singles_tree());
        let pager = loaded_pager(vec![newest_pager_single("guid-9", "Haleen", 250)], true);
        let newest = vm.releases_list_rows(
            ListScope::InLibrary,
            ListSort::Newest,
            &IndexNameListPage::default(),
            &pager,
            &BTreeSet::new(),
        );
        let by_name = vm.releases_list_rows(
            ListScope::InLibrary,
            ListSort::AToZ,
            &IndexNameListPage::default(),
            &pager,
            &BTreeSet::new(),
        );
        assert!(newest
            .selection_rows()
            .iter()
            .any(|row| matches!(row.id, ReleasesRowId::Window(_))));
        assert!(newest
            .selection_rows()
            .iter()
            .any(|row| matches!(row.id, ReleasesRowId::Release(_))));
        assert!(by_name
            .selection_rows()
            .iter()
            .any(|row| matches!(row.id, ReleasesRowId::Group(_))));

        for rows in [&newest, &by_name] {
            let mut selection = ListSelection::new();
            selection.select_all(rows.selection_rows());
            let members: BTreeSet<ReleaseKey> = rows
                .selection_rows()
                .iter()
                .flat_map(|row| row.members.iter().cloned())
                .collect();
            for member in &members {
                assert!(selection.is_selected(member), "{member:?} is selected");
            }
            assert_eq!(selection.selected_count(), members.len());
        }
    }

    /// ADR 0089 packet 005 Part C: the rows view and the tiles view read
    /// one build of the list for one key, so their items are the same. Each
    /// item has its own element id, and the tiles keep that identity.
    #[test]
    fn adr_0089_task_005_part_c_tile_items_equal_row_items_for_one_key() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(singles_only_tree());
        let pager = loaded_pager(vec![newest_pager_single("guid-9", "Haleen", 250)], true);
        let page = IndexNameListPage::default();
        let expanded = BTreeSet::new();
        let mut cache = ReleasesListCache::default();

        let rows_view = vm.cached_releases_rows(
            &mut cache,
            ListScope::All,
            ListSort::Newest,
            &page,
            &pager,
            &expanded,
        );
        let tiles_view = vm.cached_releases_rows(
            &mut cache,
            ListScope::All,
            ListSort::Newest,
            &page,
            &pager,
            &expanded,
        );
        assert_eq!(cache.builds(), 1, "one build serves both views");
        assert_eq!(rows_view.item_ids(), tiles_view.item_ids());
        let unique: BTreeSet<&String> = tiles_view.item_ids().iter().collect();
        assert_eq!(
            unique.len(),
            tiles_view.item_ids().len(),
            "one id for each item"
        );
    }

    #[test]
    fn adr_0084_singles_group_r15_05_releases_list_gives_one_group_entry() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(singles_tree());

        let entries = vm.releases_list(
            ListScope::InLibrary,
            &IndexNameListPage::default(),
            &IndexFeedSingles::default(),
            &BTreeSet::new(),
        );

        assert_eq!(
            entries
                .iter()
                .map(ReleasesListEntryVm::label)
                .collect::<Vec<_>>(),
            vec!["Haleen", "Selected Ambient Works"],
            "the group entry replaces its singles and sorts by its label"
        );
        let ReleasesListEntryVm::SinglesGroup(group) = &entries[0] else {
            panic!("the first entry must be the Haleen group");
        };
        assert_eq!(group.label, "Haleen");
        assert_eq!(group.secondary_text, "3 singles · By name");
        assert_eq!(
            group.a11y_label,
            "Haleen, 3 singles, Partly downloaded, 2 of 3, By name"
        );
        assert_eq!(
            group.download_state.state,
            ReleaseDownloadState::Partial {
                downloaded: 2,
                total: 3
            }
        );
        // R11-05 (ADR 0084 Decision 12): the group row shows the newest
        // images of its singles in the logo mosaic.
        assert_eq!(
            group.art,
            CollectionArtVm::Mosaic(
                [
                    "https://img.test/2.jpg",
                    "https://img.test/1.jpg",
                    "https://img.test/3.jpg",
                    "https://img.test/2.jpg"
                ]
                .map(str::to_owned)
            )
        );
        assert_eq!(
            group.open,
            SinglesGroupKey(ArtistIdentity::Name("haleen".into()))
        );

        let mut tree = singles_tree();
        for album in &mut tree.artists[1].albums {
            for track in &mut album.tracks {
                track.is_in_library = true;
            }
        }
        vm.replace_tree(tree);
        let entries = vm.releases_list(
            ListScope::InLibrary,
            &IndexNameListPage::default(),
            &IndexFeedSingles::default(),
            &BTreeSet::new(),
        );
        let ReleasesListEntryVm::SinglesGroup(group) = &entries[0] else {
            panic!("the first entry must be the Haleen group");
        };
        assert_eq!(group.secondary_text, "3 singles · By name");
        assert_eq!(group.download_state.state, ReleaseDownloadState::Downloaded);
    }

    /// R32-14 (ADR 0084 Decision 6, amended 2026-10-22, packet 032): a
    /// release that a matched name joins to a feed's singles group does
    /// not show its own release entry. The group entry's count includes
    /// it.
    #[test]
    fn adr_0084_singles_group_rows_r32_14_matched_single_hides_its_own_row() {
        let single = |name: &str, feed_id: i64, pub_date: i64, named_feeds: Vec<NamedFeed>| {
            let mut track = row();
            track.id = feed_id * 10;
            track.feed_id = feed_id;
            track.pub_date = Some(pub_date);
            track.is_in_library = true;
            AlbumNode {
                name: name.into(),
                feed_id: Some(feed_id),
                feed_guid: Some(format!("guid-{feed_id}")),
                feed_url: None,
                language: None,
                description: None,
                image_href: Some(format!("https://img.test/{feed_id}.jpg")),
                named_feeds,
                identity_facts: LocalIdentityFacts::default(),
                metadata_facts: Box::<FeedMetadataFacts>::default(),
                stored_values: None,
                tracks: vec![track],
            }
        };
        let feed = NamedFeed {
            feed_guid: "haleen-feed".to_owned(),
            title: None,
            position: Some(0),
            role: None,
            role_agreement: None,
            feed_rel: None,
            album_rel: None,
            confirmed: true,
            image_url: None,
        };
        let tree = LibraryTree {
            artists: vec![ArtistNode {
                name: "Haleen".into(),
                albums: vec![
                    single("A", 1, 100, vec![feed]),
                    single("B", 2, 200, Vec::new()),
                ],
            }],
        };
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(tree);
        let entries = vm.releases_list(
            ListScope::InLibrary,
            &IndexNameListPage::default(),
            &IndexFeedSingles::default(),
            &BTreeSet::new(),
        );
        assert_eq!(entries.len(), 1, "one group entry, no release entry for B");
        let ReleasesListEntryVm::SinglesGroup(group) = &entries[0] else {
            panic!("the group entry for the Haleen feed");
        };
        assert_eq!(group.secondary_text, "2 singles \u{b7} Artist feed");
        assert_eq!(group.download_state.state, ReleaseDownloadState::Downloaded);
    }

    /// R15-06 (ADR 0084 Decision 6): with the group key in the expanded
    /// set, the group entry gives its singles rows newest first and "Hide
    /// singles". Without the key, it gives no singles rows and "Show
    /// singles".
    #[test]
    fn adr_0084_singles_group_r15_06_expanded_group_gives_its_singles() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(singles_tree());
        let key = SinglesGroupKey(ArtistIdentity::Name("haleen".into()));

        let expanded = BTreeSet::from([key.clone()]);
        let entries = vm.releases_list(
            ListScope::InLibrary,
            &IndexNameListPage::default(),
            &IndexFeedSingles::default(),
            &expanded,
        );
        let ReleasesListEntryVm::SinglesGroup(group) = &entries[0] else {
            panic!("the first entry must be the Haleen group");
        };
        assert!(group.expanded);
        assert_eq!(group.disclosure_a11y_label, "Hide singles");
        assert_eq!(
            group
                .singles
                .iter()
                .map(|row| row.label.as_str())
                .collect::<Vec<_>>(),
            vec!["Newest", "Middle", "Oldest"]
        );
        assert_eq!(
            group.singles[0].open,
            DestinationListRowTarget::Release(ReleaseKey::FeedGuid("guid-2".into()))
        );

        let entries = vm.releases_list(
            ListScope::InLibrary,
            &IndexNameListPage::default(),
            &IndexFeedSingles::default(),
            &BTreeSet::new(),
        );
        let ReleasesListEntryVm::SinglesGroup(group) = &entries[0] else {
            panic!("the first entry must be the Haleen group");
        };
        assert!(!group.expanded);
        assert_eq!(group.disclosure_a11y_label, "Show singles");
        assert!(group.singles.is_empty());
    }

    /// R9-13, R9-14 (Required correction, 2026-10-18): with the Haleen
    /// group open, `releases_item_with_selection` gives each single its
    /// own checkbox. Toggling one single checks only that single's row,
    /// and the group's own checkbox reads mixed.
    /// Operator check of 2026-10-19: a singles group opened only with a
    /// click on its chevron. Right opens a closed group, Left closes an
    /// open group, and Left on a single moves the focus to its group row.
    #[test]
    fn adr_0084_selection_right_and_left_open_and_close_a_group() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(singles_tree());
        let group_key = SinglesGroupKey(ArtistIdentity::Name("haleen".into()));
        let group_row = ReleasesRowId::Group(group_key.clone());
        let single_row = ReleasesRowId::Release(ReleaseKey::FeedGuid("guid-2".into()));

        let closed = vm.releases_list_rows(
            ListScope::InLibrary,
            ListSort::AToZ,
            &IndexNameListPage::default(),
            &RecentFeedsPageVm::loading(),
            &BTreeSet::new(),
        );
        let closed = closed.items();
        assert_eq!(
            releases_disclosure_step(Some(&group_row), true, closed),
            ReleasesDisclosureStep::Open(group_key.clone())
        );
        assert_eq!(
            releases_disclosure_step(Some(&group_row), false, closed),
            ReleasesDisclosureStep::None
        );

        let open = vm.releases_list_rows(
            ListScope::InLibrary,
            ListSort::AToZ,
            &IndexNameListPage::default(),
            &RecentFeedsPageVm::loading(),
            &BTreeSet::from([group_key.clone()]),
        );
        let open = open.items();
        assert_eq!(
            releases_disclosure_step(Some(&group_row), false, open),
            ReleasesDisclosureStep::Close(group_key.clone())
        );
        assert_eq!(
            releases_disclosure_step(Some(&single_row), false, open),
            ReleasesDisclosureStep::FocusGroup(group_key)
        );
        assert_eq!(
            releases_disclosure_step(Some(&single_row), true, open),
            ReleasesDisclosureStep::None
        );
        assert_eq!(
            releases_disclosure_step(None, true, open),
            ReleasesDisclosureStep::None
        );
    }

    /// Each release row of the Releases list items, in a group or not.
    fn menu_release_rows(items: &[ReleasesListItemVm]) -> Vec<&DestinationListRowVm> {
        items
            .iter()
            .filter_map(|item| match item {
                ReleasesListItemVm::Release(row) | ReleasesListItemVm::Single(row) => Some(row),
                ReleasesListItemVm::LeadingStatus(_)
                | ReleasesListItemVm::Group(_)
                | ReleasesListItemVm::WindowGroup(_)
                | ReleasesListItemVm::TrailingStatus(_) => None,
            })
            .collect()
    }

    /// The cached items of `rows` with the facts of `selection` and `mode`
    /// applied (ADR 0084 task 037, Design step 10).
    fn items_with_selection(
        rows: &ReleasesListRows,
        selection: &ListSelection<ReleaseKey, ReleasesRowId>,
        mode: SelectionMode,
    ) -> Vec<ReleasesListItemVm> {
        rows.items()
            .iter()
            .map(|item| LibraryViewModel::releases_item_with_selection(item, selection, mode, true))
            .collect()
    }

    fn item_labels(menu: Option<&ReleaseRowMenuVm>) -> Vec<String> {
        menu.map(|menu| {
            menu.menu
                .items
                .iter()
                .map(|item| item.label.clone())
                .collect()
        })
        .unwrap_or_default()
    }

    /// R31-05 (ADR 0084 task 031, decision D7) and V2: in `Normal`, each
    /// release row of the Releases list has the one release row menu. A
    /// feed page row or a name page row of the same release gets the same
    /// items. In `Selecting`, each menu is `None`. Task 037: the menu
    /// comes from the cached rows.
    #[test]
    fn adr_0084_release_row_actions_r31_05_releases_list_menu() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(library_tree());
        let rows = vm.releases_list_rows(
            ListScope::InLibrary,
            ListSort::AToZ,
            &IndexNameListPage::default(),
            &RecentFeedsPageVm::loading(),
            &BTreeSet::new(),
        );
        let entries = |mode| items_with_selection(&rows, &ListSelection::new(), mode);
        let normal = entries(SelectionMode::Normal);
        let rows = menu_release_rows(&normal);
        assert!(!rows.is_empty());
        for row in &rows {
            let DestinationListRowTarget::Release(key) = &row.open else {
                panic!("a Releases row opens a release");
            };
            let labels = item_labels(row.menu.as_ref());
            assert!(
                labels.contains(&"Add to Playlist".to_owned()),
                "{}: {labels:?}",
                row.label
            );
            // The feed page and the name page call the same function with
            // their own row id and the kind of their row.
            let page_menu = vm.release_row_menu(
                "publisher-album:x",
                key,
                &row.label,
                ReleaseKind::Album,
                false,
            );
            assert_eq!(item_labels(page_menu.as_ref()), labels, "{}", row.label);
            assert!(vm
                .release_row_menu(
                    "publisher-album:x",
                    key,
                    &row.label,
                    ReleaseKind::Album,
                    true
                )
                .is_none());
        }
        let saw = rows
            .iter()
            .find(|row| row.label == "Selected Ambient Works")
            .expect("the album row");
        assert_eq!(
            item_labels(saw.menu.as_ref()),
            ["Add to Playlist", "Remove Album\u{2026}"]
        );

        let selecting = entries(SelectionMode::Selecting);
        assert!(menu_release_rows(&selecting)
            .iter()
            .all(|row| row.menu.is_none()));
    }

    /// R31-03 (ADR 0084 Decision 10): for each release of the Releases
    /// list, the bar of a selection of that one release gives the actions
    /// of its row menu.
    #[test]
    fn adr_0084_release_row_actions_r31_03_releases_list_bar_agrees() {
        use crate::view_models::release_page::TrackRowMenuAction;
        use crate::view_models::selection_action_bar::SelectionActionKind;
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(library_tree());
        let rows = vm.releases_list_rows(
            ListScope::InLibrary,
            ListSort::AToZ,
            &IndexNameListPage::default(),
            &RecentFeedsPageVm::loading(),
            &BTreeSet::new(),
        );
        let entries = items_with_selection(&rows, &ListSelection::new(), SelectionMode::Normal);
        for row in menu_release_rows(&entries) {
            let DestinationListRowTarget::Release(key) = &row.open else {
                panic!("a Releases row opens a release");
            };
            let mut selection: ListSelection<ReleaseKey, ReleasesRowId> = ListSelection::new();
            selection.toggle(&SelectionRow::new(
                ReleasesRowId::Release(key.clone()),
                vec![key.clone()],
            ));
            let bar: Vec<SelectionActionKind> = vm
                .releases_selection_action_bar(&selection, SelectionMode::Selecting, &rows)
                .expect("the bar shows in Selecting")
                .actions
                .iter()
                .map(|action| action.kind)
                .filter(|kind| {
                    !matches!(
                        kind,
                        SelectionActionKind::Clear | SelectionActionKind::SelectAll
                    )
                })
                .collect();
            let mut menu: Vec<SelectionActionKind> = row
                .menu
                .as_ref()
                .map(|menu| {
                    menu.menu
                        .items
                        .iter()
                        .map(|item| match item.action {
                            TrackRowMenuAction::Download => SelectionActionKind::Download,
                            TrackRowMenuAction::AddToPlaylist => SelectionActionKind::AddToPlaylist,
                            TrackRowMenuAction::Remove => SelectionActionKind::Remove,
                            other => panic!("a release row has no {other:?}"),
                        })
                        .collect()
                })
                .unwrap_or_default();
            // The menu gives "Remove" last, and the bar gives it first
            // (musicindex ADR 0064). The other actions have the same order.
            menu.sort_by_key(|kind| !kind.is_destructive());
            assert_eq!(menu, bar, "{}", row.label);
        }
    }

    /// Musicindex ADR 0043 R-LIST-7 item 9: the reverse command changes the
    /// sequence of all the rows of each local list, and a list from the Index
    /// keeps its usual sequence. Only the reversed state changes, so the
    /// stored state stays when the scope is All.
    #[test]
    fn adr_0043_task_003_reverse_changes_the_sequence_of_each_local_list() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(library_tree());
        vm.set_list_scope(ListPageKey::Releases, ListScope::InLibrary);
        vm.set_list_scope(ListPageKey::Artists, ListScope::InLibrary);
        let page = IndexNameListPage::default();
        let pager = loaded_pager(Vec::new(), false);
        let release_ids = |vm: &LibraryViewModel, sort| {
            vm.releases_list_rows(ListScope::InLibrary, sort, &page, &pager, &BTreeSet::new())
                .item_ids()
                .to_vec()
        };
        let artist_ids = |vm: &LibraryViewModel| {
            vm.artists_list(ListScope::InLibrary, &ArtistGroupPages::default())
                .into_iter()
                .map(|row| row.element_id)
                .collect::<Vec<String>>()
        };
        let usual_artists = artist_ids(&vm);
        let usual_a_to_z = release_ids(&vm, ListSort::AToZ);
        let usual_newest = release_ids(&vm, ListSort::Newest);
        assert!(usual_artists.len() > 1 && usual_a_to_z.len() > 1);

        vm.set_list_reversed(ListPageKey::Artists, true);
        vm.set_list_reversed(ListPageKey::Releases, true);
        let reversed = |mut ids: Vec<String>| {
            ids.reverse();
            ids
        };
        assert_eq!(artist_ids(&vm), reversed(usual_artists.clone()));
        assert_eq!(release_ids(&vm, ListSort::AToZ), reversed(usual_a_to_z));
        assert_eq!(release_ids(&vm, ListSort::Newest), reversed(usual_newest));

        // A list from the Index keeps its usual sequence and its usual names.
        vm.set_list_scope(ListPageKey::Artists, ListScope::All);
        assert!(vm.list_page_state(ListPageKey::Artists).reversed);
        assert!(!vm.list_reversed(ListPageKey::Artists));
        let sort = vm.list_page_head(ListPageKey::Artists, None, None).sort;
        assert!(sort
            .as_ref()
            .is_some_and(|sort| sort.options.iter().all(|option| !option.reversed)));
        assert_eq!(sort.map(|sort| sort.label), Some("A to Z"));
        vm.set_list_scope(ListPageKey::Artists, ListScope::InLibrary);
        assert_eq!(artist_ids(&vm), reversed(usual_artists));

        let mut alpha = playlist("Alpha");
        alpha.id = 10;
        let mut zed = playlist("zed");
        zed.id = 20;
        vm.replace_playlists(vec![zed, alpha]);
        let usual: Vec<i64> = vm
            .playlist_sidebar()
            .rows
            .iter()
            .map(|row| row.id)
            .collect();
        // My playlists keeps the Curator Order (ADR 0116 Decision 5).
        vm.set_list_reversed(ListPageKey::MyPlaylists, true);
        let kept: Vec<i64> = vm
            .playlist_sidebar()
            .rows
            .iter()
            .map(|row| row.id)
            .collect();
        assert_eq!(kept, usual);
    }

    /// R31-07 (task 031, decision D2): an Artists row has no release row
    /// menu.
    #[test]
    fn adr_0084_release_row_actions_r31_07_artist_rows_have_no_menu() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(library_tree());
        let rows = vm.artists_list(ListScope::InLibrary, &ArtistGroupPages::default());
        assert!(!rows.is_empty());
        assert!(rows
            .iter()
            .all(|row| row.menu.is_none() && row.release_kind.is_none()));
    }

    #[test]
    fn adr_0084_selection_r9_13_r9_14_single_row_checkbox_and_group_mixed_state() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(singles_tree());
        let group_key = SinglesGroupKey(ArtistIdentity::Name("haleen".into()));
        let expanded = BTreeSet::from([group_key]);
        let newest_key = ReleaseKey::FeedGuid("guid-2".into());

        let mut selection: ListSelection<ReleaseKey, ReleasesRowId> = ListSelection::new();
        selection.toggle(&SelectionRow::new(
            ReleasesRowId::Release(newest_key.clone()),
            vec![newest_key.clone()],
        ));

        let rows = vm.releases_list_rows(
            ListScope::InLibrary,
            ListSort::AToZ,
            &IndexNameListPage::default(),
            &RecentFeedsPageVm::loading(),
            &expanded,
        );
        let entries = items_with_selection(&rows, &selection, SelectionMode::Selecting);
        let ReleasesListItemVm::Group(group) = &entries[0] else {
            panic!("the first item must be the Haleen group");
        };
        assert_eq!(
            group.selection.check_state,
            RowCheckState::Mixed,
            "one selected single out of three gives the group a mixed checkbox"
        );
        assert!(group.singles.is_empty(), "each single is its own item");
        let singles: Vec<&DestinationListRowVm> = entries
            .iter()
            .filter_map(|item| match item {
                ReleasesListItemVm::Single(row) => Some(row),
                _ => None,
            })
            .collect();
        assert_eq!(singles.len(), 3, "the open group gives each single an item");

        let newest_row = singles
            .iter()
            .find(|row| row.open == DestinationListRowTarget::Release(newest_key.clone()))
            .expect("the Newest single has its own row");
        assert!(newest_row.selection.check_state.is_checked());
        assert!(!newest_row.selection.checkbox_a11y_label.is_empty());
        assert!(
            newest_row.menu.is_none(),
            "selection mode gives no row menu"
        );

        let other_row = singles
            .iter()
            .find(|row| row.open != DestinationListRowTarget::Release(newest_key.clone()))
            .expect("a second single's row exists");
        assert_eq!(other_row.selection.check_state, RowCheckState::Clear);
        assert!(
            !other_row.selection.checkbox_a11y_label.is_empty(),
            "every single row of an open group shows its own checkbox"
        );
    }

    /// R19-05: the header action reads "Select" in `Normal` and "Done"
    /// in `Selecting`, with an accessibility label. It is absent for an
    /// empty list and for Artists.
    #[test]
    fn adr_0084_selection_mode_r19_05_header_action_reads_select_and_done() {
        let normal =
            list_column_header_action(MusicDestination::Releases, SelectionMode::Normal, true)
                .expect("Releases with rows gives a header action");
        assert_eq!(normal.label, "Select");
        assert_eq!(normal.a11y_label, "Select releases");

        let selecting =
            list_column_header_action(MusicDestination::Releases, SelectionMode::Selecting, true)
                .expect("Releases with rows gives a header action");
        assert_eq!(selecting.label, "Done");
        assert_eq!(selecting.a11y_label, "Done selecting releases");

        assert!(list_column_header_action(
            MusicDestination::Releases,
            SelectionMode::Normal,
            false
        )
        .is_none());

        assert!(
            list_column_header_action(MusicDestination::Artists, SelectionMode::Normal, true)
                .is_none()
        );

        let tracks =
            list_column_header_action(MusicDestination::Inbox, SelectionMode::Normal, true)
                .expect("Inbox with rows gives a header action");
        assert_eq!(tracks.a11y_label, "Select tracks");

        let inbox_row =
            list_column_header_action(MusicDestination::Inbox, SelectionMode::Normal, true)
                .expect("Inbox with rows gives a header action");
        assert_eq!(inbox_row.a11y_label, "Select tracks");
    }

    /// R7-04 (ADR 0084 Decision 5): the Releases list names the kind after
    /// the artist. "Windowlicker" has one track and no stated kind, which
    /// resolves to Single.
    /// The type word of a row, for the tests of ADR 0089 Decision 6.
    fn type_word(row: &DestinationListRowVm) -> String {
        row.type_tag().map(|tag| tag.word).unwrap_or_default()
    }

    #[test]
    fn adr_0084_release_kind_r7_04_releases_list_gives_the_kind_as_the_type_word() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(library_tree());

        let rows = release_rows(vm.releases_list(
            ListScope::InLibrary,
            &IndexNameListPage::default(),
            &IndexFeedSingles::default(),
            &BTreeSet::new(),
        ));
        let windowlicker = rows
            .iter()
            .find(|row| row.label == "Windowlicker")
            .expect("the fixture names a Windowlicker release");

        assert_eq!(windowlicker.secondary_text, "Aphex Twin");
        assert_eq!(type_word(windowlicker), "Single");
    }

    /// D5-04: the Artists destination list gives one row for each Library
    /// artist, by name, keyed so a row opens its artist page.
    #[test]
    fn adr_0084_destinations_d5_04_artists_list_is_sorted_by_name_with_artist_targets() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(library_tree());

        let rows = vm.artists_list(ListScope::InLibrary, &ArtistGroupPages::default());

        assert_eq!(
            rows.iter()
                .map(|row| row.label.as_str())
                .collect::<Vec<_>>(),
            vec!["Aphex Twin", "Autechre"],
            "artists must sort by name"
        );
        assert_eq!(
            rows[0].open,
            DestinationListRowTarget::ArtistName(ArtistNameKey::new("aphex twin", "Aphex Twin"))
        );
        assert_eq!(rows[0].secondary_text, "2 releases \u{b7} by name");
        assert_eq!(rows[1].secondary_text, "1 release \u{b7} by name");
        assert_eq!(rows[0].a11y_label, "Artist: Aphex Twin, by name");
    }

    /// R11-06 (ADR 0084 Decision 12): each Artists row gives collection
    /// art, never the monogram. The newest album image comes first.
    #[test]
    fn adr_0084_logo_frame_r11_06_artists_rows_give_collection_art() {
        let mut tree = library_tree();
        let aphex = &mut tree.artists[0];
        aphex.albums[0].tracks[0].pub_date = Some(100);
        aphex.albums[1].image_href = Some("https://img.test/wl.jpg".into());
        aphex.albums[1].tracks[0].pub_date = Some(200);
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(tree);

        let rows = vm.artists_list(ListScope::InLibrary, &ArtistGroupPages::default());

        assert_eq!(
            rows[0].art,
            Some(CollectionArtVm::Mosaic(
                [
                    "https://img.test/wl.jpg",
                    "https://img.test/saw.jpg",
                    "https://img.test/saw.jpg",
                    "https://img.test/wl.jpg"
                ]
                .map(str::to_owned)
            ))
        );
        assert_eq!(
            rows[1].art,
            Some(CollectionArtVm::EntityColor(CollectionKind::Artist))
        );
        assert!(rows.iter().all(|row| row.thumbnail_href.is_none()));

        let mut one_cover = LibraryViewModel::new();
        one_cover.replace_tree(library_tree());
        assert_eq!(
            one_cover.artists_list(ListScope::InLibrary, &ArtistGroupPages::default())[0].art,
            Some(CollectionArtVm::SingleCover(
                "https://img.test/saw.jpg".into()
            ))
        );
    }

    /// musicindex ADR 0053 R-LIST-10: a tile of a feed row carries the art of
    /// the feed, and a tile of a name with no feed carries the logo
    /// placeholder, the same as its row.
    #[test]
    fn adr_0053_r10_artists_tiles_carry_the_art_of_the_row() {
        let mut tree = library_tree();
        tree.artists[0].albums[0].tracks[0].pub_date = Some(100);
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(tree);
        let rows = vm.artists_list(ListScope::InLibrary, &ArtistGroupPages::default());
        let items = row_items(rows.clone());
        let tiles: Vec<_> = items.iter().filter_map(ArtistsListItemVm::tile).collect();
        assert_eq!(tiles.len(), rows.len());
        assert_eq!(
            tiles[0].art,
            Some(CollectionArtVm::SingleCover(
                "https://img.test/saw.jpg".into()
            ))
        );
        assert_eq!(
            tiles[1].art,
            Some(CollectionArtVm::EntityColor(CollectionKind::Artist)),
            "a name with no feed shows the logo placeholder"
        );
        for (tile, row) in tiles.iter().zip(&rows) {
            assert_eq!(tile.label, row.label);
            assert_eq!(tile.open, row.open);
            let word = row.type_tag().expect("an artist row has a type word").word;
            assert!(tile.second_line.starts_with(&word));
            assert!(tile.second_line.ends_with(&row.secondary_text));
        }
    }

    /// Musicindex ADR 0053 R-LIST-9 row "Artists, Labels": Artists with the
    /// sort Newest in the scope In Library orders its rows by the newest
    /// Library release of each artist, newest first. A row with no date comes
    /// last, also in the reversed order, which gives the oldest first.
    #[test]
    fn adr_0053_r9_artists_newest_in_library_orders_by_date_with_no_date_last() {
        let mut tree = library_tree();
        tree.artists[0].albums[0].tracks[0].pub_date = Some(100);
        tree.artists[0].albums[1].tracks[0].pub_date = Some(300);
        let mut boards = tree.artists[1].clone();
        boards.name = "Boards".into();
        boards.albums[0].name = "Boards Album".into();
        boards.albums[0].feed_id = Some(40);
        boards.albums[0].tracks[0].pub_date = Some(200);
        tree.artists.push(boards);
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(tree);
        vm.set_list_scope(ListPageKey::Artists, ListScope::InLibrary);
        vm.set_list_sort(ListPageKey::Artists, ListSort::Newest);
        let page = ArtistGroupPages::default();
        let labels = |vm: &LibraryViewModel| -> Vec<String> {
            vm.artists_list(ListScope::InLibrary, &page)
                .into_iter()
                .map(|row| row.label)
                .collect()
        };
        assert_eq!(labels(&vm), ["Aphex Twin", "Boards", "Autechre"]);
        vm.set_list_reversed(ListPageKey::Artists, true);
        assert_eq!(
            labels(&vm),
            ["Boards", "Aphex Twin", "Autechre"],
            "the oldest first, and the row with no date stays last"
        );
        vm.set_list_sort(ListPageKey::Artists, ListSort::AToZ);
        vm.set_list_reversed(ListPageKey::Artists, false);
        assert_eq!(labels(&vm), ["Aphex Twin", "Autechre", "Boards"]);
    }

    /// A stored Newest reads as A to Z in the scope All while the node does
    /// not list `artist_newest`. The rows follow the name order, and the node
    /// request stays by name.
    #[test]
    fn adr_0053_r9_artists_newest_stored_sort_gives_name_rows_in_all_without_the_capability() {
        let mut tree = library_tree();
        tree.artists[1].albums[0].tracks[0].pub_date = Some(900);
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(tree);
        vm.set_list_sort(ListPageKey::Artists, ListSort::Newest);
        let page = ArtistGroupPages::default();
        let labels = |vm: &LibraryViewModel, scope| -> Vec<String> {
            vm.artists_list(scope, &page)
                .into_iter()
                .map(|row| row.label)
                .collect()
        };
        assert_eq!(
            labels(&vm, ListScope::All),
            ["Aphex Twin", "Autechre"],
            "A to Z, though Autechre is the newest"
        );
        assert_eq!(vm.artist_node_sort(), crate::api::ArtistNameSort::Name);
        assert_eq!(
            labels(&vm, ListScope::InLibrary),
            ["Autechre", "Aphex Twin"]
        );

        vm.set_index_sorts(NodeSorts {
            sort: true,
            artist_newest: true,
            playlist_links: false,
            search_medium: false,
            search_role_filter: false,
            host_list: false,
        });
        assert_eq!(vm.artist_node_sort(), crate::api::ArtistNameSort::Date);
        assert_eq!(labels(&vm, ListScope::All), ["Autechre", "Aphex Twin"]);
    }

    /// musicindex ADR 0053 R-LIST-10: the tiles come in the sequence of the
    /// rows, also when the list is reversed, and a status row has no tile.
    #[test]
    fn adr_0053_r10_artists_tiles_follow_the_rows_also_reversed() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(library_tree());
        let page = ArtistGroupPages::default();
        let ids = |vm: &LibraryViewModel| {
            let rows = vm.artists_list(ListScope::InLibrary, &page);
            let row_ids: Vec<String> = rows.iter().map(|row| row.element_id.clone()).collect();
            let items = row_items(rows);
            let tile_ids: Vec<String> = items
                .iter()
                .filter_map(ArtistsListItemVm::tile)
                .map(|tile| tile.element_id)
                .collect();
            (row_ids, tile_ids)
        };
        let (rows, tiles) = ids(&vm);
        assert!(rows.len() > 1);
        assert_eq!(rows, tiles);

        vm.set_list_scope(ListPageKey::Artists, ListScope::InLibrary);
        vm.set_list_reversed(ListPageKey::Artists, true);
        let (reversed_rows, reversed_tiles) = ids(&vm);
        let mut expected = rows;
        expected.reverse();
        assert_eq!(reversed_rows, expected);
        assert_eq!(reversed_tiles, expected);

        let mut loading = ArtistGroupPages::default();
        let _ = loading.begin_first_pages();
        vm.set_list_scope(ListPageKey::Artists, ListScope::All);
        let items = ArtistsListItemVm::of_sections(vm.artists_sections(ListScope::All, &loading));
        assert!(
            items
                .iter()
                .any(|item| matches!(item, ArtistsListItemVm::Status(..))),
            "a loading list has a status row"
        );
        assert!(items
            .iter()
            .filter(|item| item.tile().is_none())
            .all(|item| matches!(
                item,
                ArtistsListItemVm::Status(..) | ArtistsListItemVm::Heading(_)
            )));
        // After a letter jump in the scope All, the tiles keep the rows.
        let mut jumped = ArtistGroupPages::default();
        let _ = jumped.begin_from(Some("b"));
        let rows = vm.artists_list(ListScope::All, &jumped);
        let items = row_items(rows.clone());
        let tile_ids: Vec<String> = items
            .iter()
            .filter_map(ArtistsListItemVm::tile)
            .map(|tile| tile.element_id)
            .collect();
        let row_ids: Vec<String> = rows.into_iter().map(|row| row.element_id).collect();
        assert_eq!(tile_ids, row_ids);
    }

    /// Gives `album` the image `image_url` and the named feed of
    /// `with_named_feed` with the channel image `feed_image`.
    fn with_feed_image(
        album: AlbumNode,
        image_url: &str,
        feed_guid: &str,
        role: Option<&str>,
        feed_image: Option<&str>,
    ) -> AlbumNode {
        let mut album = with_named_feed(album, feed_guid, feed_guid, role, Some("both"));
        album.image_href = Some(image_url.to_owned());
        album.named_feeds[0].image_url = feed_image.map(str::to_owned);
        album
    }

    /// R24-04 (ADR 0084 Decision 12, packet 024): a feed row of the Artists
    /// list gives `ProvidedImage` when its feed has a channel image, and the
    /// mosaic when it has none. A name row never gives `ProvidedImage`, also
    /// when one of its albums names a feed with an image.
    #[test]
    fn adr_0084_artist_image_r24_04_feed_row_gives_the_feed_image() {
        let with_image = |name: &str, id: i64, cover: &str, image: Option<&str>| {
            with_feed_image(
                minimal_album(name, id),
                cover,
                "artist-guid",
                Some("artist"),
                image,
            )
        };
        let label_album = with_feed_image(
            minimal_album("Label Release", 3),
            "https://img.test/c.jpg",
            "label-guid",
            Some("label"),
            Some("https://img.test/label.jpg"),
        );
        let tree = |image: Option<&'static str>| LibraryTree {
            artists: vec![
                ArtistNode {
                    name: "Echo Chamber".to_owned(),
                    albums: vec![
                        with_image("One", 1, "https://img.test/a.jpg", image),
                        with_image("Two", 2, "https://img.test/b.jpg", image),
                    ],
                },
                ArtistNode {
                    name: "Label Act".to_owned(),
                    albums: vec![label_album.clone()],
                },
            ],
        };
        let row_art = |vm: &LibraryViewModel, label: &str| {
            vm.artists_list(ListScope::InLibrary, &ArtistGroupPages::default())
                .into_iter()
                .find(|row| row.label == label)
                .and_then(|row| row.art)
                .expect("the row gives art")
        };

        let mut vm = LibraryViewModel::new();
        vm.replace_tree(tree(Some("  https://img.test/artist.jpg  ")));
        let mosaic = CollectionArtVm::Mosaic(
            [
                "https://img.test/a.jpg",
                "https://img.test/b.jpg",
                "https://img.test/b.jpg",
                "https://img.test/a.jpg",
            ]
            .map(str::to_owned),
        );
        assert_eq!(
            row_art(&vm, "artist-guid"),
            CollectionArtVm::ProvidedImage {
                url: "https://img.test/artist.jpg".to_owned(),
                fallback: Box::new(mosaic.clone()),
            }
        );
        assert_eq!(
            row_art(&vm, "Label Act"),
            CollectionArtVm::SingleCover("https://img.test/c.jpg".to_owned()),
            "a name row gives no provided image"
        );

        let mut no_image = LibraryViewModel::new();
        no_image.replace_tree(tree(None));
        assert_eq!(row_art(&no_image, "artist-guid"), mosaic);
    }

    /// R11-05 (ADR 0084 Decision 12): each Playlists row gives the art of
    /// the one playlist image read, and the playlist page gives the first
    /// four images in playlist order.
    #[test]
    fn adr_0084_logo_frame_r11_05_playlist_rows_and_page_give_collection_art() {
        let mut vm = LibraryViewModel::new();
        let mut alpha = playlist("Alpha");
        alpha.id = 10;
        let mut zed = playlist("zed");
        zed.id = 20;
        vm.replace_playlists(vec![zed, alpha.clone()]);
        vm.replace_playlist_covers(BTreeMap::from([(
            10,
            vec!["https://img.test/a".into(), "https://img.test/b".into()],
        )]));

        let sidebar = vm.playlist_sidebar();

        assert_eq!(
            sidebar.rows[0].art,
            CollectionArtVm::Mosaic(
                [
                    "https://img.test/a",
                    "https://img.test/b",
                    "https://img.test/b",
                    "https://img.test/a"
                ]
                .map(str::to_owned)
            )
        );
        assert_eq!(
            sidebar.rows[1].art,
            CollectionArtVm::EntityColor(CollectionKind::Playlist)
        );

        let mut own_image = row();
        own_image.track_image_href = Some("https://img.test/track.jpg".into());
        own_image.album_image_href = Some("https://img.test/album-a.jpg".into());
        let mut album_only = row();
        album_only.album_image_href = Some("https://img.test/album-b.jpg".into());
        let tracks = [own_image, album_only, row()];
        assert_eq!(
            PlaylistDetailVm::new(&alpha, &tracks).collection_art(),
            CollectionArtVm::Mosaic(
                [
                    "https://img.test/track.jpg",
                    "https://img.test/album-b.jpg",
                    "https://img.test/album-b.jpg",
                    "https://img.test/track.jpg"
                ]
                .map(str::to_owned)
            )
        );
        assert_eq!(
            PlaylistDetailVm::new(&alpha, &[]).collection_art(),
            CollectionArtVm::EntityColor(CollectionKind::Playlist)
        );
    }

    /// One minimal `AlbumNode`, with no named feed. Tests that add a named
    /// feed call `with_named_feed` on the result.
    fn minimal_album(name: &str, feed_id: i64) -> AlbumNode {
        AlbumNode {
            name: name.to_owned(),
            feed_id: Some(feed_id),
            feed_guid: Some(format!("album-guid-{feed_id}")),
            feed_url: None,
            language: None,
            description: None,
            image_href: None,
            named_feeds: Vec::new(),
            identity_facts: LocalIdentityFacts::default(),
            metadata_facts: Box::new(FeedMetadataFacts::default()),
            stored_values: None,
            tracks: Vec::new(),
        }
    }

    /// Gives `album` one named feed with the given GUID, role and
    /// agreement, confirmed (`two_way_validated`), at position 0 (the
    /// primary named feed).
    fn with_named_feed(
        mut album: AlbumNode,
        feed_guid: &str,
        title: &str,
        role: Option<&str>,
        role_agreement: Option<&str>,
    ) -> AlbumNode {
        album.named_feeds = vec![NamedFeed {
            feed_guid: feed_guid.to_owned(),
            title: Some(title.to_owned()),
            position: Some(0),
            role: role.map(str::to_owned),
            role_agreement: role_agreement.map(str::to_owned),
            feed_rel: None,
            album_rel: None,
            confirmed: true,
            image_url: None,
        }];
        album
    }

    fn collaboration(album: AlbumNode) -> AlbumNode {
        let mut album = with_named_feed(album, "a-guid", "A", Some("artist"), Some("both"));
        album.named_feeds.push(NamedFeed {
            feed_guid: "b-guid".to_owned(),
            title: Some("B".to_owned()),
            position: Some(1),
            ..album.named_feeds[0].clone()
        });
        album
    }

    #[test]
    fn adr_0126_artists_count_the_release_under_each_artist_page() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(LibraryTree {
            artists: vec![ArtistNode {
                name: "A & B".to_owned(),
                albums: vec![collaboration(minimal_album("Joint release", 1))],
            }],
        });
        let rows = vm.artists_list(ListScope::InLibrary, &ArtistGroupPages::default());
        assert_eq!(rows.len(), 2);
        for (row, guid) in rows.iter().zip(["a-guid", "b-guid"]) {
            assert_eq!(
                row.open,
                DestinationListRowTarget::Publisher(guid.to_owned())
            );
            assert_eq!(row.secondary_text, "1 release");
            assert!(vm.search_lookup().is_artist_feed(guid));
        }
        assert!(vm.name_level_members("a & b").is_empty());
        assert_eq!(vm.name_feed_matches().get("a & b"), NameFeedMatch::NoFeed);
    }

    #[test]
    fn adr_0126_library_single_with_two_artist_pages_stays_one_release_row() {
        let mut joint = collaboration(scopes_album("Joint single", 1, "joint", 1, 1));
        let mut solo = scopes_album("Solo single", 2, "solo", 1, 1);
        solo.named_feeds.push(joint.named_feeds[0].clone());
        joint.tracks[0].pub_date = Some(20);
        solo.tracks[0].pub_date = Some(10);
        let vm = scopes_vm(vec![joint, solo]);
        let page = IndexNameListPage::default();
        let recent = RecentFeedsPageVm::loading();
        let expanded = BTreeSet::new();
        for sort in [ListSort::AToZ, ListSort::Newest] {
            let rows = vm.releases_list_rows(ListScope::InLibrary, sort, &page, &recent, &expanded);
            let [ReleasesListItemVm::Release(joint), ReleasesListItemVm::Release(solo)] =
                rows.items()
            else {
                panic!("each single must give one release row");
            };
            assert_eq!(joint.label, "Joint single");
            assert_eq!(solo.label, "Solo single");
        }
        assert_eq!(vm.library_single_artist_feeds(), ["a-guid", "b-guid"]);
        let key = ReleaseKey::from_index_feed_guid("joint");
        assert!(vm
            .release_page_name_links(Vec::new(), Some(&key))
            .is_empty());
        assert!(vm
            .search_lookup()
            .release_window_facts(&key)
            .unwrap()
            .group_key
            .is_none());
    }

    /// ADR 0085 Decision 7 and musicindex ADR 0102 R-WORD-7: a feed row of the
    /// Artists list lists the roles that both sides confirm. A role that one
    /// side states is not listed, and a feed with no confirmed role gives none.
    #[test]
    fn adr_0089_task_014_feed_row_lists_each_confirmed_role() {
        let confirmed = with_named_feed(
            minimal_album("Label Release", 1),
            "feed-guid",
            "Feed",
            Some("label, producer"),
            Some("both"),
        );
        let one_side = with_named_feed(
            minimal_album("Other Release", 2),
            "feed-guid",
            "Feed",
            Some("host"),
            Some("one_side"),
        );
        assert_eq!(
            confirmed_feed_roles(&[&confirmed], "feed-guid"),
            vec![KnownRole::Label, KnownRole::Producer]
        );
        assert!(confirmed_feed_roles(&[&one_side], "feed-guid").is_empty());

        // ADR 0085 Decision 7: the roles follow the sequence of musicindex
        // ADR 0097 R-ROLE-1, and a word that is not known gives no role.
        let sequence = with_named_feed(
            minimal_album("Sequence Release", 3),
            "feed-guid",
            "Feed",
            Some("sponsor, Producer, recordLabel, ARTIST"),
            Some("both"),
        );
        let roles = confirmed_feed_roles(&[&sequence], "feed-guid");
        assert_eq!(
            roles,
            vec![KnownRole::Artist, KnownRole::Producer, KnownRole::Sponsor]
        );
        assert_eq!(type_label(&roles), "Artist \u{b7} Producer \u{b7} Sponsor");
        let unknown_only = with_named_feed(
            minimal_album("Unknown Release", 4),
            "feed-guid",
            "Feed",
            Some("recordLabel"),
            Some("both"),
        );
        assert!(confirmed_feed_roles(&[&unknown_only], "feed-guid").is_empty());
    }

    fn assert_adr_0126_artist_row_types(
        artist_row: &DestinationListRowVm,
        unverified_row: &DestinationListRowVm,
        name_row: &DestinationListRowVm,
    ) {
        assert!(
            unverified_row
                .type_tag()
                .expect("inferred artist type")
                .hollow
        );
        assert_eq!(type_word(unverified_row), "Artist · role from the release");
        assert!(unverified_row.a11y_label.contains("role from the release"));
        assert!(!artist_row.type_tag().expect("stated artist type").hollow);
        assert_eq!(type_word(artist_row), "Artist");
        assert!(!name_row.type_tag().expect("name type").hollow);
        let tile = crate::view_models::artists_tiles::ArtistsTileVm::of(unverified_row);
        assert!(tile
            .second_line
            .starts_with("Artist · role from the release"));
        assert_eq!(tile.a11y_label, unverified_row.a11y_label);
    }

    /// R85-8-10: `artists_list` gives a feed row for an `Artist` feed and
    /// for an `UnverifiedArtist` feed, and a name row for a name identity.
    /// An agreed `label` feed has no row. Inferred rows show their level (ADR 0126 Decision 11.8).
    #[test]
    fn adr_0085_feed_page_artists_list_feed_and_name_rows_r85_8_10() {
        let artist_feed_album = with_named_feed(
            minimal_album("Artist Release", 1),
            "artist-guid",
            "Echo Chamber",
            Some("artist"),
            Some("both"),
        );
        let unverified_album = with_named_feed(
            minimal_album("Unverified Release", 2),
            "unverified-guid",
            "Night Owl",
            None,
            None,
        );
        let agreed_label_album = with_named_feed(
            minimal_album("Label Release", 3),
            "label-guid",
            "Sir Libre Records",
            Some("label"),
            Some("both"),
        );
        let name_only_album = minimal_album("Name Release", 4);

        let mut vm = LibraryViewModel::new();
        vm.replace_tree(LibraryTree {
            artists: vec![
                ArtistNode {
                    name: "Echo Chamber Act".to_owned(),
                    albums: vec![artist_feed_album],
                },
                ArtistNode {
                    name: "Night Owl Act".to_owned(),
                    albums: vec![unverified_album],
                },
                ArtistNode {
                    name: "Label Act".to_owned(),
                    albums: vec![agreed_label_album],
                },
                ArtistNode {
                    name: "Name Act".to_owned(),
                    albums: vec![name_only_album],
                },
            ],
        });

        let rows = vm.artists_list(ListScope::InLibrary, &ArtistGroupPages::default());
        let labels: Vec<&str> = rows.iter().map(|row| row.label.as_str()).collect();

        assert!(labels.contains(&"Echo Chamber"), "{labels:?}");
        assert!(labels.contains(&"Night Owl"), "{labels:?}");
        assert!(labels.contains(&"Name Act"), "{labels:?}");
        assert!(
            !labels.contains(&"Sir Libre Records"),
            "an agreed label feed has no row: {labels:?}"
        );
        assert!(
            labels.contains(&"Label Act"),
            "the agreed-label album falls to its name row: {labels:?}"
        );

        let artist_row = rows
            .iter()
            .find(|row| row.label == "Echo Chamber")
            .expect("the confirmed artist feed has a row");
        // Operator decision of 2026-10-18: only a name row carries "by
        // name", so a feed row and a name row with one label differ.
        assert!(
            !artist_row.secondary_text.contains("by name"),
            "{artist_row:?}"
        );
        let name_row = rows
            .iter()
            .find(|row| row.label == "Name Act")
            .expect("the name identity has a row");
        assert!(
            name_row.secondary_text.ends_with("\u{b7} by name"),
            "{name_row:?}"
        );
        assert_eq!(
            artist_row.open,
            DestinationListRowTarget::Publisher("artist-guid".to_owned())
        );
        let unverified_row = rows
            .iter()
            .find(|row| row.label == "Night Owl")
            .expect("the unverified artist feed has a row");
        assert_adr_0126_artist_row_types(artist_row, unverified_row, name_row);
        assert_eq!(
            unverified_row.open,
            DestinationListRowTarget::Publisher("unverified-guid".to_owned())
        );

        for row in &rows {
            assert!(
                !row.secondary_text.to_lowercase().contains("unverified")
                    && !row.secondary_text.to_lowercase().contains("confirm"),
                "no row text names a level: {row:?}"
            );
            assert!(
                !row.a11y_label.to_lowercase().contains("unverified")
                    && !row.a11y_label.to_lowercase().contains("confirm"),
                "no row text names a level: {row:?}"
            );
        }
    }

    /// The Haleen tree of packet 017 R17-03: one `ArtistNode` "Haleen"
    /// with 3 albums that name no feed and 3 albums with a confirmed artist
    /// feed titled "Haleen". The feed album 3 and the name album 6 are
    /// singles.
    fn haleen_tree() -> LibraryTree {
        let feed_album = |name: &str, id: i64, tracks: usize| {
            let mut album = with_named_feed(
                minimal_album(name, id),
                "haleen-feed",
                "Haleen",
                Some("artist"),
                Some("both"),
            );
            album.tracks = (0..tracks).map(|_| TrackRow::default()).collect();
            album
        };
        let name_album = |name: &str, id: i64, tracks: usize, date: i64| {
            let mut album = minimal_album(name, id);
            album.image_href = Some(format!("https://img.test/{name}.jpg"));
            album.tracks = (0..tracks)
                .map(|_| TrackRow {
                    pub_date: Some(date),
                    ..TrackRow::default()
                })
                .collect();
            album
        };
        LibraryTree {
            artists: vec![ArtistNode {
                name: "Haleen".to_owned(),
                albums: vec![
                    feed_album("Feed One", 1, 9),
                    feed_album("Feed Two", 2, 8),
                    feed_album("Feed Single", 3, 1),
                    name_album("Name One", 4, 9, 40),
                    name_album("Name Two", 5, 9, 50),
                    name_album("Name Single", 6, 1, 60),
                ],
            }],
        }
    }

    /// The feed page facts of the Haleen feed, for the 3 feed albums of
    /// [`haleen_tree`].
    fn haleen_feed_facts() -> crate::view_models::publisher_page::PublisherPageFacts {
        use crate::api::{AlbumNamesAs, RoleAgreement};
        use crate::view_models::publisher_page::{PublisherPageAlbumFact, PublisherPageFacts};
        let album = |id: i64, title: &str, tracks: i64| PublisherPageAlbumFact {
            feed_guid: Some(format!("album-guid-{id}")),
            title: Some(title.to_owned()),
            album_names_as: Some(AlbumNamesAs::Publisher),
            role_agreement: Some(RoleAgreement::Both),
            role: Some("artist".to_owned()),
            in_library: true,
            track_count: Some(tracks),
            ..PublisherPageAlbumFact::default()
        };
        PublisherPageFacts {
            publisher_feed_guid: "haleen-feed".to_owned(),
            feed_title: Some("Haleen".to_owned()),
            albums: vec![
                album(1, "Feed One", 9),
                album(2, "Feed Two", 8),
                album(3, "Feed Single", 1),
            ],
            ..PublisherPageFacts::default()
        }
    }

    /// The facts of the section "Matched by name" of the feed `feed_guid`,
    /// from the tree of `vm`, with the `MusicIndex` part `index`.
    fn matched_by_name_facts(
        vm: &LibraryViewModel,
        feed_guid: &str,
        index: NameLevelIndexState,
    ) -> MatchedByNameFacts {
        let keys = vm.matched_name_keys(feed_guid);
        MatchedByNameFacts {
            library: keys
                .iter()
                .flat_map(|key| vm.name_level_members(&key.key))
                .collect(),
            index,
            other_identity_feed_guids: vm.other_identity_feed_guids(&keys),
            keys,
        }
    }

    /// R17-03: the Haleen tree gives 3 name level members, the match
    /// `MatchedFeed`, no "Haleen · by name" row, and the feed row "6
    /// releases". The "3 vs 6" defect of 2026-10-18 goes.
    /// Packet 010 Required Change 7: the Library context follows each
    /// feed that the Library tree names, also a feed that is not an
    /// artist identity, for example a label.
    #[test]
    fn adr_0084_search_list_feed_page_context_follows_named_feeds() {
        let mut vm = LibraryViewModel::new();
        let mut tree = haleen_tree();
        tree.artists[0].albums[0] = with_named_feed(
            tree.artists[0].albums[0].clone(),
            "label-feed",
            "A Label",
            Some("label"),
            Some("both"),
        );
        vm.replace_tree(tree);
        let lookup = vm.search_lookup();

        assert!(lookup.names_feed("haleen-feed"));
        assert!(lookup.names_feed("label-feed"));
        assert!(!lookup.names_feed("other-feed"));
    }

    #[test]
    fn adr_0084_name_level_r17_03_haleen_tree() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(haleen_tree());

        assert_eq!(vm.name_level_members("haleen").len(), 3);
        assert_eq!(
            vm.name_feed_matches().get("haleen"),
            NameFeedMatch::MatchedFeed("haleen-feed".to_owned())
        );
        let rows = vm.artists_list(ListScope::InLibrary, &ArtistGroupPages::default());
        let texts: Vec<(&str, &str)> = rows
            .iter()
            .map(|row| (row.label.as_str(), row.secondary_text.as_str()))
            .collect();
        assert_eq!(texts, [("Haleen", "6 releases")]);
        assert_eq!(
            rows[0].open,
            DestinationListRowTarget::Publisher("haleen-feed".to_owned())
        );
    }

    /// R17-04 and R17-23: four names, one of them `Ambiguous`. The count of
    /// each name row equals the "In Library" fact of its page. No name row
    /// has a `MatchedFeed` key. An `Ambiguous` name keeps its row, and
    /// neither of its feed rows counts its releases.
    #[test]
    fn adr_0084_name_level_r17_04_row_count_equals_the_page_fact() {
        use crate::view_models::artist_identity::ArtistNameKey;
        use crate::view_models::name_level_page::{NameLevelPageFacts, NameLevelPageVm};

        let feed_album = |name: &str, id: i64, guid: &str, title: &str| {
            with_named_feed(
                minimal_album(name, id),
                guid,
                title,
                Some("artist"),
                Some("both"),
            )
        };
        let mut tree = haleen_tree();
        tree.artists.extend([
            ArtistNode {
                name: "Alpha".to_owned(),
                albums: vec![
                    minimal_album("Alpha One", 10),
                    minimal_album("Alpha Two", 11),
                ],
            },
            ArtistNode {
                name: "beta ".to_owned(),
                albums: vec![minimal_album("Beta One", 12)],
            },
            ArtistNode {
                name: "Shared".to_owned(),
                albums: vec![
                    minimal_album("Shared Name Only", 13),
                    feed_album("Other Feed Album", 14, "other-feed", "Other"),
                ],
            },
            ArtistNode {
                name: "Act A".to_owned(),
                albums: vec![feed_album("Shared Feed Album", 15, "shared-feed", "Shared")],
            },
        ]);
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(tree);
        let matches = vm.name_feed_matches();
        assert_eq!(matches.get("shared"), NameFeedMatch::Ambiguous);

        let rows = vm.artists_list(ListScope::InLibrary, &ArtistGroupPages::default());
        let mut name_rows = 0;
        for row in &rows {
            let DestinationListRowTarget::ArtistName(key) = &row.open else {
                continue;
            };
            name_rows += 1;
            assert!(!matches!(
                matches.get(&key.key),
                NameFeedMatch::MatchedFeed(_)
            ));
            let page = NameLevelPageVm::new(NameLevelPageFacts {
                key: key.clone(),
                library: vm.name_level_members(&key.key),
                index: NameLevelIndexState::NotRequested,
                other_identity_feed_guids: BTreeSet::new(),
                matched_feed: None,
            });
            let in_library = page
                .header_facts()
                .into_iter()
                .find(|fact| fact.label == "In Library")
                .map(|fact| fact.value)
                .expect("the page gives the In Library fact");
            let count = row.secondary_text.split(' ').next().unwrap_or_default();
            assert_eq!(count, in_library, "{row:?}");
        }
        assert_eq!(name_rows, 3, "Alpha, beta and Shared keep a row");
        let text = |label: &str| {
            rows.iter()
                .find(|row| row.label == label)
                .map(|row| row.secondary_text.clone())
                .unwrap_or_default()
        };
        // The feed row "Shared" and the name row "Shared" are two rows, in
        // two groups (musicindex ADR 0057 R-ARTIST-1).
        let shared_name = rows
            .iter()
            .find(|row| {
                row.label == "Shared" && matches!(row.open, DestinationListRowTarget::ArtistName(_))
            })
            .map(|row| row.secondary_text.clone());
        assert_eq!(shared_name.as_deref(), Some("1 release \u{b7} by name"));
        assert_eq!(text("Other"), "1 release");
        assert_eq!(text("Haleen"), "6 releases");
        for feed_guid in ["shared-feed", "other-feed"] {
            assert!(
                vm.matched_name_keys(feed_guid)
                    .iter()
                    .all(|key| key.key != "shared"),
                "an Ambiguous name is no matched key of {feed_guid}"
            );
        }
        let beta = rows
            .iter()
            .find(|row| row.label == "beta ")
            .expect("the label is the raw text");
        assert_eq!(
            beta.open,
            DestinationListRowTarget::ArtistName(ArtistNameKey::new("beta", "beta "))
        );
    }

    /// R17-18: a tree change that adds a Library album of the name gives
    /// "In Library" n + 1 and one more row on the next page, with no new
    /// request.
    #[test]
    fn adr_0084_name_level_r17_18_tree_change_updates_the_page() {
        use crate::view_models::artist_identity::ArtistNameKey;
        use crate::view_models::name_level_page::{NameLevelPageFacts, NameLevelPageVm};

        let page = |vm: &LibraryViewModel| {
            NameLevelPageVm::new(NameLevelPageFacts {
                key: ArtistNameKey::from_text("Alpha"),
                library: vm.name_level_members("alpha"),
                index: NameLevelIndexState::NotRequested,
                other_identity_feed_guids: BTreeSet::new(),
                matched_feed: None,
            })
        };
        let rows_of = |page: &NameLevelPageVm| {
            page.sections()
                .iter()
                .map(|section| section.rows.len())
                .sum::<usize>()
        };
        let mut tree = LibraryTree {
            artists: vec![ArtistNode {
                name: "Alpha".to_owned(),
                albums: vec![minimal_album("One", 1)],
            }],
        };
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(tree.clone());
        assert_eq!(rows_of(&page(&vm)), 1);

        tree.artists[0].albums.push(minimal_album("Two", 2));
        vm.replace_tree(tree);
        let after = page(&vm);
        assert_eq!(rows_of(&after), 2);
        assert!(after
            .header_facts()
            .iter()
            .any(|fact| fact.label == "In Library" && fact.value == "2"));
    }

    /// R17-25: the feed page section of the Haleen tree. The 3 feed albums
    /// are in "Albums and EPs" and "Singles". "Matched by name" comes last
    /// with the 3 name-only albums, the note, the detail line, "In Library"
    /// and an open action.
    #[test]
    fn adr_0084_name_level_r17_25_feed_page_section() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(haleen_tree());
        let page = PublisherPageVm::new(haleen_feed_facts()).with_matched_by_name(
            matched_by_name_facts(&vm, "haleen-feed", NameLevelIndexState::NotRequested),
        );

        let sections = page.sections();
        let headings: Vec<&str> = sections
            .iter()
            .map(|section| section.heading.as_str())
            .collect();
        assert_eq!(headings, ["Albums and EPs", "Singles", "Matched by name"]);
        assert_eq!(sections[0].rows.len() + sections[1].rows.len(), 3);
        let matched = &sections[2];
        assert_eq!(matched.note, Some(PublisherPageVm::matched_by_name_note()));
        let titles: Vec<&str> = matched.rows.iter().map(|row| row.title.text()).collect();
        assert_eq!(
            titles,
            ["Name Single", "Name Two", "Name One"],
            "newest first"
        );
        for row in &matched.rows {
            assert_eq!(
                row.detail_line.as_deref(),
                Some("names \"Haleen\", no feed")
            );
            assert!(row.in_library);
            assert!(row.open.is_some());
        }
        assert!(sections[0].note.is_none() && sections[0].status.is_none());
    }

    /// R17-26: the `MusicIndex` part of the section. A row of a matched key
    /// with a new feed GUID is in the section. A row whose feed GUID is in
    /// another section is absent. `Loading` and `Failed` give the status,
    /// and the Library rows stay. With no Library row and `Loaded` with no
    /// row, the section is absent.
    #[test]
    fn adr_0084_name_level_r17_26_feed_page_section_index_part() {
        use crate::view_models::name_level_page::{NameLevelIndexRelease, ReleaseListStatus};

        let mut vm = LibraryViewModel::new();
        vm.replace_tree(haleen_tree());
        let index_row = |guid: &str| NameLevelIndexRelease {
            feed_guid: guid.to_owned(),
            title: Some(guid.to_owned()),
            release_artist: Some("Haleen".to_owned()),
            episode_count: Some(1),
            ..NameLevelIndexRelease::default()
        };
        let section_of = |index: NameLevelIndexState| {
            PublisherPageVm::new(haleen_feed_facts())
                .with_matched_by_name(matched_by_name_facts(&vm, "haleen-feed", index))
                .sections()
                .into_iter()
                .find(|section| section.heading == "Matched by name")
        };

        let loaded = section_of(NameLevelIndexState::Loaded {
            releases: vec![index_row("new-guid"), index_row("album-guid-1")],
            more_available: false,
        })
        .expect("the section shows");
        let guids: Vec<Option<&str>> = loaded
            .rows
            .iter()
            .map(|row| row.feed_guid.as_deref())
            .collect();
        assert!(guids.contains(&Some("new-guid")));
        assert!(
            !guids.contains(&Some("album-guid-1")),
            "the release shows one time"
        );
        assert_eq!(loaded.rows.len(), 4);

        let loading = section_of(NameLevelIndexState::Loading).expect("the section shows");
        assert_eq!(
            loading.status,
            Some(ReleaseListStatus::Loading(
                crate::view_models::name_level_page::NameLevelPageVm::loading_text()
            ))
        );
        assert_eq!(loading.rows.len(), 3);
        let failed = section_of(NameLevelIndexState::Failed {
            detail: "timeout".to_owned(),
        })
        .expect("the section shows");
        assert!(matches!(
            failed.status,
            Some(ReleaseListStatus::Failed { .. })
        ));
        assert_eq!(failed.rows.len(), 3, "the Library rows stay");

        let no_library =
            PublisherPageVm::new(haleen_feed_facts()).with_matched_by_name(MatchedByNameFacts {
                keys: vec![crate::view_models::artist_identity::ArtistNameKey::from_text("Haleen")],
                index: NameLevelIndexState::Loaded {
                    releases: Vec::new(),
                    more_available: false,
                },
                ..MatchedByNameFacts::default()
            });
        assert!(no_library
            .sections()
            .iter()
            .all(|section| section.heading != "Matched by name"));
    }

    /// R17-27: the Artists feed row count is the count of the feed members
    /// plus the members of each matched key. It equals the Library rows of
    /// the feed sections plus the Library rows of "Matched by name".
    #[test]
    fn adr_0084_name_level_r17_27_feed_row_count_equals_the_page_rows() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(haleen_tree());
        let matched: usize = vm
            .matched_name_keys("haleen-feed")
            .iter()
            .map(|key| vm.name_level_members(&key.key).len())
            .sum();
        assert_eq!(matched, 3);
        let page_rows: usize = PublisherPageVm::new(haleen_feed_facts())
            .with_matched_by_name(matched_by_name_facts(
                &vm,
                "haleen-feed",
                NameLevelIndexState::NotRequested,
            ))
            .sections()
            .iter()
            .flat_map(|section| section.rows.iter())
            .filter(|row| row.in_library)
            .count();
        let row = vm.artists_list(ListScope::InLibrary, &ArtistGroupPages::default());
        assert_eq!(row[0].secondary_text, format!("{} releases", 3 + matched));
        assert_eq!(page_rows, 3 + matched);
    }

    /// R16-21 (added by packet 017, because packet 016 came first): in
    /// "Everything", a Library name row and a `MusicIndex` name row whose
    /// key gives `MatchedFeed` give no row. The Library feed row count
    /// includes the matched Library releases. A `NoFeed` `MusicIndex` name
    /// row stays.
    #[test]
    fn adr_0084_scopes_r16_21_matched_name_rows_in_everything() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(haleen_tree());
        let rows: Vec<crate::api::ArtistNameRow> = serde_json::from_value(serde_json::json!([
            {"kind": "name", "name": "Haleen", "sort_name": "haleen", "key": "haleen",
             "release_count": 1},
            {"kind": "name", "name": "Nobody Else", "sort_name": "nobody else",
             "key": "nobody else", "release_count": 2}
        ]))
        .unwrap();
        let page = ArtistGroupPages::loaded(&rows, false);

        let everything = vm.artists_list(ListScope::All, &page);
        let texts: Vec<(&str, &str)> = everything
            .iter()
            .map(|row| (row.label.as_str(), row.secondary_text.as_str()))
            .collect();
        assert_eq!(
            texts,
            [
                ("Haleen", "6 in Library"),
                (
                    "Nobody Else",
                    "Not in Library \u{b7} by name \u{b7} 2 releases"
                ),
            ]
        );
    }

    /// R16-10 (ADR 0084 packet 016): in "Everything", a Library row gives
    /// "n in Library" and keeps its label and its target, and a `MusicIndex`
    /// row of the same feed GUID or the same name key gives no second row.
    /// In "Library", the row text stays "n release(s)".
    #[test]
    fn adr_0084_scopes_r16_10_artists_rows_in_each_scope() {
        let artist_feed_album = with_named_feed(
            minimal_album("Artist Release", 1),
            "artist-guid",
            "Echo Chamber",
            Some("artist"),
            Some("both"),
        );
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(LibraryTree {
            artists: vec![
                ArtistNode {
                    name: "Echo Chamber Act".to_owned(),
                    albums: vec![artist_feed_album],
                },
                ArtistNode {
                    name: "Name Act".to_owned(),
                    albums: vec![minimal_album("Name Release", 2)],
                },
            ],
        });

        let library = vm.artists_list(ListScope::InLibrary, &ArtistGroupPages::default());
        let texts: Vec<(&str, &str)> = library
            .iter()
            .map(|row| (row.label.as_str(), row.secondary_text.as_str()))
            .collect();
        assert_eq!(
            texts,
            [
                ("Echo Chamber", "1 release"),
                ("Name Act", "1 release \u{b7} by name")
            ]
        );

        let rows: Vec<crate::api::ArtistNameRow> = serde_json::from_value(serde_json::json!([
            {"kind": "publisher", "name": "Echo Chamber (MusicIndex)",
             "sort_name": "echo chamber", "key": "artist-guid", "feed_guid": "artist-guid",
             "agreed_roles": ["artist"], "first_named_count": 1},
            {"kind": "name", "name": "NAME ACT", "sort_name": "name act", "key": "name act",
             "release_count": 4},
            {"kind": "publisher", "name": "Other Feed", "sort_name": "other feed",
             "key": "other-guid", "feed_guid": "other-guid",
             "agreed_roles": ["artist"], "first_named_count": 1}
        ]))
        .unwrap();
        let page = ArtistGroupPages::loaded(&rows, false);

        let everything = vm.artists_list(ListScope::All, &page);
        let texts: Vec<(&str, &str)> = everything
            .iter()
            .map(|row| (row.label.as_str(), row.secondary_text.as_str()))
            .collect();
        assert_eq!(
            texts,
            [
                ("Echo Chamber", "1 in Library"),
                ("Other Feed", "Not in Library"),
                ("Name Act", "1 in Library \u{b7} by name"),
            ],
            "the stated artists come before the names (musicindex ADR 0057)"
        );
        assert_eq!(everything[0].open, library[0].open);
        assert_eq!(everything[2].open, library[1].open);
        assert_eq!(everything[0].element_id, library[0].element_id);
        assert_eq!(
            everything[1].open,
            DestinationListRowTarget::IndexPublisher("other-guid".to_owned())
        );
    }

    /// Musicindex ADR 0057 R-ARTIST-1: each artist list shows the stated
    /// artists, then the inferred artists, then the artist names with no
    /// feed, and a list never mixes two groups in one sequence. The input is
    /// mixed: Library rows and node rows of each group, with names that would
    /// interleave in one A to Z sequence. The check covers the Artists list
    /// in the scope In Library, the scope All, the sort Newest of the scope
    /// All, and the Artists tab of the search results.
    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "one guard checks each list and the search tab with one mixed input"
    )]
    fn adr_0057_r_artist_1_groups_never_mix() {
        use crate::view_models::artist_groups::ArtistGroup::{Inferred, Names, Stated};
        use crate::view_models::search_results::{
            IndexSearchResultRows, SearchResultItemVm, SearchResultsInspectorPageVm,
            SearchResultsTab,
        };

        let fix = "Fix: show each group in its own section, in the order stated, inferred, names, \
                   and apply the sort and the letter inside each group (src/view_models/artist_groups.rs).";
        let stated_album = with_named_feed(
            minimal_album("Stated Release", 1),
            "lib-stated",
            "Mid Stated (Library)",
            Some("artist"),
            Some("both"),
        );
        let inferred_album = with_named_feed(
            minimal_album("Inferred Release", 2),
            "lib-inferred",
            "Mid Inferred (Library)",
            None,
            None,
        );
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(LibraryTree {
            artists: vec![
                ArtistNode {
                    name: "x".to_owned(),
                    albums: vec![stated_album],
                },
                ArtistNode {
                    name: "y".to_owned(),
                    albums: vec![inferred_album],
                },
                ArtistNode {
                    name: "Mid Name (Library)".to_owned(),
                    albums: vec![minimal_album("Name Release", 3)],
                },
            ],
        });
        let node_rows: Vec<crate::api::ArtistNameRow> = serde_json::from_value(serde_json::json!([
            {"kind": "name", "name": "Aaa Name", "sort_name": "aaa name", "key": "aaa name",
             "release_count": 1, "newest_release_at": 10},
            {"kind": "publisher", "name": "Aaa Inferred", "sort_name": "aaa inferred",
             "key": "n-inferred", "feed_guid": "n-inferred",
             "agreed_roles": [], "first_named_count": 2, "newest_release_at": 20},
            {"kind": "publisher", "name": "Zzz Stated", "sort_name": "zzz stated",
             "key": "n-stated", "feed_guid": "n-stated",
             "agreed_roles": ["artist"], "first_named_count": 1, "newest_release_at": 30},
            {"kind": "publisher", "name": "Zzz Inferred", "sort_name": "zzz inferred",
             "key": "n-inferred-2", "feed_guid": "n-inferred-2",
             "agreed_roles": [], "first_named_count": 1, "newest_release_at": 40},
            {"kind": "name", "name": "Zzz Name", "sort_name": "zzz name", "key": "zzz name",
             "release_count": 1, "newest_release_at": 50},
            {"kind": "publisher", "name": "Mmm Label", "sort_name": "mmm label",
             "key": "n-label", "feed_guid": "n-label",
             "agreed_roles": ["label"], "first_named_count": 0}
        ]))
        .unwrap();
        let pages = ArtistGroupPages::loaded(&node_rows, false);
        let group_of = |label: &str| match label {
            "Mid Stated (Library)" | "Zzz Stated" => Stated,
            "Mid Inferred (Library)" | "Aaa Inferred" | "Zzz Inferred" => Inferred,
            "Mid Name (Library)" | "Aaa Name" | "Zzz Name" => Names,
            other => panic!("musicindex ADR 0057 R-ARTIST-1: the row {other} has no group. {fix}"),
        };
        let mut check_sections = |what: &str, scope: ListScope, newest: bool| {
            vm.set_list_scope(ListPageKey::Artists, scope);
            vm.set_index_sorts(NodeSorts {
                sort: true,
                artist_newest: newest,
                playlist_links: false,
                search_medium: false,
                search_role_filter: false,
                host_list: false,
            });
            vm.set_list_sort(
                ListPageKey::Artists,
                if newest {
                    ListSort::Newest
                } else {
                    ListSort::AToZ
                },
            );
            let sections = vm.artists_sections(scope, &pages);
            let groups: Vec<_> = sections.iter().map(|section| section.group).collect();
            assert_eq!(
                groups,
                [Stated, Inferred, Names],
                "musicindex ADR 0057 R-ARTIST-1 ({what}): the groups come in the order stated, inferred, names. {fix}"
            );
            let mut last_group = Stated;
            for section in &sections {
                assert!(
                    section.heading.is_some(),
                    "musicindex ADR 0057 R-ARTIST-1 ({what}): each group has a heading. {fix}"
                );
                for row in &section.rows {
                    let group = group_of(&row.label);
                    assert_eq!(
                        group, section.group,
                        "musicindex ADR 0057 R-ARTIST-1 ({what}): the row {} is in the section of another group. {fix}",
                        row.label
                    );
                    assert!(group >= last_group, "{what}: {fix}");
                    last_group = group;
                }
            }
            let labels: Vec<_> = sections
                .iter()
                .flat_map(|section| section.rows.iter().map(|row| row.label.clone()))
                .collect();
            assert_eq!(
                labels.len(),
                if scope == ListScope::All { 8 } else { 3 },
                "{what}"
            );
            sections
        };
        let in_library = check_sections("In Library", ListScope::InLibrary, false);
        assert_eq!(in_library.iter().map(|s| s.rows.len()).sum::<usize>(), 3);
        let all = check_sections("All, A to Z", ListScope::All, false);
        let labels = |section: &ArtistSection| -> Vec<String> {
            section.rows.iter().map(|row| row.label.clone()).collect()
        };
        assert_eq!(labels(&all[0]), ["Mid Stated (Library)", "Zzz Stated"]);
        assert_eq!(
            labels(&all[1]),
            ["Aaa Inferred", "Mid Inferred (Library)", "Zzz Inferred"]
        );
        assert_eq!(
            labels(&all[2]),
            ["Aaa Name", "Mid Name (Library)", "Zzz Name"]
        );
        let newest = check_sections("All, Newest", ListScope::All, true);
        assert_eq!(
            labels(&newest[2]),
            ["Zzz Name", "Aaa Name", "Mid Name (Library)"],
            "Newest orders inside the group, and a row with no date comes last"
        );

        // The Artists tab of the search results.
        let mut search = SearchResultsInspectorPageVm::new("q");
        let feed_row = |guid: &str, label: &str, roles: &[&str], first_named: i64| {
            let roles: Vec<String> = roles.iter().map(|role| (*role).to_owned()).collect();
            let mut row = crate::view_models::search_results::ArtistResultDisplay::new(
                format!("index-feed-page:{guid}"),
                label,
            );
            row.link_class = Some(
                crate::view_models::artists_everything::FeedLinkClass::from_link_facts(
                    Some(&roles),
                    Some(first_named),
                ),
            );
            row
        };
        let name_row = |label: &str| {
            crate::view_models::search_results::ArtistResultDisplay::new(
                format!("index-artist:{label}"),
                label,
            )
        };
        search.replace_index_results(IndexSearchResultRows {
            artists: vec![
                (1, name_row("Aaa Name")),
                (2, feed_row("i1", "Bbb Inferred", &[], 2)),
                (3, feed_row("s1", "Ccc Stated", &["artist"], 1)),
                (4, name_row("Ddd Name")),
                (5, feed_row("i2", "Eee Inferred", &[], 1)),
                (6, feed_row("s2", "Fff Stated", &["artist"], 1)),
            ],
            ..IndexSearchResultRows::default()
        });
        search.set_tab(SearchResultsTab::Artists);
        let lookup = vm.search_lookup();
        let mut sequence: Vec<(&str, Vec<String>)> = Vec::new();
        for item in search.visible_items(&lookup) {
            match item {
                SearchResultItemVm::ArtistGroupHeading(group) => {
                    sequence.push((group.slug(), Vec::new()));
                }
                SearchResultItemVm::Row(row) => sequence
                    .last_mut()
                    .expect("a heading comes before each row")
                    .1
                    .push(row.label),
                SearchResultItemVm::Heading(_)
                | SearchResultItemVm::WindowGroup(_)
                | SearchResultItemVm::FeedsHeading => {}
            }
        }
        assert_eq!(
            sequence,
            [
                ("stated", vec!["Ccc Stated".to_owned(), "Fff Stated".to_owned()]),
                ("inferred", vec!["Bbb Inferred".to_owned(), "Eee Inferred".to_owned()]),
                ("names", vec!["Aaa Name".to_owned(), "Ddd Name".to_owned()]),
            ],
            "musicindex ADR 0057 R-ARTIST-1 (search): the Artists tab shows the stated artists, the inferred artists and the names, each under its heading, with the sort inside each group. {fix}"
        );
    }

    #[test]
    fn library_view_model_album_description_state_is_sticky_per_feed() {
        let mut vm = LibraryViewModel::new();
        let long = Some("one\ntwo\nthree\nfour\nfive\nsix");

        assert_eq!(
            vm.album_description_state(7, long),
            DescriptionState::AutoCollapsed
        );

        vm.toggle_album_description(7, long);
        assert_eq!(
            vm.album_description_state(7, Some("short")),
            DescriptionState::UserExpanded
        );
        assert_eq!(
            vm.album_description_state(8, Some("short")),
            DescriptionState::AutoExpanded
        );
    }

    #[test]
    fn library_view_model_track_description_state_is_sticky_per_track() {
        let mut vm = LibraryViewModel::new();
        let long = Some("one\ntwo\nthree\nfour\nfive\nsix");

        assert_eq!(
            vm.track_description_state(11, long),
            DescriptionState::AutoCollapsed
        );

        vm.set_track_description_state(11, DescriptionState::UserExpanded);

        assert_eq!(
            vm.track_description_state(11, Some("short")),
            DescriptionState::UserExpanded
        );
        assert_eq!(
            vm.track_description_state(12, Some("short")),
            DescriptionState::AutoExpanded
        );
    }

    #[test]
    fn library_chrome_display_projects_shell_labels() {
        let display = LibraryViewModel::chrome_display();
        assert_eq!(display.search_button_id, "lib-search-btn");
        assert_eq!(display.playlist_detail_scroll_id, "playlist-detail-scroll");
        assert_eq!(display.track_detail_scroll_id, "track-detail-scroll");
        assert_eq!(display.search_placeholder, "Search your library...");
        assert_eq!(
            display.new_playlist_placeholder,
            "New playlist name\u{2026}"
        );
        assert_eq!(display.search_heading, "Search Library");
        assert_eq!(display.search_button_label, "Search");
    }

    #[test]
    fn library_status_snapshot_classifies_error_prefix() {
        let mut vm = LibraryViewModel::new();
        vm.set_error_status("offline");

        let status = vm.status_snapshot();

        assert_eq!(status.text, "Error: offline");
        assert!(status.is_error);

        let mut vm = LibraryViewModel::new();
        vm.finish_library_reload(0);
        let status = vm.status_snapshot();
        assert_eq!(status.text, "0 library tracks");
        assert!(!status.is_error);
    }

    /// Builds a sample write failure for one generation. The test
    /// `adr_0075_observation_failures_survive_navigation_and_preserve_operation_state`
    /// uses it to keep its own body short.
    fn sample_observation_write_failure(
        generation: i64,
    ) -> crate::provider_observation::ObservationWriteFailure {
        use crate::provider_observation::{
            ObservationOutcome, ObservationStorageError, ObservationWriteFailure, ProviderKind,
            ProviderObservation, ProviderRequestSpec, RequestToken,
        };
        use serde_json::json;
        use std::sync::Arc;

        ObservationWriteFailure {
            token: RequestToken {
                key: "private request".into(),
                write_state: Arc::new(std::sync::Mutex::new(
                    crate::provider_observation::RequestWriteState::Ready,
                )),
                generation,
                provider_id: 1,
                resource_id: 1,
                subject_id: None,
                spec: Arc::new(ProviderRequestSpec {
                    provider: ProviderKind::MusicIndex,
                    provider_identity: "private endpoint".into(),
                    request_uri: "private URI".into(),
                    requested_subject: None,
                    requested_parameters: json!({}),
                    profile: json!({}),
                    started_at_us: 10,
                }),
            },
            observation: Arc::new(ProviderObservation {
                body: Some(Arc::from(b"private response".as_slice())),
                http_status: Some(200),
                response_uri: Some("private URI".into()),
                interpretation: json!({}),
                source_revision: None,
                source_times: json!({}),
                decoder_version: "test".into(),
                outcome: ObservationOutcome::Success,
                failure: None,
                finished_at_us: 20,
                fetched_at_us: Some(19),
                occurrence: json!({}),
                coverage: Vec::new(),
            }),
            operation: ObservationStorageError::ResponseWrite,
            retry: crate::provider_observation::StorageRetry::VerifiedRollback,
        }
    }

    /// Builds a sample observation receipt for one generation. The test
    /// `adr_0075_observation_failures_survive_navigation_and_preserve_operation_state`
    /// uses it to keep its own body short.
    fn sample_observation_receipt(
        generation: i64,
    ) -> crate::provider_observation::ObservationReceipt {
        use serde_json::json;

        crate::provider_observation::ObservationReceipt {
            observation_id: generation,
            generation: 100 + generation,
            provider_id: 1,
            resource_id: 1,
            request_uri: "private URI".into(),
            response_uri: None,
            body_key: None,
            started_at_us: 10,
            finished_at_us: 20,
            fetched_at_us: Some(19),
            occurrence: json!({}),
            outcome: crate::provider_observation::ObservationOutcome::Success,
            retention: crate::provider_observation::ObservationRetention::Unknown,
            collections: Vec::new(),
        }
    }

    #[test]
    fn adr_0075_observation_failures_survive_navigation_and_preserve_operation_state() {
        use crate::application::errors::command::CommandError;
        use crate::provider_observation::ObservationStorageError;
        use std::sync::Arc;
        let mut vm = LibraryViewModel::new();
        vm.selected_id = Some(42);
        vm.busy = sample_busy_items();
        vm.library_loading = true;
        let plan = LibraryRemovalPlan::new(
            LibraryRemovalTarget::Track(42),
            LibraryRemovalImpact::Track {
                playlist_reference_count: 1,
                show_cue_reference_count: 0,
            },
        );
        assert!(!vm.confirm_library_removal(plan, RemovalConfirmation::WhenReferenced));
        let before = vm.pending_library_removal_confirmation();
        for generation in [1, 2] {
            let failure = sample_observation_write_failure(generation);
            vm.retain_observation_failure(&CommandError::ObservationWriteFailure(Arc::new(
                crate::provider_observation::ObservationCommandFailure {
                    read_error: None,
                    write_failure: Some(Arc::new(failure)),
                    storage_error: None,
                    receipts: Arc::from([sample_observation_receipt(generation)]),
                },
            )));
            assert_eq!(
                vm.observation_failures.len(),
                usize::try_from(generation).unwrap()
            );
            assert_eq!(vm.busy, sample_busy_items());
            assert!(vm.library_loading);
            assert_eq!(vm.pending_library_removal_confirmation(), before);
            assert!(vm.status_snapshot().is_error);
            assert!(!vm.status_snapshot().text.contains("private"));
            assert!(!vm.status_snapshot().text.contains("unavailable"));
            vm.selected_id = Some(43);
        }
        assert_eq!(vm.observation_receipts.len(), 2);
        assert_eq!(vm.selected_id, Some(43));
        assert_eq!(
            vm.observation_failures[&1].observation.fetched_at_us,
            Some(19)
        );
        vm.retain_observation_failure(&CommandError::Query(
            ObservationStorageError::RequestAllocation.to_string(),
        ));
        assert_eq!(vm.observation_failures.len(), 2);
        assert!(vm.library_loading);
        vm.finish_library_reload(2);
        assert_eq!(vm.observation_receipts.len(), 2);
        assert_eq!(vm.observation_failures.len(), 2);
    }

    #[test]
    fn library_view_model_projects_hig_removal_confirmation_display() {
        let mut vm = LibraryViewModel::new();
        let plan = LibraryRemovalPlan::new(
            LibraryRemovalTarget::Track(7),
            LibraryRemovalImpact::Track {
                playlist_reference_count: 1,
                show_cue_reference_count: 0,
            },
        );

        assert!(!vm.confirm_library_removal(plan, RemovalConfirmation::WhenReferenced));
        let display = vm
            .pending_library_removal_confirmation()
            .expect("playlist-referenced removal should require confirmation");

        assert_eq!(display.title, "Remove Track from Library?");
        assert_eq!(
            display.message,
            "This track is in 1 playlist. Removing it from the library will make it unavailable for playlist playback."
        );
        assert_eq!(display.cancel_label, "Cancel");
        assert_eq!(display.remove_label, "Remove");
    }

    #[test]
    fn feed_update_display_projects_toolbar_action_labels() {
        let mut vm = LibraryViewModel::new();
        let display = vm.feed_update_display();
        assert_eq!(display.state_label, None);
        assert_eq!(display.status_message, None);
        assert_eq!(display.action.kind, FeedUpdateActionKind::CheckAllFeeds);
        assert_eq!(display.action.button_id, "check-all-feeds");
        assert_eq!(display.action.label, "Check all feeds");
        assert!(!display.action.disabled);

        vm.begin_all_feed_check(3);
        let display = vm.feed_update_display();
        assert_eq!(display.state_label, None);
        assert_eq!(
            display.status_message.as_deref(),
            Some("Checking 3 feeds...")
        );
        assert_eq!(display.action.kind, FeedUpdateActionKind::CheckAllFeeds);
        assert_eq!(display.action.button_id, "check-all-feeds");
        assert_eq!(display.action.label, "Checking...");
        assert!(display.action.disabled);

        vm.finish_all_feed_check_with_route_repair(FeedCheckRouteRepairOutcome::new(
            3, 0, 0, 0, 0, 0,
        ));
        vm.begin_feed_view_check(1);
        vm.finish_feed_view_check(
            1,
            Ok(Some(feed_service::StaleFeed {
                feed_id: 1,
                feed_guid: "feed-1".into(),
                title: Some("Feed".into()),
                new_updated_at: 10,
            })),
        );
        let display = vm.feed_update_display();
        assert_eq!(display.state_label, Some("Update available"));
        assert_eq!(display.status_message.as_deref(), Some("1 feed changed"));
        assert_eq!(display.action.kind, FeedUpdateActionKind::ApplyUpdates);
        assert_eq!(display.action.button_id, "apply-feed-updates");
        assert_eq!(display.action.label, "Apply updates (1)");
        assert!(!display.action.disabled);
    }

    #[test]
    fn library_view_model_toggle_creating_playlist_flips_flag() {
        let mut vm = LibraryViewModel::new();
        assert!(!vm.playlist_sidebar().creating_playlist);
        vm.toggle_creating_playlist();
        assert!(vm.playlist_sidebar().creating_playlist);
        vm.close_creating_playlist();
        assert!(!vm.playlist_sidebar().creating_playlist);
        vm.toggle_creating_playlist();
        assert!(vm.playlist_sidebar().creating_playlist);
        vm.toggle_creating_playlist();
        assert!(!vm.playlist_sidebar().creating_playlist);
    }

    #[test]
    fn library_view_model_tracks_playlist_rename_state() {
        let mut vm = LibraryViewModel::new();
        vm.toggle_creating_playlist();

        vm.begin_playlist_rename(7);

        assert_eq!(vm.renaming_playlist_id(), Some(7));
        assert!(vm.is_renaming_playlist(7));
        assert!(!vm.is_renaming_playlist(8));
        assert!(!vm.playlist_sidebar().creating_playlist);

        vm.select_playlist(7);
        assert_eq!(vm.renaming_playlist_id(), Some(7));

        vm.select_playlist(8);
        assert_eq!(vm.renaming_playlist_id(), None);

        vm.begin_playlist_rename(9);
        vm.cancel_playlist_rename();
        assert_eq!(vm.renaming_playlist_id(), None);
    }

    #[test]
    fn adr_0075_library_observation_receipt_retention_preserves_confirmation_loading_and_busy_state(
    ) {
        use crate::application::errors::command::{CommandError, ObservedQueryFailure};
        use crate::provider_observation::{
            ObservationOutcome, ObservationReceipt, ObservationRetention,
        };
        let mut vm = LibraryViewModel::new();
        vm.selected_id = Some(42);
        vm.busy = sample_busy_items();
        vm.library_loading = true;
        let plan = LibraryRemovalPlan::new(
            LibraryRemovalTarget::Track(42),
            LibraryRemovalImpact::Track {
                playlist_reference_count: 1,
                show_cue_reference_count: 0,
            },
        );
        assert!(!vm.confirm_library_removal(plan, RemovalConfirmation::WhenReferenced));
        let confirmation = vm.pending_library_removal_confirmation();
        let status = vm.status.clone();
        let receipt = ObservationReceipt {
            observation_id: 1,
            generation: 1,
            provider_id: 1,
            resource_id: 1,
            request_uri: "private URI".into(),
            response_uri: None,
            body_key: None,
            started_at_us: 10,
            finished_at_us: 20,
            fetched_at_us: Some(19),
            occurrence: serde_json::json!({}),
            outcome: ObservationOutcome::Success,
            retention: ObservationRetention::Unknown,
            collections: Vec::new(),
        };
        vm.retain_observation_receipts(std::slice::from_ref(&receipt));
        let mut later = receipt.clone();
        later.generation = 2;
        let failure = CommandError::ObservedQueryFailure(std::sync::Arc::new(
            ObservedQueryFailure::new("ordinary cause".into(), vec![later.clone()]),
        ));
        vm.retain_query_evidence(&failure);
        vm.retain_observation_receipts(std::slice::from_ref(&receipt));
        assert_eq!(vm.observation_receipts.len(), 2);
        assert_eq!(vm.observation_receipts[&1], receipt);
        assert_eq!(vm.observation_receipts[&2], later);
        assert_eq!(vm.selected_id, Some(42));
        assert_eq!(vm.busy, sample_busy_items());
        assert!(vm.library_loading);
        assert_eq!(vm.pending_library_removal_confirmation(), confirmation);
        assert_eq!(vm.status, status);
    }

    #[test]
    fn library_view_model_tracks_playlist_snapshot_replacement() {
        let mut vm = LibraryViewModel::new();
        let mut track = row();
        track.id = 42;

        vm.replace_playlist_tracks(vec![track]);

        assert_eq!(vm.snapshot.playlist_tracks.len(), 1);
        assert_eq!(vm.snapshot.playlist_tracks[0].id, 42);
    }

    #[test]
    fn library_view_model_library_reload_status_pluralizes_track_count() {
        let mut vm = LibraryViewModel::new();

        vm.finish_library_reload(1);
        assert_eq!(vm.status(), "1 library track");

        vm.finish_library_reload(2);
        assert_eq!(vm.status(), "2 library tracks");
    }

    #[test]
    fn library_view_model_begin_library_reload_sets_loading_flag() {
        let mut vm = LibraryViewModel::new();
        assert!(!vm.is_library_loading());

        vm.begin_library_reload();
        assert!(vm.is_library_loading());
        assert_eq!(vm.status(), "Loading library\u{2026}");
        assert!(!vm.status_snapshot().is_error);

        vm.finish_library_reload(3);
        assert!(!vm.is_library_loading());
        assert_eq!(vm.status(), "3 library tracks");
    }

    #[test]
    fn library_view_model_set_error_status_clears_loading_flag() {
        let mut vm = LibraryViewModel::new();
        vm.begin_library_reload();
        assert!(vm.is_library_loading());

        vm.set_error_status("db down");

        assert!(!vm.is_library_loading());
        assert!(vm.status_snapshot().is_error);
    }

    #[test]
    fn library_view_model_playlist_failures_format_status_text() {
        let mut vm = LibraryViewModel::new();

        vm.fail_playlist_load("db");
        assert_eq!(vm.status(), "Error loading playlists: db");
        vm.fail_playlist_create("exists");
        assert_eq!(vm.status(), "Error creating playlist: exists");
        vm.fail_playlist_rename("bad");
        assert_eq!(vm.status(), "Error renaming: bad");
        vm.fail_playlist_delete("missing");
        assert_eq!(vm.status(), "Error deleting: missing");
        vm.fail_playlist_track_remove("locked");
        assert_eq!(vm.status(), "Error removing track: locked");
        vm.fail_playlist_track_reorder("position");
        assert_eq!(vm.status(), "Error reordering: position");
    }

    fn confirm_when_referenced(vm: &mut LibraryViewModel, plan: LibraryRemovalPlan) -> bool {
        vm.confirm_library_removal(plan, RemovalConfirmation::WhenReferenced)
    }

    #[test]
    fn library_view_model_requires_explicit_confirmation_for_playlist_referenced_removals() {
        let mut vm = LibraryViewModel::new();

        assert!(confirm_when_referenced(
            &mut vm,
            LibraryRemovalPlan::new(
                LibraryRemovalTarget::Track(1),
                LibraryRemovalImpact::Track {
                    playlist_reference_count: 0,
                    show_cue_reference_count: 0,
                },
            )
        ));
        assert!(!confirm_when_referenced(
            &mut vm,
            LibraryRemovalPlan::new(
                LibraryRemovalTarget::Track(1),
                LibraryRemovalImpact::Track {
                    playlist_reference_count: 2,
                    show_cue_reference_count: 0,
                },
            )
        ));
        assert_eq!(
            vm.take_pending_library_removal(),
            Some(LibraryRemovalTarget::Track(1))
        );

        assert!(!confirm_when_referenced(
            &mut vm,
            LibraryRemovalPlan::new(
                LibraryRemovalTarget::Feed(5),
                LibraryRemovalImpact::Feed {
                    playlist_track_count: 1,
                    show_cue_track_count: 0,
                },
            )
        ));
        let display = vm
            .pending_library_removal_confirmation()
            .expect("album removal should require confirmation");
        assert_eq!(display.title, "Remove Album from Library?");
        assert_eq!(
            display.message,
            "1 track from this album is in playlists. Removing it from the library will make it unavailable for playlist playback."
        );
        vm.cancel_pending_library_removal();
        assert!(vm.pending_library_removal_confirmation().is_none());
    }

    #[test]
    fn library_view_model_album_track_load_status_helpers_format_text() {
        let mut vm = LibraryViewModel::new();

        vm.fail_album_tracks_load("db");
        assert_eq!(vm.status(), "Error loading album tracks: db");
        vm.set_album_has_no_tracks();
        assert_eq!(vm.status(), "Album has no tracks");
    }

    #[test]
    fn library_view_model_playlist_append_intent_sets_status_and_playlist_name() {
        let mut vm = LibraryViewModel::new();
        let mut playlist = playlist("Focus");
        playlist.id = 12;
        vm.replace_playlists(vec![playlist]);

        let intent = vm
            .begin_playlist_append(12, vec![7, 8])
            .expect("non-empty track ids should build an append intent");

        assert_eq!(intent.playlist_id(), 12);
        assert_eq!(intent.playlist_name(), "Focus");
        assert_eq!(intent.total_tracks(), 2);
        assert_eq!(intent.track_ids(), &[7, 8]);
        assert_eq!(vm.status(), "Downloading 2 tracks...");
    }

    #[test]
    fn library_view_model_playlist_append_ignores_empty_track_ids() {
        let mut vm = LibraryViewModel::new();
        vm.finish_library_reload(1);

        assert!(vm.begin_playlist_append(12, Vec::new()).is_none());
        assert_eq!(vm.status(), "1 library track");
    }

    #[test]
    fn library_view_model_playlist_append_finish_formats_counts() {
        let mut vm = LibraryViewModel::new();
        let mut playlist = playlist("Focus");
        playlist.id = 12;
        vm.replace_playlists(vec![playlist]);
        let intent = vm
            .begin_playlist_append(12, vec![7, 8, 9])
            .expect("non-empty track ids should build an append intent");

        vm.finish_playlist_append(&intent, PlaylistAppendOutcome::new(2, 1, 1));

        assert_eq!(
            vm.status(),
            "Added 2 of 3 to Focus (downloaded 1); 1 failed"
        );
    }

    #[test]
    fn library_view_model_playlist_append_finish_omits_zero_optional_counts() {
        let mut vm = LibraryViewModel::new();
        let mut playlist = playlist("Focus");
        playlist.id = 12;
        vm.replace_playlists(vec![playlist]);
        let intent = vm
            .begin_playlist_append(12, vec![7])
            .expect("non-empty track ids should build an append intent");

        vm.finish_playlist_append(&intent, PlaylistAppendOutcome::new(1, 0, 0));

        assert_eq!(vm.status(), "Added 1 of 1 to Focus");
    }

    #[test]
    fn library_view_model_playlist_append_failure_sets_error_status() {
        let mut vm = LibraryViewModel::new();

        vm.fail_playlist_append("offline");

        assert_eq!(vm.status(), "Error adding to playlist: offline");
    }

    #[test]
    fn library_view_model_selection_methods_keep_sidebar_and_tree_exclusive() {
        let mut vm = LibraryViewModel::new();
        vm.select_playlist(7);
        assert_eq!(vm.selected_id, None);
        assert_eq!(vm.selected_playlist_id(), Some(7));
        assert!(vm.is_playlist_selected(7));

        vm.select_library_item(42);
        assert_eq!(vm.selected_id, Some(42));
        assert_eq!(vm.selected_playlist_id(), None);

        vm.clear_library_selection();
        assert_eq!(vm.selected_id, None);
    }

    #[test]
    fn library_view_model_clears_matching_playlist_selection_only() {
        let mut vm = LibraryViewModel::new();
        vm.select_playlist(7);

        assert!(!vm.clear_playlist_selection_if(8));
        assert_eq!(vm.selected_playlist_id(), Some(7));
        assert!(vm.clear_playlist_selection_if(7));
        assert_eq!(vm.selected_playlist_id(), None);
    }

    #[test]
    fn library_view_model_hovered_thumb_reports_only_changes() {
        let mut vm = LibraryViewModel::new();
        assert_eq!(vm.hovered_thumb_url(), None);
        assert!(vm.set_hovered_thumb_url(Some("img".into())));
        assert_eq!(vm.hovered_thumb_url(), Some("img"));
        assert!(!vm.set_hovered_thumb_url(Some("img".into())));
        assert!(vm.set_hovered_thumb_url(None));
        assert_eq!(vm.hovered_thumb_url(), None);
    }

    fn sample_busy_items() -> BusyItems {
        BusyItems::new(
            DownloadActivity {
                tracks: BTreeSet::from([99]),
                ..DownloadActivity::default()
            },
            BTreeSet::from([88]),
        )
    }

    fn track_of(id: i64, feed_id: i64, in_library: bool) -> TrackRow {
        TrackRow {
            id,
            feed_id,
            is_in_library: in_library,
            ..TrackRow::default()
        }
    }

    /// R22-09 with the orchestrator correction of 2026-10-20: a release
    /// shows `Queued` while a job of its key only waits, and `Downloading`
    /// while a job of its key runs. A track row follows its own job, or a
    /// release job of its key. A removal shows `Removing`.
    #[test]
    fn adr_0084_download_queue_r22_09_release_and_track_busy_follow_the_queue() {
        let mut album = minimal_album("Face Pale", 7);
        album.tracks = vec![track_of(70, 7, false), track_of(71, 7, false)];
        let key = album.feed_key().expect("a key");
        assert_eq!(key, FeedKey::Guid("album-guid-7".to_owned()));
        let mut vm = LibraryViewModel::new();
        assert!(!vm.busy_items().release_downloading(&album));

        vm.set_download_activity(DownloadActivity {
            tracks: BTreeSet::from([70]),
            keys: BTreeSet::from([key.clone()]),
            ..DownloadActivity::default()
        });
        let busy = vm.busy_items();
        assert!(busy.release_downloading(&album), "a queued track job");
        assert_eq!(
            busy.track_row_work(&album, &album.tracks[0]),
            TrackRowWork::Queued
        );
        assert_eq!(
            busy.track_row_work(&album, &album.tracks[1]),
            TrackRowWork::Idle,
            "no release job of the key"
        );
        let mb = BTreeMap::new();
        let album_vm = LibraryAlbumDetailVm::new(&album.tracks, &mb);
        assert_eq!(
            album_vm.membership(busy.release_download_phase(&album), busy.removing(&album)),
            ReleaseMembershipState::Queued
        );

        vm.set_download_activity(DownloadActivity {
            keys: BTreeSet::from([key.clone()]),
            release_keys: BTreeSet::from([key.clone()]),
            in_flight_keys: BTreeSet::from([key.clone()]),
            in_flight_release_keys: BTreeSet::from([key]),
            ..DownloadActivity::default()
        });
        let busy = vm.busy_items();
        assert_eq!(
            busy.track_row_work(&album, &album.tracks[1]),
            TrackRowWork::Downloading,
            "a running release job"
        );
        assert_eq!(
            album_vm.membership(busy.release_download_phase(&album), busy.removing(&album)),
            ReleaseMembershipState::Downloading
        );

        vm.set_download_activity(DownloadActivity::default());
        assert!(!vm.busy_items().release_downloading(&album));
        vm.begin_feed_removal(7);
        assert!(vm.busy_items().removing(&album));
        vm.finish_feed_removal(7);
        assert!(!vm.busy_items().removing(&album));
    }

    /// R32-04 (ADR 0084 packet 032): `index_release_work` gives `Idle`,
    /// `Queued` and `Downloading` for a `FeedGuid` key, from the same
    /// `DownloadActivity` facts as `release_phase`. `index_release_downloading`
    /// agrees with it on every case.
    #[test]
    fn adr_0084_singles_group_rows_r32_04_index_release_work_matches_downloading() {
        let key = ReleaseKey::FeedGuid("i1".to_owned());
        let idle = BusyItems::default();
        assert_eq!(idle.index_release_work(&key), TrackRowWork::Idle);
        assert!(!idle.index_release_downloading(&key));

        let queued = BusyItems::new(
            DownloadActivity {
                keys: BTreeSet::from([FeedKey::Guid("i1".to_owned())]),
                ..DownloadActivity::default()
            },
            BTreeSet::new(),
        );
        assert_eq!(queued.index_release_work(&key), TrackRowWork::Queued);
        assert!(queued.index_release_downloading(&key));

        let downloading = BusyItems::new(
            DownloadActivity {
                keys: BTreeSet::from([FeedKey::Guid("i1".to_owned())]),
                in_flight_keys: BTreeSet::from([FeedKey::Guid("i1".to_owned())]),
                ..DownloadActivity::default()
            },
            BTreeSet::new(),
        );
        assert_eq!(
            downloading.index_release_work(&key),
            TrackRowWork::Downloading
        );
        assert!(downloading.index_release_downloading(&key));

        let local = ReleaseKey::LibraryFeed(1);
        assert_eq!(downloading.index_release_work(&local), TrackRowWork::Idle);
        assert!(!downloading.index_release_downloading(&local));
    }

    /// Orchestrator correction of 2026-10-20 (C1): of nine queued releases,
    /// three run and show `Downloading`. The six that wait show `Queued`.
    #[test]
    fn adr_0084_download_queue_nine_releases_three_downloading_six_queued() {
        let albums: Vec<AlbumNode> = (1..=9)
            .map(|feed_id| minimal_album(&format!("Release {feed_id}"), feed_id))
            .collect();
        let keys: BTreeSet<FeedKey> = albums
            .iter()
            .map(|album| album.feed_key().expect("a key"))
            .collect();
        let running: BTreeSet<FeedKey> = albums[..3]
            .iter()
            .map(|album| album.feed_key().expect("a key"))
            .collect();
        let mut vm = LibraryViewModel::new();
        vm.set_download_activity(DownloadActivity {
            keys: keys.clone(),
            release_keys: keys,
            in_flight_keys: running.clone(),
            in_flight_release_keys: running,
            ..DownloadActivity::default()
        });
        let busy = vm.busy_items();
        let states: Vec<ReleaseMembershipState> = albums
            .iter()
            .map(|album| {
                LibraryAlbumDetailVm::new(&album.tracks, vm.mb_status())
                    .membership(busy.release_download_phase(album), busy.removing(album))
            })
            .collect();
        let count = |state| states.iter().filter(|s| **s == state).count();
        assert_eq!(count(ReleaseMembershipState::Downloading), 3);
        assert_eq!(count(ReleaseMembershipState::Queued), 6);
    }

    /// A Library album of "Haleen" with `in_library` of `total` tracks
    /// downloaded, keyed by `feed_guid` (ADR 0084 packet 016).
    fn scopes_album(
        name: &str,
        feed_id: i64,
        feed_guid: &str,
        in_library: usize,
        total: usize,
    ) -> AlbumNode {
        let mut album = minimal_album(name, feed_id);
        album.feed_guid = Some(feed_guid.to_owned());
        album.tracks = (0..total)
            .map(|index| {
                let id = feed_id * 100 + i64::try_from(index).expect("a small index");
                track_of(id, feed_id, index < in_library)
            })
            .collect();
        album
    }

    fn scopes_vm(albums: Vec<AlbumNode>) -> LibraryViewModel {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(LibraryTree {
            artists: vec![ArtistNode {
                name: "Haleen".to_owned(),
                albums,
            }],
        });
        vm
    }

    fn select_releases(keys: &[ReleaseKey]) -> ListSelection<ReleaseKey, ReleasesRowId> {
        let mut selection = ListSelection::new();
        for key in keys {
            selection.toggle(&SelectionRow::new(
                ReleasesRowId::Release(key.clone()),
                vec![key.clone()],
            ));
        }
        selection
    }

    fn guid_key(guid: &str) -> ReleaseKey {
        ReleaseKey::FeedGuid(guid.to_owned())
    }

    /// R33-11 (ADR 0101 Decision 6, amended 2026-10-22; ADR 0084 task
    /// 033): a Library release row carries its download-state icon as a
    /// typed fact, in the scope "Library" and in the scope "Everything"
    /// alike, and its secondary text names only the artist and the kind.
    /// This replaces R16-14 and packet 016 decision D13, whose word
    /// stayed in the row's secondary text and depended on the scope.
    #[test]
    fn adr_0084_scopes_r33_11_library_row_download_state() {
        let vm = scopes_vm(vec![
            scopes_album("Alpha", 1, "alpha", 2, 2),
            scopes_album("Beta", 2, "beta", 3, 7),
            scopes_album("Gamma", 3, "gamma", 0, 2),
        ]);
        let page = releases_everything::tests::loaded_page(Vec::new(), false);
        let rows = |scope| {
            release_rows(vm.releases_list(
                scope,
                &page,
                &IndexFeedSingles::default(),
                &BTreeSet::new(),
            ))
        };
        // ADR 0089 Decision 5: In Library holds the downloaded, partly
        // downloaded, downloading, queued and failed releases only, so
        // "Gamma" (not downloaded) shows in All alone.
        for (scope, expected) in [
            (
                ListScope::All,
                vec![
                    ReleaseDownloadState::Downloaded,
                    ReleaseDownloadState::Partial {
                        downloaded: 3,
                        total: 7,
                    },
                    ReleaseDownloadState::NotDownloaded,
                ],
            ),
            (
                ListScope::InLibrary,
                vec![
                    ReleaseDownloadState::Downloaded,
                    ReleaseDownloadState::Partial {
                        downloaded: 3,
                        total: 7,
                    },
                ],
            ),
        ] {
            let rows = rows(scope);
            let texts: Vec<_> = rows.iter().map(|row| row.secondary_text.clone()).collect();
            assert_eq!(texts, vec!["Haleen"; expected.len()], "{scope:?}");
            let states: Vec<_> = rows
                .iter()
                .map(|row| {
                    row.download_state
                        .as_ref()
                        .expect("every release row has one")
                        .state
                })
                .collect();
            assert_eq!(states, expected, "{scope:?}");
        }
    }

    /// ADR 0089 Decision 5: the In Library count counts releases. A singles
    /// group of five gives one group row and a count of five.
    #[test]
    fn adr_0089_list_page_library_count_counts_releases_not_group_rows() {
        let singles: Vec<AlbumNode> = (1..=5)
            .map(|n| {
                let mut album =
                    scopes_album(&format!("Single {n}"), n, &format!("single-{n}"), 1, 1);
                album.metadata_facts.release_kind = Some("single".to_owned());
                album
            })
            .collect();
        let vm = scopes_vm(singles);
        assert_eq!(vm.library_release_count(), 5);
        let page = releases_everything::tests::loaded_page(Vec::new(), false);
        let rows = vm.releases_list(
            ListScope::InLibrary,
            &page,
            &IndexFeedSingles::default(),
            &BTreeSet::new(),
        );
        assert_eq!(rows.len(), 1, "one singles group row");
        assert!(matches!(rows[0], ReleasesListEntryVm::SinglesGroup(_)));
    }

    /// Review correction of 2026-10-22: R33-12 and R33-13. `library_
    /// release_row`, through `releases_list`'s rows, and `LibrarySearch
    /// Lookup::release` each give `Queued` or `Downloading` when a
    /// download job of the release's own key is active, winning over its
    /// track count. The earlier proof of these two cases,
    /// `adr_0084_scopes_r16_19_download_changes_the_row_in_place`, set no
    /// busy phase: it proved only the Library-membership merge.
    #[test]
    fn adr_0084_task_033_review_r33_12_and_r33_13_busy_phase_wins_over_track_count() {
        let key = guid_key("alpha");
        let mut vm = scopes_vm(vec![scopes_album("Alpha", 1, "alpha", 2, 2)]);
        let page = releases_everything::tests::loaded_page(Vec::new(), false);
        let row_state = |vm: &LibraryViewModel| {
            release_rows(vm.releases_list(
                ListScope::InLibrary,
                &page,
                &IndexFeedSingles::default(),
                &BTreeSet::new(),
            ))
            .into_iter()
            .find(|row| row.open == DestinationListRowTarget::Release(key.clone()))
            .expect("the Alpha row")
            .download_state
            .expect("every release row has one")
            .state
        };

        vm.set_download_activity(DownloadActivity {
            keys: BTreeSet::from([FeedKey::Guid("alpha".to_owned())]),
            ..DownloadActivity::default()
        });
        assert_eq!(row_state(&vm), ReleaseDownloadState::Queued);
        assert_eq!(
            vm.search_lookup()
                .release(&key)
                .expect("the Library release")
                .download_state
                .state,
            ReleaseDownloadState::Queued,
            "the search lookup agrees with the releases list row"
        );

        vm.set_download_activity(DownloadActivity {
            keys: BTreeSet::from([FeedKey::Guid("alpha".to_owned())]),
            in_flight_keys: BTreeSet::from([FeedKey::Guid("alpha".to_owned())]),
            ..DownloadActivity::default()
        });
        assert_eq!(row_state(&vm), ReleaseDownloadState::Downloading);
        assert_eq!(
            vm.search_lookup()
                .release(&key)
                .expect("the Library release")
                .download_state
                .state,
            ReleaseDownloadState::Downloading,
            "the search lookup agrees with the releases list row"
        );
    }

    /// R16-15 and decision D4: a `MusicIndex` single is a release row. The
    /// `MusicIndex` copy of a grouped Library single gives no second row.
    #[test]
    fn adr_0084_scopes_r16_15_index_single_is_a_release_row() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(singles_tree());
        let mut rows = releases_everything::tests::recorded_rows();
        let grouped: crate::api::Feed = serde_json::from_value(serde_json::json!({
            "feed_guid": "guid-2", "title": "Newest", "sort_name": "newest",
            "release_artist": "Haleen", "release_kind": "unknown", "episode_count": 1
        }))
        .unwrap();
        rows.push(grouped);
        let page = releases_everything::tests::loaded_page(rows, false);

        let entries = vm.releases_list(
            ListScope::All,
            &page,
            &IndexFeedSingles::default(),
            &BTreeSet::new(),
        );
        let groups = entries
            .iter()
            .filter(|entry| matches!(entry, ReleasesListEntryVm::SinglesGroup(_)))
            .count();
        assert_eq!(groups, 1, "the Library group stays");
        let release_targets: Vec<&DestinationListRowTarget> = entries
            .iter()
            .filter_map(|entry| match entry {
                ReleasesListEntryVm::Release(row) => Some(&row.open),
                ReleasesListEntryVm::SinglesGroup(_) => None,
            })
            .collect();
        assert!(
            release_targets.contains(&&DestinationListRowTarget::Release(guid_key("liii-album")))
        );
        assert!(
            !release_targets.contains(&&DestinationListRowTarget::Release(guid_key("guid-2"))),
            "a grouped Library single gives no MusicIndex row"
        );
        let liii = entries
            .iter()
            .find_map(|entry| match entry {
                ReleasesListEntryVm::Release(row)
                    if row.open == DestinationListRowTarget::Release(guid_key("liii-album")) =>
                {
                    Some(row)
                }
                _ => None,
            })
            .unwrap();
        assert_eq!(liii.secondary_text, "LIIINEKELA");
        assert_eq!(type_word(liii), "Single");
    }

    /// R16-16 and R18-06: a `MusicIndex` release counts in "Download" only.
    /// A Library release counts in "Add to playlist", and in "Remove" when
    /// it is removable. A release with one or more downloaded tracks is
    /// removable (ADR 0084 task 031, operator answer of 2026-10-21).
    #[test]
    fn adr_0084_scopes_r16_16_bar_counts() {
        use crate::view_models::selection_action_bar::SelectionActionKind;
        let vm = scopes_vm(vec![
            scopes_album("Alpha", 1, "alpha", 2, 2),
            scopes_album("Beta", 2, "beta", 1, 2),
        ]);
        let label = |selection: &ListSelection<ReleaseKey, ReleasesRowId>, kind| {
            vm.releases_selection_action_bar(
                selection,
                SelectionMode::Selecting,
                &ReleasesListRows::default(),
            )
            .expect("a bar")
            .action(kind)
            .map(|action| action.label.clone())
        };

        let index_only = select_releases(&[guid_key("motive-album")]);
        assert_eq!(
            label(&index_only, SelectionActionKind::Download).as_deref(),
            Some("Download 1 release")
        );
        assert_eq!(label(&index_only, SelectionActionKind::AddToPlaylist), None);
        assert_eq!(label(&index_only, SelectionActionKind::Remove), None);

        let mixed = select_releases(&[
            guid_key("alpha"),
            guid_key("beta"),
            guid_key("motive-album"),
        ]);
        assert_eq!(
            label(&mixed, SelectionActionKind::Download).as_deref(),
            Some("Download 2 releases")
        );
        assert_eq!(
            label(&mixed, SelectionActionKind::AddToPlaylist).as_deref(),
            Some("Add 2 releases to playlist")
        );
        assert_eq!(
            label(&mixed, SelectionActionKind::Remove).as_deref(),
            Some("Remove 2 releases\u{2026}")
        );
    }

    /// R16-17 and Required Change 14: the "Download" plan gives the Library
    /// feed ids and the `MusicIndex` feed GUIDs with their titles, with no
    /// duplicate. A key that the tree does not hold is not fully
    /// downloaded.
    #[test]
    fn adr_0084_scopes_r16_17_download_plan() {
        let vm = scopes_vm(vec![
            scopes_album("Alpha", 1, "alpha", 2, 2),
            scopes_album("Beta", 2, "beta", 1, 2),
        ]);
        assert!(vm
            .library_release_facts(&guid_key("motive-album"))
            .is_none());
        assert!(vm
            .library_release_facts(&guid_key("alpha"))
            .is_some_and(LibraryReleaseFacts::fully_downloaded));
        let page = releases_everything::tests::loaded_page(
            releases_everything::tests::recorded_rows(),
            false,
        );
        let selection = select_releases(&[
            guid_key("alpha"),
            guid_key("beta"),
            guid_key("motive-album"),
            guid_key("not-loaded"),
            ReleaseKey::LibraryFeed(99),
        ]);

        let plan = vm.releases_download_plan(&selection, &page, &IndexFeedSingles::default());
        assert_eq!(plan.library_feed_ids, [2]);
        assert_eq!(
            plan.index_releases,
            [
                ("motive-album".to_owned(), Some("Motive to Kill".to_owned())),
                ("not-loaded".to_owned(), None),
            ]
        );
    }

    /// Review correction B of 2026-10-21 (ADR 0084 task 031): the plan of
    /// "Download n releases" of the Releases list holds one job for each
    /// release that the bar counts. A release that is fully downloaded,
    /// with a job, or in a removal gets no job. An Index release with a
    /// job gets no second job.
    #[test]
    fn adr_0084_release_row_actions_releases_download_plan_matches_the_bar_count() {
        use crate::view_models::selection_action_bar::SelectionActionKind;
        let job = scopes_album("Gamma", 3, "gamma", 0, 2);
        let job_key = job.feed_key().expect("a key");
        let mut vm = scopes_vm(vec![
            scopes_album("Alpha", 1, "alpha", 2, 2),
            scopes_album("Beta", 2, "beta", 1, 2),
            job,
            scopes_album("Delta", 4, "delta", 1, 2),
        ]);
        vm.busy = BusyItems::new(
            DownloadActivity {
                keys: BTreeSet::from([job_key, FeedKey::Guid("motive-album".to_owned())]),
                ..DownloadActivity::default()
            },
            BTreeSet::from([4]),
        );
        let page = releases_everything::tests::loaded_page(
            releases_everything::tests::recorded_rows(),
            false,
        );
        let selection = select_releases(&[
            guid_key("alpha"),
            guid_key("beta"),
            guid_key("gamma"),
            guid_key("delta"),
            guid_key("motive-album"),
            guid_key("not-loaded"),
        ]);

        let plan = vm.releases_download_plan(&selection, &page, &IndexFeedSingles::default());
        assert_eq!(plan.library_feed_ids, [2]);
        assert_eq!(plan.index_releases, [("not-loaded".to_owned(), None)]);
        let bar = vm
            .releases_selection_action_bar(
                &selection,
                SelectionMode::Selecting,
                &ReleasesListRows::default(),
            )
            .expect("a bar");
        assert_eq!(
            bar.action(SelectionActionKind::Download)
                .map(|action| action.label.as_str()),
            Some("Download 2 releases")
        );
        assert_eq!(
            plan.library_feed_ids.len() + plan.index_releases.len(),
            2,
            "the plan size equals the bar count"
        );
    }

    /// R16-18 and decision D15: Ctrl+A selects the shown rows only. A
    /// Library row after the watermark is not selected.
    #[test]
    fn adr_0084_scopes_r16_18_select_all_selects_shown_rows_only() {
        let vm = scopes_vm(vec![
            scopes_album("Alpha", 1, "alpha", 2, 2),
            scopes_album("Zebra", 2, "zebra", 2, 2),
        ]);
        let page = releases_everything::tests::loaded_page(
            releases_everything::tests::recorded_rows(),
            true,
        );
        let rows = releases_selection_rows(&vm.releases_list(
            ListScope::All,
            &page,
            &IndexFeedSingles::default(),
            &BTreeSet::new(),
        ));
        let mut selection: ListSelection<ReleaseKey, ReleasesRowId> = ListSelection::new();
        selection.select_all(&rows);
        let selected: Vec<&ReleaseKey> = selection.selected_keys().collect();
        assert!(selected.contains(&&guid_key("alpha")));
        assert!(selected.contains(&&guid_key("motive-album")));
        assert!(
            !selected.contains(&&guid_key("zebra")),
            "Zebra waits for its page"
        );
        assert_eq!(selected.len(), 4);
    }

    /// R16-19: the same loaded page with a new tree that holds the release
    /// gives a Library row in place. The page sends no new request: the
    /// merge is a pure function of the tree and the page.
    #[test]
    fn adr_0084_scopes_r16_19_download_changes_the_row_in_place() {
        let page = releases_everything::tests::loaded_page(
            releases_everything::tests::recorded_rows(),
            false,
        );
        let motive_row = |vm: &LibraryViewModel| {
            release_rows(vm.releases_list(
                ListScope::All,
                &page,
                &IndexFeedSingles::default(),
                &BTreeSet::new(),
            ))
            .into_iter()
            .find(|row| row.open == DestinationListRowTarget::Release(guid_key("motive-album")))
            .expect("one Motive to Kill row")
        };
        let before = motive_row(&scopes_vm(Vec::new()));
        assert_eq!(before.secondary_text, "Motive to Kill");
        assert_eq!(
            before
                .download_state
                .expect("every release row has one")
                .state,
            ReleaseDownloadState::NotDownloaded,
            "a MusicIndex row the Library does not hold still shows its state"
        );

        let mut vm = scopes_vm(Vec::new());
        vm.replace_tree(LibraryTree {
            artists: vec![ArtistNode {
                name: "Motive to Kill".to_owned(),
                albums: vec![scopes_album("Motive to Kill", 5, "motive-album", 9, 9)],
            }],
        });
        let after = motive_row(&vm);
        assert_eq!(
            after.element_id, before.element_id,
            "the row keeps its identity"
        );
        assert_eq!(after.secondary_text, "Motive to Kill");
        assert_eq!(
            after
                .download_state
                .expect("every release row has one")
                .state,
            ReleaseDownloadState::Downloaded
        );
        assert_eq!(page.rows().len(), 3);
    }

    /// The Library artist feed of Haleen in the packet 026 tests.
    const HALEEN_FEED: &str = "64569161-a8f7-52e5-8aae-9e0385043149";

    /// A Library single of the Haleen feed, with a confirmed link.
    fn haleen_single(name: &str, feed_id: i64, guid: &str, in_library: bool) -> AlbumNode {
        let mut album = scopes_album(name, feed_id, guid, usize::from(in_library), 1);
        album.tracks[0].pub_date = Some(feed_id * 100);
        album.named_feeds = vec![NamedFeed {
            feed_guid: HALEEN_FEED.to_owned(),
            title: Some("Haleen".to_owned()),
            position: Some(1),
            role: None,
            role_agreement: None,
            feed_rel: None,
            album_rel: None,
            confirmed: true,
            image_url: None,
        }];
        album
    }

    /// The Library of the packet 026 tests: two Haleen singles, "Mango" in
    /// the Library and "Kiwi" not downloaded, and the album "Zebra".
    fn index_singles_vm() -> LibraryViewModel {
        scopes_vm(vec![
            haleen_single("Mango", 1, "mango", true),
            haleen_single("Kiwi", 2, "kiwi", false),
            scopes_album("Zebra", 3, "zebra", 2, 2),
        ])
    }

    /// The loaded singles of the Haleen feed: "Apple" on a loaded page, and
    /// "Durian" on a page that did not load.
    fn haleen_fills() -> IndexFeedSingles {
        use crate::view_models::index_feed_singles::tests::single_naming;
        let mut fills = IndexFeedSingles::default();
        let generation = fills.begin_request();
        fills.record(
            HALEEN_FEED,
            crate::view_models::index_feed_singles::FeedReleaseList::complete(vec![
                single_naming("apple", "Apple", HALEEN_FEED, 900),
                single_naming("durian", "Durian", HALEEN_FEED, 800),
                single_naming("mango", "Mango", HALEEN_FEED, 100),
            ]),
            generation,
        );
        fills
    }

    /// Page 1 of the release name list: "Apple", "Banana" and "Cherry".
    fn fruit_page(has_more: bool) -> IndexNameListPage<crate::api::Feed> {
        use crate::view_models::index_feed_singles::tests::single_naming;
        let mut banana = single_naming("banana", "Banana", "other-feed", 500);
        banana.named_feeds = Some(Vec::new());
        let mut cherry = single_naming("cherry", "Cherry", "other-feed", 400);
        cherry.named_feeds = Some(Vec::new());
        releases_everything::tests::loaded_page(
            vec![
                single_naming("apple", "Apple", HALEEN_FEED, 900),
                banana,
                cherry,
            ],
            has_more,
        )
    }

    /// R26-08: page 1 of "Everything" reads each Library artist feed with
    /// one or more Library singles.
    #[test]
    fn adr_0084_index_singles_r26_08_library_feeds_of_singles() {
        assert_eq!(
            index_singles_vm().library_single_artist_feeds(),
            [HALEEN_FEED]
        );
        assert!(scopes_vm(vec![scopes_album("Zebra", 3, "zebra", 2, 2)])
            .library_single_artist_feeds()
            .is_empty());
    }

    /// R26-11 and R26-15: the group counts a member whose page did not
    /// load, and a `MusicIndex` member gives no release row. In both
    /// scopes, the group row takes the place of its label, and in
    /// "Everything" the watermark applies (packet 026 decision D5, changed
    /// on 2026-10-24 by packet 036).
    #[test]
    fn adr_0084_index_singles_r26_15_group_order_and_members() {
        let vm = index_singles_vm();
        let fills = haleen_fills();
        let page = fruit_page(true);
        let entries = vm.releases_list(ListScope::All, &page, &fills, &BTreeSet::new());
        assert_eq!(
            entries
                .iter()
                .map(ReleasesListEntryVm::label)
                .collect::<Vec<_>>(),
            ["Banana", "Cherry"],
            "the group waits for the pages to reach Haleen, and Zebra waits for its page"
        );

        let complete =
            vm.releases_list(ListScope::All, &fruit_page(false), &fills, &BTreeSet::new());
        assert_eq!(
            complete
                .iter()
                .map(ReleasesListEntryVm::label)
                .collect::<Vec<_>>(),
            ["Banana", "Cherry", "Haleen", "Zebra"]
        );
        let ReleasesListEntryVm::SinglesGroup(group) = &complete[2] else {
            panic!("a group row");
        };
        assert_eq!(group.secondary_text, "4 singles \u{b7} Artist feed");
        assert_eq!(
            group.download_state.state,
            ReleaseDownloadState::Partial {
                downloaded: 1,
                total: 4
            }
        );
        assert!(group.single_keys.contains(&guid_key("durian")));

        let library = vm.releases_list(ListScope::InLibrary, &page, &fills, &BTreeSet::new());
        assert_eq!(
            library
                .iter()
                .map(ReleasesListEntryVm::label)
                .collect::<Vec<_>>(),
            ["Haleen", "Zebra"]
        );
        let ReleasesListEntryVm::SinglesGroup(library_group) = &library[0] else {
            panic!("a group row");
        };
        assert_eq!(
            library_group.secondary_text, "2 singles \u{b7} Artist feed",
            "the scope Library has no MusicIndex single (decision D15)"
        );
        assert_eq!(
            library_group.download_state.state,
            ReleaseDownloadState::Partial {
                downloaded: 1,
                total: 2
            }
        );
    }

    // ADR 0084 packet 036: a singles group row at its artist name in
    // "Everything".

    /// The labels of `entries`.
    fn entry_labels(entries: &[ReleasesListEntryVm]) -> Vec<&str> {
        entries.iter().map(ReleasesListEntryVm::label).collect()
    }

    /// A `MusicIndex` single of the artist feed `feed_guid`, whose entry
    /// of that feed has the title `artist`.
    fn single_of_artist(
        release_guid: &str,
        title: &str,
        feed_guid: &str,
        artist: &str,
        newest_item_at: i64,
    ) -> crate::api::Feed {
        let mut single = crate::view_models::index_feed_singles::tests::single_naming(
            release_guid,
            title,
            feed_guid,
            newest_item_at,
        );
        single.release_artist = Some(artist.to_owned());
        single.named_feeds.as_mut().expect("the row names its feed")[0].remote_feed_title =
            Some(artist.to_owned());
        single
    }

    /// A `MusicIndex` album that names no feed.
    fn plain_index_release(guid: &str, title: &str) -> crate::api::Feed {
        let mut release =
            crate::view_models::index_feed_singles::tests::single_naming(guid, title, "none", 100);
        release.named_feeds = Some(Vec::new());
        release
    }

    /// Loads the next page of "Everything" as the app does (packet 026
    /// decision D10): the rows of `rows` and the result of each feed
    /// request in `feeds`.
    fn load_next_page(
        page: &mut IndexNameListPage<crate::api::Feed>,
        fills: &mut IndexFeedSingles,
        rows: Vec<crate::api::Feed>,
        feeds: Vec<(&str, Vec<crate::api::Feed>)>,
        has_more: bool,
    ) {
        use crate::view_models::index_feed_singles::{
            finish_release_page, FeedReleaseList, FeedSinglesResult, ReleaseNamePageLoad,
        };
        let page_generation = page
            .begin_load(true)
            .expect("the next page starts")
            .generation;
        let singles_generation = fills.begin_request();
        let load = ReleaseNamePageLoad {
            batch: crate::view_models::index_name_list::IndexNameListBatch {
                rows,
                cursor: has_more.then(|| "next".to_owned()),
                has_more,
            },
            feeds: feeds
                .into_iter()
                .map(|(feed_guid, rows)| FeedSinglesResult {
                    feed_guid: feed_guid.to_owned(),
                    rows: Ok(FeedReleaseList::complete(rows)),
                })
                .collect(),
        };
        assert!(finish_release_page(
            page,
            fills,
            load,
            page_generation,
            singles_generation
        ));
    }

    /// The artist feed "Aaron" of the packet 036 tests.
    const AARON_FEED: &str = "aaron-feed";

    /// The two singles of "Aaron": "Avocado", whose page does not load,
    /// and "Dill".
    fn aaron_singles() -> Vec<crate::api::Feed> {
        vec![
            single_of_artist("avocado", "Avocado", AARON_FEED, "Aaron", 700),
            single_of_artist("dill", "Dill", AARON_FEED, "Aaron", 600),
        ]
    }

    /// R36-01, regression test of ADR 0084 Decision 6, packet 026 decision
    /// D5 (operator answer of 2026-10-24) and packet 016 decision D7: in
    /// "Everything", a singles group row takes the place of its label, the
    /// artist name, and the watermark holds it until the pages reach that
    /// label. Before packet 036, the row took the place of its first single
    /// in title order. Situational: delete this test when ADR 0084
    /// Decision 6 is superseded.
    #[test]
    fn adr_0084_task_036_group_row_takes_its_label_place() {
        const FIX: &str = "ADR 0084 Decision 6, packet 026 decision D5 and packet 016 decision \
            D7: a singles group row in \"Everything\" takes the place of its label. Give it \
            ReleaseOrderKey::group(&row.label, group.key()) in LibraryViewModel::releases_list, \
            not the sort key of a member";
        let vm = index_singles_vm();
        let fills = haleen_fills();
        let held = vm.releases_list(ListScope::All, &fruit_page(true), &fills, &BTreeSet::new());
        assert_eq!(entry_labels(&held), ["Banana", "Cherry"], "{FIX}");
        let complete =
            vm.releases_list(ListScope::All, &fruit_page(false), &fills, &BTreeSet::new());
        assert_eq!(
            entry_labels(&complete),
            ["Banana", "Cherry", "Haleen", "Zebra"],
            "{FIX}"
        );
    }

    /// R36-02: the order of a group row in "Everything" is
    /// `ReleaseOrderKey::group(label, key)`, the key of the same group in
    /// "Library". Each list comes in the order of the key of each of its
    /// entries, with that key for each group row.
    #[test]
    fn adr_0084_task_036_group_key_is_the_label_key_in_both_scopes() {
        let vm = index_singles_vm();
        let fills = haleen_fills();
        let order_keys = |entries: &[ReleasesListEntryVm]| -> Vec<ReleaseOrderKey> {
            entries
                .iter()
                .map(|entry| match entry {
                    ReleasesListEntryVm::Release(row) => {
                        let DestinationListRowTarget::Release(key) = &row.open else {
                            panic!("a release row opens a release");
                        };
                        ReleaseOrderKey::release(&row.label, key.clone())
                    }
                    ReleasesListEntryVm::SinglesGroup(row) => {
                        ReleaseOrderKey::group(&row.label, row.open.clone())
                    }
                })
                .collect()
        };
        for scope in [ListScope::InLibrary, ListScope::All] {
            let entries = vm.releases_list(scope, &fruit_page(false), &fills, &BTreeSet::new());
            assert!(
                entries
                    .iter()
                    .any(|entry| matches!(entry, ReleasesListEntryVm::SinglesGroup(_))),
                "{scope:?} shows the Haleen group"
            );
            let keys = order_keys(&entries);
            let mut sorted = keys.clone();
            sorted.sort();
            assert_eq!(
                keys, sorted,
                "{scope:?} sorts the group row by its label key"
            );
        }
    }

    /// R36-03: while `has_more` is true, a known group row whose label sorts
    /// after the last loaded `MusicIndex` row gives no entry. A later page
    /// that reaches its label gives the entry.
    #[test]
    fn adr_0084_task_036_watermark_holds_a_known_group_row() {
        let vm = index_singles_vm();
        let mut fills = haleen_fills();
        let mut page = fruit_page(true);
        let held = vm.releases_list(ListScope::All, &page, &fills, &BTreeSet::new());
        assert!(!entry_labels(&held).contains(&"Haleen"));

        load_next_page(
            &mut page,
            &mut fills,
            vec![plain_index_release("iris", "Iris")],
            Vec::new(),
            true,
        );
        let reached = vm.releases_list(ListScope::All, &page, &fills, &BTreeSet::new());
        assert_eq!(
            entry_labels(&reached),
            ["Banana", "Cherry", "Haleen", "Iris"]
        );
    }

    /// R36-04, for option A of Q1: page 2 records the feed "Aaron", whose
    /// label sorts before the last row of page 1. The entries after page 2
    /// hold the group row at its label, and each entry of page 1 stays, in
    /// the same order (the one exception to packet 016 decision D7).
    #[test]
    fn adr_0084_task_036_late_group_shows_at_its_label() {
        let vm = index_singles_vm();
        let mut fills = haleen_fills();
        let mut page = fruit_page(true);
        let first = vm.releases_list(ListScope::All, &page, &fills, &BTreeSet::new());
        assert_eq!(entry_labels(&first), ["Banana", "Cherry"]);

        load_next_page(
            &mut page,
            &mut fills,
            vec![
                single_of_artist("dill", "Dill", AARON_FEED, "Aaron", 600),
                plain_index_release("elder", "Elder"),
            ],
            vec![(AARON_FEED, aaron_singles())],
            true,
        );
        let second = vm.releases_list(ListScope::All, &page, &fills, &BTreeSet::new());
        assert_eq!(
            entry_labels(&second),
            ["Aaron", "Banana", "Cherry", "Elder"]
        );
        let kept: Vec<&str> = entry_labels(&second)
            .into_iter()
            .filter(|label| entry_labels(&first).contains(label))
            .collect();
        assert_eq!(kept, entry_labels(&first));
    }

    /// R36-05: after the same two pages, no release entry of page 1 is a
    /// member of a group (packet 026 decision D10).
    #[test]
    fn adr_0084_task_036_late_group_takes_no_shown_release() {
        let vm = index_singles_vm();
        let mut fills = haleen_fills();
        let mut page = fruit_page(true);
        let first = vm.releases_list(ListScope::All, &page, &fills, &BTreeSet::new());
        load_next_page(
            &mut page,
            &mut fills,
            vec![
                single_of_artist("dill", "Dill", AARON_FEED, "Aaron", 600),
                plain_index_release("elder", "Elder"),
            ],
            vec![(AARON_FEED, aaron_singles())],
            true,
        );
        let second = vm.releases_list(ListScope::All, &page, &fills, &BTreeSet::new());
        let grouped: Vec<&ReleaseKey> = second
            .iter()
            .filter_map(|entry| match entry {
                ReleasesListEntryVm::SinglesGroup(row) => Some(row.single_keys.iter()),
                ReleasesListEntryVm::Release(_) => None,
            })
            .flatten()
            .collect();
        for entry in &first {
            let ReleasesListEntryVm::Release(row) = entry else {
                continue;
            };
            let DestinationListRowTarget::Release(key) = &row.open else {
                panic!("a release row opens a release");
            };
            assert!(
                !grouped.contains(&key),
                "{} of page 1 stays a release row",
                row.label
            );
        }
    }

    /// R36-06: a result of a group page or a single page
    /// (`finish_feed_request`) can name a feed whose pages did not load. Its
    /// group row shows at its label, with the watermark of R36-03.
    #[test]
    fn adr_0084_task_036_feed_request_group_shows_at_its_label() {
        use crate::view_models::index_feed_singles::{FeedReleaseList, FeedSinglesResult};
        let vm = index_singles_vm();
        let mut fills = IndexFeedSingles::default();
        for (feed_guid, rows) in [
            (AARON_FEED, aaron_singles()),
            (
                "yarrow-feed",
                vec![
                    single_of_artist("yew", "Yew", "yarrow-feed", "Yarrow", 500),
                    single_of_artist("yucca", "Yucca", "yarrow-feed", "Yarrow", 400),
                ],
            ),
        ] {
            let generation = fills
                .begin_feed_request(feed_guid)
                .expect("the feed request starts");
            assert!(fills.finish_feed_request(
                FeedSinglesResult {
                    feed_guid: feed_guid.to_owned(),
                    rows: Ok(FeedReleaseList::complete(rows)),
                },
                generation,
            ));
        }
        let held = vm.releases_list(ListScope::All, &fruit_page(true), &fills, &BTreeSet::new());
        assert_eq!(
            entry_labels(&held),
            ["Aaron", "Apple", "Banana", "Cherry"],
            "Aaron shows at its label, and the watermark holds Haleen and Yarrow"
        );
        let complete =
            vm.releases_list(ListScope::All, &fruit_page(false), &fills, &BTreeSet::new());
        assert_eq!(
            entry_labels(&complete),
            ["Aaron", "Apple", "Banana", "Cherry", "Haleen", "Yarrow", "Zebra"]
        );
    }

    /// R26-18: the group checkbox selects each member. The bar counts
    /// follow R18-06. The download plan holds each selected `MusicIndex`
    /// member with its title, with no duplicate.
    #[test]
    fn adr_0084_index_singles_r26_18_group_selection_and_download_plan() {
        use crate::view_models::selection_action_bar::SelectionActionKind;
        let vm = index_singles_vm();
        let fills = haleen_fills();
        // The complete page shows the group row at its label (packet 036).
        let page = fruit_page(false);
        let rows = releases_selection_rows(&vm.releases_list(
            ListScope::All,
            &page,
            &fills,
            &BTreeSet::new(),
        ));
        let mut selection: ListSelection<ReleaseKey, ReleasesRowId> = ListSelection::new();
        let group_row = rows
            .iter()
            .find(|row| matches!(row.id, ReleasesRowId::Group(_)))
            .expect("a group row");
        selection.toggle(group_row);
        selection.toggle(&SelectionRow::new(
            ReleasesRowId::Release(guid_key("apple")),
            vec![guid_key("apple")],
        ));
        selection.toggle(group_row);
        let selected: BTreeSet<&ReleaseKey> = selection.selected_keys().collect();
        assert_eq!(
            selected,
            BTreeSet::from([
                &guid_key("apple"),
                &guid_key("durian"),
                &guid_key("kiwi"),
                &guid_key("mango")
            ])
        );

        let label = |kind| {
            vm.releases_selection_action_bar(
                &selection,
                SelectionMode::Selecting,
                &ReleasesListRows::default(),
            )
            .expect("a bar")
            .action(kind)
            .map(|action| action.label.clone())
        };
        assert_eq!(
            label(SelectionActionKind::Download).as_deref(),
            Some("Download 3 releases")
        );
        assert_eq!(
            label(SelectionActionKind::AddToPlaylist).as_deref(),
            Some("Add 2 releases to playlist")
        );
        assert_eq!(
            label(SelectionActionKind::Remove).as_deref(),
            Some("Remove 1 release\u{2026}")
        );

        let plan = vm.releases_download_plan(&selection, &page, &fills);
        assert_eq!(plan.library_feed_ids, [2]);
        assert_eq!(
            plan.index_releases,
            [
                ("apple".to_owned(), Some("Apple".to_owned())),
                ("durian".to_owned(), Some("Durian".to_owned())),
            ],
            "Durian takes its title from the loaded singles of the feed"
        );
    }

    /// Orchestrator correction of 2026-10-20 (C3): while a download job of
    /// a release key is queued or in flight, "Remove" of the release and
    /// of its tracks is absent. The Releases bar has no "Remove", the
    /// removal list is empty, and a Library track row has no "Remove".
    #[test]
    fn adr_0084_download_queue_remove_is_absent_while_the_key_is_active() {
        let mut album = minimal_album("Face Pale", 7);
        album.tracks = vec![track_of(70, 7, true), track_of(71, 7, true)];
        let release_key = album.release_key().expect("a release key");
        let feed_key = album.feed_key().expect("a key");
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(LibraryTree {
            artists: vec![ArtistNode {
                name: "Haleen".to_owned(),
                albums: vec![album.clone()],
            }],
        });
        let mut selection: ListSelection<ReleaseKey, ReleasesRowId> = ListSelection::new();
        selection.toggle(&SelectionRow::new(
            ReleasesRowId::Release(release_key.clone()),
            vec![release_key.clone()],
        ));
        let remove_of = |vm: &LibraryViewModel| {
            vm.releases_selection_action_bar(
                &selection,
                SelectionMode::Selecting,
                &ReleasesListRows::default(),
            )
            .expect("a bar")
            .action(crate::view_models::selection_action_bar::SelectionActionKind::Remove)
            .map(|action| action.label.clone())
        };
        assert_eq!(remove_of(&vm).as_deref(), Some("Remove 1 release\u{2026}"));
        assert_eq!(vm.releases_removable_feed_ids(&selection).len(), 1);
        assert!(!vm.track_release_download_active(70));
        assert!(
            !vm.library_release_facts(&release_key)
                .expect("facts")
                .download_active
        );

        // A queued job of one track of the release.
        vm.set_download_activity(DownloadActivity {
            tracks: BTreeSet::from([71]),
            keys: BTreeSet::from([feed_key]),
            ..DownloadActivity::default()
        });
        assert_eq!(remove_of(&vm), None, "no Remove in the Releases bar");
        assert!(vm.releases_removable_feed_ids(&selection).is_empty());
        assert!(vm.track_release_download_active(70));
        let facts = vm.library_release_facts(&release_key).expect("facts");
        assert!(facts.download_active);
        assert!(!facts.removable());
        let busy = vm.busy_items();
        let work = busy.track_row_work(&album, &album.tracks[0]);
        assert_eq!(work, TrackRowWork::Queued);
        let action = LibraryTrackRowVm::new(&album.tracks[0], None).primary_action_vm(work);
        assert_ne!(
            action.kind,
            crate::view_models::entity_detail::EntityActionKind::Remove
        );
        assert_eq!(action.label, "Queued");
        assert!(!action.enabled);
        let album_vm = LibraryAlbumDetailVm::new(&album.tracks, vm.mb_status());
        assert_eq!(
            album_vm.membership(busy.release_download_phase(&album), busy.removing(&album)),
            ReleaseMembershipState::Queued
        );
    }

    #[test]
    fn library_view_model_deferred_panel_error_message_owns_error_prefix() {
        assert_eq!(
            LibraryViewModel::deferred_panel_error_message("offline"),
            "Error: offline"
        );
    }

    #[test]
    fn library_view_model_projects_thumbnail_display_contracts() {
        assert_eq!(
            LibraryViewModel::album_thumb_display(),
            AlbumThumbDisplay {
                fallback_icon: "\u{1F3B5}",
            }
        );
    }

    #[test]
    fn library_track_action_vm_formats_subscription_labels() {
        assert_eq!(
            LibraryTrackActionVm::subscription_busy_message(true),
            "Downloading..."
        );
        assert_eq!(
            LibraryTrackActionVm::subscription_busy_message(false),
            "Removing..."
        );
        assert_eq!(
            LibraryTrackActionVm::subscription_error_message(true, "offline"),
            TrackActionMessage::Error("Download error: offline".into())
        );
        assert_eq!(
            LibraryTrackActionVm::subscription_error_message(false, "offline"),
            TrackActionMessage::Error("Remove error: offline".into())
        );
        assert_eq!(
            LibraryTrackActionVm::track_subscribe_success_message(),
            "Downloaded track"
        );
    }

    #[test]
    fn library_track_action_vm_formats_playlist_label_and_message_status() {
        let neutral = TrackActionMessage::Neutral("Subscribed".into());
        let closed = LibraryTrackActionVm::new(Some(&neutral));
        assert_eq!(
            LibraryTrackActionVm::add_to_playlist_label(),
            "Add to playlist"
        );
        assert_eq!(
            LibraryTrackActionVm::playlist_display(7),
            LibraryTrackPlaylistDisplay {
                popover_id: "track-inspector-add:7".into(),
                trigger_label: "Add to playlist",
            }
        );
        assert_eq!(
            closed.subscription_message_display(),
            Some(ActionStatusMessageDisplay::neutral("Subscribed"))
        );

        let error = TrackActionMessage::Error("Error: offline".into());
        let open = LibraryTrackActionVm::new(Some(&error));
        assert_eq!(
            LibraryTrackActionVm::add_to_playlist_label(),
            "Add to playlist"
        );
        assert_eq!(
            open.subscription_message_display(),
            Some(ActionStatusMessageDisplay::danger(
                "Error: offline",
                crate::view_models::ActionStatusMessageWidth::Status,
            ))
        );
    }

    #[test]
    fn library_view_model_track_subscribe_finish_formats_warning() {
        let mut vm = LibraryViewModel::new();

        vm.finish_track_subscribe(TrackSubscribeOutcome::new(
            "/tmp/song.mp3",
            Some("converted from WAV".into()),
        ));

        assert_eq!(
            vm.status(),
            "Downloaded track: /tmp/song.mp3 — converted from WAV"
        );
    }

    #[test]
    fn library_view_model_status_helper_sets_error_text() {
        let mut vm = LibraryViewModel::new();
        vm.set_error_status("broken");
        assert_eq!(vm.status(), "Error: broken");
    }

    #[test]
    fn library_view_model_tracks_musicbrainz_status_and_staged_lookup() {
        let mut vm = LibraryViewModel::new();
        vm.set_mb_status(7, MbTrackStatus::Processing);
        assert!(matches!(
            vm.mb_status().get(&7),
            Some(MbTrackStatus::Processing)
        ));

        vm.mark_musicbrainz_pending([8, 9]);
        assert!(matches!(
            vm.mb_status().get(&8),
            Some(MbTrackStatus::Pending)
        ));
        assert!(matches!(
            vm.mb_status().get(&9),
            Some(MbTrackStatus::Pending)
        ));

        let lookup = MusicBrainzLookupResult {
            lookup: crate::musicbrainz::MusicBrainzLookup {
                query: "track".into(),
                candidates: Vec::new(),
            },
            image: None,
        };
        vm.stage_musicbrainz(7, lookup);
        assert_eq!(
            vm.staged_musicbrainz(7)
                .map(|lookup| lookup.lookup.query.as_str()),
            Some("track")
        );

        vm.clear_mb_status();
        assert!(vm.mb_status().is_empty());
    }

    #[test]
    fn library_view_model_musicbrainz_album_lookup_transitions_are_pure() {
        let mut vm = LibraryViewModel::new();
        assert!(!vm.begin_musicbrainz_album_lookup([]));
        assert_eq!(vm.status(), "No downloaded tracks to process");

        assert!(vm.begin_musicbrainz_album_lookup([7, 8]));
        assert_eq!(vm.status(), "MusicBrainz: album lookup for 2 tracks...");
        assert!(matches!(
            vm.mb_status().get(&7),
            Some(MbTrackStatus::Pending)
        ));
        assert!(matches!(
            vm.mb_status().get(&8),
            Some(MbTrackStatus::Pending)
        ));

        vm.fail_musicbrainz_album_lookup_with_fallback("offline");
        assert_eq!(
            vm.status(),
            "Album lookup failed (offline), falling back to per-track..."
        );
        vm.fallback_empty_musicbrainz_album_lookup();
        assert_eq!(
            vm.status(),
            "Album lookup: no results, falling back to per-track..."
        );

        vm.begin_musicbrainz_album_track_stage(7, 1, 2);
        assert_eq!(vm.status(), "MusicBrainz: staging track 1/2 ...");
        assert!(matches!(
            vm.mb_status().get(&7),
            Some(MbTrackStatus::Processing)
        ));
        vm.finish_musicbrainz_album_track_stage(7, MbTrackStatus::Done(2));
        assert!(matches!(
            vm.mb_status().get(&7),
            Some(MbTrackStatus::Done(2))
        ));

        vm.finish_musicbrainz_album_lookup(1, 2);
        assert_eq!(vm.status(), "MusicBrainz: staged 1 edit across 2 tracks");
        vm.finish_musicbrainz_album_lookup(3, 2);
        assert_eq!(vm.status(), "MusicBrainz: staged 3 edits across 2 tracks");
    }

    #[test]
    fn library_view_model_single_feed_check_dedupes_and_records_stale() {
        let mut vm = LibraryViewModel::new();
        assert!(vm.begin_feed_view_check(42));
        assert!(!vm.begin_feed_view_check(42));
        assert_eq!(
            vm.feed_update_state().status_message.as_deref(),
            Some("Checking feed...")
        );

        vm.finish_feed_view_check(
            42,
            Ok(Some(feed_service::StaleFeed {
                feed_id: 42,
                feed_guid: "feed-guid".into(),
                title: Some("Feed".into()),
                new_updated_at: 100,
            })),
        );

        assert_eq!(vm.feed_update_state().stale.len(), 1);
        assert_eq!(
            vm.feed_update_state().status_message.as_deref(),
            Some("1 feed changed")
        );
    }

    #[test]
    fn library_view_model_bulk_feed_check_and_apply_transitions_are_pure() {
        let mut vm = LibraryViewModel::new();
        vm.begin_all_feed_check(2);
        assert_eq!(vm.feed_update_state().phase, FeedUpdatePhase::Checking);
        assert_eq!(
            vm.feed_update_state().status_message.as_deref(),
            Some("Checking 2 feeds...")
        );

        vm.finish_all_feed_check_with_route_repair(FeedCheckRouteRepairOutcome::new(
            2, 1, 0, 0, 0, 0,
        ));
        assert_eq!(vm.feed_update_state().phase, FeedUpdatePhase::Idle);
        assert_eq!(
            vm.feed_update_state().status_message.as_deref(),
            Some("Checked 2 feeds; 1 feed changed; no route repairs needed")
        );

        vm.begin_feed_view_check(1);
        vm.finish_feed_view_check(
            1,
            Ok(Some(feed_service::StaleFeed {
                feed_id: 1,
                feed_guid: "one".into(),
                title: None,
                new_updated_at: 9,
            })),
        );
        let stale = vm
            .begin_apply_feed_updates()
            .expect("stale feeds should apply");
        assert_eq!(stale.len(), 1);
        assert_eq!(vm.feed_update_state().phase, FeedUpdatePhase::Applying);
        vm.finish_apply_feed_updates("Done".into());
        assert_eq!(vm.feed_update_state().phase, FeedUpdatePhase::Idle);
        assert!(vm.feed_update_state().stale.is_empty());
        assert_eq!(
            vm.feed_update_state().status_message.as_deref(),
            Some("Done")
        );

        vm.begin_all_feed_check(1);
        vm.set_feed_check_error("offline");
        assert_eq!(
            vm.feed_update_state().status_message.as_deref(),
            Some("Feed check error: offline")
        );

        vm.begin_feed_view_check(7);
        vm.finish_feed_view_check_error(7, "timeout");
        assert_eq!(
            vm.feed_update_state().status_message.as_deref(),
            Some("Feed check error: timeout")
        );

        vm.begin_feed_view_check(2);
        vm.finish_feed_view_check(
            2,
            Ok(Some(feed_service::StaleFeed {
                feed_id: 2,
                feed_guid: "two".into(),
                title: None,
                new_updated_at: 10,
            })),
        );
        vm.begin_apply_feed_updates()
            .expect("stale feeds should apply");
        vm.finish_apply_feed_updates_error("offline");
        assert_eq!(vm.feed_update_state().phase, FeedUpdatePhase::Idle);
        assert_eq!(
            vm.feed_update_state().status_message.as_deref(),
            Some("Feed update error: offline")
        );
    }

    /// ADR 0083 task 005: the album membership selects the album page
    /// actions. A download job that waits shows `Queued`, a download job
    /// that runs shows `Downloading`, and a removal in progress shows
    /// `Removing` (ADR 0084 Decision 10).
    #[test]
    fn album_detail_vm_membership_follows_library_tracks_and_busy_state() {
        let mb = BTreeMap::new();
        let in_library = vec![TrackRow {
            is_in_library: true,
            ..TrackRow::default()
        }];
        let remote = vec![TrackRow {
            is_in_library: false,
            ..TrackRow::default()
        }];
        let vm = LibraryAlbumDetailVm::new(&in_library, &mb);
        assert_eq!(
            vm.membership(None, false),
            ReleaseMembershipState::InLibrary
        );
        assert_eq!(vm.membership(None, true), ReleaseMembershipState::Removing);
        assert_eq!(
            vm.membership(Some(DownloadPhase::InFlight), false),
            ReleaseMembershipState::Downloading,
            "a partly downloaded release with a running download"
        );
        let vm = LibraryAlbumDetailVm::new(&remote, &mb);
        assert_eq!(
            vm.membership(None, false),
            ReleaseMembershipState::RemoteOnly
        );
        assert_eq!(
            vm.membership(Some(DownloadPhase::InFlight), false),
            ReleaseMembershipState::Downloading
        );
        assert_eq!(
            vm.membership(Some(DownloadPhase::Queued), false),
            ReleaseMembershipState::Queued
        );
    }

    #[test]
    fn adr_0124_track_stop_targets_the_queued_release() {
        let mut album = minimal_album("Release", 7);
        album.tracks = vec![track_of(70, 7, false)];
        let key = album.feed_key().unwrap();
        let busy = BusyItems::new(
            DownloadActivity {
                keys: BTreeSet::from([key.clone()]),
                release_keys: BTreeSet::from([key.clone()]),
                ..Default::default()
            },
            BTreeSet::new(),
        );
        let (work, target) = busy.track_row_download(&album, &album.tracks[0]);
        assert_eq!(work, TrackRowWork::Queued);
        assert_eq!(
            target,
            Some(crate::view_models::download_progress::JobIdentity::Release(
                key
            ))
        );
    }

    #[test]
    fn adr_0124_library_track_failure_gives_downloaded_in_page_and_search() {
        let mut album = minimal_album("Release", 7);
        album.tracks = vec![track_of(70, 7, true)];
        album.tracks[0].feed_guid.clone_from(&album.feed_guid);
        album.tracks[0].item_guid = "track".into();
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(LibraryTree {
            artists: vec![ArtistNode {
                albums: vec![album.clone()],
                name: "Artist".into(),
            }],
        });
        vm.set_download_activity(DownloadActivity {
            failed_tracks: BTreeSet::from([70]),
            ..DownloadActivity::default()
        });
        assert_eq!(
            vm.busy_items().track_row_work(&album, &album.tracks[0]),
            TrackRowWork::Idle
        );
        let facts = crate::view_models::release_page::ReleasePageFacts::from_library_album(
            &album,
            &BTreeMap::new(),
            &vm,
        );
        let page = crate::view_models::release_page::release_page_vm(&facts);
        assert_eq!(
            page.rows[0].download.shared.as_ref().unwrap().tooltip,
            "Downloaded"
        );
        let state = vm
            .search_lookup()
            .library_icon(&DetailRowKey::Track(album.tracks[0].track_key()))
            .unwrap();
        assert_eq!(state.tooltip, "Downloaded");
    }

    #[test]
    fn album_detail_vm_feed_download_marks_remote_rows_busy() {
        let mut album = minimal_album("Face Pale", 7);
        album.tracks = vec![track_of(70, 7, false)];
        let key = album.feed_key().expect("a key");
        let busy = BusyItems::new(
            DownloadActivity {
                keys: BTreeSet::from([key.clone()]),
                release_keys: BTreeSet::from([key]),
                ..DownloadActivity::default()
            },
            BTreeSet::new(),
        );

        assert_eq!(
            busy.track_row_work(&album, &album.tracks[0]),
            TrackRowWork::Queued
        );
    }

    #[test]
    fn album_detail_vm_feed_removal_marks_only_library_rows_busy() {
        let mut album = minimal_album("Face Pale", 7);
        album.tracks = vec![track_of(70, 7, true), track_of(71, 7, false)];
        let removing = BusyItems::new(DownloadActivity::default(), BTreeSet::from([7]));

        assert_eq!(
            removing.track_row_work(&album, &album.tracks[0]),
            TrackRowWork::Removing
        );
        assert_eq!(
            removing.track_row_work(&album, &album.tracks[1]),
            TrackRowWork::Idle
        );
        let track_job = BusyItems::new(
            DownloadActivity {
                tracks: BTreeSet::from([71]),
                in_flight_tracks: BTreeSet::from([71]),
                ..DownloadActivity::default()
            },
            BTreeSet::new(),
        );
        assert_eq!(
            track_job.track_row_work(&album, &album.tracks[1]),
            TrackRowWork::Downloading
        );
    }

    /// R83-8-02 (ADR 0083 task 008, decision D7): a playlist row does not
    /// accept an entry of its own playlist. It accepts an entry of another
    /// playlist and a track from a track row.
    #[test]
    fn adr_0083_track_drag_r83_8_02_playlist_accepts_drop() {
        assert!(!playlist_accepts_drop(Some(7), 7));
        assert!(playlist_accepts_drop(Some(7), 8));
        assert!(playlist_accepts_drop(None, 7));
    }

    /// ADR 0083 task 008: a spring load of a destination opens one new
    /// path. Back returns to the release that the drag started from.
    #[test]
    fn adr_0083_track_drag_r83_8_14_spring_load_is_one_navigation() {
        use crate::view_models::workspace::FrameNavigationState;
        let release = FrameNavigationEntry::Release(ReleaseKey::from_index_feed_guid("saw-guid"));
        let mut nav = FrameNavigationState::new_with_page(
            FrameNavigationEntry::Destination(MusicDestination::Releases),
            release.clone(),
        );
        let (entry, start) = spring_load_navigation(MusicDestination::Playlists);
        assert_eq!(
            entry,
            FrameNavigationEntry::Destination(MusicDestination::Playlists)
        );
        assert_eq!(start, NavigationPathStart::NewPath);
        nav.start_path(entry.clone(), None);
        assert_eq!(nav.path_entries(), vec![entry]);
        assert_eq!(nav.go_back().ok().cloned(), Some(release));
    }

    /// R83-8-11 (decision D4): a Tracks list row of a Library track in
    /// `Normal` gives its drag fact. A Inbox row, a row with no
    /// track key and each row in `Selecting` give none.
    #[test]
    fn adr_0083_track_drag_r83_8_11_content_list_row_drag() {
        use crate::application::queries::broadcast::BroadcastReadinessState as State;
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(library_tree());
        let rhubarb = vm.tree().artists[0].albums[0].tracks[0].clone();
        let cliffs = vm.tree().artists[0].albums[0].tracks[1].clone();
        let mut inbox_row = ContentListRowDisplay::from_broadcast_readiness_track(
            &broadcast_readiness_track(cliffs.id, "Cliffs", State::NoRouteTag, "Reason."),
            false,
        );
        inbox_row.source = ContentListRowSource::Library;
        vm.content_list_page = ContentListPageVm::new(vec![
            ContentListRowDisplay::from_track(&rhubarb),
            inbox_row,
            ContentListRowDisplay::from_release_result(release_result(
                "index-feed:saw-guid",
                "Release",
                SearchResultOrigin::Index,
            )),
        ]);
        let normal =
            vm.content_list_rows_with_selection(&ListSelection::new(), SelectionMode::Normal, true);
        assert_eq!(
            normal[0].drag,
            Some(TrackDragVm::one(rhubarb.id, "Rhubarb"))
        );
        assert_eq!(normal[1].drag, None, "an Inbox row has no drag");
        assert_eq!(normal[2].drag, None, "a row with no track key has no drag");
        let selecting = vm.content_list_rows_with_selection(
            &ListSelection::new(),
            SelectionMode::Selecting,
            true,
        );
        assert!(selecting.iter().all(|row| row.drag.is_none()));
    }

    /// R31-09 (ADR 0101 Decision 6, amended 2026-10-21): in `Selecting`, a
    /// checked Tracks list row carries each checked track, in list order,
    /// with the label "2 tracks". A row that is not checked gives `None`.
    #[test]
    fn adr_0083_selection_drag_r31_09_tracks_list_rows_carry_the_selection() {
        let mut tree = library_tree();
        for (index, track) in tree.artists[0]
            .albums
            .iter_mut()
            .flat_map(|album| album.tracks.iter_mut())
            .enumerate()
        {
            track.item_guid = format!("item-{index}");
        }
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(tree);
        let albums = &vm.tree().artists[0].albums;
        let tracks = [
            albums[0].tracks[0].clone(),
            albums[0].tracks[1].clone(),
            albums[1].tracks[0].clone(),
        ];
        vm.content_list_page = ContentListPageVm::new(
            tracks
                .iter()
                .map(ContentListRowDisplay::from_track)
                .collect(),
        );
        let mut selection = ListSelection::new();
        for track in [&tracks[0], &tracks[2]] {
            selection.toggle(&SelectionRow::of_one(track.track_key()));
        }
        let rows = vm.content_list_rows_with_selection(&selection, SelectionMode::Selecting, true);
        let checked_ids: Vec<i64> = rows
            .iter()
            .filter(|row| row.selection.is_marked())
            .map(|row| row.id.parse().expect("a track id"))
            .collect();
        assert_eq!(checked_ids.len(), 2);
        let expected = TrackDragVm {
            track_ids: checked_ids,
            label: "2 tracks".to_owned(),
        };
        for row in &rows {
            if row.selection.is_marked() {
                assert_eq!(row.drag.as_ref(), Some(&expected), "{}", row.id);
            } else {
                assert_eq!(row.drag, None, "{}: a row that is not checked", row.id);
            }
        }

        // R31-08: in `Normal`, each row drags its one track.
        let normal = vm.content_list_rows_with_selection(&selection, SelectionMode::Normal, true);
        for row in &normal {
            let id: i64 = row.id.parse().expect("a track id");
            assert_eq!(row.drag, Some(TrackDragVm::one(id, row.title())));
        }
    }

    /// R31-13 (task 031, decision D13): a playlist page row in `Selecting`
    /// hides its drag handle, so it starts no drag, checked or not.
    #[test]
    fn adr_0083_selection_drag_r31_13_playlist_row_starts_no_drag() {
        let pl = playlist("Mix");
        let tracks = [row()];
        let vm = PlaylistDetailVm::new(&pl, &tracks);
        for checked in [true, false] {
            let display = vm.track_rows()[0]
                .display(pl.id)
                .with_selection(RowSelectionVm::for_row("Song", checked, false, true));
            assert!(!display.controls.reorder_visible, "checked {checked}");
        }
    }

    /// The label of a selection drag counts the tracks. An empty list and
    /// a row that is not checked give no drag.
    #[test]
    fn adr_0083_selection_drag_label_counts_the_tracks() {
        assert_eq!(TrackDragVm::selection(true, &[]), None);
        assert_eq!(TrackDragVm::selection(false, &[1, 2]), None);
        assert_eq!(
            TrackDragVm::selection(true, &[5, 1, 9]).map(|drag| drag.label),
            Some("3 tracks".to_owned())
        );
        assert_eq!(
            TrackDragVm::selection(true, &[5]).map(|drag| (drag.track_ids, drag.label)),
            Some((vec![5], "1 track".to_owned()))
        );
    }

    #[test]
    fn adr_0116_task_005_restores_destination_after_back_and_forward() {
        use crate::view_models::workspace::FrameNavigationState;

        for (destination, page, other) in [
            (
                MusicDestination::Releases,
                FrameNavigationEntry::Release(ReleaseKey::LibraryFeed(7)),
                MusicDestination::Artists,
            ),
            (
                MusicDestination::Playlists,
                FrameNavigationEntry::PlaylistDetail(7),
                MusicDestination::Releases,
            ),
            (
                MusicDestination::Artists,
                FrameNavigationEntry::ArtistName(ArtistNameKey::from_text("Haleen")),
                MusicDestination::Playlists,
            ),
        ] {
            let mut vm = LibraryViewModel::new();
            let mut nav = FrameNavigationState::new(FrameNavigationEntry::Destination(destination));
            nav.push(page.clone());
            vm.restore_destination(nav.root());
            assert_eq!(vm.active_destination(), destination);
            nav.start_path(FrameNavigationEntry::Destination(other), None);
            vm.restore_destination(nav.root());
            assert_eq!(vm.active_destination(), other);
            assert_eq!(nav.go_back().ok(), Some(&page));
            vm.restore_destination(nav.root());
            assert_eq!(vm.active_destination(), destination);
            nav.go_forward().expect("the other list");
            vm.restore_destination(nav.root());
            assert_eq!(vm.active_destination(), other);
        }
    }

    #[test]
    fn adr_0116_task_005_search_marks_search_and_back_restores_releases() {
        use crate::view_models::search_results::SavedSearchId;
        use crate::view_models::workspace::FrameNavigationState;

        for search in [
            FrameNavigationEntry::Search("haleen".to_owned()),
            FrameNavigationEntry::SavedSearch {
                id: SavedSearchId(7),
                query: "haleen".to_owned(),
            },
        ] {
            let mut vm = LibraryViewModel::new();
            let mut nav = FrameNavigationState::new(FrameNavigationEntry::Destination(
                MusicDestination::Releases,
            ));
            nav.start_path(search, None);
            vm.restore_destination(nav.root());
            assert_eq!(vm.active_destination(), MusicDestination::Search);
            nav.push(FrameNavigationEntry::Release(ReleaseKey::LibraryFeed(7)));
            vm.restore_destination(nav.root());
            assert_eq!(vm.active_destination(), MusicDestination::Search);
            nav.go_back().expect("the search page");
            nav.go_back().expect("the Releases list");
            vm.restore_destination(nav.root());
            assert_eq!(vm.active_destination(), MusicDestination::Releases);
        }
    }

    #[test]
    fn adr_0116_task_005_spring_load_opens_the_list_under_a_page() {
        let mut state = SpringLoadVm::default();
        let start = Instant::now();
        let destination = MusicDestination::Playlists;
        assert_eq!(state.enter(destination, destination, false, start), None);
        let generation = state
            .enter(destination, destination, true, start)
            .expect("a timer over the playlist page");
        let delay = Duration::from_millis(500);
        assert_eq!(
            state.fire(generation, start + delay, delay),
            Some(destination)
        );
        assert_eq!(
            state.enter(destination, destination, false, start + delay),
            None
        );
    }

    /// R83-8-12 (decision D1): the spring-load timer with recorded times.
    #[test]
    fn adr_0083_track_drag_r83_8_12_spring_load_timer() {
        use MusicDestination::{Inbox, Playlists, Releases};
        let delay = Duration::from_millis(500);
        let start = Instant::now();
        let early = start + Duration::from_millis(499);
        let late = start + delay;

        let mut state = SpringLoadVm::default();
        let generation = state
            .enter(Playlists, Releases, false, start)
            .expect("a timer");
        assert_eq!(
            state.enter(Playlists, Releases, false, early),
            None,
            "one timer"
        );
        assert_eq!(state.fire(generation, early, delay), None);
        assert_eq!(state.fire(generation, late, delay), Some(Playlists));
        assert_eq!(state.fire(generation, late, delay), None, "one time only");

        for stop in [SpringLoadVm::leave, SpringLoadVm::end_drag] {
            let mut state = SpringLoadVm::default();
            let generation = state
                .enter(Playlists, Inbox, false, start)
                .expect("a timer");
            stop(&mut state);
            assert_eq!(state.fire(generation, late, delay), None);
        }

        let mut state = SpringLoadVm::default();
        let first = state
            .enter(Playlists, Releases, false, start)
            .expect("a timer");
        state.leave();
        let second = state
            .enter(Playlists, Releases, false, early)
            .expect("a timer");
        assert_ne!(first, second);
        assert_eq!(state.fire(first, late + delay, delay), None, "stale");
        assert_eq!(state.fire(second, late + delay, delay), Some(Playlists));

        let mut state = SpringLoadVm::default();
        assert_eq!(state.enter(Releases, Inbox, false, start), None);
        assert_eq!(state.enter(Playlists, Playlists, false, start), None);
        for destination in MusicDestination::ALL {
            assert_eq!(
                destination_is_spring_loaded(destination),
                destination == Playlists,
                "{destination:?}"
            );
        }
    }

    // ADR 0084 task 037: the cache of the Releases list and its flat items.

    /// The inputs of one Releases list, as `LibraryApp` holds them.
    struct ReleasesInputs {
        vm: LibraryViewModel,
        cache: ReleasesListCache,
        scope: ListScope,
        page: IndexNameListPage<crate::api::Feed>,
        expanded: BTreeSet<SinglesGroupKey>,
    }

    impl ReleasesInputs {
        /// The packet 026 Library in "Everything", with the Haleen singles
        /// and page 1 of the fruit names, "Load more" available.
        fn everything() -> Self {
            let mut vm = index_singles_vm();
            *vm.index_feed_singles_mut() = haleen_fills();
            Self {
                vm,
                cache: ReleasesListCache::default(),
                scope: ListScope::All,
                page: fruit_page(true),
                expanded: BTreeSet::new(),
            }
        }

        /// One read, as `LibraryApp::releases_rows` does it.
        fn read(&mut self) -> Rc<ReleasesListRows> {
            self.vm.cached_releases_rows(
                &mut self.cache,
                self.scope,
                ListSort::AToZ,
                &self.page,
                &RecentFeedsPageVm::loading(),
                &self.expanded,
            )
        }
    }

    /// The labels of the row items of `rows`, in item order.
    fn item_labels_of(rows: &ReleasesListRows) -> Vec<&str> {
        rows.items()
            .iter()
            .filter_map(ReleasesListItemVm::label)
            .collect()
    }

    /// R37-02 (ADR 0084 task 037, Design step 2): each change of an input
    /// of the Releases list builds the list one more time at the next
    /// read, and the new rows show the change.
    #[test]
    fn adr_0084_task_037_r37_02_each_input_change_builds_again() {
        let mut inputs = ReleasesInputs::everything();
        // The complete page shows the Haleen group (packet 036).
        inputs.page = fruit_page(false);
        let first = inputs.read();
        assert_eq!(inputs.cache.builds(), 1);
        let mut builds = 1;
        let mut last = first;
        let mut check = |inputs: &mut ReleasesInputs, change: &str| {
            let rows = inputs.read();
            builds += 1;
            assert_eq!(inputs.cache.builds(), builds, "{change} builds again");
            assert_ne!(rows.items(), last.items(), "{change} shows in the rows");
            last = rows;
        };

        let mut tree = inputs.vm.tree().clone();
        tree.artists[0]
            .albums
            .push(scopes_album("Apricot", 4, "apricot", 2, 2));
        inputs.vm.replace_tree(tree);
        check(&mut inputs, "replace_tree with a new Library release");

        assert!(inputs.vm.update_album_named_feeds(2, &[]));
        check(&mut inputs, "update_album_named_feeds");

        let zebra = FeedKey::Guid("zebra".to_owned());
        inputs.vm.set_download_activity(DownloadActivity {
            keys: BTreeSet::from([zebra.clone()]),
            in_flight_keys: BTreeSet::from([zebra]),
            ..DownloadActivity::default()
        });
        check(&mut inputs, "set_download_activity with a new phase");

        inputs.vm.begin_feed_removal(4);
        check(&mut inputs, "begin_feed_removal");

        let generation = inputs
            .page
            .begin_load(false)
            .expect("page 1 starts again")
            .generation;
        check(&mut inputs, "begin_load of page 1");
        let mut rows = fruit_page(false).rows().to_vec();
        rows.push(plain_index_release("iris", "Iris"));
        assert!(inputs.page.finish_load(
            crate::view_models::index_name_list::IndexNameListBatch {
                rows,
                cursor: Some("next".to_owned()),
                has_more: true,
            },
            generation,
        ));
        check(&mut inputs, "finish_load");

        let generation = inputs
            .page
            .begin_load(true)
            .expect("the next page starts")
            .generation;
        check(&mut inputs, "begin_load of the next page");
        assert!(inputs.page.fail_load("offline", generation));
        check(&mut inputs, "fail_load");

        let fills = inputs.vm.index_feed_singles_mut();
        let generation = fills.begin_request();
        assert!(fills.record(
            HALEEN_FEED,
            crate::view_models::index_feed_singles::FeedReleaseList::complete(vec![
                crate::view_models::index_feed_singles::tests::single_naming(
                    "fig",
                    "Fig",
                    HALEEN_FEED,
                    950,
                ),
                crate::view_models::index_feed_singles::tests::single_naming(
                    "apple",
                    "Apple",
                    HALEEN_FEED,
                    900,
                ),
            ]),
            generation,
        ));
        check(&mut inputs, "IndexFeedSingles::record");

        inputs
            .expanded
            .insert(SinglesGroupKey(ArtistIdentity::Publisher(
                HALEEN_FEED.to_owned(),
            )));
        check(&mut inputs, "an open group");

        inputs.scope = ListScope::InLibrary;
        check(&mut inputs, "a scope change");
    }

    /// R37-03 (ADR 0084 task 037, decision D3): a selection change, a
    /// selection mode change, a focus move and a hover change give no
    /// build. An image answer writes only `LibraryApp::thumbnails`, which
    /// is not an input of the key (guard R37-12 reads `releases_rows`).
    #[test]
    fn adr_0084_task_037_r37_03_view_state_gives_no_build() {
        use crate::view_models::list_selection::FocusStep;
        let mut inputs = ReleasesInputs::everything();
        let rows = inputs.read();
        let mut selection: ListSelection<ReleaseKey, ReleasesRowId> = ListSelection::new();
        // A selection change.
        selection.toggle(&rows.selection_rows()[0]);
        let _ = items_with_selection(&inputs.read(), &selection, SelectionMode::Normal);
        // A selection mode change.
        let _ = items_with_selection(&inputs.read(), &selection, SelectionMode::Selecting);
        // A focus move.
        assert!(selection
            .move_focus(FocusStep::Down, rows.selection_rows())
            .is_some());
        let _ = items_with_selection(&inputs.read(), &selection, SelectionMode::Selecting);
        // A hover change.
        assert!(inputs
            .vm
            .set_hovered_thumb_url(Some("https://img.test/banana.jpg".to_owned())));
        let again = inputs.read();
        assert_eq!(inputs.cache.builds(), 1, "view state builds no merge");
        assert!(Rc::ptr_eq(&rows, &again), "each read gives the same rows");
    }

    /// R37-04 (ADR 0084 task 037, decision D5): for the fixtures of packets
    /// 016, 026 and 036, the flat items of the cache give the labels of
    /// `releases_list`, in the same order. An open group gives the label
    /// of each single after its group row.
    #[test]
    fn adr_0084_task_037_r37_04_items_follow_releases_list() {
        let flat = |entries: &[ReleasesListEntryVm]| -> Vec<String> {
            entries
                .iter()
                .flat_map(|entry| match entry {
                    ReleasesListEntryVm::Release(row) => vec![row.label.clone()],
                    ReleasesListEntryVm::SinglesGroup(group) => {
                        std::iter::once(group.label.clone())
                            .chain(group.singles.iter().map(|row| row.label.clone()))
                            .collect()
                    }
                })
                .collect()
        };
        let haleen = SinglesGroupKey(ArtistIdentity::Publisher(HALEEN_FEED.to_owned()));
        let by_name = SinglesGroupKey(ArtistIdentity::Name("haleen".into()));
        let mut packet_016 = LibraryViewModel::new();
        packet_016.replace_tree(library_tree());
        let mut packet_015 = LibraryViewModel::new();
        packet_015.replace_tree(singles_tree());
        let mut packet_026 = index_singles_vm();
        *packet_026.index_feed_singles_mut() = haleen_fills();
        let mut packet_036 = index_singles_vm();
        let mut fills = haleen_fills();
        let mut page_036 = fruit_page(true);
        load_next_page(
            &mut page_036,
            &mut fills,
            vec![
                single_of_artist("dill", "Dill", AARON_FEED, "Aaron", 600),
                plain_index_release("elder", "Elder"),
            ],
            vec![(AARON_FEED, aaron_singles())],
            true,
        );
        *packet_036.index_feed_singles_mut() = fills;
        let cases = [
            (
                &packet_016,
                ListScope::InLibrary,
                IndexNameListPage::default(),
                BTreeSet::new(),
            ),
            (
                &packet_015,
                ListScope::InLibrary,
                IndexNameListPage::default(),
                BTreeSet::from([by_name]),
            ),
            (
                &packet_026,
                ListScope::All,
                fruit_page(false),
                BTreeSet::from([haleen.clone()]),
            ),
            (
                &packet_026,
                ListScope::InLibrary,
                fruit_page(false),
                BTreeSet::new(),
            ),
            (
                &packet_036,
                ListScope::All,
                page_036,
                BTreeSet::from([haleen]),
            ),
        ];
        for (vm, scope, page, expanded) in cases {
            let entries = vm.releases_list(scope, &page, vm.index_feed_singles(), &expanded);
            let rows = vm.releases_list_rows(
                scope,
                ListSort::AToZ,
                &page,
                &RecentFeedsPageVm::loading(),
                &expanded,
            );
            assert!(!entries.is_empty());
            assert_eq!(item_labels_of(&rows), flat(&entries), "{scope:?}");
        }
    }

    /// R37-05 (ADR 0084 task 037, Design step 6): the flat item order is
    /// the order of `releases_selection_rows`, with the status row at the
    /// start or at the end. The index of a selection row plus `leading` is
    /// its item index, so a focus move scrolls to the focused row.
    #[test]
    fn adr_0084_task_037_r37_05_item_order_is_the_selection_order() {
        let haleen = SinglesGroupKey(ArtistIdentity::Publisher(HALEEN_FEED.to_owned()));
        let mut vm = index_singles_vm();
        *vm.index_feed_singles_mut() = haleen_fills();
        let mut first_page = IndexNameListPage::default();
        let _ = first_page.begin_load(false).expect("page 1 starts");
        let generation = first_page
            .begin_load(false)
            .expect("page 1 starts")
            .generation;
        assert!(first_page.fail_load("offline", generation));
        for (page, leading) in [
            (fruit_page(false), 0),
            (fruit_page(true), 0),
            (first_page, 1),
        ] {
            let expanded = BTreeSet::from([haleen.clone()]);
            let rows = vm.releases_list_rows(
                ListScope::All,
                ListSort::AToZ,
                &page,
                &RecentFeedsPageVm::loading(),
                &expanded,
            );
            let entries =
                vm.releases_list(ListScope::All, &page, vm.index_feed_singles(), &expanded);
            assert_eq!(
                rows.selection_rows(),
                releases_selection_rows(&entries).as_slice()
            );
            assert_eq!(rows.leading(), leading);
            for (index, row) in rows.selection_rows().iter().enumerate() {
                let item = &rows.items()[index + leading];
                let id = match item {
                    ReleasesListItemVm::Release(row) | ReleasesListItemVm::Single(row) => {
                        let DestinationListRowTarget::Release(key) = &row.open else {
                            panic!("a release row opens a release");
                        };
                        ReleasesRowId::Release(key.clone())
                    }
                    ReleasesListItemVm::Group(group) => ReleasesRowId::Group(group.open.clone()),
                    other => panic!("a selection row is no status row: {other:?}"),
                };
                assert_eq!(id, row.id, "item {}", index + leading);
            }
            let status_rows = rows.items().len() - rows.selection_rows().len();
            assert!(status_rows <= 1, "at most one status row");
        }
    }

    /// R37-09 (ADR 0084 task 037, Design step 10, Decision 10):
    /// `releases_item_with_selection` gives a group row a checked, mixed or
    /// clear checkbox, gives each single of an open group its own
    /// checkbox, and gives no row menu in selection mode.
    #[test]
    fn adr_0084_task_037_r37_09_item_selection_facts() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(singles_tree());
        let group_key = SinglesGroupKey(ArtistIdentity::Name("haleen".into()));
        let rows = vm.releases_list_rows(
            ListScope::InLibrary,
            ListSort::AToZ,
            &IndexNameListPage::default(),
            &RecentFeedsPageVm::loading(),
            &BTreeSet::from([group_key]),
        );
        let group_row = rows
            .selection_rows()
            .iter()
            .find(|row| matches!(row.id, ReleasesRowId::Group(_)))
            .expect("a group row")
            .clone();
        let group_state = |selection: &ListSelection<ReleaseKey, ReleasesRowId>| {
            items_with_selection(&rows, selection, SelectionMode::Selecting)
                .into_iter()
                .find_map(|item| match item {
                    ReleasesListItemVm::Group(group) => Some(group.selection.check_state),
                    _ => None,
                })
                .expect("the group item")
        };
        let mut selection: ListSelection<ReleaseKey, ReleasesRowId> = ListSelection::new();
        assert_eq!(group_state(&selection), RowCheckState::Clear);
        let newest = ReleaseKey::FeedGuid("guid-2".into());
        selection.toggle(&SelectionRow::new(
            ReleasesRowId::Release(newest.clone()),
            vec![newest.clone()],
        ));
        assert_eq!(group_state(&selection), RowCheckState::Mixed);
        selection.select_all(std::slice::from_ref(&group_row));
        assert_eq!(group_state(&selection), RowCheckState::Checked);

        let selecting = items_with_selection(&rows, &selection, SelectionMode::Selecting);
        let singles: Vec<&DestinationListRowVm> = selecting
            .iter()
            .filter_map(|item| match item {
                ReleasesListItemVm::Single(row) => Some(row),
                _ => None,
            })
            .collect();
        assert_eq!(singles.len(), 3);
        assert!(singles
            .iter()
            .all(|row| row.selection.checkbox_visible && row.selection.check_state.is_checked()));
        assert!(menu_release_rows(&selecting)
            .iter()
            .all(|row| row.menu.is_none()));
        let normal = items_with_selection(&rows, &selection, SelectionMode::Normal);
        assert!(menu_release_rows(&normal)
            .iter()
            .all(|row| row.menu.is_some() && !row.selection.checkbox_visible));
    }

    /// R37-10 (ADR 0084 task 037, packet 016 R16-16 and packet 018
    /// R18-06): the action bar counts with the row states of the cached
    /// rows equal the counts that read the tree.
    #[test]
    fn adr_0084_task_037_r37_10_bar_counts_from_the_cache() {
        use crate::view_models::selection_action_bar::SelectionActionKind;
        let vm = scopes_vm(vec![
            scopes_album("Alpha", 1, "alpha", 2, 2),
            scopes_album("Beta", 2, "beta", 1, 2),
        ]);
        let page = releases_everything::tests::loaded_page(
            releases_everything::tests::recorded_rows(),
            false,
        );
        let rows = vm.releases_list_rows(
            ListScope::All,
            ListSort::AToZ,
            &page,
            &RecentFeedsPageVm::loading(),
            &BTreeSet::new(),
        );
        for key in ["alpha", "beta", "motive-album"] {
            assert_eq!(
                rows.row_state(&guid_key(key)),
                vm.release_row_state(&guid_key(key)),
                "{key}"
            );
        }
        let mixed = select_releases(&[
            guid_key("alpha"),
            guid_key("beta"),
            guid_key("motive-album"),
        ]);
        let labels = |rows: &ReleasesListRows| {
            let bar = vm
                .releases_selection_action_bar(&mixed, SelectionMode::Selecting, rows)
                .expect("a bar");
            [
                SelectionActionKind::Download,
                SelectionActionKind::AddToPlaylist,
                SelectionActionKind::Remove,
            ]
            .map(|kind| bar.action(kind).map(|action| action.label.clone()))
        };
        assert_eq!(
            labels(&rows),
            [
                Some("Download 2 releases".to_owned()),
                Some("Add 2 releases to playlist".to_owned()),
                Some("Remove 2 releases\u{2026}".to_owned()),
            ]
        );
        assert_eq!(labels(&rows), labels(&ReleasesListRows::default()));
    }

    /// R37-11 (ADR 0084 task 037, Design step 14, packet 016 decision D8):
    /// while `has_more` is true, "Load more" is the last item. After a
    /// failure of a later page, the error row is the last item.
    #[test]
    fn adr_0084_task_037_r37_11_load_more_is_the_last_item() {
        let mut inputs = ReleasesInputs::everything();
        let rows = inputs.read();
        let Some(ReleasesListItemVm::TrailingStatus(IndexListStatusRowVm::LoadMore(load_more))) =
            rows.items().last()
        else {
            panic!("the last item is Load more: {:?}", rows.items().last());
        };
        assert_eq!(load_more.a11y_label, "Load more MusicIndex releases");
        assert!(load_more.available);

        let generation = inputs
            .page
            .begin_load(true)
            .expect("the next page starts")
            .generation;
        assert!(inputs.page.fail_load("offline", generation));
        let rows = inputs.read();
        let Some(ReleasesListItemVm::TrailingStatus(IndexListStatusRowVm::Failed {
            first_page,
            retry,
            ..
        })) = rows.items().last()
        else {
            panic!("the last item is the error row: {:?}", rows.items().last());
        };
        assert!(!first_page);
        assert_eq!(retry.label, "Try again");
    }

    /// D5-04: the Releases destination list gives one row for each Library
    /// release, by name, keyed so a row opens its release page.
    #[test]
    fn adr_0084_destinations_d5_04_releases_list_is_sorted_by_name_with_release_targets() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(library_tree());

        let rows = release_rows(vm.releases_list(
            ListScope::InLibrary,
            &IndexNameListPage::default(),
            &IndexFeedSingles::default(),
            &BTreeSet::new(),
        ));

        assert_eq!(
            rows.iter()
                .map(|row| row.label.as_str())
                .collect::<Vec<_>>(),
            vec!["Selected Ambient Works", "Tri Repetae", "Windowlicker"],
            "releases must sort by name"
        );
        // ADR 0084 Decision 5: "Selected Ambient Works" has two tracks and
        // no stated kind, which resolves to Album.
        assert_eq!(rows[0].secondary_text, "Aphex Twin");
        assert_eq!(type_word(&rows[0]), "Album");
        assert_eq!(
            rows[0].thumbnail_href,
            Some("https://img.test/saw.jpg".to_string())
        );
        assert_eq!(
            rows[0].open,
            DestinationListRowTarget::Release(ReleaseKey::from_index_feed_guid("saw-guid")),
            "a release with a feed GUID must key by it, like the Index route"
        );
        assert_eq!(
            rows[2].open,
            DestinationListRowTarget::Release(ReleaseKey::LibraryFeed(20)),
            "a release with no feed GUID must key by its Library feed id"
        );
    }
}

/// ADR 0086 packet 005: the Library facts of a saved search and the window
/// group page that a saved search group opens.
#[cfg(test)]
mod adr_0086_saved_search_groups_tests {
    use super::*;
    use crate::view_models::search_results::{
        IndexSearchResultRows, SavedSearch, SavedSearchId, SearchResultsInspectorPageVm,
    };
    use crate::view_models::window_groups::WindowGroupSource;

    /// The UTC midnight of `date` in October 2026.
    fn oct(date: u32) -> i64 {
        chrono::NaiveDate::from_ymd_opt(2026, 10, date)
            .and_then(|day| day.and_hms_opt(0, 0, 0))
            .expect("a valid date")
            .and_utc()
            .timestamp()
    }

    fn track(id: i64, feed_id: i64, guid: &str, date: i64) -> TrackRow {
        TrackRow {
            id,
            feed_id,
            feed_guid: Some(guid.to_owned()),
            item_guid: format!("item-{id}"),
            pub_date: Some(date),
            ..TrackRow::default()
        }
    }

    fn album(name: &str, feed_id: i64, guid: &str, tracks: Vec<TrackRow>) -> AlbumNode {
        AlbumNode {
            name: name.to_owned(),
            feed_id: Some(feed_id),
            feed_guid: Some(guid.to_owned()),
            feed_url: None,
            language: None,
            description: None,
            image_href: None,
            named_feeds: Vec::new(),
            identity_facts: LocalIdentityFacts::default(),
            metadata_facts: Box::new(FeedMetadataFacts::default()),
            stored_values: None,
            tracks,
        }
    }

    /// jSmovie with an album dated Oct 1 and Oct 19, and singles on Oct 8
    /// and Oct 20.
    fn view_model() -> LibraryViewModel {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(LibraryTree {
            artists: vec![ArtistNode {
                name: "jSmovie".to_owned(),
                albums: vec![
                    album(
                        "Long Player",
                        1,
                        "lp",
                        vec![track(1, 1, "lp", oct(1)), track(2, 1, "lp", oct(19))],
                    ),
                    album("Eight", 2, "s8", vec![track(3, 2, "s8", oct(8))]),
                    album("Twenty", 3, "s20", vec![track(4, 3, "s20", oct(20))]),
                ],
            }],
        });
        vm
    }

    fn release(guid: &str, kind: ReleaseKind) -> FeedResultDisplay {
        FeedResultDisplay::new(
            format!("index-feed:{guid}"),
            format!("Release {guid}"),
            SearchResultOrigin::Index,
        )
        .with_release_key(ReleaseKey::FeedGuid(guid.to_owned()), kind)
    }

    /// R86-5-04: an album with tracks on Oct 1 and Oct 19 has the release
    /// date Oct 19 and the name of its artist node.
    #[test]
    fn adr_0086_saved_search_groups_r04_library_window_facts() {
        let vm = view_model();
        let facts = vm
            .search_lookup()
            .release_window_facts(&ReleaseKey::FeedGuid("lp".to_owned()))
            .expect("the Library holds the album");
        assert_eq!(facts.release_date, Some(oct(19)));
        assert_eq!(facts.artist_title, "jSmovie");
        assert_eq!(facts.kind, ReleaseKind::Album);
    }

    /// Packet 005 decision D11: the group of a saved search opens a window
    /// group page with the members of the group, built in the view model.
    #[test]
    fn adr_0086_saved_search_groups_r20_window_group_page_of_a_saved_search() {
        let vm = view_model();
        let search = SavedSearch {
            id: SavedSearchId(1),
            query: "jsmovie".to_owned(),
            name: "jsmovie".to_owned(),
        };
        let mut page = SearchResultsInspectorPageVm::new("jsmovie").into_saved_search(&search);
        page.replace_index_results(IndexSearchResultRows {
            feeds: vec![
                (2_000_000_000, release("lp", ReleaseKind::Album)),
                (2_000_000_001, release("s8", ReleaseKind::Single)),
                (2_000_000_002, release("s20", ReleaseKind::Single)),
            ],
            ..IndexSearchResultRows::default()
        });
        let lookup = vm.search_lookup();
        let tile = page
            .window_group_for_row("index-feed:s20", &lookup)
            .expect("the newest single anchors a group");
        assert!(matches!(
            tile.page_key.source,
            WindowGroupSource::SavedSearch(_)
        ));

        let window = vm.window_group_page(&tile.page_key);
        assert_eq!(window.title, "jSmovie · 2 singles");
        assert_eq!(window.rows.len(), 2);
        assert_eq!(window.date_span.as_deref(), Some("Oct 8 to Oct 20"));
    }
}

#[cfg(test)]
mod marked_row_tests {
    use super::{DestinationListRowTarget, DestinationListRowVm, RowSelectionVm};
    use crate::view_models::workspace::{FrameNavigationEntry, ReleaseKey};

    fn release_row(guid: &str) -> DestinationListRowVm {
        DestinationListRowVm {
            element_id: format!("music-release-row-{guid}"),
            label: guid.to_owned(),
            secondary_text: String::new(),
            a11y_label: guid.to_owned(),
            thumbnail_href: None,
            art: None,
            open: DestinationListRowTarget::Release(ReleaseKey::FeedGuid(guid.to_owned())),
            selection: RowSelectionVm::none(),
            release_kind: None,
            duration_label: None,
            role_from_release: false,
            feed_roles: Vec::new(),
            menu: None,
            download_state: None,
            marked: false,
        }
    }

    /// ADR 0089 Decision 6 (musicindex ADR 0038 R-DOT-4): a release row names
    /// its kind, an Artists row says "Artist", a public playlist row says
    /// "Playlist", and a release of an unknown kind exposes no type word.
    #[test]
    fn adr_0089_task_014_row_exposes_its_type_word() {
        use super::{RowTypeKind, RowTypeTag};
        use crate::view_models::release_kind::ReleaseKind;
        use crate::view_models::role_words::KnownRole;

        let mut row = release_row("guid-type");
        assert_eq!(row.type_tag(), None);
        row.release_kind = Some(ReleaseKind::Single);
        assert_eq!(
            row.type_tag(),
            Some(RowTypeTag {
                hollow: false,
                kind: RowTypeKind::Release,
                word: "Single".to_owned(),
            })
        );
        row.open = DestinationListRowTarget::PublicPlaylist("playlist-guid".to_owned());
        assert_eq!(
            row.type_tag(),
            Some(RowTypeTag {
                hollow: false,
                kind: RowTypeKind::Playlist,
                word: "Playlist".to_owned(),
            })
        );
        row.open = DestinationListRowTarget::Publisher("artist-guid".to_owned());
        assert_eq!(
            row.type_tag(),
            Some(RowTypeTag {
                hollow: false,
                kind: RowTypeKind::Artist,
                word: "Artist".to_owned(),
            })
        );
        // ADR 0085 Decision 7: an artist row with roles lists each one.
        row.feed_roles = vec![KnownRole::Artist, KnownRole::Label];
        assert_eq!(
            row.type_tag(),
            Some(RowTypeTag {
                hollow: false,
                kind: RowTypeKind::Artist,
                word: "Artist \u{b7} Label".to_owned(),
            })
        );
    }

    /// R-NAV-2 item 2 (ADR 0089 Decision 9): only the row that opens the
    /// marked page carries the mark. A list with no marked page marks no row.
    #[test]
    fn adr_0089_marked_row_is_the_only_row_that_opens_the_marked_page() {
        let marked = FrameNavigationEntry::Release(ReleaseKey::FeedGuid("guid-b".to_owned()));
        let flags: Vec<bool> = ["guid-a", "guid-b", "guid-c"]
            .into_iter()
            .map(|guid| release_row(guid).with_marked(Some(&marked)).marked)
            .collect();
        assert_eq!(flags, [false, true, false]);
        assert!(
            !release_row("guid-b").with_marked(None).marked,
            "no marked page marks no row"
        );
    }
}

/// ADR 0086 rules of the Releases list in the sort Newest (ADR 0089
/// Decision 5). The rules are proved through `releases_list_rows` in the
/// scope All, and through the window group page that a row opens.
#[cfg(test)]
mod adr_0086_newest_tests {
    use super::*;
    use crate::view_models::album_page::AlbumNameLinkTarget;
    use crate::view_models::download_progress::{DownloadActivity, FeedKey};
    use crate::view_models::list_selection::{
        FocusStep, ListSelection, RowCheckState, RowSelectionVm, SelectionMode, SelectionRow,
    };
    use crate::view_models::named_feeds::NamedFeed;
    use crate::view_models::recent_feeds::{RecentFeedsPageBatch, RecentFeedsPageStep};
    use crate::view_models::search_results::{FeedResultDisplay, SearchResultOrigin};
    use crate::view_models::selection_action_bar::SelectionActionKind;
    use crate::view_models::singles_group::{
        SinglesGroupAction, SinglesGroupActionVm, SinglesGroupPageEntryVm,
    };
    use crate::view_models::window_group_page::{window_group_title, WindowGroupPageVm};
    use crate::view_models::window_groups::{WindowGroupKey, WindowGroupTileVm};
    use crate::view_models::workspace::{
        FrameNavigationEntry, FrameNavigationState, MusicDestination,
    };
    use crate::views::{FeedMetadataFacts, FeedView, LocalIdentityFacts};

    /// The UTC midnight of `date` in October 2026.
    fn oct(date: u32) -> i64 {
        chrono::NaiveDate::from_ymd_opt(2026, 10, date)
            .and_then(|day| day.and_hms_opt(0, 0, 0))
            .expect("a valid date")
            .and_utc()
            .timestamp()
    }

    fn release(guid: &str) -> ReleaseKey {
        ReleaseKey::FeedGuid(guid.to_owned())
    }

    fn artist_feed() -> NamedFeed {
        NamedFeed {
            feed_guid: "feed-jsmovie".to_owned(),
            title: Some("jSmovie".to_owned()),
            position: Some(0),
            role: Some("artist".to_owned()),
            role_agreement: Some("both".to_owned()),
            feed_rel: None,
            album_rel: None,
            confirmed: true,
            image_url: None,
        }
    }

    /// One jSmovie single of the recent pager, as the detail read gives it.
    fn single(guid: &str, date: i64) -> RecentFeedResultRow {
        let feed = FeedView {
            feed_guid: Some(guid.to_owned()),
            artist: Some("jSmovie".to_owned()),
            release_kind: Some("single".to_owned()),
            named_feeds: vec![artist_feed()],
            ..FeedView::default()
        };
        (
            0,
            FeedResultDisplay::new(
                format!("index-feed:{guid}"),
                format!("Single {guid}"),
                SearchResultOrigin::Index,
            )
            .with_release_key(ReleaseKey::FeedGuid(guid.to_owned()), ReleaseKind::Single)
            .with_remote_feed(feed)
            .with_newest_item_at(Some(date)),
        )
    }

    /// One album of a different artist, as the recent pager gives it.
    fn album(guid: &str, date: i64) -> RecentFeedResultRow {
        let feed = FeedView {
            feed_guid: Some(guid.to_owned()),
            artist: Some("Rain".to_owned()),
            release_kind: Some("album".to_owned()),
            ..FeedView::default()
        };
        (
            0,
            FeedResultDisplay::new(
                format!("index-feed:{guid}"),
                format!("Album {guid}"),
                SearchResultOrigin::Index,
            )
            .with_release_key(ReleaseKey::FeedGuid(guid.to_owned()), ReleaseKind::Album)
            .with_remote_feed(feed)
            .with_newest_item_at(Some(date)),
        )
    }

    fn batch(rows: Vec<RecentFeedResultRow>, has_more: bool) -> RecentFeedsPageBatch {
        RecentFeedsPageBatch {
            rows,
            cursor: has_more.then(|| "next".to_owned()),
            has_more,
        }
    }

    /// A pager with one loaded page of `rows`.
    fn loaded_pager(rows: Vec<RecentFeedResultRow>, has_more: bool) -> RecentFeedsPageVm {
        let mut page = RecentFeedsPageVm::loading();
        page.load_recorded_page(batch(rows, has_more), false);
        page
    }

    /// A view model with no Library and a pager of `rows`.
    fn view_model(
        rows: Vec<RecentFeedResultRow>,
        has_more: bool,
    ) -> (LibraryViewModel, RecentFeedsPageVm) {
        (LibraryViewModel::new(), loaded_pager(rows, has_more))
    }

    /// The rows of the sort Newest in the scope All, from `page`.
    fn newest_rows(vm: &LibraryViewModel, page: &RecentFeedsPageVm) -> ReleasesListRows {
        vm.releases_list_rows(
            ListScope::All,
            ListSort::Newest,
            &IndexNameListPage::default(),
            page,
            &BTreeSet::new(),
        )
    }

    fn tiles(rows: &ReleasesListRows) -> Vec<&WindowGroupTileVm> {
        rows.items()
            .iter()
            .filter_map(|item| match item {
                ReleasesListItemVm::WindowGroup(tile) => Some(tile.as_ref()),
                _ => None,
            })
            .collect()
    }

    fn group_counts(rows: &ReleasesListRows) -> Vec<usize> {
        tiles(rows).iter().map(|tile| tile.count).collect()
    }

    /// Walk of 2026-11-06: a pager row with no release key opened
    /// `GET /v1/feeds/index-feed:{guid}`, and the Index answered 404. The
    /// key of the row holds the GUID, not the row id.
    #[test]
    fn adr_0089_recent_pager_row_key_holds_the_guid_not_the_row_id() {
        let row = (
            0,
            FeedResultDisplay::new("index-feed:guid-a", "Album a", SearchResultOrigin::Index)
                .with_newest_item_at(Some(1)),
        );
        let (vm, page) = view_model(vec![row], false);
        assert_eq!(
            release_keys(&newest_rows(&vm, &page)),
            [ReleaseKey::FeedGuid("guid-a".to_owned())]
        );
    }

    /// Walk of 2026-11-06: a row kept its ring after the focus left the list,
    /// so two places showed a ring. The selection keeps the row, and the row
    /// shows the focus only while the list has it.
    #[test]
    fn adr_0089_a_row_shows_the_focus_only_while_the_list_has_it() {
        let (vm, page) = view_model(vec![album("a", 1)], false);
        let rows = newest_rows(&vm, &page);
        let mut selection = ListSelection::new();
        selection.move_focus(FocusStep::Home, rows.selection_rows());
        let shown = |show_focus| match LibraryViewModel::releases_item_with_selection(
            &rows.items()[0],
            &selection,
            SelectionMode::Normal,
            show_focus,
        ) {
            ReleasesListItemVm::Release(row) => row.selection.focused,
            _ => panic!("the first item is a release row"),
        };
        assert!(shown(true));
        assert!(!shown(false));
        assert!(selection.focused().is_some(), "the list keeps its place");
    }

    /// The release key of each plain release row, in order.
    fn release_keys(rows: &ReleasesListRows) -> Vec<ReleaseKey> {
        rows.items()
            .iter()
            .filter_map(|item| match item {
                ReleasesListItemVm::Release(row) => match &row.open {
                    DestinationListRowTarget::Release(key) => Some(key.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    /// The page key of the first group tile of `rows`.
    fn first_key(rows: &ReleasesListRows) -> WindowGroupKey {
        tiles(rows)
            .first()
            .expect("the list has a group")
            .page_key
            .clone()
    }

    /// The window group page of the first group tile of `rows`.
    fn group_page(vm: &LibraryViewModel, page: &RecentFeedsPageVm) -> WindowGroupPageVm {
        vm.window_group_page(&first_key(&newest_rows(vm, page)))
    }

    fn main_action(vm: &LibraryViewModel, page: &RecentFeedsPageVm) -> SinglesGroupActionVm {
        group_page(vm, page)
            .main_action
            .expect("the page has members")
    }

    /// One request of the pager. Each page of `pages` arrives until the
    /// chain stops. Gives the number of pages read.
    fn run_request(
        vm: &LibraryViewModel,
        page: &mut RecentFeedsPageVm,
        append: bool,
        pages: Vec<RecentFeedsPageBatch>,
    ) -> usize {
        let generation = page
            .begin_load(append)
            .expect("the page request starts")
            .generation();
        for (read, batch) in pages.into_iter().enumerate() {
            assert!(page.receive_page(generation, batch));
            let windows_open = vm.recent_music_windows_open(page);
            if page.next_step(windows_open) == RecentFeedsPageStep::Finished {
                return read + 1;
            }
        }
        panic!("the page request needs more recorded pages");
    }

    /// The jSmovie singles on each day of `days`, newest first.
    fn singles_on(days: std::ops::RangeInclusive<u32>) -> Vec<RecentFeedResultRow> {
        days.rev()
            .map(|day| single(&format!("s{day}"), oct(day)))
            .collect()
    }

    /// The rows of R86-2-01 with an album between them: a, rain, b, c, d.
    fn r01_rows() -> Vec<RecentFeedResultRow> {
        vec![
            single("a", oct(20)),
            album("rain", oct(18)),
            single("b", oct(15)),
            single("c", oct(8)),
            single("d", oct(1)),
        ]
    }

    /// A pager after the request of R86-3-15: 13 singles from Oct 20 to
    /// Oct 8 in six pages, and the cap stops the chain.
    fn capped_thirteen_singles() -> (LibraryViewModel, RecentFeedsPageVm) {
        let vm = LibraryViewModel::new();
        let mut page = RecentFeedsPageVm::loading();
        let mut pages = vec![batch(singles_on(18..=20), true)];
        for start in [16, 14, 12, 10, 8] {
            pages.push(batch(singles_on(start..=start + 1), true));
        }
        assert_eq!(run_request(&vm, &mut page, false, pages), 6);
        (vm, page)
    }

    /// A Library single of jSmovie with the Library feed id `feed_id` and
    /// one track on `date`.
    fn library_single(guid: &str, feed_id: i64, date: i64, downloaded: bool) -> AlbumNode {
        AlbumNode {
            name: format!("Single {guid}"),
            feed_id: Some(feed_id),
            feed_guid: Some(guid.to_owned()),
            feed_url: None,
            language: None,
            description: None,
            image_href: None,
            named_feeds: vec![artist_feed()],
            identity_facts: LocalIdentityFacts::default(),
            metadata_facts: Box::new(FeedMetadataFacts::default()),
            stored_values: None,
            tracks: vec![TrackRow {
                id: feed_id * 10,
                feed_id,
                pub_date: Some(date),
                is_in_library: downloaded,
                ..TrackRow::default()
            }],
        }
    }

    fn jsmovie_tree(albums: Vec<AlbumNode>) -> LibraryTree {
        LibraryTree {
            artists: vec![ArtistNode {
                name: "jSmovie".to_owned(),
                albums,
            }],
        }
    }

    fn row_kinds(rows: &[SinglesGroupPageEntryVm]) -> Vec<(ReleaseKey, &'static str)> {
        rows.iter()
            .map(|row| {
                let kind = match row {
                    SinglesGroupPageEntryVm::Library(_) => "library",
                    SinglesGroupPageEntryVm::Index(_) => "index",
                };
                (row.key().clone(), kind)
            })
            .collect()
    }

    fn new_selection() -> ListSelection<ReleaseKey, ReleasesRowId> {
        ListSelection::new()
    }

    /// The selection facts of the first item of `rows`, the group tile.
    fn tile_selection(
        rows: &ReleasesListRows,
        selection: &ListSelection<ReleaseKey, ReleasesRowId>,
    ) -> RowSelectionVm {
        match LibraryViewModel::releases_item_with_selection(
            &rows.items()[0],
            selection,
            SelectionMode::Selecting,
            true,
        ) {
            ReleasesListItemVm::WindowGroup(tile) => tile.selection.clone(),
            _ => panic!("the first item is the group"),
        }
    }

    /// R86-3-08: a projection during the chain shows only the loaded rows,
    /// with a disabled "Load more".
    #[test]
    fn adr_0086_pager_windows_r08_projection_during_the_chain() {
        let (vm, mut page) = view_model(vec![album("first", oct(20))], true);
        let generation = page
            .begin_load(true)
            .expect("an append starts")
            .generation();
        assert!(page.receive_page(
            generation,
            batch(vec![single("a", oct(19)), single("b", oct(18))], true)
        ));
        assert!(matches!(
            page.next_step(vm.recent_music_windows_open(&page)),
            RecentFeedsPageStep::LoadExtra(_)
        ));

        let rows = newest_rows(&vm, &page);
        assert_eq!(release_keys(&rows), [release("first")]);
        assert!(matches!(
            rows.items().last(),
            Some(ReleasesListItemVm::TrailingStatus(
                IndexListStatusRowVm::LoadMore(action)
            )) if !action.available
        ));
    }

    /// R86-3-10: a group window is open while a loaded row is in it. It
    /// closes when an older row arrives.
    #[test]
    fn adr_0086_pager_windows_r10_group_window_opens_and_closes() {
        let vm = LibraryViewModel::new();
        let mut page = loaded_pager(vec![single("a", oct(20)), single("b", oct(19))], true);
        assert!(vm.recent_music_windows_open(&page));

        page.load_recorded_page(batch(vec![album("old", oct(1))], true), true);
        assert!(!vm.recent_music_windows_open(&page));
    }

    /// R86-3-11: one single is not a group, so no window is open.
    #[test]
    fn adr_0086_pager_windows_r11_one_single_is_not_a_group() {
        let vm = LibraryViewModel::new();
        let page = loaded_pager(vec![single("a", oct(20))], true);
        assert!(!vm.recent_music_windows_open(&page));
    }

    /// R86-3-12: the windows read the pager rows, not the Library tree.
    #[test]
    fn adr_0086_pager_windows_r12_windows_read_the_pager_rows() {
        let (mut vm, page) = view_model(vec![single("a", oct(20)), single("b", oct(19))], true);
        assert!(vm.recent_music_windows_open(&page));
        vm.replace_tree(LibraryTree::default());
        assert!(vm.recent_music_windows_open(&page));
    }

    /// R86-3-15: the cap leaves the plus of an open group.
    #[test]
    fn adr_0086_pager_windows_r15_cap_leaves_the_plus() {
        let (vm, page) = capped_thirteen_singles();
        assert!(!page.is_loading());
        let rows = newest_rows(&vm, &page);
        let tiles = tiles(&rows);
        assert_eq!(tiles.len(), 1);
        assert_eq!(tiles[0].count, 13);
        assert_eq!(tiles[0].kind_badge, "13+ Singles");
        assert!(!tiles[0].window_closed);
    }

    /// R86-3-16: the next request closes the window, and the count grows
    /// in place.
    #[test]
    fn adr_0086_pager_windows_r16_next_request_closes_the_window() {
        let (vm, mut page) = capped_thirteen_singles();
        let element_id = tiles(&newest_rows(&vm, &page))[0].element_id.clone();
        let mut rows = singles_on(6..=7);
        rows.push(album("old", oct(1)));
        assert_eq!(
            run_request(&vm, &mut page, true, vec![batch(rows, true)]),
            1
        );

        let rows = newest_rows(&vm, &page);
        let tiles = tiles(&rows);
        assert_eq!(tiles[0].element_id, element_id);
        assert_eq!(tiles[0].count, 15);
        assert_eq!(tiles[0].kind_badge, "15 Singles");
        assert!(tiles[0].window_closed);
    }

    /// R86-3-17: a cap again keeps the plus.
    #[test]
    fn adr_0086_pager_windows_r17_cap_again_keeps_the_plus() {
        let (vm, mut page) = capped_thirteen_singles();
        let mut pages = vec![batch(singles_on(6..=7), true)];
        for extra in 0..5 {
            pages.push(batch(vec![album(&format!("x{extra}"), oct(6))], true));
        }
        assert_eq!(run_request(&vm, &mut page, true, pages), 6);
        let rows = newest_rows(&vm, &page);
        assert_eq!(tiles(&rows)[0].count, 15);
        assert_eq!(tiles(&rows)[0].kind_badge, "15+ Singles");
    }

    /// R86-3-18: a single becomes a group in place when a later page adds
    /// a single to its window.
    #[test]
    fn adr_0086_pager_windows_r18_single_becomes_a_group_in_place() {
        let vm = LibraryViewModel::new();
        let mut page = RecentFeedsPageVm::loading();
        let first = vec![album("rain", oct(21)), single("a", oct(20))];
        assert_eq!(
            run_request(&vm, &mut page, false, vec![batch(first, true)]),
            1
        );
        let rows = newest_rows(&vm, &page);
        assert!(matches!(
            &rows.items()[1],
            ReleasesListItemVm::Release(row)
                if row.open == DestinationListRowTarget::Release(release("a"))
        ));

        let next = vec![single("b", oct(15))];
        assert_eq!(
            run_request(&vm, &mut page, true, vec![batch(next, false)]),
            1
        );
        let rows = newest_rows(&vm, &page);
        let ReleasesListItemVm::WindowGroup(tile) = &rows.items()[1] else {
            panic!("the group takes the place of the single");
        };
        assert_eq!(
            tile.member_keys[0],
            release("a"),
            "the anchor is the single a"
        );
        assert_eq!(tile.count, 2);
    }

    /// R86-3-19: the end of the list closes each window.
    #[test]
    fn adr_0086_pager_windows_r19_list_end_closes_each_window() {
        let vm = LibraryViewModel::new();
        let mut page = RecentFeedsPageVm::loading();
        let rows = vec![
            single("a", oct(20)),
            single("b", oct(19)),
            album("rain", oct(18)),
        ];
        run_request(&vm, &mut page, false, vec![batch(rows, false)]);
        let rows = newest_rows(&vm, &page);
        let tiles = tiles(&rows);
        assert_eq!(tiles.len(), 1);
        assert!(tiles.iter().all(|tile| tile.window_closed));
        assert_eq!(tiles[0].kind_badge, "2 Singles");
    }

    /// R86-3-22: a loaded page waits for the chain. The rows show when the
    /// chain stops.
    #[test]
    fn adr_0086_pager_windows_r22_result_waits_for_new_releases() {
        let (vm, mut page) = view_model(vec![album("first", oct(20))], true);
        let generation = page
            .begin_load(true)
            .expect("an append starts")
            .generation();
        assert!(page.receive_page(generation, batch(vec![album("second", oct(19))], false)));
        assert_eq!(release_keys(&newest_rows(&vm, &page)), [release("first")]);

        assert_eq!(page.next_step(false), RecentFeedsPageStep::Finished);
        assert_eq!(
            release_keys(&newest_rows(&vm, &page)),
            [release("first"), release("second")]
        );
    }

    /// R86-3-24: a failed extra page keeps the loaded rows and names the
    /// failure. The next request clears the failure.
    #[test]
    fn adr_0086_pager_windows_r24_failed_extra_page_notice() {
        let vm = LibraryViewModel::new();
        let mut page = RecentFeedsPageVm::loading();
        let generation = page
            .begin_load(false)
            .expect("a fresh load starts")
            .generation();
        assert!(page.receive_page(
            generation,
            batch(vec![single("a", oct(20)), single("b", oct(19))], true)
        ));
        assert!(matches!(
            page.next_step(vm.recent_music_windows_open(&page)),
            RecentFeedsPageStep::LoadExtra(_)
        ));
        assert!(page.fail_page(generation, "Recent music unavailable", "timeout"));

        let rows = newest_rows(&vm, &page);
        assert!(matches!(
            rows.items().last(),
            Some(ReleasesListItemVm::TrailingStatus(
                IndexListStatusRowVm::Failed { first_page: false, detail, .. }
            )) if detail.contains("timeout")
        ));
        assert_eq!(tiles(&rows)[0].kind_badge, "2+ Singles");

        let _ = page.begin_load(true);
        let rows = newest_rows(&vm, &page);
        assert!(matches!(
            rows.items().last(),
            Some(ReleasesListItemVm::TrailingStatus(
                IndexListStatusRowVm::LoadMore(_)
            ))
        ));
    }

    /// R86-3-28: a failed first page leads the list with the error. The
    /// message and the detail reach the curator, and no "Load more" shows.
    #[test]
    fn adr_0086_pager_windows_r28_failed_first_page_keeps_the_error() {
        let vm = LibraryViewModel::new();
        let mut page = RecentFeedsPageVm::loading();
        let generation = page
            .begin_load(false)
            .expect("a fresh load starts")
            .generation();
        assert!(page.fail_page(generation, "Recent music unavailable", "network failed"));

        let rows = newest_rows(&vm, &page);
        let Some(ReleasesListItemVm::LeadingStatus(IndexListStatusRowVm::Failed {
            first_page: true,
            detail,
            ..
        })) = rows.items().first()
        else {
            panic!("the error row leads the list");
        };
        assert!(detail.contains("Recent music unavailable"));
        assert!(detail.contains("network failed"));
        assert!(!rows
            .items()
            .iter()
            .any(|item| matches!(item, ReleasesListItemVm::TrailingStatus(_))));
    }

    /// R86-4-05: the rows are newest first. A Library member gives
    /// `Library`, and an Index member gives `Index`.
    #[test]
    fn adr_0086_window_group_page_r05_rows_newest_first() {
        let (mut vm, page) = view_model(r01_rows(), false);
        vm.replace_tree(jsmovie_tree(vec![library_single("b", 2, oct(15), false)]));
        let page_vm = group_page(&vm, &page);
        assert_eq!(
            row_kinds(&page_vm.rows),
            [
                (release("a"), "index"),
                (release("b"), "library"),
                (release("c"), "index")
            ]
        );
        assert_eq!(page_vm.date_span.as_deref(), Some("Oct 8 to Oct 20"));
        assert_eq!(page_vm.empty_message, None);
    }

    /// R86-4-06: a member matched by name comes after the other rows.
    #[test]
    fn adr_0086_window_group_page_r06_matched_by_name_comes_last() {
        let mut named = single("n", oct(18));
        if let Some(feed) = named.1.remote_feed.as_mut() {
            feed.named_feeds.clear();
        }
        let rows = vec![
            single("a", oct(20)),
            named,
            single("b", oct(15)),
            single("c", oct(8)),
        ];
        let (mut vm, page) = view_model(rows, false);
        vm.replace_tree(jsmovie_tree(vec![library_single("lib", 9, oct(1), true)]));
        let page_vm = group_page(&vm, &page);
        let keys: Vec<ReleaseKey> = page_vm.rows.iter().map(|row| row.key().clone()).collect();
        assert_eq!(
            keys,
            [release("a"), release("b"), release("c"), release("n")]
        );
        assert_eq!(
            page_vm.matched_by_name.map(|heading| heading.count),
            Some(1)
        );
        assert_eq!(page_vm.title, "jSmovie · 4 singles");
    }

    /// R86-4-07: one Index member downloads, and the action names it.
    #[test]
    fn adr_0086_window_group_page_r07_one_index_member_downloads() {
        let (mut vm, page) = view_model(r01_rows(), false);
        vm.replace_tree(jsmovie_tree(vec![
            library_single("a", 1, oct(20), true),
            library_single("b", 2, oct(15), true),
        ]));
        let action = main_action(&vm, &page);
        assert_eq!(action.label, "Download 1 Single");
        let SinglesGroupAction::DownloadSingles(plan) = action.action else {
            panic!("the download action");
        };
        assert!(plan.library_feed_ids.is_empty());
        assert_eq!(
            plan.index_releases,
            [("c".to_owned(), Some("Single c".to_owned()))]
        );
    }

    /// R86-4-08: three singles are to download.
    #[test]
    fn adr_0086_window_group_page_r08_three_singles_to_download() {
        let (mut vm, page) = view_model(r01_rows(), false);
        vm.replace_tree(jsmovie_tree(vec![
            library_single("a", 1, oct(20), false),
            library_single("b", 2, oct(15), false),
        ]));
        let action = main_action(&vm, &page);
        assert_eq!(action.label, "Download 3 Singles");
        assert!(action.available);
        let SinglesGroupAction::DownloadSingles(plan) = action.action else {
            panic!("the download action");
        };
        assert_eq!(plan.library_feed_ids, [1, 2]);
        assert_eq!(plan.index_releases.len(), 1);
    }

    /// R86-4-09: each member is in the Library, so the action adds them to
    /// a playlist.
    #[test]
    fn adr_0086_window_group_page_r09_each_member_in_library() {
        let (mut vm, page) = view_model(r01_rows(), false);
        vm.replace_tree(jsmovie_tree(vec![
            library_single("a", 1, oct(20), true),
            library_single("b", 2, oct(15), true),
            library_single("c", 3, oct(8), true),
        ]));
        let action = main_action(&vm, &page);
        assert_eq!(action.label, "Add to Playlist");
        assert_eq!(
            action.action,
            SinglesGroupAction::AddToPlaylist(vec![1, 2, 3])
        );
    }

    /// The page opens while one member is in the Library, and that member then
    /// leaves the Library. The row stays on the page, in the same group. The
    /// operator saw the row go on 2026-11-06.
    #[test]
    fn adr_0086_window_group_page_removed_member_stays_on_the_page() {
        let (mut vm, page) = view_model(r01_rows(), false);
        vm.replace_tree(jsmovie_tree(vec![library_single("a", 1, oct(20), true)]));
        let key = first_key(&newest_rows(&vm, &page));
        let rows_before = vm.window_group_page(&key).rows.len();
        vm.replace_tree(LibraryTree::default());
        assert_eq!(vm.window_group_page(&key).rows.len(), rows_before);
    }

    /// R86-4-10: a busy member disables the main action.
    #[test]
    fn adr_0086_window_group_page_r10_busy_member_disables_the_action() {
        let (mut vm, page) = view_model(r01_rows(), false);
        assert!(main_action(&vm, &page).available);
        vm.set_download_activity(DownloadActivity {
            keys: BTreeSet::from([FeedKey::Guid("c".to_owned())]),
            ..DownloadActivity::default()
        });
        assert!(!main_action(&vm, &page).available);
    }

    /// R86-4-11: the link goes to the group of the artist when each member
    /// is in that group.
    #[test]
    fn adr_0086_window_group_page_r11_link_to_the_group_of_23() {
        let (mut vm, page) = view_model(r01_rows(), false);
        let mut albums = vec![
            library_single("a", 1, oct(20), true),
            library_single("b", 2, oct(15), true),
            library_single("c", 3, oct(8), true),
        ];
        for index in 0..20 {
            albums.push(library_single(
                &format!("older-{index}"),
                100 + index,
                oct(1),
                true,
            ));
        }
        vm.replace_tree(jsmovie_tree(albums));
        let rows = newest_rows(&vm, &page);
        let key = first_key(&rows);
        let link = vm
            .window_group_page(&key)
            .all_singles_link
            .expect("the group holds each member");
        assert_eq!(link.label, "All 23 singles");
        assert_eq!(link.target, AlbumNameLinkTarget::SinglesGroup(key.group));
    }

    /// R86-4-12: no link shows without each member in the group.
    #[test]
    fn adr_0086_window_group_page_r12_no_link_without_each_member() {
        let (mut vm, page) = view_model(r01_rows(), false);
        assert!(group_page(&vm, &page).all_singles_link.is_none());
        vm.replace_tree(jsmovie_tree(vec![
            library_single("x", 7, oct(2), true),
            library_single("y", 8, oct(3), true),
        ]));
        assert!(group_page(&vm, &page).all_singles_link.is_none());
    }

    /// R86-4-13: the title has the count.
    #[test]
    fn adr_0086_window_group_page_r13_title_has_the_count() {
        assert_eq!(window_group_title("jSmovie", 9), "jSmovie · 9 singles");
        assert_eq!(window_group_title("jSmovie", 1), "jSmovie · 1 single");
        assert_eq!(window_group_title("jSmovie", 0), "jSmovie");
    }

    /// R86-4-14: the breadcrumb path names the destination and the page.
    #[test]
    fn adr_0086_window_group_page_r14_path_labels() {
        let (vm, page) = view_model(singles_on(12..=20), false);
        let key = first_key(&newest_rows(&vm, &page));
        let mut nav = FrameNavigationState::new(FrameNavigationEntry::Destination(
            MusicDestination::Releases,
        ));
        nav.push(FrameNavigationEntry::WindowGroup(key));
        let labels: Vec<String> = nav
            .path_entries()
            .iter()
            .map(|entry| match entry {
                FrameNavigationEntry::WindowGroup(key) => vm.window_group_page(key).title,
                other => other.display_label(),
            })
            .collect();
        assert_eq!(labels, ["Releases", "jSmovie · 9 singles"]);
    }

    /// R86-4-15: back and forward move between the page and its members.
    #[test]
    fn adr_0086_window_group_page_r15_back_and_forward() {
        let (vm, page) = view_model(r01_rows(), false);
        let window = FrameNavigationEntry::WindowGroup(first_key(&newest_rows(&vm, &page)));
        let member = FrameNavigationEntry::Release(release("b"));
        let mut nav = FrameNavigationState::new(FrameNavigationEntry::Destination(
            MusicDestination::Releases,
        ));
        nav.push(window.clone());
        nav.push(member.clone());
        assert_eq!(nav.go_back().ok(), Some(&window));
        assert_eq!(nav.go_forward().ok(), Some(&member));
        assert_eq!(nav.go_back().ok(), Some(&window));
    }

    /// R86-4-16: an old page key keeps its window when a later page adds
    /// a single.
    #[test]
    fn adr_0086_window_group_page_r16_old_key_keeps_its_window() {
        let (vm, mut page) = view_model(r01_rows(), true);
        let old_key = first_key(&newest_rows(&vm, &page));
        page.load_recorded_page(batch(vec![single("z", oct(22))], false), true);
        assert_eq!(first_key(&newest_rows(&vm, &page)).anchor, release("z"));
        let keys: Vec<ReleaseKey> = vm
            .window_group_page(&old_key)
            .rows
            .iter()
            .map(|row| row.key().clone())
            .collect();
        assert_eq!(keys, [release("a"), release("b"), release("c")]);
    }

    /// R86-4-18: the grouped release rows. A group row has its members, and
    /// the release rows have their own key.
    #[test]
    fn adr_0086_window_group_page_r18_grouped_release_rows() {
        let (vm, page) = view_model(r01_rows(), false);
        let rows = newest_rows(&vm, &page);
        let selection = rows.selection_rows();
        assert_eq!(selection.len(), 3);
        assert_eq!(
            selection[0].id,
            ReleasesRowId::Window(tiles(&rows)[0].open_row_id.clone())
        );
        assert_eq!(
            selection[0].members,
            [release("a"), release("b"), release("c")]
        );
        assert_eq!(selection[1].members, [release("rain")]);
        let members: Vec<ReleaseKey> = selection
            .iter()
            .flat_map(|row| row.members.iter().cloned())
            .collect();
        assert_eq!(
            members,
            [
                release("a"),
                release("b"),
                release("c"),
                release("rain"),
                release("d")
            ]
        );
    }

    /// R86-4-19: selecting keeps the group tile, with its checkbox.
    #[test]
    fn adr_0086_window_group_page_r19_selecting_keeps_the_tile() {
        let (vm, page) = view_model(r01_rows(), false);
        let rows = newest_rows(&vm, &page);
        assert_eq!(rows.items().len(), 3);
        let selection = new_selection();
        let ReleasesListItemVm::WindowGroup(tile) = LibraryViewModel::releases_item_with_selection(
            &rows.items()[0],
            &selection,
            SelectionMode::Selecting,
            true,
        ) else {
            panic!("the first item is the group");
        };
        assert!(tile.selection.checkbox_visible);
    }

    /// R86-4-20: the group checkbox selects each member, and it reads
    /// mixed when one member is selected.
    #[test]
    fn adr_0086_window_group_page_r20_tile_toggle_and_mixed() {
        let (vm, page) = view_model(r01_rows(), false);
        let rows = newest_rows(&vm, &page);
        let mut selection = new_selection();
        selection.toggle(&rows.selection_rows()[0]);
        assert_eq!(selection.selected_count(), 3);
        assert_eq!(
            tile_selection(&rows, &selection).check_state,
            RowCheckState::Checked
        );

        let mut selection = new_selection();
        selection.toggle(&SelectionRow::new(
            ReleasesRowId::Release(release("b")),
            vec![release("b")],
        ));
        let mixed = tile_selection(&rows, &selection);
        assert_eq!(mixed.check_state, RowCheckState::Mixed);
        assert!(!mixed.is_marked());
    }

    /// R86-4-21: a mixed group, then checked, then clear.
    #[test]
    fn adr_0086_window_group_page_r21_mixed_then_checked_then_clear() {
        let (vm, page) = view_model(r01_rows(), false);
        let rows = newest_rows(&vm, &page);
        let mut selection = new_selection();
        selection.toggle(&SelectionRow::new(
            ReleasesRowId::Release(release("c")),
            vec![release("c")],
        ));
        selection.toggle(&rows.selection_rows()[0]);
        assert_eq!(selection.selected_count(), 3);
        assert_eq!(
            tile_selection(&rows, &selection).check_state,
            RowCheckState::Checked
        );
        selection.toggle(&rows.selection_rows()[0]);
        assert_eq!(selection.selected_count(), 0);
        assert_eq!(
            tile_selection(&rows, &selection).check_state,
            RowCheckState::Clear
        );
    }

    /// R86-4-22: select all counts each member once.
    #[test]
    fn adr_0086_window_group_page_r22_select_all_counts_each_member() {
        let (vm, page) = view_model(r01_rows(), false);
        let rows = newest_rows(&vm, &page);
        let mut selection = new_selection();
        selection.select_all(rows.selection_rows());
        assert_eq!(selection.selected_count(), 5);
        let bar = vm
            .releases_selection_action_bar(&selection, SelectionMode::Selecting, &rows)
            .expect("Selecting shows a bar");
        assert_eq!(bar.count_label, "5 releases selected");
    }

    /// R86-4-23: a change of the Library tree changes the page in place.
    #[test]
    fn adr_0086_window_group_page_r23_tree_changes_the_page_in_place() {
        let (mut vm, page) = view_model(r01_rows(), false);
        let key = first_key(&newest_rows(&vm, &page));
        assert_eq!(main_action(&vm, &page).label, "Download 3 Singles");
        vm.replace_tree(jsmovie_tree(vec![library_single("c", 3, oct(8), true)]));
        let page_vm = vm.window_group_page(&key);
        assert!(matches!(
            page_vm.rows[2],
            SinglesGroupPageEntryVm::Library(_)
        ));
        assert_eq!(
            page_vm.main_action.map(|action| action.label).as_deref(),
            Some("Download 2 Singles")
        );
    }

    /// R86-2-23 and R86-3-29: the selection rows are the items. The group
    /// has its anchor row, and each plain release has its own row.
    #[test]
    fn adr_0086_window_groups_r23_selection_rows_are_the_items() {
        let (vm, page) = view_model(r01_rows(), false);
        let rows = newest_rows(&vm, &page);
        let ids: Vec<ReleasesRowId> = rows
            .selection_rows()
            .iter()
            .map(|row| row.id.clone())
            .collect();
        let anchor = tiles(&rows)[0].open_row_id.clone();
        assert_eq!(
            ids,
            [
                ReleasesRowId::Window(anchor.clone()),
                ReleasesRowId::Release(release("rain")),
                ReleasesRowId::Release(release("d")),
            ]
        );
    }

    /// R86-2-28: a page that a later request appends changes the group.
    #[test]
    fn adr_0086_window_groups_r28_appended_page_changes_the_group() {
        let (vm, mut page) = view_model(vec![single("a", oct(20))], true);
        assert!(group_counts(&newest_rows(&vm, &page)).is_empty());

        page.load_recorded_page(batch(vec![single("b", oct(15))], false), true);
        assert_eq!(group_counts(&newest_rows(&vm, &page)), [2]);
    }

    /// R86-2-29: a Library track change moves the Library count of a group.
    #[test]
    fn adr_0086_window_groups_r29_tree_changes_the_library_count() {
        let (mut vm, page) = view_model(r01_rows(), false);
        let state = |vm: &LibraryViewModel| tiles(&newest_rows(vm, &page))[0].state.count_text();
        assert_eq!(state(&vm), None);

        vm.replace_tree(jsmovie_tree(vec![library_single("b", 2, oct(15), true)]));
        assert_eq!(state(&vm).as_deref(), Some("1 in library"));
    }

    /// R86-2-30: the window length divides a group. The length is a
    /// field of the view model, and the Settings value has no setter yet.
    #[test]
    fn adr_0086_window_groups_r30_set_window_length_divides_the_group() {
        let (mut vm, page) = view_model(r01_rows(), false);
        assert_eq!(vm.window_length(), WindowLength::DEFAULT);
        assert_eq!(group_counts(&newest_rows(&vm, &page)), [3]);

        let week = WindowLength::from_days(7).expect("7 is in the range");
        vm.window_length = week;
        assert_eq!(vm.window_length(), week);
        assert_eq!(group_counts(&newest_rows(&vm, &page)), [2, 2]);
    }

    /// R86-2-25: a group tile takes the focus of its anchor row. In
    /// `Normal` it has no visible checkbox.
    #[test]
    fn adr_0086_window_groups_r25_group_tile_takes_the_anchor_focus() {
        let (vm, page) = view_model(r01_rows(), false);
        let rows = newest_rows(&vm, &page);
        let mut selection = new_selection();
        let focused = selection.move_focus(FocusStep::Down, rows.selection_rows());
        let anchor = tiles(&rows)[0].open_row_id.clone();
        assert_eq!(focused, Some(ReleasesRowId::Window(anchor)));

        let items: Vec<ReleasesListItemVm> = rows
            .items()
            .iter()
            .map(|item| {
                LibraryViewModel::releases_item_with_selection(
                    item,
                    &selection,
                    SelectionMode::Normal,
                    true,
                )
            })
            .collect();
        assert_eq!(items.len(), 3);
        let ReleasesListItemVm::WindowGroup(tile) = &items[0] else {
            panic!("the first item is the group");
        };
        assert!(tile.selection.focused);
        assert!(!tile.selection.checkbox_visible);
    }

    /// R86-2-26: the tiles and the rows of one key give the same items.
    /// The view mode does not change the build, so one build serves both.
    #[test]
    fn adr_0086_window_groups_r26_tiles_and_list_give_the_same_items() {
        let (vm, page) = view_model(r01_rows(), false);
        let mut cache = ReleasesListCache::default();
        let expanded = BTreeSet::new();
        // One page of the Index names, so both reads have one key.
        let names = IndexNameListPage::default();
        let rows = vm.cached_releases_rows(
            &mut cache,
            ListScope::All,
            ListSort::Newest,
            &names,
            &page,
            &expanded,
        );
        let tiles_view = vm.cached_releases_rows(
            &mut cache,
            ListScope::All,
            ListSort::Newest,
            &names,
            &page,
            &expanded,
        );
        assert_eq!(cache.builds(), 1);
        assert_eq!(rows.item_ids(), tiles_view.item_ids());
        assert_eq!(rows.item_ids().len(), 3);
    }

    /// ADR 0084 Decision 10 on the Releases list: an Index row gives its
    /// feed GUID as its selection key. Its checkbox holds that one key.
    /// A row with an empty GUID is not covered here, because the Index
    /// always gives a GUID or an entity id.
    /// ADR 0089 packet 005 Part D: the Tiles view reveals the item of the
    /// focused row, by its element id. The view model makes the choice, and
    /// an unknown row gives none.
    #[test]
    fn adr_0089_task_005_part_d_tile_reveal_target_is_the_item() {
        let (vm, page) = view_model(r01_rows(), false);
        let rows = newest_rows(&vm, &page);
        let group = &tiles(&rows)[0];
        assert_eq!(
            rows.item_element_of_selection(&ReleasesRowId::Window(group.open_row_id.clone())),
            Some(group.element_id.as_str())
        );
        let rain = rows
            .item_element_of_selection(&ReleasesRowId::Release(release("rain")))
            .expect("the album row is an item");
        assert!(rain.starts_with("music-release-row-"), "{rain}");
        assert_eq!(rows.item_element_at(1), Some(rain));
        assert_eq!(
            rows.item_element_of_selection(&ReleasesRowId::Release(release("missing"))),
            None
        );
    }

    #[test]
    fn adr_0084_discover_selection_r20_02_only_an_index_feed_row_gives_a_key() {
        let page = loaded_pager(vec![single("face-pale", oct(20))], false);
        let rows = newest_rows(&LibraryViewModel::new(), &page);
        assert_eq!(rows.selection_rows().len(), 1);
        assert_eq!(
            rows.selection_rows()[0].id,
            ReleasesRowId::Release(release("face-pale"))
        );
        assert_eq!(rows.selection_rows()[0].members, [release("face-pale")]);
    }

    /// ADR 0084 Decision 10 (packet 018): the action bar counts follow the
    /// state of each selected release. An Index release downloads, a
    /// downloaded Library release adds and removes, and a partial Library
    /// release downloads and adds.
    #[test]
    fn adr_0084_discover_selection_r20_03_bar_counts_follow_packet_018() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(jsmovie_tree(vec![
            library_single("downloaded", 9, oct(19), true),
            library_single("partial", 10, oct(1), false),
        ]));
        let page = loaded_pager(
            vec![
                album("index-only", oct(20)),
                single("downloaded", oct(19)),
                single("partial", oct(1)),
            ],
            false,
        );
        let rows = newest_rows(&vm, &page);
        let mut selection = new_selection();
        selection.select_all(rows.selection_rows());

        let bar = vm
            .releases_selection_action_bar(&selection, SelectionMode::Selecting, &rows)
            .expect("Selecting shows a bar");
        assert_eq!(bar.count_label, "3 releases selected");
        let label = |kind| bar.action(kind).map(|action| action.label.clone());
        assert_eq!(
            label(SelectionActionKind::Download).as_deref(),
            Some("Download 2 releases")
        );
        assert_eq!(
            label(SelectionActionKind::AddToPlaylist).as_deref(),
            Some("Add 2 releases to playlist")
        );
        assert_eq!(
            label(SelectionActionKind::Remove).as_deref(),
            Some("Remove 1 release\u{2026}")
        );
    }

    /// ADR 0084 Decision 10 (packet 018 amendment): the checkbox shows only
    /// in `Selecting`, on each row that has a key.
    #[test]
    fn adr_0084_discover_selection_r20_04_checkbox_follows_the_mode() {
        let page = loaded_pager(vec![album("a", oct(20)), album("b", oct(19))], false);
        let rows = newest_rows(&LibraryViewModel::new(), &page);
        let selection = new_selection();
        let shown = |mode| -> Vec<bool> {
            rows.items()
                .iter()
                .filter_map(|item| {
                    match LibraryViewModel::releases_item_with_selection(
                        item, &selection, mode, true,
                    ) {
                        ReleasesListItemVm::Release(row) => Some(row.selection.checkbox_visible),
                        _ => None,
                    }
                })
                .collect()
        };
        assert_eq!(shown(SelectionMode::Normal), [false, false]);
        assert_eq!(shown(SelectionMode::Selecting), [true, true]);
    }

    /// ADR 0084 Decision 10 (keyboard): the focus moves in the line of the
    /// selection rows, and stops at the first and the last row. The list
    /// has no Left or Right step, so a tile grid maps its arrows to these
    /// steps in the renderer.
    #[test]
    fn adr_0084_discover_selection_r20_05_tile_focus_moves_in_a_line() {
        let page = loaded_pager(
            vec![
                album("a", oct(20)),
                album("b", oct(19)),
                album("c", oct(18)),
            ],
            false,
        );
        let rows = newest_rows(&LibraryViewModel::new(), &page);
        let visible = rows.selection_rows();
        let key = |guid: &str| Some(ReleasesRowId::Release(release(guid)));
        let mut selection = new_selection();

        let mut step = |step: FocusStep| selection.move_focus(step, visible);
        assert_eq!(step(FocusStep::Down), key("a"));
        assert_eq!(step(FocusStep::Down), key("b"));
        assert_eq!(step(FocusStep::Down), key("c"));
        assert_eq!(step(FocusStep::Down), key("c"), "stops at the last row");
        assert_eq!(step(FocusStep::Up), key("b"));
        assert_eq!(step(FocusStep::Up), key("a"));
        assert_eq!(step(FocusStep::Up), key("a"), "stops at the first row");
        assert_eq!(step(FocusStep::End), key("c"));
        assert_eq!(step(FocusStep::Home), key("a"));
    }

    /// ADR 0084 Decision 3 (Discover, now Releases): a Library row of the
    /// sort Newest keeps its Library state, and it is not listed twice.
    #[test]
    fn adr_0084_discover_new_release_in_library_shows_its_state() {
        let mut vm = LibraryViewModel::new();
        vm.replace_tree(jsmovie_tree(vec![library_single("held", 1, oct(19), true)]));
        let page = loaded_pager(
            vec![single("held", oct(19)), album("fresh", oct(18))],
            false,
        );
        let rows = newest_rows(&vm, &page);
        let held_rows = rows
            .items()
            .iter()
            .filter(|item| {
                matches!(item, ReleasesListItemVm::Release(row)
                    if row.open == DestinationListRowTarget::Release(release("held")))
            })
            .count();
        assert_eq!(held_rows, 1, "the Library row is listed once");
        assert!(matches!(
            rows.row_state(&release("held")),
            Some(ReleaseRowState::Library(_))
        ));
        assert!(matches!(
            rows.row_state(&release("fresh")),
            Some(ReleaseRowState::Index { .. })
        ));
    }
}
