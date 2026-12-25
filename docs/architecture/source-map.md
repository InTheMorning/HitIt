# HitIt Source Map

## Source Minimap

When you need to look something up, consult this map first to find the right file.

### HitIt source (`src/`)

| What you need | File |
|---------------|------|
| SQLite schema, row types, all queries | `src/db.rs` |
| Startup SQLite read/write/schema verification and preparation | `src/db/startup.rs`; shared schema/read contract in `src/db.rs` |
| Non-mutating database inspection, bounded verified SQLite backup, private candidate and cleanup | `src/db/maintenance.rs` (ADR 0066 task 010) |
| Exclusive database connection, retained source descriptors, private preservation copies and manifests | `src/db/maintenance/preservation.rs`; drained-session handoff in `src/application/commands/maintenance.rs` and `src/app/startup.rs` (ADR 0066 task 011) |
| Reviewed restore candidates, fingerprints, preservation-first SQLite installation and rollback verification | `src/db/maintenance/restore.rs`; explicit session/config-bound command in `src/application/commands/maintenance.rs`; existing drain/resumption in `src/app/startup.rs` (ADR 0066 task 012) |
| Narrow interrupted migration-11 schema recognition, normal migration boundaries and explicit repair/older-backup candidates | `src/db/upgrades.rs`, `src/db.rs`, `src/db/maintenance/restore.rs`; shared command/VM/database tools (ADR 0066 task 013) |
| Repair/diagnostics page menus, separate instructions/report views and responsive action placement | `src/view_models/maintenance.rs`, `src/view_models/settings.rs`, `src/view_models/startup/database.rs`, `src/ui/composites/maintenance_page.rs`; shared menu-trigger focus in `src/ui/primitives/button.rs` (ADR 0074) |
| Shared Settings/recovery database forms, typed reports and independent worker adapter | `src/view_models/startup/database.rs`, `src/presentation/database_tools.rs`, `src/ui/composites/maintenance_forms.rs` |
| Labels and messages of the interface, language selection (musicindex ADR 0162) | `src/localization.rs`, `src/assets/locales/en/` |
| Config struct, TOML paths | `src/config.rs` |
| Explicit configuration correction, drafts, backup and revision checks | `src/config/correction.rs`, `src/application/commands/maintenance.rs` (ADR 0066) |
| Shared recovery/Settings editor, retained-draft Close/Reopen, input Escape and focus return, typed state and geometry | `src/view_models/startup/correction.rs`, `src/presentation/configuration_editor.rs`, `src/ui/composites/maintenance_forms.rs` |
| Core startup admission and music storage probes | `src/startup.rs`, `src/startup/storage.rs` |
| Recovery state/actions/reports; shared geometry; screen wiring | `src/view_models/startup.rs`, `src/ui/composites/startup_report.rs`, `src/app/startup.rs` |
| Shared word/line selection and Linux primary paste | `src/view_models/text_selection.rs`, `src/ui/composites/selectable_text.rs`, `src/ui/primitives/primary_selection.rs`, commit-pinned `gpui-base` 0.6.1 (ADRs 0071/0072); migration and acceptance evidence in `docs/tasks/archive/adr-0071-task-001-shared-text-selection.md` |
| Shared log frame, source identity, follow/pause and reading anchors | `src/ui/composites/log_frame.rs`, `src/view_models/log_view.rs`, `src/view_models/show.rs` (ADR 0063); app roots retain `LogFrames` |
| Show log height priority and card overflow scrolling with logs closed or open, with independent sidebar | `src/view_models/show.rs`, `src/ui/composites/show_log_pane.rs`, `src/ui/composites/split_pane.rs`, `src/ui/shells/show.rs` (ADRs 0070/0073) |
| Recovery/Settings page clearance for nested scrollbars | `src/ui/composites/page_scroll_content.rs`, `src/ui/layouts.rs` (ADR 0063) |
| Scoped background issues, persistent Diagnostics tool list and command remedies | `src/application/capability.rs`, `src/view_models/startup/capabilities.rs` |
| Music search results in the list column (ADR 0132 Decision 4). All, Releases, Tracks, Artists and Backstage show their counts (`SearchTabCount`). Agreed roles determine membership in Artists and Backstage. All shows each item one time, with a heading for each group. Each row shows Library membership (ADR 0084 Decision 2, packet 010). The sort Newest or A to Z of the rows of one run, with no request and no change of the query, and the sort menu of the title row. The search pages have no view icon (ADR 0089 Decision 4 and 5, task 008 Part C) The title row and the "All \| In Library" scope row of the results page and the saved-search page, which write the query (ADR 0089 Decision 4, task 008 Part A) | `src/view_models/search_results/{mod,rows,results,paged_tab,tabs,empty_state}.rs` (`SearchTabCount` in `tabs.rs`, `artist_in_tab` in `rows.rs`), `src/view_models/list_page.rs` (`ListPageHeadVm::for_search`), `src/ui/composites/list_page_head.rs`, `src/ui/shells/search_results_inspector.rs`, `set_toolbar_library_scope` in `src/app/search_live.rs`, `set_saved_search_library_scope` in `src/app/saved_search_query_edit.rs`, `src/ui/shells/search_result_rows.rs`, `src/app/search_dispatch.rs`, `LibrarySearchLookup` in `src/view_models/library.rs`, `sort_rows` in `src/view_models/search_results/sort.rs`, the search list state `ListPages` in `src/view_models/list_page.rs`, `sort_handler` in `src/app/search_selection.rs` |
| Music saved searches: the table, the name rule that migration 23 adds (ADR 0089 Decision 4, operator decision of 2026-11-06), the name column and the seen table (migration 22, ADR 0089 Decision 4, packet 007), the seen writers and the new-results count (packet 007 Part C), the query text writer, the Search page rows, the page in the detail column (ADR 0084 Decision 3, packet 012; ADR 0089 Decision 4, packet 006) | `src/db/saved_searches.rs` (`update_saved_search_query`), `src/db/saved_search_seen.rs` (migration 22, `read_seen`, `mark_seen`), `src/runtime/saved_search_counts.rs` (the new-results actor and its 10 minute interval), `src/view_models/search_results/new_results.rs` (result keys, the count model and its text), `src/view_models/search_results/saved_search.rs` (display name, item menu, inline rename, new-search action, `SavedSearchPage::edit`), `src/view_models/search_results/saved_search_query.rs` (the query edit state and its title controls, ADR 0089 Decision 4, packet 007 Part B), `src/view_models/search_page.rs` (`SearchPageVm`, `SearchPageAction`), `src/library/saved_searches.rs`, `src/app/saved_search_dispatch.rs`, `src/app/saved_search_query_edit.rs` (the query edit: the toolbar field runs the live query on the saved-search slot, keep, cancel, leave), `src/ui/shells/library/search_page_list.rs` (the Search page list, ADR 0089 Decision 4, packet 006), `src/view_models/search_page.rs` (`SearchPageVm`) |
| Search failure explanation/disclosure; shared report URL redaction | `src/view_models/search_results/failure.rs`, `src/diagnostics.rs` |
| Settings groups and field/action contracts; shared form/navigation and retained group scroll handles; screen wiring | `src/view_models/settings.rs`, `src/ui/composites/settings.rs`, `src/app/settings.rs` (ADR 0069) |
| Music release page for the Library and the Index: facts, page and row view models, commands, one shell, the two hosts (ADR 0084 Decision 4, packet 021) | `src/view_models/release_page.rs`, `src/ui/shells/release_page.rs`, `src/library/release_page.rs`, `src/ui/shells/library/feed_detail.rs`, `render_index_release_page` in `src/app/search_dispatch.rs` |
| Music selection: the model, the bar, the list column and the detail column (ADR 0084 Decision 10, packets 009, 010, 018 and 019) | `src/view_models/list_selection.rs`, `src/view_models/selection_action_bar.rs`, `src/view_models/detail_selection.rs`, `src/library/detail_selection.rs`, `src/app/detail_selection.rs`, `src/app/search_selection.rs` (packet 010), `src/ui/composites/selection_action_bar.rs`, `src/ui/composites/selectable_tile.rs` (packet 020) |
| Music history scroll position, the Index track target and the toolbar text after Back (ADR 0084 Decision 9, packet 030) | `src/view_models/workspace/nav.rs` (`FrameNavigationState::detail_scroll_target`, `IndexTrackTarget`, `PendingToolbarSearchText`), `DetailScrollBinding` and `LibraryApp::bind_detail_selection` in `src/library/detail_selection.rs` |
| Toolbar Back, Forward and the page title of the Music surface, and the marked row of the list (ADR 0089 Decision 9, packet 002) | `src/view_models/app_toolbar.rs` (`AppToolbarVm::navigation`), `src/app/page_title.rs`, `src/app/toolbar.rs`, `src/view_models/workspace/nav.rs` (`FrameNavigationState::marked_entry`), `src/view_models/library.rs` (`DestinationListRowVm::marked`), `src/ui/composites/list_row.rs` (`RowOutline::Marked`) |
| Sidebar rows and their routing: one list with a separator, Show, Inbox and Settings, the selected row and the row focus (ADR 0089 Decision 1, packets 003 and 012) | `src/view_models/sidebar.rs` (`SidebarVm`, `SidebarDestination`), `src/ui/shells/library/sidebar.rs`, `LibraryAppEvent::SidebarRowSelected` in `src/library.rs`, `TopApp::open_sidebar_row` and `TopApp::render` in `src/app.rs`, the application mark in `src/app/toolbar.rs` |
| The narrow shell tab bar below the breakpoint: the shell shape, the tabs (Search, Releases, Show, Inbox), the More menu with the other destinations and the feed update command, and the tab bar routing (ADR 0089 Decision 1, packet 013) | `shell_form`, `SHELL_TAB_BAR_BREAKPOINT` in `src/ui/layouts.rs`, `TabBarVm` in `src/view_models/sidebar.rs`, `src/ui/composites/tab_bar.rs` (`render_tab_bar`, `sidebar_icon_name`), `src/app/tab_bar.rs` (`render_narrow_tab_bar`), `TopApp::render_sidebar_shell` in `src/app.rs`, `ContextMenu::placement` and `ContextMenu::trigger_style` in `src/ui/primitives/context_menu.rs`, `LibraryApp::feed_update_menu_items` and `sidebar_vm` in `src/library/app_impl.rs` |
| Playlist delete confirmation and the shared menu open state (packet 030) | `src/ui/shells/playlist_delete_confirmation.rs`, `ContextMenuHandle` in `src/ui/primitives/context_menu.rs` |
| The undo of a removal: the removed rows, the one undo, the status bar button and Ctrl+Z (ADR 0131) | `src/db/removal_undo.rs`, `src/library/removal_undo.rs`, `src/view_models/status_bar.rs`, `src/app/keyboard.rs` (`UndoRemoval`) |
| Release row menu and the release bar counts of the Releases list, the feed page and the name page (ADR 0084 packet 031) | `src/view_models/release_row_actions.rs`, `src/ui/composites/release_row_menu.rs`, `LibraryApp::run_release_row_command` in `src/library/app_impl.rs` |
| Download state icon of a track row and a release row, with the failed state of a release (ADR 0083 Decision 6, amended on 2026-10-22, ADR 0084 packet 033; ADR 0089 Decision 5, packet 004) | `src/view_models/release_download_state.rs`, `src/ui/composites/release_download_state.rs`, `DownloadSlotState` in `src/view_models/release_page.rs`, `download_status_icon` in `src/ui/composites/track_row.rs`, `IconName::CloudCheck` in `src/ui/icons.rs` |
| Feed links of a release after a download, and the pass at start (ADR 0084 packet 034) | `hydrate_album_identity`, `start_album_identity_backfill` and `apply_library_hydration_result` in `src/library/app_impl.rs`, `feed_ids_with_no_stored_relationship` in `src/db/publisher_relationships.rs` |
| Music download queue and its progress item: the scheduler, the jobs, the completions and the busy state (ADR 0084 Decision 10, packet 022) | `src/library/download_queue.rs`, `src/library/downloads.rs`, `src/view_models/download_progress.rs`, `src/ui/composites/download_status_item.rs`, `finish_index_download` in `src/app/search_dispatch.rs` |
| Music collection art: the logo frame, the mosaic and its composition (ADR 0084 Decision 12, packet 011) | `src/media/logo_frame.rs`, `src/view_models/collection_art.rs`, `src/presentation/collection_art.rs`, `src/ui/composites/collection_art.rs`, `FetchLogoMosaic` in `src/application/queries/images.rs`. The stored image of an artist feed: migration 20 in `src/db/publisher_feed_image.rs` and `src/db/publisher_relationships.rs` (packet 024) |
| Music track row: badges, the download slot, the duration and the row menu on hover, focus and right-click (ADR 0083 Decisions 5 and 6, task 006) | `src/ui/composites/track_row.rs`, `src/ui/composites/track_row_menu.rs`, `TrackRowColumn` in `src/ui/tokens.rs`, the row view models in `src/view_models/release_page.rs`. The playlist, Tracks and Inbox rows (task 007): `ListRow::menu_cell` in `src/ui/composites/list_row.rs`, `src/ui/shells/playlist.rs`, `src/ui/shells/library/content_list_row_actions.rs`. The drag of a track to a playlist (task 008): `src/ui/composites/track_drag.rs`, the timer in `src/presentation/delayed_presenter.rs`, `SpringLoadVm` in `src/view_models/library.rs` |
| Music track page for the Library and the Index: feed facts, page view model, commands, one shell, the two hosts (ADR 0084 Decision 4, packet 023) | `src/view_models/track_page.rs`, `src/ui/shells/track_page.rs`, `src/library/track_page.rs`, `src/ui/shells/library/track_detail.rs`, `run_index_track_page_command` in `src/app/search_dispatch.rs` |
| Inspect Sources sheet of a Library track: the sheet host, its body, its scroll column and its open state (ADR 0089 Decision 8, ADR 0083 Decision 8) | `src/ui/composites/inspect_sources_sheet.rs` (`InspectSourcesSheet`), `render_library_inspect_sources_sheet_body` in `src/ui/shells/library/track_detail_metadata.rs`, `open_inspect_sources_sheet` and `inspect_sources_frame` in `src/library/app_impl.rs`, `LibraryAppEvent::OpenInspectSourcesSheet` in `src/library.rs` (handled in `src/app.rs`), `LibraryTrackInspectorDisplay::inspect_sources_open` in `src/view_models/library.rs`, `INSPECT_SOURCES_SHEET_WIDTH` in `src/ui/layouts.rs` |
| List page state and the title row of a Music list page: the sort, view and scope of each page with the defaults of ADR 0089 Decision 5, the scope "All" or "In Library", and the title row with its sort button and Select (ADR 0089 Decision 5 and 6, packet 004) | `src/view_models/list_page.rs` (`ListPages`, `ListPageState`, `ListScope`, `ListPageHeadVm`), `src/ui/composites/list_page_head.rs` (`list_page_head`), `releases_page_head` and `render_list_column` in `src/library/app_impl.rs` |
| The sort menu and the letter bar of a Music list page: the sorts of each page, the check mark on the current sort, the letters A to Z and "#" with their accessibility labels, and the letter that sets `from` in the scope "All" or scrolls in "In Library" (ADR 0089 Decision 5 and 6, R-LIST-1 items 1 and 2, packet 005 Part A) | `src/view_models/letter_bar.rs` (`LetterBarVm`, `LetterKey`, `first_letter_index`), `ListSortOptionVm` in `src/view_models/list_page.rs`, `src/ui/composites/letter_bar.rs` (`letter_bar`), the sort menu in `src/ui/composites/list_page_head.rs` (`sort_menu`), `set_list_sort` and `set_list_letter` in `src/library/music_scopes.rs` |
| The view icons and the Tiles view of the Releases list: the rows and tiles views of each list page, the view icon buttons of the title row, the tile of each item of the Releases list (release, single, singles group, window group) in one grid with its status rows, and the window group selection row (ADR 0089 Decision 5, R-LIST-1 item 3, packet 005 Part C) | `ListView` and `ListPages::set_view` in `src/view_models/list_page.rs`, `ListViewControlVm` in `src/view_models/list_page.rs`, the view icons in `src/ui/composites/list_page_head.rs` (`view_icons`), `set_list_view` in `src/library/music_scopes.rs`, `list_view` and `set_list_view` in `src/view_models/library.rs`, `newest_selection_rows` and `ReleasesRowId::Window` in `src/view_models/library.rs`, `render_releases_tiles` and `click_releases_window_group` in `src/library/app_impl.rs`, `src/ui/shells/library/releases_tiles.rs` (`render_releases_tile_grid`, `render_releases_list_tile`), `src/ui/shells/library/window_groups.rs` (`render_releases_window_group_tile`, `WindowGroupToggle`), `src/ui/composites/selectable_tile.rs` (`marked`) |
| The Public playlists destination (ADR 0089 Decision 1 and 5, packet 009): the musicL feeds of the Index in the sort Newest (`GET /v1/feeds/recent`) and A to Z (`GET /v1/feeds/by-name`) with `medium=musicL`, the list rows and tiles with their status rows, and the item page that lists each remote item of one playlist in `position` order, with the mosaic of musicindex ADR 0040 | `src/view_models/public_playlists.rs` (`public_playlist_list_items`, `PublicPlaylistPageVm::from_feed`, `PublicPlaylistPages`), `src/application/queries/public_playlists.rs` (`FetchPublicPlaylistPage`, `FetchPublicPlaylist`), `src/library/public_playlists.rs` (the requests, the page head, the pane and the item page), `src/ui/shells/library/public_playlists.rs` (the tile, the item row and the item page), `render_public_playlist_list_item` in `src/ui/shells/library/public_playlists.rs`, `render_tile_grid` in `src/ui/shells/library/releases_tiles.rs`, `attach_list_scroll_with` in `src/ui/shells/library/content_list_scroll.rs`, `INDEX_PUBLIC_PLAYLIST_LIST` and `INDEX_PUBLIC_PLAYLIST_DETAIL` in `src/application/request_profiles.rs`, the sidebar row in `src/view_models/sidebar.rs` |
| The Live destination (ADR 0089 Decision 1, packet 011): what is live now on the Index from `GET /v1/live-items` with `view=now`, the rows with the feed art, the type word and dot of the shared `TagBadge`, the schedule text in UTC, the link out for an `http` or `https` `content_link` only, the release page of the feed on a click, and the empty state "Nothing is live now." | `src/view_models/live_page.rs` (`LivePageVm`, `LiveRowVm`, `live_link_url`), `src/application/queries/live_page.rs` (`FetchLivePage`), `src/library/live_page.rs` (`reload_live_list`, `render_live_pane`), `src/ui/shells/library/live_page.rs` (`render_live_row`, `render_live_empty`), `LiveItem` and `LiveItemsResponse` with `Client::fetch_live_items` in `src/api.rs`, the list state `IndexNameListPage::begin_reload` in `src/view_models/index_name_list.rs`, the sidebar row in `src/view_models/sidebar.rs` |
| The Inbox destination (ADR 0089 Decision 3, packet 012): the Tracks section of the tracks that a show cannot use, with the tracks of the show playlist first; the Updates section of the feed updates and the tag update files, each with its count and its existing action; the Setup section of the capability issues that a show needs, each with its existing repair action; the sidebar count that sums the items | `src/view_models/inbox.rs` (`InboxPageVm`, `InboxSection`, `update_items`, `order_problem_tracks`), `LibraryViewModel::show_inbox_report`, `refresh_inbox_report`, `inbox_page`, `content_list_rows_with_marked` and `sidebar` in `src/view_models/library.rs`, `show_setup_items` in `src/view_models/startup/capabilities.rs`, `show_card_for_dependency` in `src/view_models/show.rs`, `inbox_source_track_ids`, `open_inbox_destination` and `render_sidebar_column` in `src/library/app_impl.rs`, `sync_inbox_setup` in `src/app/capabilities.rs`, `LibraryAppEvent::InboxSetupAction` in `src/library.rs`, `src/ui/shells/library/inbox.rs` (`render_inbox_sections`), the rows of the Tracks section in `src/ui/shells/library/content_list.rs` |
| The second line of a destination row: the type dot and type word (ADR 0089 Decision 6, task 014) | `src/ui/shells/library/destination_row_second_line.rs` (`destination_row_second_line`, `row_type_entity_kind`), the view model `DestinationListRowVm::type_tag` in `src/view_models/library.rs` |
| Copy to My Playlists of a public playlist (ADR 0089 Decision 1, packet 010): the copy makes a local playlist with the tracks of the public playlist, reads each remote feed once through the RSS subscribe path with no download, keeps the host interval and stops a host after HTTP 429, and reports the copied and skipped counts | `src/public_playlist_copy.rs` (`copy_public_playlist`, `RSS_HOST_INTERVAL`), `CopyPublicPlaylistToMyPlaylists` in `src/application/commands/playlist.rs`, `playlist_name_taken` in `src/db.rs`, `public_playlist_copy_menu`, `PublicPlaylistCopyName` and `public_playlist_copy_report` in `src/view_models/public_playlists.rs`, the copy dialog and the page menu in `src/library/public_playlists.rs` and `src/ui/shells/library/public_playlists.rs`, and `DestinationRowMenu` in `src/ui/shells/library/destination_lists.rs` (the row menu cell of a destination row) |
| Music scopes "All" and "In Library" (ADR 0084 Decision 8, packet 016; ADR 0089 Decision 5): the scope and the name list pages, the Artists merge and classification, the page loads, the status rows | `src/view_models/index_name_list.rs`, `src/view_models/artists_everything.rs`, `src/view_models/releases_everything.rs`, `src/library/music_scopes.rs`, `src/application/queries/name_lists.rs`, `src/ui/shells/library/index_list_status.rs`, the Search page list in `src/ui/shells/library/search_page_list.rs`, `src/view_models/index_feed_singles.rs`, the group page in `src/view_models/singles_group.rs` and `src/ui/shells/library/singles_group.rs` (one track row style and the matched singles of packet 032, `ReleaseTrackRowVm::index_single` in `src/view_models/release_page.rs`, `tree_name_feed_matches` in `src/view_models/library.rs`), and the feed requests of the group page and the single page in `src/library/music_scopes.rs` (packet 026) |
| Music content list message while the list loads, when it is empty, and after an error (ADR 0062) | `src/ui/shells/library/content_list_state.rs` |
| Music window groups: the input of the group rule, the group tile and the layout of one list, which the view model makes one time for each change (ADR 0086 Decisions 1 to 3, packet 002; ADR 0089 packet 005 parts B and D) | `musicindex_search::window_groups` in musicindex-lib (the group rule, musicindex ADR 0169), `src/view_models/window_groups.rs` (`NewReleasesLayout::for_list`, the one build of the windows for Discover and for the Releases list in the sort Newest), `LibraryViewModel::refresh_new_releases_layout` and `LibraryViewModel::newest_releases_rows` in `src/view_models/library.rs`, `recent_releases_status_row` in `src/view_models/index_name_list.rs`, `recent_release_row` in `src/view_models/releases_everything.rs`, the recent pager revision in `src/view_models/recent_feeds.rs`, `discover_items_with_selection` in `src/view_models/detail_selection.rs`, `src/ui/shells/library/window_groups.rs` (the group tile and the group row), `render_discover_new_releases_detail` in `src/ui/shells/library/content_list.rs` |
| Music window group page: the page of one New releases window, with its key, rows, main action and group link (ADR 0086 Decision 4, packet 004) | `WindowGroupKey` and `window_members` in `src/view_models/window_groups.rs`, `src/view_models/window_group_page.rs`, `LibraryViewModel::window_group_page` and `LibraryViewModel::discover_page_rows` in `src/view_models/library.rs`, `discover_grouped_release_rows` in `src/view_models/detail_selection.rs`, the tile handlers in `src/library/detail_selection.rs`, `src/ui/shells/library/window_group.rs` |
| Music saved search window groups: the group rows of the Releases tab of a saved search page, and the window group page that a group row opens (ADR 0086 Decision 6, packet 005) | `src/view_models/search_results/saved_search_groups.rs`, `SearchResultsInspectorPageVm::visible_items` in `src/view_models/search_results/mod.rs`, `WindowGroupSource` in `src/view_models/window_groups.rs`, `LibrarySearchLookup` and `LibraryViewModel::window_group_page` in `src/view_models/library.rs`, `render_window_group_result_row` in `src/ui/shells/search_result_rows.rs`, `open_search_item` in `src/app/search_selection.rs` |
| Music search query parser: the query text, the terms, the field table, the scope and the cursor term (ADR 0087 Decision 1, packet 001; ADR 0091). The parser is the crate `musicindex-search`, module `query`, in `../musicindex-lib/search` (musicindex ADR 0049 R-QUERY-1). This file re-exports it. The "All | In Library" text writer `with_library_scope` and the reader `library_scope_of` (ADR 0089 Decision 4, task 008 Part A) are in this file | `src/view_models/search_query.rs` |
| Library search query builder: one clause for each field, bound values, ADR 0087 Decision 2, packet 002 | `src/db/library_search.rs` |
| Library search facts that SQL does not hold: the release kind, the release date, the track date and the ready set (ADR 0087 Decision 2, packet 002) | `src/view_models/library_search_facts.rs` |
| Music search run: the typed query of one run, the trigger and the generation of a run, the live run step and the Library part (ADR 0087 Decisions 1, 5 and 6, packet 002). The Index plan, the Index request, its filters and the cause of a skipped Index part are in the crate `musicindex-search`, module `plan` (ADR 0091). This file re-exports them | `src/view_models/search_results/search_run.rs` |
| Release kind: the kind of a release and its label and noun (ADR 0084 Decision 5; ADR 0091 Decision 1). The rule is in the crate `musicindex-search`, module `kind`. This file re-exports it. The action labels are not here | `src/view_models/release_kind.rs` |
| Music search field list. Rows, keys and the toolbar search overlay (ADR 0087 Decision 3, packet 004). Values of `artist:`, `release:`, `playlist:` and `host:` (ADR 0132 Decision 23) | `src/view_models/search_field_list.rs`, `src/view_models/search_field_values.rs`, `src/ui/composites/search_field_list.rs`, `src/app/search_field_list.rs` |
| Music search live runs: the pause, the run generation and the cancel (ADR 0087 Decision 4, packet 003) | `src/view_models/live_run.rs`, `src/app/search_live.rs`, `Motion::SearchPause` in `src/ui/tokens.rs` |
| Music search Index results: the step of each Index result, the loading row count and the note of a result that the page did not show (ADR 0087 Decision 4, packets 007 and 009). The trigger of a run and the rule that retains a failed Index search action | `index_result_step` in `src/app/search_live.rs`, `src/view_models/search_results/index_result_note.rs`, `index_pending_row_count` in `src/view_models/search_results/mod.rs`, `SearchRunTrigger` in `src/view_models/search_results/search_run.rs`, `index_failure_retains_action` in `src/app/search_dispatch.rs` |
| Music name level page and the "Matched by name" section (ADR 0084 Decision 7, packet 017) | `src/view_models/name_level_page.rs`, `src/app/name_level_dispatch.rs`, `src/ui/shells/name_level_page.rs`, `src/ui/composites/release_section_list.rs`, `NameFeedMatches` in `src/view_models/artist_identity.rs` |
| Settings cached-file query and saved observation | `src/application/queries/library.rs`, `src/view_models/cached_files.rs`, `src/app.rs` |
| Retained original actions, explicit checked Retry and scoped tool setup | `src/application/capability_recovery.rs`, `src/application/capability_recovery/setup.rs` (ADR 0066) |
| Runtime/cache/optional-tool repair and focused Settings routing in the existing shell | `src/app/capabilities.rs`, existing search/playback/Show adapters |
| Independent maintenance worker and GPUI completion | `src/presentation/maintenance_executor.rs`, `src/presentation/startup_presenter.rs` |
| Session admission, tracked work and maintenance authority | `src/application/session_lifecycle.rs`, `src/application/async_command_runner.rs` (ADR 0066) |
| Session teardown and fresh-session wiring | `src/presentation/session_transition.rs`, `src/app/session.rs`, `src/app/startup.rs` |
| Session actions and recorded reports; shared maintenance forms | `src/view_models/startup/session.rs`, `src/ui/composites/maintenance_forms.rs` |
| MusicIndex HTTP client | `src/api.rs` |
| RSS fetch + Podcasting 2.0 parse | `src/rss/` |
| Playlist RSS check: actor, comparison, apply, holds, report (ADR 0076) | `src/runtime/playlist_rss_check.rs`, `src/rss/compare.rs`, `src/rss/check_apply.rs`, `src/db/rss_check_runs.rs`, `src/db/rss_field_holds.rs`, `src/view_models/playlist_rss_check.rs` |
| Station DJ grants (ADR 0127) | `src/view_models/dj_grants.rs`, `src/app/show.rs`, `src/ui/composites/dj_grants.rs`, `src/broadcast/publisher_grants.rs` |
| Show value commands, song part and save of the show recipients (ADR 0128) | `src/broadcast/publisher_show_value.rs`, `src/app/studio_show_value.rs`, `src/db/show_value_split.rs`, `src/view_models/show/studio_edit.rs` |
| Publisher relationship storage (ADR 0077) | `src/db/publisher_relationships.rs` |
| Stored value projection: hold, then MusicIndex fact, then column (ADR 0076) | `src/application/queries/stored_values.rs` |
| Stored payment route and route converter (ADR 0076) | `src/db/payment_routes.rs`, `src/rss/value_routes.rs`, `metadata_service::with_stored_route_frame` |
| Tag update scan, confirmation and write (ADR 0076) | `src/application/queries/tag_update.rs`, `src/application/commands/tag_update.rs`, `src/runtime/tag_update.rs`, `src/view_models/tag_update.rs`, `src/ui/shells/tag_update_confirmation.rs` |
| ID3v2.4 read/write, `AudioTags`, `Id3v24Edit`, `apply_id3v24_edits` | `src/audio_tags.rs` |
| File-byte format detection, `AudioFormat`, existing FLAC/ffmpeg fallback | `src/audio_format.rs` |
| Fresh bounded converter probes and shared setup reports | `musicindex-convert` (musicindex ADR 0094), `src/view_models/startup/converter.rs`, shared correction command/editor (ADR 0066 task 008) |
| RSS vs ID3 vs MusicBrainz diff, `TrackContext` compare | `src/track_compare.rs` |
| `TrackContext`, `TagCompareResult`, `ImageBytes` — no GPUI | `src/metadata.rs` |
| Pure metadata derivation, `id3_edits_for_track_context` | `src/metadata_service.rs` |
| Download + tag + library-membership pipeline, shared conversion replacement | `src/subscribe_service.rs`, `src/subscribe_service/materialization.rs` (ADR 0066) |
| Session-owned conversion retry, original requests and explicit redownload | `src/application/conversion_recovery.rs`, existing download port/commands and capability recovery controls (ADR 0066) |
| Retained artifact identity, contained staging and cleanup | `src/track_compare/retained.rs`, `src/track_compare.rs` (ADR 0066) |
| `ensure_feed_in_db`, feed subscription glue | `src/feed_service.rs` |
| Library membership, `subscribe_then_append_to_playlist` | `src/library_service.rs` |
| Playlist CRUD and track append | `src/playlist_service.rs` |
| Stored Show cue, its entries, and the load, replace, and clear queries (ADR 0068 task 002) | `src/db/show_cue.rs`; migration registry and read contract in `src/db.rs` |
| Now-playing session state | `src/playback.rs` |
| mpv driver, IPC socket lifecycle | `src/playback_driver/` |
| Long-running playback owner (desktop/daemon) | `src/playback_owner.rs` |
| Show session writer lease between the desktop app and the CLI (ADR 0068 task 005) | `src/session_lease.rs`; desktop admission in `src/app/bootstrap.rs`, CLI writes in `src/cli.rs` |
| Isolated audition state and local file validation (ADR 0068) | `src/audition_owner.rs` |
| Audition commands and track sequence (ADR 0068) | `src/application/commands/audition.rs` |
| Isolated audition watch (ADR 0068) | `src/runtime/audition_polling.rs` |
| Audition labels, command availability and header style (ADR 0068, ADR 0124 Decision 5) | `src/view_models/audition.rs` |
| MusicBrainz query client | `src/musicbrainz.rs` |
| Track identity, local file binding | `src/track_identity.rs` |
| ID3 frame field types | `src/tag_field.rs` |
| RSS language value to ISO 639-2/T code (ADR 0080 Decision 13) | `src/language_code.rs` |
| GPUI library view (view code only) | `src/library.rs` |
| GPUI discover/search view (view code only) | `src/search.rs` |
| Top-level GPUI window, tab switching | `src/app.rs` |
| Platform shortcut modifier and typed keyboard/menu bindings | `src/app/keyboard.rs`, `src/app/menu.rs` (ADR 0067) |
| GPUI view composition helpers | `src/views.rs` |
| Feed inspector view | `src/ui_feed.rs` |
| Track inspector view | `src/ui_track.rs` |
| Shared UI helpers (status, layout) | `src/ui_common.rs` |
| GPUI context helpers | `src/ui_context.rs` |
| Theme + scrollbar | `src/ui/theme.rs` |
| Image/media cache helpers | `src/media/` |
| CLI commands | `src/cli.rs` |
| CLI debug JSON contracts | `src/debug_contracts.rs` |

