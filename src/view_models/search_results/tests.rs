use std::collections::{BTreeMap, BTreeSet};

use musicindex_publisher::roles::{KnownRole, RoleLabel};
use musicindex_publisher::row_text::RowDot;

use crate::db::TrackRow;
use crate::view_models::collection_art::{CollectionArtVm, CollectionKind};
use crate::view_models::detail_selection::{
    DetailRowClick, DetailRowKey, LibraryReleaseFacts, ReleaseDownloaded,
};
use crate::view_models::library::{RowTypeKind, RowTypeTag};
use crate::view_models::release_download_state::{ReleaseDownloadState, ReleaseDownloadStateVm};
use crate::view_models::release_kind::ReleaseKind;
use crate::view_models::selection_action_bar::SelectionActionKind;
use crate::view_models::workspace::{ReleaseKey, TrackKey};
use crate::views::{FeedView, TrackView};

use crate::view_models::artist_identity::{ArtistIdentity, UNKNOWN_ARTIST_TEXT};
use crate::view_models::index_name_list::name_sort_key;
use crate::view_models::singles_group::SinglesGroupKey;
use musicindex_search::window_groups::WindowLength;

use super::{
    ArtistResultDisplay, FeedResultDisplay, IndexDetailKind, IndexSearchResultRows,
    SearchLibraryLookup, SearchLibraryRelease, SearchLibraryTrack, SearchReleaseWindowFacts,
    SearchResultItemId, SearchResultOrigin, SearchResultTarget, SearchResultsInspectorPageVm,
    SearchResultsTab, SearchRowBadge, TrackResultDisplay,
};

/// Recorded Library facts for the search rows.
#[derive(Default)]
pub(super) struct RecordedLibrary {
    releases: BTreeMap<ReleaseKey, SearchLibraryRelease>,
    tracks: BTreeMap<TrackKey, SearchLibraryTrack>,
    artist_feeds: BTreeSet<String>,
    /// The window facts of each Library release (ADR 0086 packet 005).
    pub(super) window_facts: BTreeMap<ReleaseKey, SearchReleaseWindowFacts>,
    /// The artist feed GUID that each name key matches.
    pub(super) name_feeds: BTreeMap<String, String>,
    /// The title of each artist feed of the name matches.
    pub(super) feed_titles: BTreeMap<String, String>,
    /// The window length of New releases.
    pub(super) window_length: WindowLength,
}

impl SearchLibraryLookup for RecordedLibrary {
    fn release(&self, key: &ReleaseKey) -> Option<SearchLibraryRelease> {
        self.releases.get(key).cloned()
    }

    fn track(&self, key: &TrackKey) -> Option<SearchLibraryTrack> {
        self.tracks.get(key).cloned()
    }

    fn is_artist_feed(&self, feed_guid: &str) -> bool {
        self.artist_feeds.contains(feed_guid)
    }

    fn release_window_facts(&self, key: &ReleaseKey) -> Option<SearchReleaseWindowFacts> {
        self.window_facts.get(key).cloned()
    }

    fn window_key_for_name(&self, artist_text: &str) -> Option<SinglesGroupKey> {
        let key = name_sort_key(artist_text);
        if key.is_empty() || key == name_sort_key(UNKNOWN_ARTIST_TEXT) {
            return None;
        }
        Some(match self.name_feeds.get(&key) {
            Some(feed_guid) => SinglesGroupKey(ArtistIdentity::Publisher(feed_guid.clone())),
            None => SinglesGroupKey(ArtistIdentity::Name(key)),
        })
    }

    fn window_feed_title(&self, feed_guid: &str) -> String {
        self.feed_titles
            .get(feed_guid)
            .cloned()
            .unwrap_or_else(|| feed_guid.to_owned())
    }

    fn window_length(&self) -> WindowLength {
        self.window_length
    }
}

impl RecordedLibrary {
    pub(super) fn with_release(mut self, guid: &str, feed_id: i64, fully: bool) -> Self {
        self.releases.insert(
            ReleaseKey::FeedGuid(guid.to_owned()),
            SearchLibraryRelease {
                facts: LibraryReleaseFacts {
                    feed_id,
                    downloaded: if fully {
                        ReleaseDownloaded::EachTrack
                    } else {
                        ReleaseDownloaded::NoTrack
                    },
                    download_active: false,
                    removing: false,
                },
                download_state: ReleaseDownloadStateVm::in_library(fully),
                kind: ReleaseKind::Album,
            },
        );
        self
    }

    fn with_track(
        mut self,
        feed_guid: &str,
        item_guid: &str,
        track_id: i64,
        downloaded: bool,
    ) -> Self {
        self.tracks.insert(
            track_key(feed_guid, item_guid),
            SearchLibraryTrack {
                track_id,
                download_state: Some(ReleaseDownloadStateVm::in_library(downloaded)),
                downloaded,
                download_active: false,
            },
        );
        self
    }
}

fn track_key(feed_guid: &str, item_guid: &str) -> TrackKey {
    TrackKey::from_index_track_target(Some(feed_guid), item_guid)
}

fn artist(id: SearchResultItemId, label: &str) -> ArtistResultDisplay {
    ArtistResultDisplay::new(format!("index-artist:{label}"), label)
        .with_thumbnail_href(format!("https://example.test/{id}.png"))
}

/// An Index release row, as `fetch_index_search_result_rows` builds it.
pub(super) fn index_release(
    id: SearchResultItemId,
    guid: &str,
    label: &str,
) -> (SearchResultItemId, FeedResultDisplay) {
    (
        id,
        FeedResultDisplay::new(
            format!("index-feed:{guid}"),
            label,
            SearchResultOrigin::Index,
        )
        .with_release_key(ReleaseKey::FeedGuid(guid.to_owned()), ReleaseKind::Album),
    )
}

/// An Index track row, as `fetch_index_search_result_rows` builds it.
pub(super) fn index_track(
    id: SearchResultItemId,
    feed_guid: Option<&str>,
    item_guid: &str,
    label: &str,
) -> (SearchResultItemId, TrackResultDisplay) {
    let row_id = super::index_track_row_id(feed_guid, item_guid);
    let mut row = TrackResultDisplay::new(row_id, label, SearchResultOrigin::Index);
    if let Some(feed_guid) = feed_guid {
        row = row.with_track_key(track_key(feed_guid, item_guid));
    }
    (id, row)
}

fn index_feed_page(
    id: SearchResultItemId,
    guid: &str,
    label: &str,
) -> (SearchResultItemId, ArtistResultDisplay) {
    let mut row = ArtistResultDisplay::new(
        format!("{}{guid}", super::INDEX_FEED_PAGE_RESULT_PREFIX),
        label,
    );
    row.a11y_label = format!("Open the feed page {label}");
    (id, row)
}

fn remote_track() -> TrackView {
    TrackView {
        title: Some("Remote Track".to_string()),
        artist: Some("Remote Artist".to_string()),
        feed_title: Some("Remote Release".to_string()),
        track_number: Some(7),
        duration_secs: Some(125),
        pub_date: Some(1_712_275_200),
        explicit: Some(true),
        transcript_url: Some("https://example.test/transcript.srt".to_string()),
        ..TrackView::default()
    }
}

fn local_track(id: i64, feed_id: i64, feed_title: &str, title: &str, artist: &str) -> TrackRow {
    TrackRow {
        id,
        feed_id,
        track_title: Some(title.to_string()),
        artist_name: Some(artist.to_string()),
        album_artist_name: Some(artist.to_string()),
        feed_title: Some(feed_title.to_string()),
        is_in_library: true,
        ..TrackRow::default()
    }
}

/// A Library track of the feed `feed_guid`, with the item GUID `item_guid`.
pub(super) fn local_guid_track(
    id: i64,
    feed_id: i64,
    feed_guid: &str,
    item_guid: &str,
    title: &str,
) -> TrackRow {
    TrackRow {
        feed_guid: Some(feed_guid.to_owned()),
        item_guid: item_guid.to_owned(),
        ..local_track(id, feed_id, "Library Release", title, "Haleen")
    }
}

fn rows(
    vm: &SearchResultsInspectorPageVm,
    lookup: &RecordedLibrary,
) -> Vec<super::SearchResultRowVm> {
    vm.visible_rows(lookup)
}

fn no_index_rows() -> IndexSearchResultRows {
    IndexSearchResultRows::default()
}

/// ADR 0126 Decision 4 gives the tab sequence All, Releases, Tracks, Artists and Backstage.
/// All is the default.
#[test]
fn adr_0089_task_008_five_tabs_in_order_and_all_is_default() {
    assert_eq!(
        SearchResultsTab::ALL.map(SearchResultsTab::label),
        ["All", "Releases", "Tracks", "Artists", "Backstage"]
    );
    assert_eq!(SearchResultsTab::default(), SearchResultsTab::All);
    assert_eq!(
        SearchResultsInspectorPageVm::new("q").tab(),
        SearchResultsTab::All
    );
}

/// R10-02: a Library release and an Index hit with one feed GUID give one
/// release row with the Library state word. An Index-only hit gives a row
/// with no state word.
#[test]
fn adr_0084_search_list_r10_02_one_release_row_for_each_item() {
    let local = [local_guid_track(10, 7, "g-library", "i1", "One")];
    let mut vm = SearchResultsInspectorPageVm::from_local_library_tracks(
        "q",
        &local,
        &super::ArtistSearchFacts::default(),
    );
    vm.set_tab(SearchResultsTab::Releases);
    vm.replace_index_results(IndexSearchResultRows {
        feeds: vec![
            index_release(2_000_000_000, "g-library", "Library Release"),
            index_release(2_000_000_001, "g-index", "Index Release"),
        ],
        ..no_index_rows()
    });
    let lookup = RecordedLibrary::default().with_release("g-library", 7, true);
    let rows = rows(&vm, &lookup);
    assert_eq!(rows.len(), 2);
    assert_eq!(
        rows[0].id, "7",
        "the merged row keeps the place of its Library row"
    );
    assert_eq!(
        rows[0].download_state.as_ref().map(|state| state.state),
        Some(ReleaseDownloadState::Downloaded)
    );
    assert_eq!(rows[1].id, "index-feed:g-index");
    assert_eq!(
        rows[1].download_state.as_ref().map(|state| state.state),
        Some(ReleaseDownloadState::NotDownloaded),
        "a Music Index row the Library does not hold still shows its state (ADR 0101 Decision 6)"
    );
    assert_eq!(
        rows[1].badge, None,
        "the list column shows the kind in the second line"
    );
    assert_eq!(
        rows[1].type_tag.as_ref().map(|tag| tag.word.as_str()),
        Some("Album")
    );
    assert_eq!(rows[1].secondary_text, "");
    assert!(rows.iter().all(|row| !row.secondary_text.contains("Index")));
}

/// Walk of 2026-10-21, operator decision: in the list column, a release row
/// shows its kind as the first word of the second line, with one separator,
/// and no kind badge. The state word stays. A track row does not change.
/// The saved-search page in the detail column keeps the kind badge.
#[test]
fn adr_0089_search_list_release_kind_is_the_type_tag_of_the_row() {
    let local = [
        local_guid_track(10, 7, "g-library", "i1", "One"),
        local_guid_track(11, 7, "g-library", "i2", "Two"),
    ];
    let mut vm = SearchResultsInspectorPageVm::from_local_library_tracks(
        "haleen",
        &local,
        &super::ArtistSearchFacts::default(),
    );
    let (id, index_row) = index_release(2_000_000_001, "g-index", "Index Release");
    let index_row = index_row.with_secondary_parts(vec!["HeyCitizen".into(), "19 tracks".into()]);
    vm.replace_index_results(IndexSearchResultRows {
        feeds: vec![(id, index_row)],
        tracks: vec![index_track(3_000_000_000, Some("g-index"), "t1", "Track")],
        ..no_index_rows()
    });
    let lookup = RecordedLibrary::default().with_release("g-library", 7, false);

    assert_eq!(
        vm.release_kind_placement(),
        super::ReleaseKindPlacement::Subtitle
    );
    let list = rows(&vm, &lookup);
    assert_eq!(
        list[0].type_tag,
        Some(RowTypeTag {
            hollow: false,
            kind: RowTypeKind::Release,
            word: "Album".to_owned(),
        })
    );
    assert_eq!(list[0].secondary_text, "Haleen \u{b7} 2 tracks");
    assert_eq!(
        list[0].download_state.as_ref().map(|state| state.state),
        Some(ReleaseDownloadState::NotDownloaded)
    );
    assert_eq!(list[0].badge, None);
    assert_eq!(
        list[1].type_tag.as_ref().map(|tag| tag.word.as_str()),
        Some("Album")
    );
    assert_eq!(list[1].secondary_text, "HeyCitizen \u{b7} 19 tracks");
    assert_eq!(
        list[1].download_state.as_ref().map(|state| state.state),
        Some(ReleaseDownloadState::NotDownloaded),
        "an Index row still shows the quiet not-downloaded icon"
    );
    assert_eq!(list[1].badge, None);

    vm.set_tab(SearchResultsTab::Tracks);
    let tracks = rows(&vm, &lookup);
    assert_eq!(tracks[0].badge, None, "a track row shows no badge");
    assert!(!tracks[0].secondary_text.starts_with("Album"));
    assert_eq!(
        tracks[0]
            .type_tag
            .as_ref()
            .map(|tag| (tag.kind, tag.word.as_str())),
        Some((RowTypeKind::Track, "Track"))
    );

    let saved = super::SavedSearch {
        id: super::SavedSearchId(1),
        query: "haleen".to_owned(),
        name: "haleen".to_owned(),
    };
    let detail = vm.into_saved_search(&saved);
    assert_eq!(
        detail.release_kind_placement(),
        super::ReleaseKindPlacement::Badge
    );
    let detail_rows = rows(&detail, &lookup);
    assert_eq!(detail_rows[0].secondary_text, "Haleen - 2 tracks");
    assert_eq!(
        detail_rows[0].type_tag, None,
        "the saved-search page shows the kind as a badge"
    );
    assert_eq!(
        detail_rows[0].badge,
        Some(SearchRowBadge::Release(ReleaseKind::Album))
    );
    assert_eq!(detail_rows[1].secondary_text, "HeyCitizen - 19 tracks");
}

/// The merge part of R10-02, for the row image: a Library release row with
/// no image of its own takes the image of the Index row that its key
/// drops.
#[test]
fn adr_0084_search_list_merged_row_takes_the_index_image_when_the_library_has_none() {
    let local = [local_guid_track(10, 7, "g-library", "i1", "One")];
    let mut vm = SearchResultsInspectorPageVm::from_local_library_tracks(
        "q",
        &local,
        &super::ArtistSearchFacts::default(),
    );
    vm.replace_index_results(IndexSearchResultRows {
        feeds: vec![(
            2_000_000_000,
            index_release(2_000_000_000, "g-library", "Library Release")
                .1
                .with_thumbnail_href("https://example.test/index-cover.jpg"),
        )],
        ..no_index_rows()
    });
    let releases = vm.releases().rows();
    assert_eq!(releases.len(), 1, "the merged row keeps one place");
    assert_eq!(
        releases[0].thumbnail_href.as_deref(),
        Some("https://example.test/index-cover.jpg"),
        "the Library row had no image of its own, so it takes the Index image"
    );
}

/// R10-03: an Index release hit whose GUID is a Library feed with no
/// downloaded track gives a Library row with "Not downloaded".
#[test]
fn adr_0084_search_list_r10_03_index_hit_of_a_library_feed_is_a_library_row() {
    let mut vm = SearchResultsInspectorPageVm::new("q");
    vm.set_tab(SearchResultsTab::Releases);
    vm.replace_index_results(IndexSearchResultRows {
        feeds: vec![index_release(2_000_000_000, "g-stored", "Stored Release")],
        ..no_index_rows()
    });
    let lookup = RecordedLibrary::default().with_release("g-stored", 3, false);
    let rows = rows(&vm, &lookup);
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].download_state.as_ref().map(|state| state.state),
        Some(ReleaseDownloadState::NotDownloaded)
    );
    let selection_rows = vm
        .selection_rows(&lookup)
        .expect("the Releases tab selects");
    let crate::view_models::detail_selection::DetailPageRows::Releases(release_rows) =
        selection_rows
    else {
        panic!("the Releases tab gives release rows");
    };
    assert_eq!(release_rows[0].library.map(|facts| facts.feed_id), Some(3));
}

