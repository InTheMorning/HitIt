//! The Public playlists of the Index (ADR 0089 Decision 1, Decision 5 and
//! packet 009; musicindex ADR 0040 for the mosaic of a playlist with no
//! image).
//!
//! This module gives the rows of the Public playlists list, the item page
//! of one playlist, and the load state of that page. A playlist is a musicL
//! feed. Its entries are the `remote_items` of the feed, in `position`
//! sequence. The module has no renderer type, and it reads no data beyond
//! the response it is given. `MusicIndex` responses are untrusted input.

#![warn(clippy::pedantic)]

use crate::api::{Feed, RemoteItem};
use crate::localization::{label, message};
use crate::view_models::artist_identity::UNKNOWN_ARTIST_TEXT;
use crate::view_models::collection_art::{CollectionArtVm, CollectionKind};
use crate::view_models::index_name_list::{
    name_sort_key, IndexListStatusRowVm, IndexNameList, IndexNameListPage,
};
use crate::view_models::library::{DestinationListRowTarget, DestinationListRowVm};
use crate::view_models::list_page::{in_shown_order, ListPageKey, ListPageState, SectionHeadingVm};
use crate::view_models::list_selection::RowSelectionVm;
use crate::view_models::playlist_curators::{
    claim_author, PlaylistCuratorFacts, PlaylistCuratorOrder, PlaylistCurators,
    PlaylistGroupHeadingVm, PlaylistPublishersState, PublicPlaylistCuratorVm,
};
use crate::view_models::release_page::{public_playlist_copy_menu_vm, TrackRowMenuVm};
use crate::view_models::workspace::{FrameNavigationEntry, ReleaseKey, TrackKey};

pub(crate) fn copy_dialog_title() -> &'static str {
    label("playlist-copy-title")
}

pub(crate) fn copy_confirm_label() -> &'static str {
    label("playlist-copy-confirm")
}

pub(crate) fn copy_cancel_label() -> &'static str {
    label("playlist-copy-cancel")
}

/// The placeholder of the name field of the copy dialog.
pub(crate) fn copy_name_placeholder() -> &'static str {
    label("playlist-copy-name-placeholder")
}

/// The text of a row and its page while the copy runs.
pub(crate) fn copying_text() -> &'static str {
    label("playlist-copy-in-progress")
}

/// One item of the Public playlists list (ADR 0089 packet 009). A row
/// opens its playlist page. A status row is the loading row, the error row
/// or "Load more".
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PublicPlaylistListItemVm {
    /// A playlist row.
    Row(PublicPlaylistRowVm),
    /// A curator feed row (musicindex ADR 0119 R-CURATOR-7).
    Curator(PublicPlaylistCuratorVm),
    /// The heading of the other playlists (musicindex ADR 0119 R-CURATOR-7).
    Heading(PlaylistGroupHeadingVm),
    /// The loading row, the error row or "Load more".
    Status(IndexListStatusRowVm),
}

/// A playlist row with its "More actions" menu. `menu` is `None` while a
/// copy runs, because the menu cannot act then (ADR 0089 Decision 7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PublicPlaylistRowVm {
    pub(crate) row: DestinationListRowVm,
    pub(crate) menu: Option<TrackRowMenuVm>,
}

impl PublicPlaylistListItemVm {
    /// The items of `rows`, with `status` before or after them (ADR 0084
    /// packet 016 decision D8).
    #[must_use]
    pub(crate) fn of(rows: Vec<Self>, status: Option<IndexListStatusRowVm>) -> Vec<Self> {
        let (leading, trailing) = match status {
            Some(row) if row.at_list_start() => (Some(row), None),
            other => (None, other),
        };
        leading
            .map(Self::Status)
            .into_iter()
            .chain(rows)
            .chain(trailing.map(Self::Status))
            .collect()
    }

    /// The element id of the item.
    #[must_use]
    pub(crate) fn element_id(&self) -> &str {
        match self {
            Self::Row(row) => &row.row.element_id,
            Self::Curator(curator) => &curator.row.element_id,
            Self::Heading(heading) => &heading.element_id,
            Self::Status(row) => row.element_id(),
        }
    }
}

/// The rows of the Public playlists list, one for each feed that has a
/// GUID. A feed with no GUID cannot open its page, so it has no row. The
/// list builds each row in [`public_playlist_list_items`].
#[cfg(test)]
#[must_use]
pub(crate) fn public_playlist_rows(feeds: &[Feed]) -> Vec<DestinationListRowVm> {
    feeds.iter().filter_map(public_playlist_row).collect()
}

/// The report of a copy with no readable track (walk of 2026-11-06).
pub(crate) fn public_playlist_no_readable_tracks() -> &'static str {
    label("playlist-copy-no-readable-tracks")
}

fn public_playlist_title(feed: &Feed) -> &str {
    non_empty(feed.title.as_deref()).unwrap_or_else(|| label("playlist-public-untitled"))
}

fn public_playlist_row(feed: &Feed) -> Option<DestinationListRowVm> {
    let feed_guid = non_empty(feed.feed_guid.as_deref())?;
    let title = public_playlist_title(feed);
    // The Index gives the placeholder "Unknown Artist" for a playlist with no
    // named curator. A placeholder is not a name, so the row shows no name.
    let secondary_text = non_empty(feed.release_artist.as_deref())
        .filter(|name| name_sort_key(name) != name_sort_key(UNKNOWN_ARTIST_TEXT))
        .unwrap_or_default()
        .to_owned();
    let art = CollectionArtVm::resolve(
        non_empty(feed.image_url.as_deref()),
        Vec::<&str>::new(),
        CollectionKind::Playlist,
    );
    Some(DestinationListRowVm {
        element_id: format!("music-public-playlist-{feed_guid}"),
        label: title.to_owned(),
        secondary_text,
        a11y_label: message("playlist-public-row-accessible", &[("title", title.into())]),
        thumbnail_href: None,
        art: Some(art),
        open: DestinationListRowTarget::PublicPlaylist(feed_guid.to_owned()),
        selection: RowSelectionVm::none(),
        release_kind: None,
        duration_label: None,
        role_from_release: false,
        feed_roles: Vec::new(),
        menu: None,
        download_state: None,
        marked: false,
    })
}