### GPUI framework (`~/dev/vcs-codebases/github.com/zed-industries/zed/crates/gpui/`)

| What you need | File | Key lines |
|---------------|------|-----------|
| `Render` trait, `IntoElement`, `RenderOnce`, `ParentElement` | `src/element.rs` | 112–177 |
| `Entity<T>`, `WeakEntity<T>`, view creation | `src/view.rs` | 28–74 |
| Ownership & data-flow mental model (read this first) | `src/_ownership_and_data_flow.rs` | 1–139 |
| `Context<T>` — `notify`, `spawn`, `listener`, `observe`, `subscribe`, `emit` | `src/app/context.rs` | 19–260 |
| `Context<T>` — window callbacks, focus listeners, `on_action`, `spawn_in` | `src/app/context.rs` | 425–749 |
| `App` — `open_window`, `quit`, clipboard, displays | `src/app.rs` | 1071–1110 |
| `FocusHandle`, focus tab-index, `track_focus` | `src/window.rs` | 349–419 |
| `actions!` macro, `Action` trait, `build`, `name` | `src/action.rs` | 11–173 |
| Working focus + key-binding example | `examples/focus_visible.rs` | full file |
| Working entity + async example | `examples/testing.rs` | full file |
| Window open/close example | `examples/window.rs` | full file |

