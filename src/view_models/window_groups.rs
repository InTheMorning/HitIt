//! The window groups of New releases (ADR 0086 Decisions 1, 2, 3 and 5).
//!
//! A window group holds two or more singles of one [`SinglesGroupKey`]
//! whose release dates are in one window. The crate `musicindex-search`,
//! module `window_groups`, owns that rule (musicindex ADR 0169 R-SINGLES-1
//! and R-SINGLES-2). This module gives the rows to the rule
//! ([`WindowRow`]). It holds the view model of a group tile
//! ([`WindowGroupTileVm`]) and the layout of the New releases view
//! ([`NewReleasesLayout`]).
//!
//! `NewReleasesLayout::for_list` makes the layout of one list. Each caller
//! makes it one time for each change of the rows, the tree or the window
//! length, and the render and the handlers read that layout.

#![warn(clippy::pedantic)]

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use chrono::Datelike;
use musicindex_search::window_groups::{
    window_groups, WindowEntry, WindowGroup, WindowItem, WindowLength, WindowOptions,
};

use crate::localization::{label, message};
use crate::view_models::artist_identity::{
    unknown_artist_label, ArtistIdentity, NameFeedMatch, NameFeedMatches, UNKNOWN_ARTIST_TEXT,
};
use crate::view_models::collection_art::{CollectionArtVm, CollectionKind};
use crate::view_models::format::{fmt_date, fmt_month_day, local_day};
use crate::view_models::index_name_list::name_sort_key;
use crate::view_models::library::{
    release_kind_of_feed_result, tree_name_feed_matches, AlbumNode, ArtistNode,
    ContentListLibraryBadgeState, ContentListRowDisplay, ContentListRowKind, LibraryTree,
};
use crate::view_models::list_selection::RowSelectionVm;
use crate::view_models::named_feeds::group_title;
use crate::view_models::release_kind::ReleaseKind;
use crate::view_models::search_results::FeedResultDisplay;
use crate::view_models::singles_group::SinglesGroupKey;
use crate::view_models::workspace::{FrameNavigationEntry, ReleaseKey};

/// The start of the element id of a group tile and of a group row. The
/// row id of the anchor follows it.
pub(crate) const WINDOW_GROUP_ELEMENT_PREFIX: &str = "music-window-group-";

/// The kind badge of a group of `count` singles (ADR 0086 Decision 5). A
/// closed window gives "13 Singles". An open window gives "13+ Singles",
/// because an older page can add singles to the group.
#[must_use]
pub(crate) fn window_group_count_badge(count: usize, window_closed: bool) -> String {
    if window_closed {
        message("library-window-count-closed", &[("count", count.into())])
    } else {
        message("library-window-count-open", &[("count", count.into())])
    }
}

/// The accessibility label of a group tile. An open window says "or more",
/// because a screen reader can read "+" as "plus" (packet 003 decision
/// D10).
fn window_group_a11y_label(
    title: &str,
    count: usize,
    date_span: &str,
    state: WindowGroupStateVm,
    window_closed: bool,
) -> String {
    let (status, in_library) = match state {
        WindowGroupStateVm::New { in_library: 0 } => ("new", 0),
        WindowGroupStateVm::New { in_library } => ("partial", in_library),
        WindowGroupStateVm::InLibrary => ("in-library", 0),
    };
    if window_closed {
        message(
            "library-window-closed-accessible",
            &[
                ("title", title.into()),
                ("count", count.into()),
                ("dates", date_span.into()),
                ("status", status.into()),
                ("inLibrary", in_library.into()),
            ],
        )
    } else {
        message(
            "library-window-open-accessible",
            &[
                ("title", title.into()),
                ("count", count.into()),
                ("dates", date_span.into()),
                ("status", status.into()),
                ("inLibrary", in_library.into()),
            ],
        )
    }
}

/// One loaded row, as the input of [`row_window_items`]. The rows come in
/// the order of the list, and the index of a row is its position.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WindowRow {
    /// The release key of the row. A row with no feed GUID uses its row
    /// id as the GUID. Such a row has no group key, so no group holds this
    /// key.
    pub(crate) key: ReleaseKey,
    /// The row shows "In library".
    pub(crate) in_library: bool,
    /// The facts that the shared rule reads. The group key is `None` for an
    /// album, an EP and a row with no artist.
    pub(crate) entry: WindowEntry<SinglesGroupKey>,
}

/// The items of `rows` after the shared rule (musicindex ADR 0169
/// R-SINGLES-1). Each position is an index in `rows`.
#[must_use]
pub(crate) fn row_window_items(rows: &[WindowRow], options: WindowOptions) -> Vec<WindowItem> {
    let entries: Vec<_> = rows.iter().map(|row| row.entry.clone()).collect();
    window_groups(&entries, options).items
}

/// The key of one window group page (ADR 0086 Decision 4, packet 004
/// decision D3).
///
/// The key holds the key of the artist, the anchor single and the two
/// limits of the window when the page opened. Equality compares these four
/// fields. `artist` is a label only, as the label of `ArtistNameKey`.
#[derive(Clone, Debug)]
pub(crate) struct WindowGroupKey {
    /// The key of the artist.
    pub(crate) group: SinglesGroupKey,
    /// The anchor single when the page opened.
    pub(crate) anchor: ReleaseKey,
    /// The release date of the anchor when the page opened.
    pub(crate) anchor_date: i64,
    /// The start of the window when the page opened.
    pub(crate) window_start: i64,
    /// The tile title when the page opened. Equality does not compare it.
    pub(crate) artist: String,
    /// The list that gives the members of the page. Equality compares the
    /// kind of the list, not its rows.
    pub(crate) source: WindowGroupSource,
}

impl PartialEq for WindowGroupKey {
    fn eq(&self, other: &Self) -> bool {
        self.group == other.group
            && self.anchor == other.anchor
            && self.anchor_date == other.anchor_date
            && self.window_start == other.window_start
            && std::mem::discriminant(&self.source) == std::mem::discriminant(&other.source)
    }
}

/// The list that gives the members of a window group page (ADR 0086
/// Decisions 4 and 6).
#[derive(Clone, Debug)]
pub(crate) enum WindowGroupSource {
    /// A group row of a saved search page (ADR 0086 packet 005). The rows
    /// are the release rows of each member when the curator clicked the
    /// group row. The page reads the Library facts of these rows at each
    /// render.
    SavedSearch(Vec<FeedResultDisplay>),
    /// A group of the Releases list in the sort Newest (ADR 0086 Decision
    /// 4, ADR 0089 Decision 5). The rows are the rows of the list, and the
    /// page makes the layout of them at each render.
    Releases(Rc<ReleasesWindowRows>),
}