/// The items of the Public playlists list: the loaded rows, with the
/// status row of the page (ADR 0084 packet 016 decision D8). The mark
/// follows `marked`.
///
/// `copying` is the playlist whose copy runs. Its row shows the busy text,
/// and no row has a menu while a copy runs.
///
/// `curators` is present only with `playlist_links`. The curator rows precede
/// the other playlists (musicindex ADR 0119 R-CURATOR-7, ADR 0116 Decision 26).
#[must_use]
pub(crate) fn public_playlist_list_items(
    page: &IndexNameListPage<Feed>,
    marked: Option<&FrameNavigationEntry>,
    copying: Option<&str>,
    curators: Option<&PlaylistCurators>,
    order: PlaylistCuratorOrder,
) -> Vec<PublicPlaylistListItemVm> {
    if let Some(status) = curators.and_then(|curators| curator_route_status(&curators.state)) {
        return vec![PublicPlaylistListItemVm::Status(status)];
    }
    let feeds = page.rows();
    let row_item = |feed: &Feed, unverified: bool| {
        let row = public_playlist_row(feed)?.with_marked(marked);
        let feed_guid = match &row.open {
            DestinationListRowTarget::PublicPlaylist(guid) => guid.clone(),
            _ => String::new(),
        };
        let busy = copying == Some(feed_guid.as_str());
        let menu = public_playlist_copy_menu(&feed_guid, &row.label, copying.is_some());
        let secondary_text = if busy {
            copying_text().to_owned()
        } else if unverified {
            claim_author(&row.secondary_text)
        } else {
            row.secondary_text.clone()
        };
        let a11y_label = if unverified && !busy {
            message(
                "playlist-public-claim-accessible",
                &[("title", row.label.as_str().into())],
            )
        } else {
            row.a11y_label.clone()
        };
        Some(PublicPlaylistListItemVm::Row(PublicPlaylistRowVm {
            row: DestinationListRowVm {
                secondary_text,
                a11y_label,
                ..row
            },
            menu,
        }))
    };
    let items = match curators {
        None => feeds
            .iter()
            .filter_map(|feed| row_item(feed, false))
            .collect(),
        Some(curators) => {
            let mut items: Vec<_> = curators
                .rows(order, feeds)
                .into_iter()
                .map(|mut curator| {
                    curator.row = curator.row.with_marked(marked);
                    PublicPlaylistListItemVm::Curator(curator)
                })
                .collect();
            let other: Vec<_> = feeds
                .iter()
                .filter(|feed| feed.confirmed_publisher.is_none())
                .filter_map(|feed| row_item(feed, feed.unconfirmed_publisher.is_some()))
                .collect();
            if !other.is_empty() || page.has_more() {
                items.push(PublicPlaylistListItemVm::Heading(PlaylistGroupHeadingVm {
                    element_id: "music-public-playlist-group-other".to_owned(),
                    title: label("playlist-curator-other-heading"),
                }));
            }
            items.extend(other);
            items
        }
    };
    let status = page.status_row(IndexNameList::PublicPlaylists);
    if curators.is_some() {
        items
            .into_iter()
            .chain(status.map(PublicPlaylistListItemVm::Status))
            .collect()
    } else {
        PublicPlaylistListItemVm::of(items, status)
    }
}

/// The route status blocks playlist rows (musicindex ADR 0119 R-CURATOR-7).
fn curator_route_status(state: &PlaylistPublishersState) -> Option<IndexListStatusRowVm> {
    match state {
        PlaylistPublishersState::NotRequested | PlaylistPublishersState::Loading => {
            Some(IndexListStatusRowVm::Loading {
                element_id: "music-public-playlist-curators-loading".to_owned(),
                label: label("playlist-curator-loading"),
            })
        }
        PlaylistPublishersState::Failed { detail } => Some(IndexListStatusRowVm::Failed {
            element_id: "music-public-playlist-curators-failed".to_owned(),
            first_page: true,
            message: label("playlist-curator-load-failed").to_owned(),
            detail: message(
                "library-index-request-error",
                &[
                    ("request", "GET /v1/feeds/playlist-publishers".into()),
                    ("error", detail.as_str().into()),
                ],
            ),
            retry: crate::view_models::index_name_list::IndexListActionDisplay {
                id: "music-public-playlist-curators-retry".to_owned(),
                label: label("library-index-retry"),
                a11y_label: label("playlist-curator-retry-accessible").to_owned(),
                available: true,
            },
        }),
        PlaylistPublishersState::Loaded => None,
    }
}

/// The "More actions" menu of a public playlist, with its one item "Copy
/// to My Playlists…" (ADR 0089 packet 010). `None` while a copy runs.
#[must_use]
pub(crate) fn public_playlist_copy_menu(
    feed_guid: &str,
    title: &str,
    copying: bool,
) -> Option<TrackRowMenuVm> {
    if copying || feed_guid.is_empty() {
        return None;
    }
    let id = format!("music-public-playlist-{feed_guid}-menu");
    Some(public_playlist_copy_menu_vm(id, title))
}

/// The texts of the copy dialog of the public playlist `title` (ADR 0089
/// packet 010).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PublicPlaylistCopyDialogVm {
    /// The explanation under the title. It names the playlist.
    pub(crate) body: String,
    /// The message of a rejected name, or `None`.
    pub(crate) message: Option<String>,
}

impl PublicPlaylistCopyDialogVm {
    /// The dialog of the playlist `title`, with the message of the last
    /// rejected name.
    #[must_use]
    pub(crate) fn new(title: &str, rejection: Option<String>) -> Self {
        Self {
            body: message("playlist-copy-description", &[("title", title.into())]),
            message: rejection,
        }
    }
}

/// The name in the copy dialog, checked against the playlists of the
/// Library (ADR 0089 packet 010). `playlists.name` is `UNIQUE`, so a name
/// that exists is a conflict, and the dialog stays open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PublicPlaylistCopyName {
    /// The trimmed name. It is free.
    Ready(String),
    /// The name is blank.
    Empty,
    /// A playlist holds the trimmed name.
    Taken(String),
}

impl PublicPlaylistCopyName {
    /// Checks `input` against the names of the existing playlists.
    #[must_use]
    pub(crate) fn check(input: &str, existing: &[&str]) -> Self {
        let name = input.trim();
        if name.is_empty() {
            Self::Empty
        } else if existing.contains(&name) {
            Self::Taken(name.to_owned())
        } else {
            Self::Ready(name.to_owned())
        }
    }

    /// The message that the dialog shows for a rejected name.
    #[must_use]
    pub(crate) fn message(&self) -> Option<String> {
        match self {
            Self::Ready(_) => None,
            Self::Empty => Some(label("playlist-copy-name-empty").to_owned()),
            Self::Taken(name) => Some(message(
                "playlist-copy-name-taken",
                &[("name", name.as_str().into())],
            )),
        }
    }
}