/// R10-04: a Library track and an Index hit with one `TrackKey` give one
/// track row. The Library rows come before the Index rows.
#[test]
fn adr_0084_search_list_r10_04_one_track_row_for_each_item() {
    let local = [local_guid_track(10, 7, "g1", "item-1", "One")];
    let mut vm = SearchResultsInspectorPageVm::from_local_library_tracks(
        "q",
        &local,
        &super::ArtistSearchFacts::default(),
    );
    vm.set_tab(SearchResultsTab::Tracks);
    vm.replace_index_results(IndexSearchResultRows {
        tracks: vec![
            index_track(3_000_000_000, Some("g2"), "item-2", "Two"),
            index_track(3_000_000_001, Some("g1"), "item-1", "One"),
            index_track(3_000_000_002, None, "item-3", "Three"),
        ],
        ..no_index_rows()
    });
    let lookup = RecordedLibrary::default().with_track("g1", "item-1", 10, true);
    let rows = rows(&vm, &lookup);
    assert_eq!(
        rows.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
        ["10", "index-track:g2:item-2", "index-track-guid:item-3"]
    );
    assert_eq!(
        rows[0].download_state.as_ref().unwrap().tooltip,
        "Downloaded"
    );
    assert_eq!(rows[0].badge, None, "a track row shows no badge");
}

/// R10-06: a feed row has the badge "Artist" when the Library Artists list
/// has its GUID, else "Feed". No row label or accessibility label says
/// "Publisher".
#[test]
fn adr_0084_search_list_r10_06_feed_row_badges() {
    let mut vm = SearchResultsInspectorPageVm::new("libre");
    vm.replace_index_results(IndexSearchResultRows {
        artists: vec![
            index_feed_page(
                4_000_000_000,
                "34bf795f-f551-4db1-8877-ad19aa5f89c8",
                "Sir Libre Records",
            ),
            index_feed_page(
                4_000_000_001,
                "c8ec3dba-ed28-5662-9509-094d769f9597",
                "Kolomona Myer - AKA Sir Libre",
            ),
        ],
        ..no_index_rows()
    });
    vm.set_tab(SearchResultsTab::Artists);
    let mut lookup = RecordedLibrary::default();
    lookup
        .artist_feeds
        .insert("c8ec3dba-ed28-5662-9509-094d769f9597".to_owned());
    let rows = rows(&vm, &lookup);
    assert_eq!(rows[0].badge, Some(SearchRowBadge::Feed));
    assert_eq!(rows[1].badge, Some(SearchRowBadge::Artist));
    for row in &rows {
        assert!(!row.label.contains("Publisher"));
        assert!(!row.a11y_label.contains("Publisher"));
        assert!(!row
            .badge
            .as_ref()
            .is_some_and(|badge| badge.label().contains("Publisher")));
    }
}

/// R10-06, the merge part: one feed GUID gives one row, and the Library
/// row stays.
#[test]
fn adr_0084_search_list_r10_06_one_row_for_each_feed_guid() {
    use crate::view_models::artist_identity::{name_feed_matches, NameFeedEntry};

    let facts = super::ArtistSearchFacts {
        matches: name_feed_matches([NameFeedEntry {
            feed_guid: "haleen-guid".to_owned(),
            title: Some("Haleen".to_owned()),
            keys: ["haleen".to_owned()].into_iter().collect(),
        }]),
        name_level_art: BTreeMap::new(),
        feed_images: BTreeMap::new(),
    };
    let local = [local_track(10, 1, "Feed", "One", "Haleen")];
    let mut vm = SearchResultsInspectorPageVm::from_local_library_tracks("haleen", &local, &facts);
    vm.set_tab(SearchResultsTab::Artists);
    vm.replace_index_results(IndexSearchResultRows {
        artists: vec![index_feed_page_with_facts(
            4_000_000_000,
            "haleen-guid",
            "Haleen",
            &["artist", "label"],
            0,
        )],
        ..no_index_rows()
    });
    let rows = rows(&vm, &RecordedLibrary::default());
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "artist-feed:haleen-guid");
    vm.set_tab(SearchResultsTab::Backstage);
    let backstage_rows = vm.visible_rows(&RecordedLibrary::default());
    assert_eq!(backstage_rows.len(), 1);
    assert_eq!(backstage_rows[0].id, "artist-feed:haleen-guid");
}

#[test]
fn adr_0130_merged_backstage_row_names_the_feed_page_and_role() {
    use crate::view_models::artist_identity::{name_feed_matches, NameFeedEntry};

    let facts = super::ArtistSearchFacts {
        matches: name_feed_matches([NameFeedEntry {
            feed_guid: "studio-guid".into(),
            title: Some("Studio One".into()),
            keys: ["studio one".to_owned()].into_iter().collect(),
        }]),
        ..super::ArtistSearchFacts::default()
    };
    let local = [local_track(10, 1, "Feed", "One", "Studio One")];
    let mut vm = SearchResultsInspectorPageVm::from_local_library_tracks("studio", &local, &facts);
    vm.replace_index_results(IndexSearchResultRows {
        artists: vec![index_feed_page_with_facts(
            4_000_000_000,
            "studio-guid",
            "Studio One",
            &["studio"],
            0,
        )],
        ..no_index_rows()
    });
    vm.set_tab(SearchResultsTab::Backstage);
    let rows = vm.visible_rows(&RecordedLibrary::default());
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, "artist-feed:studio-guid");
    assert_eq!(rows[0].a11y_label, "Open the feed page Studio One, Studio");
}

/// The row of a Library artist feed carries the stored channel image of
/// the feed (ADR 0084 Decision 12), the same image that the Artists list
/// shows.
#[test]
fn adr_0084_search_list_library_artist_feed_row_carries_its_image() {
    use crate::view_models::artist_identity::{name_feed_matches, NameFeedEntry};

    let matches = name_feed_matches([NameFeedEntry {
        feed_guid: "haleen-guid".to_owned(),
        title: Some("Haleen".to_owned()),
        keys: ["haleen".to_owned()].into_iter().collect(),
    }]);
    let facts = super::ArtistSearchFacts {
        matches,
        name_level_art: BTreeMap::new(),
        feed_images: BTreeMap::from([(
            "haleen-guid".to_owned(),
            "https://example.test/haleen.jpg".to_owned(),
        )]),
    };
    let local = [local_track(10, 1, "Feed", "One", "Haleen")];
    let artists = library_artist_rows(&local, &facts);
    assert_eq!(artists.len(), 1);
    assert_eq!(artists[0].id, "artist-feed:haleen-guid");
    assert_eq!(
        artists[0].thumbnail_href.as_deref(),
        Some("https://example.test/haleen.jpg")
    );
}

/// R10-07: `SearchResultTarget::from_row_id` gives the correct target for
/// each id form.
#[test]
fn adr_0084_search_list_r10_07_row_id_targets() {
    let target = SearchResultTarget::from_row_id;
    assert_eq!(
        target(SearchResultsTab::Releases, "index-feed:g1"),
        Some(SearchResultTarget::Release(ReleaseKey::FeedGuid(
            "g1".to_owned()
        )))
    );
    assert_eq!(
        target(SearchResultsTab::Releases, "42"),
        Some(SearchResultTarget::Release(ReleaseKey::LibraryFeed(42)))
    );
    assert_eq!(
        target(SearchResultsTab::Tracks, "index-track:g1:t1"),
        Some(SearchResultTarget::Track(track_key("g1", "t1")))
    );
    assert_eq!(
        target(SearchResultsTab::Tracks, "index-track-guid:t1"),
        Some(SearchResultTarget::Track(
            TrackKey::from_index_track_target(None, "t1")
        ))
    );
    assert_eq!(
        target(SearchResultsTab::Tracks, "10"),
        Some(SearchResultTarget::LibraryTrack(10))
    );
    assert_eq!(
        target(SearchResultsTab::Artists, "index-feed-page:g9"),
        Some(SearchResultTarget::FeedPage("g9".to_owned()))
    );
    assert_eq!(
        target(SearchResultsTab::Artists, "artist-feed:g8"),
        Some(SearchResultTarget::FeedPage("g8".to_owned()))
    );
    assert_eq!(
        target(SearchResultsTab::Artists, "index-artist:Survival Guide"),
        Some(SearchResultTarget::NameMatches("Survival Guide".to_owned()))
    );
    assert_eq!(
        target(SearchResultsTab::Artists, "library-artist:Haleen"),
        Some(SearchResultTarget::ArtistByName("Haleen".to_owned()))
    );
    assert_eq!(target(SearchResultsTab::Releases, "nonsense"), None);
    assert_eq!(target(SearchResultsTab::Artists, "a1"), None);
}

fn selectable_page() -> (SearchResultsInspectorPageVm, RecordedLibrary) {
    let local = [local_guid_track(10, 7, "g-library", "i1", "One")];
    let mut vm = SearchResultsInspectorPageVm::from_local_library_tracks(
        "q",
        &local,
        &super::ArtistSearchFacts::default(),
    );
    vm.set_tab(SearchResultsTab::Releases);
    vm.replace_index_results(IndexSearchResultRows {
        artists: vec![(1_000_000_000, artist(1, "Haleen"))],
        feeds: vec![index_release(2_000_000_000, "g-index", "Index Release")],
        tracks: vec![
            index_track(3_000_000_000, Some("g-index"), "t1", "Index Track"),
            index_track(3_000_000_001, None, "t2", "No Feed"),
        ],
        ..no_index_rows()
    });
    let lookup = RecordedLibrary::default()
        .with_release("g-library", 7, true)
        .with_track("g-library", "i1", 10, true);
    (vm, lookup)
}

/// R10-09: in `Normal`, no row shows a checkbox. In `Selecting`, each
/// Releases row and each Tracks row with a key shows one. The Artists tab
/// gives no header action.
#[test]
fn adr_0084_search_list_r10_09_checkboxes_follow_the_mode() {
    let (mut vm, lookup) = selectable_page();
    assert!(rows(&vm, &lookup)
        .iter()
        .all(|row| !row.selection.checkbox_visible));
    let action = vm
        .header_action(&lookup)
        .expect("Releases has a Select button");
    assert_eq!(action.label, "Select");

    vm.toggle_mode();
    assert_eq!(
        vm.header_action(&lookup).map(|action| action.label),
        Some("Done")
    );
    assert!(rows(&vm, &lookup)
        .iter()
        .all(|row| row.selection.checkbox_visible));

    vm.set_tab(SearchResultsTab::Tracks);
    vm.toggle_mode();
    let track_rows = rows(&vm, &lookup);
    assert_eq!(
        track_rows
            .iter()
            .map(|row| row.selection.checkbox_visible)
            .collect::<Vec<_>>(),
        [true, true, false],
        "an Index track with no feed GUID has no checkbox"
    );

    vm.set_tab(SearchResultsTab::Artists);
    assert!(vm.header_action(&lookup).is_none());
    assert!(vm.selection_rows(&lookup).is_none());
    assert!(rows(&vm, &lookup)
        .iter()
        .all(|row| !row.selection.checkbox_visible));
}

/// R10-10: a tab change clears the selection and gives `Normal`. The
/// arrival of the Index rows keeps a selected Library row selected.
#[test]
fn adr_0084_search_list_r10_10_tab_change_clears_and_index_arrival_keeps() {
    let local = [local_guid_track(10, 7, "g-library", "i1", "One")];
    let mut vm = SearchResultsInspectorPageVm::from_local_library_tracks(
        "q",
        &local,
        &super::ArtistSearchFacts::default(),
    );
    vm.set_tab(SearchResultsTab::Releases);
    vm.mark_index_loading();
    let lookup = RecordedLibrary::default().with_release("g-library", 7, true);
    let library_key = DetailRowKey::Release(ReleaseKey::FeedGuid("g-library".to_owned()));
    vm.toggle_row(&library_key, &lookup);
    assert_eq!(vm.selection().selected_count(), 1);

    vm.replace_index_results(IndexSearchResultRows {
        feeds: vec![
            index_release(2_000_000_000, "g-library", "Library Release"),
            index_release(2_000_000_001, "g-index", "Index Release"),
        ],
        ..no_index_rows()
    });
    assert!(vm.selection().mode().is_selecting());
    assert_eq!(vm.selection().selected_count(), 1);
    assert!(rows(&vm, &lookup)[0].selection.is_marked());

    vm.set_tab(SearchResultsTab::Tracks);
    assert!(!vm.selection().mode().is_selecting());
    assert_eq!(vm.selection().selected_count(), 0);
}

/// R10-11: the two search bars give the counts of packet 018 R18-06 for
/// recorded Library rows and Index rows.
#[test]
fn adr_0084_search_list_r10_11_bar_counts() {
    let (mut vm, lookup) = selectable_page();
    vm.select_all(&lookup);
    let bar = vm.action_bar(&lookup).expect("Selecting shows a bar");
    let label = |kind| bar.action(kind).map(|action| action.label.clone());
    assert_eq!(
        label(SelectionActionKind::Download).as_deref(),
        Some("Download 1 release")
    );
    assert_eq!(
        label(SelectionActionKind::AddToPlaylist).as_deref(),
        Some("Add 1 release to playlist")
    );
    assert_eq!(
        label(SelectionActionKind::Remove).as_deref(),
        Some("Remove 1 release\u{2026}")
    );

    vm.set_tab(SearchResultsTab::Tracks);
    vm.select_all(&lookup);
    let bar = vm.action_bar(&lookup).expect("Selecting shows a bar");
    let label = |kind| bar.action(kind).map(|action| action.label.clone());
    assert_eq!(
        label(SelectionActionKind::Download).as_deref(),
        Some("Download 1 track")
    );
    assert_eq!(
        label(SelectionActionKind::AddToPlaylist).as_deref(),
        Some("Add 1 track to playlist")
    );
    assert_eq!(
        label(SelectionActionKind::Remove).as_deref(),
        Some("Remove 1 track\u{2026}")
    );
}

/// R10-13: a result for query A after the location changed to query B
/// changes neither the rows nor the selection of query B.
#[test]
fn adr_0084_search_list_r10_13_stale_result_changes_nothing() {
    let local = [local_guid_track(10, 7, "g-library", "i1", "One")];
    let mut vm = SearchResultsInspectorPageVm::from_local_library_tracks(
        "query b",
        &local,
        &super::ArtistSearchFacts::default(),
    );
    let lookup = RecordedLibrary::default();
    let key = DetailRowKey::Release(ReleaseKey::FeedGuid("g-library".to_owned()));
    vm.toggle_row(&key, &lookup);
    let rows_before = rows(&vm, &lookup);

    let applied = vm.replace_index_results_for_query(
        "query a",
        IndexSearchResultRows {
            feeds: vec![index_release(2_000_000_000, "g-other", "Other")],
            ..no_index_rows()
        },
    );
    assert!(!applied);
    assert_eq!(rows(&vm, &lookup), rows_before);
    assert_eq!(vm.selection().selected_count(), 1);
    assert!(vm.selection().mode().is_selecting());

    assert!(vm.replace_index_results_for_query("query b", no_index_rows()));
}

/// R10-14: this packet does not change the name row label. Packet 017
/// gave the label "Releases that name <name>".
#[test]
fn adr_0084_search_list_r10_14_name_row_label_does_not_change() {
    let local = [local_track(10, 1, "Feed", "One", "Survival Guide")];
    let vm = SearchResultsInspectorPageVm::from_local_library_tracks(
        "survival guide",
        &local,
        &name_level_facts(&["survival guide"]),
    );
    let mut vm = vm;
    vm.set_tab(SearchResultsTab::Artists);
    let rows = rows(&vm, &RecordedLibrary::default());
    assert_eq!(rows[0].label, "Releases that name Survival Guide");
    assert_eq!(rows[0].badge, None, "a name row has no badge");
}

