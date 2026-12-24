//! Workspace frame navigation state.
//!
//! This module owns the typed location and history model for one workspace
//! frame (ADR 0084 Decision 9). The parent `workspace` module re-exports the public(crate) types so
//! callers keep the same import path after decomposition.

#![warn(clippy::pedantic)]

use super::WorkspaceModelError;
use crate::localization;
use crate::view_models::artist_identity::ArtistNameKey;
use crate::view_models::search_results::{saved_search_label, SavedSearchId};
use crate::view_models::sidebar::{self, SidebarDestination};
use crate::view_models::singles_group::SinglesGroupKey;
use crate::view_models::window_groups::WindowGroupKey;

/// A Music destination, in sidebar order (ADR 0084 Decision 2, ADR 0089
/// Decision 1).
///
/// Each destination is a list root: the sidebar selects one, and the list
/// column fills with its items. A destination opens no page by itself.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MusicDestination {
    Search,
    Releases,
    Artists,
    Inbox,
    Playlists,
    /// The public playlists of the Index, the musicL feeds (ADR 0089
    /// Decision 1, packet 009).
    PublicPlaylists,
    /// What is live now on the Index (ADR 0089 Decision 1, packet 011).
    Live,
}

impl MusicDestination {
    /// Every destination, in sidebar order (ADR 0084 Decision 2). Tests
    /// walk each destination through this list.
    #[cfg(test)]
    pub(crate) const ALL: [Self; 7] = [
        Self::Search,
        Self::Releases,
        Self::Artists,
        Self::Inbox,
        Self::Playlists,
        Self::PublicPlaylists,
        Self::Live,
    ];

    /// The visible destination name.
    #[must_use]
    pub(crate) fn label(self) -> &'static str {
        sidebar::label(SidebarDestination::for_music(self))
    }
}

/// Navigation target stored in a frame's history.
///
/// Entries are typed so frame history can distinguish entity detail,
/// workspace source, queue, and search destinations without parsing strings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum FrameNavigationEntry {
    /// A Music destination, the root of a sidebar-started location (ADR
    /// 0084 Decisions 1 and 2, ADR 0089 Decision 1).
    Destination(MusicDestination),
    /// A saved search, a page under the Search destination (ADR 0084
    /// Decision 3, packet 012). The entry holds the query, so the page of
    /// a deleted saved search can still name it.
    SavedSearch { id: SavedSearchId, query: String },
    /// Playlist detail by playlist id.
    PlaylistDetail(i64),
    /// A public playlist of the Index, by its feed GUID (ADR 0089 packet
    /// 009). The page opens over the Public playlists list.
    PublicPlaylist(String),
    /// A release, keyed by its identity, whatever its origin (ADR 0084
    /// Decision 4). The origin selects only the data source of the page,
    /// held outside this entry.
    Release(ReleaseKey),
    /// A track, keyed by its identity, whatever its origin (ADR 0084
    /// Decision 4). The origin selects only the data source of the page,
    /// held outside this entry.
    Track(TrackKey),
    /// The name level of the artist page, by its name key (ADR 0084
    /// Decision 7, packet 017). The key decides the equality, so two
    /// labels of one key are one page.
    ArtistName(ArtistNameKey),
    /// Publisher page by publisher feed GUID (ADR 0077 Decision 1). This
    /// entry never keys on name text or on `publisher_text`.
    PublisherDetail(String),
    /// The page of one Library singles group, by its group key (ADR 0084
    /// Decision 6). The key holds no label.
    SinglesGroup(SinglesGroupKey),
    /// The page of one window group of New releases (ADR 0086 Decision 4).
    /// The key holds the limits of the window when the page opened.
    WindowGroup(WindowGroupKey),
    /// Search results by submitted query.
    Search(String),
    /// Application settings.
    Settings,
    /// Queue and Now Playing frame root.
    QueueNowPlaying,
}

impl FrameNavigationEntry {
    /// Returns whether this entry opens a page in the Music detail column
    /// (ADR 0084 Decisions 1 and 2). A list root (a destination, a search)
    /// fills the list column and opens no page.
    #[must_use]
    pub(crate) const fn opens_detail_page(&self) -> bool {
        !matches!(
            self,
            Self::Destination(_) | Self::Search(_) | Self::Settings
        )
    }

