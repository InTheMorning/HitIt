//! ADR 0097 task 002: test rows for each Library destination.

use crate::api::{ArtistNameKind, ArtistNameRow, Feed, LiveItem};
use crate::application::queries::broadcast::{
    BroadcastReadinessReport, BroadcastReadinessState, BroadcastReadinessSummary,
    BroadcastReadinessTrack,
};
use crate::db::{Playlist, TrackRow};
use crate::view_models::artist_groups::ArtistGroupPages;
use crate::view_models::artist_identity::ArtistIdentity;
use crate::view_models::index_name_list::IndexNameListBatch;
use crate::view_models::library::{AlbumNode, ArtistNode, LibraryTree};
use crate::view_models::list_page::{ListPageKey, ListScope, ListView};
use crate::view_models::publisher_page::{
    CoCreditedFeedFact, PublisherPageAlbumFact, PublisherPageFacts,
};
use crate::view_models::recent_feeds::RecentFeedsPageBatch;
use crate::view_models::release_kind::ReleaseKind;
use crate::view_models::search_results::{
    FeedResultDisplay, IndexSearchResultRows, SearchResultItemId, SearchResultOrigin,
};
use crate::view_models::singles_group::SinglesGroupKey;
use crate::view_models::window_groups::WindowGroupKey;
use crate::view_models::workspace::{MusicDestination, ReleaseKey};
use crate::views::{ContributorView, FeedView, FundingLink, TrackView};
use crate::views::{FeedMetadataFacts, LocalIdentityFacts};

use super::LibraryApp;

const LONG_TITLE: &str = "Supercalifragilisticexpialidociousness40";

impl LibraryApp {
    /// The Index release menu of the fit fixture (ADR 0097 task 005).
    pub(crate) fn fit_release_row_menu(&self) -> crate::view_models::release_page::TrackRowMenuVm {
        self.vm
            .release_row_menu(
                "fit-row",
                &ReleaseKey::FeedGuid("fit-index-release".to_owned()),
                LONG_TITLE,
                crate::view_models::release_kind::ReleaseKind::Album,
                false,
            )
            .expect("the fixture release has actions")
            .menu
    }

    /// The release facts of the first fixture album (ADR 0097 task 005).
    pub(crate) fn fit_release_page_facts(
        &self,
    ) -> crate::view_models::release_page::ReleasePageFacts {
        crate::view_models::release_page::ReleasePageFacts::from_library_album(
            &self.vm.tree().artists[0].albums[0],
            &std::collections::BTreeMap::new(),
            &self.vm,
        )
    }