/// A click in `Normal` opens the page. In `Selecting`, a plain click
/// changes the selection and opens nothing.
#[test]
fn adr_0084_search_list_click_opens_in_normal_and_selects_in_selecting() {
    let (mut vm, lookup) = selectable_page();
    let key = DetailRowKey::Release(ReleaseKey::FeedGuid("g-index".to_owned()));
    assert!(vm.click_row(&key, DetailRowClick::Plain, &lookup));
    vm.toggle_mode();
    assert!(!vm.click_row(&key, DetailRowClick::Plain, &lookup));
    assert_eq!(vm.selection().selected_count(), 1);
}

/// Packet 010 decision D13: the empty state names the tab and the query.
/// It has no clear-filter action.
#[test]
fn adr_0084_search_list_empty_state_names_the_tab_and_the_query() {
    let mut vm = SearchResultsInspectorPageVm::new("bluegrass");
    vm.set_tab(SearchResultsTab::Releases);
    let empty = vm.empty_state().expect("no row gives an empty state");
    assert_eq!(empty.title, "No releases");
    assert_eq!(empty.secondary, "No releases matched \"bluegrass\".");
}

#[test]
fn index_loading_suppresses_empty_state() {
    let mut vm = SearchResultsInspectorPageVm::new("ambient");
    vm.mark_index_loading();
    assert!(vm.is_index_loading());
    assert!(vm.empty_state().is_none());
}

/// ADR 0089 Decision 4: the page stays on the tab All when the Index rows
/// arrive, and a tab that the curator chose stays chosen on a refresh. The
/// earlier rule that picked the first populated tab is retired.
#[test]
fn adr_0089_task_008_all_stays_until_the_curator_selects_a_tab() {
    let mut vm = SearchResultsInspectorPageVm::new("delta");
    vm.replace_index_results(IndexSearchResultRows {
        tracks: vec![index_track(3_000_000_000, Some("g"), "t", "Remote Track")],
        ..no_index_rows()
    });
    assert_eq!(vm.tab(), SearchResultsTab::All);
    assert!(vm.empty_state().is_none());

    vm.set_tab(SearchResultsTab::Artists);
    vm.replace_index_results(IndexSearchResultRows {
        feeds: vec![index_release(2_000_000_000, "g", "Second Feed")],
        ..no_index_rows()
    });
    assert_eq!(
        vm.tab(),
        SearchResultsTab::Artists,
        "explicit user tab selection must not be overwritten by remote refresh"
    );
}

/// ADR 0075 packet 047: the search page still reads a row's cached label
/// for an opening row's placeholder title.
#[test]
fn row_label_uses_cached_result_rows() {
    let mut vm = SearchResultsInspectorPageVm::new("delta");
    vm.replace_index_results(IndexSearchResultRows {
        feeds: vec![index_release(2_000_000_000, "feed-guid", "Remote Feed")],
        tracks: vec![index_track(
            3_000_000_000,
            Some("feed-guid"),
            "track-guid",
            "Remote Track",
        )],
        ..no_index_rows()
    });
    assert_eq!(
        vm.row_label(SearchResultsTab::Releases, "index-feed:feed-guid")
            .as_deref(),
        Some("Remote Feed")
    );
    assert_eq!(
        vm.row_label(SearchResultsTab::Tracks, "index-track:feed-guid:track-guid")
            .as_deref(),
        Some("Remote Track")
    );
}

#[test]
fn visible_thumbnail_hrefs_follow_the_active_tab() {
    let mut vm = SearchResultsInspectorPageVm::new("survival guide");
    vm.replace_index_results(IndexSearchResultRows {
        feeds: vec![(
            2_000_000_000,
            index_release(2_000_000_000, "g", "deathdreams")
                .1
                .with_thumbnail_href("https://example.test/deathdreams.jpg"),
        )],
        ..no_index_rows()
    });
    assert_eq!(
        vm.thumbnail_hrefs(&RecordedLibrary::default()),
        vec!["https://example.test/deathdreams.jpg".to_string()]
    );
}

/// A Library release row carries the album image of its feed, the same
/// image that the Releases list of the Library shows.
#[test]
fn adr_0084_search_list_library_release_row_carries_its_image() {
    let mut track = local_track(10, 7, "The Heycitizen Experience", "Opening", "HeyCitizen");
    track.album_image_href = Some("https://example.test/cover.jpg".to_owned());
    let vm = SearchResultsInspectorPageVm::from_local_library_tracks(
        "heycitizen",
        &[track],
        &super::ArtistSearchFacts::default(),
    );
    let releases = vm.releases().rows();
    assert_eq!(releases.len(), 1);
    assert_eq!(
        releases[0].thumbnail_href.as_deref(),
        Some("https://example.test/cover.jpg")
    );
}

/// A Library track row carries its own image. With no image of its own, it
/// falls back to the album image of its feed.
#[test]
fn adr_0084_search_list_library_track_row_carries_its_image() {
    let mut own_image = local_track(10, 7, "The Heycitizen Experience", "Opening", "HeyCitizen");
    own_image.item_guid = "opening".to_owned();
    own_image.track_image_href = Some("https://example.test/track.jpg".to_owned());
    own_image.album_image_href = Some("https://example.test/cover.jpg".to_owned());
    let mut album_only = local_track(11, 7, "The Heycitizen Experience", "Side B", "HeyCitizen");
    album_only.item_guid = "side-b".to_owned();
    album_only.album_image_href = Some("https://example.test/cover.jpg".to_owned());
    let vm = SearchResultsInspectorPageVm::from_local_library_tracks(
        "heycitizen",
        &[own_image, album_only],
        &super::ArtistSearchFacts::default(),
    );
    let tracks = vm.tracks().rows();
    assert_eq!(tracks.len(), 2);
    let track_image = tracks
        .iter()
        .find(|row| row.id == "10")
        .expect("track 10 is a row");
    assert_eq!(
        track_image.thumbnail_href.as_deref(),
        Some("https://example.test/track.jpg"),
        "the track's own image wins over the album image"
    );
    let album_image = tracks
        .iter()
        .find(|row| row.id == "11")
        .expect("track 11 is a row");
    assert_eq!(
        album_image.thumbnail_href.as_deref(),
        Some("https://example.test/cover.jpg"),
        "with no image of its own, the track row falls back to the album image"
    );
}

#[test]
fn local_library_tracks_populate_ready_rows() {
    let rows_in = [
        local_track(10, 1, "The Heycitizen Experience", "Opening", "HeyCitizen"),
        local_track(
            11,
            2,
            "HeyCitizen's Lo-Fi Hip-Hop Beats",
            "Side B",
            "HeyCitizen",
        ),
    ];
    let mut vm = SearchResultsInspectorPageVm::from_local_library_tracks(
        "heycitizen",
        &rows_in,
        &name_level_facts(&["heycitizen"]),
    );
    assert!(vm.empty_state().is_none());
    assert_eq!(vm.artists().window().total(), 1);
    assert_eq!(vm.releases().window().total(), 2);
    assert_eq!(vm.tracks().window().total(), 2);

    let lookup = RecordedLibrary::default();
    let release_rows = rows(&vm, &lookup);
    assert_eq!(
        release_rows[0].a11y_label,
        "Release: The Heycitizen Experience"
    );
    vm.set_tab(SearchResultsTab::Tracks);
    let track_rows = rows(&vm, &lookup);
    assert_eq!(track_rows[0].label, "Opening");
    assert_eq!(track_rows[0].secondary_text, "HeyCitizen");
}

/// R87-9-05 (ADR 0087 Decision 4, packet 009): the error of an older run
/// does not reach the page of a newer run. The error of the newer run
/// shows after the Library rows, and the rows stay.
#[test]
fn adr_0087_one_index_error_r87_9_05_older_run_error_does_not_reach_newer_page() {
    use crate::application::CommandError;
    let mut gate = crate::view_models::live_run::LiveRunGate::default();
    let older_generation = gate.next_run();
    let newer_generation = gate.next_run();
    assert_ne!(older_generation, newer_generation);

    let rows_in = [
        local_guid_track(10, 7, "g-haleen", "i1", "One"),
        local_guid_track(11, 8, "g-haleen-two", "i2", "Two"),
    ];
    let facts = super::ArtistSearchFacts::default();
    let mut newer =
        SearchResultsInspectorPageVm::from_local_library_tracks("haleen d", &rows_in, &facts)
            .with_run_generation(newer_generation);
    newer.set_tab(SearchResultsTab::Releases);
    assert!(newer.begin_index_run(newer_generation));

    let error = CommandError::Query("connection refused".into());
    assert!(
        !newer.set_index_error_for_run(
            older_generation,
            "haleen",
            &error,
            "http://127.0.0.1:9",
            std::time::SystemTime::UNIX_EPOCH,
        ),
        "R87-9-05: the error of an older run changes no page"
    );
    assert!(newer.index_notice().is_none());

    assert!(newer.set_index_error_for_run(
        newer_generation,
        "haleen d",
        &error,
        "http://127.0.0.1:9",
        std::time::SystemTime::UNIX_EPOCH,
    ));
    let notice = newer.index_notice().expect("the newer run shows its note");
    assert_eq!(notice.title, "Music Index search unavailable");
    assert!(newer.empty_state().is_none());
    let lookup = RecordedLibrary::default();
    assert_eq!(rows(&newer, &lookup).len(), 2, "the Library rows stay");
}

#[test]
fn index_error_surfaces_when_the_tab_has_no_rows() {
    let mut vm = SearchResultsInspectorPageVm::new("field recordings");
    vm.mark_index_loading();
    vm.set_index_error(
        &crate::application::CommandError::Query("connection refused".into()),
        "http://127.0.0.1:9",
        std::time::SystemTime::UNIX_EPOCH,
    );
    let empty = vm.empty_state().expect("index error should surface");
    assert_eq!(empty.title, "Music Index search unavailable");
    assert!(empty
        .secondary
        .contains("App could not get search results from Music Index."));
}

/// Walk of 2026-10-21: an HTTP `400` reply to the search is a query error.
/// The Library rows stay, and the Index part shows a note that names the
/// query. The note names no endpoint and no connection. The "Details" fold
/// keeps the redacted reply of the server. Packet 028 D5 gives a note for
/// a connection error too: see
/// `adr_0084_search_open_defects_r28_06_unavailable_index_gives_a_note_after_the_library_rows`.
#[test]
fn adr_0084_search_list_rejected_query_shows_a_note_with_the_library_rows() {
    use super::SearchFailureAction;
    let local = [local_guid_track(10, 7, "g-library", "i1", "One")];
    let mut vm = SearchResultsInspectorPageVm::from_local_library_tracks(
        "haleen'",
        &local,
        &super::ArtistSearchFacts::default(),
    );
    vm.set_tab(SearchResultsTab::Releases);
    vm.mark_index_loading();
    vm.set_index_error(
        &crate::application::CommandError::QueryRejected(
            "feed search failed: GET failed with HTTP 400 Bad Request: {\"error\":\"invalid search query: SQLite error: fts5: syntax error near \\\"'\\\"\"} (https://user:secret@index.test/v1/search)".into(),
        ),
        "https://user:secret@index.test",
        std::time::SystemTime::UNIX_EPOCH,
    );
    let lookup = RecordedLibrary::default();
    assert_eq!(rows(&vm, &lookup).len(), 1, "the Library row stays");
    assert!(vm.empty_state().is_none());
    let notice = vm.index_notice().expect("the Index part shows a note");
    assert_eq!(notice.title, "Music Index did not accept the query");
    assert_eq!(
        notice.secondary,
        "Music Index did not accept the query \"haleen'\". Change the query, then search again."
    );
    for forbidden in ["Edit endpoint", "Check your connection", "unavailable"] {
        assert!(!notice.secondary.contains(forbidden), "{forbidden}");
    }
    let report = vm
        .activate_failure_action(SearchFailureAction::CopyReport)
        .expect("the report stays available");
    assert!(report.contains("fts5: syntax error"));
    assert!(!report.contains("secret"));

    let mut no_rows = SearchResultsInspectorPageVm::new("haleen'");
    no_rows.set_tab(SearchResultsTab::Releases);
    no_rows.set_index_error(
        &crate::application::CommandError::QueryRejected("HTTP 400".into()),
        "https://index.test",
        std::time::SystemTime::UNIX_EPOCH,
    );
    assert!(
        no_rows.index_notice().is_none(),
        "a tab with no rows shows the empty state"
    );
    let empty = no_rows
        .empty_state()
        .expect("the empty state shows the note");
    assert_eq!(empty.title, "Music Index did not accept the query");
}

/// R28-06 (packet 028 D5): with Library rows and an unavailable
/// `MusicIndex`, the view model gives the rows and a failure note after
/// them. The note names `MusicIndex` and keeps the "Details" fold. With no
/// Library rows, the view model gives the present empty state and no note.
#[test]
fn adr_0084_search_open_defects_r28_06_unavailable_index_gives_a_note_after_the_library_rows() {
    use super::SearchFailureAction;
    let local = [local_guid_track(10, 7, "g-library", "i1", "One")];
    let mut vm = SearchResultsInspectorPageVm::from_local_library_tracks(
        "hey",
        &local,
        &super::ArtistSearchFacts::default(),
    );
    vm.set_tab(SearchResultsTab::Releases);
    vm.mark_index_loading();
    vm.set_index_error(
        &crate::application::CommandError::Query("connection refused".into()),
        "http://127.0.0.1:9",
        std::time::SystemTime::UNIX_EPOCH,
    );
    let lookup = RecordedLibrary::default();
    assert_eq!(rows(&vm, &lookup).len(), 1, "the Library row stays");
    assert!(vm.empty_state().is_none());
    let notice = vm.index_notice().expect("the Index part shows a note");
    assert_eq!(notice.title, "Music Index search unavailable");
    assert!(notice
        .secondary
        .contains("App could not get search results from Music Index."));
    let failure = notice.failure.as_ref().expect("the note keeps its report");
    assert_eq!(
        failure.action(SearchFailureAction::ToggleDetails).label,
        "Details"
    );

    let mut no_rows = SearchResultsInspectorPageVm::new("hey");
    no_rows.set_tab(SearchResultsTab::Releases);
    no_rows.mark_index_loading();
    no_rows.set_index_error(
        &crate::application::CommandError::Query("connection refused".into()),
        "http://127.0.0.1:9",
        std::time::SystemTime::UNIX_EPOCH,
    );
    assert!(no_rows.index_notice().is_none());
    assert_eq!(
        no_rows.empty_state().map(|empty| empty.title.as_str()),
        Some("Music Index search unavailable")
    );
}

/// R28-03 (packet 028 D2): the view model gives the index of the focused
/// row among all the rows of the active tab. A row with no key counts,
/// because it is a child of the scroll container too. A tab change and the
/// Artists tab give no index.
#[test]
fn adr_0084_search_open_defects_r28_03_focused_row_index_counts_each_row() {
    use crate::view_models::list_selection::FocusStep;
    let local = [local_guid_track(10, 7, "g-library", "i1", "One")];
    let mut vm = SearchResultsInspectorPageVm::from_local_library_tracks(
        "q",
        &local,
        &super::ArtistSearchFacts::default(),
    );
    vm.replace_index_results(IndexSearchResultRows {
        tracks: vec![
            index_track(3_000_000_000, None, "t2", "No Feed"),
            index_track(3_000_000_001, Some("g-index"), "t1", "Index Track"),
        ],
        ..no_index_rows()
    });
    let lookup = RecordedLibrary::default().with_track("g-library", "i1", 10, true);
    vm.set_tab(SearchResultsTab::Tracks);
    assert_eq!(vm.focused_row_index(&lookup), None);

    vm.move_focus(FocusStep::Home, &lookup);
    assert_eq!(vm.focused_row_index(&lookup), Some(0));
    vm.move_focus(FocusStep::Down, &lookup);
    assert_eq!(
        vm.focused_row_index(&lookup),
        Some(2),
        "the row with no key is the child at index 1"
    );

    vm.set_tab(SearchResultsTab::Releases);
    assert_eq!(vm.focused_row_index(&lookup), None);
    vm.set_tab(SearchResultsTab::Artists);
    assert_eq!(vm.focused_row_index(&lookup), None);
}