    /// The title of the page type before the page name is available.
    #[must_use]
    pub(crate) fn page_type_title(&self) -> &'static str {
        match self {
            Self::Destination(_) | Self::Settings => "",
            Self::SavedSearch { .. } => {
                crate::view_models::search_results::SavedSearch::frame_title()
            }
            Self::ArtistName(_) => {
                crate::view_models::name_level_page::NameLevelPageVm::frame_title()
            }
            Self::QueueNowPlaying => super::WorkspaceFrameKind::QueueNowPlaying.default_title(),
            Self::Search(_) => localization::label("shell-page-search-results"),
            Self::PlaylistDetail(_) | Self::PublicPlaylist(_) => {
                localization::label("shell-page-playlist")
            }
            Self::Track(_) => localization::label("shell-page-track"),
            Self::Release(_) => localization::label("shell-page-release"),
            Self::PublisherDetail(_) => localization::label("shell-page-feed"),
            Self::SinglesGroup(_) | Self::WindowGroup(_) => {
                localization::label("shell-page-singles")
            }
        }
    }

    /// Returns the default visible label for this navigation entry.
    #[must_use]
    pub(crate) fn display_label(&self) -> String {
        match self {
            Self::Destination(destination) => destination.label().to_string(),
            Self::SavedSearch { query, .. } => saved_search_label(query),
            Self::PlaylistDetail(id) => localization::message(
                "shell-navigation-playlist-id",
                &[("id", id.to_string().into())],
            ),
            Self::PublicPlaylist(_)
            | Self::Release(_)
            | Self::Track(_)
            | Self::SinglesGroup(_)
            | Self::QueueNowPlaying => self.page_type_title().to_owned(),
            // ADR 0084 packet 017 decision D5: the mark of the Artists
            // name row tells a name level page from a feed page.
            Self::ArtistName(key) => localization::message(
                "shell-navigation-artist-by-name",
                &[("artist", key.label.as_str().into())],
            ),
            // The publisher page view model gives the real title. This
            // fallback shows only when no caller supplies that title.
            Self::PublisherDetail(publisher_feed_guid) => publisher_feed_guid.clone(),
            // The Library gives the title with the count. This fallback
            // shows the tile title of the key.
            Self::WindowGroup(key) => key.artist.clone(),
            Self::Search(query) => {
                if query.trim().is_empty() {
                    MusicDestination::Search.label().to_owned()
                } else {
                    localization::message(
                        "shell-navigation-search-query",
                        &[("query", query.as_str().into())],
                    )
                }
            }
            Self::Settings => sidebar::label(SidebarDestination::Settings).to_owned(),
        }
    }
}

/// Where a page change puts its page (ADR 0084 Decision 9).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NavigationPathStart {
    /// A sidebar click: a new path starts at the destination.
    NewPath,
    /// A row or a link: the page goes into the current path.
    CurrentPath,
    /// A row of the list column: the page goes directly under the
    /// destination of the current path, in place of the open pages. The
    /// list shows the children of its destination, so its row is a new
    /// location, not a step deeper (ADR 0084 Decision 9, operator check
    /// of 2026-10-18).
    ListRow,
}

/// The identity of one release, whatever its origin (ADR 0084 Decision 4).
///
/// A release opened from the Library and the same release opened from the
/// Index build this same key, so they push the same navigation entry.
///
/// ADR 0084 Decision 10: `Ord` lets this key sit in the `BTreeSet` of a
/// [`crate::view_models::list_selection::ListSelection`].
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) enum ReleaseKey {
    /// The feed GUID. Each release with a feed GUID uses it, whatever its
    /// origin.
    FeedGuid(String),
    /// A Library feed with no feed GUID. No Index release can match it.
    LibraryFeed(i64),
}

impl ReleaseKey {
    /// The release key of an Index row, keyed by its feed GUID.
    #[must_use]
    pub(crate) fn from_index_feed_guid(feed_guid: impl Into<String>) -> Self {
        Self::FeedGuid(feed_guid.into())
    }
}

