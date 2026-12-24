//! The Music detail column selection of the top app (ADR 0084 Decision 10,
//! packet 018).
//!
//! `LibraryApp` holds the one detail selection. The top app gives the rows
//! of the open page, because it renders the Index release page and the
//! feed page itself. It also composes the detail column: the keyboard
//! focus, the header button and the action bar. Library actions go to
//! `LibraryApp`. Index downloads stay here.

#![warn(clippy::pedantic)]

use std::rc::Rc;

use gpui::{div, prelude::*, AnyElement, App, Context, Modifiers, Window};

use super::search_dispatch::feed_guid_from_view;
use super::TopApp;
use crate::application::library_removal::LibraryRemovalIntent;
use crate::db::PlaylistEdge;
use crate::library::{index_track_job, index_track_job_by_key, playlist_options, LibraryApp};
use crate::ui::composites::{list_bar_playlists, ListBarHandler, SelectionActionBar};
use crate::view_models::detail_selection::{
    detail_header_action, feed_page_release_rows, feed_page_rows, has_list_bar,
    index_release_track_rows, DetailListKind, DetailPageRows, DetailRowKey, DetailSelection,
};
use crate::view_models::list_page::{in_shown_order, ListPageKey};
use crate::view_models::list_selection::FocusStep;
use crate::view_models::search_results::IndexDetailDisplay;
use crate::view_models::selection_action_bar::SelectionItem;
use crate::view_models::selection_action_bar::{
    ListBarCommand, SelectionActionBarVm, SelectionActionKind,
};
use crate::view_models::workspace::{
    FrameHeaderActionDisplay, FrameNavigationEntry, NavigationPathStart, ReleasePageSource,
    TrackKey,
};
use crate::views::FeedView;

impl TopApp {
    /// Runs a search row icon or menu command (ADR 0124 Decision 6).
    pub(super) fn run_search_library_command(
        &mut self,
        key: &DetailRowKey,
        command: crate::view_models::search_results::SearchLibraryCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::view_models::release_download_state::DownloadTap;
        use crate::view_models::release_page::TrackRowMenuAction;
        use crate::view_models::search_results::{SearchLibraryCommand, SearchLibraryLookup};
        let (track_id, feed_id) = {
            let library = self.library.read(cx);
            let lookup = library.search_lookup();
            match key {
                DetailRowKey::Track(key) => (lookup.track(key).map(|row| row.track_id), None),
                DetailRowKey::Release(key) => {
                    (None, lookup.release(key).map(|row| row.facts.feed_id))
                }
                _ => return,
            }
        };
        match command {
            SearchLibraryCommand::Tap(tap) => {
                self.run_search_library_tap(key, tap, track_id, feed_id, cx);
            }
            SearchLibraryCommand::Menu(TrackRowMenuAction::Download) => {
                self.run_search_library_tap(key, DownloadTap::Add, track_id, feed_id, cx);
            }
            SearchLibraryCommand::Menu(TrackRowMenuAction::Remove) => {
                self.library.update(cx, |library, cx| {
                    if let Some(id) = track_id {
                        library.remove_track_after_confirmation(id, window, cx);
                    }
                    if let Some(id) = feed_id {
                        library.remove_album_after_confirmation(id, window, cx);
                    }
                });
            }
            SearchLibraryCommand::Menu(TrackRowMenuAction::InspectSources) => {
                if let (Some(id), DetailRowKey::Track(key)) = (track_id, key) {
                    self.library.update(cx, |library, cx| {
                        library.open_inspect_sources(
                            id,
                            FrameNavigationEntry::Track(key.clone()),
                            cx,
                        );
                    });
                }
            }
            SearchLibraryCommand::AddToPlaylist(playlist_id) => {
                self.library.update(cx, |library, cx| {
                    if let Some(id) = track_id {
                        library.add_track_to_playlist(id, playlist_id, cx);
                    }
                    if let Some(id) = feed_id {
                        library.add_album_to_playlist(id, playlist_id, cx);
                    }
                });
            }
            SearchLibraryCommand::CreatePlaylist(name) => {
                self.library.update(cx, |library, cx| {
                    if let Some(id) = track_id {
                        library.create_playlist_and_add_track(&name, id, cx);
                    }
                    if let Some(id) = feed_id {
                        library.create_playlist_and_add_album(&name, id, cx);
                    }
                });
            }
            SearchLibraryCommand::Menu(_) => {}
        }
    }

