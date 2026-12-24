//! The `MusicIndex` name list pages of the Releases and Artists lists
//! (ADR 0084 Decision 8, packet 016; ADR 0089 Decision 5).
//!
//! The scope "All" adds the `MusicIndex` items of the name lists of
//! Stophammer ADR 0070, in one name order. The scope control is in
//! `list_page`. This module gives the sort key, the page state of one name
//! list, the watermark and the status row. It has no renderer type.

#![warn(clippy::pedantic)]

use crate::localization::{label, message};
use crate::view_models::recent_feeds::{RecentFeedsPageState, RecentFeedsPageVm};
use crate::view_models::releases_everything::Revision;

/// The identity key of a name (Stophammer ADR 0070 §1, ADR 0084 Decision 7).
/// The crate `musicindex-search` owns it as `sort_key`. A list that merges
/// Library rows with node rows compares by `order_key` of the same module
/// (Stophammer ADR 0090), never by this key.
pub(crate) use musicindex_search::name_order::sort_key as name_sort_key;

/// The watermark of packet 016 decision D7. While `MusicIndex` has more
/// pages, a row shows only when its order position is at or before the
/// last loaded `MusicIndex` row. Thus a row never moves after it shows.
/// When `MusicIndex` has no more pages, each row shows.
///
/// With `reversed`, the node lists the rows in the other direction
/// (musicindex ADR 0053 R-LIST-8 item 4), so the watermark compares the
/// other way: a row shows at or after the last loaded row.
#[must_use]
pub(crate) fn watermark_shows<K: Ord>(
    key: &K,
    last_loaded: Option<&K>,
    has_more: bool,
    reversed: bool,
) -> bool {
    !has_more || last_loaded.is_some_and(|last| if reversed { key >= last } else { key <= last })
}

/// Whether the sort key `sort_key` shows at the start `from` of a name
/// list. `None` shows every key. In the usual order a key shows when it is
/// at or after `from`. With `reversed`, the node starts at the last key
/// that starts with `from` and runs down (musicindex ADR 0053 R-LIST-8
/// item 4), so a key shows when it starts with `from` or is below it.
#[must_use]
pub(crate) fn from_keeps(sort_key: &str, from: Option<&str>, reversed: bool) -> bool {
    match from {
        None => true,
        Some(from) if reversed => sort_key.starts_with(from) || sort_key < from,
        Some(from) => sort_key >= from,
    }
}

/// One page of `MusicIndex` name list rows and its cursor.
#[derive(Clone, Debug)]
pub(crate) struct IndexNameListBatch<Row> {
    /// The rows of this page, in sort key order.
    pub(crate) rows: Vec<Row>,
    /// The cursor of the next page, when there is one.
    pub(crate) cursor: Option<String>,
    /// Whether `MusicIndex` has more pages.
    pub(crate) has_more: bool,
}

/// The request that [`IndexNameListPage::begin_load`] asks for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct IndexNameListLoadIntent {
    /// The cursor to send. `None` asks for page 1.
    pub(crate) cursor: Option<String>,
    /// The request generation. A result of an older generation changes
    /// nothing (packet 016 decision D10).
    pub(crate) generation: u64,
    /// The `from` text of the request, or `None` for the start of the list
    /// (ADR 0089 Decision 6, the letter bar).
    pub(crate) from: Option<String>,
}

/// The load state of one name list.
#[derive(Clone, Debug, Eq, PartialEq)]
enum IndexNameListLoadState {
    /// No request was sent.
    NotStarted,
    /// A request is in flight. `append` is false for page 1.
    Loading { append: bool },
    /// The last request gave its page.
    Loaded,
    /// The last request failed. `append` is false for page 1. `request`
    /// names the failed request when it is not the name list request, for
    /// example a feed request of the page (ADR 0084 packet 026).
    Failed {
        append: bool,
        detail: String,
        request: Option<String>,
    },
}