/// The data source that fills an open release page (ADR 0084 Decision 4).
///
/// The origin of a release selects this source, never its route or its
/// layout. The top app looks this up once and keeps it; the render path
/// reads the stored value and makes no lookup of its own.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ReleasePageSource {
    /// The release is a Library feed.
    Library {
        /// The Library feed id.
        feed_id: i64,
    },
    /// The release is known to the Index only.
    Index {
        /// The feed GUID.
        feed_guid: String,
    },
}

/// Resolves the data source of a release (ADR 0084 Decision 4).
///
/// `library_feed_id` is the Library feed id a caller already looked up for
/// a [`ReleaseKey::FeedGuid`] key, through `db::find_feed_id_by_guid`. A
/// [`ReleaseKey::LibraryFeed`] key needs no lookup: it names its feed id
/// directly, so the Library source always carries it. A [`ReleaseKey::FeedGuid`]
/// key resolves to the Library source when the lookup finds a feed, else to
/// the Index source.
#[must_use]
pub(crate) fn resolve_release_page_source(
    key: ReleaseKey,
    library_feed_id: Option<i64>,
) -> ReleasePageSource {
    match key {
        ReleaseKey::LibraryFeed(feed_id) => ReleasePageSource::Library { feed_id },
        ReleaseKey::FeedGuid(feed_guid) => match library_feed_id {
            Some(feed_id) => ReleasePageSource::Library { feed_id },
            None => ReleasePageSource::Index { feed_guid },
        },
    }
}

/// Returns whether a completed download of the release `downloaded_guid`
/// changes the open page (ADR 0084 Decision 4).
///
/// Only the open release page of that feed GUID changes its data source in
/// place. A download that completes after the operator opened another page
/// changes no page.
#[must_use]
pub(crate) fn release_download_updates_open_page(
    current: Option<&FrameNavigationEntry>,
    downloaded_guid: Option<&str>,
) -> bool {
    match (current, downloaded_guid) {
        (Some(FrameNavigationEntry::Release(ReleaseKey::FeedGuid(open_guid))), Some(guid)) => {
            open_guid == guid
        }
        _ => false,
    }
}

/// The identity of one track, whatever its origin (ADR 0084 Decision 4).
///
/// A track opened from the Library and the same track opened from the
/// Index build this same key, so they push the same navigation entry.
///
/// ADR 0084 Decision 10: `Ord` lets this key sit in the `BTreeSet` of a
/// [`crate::view_models::list_selection::ListSelection`].
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) struct TrackKey {
    /// The release of the track. `None` only for an Index result with no
    /// feed GUID.
    pub(crate) release: Option<ReleaseKey>,
    /// The RSS item GUID.
    pub(crate) item_guid: String,
}

impl TrackKey {
    /// The track key of an Index track target (ADR 0084 Decision 4). A
    /// target with a feed GUID carries that release, whatever its origin.
    /// A target with no feed GUID carries no release, so it always
    /// resolves to the Index.
    #[must_use]
    pub(crate) fn from_index_track_target(
        feed_guid: Option<&str>,
        item_guid: impl Into<String>,
    ) -> Self {
        Self {
            release: feed_guid.map(ReleaseKey::from_index_feed_guid),
            item_guid: item_guid.into(),
        }
    }

    /// The feed GUID of an Index track key, or `None` when the key has no
    /// feed GUID (packet 028 D1). Read the parts of a key here, and do not
    /// split [`Self::index_target`]: an item GUID can have a colon.
    #[must_use]
    pub(crate) fn index_feed_guid(&self) -> Option<&str> {
        match &self.release {
            Some(ReleaseKey::FeedGuid(feed_guid)) => Some(feed_guid),
            Some(ReleaseKey::LibraryFeed(_)) | None => None,
        }
    }

    /// The Index activation target of this key: the feed GUID, when the
    /// key has one, and the item GUID (ADR 0084 task 030, decision D10).
    #[must_use]
    pub(crate) fn index_target(&self) -> IndexTrackTarget {
        IndexTrackTarget {
            feed_guid: self.index_feed_guid().map(str::to_owned),
            item_guid: self.item_guid.clone(),
        }
    }
}