### gpui-component library (`~/dev/vcs-codebases/github.com/longbridge/gpui-component/`)

| What you need | File | Key lines |
|---------------|------|-----------|
| `gpui_component::init(cx)` — call at startup | `crates/ui/src/lib.rs` | 102–125 |
| `Root::new(view, window, cx)` — required window wrapper | `crates/ui/src/root.rs` | 27–89 |
| `cx.theme()` / `Theme::global` / `Theme::change` / token fields | `crates/ui/src/theme/mod.rs` | 24–180 |
| `Button` — variants, `primary()`, `ghost()`, `on_click` | `crates/ui/src/button/button.rs` | 39–260 |
| `ButtonGroup`, `DropdownButton`, `Toggle` | `crates/ui/src/button/` | — |
| `Input`, `InputState` | `crates/ui/src/input/input.rs` | 33–49 |
| `DataTable`, `TableState` | `crates/ui/src/table/data_table.rs` | 77–163 |
| `TableDelegate` trait — columns, rows, `render_td`, selection | `crates/ui/src/table/delegate.rs` | 16–230 |
| `List`, `ListState` | `crates/ui/src/list/list.rs` | 90–120 |
| `ListDelegate` trait — `items_count`, `render_item`, sections | `crates/ui/src/list/delegate.rs` | 10–171 |
| `Dialog` — `title`, `on_ok`, `on_cancel`, `window.close_dialog` | `crates/ui/src/dialog/dialog.rs` | 34–260 |
| `Sheet` / drawer — `window.open_sheet`, overlay dismiss | `crates/ui/src/sheet.rs` | 44–205 |
| `Sidebar`, `SidebarItem` | `crates/ui/src/sidebar/mod.rs` | 27–153 |
| Scrollable areas — `.overflow_scrollbar()` etc. | `crates/ui/src/scroll/scrollable.rs` | 13–208 |
| Full working example app | `examples/hello_world/src/main.rs` | full file |
| Full dialog + sheet example | `examples/dialog_overlay/src/main.rs` | full file |

