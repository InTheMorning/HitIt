//! The Library and Music Index values in the field list (ADR 0126 Decision 23).
//!
//! The Library gives artist names, release titles and playlist names.
//! Music Index gives artist names, release titles and hosts after a pause.
//! The node must list the capability `host_list` to give hosts.
//!
//! Each Library text and each `MusicIndex` name is untrusted input. A text
//! with a control character, a bidirectional control character or more
//! than [`FIELD_VALUE_MAX_CHARS`] characters gives no value. A usable text
//! stays exact.
//!
//! The module reads the field syntax only through `search_query`. It has
//! no GPUI type, no SQL and no I/O.

#![warn(clippy::pedantic)]

use crate::localization;
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use crate::db;
use crate::view_models::index_name_list::name_sort_key;
use crate::view_models::library::{AlbumNode, LibraryTree};
use crate::view_models::search_query::{
    cursor_term, unquote_field_value_prefix, CursorPartial, QueryFieldName, QueryScope, SearchQuery,
};

/// The most Library rows that one field shows.
pub(crate) const LIBRARY_VALUE_ROW_LIMIT: usize = 8;

/// The maximum number of Music Index rows for one field.
pub(crate) const INDEX_VALUE_ROW_LIMIT: usize = 8;

/// The most characters of a usable value text.
pub(crate) const FIELD_VALUE_MAX_CHARS: usize = 200;

/// The source of one value row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FieldValueSource {
    /// The Library holds the value.
    Library,
    /// `MusicIndex` gave the value.
    Index,
}

impl FieldValueSource {
    /// The word of the source mark.
    #[must_use]
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Library => localization::label("search-field-value-source-library"),
            Self::Index => localization::label("search-field-value-source-index"),
        }
    }
}

/// One Library value and its sort key.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct FieldValueEntry {
    /// The value text, as the Library holds it.
    pub(crate) text: String,
    /// `name_sort_key` of the text.
    pub(crate) key: String,
}

/// The distinct Library values of `artist:`, `release:` and `playlist:`,
/// each list in key order.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct LibraryFieldValues {
    artists: Vec<FieldValueEntry>,
    releases: Vec<FieldValueEntry>,
    playlists: Vec<FieldValueEntry>,
    /// The feed hosts of the Library releases. They give only the runnable
    /// example of `host:`, and no value rows (musicindex ADR 0062
    /// R-QUERY-17 items 2 and 3).
    hosts: Vec<FieldValueEntry>,
}

/// The Library values with no entry. Only the tests use it.
#[cfg(test)]
const NO_LIBRARY_VALUES: LibraryFieldValues = LibraryFieldValues {
    artists: Vec::new(),
    releases: Vec::new(),
    playlists: Vec::new(),
    hosts: Vec::new(),
};

impl LibraryFieldValues {
    /// Reads the values from the Library tree and the playlists.
    ///
    /// The artists come from `artist_name` and `album_artist_name` of each
    /// track. The releases come from `album_title` and `feed_title` of each
    /// track. The playlists come from the name of each playlist. These are
    /// the columns that the Library search matches (ADR 0087 packet 002).
    #[must_use]
    pub(crate) fn from_library(tree: &LibraryTree, playlists: &[db::Playlist]) -> Self {
        let mut artists: BTreeSet<&str> = BTreeSet::new();
        let mut releases: BTreeSet<&str> = BTreeSet::new();
        let albums = || tree.artists.iter().flat_map(|artist| artist.albums.iter());
        let hosts: BTreeSet<String> = albums().filter_map(AlbumNode::feed_host).collect();
        let tracks = albums().flat_map(|album| album.tracks.iter());
        for track in tracks {
            artists.extend(track.artist_name.as_deref());
            artists.extend(track.album_artist_name.as_deref());
            releases.extend(track.album_title.as_deref());
            releases.extend(track.feed_title.as_deref());
        }
        let artists: Vec<&str> = artists.into_iter().collect();
        let releases: Vec<&str> = releases.into_iter().collect();
        let playlists: Vec<&str> = playlists
            .iter()
            .map(|playlist| playlist.name.as_str())
            .collect();
        let hosts: Vec<&str> = hosts.iter().map(String::as_str).collect();
        Self {
            hosts: entries(&hosts),
            ..Self::from_texts(&artists, &releases, &playlists)
        }
    }