    /// Queues or stops the item through the Library queue (ADR 0124 Decision 6).
    fn run_search_library_tap(
        &mut self,
        key: &DetailRowKey,
        tap: crate::view_models::release_download_state::DownloadTap,
        track_id: Option<i64>,
        feed_id: Option<i64>,
        cx: &mut Context<Self>,
    ) {
        use crate::view_models::release_download_state::DownloadTap;
        use crate::view_models::workspace::ReleaseKey;
        if tap == DownloadTap::Menu {
            return;
        }
        self.library.update(cx, |library, cx| {
            if tap == DownloadTap::Stop {
                match key {
                    DetailRowKey::Release(key) => library.stop_release_download(key, cx),
                    DetailRowKey::Track(_) => {
                        use crate::view_models::search_results::SearchLibraryLookup;
                        let target = library
                            .search_lookup()
                            .library_icon(key)
                            .and_then(|state| state.stop_target);
                        if let Some(target) = target {
                            library.stop_item_download(&target, cx);
                        }
                    }
                    _ => {}
                }
                return;
            }
            if let Some(id) = track_id {
                if tap == DownloadTap::Retry {
                    library.retry_track_download(id, cx);
                } else {
                    library.download_library_tracks(&[id], cx);
                }
                return;
            }
            if let Some(id) = feed_id {
                library.download_library_feeds(&[id], cx);
                return;
            }
            let job = match key {
                DetailRowKey::Release(ReleaseKey::FeedGuid(guid)) => {
                    crate::library::index_release_job_by_guid(guid.clone(), None)
                }
                DetailRowKey::Release(ReleaseKey::LibraryFeed(id)) => {
                    library.download_library_feeds(&[*id], cx);
                    return;
                }
                DetailRowKey::Track(key) => index_track_job_by_key(key, key.item_guid.clone()),
                _ => return,
            };
            match job {
                Ok(job) if tap == DownloadTap::Retry => library.retry_item_download(job, cx),
                job => library.queue_downloads(vec![job], cx),
            }
        });
    }

    /// The open Music page.
    pub(super) fn current_music_entry(&self) -> Option<FrameNavigationEntry> {
        let content_list_id = self.content_list_frame_id()?;
        self.workspace_layout
            .frame_nav(content_list_id)
            .map(|nav| nav.current().clone())
    }

    /// The display of the Index release page of `feed_guid`. While the
    /// release page's own fetch loads, the cached content list row shows
    /// at once, when the content list holds it.
    pub(super) fn index_release_page_detail(
        &self,
        feed_guid: &str,
        cx: &App,
    ) -> IndexDetailDisplay {
        let activation_id = format!("index-feed:{feed_guid}");
        let mut detail =
            self.index_release_page_detail_in_feed_order(feed_guid, &activation_id, cx);
        // Musicindex ADR 0053 R-LIST-9: the tracks come in the shown order,
        // so the render, the selection and each row command read the same
        // sequence.
        if let Some(feed) = detail.feed.as_mut() {
            let library = self.library.read(cx);
            let reversed = library.release_tracks_reversed(feed.tracks.len());
            feed.tracks = in_shown_order(&feed.tracks, reversed);
        }
        detail
    }

    /// The display of the Index release page of `feed_guid`, with the
    /// tracks in the order of the feed.
    fn index_release_page_detail_in_feed_order(
        &self,
        feed_guid: &str,
        activation_id: &str,
        cx: &App,
    ) -> IndexDetailDisplay {
        let label = self
            .release_page_labels
            .get(feed_guid)
            .cloned()
            .unwrap_or_else(|| feed_guid.to_owned());
        self.index_feed_detail_is_pending(feed_guid)
            .then(|| {
                self.library.read(cx).recent_music_index_feed_detail(
                    activation_id,
                    feed_guid,
                    &label,
                )
            })
            .flatten()
            .unwrap_or_else(|| self.index_feed_detail_display(feed_guid, &label))
    }