## Build, Test, and Lint

```bash
cargo build                          # build the binary
cargo run                            # start the desktop UI
cargo test --lib                     # run all unit tests
cargo test --lib <module>::<test>    # run a single test
cargo clippy -- -D warnings          # lint (must pass clean)
cargo fmt -- --check                 # format check
```

Each ADR phase must pass all four checks above before proceeding.

## Architecture Overview

`hitit` is a single-binary Rust desktop app (GPUI frontend) with a small CLI surface. It is **not** a general-purpose media player or tag editor — it manages a MusicIndex-backed music library stored in a local SQLite database.

### Data sources (kept separate, not merged)

1. **RSS** — source-of-record for subscription import; stored in SQLite
2. **MusicIndex HTTP API** — discovery, feed/track detail hydration, `updated_at` freshness checks
3. **Embedded ID3 tags** — read/write on local MP3 files; other formats are downloaded but not fully editable
4. **MusicBrainz** — optional metadata enrichment via metadata queries (no fingerprinting)

### Module roles

| Module | Role |
|--------|------|
| `db.rs` | All SQLite schema, row types (`FeedRow`, `TrackRow`, `PlaybackSessionRow`), and queries |
| `config.rs` | `Config` struct, `~/.config/hitit/config.toml` read/write |
| `api.rs` | MusicIndex HTTP client |
| `rss/` | RSS fetch, parse, Podcasting 2.0 extensions |
| `audio_tags.rs` | ID3v2.4 read/write; `lofty` for non-MP3 formats |
| `audio_format.rs` | File-byte format detection |
| `track_compare.rs` | Side-by-side provenance diff (RSS vs ID3 vs MusicBrainz) |
| `metadata.rs` | `TrackContext`, `TagCompareResult` — must have **no GPUI imports** (ADR 0022) |
| `metadata_service.rs` | Pure metadata derivation: `id3_edits_for_track_context` |
| `subscribe_service.rs` | Canonical download + tag + library-membership pipeline |
| `feed_service.rs` | `ensure_feed_in_db`, feed subscription glue |
| `library_service.rs` | Library membership, `subscribe_then_append_to_playlist` |
| `playlist_service.rs` | Playlist CRUD and track append |
| `public_playlist_copy.rs` | Copy of a public playlist into a local playlist (ADR 0089 packet 010) |
| `playback.rs` / `playback_owner.rs` / `playback_driver/` | Now-playing session state and mpv integration |
| `library.rs` / `search.rs` | **GPUI view code only** — no domain logic (ADR 0022 in progress) |
| `ui_*.rs`, `ui/`, `views.rs`, `app.rs` | GPUI rendering helpers and top-level window |
| `cli.rs` | One-shot CLI commands; shares service modules with UI |

