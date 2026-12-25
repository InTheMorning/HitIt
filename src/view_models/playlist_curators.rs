//! The curator facts of the public playlists (musicindex ADR 0081
//! R-CURATOR-4 and musicindex ADR 0119 R-CURATOR-7, ADR 0116 Decision 26).
//!
//! This module gives the Curator row of a playlist page and the rows of
//! the Public playlists list. Each part shows only when the node lists the
//! capability `playlist_links` (Stophammer ADR 0102 §7). The caller then
//! gives a [`PlaylistCurators`] value. Without the capability, the caller
//! gives `None`, and each page shows as before. `MusicIndex` responses are
//! untrusted input. The module has no renderer type.

#![warn(clippy::pedantic)]

use musicindex_publisher::curators::{curator_rows, CuratorOrder, CuratorRouteRow, PlaylistLink};
use musicindex_publisher::roles::{known_roles as agreed_known_roles, role_label, RoleLabel};
use musicindex_publisher::row_text::RowDot;

use crate::api::{Feed, PlaylistPublisherRow, PublisherRelationship, RoleAgreement};
use crate::localization::{self, label, message};
use crate::view_models::artist_identity::UNKNOWN_ARTIST_TEXT;
use crate::view_models::index_name_list::name_sort_key;
use crate::view_models::role_words::{known_roles, KnownRole};

/// The direction of the link row that a playlist gives for the feed that it
/// names (Stophammer ADR 0082 Decision 2).
const MUSIC_TO_PUBLISHER: &str = "music_to_publisher";

/// The author of a playlist with a one-way link.
pub(crate) fn claim_author(author: &str) -> String {
    if author.is_empty() {
        label("playlist-curator-claim-note").to_owned()
    } else {
        message(
            "playlist-curator-author-claim",
            &[("author", author.into())],
        )
    }
}

/// The route state of playlist publishers (musicindex ADR 0119).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum PlaylistPublishersState {
    #[default]
    NotRequested,
    Loading,
    Loaded,
    Failed {
        detail: String,
    },
}

/// The publisher rows in route sequence (ADR 0116 Decision 26).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PlaylistCurators {
    pub(crate) state: PlaylistPublishersState,
    publishers: Vec<PlaylistPublisher>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct PlaylistPublisher {
    feed_guid: String,
    title: String,
    image_url: Option<String>,
    /// The role tokens of the route row, with the roles that `HitIt` does
    /// not know (musicindex ADR 0119 R-CURATOR-8).
    agreed_values: Vec<String>,
    newest_playlist_at: Option<i64>,
    count: Option<i64>,
}

impl PlaylistCurators {
    /// Keeps each route row with a feed GUID.
    #[must_use]
    pub(crate) fn from_publisher_rows(rows: &[PlaylistPublisherRow]) -> Self {
        let publishers = rows
            .iter()
            .filter_map(|row| {
                let feed = &row.feed;
                let guid = non_empty(feed.feed_guid.as_deref())?;
                Some(PlaylistPublisher {
                    feed_guid: guid.to_owned(),
                    title: non_empty(feed.title.as_deref()).unwrap_or(guid).to_owned(),
                    image_url: feed.image_url.clone(),
                    agreed_values: feed.agreed_roles.clone().unwrap_or_default(),
                    newest_playlist_at: row.newest_playlist_at,
                    count: feed.two_way_playlist_link_count,
                })
            })
            .collect();
        Self {
            state: PlaylistPublishersState::Loaded,
            publishers,
        }
    }

    fn release_roles(&self, feed_guid: &str) -> Vec<KnownRole> {
        self.publishers
            .iter()
            .find(|row| row.feed_guid == feed_guid)
            .map_or_else(Vec::new, |row| agreed_known_roles(&row.agreed_values))
    }