/// The rows of a Releases list in the sort Newest, as the page of a window
/// group reads them (ADR 0086 Decision 4). `closed` is true when the list
/// has no more pages, so each window is closed (ADR 0086 Decision 5).
#[derive(Clone, Debug)]
pub(crate) struct ReleasesWindowRows {
    /// The rows of the list, newest first.
    pub(crate) rows: Vec<ContentListRowDisplay>,
    /// True when the list has no more pages.
    pub(crate) closed: bool,
}

impl Eq for WindowGroupKey {}

/// The position of each member of the window `key`, newest first (packet
/// 004 "The key of a window").
///
/// A member is a row of the key of the artist whose release date is in
/// the stored limits of the window. Equal dates keep the list order. The
/// result does not read the current groups, so a history entry shows the
/// window that the curator opened (packet 004 decision D4).
#[must_use]
pub(crate) fn window_members(rows: &[WindowRow], key: &WindowGroupKey) -> Vec<usize> {
    let mut members: Vec<(i64, usize)> = rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.entry.group_key.as_ref() == Some(&key.group))
        .filter_map(|(position, row)| {
            let date = row.entry.date?;
            (key.window_start..=key.anchor_date)
                .contains(&date)
                .then_some((date, position))
        })
        .collect();
    members.sort_by_key(|(date, position)| (Reverse(*date), *position));
    members.into_iter().map(|(_, position)| position).collect()
}

/// The date span of a group, from the oldest single to the anchor (ADR
/// 0086 Decision 3). The day is the day in the local time zone, as in
/// [`fmt_date`] (musicindex ADR 0085 R-DATE-1 item 1).
///
/// - Two times on one day give one date, for example "Oct 20".
/// - Two days in one year give "Oct 8 to Oct 20".
/// - Two days in different years give the full date of each day.
#[must_use]
pub(crate) fn window_span_text(oldest: i64, anchor: i64) -> String {
    let (Some(oldest_day), Some(anchor_day)) = (local_day(oldest), local_day(anchor)) else {
        return String::new();
    };
    if oldest_day == anchor_day {
        return fmt_month_day(anchor).unwrap_or_default();
    }
    let (from, to) = if oldest_day.year() == anchor_day.year() {
        (fmt_month_day(oldest), fmt_month_day(anchor))
    } else {
        (fmt_date(oldest), fmt_date(anchor))
    };
    message(
        "library-window-date-span",
        &[
            ("from", from.unwrap_or_default().into()),
            ("to", to.unwrap_or_default().into()),
        ],
    )
}

/// The state of a group (ADR 0086 Decision 3, ADR 0084 Decision 8).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WindowGroupStateVm {
    /// One or more singles are not in the Library. `in_library` is the
    /// number of singles that are in the Library.
    New { in_library: usize },
    /// The Library holds each single of the group.
    InLibrary,
}

impl WindowGroupStateVm {
    /// The state of a group of `count` singles, `in_library` of them in
    /// the Library.
    #[must_use]
    fn for_counts(count: usize, in_library: usize) -> Self {
        if in_library >= count {
            Self::InLibrary
        } else {
            Self::New { in_library }
        }
    }

    /// The state word: "New" or "In library".
    #[must_use]
    pub(crate) fn word(&self) -> &'static str {
        match self {
            Self::New { .. } => label("library-window-status-new"),
            Self::InLibrary => label("library-window-status-in-library"),
        }
    }

    /// The Library count after "New", for example "5 in library". `None`
    /// when no single is in the Library, and for "In library".
    #[must_use]
    pub(crate) fn count_text(&self) -> Option<String> {
        match self {
            Self::New { in_library } if *in_library > 0 => Some(message(
                "library-window-in-library-count",
                &[("count", (*in_library).into())],
            )),
            Self::New { .. } | Self::InLibrary => None,
        }
    }
}

/// The view model of a group tile and of a group row (ADR 0086 Decision
/// 3).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WindowGroupTileVm {
    /// The element id: [`WINDOW_GROUP_ELEMENT_PREFIX`] and the anchor row id.
    pub(crate) element_id: String,
    /// The row id of the anchor. It identifies the tile. A click and Enter
    /// open the window group page, not this row (packet 004 decision D10).
    pub(crate) open_row_id: String,
    /// The key of the group.
    pub(crate) key: SinglesGroupKey,
    /// The release key of each single, newest first.
    pub(crate) member_keys: Vec<ReleaseKey>,
    /// The artist name of the key.
    pub(crate) title: String,
    /// The date span, for example "Oct 8 to Oct 20".
    pub(crate) date_span: String,
    /// The kind badge, for example "3 Singles", or "3+ Singles" for an
    /// open window. The renderer shows this text and adds nothing.
    pub(crate) kind_badge: String,
    /// The number of singles.
    pub(crate) count: usize,
    /// The state word and the Library count.
    pub(crate) state: WindowGroupStateVm,
    /// The accessibility label of the tile.
    pub(crate) a11y_label: String,
    /// The art: the anchor cover as a square, or the logo in the entity
    /// color (ADR 0084 Decision 12).
    pub(crate) art: CollectionArtVm,
    /// An older page can add no single to the group (ADR 0086 Decision 5).
    pub(crate) window_closed: bool,
    /// The selection facts of the tile: a group row of each member key.
    pub(crate) selection: RowSelectionVm,
    /// True when the page of this group is the current page (R-NAV-2 item
    /// 2). Set by [`Self::with_marked`].
    pub(crate) marked: bool,
    /// The key of the window group page that a click opens (packet 004).
    pub(crate) page_key: WindowGroupKey,
}