#[test]
fn adr_0066_search_failure_disclosure_resets_on_retry() {
    use super::SearchFailureAction;
    let mut vm = SearchResultsInspectorPageVm::new("runtime-retry");
    vm.set_index_error(
        &crate::application::CommandError::Query("connection refused".into()),
        "http://127.0.0.1:9",
        std::time::SystemTime::UNIX_EPOCH,
    );
    let report = vm
        .activate_failure_action(SearchFailureAction::CopyReport)
        .unwrap();
    vm.activate_failure_action(SearchFailureAction::ToggleDetails);
    assert_eq!(
        vm.empty_state()
            .unwrap()
            .failure
            .as_ref()
            .unwrap()
            .visible_report(),
        Some(report.as_str())
    );
    vm.mark_index_loading();
    assert!(vm.empty_state().is_none());
    assert_eq!(
        vm.activate_failure_action(SearchFailureAction::CopyReport),
        None
    );
    vm.set_index_error(
        &crate::application::CommandError::Query("another failure".into()),
        "http://127.0.0.1:9",
        std::time::SystemTime::UNIX_EPOCH,
    );
    assert!(vm
        .empty_state()
        .unwrap()
        .failure
        .as_ref()
        .unwrap()
        .visible_report()
        .is_none());
}

/// ADR 0075 packet 047, Required Change 3: the loading state names the
/// entity kind, and it carries no feed or track detail.
#[test]
fn index_detail_display_loading_names_the_kind_and_carries_no_detail() {
    let detail =
        super::IndexDetailDisplay::loading(IndexDetailKind::Release, "feed-guid", "Monster");

    assert_eq!(detail.kind, IndexDetailKind::Release);
    assert_eq!(detail.id, "feed-guid");
    assert!(detail.secondary_text.contains("release"));
    assert!(detail.feed.is_none());
    assert!(detail.track.is_none());
}

/// The failed state reports the already-readable detail the app layer
/// supplied. It carries no transport error of its own.
#[test]
fn index_detail_display_failed_reports_the_supplied_detail() {
    let detail = super::IndexDetailDisplay::failed(
        IndexDetailKind::Track,
        "track-guid",
        "Monster",
        "connection refused",
    );

    assert_eq!(detail.kind, IndexDetailKind::Track);
    assert!(detail.secondary_text.contains("connection refused"));
    assert!(detail.track.is_none());
}

/// The loaded state carries the fetched feed or track, and it reports no
/// stale label or secondary text of its own; the caller reads the
/// attached view.
#[test]
fn index_detail_display_loaded_feed_and_track_carry_the_fetched_view() {
    let feed_detail = super::IndexDetailDisplay::loaded_feed(
        FeedView {
            title: Some("Monster".to_string()),
            ..FeedView::default()
        },
        "feed-guid",
    );
    assert_eq!(feed_detail.kind, IndexDetailKind::Release);
    assert_eq!(
        feed_detail
            .feed
            .as_ref()
            .and_then(|feed| feed.title.clone()),
        Some("Monster".to_string())
    );

    let track_detail = super::IndexDetailDisplay::loaded_track(remote_track(), "track-guid");
    assert_eq!(track_detail.kind, IndexDetailKind::Track);
    assert_eq!(
        track_detail.track.as_ref().map(|track| track.track_number),
        Some(Some(7))
    );
}

/// The artist facts of a Library with a name level release for each of
/// `keys`, and no artist feed.
fn name_level_facts(keys: &[&str]) -> super::ArtistSearchFacts {
    super::ArtistSearchFacts {
        matches: crate::view_models::artist_identity::NameFeedMatches::default(),
        name_level_art: keys
            .iter()
            .map(|key| ((*key).to_owned(), artist_entity_color()))
            .collect(),
        feed_images: BTreeMap::new(),
    }
}

/// The logo frame art of a name with no Library image.
fn artist_entity_color() -> CollectionArtVm {
    CollectionArtVm::EntityColor(CollectionKind::Artist)
}

/// R28-04 (packet 028 D3): a Library name row of search carries the logo
/// frame art of its Library releases, the art of its Artists list row. It
/// shows no thumbnail, and an Index row of the same name does not change
/// that art.
#[test]
fn adr_0084_search_open_defects_r28_04_library_name_row_carries_the_artists_list_art() {
    use crate::view_models::library::name_level_art;
    use crate::view_models::name_level_page::NameLevelLibraryRelease;

    let release = |title: &str, image: &str, newest: i64| NameLevelLibraryRelease {
        release_key: None,
        feed_guid: None,
        title: title.to_owned(),
        image_url: Some(image.to_owned()),
        artist_text: "Matt Finlay".to_owned(),
        kind: crate::view_models::release_kind::ReleaseKind::Album,
        newest_date: Some(newest),
        in_library: true,
    };
    let members = [
        release("Old", "https://example.test/old.png", 1),
        release("New", "https://example.test/new.png", 2),
    ];
    let art = name_level_art(&members);
    assert_eq!(
        art,
        CollectionArtVm::resolve(
            None,
            [
                "https://example.test/new.png",
                "https://example.test/old.png"
            ],
            CollectionKind::Artist,
        ),
        "the newest image comes first"
    );
    let facts = super::ArtistSearchFacts {
        matches: crate::view_models::artist_identity::NameFeedMatches::default(),
        name_level_art: BTreeMap::from([("matt finlay".to_owned(), art.clone())]),
        feed_images: BTreeMap::new(),
    };
    let local = [local_track(10, 1, "Feed", "One", "Matt Finlay")];
    let mut vm = SearchResultsInspectorPageVm::from_local_library_tracks("q", &local, &facts);
    vm.replace_index_results(IndexSearchResultRows {
        artists: vec![(
            1_000_000_000,
            ArtistResultDisplay::new("index-artist:Matt Finlay", "Matt Finlay")
                .with_thumbnail_href("https://example.test/index.png"),
        )],
        ..no_index_rows()
    });
    vm.set_tab(SearchResultsTab::Artists);
    let visible = rows(&vm, &RecordedLibrary::default());
    assert_eq!(
        visible.len(),
        1,
        "the Index name row merges into the Library row"
    );
    assert_eq!(visible[0].id, "library-artist:Matt Finlay");
    assert_eq!(
        visible[0].art.as_ref().map(|row_art| &row_art.art),
        Some(&art)
    );
    assert_eq!(visible[0].thumbnail_href, None);
}

/// R30-17 (ADR 0084 Decision 12, task 030 decision D11): a Library name row
/// of search gives its art with the artist frame kind.
#[test]
fn adr_0084_music_open_defects_r30_17_name_row_art_has_artist_kind() {
    let mut row = ArtistResultDisplay::new("library-artist:Matt Finlay", "Matt Finlay");
    row.art = Some(CollectionArtVm::EntityColor(CollectionKind::Artist));
    let vm =
        super::rows::artist_row_vm(&row, SearchResultsTab::Artists, &RecordedLibrary::default());
    let art = vm.art.expect("a name row with art");
    assert_eq!(art.kind, CollectionKind::Artist);
    assert_eq!(
        art.art,
        CollectionArtVm::EntityColor(CollectionKind::Artist)
    );
}

/// The artist rows of the Library search for `rows` with `facts`.
fn library_artist_rows(
    rows: &[crate::db::TrackRow],
    facts: &super::ArtistSearchFacts,
) -> Vec<super::ArtistResultDisplay> {
    let vm = SearchResultsInspectorPageVm::from_local_library_tracks("q", rows, facts);
    vm.artists().rows()
}

/// R17-15: a search artist row of a `NoFeed` name with Library members has
/// the label "Releases that name Survival Guide", an equal accessibility
/// label, and no secondary text.
#[test]
fn adr_0084_name_level_r17_15_library_name_row_text() {
    let rows = [
        local_track(10, 1, "Feed", "One", "Survival Guide"),
        local_track(11, 1, "Feed", "Two", "survival  guide"),
    ];
    let artists = library_artist_rows(&rows, &name_level_facts(&["survival guide"]));
    assert_eq!(artists.len(), 1, "two texts of one key give one row");
    assert_eq!(artists[0].label, "Releases that name Survival Guide");
    assert_eq!(artists[0].a11y_label, artists[0].label);
    assert_eq!(artists[0].secondary_text, "");
    assert_eq!(artists[0].id, "library-artist:Survival Guide");
}

/// R17-28: a `MatchedFeed` name gives no name row. It gives one feed row
/// with the feed title, its accessibility label and the feed page target.
/// Two names that match one feed give one feed row.
#[test]
fn adr_0084_name_level_r17_28_matched_name_gives_the_feed_row() {
    use crate::view_models::artist_identity::{name_feed_matches, NameFeedEntry};

    let matches = name_feed_matches([NameFeedEntry {
        feed_guid: "haleen-guid".to_owned(),
        title: Some("Haleen".to_owned()),
        keys: ["haleen".to_owned(), "haleen music".to_owned()]
            .into_iter()
            .collect(),
    }]);
    let facts = super::ArtistSearchFacts {
        matches,
        name_level_art: BTreeMap::from([("haleen".to_owned(), artist_entity_color())]),
        feed_images: BTreeMap::new(),
    };
    let rows = [
        local_track(10, 1, "Feed", "One", "Haleen"),
        local_track(11, 2, "Feed", "Two", "Haleen Music"),
    ];
    let artists = library_artist_rows(&rows, &facts);
    assert_eq!(artists.len(), 1);
    assert_eq!(artists[0].id, "artist-feed:haleen-guid");
    assert_eq!(artists[0].label, "Haleen");
    assert_eq!(artists[0].a11y_label, "Open the artist page Haleen");
}

/// R17-29, the Library part: a `NoFeed` name with no Library member of the
/// name level gives no row.
#[test]
fn adr_0084_name_level_r17_29_name_with_no_member_gives_no_row() {
    let rows = [local_track(10, 1, "Feed", "One", "Nobody")];
    assert!(library_artist_rows(&rows, &name_level_facts(&[])).is_empty());
}

/// R17-14, the search part: the two name row ids open the name level page
/// of the key of their text for `NoFeed`, and the feed page for
/// `MatchedFeed`. A feed row id opens its feed page.
#[test]
fn adr_0084_name_level_r17_14_search_row_destinations() {
    use crate::view_models::artist_identity::{
        name_feed_matches, ArtistNameDestination, ArtistNameKey, NameFeedEntry,
    };

    let matches = name_feed_matches([NameFeedEntry {
        feed_guid: "haleen-guid".to_owned(),
        title: Some("Haleen".to_owned()),
        keys: ["haleen".to_owned()].into_iter().collect(),
    }]);
    let destination = |id: &str| {
        SearchResultTarget::from_row_id(SearchResultsTab::Artists, id)?.artist_destination(&matches)
    };
    for prefix in ["index-artist:", "library-artist:"] {
        assert_eq!(
            destination(&format!("{prefix}Survival Guide")),
            Some(ArtistNameDestination::NameLevel(ArtistNameKey::from_text(
                "Survival Guide"
            )))
        );
        assert_eq!(
            destination(&format!("{prefix}HALEEN")),
            Some(ArtistNameDestination::FeedPage("haleen-guid".to_owned()))
        );
    }
    assert_eq!(
        destination("artist-feed:haleen-guid"),
        Some(ArtistNameDestination::FeedPage("haleen-guid".to_owned()))
    );
    assert_eq!(destination("a1"), None);
}

/// A `MusicIndex` feed row with the link facts of one recorded row of
/// `GET /v1/search?type=publisher&include=link_facts` of 2026-10-21 (ADR
/// 0084 packet 029).
fn index_feed_page_with_facts(
    id: SearchResultItemId,
    guid: &str,
    label: &str,
    agreed_roles: &[&str],
    first_named_count: i64,
) -> (SearchResultItemId, ArtistResultDisplay) {
    let (id, mut row) = index_feed_page(id, guid, label);
    let roles: Vec<String> = agreed_roles.iter().map(|role| (*role).to_owned()).collect();
    row.set_feed_link_facts(Some(roles), Some(first_named_count));
    (id, row)
}

/// The recorded feed rows of packet 029 "Live API facts", in one Artists
/// tab.
fn recorded_link_fact_rows() -> SearchResultsInspectorPageVm {
    let mut vm = SearchResultsInspectorPageVm::new("libre");
    vm.replace_index_results(IndexSearchResultRows {
        artists: vec![
            index_feed_page_with_facts(
                4_000_000_000,
                "34bf795f-f551-4db1-8877-ad19aa5f89c8",
                "Sir Libre Records",
                &["label"],
                0,
            ),
            index_feed_page_with_facts(
                4_000_000_001,
                "c8ec3dba-ed28-5662-9509-094d769f9597",
                "Kolomona Myer - AKA Sir Libre",
                &[],
                1,
            ),
            index_feed_page_with_facts(
                4_000_000_002,
                "fe80a515-2826-4a46-aa37-b27f38d3c30f",
                "Haleen",
                &[],
                38,
            ),
            index_feed_page_with_facts(
                4_000_000_003,
                "64569161-a8f7-52e5-8aae-9e0385043149",
                "Haleen",
                &[],
                56,
            ),
            index_feed_page_with_facts(
                4_000_000_004,
                "8a106e41-c54d-451e-9f35-a8834b62fe0e",
                "HeyCitizen",
                &["artist", "author", "host", "label", "producer"],
                2,
            ),
            index_feed_page_with_facts(
                4_000_000_005,
                "a31f362c-d40b-5f56-ae2c-4ef9c548db9d",
                "TJ Wong",
                &[],
                0,
            ),
        ],
        ..no_index_rows()
    });
    vm
}

/// ADR 0126 Decision 11.8: inferred search rows show a hollow artist type and level words.
/// Stated artists and other feeds keep their type words.
#[test]
fn adr_0084_search_link_facts_r29_07_badge_sequence() {
    let mut vm = recorded_link_fact_rows();
    assert_eq!(vm.tab(), SearchResultsTab::All);
    vm.set_tab(SearchResultsTab::Artists);
    let artist_rows = rows(&vm, &RecordedLibrary::default());
    let labels: Vec<(&str, &str)> = artist_rows
        .iter()
        .map(|row| {
            (
                row.label.as_str(),
                row.badge
                    .as_ref()
                    .map(SearchRowBadge::label)
                    .or_else(|| row.type_tag.as_ref().map(|tag| tag.word.as_str()))
                    .unwrap_or(""),
            )
        })
        .collect();
    assert_eq!(
        labels,
        [
            (
                "Kolomona Myer - AKA Sir Libre",
                "Artist \u{b7} role from the release"
            ),
            ("Haleen", "Artist \u{b7} role from the release"),
            ("Haleen", "Artist \u{b7} role from the release"),
            ("HeyCitizen", "Artist · Label · Producer · Host · Author"),
            ("TJ Wong", "Feed"),
        ],
        "the Artists tab includes the feed with artist and other roles"
    );
    vm.set_tab(SearchResultsTab::Backstage);
    let label_rows = rows(&vm, &RecordedLibrary::default());
    assert_eq!(label_rows.len(), 2);
    assert_eq!(label_rows[1].label, "HeyCitizen");
    assert_eq!(
        label_rows[0].badge,
        Some(SearchRowBadge::Roles(RoleLabel {
            text: "Label".to_owned(),
            role: Some(KnownRole::Label),
            dot: RowDot::Role(KnownRole::Label),
        }))
    );
    assert_eq!(
        label_rows[0].a11y_label,
        "Open the feed page Sir Libre Records, Label"
    );
    vm.set_tab(SearchResultsTab::All);
    let all_rows = rows(&vm, &RecordedLibrary::default());
    for row in &all_rows {
        let word = if let Some(tag) = &row.type_tag {
            assert!(tag.hollow);
            assert_eq!(tag.word, "Artist \u{b7} role from the release");
            tag.word.as_str()
        } else {
            row.badge.as_ref().expect("a feed row has a badge").label()
        };
        assert!(
            row.a11y_label.ends_with(&format!(", {word}")),
            "{}",
            row.a11y_label
        );
        for word in ["Publisher", "publisher", "Unverified"] {
            assert!(!row.label.contains(word), "{}", row.label);
            assert!(!row.secondary_text.contains(word), "{}", row.secondary_text);
            assert!(!row.a11y_label.contains(word), "{}", row.a11y_label);
            if let Some(badge) = &row.badge {
                assert!(!badge.label().contains(word), "{}", badge.label());
            }
        }
    }
}