### Service boundary rules (ADR 0015 / ADR 0022)

- Service modules (`*_service.rs`, `db`, `api`, `musicbrainz`, `audio_tags`, `track_compare`, `rss`, `playback`) must **not** import `gpui` or `gpui_component`.
- Service modules must **not** import `library`, `search`, `app`, or any `ui_*` module.
- Service functions are **blocking**; the UI moves them off the foreground executor.
- `library.rs` and `search.rs` must contain only `*App` state structs, event handlers, `Render` impls, and async glue. Domain logic belongs in service modules.

## Key Conventions

### Provenance model

The app is **provenance-first**: RSS, ID3, and MusicBrainz values stay visible as separate columns in the compare view. Conflicts are surfaced, not auto-resolved. Never silently merge metadata sources.

### ID3 write boundary (ADR 0008)

All ID3v2.4 writes go through `audio_tags::apply_id3v24_edits`. Drag/drop staging is in-memory only. The write path is only called after an explicit operator action. Duplicate writes to the same effective ID3 target are treated as conflicts and must be resolved before apply.

### Schema migrations (ADR 0016)

New durable tables and columns must go through the migration registry in `db.rs` (monotonically increasing versions recorded in `schema_migrations`). The inline `CREATE TABLE IF NOT EXISTS` block initializes fresh databases; migrations handle existing ones. Both paths must be idempotent.

