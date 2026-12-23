//! The named feeds and artist pages of an album (ADR 0126 Decision 11.6).

#![warn(clippy::pedantic)]

use std::collections::{BTreeMap, BTreeSet};

use musicindex_publisher::names::{credit_match, publisher_names};

use crate::api::NamedFeedEntry;
use crate::view_models::artist_identity::ArtistIdentity;
use crate::view_models::role_words::{known_roles, KnownRole};

/// The `role_agreement` value that tells that both sides agree on the role
/// of a named feed link (ADR 0085 Decision 6).
const ROLE_AGREEMENT_BOTH: &str = "both";

/// One feed that an album names, in its RSS sequence (ADR 0085 Decision 6).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct NamedFeed {
    pub(crate) feed_guid: String,
    /// The title of the feed, when the app knows it.
    pub(crate) title: Option<String>,
    pub(crate) position: Option<i64>,
    /// The role set of the link, joined by `", "`.
    pub(crate) role: Option<String>,
    /// `both`, `one_side`, `conflict`, or `None`.
    pub(crate) role_agreement: Option<String>,
    /// The raw `rel` of the feed side, and of the album side.
    pub(crate) feed_rel: Option<String>,
    pub(crate) album_rel: Option<String>,
    /// `two_way_validated` of the link: the two feeds name each other.
    pub(crate) confirmed: bool,
    /// The channel image URL of the feed, as `MusicIndex` reports it (ADR
    /// 0084 Decision 12, migration 20). `None` when the app knows no image.
    pub(crate) image_url: Option<String>,
}

/// Gives the feed title and whether the title came from the feed (ADR 0116).
pub(crate) fn group_title<'a>(
    identity: &ArtistIdentity,
    feeds: impl IntoIterator<Item = (&'a str, Option<&'a str>)>,
    fallback: &'a str,
) -> (&'a str, bool) {
    if let ArtistIdentity::Publisher(guid) = identity {
        if let Some(title) = feeds.into_iter().find_map(|(feed_guid, title)| {
            (feed_guid == guid)
                .then_some(title)
                .flatten()
                .map(str::trim)
                .filter(|title| !title.is_empty())
        }) {
            return (title, true);
        }
    }
    (fallback, false)
}

/// One artist page and its position in the named feed list
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ArtistPage {
    pub(crate) feed_index: usize,
    pub(crate) kind: ArtistPageKind,
}

/// The source of the artist role (ADR 0126 Decision 11.6)
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ArtistPageKind {
    Stated,
    FromRelease,
}

/// Sorts `feeds` by position (ADR 0085 Decision 6). A null position comes
/// after each known position. Equal positions sort by `feed_guid`. No other
/// value changes the sequence.
pub(crate) fn sort_named_feeds(feeds: &mut [NamedFeed]) {
    feeds.sort_by(|a, b| {
        (a.position.is_none(), a.position)
            .cmp(&(b.position.is_none(), b.position))
            .then_with(|| a.feed_guid.cmp(&b.feed_guid))
    });
}

/// The named feeds of a `MusicIndex` release row, from its `named_feeds`
/// entries (ADR 0084 packet 026). Each entry gives one [`NamedFeed`]:
///
/// - The rank `album_names_rank` is the position.
/// - `confirmed` is `two_way_validated == Some(true)`, the same read as a
///   Library link (ADR 0085 Decision 2, packet 026 decision D3).
/// - The entry gives no `rel` and no image, so these are `None`.
///
/// The result follows the same sequence as the Library feeds.
#[must_use]
pub(crate) fn index_named_feeds(entries: &[NamedFeedEntry]) -> Vec<NamedFeed> {
    let mut feeds: Vec<NamedFeed> = entries
        .iter()
        .map(|entry| NamedFeed {
            feed_guid: entry.publisher_feed_guid.clone(),
            title: entry.remote_feed_title.clone(),
            position: entry.album_names_rank,
            role: entry.role.clone(),
            role_agreement: entry
                .role_agreement
                .as_ref()
                .map(|agreement| agreement.as_str().to_owned()),
            feed_rel: None,
            album_rel: None,
            confirmed: entry.two_way_validated == Some(true),
            image_url: None,
        })
        .collect();
    sort_named_feeds(&mut feeds);
    feeds
}