/// The Index activation target of a track (ADR 0084 task 030, decision
/// D10). It keeps the feed GUID and the item GUID apart, so two keys never
/// give the same target. Maps and checks key on this type, never on a text.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct IndexTrackTarget {
    feed_guid: Option<String>,
    item_guid: String,
}

impl std::fmt::Display for IndexTrackTarget {
    /// The text of the target for a person, for example the "ID" row of
    /// the inspector: `<feed_guid>:<item_guid>`, or the item GUID alone.
    /// Do not use this text as a key.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.feed_guid {
            Some(feed_guid) => write!(f, "{feed_guid}:{}", self.item_guid),
            None => f.write_str(&self.item_guid),
        }
    }
}

/// The text of the toolbar search field after a restore of `entry` (ADR
/// 0084 task 030, decision D5). A search entry gives its query. Each other
/// entry gives `None`, and the field keeps its text.
#[must_use]
pub(crate) fn restored_toolbar_search_text(entry: &FrameNavigationEntry) -> Option<&str> {
    match entry {
        FrameNavigationEntry::Search(query) => Some(query.as_str()),
        _ => None,
    }
}

/// The toolbar search text that a restore records for the next render
/// (ADR 0084 task 030, decision D5). A restore has no `Window`, so the
/// render writes the text into the field.
#[derive(Debug, Default)]
pub(crate) struct PendingToolbarSearchText(Option<String>);

impl PendingToolbarSearchText {
    /// Records the toolbar text of the restored entry `entry`. An entry
    /// with no toolbar text changes nothing.
    pub(crate) fn record(&mut self, entry: &FrameNavigationEntry) {
        if let Some(text) = restored_toolbar_search_text(entry) {
            self.0 = Some(text.to_owned());
        }
    }

    /// The recorded text. A second call gives `None`.
    pub(crate) fn take(&mut self) -> Option<String> {
        self.0.take()
    }
}

/// The data source that fills an open track page (ADR 0084 Decision 4).
///
/// The origin of a track selects this source, never its route or its
/// layout. The top app looks this up once and keeps it; the render path
/// reads the stored value and makes no lookup of its own.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum TrackPageSource {
    /// The track is a Library track.
    Library {
        /// The Library track id.
        track_id: i64,
    },
    /// The track is known to the Index only.
    Index {
        /// The Index activation target.
        target: IndexTrackTarget,
    },
}

/// Resolves the data source of a track (ADR 0084 Decision 4).
///
/// `library_track_id` is the Library track id a caller already looked up
/// for a key with a release, through the two read queries of Required
/// Change 3. A key with no release needs no lookup: it always resolves to
/// the Index, because the Library has no track with an unknown release.
#[must_use]
pub(crate) fn resolve_track_page_source(
    key: &TrackKey,
    library_track_id: Option<i64>,
) -> TrackPageSource {
    if key.release.is_none() {
        return TrackPageSource::Index {
            target: key.index_target(),
        };
    }
    match library_track_id {
        Some(track_id) => TrackPageSource::Library { track_id },
        None => TrackPageSource::Index {
            target: key.index_target(),
        },
    }
}

/// Returns whether a completed single-track download changes the open page
/// (ADR 0084 Decision 4).
///
/// Only the open track page of that exact track changes its data source in
/// place. A download that completes after the operator opened another page
/// changes no page.
#[must_use]
pub(crate) fn track_download_updates_open_page(
    current: Option<&FrameNavigationEntry>,
    downloaded_key: Option<&TrackKey>,
) -> bool {
    match (current, downloaded_key) {
        (Some(FrameNavigationEntry::Track(open_key)), Some(key)) => open_key == key,
        _ => false,
    }
}

/// Returns whether a completed album download changes the open track page
/// (ADR 0084 Decision 4).
///
/// "Download album" on a track page downloads every track of the release,
/// not the one open track by its own identity. Only the open track page of
/// that release changes its data source in place.
#[must_use]
pub(crate) fn track_release_download_updates_open_page(
    current: Option<&FrameNavigationEntry>,
    downloaded_guid: Option<&str>,
) -> bool {
    match (current, downloaded_guid) {
        (Some(FrameNavigationEntry::Track(key)), Some(guid)) => {
            matches!(&key.release, Some(ReleaseKey::FeedGuid(open_guid)) if open_guid == guid)
        }
        _ => false,
    }
}