### Audio format handling

- Format is detected from **file bytes** after download, not from MIME type or URL extension alone.
- WAV downloads are silently re-encoded to FLAC via the `flac` CLI (`flac_path` config key or `$PATH`). If `flac` is absent, the WAV is kept and left untagged.
- The richest compare/edit workflows require MP3/ID3 files. Other formats may be stored locally but do not have symmetric tag-edit support.

### Enclosure selection priority

1. Primary source enclosure (when present)
2. First supported source enclosure
3. Track's direct enclosure URL

### File layout

```
<music_dir>/artists/<artist>/<feed-or-release>/<filename>
```

Path segments are sanitized for invalid characters, reserved names, and length.

### `metadata.rs` image handling (ADR 0022)

Cover art is carried as `ImageBytes { data: Vec<u8>, mime_type: String }` — not `Arc<gpui::Image>`. The UI layer converts at render-preparation time. Do not introduce `gpui::ImageFormat` or `SharedString` into `metadata.rs`.

### CLI JSON output

All CLI inspection commands output structured JSON and call the same non-UI service functions as the UI. Add new CLI commands only when the backing service exists.

### Playback session

`playback_sessions` is the authoritative now-playing state. Player adapters report transport facts (position, pause) into this model — they do not define metadata identity. One-shot CLI commands do not spawn or reuse mpv; that belongs to the long-running desktop/daemon owner.