/// ADR 0126 Decision 11.2 includes other agreed roles in the search badge.
#[test]
fn adr_0126_search_badge_lists_another_agreed_role_after_known_roles() {
    let mut vm = SearchResultsInspectorPageVm::new("label");
    vm.replace_index_results(IndexSearchResultRows {
        artists: vec![index_feed_page_with_facts(
            4_000_000_000,
            "label-guid",
            "A Label",
            &["producer", "recordLabel", "label"],
            0,
        )],
        ..no_index_rows()
    });
    let rows = rows(&vm, &RecordedLibrary::default());
    assert_eq!(
        rows[0].badge,
        Some(SearchRowBadge::Roles(RoleLabel {
            text: "Label · Producer · Recordlabel".to_owned(),
            role: Some(KnownRole::Label),
            dot: RowDot::Role(KnownRole::Label),
        }))
    );
}

/// ADR 0126 Decision 11.2 gives the search badge the first known role for its dot.
#[test]
fn adr_0126_search_badge_uses_the_first_known_role_for_the_dot() {
    let mut vm = SearchResultsInspectorPageVm::new("ph");
    vm.replace_index_results(IndexSearchResultRows {
        artists: vec![index_feed_page_with_facts(
            4_000_000_000,
            "phafe-guid",
            "Ph@fe",
            &["host", "label", "studio"],
            0,
        )],
        ..no_index_rows()
    });
    let rows = rows(&vm, &RecordedLibrary::default());
    assert_eq!(
        rows[0].badge,
        Some(SearchRowBadge::Roles(RoleLabel {
            text: "Label · Host · Studio".to_owned(),
            role: Some(KnownRole::Label),
            dot: RowDot::Role(KnownRole::Label),
        }))
    );
}

/// Musicindex ADR 0158 R-AGREED-1: each value of `agreed_roles` is one role, and
/// a role can hold a space. "record label" is not the known role `label`, and
/// "artist label" does not give the role `artist`.
#[test]
fn adr_0126_an_agreed_role_with_a_space_is_one_role() {
    for (roles, text) in [
        (&["record label", "zine"][..], "Record label · Zine"),
        (&["record label"][..], "Record label"),
        (&["artist label"][..], "Artist label"),
    ] {
        let mut vm = SearchResultsInspectorPageVm::new("record");
        vm.replace_index_results(IndexSearchResultRows {
            artists: vec![index_feed_page_with_facts(
                4_000_000_000,
                "record-label-guid",
                "A Feed",
                roles,
                0,
            )],
            ..no_index_rows()
        });
        let lookup = RecordedLibrary::default();
        vm.set_tab(SearchResultsTab::Artists);
        assert!(vm.visible_items(&lookup).is_empty(), "{roles:?}");

        vm.set_tab(SearchResultsTab::Backstage);
        let items = vm.visible_items(&lookup);
        let [super::SearchResultItemVm::Row(row)] = items.as_slice() else {
            panic!("Backstage must contain one feed row for {roles:?}");
        };
        assert_eq!(
            row.badge,
            Some(SearchRowBadge::Roles(RoleLabel {
                text: text.to_owned(),
                role: None,
                dot: RowDot::Neutral,
            })),
            "{roles:?}"
        );
    }
}

/// ADR 0126 Decision 4 places a feed with only the studio role in Backstage.
#[test]
fn adr_0126_studio_feed_is_backstage_with_a_neutral_dot() {
    let mut vm = SearchResultsInspectorPageVm::new("Phafe");
    vm.replace_index_results(IndexSearchResultRows {
        artists: vec![index_feed_page_with_facts(
            4_000_000_000,
            "studio-guid",
            "Phafe Studio",
            &["studio"],
            0,
        )],
        ..no_index_rows()
    });
    let lookup = RecordedLibrary::default();
    vm.set_tab(SearchResultsTab::Artists);
    assert!(vm.visible_items(&lookup).is_empty());

    vm.set_tab(SearchResultsTab::Backstage);
    let items = vm.visible_items(&lookup);
    let [super::SearchResultItemVm::Row(row)] = items.as_slice() else {
        panic!("Backstage must contain one feed row");
    };
    assert_eq!(row.tab, SearchResultsTab::Backstage);
    assert_eq!(
        row.badge,
        Some(SearchRowBadge::Roles(RoleLabel {
            text: "Studio".to_owned(),
            role: None,
            dot: RowDot::Neutral,
        }))
    );
    assert_eq!(
        SearchResultTarget::from_row_id(row.tab, &row.id),
        Some(SearchResultTarget::FeedPage("studio-guid".to_owned()))
    );
}

/// ADR 0126 Decision 4 gives a feed with the artist and label roles one row in All.
#[test]
fn adr_0126_artist_and_label_feed_counts_in_both_tabs_and_appears_once_in_all() {
    let mut vm = SearchResultsInspectorPageVm::new("artist");
    vm.replace_index_results(IndexSearchResultRows {
        artists: vec![index_feed_page_with_facts(
            4_000_000_000,
            "artist-label-guid",
            "Artist and label",
            &["artist", "label"],
            0,
        )],
        ..no_index_rows()
    });

    let lookup = RecordedLibrary::default();
    for (tab, row_tab) in [
        (SearchResultsTab::All, SearchResultsTab::Artists),
        (SearchResultsTab::Artists, SearchResultsTab::Artists),
        (SearchResultsTab::Backstage, SearchResultsTab::Backstage),
    ] {
        vm.set_tab(tab);
        assert_eq!(vm.tab_count(tab).count, 1);
        let items = vm.visible_items(&lookup);
        let rows: Vec<_> = items
            .iter()
            .filter_map(|item| match item {
                super::SearchResultItemVm::Row(row) => Some(row),
                _ => None,
            })
            .collect();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].tab, row_tab);
        assert_eq!(
            rows[0].badge.as_ref().map(SearchRowBadge::label),
            Some("Artist · Label")
        );
    }
}

/// A Library feed keeps its agreed role. A feed with no link fact shows "Feed".
#[test]
fn adr_0084_search_link_facts_r29_08_library_feed_keeps_its_role_word() {
    let mut vm = SearchResultsInspectorPageVm::new("libre");
    vm.set_tab(SearchResultsTab::Backstage);
    vm.replace_index_results(IndexSearchResultRows {
        artists: vec![
            index_feed_page_with_facts(
                4_000_000_000,
                "34bf795f-f551-4db1-8877-ad19aa5f89c8",
                "Sir Libre Records",
                &["label"],
                0,
            ),
            index_feed_page(4_000_000_001, "no-facts-guid", "No Facts"),
        ],
        ..no_index_rows()
    });
    let mut lookup = RecordedLibrary::default();
    lookup
        .artist_feeds
        .insert("34bf795f-f551-4db1-8877-ad19aa5f89c8".to_owned());
    let label_rows = rows(&vm, &lookup);
    assert_eq!(
        label_rows.len(),
        1,
        "the Backstage tab holds the label feed only"
    );
    assert_eq!(
        label_rows[0].badge,
        Some(SearchRowBadge::Roles(RoleLabel {
            text: "Label".to_owned(),
            role: Some(KnownRole::Label),
            dot: RowDot::Role(KnownRole::Label),
        })),
        "a stated label role gives its word, not Artist (ADR 0085 Decision 7)"
    );
    assert_eq!(
        label_rows[0].a11y_label,
        "Open the feed page Sir Libre Records, Label"
    );
    vm.set_tab(SearchResultsTab::Artists);
    let artist_rows = rows(&vm, &lookup);
    assert_eq!(artist_rows[0].badge, Some(SearchRowBadge::Feed));
    assert_eq!(
        artist_rows[0].a11y_label,
        "Open the feed page No Facts, Feed"
    );
}

/// Gives `vm` the note of `text`, as the dispatcher does for a plan that
/// skips the Index part (musicindex ADR 0052 R-QUERY-8, ADR 0091).
fn set_note_of(vm: &mut SearchResultsInspectorPageVm, text: &str) {
    let query = crate::view_models::search_query::SearchQuery::parse(text);
    let plan = super::IndexSearchPlan::for_query(&query);
    assert!(
        matches!(plan, super::IndexSearchPlan::Skip(_)),
        "{text} must skip the Index part"
    );
    vm.set_index_skipped(&query, &plan);
}

/// R87-2-24: a skipped Index part with an excluded field that the Index
/// cannot apply gives the note of ADR 0087 Decision 5. A tab with Library
/// rows gives it through `index_notice`. An empty tab gives it through
/// `empty_state`. The page shows no loading rows.
#[test]
fn adr_0087_library_fields_r87_2_24_unsupported_skip_gives_the_note() {
    let text = "haleen -after:2026-10-01";
    let local = [local_guid_track(10, 7, "g-library", "i1", "One")];
    let mut vm = SearchResultsInspectorPageVm::from_local_library_tracks(
        text,
        &local,
        &super::ArtistSearchFacts::default(),
    );
    vm.set_tab(SearchResultsTab::Releases);

    set_note_of(&mut vm, text);

    assert!(!vm.is_index_loading());
    assert!(vm.empty_state().is_none());
    let notice = vm.index_notice().expect("the tab with rows shows the note");
    assert_eq!(notice.title, "Music Index cannot exclude after: yet");
    assert_eq!(
        notice.secondary,
        "Remove the - from the field. The Library rows show."
    );
    assert!(notice.failure.is_none());

    let mut empty = SearchResultsInspectorPageVm::new("zzzz -kind:ep");
    empty.set_tab(SearchResultsTab::Releases);
    set_note_of(&mut empty, "zzzz -kind:ep");
    assert!(empty.index_notice().is_none());
    let state = empty.empty_state().expect("the empty tab shows the note");
    assert_eq!(state.title, "Music Index cannot exclude kind: yet");
    assert_eq!(state.secondary, "Remove the - from the field.");
    assert!(!empty.is_index_loading());
}

/// R87-2-26: a query with exclusions only gives the note of the crate cause
/// `ExclusionsOnly` (musicindex ADR 0049 R-QUERY-6, ADR 0087 Decision 5). The
/// note says that `MusicIndex` needs a word or a field, and that the Library rows
/// show. A tab with no rows shows the note as its empty state.
#[test]
fn adr_0087_library_fields_r87_2_26_exclusions_only_gives_the_note() {
    let text = "-remix";
    let local = [local_guid_track(10, 7, "g-library", "i1", "One")];
    let mut vm = SearchResultsInspectorPageVm::from_local_library_tracks(
        text,
        &local,
        &super::ArtistSearchFacts::default(),
    );
    vm.set_tab(SearchResultsTab::Releases);

    set_note_of(&mut vm, text);

    assert!(!vm.is_index_loading());
    assert!(vm.empty_state().is_none());
    let notice = vm.index_notice().expect("the tab with rows shows the note");
    assert_eq!(
        notice.title,
        "Music Index needs a word or a field to search for"
    );
    assert_eq!(
        notice.secondary,
        "Add a word, a phrase or a field. The Library rows show."
    );
    assert!(notice.failure.is_none());

    let mut empty = SearchResultsInspectorPageVm::new(text);
    empty.set_tab(SearchResultsTab::Releases);
    set_note_of(&mut empty, text);
    assert!(empty.index_notice().is_none());
    let state = empty.empty_state().expect("the empty tab shows the note");
    assert_eq!(
        state.title,
        "Music Index needs a word or a field to search for"
    );
    assert_eq!(state.secondary, "Add a word, a phrase or a field.");
    assert!(!empty.is_index_loading());
}

/// ADR 0091 step 2, Stophammer ADR 0084: the Index order of a page follows
/// the sort that the person selected. A page with no selected sort keeps
/// relevance. The reversed state counts only where the page reverses, so an
/// All page sends no `reverse` (musicindex ADR 0043 R-LIST-7 items 9 and 10).
/// A pause after a typed change is a live run.
#[test]
fn adr_0091_step2_index_order_follows_the_selected_sort() {
    use super::search_run::IndexRun;
    use crate::view_models::list_page::ListSort;

    let mut all = SearchResultsInspectorPageVm::new("haleen");
    assert_eq!(all.index_order(), super::IndexOrder::Relevance);
    all.set_list_sort(ListSort::Newest);
    assert_eq!(
        all.index_order(),
        super::IndexOrder::Date { reverse: false }
    );
    all.set_list_sort(ListSort::AToZ);
    assert_eq!(
        all.index_order(),
        super::IndexOrder::Name { reverse: false }
    );
    all.set_list_reversed(true);
    assert_eq!(
        all.index_order(),
        super::IndexOrder::Name { reverse: false }
    );

    let mut local = SearchResultsInspectorPageVm::new("haleen in:library");
    local.set_list_sort(ListSort::AToZ);
    local.set_list_reversed(true);
    assert_eq!(
        local.index_order(),
        super::IndexOrder::Name { reverse: true }
    );

    assert_eq!(super::SearchRunTrigger::Pause.index_run(), IndexRun::Live);
    assert_eq!(
        super::SearchRunTrigger::Command.index_run(),
        IndexRun::Command
    );
}

/// R87-2-25: `Conflict` gives the empty state "No results" with the text of
/// the crate. `LibraryOnly` gives no note, because the Library rows show.
#[test]
fn adr_0087_library_fields_r87_2_25_conflict_and_library_only_states() {
    let mut conflict = SearchResultsInspectorPageVm::new("haleen in:index is:ready");
    conflict.set_tab(SearchResultsTab::Releases);
    set_note_of(&mut conflict, "haleen in:index is:ready");
    let state = conflict.empty_state().expect("a conflict shows no rows");
    assert_eq!(state.title, "No results");
    assert_eq!(
        state.secondary,
        "The search asks for the Library and for Music Index only. Remove one of the fields."
    );
    assert!(conflict.index_notice().is_none());

    let local = [local_guid_track(10, 7, "g-library", "i1", "One")];
    let text = "haleen is:ready";
    let mut with_rows = SearchResultsInspectorPageVm::from_local_library_tracks(
        text,
        &local,
        &super::ArtistSearchFacts::default(),
    );
    with_rows.set_tab(SearchResultsTab::Releases);
    set_note_of(&mut with_rows, text);
    assert!(with_rows.index_notice().is_none());
    assert!(with_rows.empty_state().is_none());
    assert!(!with_rows.is_index_loading());

    let mut empty = SearchResultsInspectorPageVm::new(text);
    empty.set_tab(SearchResultsTab::Releases);
    set_note_of(&mut empty, text);
    let state = empty.empty_state().expect("an empty tab");
    assert_eq!(state.title, "No releases");
    assert_eq!(state.secondary, "No releases matched \"haleen is:ready\".");
}

/// R87-2-26: the Releases tab and the Artists tab read `releases`. The
/// Tracks tab reads `tracks`.
#[test]
fn adr_0087_library_fields_r87_2_26_tabs_read_their_own_rows() {
    let rows = super::LibrarySearchRows {
        releases: vec![local_track(1, 11, "Release Feed", "Release Track", "Ada")],
        tracks: vec![local_track(2, 22, "Track Feed", "Own Track", "Bea")],
        matched_count: 2,
    };

    let art = CollectionArtVm::EntityColor(CollectionKind::Artist);
    let facts = super::ArtistSearchFacts {
        name_level_art: BTreeMap::from([
            (name_sort_key("Ada"), art.clone()),
            (name_sort_key("Bea"), art),
        ]),
        ..super::ArtistSearchFacts::default()
    };
    let vm = SearchResultsInspectorPageVm::from_library_search("haleen", &rows, &facts);

    let releases: Vec<String> = vm
        .releases()
        .rows()
        .into_iter()
        .map(|row| row.label)
        .collect();
    assert_eq!(releases, vec!["Release Feed".to_owned()]);
    let artists: Vec<String> = vm
        .artists()
        .rows()
        .into_iter()
        .map(|row| row.label)
        .collect();
    assert_eq!(artists.len(), 1);
    assert!(artists[0].contains("Ada"), "{artists:?}");
    let tracks: Vec<String> = vm
        .tracks()
        .rows()
        .into_iter()
        .map(|row| row.label)
        .collect();
    assert_eq!(tracks, vec!["Own Track".to_owned()]);
}