/// One location of a frame: the destination, then the pages inside it, and
/// the current page last (ADR 0084 Decision 9).
///
/// A location holds each page one time at most. The page shows the
/// location, never the history.
#[derive(Clone, Debug, Eq, PartialEq)]
struct FrameLocation {
    ancestors: Vec<FrameNavigationEntry>,
    page: FrameNavigationEntry,
    /// The memory of this history entry. It is not part of the equality
    /// of two locations.
    memory: NotCompared<LocationMemory>,
}

/// The identity of one history entry of the navigation stack (ADR 0084
/// Decision 9, amended on 2026-10-21). Two history entries with the same
/// path have different ids.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct NavigationLocationId(u64);

impl NavigationLocationId {
    fn next() -> Self {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        Self(NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
    }
}

/// The memory of one history entry: its id, search submit flag, and detail scroll offset.
/// The offset is in whole pixels from the top.
#[derive(Clone, Copy, Debug)]
struct LocationMemory {
    id: NavigationLocationId,
    detail_scroll: u32,
    /// Enter or a result click keeps this search page (ADR 0116 Decision 24).
    search_submitted: bool,
}

impl LocationMemory {
    fn fresh() -> Self {
        Self {
            id: NavigationLocationId::next(),
            detail_scroll: 0,
            search_submitted: false,
        }
    }
}

/// A value that the equality of its owner ignores. The history compares
/// locations by their path, never by their memory.
#[derive(Clone, Copy, Debug)]
struct NotCompared<T>(T);

impl<T> PartialEq for NotCompared<T> {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl<T> Eq for NotCompared<T> {}

/// How the current history entry became current (ADR 0084 Decision 9,
/// amended on 2026-10-21).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum NavigationArrival {
    /// A new open: a row, a link, the sidebar or a search. The page shows
    /// at the top.
    Open,
    /// Back or Forward. The page shows at the stored scroll position.
    History,
}

/// The scroll position at which the detail column shows the current
/// history entry.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct DetailScrollTarget {
    /// The history entry.
    pub(crate) location: NavigationLocationId,
    /// The offset from the top, in whole pixels. A new open gives 0.
    pub(crate) offset: u32,
}

impl FrameLocation {
    fn new(page: FrameNavigationEntry) -> Self {
        Self {
            ancestors: Vec::new(),
            page,
            memory: NotCompared(LocationMemory::fresh()),
        }
    }

    fn entries(&self) -> impl Iterator<Item = &FrameNavigationEntry> {
        self.ancestors.iter().chain(std::iter::once(&self.page))
    }

    /// Gives each entry of this location of the saved search `id` the text
    /// `query`.
    fn rename_saved_search(&mut self, id: SavedSearchId, query: &str) {
        for entry in self
            .ancestors
            .iter_mut()
            .chain(std::iter::once(&mut self.page))
        {
            rename_saved_search_entry(entry, id, query);
        }
    }

    /// The root of this location: its destination or its search.
    fn root(&self) -> &FrameNavigationEntry {
        self.ancestors.first().unwrap_or(&self.page)
    }

    /// Returns this location with `entry` as its page. When the path holds
    /// `entry`, the path stops at it. Otherwise `entry` goes after the page.
    fn with_page(&self, entry: FrameNavigationEntry) -> Self {
        if let Some(index) = self.ancestors.iter().position(|item| *item == entry) {
            let mut ancestors = self.ancestors.clone();
            ancestors.truncate(index);
            return Self {
                ancestors,
                page: entry,
                memory: NotCompared(LocationMemory::fresh()),
            };
        }
        let mut ancestors = self.ancestors.clone();
        ancestors.push(self.page.clone());
        Self {
            ancestors,
            page: entry,
            memory: NotCompared(LocationMemory::fresh()),
        }
    }
}

/// Per-frame back/forward navigation history (ADR 0084 Decision 9).
///
/// The history holds locations. Back and Forward move through the history.
/// A location holds each page one time, so a page never repeats in its path.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct FrameNavigationState {
    back_stack: Vec<FrameLocation>,
    current: FrameLocation,
    forward_stack: Vec<FrameLocation>,
    /// How the current entry became current. It is not part of the
    /// equality of two histories.
    arrival: NotCompared<NavigationArrival>,
    /// The page that Back left open over the current list root (R-NAV-2
    /// item 2). A new path, a row or a destination change clears it. It is
    /// not part of the equality of two histories.
    marked: NotCompared<Option<FrameNavigationEntry>>,
}