    /// Builds curator rows in the selected sequence (musicindex ADR 0119).
    ///
    /// The role of a row joins two sources (musicindex ADR 0081 R-CURATOR-3
    /// items 2 and 5, ADR 0119 R-CURATOR-8 item 2): the `agreed_roles` of the
    /// route row, and the role of each loaded playlist in `feeds` whose
    /// `confirmed_publisher` names the feed with `role_agreement` `both`.
    pub(crate) fn rows(
        &self,
        order: PlaylistCuratorOrder,
        feeds: &[Feed],
    ) -> Vec<PublicPlaylistCuratorVm> {
        let route: Vec<CuratorRouteRow> = self
            .publishers
            .iter()
            .map(|row| CuratorRouteRow {
                feed_guid: row.feed_guid.clone(),
                title: row.title.clone(),
                agreed_roles: Some(row.agreed_values.clone()),
                two_way_playlist_link_count: row.count,
                newest_playlist_at: row.newest_playlist_at,
            })
            .collect();
        let links: Vec<PlaylistLink> = feeds
            .iter()
            .filter_map(|feed| feed.confirmed_publisher.as_ref())
            .map(|publisher| PlaylistLink {
                feed_guid: publisher.feed_guid.trim().to_owned(),
                role: publisher.role.clone(),
                role_agreement: publisher.role_agreement.clone(),
            })
            .collect();
        let (order, reversed) = match order {
            PlaylistCuratorOrder::Newest { reversed } => (CuratorOrder::Newest, reversed),
            PlaylistCuratorOrder::Title { reversed } => (CuratorOrder::Title, reversed),
        };
        curator_rows(&route, &links, order, reversed, localization::language())
            .into_iter()
            .map(|publisher| {
                use crate::view_models::collection_art::{CollectionArtVm, CollectionKind};
                use crate::view_models::format::fmt_date;
                use crate::view_models::library::{DestinationListRowTarget, DestinationListRowVm};
                use crate::view_models::list_selection::RowSelectionVm;
                let image_url = self
                    .publishers
                    .iter()
                    .find(|row| row.feed_guid == publisher.feed_guid)
                    .and_then(|row| row.image_url.as_deref());
                let badge = CuratorBadgeVm::of(publisher.label);
                let count = publisher.count_text;
                let date = publisher.newest_playlist_at.and_then(fmt_date);
                let secondary_text = curator_detail(&badge.word, count.as_deref(), date.as_deref());
                let a11y_label =
                    curator_row_accessible(&publisher.title, &badge.word, count.as_deref());
                PublicPlaylistCuratorVm {
                    badge,
                    row: DestinationListRowVm {
                        element_id: format!(
                            "music-public-playlist-curator-{}",
                            publisher.feed_guid
                        ),
                        label: publisher.title.clone(),
                        secondary_text,
                        a11y_label,
                        thumbnail_href: None,
                        art: Some(CollectionArtVm::resolve(
                            image_url,
                            Vec::<&str>::new(),
                            CollectionKind::Artist,
                        )),
                        open: DestinationListRowTarget::IndexPublisher(publisher.feed_guid.clone()),
                        selection: RowSelectionVm::none(),
                        release_kind: None,
                        duration_label: None,
                        role_from_release: false,
                        feed_roles: publisher.roles,
                        menu: None,
                        download_state: None,
                        marked: false,
                    },
                }
            })
            .collect()
    }
}

/// A destination row and its curator role badge (musicindex ADR 0119).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PublicPlaylistCuratorVm {
    pub(crate) row: crate::view_models::library::DestinationListRowVm,
    pub(crate) badge: CuratorBadgeVm,
}

/// The dot and the role words of a curator feed (musicindex ADR 0032
/// R-DOT-1). The words show with the dot, so color is never the only
/// signal (ADR 0101 Decision 2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CuratorBadgeVm {
    /// The color of the dot.
    pub(crate) dot: RowDot,
    /// The type label, for example "Label · Curator", else "Feed".
    pub(crate) word: String,
    /// The dot is a ring when the feed has no role.
    pub(crate) hollow: bool,
}

impl CuratorBadgeVm {
    fn of(label: RoleLabel) -> Self {
        Self {
            hollow: label.dot == RowDot::Feed,
            dot: label.dot,
            word: label.text,
        }
    }
}

pub(crate) fn curator_row_label() -> &'static str {
    label("playlist-curator-row-label")
}

fn curator_detail(role: &str, count: Option<&str>, date: Option<&str>) -> String {
    match (count, date) {
        (Some(count), Some(date)) => message(
            "playlist-curator-with-count-and-date",
            &[
                ("role", role.into()),
                ("count", count.into()),
                ("date", date.into()),
            ],
        ),
        (Some(count), None) => message(
            "playlist-curator-with-count",
            &[("role", role.into()), ("count", count.into())],
        ),
        (None, Some(date)) => message(
            "playlist-curator-with-date",
            &[("role", role.into()), ("date", date.into())],
        ),
        (None, None) => role.to_owned(),
    }
}