/// The loaded pages of one `MusicIndex` name list (ADR 0084 packet 016).
/// The pages stay until the app stops. No page expires. "Try again" after
/// an error on page 1 is the only new load of page 1 (decision D9).
#[derive(Clone, Debug)]
pub(crate) struct IndexNameListPage<Row> {
    rows: Vec<Row>,
    cursor: Option<String>,
    has_more: bool,
    state: IndexNameListLoadState,
    generation: u64,
    /// The `from` text of the list (ADR 0089 Decision 6). `None` starts the
    /// list at its first row.
    from: Option<String>,
    /// The rows of a page whose name list request had an answer while
    /// another request of the page failed (ADR 0084 packet 026 decision
    /// D10). They show only after "Try again" gets each answer.
    pending: Option<IndexNameListBatch<Row>>,
    /// Each change of the page gives a new revision (ADR 0084 task 037).
    revision: Revision,
    /// `true` after [`IndexNameListPage::begin_reload`]: the next answer of
    /// page 1 replaces the loaded rows, and the old rows stay on view until
    /// then (ADR 0089 packet 011).
    replace_on_finish: bool,
}

impl<Row> Default for IndexNameListPage<Row> {
    fn default() -> Self {
        Self {
            rows: Vec::new(),
            cursor: None,
            has_more: false,
            state: IndexNameListLoadState::NotStarted,
            generation: 0,
            from: None,
            pending: None,
            revision: Revision::default(),
            replace_on_finish: false,
        }
    }
}

impl<Row> IndexNameListPage<Row> {
    /// The revision of the page (ADR 0084 task 037, Design step 2). Each
    /// method that changes the page gives it a new revision.
    #[must_use]
    pub(crate) const fn revision(&self) -> Revision {
        self.revision
    }

    /// The loaded rows, in sort key order.
    #[must_use]
    pub(crate) fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Whether `MusicIndex` has more pages.
    #[must_use]
    pub(crate) const fn has_more(&self) -> bool {
        self.has_more
    }

    /// Whether the list has its last page: the last request gave its page
    /// and the node has no more pages. A list that failed, or still loads,
    /// is not complete.
    #[must_use]
    pub(crate) const fn is_complete(&self) -> bool {
        matches!(self.state, IndexNameListLoadState::Loaded) && !self.has_more
    }

    /// The `from` text of the list, or `None` for the start of the list.
    #[must_use]
    pub(crate) fn from(&self) -> Option<&str> {
        self.from.as_deref()
    }

    /// Starts the list again at `from` (ADR 0089 Decision 6, the letter
    /// bar). The loaded rows go, and page 1 loads from `from`. `None`
    /// starts the list at its first row. The result is the request of page 1.
    #[must_use]
    pub(crate) fn begin_from(&mut self, from: Option<String>) -> Option<IndexNameListLoadIntent> {
        self.from = from;
        self.begin_load(false)
    }

    /// Whether no request was sent.
    #[must_use]
    pub(crate) const fn is_not_started(&self) -> bool {
        matches!(self.state, IndexNameListLoadState::NotStarted)
    }

    /// Whether the request of page 1 is in flight. The list then shows no
    /// item row (decision D8).
    #[must_use]
    #[cfg(test)]
    pub(crate) const fn first_page_in_flight(&self) -> bool {
        matches!(
            self.state,
            IndexNameListLoadState::Loading { append: false }
        )
    }

    /// Begins a load of page 1 (`append` false) or of the next page
    /// (`append` true). A load of page 1 removes the loaded rows and adds 1
    /// to the generation. An append gives `None` while a request is in
    /// flight, or when `MusicIndex` has no more pages.
    #[must_use]
    pub(crate) fn begin_load(&mut self, append: bool) -> Option<IndexNameListLoadIntent> {
        if append {
            if matches!(self.state, IndexNameListLoadState::Loading { .. }) || !self.has_more {
                return None;
            }
            self.pending = None;
            self.state = IndexNameListLoadState::Loading { append: true };
            self.revision.bump();
            return Some(IndexNameListLoadIntent {
                cursor: self.cursor.clone(),
                generation: self.generation,
                from: self.from.clone(),
            });
        }
        self.generation += 1;
        self.pending = None;
        self.replace_on_finish = false;
        self.rows.clear();
        self.cursor = None;
        self.has_more = false;
        self.state = IndexNameListLoadState::Loading { append: false };
        self.revision.bump();
        Some(IndexNameListLoadIntent {
            cursor: None,
            generation: self.generation,
            from: self.from.clone(),
        })
    }