/// Gives `entry` the text `query`, when `entry` is the saved search `id`.
fn rename_saved_search_entry(entry: &mut FrameNavigationEntry, id: SavedSearchId, query: &str) {
    if let FrameNavigationEntry::SavedSearch {
        id: entry_id,
        query: entry_query,
    } = entry
    {
        if *entry_id == id {
            query.clone_into(entry_query);
        }
    }
}

/// The page that Back leaves marked: the first page under the root of the
/// location that Back left, when both locations share one root (R-NAV-2
/// item 2). Otherwise nothing is marked.
fn marked_after_back(
    left: &FrameLocation,
    restored: &FrameLocation,
) -> Option<FrameNavigationEntry> {
    if left.root() != restored.root() {
        return None;
    }
    left.entries().nth(1).cloned()
}

impl FrameNavigationState {
    /// Creates navigation history at an initial entry.
    #[must_use]
    pub(crate) fn new(current: FrameNavigationEntry) -> Self {
        Self {
            back_stack: Vec::new(),
            current: FrameLocation::new(current),
            forward_stack: Vec::new(),
            arrival: NotCompared(NavigationArrival::Open),
            marked: NotCompared(None),
        }
    }

    /// The scroll position at which the detail column shows the current
    /// entry (ADR 0084 Decision 9, amended on 2026-10-21). Back and Forward
    /// give the stored offset of the entry. A new open gives the top.
    #[must_use]
    pub(crate) fn detail_scroll_target(&self) -> DetailScrollTarget {
        let memory = self.current.memory.0;
        DetailScrollTarget {
            location: memory.id,
            offset: match self.arrival.0 {
                NavigationArrival::Open => 0,
                NavigationArrival::History => memory.detail_scroll,
            },
        }
    }

    /// Stores the detail column offset `offset` for the history entry
    /// `location`. An entry that is not in the history any more keeps
    /// nothing.
    pub(crate) fn record_detail_scroll(&mut self, location: NavigationLocationId, offset: u32) {
        if let Some(entry) = std::iter::once(&mut self.current)
            .chain(self.back_stack.iter_mut())
            .chain(self.forward_stack.iter_mut())
            .find(|entry| entry.memory.0.id == location)
        {
            entry.memory.0.detail_scroll = offset;
        }
    }

    /// Returns the current page.
    #[must_use]
    pub(crate) const fn current(&self) -> &FrameNavigationEntry {
        &self.current.page
    }

    /// Returns the search query of the current location, when the location
    /// starts from a search.
    ///
    /// Search-result drill-down pages stay in the search location, so the
    /// owning app can keep the inspector VM alive while pages navigate
    /// below a submitted query.
    #[must_use]
    pub(crate) fn active_search_query(&self) -> Option<&str> {
        self.current.entries().find_map(|entry| match entry {
            FrameNavigationEntry::Search(query) => Some(query.as_str()),
            _ => None,
        })
    }

    /// Returns the saved search of the current location, when the path
    /// holds a saved-search page (ADR 0084 Decision 3, packet 012). A page
    /// that opens from the saved search keeps it.
    #[must_use]
    pub(crate) fn active_saved_search(&self) -> Option<SavedSearchId> {
        self.current.entries().find_map(|entry| match entry {
            FrameNavigationEntry::SavedSearch { id, .. } => Some(*id),
            _ => None,
        })
    }

    /// Returns the feed GUID of the public playlist page of the current
    /// location, when the path holds one (ADR 0089 packet 009).
    #[must_use]
    pub(crate) fn active_public_playlist(&self) -> Option<String> {
        self.current.entries().find_map(|entry| match entry {
            FrameNavigationEntry::PublicPlaylist(feed_guid) => Some(feed_guid.clone()),
            _ => None,
        })
    }