    /// The feed of the open Index release page, when it shows one.
    pub(super) fn index_release_page_feed(&self, cx: &App) -> Option<FeedView> {
        let Some(ReleasePageSource::Index { feed_guid }) = &self.release_page_source else {
            return None;
        };
        self.index_release_page_detail(feed_guid, cx).feed
    }

    /// The selectable rows of the open detail page (ADR 0084 packets 018,
    /// 020 and 025): a release page, a singles group page, a feed page,
    /// the Discover "New releases" view or a playlist page. `None` for
    /// each other page.
    pub(super) fn detail_page_rows(&self, cx: &App) -> Option<DetailPageRows> {
        let entry = self.current_music_entry()?;
        DetailListKind::for_entry(&entry)?;
        let library = self.library.read(cx);
        match entry {
            FrameNavigationEntry::Release(_) => match &self.release_page_source {
                Some(ReleasePageSource::Index { .. }) => {
                    let feed = self.index_release_page_feed(cx)?;
                    Some(DetailPageRows::Tracks(index_release_track_rows(
                        feed_guid_from_view(&feed).as_deref(),
                        &feed.tracks,
                    )))
                }
                Some(ReleasePageSource::Library { .. }) | None => {
                    library.library_detail_page_rows()
                }
            },
            FrameNavigationEntry::SinglesGroup(_)
            | FrameNavigationEntry::WindowGroup(_)
            | FrameNavigationEntry::PlaylistDetail(_) => library.library_detail_page_rows(),
            FrameNavigationEntry::PublisherDetail(_) => {
                let (vm, _) = self.publisher_page_vm(cx)?;
                // Musicindex ADR 0053 R-LIST-9: the rows come in the shown
                // order of each section. Musicindex ADR 0081 R-CURATOR-3:
                // the playlist rows take the focus after the releases.
                let sections = self.ordered_release_sections(vm.sections(), cx);
                Some(feed_page_rows(&sections, |key| {
                    library.library_release_facts(key)
                }))
            }
            // ADR 0084 packet 017: the name level page gives its rows
            // through the feed page rows, with no new selection code.
            FrameNavigationEntry::ArtistName(_) => {
                let vm = self.name_level_page_vm(cx)?;
                let sections = self.ordered_release_sections(vm.sections(), cx);
                Some(DetailPageRows::Releases(feed_page_release_rows(
                    &sections,
                    |key| library.library_release_facts(key),
                )))
            }
            _ => None,
        }
    }

    /// The "Select" and "Done" button of the detail column header. A saved
    /// search page has this button in its title row (ADR 0089 Decision 6).
    pub(super) fn detail_column_header_action(
        &self,
        rows: Option<&DetailPageRows>,
        cx: &App,
    ) -> Option<FrameHeaderActionDisplay> {
        // ADR 0090 Decision 1: a list bar page has its "Select" in the list bar.
        let entry = self.current_music_entry();
        if matches!(entry, Some(FrameNavigationEntry::SavedSearch { .. }))
            || entry.as_ref().is_some_and(has_list_bar)
        {
            return None;
        }
        let mode = self.library.read(cx).detail_selection().mode();
        detail_header_action(rows, mode)
    }