/// Gives one page per artist feed GUID in RSS sequence (ADR 0126 Decision 11.6)
///
/// The title of a confirmed feed without an agreed role can agree with the release credit.
/// If no page qualifies, a primary feed with such a link can supply the page.
#[must_use]
pub(crate) fn artist_pages(feeds: &[NamedFeed], credit: &str) -> Vec<ArtistPage> {
    let mut seen = BTreeSet::new();
    let mut pages: Vec<_> = feeds
        .iter()
        .enumerate()
        .filter_map(|(feed_index, feed)| {
            let kind = if feed.role_agreement.as_deref() == Some(ROLE_AGREEMENT_BOTH)
                && known_roles(feed.role.as_deref()).contains(&KnownRole::Artist)
            {
                ArtistPageKind::Stated
            } else if can_take_role_from_release(feed)
                && feed.title.as_deref().is_some_and(|title| {
                    credit_match(credit, &publisher_names(title, None, None)).is_some()
                })
            {
                ArtistPageKind::FromRelease
            } else {
                return None;
            };
            seen.insert(feed.feed_guid.as_str())
                .then_some(ArtistPage { feed_index, kind })
        })
        .collect();
    if pages.is_empty() && feeds.first().is_some_and(can_take_role_from_release) {
        pages.push(ArtistPage {
            feed_index: 0,
            kind: ArtistPageKind::FromRelease,
        });
    }
    pages
}

fn can_take_role_from_release(feed: &NamedFeed) -> bool {
    feed.confirmed
        && !matches!(
            feed.role_agreement.as_deref(),
            Some(ROLE_AGREEMENT_BOTH | "conflict")
        )
}

/// The titles of the confirmed labels of `feeds`, in their sequence (ADR 0080
/// Decision 3). A confirmed label is a named feed whose link has
/// `role_agreement` `both` and a role set that contains `label`. A feed with
/// no title gives no value, and a repeated title appears once.
#[must_use]
pub(crate) fn confirmed_label_titles(feeds: &[NamedFeed]) -> Vec<String> {
    let mut titles = Vec::<String>::new();
    for feed in feeds {
        if feed.role_agreement.as_deref() != Some(ROLE_AGREEMENT_BOTH)
            || !known_roles(feed.role.as_deref()).contains(&KnownRole::Label)
        {
            continue;
        }
        let Some(title) = feed
            .title
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty())
        else {
            continue;
        };
        if !titles.iter().any(|known| known == title) {
            titles.push(title.to_owned());
        }
    }
    titles
}

/// The channel image of each named feed, by feed GUID (ADR 0084 Decision
/// 12). The image belongs to the feed, but the app stores it with each
/// album that names the feed. An album that the app did not hydrate after
/// migration 20 has no image. This map gives the image of a feed from each
/// album that names it, so that all rows of one feed show the same image.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct FeedImages<'a> {
    by_feed_guid: BTreeMap<&'a str, &'a str>,
}

impl<'a> FeedImages<'a> {
    /// Builds the map from `feeds`. For each feed GUID, the first image in
    /// the sequence of `feeds` that is not empty after a trim is the image.
    #[must_use]
    pub(crate) fn from_feeds<I>(feeds: I) -> Self
    where
        I: IntoIterator<Item = &'a NamedFeed>,
    {
        let mut by_feed_guid = BTreeMap::new();
        for feed in feeds {
            let Some(url) = feed.image_url.as_deref().map(str::trim) else {
                continue;
            };
            if !url.is_empty() {
                by_feed_guid.entry(feed.feed_guid.as_str()).or_insert(url);
            }
        }
        Self { by_feed_guid }
    }