    /// Loads long fixture rows without a command or a network request.
    pub(crate) fn load_fit_fixtures(&mut self) {
        let tracks = (1..=3)
            .map(|id| TrackRow {
                id,
                feed_id: id,
                feed_guid: Some(format!("fit-feed-{id}")),
                item_guid: format!("fit-track-{id}"),
                track_title: Some(LONG_TITLE.to_owned()),
                artist_name: Some(LONG_TITLE.to_owned()),
                album_title: Some(LONG_TITLE.to_owned()),
                is_in_library: true,
                ..TrackRow::default()
            })
            .collect::<Vec<_>>();
        self.vm.replace_tree(LibraryTree {
            artists: tracks
                .iter()
                .map(|track| ArtistNode {
                    name: LONG_TITLE.to_owned(),
                    albums: vec![AlbumNode {
                        name: LONG_TITLE.to_owned(),
                        feed_id: Some(track.feed_id),
                        feed_guid: Some(format!("fit-feed-{}", track.feed_id)),
                        feed_url: None,
                        language: None,
                        description: None,
                        image_href: None,
                        named_feeds: Vec::new(),
                        identity_facts: LocalIdentityFacts::default(),
                        metadata_facts: Box::new(FeedMetadataFacts::default()),
                        stored_values: None,
                        tracks: vec![track.clone()],
                    }],
                })
                .collect(),
        });
        self.vm.replace_playlists(
            (1..=3)
                .map(|id| Playlist {
                    id,
                    name: LONG_TITLE.to_owned(),
                    description: Some(LONG_TITLE.to_owned()),
                    track_count: 14,
                    created_at: id,
                    updated_at: id,
                    position: id,
                })
                .collect(),
        );

        let index_feeds = (1..=3).map(index_feed).collect::<Vec<_>>();
        let recent_rows = index_feeds
            .iter()
            .enumerate()
            .map(|(index, feed)| {
                let result = FeedResultDisplay::new(
                    format!("fit-feed-{}", index + 1),
                    feed.title.clone().unwrap_or_default(),
                    SearchResultOrigin::Index,
                )
                .with_secondary_parts(vec![
                    LONG_TITLE.to_owned(),
                    "14 albums · 38 singles".to_owned(),
                ]);
                (
                    SearchResultItemId::try_from(index + 1).expect("small fixture id"),
                    result,
                )
            })
            .collect();
        self.recent_music_page.load_recorded_page(
            RecentFeedsPageBatch {
                rows: recent_rows,
                cursor: None,
                has_more: false,
            },
            false,
        );

        let intent = self
            .release_name_page
            .begin_load(false)
            .expect("first page starts");
        self.release_name_page.finish_load(
            IndexNameListBatch {
                rows: index_feeds,
                cursor: None,
                has_more: false,
            },
            intent.generation,
        );
        let artist_rows = (1..=3)
            .map(|id| ArtistNameRow {
                kind: ArtistNameKind::Publisher,
                name: LONG_TITLE.to_owned(),
                sort_name: LONG_TITLE.to_owned(),
                key: format!("fit-artist-{id}"),
                feed_guid: Some(format!("fit-artist-{id}")),
                image_url: None,
                release_count: Some(52),
                agreed_roles: Some(vec!["artist".to_owned()]),
                confirmed_release_artists: None,
                first_named_count: None,
                stated_rels: Some(vec!["artist".to_owned()]),
                two_way_link_count: Some(52),
                two_way_playlist_link_count: None,
                release_track_counts: Some(std::collections::BTreeMap::from([
                    ("1".to_owned(), 14),
                    ("2".to_owned(), 38),
                ])),
                newest_release_at: Some(1_700_000_000),
            })
            .collect::<Vec<_>>();
        self.artist_pages = ArtistGroupPages::loaded(&artist_rows, false);

        let public_intent = self
            .public_playlist_list
            .begin_load(false)
            .expect("page starts");
        self.public_playlist_list.finish_load(
            IndexNameListBatch {
                rows: (1..=3).map(index_feed).collect(),
                cursor: None,
                has_more: false,
            },
            public_intent.generation,
        );
        let live_intent = self.live_list.begin_load(false).expect("page starts");
        self.live_list.finish_load(
            IndexNameListBatch {
                rows: (1..=3)
                    .map(|id| LiveItem {
                        feed_guid: Some(format!("fit-live-{id}")),
                        live_item_guid: Some(format!("fit-live-item-{id}")),
                        title: Some(LONG_TITLE.to_owned()),
                        feed_title: Some(LONG_TITLE.to_owned()),
                        ..LiveItem::default()
                    })
                    .collect(),
                cursor: None,
                has_more: false,
            },
            live_intent.generation,
        );

        {
            let conn = self.conn.lock().expect("fit fixture database lock");
            for index in 1..=3 {
                let query = if index == 1 {
                    LONG_TITLE.to_owned()
                } else {
                    format!("{}{index}", &LONG_TITLE[..LONG_TITLE.len() - 1])
                };
                crate::db::saved_searches::insert_saved_search(
                    &conn,
                    &query,
                    crate::db::saved_searches::StoredStartTab::Releases,
                    i64::from(index),
                )
                .expect("insert fit fixture search");
            }
        }
        self.reload_saved_searches();

        for (page, rows) in [
            (ListPageKey::Releases, ListView::Rows),
            (ListPageKey::Artists, ListView::Rows),
        ] {
            self.vm.set_list_view(page, rows);
        }
        self.vm
            .set_list_scope(ListPageKey::Releases, ListScope::All);
        self.vm.set_list_scope(ListPageKey::Artists, ListScope::All);

        let report = BroadcastReadinessReport {
            summary: BroadcastReadinessSummary {
                no_route_tag: 3,
                ..Default::default()
            },
            tracks: (1..=3)
                .map(|id| BroadcastReadinessTrack {
                    track_id: id,
                    title: LONG_TITLE.to_owned(),
                    artist: Some(LONG_TITLE.to_owned()),
                    album: Some(LONG_TITLE.to_owned()),
                    path: None,
                    state: BroadcastReadinessState::NoRouteTag,
                    reason: "Fixture row".to_owned(),
                })
                .collect(),
        };
        self.vm.show_inbox_report(&report, &[]);
    }