## GPUI Reference

### Rendering model

`Render` is the core view trait. GPUI calls `render()` every frame, builds an element tree, lays it out, paints it, then drops the tree.

```rust
impl Render for MyView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().flex().gap_2().child("hello")
    }
}
```

### Entity / View system

A "view" is `Entity<T>` where `T: Render`. Entities are owned by `App`; all access goes through context methods.

```rust
// create
let view = cx.new(|cx| MyView::new(cx));

// update from outside
view.update(cx, |this, cx| {
    this.count += 1;
    cx.notify();   // triggers re-render
});
```

Use `cx.weak_entity()` / `WeakEntity<T>` in async closures and listeners — call `.upgrade()` before touching state to avoid dangling references.

### Context types

| Type | When you have it | Key methods |
|------|-----------------|-------------|
| `Context<T>` | Inside entity methods | `cx.notify()`, `cx.spawn()`, `cx.emit()`, `cx.listener()`, `cx.observe()`, `cx.subscribe()`, `cx.focus_handle()` |
| `App` | App-level callbacks | `cx.open_window()`, `cx.quit()` |
| `Window` | Render / event handlers | `window.focus()`, `window.open_sheet()`, `window.close_dialog()`, `window.remove_window()` |

`Context<T>` derefs to `App`, so app-level methods are always available inside entity methods.