    /// Runs one command of the list bar of a group page (ADR 0090). The
    /// bar sends each command here, so each action keeps its one path.
    pub(super) fn run_list_bar_command(
        &mut self,
        command: ListBarCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match command {
            ListBarCommand::Toggle => self.toggle_detail_selection_mode(window, cx),
            ListBarCommand::Run(kind) => self.run_detail_selection_action(kind, window, cx),
            ListBarCommand::AddToPlaylist(playlist_id) => {
                self.add_detail_selection_to_playlist(playlist_id, cx);
            }
            ListBarCommand::CreatePlaylist(name) => {
                self.create_playlist_and_add_detail_selection(&name, cx);
            }
            // The Library host of a Library page runs the sort, the view and
            // the reverse commands (ADR 0090 Decision 2). The Index release
            // page is the top app's own, so its sort and its reverse reach
            // the one state of the release tracks here (musicindex ADR 0053
            // R-LIST-9). The release page has no view icons.
            ListBarCommand::Sort(sort, reversed) => {
                self.library.update(cx, |library, cx| {
                    library.set_list_order(ListPageKey::ReleaseTracks, sort, reversed, cx);
                });
                cx.notify();
            }
            ListBarCommand::Reverse(reversed) => {
                self.library.update(cx, |library, cx| {
                    library.set_list_reversed(ListPageKey::ReleaseTracks, reversed, cx);
                });
                cx.notify();
            }
            ListBarCommand::View(_) => {}
        }
    }

    /// The click of the "Select" and "Done" button.
    pub(super) fn toggle_detail_selection_mode(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.library.update(cx, |library, cx| {
            library.toggle_detail_selection_mode(window, cx);
        });
        cx.notify();
    }

    /// A click on the body of a row of a page that the top app renders.
    /// A plain click in `Normal` mode opens the page of the row.
    pub(super) fn click_detail_row(
        &mut self,
        key: &DetailRowKey,
        label: String,
        modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) {
        let Some(rows) = self.detail_page_rows(cx) else {
            return;
        };
        let open = self.library.update(cx, |library, cx| {
            library.click_detail_row(key, modifiers, &rows, cx)
        });
        if open {
            self.open_detail_row(key, label, cx);
        }
        cx.notify();
    }

    /// A click on the checkbox of a row of a page that the top app
    /// renders.
    pub(super) fn toggle_detail_row(&mut self, key: &DetailRowKey, cx: &mut Context<Self>) {
        self.library
            .update(cx, |library, cx| library.toggle_detail_row(key, cx));
        cx.notify();
    }

    fn open_detail_row(&mut self, key: &DetailRowKey, label: String, cx: &mut Context<Self>) {
        let Some(content_frame_id) = self.content_list_frame_id() else {
            return;
        };
        match key {
            DetailRowKey::Track(key) => self.open_track_in_frame(content_frame_id, key, label, cx),
            DetailRowKey::Release(key) => {
                self.open_release_in_frame(content_frame_id, key, label, cx);
            }
            DetailRowKey::PlaylistEntry(entry) => {
                let entry = *entry;
                self.library
                    .update(cx, |library, cx| library.open_playlist_entry(entry, cx));
            }
            // Musicindex ADR 0081 R-CURATOR-3: Enter on a playlist row
            // opens the playlist page, as a click does.
            DetailRowKey::FeedPlaylist(feed_guid) => {
                let entry = FrameNavigationEntry::PublicPlaylist(feed_guid.clone());
                self.open_music_page(&entry, NavigationPathStart::CurrentPath, cx);
            }
        }
    }

    /// Up, Down, Page Up, Page Down, Home and End, for the detail column.
    /// `LibraryApp` acts only while the detail column carries the focus.
    pub(super) fn move_detail_selection_focus(
        &mut self,
        step: FocusStep,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows = self.detail_page_rows(cx);
        self.library.update(cx, |library, cx| {
            library.move_detail_focus(step, rows.as_ref(), window, cx);
        });
    }

    /// Space, for the detail column.
    pub(super) fn toggle_focused_detail_row(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows = self.detail_page_rows(cx);
        self.library.update(cx, |library, cx| {
            library.toggle_focused_detail_row(rows.as_ref(), window, cx);
        });
    }