    /// Begins a new read of page 1 that keeps the loaded rows on view until
    /// the answer comes (ADR 0089 packet 011). The answer replaces the rows.
    /// The result is the request of page 1, from the `from` text of the list.
    #[must_use]
    pub(crate) fn begin_reload(&mut self) -> IndexNameListLoadIntent {
        self.generation += 1;
        self.pending = None;
        self.cursor = None;
        self.has_more = false;
        self.replace_on_finish = true;
        self.state = IndexNameListLoadState::Loading { append: false };
        self.revision.bump();
        IndexNameListLoadIntent {
            cursor: None,
            generation: self.generation,
            from: self.from.clone(),
        }
    }

    /// Begins the "Try again" of a page whose rows wait (ADR 0084 packet 026
    /// decision D10). Gives the waiting rows and the generation, and starts the load state again. The caller sends only the failed
    /// requests of the page. Gives `None` when no rows wait.
    #[must_use]
    pub(crate) fn begin_pending_retry(&mut self) -> Option<(IndexNameListBatch<Row>, u64)> {
        let IndexNameListLoadState::Failed { append, .. } = self.state else {
            return None;
        };
        let pending = self.pending.take()?;
        self.state = IndexNameListLoadState::Loading { append };
        self.revision.bump();
        Some((pending, self.generation))
    }

    /// Begins the load that "Try again" asks for: page 1 after an error on
    /// page 1, or the same next page after an error on a later page. Gives
    /// `None` when the last request did not fail.
    #[must_use]
    pub(crate) fn begin_retry(&mut self) -> Option<IndexNameListLoadIntent> {
        let IndexNameListLoadState::Failed { append, .. } = self.state else {
            return None;
        };
        self.begin_load(append)
    }

    /// True when `generation` is the generation of the request in flight.
    #[must_use]
    pub(crate) const fn is_current(&self, generation: u64) -> bool {
        generation == self.generation
    }

    /// Adds the rows of `batch`. Gives `false` and changes nothing when
    /// `generation` is old.
    pub(crate) fn finish_load(&mut self, batch: IndexNameListBatch<Row>, generation: u64) -> bool {
        if generation != self.generation {
            return false;
        }
        if std::mem::take(&mut self.replace_on_finish) {
            self.rows.clear();
        }
        self.rows.extend(batch.rows);
        self.cursor = batch.cursor;
        self.has_more = batch.has_more;
        self.state = IndexNameListLoadState::Loaded;
        self.revision.bump();
        true
    }

    /// Records a failed request. The loaded rows stay. Gives `false` and
    /// changes nothing when `generation` is old.
    pub(crate) fn fail_load(&mut self, detail: impl Into<String>, generation: u64) -> bool {
        if generation != self.generation {
            return false;
        }
        let append = matches!(self.state, IndexNameListLoadState::Loading { append: true });
        self.state = IndexNameListLoadState::Failed {
            append,
            detail: detail.into(),
            request: None,
        };
        self.revision.bump();
        true
    }

    /// Records a page whose name list request had an answer while another
    /// request of the page failed (ADR 0084 packet 026 decision D10). The
    /// rows of `batch` wait, and the error row names `request`. Gives
    /// `false` and changes nothing when `generation` is old.
    pub(crate) fn fail_pending(
        &mut self,
        batch: IndexNameListBatch<Row>,
        request: String,
        detail: impl Into<String>,
        generation: u64,
    ) -> bool {
        if generation != self.generation {
            return false;
        }
        let append = matches!(self.state, IndexNameListLoadState::Loading { append: true });
        self.state = IndexNameListLoadState::Failed {
            append,
            detail: detail.into(),
            request: Some(request),
        };
        self.pending = Some(batch);
        self.revision.bump();
        true
    }