fn curator_row_accessible(title: &str, role: &str, count: Option<&str>) -> String {
    match count {
        Some(count) => message(
            "playlist-curator-list-with-count-accessible",
            &[
                ("title", title.into()),
                ("role", role.into()),
                ("count", count.into()),
            ],
        ),
        None => message(
            "playlist-curator-list-accessible",
            &[("title", title.into()), ("role", role.into())],
        ),
    }
}

/// The Curator row of a playlist page (R-CURATOR-4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PlaylistCuratorVm {
    /// A confirmed link: the row opens the feed page of the curator.
    Feed {
        feed_guid: String,
        title: String,
        badge: CuratorBadgeVm,
        a11y_label: String,
    },
    /// No confirmed link: the author text of the playlist. It ends with
    /// a claim note for a one-way link.
    Author { text: String },
}

/// The facts of the Curator row that the playlist response gives with
/// `include=publisher`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct PlaylistCuratorFacts {
    link: Option<CuratorLink>,
    author: Option<String>,
}

/// The `music_to_publisher` row of a playlist.
#[derive(Clone, Debug, PartialEq, Eq)]
struct CuratorLink {
    feed_guid: String,
    title: String,
    two_way: bool,
    confirmed: bool,
    agreed_roles: Vec<KnownRole>,
}

impl PlaylistCuratorFacts {
    /// The facts of the playlist `feed`, read with `include=publisher`.
    #[must_use]
    pub(crate) fn from_feed(feed: &Feed) -> Self {
        let link = feed
            .publisher
            .iter()
            .flatten()
            .find(|row| {
                row.direction.as_deref() == Some(MUSIC_TO_PUBLISHER)
                    && non_empty(row.publisher_feed_guid.as_deref()).is_some()
            })
            .map(|row| CuratorLink::of(row, feed));
        Self {
            link,
            author: author_text(feed),
        }
    }

    /// The Curator row. `None` when the node does not list `playlist_links`
    /// (`curators` is `None`), or when the playlist gives no curator.
    #[must_use]
    pub(crate) fn row(&self, curators: Option<&PlaylistCurators>) -> Option<PlaylistCuratorVm> {
        let curators = curators?;
        if let Some(link) = self.link.as_ref().filter(|link| link.confirmed) {
            let mut roles = curators.release_roles(&link.feed_guid);
            roles.extend(link.agreed_roles.iter().copied());
            return Some(PlaylistCuratorVm::Feed {
                feed_guid: link.feed_guid.clone(),
                title: link.title.clone(),
                badge: CuratorBadgeVm::of(role_label(&roles, localization::language())),
                a11y_label: message(
                    "playlist-curator-page-accessible",
                    &[("title", link.title.as_str().into())],
                ),
            });
        }
        let one_way = self.link.as_ref().is_some_and(|link| !link.two_way);
        let text = self
            .author
            .clone()
            .or_else(|| self.link.as_ref().map(|link| link.title.clone()))?;
        let text = if one_way { claim_author(&text) } else { text };
        Some(PlaylistCuratorVm::Author { text })
    }
}

impl CuratorLink {
    fn of(row: &PublisherRelationship, feed: &Feed) -> Self {
        let feed_guid = non_empty(row.publisher_feed_guid.as_deref())
            .unwrap_or_default()
            .to_owned();
        let title = non_empty(row.remote_feed_title.as_deref())
            .or_else(|| non_empty(feed.publisher_feed_title.as_deref()))
            .or_else(|| non_empty(row.publisher_feed_url.as_deref()))
            .unwrap_or(&feed_guid)
            .to_owned();
        let two_way = row.two_way_validated == Some(true);
        // Stophammer ADR 0102 §2: `one_side` and null count as confirmed.
        let confirmed = two_way && row.role_agreement != Some(RoleAgreement::Conflict);
        let agreed_roles = if row.role_agreement == Some(RoleAgreement::Both) {
            known_roles(row.role.as_deref())
        } else {
            Vec::new()
        };
        Self {
            feed_guid,
            title,
            two_way,
            confirmed,
            agreed_roles,
        }
    }
}

/// The author text of a playlist. The Index gives the placeholder "Unknown
/// Artist" for a playlist with no named author, and a placeholder is not a
/// name.
fn author_text(feed: &Feed) -> Option<String> {
    non_empty(feed.release_artist.as_deref())
        .filter(|name| name_sort_key(name) != name_sort_key(UNKNOWN_ARTIST_TEXT))
        .map(str::to_owned)
}

