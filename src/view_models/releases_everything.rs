//! The Releases list in the scope "Everything" (ADR 0084 Decisions 4, 6, 8
//! and 10, packet 016).
//!
//! This module gives the order key of each Releases entry, the state word
//! of a Library release, the row of each `MusicIndex` release of
//! `GET /v1/feeds/by-name`, and the merge of the two in one name order.
//! The merge is a pure function of the Library entries and the loaded
//! pages, so a download changes a row in place.
//!
//! ADR 0084 task 037 adds the cache of the merge. [`ReleasesListCache`]
//! builds the flat items of the list again only when its
//! [`ReleasesListKey`] changes. [`item_id_runs`] gives the changes of the
//! item ids, so the virtual list keeps its scroll position.

#![warn(clippy::pedantic)]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};

use musicindex_search::name_order::order_key;

use crate::api::Feed;
use crate::localization::{label, message};
use crate::view_models::download_progress::DownloadPhase;
use crate::view_models::index_feed_singles::IndexFeedSingles;
use crate::view_models::index_name_list::{
    from_keeps, name_sort_key, watermark_shows, IndexListStatusRowVm, IndexNameListPage,
};
use crate::view_models::library::{
    release_row_slug, releases_selection_rows, DestinationListRowTarget, DestinationListRowVm,
    ReleasesListEntryVm, ReleasesListItemVm, ReleasesRowId,
};
use crate::view_models::list_page::{ListScope, ListSort};
use crate::view_models::list_selection::{
    ListSelection, RowSelectionVm, SelectionMode, SelectionRow,
};
use crate::view_models::release_download_state::ReleaseDownloadStateVm;
use crate::view_models::release_kind::ReleaseKind;
use crate::view_models::release_row_actions::{ReleaseRowMenuVm, ReleaseRowState};
use crate::view_models::search_results::FeedResultDisplay;
use crate::view_models::singles_group::SinglesGroupKey;
use crate::view_models::workspace::ReleaseKey;

/// The separator between the parts of a Releases row text.
/// The label of a `MusicIndex` release with no title.
const UNTITLED_RELEASE: &str = "Untitled release";

/// The second part of a Releases order key. A release comes before a group
/// with the same sort key. A release with a feed GUID comes before a
/// Library feed with no feed GUID, which follows by its feed id (packet
/// 016 "The sort key and the merge").
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum ReleaseOrderTie {
    Release(ReleaseKey),
    Group(SinglesGroupKey),
}

/// The order position of one Releases entry (packet 016 decision D6): the
/// Stophammer sort key, then the release key.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct ReleaseOrderKey {
    /// The order key of the name (Stophammer ADR 0090). A Library row and a
    /// node row compare by it.
    sort_key: String,
    tie: ReleaseOrderTie,
    /// The plain sort key of the name, for the order of a list of local rows
    /// only. It is the last field, so it decides no merge order.
    local: String,
}

impl ReleaseOrderKey {
    /// The position of a release row with the label `label`.
    #[must_use]
    pub(crate) fn release(label: &str, key: ReleaseKey) -> Self {
        Self {
            sort_key: order_key(label),
            tie: ReleaseOrderTie::Release(key),
            local: name_sort_key(label),
        }
    }

    /// The order of two positions in a list of local rows only (musicindex
    /// ADR 0053 R-LIST-12 item 1). The names compare in the language of the
    /// reader. Equal names keep the order of [`Ord`]. A list that merges
    /// rows with node rows uses [`Ord`], because the node owns that order.
    #[must_use]
    fn local_cmp(&self, other: &Self) -> std::cmp::Ordering {
        crate::view_models::name_order::compare_names(&self.local, &other.local)
            .then_with(|| self.cmp(other))
    }

    /// The position of a singles group row with the label `label`, in both
    /// scopes (packet 026 decision D5, operator answer of 2026-10-24, and
    /// packet 036 decision D1).
    #[must_use]
    pub(crate) fn group(label: &str, key: SinglesGroupKey) -> Self {
        Self {
            sort_key: order_key(label),
            tie: ReleaseOrderTie::Group(key),
            local: name_sort_key(label),
        }
    }

    /// The position of a `MusicIndex` row. `MusicIndex` gives the sort key,
    /// so this position is the position of the row in its pages. `None`
    /// for a row with no feed GUID.
    fn index(feed: &Feed) -> Option<Self> {
        let feed_guid = feed.feed_guid.as_deref().filter(|guid| !guid.is_empty())?;
        let title = feed.title.as_deref().unwrap_or_default();
        let sort_key = feed.sort_name.clone().unwrap_or_else(|| order_key(title));
        Some(Self {
            sort_key,
            tie: ReleaseOrderTie::Release(ReleaseKey::FeedGuid(feed_guid.to_owned())),
            local: name_sort_key(title),
        })
    }
}

/// One Library entry of the Releases list and its order position.
#[derive(Clone, Debug)]
pub(crate) struct LibraryReleaseEntry {
    pub(crate) order: ReleaseOrderKey,
    pub(crate) entry: ReleasesListEntryVm,
}

/// The row of one `MusicIndex` release (packet 016 "The Releases list in
/// Everything"): the title, then "`release_artist` · Kind", with no state
/// word. The row reads only the fields of the list row, so it needs no
/// detail request (decision D16). `None` for a row with no feed GUID.
///
/// `download_phase` gives the phase of a download job of the release's own
/// key, when one is queued or running (ADR 0084 task 033, review
/// correction of 2026-10-22). It wins over the quiet `NotDownloaded` icon,
/// the same way `phase` wins in `library_release_row`.
#[must_use]
pub(crate) fn index_release_row(
    feed: &Feed,
    download_phase: impl Fn(&ReleaseKey) -> Option<DownloadPhase>,
) -> Option<DestinationListRowVm> {
    let feed_guid = feed.feed_guid.as_deref().filter(|guid| !guid.is_empty())?;
    let key = ReleaseKey::FeedGuid(feed_guid.to_owned());
    let phase = download_phase(&key);
    let title = index_release_display_title(feed);
    let track_count = feed
        .episode_count
        .and_then(|count| usize::try_from(count).ok())
        .unwrap_or(0);
    let release_kind = ReleaseKind::resolve(feed.release_kind.as_deref(), track_count);
    // ADR 0089 Decision 6: the type badge names the kind, so the secondary
    // text names the artist alone.
    let secondary_text = feed
        .release_artist
        .as_deref()
        .map(str::trim)
        .filter(|artist| !artist.is_empty())
        .unwrap_or_default()
        .to_owned();
    Some(DestinationListRowVm {
        marked: false,
        // The element id of a Library row of the same key, so the row
        // keeps its identity when a download adds it to the Library.
        element_id: format!("music-release-row-{}", release_row_slug(&key)),
        a11y_label: message("library-release-row-accessible", &[("title", title.into())]),
        label: title.to_owned(),
        secondary_text,
        thumbnail_href: feed.image_url.clone().filter(|url| !url.is_empty()),
        art: None,
        open: DestinationListRowTarget::Release(key),
        selection: RowSelectionVm::none(),
        release_kind: Some(release_kind),
        duration_label: None,
        role_from_release: false,
        feed_roles: Vec::new(),
        menu: None,
        // ADR 0084 task 033, Flag: a `MusicIndex` row that the Library
        // does not hold showed no state word before this packet. "A row
        // shows its state at all times" (ADR 0101 Decision 6), so it now
        // shows the quiet `NotDownloaded` icon, or Queued or Downloading
        // while its own job runs (review correction of 2026-10-22). The
        // app has not read this feed's track list here, so a downloaded
        // row never shows a count.
        download_state: Some(download_state_of_phase(phase)),
    })
}