    /// The status row at the end of the list, when it has one (decision
    /// D8): the loading row of page 1, the error row with "Try again", or
    /// "Load more".
    #[must_use]
    pub(crate) fn status_row(&self, list: IndexNameList) -> Option<IndexListStatusRowVm> {
        match &self.state {
            IndexNameListLoadState::NotStarted => None,
            IndexNameListLoadState::Loading { append: false } => {
                Some(IndexListStatusRowVm::Loading {
                    element_id: list.element_id("loading"),
                    label: list.loading_label(),
                })
            }
            IndexNameListLoadState::Loading { append: true } => Some(list.load_more_row(false)),
            IndexNameListLoadState::Loaded => self.has_more.then(|| list.load_more_row(true)),
            IndexNameListLoadState::Failed {
                append,
                detail,
                request,
            } => Some(IndexListStatusRowVm::Failed {
                element_id: list.element_id("error"),
                first_page: !*append,
                message: list.failure_message(*append),
                detail: index_request_error(request.as_deref().unwrap_or(list.request()), detail),
                retry: IndexListActionDisplay {
                    id: list.element_id("retry"),
                    label: label("library-index-retry"),
                    a11y_label: list.retry_a11y_label(),
                    available: true,
                },
            }),
        }
    }
}

/// The `MusicIndex` name list of a destination list.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum IndexNameList {
    /// `GET /v1/feeds/by-name`, for the Releases list.
    Releases,
    /// `GET /v1/artist-names`, for the Artists list.
    Artists,
    /// `GET /v1/feeds/recent`, for the Releases list in the sort Newest
    /// (ADR 0089 Decision 5).
    RecentReleases,
    /// `GET /v1/feeds/recent` or `GET /v1/feeds/by-name` with
    /// `medium=musicL`, for the Public playlists list (ADR 0089 Decision 1,
    /// packet 009).
    PublicPlaylists,
    /// `GET /v1/live-items` with `view=now`, for the Live list (ADR 0089
    /// Decision 1, packet 011).
    Live,
}

impl IndexNameList {
    const fn noun(self) -> &'static str {
        match self {
            Self::Releases | Self::RecentReleases => "releases",
            Self::Artists => "artists",
            Self::PublicPlaylists => "playlists",
            Self::Live => "live items",
        }
    }

    /// The request that the error report names.
    const fn request(self) -> &'static str {
        match self {
            Self::Releases => "GET /v1/feeds/by-name",
            Self::RecentReleases => "GET /v1/feeds/recent",
            Self::Artists => "GET /v1/artist-names",
            Self::PublicPlaylists => {
                "GET /v1/feeds/recent or GET /v1/feeds/by-name with medium=musicL"
            }
            Self::Live => "GET /v1/live-items",
        }
    }

    fn element_id(self, part: &str) -> String {
        match self {
            Self::RecentReleases => format!("music-index-recent-{part}"),
            Self::PublicPlaylists => format!("music-public-playlists-{part}"),
            Self::Live => format!("music-live-{part}"),
            Self::Releases | Self::Artists => format!("music-index-{}-{part}", self.noun()),
        }
    }

    fn loading_label(self) -> &'static str {
        match self {
            Self::Releases => label("library-index-loading-releases"),
            Self::RecentReleases => label("library-index-loading-recent"),
            Self::Artists => label("library-index-loading-artists"),
            Self::PublicPlaylists => label("library-index-loading-playlists"),
            Self::Live => label("library-index-loading-live"),
        }
    }

    fn failure_message(self, append: bool) -> String {
        if append {
            match self {
                Self::Releases | Self::RecentReleases => {
                    label("library-index-append-failed-releases")
                }
                Self::Artists => label("library-index-append-failed-artists"),
                Self::PublicPlaylists => label("library-index-append-failed-playlists"),
                Self::Live => label("library-index-append-failed-live-items"),
            }
        } else {
            match self {
                Self::Releases | Self::RecentReleases => {
                    label("library-index-first-page-failed-releases")
                }
                Self::Artists => label("library-index-first-page-failed-artists"),
                Self::PublicPlaylists => label("library-index-first-page-failed-playlists"),
                Self::Live => label("library-index-first-page-failed-live-items"),
            }
        }
        .to_owned()
    }

    fn retry_a11y_label(self) -> String {
        match self {
            Self::Releases | Self::RecentReleases => {
                label("library-index-retry-accessible-releases")
            }
            Self::Artists => label("library-index-retry-accessible-artists"),
            Self::PublicPlaylists => label("library-index-retry-accessible-playlists"),
            Self::Live => label("library-index-retry-accessible-live-items"),
        }
        .to_owned()
    }

    fn load_more_row(self, available: bool) -> IndexListStatusRowVm {
        IndexListStatusRowVm::LoadMore(IndexListActionDisplay {
            id: self.element_id("load-more"),
            label: label("library-index-load-more"),
            a11y_label: match self {
                Self::Releases | Self::RecentReleases => {
                    label("library-index-load-more-accessible-releases")
                }
                Self::Artists => label("library-index-load-more-accessible-artists"),
                Self::PublicPlaylists => label("library-index-load-more-accessible-playlists"),
                Self::Live => label("library-index-load-more-accessible-live-items"),
            }
            .to_owned(),
            available,
        })
    }
}

