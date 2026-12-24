//! Search-results tab and origin models.

#![warn(clippy::pedantic)]

use crate::localization;
/// Stable numeric identity for one search-result row.
pub(crate) type SearchResultItemId = u64;

/// One tab of the search results (ADR 0089 Decision 4). `All` shows each
/// group in the order of [`Self::GROUPS`], with a heading for each group.
/// The other tabs select one group of the run. A tab does not change the
/// query. The tabs come in the order of [`Self::ALL`].
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum SearchResultsTab {
    /// Each group of the run, with a heading for each group that has rows.
    #[default]
    All,
    /// Release result rows. ADR 0084 Decision 5: the curator sees
    /// "Release" in place of "Feed".
    Releases,
    /// Track result rows.
    Tracks,
    /// Artist feeds and name rows (ADR 0126 Decision 4).
    Artists,
    /// Feeds with an agreed role other than artist (ADR 0126 Decision 4).
    Backstage,
}

impl SearchResultsTab {
    /// Each tab, in the visible order.
    pub(crate) const ALL: [Self; 5] = [
        Self::All,
        Self::Releases,
        Self::Tracks,
        Self::Artists,
        Self::Backstage,
    ];

    /// Each group that one tab selects, in the order that the tab All shows
    /// them.
    pub(crate) const GROUPS: [Self; 4] =
        [Self::Releases, Self::Tracks, Self::Artists, Self::Backstage];

    /// Returns the visible label for this tab.
    #[must_use]
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::All => localization::label("library-list-scope-all"),
            Self::Releases => localization::label("search-tab-releases"),
            Self::Tracks => localization::label("search-tab-tracks"),
            Self::Artists => localization::label("search-tab-artists"),
            Self::Backstage => localization::label("search-tab-backstage"),
        }
    }
}

/// The source that found a search row. The row of a Library item and the
/// row of an Index item of one key merge into one row (packet 010).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SearchResultOrigin {
    /// Row came from the local library.
    Library,
    /// Row came from the remote index.
    Index,
}

/// The count of one tab, from the rows of one run (ADR 0089 Decision 4).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SearchTabCount {
    /// The tab that the count belongs to.
    pub(crate) tab: SearchResultsTab,
    /// The rows that the tab holds now.
    pub(crate) count: usize,
    /// The rows are not all the rows of the query, so the count is a floor.
    pub(crate) has_more: bool,
}

impl SearchTabCount {
    /// The label of the tab with its count.
    #[must_use]
    pub(crate) fn segment_label(&self) -> String {
        let completeness = if self.has_more { "partial" } else { "complete" };
        let values = [
            ("count", self.count.into()),
            ("completeness", completeness.into()),
        ];
        match self.tab {
            SearchResultsTab::All => localization::message("search-tab-all-count", &values),
            SearchResultsTab::Releases => {
                localization::message("search-tab-releases-count", &values)
            }
            SearchResultsTab::Tracks => localization::message("search-tab-tracks-count", &values),
            SearchResultsTab::Artists => localization::message("search-tab-artists-count", &values),
            SearchResultsTab::Backstage => {
                localization::message("search-tab-backstage-count", &values)
            }
        }
    }

    /// The accessibility label of the tab with its count.
    #[must_use]
    pub(crate) fn segment_accessible_label(&self) -> String {
        let completeness = if self.has_more { "partial" } else { "complete" };
        let values = [
            ("count", self.count.into()),
            ("completeness", completeness.into()),
        ];
        match self.tab {
            SearchResultsTab::All => localization::message("search-tab-all-accessible", &values),
            SearchResultsTab::Releases => {
                localization::message("search-tab-releases-accessible", &values)
            }
            SearchResultsTab::Tracks => {
                localization::message("search-tab-tracks-accessible", &values)
            }
            SearchResultsTab::Artists => {
                localization::message("search-tab-artists-accessible", &values)
            }
            SearchResultsTab::Backstage => {
                localization::message("search-tab-backstage-accessible", &values)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr_0089_task_008_count_text_marks_a_partial_count() {
        let full = SearchTabCount {
            tab: SearchResultsTab::Tracks,
            count: 20,
            has_more: false,
        };
        let partial = SearchTabCount {
            has_more: true,
            ..full
        };
        assert_eq!(full.segment_label(), "Tracks 20");
        assert_eq!(partial.segment_label(), "Tracks 20+");
    }
}