/// The download state of a row with the download `phase` of its own job
/// (ADR 0084 task 033). No job gives the quiet `NotDownloaded` icon.
pub(crate) fn download_state_of_phase(phase: Option<DownloadPhase>) -> ReleaseDownloadStateVm {
    match phase {
        Some(DownloadPhase::Queued | DownloadPhase::WaitingForHost { .. }) => {
            ReleaseDownloadStateVm::queued()
        }
        Some(DownloadPhase::InFlight) => ReleaseDownloadStateVm::downloading(),
        None => ReleaseDownloadStateVm::in_library(false),
    }
}

/// The row of one loaded `MusicIndex` release of the recent pager, in the
/// sort Newest (ADR 0089 Decision 5). `key` is its release key, `phase`
/// the phase of its own download job, and `failed` tells whether its
/// latest job failed. The row reads only the fields of the pager row.
#[must_use]
pub(crate) fn recent_release_row(
    key: &ReleaseKey,
    display: &FeedResultDisplay,
    phase: Option<DownloadPhase>,
    failed: bool,
) -> DestinationListRowVm {
    DestinationListRowVm {
        marked: false,
        element_id: format!("music-release-row-{}", release_row_slug(key)),
        a11y_label: message(
            "library-release-row-accessible",
            &[("title", display.label.as_str().into())],
        ),
        label: display.label.clone(),
        secondary_text: display.secondary_text.clone(),
        thumbnail_href: display.thumbnail_href.clone(),
        art: None,
        open: display.id.strip_prefix("index-playlist:").map_or_else(
            || DestinationListRowTarget::Release(key.clone()),
            |guid| DestinationListRowTarget::PublicPlaylist(guid.to_owned()),
        ),
        selection: RowSelectionVm::none(),
        release_kind: Some(display.kind),
        duration_label: None,
        role_from_release: false,
        feed_roles: Vec::new(),
        menu: None,
        download_state: Some(download_state_of_phase(phase).with_failure(failed)),
    }
}

/// The title of a `MusicIndex` release row.
#[must_use]
pub(crate) fn index_release_title(feed: &Feed) -> String {
    feed_release_title(feed)
        .unwrap_or(UNTITLED_RELEASE)
        .to_owned()
}

pub(crate) fn index_release_display_title(feed: &Feed) -> &str {
    feed_release_title(feed).unwrap_or_else(|| label("library-release-row-untitled"))
}

fn feed_release_title(feed: &Feed) -> Option<&str> {
    feed.title
        .as_deref()
        .map(str::trim)
        .filter(|title| !title.is_empty())
}

/// The title of the loaded `MusicIndex` release `feed_guid`, for the
/// download queue label: from a loaded page, else from the loaded singles
/// of a feed (packet 026). `None` when neither holds it.
#[must_use]
pub(crate) fn loaded_index_release_title(
    page: &IndexNameListPage<Feed>,
    fills: &IndexFeedSingles,
    feed_guid: &str,
) -> Option<String> {
    page.rows()
        .iter()
        .find(|feed| feed.feed_guid.as_deref() == Some(feed_guid))
        .or_else(|| fills.find_release(feed_guid))
        .map(index_release_title)
}

/// The Library entries in the order of [`ReleaseOrderKey`] (decision D6).
#[must_use]
pub(crate) fn library_entries(mut library: Vec<LibraryReleaseEntry>) -> Vec<ReleasesListEntryVm> {
    // The scope "In Library" holds only local rows, so the app sorts by the
    // text order of the reader (musicindex ADR 0053 R-LIST-12 item 1).
    library.sort_by(|left, right| left.order.local_cmp(&right.order));
    library.into_iter().map(|entry| entry.entry).collect()
}

/// The Releases entries in the scope "All" (packet 016 decisions D4, D5,
/// D7 and D8; ADR 0089 Decision 5):
///
/// - While page 1 loads, the Library entries show at once and no
///   `MusicIndex` row shows (ADR 0089 Decision 5).
/// - A `MusicIndex` row whose feed GUID is in `hidden_keys` gives no row.
///   `hidden_keys` holds each Library release, also each single of a
///   singles group, so the Library row or the group wins. It also holds
///   each `MusicIndex` single of a group (packet 026).
/// - The entries come in the order of [`ReleaseOrderKey`].
/// - While `MusicIndex` has more pages, an entry shows only at or before
///   the last loaded `MusicIndex` row.
/// - With `reversed`, the node lists its rows in the other direction
///   (musicindex ADR 0053 R-LIST-8 item 4). The entries then come in the
///   reverse order, `from` starts at the last key that starts with it, and
///   an entry shows only at or after the last loaded `MusicIndex` row.
///
/// `download_phase` gives the phase of a download job of a `MusicIndex`
/// release's own key, when one is queued or running (ADR 0084 task 033,
/// review correction of 2026-10-22). [`index_release_row`] reads it.
/// `failed` tells whether the latest job of a key failed (ADR 0124
/// Decision 6).
#[must_use]
pub(crate) fn everything_entries(
    library: Vec<LibraryReleaseEntry>,
    hidden_keys: &BTreeSet<ReleaseKey>,
    page: &IndexNameListPage<Feed>,
    download_phase: impl Fn(&ReleaseKey) -> Option<DownloadPhase>,
    failed: impl Fn(&ReleaseKey) -> bool,
    reversed: bool,
) -> Vec<ReleasesListEntryVm> {
    let mut seen: BTreeSet<ReleaseKey> = BTreeSet::new();
    let index_entries: Vec<LibraryReleaseEntry> = page
        .rows()
        .iter()
        .filter_map(|feed| {
            let order = ReleaseOrderKey::index(feed)?;
            let mut row = index_release_row(feed, &download_phase)?;
            let DestinationListRowTarget::Release(key) = &row.open else {
                return None;
            };
            if hidden_keys.contains(key) || !seen.insert(key.clone()) {
                return None;
            }
            row.download_state = row
                .download_state
                .map(|state| state.with_failure(failed(key)));
            Some(LibraryReleaseEntry {
                order,
                entry: ReleasesListEntryVm::Release(row),
            })
        })
        .collect();

    let last_loaded = page.rows().iter().rev().find_map(ReleaseOrderKey::index);
    let from = page.from();
    let mut merged: Vec<LibraryReleaseEntry> = library
        .into_iter()
        .chain(index_entries)
        .filter(|entry| from_keeps(&entry.order.sort_key, from, reversed))
        .filter(|entry| {
            watermark_shows(
                &entry.order,
                last_loaded.as_ref(),
                page.has_more(),
                reversed,
            )
        })
        .collect();
    merged.sort_by(|left, right| left.order.cmp(&right.order));
    if reversed {
        merged.reverse();
    }
    merged.into_iter().map(|entry| entry.entry).collect()
}

/// The last loaded row of the recent pager, for [`newest_merge_order`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LastLoadedDate {
    /// The pager has loaded no row.
    NoRow,
    /// The last loaded row has the date `newest_item_at`.
    Dated(i64),
    /// The last loaded row has no date.
    Undated,
}

impl LastLoadedDate {
    /// The fact of the last loaded row: `date` is its `newest_item_at`,
    /// and `loaded` tells whether the pager has a row.
    #[must_use]
    pub(crate) fn of(loaded: bool, date: Option<i64>) -> Self {
        match (loaded, date) {
            (false, _) => Self::NoRow,
            (true, Some(date)) => Self::Dated(date),
            (true, None) => Self::Undated,
        }
    }
}