/// The heading of the other playlists (musicindex ADR 0119 R-CURATOR-7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct PlaylistGroupHeadingVm {
    pub(crate) element_id: String,
    pub(crate) title: &'static str,
}

/// The curator sequence (ADR 0116 Decision 26).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlaylistCuratorOrder {
    Newest { reversed: bool },
    Title { reversed: bool },
}

/// The text of `value` without its surrounding white space, or `None` when
/// it is empty.
fn non_empty(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|text| !text.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr_0162_curator_row_detail_forms() {
        let role = "Curator";
        let count = Some("2 playlists");
        let date = Some("Mar 1, 2026");
        assert_eq!(curator_detail(role, None, None), "Curator");
        assert_eq!(curator_detail(role, count, None), "Curator · 2 playlists");
        assert_eq!(curator_detail(role, None, date), "Curator · Mar 1, 2026");
        assert_eq!(
            curator_detail(role, count, date),
            "Curator · 2 playlists · Mar 1, 2026"
        );
        assert_eq!(
            curator_row_accessible("Ada", role, None),
            "Ada, Curator. Open the feed page"
        );
        assert_eq!(
            curator_row_accessible("Ada", role, count),
            "Ada, Curator, 2 playlists. Open the feed page"
        );
        assert_eq!(claim_author("Ada"), "Ada (claim)");
        assert_eq!(claim_author(""), "(claim)");
    }

    /// Musicindex ADR 0119 R-CURATOR-8 and ADR 0158 R-AGREED-2: a role that
    /// `HitIt` does not know shows its word with the neutral dot.
    #[test]
    fn musicindex_adr_0119_curator_row_shows_an_agreed_role_that_is_not_known() {
        let route =
            PlaylistCurators::from_publisher_rows(&[serde_json::from_value(serde_json::json!({
                "feed_guid": "studio",
                "title": "Studio",
                "agreed_roles": ["studio"],
                "two_way_playlist_link_count": 1
            }))
            .unwrap()]);
        let rows = route.rows(PlaylistCuratorOrder::Newest { reversed: false }, &[]);
        assert_eq!(rows[0].badge.word, "Studio");
        assert_eq!(rows[0].badge.dot, RowDot::Neutral);
        assert!(!rows[0].badge.hollow);
        assert_eq!(rows[0].row.secondary_text, "Studio · 1 playlist");
    }

    fn feed(value: serde_json::Value) -> Feed {
        serde_json::from_value(value).unwrap()
    }

    fn playlist_with_link(two_way: bool, agreement: &str, role: &str) -> Feed {
        feed(serde_json::json!({
            "feed_guid": "iam",
            "raw_medium": "musicL",
            "title": "IAM",
            "release_artist": "ChadF",
            "publisher": [{
                "direction": "music_to_publisher",
                "publisher_feed_guid": "chadf",
                "remote_feed_title": "ChadF",
                "two_way_validated": two_way,
                "role": role,
                "role_agreement": agreement
            }]
        }))
    }

    fn curators() -> PlaylistCurators {
        PlaylistCurators::from_publisher_rows(&[
            serde_json::from_value(serde_json::json!({"feed_guid": "chadf", "title": "ChadF"}))
                .unwrap(),
            serde_json::from_value(serde_json::json!({
                "feed_guid": "sir-libre",
                "title": "Sir Libre Records",
                "agreed_roles": ["label"]
            }))
            .unwrap(),
        ])
    }

    /// Musicindex ADR 0158 R-AGREED-1: a role with a space is one role, in
    /// `agreed_roles` and in the role of a link. It gives no known role.
    #[test]
    fn adr_0126_a_curator_role_with_a_space_is_one_role() {
        let route =
            PlaylistCurators::from_publisher_rows(&[serde_json::from_value(serde_json::json!({
                "feed_guid": "chadf",
                "title": "ChadF",
                "agreed_roles": ["record label"]
            }))
            .unwrap()]);
        assert!(route.release_roles("chadf").is_empty());

        let feed = playlist_with_link(true, "both", "record label");
        let link = PlaylistCuratorFacts::from_feed(&feed)
            .link
            .expect("the playlist has a link");
        assert!(link.agreed_roles.is_empty());
    }

    /// Stophammer ADR 0102 §7: without `playlist_links`, no Curator row.
    #[test]
    fn musicindex_adr_0081_curator_4_no_row_without_the_capability() {
        let facts = PlaylistCuratorFacts::from_feed(&playlist_with_link(true, "both", "curator"));
        assert_eq!(facts.row(None), None);
    }

    /// R-CURATOR-4 item 1: a confirmed link opens the feed page. The badge
    /// gives the role words with the dot.
    #[test]
    fn musicindex_adr_0081_curator_4_confirmed_link_opens_the_feed() {
        let facts = PlaylistCuratorFacts::from_feed(&playlist_with_link(true, "both", "curator"));
        let Some(PlaylistCuratorVm::Feed {
            feed_guid,
            title,
            badge,
            a11y_label,
        }) = facts.row(Some(&curators()))
        else {
            panic!("a confirmed link gives a feed row");
        };
        assert_eq!(feed_guid, "chadf");
        assert_eq!(title, "ChadF");
        assert_eq!(badge.word, "Curator");
        assert!(!badge.hollow);
        assert_eq!(a11y_label, "Curator, ChadF. Open the feed page");

        // Stophammer ADR 0102 §2: `one_side` counts as confirmed, but it
        // gives no agreed role.
        let one_side =
            PlaylistCuratorFacts::from_feed(&playlist_with_link(true, "one_side", "curator"));
        let Some(PlaylistCuratorVm::Feed { badge, .. }) = one_side.row(Some(&curators())) else {
            panic!("one_side is confirmed");
        };
        assert_eq!(badge.word, "Feed");
        assert!(badge.hollow);
    }

    /// R-CURATOR-4 item 2: a one-way link gives the author text and the
    /// note. A conflict link gives the author text only.
    #[test]
    fn musicindex_adr_0081_curator_4_unconfirmed_links_give_the_author_text() {
        let one_way =
            PlaylistCuratorFacts::from_feed(&playlist_with_link(false, "both", "curator"));
        assert_eq!(
            one_way.row(Some(&curators())),
            Some(PlaylistCuratorVm::Author {
                text: "ChadF (claim)".to_owned()
            })
        );
        let conflict =
            PlaylistCuratorFacts::from_feed(&playlist_with_link(true, "conflict", "label"));
        assert_eq!(
            conflict.row(Some(&curators())),
            Some(PlaylistCuratorVm::Author {
                text: "ChadF".to_owned()
            })
        );
        let no_link = PlaylistCuratorFacts::from_feed(&feed(serde_json::json!({
            "feed_guid": "x", "release_artist": "Unknown Artist"
        })));
        assert_eq!(no_link.row(Some(&curators())), None);
    }

    /// The release roles of the route join the curator role of the link.
    #[test]
    fn musicindex_adr_0081_curator_4_label_curator_badge() {
        let mut playlist = playlist_with_link(true, "both", "curator");
        playlist.publisher.as_mut().unwrap()[0].publisher_feed_guid = Some("sir-libre".to_owned());
        let Some(PlaylistCuratorVm::Feed { badge, .. }) =
            PlaylistCuratorFacts::from_feed(&playlist).row(Some(&curators()))
        else {
            panic!("a confirmed link gives a feed row");
        };
        assert_eq!(badge.word, "Label · Curator");
        assert_eq!(badge.dot, RowDot::Role(KnownRole::Label));
    }

    /// Musicindex ADR 0119 R-CURATOR-8 item 2: a curator row joins the
    /// route roles and the roles of the confirmed playlist links that both
    /// sides state. A one-side role adds nothing.
    #[test]
    fn musicindex_adr_0119_curator_row_joins_link_roles() {
        let feeds: Vec<Feed> = serde_json::from_value(serde_json::json!([
            {"feed_guid": "p1", "confirmed_publisher":
                {"feed_guid": "chadf", "role": "curator", "role_agreement": "both"}},
            {"feed_guid": "p2", "confirmed_publisher":
                {"feed_guid": "sir-libre", "role": "curator", "role_agreement": "feed"}}
        ]))
        .unwrap();
        let rows = curators().rows(PlaylistCuratorOrder::Title { reversed: false }, &feeds);
        let words: Vec<_> = rows.iter().map(|row| row.badge.word.as_str()).collect();
        assert_eq!(words, ["Curator", "Label"]);
        assert!(!rows[0].badge.hollow);
        let none = curators().rows(PlaylistCuratorOrder::Title { reversed: false }, &[]);
        assert_eq!(none[0].badge.word, "Feed");
        assert!(none[0].badge.hollow);
    }
}