impl WindowGroupTileVm {
    /// The tile of `group`. `rows` holds the rows that
    /// [`row_window_items`] read. `anchor_row_id` is the row id of the
    /// anchor, `title` is the artist name of the key and `anchor_cover` is
    /// the cover of the anchor.
    #[must_use]
    pub(crate) fn new(
        group: &WindowGroup,
        rows: &[WindowRow],
        anchor_row_id: &str,
        title: &str,
        anchor_cover: Option<&str>,
    ) -> Self {
        let members = || group.members.iter().map(|position| &rows[*position]);
        let member_keys: Vec<ReleaseKey> = members().map(|row| row.key.clone()).collect();
        let in_library_count = members().filter(|row| row.in_library).count();
        let anchor = &rows[group.anchor()];
        let key = anchor
            .entry
            .group_key
            .clone()
            .expect("the shared rule groups only rows with a group key");
        let count = group.members.len();
        let state = WindowGroupStateVm::for_counts(count, in_library_count);
        let date_span = window_span_text(group.oldest_date, group.anchor_date);
        let window_closed = !group.open;
        let page_key = WindowGroupKey {
            group: key.clone(),
            anchor: anchor.key.clone(),
            anchor_date: group.anchor_date,
            window_start: group.window_start,
            artist: title.to_owned(),
            source: WindowGroupSource::Releases(Rc::new(ReleasesWindowRows {
                rows: Vec::new(),
                closed: false,
            })),
        };
        Self {
            element_id: format!("{WINDOW_GROUP_ELEMENT_PREFIX}{anchor_row_id}"),
            open_row_id: anchor_row_id.to_owned(),
            key,
            member_keys,
            title: title.to_owned(),
            kind_badge: window_group_count_badge(count, window_closed),
            count,
            state,
            a11y_label: window_group_a11y_label(title, count, &date_span, state, window_closed),
            date_span,
            art: CollectionArtVm::resolve(None, anchor_cover, CollectionKind::SinglesGroup),
            window_closed,
            selection: RowSelectionVm::none(),
            marked: false,
            page_key,
        }
    }

    /// Gives this tile its mark: `true` when it opens `entry`, the group
    /// page that Back left open (R-NAV-2 item 2).
    #[must_use]
    pub(crate) fn with_marked(mut self, entry: Option<&FrameNavigationEntry>) -> Self {
        self.marked = matches!(
            entry,
            Some(FrameNavigationEntry::WindowGroup(key)) if *key == self.page_key
        );
        self
    }
}

/// One item of the New releases view in `SelectionMode::Normal`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum NewReleasesLayoutItem {
    /// The row with this id shows as itself.
    Release { row_id: String },
    /// A group tile at the place of its anchor.
    WindowGroup(Box<WindowGroupTileVm>),
}

/// The items of the New releases view, after the grouping (ADR 0086
/// Decisions 1 and 2).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct NewReleasesLayout {
    items: Vec<NewReleasesLayoutItem>,
    /// The window facts of each row, by position (packet 004).
    rows: Vec<WindowRow>,
    /// The row id of each position.
    row_ids: Vec<String>,
    /// The positions of each single whose own identity is a name that the
    /// tree joins to an artist feed (ADR 0084 Decision 6, packet 004
    /// decision D6).
    joined_by_name: BTreeSet<usize>,
}

impl NewReleasesLayout {
    /// The layout of `rows`, in their visible order, with no page source on
    /// each tile. `tree` gives the facts of a Library row and the "Matched
    /// by name" rule. The window page reads its rows from its own key, so it
    /// needs no copy of the rows (task 039, step 6).
    #[must_use]
    pub(crate) fn for_rows(
        rows: &[&ContentListRowDisplay],
        tree: &LibraryTree,
        length: WindowLength,
        has_more: bool,
    ) -> Self {
        if rows.is_empty() {
            return Self::default();
        }
        let facts = window_facts(rows, tree);
        let window_rows: Vec<WindowRow> = facts.iter().map(|fact| fact.row.clone()).collect();
        let mut layout = Self {
            row_ids: rows.iter().map(|row| row.id.clone()).collect(),
            joined_by_name: facts
                .iter()
                .enumerate()
                .filter(|(_, fact)| fact.joined_by_name)
                .map(|(position, _)| position)
                .collect(),
            ..Self::default()
        };
        let options = WindowOptions {
            length,
            newest_first: true,
            list_end: !has_more,
        };
        for item in row_window_items(&window_rows, options) {
            match item {
                WindowItem::Plain(position) => {
                    layout.items.push(NewReleasesLayoutItem::Release {
                        row_id: rows[position].id.clone(),
                    });
                }
                WindowItem::Group(group) => {
                    let anchor = rows[group.anchor()];
                    let label = group
                        .members
                        .iter()
                        .map(|position| &facts[*position])
                        .find(|fact| fact.title_from_feed)
                        .unwrap_or(&facts[group.anchor()]);
                    let tile = WindowGroupTileVm::new(
                        &group,
                        &window_rows,
                        &anchor.id,
                        &label.title,
                        anchor.thumbnail_href(),
                    );
                    layout
                        .items
                        .push(NewReleasesLayoutItem::WindowGroup(Box::new(tile)));
                }
            }
        }
        layout.rows = window_rows;
        layout
    }

    /// The layout of `rows` for a list: the windows of Decisions 1 and 2,
    /// and each window closed when the list has no more pages (ADR 0086
    /// Decision 5). New releases and the Releases list build the layout
    /// here, so the window logic has one site.
    #[must_use]
    pub(crate) fn for_list(
        rows: &[&ContentListRowDisplay],
        tree: &LibraryTree,
        length: WindowLength,
        has_more: bool,
    ) -> Self {
        let mut layout = Self::for_rows(rows, tree, length, has_more);
        // Each group key names the list that holds its rows (ADR 0089
        // Decision 5).
        let source = WindowGroupSource::Releases(Rc::new(ReleasesWindowRows {
            rows: rows.iter().map(|row| (*row).clone()).collect(),
            closed: !has_more,
        }));
        layout.attach_source(&source);
        layout
    }

    /// Sets the page source of each group tile to `source` (ADR 0089
    /// Decision 5). The Releases list gives each tile its rows this way.
    pub(crate) fn attach_source(&mut self, source: &WindowGroupSource) {
        for item in &mut self.items {
            if let NewReleasesLayoutItem::WindowGroup(tile) = item {
                tile.page_key.source = source.clone();
            }
        }
    }

    /// The items of the layout, in the order of the list.
    #[must_use]
    pub(crate) fn into_items(self) -> Vec<NewReleasesLayoutItem> {
        self.items
    }

    /// The layout of the window group page of a saved search (ADR 0086
    /// packet 005). `rows` holds the window facts of each row, and `row_ids`
    /// the row id of each position. `joined_by_name` holds the positions
    /// of the singles that a name match joins to an artist feed. The
    /// layout has no item, because the page reads only the members.
    #[must_use]
    pub(crate) fn from_window_rows(
        rows: Vec<WindowRow>,
        row_ids: Vec<String>,
        joined_by_name: BTreeSet<usize>,
    ) -> Self {
        Self {
            items: Vec::new(),
            rows,
            row_ids,
            joined_by_name,
        }
    }

    /// The row id of each member of the window `key`, newest first (packet
    /// 004). The members come from the stored limits of the key, not from
    /// the current groups. Empty when the loaded rows hold no single of
    /// the window.
    #[must_use]
    pub(crate) fn window_member_row_ids(&self, key: &WindowGroupKey) -> Vec<&str> {
        window_members(&self.rows, key)
            .into_iter()
            .filter_map(|position| self.row_ids.get(position).map(String::as_str))
            .collect()
    }