    /// Makes the three lists from texts. Each list keeps one entry for each
    /// key, with the text that comes first in `String` order. A text that
    /// is not usable gives no entry.
    #[must_use]
    pub(crate) fn from_texts(artists: &[&str], releases: &[&str], playlists: &[&str]) -> Self {
        Self {
            artists: entries(artists),
            releases: entries(releases),
            playlists: entries(playlists),
            hosts: Vec::new(),
        }
    }

    /// One value of `field` for a runnable example, picked by `seed`.
    ///
    /// The value comes from the loaded Library data, so no request runs
    /// (musicindex ADR 0058 R-QUERY-12). The loaded data has no track title,
    /// so `title:` gets no value. The result is `None` when the field has no
    /// loaded value.
    #[must_use]
    pub(crate) fn example_value(&self, field: QueryFieldName, seed: u64) -> Option<&str> {
        let (list, salt) = match field {
            QueryFieldName::Artist => (&self.artists, 0x9E37_79B9_7F4A_7C15_u64),
            QueryFieldName::Release => (&self.releases, 0xC2B2_AE3D_27D4_EB4F),
            QueryFieldName::Playlist => (&self.playlists, 0x1656_67B1_9E37_79F9),
            QueryFieldName::Host => (&self.hosts, 0x27D4_EB2F_1656_67C5),
            _ => return None,
        };
        if list.is_empty() {
            return None;
        }
        // A multiplicative mix, so that two next seeds give far entries.
        let mixed = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ salt;
        let index = usize::try_from(mixed % list.len() as u64).ok()?;
        list.get(index).map(|entry| entry.text.as_str())
    }

    /// The entries of `field` that match the typed `prefix`.
    ///
    /// `prefix` is the typed value with its quote and its escapes read, as
    /// the crate gives it. The match key is the sort key of the prefix. An entry matches when its key holds the match key. The
    /// entries whose key starts with the match key come first. Each group
    /// is in key order. The result has at most [`LIBRARY_VALUE_ROW_LIMIT`]
    /// entries. A field other than `artist:`, `release:` and `playlist:`
    /// gives no entry.
    #[must_use]
    pub(crate) fn matching(&self, field: QueryFieldName, prefix: &str) -> Vec<&FieldValueEntry> {
        let list = match field {
            QueryFieldName::Artist => &self.artists,
            QueryFieldName::Release => &self.releases,
            QueryFieldName::Playlist => &self.playlists,
            QueryFieldName::Role
            | QueryFieldName::Title
            | QueryFieldName::Kind
            | QueryFieldName::In
            | QueryFieldName::After
            | QueryFieldName::Before
            | QueryFieldName::Duration
            | QueryFieldName::Host
            | QueryFieldName::Is
            | QueryFieldName::Has => return Vec::new(),
        };
        let match_key = name_sort_key(prefix);
        let starts = list
            .iter()
            .filter(|entry| entry.key.starts_with(&match_key));
        let inside = list
            .iter()
            .filter(|entry| !entry.key.starts_with(&match_key) && entry.key.contains(&match_key));
        starts.chain(inside).take(LIBRARY_VALUE_ROW_LIMIT).collect()
    }
}

/// The distinct usable entries of `texts`, in key order.
fn entries(texts: &[&str]) -> Vec<FieldValueEntry> {
    let mut by_key: BTreeMap<String, &str> = BTreeMap::new();
    for text in texts
        .iter()
        .copied()
        .filter(|text| value_text_is_usable(text))
    {
        match by_key.entry(name_sort_key(text)) {
            Entry::Vacant(slot) => {
                slot.insert(text);
            }
            Entry::Occupied(mut slot) => {
                if text < *slot.get() {
                    slot.insert(text);
                }
            }
        }
    }
    by_key
        .into_iter()
        .map(|(key, text)| FieldValueEntry {
            text: text.to_owned(),
            key,
        })
        .collect()
}

/// A field that can request names from Music Index.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum IndexValueField {
    Artist,
    Release,
    Host,
}

/// The field and the sort key of the typed prefix.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct FieldValueRequestKey {
    pub(crate) field: IndexValueField,
    pub(crate) prefix_key: String,
}

/// The state of the Music Index name request.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) enum IndexFieldValues {
    /// No request applies to the text.
    #[default]
    NotRequested,
    /// The pause or the request for `key` runs.
    Loading { key: FieldValueRequestKey },
    /// The usable names of the answer for `key`.
    Loaded {
        key: FieldValueRequestKey,
        names: Vec<String>,
    },
    /// The request for `key` failed.
    Failed { key: FieldValueRequestKey },
}