    /// Sets the destination scope and view for one fixture page.
    pub(crate) fn configure_fit_list(
        &mut self,
        destination: MusicDestination,
        scope: Option<ListScope>,
        view: Option<ListView>,
    ) {
        let key = match destination {
            MusicDestination::Releases => Some(ListPageKey::Releases),
            MusicDestination::Artists => Some(ListPageKey::Artists),
            MusicDestination::Search
            | MusicDestination::Inbox
            | MusicDestination::Playlists
            | MusicDestination::PublicPlaylists
            | MusicDestination::Live => None,
        };
        if let Some(key) = key {
            if let Some(scope) = scope {
                self.vm.set_list_scope(key, scope);
            }
            if let Some(view) = view {
                self.vm.set_list_view(key, view);
            }
        }
    }

    /// Loads a playlist page with long rows. The playlist has three entries.
    /// Track 2 has the "removed from feed" mark, and track 3 is not in the
    /// Library.
    pub(crate) fn load_fit_playlist_page(&mut self) {
        let tracks = (1..=3).map(fit_track_row).collect::<Vec<_>>();
        let playlist = Playlist {
            id: 1,
            name: LONG_TITLE.to_owned(),
            description: Some(LONG_TITLE.to_owned()),
            track_count: i64::try_from(tracks.len()).expect("three fixture tracks"),
            created_at: 1,
            updated_at: 1,
            position: 1,
        };
        self.vm.replace_playlists(vec![playlist.clone()]);
        self.vm.replace_playlist_tracks(tracks.clone());
        self.detail = super::LibraryDetail::Playlist(super::PlaylistDetail { playlist, tracks });
        self.playlist_rss_snapshot = Some(
            crate::runtime::PlaylistRssCheckSnapshot::default().with_fit_removed_mark(
                1,
                2,
                1_700_000_000,
            ),
        );
    }

    /// The key of the singles group page of the fixture tree. The three
    /// fixture artists have one name, so their singles make one group.
    pub(crate) fn fit_singles_group_key() -> SinglesGroupKey {
        SinglesGroupKey(ArtistIdentity::Name(
            crate::view_models::artist_identity::ArtistNameKey::from_text(LONG_TITLE).key,
        ))
    }