/// The report of a finished copy (ADR 0089 packet 010). It names each
/// count: the tracks copied, the tracks offered, and the items skipped.
#[must_use]
pub(crate) fn public_playlist_copy_report(name: &str, copied: usize, total: usize) -> String {
    message(
        "playlist-copy-result",
        &[
            ("name", name.into()),
            ("copied", copied.into()),
            ("total", total.into()),
            ("skipped", total.saturating_sub(copied).into()),
        ],
    )
}

/// The report of the last copy of a public playlist to My playlists (ADR
/// 0089 packet 010). The report shows on the page of the playlist that was
/// copied. It ends when that page closes or when the next copy starts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PublicPlaylistCopyReport {
    feed_guid: String,
    text: String,
}

impl PublicPlaylistCopyReport {
    /// The report of the copy of the playlist `feed_guid`, with its text.
    #[must_use]
    pub(crate) fn new(feed_guid: &str, text: impl Into<String>) -> Self {
        Self {
            feed_guid: feed_guid.to_owned(),
            text: text.into(),
        }
    }

    /// The text, when the open page is the playlist that was copied. It
    /// gives `None` for any other open page, and for no open page.
    #[must_use]
    pub(crate) fn text_on_page(&self, open_feed_guid: Option<&str>) -> Option<&str> {
        (open_feed_guid == Some(self.feed_guid.as_str())).then_some(self.text.as_str())
    }
}

/// One entry of a public playlist page (ADR 0089 packet 009).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PublicPlaylistItemVm {
    /// Stable element id, from the sequence number of the entry.
    pub(crate) element_id: String,
    /// The sequence number of the entry, from 1.
    pub(crate) number: usize,
    /// The visible label: the track title, else the feed title.
    pub(crate) label: String,
    /// The secondary text: the feed title when the label is a track
    /// title, and the `rel` word that the response gives.
    pub(crate) secondary_text: String,
    /// The art of the entry: the image of the named feed, else the entity
    /// color of a release. An entry names a release, so it uses that color.
    pub(crate) art: CollectionArtVm,
    /// What the entry opens. `None` when the entry names no feed and no
    /// track, so its row cannot open a page.
    pub(crate) target: Option<PublicPlaylistItemTarget>,
    /// The accessibility label of the row.
    pub(crate) a11y_label: String,
}

/// The page that a public playlist entry opens (ADR 0089 packet 009). A
/// track with an item GUID opens the track page by its key. An entry with
/// only a feed GUID opens the release page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PublicPlaylistItemTarget {
    /// The track page of the track key.
    Track(TrackKey),
    /// The release page of the feed.
    Release(ReleaseKey),
}

impl PublicPlaylistItemTarget {
    /// The navigation entry that this target opens.
    #[must_use]
    pub(crate) fn entry(&self) -> FrameNavigationEntry {
        match self {
            Self::Track(key) => FrameNavigationEntry::Track(key.clone()),
            Self::Release(key) => FrameNavigationEntry::Release(key.clone()),
        }
    }
}

/// The item page of one public playlist (ADR 0089 packet 009).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PublicPlaylistPageVm {
    /// The title of the playlist, or a name for a playlist with no title.
    pub(crate) title: String,
    /// The art of the playlist: its own image, else the mosaic of the
    /// images of its entries (musicindex ADR 0040), else the entity color.
    pub(crate) art: CollectionArtVm,
    /// The entries, in `position` sequence. [`Self::shown`] gives them in
    /// the order that the page shows.
    pub(crate) items: Vec<PublicPlaylistItemVm>,
    /// The heading row above the entries, with the count and the sort
    /// controls (musicindex ADR 0053 R-LIST-11 item 3). `None` below the
    /// count of the controls, and in the page that [`Self::from_feed`]
    /// gives.
    pub(crate) heading: Option<SectionHeadingVm>,
    /// The facts of the Curator row (musicindex ADR 0081 R-CURATOR-4).
    pub(crate) curator: PlaylistCuratorFacts,
}

impl PublicPlaylistPageVm {
    /// Builds the page from one feed read with `include=remote_items`. The
    /// entries sort by `position`, and an entry with no position comes last.
    #[must_use]
    pub(crate) fn from_feed(feed: &Feed) -> Self {
        let mut remote: Vec<&RemoteItem> = feed.remote_items.iter().flatten().collect();
        remote.sort_by_key(|item| item.position.unwrap_or(i64::MAX));
        let items: Vec<PublicPlaylistItemVm> = remote
            .iter()
            .enumerate()
            .map(|(index, item)| PublicPlaylistItemVm::from_remote_item(index + 1, item))
            .collect();
        let covers: Vec<&str> = remote
            .iter()
            .filter_map(|item| non_empty(item.remote_feed_image_url.as_deref()))
            .collect();
        let art = CollectionArtVm::resolve(
            non_empty(feed.image_url.as_deref()),
            covers,
            CollectionKind::Playlist,
        );
        Self {
            title: public_playlist_title(feed).to_owned(),
            art,
            items,
            heading: None,
            curator: PlaylistCuratorFacts::from_feed(feed),
        }
    }

    /// This page as it shows in `state`, the stored state of
    /// [`ListPageKey::PublicPlaylistItems`] (musicindex ADR 0053 R-LIST-9
    /// row "The items of a playlist, outside an editor"). From the count of
    /// the controls the page has its heading, and a reversed state gives
    /// the entries in the opposite sequence. Each entry keeps its own
    /// `number`. A page below that count has no heading and keeps the
    /// playlist order, whatever the stored state is.
    #[must_use]
    pub(crate) fn shown(&self, state: ListPageState) -> Self {
        let key = ListPageKey::PublicPlaylistItems;
        let rows = self.items.len();
        Self {
            items: in_shown_order(&self.items, state.reversed_for_rows(key, rows)),
            heading: SectionHeadingVm::new(key, state, rows),
            ..self.clone()
        }
    }
}

pub(crate) fn public_playlist_item_label(position: usize, title: &str) -> String {
    message(
        "playlist-public-item-position",
        &[("position", position.into()), ("title", title.into())],
    )
}