impl IndexFieldValues {
    /// Keeps the first eight distinct usable names that start with the prefix.
    #[must_use]
    pub(crate) fn loaded(key: FieldValueRequestKey, names: Vec<String>) -> Self {
        let mut seen = BTreeSet::new();
        let names = names
            .into_iter()
            .filter(|name| value_text_is_usable(name))
            .filter(|name| {
                let name_key = name_sort_key(name);
                name_key.starts_with(&key.prefix_key) && seen.insert(name_key)
            })
            .take(INDEX_VALUE_ROW_LIMIT)
            .collect();
        Self::Loaded { key, names }
    }

    /// The key of the request, or `None` for `NotRequested`.
    #[must_use]
    pub(crate) fn key(&self) -> Option<&FieldValueRequestKey> {
        match self {
            Self::NotRequested => None,
            Self::Loading { key } | Self::Loaded { key, .. } | Self::Failed { key } => Some(key),
        }
    }
}

/// The two sources of the value rows.
#[derive(Clone, Copy, Debug)]
pub(crate) struct FieldValueRows<'a> {
    /// The Library values.
    pub(crate) library: &'a LibraryFieldValues,
    /// The state of the `MusicIndex` name request.
    pub(crate) index: &'a IndexFieldValues,
    pub(crate) host_list: bool,
}

/// The empty sources have no production caller. The tests of packet 004
/// call them.
#[cfg(test)]
impl FieldValueRows<'static> {
    /// No Library value and no request.
    pub(crate) const EMPTY: Self = Self {
        library: &NO_LIBRARY_VALUES,
        index: &IndexFieldValues::NotRequested,
        host_list: false,
    };
}

/// Gives the request key for a typed prefix (ADR 0126 Decision 23).
///
/// A Library-only query or a scope conflict gives no key.
#[must_use]
pub(crate) fn field_value_request_key(
    text: &str,
    cursor: usize,
    host_list: bool,
) -> Option<FieldValueRequestKey> {
    let CursorPartial::FieldValue { field, prefix, .. } = cursor_term(text, cursor).partial else {
        return None;
    };
    let field = match field {
        QueryFieldName::Artist => IndexValueField::Artist,
        QueryFieldName::Release => IndexValueField::Release,
        QueryFieldName::Host if host_list => IndexValueField::Host,
        _ => return None,
    };
    let prefix_key = name_sort_key(&unquote_field_value_prefix(&prefix));
    if prefix_key.is_empty() {
        return None;
    }
    match SearchQuery::parse(text).scope() {
        QueryScope::Everything | QueryScope::IndexOnly => {
            Some(FieldValueRequestKey { field, prefix_key })
        }
        QueryScope::LibraryOnly | QueryScope::Conflict => None,
    }
}

/// `true` when a Library text or a `MusicIndex` name can be one value row.
///
/// An empty text, a text of whitespace only, a text with a control
/// character or a bidirectional control character, and a text with more
/// than [`FIELD_VALUE_MAX_CHARS`] characters are not usable.
fn value_text_is_usable(text: &str) -> bool {
    !text.trim().is_empty()
        && text.chars().count() <= FIELD_VALUE_MAX_CHARS
        && !text
            .chars()
            .any(|ch| ch.is_control() || is_bidirectional_control(ch))
}