/// The merge order of the sort Newest in the scope "All" (ADR 0089
/// Decision 5; musicindex ADR 0053 R-LIST-8 item 4). `date` gives the
/// `newest_item_at` of an item. Usual order: newest first, and an item
/// with no date last. With `reversed`, the node lists the oldest first and
/// an item with no date still comes last. `last_loaded` is the date of the
/// last loaded pager row. While the
/// pager has more pages, a reversed list shows only the items at or before
/// that position, so an item never moves after it shows. The usual order
/// has no date watermark.
#[must_use]
pub(crate) fn newest_merge_order<T>(
    mut items: Vec<T>,
    date: impl Fn(&T) -> Option<i64>,
    last_loaded: LastLoadedDate,
    has_more: bool,
    reversed: bool,
) -> Vec<T> {
    if !reversed {
        items.sort_by_key(|item| std::cmp::Reverse(date(item)));
        return items;
    }
    // An item with no date has the largest position, so it comes last.
    let position = |date: Option<i64>| (date.is_none(), date);
    let last = match last_loaded {
        LastLoadedDate::NoRow => None,
        LastLoadedDate::Dated(date) => Some(position(Some(date))),
        LastLoadedDate::Undated => Some(position(None)),
    };
    items.retain(|item| !has_more || last.is_some_and(|last| position(date(item)) <= last));
    items.sort_by_key(|item| position(date(item)));
    items
}

/// A change of the Releases scope (packet 016 decision D15 and Required
/// Change 16). A new scope clears the selection and ends selection mode,
/// because the list shows other rows. The same scope changes nothing.
pub(crate) fn reset_selection_on_scope_change(
    from: ListScope,
    to: ListScope,
    selection: &mut ListSelection<ReleaseKey, ReleasesRowId>,
    mode: &mut SelectionMode,
) {
    if from != to {
        *selection = ListSelection::new();
        *mode = SelectionMode::Normal;
    }
}

/// The "Download" action of the Releases selection (packet 016 Required
/// Change 15): the Library releases and the `MusicIndex` releases to queue.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct ReleasesDownloadPlan {
    /// The Library feed id of each selected Library release that is not
    /// fully downloaded, newest first.
    pub(crate) library_feed_ids: Vec<i64>,
    /// The feed GUID and the title of each selected `MusicIndex` release.
    /// The title is `None` when no loaded page holds the release.
    pub(crate) index_releases: Vec<(String, Option<String>)>,
}

/// The source of each [`Revision`]. Each value comes one time only, so two
/// inputs never share a revision, also after a new input replaces an old
/// one.
static NEXT_REVISION: AtomicU64 = AtomicU64::new(1);

/// The revision of one input of the Releases list (ADR 0084 task 037,
/// Design step 2). Each change of the input gives it a new, larger value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Revision(u64);

impl Revision {
    fn next() -> Self {
        Self(NEXT_REVISION.fetch_add(1, Ordering::Relaxed))
    }

    /// Records one change of the input.
    pub(crate) fn bump(&mut self) {
        *self = Self::next();
    }
}

impl Default for Revision {
    fn default() -> Self {
        Self::next()
    }
}

/// The inputs of one build of the Releases list (ADR 0084 task 037,
/// decision D2). The key holds revisions, not copies of the inputs. The
/// selection, the selection mode, the keyboard focus, the hover and the
/// images are not in the key, so a change of one of them builds no merge
/// (decision D3).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ReleasesListKey {
    pub(crate) scope: ListScope,
    /// The sort of the page (ADR 0089 Decision 5). A new sort gives a new
    /// merge, even when the rows that it gives are the same.
    pub(crate) sort: ListSort,
    /// Whether the rows come in the reversed order (musicindex ADR 0043
    /// R-LIST-7). Only the scope "In Library" reverses.
    pub(crate) reversed: bool,
    /// Whether the Index request reverses and the scope "All" merges in
    /// the node direction (musicindex ADR 0053 R-LIST-8 item 4). A change
    /// builds the merge again.
    pub(crate) index_reversed: bool,
    /// The revision of the release name page.
    pub(crate) page: Revision,
    /// The revision of the recent pager. Only the sort Newest reads the
    /// pager, so the other sort holds `None` (ADR 0089 Decision 5).
    pub(crate) recent: Option<Revision>,
    /// The revision of the loaded `MusicIndex` singles.
    pub(crate) singles: Revision,
    /// The revision of the Library tree and of the busy state.
    pub(crate) library: Revision,
    /// The open singles groups.
    pub(crate) expanded: BTreeSet<SinglesGroupKey>,
}

/// One build of the Releases list (ADR 0084 task 037, Design step 3): the
/// flat items, the selection rows and the row state of each row key.
///
/// The item order is the order of [`Self::selection_rows`], with a status
/// row at the start or at the end. Each release row and each single row
/// holds its menu for `Normal` mode.
#[derive(Debug, Default)]
pub(crate) struct ReleasesListRows {
    items: Vec<ReleasesListItemVm>,
    item_ids: Vec<String>,
    selection_rows: Vec<SelectionRow<ReleasesRowId, ReleaseKey>>,
    row_states: BTreeMap<ReleaseKey, ReleaseRowState>,
}

impl ReleasesListRows {
    /// Builds the rows from the `entries` of `releases_list` and the status
    /// row of the list. `row_state` gives the state of each row key, and
    /// `row_menu` gives the `Normal` menu of each release row.
    #[must_use]
    pub(crate) fn new(
        entries: Vec<ReleasesListEntryVm>,
        status: Option<IndexListStatusRowVm>,
        row_state: impl Fn(&ReleaseKey) -> Option<ReleaseRowState>,
        row_menu: impl Fn(&DestinationListRowVm) -> Option<ReleaseRowMenuVm>,
    ) -> Self {
        let selection_rows = releases_selection_rows(&entries);
        let with_menu = |mut row: DestinationListRowVm| {
            row.menu = row_menu(&row);
            row
        };
        let mut body: Vec<ReleasesListItemVm> = Vec::new();
        for entry in entries {
            match entry {
                ReleasesListEntryVm::Release(row) => {
                    body.push(ReleasesListItemVm::Release(with_menu(row)));
                }
                ReleasesListEntryVm::SinglesGroup(mut group) => {
                    let singles = std::mem::take(&mut group.singles);
                    body.push(ReleasesListItemVm::Group(group));
                    body.extend(
                        singles
                            .into_iter()
                            .map(|row| ReleasesListItemVm::Single(with_menu(row))),
                    );
                }
            }
        }
        Self::from_parts(body, selection_rows, status, row_state)
    }

    /// Builds the rows from the `body` items, the selection rows of the
    /// body and the status row of the list. The status row goes first when
    /// it shows before the items, else last. `row_state` gives the state
    /// of each row key of the selection rows.
    #[must_use]
    pub(crate) fn from_parts(
        body: Vec<ReleasesListItemVm>,
        selection_rows: Vec<SelectionRow<ReleasesRowId, ReleaseKey>>,
        status: Option<IndexListStatusRowVm>,
        row_state: impl Fn(&ReleaseKey) -> Option<ReleaseRowState>,
    ) -> Self {
        let row_states = selection_rows
            .iter()
            .flat_map(|row| row.members.iter())
            .filter_map(|key| row_state(key).map(|state| (key.clone(), state)))
            .collect();
        let (leading, trailing) = match status {
            Some(row) if row.at_list_start() => (Some(row), None),
            other => (None, other),
        };
        let mut items: Vec<ReleasesListItemVm> = leading
            .map(ReleasesListItemVm::LeadingStatus)
            .into_iter()
            .collect();
        items.extend(body);
        items.extend(trailing.map(ReleasesListItemVm::TrailingStatus));
        let item_ids = items
            .iter()
            .map(|item| item.element_id().to_owned())
            .collect();
        Self {
            items,
            item_ids,
            selection_rows,
            row_states,
        }
    }