/// The generations 1 to `count` of one gate, in order (ADR 0087 packet
/// 003).
fn generations(count: usize) -> Vec<crate::view_models::live_run::RunGeneration> {
    let mut gate = crate::view_models::live_run::LiveRunGate::default();
    (0..count).map(|_| gate.next_run()).collect()
}

fn one_release_rows(guid: &str) -> IndexSearchResultRows {
    IndexSearchResultRows {
        feeds: vec![index_release(2_000_000_000, guid, guid)],
        ..no_index_rows()
    }
}

fn row_ids(vm: &SearchResultsInspectorPageVm) -> Vec<String> {
    rows(vm, &RecordedLibrary::default())
        .into_iter()
        .map(|row| row.id)
        .collect()
}

/// R87-3-08: an Index result of an older generation does not change a
/// loading page. The result of the page generation applies.
#[test]
fn adr_0087_live_results_r87_3_08_older_index_result_is_dropped() {
    let generation = generations(4);
    let mut vm = SearchResultsInspectorPageVm::new("haleen");
    assert!(vm.begin_index_run(generation[3]));
    assert!(!vm.replace_index_results_for_run(generation[2], "haleen", one_release_rows("old")));
    assert!(vm.is_index_loading());
    assert!(row_ids(&vm).is_empty());
    assert!(vm.replace_index_results_for_run(generation[3], "haleen", one_release_rows("new")));
    assert!(!vm.is_index_loading());
    assert_eq!(row_ids(&vm), ["index-feed:new"]);
}

/// R87-3-09: an error or a start of an older generation changes nothing.
/// A newer start takes the generation and marks the page as loading.
#[test]
fn adr_0087_live_results_r87_3_09_older_error_and_start_change_nothing() {
    let generation = generations(3);
    let mut vm = SearchResultsInspectorPageVm::new("haleen").with_run_generation(generation[1]);
    let error = crate::application::CommandError::Query("connection refused".to_owned());
    let at = std::time::SystemTime::UNIX_EPOCH;
    assert!(!vm.set_index_error_for_run(generation[0], "haleen", &error, "http://index", at));
    assert!(vm.index_error.is_none());
    assert!(!vm.begin_index_run(generation[0]));
    assert!(!vm.is_index_loading());
    assert_eq!(vm.run_generation(), generation[1]);

    assert!(vm.begin_index_run(generation[2]));
    assert!(vm.is_index_loading());
    assert_eq!(vm.run_generation(), generation[2]);
    assert!(vm.set_index_error_for_run(generation[2], "haleen", &error, "http://index", at));
    assert!(vm.index_error.is_some());
}

/// R87-3-10: the Library drop. A page of an older generation does not
/// replace the mounted page.
#[test]
fn adr_0087_live_results_r87_3_10_older_library_page_is_dropped() {
    let generation = generations(5);
    let mounted = SearchResultsInspectorPageVm::new("haleen").with_run_generation(generation[3]);
    let older = SearchResultsInspectorPageVm::new("hale").with_run_generation(generation[2]);
    let newer = SearchResultsInspectorPageVm::new("haleen d").with_run_generation(generation[4]);
    assert!(!older.is_newer_than(Some(&mounted)));
    assert!(newer.is_newer_than(Some(&mounted)));
    assert!(older.is_newer_than(None));
}

/// R87-3-11: three runs begin in order, and their Index results come in
/// the order 3, 1, 2. The page shows the rows of the third run only.
#[test]
fn adr_0087_live_results_r87_3_11_out_of_order_results_keep_the_newest_rows() {
    let generation = generations(3);
    let mut vm = SearchResultsInspectorPageVm::new("haleen");
    for (generation, _text) in generation.iter().zip(["hal", "hale", "haleen"]) {
        assert!(vm.begin_index_run(*generation));
    }
    assert!(vm.replace_index_results_for_run(generation[2], "haleen", one_release_rows("third")));
    assert!(!vm.replace_index_results_for_run(generation[0], "hal", one_release_rows("first")));
    assert!(!vm.replace_index_results_for_run(generation[1], "hale", one_release_rows("second")));
    assert_eq!(row_ids(&vm), ["index-feed:third"]);
}

/// A page of `survival` with two Library release rows of two feeds.
fn two_library_release_page() -> SearchResultsInspectorPageVm {
    let local = [
        local_guid_track(10, 7, "g-guide", "i1", "Survival Guide"),
        local_guid_track(11, 8, "g-kit", "i2", "Survival Kit"),
    ];
    SearchResultsInspectorPageVm::from_local_library_tracks(
        "survival",
        &local,
        &super::ArtistSearchFacts::default(),
    )
}

/// R87-7-01: a page with Library rows shows the loading rows after them
/// while the Index part loads. The Index rows of the same run end the
/// loading rows.
#[test]
fn adr_0087_live_index_rows_r87_7_01_loading_rows_follow_library_rows() {
    let generation = generations(1);
    let mut vm = two_library_release_page();
    vm.set_tab(SearchResultsTab::Releases);
    assert_eq!(row_ids(&vm).len(), 2);
    assert!(vm.begin_index_run(generation[0]));
    assert_eq!(vm.index_pending_row_count(), super::INDEX_PENDING_ROW_COUNT);
    assert_eq!(vm.index_pending_row_count(), 3);
    assert_eq!(row_ids(&vm).len(), 2, "the Library rows stay");
    assert!(vm.replace_index_results_for_run(generation[0], "survival", one_release_rows("fit")));
    assert_eq!(vm.index_pending_row_count(), 0);
}

/// R87-7-02: a page with no row shows the loading rows and no empty
/// state. An Index error of the same run ends the loading rows. A skipped
/// Index part shows no loading row.
#[test]
fn adr_0087_live_index_rows_r87_7_02_loading_rows_on_an_empty_page() {
    let generation = generations(1);
    let mut vm = SearchResultsInspectorPageVm::new("fittest");
    assert!(vm.begin_index_run(generation[0]));
    assert_eq!(vm.index_pending_row_count(), 3);
    assert!(vm.empty_state().is_none());
    let error = crate::application::CommandError::Query("connection refused".to_owned());
    let at = std::time::SystemTime::UNIX_EPOCH;
    assert!(vm.set_index_error_for_run(generation[0], "fittest", &error, "http://index", at));
    assert_eq!(vm.index_pending_row_count(), 0);

    let mut skipped = SearchResultsInspectorPageVm::new("fittest");
    set_note_of(&mut skipped, "fittest is:ready");
    assert_eq!(skipped.index_pending_row_count(), 0);
}

/// Packet 007 decision D6, reason `OlderRun`: a page of the same query that
/// shows no Index result records one note. The note names the query, the
/// run of the result, the run of the page and the reason.
#[test]
fn adr_0087_live_index_rows_d6_older_run_note() {
    let generation = generations(2);
    let mut vm = two_library_release_page();
    assert!(vm.begin_index_run(generation[1]));
    assert!(vm.record_index_result_stop(
        "survival",
        generation[0],
        super::IndexResultStopReason::OlderRun
    ));
    let diagnostic = vm
        .index_result_diagnostic()
        .expect("the page records a note");
    assert_eq!(diagnostic.query, "survival");
    assert_eq!(diagnostic.run_generation, generation[0]);
    assert_eq!(diagnostic.page_generation, generation[1]);
    assert_eq!(diagnostic.reason, super::IndexResultStopReason::OlderRun);
    let note = vm.index_notice().expect("the note shows after the rows");
    assert_eq!(note.title, "Music Index rows for \"survival\" did not show");
    assert_eq!(
        note.secondary,
        "The result came from search run 1, but a newer search run started. The page shows run 2."
    );
    assert_eq!(
        vm.index_pending_row_count(),
        3,
        "the run of the page still loads"
    );

    assert!(vm.replace_index_results_for_run(generation[1], "survival", one_release_rows("fit")));
    assert!(
        vm.index_result_diagnostic().is_none(),
        "an applied result clears the note"
    );
    assert!(vm.index_notice().is_none());
}

/// Packet 007 decision D6, reason `PageGeneration`: a page with no row and
/// no Index request shows the note as its empty state. An Index error
/// clears the note.
#[test]
fn adr_0087_live_index_rows_d6_page_generation_note() {
    let generation = generations(2);
    let mut vm = SearchResultsInspectorPageVm::new("fittest").with_run_generation(generation[0]);
    assert!(vm.record_index_result_stop(
        "fittest",
        generation[1],
        super::IndexResultStopReason::PageGeneration
    ));
    let diagnostic = vm
        .index_result_diagnostic()
        .expect("the page records a note");
    assert_eq!(
        diagnostic.reason,
        super::IndexResultStopReason::PageGeneration
    );
    let empty = vm.empty_state().expect("a page with no row shows the note");
    assert_eq!(empty.title, "Music Index rows for \"fittest\" did not show");
    assert_eq!(
        empty.secondary,
        "The result came from search run 2, and the page shows run 1."
    );
    assert!(vm.index_notice().is_none(), "the note shows one time");

    let error = crate::application::CommandError::Query("connection refused".to_owned());
    let at = std::time::SystemTime::UNIX_EPOCH;
    assert!(vm.set_index_error_for_run(generation[0], "fittest", &error, "http://index", at));
    assert!(
        vm.index_result_diagnostic().is_none(),
        "an Index error clears the note"
    );
}

/// Packet 007 decision D6: a result of another query, or a result that
/// comes after the page shows its Index rows, records no note. A new page
/// has no note.
#[test]
fn adr_0087_live_index_rows_d6_no_note_for_another_query_or_a_shown_result() {
    let generation = generations(2);
    let mut vm = SearchResultsInspectorPageVm::new("survival");
    assert!(!vm.record_index_result_stop(
        "surviva",
        generation[0],
        super::IndexResultStopReason::OlderRun
    ));
    assert!(vm.index_result_diagnostic().is_none());

    assert!(vm.begin_index_run(generation[1]));
    assert!(vm.replace_index_results_for_run(generation[1], "survival", one_release_rows("fit")));
    assert!(!vm.record_index_result_stop(
        "survival",
        generation[0],
        super::IndexResultStopReason::OlderRun
    ));
    assert!(vm.index_result_diagnostic().is_none());
    assert!(SearchResultsInspectorPageVm::new("survival")
        .index_result_diagnostic()
        .is_none());
}

/// ADR 0089 Decision 4 (task 008 Part A): the scope of the results page
/// reads the query text. A type tab change does not change the query.
#[test]
fn adr_0089_task_008_results_page_scope_reads_the_query_and_tab_keeps_it() {
    use crate::view_models::list_page::ListScope;
    use crate::view_models::search_query::with_library_scope;

    let text = with_library_scope("haleen", ListScope::InLibrary);
    let mut vm = SearchResultsInspectorPageVm::new(text.clone());
    assert_eq!(vm.library_scope(), ListScope::InLibrary);
    vm.set_tab(SearchResultsTab::Tracks);
    assert_eq!(vm.query(), text);
    assert_eq!(vm.library_scope(), ListScope::InLibrary);
    assert_eq!(
        SearchResultsInspectorPageVm::new("haleen").library_scope(),
        ListScope::All
    );
}

/// ADR 0126 Decision 4 counts each row one time in All. A name row stays in Artists.
#[test]
fn adr_0126_each_tab_counts_its_rows() {
    let mut vm = SearchResultsInspectorPageVm::new("q");
    vm.replace_index_results(IndexSearchResultRows {
        artists: vec![
            (1_000_000_000, artist(1, "Haleen")),
            index_feed_page_with_facts(
                4_000_000_000,
                "label-guid",
                "Sir Libre Records",
                &["label"],
                0,
            ),
            index_feed_page(4_000_000_001, "no-roles-guid", "No Roles"),
        ],
        feeds: vec![index_release(2_000_000_000, "g-index", "Index Release")],
        tracks: vec![index_track(
            3_000_000_000,
            Some("g-index"),
            "t1",
            "Index Track",
        )],
        ..no_index_rows()
    });
    let counts = |vm: &SearchResultsInspectorPageVm| {
        vm.tab_counts()
            .map(|count| (count.tab, count.count, count.segment_label()))
    };
    assert_eq!(
        counts(&vm),
        [
            (SearchResultsTab::All, 5, "All 5".to_owned()),
            (SearchResultsTab::Releases, 1, "Releases 1".to_owned()),
            (SearchResultsTab::Tracks, 1, "Tracks 1".to_owned()),
            (SearchResultsTab::Artists, 2, "Artists 2".to_owned()),
            (SearchResultsTab::Backstage, 1, "Backstage 1".to_owned()),
        ]
    );

    vm.replace_index_results(IndexSearchResultRows {
        artists: vec![(1_000_000_000, artist(1, "Haleen"))],
        feeds: vec![index_release(2_000_000_000, "g-index", "Index Release")],
        feed_rows_partial: true,
        ..no_index_rows()
    });
    let partial = vm.tab_counts();
    assert_eq!(
        partial[0].segment_label(),
        "All 2+",
        "All is partial when a group is"
    );
    assert_eq!(
        partial[1].segment_label(),
        "Releases 1+",
        "a partial feed count gives a floor"
    );
    assert_eq!(
        partial[3].segment_label(),
        "Artists 1+",
        "the Artists tab reads the feed rows"
    );
    assert_eq!(
        partial[4].segment_label(),
        "Backstage 0",
        "a tab with no row shows no floor"
    );
}

#[test]
fn adr_0130_backstage_count_uses_only_publisher_pagination() {
    let mut vm = SearchResultsInspectorPageVm::new("q");
    for (feed_rows_partial, publisher_rows_partial, backstage_count) in
        [(false, true, "Backstage 1+"), (true, false, "Backstage 1")]
    {
        vm.replace_index_results(IndexSearchResultRows {
            artists: vec![
                (1_000_000_000, artist(1, "Haleen")),
                index_feed_page_with_facts(
                    4_000_000_000,
                    "studio-guid",
                    "Studio One",
                    &["studio"],
                    0,
                ),
            ],
            feed_rows_partial,
            publisher_rows_partial,
            ..no_index_rows()
        });
        assert_eq!(
            vm.tab_count(SearchResultsTab::Backstage).segment_label(),
            backstage_count
        );
        assert_eq!(
            vm.tab_count(SearchResultsTab::Artists).segment_label(),
            "Artists 1+"
        );
        assert_eq!(vm.release_rows_complete(), !feed_rows_partial);
    }
}

/// ADR 0089 Decision 4: a tab change selects a group of the run and keeps
/// the query text.
#[test]
fn adr_0089_task_008_a_tab_change_keeps_the_query() {
    let mut vm = SearchResultsInspectorPageVm::new("haleen kind:ep");
    for tab in SearchResultsTab::ALL {
        vm.set_tab(tab);
        assert_eq!(vm.tab(), tab);
        assert_eq!(
            vm.query(),
            "haleen kind:ep",
            "the tab {tab:?} keeps the query"
        );
    }
}