/// `true` for U+202A to U+202E and U+2066 to U+2069.
fn is_bidirectional_control(ch: char) -> bool {
    matches!(ch, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::TrackRow;
    use crate::view_models::library::{AlbumNode, ArtistNode};
    use crate::views::{FeedMetadataFacts, LocalIdentityFacts};

    fn library_h() -> LibraryFieldValues {
        LibraryFieldValues::from_texts(
            &["Haleen", "Haleen Moss", "Shaleen", "jSmovie"],
            &["Aged Friends"],
            &["Friday show", "Monday mix"],
        )
    }

    fn texts(entries: &[&FieldValueEntry]) -> Vec<String> {
        entries.iter().map(|entry| entry.text.clone()).collect()
    }

    fn artist_key(prefix: &str) -> FieldValueRequestKey {
        FieldValueRequestKey {
            field: IndexValueField::Artist,
            prefix_key: prefix.to_owned(),
        }
    }

    fn loaded_names(values: &IndexFieldValues) -> Vec<String> {
        match values {
            IndexFieldValues::Loaded { names, .. } => names.clone(),
            other => panic!("{other:?} is not Loaded"),
        }
    }

    /// R87-5-01: the prefix matches come first, then the contains matches.
    /// Another field gives no entry. A list gives at most 8 entries.
    #[test]
    fn adr_0087_field_values_r87_5_01_matching_puts_prefix_matches_first() {
        let values = library_h();
        assert_eq!(
            texts(&values.matching(QueryFieldName::Artist, "hal")),
            vec!["Haleen", "Haleen Moss", "Shaleen"]
        );
        assert!(values.matching(QueryFieldName::Title, "hal").is_empty());
        assert_eq!(values.matching(QueryFieldName::Artist, "").len(), 4);

        let many: Vec<String> = (0..12).map(|index| format!("Artist {index:02}")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        let values = LibraryFieldValues::from_texts(&many, &[], &[]);
        assert_eq!(
            values.matching(QueryFieldName::Artist, "art").len(),
            LIBRARY_VALUE_ROW_LIMIT
        );
    }

    /// R87-5-02: one entry for each key, with the first text in `String`
    /// order. `from_library` reads the four track columns and the playlist
    /// names.
    #[test]
    fn adr_0087_field_values_r87_5_02_entries_are_distinct_and_read_the_library() {
        let values = LibraryFieldValues::from_texts(&["Haleen", "HALEEN"], &[], &[]);
        assert_eq!(
            texts(&values.matching(QueryFieldName::Artist, "")),
            vec!["HALEEN"]
        );

        let track = TrackRow {
            artist_name: Some("Track Artist".to_owned()),
            album_artist_name: Some("Album Artist".to_owned()),
            album_title: Some("Album Title".to_owned()),
            feed_title: Some("Feed Title".to_owned()),
            ..TrackRow::default()
        };
        let tree = LibraryTree {
            artists: vec![ArtistNode {
                name: "Tree Artist".to_owned(),
                albums: vec![AlbumNode {
                    name: "Tree Album".to_owned(),
                    feed_id: None,
                    feed_guid: None,
                    feed_url: None,
                    language: None,
                    description: None,
                    image_href: None,
                    named_feeds: Vec::new(),
                    identity_facts: LocalIdentityFacts::default(),
                    metadata_facts: Box::new(FeedMetadataFacts::default()),
                    stored_values: None,
                    tracks: vec![track],
                }],
            }],
        };
        let playlists = [db::Playlist {
            id: 1,
            name: "Friday show".to_owned(),
            description: None,
            track_count: 0,
            created_at: 0,
            updated_at: 0,
            position: 0,
        }];
        let values = LibraryFieldValues::from_library(&tree, &playlists);
        assert_eq!(
            texts(&values.matching(QueryFieldName::Artist, "")),
            vec!["Album Artist", "Track Artist"]
        );
        assert_eq!(
            texts(&values.matching(QueryFieldName::Release, "")),
            vec!["Album Title", "Feed Title"]
        );
        assert_eq!(
            texts(&values.matching(QueryFieldName::Playlist, "")),
            vec!["Friday show"]
        );
    }

    /// musicindex ADR 0062 R-QUERY-17 items 2 and 3: the runnable example of
    /// `host:` is the host of a loaded feed URL, and `host:` has no value
    /// rows. An album with no HTTP feed URL gives no host.
    #[test]
    fn musicindex_adr_0062_host_example_reads_the_loaded_feed_hosts() {
        let album = |name: &str, feed_url: Option<&str>| AlbumNode {
            name: name.to_owned(),
            feed_id: None,
            feed_guid: None,
            feed_url: feed_url.map(str::to_owned),
            language: None,
            description: None,
            image_href: None,
            named_feeds: Vec::new(),
            identity_facts: LocalIdentityFacts::default(),
            metadata_facts: Box::new(FeedMetadataFacts::default()),
            stored_values: None,
            tracks: Vec::new(),
        };
        let tree = LibraryTree {
            artists: vec![ArtistNode {
                name: "Artist".to_owned(),
                albums: vec![
                    album("Hosted", Some("https://Feeds.Wavlake.com/feed/1")),
                    album("Local", None),
                ],
            }],
        };
        let values = LibraryFieldValues::from_library(&tree, &[]);
        for seed in 0..4 {
            assert_eq!(
                values.example_value(QueryFieldName::Host, seed),
                Some("feeds.wavlake.com")
            );
        }
        assert!(values.matching(QueryFieldName::Host, "").is_empty());
        assert_eq!(library_h().example_value(QueryFieldName::Host, 0), None);
    }

    #[test]
    fn adr_0087_field_values_r87_5_05_loaded_matches_and_limits_names() {
        let key = artist_key("hal");
        let names = ["Haleen", "Halo Child", "Hamster", "haleen", "Shaleen"];
        let values = IndexFieldValues::loaded(key.clone(), names.map(str::to_owned).to_vec());
        assert_eq!(values.key(), Some(&key));
        assert_eq!(loaded_names(&values), ["Haleen", "Halo Child"]);

        let many = (0..12).map(|index| format!("Hal {index:02}")).collect();
        let values = IndexFieldValues::loaded(key, many);
        assert_eq!(loaded_names(&values).len(), INDEX_VALUE_ROW_LIMIT);
        assert_eq!(IndexFieldValues::NotRequested.key(), None);
        assert_eq!(
            IndexFieldValues::Failed {
                key: artist_key("x")
            }
            .key(),
            Some(&artist_key("x"))
        );
    }

    /// R87-5-09: the artist request needs a prefix and a scope that allows the Index.
    #[test]
    fn adr_0087_field_values_r87_5_09_request_key_rules() {
        let key = |text: &str| field_value_request_key(text, text.len(), false);
        assert_eq!(
            field_value_request_key("artist:Hal", 10, false),
            Some(artist_key("hal"))
        );
        assert_eq!(key(r#"artist:"Haleen  M"#), Some(artist_key("haleen m")));
        assert_eq!(key("artist:"), None);
        assert_eq!(key("title:hal"), None);
        assert_eq!(key("in:library artist:hal"), None);
        assert_eq!(key("playlist:x artist:hal"), None);
        assert_eq!(key("in:index artist:hal"), Some(artist_key("hal")));
    }

    #[test]
    fn adr_0126_field_values_release_and_host_request_keys() {
        let key = |text: &str, host_list| field_value_request_key(text, text.len(), host_list);
        assert_eq!(
            key("release:ag", false),
            Some(FieldValueRequestKey {
                field: IndexValueField::Release,
                prefix_key: "ag".to_owned(),
            })
        );
        assert_eq!(key("playlist:fri", true), None);
        assert_eq!(key("host:way", false), None);
        assert_eq!(
            key("host:way", true),
            Some(FieldValueRequestKey {
                field: IndexValueField::Host,
                prefix_key: "way".to_owned(),
            })
        );
        assert_eq!(key("host:", true), None);
        assert_eq!(key("in:library host:way", true), None);
        assert_eq!(key("in:index playlist:x release:ag", true), None);
    }

    /// R87-5-14: a control character, a bidirectional control character
    /// or more than 200 characters gives no entry and no name. Markup stays
    /// text.
    #[test]
    fn adr_0087_field_values_r87_5_14_untrusted_text_checks() {
        let long_ok = "a".repeat(FIELD_VALUE_MAX_CHARS);
        let long_bad = "a".repeat(FIELD_VALUE_MAX_CHARS + 1);
        for bad in [
            "a\u{000A}b",
            "a\u{0009}b",
            "a\u{202E}b",
            long_bad.as_str(),
            " ",
        ] {
            let values = LibraryFieldValues::from_texts(&[bad], &[], &[]);
            assert!(
                values.matching(QueryFieldName::Artist, "").is_empty(),
                "{bad:?}"
            );
            let key = name_sort_key(bad).chars().next().map(String::from);
            let key = key.unwrap_or_default();
            let index = IndexFieldValues::loaded(artist_key(&key), vec![bad.to_owned()]);
            assert!(loaded_names(&index).is_empty(), "{bad:?}");
        }
        let values = LibraryFieldValues::from_texts(&[long_ok.as_str(), "<b>x</b>"], &[], &[]);
        assert_eq!(
            texts(&values.matching(QueryFieldName::Artist, "")),
            vec!["<b>x</b>".to_owned(), long_ok.clone()]
        );
        let index = IndexFieldValues::loaded(artist_key("a"), vec![long_ok.clone()]);
        assert_eq!(loaded_names(&index), vec![long_ok]);
    }
}