    /// Tells if the single of the row `row_id` joins its group through a
    /// name match (ADR 0084 Decision 6). Its own identity is a name, and
    /// the tree matches that name to one artist feed.
    #[must_use]
    pub(crate) fn joined_by_name(&self, row_id: &str) -> bool {
        self.row_ids
            .iter()
            .position(|id| id == row_id)
            .is_some_and(|position| self.joined_by_name.contains(&position))
    }

    /// The items, in the order of the list.
    #[must_use]
    pub(crate) fn items(&self) -> &[NewReleasesLayoutItem] {
        &self.items
    }

    /// One or more groups have a window that the loaded rows do not close
    /// (ADR 0086 Decision 5).
    /// A single tile is not a group, so it never counts (packet 003
    /// decision D9).
    #[must_use]
    pub(crate) fn any_window_open(&self) -> bool {
        self.items.iter().any(|item| match item {
            NewReleasesLayoutItem::WindowGroup(tile) => !tile.window_closed,
            NewReleasesLayoutItem::Release { .. } => false,
        })
    }
}

/// The window facts of one row, with the artist name of its key.
#[derive(Clone, Debug)]
struct RowWindowFacts {
    row: WindowRow,
    title: String,
    title_from_feed: bool,
    /// The group key comes from a name that the tree matches to one artist
    /// feed (packet 002 decision D4).
    joined_by_name: bool,
}

/// The window facts of each row (ADR 0086 Decision 1, packet 002
/// decisions D3, D4 and D5). The album map and the name matches are made
/// one time.
fn window_facts(rows: &[&ContentListRowDisplay], tree: &LibraryTree) -> Vec<RowWindowFacts> {
    let mut albums: BTreeMap<&str, (&ArtistNode, &AlbumNode)> = BTreeMap::new();
    for artist in &tree.artists {
        for album in &artist.albums {
            if let Some(feed_guid) = album.feed_guid.as_deref() {
                albums.entry(feed_guid).or_insert((artist, album));
            }
        }
    }
    let matches = tree_name_feed_matches(tree);
    rows.iter()
        .map(|row| row_window_facts(row, &albums, &matches))
        .collect()
}

/// The window facts of one row.
///
/// - A row whose feed GUID the tree holds takes the kind, the identity and
///   the date of the Library album (D3).
/// - Each other row takes the kind and the identity of its `remote_feed`,
///   and the date `newest_item_at` (D5).
/// - A name key that matches one Library artist feed becomes the key of
///   that feed (D4).
fn row_window_facts(
    row: &ContentListRowDisplay,
    albums: &BTreeMap<&str, (&ArtistNode, &AlbumNode)>,
    matches: &NameFeedMatches,
) -> RowWindowFacts {
    let display = match &row.kind {
        ContentListRowKind::Release(display) => Some(display.as_ref()),
        ContentListRowKind::Track(_) => None,
    };
    let remote = display.and_then(|display| display.remote_feed.as_ref());
    let feed_guid = remote
        .and_then(|feed| feed.feed_guid.as_deref())
        .filter(|guid| !guid.trim().is_empty());
    let mut window_row = WindowRow {
        key: ReleaseKey::from_index_feed_guid(feed_guid.unwrap_or(row.id.as_str())),
        in_library: row.library_badge.state == ContentListLibraryBadgeState::InLibrary,
        entry: WindowEntry {
            group_key: None,
            kind: None,
            date: None,
            order_date: display.and_then(|display| display.newest_item_at),
        },
    };
    let (Some(display), Some(remote), Some(feed_guid)) = (display, remote, feed_guid) else {
        return RowWindowFacts {
            row: window_row,
            title: unknown_artist_label().to_owned(),
            title_from_feed: false,
            joined_by_name: false,
        };
    };

    let (kind, identity, release_date) = match albums.get(feed_guid) {
        Some((artist, album)) => (
            album.release_kind(),
            album.group_identity(&artist.name),
            album.tracks.iter().filter_map(|track| track.pub_date).max(),
        ),
        None => (
            release_kind_of_feed_result(display),
            ArtistIdentity::for_group(
                &remote.named_feeds,
                remote.artist.as_deref().unwrap_or_default(),
            ),
            display.newest_item_at,
        ),
    };
    let entry = &mut window_row.entry;
    entry.kind = Some(kind);
    entry.date = release_date;
    let mut joined_by_name = false;
    if kind == ReleaseKind::Single {
        (entry.group_key, joined_by_name) = group_key(identity, matches);
    }

    let fallback = remote
        .artist
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| unknown_artist_label());
    let (feeds, fallback) = albums
        .get(feed_guid)
        .map_or((&remote.named_feeds, fallback), |(artist, album)| {
            (&album.named_feeds, artist.name.as_str())
        });
    let (title, title_from_feed) = entry.group_key.as_ref().map_or((fallback, false), |key| {
        group_title(
            &key.0,
            feeds
                .iter()
                .map(|feed| (feed.feed_guid.as_str(), feed.title.as_deref())),
            fallback,
        )
    });
    RowWindowFacts {
        row: window_row,
        title: title.to_owned(),
        title_from_feed,
        joined_by_name,
    }
}

/// Gives the group key and marks a key from a name match
///
/// A release with multiple artist pages gives no key (ADR 0126 Decision 9.1).
/// An empty name and the name "Unknown Artist" also give no key.
pub(crate) fn group_key(
    identity: Option<ArtistIdentity>,
    matches: &NameFeedMatches,
) -> (Option<SinglesGroupKey>, bool) {
    match identity {
        Some(ArtistIdentity::Name(key)) => {
            if key.is_empty() || key == name_sort_key(UNKNOWN_ARTIST_TEXT) {
                return (None, false);
            }
            match matches.get(&key) {
                NameFeedMatch::MatchedFeed(feed_guid) => (
                    Some(SinglesGroupKey(ArtistIdentity::Publisher(feed_guid))),
                    true,
                ),
                NameFeedMatch::Ambiguous | NameFeedMatch::NoFeed => {
                    (Some(SinglesGroupKey(ArtistIdentity::Name(key))), false)
                }
            }
        }
        Some(publisher @ ArtistIdentity::Publisher(_)) => (Some(SinglesGroupKey(publisher)), false),
        None => (None, false),
    }
}

#[cfg(test)]
mod tests {
    fn tiles(layout: &NewReleasesLayout) -> Vec<&WindowGroupTileVm> {
        layout
            .items()
            .iter()
            .filter_map(|item| match item {
                NewReleasesLayoutItem::WindowGroup(tile) => Some(tile.as_ref()),
                NewReleasesLayoutItem::Release { .. } => None,
            })
            .collect()
    }