impl PublicPlaylistItemVm {
    fn from_remote_item(number: usize, item: &RemoteItem) -> Self {
        let feed_guid = non_empty(item.remote_feed_guid.as_deref());
        let track_guid = non_empty(item.remote_item_guid.as_deref());
        let target = match (feed_guid, track_guid) {
            (Some(feed), Some(track)) => Some(PublicPlaylistItemTarget::Track(
                TrackKey::from_index_track_target(Some(feed), track),
            )),
            (None, Some(track)) => Some(PublicPlaylistItemTarget::Track(
                TrackKey::from_index_track_target(None, track),
            )),
            (Some(feed), None) => Some(PublicPlaylistItemTarget::Release(
                ReleaseKey::from_index_feed_guid(feed),
            )),
            (None, None) => None,
        };
        let item_title = non_empty(item.remote_item_title.as_deref());
        let feed_title = non_empty(item.remote_feed_title.as_deref());
        let title = item_title
            .or(feed_title)
            .unwrap_or_else(|| label("playlist-public-item-untitled"));
        let related_feed = item_title.and(feed_title);
        let relation = non_empty(item.rel.as_deref());
        let secondary_text = match (related_feed, relation) {
            (Some(feed), Some(relation)) => message(
                "playlist-public-item-feed-and-relation",
                &[("feed", feed.into()), ("relation", relation.into())],
            ),
            (Some(text), None) | (None, Some(text)) => text.to_owned(),
            (None, None) => String::new(),
        };
        let a11y_label = if secondary_text.is_empty() {
            public_playlist_item_label(number, title)
        } else {
            message(
                "playlist-public-item-with-detail",
                &[
                    ("position", number.into()),
                    ("title", title.into()),
                    ("detail", secondary_text.as_str().into()),
                ],
            )
        };
        Self {
            element_id: format!("music-public-playlist-item-{number}"),
            number,
            label: title.to_owned(),
            secondary_text,
            art: CollectionArtVm::resolve(
                non_empty(item.remote_feed_image_url.as_deref()),
                Vec::<&str>::new(),
                CollectionKind::SinglesGroup,
            ),
            target,
            a11y_label,
        }
    }
}

/// The load state of one public playlist page (ADR 0089 packet 009).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PublicPlaylistLoadState {
    /// The read of the playlist is in flight.
    Loading,
    /// The playlist loaded. Boxed, so the variants stay close in size.
    Loaded(Box<PublicPlaylistPageVm>),
    /// The read failed. `detail` names the cause.
    Failed { detail: String },
    /// The index does not hold the feed: Music Index replied with HTTP
    /// `404` (musicindex ADR 0081 task 003). The state holds no error text.
    NotIndexed,
}

/// The item page of the open public playlist: the feed GUID, its load
/// state, and the generation of the read in flight. A result of an older
/// generation changes nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PublicPlaylistPages {
    feed_guid: Option<String>,
    state: Option<PublicPlaylistLoadState>,
    generation: u64,
}

impl PublicPlaylistPages {
    /// Starts the read of the playlist `feed_guid`. It gives the generation
    /// of the new read, or `None` when the page already holds the playlist
    /// or its read runs. A failed read starts again.
    #[must_use]
    pub(crate) fn begin(&mut self, feed_guid: &str) -> Option<u64> {
        let same = self.feed_guid.as_deref() == Some(feed_guid);
        if same
            && matches!(
                self.state,
                Some(
                    PublicPlaylistLoadState::Loading
                        | PublicPlaylistLoadState::Loaded(_)
                        | PublicPlaylistLoadState::NotIndexed
                )
            )
        {
            return None;
        }
        self.generation = self.generation.wrapping_add(1);
        self.feed_guid = Some(feed_guid.to_owned());
        self.state = Some(PublicPlaylistLoadState::Loading);
        Some(self.generation)
    }

    /// Stores the feed of the read `generation`. No feed gives the state
    /// `NotIndexed` (musicindex ADR 0081 task 003). It gives `false` and
    /// changes nothing when `generation` is old or `feed_guid` is not the
    /// playlist of the page.
    pub(crate) fn finish(&mut self, feed_guid: &str, feed: Option<&Feed>, generation: u64) -> bool {
        if !self.accepts(feed_guid, generation) {
            return false;
        }
        self.state = Some(feed.map_or(PublicPlaylistLoadState::NotIndexed, |feed| {
            PublicPlaylistLoadState::Loaded(Box::new(PublicPlaylistPageVm::from_feed(feed)))
        }));
        true
    }

    /// Records the failed read `generation`. It gives `false` and changes
    /// nothing when `generation` is old or `feed_guid` is not the playlist
    /// of the page.
    pub(crate) fn fail(
        &mut self,
        feed_guid: &str,
        detail: impl Into<String>,
        generation: u64,
    ) -> bool {
        if !self.accepts(feed_guid, generation) {
            return false;
        }
        self.state = Some(PublicPlaylistLoadState::Failed {
            detail: detail.into(),
        });
        true
    }

    /// The GUID of the playlist that the page holds, or `None` when none.
    #[must_use]
    pub(crate) fn feed_guid(&self) -> Option<&str> {
        self.feed_guid.as_deref()
    }

    /// The load state of the playlist `feed_guid`, or `None` when the page
    /// holds another playlist or none.
    #[must_use]
    pub(crate) fn state_of(&self, feed_guid: &str) -> Option<&PublicPlaylistLoadState> {
        if self.feed_guid.as_deref() == Some(feed_guid) {
            self.state.as_ref()
        } else {
            None
        }
    }

    /// The title of the loaded playlist `feed_guid`, when it has loaded.
    #[must_use]
    pub(crate) fn loaded_title(&self, feed_guid: &str) -> Option<&str> {
        match self.state_of(feed_guid) {
            Some(PublicPlaylistLoadState::Loaded(page)) => Some(&page.title),
            Some(
                PublicPlaylistLoadState::Loading
                | PublicPlaylistLoadState::Failed { .. }
                | PublicPlaylistLoadState::NotIndexed,
            )
            | None => None,
        }
    }

    fn accepts(&self, feed_guid: &str, generation: u64) -> bool {
        generation == self.generation
            && self.feed_guid.as_deref() == Some(feed_guid)
            && matches!(self.state, Some(PublicPlaylistLoadState::Loading))
    }
}

