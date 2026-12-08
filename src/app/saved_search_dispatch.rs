//! Saved-search dispatch (ADR 0084 Decision 3, packet 012).
//!
//! `TopApp` owns the saved-search page of the detail column: its query
//! run, its stale-result check, its selection and its delete. The page uses
//! the view model and the renderer of the toolbar search (packet 010).
//! `LibraryApp` holds the saved searches and writes them through
//! `src/db/saved_searches.rs`.

#![warn(clippy::pedantic)]

use gpui::{div, prelude::*, AnyElement, App, Context, Window};

use crate::ui::shells::saved_search_delete_confirmation::open_saved_search_delete_dialog;
use crate::ui::shells::search_results_inspector::{
    render_search_empty_state, render_search_results_inspector, SearchResultsInspectorSlots,
};
use crate::view_models::search_results::{
    delete_saved_search_confirmation, location_after_saved_search_delete, saved_search_restore,
    saved_search_result_is_current, SavedSearch, SavedSearchId, SavedSearchPage,
    SavedSearchRestore, SearchResultsTab,
};
use crate::view_models::workspace::{FrameNavigationEntry, NavigationPathStart};

use super::search_selection::{sort_handler, SearchPageSlot, SearchRowClick};
use super::TopApp;

impl TopApp {
    /// "Save search" of the toolbar search (packet 012). It saves the query
    /// and the open tab, with the time of the click. The action changes to
    /// "Saved" at once, with no navigation. A failure shows in the status
    /// text of the search view.
    pub(super) fn save_toolbar_search(&mut self, cx: &mut Context<Self>) {
        let Some((query, tab)) = self
            .search_results_detail
            .as_ref()
            .map(|detail| (detail.query().to_owned(), detail.tab()))
        else {
            return;
        };
        let created_at = chrono::Utc::now().timestamp();
        let saved = self.library.update(cx, |library, cx| {
            library.save_search(&query, tab, created_at, cx)
        });
        if let Some(detail) = self.search_results_detail.as_mut() {
            match saved {
                Ok(()) => detail.clear_status(),
                Err(error) => detail.set_save_failure(&error),
            }
        }
        cx.notify();
    }

    /// Restores the saved-search page of `entry`, when `entry` is a saved
    /// search. A mounted page of the same saved search keeps its rows. A
    /// deleted saved search gives the empty state and runs no query.
    pub(super) fn restore_saved_search_page_for_nav(
        &mut self,
        entry: &FrameNavigationEntry,
        cx: &mut Context<Self>,
    ) {
        let FrameNavigationEntry::SavedSearch { id, query } = entry else {
            return;
        };
        let restore = saved_search_restore(
            self.saved_search_page.as_ref(),
            *id,
            query,
            self.library.read(cx).saved_searches(),
        );
        match restore {
            SavedSearchRestore::Keep => {}
            SavedSearchRestore::Deleted => {
                self.saved_search_page = Some(SavedSearchPage::deleted(*id, query.clone()));
            }
            SavedSearchRestore::RunQuery(search) => self.run_saved_search(&search, cx),
        }
        cx.notify();
    }

    /// Runs the query of `search`: the Library rows at once, then the Index
    /// request on the ADR 0040 runtime. The run parses the saved text again
    /// (ADR 0087 Decision 6) and uses the Index entry of the toolbar search
    /// (packet 002 decision D21).
    pub(super) fn run_saved_search(&mut self, search: &SavedSearch, cx: &mut Context<Self>) {
        // ADR 0087 Decision 4: each run of the slot takes a new generation.
        let run = self.next_search_run(SearchPageSlot::SavedSearch, &search.query, cx);
        let results = self
            .search_results_detail_for_run(&run, cx)
            .with_run_generation(run.generation());
        let page = SavedSearchPage::open(search, results);
        // Packet 028 review: each run of a saved search starts at the top.
        self.scroll_search_page_to_top(SearchPageSlot::SavedSearch);
        self.saved_search_page = Some(page);
        // ADR 0089 Decision 4, packet 007 Part C: the open marks the loaded rows seen.
        self.mark_saved_search_page_seen(cx);
        self.start_index_search_for_run(SearchPageSlot::SavedSearch, &run, cx);
    }