    use super::*;
    use crate::db::TrackRow;
    use crate::view_models::format::with_test_offset_secs;
    use crate::view_models::named_feeds::NamedFeed;
    use crate::view_models::search_results::{FeedResultDisplay, SearchResultOrigin};
    use crate::views::{FeedMetadataFacts, FeedView, LocalIdentityFacts};

    const DAY_SECONDS: i64 = 86_400;

    /// The UTC midnight of `day` in `month` of 2026.
    fn day(month: u32, day: u32) -> i64 {
        chrono::NaiveDate::from_ymd_opt(2026, month, day)
            .and_then(|date| date.and_hms_opt(0, 0, 0))
            .expect("a valid date")
            .and_utc()
            .timestamp()
    }

    fn oct(date: u32) -> i64 {
        day(10, date)
    }

    fn publisher(guid: &str) -> SinglesGroupKey {
        SinglesGroupKey(ArtistIdentity::Publisher(guid.to_owned()))
    }

    /// The length of the default window in seconds.
    fn default_window_seconds() -> i64 {
        i64::from(WindowLength::DEFAULT.days()) * DAY_SECONDS
    }

    /// One single at `position`, with the order date equal to the release
    /// date.
    fn single(position: usize, key: Option<SinglesGroupKey>, date: Option<i64>) -> WindowRow {
        WindowRow {
            key: ReleaseKey::FeedGuid(format!("guid-{position}")),
            in_library: false,
            entry: WindowEntry {
                group_key: key,
                kind: Some(ReleaseKind::Single),
                date,
                order_date: date,
            },
        }
    }

    /// Singles of one key at `dates`, in the list order.
    fn singles(dates: &[i64]) -> Vec<WindowRow> {
        dates
            .iter()
            .enumerate()
            .map(|(position, date)| single(position, Some(publisher("jsmovie")), Some(*date)))
            .collect()
    }

    /// The tile of the one group that `rows` give.
    fn group_tile(rows: &[WindowRow], cover: Option<&str>) -> WindowGroupTileVm {
        let options = WindowOptions {
            length: WindowLength::DEFAULT,
            newest_first: true,
            list_end: false,
        };
        let items = row_window_items(rows, options);
        let [WindowItem::Group(group)] = items.as_slice() else {
            panic!("the rows give one group: {items:?}");
        };
        WindowGroupTileVm::new(group, rows, "index-feed:a", "jSmovie", cover)
    }

    fn artist_feed(guid: &str, title: &str) -> NamedFeed {
        NamedFeed {
            feed_guid: guid.to_owned(),
            title: Some(title.to_owned()),
            position: Some(0),
            role: Some("artist".to_owned()),
            role_agreement: Some("both".to_owned()),
            feed_rel: None,
            album_rel: None,
            confirmed: true,
            image_url: None,
        }
    }

    /// One Index row of New releases, as the detail read gives it.
    fn index_row(
        guid: &str,
        artist: &str,
        kind: &str,
        date: Option<i64>,
        named_feed: Option<NamedFeed>,
    ) -> ContentListRowDisplay {
        let feed = FeedView {
            feed_guid: Some(guid.to_owned()),
            artist: Some(artist.to_owned()),
            release_kind: Some(kind.to_owned()),
            named_feeds: named_feed.into_iter().collect(),
            ..FeedView::default()
        };
        ContentListRowDisplay::from_release_result(
            FeedResultDisplay::new(
                format!("index-feed:{guid}"),
                format!("Release {guid}"),
                SearchResultOrigin::Index,
            )
            .with_thumbnail_href(format!("https://example.test/{guid}.jpg"))
            .with_remote_feed(feed)
            .with_newest_item_at(date),
        )
    }

    fn jsmovie_single(guid: &str, date: i64) -> ContentListRowDisplay {
        index_row(
            guid,
            "jSmovie",
            "single",
            Some(date),
            Some(artist_feed("feed-jsmovie", "jSmovie")),
        )
    }

    #[test]
    fn adr_0126_index_single_with_two_artist_pages_stays_outside_windows() {
        let mut joint = index_row(
            "joint",
            "jSmovie & B",
            "single",
            Some(20),
            Some(artist_feed("feed-jsmovie", "jSmovie")),
        );
        let ContentListRowKind::Release(display) = &mut joint.kind else {
            panic!("the Index row must be a release");
        };
        display
            .remote_feed
            .as_mut()
            .unwrap()
            .named_feeds
            .push(artist_feed("b-guid", "B"));
        let solo = jsmovie_single("solo", 10);
        let rows = [joint, solo];
        let facts = window_facts(&[&rows[0], &rows[1]], &LibraryTree::default());
        assert!(facts[0].row.entry.group_key.is_none());
        assert!(tiles(&layout(&rows, &LibraryTree::default())).is_empty());
    }

    /// R86-2-13: an Index row takes `Publisher(guid)` from its confirmed
    /// artist feed and its date from `newest_item_at`.
    #[test]
    fn adr_0086_window_groups_r13_index_row_reads_its_feed() {
        let rows = [jsmovie_single("a", oct(20))];
        let facts = window_facts(&rows.iter().collect::<Vec<_>>(), &LibraryTree::default());
        assert_eq!(
            facts[0].row.entry.group_key,
            Some(publisher("feed-jsmovie"))
        );
        assert_eq!(facts[0].row.entry.date, Some(oct(20)));
        assert_eq!(facts[0].row.entry.order_date, Some(oct(20)));
        assert_eq!(facts[0].title, "jSmovie");
    }

    /// The tile of nine singles, the first `library` of them in the
    /// Library.
    fn nine_singles(library: usize) -> WindowGroupTileVm {
        let mut rows = singles(&(0..9).map(|n| oct(20) - n).collect::<Vec<_>>());
        for row in rows.iter_mut().take(library) {
            row.in_library = true;
        }
        group_tile(&rows, None)
    }

    /// R86-2-18: five Library rows of nine give "New" and "5 in library".
    /// Nine give "In library" and no count.
    #[test]
    fn adr_0086_window_groups_r18_state_and_library_count() {
        let some = nine_singles(5);
        assert_eq!(some.state.word(), "New");
        assert_eq!(some.state.count_text().as_deref(), Some("5 in library"));

        let all = nine_singles(9);
        assert_eq!(all.state, WindowGroupStateVm::InLibrary);
        assert_eq!(all.state.word(), "In library");
        assert_eq!(all.state.count_text(), None);
    }