/// ADR 0089 Decision 4: the tab All lists each group that has rows, in the
/// order of the tabs, with a heading for each group. A group with no row
/// has no heading.
#[test]
fn adr_0089_task_008_all_lists_the_groups_in_order_with_headings() {
    let lookup = RecordedLibrary::default();
    let headings = |vm: &SearchResultsInspectorPageVm| {
        vm.visible_items(&lookup)
            .iter()
            .filter_map(|item| match item {
                super::SearchResultItemVm::Heading(tab) => Some(tab.label()),
                super::SearchResultItemVm::Row(_)
                | super::SearchResultItemVm::WindowGroup(_)
                | super::SearchResultItemVm::ArtistGroupHeading(_)
                | super::SearchResultItemVm::FeedsHeading => None,
            })
            .collect::<Vec<_>>()
    };

    let mut vm = SearchResultsInspectorPageVm::new("q");
    vm.replace_index_results(IndexSearchResultRows {
        artists: vec![
            (1_000_000_000, artist(1, "Haleen")),
            index_feed_page_with_facts(4_000_000_000, "label-guid", "Label", &["label"], 0),
        ],
        feeds: vec![index_release(2_000_000_000, "g-index", "Index Release")],
        tracks: vec![index_track(
            3_000_000_000,
            Some("g-index"),
            "t1",
            "Index Track",
        )],
        ..no_index_rows()
    });
    assert_eq!(vm.tab(), SearchResultsTab::All);
    assert_eq!(
        headings(&vm),
        ["Releases", "Tracks", "Artists", "Backstage"],
        "each group with rows has a heading, in the tab order"
    );
    let first = vm.visible_items(&lookup);
    assert!(matches!(
        first.first(),
        Some(super::SearchResultItemVm::Heading(
            SearchResultsTab::Releases
        ))
    ));

    let mut backstage_only = SearchResultsInspectorPageVm::new("q");
    backstage_only.replace_index_results(IndexSearchResultRows {
        artists: vec![index_feed_page_with_facts(
            4_000_000_000,
            "label-guid",
            "Label",
            &["label"],
            0,
        )],
        ..no_index_rows()
    });
    assert_eq!(
        headings(&backstage_only),
        ["Backstage"],
        "a group with no row is absent"
    );
}

/// ADR 0089 Decision 9: the tab All has no selection model, so it has no
/// Select button. The Releases tab keeps its selection model.
#[test]
fn adr_0089_task_008_all_has_no_select_and_releases_keeps_it() {
    let (mut vm, lookup) = selectable_page();
    vm.set_tab(SearchResultsTab::All);
    assert!(vm.selection_rows(&lookup).is_none());
    assert!(vm.header_action(&lookup).is_none());
    assert!(vm.action_bar(&lookup).is_none());

    vm.set_tab(SearchResultsTab::Releases);
    assert!(vm.header_action(&lookup).is_some());
}

/// ADR 0089 Decision 9: the tab All moves the keyboard focus through its
/// rows in display order, across the group headings. Each row is one
/// focus stop, and a row of another group is reached by the same motion.
#[test]
fn adr_0089_task_008_all_moves_the_focus_across_groups() {
    use crate::view_models::list_selection::FocusStep;
    let (mut vm, lookup) = selectable_page();
    vm.set_tab(SearchResultsTab::All);
    let keys: Vec<_> = vm
        .visible_items(&lookup)
        .iter()
        .filter_map(super::SearchResultItemVm::key)
        .collect();
    assert_eq!(keys.len(), 4, "two releases and two keyed tracks");

    assert_eq!(
        vm.move_focus(FocusStep::Down, &lookup),
        Some(keys[0].clone())
    );
    assert_eq!(
        vm.move_focus(FocusStep::Down, &lookup),
        Some(keys[1].clone())
    );
    assert_eq!(
        vm.move_focus(FocusStep::Down, &lookup),
        Some(keys[2].clone()),
        "the focus crosses the Tracks heading"
    );
    assert_eq!(
        vm.focused_row_index(&lookup),
        Some(4),
        "the index counts the Releases heading, two releases, the Tracks heading"
    );
    assert_eq!(vm.move_focus(FocusStep::Up, &lookup), Some(keys[1].clone()));
    assert_eq!(
        vm.move_focus(FocusStep::Home, &lookup),
        Some(keys[0].clone())
    );
    assert_eq!(
        vm.move_focus(FocusStep::End, &lookup),
        Some(keys[3].clone())
    );
}

/// An Index release with a date, for the sort of the search rows.
fn dated_release(
    id: SearchResultItemId,
    guid: &str,
    label: &str,
    date: Option<i64>,
) -> (SearchResultItemId, FeedResultDisplay) {
    let (id, row) = index_release(id, guid, label);
    (id, row.with_newest_item_at(date))
}

/// The Releases rows of `vm` in their visible order.
fn release_labels(vm: &SearchResultsInspectorPageVm) -> Vec<String> {
    vm.visible_rows(&RecordedLibrary::default())
        .into_iter()
        .map(|row| row.label)
        .collect()
}

/// ADR 0089 Decision 5: the results page and a saved search store the sort
/// Newest and the view Rows, and the page keeps its own state. The page
/// shows its effective sort (musicindex ADR 0053 R-LIST-9).
#[test]
fn adr_0089_task_008_part_c_search_pages_store_newest_and_rows() {
    use crate::view_models::list_page::{ListPageKey, ListPageState, ListSort, ListView};

    let results = ListPageState::default_for(ListPageKey::Results);
    assert_eq!(results.sort, Some(ListSort::Newest));
    assert_eq!(results.view, ListView::Rows);
    assert_eq!(results.scope, None, "the query holds the scope");
    let saved = ListPageState::default_for(ListPageKey::SavedSearch);
    assert_eq!(saved.sort, Some(ListSort::Newest));
    assert_eq!(saved.view, ListView::Rows);

    let vm = SearchResultsInspectorPageVm::new("survival guide");
    assert_eq!(vm.list_key(), ListPageKey::Results);
    // The stored state is Newest. The effective sort of a query with a word
    // is Relevance (musicindex ADR 0053 R-LIST-9).
    assert_eq!(
        vm.list_state(),
        ListPageState {
            sort: Some(ListSort::Relevance),
            ..results
        }
    );
}

/// ADR 0089 Decision 4: the sort Newest puts the newest date first, and a
/// row with no date goes last. The sort sends no request and keeps the
/// query.
#[test]
fn adr_0089_task_008_part_c_newest_puts_dateless_rows_last_and_keeps_query() {
    use crate::view_models::list_page::ListSort;

    let mut vm = SearchResultsInspectorPageVm::new("survival guide");
    vm.replace_index_results(IndexSearchResultRows {
        feeds: vec![
            dated_release(1, "alpha", "Alpha", Some(100)),
            dated_release(2, "bravo", "Bravo", None),
            dated_release(3, "charlie", "Charlie", Some(300)),
        ],
        ..no_index_rows()
    });
    vm.set_tab(SearchResultsTab::Releases);
    vm.set_list_sort(ListSort::Newest);
    assert_eq!(
        release_labels(&vm),
        ["Charlie", "Alpha", "Bravo"],
        "Newest: newest first, the dateless row last"
    );

    vm.set_list_sort(ListSort::AToZ);
    assert_eq!(release_labels(&vm), ["Alpha", "Bravo", "Charlie"]);
    assert_eq!(vm.query(), "survival guide", "a sort keeps the query");
}

/// Musicindex ADR 0043 R-LIST-7: the reverse command changes the sequence of
/// the rows of Results in the scope In Library. Results in the scope All keep
/// their usual sequence, and the stored state stays.
#[test]
fn adr_0043_task_003_reverse_changes_the_sequence_of_library_results() {
    use crate::view_models::list_page::ListScope;
    use crate::view_models::search_query::with_library_scope;

    let rows = || IndexSearchResultRows {
        feeds: vec![
            dated_release(1, "alpha", "Alpha", Some(100)),
            dated_release(2, "bravo", "Bravo", None),
            dated_release(3, "charlie", "Charlie", Some(300)),
        ],
        ..no_index_rows()
    };

    let text = with_library_scope("survival guide", ListScope::InLibrary);
    let mut library = SearchResultsInspectorPageVm::new(&text);
    library.set_list_sort(crate::view_models::list_page::ListSort::Newest);
    library.replace_index_results(rows());
    library.set_tab(SearchResultsTab::Releases);
    assert_eq!(release_labels(&library), ["Charlie", "Alpha", "Bravo"]);
    library.set_list_reversed(true);
    assert_eq!(release_labels(&library), ["Bravo", "Alpha", "Charlie"]);
    library.set_list_reversed(false);
    assert_eq!(release_labels(&library), ["Charlie", "Alpha", "Bravo"]);

    let mut index = SearchResultsInspectorPageVm::new("survival guide");
    index.set_list_sort(crate::view_models::list_page::ListSort::Newest);
    index.replace_index_results(rows());
    index.set_tab(SearchResultsTab::Releases);
    index.set_list_reversed(true);
    assert!(index.list_state().reversed, "the state stays");
    assert_eq!(
        release_labels(&index),
        ["Charlie", "Alpha", "Bravo"],
        "a list from the Index keeps its usual sequence"
    );
}