    /// Stores the result keys of the mounted saved-search page as seen (ADR
    /// 0089 Decision 4, packet 007 Part C). It runs at each open and after
    /// each Index result of the page, so the count of the search goes to
    /// zero in place.
    pub(super) fn mark_saved_search_page_seen(&mut self, cx: &mut Context<Self>) {
        let Some(page) = self.saved_search_page.as_ref() else {
            return;
        };
        let Some(results) = page.results() else {
            return;
        };
        let id = page.id;
        let keys = results.result_keys();
        self.library.update(cx, |library, cx| {
            library.mark_saved_search_seen(id, &keys, cx);
        });
    }

    /// Tells if an Index result for the saved search `id` can write the
    /// mounted page: the mounted page holds that same id and that same
    /// query.
    pub(super) fn saved_search_result_is_current(&self, id: SavedSearchId, query: &str) -> bool {
        saved_search_result_is_current(self.saved_search_page.as_ref(), id, query)
    }

    /// Selects a tab of the saved-search page.
    fn set_saved_search_tab(&mut self, tab: SearchResultsTab, cx: &mut Context<Self>) {
        if let Some(page) = self.search_page_mut(SearchPageSlot::SavedSearch) {
            page.set_tab(tab);
            self.scroll_search_page_to_top(SearchPageSlot::SavedSearch);
            cx.notify();
        }
    }

    /// "Delete Saved Search…" of the item menu of a row on the Search page:
    /// opens the same confirmation as "Delete…" of the saved-search page.
    pub(super) fn request_saved_search_delete_for(
        search: &SavedSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let display = delete_saved_search_confirmation(&search.query);
        let id = search.id;
        open_saved_search_delete_dialog(window, cx, display, move |this, cx| {
            this.delete_saved_search(id, cx);
        });
    }

    /// "Delete…" of the saved-search page: opens the confirmation.
    pub(super) fn request_saved_search_delete(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(page) = self.saved_search_page.as_ref() else {
            return;
        };
        if page.results().is_none() {
            return;
        }
        let display = delete_saved_search_confirmation(&page.query);
        let id = page.id;
        open_saved_search_delete_dialog(window, cx, display, move |this, cx| {
            this.delete_saved_search(id, cx);
        });
    }

    /// Deletes the saved search `id`. After the delete, the location
    /// changes to Search, as a sidebar click does
    /// (ADR 0084 Decision 9). A failure shows in the status text of the
    /// page, and the location does not change.
    pub(super) fn delete_saved_search(&mut self, id: SavedSearchId, cx: &mut Context<Self>) {
        let deleted = self
            .library
            .update(cx, |library, cx| library.delete_saved_search(id, cx));
        match deleted {
            Ok(()) => {
                if let Some(page) = self.saved_search_page.as_mut().filter(|page| page.id == id) {
                    *page = SavedSearchPage::deleted(id, page.query.clone());
                }
                self.open_music_page(
                    &location_after_saved_search_delete(),
                    NavigationPathStart::NewPath,
                    cx,
                );
            }
            Err(error) => {
                if let Some(page) = self.search_page_mut(SearchPageSlot::SavedSearch) {
                    page.set_delete_failure(&error);
                }
                cx.notify();
            }
        }
    }