    /// R86-2-19: a group with no Library row gives "New" and no count.
    #[test]
    fn adr_0086_window_groups_r19_no_library_row_gives_no_count() {
        let none = nine_singles(0);
        assert_eq!(none.state.word(), "New");
        assert_eq!(none.state.count_text(), None);
    }

    /// R86-3-13: the count badge of an open window and of a closed window.
    #[test]
    fn adr_0086_pager_windows_r13_count_badge() {
        assert_eq!(window_group_count_badge(13, false), "13+ Singles");
        assert_eq!(window_group_count_badge(13, true), "13 Singles");
    }

    /// R86-2-21: the art is the anchor cover as a square, or the entity
    /// color with no cover.
    #[test]
    fn adr_0086_window_groups_r21_art_is_the_anchor_cover() {
        let rows = singles(&[oct(20), oct(19)]);
        let cover = group_tile(&rows, Some("https://img.test/a.jpg"));
        assert_eq!(
            cover.art,
            CollectionArtVm::SingleCover("https://img.test/a.jpg".to_owned())
        );
        let none = group_tile(&rows, None);
        assert_eq!(
            none.art,
            CollectionArtVm::EntityColor(CollectionKind::SinglesGroup)
        );
    }

    /// R86-2-22: one day gives one date. Two years give the full dates.
    #[test]
    fn adr_0086_window_groups_r22_span_text() {
        assert_eq!(window_span_text(oct(20), oct(20) + 3_600), "Oct 20");
        let dec_28_2025 = day(1, 3) - 6 * DAY_SECONDS;
        assert_eq!(
            window_span_text(dec_28_2025, day(1, 3)),
            "Dec 28, 2025 to Jan 3, 2026"
        );
    }

    /// The one-day check and the one-year check use the local day that the
    /// text shows (musicindex ADR 0085 R-DATE-1 item 1).
    #[test]
    fn adr_0086_window_groups_span_text_uses_the_local_day() {
        const HOUR: i32 = 3_600;
        let hour = i64::from(HOUR);
        // One UTC day, two local days.
        with_test_offset_secs(-5 * HOUR, || {
            assert_eq!(
                window_span_text(oct(20) + hour, oct(20) + 12 * hour),
                "Oct 19 to Oct 20"
            );
        });
        // Two UTC days, one local day.
        with_test_offset_secs(2 * HOUR, || {
            assert_eq!(window_span_text(oct(20) - hour, oct(20) + hour), "Oct 20");
        });
        // One UTC year, two local years.
        with_test_offset_secs(-5 * HOUR, || {
            assert_eq!(
                window_span_text(day(1, 1) + hour, day(1, 3)),
                "Dec 31, 2025 to Jan 2, 2026"
            );
        });
    }

    /// The key of the window of R86-2-01: Oct 20 back to Oct 6.
    fn r01_key(artist: &str) -> WindowGroupKey {
        WindowGroupKey {
            group: publisher("jsmovie"),
            anchor: ReleaseKey::FeedGuid("guid-0".to_owned()),
            anchor_date: oct(20),
            window_start: oct(20) - default_window_seconds(),
            artist: artist.to_owned(),
            source: WindowGroupSource::Releases(Rc::new(ReleasesWindowRows {
                rows: Vec::new(),
                closed: false,
            })),
        }
    }

    /// R86-4-01: the members of the window of R86-2-01 are Oct 20, Oct 15
    /// and Oct 8, in that order.
    #[test]
    fn adr_0086_window_group_page_r01_window_members_newest_first() {
        let rows = singles(&[oct(8), oct(20), oct(1), oct(15)]);
        assert_eq!(window_members(&rows, &r01_key("jSmovie")), [1, 3, 0]);
    }

    /// R86-4-02: no entry of another key, no album and no single with no
    /// release date.
    #[test]
    fn adr_0086_window_group_page_r02_window_members_skip_other_entries() {
        let rows = vec![
            single(0, Some(publisher("jsmovie")), Some(oct(20))),
            single(1, Some(publisher("rain")), Some(oct(18))),
            single(2, None, Some(oct(17))),
            single(3, Some(publisher("jsmovie")), None),
            single(4, Some(publisher("jsmovie")), Some(oct(15))),
        ];
        assert_eq!(window_members(&rows, &r01_key("jSmovie")), [0, 4]);
    }

    /// R86-4-03: the artist text is a label only. Each other field decides
    /// the equality.
    #[test]
    fn adr_0086_window_group_page_r03_key_equality_ignores_the_artist() {
        let key = r01_key("jSmovie");
        assert_eq!(key, r01_key("JSMOVIE"));
        let mut other = key.clone();
        other.anchor = ReleaseKey::FeedGuid("guid-1".to_owned());
        assert_ne!(key, other);
        let mut other = key.clone();
        other.anchor_date += 1;
        assert_ne!(key, other);
        let mut other = key.clone();
        other.window_start += 1;
        assert_ne!(key, other);
    }

    /// R86-4-26: the default label of the entry is the artist of the key,
    /// and the page has release rows.
    #[test]
    fn adr_0086_window_group_page_r26_entry_label_and_list_kind() {
        use crate::view_models::detail_selection::DetailListKind;
        use crate::view_models::workspace::FrameNavigationEntry;
        let entry = FrameNavigationEntry::WindowGroup(r01_key("jSmovie"));
        assert_eq!(entry.display_label(), "jSmovie");
        assert!(entry.opens_detail_page());
        assert_eq!(
            DetailListKind::for_entry(&entry),
            Some(DetailListKind::Singles)
        );
    }

    fn layout(rows: &[ContentListRowDisplay], tree: &LibraryTree) -> NewReleasesLayout {
        let rows: Vec<&ContentListRowDisplay> = rows.iter().collect();
        NewReleasesLayout::for_rows(&rows, tree, WindowLength::DEFAULT, true)
    }
    /// R86-2-06: one single is plain. The layout gives its row as
    /// `Release`, and its kind badge stays "Single".
    #[test]
    fn adr_0086_window_groups_r06_one_single_stays_a_release() {
        let rows = [jsmovie_single("a", oct(20))];
        let layout = layout(&rows, &LibraryTree::default());
        assert!(matches!(
            layout.items(),
            [NewReleasesLayoutItem::Release { row_id }] if row_id == "index-feed:a"
        ));
        assert_eq!(rows[0].entity_badge.label, "Single");
    }