pub(crate) fn index_request_error(request: &str, detail: &str) -> String {
    message(
        "library-index-request-error",
        &[("request", request.into()), ("error", detail.into())],
    )
}

/// The status row of the Releases list in the sort Newest (ADR 0089
/// Decision 5). It reads the recent pager: the loading row of page 1, the
/// error row of page 1, or "Load more" when the Index has more pages.
#[must_use]
pub(crate) fn recent_releases_status_row(page: &RecentFeedsPageVm) -> Option<IndexListStatusRowVm> {
    let list = IndexNameList::RecentReleases;
    match page.state() {
        RecentFeedsPageState::Loading => page.is_loading().then(|| IndexListStatusRowVm::Loading {
            element_id: list.element_id("loading"),
            label: list.loading_label(),
        }),
        RecentFeedsPageState::Error {
            message: summary,
            detail,
        } => Some(IndexListStatusRowVm::Failed {
            element_id: list.element_id("error"),
            first_page: true,
            message: list.failure_message(false),
            detail: message(
                "library-index-recent-error-detail",
                &[
                    ("summary", summary.as_str().into()),
                    ("request", list.request().into()),
                    ("error", detail.as_str().into()),
                ],
            ),
            retry: IndexListActionDisplay {
                id: list.element_id("retry"),
                label: label("library-index-retry"),
                a11y_label: list.retry_a11y_label(),
                available: true,
            },
        }),
        RecentFeedsPageState::Loaded(_) => {
            if page.is_loading() {
                Some(list.load_more_row(false))
            } else if let Some(detail) = page.older_pages_failure() {
                // ADR 0086 Decision 5: a failed extra page keeps the loaded
                // rows and names the failure. "Try again" asks for it again.
                Some(IndexListStatusRowVm::Failed {
                    element_id: list.element_id("error"),
                    first_page: false,
                    message: list.failure_message(true),
                    detail: index_request_error(list.request(), detail),
                    retry: IndexListActionDisplay {
                        id: list.element_id("retry"),
                        label: label("library-index-retry"),
                        a11y_label: list.retry_a11y_label(),
                        available: true,
                    },
                })
            } else {
                page.has_more().then(|| list.load_more_row(true))
            }
        }
    }
}

/// One action of a status row, with its typed availability.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct IndexListActionDisplay {
    /// Stable element id.
    pub(crate) id: String,
    /// The visible label.
    pub(crate) label: &'static str,
    /// The accessibility label.
    pub(crate) a11y_label: String,
    /// Whether the action can run now.
    pub(crate) available: bool,
}

/// The status row at the end of a list in the scope "Everything" (packet
/// 016 decision D8).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum IndexListStatusRowVm {
    /// The request of page 1 is in flight.
    Loading {
        element_id: String,
        label: &'static str,
    },
    /// A request failed. `retry` sends it again. `first_page` is true for
    /// a failure of page 1.
    Failed {
        element_id: String,
        first_page: bool,
        message: String,
        detail: String,
        retry: IndexListActionDisplay,
    },
    /// `MusicIndex` has more pages. While a request for the next page is in
    /// flight, the action is not available.
    LoadMore(IndexListActionDisplay),
}