    /// The flat items, in their render order.
    #[must_use]
    pub(crate) fn items(&self) -> &[ReleasesListItemVm] {
        &self.items
    }

    /// The element id of each item, in the order of [`Self::items`].
    #[must_use]
    pub(crate) fn item_ids(&self) -> &[String] {
        &self.item_ids
    }

    /// The element id of the item that holds the selection row `id`. The
    /// Tiles view reveals this item when the keyboard focus moves (ADR 0089
    /// packet 005 Part D). `None` when no item holds `id`.
    #[must_use]
    pub(crate) fn item_element_of_selection(&self, id: &ReleasesRowId) -> Option<&str> {
        self.items
            .iter()
            .zip(&self.item_ids)
            .find(|(item, _)| item_selection_id(item).as_ref() == Some(id))
            .map(|(_, element)| element.as_str())
    }

    /// The element id of the item at `index`. The Tiles view reveals this
    /// item for a letter of the In Library list (ADR 0089 packet 005 Part D).
    #[must_use]
    pub(crate) fn item_element_at(&self, index: usize) -> Option<&str> {
        self.item_ids.get(index).map(String::as_str)
    }

    /// The selection rows, in their render order (ADR 0084 Decision 10).
    #[must_use]
    pub(crate) fn selection_rows(&self) -> &[SelectionRow<ReleasesRowId, ReleaseKey>] {
        &self.selection_rows
    }

    /// The row state of `key`, when a row of the list holds it.
    #[must_use]
    pub(crate) fn row_state(&self, key: &ReleaseKey) -> Option<ReleaseRowState> {
        self.row_states.get(key).copied()
    }

    /// 1 when a status row is the first item, else 0. The item index of
    /// a selection row is its index plus this count.
    #[must_use]
    pub(crate) fn leading(&self) -> usize {
        usize::from(matches!(
            self.items.first(),
            Some(ReleasesListItemVm::LeadingStatus(_))
        ))
    }
}

/// The selection row that an item holds, if any (ADR 0084 Decision 10, ADR
/// 0086 Decision 3). A single of an open group holds the row of its release.
/// A status row holds none.
fn item_selection_id(item: &ReleasesListItemVm) -> Option<ReleasesRowId> {
    match item {
        ReleasesListItemVm::Release(row) | ReleasesListItemVm::Single(row) => match &row.open {
            DestinationListRowTarget::Release(key) => Some(ReleasesRowId::Release(key.clone())),
            DestinationListRowTarget::ArtistName(_)
            | DestinationListRowTarget::Publisher(_)
            | DestinationListRowTarget::IndexPublisher(_)
            | DestinationListRowTarget::PublicPlaylist(_) => None,
        },
        ReleasesListItemVm::Group(group) => Some(ReleasesRowId::Group(group.open.clone())),
        ReleasesListItemVm::WindowGroup(tile) => {
            Some(ReleasesRowId::Window(tile.open_row_id.clone()))
        }
        ReleasesListItemVm::LeadingStatus(_) | ReleasesListItemVm::TrailingStatus(_) => None,
    }
}

/// A press of "Load more" of the Releases list that waits for the focus to
/// move. It holds the rows that the list showed before the press (ADR 0101
/// task 015, ADR 0092 task 001 V3).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LoadMoreFocus {
    rows_before: Vec<ReleasesRowId>,
}

/// The result of [`LoadMoreFocus::resolve`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum LoadMoreFocusStep {
    /// The next rows are not here yet. The list column keeps the focus, and
    /// the next draw asks again.
    Wait,
    /// The list column takes the focus. `Some` names the row that takes the
    /// cursor. `None` means that no new row came.
    Focus(Option<ReleasesRowId>),
}

impl LoadMoreFocus {
    /// Records the press of "Load more", before the list loads more rows.
    #[must_use]
    pub(crate) fn begin(rows: &ReleasesListRows) -> Self {
        Self {
            rows_before: rows
                .selection_rows
                .iter()
                .map(|row| row.id.clone())
                .collect(),
        }
    }

    /// Finds the row that takes the focus: the first row that the list did
    /// not show before the press. With no new row, the step waits while the
    /// list loads, else it gives `Focus(None)`.
    #[must_use]
    pub(crate) fn resolve(&self, rows: &ReleasesListRows) -> LoadMoreFocusStep {
        let first_new = rows
            .selection_rows
            .iter()
            .map(|row| &row.id)
            .find(|id| !self.rows_before.contains(id));
        if let Some(id) = first_new {
            return LoadMoreFocusStep::Focus(Some(id.clone()));
        }
        let loading = rows.items.iter().any(|item| match item {
            ReleasesListItemVm::LeadingStatus(status)
            | ReleasesListItemVm::TrailingStatus(status) => match status {
                IndexListStatusRowVm::Loading { .. } => true,
                IndexListStatusRowVm::LoadMore(action) => !action.available,
                IndexListStatusRowVm::Failed { .. } => false,
            },
            _ => false,
        });
        if loading {
            LoadMoreFocusStep::Wait
        } else {
            LoadMoreFocusStep::Focus(None)
        }
    }
}

/// The last build of the Releases list and its key (ADR 0084 task 037,
/// Design step 3). One frame can read the list more than one time, for
/// the header action and for the rows. Only a new key builds the list
/// again (overhaul plan, responsiveness items 16 and 31).
#[derive(Debug, Default)]
pub(crate) struct ReleasesListCache {
    key: Option<ReleasesListKey>,
    rows: Rc<ReleasesListRows>,
    /// The count of builds, for the tests of task 037.
    #[cfg(test)]
    builds: usize,
}

impl ReleasesListCache {
    /// The rows of `key`. `build` runs only when `key` is not the key of
    /// the last build.
    pub(crate) fn read(
        &mut self,
        key: ReleasesListKey,
        build: impl FnOnce() -> ReleasesListRows,
    ) -> Rc<ReleasesListRows> {
        if self.key.as_ref() != Some(&key) {
            self.rows = Rc::new(build());
            self.key = Some(key);
            #[cfg(test)]
            {
                self.builds += 1;
            }
        }
        Rc::clone(&self.rows)
    }

    /// The count of builds since the cache was made.
    #[cfg(test)]
    #[must_use]
    pub(crate) const fn builds(&self) -> usize {
        self.builds
    }
}

/// One change of a list of item ids (ADR 0084 task 037, Design step 8):
/// the items in `old` are replaced by `new_count` new items.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ItemIdRun {
    pub(crate) old: Range<usize>,
    pub(crate) new_count: usize,
}

/// The runs of added or removed ids from `old` to `new`, in the order of
/// `old`. An id in both lists, in the same relative order, is in no run,
/// so its item keeps its measured size. The kept ids are the longest
/// sequence of ids that both lists hold in the same order. Apply the runs
/// from the last to the first, so each `old` range stays correct.
#[must_use]
pub(crate) fn item_id_runs(old: &[String], new: &[String]) -> Vec<ItemIdRun> {
    let old_positions: HashMap<&str, usize> = old
        .iter()
        .enumerate()
        .map(|(index, id)| (id.as_str(), index))
        .collect();
    // Each new id that `old` holds, as (new index, old index).
    let pairs: Vec<(usize, usize)> = new
        .iter()
        .enumerate()
        .filter_map(|(index, id)| old_positions.get(id.as_str()).map(|&at| (index, at)))
        .collect();
    let kept = longest_increasing_pairs(&pairs);

    let mut runs = Vec::new();
    let (mut old_start, mut new_start) = (0, 0);
    for (new_at, old_at) in kept
        .into_iter()
        .chain(std::iter::once((new.len(), old.len())))
    {
        if old_at > old_start || new_at > new_start {
            runs.push(ItemIdRun {
                old: old_start..old_at,
                new_count: new_at - new_start,
            });
        }
        old_start = old_at + 1;
        new_start = new_at + 1;
    }
    runs
}