    fn in_library(mut row: ContentListRowDisplay) -> ContentListRowDisplay {
        row.library_badge.state = ContentListLibraryBadgeState::InLibrary;
        row
    }
    /// A Library album of artist `artist` with one track for each date.
    fn library_album(guid: &str, dates: &[i64], named_feed: Option<NamedFeed>) -> AlbumNode {
        AlbumNode {
            name: format!("Release {guid}"),
            feed_id: Some(1),
            feed_guid: Some(guid.to_owned()),
            feed_url: None,
            language: None,
            description: None,
            image_href: None,
            named_feeds: named_feed.into_iter().collect(),
            identity_facts: LocalIdentityFacts::default(),
            metadata_facts: Box::new(FeedMetadataFacts::default()),
            stored_values: None,
            tracks: dates
                .iter()
                .map(|date| TrackRow {
                    pub_date: Some(*date),
                    is_in_library: true,
                    ..TrackRow::default()
                })
                .collect(),
        }
    }
    fn tree(artist: &str, albums: Vec<AlbumNode>) -> LibraryTree {
        LibraryTree {
            artists: vec![ArtistNode {
                name: artist.to_owned(),
                albums,
            }],
        }
    }
    #[test]
    fn adr_0116_task_003_window_title_survives_download() {
        let rows = [
            index_row(
                "a",
                "Zazawowow",
                "single",
                Some(oct(20)),
                Some(artist_feed("z", "zaza")),
            ),
            index_row(
                "b",
                "Zazawowow",
                "single",
                Some(oct(19)),
                Some(artist_feed("z", "zaza")),
            ),
        ];
        assert_eq!(
            tiles(&layout(&rows, &LibraryTree::default()))[0].title,
            "zaza"
        );
        let library = tree(
            "Zazawowow",
            vec![library_album(
                "a",
                &[oct(20)],
                Some(artist_feed("z", "zaza")),
            )],
        );
        assert_eq!(tiles(&layout(&rows, &library))[0].title, "zaza");
        let library = tree(
            "Zazawowow",
            vec![library_album("a", &[oct(20)], Some(artist_feed("z", "")))],
        );
        assert_eq!(tiles(&layout(&rows, &library))[0].title, "zaza");
    }

    /// R86-2-14: a name that matches one Library artist feed joins the
    /// group of that feed. A name that matches two feeds keeps its name
    /// key.
    #[test]
    fn adr_0086_window_groups_r14_matched_by_name() {
        let rows = [
            jsmovie_single("a", oct(20)),
            index_row("b", "jSmovie", "single", Some(oct(19)), None),
        ];
        let one_feed = tree(
            "jSmovie",
            vec![library_album(
                "library",
                &[day(1, 1)],
                Some(artist_feed("feed-jsmovie", "jSmovie")),
            )],
        );
        assert_eq!(tiles(&layout(&rows, &one_feed)).len(), 1);

        let two_feeds = tree(
            "jSmovie",
            vec![
                library_album("one", &[day(1, 1)], Some(artist_feed("feed-1", "x"))),
                library_album("two", &[day(1, 1)], Some(artist_feed("feed-2", "y"))),
            ],
        );
        let facts = window_facts(&rows.iter().collect::<Vec<_>>(), &two_feeds);
        assert_eq!(
            facts[1].row.entry.group_key,
            Some(SinglesGroupKey(ArtistIdentity::Name("jsmovie".to_owned())))
        );
        assert!(tiles(&layout(&rows, &two_feeds)).is_empty());
    }
    /// R86-2-15: a Library row takes the latest track `pub_date`, not
    /// `newest_item_at`.
    #[test]
    fn adr_0086_window_groups_r15_library_row_takes_the_track_date() {
        let rows = [
            jsmovie_single("anchor", oct(20)),
            in_library(jsmovie_single("library", oct(19))),
        ];
        let library = tree(
            "jSmovie",
            vec![library_album(
                "library",
                &[oct(1)],
                Some(artist_feed("feed-jsmovie", "jSmovie")),
            )],
        );
        let facts = window_facts(&rows.iter().collect::<Vec<_>>(), &library);
        assert_eq!(facts[1].row.entry.date, Some(oct(1)));
        assert_eq!(facts[1].row.entry.order_date, Some(oct(19)));
        assert!(tiles(&layout(&rows, &library)).is_empty());
    }
    /// R86-2-16: an empty artist, "Unknown Artist" and no feed GUID give
    /// plain rows.
    #[test]
    fn adr_0086_window_groups_r16_rows_with_no_artist_stay_plain() {
        let mut no_guid = index_row("x", "Rain", "single", Some(oct(18)), None);
        if let ContentListRowKind::Release(display) = &mut no_guid.kind {
            if let Some(feed) = display.remote_feed.as_mut() {
                feed.feed_guid = None;
            }
        }
        let rows = [
            index_row("a", "", "single", Some(oct(20)), None),
            index_row("b", "", "single", Some(oct(20)), None),
            index_row("c", "Unknown Artist", "single", Some(oct(19)), None),
            index_row("d", "Unknown Artist", "single", Some(oct(19)), None),
            no_guid.clone(),
            no_guid,
        ];
        let facts = window_facts(&rows.iter().collect::<Vec<_>>(), &LibraryTree::default());
        assert!(facts.iter().all(|fact| fact.row.entry.group_key.is_none()));
        assert!(tiles(&layout(&rows, &LibraryTree::default())).is_empty());
    }
    /// R86-2-20: the accessibility label and the element id. The album of
    /// Oct 1 closes the window (R86-3-29).
    #[test]
    fn adr_0086_window_groups_r20_a11y_label_and_element_id() {
        let rows = [
            in_library(jsmovie_single("a", oct(20))),
            jsmovie_single("b", oct(15)),
            jsmovie_single("c", oct(8)),
            index_row("old", "Rain", "album", Some(oct(1)), None),
        ];
        let layout = layout(&rows, &LibraryTree::default());
        let tile = tiles(&layout)[0];
        assert_eq!(
            tile.a11y_label,
            "jSmovie: 3 singles, Oct 8 to Oct 20, New, 1 in library"
        );
        assert!(tile.element_id.starts_with(WINDOW_GROUP_ELEMENT_PREFIX));
        assert_eq!(tile.element_id, "music-window-group-index-feed:a");
    }
    /// The rows of 13 jSmovie singles from Oct 20 to Oct 8, the first in
    /// the Library.
    fn thirteen_singles() -> Vec<ContentListRowDisplay> {
        let mut rows: Vec<ContentListRowDisplay> = (0..13)
            .map(|n| jsmovie_single(&format!("s{n}"), oct(20 - n)))
            .collect();
        rows[0] = in_library(rows[0].clone());
        rows
    }
    /// R86-3-14: an open group says "or more" in its accessibility label.
    /// A closed group keeps the label of R86-2-20.
    #[test]
    fn adr_0086_pager_windows_r14_open_a11y_label() {
        let mut rows = thirteen_singles();
        let open = layout(&rows, &LibraryTree::default());
        let tile = tiles(&open)[0];
        assert!(!tile.window_closed);
        assert_eq!(
            tile.a11y_label,
            "jSmovie: 13 or more singles, Oct 8 to Oct 20, New, 1 in library"
        );

        rows.push(index_row("old", "Rain", "album", Some(oct(1)), None));
        let closed = layout(&rows, &LibraryTree::default());
        assert_eq!(
            tiles(&closed)[0].a11y_label,
            "jSmovie: 13 singles, Oct 8 to Oct 20, New, 1 in library"
        );
    }
    /// The end of the list closes a group that has no older row. The badge
    /// and the label show it together.
    #[test]
    fn adr_0086_pager_windows_r20_list_end_closes_the_window() {
        let rows = thirteen_singles();
        let rows: Vec<&ContentListRowDisplay> = rows.iter().collect();
        for (has_more, badge) in [(true, "13+ Singles"), (false, "13 Singles")] {
            let layout = NewReleasesLayout::for_rows(
                &rows,
                &LibraryTree::default(),
                WindowLength::DEFAULT,
                has_more,
            );
            let tile = tiles(&layout)[0];
            assert_eq!(tile.window_closed, !has_more);
            assert_eq!(tile.kind_badge, badge);
            assert_eq!(tile.a11y_label.contains("or more"), has_more);
        }
    }
    /// Packet 003 reads `any_window_open`: a group with no older row is
    /// open.
    #[test]
    fn adr_0086_window_groups_any_window_open_reads_the_tiles() {
        let open = [jsmovie_single("a", oct(20)), jsmovie_single("b", oct(19))];
        assert!(layout(&open, &LibraryTree::default()).any_window_open());
        let closed = [
            jsmovie_single("a", oct(20)),
            jsmovie_single("b", oct(19)),
            index_row("old", "Rain", "album", Some(oct(1)), None),
        ];
        let closed = layout(&closed, &LibraryTree::default());
        assert!(!closed.any_window_open());
        assert!(tiles(&closed)[0].window_closed);
    }
    /// The row id of each item of `layout`: the row id of a release, or the
    /// anchor row of a group.
    fn shown_row_ids(layout: &NewReleasesLayout) -> Vec<String> {
        layout
            .items()
            .iter()
            .map(|item| match item {
                NewReleasesLayoutItem::Release { row_id } => row_id.clone(),
                NewReleasesLayoutItem::WindowGroup(tile) => tile.open_row_id.clone(),
            })
            .collect()
    }