### Element / layout system

`div()` is the primary building block. All style methods are fluent chains:

```rust
div()
    .flex()
    .flex_col()
    .gap_4()
    .p_2()
    .bg(cx.theme().background)
    .child(Label::new("title"))
    .children(items.iter().map(|i| render_item(i)))
```

`RenderOnce` is for stateless one-shot components that don't need to be retained as entities.

### Event handling

```rust
// inside render(), wire a closure back to self
.on_click(cx.listener(|this, _event, _window, cx| {
    this.count += 1;
    cx.notify();
}))
```

For entity-to-entity communication use `EventEmitter` + `cx.subscribe()`:

```rust
// define
impl EventEmitter<MyEvent> for MyView {}

// emit
cx.emit(MyEvent::Selected(id));

// subscribe in parent
cx.subscribe(&child_entity, |this, _child, event, cx| {
    // handle event
});
```

### Actions

```rust
actions!(my_app, [Confirm, Cancel]);

// bind keys (usually in main or app setup)
cx.bind_keys([KeyBinding::new("enter", Confirm, None)]);

// handle in render
div()
    .track_focus(&self.focus_handle)
    .on_action(cx.listener(Self::on_confirm))

fn on_confirm(&mut self, _: &Confirm, _window: &mut Window, cx: &mut Context<Self>) { ... }
```

### Async tasks

Keep service calls off the foreground executor. The standard pattern:

```rust
// in an event handler
cx.spawn(async move |this, mut cx| {
    // cx is AsyncContext here — cannot call notify directly
    let result = cx.background_executor()
        .spawn(async move { blocking_service_call() })
        .await;

    this.update(&mut cx, |view, cx| {
        view.result = result;
        cx.notify();
    }).ok();
})
.detach();
```

- `cx.spawn(...)` → entity-scoped, use `this.update(...)` to write back
- `cx.spawn_in(window, ...)` → window-scoped
- `cx.background_executor().spawn(...)` → pure background, no UI access

### Focus and keyboard

```rust
struct MyView { focus_handle: FocusHandle }

impl MyView {
    fn new(cx: &mut Context<Self>) -> Self {
        Self { focus_handle: cx.focus_handle() }
    }
}

impl Render for MyView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .track_focus(&self.focus_handle)
            // focus listeners
            .on_focus(cx.listener(|this, _, _, cx| { ... }))
    }
}

// to focus programmatically
window.focus(&self.focus_handle, cx);
```

### Window management

```rust
// open
let handle = cx.open_window(WindowOptions { .. }, |window, cx| {
    let view = cx.new(|cx| MyView::new(cx));
    cx.new(|cx| Root::new(view, window, cx))  // Root is required (see below)
});

// close from inside
window.remove_window();
```

---

## gpui-component Reference

### Required initialization

Call once at app startup before any component is used:

```rust
gpui_component::init(cx);
```

### Root wrapper — required

Every top-level window view must be wrapped in `Root`:

```rust
cx.open_window(opts, |window, cx| {
    let content = cx.new(|cx| MyApp::new(cx));
    cx.new(|cx| Root::new(content, window, cx))
});
```

`Root` manages dialog, sheet, and dock overlay layers. Without it, `Dialog` and `Sheet` will not render.

### Theme

```rust
// access current theme tokens in render
let bg = cx.theme().background;
let border = cx.theme().border;

// change theme mode
Theme::change(ThemeMode::Dark, None, cx);
```

Tokens include `.background`, `.foreground`, `.border`, `.sidebar`, `.table`, and family-specific palettes.

### Common components

All components use a **builder / method-chain** pattern and are `RenderOnce`:

```rust
// Button
Button::new("save").primary().label("Save").on_click(|_, _, _| { ... })
Button::new("del").ghost().icon(Icon::Trash).on_click(cx.listener(...))

// Input — requires an Entity<InputState>
let state = cx.new(|cx| InputState::new(window, cx));
Input::new(&state).placeholder("Search…").cleanable(true)

// DataTable — requires Entity<TableState<D>> where D: TableDelegate
DataTable::new(&table_state).stripe(true).bordered(true)

// Sidebar
Sidebar::new("main-sidebar")
    .header(...)
    .child(SidebarItem::new(...))
    .footer(...)
```

### Table delegate pattern

```rust
struct MyDelegate { rows: Vec<MyRow> }

impl TableDelegate for MyDelegate {
    fn columns_count(&self) -> usize { 3 }
    fn rows_count(&self) -> usize { self.rows.len() }
    fn column(&self, ix: usize) -> Arc<dyn TableColumn> { ... }
    fn render_td(&self, row: usize, col: usize, _window: &mut Window, cx: &mut App)
        -> impl IntoElement { ... }
}

// create state
let state = cx.new(|cx| TableState::new(Box::new(MyDelegate { .. }), window, cx));
```

### List delegate pattern

```rust
impl ListDelegate for MyDelegate {
    fn items_count(&self, _section: usize, _cx: &App) -> usize { self.items.len() }
    fn render_item(&self, ix: IndexPath, _window: &mut Window, _cx: &mut App)
        -> Option<impl IntoElement> { Some(div().child(self.items[ix.item].clone())) }
}

let state = cx.new(|cx| ListState::new(Box::new(MyDelegate { .. }), window, cx));
```

### Dialog

```rust
// open a dialog — Root must be present
Dialog::new(cx)
    .title("Confirm")
    .child(Label::new("Are you sure?"))
    .on_ok(|window, cx| {
        // return true to close, false to keep open
        true
    })
    .open(window, cx);

// close manually
window.close_dialog(cx);
```

### Sheet / drawer

```rust
window.open_sheet(cx, |sheet, window, cx| {
    sheet.title("Details").child(MyDetailView::new(cx))
});
```
