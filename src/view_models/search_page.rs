//! The Search page (ADR 0116 Decision 3, musicindex ADR 0118 R-QUERY-21).
//!
//! The page lists saved searches and the example queries from the shared crate.
//! The page has no renderer type.

#![warn(clippy::pedantic)]

use crate::localization;
use std::collections::BTreeMap;

use crate::view_models::search_results::{
    new_results_text, new_saved_search_action, saved_search_menu, saved_search_rename_display,
    NewResultCount, NewResultsText, SavedSearch, SavedSearchId, SavedSearchMenuEntry,
    SavedSearchRenameDisplay, SearchPageActionDisplay,
};
use crate::view_models::workspace::FrameNavigationEntry;
use musicindex_search::{examples::example_queries, plan::PlanOptions};

/// The heading of the example queries, so they do not look like saved searches.
pub(crate) fn example_searches_title() -> &'static str {
    localization::label("search-examples-title")
}

/// The hover help of the item menu trigger of a saved search row (R-TOOLTIP-1
/// item 1). It matches the menu of the track and release rows.
fn saved_search_menu_tooltip() -> &'static str {
    localization::label("library-release-menu-more")
}

/// A request of the Search page to the top app (ADR 0089 Decision 4). The
/// top app owns the toolbar field, so the page sends the request and the
/// top app changes the field.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum SearchPageAction {
    /// Empties the toolbar field and puts the focus in it.
    NewSavedSearch,
    /// Puts the query into the toolbar field and runs it.
    RunQuery(String),
    /// Deletes a saved search (ADR 0131 Decision 5).
    DeleteSavedSearch(SavedSearch),
    /// Opens the saved search with its query field open (ADR 0089 Decision 4).
    EditSavedSearchQuery(SavedSearch),
    /// Copies the saved search, then opens the copy with its query field open.
    DuplicateSavedSearch(SavedSearchId),
}

/// One row of the Search page: one saved search.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SearchPageRowVm {
    /// The saved search that the row opens.
    pub(crate) search: SavedSearch,
    /// Stable element id.
    pub(crate) element_id: String,
    /// The visible text: the name of the saved search.
    pub(crate) label: String,
    /// The subtitle: the query when it differs from the name, else the
    /// Library and the Index (ADR 0084 Decision 3, operator decision of
    /// 2026-11-06).
    pub(crate) subtitle: String,
    /// The accessibility label of the row.
    pub(crate) a11y_label: String,
    /// Whether the row is the open page of the current location.
    pub(crate) selected: bool,
    /// Whether the row is the page that Back left open (R-NAV-2 item 2).
    /// A marked row is not the open page, so it has no selected fill.
    pub(crate) marked: bool,
    /// The item menu of the row, in the sequence of ADR 0089 Decision 4.
    pub(crate) menu: [SavedSearchMenuEntry; 4],
    /// The hover help of the menu trigger. The trigger is an icon only.
    pub(crate) menu_tooltip: &'static str,
    /// The accessibility label of the menu trigger.
    pub(crate) menu_a11y_label: String,
    /// The inline rename controls of the row.
    pub(crate) rename: SavedSearchRenameDisplay,
    /// The count of new results (ADR 0089 Decision 4). `None` for a zero
    /// count and for a count that is unavailable.
    pub(crate) new_results: Option<NewResultsText>,
}

/// One example query (musicindex ADR 0118 R-QUERY-21).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SearchExampleVm {
    /// Stable element id.
    pub(crate) element_id: String,
    /// The query that a click runs.
    pub(crate) query: &'static str,
    /// The accessibility label of the example.
    pub(crate) a11y_label: String,
}

/// The example disclosure state (ADR 0116 Decision 3).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ExampleSearchesDisclosure {
    /// The examples are hidden.
    #[default]
    Hidden,
    /// The examples show.
    Shown,
}

/// The view model of the Search page (ADR 0089 Decision 4).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SearchPageVm {
    rows: Vec<SearchPageRowVm>,
    examples: Vec<SearchExampleVm>,
    new_action: SearchPageActionDisplay,
    message: Option<String>,
}

impl SearchPageVm {
    /// The page for the saved searches `saved`, in `id` order. `open` is the
    /// saved search of the current location, when one is open.
    #[must_use]
    pub(crate) fn new(saved: &[SavedSearch], open: Option<SavedSearchId>) -> Self {
        let mut in_order: Vec<&SavedSearch> = saved.iter().collect();
        in_order.sort_by_key(|search| search.id);
        let rows = in_order
            .into_iter()
            .map(|search| SearchPageRowVm {
                search: search.clone(),
                element_id: format!("music-search-saved-search-{}", search.id.0),
                label: search.name.clone(),
                subtitle: search.subtitle().to_owned(),
                a11y_label: row_a11y_label(search, None),
                selected: open == Some(search.id),
                marked: false,
                menu: saved_search_menu(search),
                menu_tooltip: saved_search_menu_tooltip(),
                menu_a11y_label: localization::message(
                    "search-saved-menu-accessible",
                    &[("name", search.name.as_str().into())],
                ),
                rename: saved_search_rename_display(search),
                new_results: None,
            })
            .collect();
        Self {
            rows,
            examples: Vec::new(),
            new_action: new_saved_search_action(),
            message: None,
        }
        .with_options(PlanOptions::default())
    }