    /// Renders the saved-search page of the detail column: the view model
    /// and the renderer of packet 010, with "Delete…" in its header and the
    /// bar at the bottom of the column.
    #[expect(
        clippy::too_many_lines,
        reason = "the page reads the library, the thumbnails and the title row slots in one pass"
    )]
    pub(super) fn render_saved_search_page_content(
        &mut self,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let query_bar = self.render_saved_search_query_bar(cx);
        let current = match self.current_music_entry() {
            Some(FrameNavigationEntry::SavedSearch { id, query }) => Some((id, query)),
            _ => None,
        };
        let mounted = self.saved_search_page.as_ref().filter(|page| {
            current
                .as_ref()
                .is_some_and(|(id, query)| page.id == *id && page.query == *query)
        });
        let Some(page) = mounted else {
            return render_search_empty_state(
                &SavedSearchPage::loading_empty_state(),
                self.search_notice_scroll(SearchPageSlot::SavedSearch),
                cx,
            );
        };
        let header_title = page.header_title();
        let header_status = page.header_status().map(str::to_owned);
        let header_actions = page.header_actions();
        let (items, select_action, bar, thumbnail_hrefs) = {
            let library = self.library.read(cx);
            let lookup = library.search_lookup();
            let Some(results) = page.results() else {
                return render_search_empty_state(
                    &SavedSearchPage::deleted_empty_state(),
                    self.search_notice_scroll(SearchPageSlot::SavedSearch),
                    cx,
                );
            };
            (
                results.visible_items(&lookup),
                results.select_action(&lookup),
                results
                    .action_bar(&lookup)
                    .zip(results.selection_rows(&lookup)),
                results.thumbnail_hrefs(&lookup),
            )
        };
        let thumbnails = self.resolve_search_result_thumbnails(thumbnail_hrefs, cx);
        let arts = self.resolve_search_result_arts(&items, cx);
        let entity = cx.entity();
        let tab_entity = entity.clone();
        let select_entity = entity.clone();
        let toggle_entity = entity.clone();
        let failure_entity = entity.clone();
        let scope_entity = entity.clone();
        let action_entity = entity.clone();
        let mut slots = SearchResultsInspectorSlots::new()
            .on_failure_action(move |action, _window, cx: &mut App| {
                failure_entity.update(cx, |this, cx| {
                    this.handle_search_failure_action(SearchPageSlot::SavedSearch, action, cx);
                });
            })
            .on_tab_select(move |tab, _window, cx: &mut App| {
                tab_entity.update(cx, |this, cx| this.set_saved_search_tab(tab, cx));
            })
            .on_sort_select(sort_handler(entity.clone(), SearchPageSlot::SavedSearch))
            .on_library_action(
                crate::library::playlist_options(self.library.read(cx).playlists()),
                self.saved_search_focus.clone(),
                {
                    let entity = entity.clone();
                    move |key, command, window, cx| {
                        entity.update(cx, |this, cx| {
                            this.run_search_library_command(&key, command, window, cx);
                        });
                    }
                },
            )
            .on_result_select(
                move |tab, result_id, key, modifiers, window, cx: &mut App| {
                    select_entity.update(cx, |this, cx| {
                        this.click_search_result_row(
                            SearchPageSlot::SavedSearch,
                            SearchRowClick {
                                tab,
                                result_id,
                                key,
                                modifiers,
                            },
                            window,
                            cx,
                        );
                    });
                },
            )
            .on_row_toggle(move |key, window, cx: &mut App| {
                toggle_entity.update(cx, |this, cx| {
                    this.toggle_search_result_row(SearchPageSlot::SavedSearch, &key, window, cx);
                });
            })
            .on_scope_select(move |scope, window, cx: &mut App| {
                scope_entity.update(cx, |this, cx| {
                    this.set_saved_search_library_scope(scope, window, cx);
                });
            })
            .with_header_title(header_title)
            .with_header_status(header_status)
            .with_thumbnails(thumbnails)
            .with_arts(arts)
            .with_items(items)
            .with_scroll(self.search_page_scroll(SearchPageSlot::SavedSearch))
            .with_notice_scroll(self.search_notice_scroll(SearchPageSlot::SavedSearch));
        if let Some(select_action) = select_action {
            let select_action_entity = action_entity.clone();
            slots = slots.header_action(select_action, move |window, cx: &mut App| {
                select_action_entity.update(cx, |this, cx| {
                    this.toggle_search_selection_mode(SearchPageSlot::SavedSearch, window, cx);
                });
            });
        }
        for (action, display) in header_actions {
            let action_entity = action_entity.clone();
            slots = slots.header_action(display, move |window, cx: &mut App| {
                action_entity.update(cx, |this, cx| {
                    this.run_saved_search_header_action(action, window, cx);
                });
            });
        }
        let Some(results) = self.search_page(SearchPageSlot::SavedSearch) else {
            return render_search_empty_state(
                &SavedSearchPage::deleted_empty_state(),
                self.search_notice_scroll(SearchPageSlot::SavedSearch),
                cx,
            );
        };
        let content = render_search_results_inspector(results, &slots, cx);
        let bar = bar.map(|(bar, rows)| {
            self.render_search_action_bar(SearchPageSlot::SavedSearch, bar, &rows, cx)
        });
        let frame = self.render_search_list_frame(SearchPageSlot::SavedSearch, content, bar, cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .children(query_bar)
            .child(frame)
            .into_any_element()
    }
}