impl IndexListStatusRowVm {
    /// Whether the row shows before the item rows. The loading row and the
    /// error row of page 1 show first, so a long Library list does not
    /// hide them. The other rows show after the last item row.
    #[must_use]
    pub(crate) const fn at_list_start(&self) -> bool {
        match self {
            Self::Loading { .. } => true,
            Self::Failed { first_page, .. } => *first_page,
            Self::LoadMore(_) => false,
        }
    }

    /// The stable element id of the row. "Load more" uses the id of its
    /// button. A virtual list keys the item of the row by this id (ADR
    /// 0084 task 037, Design step 8).
    #[must_use]
    pub(crate) fn element_id(&self) -> &str {
        match self {
            Self::Loading { element_id, .. } | Self::Failed { element_id, .. } => element_id,
            Self::LoadMore(action) => &action.id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn batch(rows: &[&str], cursor: Option<&str>, has_more: bool) -> IndexNameListBatch<String> {
        IndexNameListBatch {
            rows: rows.iter().map(|row| (*row).to_owned()).collect(),
            cursor: cursor.map(str::to_owned),
            has_more,
        }
    }

    /// R16-06: the sort key of Stophammer ADR 0070 §1.
    #[test]
    fn adr_0084_scopes_r16_06_name_sort_key() {
        assert_eq!(name_sort_key("$2 Holla"), "$2 holla");
        assert_eq!(name_sort_key("  The   Ohm "), "the ohm");
        assert_eq!(name_sort_key("The Ohm!"), "the ohm!");
        assert_eq!(name_sort_key("ÉCLAIR\tNoir"), "éclair noir");
    }

    /// R16-07: an append keeps the rows, and `has_more` and the cursor
    /// follow the batch.
    #[test]
    fn adr_0084_scopes_r16_07_append_keeps_rows() {
        let mut page = IndexNameListPage::<String>::default();
        assert!(page.is_not_started());
        let first = page.begin_load(false).unwrap();
        assert_eq!(first.cursor, None);
        assert!(page.first_page_in_flight());
        assert!(page.finish_load(batch(&["a", "b"], Some("c1"), true), first.generation));
        assert!(page.has_more());

        let next = page.begin_load(true).unwrap();
        assert_eq!(next.cursor.as_deref(), Some("c1"));
        assert!(page.begin_load(true).is_none(), "one append at a time");
        assert!(page.finish_load(batch(&["c"], None, false), next.generation));
        assert_eq!(page.rows(), ["a", "b", "c"]);
        assert!(!page.has_more());
        assert!(page.begin_load(true).is_none(), "no more pages");
    }

    /// R16-07: a finish and a failure of an older generation change
    /// nothing.
    #[test]
    fn adr_0084_scopes_r16_07_old_generation_changes_nothing() {
        let mut page = IndexNameListPage::<String>::default();
        let old = page.begin_load(false).unwrap();
        let new = page.begin_load(false).unwrap();
        assert!(new.generation > old.generation);

        assert!(!page.finish_load(batch(&["stale"], Some("x"), true), old.generation));
        assert!(!page.fail_load("stale", old.generation));
        assert!(page.rows().is_empty());
        assert!(page.first_page_in_flight());

        assert!(page.finish_load(batch(&["fresh"], None, false), new.generation));
        assert_eq!(page.rows(), ["fresh"]);
    }

    /// R16-12 and decision D8: the status rows of each load state.
    #[test]
    fn adr_0084_scopes_r16_12_status_rows() {
        let list = IndexNameList::Artists;
        let mut page = IndexNameListPage::<String>::default();
        assert_eq!(page.status_row(list), None);

        let first = page.begin_load(false).unwrap();
        assert_eq!(
            page.status_row(list),
            Some(IndexListStatusRowVm::Loading {
                element_id: "music-index-artists-loading".to_owned(),
                label: "Loading MusicIndex artists",
            })
        );

        assert!(page.fail_load("connection refused", first.generation));
        let status = page.status_row(list);
        assert!(status
            .as_ref()
            .is_some_and(IndexListStatusRowVm::at_list_start));
        let Some(IndexListStatusRowVm::Failed {
            message,
            detail,
            retry,
            ..
        }) = status
        else {
            panic!("a failure on page 1 gives the error row");
        };
        assert_eq!(
            message,
            "MusicIndex did not answer the artist list request. The list shows Library artists only."
        );
        assert_eq!(detail, "GET /v1/artist-names: connection refused");
        assert_eq!(retry.label, "Try again");
        assert!(retry.available);

        let again = page.begin_retry().unwrap();
        assert_eq!(again.cursor, None, "the retry of page 1 asks for page 1");
        assert!(page.finish_load(batch(&["a"], Some("c1"), true), again.generation));
        assert_eq!(
            page.status_row(list),
            Some(IndexListStatusRowVm::LoadMore(IndexListActionDisplay {
                id: "music-index-artists-load-more".to_owned(),
                label: "Load more",
                a11y_label: "Load more MusicIndex artists".to_owned(),
                available: true,
            }))
        );

        let next = page.begin_load(true).unwrap();
        assert!(matches!(
            page.status_row(list),
            Some(IndexListStatusRowVm::LoadMore(IndexListActionDisplay {
                available: false,
                ..
            }))
        ));
        assert!(page.fail_load("timeout", next.generation));
        assert_eq!(page.rows(), ["a"], "the loaded rows stay");
        let status = page.status_row(list);
        assert!(!status
            .as_ref()
            .is_some_and(IndexListStatusRowVm::at_list_start));
        let Some(IndexListStatusRowVm::Failed { message, .. }) = status else {
            panic!("the error row replaces Load more");
        };
        assert!(message.contains("more artists"));
        let retry = page.begin_retry().unwrap();
        assert_eq!(
            retry.cursor.as_deref(),
            Some("c1"),
            "the retry asks for the same page"
        );
    }

    /// R16-09 and decision D7: the watermark.
    #[test]
    fn adr_0084_scopes_r16_09_watermark() {
        assert!(watermark_shows(&"b", Some(&"c"), true, false));
        assert!(watermark_shows(&"c", Some(&"c"), true, false));
        assert!(!watermark_shows(&"d", Some(&"c"), true, false));
        assert!(!watermark_shows(&"a", None, true, false));
        assert!(watermark_shows(&"z", Some(&"c"), false, false));
        assert!(watermark_shows(&"z", None, false, false));
    }

    /// R16-12 for the Releases list: the texts of the loading row, the
    /// error row and "Load more" name the release list.
    #[test]
    fn adr_0084_scopes_r16_12_release_status_rows() {
        let list = IndexNameList::Releases;
        let mut page = IndexNameListPage::<String>::default();
        let first = page.begin_load(false).unwrap();
        assert!(matches!(
            page.status_row(list),
            Some(IndexListStatusRowVm::Loading {
                label: "Loading MusicIndex releases",
                ..
            })
        ));
        assert!(page.fail_load("connection refused", first.generation));
        let Some(IndexListStatusRowVm::Failed {
            message, detail, ..
        }) = page.status_row(list)
        else {
            panic!("a failure on page 1 gives the error row");
        };
        assert_eq!(
            message,
            "MusicIndex did not answer the release list request. The list shows Library releases only."
        );
        assert_eq!(detail, "GET /v1/feeds/by-name: connection refused");
        let again = page.begin_retry().unwrap();
        assert!(page.finish_load(batch(&["a"], Some("c1"), true), again.generation));
        let Some(IndexListStatusRowVm::LoadMore(load_more)) = page.status_row(list) else {
            panic!("more pages give Load more");
        };
        assert_eq!(load_more.a11y_label, "Load more MusicIndex releases");
    }

    /// ADR 0089 Decision 6: a letter starts the list at its `from` text.
    /// The loaded rows go, page 1 carries the text, and a load of the same
    /// list keeps it.
    #[test]
    fn adr_0089_letter_from_restarts_the_list_at_the_letter() {
        let mut page: IndexNameListPage<u8> = IndexNameListPage::default();
        let intent = page
            .begin_from(Some("b".to_owned()))
            .expect("page 1 is requested");
        assert_eq!(intent.cursor, None);
        assert_eq!(intent.from.as_deref(), Some("b"));
        assert_eq!(page.from(), Some("b"));
        assert!(page.finish_load(
            IndexNameListBatch {
                rows: vec![1, 2],
                cursor: None,
                has_more: false,
            },
            intent.generation,
        ));

        let intent = page.begin_from(None).expect("page 1 is requested");
        assert_eq!(intent.from, None, "hash starts the list at its first row");
        assert!(page.rows().is_empty(), "the loaded rows go");

        let again = page.begin_load(false).expect("page 1 is requested");
        assert_eq!(again.from, None, "a plain load keeps the text of the list");
    }

    /// ADR 0089 packet 011: a reload of the Live list keeps the loaded rows
    /// until its answer comes, and the answer replaces them. An old answer
    /// changes nothing.
    #[test]
    fn adr_0089_live_reload_keeps_rows_until_the_answer() {
        let mut page: IndexNameListPage<u8> = IndexNameListPage::default();
        let first = page.begin_load(false).expect("page 1 is requested");
        assert!(page.finish_load(
            IndexNameListBatch {
                rows: vec![1, 2],
                cursor: None,
                has_more: false,
            },
            first.generation,
        ));

        let reload = page.begin_reload();
        assert_eq!(page.rows(), [1, 2], "the old rows stay on view");
        assert!(!page.finish_load(
            IndexNameListBatch {
                rows: vec![9],
                cursor: None,
                has_more: false,
            },
            first.generation,
        ));
        assert!(page.finish_load(
            IndexNameListBatch {
                rows: vec![7],
                cursor: None,
                has_more: false,
            },
            reload.generation,
        ));
        assert_eq!(page.rows(), [7], "the answer replaces the old rows");
    }

    /// ADR 0089 packet 011: the Live list shows its loading row, its error
    /// row with "Try again", and no "Load more" when the Index has no more.
    #[test]
    fn adr_0089_live_status_rows_have_their_labels() {
        let mut page: IndexNameListPage<u8> = IndexNameListPage::default();
        let intent = page.begin_load(false).expect("page 1 is requested");
        let loading = page.status_row(IndexNameList::Live).expect("loading row");
        assert!(matches!(
            loading,
            IndexListStatusRowVm::Loading {
                label: "Loading live items",
                ..
            }
        ));
        assert!(page.fail_load("timeout", intent.generation));
        let failed = page.status_row(IndexNameList::Live).expect("error row");
        let IndexListStatusRowVm::Failed { detail, retry, .. } = failed else {
            panic!("a failed page 1 gives the error row");
        };
        assert!(detail.starts_with("GET /v1/live-items"));
        assert_eq!(retry.label, "Try again");
        assert!(page.begin_retry().is_some());
    }

    /// musicindex ADR 0053 R-LIST-8 item 4 and ADR 0043 R-LIST-7 item 9: a
    /// change of the reversed state starts the Index list at its first
    /// page. The cursor of the old order is dropped, and an answer of the
    /// old request changes nothing.
    #[test]
    fn adr_0053_r8_a_reversal_restarts_the_list_at_its_first_page() {
        let mut page: IndexNameListPage<String> = IndexNameListPage::default();
        let first = page.begin_load(false).expect("page 1");
        assert!(page.finish_load(batch(&["a", "b"], Some("c1"), true), first.generation));
        let restart = page
            .begin_from(page.from().map(str::to_owned))
            .expect("the reversed restart");
        assert_eq!(
            restart.cursor, None,
            "a reversed cursor is not sent with the new order"
        );
        assert!(restart.generation > first.generation);
        assert!(page.rows().is_empty());
        assert!(
            !page.finish_load(batch(&["z"], None, false), first.generation),
            "an answer of the old order changes nothing"
        );
        assert!(page.finish_load(batch(&["z", "y"], None, false), restart.generation));
        assert_eq!(page.rows(), ["z", "y"]);
    }
}