    /// Uses the example list for the current node capabilities.
    #[must_use]
    pub(crate) fn with_options(mut self, options: PlanOptions) -> Self {
        self.examples = example_queries(options)
            .into_iter()
            .map(|query| SearchExampleVm {
                element_id: format!("music-search-example-{query}"),
                query,
                a11y_label: localization::message(
                    "search-example-accessible",
                    &[("query", query.into())],
                ),
            })
            .collect();
        self
    }

    /// The same page with a message of the last request, for example a
    /// missing saved search or a copy that already exists.
    #[must_use]
    pub(crate) fn with_message(mut self, message: Option<String>) -> Self {
        self.message = message;
        self
    }

    /// The same page with the mark of the page that Back left open (R-NAV-2
    /// item 2). `entry` is the marked entry of the frame. Only a saved
    /// search entry marks a row, and it marks the row with the same id.
    #[must_use]
    pub(crate) fn with_marked(mut self, entry: Option<&FrameNavigationEntry>) -> Self {
        for row in &mut self.rows {
            row.marked = matches!(
                entry,
                Some(FrameNavigationEntry::SavedSearch { id, .. }) if *id == row.search.id
            );
        }
        self
    }

    /// The same page with the count of new results of each saved search
    /// (ADR 0089 Decision 4). The accessibility label of a row with new
    /// results names them in a sentence, so the count does not rely on
    /// color alone.
    #[must_use]
    pub(crate) fn with_new_counts(
        mut self,
        counts: &BTreeMap<SavedSearchId, NewResultCount>,
    ) -> Self {
        for row in &mut self.rows {
            let count = counts
                .get(&row.search.id)
                .copied()
                .unwrap_or(NewResultCount::Unavailable);
            row.new_results = new_results_text(count);
            row.a11y_label = row_a11y_label(&row.search, row.new_results.as_ref());
        }
        self
    }

    /// The message of the last request, if any.
    #[must_use]
    pub(crate) fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// "New Saved Search", a button with typed action state.
    #[must_use]
    pub(crate) const fn new_action(&self) -> &SearchPageActionDisplay {
        &self.new_action
    }

    /// The saved searches, one row each.
    #[must_use]
    pub(crate) fn rows(&self) -> &[SearchPageRowVm] {
        &self.rows
    }

    /// The example queries of the shared crate.
    #[must_use]
    pub(crate) fn examples(&self) -> &[SearchExampleVm] {
        &self.examples
    }

    /// Tells if the examples show without a disclosure: no saved search is
    /// listed yet (ADR 0116 Decision 3).
    #[must_use]
    pub(crate) fn examples_show_first(&self) -> bool {
        self.rows.is_empty()
    }
}