/// The text of `value` without its surrounding white space, or `None` when
/// it is empty.
fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|text| !text.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view_models::index_name_list::IndexNameListBatch;
    use crate::view_models::release_page::TrackRowMenuAction;

    fn remote(
        position: Option<i64>,
        feed: Option<&str>,
        track: Option<&str>,
        track_title: Option<&str>,
    ) -> RemoteItem {
        RemoteItem {
            position,
            remote_feed_guid: feed.map(str::to_owned),
            remote_item_guid: track.map(str::to_owned),
            remote_item_title: track_title.map(str::to_owned),
            remote_feed_title: Some("Album".to_owned()),
            remote_feed_image_url: feed.map(|guid| format!("https://img.test/{guid}.jpg")),
            rel: Some("artist".to_owned()),
            ..RemoteItem::default()
        }
    }

    fn playlist(title: Option<&str>, items: Vec<RemoteItem>) -> Feed {
        Feed {
            feed_guid: Some("playlist-guid".to_owned()),
            title: title.map(str::to_owned),
            image_url: None,
            remote_items: Some(items),
            ..Feed::default()
        }
    }

    fn list_feed(guid: Option<&str>, title: Option<&str>) -> Feed {
        Feed {
            feed_guid: guid.map(str::to_owned),
            title: title.map(str::to_owned),
            ..Feed::default()
        }
    }

    #[test]
    fn adr_0162_copy_report_track_counts() {
        for (copied, total, text) in [
            (0, 0, "Copied 0 of 0 tracks to Set. 0 could not be read."),
            (0, 1, "Copied 0 of 1 track to Set. 1 could not be read."),
            (1, 1, "Copied 1 of 1 track to Set. 0 could not be read."),
            (0, 2, "Copied 0 of 2 tracks to Set. 2 could not be read."),
            (2, 2, "Copied 2 of 2 tracks to Set. 0 could not be read."),
            (
                1_000,
                1_000,
                "Copied 1,000 of 1,000 tracks to Set. 0 could not be read.",
            ),
        ] {
            assert_eq!(public_playlist_copy_report("Set", copied, total), text);
        }
        assert_eq!(
            PublicPlaylistCopyDialogVm::new("Set", None).body,
            "Copy Set to a new local playlist. The copy downloads no file."
        );
    }

    #[test]
    fn adr_0162_public_playlist_item_label_forms() {
        let mut remote = remote(Some(1), Some("album"), Some("track"), Some("Song"));
        let row = PublicPlaylistItemVm::from_remote_item(1, &remote);
        assert_eq!(row.secondary_text, "Album, artist");
        assert_eq!(row.a11y_label, "1. Song, Album, artist");
        remote.rel = None;
        let row = PublicPlaylistItemVm::from_remote_item(2, &remote);
        assert_eq!(row.secondary_text, "Album");
        assert_eq!(row.a11y_label, "2. Song, Album");
        remote.remote_feed_title = None;
        let row = PublicPlaylistItemVm::from_remote_item(1_000, &remote);
        assert_eq!(row.secondary_text, "");
        assert_eq!(row.a11y_label, "1,000. Song");
    }

    /// ADR 0089 packet 009: a playlist page lists its entries in `position`
    /// sequence, and an entry with no position comes last.
    #[test]
    fn adr_0089_public_playlist_items_follow_position_sequence() {
        let feed = playlist(
            Some("Late Night"),
            vec![
                remote(Some(3), Some("album-c"), None, None),
                remote(None, Some("album-x"), None, None),
                remote(Some(1), Some("album-a"), Some("track-1"), Some("Opener")),
            ],
        );
        let page = PublicPlaylistPageVm::from_feed(&feed);
        let guids: Vec<String> = page
            .items
            .iter()
            .map(|item| match &item.target {
                Some(PublicPlaylistItemTarget::Release(key)) => format!("{key:?}"),
                Some(PublicPlaylistItemTarget::Track(key)) => format!("track {}", key.item_guid),
                None => "none".to_owned(),
            })
            .collect();
        assert_eq!(page.items.len(), 3);
        assert_eq!(page.items[0].number, 1);
        assert_eq!(page.items[0].label, "Opener");
        assert_eq!(page.items[1].label, "Album");
        assert!(guids[0].contains("track track-1"));
        assert!(guids[1].contains("album-c"));
        assert!(guids[2].contains("album-x"));
    }

    /// ADR 0089 packet 009: a null `remote_item_guid` is tolerated, and the
    /// entry opens its release page by the feed GUID.
    #[test]
    fn adr_0089_public_playlist_null_item_guid_opens_the_release() {
        let feed = playlist(
            Some("Set"),
            vec![remote(Some(1), Some("album-a"), None, None)],
        );
        let page = PublicPlaylistPageVm::from_feed(&feed);
        let item = &page.items[0];
        assert_eq!(
            item.target,
            Some(PublicPlaylistItemTarget::Release(
                ReleaseKey::from_index_feed_guid("album-a")
            ))
        );
        assert_eq!(item.label, "Album");
        assert_eq!(item.secondary_text, "artist");
    }

    /// ADR 0089 packet 009: an entry with no feed GUID and no track GUID
    /// has no target, so its row cannot open a page.
    #[test]
    fn adr_0089_public_playlist_entry_without_guids_has_no_target() {
        let feed = playlist(Some("Set"), vec![remote(Some(1), None, None, None)]);
        let page = PublicPlaylistPageVm::from_feed(&feed);
        assert_eq!(page.items[0].target, None);
        assert_eq!(page.items[0].label, "Album");
    }

    /// ADR 0089 packet 009: the page art is the playlist image first, then
    /// the mosaic of the entry images (musicindex ADR 0040).
    #[test]
    fn adr_0089_public_playlist_art_is_the_image_then_the_mosaic() {
        let mut feed = playlist(
            None,
            vec![
                remote(Some(1), Some("a"), None, None),
                remote(Some(2), Some("b"), None, None),
            ],
        );
        let page = PublicPlaylistPageVm::from_feed(&feed);
        assert_eq!(page.title, "Untitled playlist");
        assert!(matches!(page.art, CollectionArtVm::Mosaic(_)));

        feed.image_url = Some("https://img.test/own.jpg".to_owned());
        let page = PublicPlaylistPageVm::from_feed(&feed);
        assert!(matches!(page.art, CollectionArtVm::ProvidedImage { .. }));
    }

    /// ADR 0089 packet 009: a feed with no GUID has no row, and the rows
    /// keep the order of the response.
    #[test]
    fn adr_0089_public_playlist_rows_skip_a_feed_with_no_guid() {
        let feeds = [
            list_feed(Some("one"), Some("First")),
            list_feed(None, Some("No guid")),
            list_feed(Some("two"), None),
        ];
        let rows = public_playlist_rows(&feeds);
        let labels: Vec<&str> = rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(labels, ["First", "Untitled playlist"]);
        assert_eq!(
            rows[0].open,
            DestinationListRowTarget::PublicPlaylist("one".to_owned())
        );
    }

    /// ADR 0089 packet 009: the list gives the empty state for an empty
    /// response, and an error row for a failed request, through the status
    /// row of the page.
    #[test]
    fn adr_0089_public_playlist_list_status_gives_empty_and_error_states() {
        let mut page: IndexNameListPage<Feed> = IndexNameListPage::default();
        let intent = page.begin_load(false).expect("page 1 starts");
        assert!(page.finish_load(
            IndexNameListBatch {
                rows: Vec::new(),
                cursor: None,
                has_more: false,
            },
            intent.generation,
        ));
        assert!(public_playlist_list_items(
            &page,
            None,
            None,
            None,
            PlaylistCuratorOrder::Newest { reversed: false }
        )
        .is_empty());

        let mut failed: IndexNameListPage<Feed> = IndexNameListPage::default();
        let intent = failed.begin_load(false).expect("page 1 starts");
        assert!(failed.fail_load("timeout", intent.generation));
        let items = public_playlist_list_items(
            &failed,
            None,
            None,
            None,
            PlaylistCuratorOrder::Newest { reversed: false },
        );
        assert!(matches!(
            items.as_slice(),
            [PublicPlaylistListItemVm::Status(
                IndexListStatusRowVm::Failed { .. }
            )]
        ));
    }

    /// ADR 0089 packet 009: a read whose generation is old, or whose feed
    /// is not the playlist of the page, changes nothing.
    #[test]
    fn adr_0089_public_playlist_pages_ignore_stale_and_foreign_reads() {
        let mut pages = PublicPlaylistPages::default();
        let old = pages.begin("one").expect("the first read starts");
        let new = pages
            .begin("two")
            .expect("a read of another playlist starts");
        let feed = playlist(Some("Two"), Vec::new());
        assert!(!pages.finish("one", Some(&feed), old), "an old generation");
        assert!(!pages.finish("two", Some(&feed), old), "an old generation");
        assert!(pages.finish("two", Some(&feed), new));
        assert_eq!(pages.loaded_title("two"), Some("Two"));
        assert_eq!(pages.loaded_title("one"), None);
        assert!(
            pages.begin("two").is_none(),
            "a loaded page is not read again"
        );
    }

    /// ADR 0089 packet 009: a failed read starts again on the next open.
    #[test]
    fn adr_0089_public_playlist_pages_retry_after_a_failure() {
        let mut pages = PublicPlaylistPages::default();
        let generation = pages.begin("one").expect("starts");
        assert!(pages.fail("one", "timeout", generation));
        assert_eq!(
            pages.state_of("one"),
            Some(&PublicPlaylistLoadState::Failed {
                detail: "timeout".to_owned()
            })
        );
        assert!(pages.begin("one").is_some());
    }

    /// Musicindex ADR 0081 task 003: a `404` "feed not found" reply gives
    /// a load with no feed. The page then holds the state `NotIndexed`, with
    /// no error text, and a new open does not read again.
    #[test]
    fn musicindex_adr_0081_task_003_feed_not_found_gives_not_indexed() {
        let mut pages = PublicPlaylistPages::default();
        let generation = pages.begin("missing").expect("starts");
        assert!(pages.finish("missing", None, generation));
        assert_eq!(
            pages.state_of("missing"),
            Some(&PublicPlaylistLoadState::NotIndexed)
        );
        assert!(!matches!(
            pages.state_of("missing"),
            Some(PublicPlaylistLoadState::Failed { .. })
        ));
        assert_eq!(pages.loaded_title("missing"), None);
        assert!(pages.begin("missing").is_none(), "no read again");
    }

    /// ADR 0089 packet 009: an item that opens a track or a release gives
    /// the matching navigation entry.
    #[test]
    fn adr_0089_public_playlist_target_gives_its_entry() {
        let track = PublicPlaylistItemTarget::Track(TrackKey::from_index_track_target(
            Some("album-a"),
            "track-1",
        ));
        assert_eq!(
            track.entry(),
            FrameNavigationEntry::Track(TrackKey::from_index_track_target(
                Some("album-a"),
                "track-1"
            ))
        );
    }

    /// ADR 0089 packet 010: the menu of a public playlist has the copy
    /// item, with its accessibility label. A copy that runs removes it.
    #[test]
    fn adr_0089_copy_to_my_playlists_menu_has_the_item_with_its_label() {
        let menu = public_playlist_copy_menu("playlist-guid", "Late Night", false)
            .expect("an idle playlist has a menu");
        assert_eq!(menu.items.len(), 1);
        let item = &menu.items[0];
        assert_eq!(item.action, TrackRowMenuAction::CopyToMyPlaylists);
        assert_eq!(item.label, "Copy to My Playlists\u{2026}");
        assert_eq!(
            item.a11y_label,
            "Copy the public playlist Late Night to My Playlists"
        );
        assert!(!item.destructive);
        assert!(public_playlist_copy_menu("playlist-guid", "Late Night", true).is_none());
    }

    fn curator_fixture() -> (IndexNameListPage<Feed>, PlaylistCurators) {
        let feeds = serde_json::from_value(serde_json::json!([
            {"feed_guid":"one", "title":"First", "confirmed_publisher":{"feed_guid":"a"}},
            {"feed_guid":"two", "title":"Second", "confirmed_publisher":{"feed_guid":"b"}},
            {"feed_guid":"three", "title":"Third", "unconfirmed_publisher":{"feed_guid":"c"}},
            {"feed_guid":"four", "title":"Fourth"}
        ]))
        .unwrap();
        let rows = serde_json::from_value::<Vec<crate::api::PlaylistPublisherRow>>(serde_json::json!([
            {"feed_guid":"a", "title":"Curator 10", "agreed_roles":["curator"],
             "two_way_playlist_link_count":4,"newest_playlist_at":1_796_256_000,"image_url":"https://img.test/a.jpg"},
            {"feed_guid":"b", "title":"Curator 2", "agreed_roles":["label","curator"],
             "two_way_playlist_link_count":1,"newest_playlist_at":1_796_169_600},
            {"feed_guid":"c", "title":"Another curator"},
            {"title":"No GUID"}
        ])).unwrap();
        let mut page = IndexNameListPage::default();
        let intent = page.begin_load(false).unwrap();
        page.finish_load(
            IndexNameListBatch {
                rows: feeds,
                cursor: None,
                has_more: false,
            },
            intent.generation,
        );
        (page, PlaylistCurators::from_publisher_rows(&rows))
    }

    /// Musicindex ADR 0119: each curator appears once before the other playlists.
    #[test]
    fn musicindex_adr_0119_public_playlist_curators_replace_confirmed_playlists() {
        let (page, curators) = curator_fixture();
        let items = public_playlist_list_items(
            &page,
            None,
            None,
            Some(&curators),
            PlaylistCuratorOrder::Newest { reversed: false },
        );
        assert_eq!(items.len(), 6);
        let PublicPlaylistListItemVm::Curator(first) = &items[0] else {
            panic!("curator row");
        };
        assert_eq!(
            first.row.secondary_text,
            format!(
                "Curator · 4 playlists · {}",
                crate::view_models::format::fmt_date(1_796_256_000).unwrap()
            )
        );
        assert_eq!(
            first.row.a11y_label,
            "Curator 10, Curator, 4 playlists. Open the feed page"
        );
        assert_eq!(first.row.element_id, "music-public-playlist-curator-a");
        assert_eq!(
            first.row.open,
            DestinationListRowTarget::IndexPublisher("a".to_owned())
        );
        assert_eq!(first.row.selection, RowSelectionVm::none());
        assert!(first.row.menu.is_none());
        assert_eq!(first.badge.word, "Curator");
        let PublicPlaylistListItemVm::Curator(second) = &items[1] else {
            panic!("curator row");
        };
        assert!(second
            .row
            .secondary_text
            .starts_with("Label · Curator · 1 playlist · "));
        let PublicPlaylistListItemVm::Curator(third) = &items[2] else {
            panic!("curator row");
        };
        assert_eq!(third.row.secondary_text, "Feed");
        assert!(third.badge.hollow);
        let PublicPlaylistListItemVm::Heading(heading) = &items[3] else {
            panic!("heading");
        };
        assert_eq!(heading.title, "Other playlists");
        let PublicPlaylistListItemVm::Row(other) = &items[4] else {
            panic!("playlist row");
        };
        assert_eq!(other.row.label, "Third");
        assert_eq!(other.row.secondary_text, "(claim)");
        assert_eq!(other.row.a11y_label, "Public playlist, Third, claim");
        let PublicPlaylistListItemVm::Row(last) = &items[5] else {
            panic!("playlist row");
        };
        assert_eq!(last.row.label, "Fourth");
        let plain = public_playlist_list_items(
            &page,
            None,
            None,
            None,
            PlaylistCuratorOrder::Newest { reversed: false },
        );
        assert_eq!(plain.len(), 4);
        assert!(plain
            .iter()
            .all(|item| matches!(item, PublicPlaylistListItemVm::Row(_))));
    }

    /// Musicindex ADR 0119: Reverse keeps null dates last, and titles use natural order.
    #[test]
    fn musicindex_adr_0119_public_playlist_curator_sort_and_reverse() {
        let (page, curators) = curator_fixture();
        for (order, expected) in [
            (
                PlaylistCuratorOrder::Newest { reversed: true },
                ["Curator 2", "Curator 10", "Another curator"],
            ),
            (
                PlaylistCuratorOrder::Title { reversed: false },
                ["Another curator", "Curator 2", "Curator 10"],
            ),
            (
                PlaylistCuratorOrder::Title { reversed: true },
                ["Curator 10", "Curator 2", "Another curator"],
            ),
        ] {
            let items = public_playlist_list_items(&page, None, None, Some(&curators), order);
            let names: Vec<_> = items[..3]
                .iter()
                .map(|item| {
                    let PublicPlaylistListItemVm::Curator(curator) = item else {
                        panic!("curator first");
                    };
                    curator.row.label.as_str()
                })
                .collect();
            assert_eq!(names, expected);
            assert!(matches!(items[3], PublicPlaylistListItemVm::Heading(_)));
        }
    }

    /// Musicindex ADR 0119: incomplete route reads expose only their status.
    #[test]
    fn musicindex_adr_0119_public_playlist_curator_route_status() {
        let (page, mut curators) = curator_fixture();
        for state in [
            PlaylistPublishersState::NotRequested,
            PlaylistPublishersState::Loading,
            PlaylistPublishersState::Failed {
                detail: "timeout".to_owned(),
            },
        ] {
            curators.state = state;
            let items = public_playlist_list_items(
                &page,
                None,
                None,
                Some(&curators),
                PlaylistCuratorOrder::Newest { reversed: false },
            );
            assert_eq!(items.len(), 1);
            match (&curators.state, &items[0]) {
                (
                    PlaylistPublishersState::Failed { .. },
                    PublicPlaylistListItemVm::Status(IndexListStatusRowVm::Failed {
                        detail,
                        retry,
                        ..
                    }),
                ) => {
                    assert!(detail.contains("playlist-publishers: timeout"));
                    assert!(retry.available);
                    assert_eq!(retry.label, "Try again");
                }
                (
                    PlaylistPublishersState::NotRequested | PlaylistPublishersState::Loading,
                    PublicPlaylistListItemVm::Status(IndexListStatusRowVm::Loading { .. }),
                ) => {}
                _ => panic!("route state must match the status row"),
            }
        }
    }

    /// Musicindex ADR 0119: the other heading exists only for rows or another page.
    #[test]
    fn musicindex_adr_0119_public_playlist_other_heading_and_page_status() {
        let curators = PlaylistCurators::from_publisher_rows(&[]);
        let mut page = IndexNameListPage::default();
        for has_more in [true, false] {
            let intent = page.begin_from(None).unwrap();
            page.finish_load(
                IndexNameListBatch {
                    rows: Vec::<Feed>::new(),
                    cursor: Some("next".to_owned()),
                    has_more,
                },
                intent.generation,
            );
            let items = public_playlist_list_items(
                &page,
                None,
                None,
                Some(&curators),
                PlaylistCuratorOrder::Newest { reversed: false },
            );
            if has_more {
                assert!(matches!(
                    items.as_slice(),
                    [
                        PublicPlaylistListItemVm::Heading(_),
                        PublicPlaylistListItemVm::Status(IndexListStatusRowVm::LoadMore(_))
                    ]
                ));
            } else {
                assert!(items.is_empty());
            }
        }
    }

    /// ADR 0089 packet 010: the copying playlist shows the busy text, and
    /// no row has a menu while a copy runs.
    #[test]
    fn adr_0089_copy_to_my_playlists_busy_row_shows_the_copy_state() {
        let feeds = [
            Feed {
                feed_guid: Some("one".to_owned()),
                title: Some("First".to_owned()),
                ..Feed::default()
            },
            Feed {
                feed_guid: Some("two".to_owned()),
                title: Some("Second".to_owned()),
                ..Feed::default()
            },
        ];
        let mut page: IndexNameListPage<Feed> = IndexNameListPage::default();
        let intent = page.begin_load(false).expect("page 1 starts");
        assert!(page.finish_load(
            IndexNameListBatch {
                rows: feeds.to_vec(),
                cursor: None,
                has_more: false,
            },
            intent.generation,
        ));

        let idle = public_playlist_list_items(
            &page,
            None,
            None,
            None,
            PlaylistCuratorOrder::Newest { reversed: false },
        );
        let PublicPlaylistListItemVm::Row(first) = &idle[0] else {
            panic!("the first item is a row");
        };
        assert!(first.menu.is_some());
        assert_ne!(first.row.secondary_text, "Copying to My Playlists…");

        let busy = public_playlist_list_items(
            &page,
            None,
            Some("one"),
            None,
            PlaylistCuratorOrder::Newest { reversed: false },
        );
        let PublicPlaylistListItemVm::Row(first) = &busy[0] else {
            panic!("the first item is a row");
        };
        assert_eq!(first.row.secondary_text, "Copying to My Playlists…");
        assert!(first.menu.is_none());
        let PublicPlaylistListItemVm::Row(second) = &busy[1] else {
            panic!("the second item is a row");
        };
        assert!(second.menu.is_none(), "no menu runs while a copy runs");
    }

    /// ADR 0089 packet 010: a blank name and a name that exists are
    /// rejected with a message. A free name is trimmed.
    #[test]
    fn adr_0089_copy_to_my_playlists_name_is_checked_against_playlists() {
        let existing = ["Road Trip"];
        assert_eq!(
            PublicPlaylistCopyName::check("   ", &existing),
            PublicPlaylistCopyName::Empty
        );
        let taken = PublicPlaylistCopyName::check(" Road Trip ", &existing);
        assert_eq!(taken, PublicPlaylistCopyName::Taken("Road Trip".to_owned()));
        assert_eq!(
            taken.message().as_deref(),
            Some("A playlist named \"Road Trip\" already exists. Enter another name.")
        );
        assert_eq!(
            PublicPlaylistCopyName::check(" Night ", &existing),
            PublicPlaylistCopyName::Ready("Night".to_owned())
        );
        assert_eq!(
            PublicPlaylistCopyName::Ready("Night".to_owned()).message(),
            None
        );
    }

    /// ADR 0089 packet 010: the report names the copied count, the offered
    /// count and the skipped count.
    #[test]
    fn adr_0089_copy_to_my_playlists_report_names_each_count() {
        assert_eq!(
            public_playlist_copy_report("Road Trip", 12, 15),
            "Copied 12 of 15 tracks to Road Trip. 3 could not be read."
        );
        assert_eq!(
            public_playlist_copy_report("Solo", 1, 1),
            "Copied 1 of 1 track to Solo. 0 could not be read."
        );
    }

    /// ADR 0089 packet 010: the copy report shows on the page of the copied
    /// playlist only. Another page, or no page, shows no report.
    #[test]
    fn adr_0089_copy_report_shows_on_the_copied_playlist_page_only() {
        let report = PublicPlaylistCopyReport::new("feed-a", "Copied 1 of 1 track to Solo.");
        assert_eq!(
            report.text_on_page(Some("feed-a")),
            Some("Copied 1 of 1 track to Solo.")
        );
        assert_eq!(report.text_on_page(Some("feed-b")), None);
        assert_eq!(report.text_on_page(None), None);
    }

    /// ADR 0089 packet 010: each copy outcome has a visible text. A name
    /// that is taken and a playlist with no readable track both have one.
    #[test]
    fn adr_0089_copy_outcomes_each_give_a_report_text() {
        assert!(PublicPlaylistCopyName::Taken("Road Trip".to_owned())
            .message()
            .is_some_and(|text| text.contains("Road Trip")));
        assert_eq!(
            public_playlist_no_readable_tracks(),
            "The app could not read a track of this playlist, so it made no playlist."
        );
    }

    /// Musicindex ADR 0053 R-LIST-9 and R-LIST-11 item 3: a playlist page of
    /// 12 entries has the heading with its count and the controls. A page of
    /// 7 entries has none. A reversed page shows the entries in the opposite
    /// sequence, and each entry keeps its own number.
    #[test]
    fn adr_0053_r9_order_playlist_heading_and_reverse() {
        let items = |count: i64| -> Vec<RemoteItem> {
            (1..=count)
                .map(|n| remote(Some(n), Some(&format!("album-{n}")), None, None))
                .collect()
        };
        let key = ListPageKey::PublicPlaylistItems;
        let usual = ListPageState::default_for(key);
        let reversed = ListPageState {
            reversed: true,
            ..usual
        };

        let page = PublicPlaylistPageVm::from_feed(&playlist(Some("Set"), items(12)));
        assert!(page.heading.is_none(), "the stored page has no heading");
        let shown = page.shown(usual);
        let heading = shown.heading.expect("12 entries have a heading");
        assert_eq!(heading.count_text, "12 items");
        assert!(
            heading.controls.sort.is_none(),
            "one fixed order has no sort menu"
        );
        assert!(heading.controls.view.is_none());
        let toggle = heading.controls.reverse_toggle.expect("the Reverse toggle");
        assert_eq!(toggle.a11y_label, "Reverse, now Playlist Order");

        let shown = page.shown(reversed);
        let numbers: Vec<usize> = shown.items.iter().map(|item| item.number).collect();
        assert_eq!(numbers, (1..=12).rev().collect::<Vec<usize>>());
        assert_eq!(
            shown
                .heading
                .expect("heading")
                .controls
                .reverse_toggle
                .expect("the Reverse toggle")
                .a11y_label,
            "Reverse, now Playlist Order, Reversed"
        );

        let short = PublicPlaylistPageVm::from_feed(&playlist(Some("Set"), items(7)));
        let shown = short.shown(reversed);
        assert!(shown.heading.is_none());
        let numbers: Vec<usize> = shown.items.iter().map(|item| item.number).collect();
        assert_eq!(numbers, (1..=7).collect::<Vec<usize>>());
        let one = PublicPlaylistPageVm::from_feed(&playlist(Some("Set"), items(1)));
        assert!(one.shown(usual).heading.is_none());
    }
}