    /// Loads the rows of the Releases list in the sort Newest, so that its
    /// singles make one window group, and gives the key of that group. Two
    /// singles are in the Library tree, and one single is an Index row.
    /// Call `load_fit_fixtures` first.
    pub(crate) fn load_fit_window_group(&mut self) -> Option<WindowGroupKey> {
        const DAY: i64 = 86_400;
        let newest = 1_700_000_000;
        let mut tree = self.vm.tree().clone();
        for (index, artist) in tree.artists.iter_mut().enumerate() {
            for album in &mut artist.albums {
                for track in &mut album.tracks {
                    track.pub_date = Some(newest - DAY * i64::try_from(index).unwrap_or(0));
                }
            }
        }
        self.vm.replace_tree(tree);
        let single = |guid: &str, date: i64| {
            let feed = FeedView {
                feed_guid: Some(guid.to_owned()),
                artist: Some(LONG_TITLE.to_owned()),
                title: Some(LONG_TITLE.to_owned()),
                release_kind: Some("single".to_owned()),
                ..FeedView::default()
            };
            (
                SearchResultItemId::try_from(1_usize).expect("small fixture id"),
                FeedResultDisplay::new(
                    format!("index-feed:{guid}"),
                    LONG_TITLE,
                    SearchResultOrigin::Index,
                )
                .with_release_key(
                    ReleaseKey::FeedGuid(guid.to_owned()),
                    ReleaseKind::resolve(Some("single"), 1),
                )
                .with_remote_feed(feed)
                .with_newest_item_at(Some(date)),
            )
        };
        self.recent_music_page.load_recorded_page(
            RecentFeedsPageBatch {
                rows: vec![
                    single("fit-feed-1", newest),
                    single("fit-feed-2", newest - DAY),
                    single("fit-index-single-3", newest - 2 * DAY),
                ],
                cursor: None,
                has_more: false,
            },
            false,
        );
        self.releases_rows()
            .items()
            .iter()
            .find_map(|item| match item {
                crate::view_models::library::ReleasesListItemVm::WindowGroup(tile) => {
                    Some(tile.page_key.clone())
                }
                _ => None,
            })
    }
}

/// One fixture track row with long text. Track 3 is not in the Library.
pub(crate) fn fit_track_row(id: i64) -> TrackRow {
    TrackRow {
        id,
        feed_id: id,
        feed_guid: Some(format!("fit-feed-{id}")),
        item_guid: format!("fit-track-{id}"),
        track_title: Some(LONG_TITLE.to_owned()),
        artist_name: Some(LONG_TITLE.to_owned()),
        album_title: Some(LONG_TITLE.to_owned()),
        feed_title: Some(LONG_TITLE.to_owned()),
        enclosure_url: Some(format!("https://example.invalid/{LONG_TITLE}.mp3")),
        is_in_library: id != 3,
        ..TrackRow::default()
    }
}

/// Builds long Index feed data for item-page checks.
pub(crate) fn index_feed_view() -> FeedView {
    let track = index_track_view();
    FeedView {
        feed_guid: Some("fit-index-feed".to_owned()),
        feed_url: Some(format!("https://example.invalid/{LONG_TITLE}.rss")),
        title: Some(LONG_TITLE.to_owned()),
        artist: Some(LONG_TITLE.to_owned()),
        image_url: Some(format!("https://example.invalid/{LONG_TITLE}.jpg")),
        release_date: Some(1_700_000_000),
        published: Some(LONG_TITLE.to_owned()),
        published_source: Some("MusicIndex"),
        language: Some(LONG_TITLE.to_owned()),
        explicit: Some(false),
        episode_count: Some(3),
        release_kind: Some("album".to_owned()),
        publisher_text: Some(LONG_TITLE.to_owned()),
        description: Some(LONG_TITLE.to_owned()),
        contributors: vec![ContributorView {
            name: Some(LONG_TITLE.to_owned()),
            role: Some(LONG_TITLE.to_owned()),
            group_name: Some(LONG_TITLE.to_owned()),
            href: Some(format!("https://example.invalid/{LONG_TITLE}")),
            image_url: None,
            nostr_npub: None,
        }],
        tracks: vec![track; 3],
        ..FeedView::default()
    }
}