/// ADR 0089 Decision 4: the sort A to Z orders each group of the tab All,
/// and the tab All keeps its group headings.
#[test]
fn adr_0089_task_008_part_c_a_to_z_orders_each_group_of_all() {
    use crate::view_models::list_page::ListSort;
    use crate::view_models::search_results::SearchResultItemVm;

    let mut vm = SearchResultsInspectorPageVm::new("survival guide");
    vm.replace_index_results(IndexSearchResultRows {
        feeds: vec![
            dated_release(1, "bravo", "Bravo", None),
            dated_release(2, "alpha", "Alpha", None),
        ],
        ..no_index_rows()
    });
    vm.set_list_sort(ListSort::AToZ);
    let items = vm.visible_items(&RecordedLibrary::default());
    let labels: Vec<String> = items
        .iter()
        .filter_map(|item| match item {
            SearchResultItemVm::Row(row) => Some(row.label.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(labels, ["Alpha", "Bravo"]);
    assert!(
        matches!(items.first(), Some(SearchResultItemVm::Heading(_))),
        "the tab All keeps its heading"
    );
}

/// ADR 0089 packet 008 Part C: the selection and the keyboard focus follow
/// the sorted sequence. The first selectable row is the first sorted row.
#[test]
fn adr_0089_task_008_part_c_selection_follows_the_sorted_sequence() {
    let mut vm = SearchResultsInspectorPageVm::new("survival guide");
    vm.replace_index_results(IndexSearchResultRows {
        feeds: vec![
            dated_release(1, "alpha", "Alpha", Some(100)),
            dated_release(2, "charlie", "Charlie", Some(300)),
        ],
        ..no_index_rows()
    });
    vm.set_tab(SearchResultsTab::Releases);
    let lookup = RecordedLibrary::default();
    let newest_first = vm.visible_rows(&lookup)[0].key.clone();
    let selectable = vm
        .selection_rows(&lookup)
        .expect("the Releases tab has selectable rows")
        .selection_rows();
    assert_eq!(Some(selectable[0].id.clone()), newest_first);
    assert_eq!(
        vm.row_label(SearchResultsTab::Releases, "index-feed:charlie")
            .as_deref(),
        Some("Charlie")
    );
}

/// ADR 0089 packet 008 Part C: the sort Newest keeps the thumbnails of the
/// first page in the sorted order, so the artwork of the visible rows loads.
#[test]
fn adr_0089_task_008_part_c_thumbnails_follow_the_sorted_order() {
    let mut vm = SearchResultsInspectorPageVm::new("survival guide");
    let (id, old) = dated_release(1, "alpha", "Alpha", Some(100));
    let (id2, new) = dated_release(2, "charlie", "Charlie", Some(300));
    vm.replace_index_results(IndexSearchResultRows {
        feeds: vec![
            (
                id,
                old.with_thumbnail_href("https://example.test/alpha.jpg"),
            ),
            (
                id2,
                new.with_thumbnail_href("https://example.test/charlie.jpg"),
            ),
        ],
        ..no_index_rows()
    });
    vm.set_tab(SearchResultsTab::Releases);
    vm.set_list_sort(crate::view_models::list_page::ListSort::Newest);
    assert_eq!(
        vm.thumbnail_hrefs(&RecordedLibrary::default()),
        [
            "https://example.test/charlie.jpg".to_string(),
            "https://example.test/alpha.jpg".to_string()
        ]
    );
}

/// Musicindex ADR 0053 R-LIST-9: a search page defaults to Relevance when
/// the query has a word, and to Newest when it has none. A selected sort
/// wins over the default.
#[test]
fn adr_0053_r9_default_sort_follows_the_query_word() {
    use crate::view_models::list_page::ListSort;

    for text in ["haleen", "haleen in:library", "\"survival guide\""] {
        let vm = SearchResultsInspectorPageVm::new(text);
        assert_eq!(vm.list_state().sort, Some(ListSort::Relevance), "{text}");
    }
    for text in [" kind:single", " in:library", " kind:single -haleen"] {
        let vm = SearchResultsInspectorPageVm::new(text);
        assert_eq!(vm.list_state().sort, Some(ListSort::Newest), "{text}");
    }
    let mut vm = SearchResultsInspectorPageVm::new("haleen");
    vm.set_list_sort(ListSort::Newest);
    assert_eq!(vm.list_state().sort, Some(ListSort::Newest));
    vm.set_list_sort(ListSort::Relevance);
    assert_eq!(vm.list_state().sort, Some(ListSort::Relevance));
    let mut fields = SearchResultsInspectorPageVm::new(" kind:single");
    fields.set_list_sort(ListSort::AToZ);
    assert_eq!(fields.list_state().sort, Some(ListSort::AToZ));
}

/// Musicindex ADR 0053 R-LIST-9: Relevance keeps the run order of the rows,
/// never reverses, and gives the Index order Relevance.
#[test]
fn adr_0053_r9_relevance_keeps_run_order_and_never_reverses() {
    use crate::view_models::list_page::{ListPageHeadVm, ListScope, ListSort};
    use crate::view_models::search_query::with_library_scope;

    let text = with_library_scope("survival guide", ListScope::InLibrary);
    let mut vm = SearchResultsInspectorPageVm::new(&text);
    vm.replace_index_results(IndexSearchResultRows {
        feeds: vec![
            dated_release(1, "charlie", "Charlie", Some(300)),
            dated_release(2, "alpha", "Alpha", Some(100)),
            dated_release(3, "bravo", "Bravo", None),
        ],
        ..no_index_rows()
    });
    vm.set_tab(SearchResultsTab::Releases);
    assert_eq!(vm.list_state().sort, Some(ListSort::Relevance));
    let run_order = release_labels(&vm);
    assert_eq!(run_order, ["Charlie", "Alpha", "Bravo"]);
    vm.set_list_reversed(true);
    assert_eq!(release_labels(&vm), run_order, "Relevance never reverses");

    vm.set_list_sort(ListSort::Relevance);
    assert_eq!(vm.index_order(), super::IndexOrder::Relevance);
    let head = ListPageHeadVm::for_search(
        vm.list_key(),
        vm.list_state(),
        String::new(),
        ListScope::InLibrary,
        Vec::new(),
    );
    assert!(head
        .sort
        .expect("a sort menu")
        .options
        .iter()
        .all(|option| !(option.reversed && option.sort == ListSort::Relevance)));

    vm.set_list_sort(ListSort::AToZ);
    assert_eq!(release_labels(&vm), ["Charlie", "Bravo", "Alpha"]);
}

/// ADR 0091, crate pin 634e4cc: `-remix` gives the note of the crate for
/// exclusions only, with the sentence of the app under the rows. The Library
/// rows show above it.
#[test]
fn adr_0091_pin_634e4cc_exclusions_only_note_has_the_crate_words() {
    let text = "-remix";
    let local = [local_guid_track(10, 7, "g-library", "i1", "One")];
    let mut vm = SearchResultsInspectorPageVm::from_local_library_tracks(
        text,
        &local,
        &super::ArtistSearchFacts::default(),
    );
    vm.set_tab(SearchResultsTab::Releases);
    set_note_of(&mut vm, text);
    let notice = vm.index_notice().expect("the tab with rows shows the note");
    assert_eq!(
        notice.title,
        "Music Index needs a word or a field to search for"
    );
    assert_eq!(
        notice.secondary,
        "Add a word, a phrase or a field. The Library rows show."
    );
}

/// ADR 0091, crate pin 634e4cc: `kind:foo` gives the field error of the
/// crate as the note, and the page shows it as the empty state.
#[test]
fn adr_0091_pin_634e4cc_field_error_note_has_the_crate_words() {
    let text = " kind:foo";
    let mut vm = SearchResultsInspectorPageVm::new(text);
    vm.set_tab(SearchResultsTab::Releases);
    set_note_of(&mut vm, text);
    let state = vm.empty_state().expect("the empty tab shows the note");
    assert_eq!(state.title, "This search cannot run");
    let query = crate::view_models::search_query::SearchQuery::parse(text);
    let (_, error) = query.field_errors().first().copied().expect("an error");
    assert_eq!(
        state.secondary,
        error.message(crate::localization::language())
    );
}

/// ADR 0091, crate pin 634e4cc: a query for the Library only has no note,
/// because the Library rows show.
#[test]
fn adr_0091_pin_634e4cc_library_only_query_has_no_note() {
    let text = "haleen in:library";
    let local = [local_guid_track(10, 7, "g-library", "i1", "One")];
    let mut vm = SearchResultsInspectorPageVm::from_local_library_tracks(
        text,
        &local,
        &super::ArtistSearchFacts::default(),
    );
    vm.set_tab(SearchResultsTab::Releases);
    set_note_of(&mut vm, text);
    assert!(vm.index_notice().is_none());
    assert!(vm.empty_state().is_none());
}

/// ADR 0091, crate pin 634e4cc: `kind:single` sends a request for releases
/// and none for artists. The Artists tab shows the scope note of the crate in
/// place of empty rows, and the Releases tab shows none.
#[test]
fn adr_0091_pin_634e4cc_scope_note_on_the_artists_tab() {
    let text = " kind:single";
    let query = crate::view_models::search_query::SearchQuery::parse(text);
    let plan = super::IndexSearchPlan::for_query(&query);
    assert!(matches!(plan, super::IndexSearchPlan::Send(_)));
    let mut vm = SearchResultsInspectorPageVm::new(text);
    vm.set_scope_notes(&query, &plan);

    vm.set_tab(SearchResultsTab::Artists);
    let state = vm.empty_state().expect("the empty tab shows the note");
    let token = crate::view_models::search_query::QueryFieldName::Kind
        .info()
        .token;
    assert_eq!(
        state.title,
        format!("{token} does not apply to artists and labels")
    );
    assert_eq!(
        state.secondary,
        "Remove the field to search artists and labels."
    );

    vm.set_tab(SearchResultsTab::Releases);
    let state = vm.empty_state().expect("an empty tab");
    assert_eq!(state.title, "No releases");
    vm.set_tab(SearchResultsTab::Tracks);
    assert_eq!(vm.empty_state().expect("an empty tab").title, "No tracks");
}

/// ADR 0091, crate pin 634e4cc: Enter runs a text with no term that can run
/// and shows its note. The live run of the same text does not run, so it
/// shows no note.
#[test]
fn adr_0091_pin_634e4cc_enter_shows_the_note_and_the_live_run_does_not() {
    for text in [" kind:", " kind:foo"] {
        assert!(
            matches!(
                super::live_run_step(text, None, true),
                super::LiveRunStep::NotRunnable
            ),
            "the live run of {text} stays quiet"
        );
        let run = super::SearchRun::new(text);
        assert!(!run.runs_library(), "{text}");
        let mut page = SearchResultsInspectorPageVm::from_library_search(
            run.text(),
            &super::LibrarySearchRows::default(),
            &super::ArtistSearchFacts::default(),
        );
        match run.index_plan() {
            super::IndexSearchPlan::Skip(_) => {
                page.set_index_skipped(run.query(), run.index_plan());
            }
            super::IndexSearchPlan::Send(_) => panic!("{text} sends no request"),
        }
        let state = page.empty_state().expect("Enter shows the note");
        assert!(
            state.title == "This search cannot run"
                || state.title == "Music Index needs a word or a field to search for",
            "{text}: {}",
            state.title
        );
    }
}

/// Musicindex ADR 0081 R-CURATOR-3, orchestrator choice of 2026-11-17 in
/// task 002: a feed with playlist links and no release link is in the
/// "Feeds" group of the tab All, after the artist groups. It is in no artist
/// group, the Artists tab does not show it, and the Artists count does not
/// include it. Its badge is "Feed".
#[test]
fn musicindex_adr_0081_curator_3_playlist_feed_is_in_the_feeds_group_of_all_only() {
    let lookup = RecordedLibrary::default();
    let (chad_id, mut chad) = index_feed_page(4_000_000_001, "chad-guid", "ChadF");
    chad.secondary_text = "1 playlist".to_owned();
    chad.playlist_feed = true;
    let mut vm = SearchResultsInspectorPageVm::new("chadf");
    vm.replace_index_results(IndexSearchResultRows {
        artists: vec![(1_000_000_000, artist(1, "Haleen")), (chad_id, chad)],
        ..no_index_rows()
    });
    let item_words = |vm: &SearchResultsInspectorPageVm| {
        vm.visible_items(&lookup)
            .iter()
            .map(|item| match item {
                super::SearchResultItemVm::Heading(tab) => tab.label().to_owned(),
                super::SearchResultItemVm::ArtistGroupHeading(group) => group.heading().to_owned(),
                super::SearchResultItemVm::FeedsHeading => {
                    super::SearchResultItemVm::feeds_heading().to_owned()
                }
                super::SearchResultItemVm::Row(row) => format!(
                    "{} | {} | {}",
                    row.label,
                    row.secondary_text,
                    row.badge.as_ref().map_or("", |badge| badge.label())
                ),
                super::SearchResultItemVm::WindowGroup(tile) => tile.title.clone(),
            })
            .collect::<Vec<_>>()
    };
    let all = item_words(&vm);
    assert_eq!(
        all.last().map(String::as_str),
        Some("ChadF | 1 playlist | Feed")
    );
    assert_eq!(all[all.len() - 2], "Feeds");
    assert!(
        !all.iter()
            .any(|word| word == "Artists \u{b7} role from the release"),
        "the playlist feed is in no artist group: {all:?}"
    );
    assert_eq!(vm.tab_count(SearchResultsTab::Artists).count, 1);
    assert_eq!(vm.tab_count(SearchResultsTab::All).count, 2);

    vm.set_tab(SearchResultsTab::Artists);
    let artists = item_words(&vm);
    assert!(
        !artists
            .iter()
            .any(|word| word.starts_with("ChadF") || word == "Feeds"),
        "the Artists tab does not show the playlist feed: {artists:?}"
    );
}

/// Musicindex ADR 0118 R-QUERY-23 and ADR 0116 Decision 25: the crate owns skip notes.
#[test]
fn adr_0116_search_skip_notes_come_from_the_crate() {
    let exclusions = "music ".to_owned()
        + &(0..11)
            .map(|index| format!("-title:word{index}"))
            .collect::<Vec<_>>()
            .join(" ");
    for text in ["role:label", exclusions.as_str()] {
        let run = super::SearchRun::new(text);
        let mut page = SearchResultsInspectorPageVm::new(text);
        page.set_index_skipped_with(run.query(), run.index_plan(), run.options());
        let expected = musicindex_search::note::search_note_with(
            run.query(),
            run.index_plan(),
            musicindex_search::field_list::Library::Present,
            run.options(),
            crate::localization::language(),
        );
        assert_eq!(page.index_note, expected);
        if text == exclusions {
            assert_eq!(
                page.index_note.as_ref().unwrap().title,
                "Music Index takes up to 10 exclusions"
            );
        }
    }
}

#[test]
fn musicindex_adr_0118_playlist_row_uses_playlist_word_and_no_download() {
    use super::rows::release_row_vm;
    use super::ReleaseKindPlacement;
    use crate::view_models::detail_selection::DetailSelection;

    let display =
        FeedResultDisplay::new("index-playlist:guid", "UpBeats", SearchResultOrigin::Index)
            .playlist_row();
    let lookup = RecordedLibrary::default();
    let selection = DetailSelection::new();
    let row = release_row_vm(
        &display,
        &lookup,
        &selection,
        ReleaseKindPlacement::Subtitle,
    );
    assert_eq!(
        row.type_tag,
        Some(RowTypeTag {
            hollow: false,
            kind: RowTypeKind::Playlist,
            word: "Playlist".into()
        })
    );
    assert!(row.secondary_text.is_empty());
    assert!(row.key.is_none() && row.download_state.is_none());
    let row = release_row_vm(&display, &lookup, &selection, ReleaseKindPlacement::Badge);
    assert_eq!(row.badge, Some(SearchRowBadge::Playlist));
    assert_eq!(
        row.badge.as_ref().map(SearchRowBadge::label),
        Some("Playlist")
    );
}

#[test]
fn adr_0124_search_track_removal_keeps_the_library_cell_empty() {
    let local = [local_guid_track(10, 7, "g1", "item-1", "One")];
    let mut vm = SearchResultsInspectorPageVm::from_local_library_tracks(
        "q",
        &local,
        &super::ArtistSearchFacts::default(),
    );
    vm.set_tab(SearchResultsTab::Tracks);
    let mut lookup = RecordedLibrary::default().with_track("g1", "item-1", 10, true);
    lookup
        .tracks
        .get_mut(&track_key("g1", "item-1"))
        .unwrap()
        .download_state = None;
    let rows = rows(&vm, &lookup);
    assert_eq!(rows.len(), 1);
    assert!(rows[0].download_state.is_none());
}

/// ADR 0126: a control that cannot act is absent.
#[test]
fn adr_0126_a_result_row_with_no_key_shows_no_library_icon() {
    use super::rows::{release_row_vm, track_row_vm};
    use super::ReleaseKindPlacement;
    use crate::view_models::detail_selection::DetailSelection;

    let mut display = FeedResultDisplay::new("row", "Row", SearchResultOrigin::Index);
    display.key = None;
    let lookup = RecordedLibrary::default();
    let selection = DetailSelection::new();
    let release = release_row_vm(&display, &lookup, &selection, ReleaseKindPlacement::Badge);
    assert!(release.key.is_none() && release.download_state.is_none());

    let mut display = TrackResultDisplay::new("row", "Row", SearchResultOrigin::Index);
    display.key = None;
    let track = track_row_vm(&display, &lookup, &selection);
    assert!(track.key.is_none() && track.download_state.is_none());
}

#[cfg(test)]
mod localized_text {
    use super::IndexDetailKind;
    use super::SearchResultsTab;

    #[test]
    fn adr_0162_search_tab_counts_have_complete_english_text() {
        for (tab, name) in [
            (SearchResultsTab::All, "All"),
            (SearchResultsTab::Releases, "Releases"),
            (SearchResultsTab::Tracks, "Tracks"),
            (SearchResultsTab::Artists, "Artists"),
            (SearchResultsTab::Backstage, "Backstage"),
        ] {
            for (count, english_count) in [(0, "0"), (1, "1"), (2, "2"), (1_000, "1,000")] {
                for (has_more, suffix) in [(false, ""), (true, "+")] {
                    let display = super::super::SearchTabCount {
                        tab,
                        count,
                        has_more,
                    };
                    assert_eq!(
                        display.segment_label(),
                        format!("{name} {english_count}{suffix}")
                    );
                    assert_eq!(
                        display.segment_accessible_label(),
                        format!("Show {name} search results, {english_count}{suffix} found")
                    );
                }
            }
        }
    }

    #[test]
    fn adr_0162_search_count_messages_have_complete_english_text() {
        use crate::localization::message;

        for (key, cases) in [
            (
                "search-release-track-count",
                ["0 tracks", "1 track", "2 tracks", "1,000 tracks"],
            ),
            (
                "search-field-list-accessible",
                [
                    "Search field list, 0 rows",
                    "Search field list, 1 row",
                    "Search field list, 2 rows",
                    "Search field list, 1,000 rows",
                ],
            ),
        ] {
            for (count, expected) in [0_usize, 1, 2, 1_000].into_iter().zip(cases) {
                assert_eq!(message(key, &[("count", count.into())]), expected, "{key}");
            }
        }
        assert!(super::super::new_results_text(super::super::NewResultCount::Count(0)).is_none());
        for (count, badge, accessible) in [
            (1, "1 new", "1 new result"),
            (2, "2 new", "2 new results"),
            (1_000, "1,000 new", "1,000 new results"),
        ] {
            let text =
                super::super::new_results_text(super::super::NewResultCount::Count(count)).unwrap();
            assert_eq!(text.count_text, badge);
            assert_eq!(text.sentence, accessible);
        }
        for (added, downloaded, expected) in [
            (0_usize, 0_usize, "Added 0 tracks, downloaded 0"),
            (1, 2, "Added 1 track, downloaded 2"),
            (2, 1, "Added 2 tracks, downloaded 1"),
            (1_000, 2_000, "Added 1,000 tracks, downloaded 2,000"),
        ] {
            assert_eq!(
                message(
                    "search-playlist-add-result",
                    &[("added", added.into()), ("downloaded", downloaded.into())]
                ),
                expected
            );
        }
    }

    #[test]
    fn adr_0162_search_empty_and_detail_messages_have_complete_english_text() {
        for (tab, title, text) in [
            (
                SearchResultsTab::All,
                "No results",
                "No results matched \"in:library jazz\".",
            ),
            (
                SearchResultsTab::Releases,
                "No releases",
                "No releases matched \"in:library jazz\".",
            ),
            (
                SearchResultsTab::Tracks,
                "No tracks",
                "No tracks matched \"in:library jazz\".",
            ),
            (
                SearchResultsTab::Artists,
                "No artists",
                "No artists matched \"in:library jazz\".",
            ),
            (
                SearchResultsTab::Backstage,
                "No Backstage feeds",
                "No Backstage feeds matched \"in:library jazz\".",
            ),
        ] {
            let display = super::super::empty_state_for(tab, "in:library jazz");
            assert_eq!(display.title, title);
            assert_eq!(display.secondary, text);
        }
        for (kind, loading, failed) in [
            (
                IndexDetailKind::Release,
                "Loading this release from Music Index.",
                "The app could not load this release from Music Index. Connection refused",
            ),
            (
                IndexDetailKind::Track,
                "Loading this track from Music Index.",
                "The app could not load this track from Music Index. Connection refused",
            ),
        ] {
            assert_eq!(
                super::super::IndexDetailDisplay::loading(kind, "1", "Jazz").secondary_text,
                loading
            );
            assert_eq!(
                super::super::IndexDetailDisplay::failed(kind, "1", "Jazz", "Connection refused")
                    .secondary_text,
                failed
            );
        }
    }

    #[test]
    fn adr_0162_field_messages_include_the_complete_example_and_scope() {
        use crate::localization::message;

        let values = [
            ("token", "playlist:".into()),
            ("description", "playlist name".into()),
            ("example", "playlist:NAME".into()),
            ("runnable", "playlist:Jazz".into()),
            ("status", "unavailable".into()),
        ];
        for (key, expected) in [
        ("search-field-accessible", "Field playlist:, playlist name, Library only, Not available with in:index"),
        ("search-field-example-accessible", "Field playlist:, playlist name, for example playlist:NAME, Library only, Not available with in:index"),
        ("search-field-placeholder-accessible", "Field playlist:, playlist name, placeholder playlist:NAME, Library only, Not available with in:index"),
        ("search-field-example-available-accessible", "Field playlist:, playlist name, placeholder playlist:NAME, for example playlist:Jazz, Library only, Not available with in:index"),
    ] {
        assert_eq!(message(key, &values), expected, "{key}");
    }
        for (key, expected) in [
        ("search-field-fixed-value-accessible", "Value index for in:, Music Index only, Not available with a Library-only field or in:library"),
        ("search-field-library-value-accessible", "Value index for in:, from the Library"),
        ("search-field-index-value-accessible", "Value index for in:, from Music Index"),
    ] {
        assert_eq!(
            message(key, &[("value", "index".into()), ("token", "in:".into()), ("description", "Music Index only".into()), ("status", "library".into())]),
            expected
        );
    }
    }
}