/// The longest sequence of `pairs` whose old indices increase. `pairs`
/// comes in the order of its new indices.
fn longest_increasing_pairs(pairs: &[(usize, usize)]) -> Vec<(usize, usize)> {
    // `tails[length]` is the index in `pairs` of the smallest old index
    // that ends a sequence of `length + 1` pairs.
    let mut tails: Vec<usize> = Vec::new();
    let mut previous: Vec<Option<usize>> = vec![None; pairs.len()];
    for (index, &(_, old_at)) in pairs.iter().enumerate() {
        let length = tails.partition_point(|&tail| pairs[tail].1 < old_at);
        previous[index] = length.checked_sub(1).map(|before| tails[before]);
        if length == tails.len() {
            tails.push(index);
        } else {
            tails[length] = index;
        }
    }
    let mut kept = Vec::with_capacity(tails.len());
    let mut at = tails.last().copied();
    while let Some(index) = at {
        kept.push(pairs[index]);
        at = previous[index];
    }
    kept.reverse();
    kept
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::view_models::index_name_list::IndexNameListBatch;
    use crate::view_models::release_download_state::ReleaseDownloadState;

    /// The recorded rows of `GET /v1/feeds/by-name?include=named_feeds` on
    /// 2026-10-20, with the fields that the row reads.
    pub(crate) fn recorded_rows() -> Vec<Feed> {
        serde_json::from_value(serde_json::json!([
            {"feed_guid": "liii-album", "title": "#LIII4PRESIDENT",
             "sort_name": "#liii4president", "release_artist": "LIIINEKELA",
             "release_kind": "unknown", "episode_count": 1, "publisher_feed_guid": null},
            {"feed_guid": "take-album", "title": "1 Take First Freestyle (No Edit)",
             "sort_name": "1 take first freestyle (no edit)", "release_artist": "jSmovie",
             "release_kind": "unknown", "episode_count": 1, "publisher_feed_guid": null},
            {"feed_guid": "motive-album", "title": "Motive to Kill",
             "sort_name": "motive to kill", "release_artist": "Motive to Kill",
             "release_kind": "unknown", "episode_count": 9,
             "image_url": "https://example.test/motive.jpg",
             "publisher_feed_guid": "motive-guid"}
        ]))
        .expect("the recorded rows decode")
    }

    /// A loaded page of `rows`.
    pub(crate) fn loaded_page(rows: Vec<Feed>, has_more: bool) -> IndexNameListPage<Feed> {
        let mut page = IndexNameListPage::default();
        let intent = page.begin_load(false).expect("page 1 starts");
        assert!(page.finish_load(
            IndexNameListBatch {
                rows,
                cursor: has_more.then(|| "next".to_owned()),
                has_more,
            },
            intent.generation,
        ));
        page
    }

    fn library_row(label: &str, key: ReleaseKey) -> LibraryReleaseEntry {
        LibraryReleaseEntry {
            order: ReleaseOrderKey::release(label, key.clone()),
            entry: ReleasesListEntryVm::Release(DestinationListRowVm {
                marked: false,
                element_id: format!("music-release-row-{}", release_row_slug(&key)),
                label: label.to_owned(),
                secondary_text: "Library".to_owned(),
                a11y_label: format!("Release: {label}"),
                thumbnail_href: None,
                art: None,
                open: DestinationListRowTarget::Release(key),
                selection: RowSelectionVm::none(),
                release_kind: None,
                duration_label: None,
                role_from_release: false,
                feed_roles: Vec::new(),
                menu: None,
                download_state: None,
            }),
        }
    }

    fn labels(entries: &[ReleasesListEntryVm]) -> Vec<&str> {
        entries.iter().map(ReleasesListEntryVm::label).collect()
    }

    /// R16-13: a Library release and a `MusicIndex` row of the same GUID
    /// give one Library row. A `LibraryFeed` key never merges. The order
    /// follows decision D6, and the watermark follows decision D7.
    #[test]
    fn adr_0084_scopes_r16_13_merge_order_and_watermark() {
        let library = vec![
            library_row(
                "Motive to Kill",
                ReleaseKey::FeedGuid("motive-album".into()),
            ),
            library_row("Motive to Kill", ReleaseKey::LibraryFeed(7)),
            library_row("Zebra", ReleaseKey::FeedGuid("zebra".into())),
            library_row("  #LIII4President ", ReleaseKey::FeedGuid("aaa".into())),
        ];
        let keys: BTreeSet<ReleaseKey> = library
            .iter()
            .filter_map(|entry| match &entry.entry {
                ReleasesListEntryVm::Release(row) => match &row.open {
                    DestinationListRowTarget::Release(key) => Some(key.clone()),
                    _ => None,
                },
                ReleasesListEntryVm::SinglesGroup(_) => None,
            })
            .collect();

        let complete = everything_entries(
            library.clone(),
            &keys,
            &loaded_page(recorded_rows(), false),
            |_| None,
            |_| false,
            false,
        );
        assert_eq!(
            labels(&complete),
            [
                "  #LIII4President ",
                "#LIII4PRESIDENT",
                "1 Take First Freestyle (No Edit)",
                "Motive to Kill",
                "Motive to Kill",
                "Zebra",
            ]
        );
        let ReleasesListEntryVm::Release(motive) = &complete[3] else {
            panic!("a release row");
        };
        assert_eq!(motive.secondary_text, "Library", "the Library row wins");
        assert_eq!(
            motive.open,
            DestinationListRowTarget::Release(ReleaseKey::FeedGuid("motive-album".into()))
        );
        let ReleasesListEntryVm::Release(no_guid) = &complete[4] else {
            panic!("a release row");
        };
        assert_eq!(
            no_guid.open,
            DestinationListRowTarget::Release(ReleaseKey::LibraryFeed(7)),
            "a LibraryFeed key never merges and comes after equal keys"
        );

        let partial = everything_entries(
            library,
            &keys,
            &loaded_page(recorded_rows(), true),
            |_| None,
            |_| false,
            false,
        );
        assert_eq!(
            labels(&partial),
            [
                "  #LIII4President ",
                "#LIII4PRESIDENT",
                "1 Take First Freestyle (No Edit)",
                "Motive to Kill",
            ],
            "a row after the last loaded MusicIndex row waits for its page"
        );
    }

    /// ADR 0089 Decision 5: while page 1 loads, the Library rows show at
    /// once and no `MusicIndex` row shows.
    #[test]
    fn adr_0089_list_page_all_shows_library_rows_while_page_one_loads() {
        let mut page = IndexNameListPage::<Feed>::default();
        let _ = page.begin_load(false);
        let library = vec![library_row("Zebra", ReleaseKey::FeedGuid("zebra".into()))];
        let entries =
            everything_entries(library, &BTreeSet::new(), &page, |_| None, |_| false, false);
        assert_eq!(labels(&entries), ["Zebra"]);
    }

    /// R16-14: a `MusicIndex` row gives the `release_artist` as its text with
    /// no state word. The kind comes from `ReleaseKind::resolve`, and it is the
    /// type word of the row (ADR 0089 Decision 6).
    #[test]
    fn adr_0084_scopes_r16_14_index_row_text() {
        let rows = recorded_rows();
        let liii = index_release_row(&rows[0], |_| None).unwrap();
        assert_eq!(liii.label, "#LIII4PRESIDENT");
        assert_eq!(liii.secondary_text, "LIIINEKELA");
        assert_eq!(
            liii.type_tag().map(|tag| tag.word),
            Some("Single".to_owned())
        );
        assert_eq!(
            liii.open,
            DestinationListRowTarget::Release(ReleaseKey::FeedGuid("liii-album".into()))
        );
        let motive = index_release_row(&rows[2], |_| None).unwrap();
        assert_eq!(motive.secondary_text, "Motive to Kill");
        assert_eq!(
            motive.type_tag().map(|tag| tag.word),
            Some("Album".to_owned())
        );
        assert_eq!(
            motive.thumbnail_href.as_deref(),
            Some("https://example.test/motive.jpg")
        );
        for row in [liii, motive] {
            for word in ["In Library", "Not downloaded", "tracks"] {
                assert!(!row.secondary_text.contains(word), "{}", row.secondary_text);
            }
        }
        let no_guid: Feed = serde_json::from_value(serde_json::json!({"title": "x"})).unwrap();
        assert!(index_release_row(&no_guid, |_| None).is_none());
    }

    /// R33-10 (ADR 0101 Decision 6, amended 2026-10-22, ADR 0084 task
    /// 033): a `MusicIndex` row of the Releases list in "Everything" that
    /// the Library does not hold shows the quiet `NotDownloaded` icon,
    /// with no count text. This replaces R16-14 and packet 016 decision
    /// D13: the state word no longer depends on the scope, because the
    /// icon is compact enough to show at all times (ADR 0101 Decision 6).
    #[test]
    fn adr_0084_scopes_r33_10_index_row_shows_the_not_downloaded_icon() {
        let feed = recorded_rows()
            .into_iter()
            .next()
            .expect("one recorded row");
        let row = index_release_row(&feed, |_| None).expect("the feed has a GUID");
        let state = row.download_state.expect("every release row has one");
        assert_eq!(state.state, ReleaseDownloadState::NotDownloaded);
        assert_eq!(state.count_text, None);
    }

    /// Review correction of 2026-10-22 (ADR 0084 task 033): a `MusicIndex`
    /// row shows the phase of its own download job: Queued, Downloading,
    /// or the quiet `NotDownloaded` icon with no job active. Before this
    /// correction, `index_release_row` always gave `NotDownloaded`, so a
    /// queued or running download of a `MusicIndex` release never showed
    /// in its row.
    #[test]
    fn adr_0084_task_033_index_release_row_shows_its_own_job_phase() {
        let feed = recorded_rows()
            .into_iter()
            .next()
            .expect("one recorded row");
        let key = ReleaseKey::FeedGuid("liii-album".into());

        let idle = index_release_row(&feed, |_| None)
            .and_then(|row| row.download_state)
            .expect("every release row has one");
        assert_eq!(idle.state, ReleaseDownloadState::NotDownloaded);

        let queued = index_release_row(&feed, |found| {
            (*found == key).then_some(DownloadPhase::Queued)
        })
        .and_then(|row| row.download_state)
        .expect("every release row has one");
        assert_eq!(queued.state, ReleaseDownloadState::Queued);

        let downloading = index_release_row(&feed, |found| {
            (*found == key).then_some(DownloadPhase::InFlight)
        })
        .and_then(|row| row.download_state)
        .expect("every release row has one");
        assert_eq!(downloading.state, ReleaseDownloadState::Downloading);
    }

    /// Review correction of 2026-10-22 (ADR 0084 task 033):
    /// `everything_entries` gives the Releases list row of a `MusicIndex`
    /// release the phase of its own download job.
    #[test]
    fn adr_0084_task_033_everything_entries_threads_the_index_release_phase() {
        let key = ReleaseKey::FeedGuid("motive-album".into());
        let entries = everything_entries(
            Vec::new(),
            &BTreeSet::new(),
            &loaded_page(recorded_rows(), false),
            |found| (*found == key).then_some(DownloadPhase::InFlight),
            |_| false,
            false,
        );
        let motive_state = entries
            .iter()
            .find_map(|entry| match entry {
                ReleasesListEntryVm::Release(row)
                    if row.open == DestinationListRowTarget::Release(key.clone()) =>
                {
                    row.download_state.as_ref()
                }
                _ => None,
            })
            .expect("the Motive to Kill row");
        assert_eq!(motive_state.state, ReleaseDownloadState::Downloading);
    }

    /// A loaded page of `rows` that starts at the `from` text.
    fn loaded_page_from(rows: Vec<Feed>, from: &str, has_more: bool) -> IndexNameListPage<Feed> {
        let mut page = IndexNameListPage::default();
        let intent = page
            .begin_from(Some(from.to_owned()))
            .expect("the page starts");
        assert!(page.finish_load(
            IndexNameListBatch {
                rows,
                cursor: has_more.then(|| "next".to_owned()),
                has_more,
            },
            intent.generation,
        ));
        page
    }

    /// The recorded rows in the order of a reversed node list: Z to A.
    fn reversed_rows() -> Vec<Feed> {
        let mut rows = recorded_rows();
        rows.reverse();
        rows
    }

    fn reversed_library() -> Vec<LibraryReleaseEntry> {
        vec![
            library_row("Zebra", ReleaseKey::FeedGuid("zebra".into())),
            library_row("Motive to Kill", ReleaseKey::LibraryFeed(7)),
            library_row("!Bang", ReleaseKey::FeedGuid("bang".into())),
        ]
    }

    /// Musicindex ADR 0053 R-LIST-8 item 4: with the node reverse, the
    /// merge of the scope All comes Z to A, and the watermark compares the
    /// other way. A Library row below the last loaded `MusicIndex` row waits
    /// for its page, and shows once that position is loaded.
    #[test]
    fn adr_0053_r8_releases_merge_reverses_with_the_node() {
        let keys = BTreeSet::new();
        let entries = |page: &IndexNameListPage<Feed>, reversed| {
            everything_entries(
                reversed_library(),
                &keys,
                page,
                |_| None,
                |_| false,
                reversed,
            )
        };
        let partial = entries(&loaded_page(reversed_rows(), true), true);
        assert_eq!(
            labels(&partial),
            [
                "Zebra",
                "Motive to Kill",
                "Motive to Kill",
                "1 Take First Freestyle (No Edit)",
                "#LIII4PRESIDENT",
            ],
            "the row below the last loaded row waits for its page"
        );
        let ReleasesListEntryVm::Release(first_motive) = &partial[1] else {
            panic!("a release row");
        };
        assert_eq!(
            first_motive.open,
            DestinationListRowTarget::Release(ReleaseKey::LibraryFeed(7)),
            "the tie order reverses with the list"
        );

        let complete = entries(&loaded_page(reversed_rows(), false), true);
        assert_eq!(
            labels(&complete),
            [
                "Zebra",
                "Motive to Kill",
                "Motive to Kill",
                "1 Take First Freestyle (No Edit)",
                "#LIII4PRESIDENT",
                "!Bang",
            ],
            "the row shows once its position is loaded"
        );
    }

    /// Musicindex ADR 0053 R-LIST-8 item 4: with the node reverse, `from`
    /// starts at the last key that starts with it and runs down.
    #[test]
    fn adr_0053_r8_releases_from_works_in_the_reversed_direction() {
        let rows: Vec<Feed> = reversed_rows().into_iter().skip(1).collect();
        let page = loaded_page_from(rows, "1 t", false);
        let entries = everything_entries(
            reversed_library(),
            &BTreeSet::new(),
            &page,
            |_| None,
            |_| false,
            true,
        );
        assert_eq!(
            labels(&entries),
            [
                "1 Take First Freestyle (No Edit)",
                "#LIII4PRESIDENT",
                "!Bang"
            ],
            "keys above the text do not show"
        );
        assert!(from_keeps("1 take", Some("1 t"), true));
        assert!(from_keeps("#liii", Some("1 t"), true));
        assert!(!from_keeps("motive", Some("1 t"), true));
        assert!(from_keeps("motive", None, true));
    }

    /// Musicindex ADR 0053 R-LIST-8 item 4: the sort Newest in the scope All
    /// comes oldest first with the node reverse. An item with no date comes
    /// last in both directions. The watermark compares the other way.
    #[test]
    fn adr_0053_r8_newest_merge_reverses_with_the_node() {
        let dates = |items: &[(&'static str, Option<i64>)]| -> Vec<&'static str> {
            items.iter().map(|(name, _)| *name).collect()
        };
        let items = vec![
            ("library-new", Some(300)),
            ("undated", None),
            ("library-mid", Some(200)),
            ("index-old", Some(100)),
        ];
        let date = |item: &(&'static str, Option<i64>)| item.1;

        let usual =
            newest_merge_order(items.clone(), date, LastLoadedDate::Dated(100), true, false);
        assert_eq!(
            dates(&usual),
            ["library-new", "library-mid", "index-old", "undated"],
            "the usual order has no date watermark"
        );

        let partial =
            newest_merge_order(items.clone(), date, LastLoadedDate::Dated(100), true, true);
        assert_eq!(
            dates(&partial),
            ["index-old"],
            "newer rows wait for their page"
        );

        let next = newest_merge_order(items.clone(), date, LastLoadedDate::Dated(200), true, true);
        assert_eq!(dates(&next), ["index-old", "library-mid"]);

        let complete =
            newest_merge_order(items.clone(), date, LastLoadedDate::Dated(300), false, true);
        assert_eq!(
            dates(&complete),
            ["index-old", "library-mid", "library-new", "undated"],
            "a row with no date comes last"
        );

        let undated_loaded =
            newest_merge_order(items.clone(), date, LastLoadedDate::Undated, true, true);
        assert_eq!(
            undated_loaded.len(),
            4,
            "the pager reached the undated rows"
        );

        let loading = newest_merge_order(items, date, LastLoadedDate::NoRow, false, true);
        assert_eq!(loading.len(), 4, "page 1 loads: the Library rows show");
    }

    /// R16-18: a scope change clears the selection and ends selection
    /// mode. The same scope changes nothing.
    #[test]
    fn adr_0084_scopes_r16_18_scope_change_resets_selection() {
        use crate::view_models::list_selection::SelectionRow;
        let key = ReleaseKey::FeedGuid("motive-album".into());
        let row = SelectionRow::new(ReleasesRowId::Release(key.clone()), vec![key]);
        let mut selection = ListSelection::new();
        selection.toggle(&row);
        let mut mode = SelectionMode::Selecting;

        reset_selection_on_scope_change(
            ListScope::InLibrary,
            ListScope::InLibrary,
            &mut selection,
            &mut mode,
        );
        assert_eq!(selection.selected_count(), 1);
        assert!(mode.is_selecting());

        reset_selection_on_scope_change(
            ListScope::InLibrary,
            ListScope::All,
            &mut selection,
            &mut mode,
        );
        assert_eq!(selection.selected_count(), 0);
        assert_eq!(selection.focused(), None);
        assert!(!mode.is_selecting());
    }

    /// The download label of a loaded `MusicIndex` release.
    #[test]
    fn adr_0084_scopes_loaded_index_release_title() {
        let page = loaded_page(recorded_rows(), false);
        assert_eq!(
            loaded_index_release_title(&page, &IndexFeedSingles::default(), "motive-album")
                .as_deref(),
            Some("Motive to Kill")
        );
        assert_eq!(
            loaded_index_release_title(&page, &IndexFeedSingles::default(), "absent"),
            None
        );
    }

    fn ids(ids: &[&str]) -> Vec<String> {
        ids.iter().map(|id| (*id).to_owned()).collect()
    }

    /// R37-01 (ADR 0084 task 037, decision D2): two reads with the same key
    /// give one build, as the header action and the rows of one frame do.
    /// A new key builds again.
    #[test]
    fn adr_0084_task_037_r37_01_one_build_for_one_key() {
        let key = ReleasesListKey {
            scope: ListScope::All,
            sort: ListSort::Newest,
            reversed: false,
            index_reversed: false,
            page: Revision::default(),
            recent: None,
            singles: Revision::default(),
            library: Revision::default(),
            expanded: BTreeSet::new(),
        };
        let mut cache = ReleasesListCache::default();
        let header = cache.read(key.clone(), ReleasesListRows::default);
        let rows = cache.read(key.clone(), || {
            panic!("the second read of the same key must not build")
        });
        assert_eq!(cache.builds(), 1);
        assert!(Rc::ptr_eq(&header, &rows));

        let mut changed = key;
        changed.page.bump();
        let _ = cache.read(changed, ReleasesListRows::default);
        assert_eq!(cache.builds(), 2);
    }

    /// ADR 0089 Decision 5: a change of the sort gives a new key, so the
    /// cache builds the merge again. The same sort gives the same key.
    #[test]
    fn adr_0089_releases_cache_key_differs_by_sort() {
        let key = ReleasesListKey {
            scope: ListScope::All,
            sort: ListSort::Newest,
            reversed: false,
            index_reversed: false,
            page: Revision::default(),
            recent: None,
            singles: Revision::default(),
            library: Revision::default(),
            expanded: BTreeSet::new(),
        };
        let mut a_to_z = key.clone();
        a_to_z.sort = ListSort::AToZ;
        assert_ne!(key, a_to_z);
        assert_eq!(key, key.clone());

        let mut cache = ReleasesListCache::default();
        let _ = cache.read(key, ReleasesListRows::default);
        let _ = cache.read(a_to_z, ReleasesListRows::default);
        assert_eq!(cache.builds(), 2, "a new sort builds again");
    }

    /// ADR 0089 Decision 6: an entry before the `from` text of the list
    /// does not show, and an entry at or after it does.
    #[test]
    fn adr_0089_releases_from_hides_entries_before_the_letter() {
        let before = ReleaseOrderKey::release("Abba", ReleaseKey::FeedGuid("a".into()));
        let at = ReleaseOrderKey::release("Beck", ReleaseKey::FeedGuid("b".into()));
        assert!(!from_keeps(&before.sort_key, Some("b"), false));
        assert!(from_keeps(&at.sort_key, Some("b"), false));
        assert!(
            from_keeps(&before.sort_key, None, false),
            "no letter shows all"
        );
    }

    /// R37-06 (ADR 0084 task 037, Design step 8): the id comparison gives
    /// one run for one row added above, for the rows that "Load more" adds
    /// at the end, for one row removed, and for the singles of an open
    /// group. An item with the same id is in no run.
    #[test]
    fn adr_0084_task_037_r37_06_one_run_for_each_change() {
        let old = ids(&["a", "b", "c", "load-more"]);
        assert!(item_id_runs(&old, &old).is_empty());
        assert_eq!(
            item_id_runs(&old, &ids(&["group", "a", "b", "c", "load-more"])),
            [ItemIdRun {
                old: 0..0,
                new_count: 1
            }],
            "one row added above"
        );
        assert_eq!(
            item_id_runs(&old, &ids(&["a", "b", "c", "d", "e", "load-more"])),
            [ItemIdRun {
                old: 3..3,
                new_count: 2
            }],
            "Load more adds rows at the end"
        );
        assert_eq!(
            item_id_runs(&old, &ids(&["a", "c", "load-more"])),
            [ItemIdRun {
                old: 1..2,
                new_count: 0
            }],
            "one row removed"
        );
        assert_eq!(
            item_id_runs(
                &ids(&["a", "group", "b"]),
                &ids(&["a", "group", "single-1", "single-2", "b"])
            ),
            [ItemIdRun {
                old: 2..2,
                new_count: 2
            }],
            "an open group"
        );
        assert_eq!(
            item_id_runs(&old, &ids(&["a", "b", "c", "error"])),
            [ItemIdRun {
                old: 3..4,
                new_count: 1
            }],
            "a status row of another kind replaces the old one"
        );
        assert_eq!(
            item_id_runs(&ids(&["a", "b", "c"]), &ids(&["c", "a", "b"])),
            [
                ItemIdRun {
                    old: 0..0,
                    new_count: 1
                },
                ItemIdRun {
                    old: 2..3,
                    new_count: 0
                }
            ],
            "a moved row is removed and added, and the others keep their items"
        );
    }

    /// Musicindex ADR 0053 R-LIST-12: the order of local release rows reads
    /// a number as a number and ignores case. The order of [`Ord`], which
    /// the scope All uses with the node, is the order of `order_key`.
    #[test]
    fn adr_0053_r12_local_release_order_reads_numbers_and_ignores_case() {
        let key = |title: &str| {
            ReleaseOrderKey::release(
                title,
                ReleaseKey::from_index_feed_guid(format!("g-{title}")),
            )
        };
        let mut keys = [key("Track 10"), key("track 2"), key("Alpha")];
        keys.sort_by(ReleaseOrderKey::local_cmp);
        assert_eq!(
            keys.iter().map(|k| k.local.as_str()).collect::<Vec<_>>(),
            ["alpha", "track 2", "track 10"]
        );
        assert!(
            key("track 10") > key("track 2"),
            "the order key reads numbers by value"
        );
    }

    /// A node release row of `name`, with the node key of the name.
    fn node_release(name: &str) -> Feed {
        serde_json::from_value(serde_json::json!({
            "feed_guid": format!("node-{name}"), "title": name,
            "sort_name": order_key(name), "release_artist": "Node",
            "release_kind": "unknown", "episode_count": 1, "publisher_feed_guid": null
        }))
        .expect("a node row decodes")
    }

    fn order_key_library() -> Vec<LibraryReleaseEntry> {
        ["Zēmar Red", "Øystein Berge", "1point3", "$2 Holla", "abba"]
            .into_iter()
            .map(|name| library_row(name, ReleaseKey::FeedGuid(format!("lib-{name}"))))
            .collect()
    }

    fn order_key_merge(has_more: bool, node_names: &[&str], reversed: bool) -> Vec<String> {
        let page = loaded_page(
            node_names.iter().map(|n| node_release(n)).collect(),
            has_more,
        );
        everything_entries(
            order_key_library(),
            &BTreeSet::new(),
            &page,
            |_| None,
            |_| false,
            reversed,
        )
        .iter()
        .map(|entry| entry.label().to_owned())
        .collect()
    }

    /// ADR 0091 with Stophammer ADR 0090: a Library row merges by the order
    /// key of its name, as the node key of the same name, in both directions.
    #[test]
    fn adr_0091_order_key_library_rows_merge_at_the_node_positions() {
        let nodes = ["Mango", "10 Cent", "Zulu", "Aaron"];
        let expected = [
            "$2 Holla",
            "1point3",
            "10 Cent",
            "Aaron",
            "abba",
            "Mango",
            "Øystein Berge",
            "Zēmar Red",
            "Zulu",
        ];
        assert_eq!(order_key_merge(false, &nodes, false), expected);
        let mut reversed = expected;
        reversed.reverse();
        assert_eq!(order_key_merge(false, &nodes, true), reversed);
    }

    /// ADR 0091: the watermark holds a Library row until its node neighbour
    /// loaded, in both directions.
    #[test]
    fn adr_0091_order_key_watermark_holds_a_library_row_until_the_node_loads() {
        assert_eq!(
            order_key_merge(true, &["10 Cent", "Mango"], false),
            ["$2 Holla", "1point3", "10 Cent", "abba", "Mango"]
        );
        assert_eq!(
            order_key_merge(true, &["Zulu", "Mango"], true),
            ["Zulu", "Zēmar Red", "Øystein Berge", "Mango"]
        );
    }

    /// ADR 0091: a letter jump keeps the Library rows that the node `from`
    /// keeps, by the order key of the name.
    #[test]
    fn adr_0091_order_key_letter_jump_lines_up_with_the_node() {
        use crate::view_models::letter_bar::{name_at_or_after, LetterKey};
        assert!(name_at_or_after("Øystein Berge", Some("o"), false));
        assert!(!name_at_or_after("abba", Some("o"), false));
        assert!(!name_at_or_after("$2 Holla", Some("a"), false));
        assert!(name_at_or_after("Zēmar Red", Some("z"), false));
        assert_eq!(LetterKey::of_name("Zēmar Red"), LetterKey::Letter('Z'));
        assert_eq!(LetterKey::of_name("Øystein"), LetterKey::Letter('O'));
        assert_eq!(LetterKey::of_name("1point3"), LetterKey::Other);
    }

    fn rows_with_status(ids: &[&str], status: Option<IndexListStatusRowVm>) -> ReleasesListRows {
        let selection_rows = ids
            .iter()
            .map(|id| {
                let key = ReleaseKey::FeedGuid((*id).to_owned());
                SelectionRow::new(ReleasesRowId::Release(key.clone()), vec![key])
            })
            .collect();
        ReleasesListRows::from_parts(Vec::new(), selection_rows, status, |_| None)
    }

    fn load_more_status(available: bool) -> IndexListStatusRowVm {
        IndexListStatusRowVm::LoadMore(
            crate::view_models::index_name_list::IndexListActionDisplay {
                id: "load-more".to_owned(),
                label: "Load more",
                a11y_label: "Load more".to_owned(),
                available,
            },
        )
    }

    fn release_id(id: &str) -> ReleasesRowId {
        ReleasesRowId::Release(ReleaseKey::FeedGuid(id.to_owned()))
    }

    /// ADR 0101 task 015: the focus goes to the first row that the list did
    /// not show before the press, also when the new row is not the last.
    #[test]
    fn adr_0101_load_more_focus_takes_the_first_new_row() {
        let press =
            LoadMoreFocus::begin(&rows_with_status(&["a", "c"], Some(load_more_status(true))));
        let after = rows_with_status(&["a", "b", "c", "d"], Some(load_more_status(true)));
        assert_eq!(
            press.resolve(&after),
            LoadMoreFocusStep::Focus(Some(release_id("b")))
        );
    }

    /// ADR 0101 task 015: the focus waits while the page loads, and it
    /// goes to the list with no row when no new row comes.
    #[test]
    fn adr_0101_load_more_focus_waits_while_the_page_loads() {
        let press = LoadMoreFocus::begin(&rows_with_status(&["a"], Some(load_more_status(true))));
        let loading = rows_with_status(&["a"], Some(load_more_status(false)));
        assert_eq!(press.resolve(&loading), LoadMoreFocusStep::Wait);
        let done = rows_with_status(&["a"], Some(load_more_status(true)));
        assert_eq!(press.resolve(&done), LoadMoreFocusStep::Focus(None));
    }
}