/// Builds long Index track data for item-page checks.
pub(crate) fn index_track_view() -> TrackView {
    TrackView {
        track_guid: Some("fit-index-track".to_owned()),
        feed_guid: Some("fit-index-feed".to_owned()),
        feed_title: Some(LONG_TITLE.to_owned()),
        title: Some(LONG_TITLE.to_owned()),
        artist: Some(LONG_TITLE.to_owned()),
        album: Some(LONG_TITLE.to_owned()),
        album_artist: Some(LONG_TITLE.to_owned()),
        duration_secs: Some(242),
        description: Some(LONG_TITLE.to_owned()),
        image_url: Some(format!("https://example.invalid/{LONG_TITLE}.jpg")),
        audio_url: Some(format!("https://example.invalid/{LONG_TITLE}.mp3")),
        mime: Some("audio/mpeg".to_owned()),
        publisher_text: Some(LONG_TITLE.to_owned()),
        contributors: vec![ContributorView {
            name: Some(LONG_TITLE.to_owned()),
            role: Some(LONG_TITLE.to_owned()),
            group_name: Some(LONG_TITLE.to_owned()),
            href: Some(format!("https://example.invalid/{LONG_TITLE}")),
            image_url: None,
            nostr_npub: None,
        }],
        ..TrackView::default()
    }
}

/// Builds long Index facts for a feed-page check. `other_albums_failure`
/// is the failure text of the request for the albums that are not in the
/// Library.
pub(crate) fn publisher_page_facts(other_albums_failure: Option<String>) -> PublisherPageFacts {
    PublisherPageFacts {
        publisher_feed_guid: "fit-index-feed".to_owned(),
        feed_title: Some(LONG_TITLE.to_owned()),
        funding_links: vec![FundingLink {
            url: format!("https://example.invalid/{LONG_TITLE}"),
            label: Some(LONG_TITLE.to_owned()),
        }],
        confirmed_release_artist_count: Some(1),
        confirmed_release_artists: vec![LONG_TITLE.to_owned()],
        unconfirmed_release_artist_count: Some(1),
        unconfirmed_release_artists: vec![LONG_TITLE.to_owned()],
        co_credited_feeds: vec![CoCreditedFeedFact {
            feed_guid: Some("fit-co-credited-feed".to_owned()),
            title: Some(LONG_TITLE.to_owned()),
            roles: vec![LONG_TITLE.to_owned()],
            album_count: Some(3),
        }],
        other_albums_failure,
        albums: vec![PublisherPageAlbumFact {
            feed_guid: Some("fit-index-release".to_owned()),
            title: Some(LONG_TITLE.to_owned()),
            image_url: Some(format!("https://example.invalid/{LONG_TITLE}.jpg")),
            artist: Some(LONG_TITLE.to_owned()),
            artist_source: Some(LONG_TITLE.to_owned()),
            role: Some(LONG_TITLE.to_owned()),
            publisher_rel: Some(LONG_TITLE.to_owned()),
            music_rel: Some(LONG_TITLE.to_owned()),
            in_library: false,
            ..PublisherPageAlbumFact::default()
        }],
        ..PublisherPageFacts::default()
    }
}

/// Builds long Index rows for the Search destination fit check.
pub(crate) fn index_search_results() -> IndexSearchResultRows {
    IndexSearchResultRows {
        feeds: (1..=3)
            .map(|id| {
                let result = FeedResultDisplay::new(
                    format!("fit-search-feed-{id}"),
                    LONG_TITLE,
                    SearchResultOrigin::Index,
                )
                .with_secondary_parts(vec![
                    LONG_TITLE.to_owned(),
                    "14 albums · 38 singles".to_owned(),
                ]);
                (
                    SearchResultItemId::try_from(id).expect("small fixture id"),
                    result,
                )
            })
            .collect(),
        ..IndexSearchResultRows::default()
    }
}

fn index_feed(id: i64) -> Feed {
    Feed {
        feed_guid: Some(format!("fit-feed-{id}")),
        title: Some(LONG_TITLE.to_owned()),
        release_artist: Some(LONG_TITLE.to_owned()),
        release_kind: Some("album".to_owned()),
        episode_count: Some(14),
        ..Feed::default()
    }
}