    /// R86-2-07: albums and EPs never join a group, and they do not break
    /// the window of the singles.
    #[test]
    fn adr_0086_window_groups_r07_albums_and_eps_never_join() {
        let feed = || Some(artist_feed("feed-jsmovie", "jSmovie"));
        let rows = [
            jsmovie_single("a", oct(20)),
            index_row("album", "jSmovie", "album", Some(oct(18)), feed()),
            index_row("ep", "jSmovie", "ep", Some(oct(16)), feed()),
            jsmovie_single("b", oct(14)),
        ];
        let facts = window_facts(&rows.iter().collect::<Vec<_>>(), &LibraryTree::default());
        assert_eq!(facts[1].row.entry.group_key, None);
        assert_eq!(facts[2].row.entry.group_key, None);

        let layout = layout(&rows, &LibraryTree::default());
        assert_eq!(
            shown_row_ids(&layout),
            ["index-feed:a", "index-feed:album", "index-feed:ep"]
        );
        assert_eq!(tiles(&layout)[0].count, 2);
    }

    /// R86-2-17: the tile shows the artist, the date span, the count and
    /// the key of its group. Its members are the window only.
    #[test]
    fn adr_0086_window_groups_r17_tile_facts() {
        let rows = [
            jsmovie_single("a", oct(20)),
            jsmovie_single("b", oct(15)),
            jsmovie_single("c", oct(8)),
            jsmovie_single("d", oct(1)),
        ];
        let layout = layout(&rows, &LibraryTree::default());
        let tile = tiles(&layout)[0];
        assert_eq!(tile.title, "jSmovie");
        assert_eq!(tile.date_span, "Oct 8 to Oct 20");
        assert_eq!(tile.kind_badge, "3 Singles");
        assert_eq!(tile.count, 3);
        assert_eq!(tile.key, publisher("feed-jsmovie"));
        assert_eq!(
            tile.member_keys,
            ["a", "b", "c"].map(|guid| ReleaseKey::FeedGuid(guid.to_owned()))
        );
        assert_eq!(tile.open_row_id, "index-feed:a");
        assert_eq!(shown_row_ids(&layout), ["index-feed:a", "index-feed:d"]);
    }

    /// R86-4-25: the group tile of an anchor is the tile that opens at that
    /// anchor. A single that is not an anchor gives no tile.
    #[test]
    fn adr_0086_window_group_page_r25_group_tile_for_anchor() {
        let rows = [jsmovie_single("a", oct(20)), jsmovie_single("b", oct(15))];
        let layout = layout(&rows, &LibraryTree::default());
        let tile_for = |guid: &str| {
            let anchor = ReleaseKey::FeedGuid(guid.to_owned());
            tiles(&layout)
                .into_iter()
                .find(|tile| tile.page_key.anchor == anchor)
                .map(|tile| tile.open_row_id.as_str())
        };
        assert_eq!(tile_for("a"), Some("index-feed:a"));
        assert_eq!(tile_for("b"), None);
    }

    /// R86-4-04: the tile gives the page key of its group.
    #[test]
    fn adr_0086_window_group_page_r04_tile_gives_the_page_key() {
        let rows = [
            jsmovie_single("a", oct(20)),
            jsmovie_single("b", oct(15)),
            jsmovie_single("c", oct(8)),
        ];
        let layout = layout(&rows, &LibraryTree::default());
        let tile = tiles(&layout)[0];
        assert_eq!(tile.page_key.group, publisher("feed-jsmovie"));
        assert_eq!(tile.page_key.anchor, ReleaseKey::FeedGuid("a".to_owned()));
        assert_eq!(tile.page_key.anchor_date, oct(20));
        assert_eq!(
            tile.page_key.window_start,
            oct(20) - default_window_seconds()
        );
        assert_eq!(tile.page_key.artist, "jSmovie");
        assert_eq!(
            layout.window_member_row_ids(&tile.page_key),
            ["index-feed:a", "index-feed:b", "index-feed:c"]
        );
    }
}