    /// Ctrl+A, for the detail column.
    pub(super) fn select_all_detail_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.detail_page_rows(cx);
        self.library.update(cx, |library, cx| {
            library.select_all_detail_rows(rows.as_ref(), window, cx);
        });
    }

    /// Enter, for the detail column: opens the page of the row with the
    /// keyboard focus.
    pub(super) fn open_focused_detail_row(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(key) = self.library.read(cx).focused_detail_row(window, cx) else {
            return;
        };
        let label = self
            .detail_page_rows(cx)
            .and_then(|rows| rows.title_of(&key).map(str::to_owned))
            .unwrap_or_default();
        self.open_detail_row(&key, label, cx);
    }

    /// Escape, for the detail column. Gives `false` outside selection
    /// mode, so the caller keeps the Back action of Escape.
    pub(super) fn end_detail_selecting(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.library
            .update(cx, |library, cx| library.end_detail_selecting(window, cx))
    }

    /// Keeps the focus mark of each page with the keyboard focus (R-FOCUS-1).
    /// It runs before the pages render, so the first draw after a Tab is correct.
    pub(super) fn sync_page_keyboard_focus(
        &mut self,
        rows: Option<&DetailPageRows>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.library.update(cx, |library, cx| {
            library.sync_detail_keyboard_focus(rows, window, cx);
        });
        self.sync_search_keyboard_focus(window, cx);
    }

    /// The detail column content with its keyboard focus and its action
    /// bar (ADR 0084 packet 018). A click in the column, outside a text
    /// field, gives the column the keyboard focus. The bar shows at the
    /// bottom of the column, in selection mode only.
    pub(super) fn render_detail_column_frame(
        &mut self,
        content: AnyElement,
        rows: Option<&DetailPageRows>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let focus = self.library.read(cx).detail_column_focus().clone();
        // ADR 0090 Decision 1: a group page shows its bar above its rows, so
        // it has no bottom bar.
        let list_bar_page = self
            .current_music_entry()
            .as_ref()
            .is_some_and(has_list_bar);
        let bar = if list_bar_page {
            None
        } else {
            rows.and_then(|rows| {
                rows.action_bar(self.library.read(cx).detail_selection())
                    .map(|bar| (bar, rows))
            })
        };
        let bar = bar.map(|(bar, rows)| self.render_detail_action_bar(bar, rows, cx));
        // Tab stops once at a page with rows, and the arrow keys move inside it.
        let tab_stop = rows.is_some_and(DetailPageRows::has_selectable_rows);
        div()
            .id("music-detail-column")
            .track_focus(&focus.tab_stop(tab_stop))
            .size_full()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(content),
            )
            .children(bar)
            .into_any_element()
    }

    fn render_detail_action_bar(
        &mut self,
        bar: SelectionActionBarVm,
        rows: &DetailPageRows,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Packet 025: a playlist page leaves its own playlist out of the
        // "Add to playlist" choices.
        let choices = rows.add_to_playlist_choices(self.library.read(cx).playlists());
        let playlists = list_bar_playlists(playlist_options(&choices));
        // `cx.listener` gives a handler that reads an event by reference.
        // Download, Remove and Clear act on no event, so each wraps the
        // listener with a throwaway `&()`.
        let download = cx.listener(|this, (): &(), window, cx| {
            this.run_detail_selection_action(SelectionActionKind::Download, window, cx);
        });
        let remove = cx.listener(|this, (): &(), window, cx| {
            this.run_detail_selection_action(SelectionActionKind::Remove, window, cx);
        });
        let clear = cx.listener(|this, (): &(), window, cx| {
            this.run_detail_selection_action(SelectionActionKind::Clear, window, cx);
        });
        let select_all = cx.listener(|this, (): &(), window, cx| {
            this.run_detail_selection_action(SelectionActionKind::SelectAll, window, cx);
        });
        let remove_from_playlist = cx.listener(|this, (): &(), window, cx| {
            this.run_detail_selection_action(SelectionActionKind::RemoveFromPlaylist, window, cx);
        });
        let move_to_top = cx.listener(|this, (): &(), window, cx| {
            this.run_detail_selection_action(SelectionActionKind::MoveToTop, window, cx);
        });
        let move_to_bottom = cx.listener(|this, (): &(), window, cx| {
            this.run_detail_selection_action(SelectionActionKind::MoveToBottom, window, cx);
        });
        SelectionActionBar::new(bar, playlists)
            .on_download(move |window, cx| download(&(), window, cx))
            .on_remove(move |window, cx| remove(&(), window, cx))
            .on_clear(move |window, cx| clear(&(), window, cx))
            .on_select_all(move |window, cx| select_all(&(), window, cx))
            .on_remove_from_playlist(move |window, cx| remove_from_playlist(&(), window, cx))
            .on_move_to_top(move |window, cx| move_to_top(&(), window, cx))
            .on_move_to_bottom(move |window, cx| move_to_bottom(&(), window, cx))
            .on_add_to_playlist(cx.listener(|this, playlist_id: &i64, _window, cx| {
                this.add_detail_selection_to_playlist(*playlist_id, cx);
            }))
            .on_create_playlist(cx.listener(|this, name: &String, _window, cx| {
                this.create_playlist_and_add_detail_selection(name, cx);
            }))
            .into_any_element()
    }

    /// Runs "Download", "Remove…" or "Clear" of the detail bar, and the
    /// playlist actions of packet 025. The selection stays after each
    /// action, except "Remove n from playlist", which clears the rows.
    /// "Add to playlist" opens its own popover.
    fn run_detail_selection_action(
        &mut self,
        kind: SelectionActionKind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(rows) = self.detail_page_rows(cx) else {
            return;
        };
        let selection = self.library.read(cx).detail_selection().clone();
        match kind {
            SelectionActionKind::Download => self.download_selection(&rows, &selection, cx),
            SelectionActionKind::Remove => {
                self.request_selection_removal(&rows, &selection, window, cx);
            }
            SelectionActionKind::Clear => {
                self.library.update(cx, LibraryApp::clear_detail_rows);
            }
            SelectionActionKind::SelectAll => {
                self.library.update(cx, |library, cx| {
                    library.select_each_detail_row(&rows, cx);
                });
            }
            SelectionActionKind::RemoveFromPlaylist => {
                self.library
                    .update(cx, LibraryApp::remove_selected_playlist_entries);
            }
            SelectionActionKind::MoveToTop => self.library.update(cx, |library, cx| {
                library.move_selected_playlist_entries(PlaylistEdge::Top, cx);
            }),
            SelectionActionKind::MoveToBottom => self.library.update(cx, |library, cx| {
                library.move_selected_playlist_entries(PlaylistEdge::Bottom, cx);
            }),
            SelectionActionKind::AddToPlaylist => {}
        }
        cx.notify();
    }

    /// "Download n tracks" and "Download n releases" of a bar. Each item
    /// queues one job in the download queue of `LibraryApp` (ADR 0084
    /// Decision 10). The detail column and the search list share this
    /// function (packet 010): `rows` and `selection` are the rows and the
    /// selection of the column that shows the bar.
    pub(super) fn download_selection(
        &mut self,
        rows: &DetailPageRows,
        selection: &DetailSelection,
        cx: &mut Context<Self>,
    ) {
        match rows {
            DetailPageRows::Tracks(_) => {
                let selected = rows.selected_tracks(selection);
                let library_ids: Vec<i64> = selected
                    .iter()
                    .filter(|row| !row.downloaded)
                    .filter_map(|row| row.library_track_id)
                    .collect();
                let index_rows: Vec<(TrackKey, String)> = selected
                    .iter()
                    .filter(|row| row.library_track_id.is_none() && !row.downloaded)
                    .filter_map(|row| row.key.clone().map(|key| (key, row.title.clone())))
                    .collect();
                self.library.update(cx, |library, cx| {
                    library.download_library_tracks(&library_ids, cx);
                });
                if index_rows.is_empty() {
                    return;
                }
                self.download_index_track_keys(index_rows, cx);
            }
            DetailPageRows::Releases(_)
            | DetailPageRows::FeedPage { .. }
            | DetailPageRows::Singles(_)
            | DetailPageRows::GroupedReleases { .. } => {
                // ADR 0084 task 031: the plan and the bar count use the
                // one availability rule. Thus a release with a job or a
                // removal gets no second job.
                let plan = rows.release_download_plan(selection);
                self.library.update(cx, |library, cx| {
                    library.download_library_feeds(&plan.library_feed_ids, cx);
                });
                for (feed_guid, title) in plan.index_releases {
                    self.download_index_album_of_track(feed_guid, Some(title), cx);
                }
            }
            // Packet 025: one job for each distinct track that is not
            // downloaded. One track can have two entries.
            DetailPageRows::PlaylistEntries { .. } => {
                let mut track_ids: Vec<i64> = rows
                    .selected_entries(selection)
                    .iter()
                    .filter(|row| !row.downloaded)
                    .map(|row| row.key.track_id)
                    .collect();
                track_ids.sort_unstable();
                track_ids.dedup();
                self.library.update(cx, |library, cx| {
                    library.download_library_tracks(&track_ids, cx);
                });
            }
        }
    }

    /// Queues one job for each Index track key. A track of the open Index
    /// release page uses the feed of that page. Each other track, for
    /// example a search row, queues a job that reads its feed in its own
    /// slot (packet 010 decision D10).
    fn download_index_track_keys(&mut self, keys: Vec<(TrackKey, String)>, cx: &mut Context<Self>) {
        let feed = self.index_release_page_feed(cx);
        let page_rows = feed.as_ref().map(|feed| {
            index_release_track_rows(feed_guid_from_view(feed).as_deref(), &feed.tracks)
        });
        let mut jobs = Vec::new();
        for (key, title) in keys {
            let page_track = feed
                .as_ref()
                .zip(page_rows.as_ref())
                .and_then(|(feed, rows)| {
                    rows.iter()
                        .zip(&feed.tracks)
                        .find(|(row, _track)| row.key.as_ref() == Some(&key))
                        .map(|(_row, track)| index_track_job(feed, track))
                });
            jobs.push(page_track.unwrap_or_else(|| index_track_job_by_key(&key, title)));
        }
        self.library
            .update(cx, |library, cx| library.queue_downloads(jobs, cx));
    }

    /// "Remove n tracks…" and "Remove n releases…" of a bar. The detail
    /// column and the search list share this function (packet 010).
    pub(super) fn request_selection_removal(
        &mut self,
        rows: &DetailPageRows,
        selection: &DetailSelection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (items, item_noun) = detail_removal_items(rows, selection);
        self.library.update(cx, |library, cx| {
            library.request_selection_removal(items, item_noun, window, cx);
        });
    }

    /// "Add n tracks to playlist" and "Add n releases to playlist" of the
    /// detail bar. Only a Library item goes into a playlist.
    fn add_detail_selection_to_playlist(&mut self, playlist_id: i64, cx: &mut Context<Self>) {
        let Some(rows) = self.detail_page_rows(cx) else {
            return;
        };
        let selection = self.library.read(cx).detail_selection().clone();
        self.add_selection_to_playlist(&rows, &selection, playlist_id, cx);
    }

    /// "Add to playlist" of a bar. The detail column and the search list
    /// share this function (packet 010).
    pub(super) fn add_selection_to_playlist(
        &mut self,
        rows: &DetailPageRows,
        selection: &DetailSelection,
        playlist_id: i64,
        cx: &mut Context<Self>,
    ) {
        let (track_ids, feed_ids) = detail_library_ids(rows, selection);
        self.library.update(cx, |library, cx| match rows {
            DetailPageRows::Tracks(_) | DetailPageRows::PlaylistEntries { .. } => {
                library.add_tracks_to_playlist(track_ids, playlist_id, cx);
            }
            DetailPageRows::Releases(_)
            | DetailPageRows::FeedPage { .. }
            | DetailPageRows::Singles(_)
            | DetailPageRows::GroupedReleases { .. } => {
                library.add_albums_to_playlist(&feed_ids, playlist_id, cx);
            }
        });
    }

    /// The "New Playlist" create flow of the detail bar's "Add to
    /// playlist" popover.
    fn create_playlist_and_add_detail_selection(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(rows) = self.detail_page_rows(cx) else {
            return;
        };
        let selection = self.library.read(cx).detail_selection().clone();
        self.create_playlist_and_add_selection(&rows, &selection, name, cx);
    }

    /// The "New Playlist" create flow of a bar. The detail column and the
    /// search list share this function (packet 010).
    pub(super) fn create_playlist_and_add_selection(
        &mut self,
        rows: &DetailPageRows,
        selection: &DetailSelection,
        name: &str,
        cx: &mut Context<Self>,
    ) {
        let (track_ids, feed_ids) = detail_library_ids(rows, selection);
        self.library.update(cx, |library, cx| match rows {
            DetailPageRows::Tracks(_) | DetailPageRows::PlaylistEntries { .. } => {
                library.create_playlist_and_add_tracks(name, track_ids, cx);
            }
            DetailPageRows::Releases(_)
            | DetailPageRows::FeedPage { .. }
            | DetailPageRows::Singles(_)
            | DetailPageRows::GroupedReleases { .. } => {
                library.create_playlist_and_add_albums(name, feed_ids, cx);
            }
        });
    }
}