    /// The channel image of the feed `feed_guid`. `None` when no album
    /// gives an image for that feed.
    #[must_use]
    pub(crate) fn get(&self, feed_guid: &str) -> Option<&'a str> {
        self.by_feed_guid.get(feed_guid).copied()
    }

    /// Each feed GUID of this map, with its channel image, in GUID order.
    /// This map borrows its text from the tree. A caller copies these
    /// pairs into an owned map, so the copy does not need the tree.
    #[must_use]
    pub(crate) fn entries(&self) -> Vec<(&'a str, &'a str)> {
        self.by_feed_guid
            .iter()
            .map(|(&guid, &href)| (guid, href))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(feed_guid: &str, position: Option<i64>) -> NamedFeed {
        NamedFeed {
            feed_guid: feed_guid.to_owned(),
            title: None,
            position,
            role: None,
            role_agreement: None,
            feed_rel: None,
            album_rel: None,
            confirmed: false,
            image_url: None,
        }
    }

    /// R85-3-01: `sort_named_feeds` gives the position sequence. A null
    /// position comes after each known position. Equal positions sort by
    /// feed GUID.
    #[test]
    fn adr_0085_named_feeds_sort_orders_by_position_then_guid() {
        let mut feeds = vec![
            feed("c", None),
            feed("b", Some(1)),
            feed("a", Some(1)),
            feed("z", Some(0)),
        ];
        sort_named_feeds(&mut feeds);
        let guids: Vec<&str> = feeds.iter().map(|f| f.feed_guid.as_str()).collect();
        assert_eq!(guids, vec!["z", "a", "b", "c"]);
    }

    #[test]
    fn adr_0126_artist_pages_keep_each_stated_feed_in_rss_sequence() {
        let stated = |guid, rank| NamedFeed {
            role: Some("artist".to_owned()),
            role_agreement: Some("both".to_owned()),
            ..feed(guid, Some(rank))
        };
        let feeds = [
            feed("unconfirmed", Some(0)),
            stated("z-first", 1),
            stated("a-second", 2),
            stated("z-first", 3),
        ];
        assert_eq!(
            artist_pages(&feeds, "A & B"),
            [
                ArtistPage {
                    feed_index: 1,
                    kind: ArtistPageKind::Stated
                },
                ArtistPage {
                    feed_index: 2,
                    kind: ArtistPageKind::Stated
                },
            ]
        );
    }

    #[test]
    fn adr_0126_artist_pages_include_a_confirmed_credit_match() {
        let feeds = [
            NamedFeed {
                confirmed: true,
                ..feed("primary", Some(0))
            },
            NamedFeed {
                title: Some("B".to_owned()),
                confirmed: true,
                role_agreement: Some("one_side".to_owned()),
                ..feed("matching", Some(1))
            },
            NamedFeed {
                role: Some("artist".to_owned()),
                role_agreement: Some("both".to_owned()),
                ..feed("stated", Some(2))
            },
            NamedFeed {
                title: Some("B".to_owned()),
                ..feed("unconfirmed", Some(3))
            },
        ];
        assert_eq!(
            artist_pages(&feeds, "A & B"),
            [
                ArtistPage {
                    feed_index: 1,
                    kind: ArtistPageKind::FromRelease
                },
                ArtistPage {
                    feed_index: 2,
                    kind: ArtistPageKind::Stated
                },
            ]
        );
    }

    #[test]
    fn adr_0126_artist_pages_use_only_the_eligible_primary_feed_as_fallback() {
        let primary = NamedFeed {
            title: Some("First Feed".to_owned()),
            confirmed: true,
            ..feed("primary", Some(0))
        };
        let secondary = NamedFeed {
            title: Some("Other Feed".to_owned()),
            confirmed: true,
            ..feed("secondary", Some(1))
        };
        let fallback = [ArtistPage {
            feed_index: 0,
            kind: ArtistPageKind::FromRelease,
        }];
        assert_eq!(
            artist_pages(&[primary.clone(), secondary.clone()], "A & B"),
            fallback
        );

        let one_side = NamedFeed {
            role_agreement: Some("one_side".to_owned()),
            ..primary.clone()
        };
        assert_eq!(artist_pages(&[one_side], "A & B"), fallback);

        let conflict = NamedFeed {
            role_agreement: Some("conflict".to_owned()),
            ..primary.clone()
        };
        assert!(artist_pages(&[conflict, secondary], "First Feed").is_empty());

        let unconfirmed = NamedFeed {
            confirmed: false,
            ..primary
        };
        assert!(artist_pages(&[unconfirmed], "First Feed").is_empty());
    }

    /// R85-3-04: a primary feed with agreed `label`, and no other agreed
    /// `artist`, gives `None`.
    #[test]
    fn adr_0126_artist_pages_exclude_an_agreed_non_artist_role() {
        let feeds = vec![NamedFeed {
            role: Some("label".to_owned()),
            role_agreement: Some("both".to_owned()),
            confirmed: true,
            title: Some("A".to_owned()),
            ..feed("primary", Some(0))
        }];
        assert!(artist_pages(&feeds, "A & B").is_empty());
    }

    #[test]
    fn adr_0126_artist_pages_are_empty_without_named_feeds() {
        assert!(artist_pages(&[], "A & B").is_empty());
    }

    /// R26-03 (ADR 0084 packet 026): `index_named_feeds` gives the rank as
    /// the position, the role, the agreement and `confirmed` from
    /// `two_way_validated`, in the RSS sequence. The entries follow the
    /// recorded Sir Libre Records rows of 2026-10-21.
    #[test]
    fn adr_0084_index_singles_r26_03_index_named_feeds() {
        let entries: Vec<NamedFeedEntry> = serde_json::from_value(serde_json::json!([
            {"publisher_feed_guid": "34bf795f-f551-4db1-8877-ad19aa5f89c8",
             "remote_feed_title": "Sir Libre Records", "album_names_rank": 2,
             "role": "label", "role_agreement": "both", "two_way_validated": true},
            {"publisher_feed_guid": "artist-guid", "remote_feed_title": "An artist",
             "album_names_rank": 1, "role": null, "role_agreement": null,
             "two_way_validated": false},
            {"publisher_feed_guid": "older-guid", "album_names_rank": null}
        ]))
        .expect("the recorded entries decode");

        let feeds = index_named_feeds(&entries);
        let guids: Vec<&str> = feeds.iter().map(|feed| feed.feed_guid.as_str()).collect();
        assert_eq!(
            guids,
            [
                "artist-guid",
                "34bf795f-f551-4db1-8877-ad19aa5f89c8",
                "older-guid"
            ],
            "the rank gives the sequence, and a null rank comes last"
        );
        assert_eq!(feeds[0].position, Some(1));
        assert_eq!(feeds[0].title.as_deref(), Some("An artist"));
        assert!(!feeds[0].confirmed);
        assert_eq!(feeds[1].position, Some(2));
        assert_eq!(feeds[1].role.as_deref(), Some("label"));
        assert_eq!(feeds[1].role_agreement.as_deref(), Some("both"));
        assert!(feeds[1].confirmed);
        assert!(!feeds[2].confirmed, "no two_way_validated is not confirmed");
        for feed in &feeds {
            assert_eq!(feed.feed_rel, None);
            assert_eq!(feed.album_rel, None);
            assert_eq!(feed.image_url, None);
        }
    }

    /// ADR 0080 Decision 12: a confirmed label has the role `label` and
    /// `role_agreement` `both`. The titles keep the RSS sequence.
    #[test]
    fn adr_0080_label_confirmed_label_titles_follow_the_agreement_and_the_role() {
        let named =
            |guid: &str, title: Option<&str>, role: Option<&str>, agreement: Option<&str>| {
                NamedFeed {
                    title: title.map(str::to_owned),
                    role: role.map(str::to_owned),
                    role_agreement: agreement.map(str::to_owned),
                    ..feed(guid, None)
                }
            };
        let feeds = vec![
            named("a", Some("First"), Some("label"), Some("both")),
            named("b", Some("Conflict"), Some("label"), Some("conflict")),
            named("c", Some("No agreement"), Some("label"), None),
            named("d", Some("Artist"), Some("artist"), Some("both")),
            named("e", Some("Record label"), Some("recordLabel"), Some("both")),
            named("f", None, Some("label"), Some("both")),
            named("g", Some("Second"), Some("Artist, Label"), Some("both")),
        ];
        assert_eq!(confirmed_label_titles(&feeds), vec!["First", "Second"]);
    }
}