/// The accessibility label of a saved search row. A row with new results
/// adds their sentence.
fn row_a11y_label(search: &SavedSearch, new_results: Option<&NewResultsText>) -> String {
    let name = search.name.as_str();
    let subtitle = search.subtitle();
    match new_results {
        Some(text) => localization::message(
            "search-saved-row-new-accessible",
            &[
                ("name", name.into()),
                ("subtitle", subtitle.into()),
                ("results", text.sentence.as_str().into()),
            ],
        ),
        None => localization::message(
            "search-saved-row-accessible",
            &[("name", name.into()), ("subtitle", subtitle.into())],
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn saved(id: i64, query: &str) -> SavedSearch {
        SavedSearch {
            id: SavedSearchId(id),
            query: query.to_owned(),
            name: query.to_owned(),
        }
    }

    #[test]
    fn search_page_lists_each_saved_search_with_its_query_in_id_order() {
        let vm = SearchPageVm::new(&[saved(7, "ambient"), saved(3, "bluegrass")], None);
        let labels: Vec<&str> = vm.rows().iter().map(|row| row.label.as_str()).collect();
        assert_eq!(labels, ["bluegrass", "ambient"]);
        assert!(!vm.examples_show_first());
    }

    #[test]
    fn search_page_marks_the_open_saved_search_row() {
        let vm = SearchPageVm::new(
            &[saved(3, "bluegrass"), saved(4, "jazz")],
            Some(SavedSearchId(4)),
        );
        let selected: Vec<&str> = vm
            .rows()
            .iter()
            .filter(|row| row.selected)
            .map(|row| row.label.as_str())
            .collect();
        assert_eq!(selected, ["jazz"]);
    }

    /// ADR 0089 Decision 4 and R-NAV-2 item 2: after Back, the row of the
    /// saved search that Back left open is marked, with no selected fill.
    #[test]
    fn search_page_marks_the_saved_search_that_back_left_open() {
        let entry = FrameNavigationEntry::SavedSearch {
            id: SavedSearchId(4),
            query: "jazz".to_owned(),
        };
        let vm = SearchPageVm::new(&[saved(3, "bluegrass"), saved(4, "jazz")], None)
            .with_marked(Some(&entry));
        let marked: Vec<(&str, bool)> = vm
            .rows()
            .iter()
            .map(|row| (row.label.as_str(), row.marked))
            .collect();
        assert_eq!(marked, [("bluegrass", false), ("jazz", true)]);
        assert!(vm.rows().iter().all(|row| !row.selected));
    }

    /// The mark is for a saved search entry only. Another entry marks no row.
    #[test]
    fn search_page_marks_no_row_for_another_entry() {
        let entry = FrameNavigationEntry::Destination(
            crate::view_models::workspace::MusicDestination::Releases,
        );
        let vm = SearchPageVm::new(&[saved(4, "jazz")], None).with_marked(Some(&entry));
        assert!(vm.rows().iter().all(|row| !row.marked));
        let vm = SearchPageVm::new(&[saved(4, "jazz")], None).with_marked(None);
        assert!(vm.rows().iter().all(|row| !row.marked));
    }

    #[test]
    fn search_page_menu_trigger_is_an_icon_with_the_shared_tooltip() {
        let vm = SearchPageVm::new(&[saved(4, "jazz")], None);
        let row = &vm.rows()[0];
        assert_eq!(row.menu_tooltip, "More actions");
        assert_eq!(row.menu_a11y_label, "Actions for jazz");
    }

    #[test]
    fn search_page_with_no_saved_search_gives_the_examples() {
        let vm = SearchPageVm::new(&[], None);
        assert!(vm.rows().is_empty());
        assert!(vm.examples_show_first());
        let queries: Vec<&str> = vm.examples().iter().map(|example| example.query).collect();
        let fields = example_queries(PlanOptions::default());
        assert_eq!(queries, fields);
    }

    #[test]
    fn search_page_row_shows_the_new_count_text_and_sentence() {
        let counts = BTreeMap::from([(SavedSearchId(3), NewResultCount::Count(3))]);
        let vm = SearchPageVm::new(&[saved(3, "bluegrass"), saved(4, "jazz")], None)
            .with_new_counts(&counts);
        let row = &vm.rows()[0];
        assert_eq!(row.new_results.as_ref().unwrap().count_text, "3 new");
        assert!(row.a11y_label.ends_with("3 new results"));
        assert!(vm.rows()[1].new_results.is_none());
        assert!(!vm.rows()[1].a11y_label.contains("new result"));
    }

    #[test]
    fn search_page_row_shows_no_count_for_zero_or_unavailable() {
        let counts = BTreeMap::from([
            (SavedSearchId(3), NewResultCount::Count(0)),
            (SavedSearchId(4), NewResultCount::Unavailable),
        ]);
        let vm = SearchPageVm::new(&[saved(3, "bluegrass"), saved(4, "jazz")], None)
            .with_new_counts(&counts);
        assert!(vm.rows().iter().all(|row| row.new_results.is_none()));
        assert!(vm
            .rows()
            .iter()
            .all(|row| !row.a11y_label.contains("new result")));
    }

    #[test]
    fn search_page_row_opens_its_saved_search_entry() {
        let vm = SearchPageVm::new(&[saved(9, "jazz")], None);
        assert_eq!(vm.rows()[0].search.id, SavedSearchId(9));
    }
    /// Musicindex ADR 0118 R-QUERY-21: the crate owns the examples and their order.
    #[test]
    fn adr_0116_search_examples_follow_capabilities() {
        for search_medium in [false, true] {
            for search_role_filter in [false, true] {
                let options = PlanOptions {
                    search_medium,
                    search_role_filter,
                    send_exclusions_only: false,
                };
                let page = SearchPageVm::new(&[], None).with_options(options);
                let queries: Vec<_> = page
                    .examples()
                    .iter()
                    .map(|example| example.query)
                    .collect();
                assert_eq!(queries, example_queries(options));
                assert_eq!(
                    queries.iter().any(|query| query.contains("role:")),
                    search_role_filter
                );
                assert_eq!(
                    queries.iter().any(|query| query.contains("kind:playlist")),
                    search_medium
                );
            }
        }
    }
}

#[cfg(test)]
#[test]
fn adr_0162_saved_search_row_reads_the_name_scope_and_new_results() {
    let search = SavedSearch {
        id: SavedSearchId(1),
        query: "jazz in:library".into(),
        name: "jazz in:library".into(),
    };

    for (count, expected) in [
        (0, "Saved: jazz in:library, Library"),
        (1, "Saved: jazz in:library, Library, 1 new result"),
        (2, "Saved: jazz in:library, Library, 2 new results"),
    ] {
        let results = new_results_text(NewResultCount::Count(count));
        assert_eq!(row_a11y_label(&search, results.as_ref()), expected);
    }
}