/// The Library track ids and the Library feed ids of the selected rows,
/// for "Add to playlist". A playlist page gives the track of each selected
/// entry, in position order (packet 025).
pub(super) fn detail_library_ids(
    rows: &DetailPageRows,
    selection: &DetailSelection,
) -> (Vec<i64>, Vec<i64>) {
    let track_ids = rows
        .selected_tracks(selection)
        .iter()
        .filter_map(|row| row.library_track_id)
        .chain(
            rows.selected_entries(selection)
                .iter()
                .map(|row| row.key.track_id),
        )
        .collect();
    let feed_ids = rows
        .selected_releases(selection)
        .iter()
        .filter_map(|row| row.library.map(|facts| facts.feed_id))
        .collect();
    (track_ids, feed_ids)
}

/// The handler of a list bar that the top app renders, such as the Index
/// release page (ADR 0090). Each command runs through
/// [`TopApp::run_list_bar_command`], the same path as a `LibraryAppEvent`.
pub(super) fn top_list_bar_handler(cx: &mut Context<TopApp>) -> ListBarHandler {
    let entity = cx.entity();
    Rc::new(move |command, window, cx| {
        entity.update(cx, |this, cx| {
            this.run_list_bar_command(command, window, cx);
        });
    })
}

/// The removal items of "Remove n tracks…" and "Remove n releases…": each
/// downloaded Library track, or each Library release with one or more
/// downloaded tracks and no job or removal.
pub(super) fn detail_removal_items(
    rows: &DetailPageRows,
    selection: &DetailSelection,
) -> (Vec<(LibraryRemovalIntent, String)>, SelectionItem) {
    match rows {
        DetailPageRows::Tracks(_) => (
            rows.selected_tracks(selection)
                .iter()
                .filter(|row| row.removable())
                .filter_map(|row| {
                    row.library_track_id
                        .map(|id| (LibraryRemovalIntent::TrackId(id), row.title.clone()))
                })
                .collect(),
            SelectionItem::Track,
        ),
        DetailPageRows::Releases(_)
        | DetailPageRows::FeedPage { .. }
        | DetailPageRows::Singles(_)
        | DetailPageRows::GroupedReleases { .. } => (
            rows.selected_releases(selection)
                .iter()
                .filter_map(|row| row.library.map(|facts| (facts, row.title.clone())))
                .filter(|(facts, _)| facts.removable())
                .map(|(facts, title)| (LibraryRemovalIntent::FeedId(facts.feed_id), title))
                .collect(),
            rows.kind().item_noun(),
        ),
        // Packet 025: one item for each distinct downloaded track. One
        // track can have two entries.
        DetailPageRows::PlaylistEntries { .. } => {
            let mut seen = std::collections::BTreeSet::new();
            (
                rows.selected_entries(selection)
                    .iter()
                    .filter(|row| row.removable() && seen.insert(row.key.track_id))
                    .map(|row| {
                        (
                            LibraryRemovalIntent::TrackId(row.key.track_id),
                            row.title.clone(),
                        )
                    })
                    .collect(),
                SelectionItem::Track,
            )
        }
    }
}