    /// Returns the current location path, from its destination through the
    /// current page. Only the tests read the whole path, so the app keeps no
    /// production caller of it.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn path_entries(&self) -> Vec<FrameNavigationEntry> {
        self.current.entries().cloned().collect()
    }

    /// Returns the root entry of the current location (ADR 0084 Decision 2):
    /// the destination or the search that the current path started from.
    /// A sidebar click or a search replaces this; a row or a link never
    /// does.
    #[must_use]
    pub(crate) fn root(&self) -> &FrameNavigationEntry {
        self.current.ancestors.first().unwrap_or(&self.current.page)
    }

    /// Returns the page that Back left open over the current list root
    /// (R-NAV-2 item 2). `None` after a new path, a row click or a
    /// destination change.
    #[must_use]
    pub(crate) fn marked_entry(&self) -> Option<&FrameNavigationEntry> {
        self.marked.0.as_ref()
    }

    /// Returns whether a back move is available. A page with no earlier
    /// entry still goes back to the list that holds it (R-NAV-2 item 3).
    #[must_use]
    pub(crate) fn can_go_back(&self) -> bool {
        !self.back_stack.is_empty() || !self.current.ancestors.is_empty()
    }

    /// Returns whether a forward-history entry is available.
    #[must_use]
    pub(crate) fn can_go_forward(&self) -> bool {
        !self.forward_stack.is_empty()
    }

    fn move_to(&mut self, location: FrameLocation) {
        if self.current == location {
            return;
        }
        let previous = std::mem::replace(&mut self.current, location);
        self.back_stack.push(previous);
        self.forward_stack.clear();
        self.arrival.0 = NavigationArrival::Open;
        self.marked.0 = None;
    }

    /// Opens a page in the current location and clears forward history.
    ///
    /// When the location path holds `entry`, the path stops at that page.
    /// Otherwise the page goes after the current page. Each change is one
    /// history entry.
    pub(crate) fn push(&mut self, entry: FrameNavigationEntry) {
        if self.current.page == entry {
            return;
        }
        self.keep_search_page();
        let location = self.current.with_page(entry);
        self.move_to(location);
    }

    /// Opens `entry` directly under the destination of the current
    /// location (ADR 0084 Decision 9). A list column row uses it, so a
    /// second row replaces the first row's page in the path. The move goes
    /// into the history, so Back returns to the first row's page.
    pub(crate) fn open_list_row(&mut self, entry: FrameNavigationEntry) {
        self.keep_search_page();
        let destination = self
            .current
            .ancestors
            .first()
            .unwrap_or(&self.current.page)
            .clone();
        let location = if destination == entry {
            FrameLocation::new(entry)
        } else {
            FrameLocation::new(destination).with_page(entry)
        };
        self.move_to(location);
    }

    /// Starts a new location path at `destination`, with `page` inside it
    /// when given. A sidebar click and a search start a new path.
    pub(crate) fn start_path(
        &mut self,
        destination: FrameNavigationEntry,
        page: Option<FrameNavigationEntry>,
    ) {
        let root = FrameLocation::new(destination);
        let location = match page {
            Some(page) => root.with_page(page),
            None => root,
        };
        self.move_to(location);
    }

    #[cfg(test)]
    /// Creates navigation history at an initial location path:
    /// `destination` then `page`, with no back or forward history (ADR
    /// 0084 Decision 3: Music opens on Search, then Releases).
    #[must_use]
    pub(crate) fn new_with_page(
        destination: FrameNavigationEntry,
        page: FrameNavigationEntry,
    ) -> Self {
        Self {
            back_stack: Vec::new(),
            current: FrameLocation::new(destination).with_page(page),
            forward_stack: Vec::new(),
            arrival: NotCompared(NavigationArrival::Open),
            marked: NotCompared(None),
        }
    }

    /// Replaces current navigation and clears history.
    pub(crate) fn reset(&mut self, entry: FrameNavigationEntry) {
        self.back_stack.clear();
        self.current = FrameLocation::new(entry);
        self.forward_stack.clear();
        self.arrival.0 = NavigationArrival::Open;
        self.marked.0 = None;
    }

    /// Replaces only the current page.
    ///
    /// Back history stays intact so transient destinations such as updated
    /// search queries do not erase the path back to the previous content.
    ///
    /// Review of 2026-10-21: the replaced location is a different page, so
    /// it gets a fresh memory. Otherwise a later Back or Forward to this
    /// entry would show the new page at the old page's scroll offset.
    pub(crate) fn replace_current(&mut self, entry: FrameNavigationEntry) {
        if self.current.page == entry {
            return;
        }
        if let Some(index) = self
            .current
            .ancestors
            .iter()
            .position(|item| *item == entry)
        {
            self.current.ancestors.truncate(index);
        }
        self.current.page = entry;
        self.current.memory = NotCompared(LocationMemory::fresh());
        self.forward_stack.clear();
        self.arrival.0 = NavigationArrival::Open;
        self.marked.0 = None;
    }

    /// Gives each history entry of the saved search `id` the text `query`.
    /// The back stack, the current location and the forward stack change.
    /// Each entry keeps its place and its memory, so Back and Forward still
    /// reach the saved search. A saved search keys on its id, so its rows
    /// resolve after its text changes (ADR 0087 Decision 6).
    pub(crate) fn rename_saved_search_entries(&mut self, id: SavedSearchId, query: &str) {
        for location in self
            .back_stack
            .iter_mut()
            .chain(std::iter::once(&mut self.current))
            .chain(self.forward_stack.iter_mut())
        {
            location.rename_saved_search(id, query);
        }
        if let Some(entry) = self.marked.0.as_mut() {
            rename_saved_search_entry(entry, id, query);
        }
    }

    /// Keeps the current search when the curator opens a result (ADR 0116 Decision 24).
    fn keep_search_page(&mut self) {
        if matches!(self.current.page, FrameNavigationEntry::Search(_)) {
            self.current.memory.0.search_submitted = true;
        }
    }

    /// Updates a live search or keeps a submitted search (ADR 0116 Decision 24).
    /// A different query after a submitted search starts a new history entry.
    pub(crate) fn replace_active_search_or_push(
        &mut self,
        entry: FrameNavigationEntry,
        submitted: bool,
    ) {
        debug_assert!(
            matches!(entry, FrameNavigationEntry::Search(_)),
            "replace_active_search_or_push only accepts search entries"
        );

        if self.current.page == entry {
            self.current.memory.0.search_submitted |= submitted;
            return;
        }
        if matches!(self.current.page, FrameNavigationEntry::Search(_))
            && !self.current.memory.0.search_submitted
        {
            self.replace_current(entry);
        } else {
            self.start_path(entry, None);
        }
        self.current.memory.0.search_submitted = submitted;
    }

    /// Moves back one history entry and returns the page of that location.
    ///
    /// With no earlier entry, a page of a path goes back to the list that
    /// holds it (R-NAV-2 item 3): the path starts at its root, after a
    /// shared link.
    ///
    /// # Errors
    ///
    /// Returns [`WorkspaceModelError::CannotNavigateBack`] when there is no
    /// back move: no earlier entry and no page over a root.
    pub(crate) fn go_back(&mut self) -> Result<&FrameNavigationEntry, WorkspaceModelError> {
        let previous = match self.back_stack.pop() {
            Some(previous) => previous,
            None if !self.current.ancestors.is_empty() => {
                FrameLocation::new(self.current.root().clone())
            }
            None => return Err(WorkspaceModelError::CannotNavigateBack),
        };
        let left = std::mem::replace(&mut self.current, previous);
        self.marked.0 = marked_after_back(&left, &self.current);
        self.forward_stack.push(left);
        self.arrival.0 = NavigationArrival::History;
        Ok(&self.current.page)
    }

    /// Moves forward one history entry and returns the page of that location.
    ///
    /// # Errors
    ///
    /// Returns [`WorkspaceModelError::CannotNavigateForward`] when there is no
    /// forward-history entry.
    pub(crate) fn go_forward(&mut self) -> Result<&FrameNavigationEntry, WorkspaceModelError> {
        let next = self
            .forward_stack
            .pop()
            .ok_or(WorkspaceModelError::CannotNavigateForward)?;
        let current = std::mem::replace(&mut self.current, next);
        self.back_stack.push(current);
        self.arrival.0 = NavigationArrival::History;
        self.marked.0 = None;
        Ok(&self.current.page)
    }
}
