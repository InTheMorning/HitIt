//! ADR 0097 task 005: the sheets, dialogs, menus and popovers at both widths.

use std::{cell::Cell, rc::Rc};

use gpui::{
    anchored, div, point, px, size, AnyElement, AppContext, Context, Entity, IntoElement,
    ParentElement, Pixels, Render, ScrollHandle, Styled, Window,
};
use gpui_component::menu::PopupMenu;

use super::{assert_known_faults, init, top_app, KnownFault, TopApp, LONG_TITLE, WIDTHS};
use crate::ui::composites::confirmation_dialog::{
    open_confirmation_dialog, ConfirmationDialogDisplay, ConfirmationDialogHandlers,
};
use crate::ui::composites::maintenance_page::PageMenu;
use crate::ui::composites::playlist_popover::{
    AddToPlaylistDisplay, AddToPlaylistPopover, PlaylistOption, PlaylistOptionDisplay,
};
use crate::ui::composites::search_field_list::SearchFieldList;
use crate::ui::composites::track_row_menu::{
    row_menu_state, track_row_menu_items, track_row_pointer_menu, TrackRowMenuHandlers,
};
use crate::ui::layouts::WINDOW_HEIGHT;
use crate::ui::primitives::{fit_probe, ContextMenu, ContextMenuScope};
use crate::view_models::release_page::{TrackRowMenuFacts, TrackRowMenuVm, TrackRowRemoveLabel};
use crate::view_models::search_field_list::{FieldListOpening, FieldListState, FieldListVm};
use crate::view_models::search_field_values::FieldValueRows;
use crate::view_models::workspace::{
    FrameNavigationEntry, NavigationPathStart, ReleaseKey, TrackKey,
};

#[derive(Clone, Copy)]
enum Surface {
    Inspect,
    Tags,
    DeletePlaylist,
    RemoveEverywhere,
    RemoveTrack,
    RemoveRelease,
    RemoveSelection,
    DeleteSearch,
    Defaults,
    DeleteCached,
    ClearCue,
    CopyPlaylist,
    Playlist,
    Row(Row),
    Search(&'static str),
    SearchError,
    PageMenu(Page),
    Menu(Menu),
    MusicBrainz,
    StudioAll,
    StudioEdit(bool),
    StudioConfirm(crate::view_models::show::studio::StudioShowAction),
}

#[derive(Clone, Copy)]
enum Row {
    Release,
    Track,
    Playlist,
    Entry,
    Pointer,
}

#[derive(Clone, Copy)]
enum Menu {
    TabBar,
    Sort,
    Search,
    Release,
    Track,
    Event,
    More,
    StudioFeeds,
    Remove,
    Copy,
}

#[derive(Clone, Copy)]
enum Page {
    Diagnostics,
    Recovery,
    Database,
}

struct SheetCase {
    name: &'static str,
    open: fn(&Entity<Host>, &mut gpui::VisualTestContext),
}

macro_rules! sheet {
    ($name:literal, $surface:expr $(, $click:literal)*) => {
        SheetCase { name: $name, open: |host, window| {
            window.update(|window, cx| host.update(cx, |host, cx| host.open($surface, window, cx)));
            window.run_until_parked();
            $(click(window, $click);)*
        } }
    };
}

// musicindex ADR 0077 R-SHEET-2 item 2: each new sheet goes into this list in the same commit
const SHEETS: &[SheetCase] = &[
    sheet!("Inspect Sources", Surface::Inspect),
    sheet!("Update File Tags", Surface::Tags),
    sheet!("Delete Playlist, row", Surface::DeletePlaylist),
    sheet!("Delete Playlist, page", Surface::DeletePlaylist),
    sheet!("Remove from All Playlists", Surface::RemoveEverywhere),
    sheet!("Remove from Library, track", Surface::RemoveTrack),
    sheet!("Remove from Library, release", Surface::RemoveRelease),
    sheet!("Remove the selection", Surface::RemoveSelection),
    sheet!("Delete Saved Search, row", Surface::DeleteSearch),
    sheet!("Delete Saved Search, page", Surface::DeleteSearch),
    sheet!("Use Defaults", Surface::Defaults),
    sheet!("Delete cached file", Surface::DeleteCached),
    sheet!("Clear the Show Cue", Surface::ClearCue),
    sheet!("All Live Items", Surface::StudioAll),
    sheet!("Prepare Live Item", Surface::StudioEdit(false)),
    sheet!("Edit Live Item", Surface::StudioEdit(true)),
    sheet!(
        "Start in Studio",
        Surface::StudioConfirm(crate::view_models::show::studio::StudioShowAction::Start)
    ),
    sheet!(
        "End in Studio",
        Surface::StudioConfirm(crate::view_models::show::studio::StudioShowAction::End)
    ),
    sheet!(
        "Delete live item",
        Surface::StudioConfirm(crate::view_models::show::studio::StudioShowAction::Delete)
    ),
    sheet!("Copy Public Playlist", Surface::CopyPlaylist),
    sheet!("Search field list, fields", Surface::Search("")),
    sheet!("Search field list, matching fields", Surface::Search("art")),
    sheet!("Search field list, error", Surface::SearchError),
    sheet!("MusicBrainz release picker", Surface::MusicBrainz),
    // Release, track, singles group and list bars use this shared popover.
    sheet!(
        "Add to playlist, list",
        Surface::Playlist,
        "fit-playlist-btn"
    ),
    sheet!(
        "Add to playlist, create",
        Surface::Playlist,
        "fit-playlist-btn",
        "pl-new"
    ),
    sheet!(
        "Add to playlist, long list",
        Surface::Playlist,
        "fit-playlist-btn"
    ),
    // ADR 0093 replaced the Settings group menu with a tab row.
    sheet!(
        "Page selector, Diagnostics",
        Surface::PageMenu(Page::Diagnostics),
        "fit-page-trigger"
    ),
    sheet!(
        "Page selector, Recovery",
        Surface::PageMenu(Page::Recovery),
        "fit-page-trigger"
    ),
    sheet!(
        "Page selector, database task",
        Surface::PageMenu(Page::Database),
        "fit-page-trigger"
    ),
    sheet!(
        "Menu, tab bar More",
        Surface::Menu(Menu::TabBar),
        "shell-tab-bar-more-trigger"
    ),
    sheet!(
        "Menu, list sort",
        Surface::Menu(Menu::Sort),
        "list-sort-trigger"
    ),
    sheet!(
        "Menu, saved search row",
        Surface::Menu(Menu::Search),
        "music-search-saved-search-1-menu-trigger"
    ),
    sheet!(
        "Menu, release page",
        Surface::Menu(Menu::Release),
        "album-page-menu-1-trigger"
    ),
    sheet!(
        "Menu, track page",
        Surface::Menu(Menu::Track),
        "index-track-page-menu-fit-index-feed-trigger"
    ),
    sheet!(
        "Menu, Show event picker",
        Surface::Menu(Menu::Event),
        "show-event-picker-trigger"
    ),
    sheet!(
        "Menu, Show feed",
        Surface::Menu(Menu::StudioFeeds),
        "studio-show-feed-trigger"
    ),
    sheet!(
        "Menu, Show More",
        Surface::Menu(Menu::More),
        "show-event-actions-trigger"
    ),
    sheet!(
        "Menu, Remove",
        Surface::Menu(Menu::Remove),
        "fit-menu-trigger"
    ),
    sheet!("Menu, selected text Copy", Surface::Menu(Menu::Copy)),
    sheet!(
        "Menu, release row",
        Surface::Row(Row::Release),
        "fit-menu-trigger"
    ),
    sheet!(
        "Menu, track row",
        Surface::Row(Row::Track),
        "fit-menu-trigger"
    ),
    sheet!(
        "Menu, playlist row",
        Surface::Row(Row::Playlist),
        "fit-menu-trigger"
    ),
    sheet!(
        "Menu, playlist entry row",
        Surface::Row(Row::Entry),
        "fit-menu-trigger"
    ),
    sheet!("Menu, right-click row", Surface::Row(Row::Pointer)),
    sheet!(
        "Row menu, Add to Playlist",
        Surface::Row(Row::Track),
        "fit-menu-trigger",
        "fit-row-menu:AddToPlaylist"
    ),
    sheet!(
        "Row menu, New Playlist",
        Surface::Row(Row::Track),
        "fit-menu-trigger",
        "fit-row-menu:AddToPlaylist",
        "pl-new"
    ),
];

struct Host {
    app: Entity<TopApp>,
    surface: Option<Surface>,
    native_menu: Option<Entity<PopupMenu>>,
    playlist_count: usize,
    search_bounds: Rc<Cell<Option<gpui::Bounds<Pixels>>>>,
    field_bottom: Rc<Cell<Option<Pixels>>>,
}

fn playlists(count: usize) -> Vec<PlaylistOption> {
    (0..count)
        .map(|index| {
            PlaylistOption::new(PlaylistOptionDisplay {
                id: i64::try_from(index).expect("small fixture id"),
                name: format!("{LONG_TITLE} {index}").into(),
                a11y_label: format!("Add to playlist {LONG_TITLE} {index}").into(),
            })
        })
        .collect()
}

impl Host {
    fn open(&mut self, surface: Surface, window: &mut Window, cx: &mut Context<Self>) {
        self.surface = Some(surface);
        match surface {
            Surface::Inspect => self.app.update(cx, |app, cx| {
                app.library.update(cx, |library, cx| library.open_inspect_sources_sheet(window, cx));
            }),
            Surface::DeletePlaylist => crate::ui::shells::playlist_delete_confirmation::open_playlist_delete_dialog(
                window, cx, crate::view_models::library::playlist_delete_confirmation(LONG_TITLE, 3), |_, _| {}),
            Surface::DeleteSearch => crate::ui::shells::saved_search_delete_confirmation::open_saved_search_delete_dialog(
                window, cx, crate::view_models::search_results::delete_saved_search_confirmation(LONG_TITLE), |_, _| {}),
            Surface::Defaults => crate::ui::shells::settings_defaults_confirmation::open_use_defaults_dialog(
                window, cx, crate::view_models::settings::use_defaults_confirmation(), |_, _, _| {}),
            Surface::DeleteCached => self.app.update(cx, |app, cx| {
                app.confirm_cached_delete(&crate::view_models::cached_files::CachedFileAction::Delete {
                    path: "/cache/track.flac".into(), title: LONG_TITLE.into(),
                }, window, cx);
            }),
            Surface::RemoveEverywhere => crate::ui::shells::playlist_removal_confirmation::open_remove_from_all_playlists_dialog(
                window, cx, crate::view_models::playlist_rss_check::remove_from_all_playlists_confirmation(
                    LONG_TITLE, &[(1, LONG_TITLE.to_owned()), (2, LONG_TITLE.to_owned()), (3, LONG_TITLE.to_owned())]), |_, _| {}),
            Surface::RemoveTrack | Surface::RemoveRelease => crate::ui::shells::library_removal_confirmation::open_library_removal_confirmation_dialog(
                window, cx, crate::view_models::library_removal::LibraryRemovalConfirmationDisplay {
                    title: if matches!(surface, Surface::RemoveTrack) { "Remove Track from Library?" } else { "Remove Feed from Library?" },
                    message: format!("{LONG_TITLE} is in 3 playlists."),
                    cancel_button_id: "library-removal-cancel", cancel_label: "Cancel",
                    cancel_a11y_label: "Cancel removal", remove_button_id: "library-removal-confirm",
                    remove_label: "Remove", remove_a11y_label: "Remove from Library",
                }, |_, _| {}, |_, _| {}),
            Surface::RemoveSelection => crate::ui::shells::library_removal_confirmation::open_selection_removal_confirmation_dialog(
                window, cx, crate::view_models::library_removal::SelectionRemovalConfirmationDisplay {
                    title: "Remove 3 tracks from the Library?".into(),
                    items: (0..3).map(|_| crate::view_models::library_removal::SelectionRemovalItemDisplay {
                        title: LONG_TITLE.into(), impact_message: "This track is in 3 playlists.".into(),
                        referring_playlists: vec![LONG_TITLE.into(); 3],
                    }).collect(),
                    cancel_button_id: "selection-removal-cancel", cancel_label: "Cancel",
                    cancel_a11y_label: "Cancel removal", remove_button_id: "selection-removal-confirm",
                    remove_label: "Remove", remove_a11y_label: "Remove the selection",
                }, |_, _| {}, |_, _| {}),
            Surface::Tags => {
                use crate::ui::shells::tag_update_confirmation::{open_tag_update_confirmation_dialog, TagUpdateDialogHandlers};
                use crate::view_models::tag_update::{TagUpdateFileDisplay, TagUpdatePopupDisplay};
                open_tag_update_confirmation_dialog(window, cx, TagUpdatePopupDisplay {
                    title: "Update 3 files".into(), message: "Review each change before the write.".into(),
                    cancel_button_id: "tag-cancel", cancel_label: "Cancel", cancel_a11y_label: "Cancel the tag write",
                    confirm_button_id: "tag-confirm", confirm_label: "Write Tags", confirm_a11y_label: "Write tags to 3 files".into(),
                    confirm_enabled: true, skipped: None,
                    files: (0..3).map(|_| TagUpdateFileDisplay { title: LONG_TITLE.into(), album: Some(LONG_TITLE.into()), lines: Vec::new(), mark: None, check: None }).collect(),
                }, |_| None, TagUpdateDialogHandlers {
                    check: Box::new(|_, _| {}), toggle_skipped: Box::new(|_| {}),
                    confirm: Box::new(|_, _| {}), cancel: Box::new(|_, _| {}),
                });
            }
            Surface::ClearCue => open_confirmation_dialog(window, cx, ConfirmationDialogDisplay {
                title: "Clear the Show cue?".into(), message: "This removes the stored cue.".into(),
                cancel_button_id: "show-clear-cancel".into(), cancel_label: "Cancel".into(), cancel_a11y_label: "Keep the Show Cue".into(),
                confirm_button_id: "show-clear-confirm".into(), confirm_label: "Clear".into(), confirm_a11y_label: "Clear the Show Cue".into(),
                destructive: true, selection_error: None, confirm_state: crate::view_models::form_field::FormSubmitState::On, items: Vec::new(), section: None, form: None,
            }, ConfirmationDialogHandlers::new(|_, _| {}, |_, _| {})),
            Surface::CopyPlaylist => self.app.update(cx, |app, cx| app.library.update(cx, |library, cx| {
                library.open_public_playlist_copy_dialog("fit-public-playlist", LONG_TITLE, window, cx);
            })),
            Surface::StudioEdit(editing) => self.app.update(cx, |app, cx| {
                put_studio_show(app, if editing { "pending" } else { "" });
                if editing {
                    app.studio_show.items[0].fields.end = Some("2026-12-08T14:00:00Z".into());
                    app.studio_show.items[0].fields.value = Some(crate::broadcast::studio::LiveItemValue {
                        value_type: Some("lightning".into()), method: Some("lnaddress".into()),
                        recipients: vec![crate::broadcast::studio::LiveRecipient {
                            name: Some(LONG_TITLE.into()), address: Some("a".repeat(66)),
                            recipient_type: Some("node".into()), split: Some("1".into()), ..Default::default()
                        }], ..Default::default()
                    });
                }
                let guid = editing.then(|| app.studio_show.items[0].guid.clone());
                app.open_studio_edit_with_part(guid.as_deref(), None, window, cx);
            }),
            Surface::StudioAll => self.app.update(cx, |app, cx| {
                put_studio_show(app, "pending");
                app.open_studio_all(window, cx);
            }),
            Surface::StudioConfirm(action) => self.app.update(cx, |app, cx| {
                put_studio_show(app, if action == crate::view_models::show::studio::StudioShowAction::End { "live" } else { "pending" });
                let guid = app.studio_show.items[0].guid.clone();
                app.studio_show_action(action, Some(&guid), window, cx);
            }),
            Surface::MusicBrainz => {
                self.native_menu = Some(PopupMenu::build(window, cx, |menu, _, _| {
                    crate::ui::composites::musicbrainz_panel::release_picker_menu(menu, &(0..3).map(|_| {
                        crate::view_models::musicbrainz_panel::MusicBrainzCandidateOptionVm { label: LONG_TITLE.into(), selected: false }
                    }).collect::<Vec<_>>(), None)
                }));
            }
            _ => {}
        }
        cx.notify();
    }

    #[expect(
        clippy::too_many_lines,
        reason = "The inventory reuses each production menu builder."
    )]
    fn menu_content(&self, menu: Menu, cx: &mut Context<Self>) -> AnyElement {
        use crate::ui::primitives::{ContextMenuItem, ContextMenuItemDisplay, PointerContextMenu};
        match menu {
            Menu::TabBar => {
                use crate::view_models::sidebar::{SidebarCounts, SidebarVm, TabBarVm};
                let sidebar = SidebarVm::new(SidebarCounts::default(), None);
                crate::ui::composites::tab_bar::render_tab_bar(
                    &TabBarVm::new(&sidebar),
                    Vec::new(),
                    |_, _, _| {},
                )
            }
            Menu::Sort => {
                use crate::view_models::list_page::{ListPageHeadVm, ListPageKey, ListPageState};
                let key = ListPageKey::Releases;
                let mut display =
                    ListPageHeadVm::new(key, ListPageState::default_for(key), Some(3), None)
                        .sort
                        .expect("the release list has sorts");
                display.id = "list-sort";
                crate::ui::composites::list_page_head::sort_menu(display, None, false)
            }
            Menu::Release => self.app.update(cx, |app, cx| {
                app.library.update(cx, |library, _| {
                    let facts = library.fit_release_page_facts();
                    let actions = crate::view_models::release_page::release_page_vm(&facts).actions;
                    let dispatch: crate::ui::shells::release_page::ReleasePageDispatch =
                        Rc::new(|_, _, _| {});
                    crate::ui::shells::release_page::render_release_page_menu(
                        &actions.menu,
                        &actions.menu_id,
                        &dispatch,
                    )
                })
            }),
            Menu::Track => {
                let facts = crate::view_models::track_page::TrackPageFacts::from_index_track(
                    crate::library::fit_fixtures::index_track_view(),
                    Some(&crate::library::fit_fixtures::index_feed_view()),
                );
                let vm = crate::view_models::track_page::track_page_vm(&facts);
                let dispatch: crate::ui::shells::track_page::TrackPageDispatch =
                    Rc::new(|_, _, _| {});
                crate::ui::shells::track_page::render_track_page_menu(&vm.actions, true, &dispatch)
            }
            Menu::Search => self.app.update(cx, |app, cx| {
                app.library.update(cx, |_, cx| {
                    use crate::view_models::{
                        search_page::SearchPageVm,
                        search_results::{SavedSearch, SavedSearchId},
                    };
                    let vm = SearchPageVm::new(
                        &[SavedSearch {
                            id: SavedSearchId(1),
                            name: LONG_TITLE.into(),
                            query: LONG_TITLE.into(),
                        }],
                        None,
                    );
                    crate::ui::shells::library::search_page_list::saved_search_row_menu(
                        &vm.rows()[0],
                        cx,
                    )
                })
            }),
            Menu::Remove => crate::ui::composites::remove_menu::remove_menu(
                "fit-menu",
                "Remove…",
                "Remove items",
                ["Remove from Library…", "Remove from playlist"]
                    .into_iter()
                    .enumerate()
                    .map(
                        |(index, label)| crate::ui::composites::remove_menu::RemoveMenuItem {
                            id: format!("remove-{index}").into(),
                            label: label.into(),
                            a11y_label: label.into(),
                            disabled: false,
                            on_select: None,
                        },
                    ),
            )
            .into_any_element(),
            Menu::Copy => {
                let action = crate::view_models::text_selection::TextSelection {
                    anchor: 0,
                    head: LONG_TITLE.len(),
                }
                .copy_action(LONG_TITLE);
                PointerContextMenu::new(
                    "selection-context-menu",
                    point(px(20.), px(120.)),
                    cx.focus_handle(),
                    |_, _| {},
                )
                .item(ContextMenuItem::new(ContextMenuItemDisplay {
                    id: action.id.into(),
                    label: action.label.into(),
                    a11y_label: action.a11y_label.into(),
                    destructive: false,
                    disabled: action.availability.disabled(),
                }))
                .into_any_element()
            }
            Menu::StudioFeeds => {
                let display = self.app.update(cx, |app, _| {
                    put_studio_show(app, "pending");
                    app.studio_show_display().unwrap()
                });
                crate::ui::composites::show_detail_panel::render_studio_show(
                    display,
                    &crate::ui::composites::show_detail_panel::ShowDetailPanelSlots::new(),
                    cx,
                )
                .into_any_element()
            }
            Menu::Event | Menu::More => {
                crate::ui::composites::show_detail_panel::render_event_detail(
                    event_section(),
                    &crate::ui::composites::show_detail_panel::ShowDetailPanelSlots::new(),
                    cx,
                )
                .into_any_element()
            }
        }
    }

    fn search_list(&self, query: &str) -> AnyElement {
        SearchFieldList::new(
            FieldListVm::build_with(
                query,
                query.len()..query.len(),
                &FieldListState {
                    opening: FieldListOpening::Open,
                    focused: true,
                    ..FieldListState::default()
                },
                &FieldValueRows::EMPTY,
                musicindex_search::plan::PlanOptions::default(),
            )
            .expect("the field list is open"),
            ScrollHandle::default(),
            Rc::clone(&self.search_bounds),
            Rc::clone(&self.field_bottom),
        )
        .into_any_element()
    }

    fn content(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        match self.surface {
            Some(Surface::Playlist) => AddToPlaylistPopover::new(AddToPlaylistDisplay {
                id: "fit-playlist".into(),
                playlists: playlists(self.playlist_count),
                trigger_label: "Add to playlist".into(),
                trigger_a11y_label: "Add to playlist".into(),
                new_playlist_a11y_label: "New Playlist".into(),
                back_a11y_label: "Back".into(),
                create_a11y_label: "Create and add".into(),
            })
            .on_create(|_, _, _| {})
            .into_any_element(),
            Some(Surface::Row(row)) => {
                let menu = if matches!(row, Row::Release) {
                    self.app.update(cx, |app, cx| {
                        app.library
                            .update(cx, |library, _| library.fit_release_row_menu())
                    })
                } else {
                    row_menu(row)
                };
                let state = row_menu_state(&menu.id, window, cx);
                let items = track_row_menu_items(
                    &menu,
                    &Rc::new(playlists(3)),
                    &TrackRowMenuHandlers {
                        action: Rc::new(|_, _, _| {}),
                        select_playlist: Rc::new(|_, _, _| {}),
                        create_playlist: Rc::new(|_, _, _| {}),
                    },
                    &state,
                );
                if matches!(row, Row::Pointer) {
                    track_row_pointer_menu(
                        &menu,
                        point(px(20.), px(120.)),
                        cx.focus_handle(),
                        items,
                        &state,
                    )
                    .into_any_element()
                } else {
                    ContextMenu::new("fit-menu", ContextMenuScope::TrackList, "Row actions")
                        .items(items)
                        .into_any_element()
                }
            }
            Some(Surface::Menu(menu)) => self.menu_content(menu, cx),
            Some(Surface::Search(query)) => self.search_list(query),
            Some(Surface::SearchError) => {
                use crate::view_models::search_query::{QueryFieldName, QUERY_FIELDS};
                let token = QUERY_FIELDS
                    .iter()
                    .find(|field| field.name == QueryFieldName::Kind)
                    .expect("the shared field table has Kind")
                    .token;
                self.search_list(&format!("{token}wrong"))
            }
            Some(Surface::PageMenu(page)) => {
                use crate::view_models::{
                    maintenance::RecoveryPage, settings::SettingsVm,
                    startup::database::DatabaseTask,
                };
                match page {
                    Page::Diagnostics => PageMenu::new(
                        "fit-page",
                        SettingsVm::DIAGNOSTIC_MENU,
                        self.app.read(cx).settings.diagnostic_navigation(),
                        Rc::new(|_, _, _| {}),
                    )
                    .into_any_element(),
                    Page::Recovery => PageMenu::new(
                        "fit-page",
                        RecoveryPage::MENU_LABEL,
                        RecoveryPage::Startup.choices(),
                        Rc::new(|_, _, _| {}),
                    )
                    .into_any_element(),
                    Page::Database => PageMenu::new(
                        "fit-page",
                        "Choose database task",
                        DatabaseTask::Check.choices(),
                        Rc::new(|_, _, _| {}),
                    )
                    .into_any_element(),
                }
            }
            Some(Surface::MusicBrainz) => anchored()
                .position(point(px(20.), px(120.)))
                .snap_to_window_with_margin(px(8.))
                .child(fit_probe::overlay_layer(
                    "musicbrainz-menu",
                    self.native_menu.clone().expect("the native menu is open"),
                ))
                .into_any_element(),
            _ => div().into_any_element(),
        }
    }
}

fn event_input() -> crate::view_models::show::EventSectionInput {
    use crate::view_models::show::{
        EventCommandFeedback, EventRegistryInput, EventSectionInput, EventSelectionInput,
        EventState, EventTargetListInput,
    };
    let events: Vec<_> = (0..3)
        .map(|index| EventSelectionInput {
            show_feed_guid: None,
            kind: crate::view_models::show::EventKind::Created,
            created_at: 0,
            last_checked_at: None,
            label: Some(LONG_TITLE.into()),
            event_id: format!("fit-event-{index}"),
            endpoint: "https://example.invalid".into(),
            token_path: "/fit-check/event.token".into(),
            state: EventState::Live,
            token_file_missing: false,
        })
        .collect();
    EventSectionInput {
        publisher_instance: String::new(),
        liveness_confirmed: false,
        registry: EventRegistryInput {
            selected_id: Some("fit-event-0".into()),
            events: events.clone(),
            ..EventRegistryInput::default()
        },
        context: "fit-check".into(),
        request: 1,
        feedback: EventCommandFeedback::default(),
        selected_event: Some(events[0].clone()),
        targets: EventTargetListInput::Unknown,
        attach_target_name: LONG_TITLE.into(),
        remote_host: false,
    }
}

fn event_section() -> crate::view_models::show::EventSectionDisplay {
    use crate::view_models::show::{ShowLogPaneDisplay, ShowPageVm};
    let input = event_input();
    ShowPageVm::from_queue_publisher_readiness_and_event(
        crate::view_models::queue_now_playing::QueueNowPlayingPageVm::builder().build(),
        None,
        ShowLogPaneDisplay::closed(),
        None,
        Some(&input),
    )
    .publisher
    .expect("the event section")
    .event
    .expect("the event display")
}

fn row_menu(row: Row) -> TrackRowMenuVm {
    if matches!(row, Row::Playlist) {
        return crate::view_models::library::playlist_row_menu_with_moves(
            1, LONG_TITLE, true, true,
        );
    }
    let mut facts = TrackRowMenuFacts::new("fit-row", LONG_TITLE, false);
    facts.add_to_playlist = true;
    facts.download = true;
    facts.inspect_sources = true;
    facts.remove = Some(TrackRowRemoveLabel::RemoveFromLibrary);
    if matches!(row, Row::Entry) {
        facts.move_up = true;
        facts.move_down = true;
        facts.remove_from_playlist = true;
    }
    TrackRowMenuVm::project(&facts).expect("the track has actions")
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = self.content(window, cx);
        let tab_bar = matches!(self.surface, Some(Surface::Menu(Menu::TabBar)));
        let page = (!tab_bar).then(|| self.app.clone());
        let left = if tab_bar { px(0.) } else { px(20.) };
        let width = window.viewport_size().width - left * 2.;
        div()
            .size_full()
            .font_family(crate::ui::fonts::FIGTREE_FAMILY)
            .children(page)
            .child(
                div()
                    .absolute()
                    .left(left)
                    .top(px(120.))
                    .w(width)
                    .child(content),
            )
    }
}

fn click(window: &mut gpui::VisualTestContext, id: &'static str) {
    let bounds = window
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("The overlay control {id} did not draw."));
    window.simulate_click(bounds.center(), gpui::Modifiers::default());
    window.run_until_parked();
}

fn overlay_faults(width: Pixels, case: &SheetCase) -> Vec<String> {
    let mut cx = fit_probe::figtree_test_context();
    cx.update(|cx| {
        init(cx);
        // Measure the final panel position, without an entrance animation.
        cx.set_reduce_motion(true);
    });
    let (host, window) = cx.add_window_view(|window, cx| {
        let app = cx.new(|cx| top_app(window, cx));
        let host = cx.new(|_| Host {
            app,
            surface: None,
            native_menu: None,
            search_bounds: Rc::default(),
            field_bottom: Rc::default(),
            playlist_count: if case.name.ends_with("long list") {
                30
            } else {
                3
            },
        });
        gpui_component::Root::new(host, window, cx)
    });
    window.simulate_resize(size(width, WINDOW_HEIGHT));
    window.run_until_parked();
    let host = window.update(|_, cx| {
        host.read(cx)
            .view()
            .clone()
            .downcast::<Host>()
            .expect("the host view")
    });
    window.update(|_, cx| {
        host.update(cx, |host, cx| {
            host.app.update(cx, |app, cx| {
                app.library
                    .update(cx, |library, _| library.load_fit_fixtures());
                app.open_music_page(
                    &FrameNavigationEntry::Track(TrackKey {
                        release: Some(ReleaseKey::LibraryFeed(1)),
                        item_guid: "fit-track-1".into(),
                    }),
                    NavigationPathStart::NewPath,
                    cx,
                );
                app.track_page_source =
                    Some(crate::view_models::workspace::TrackPageSource::Library { track_id: 1 });
                app.library.update(cx, |library, cx| {
                    library.select_track(&crate::library::fit_fixtures::fit_track_row(1), cx);
                });
            });
        });
    });
    window.run_until_parked();
    (case.open)(&host, window);
    if case.name.ends_with(", create") || case.name == "Row menu, New Playlist" {
        click(window, "pl-name-field");
        window.simulate_input(LONG_TITLE);
        window.run_until_parked();
    }
    fit_probe::clear();
    window.update(|window, cx| {
        let _ = window.draw(cx);
    });
    if let Some(bounds) = host.read_with(window, |host, _| host.search_bounds.get()) {
        fit_probe::record_overlay_panel("search-field-list", bounds, size(width, WINDOW_HEIGHT));
    }
    let (count, mut faults) = fit_probe::overlay_results();
    let panels = fit_probe::overlay_bounds();
    let mut bounds: Vec<_> = panels.into_iter().map(|(_, bounds)| bounds).collect();
    bounds.sort_by(|a, b| f32::from(a.size.width).total_cmp(&f32::from(b.size.width)));
    bounds.dedup();
    assert!(
        !bounds.is_empty(),
        "{}: the overlay recorded no panel probe.",
        case.name
    );
    assert!(
        count > 0,
        "{}: the overlay recorded no content probe.",
        case.name
    );
    for bounds in bounds {
        faults.extend(fit_probe::sheet_faults(
            case.name,
            bounds,
            size(width, WINDOW_HEIGHT),
        ));
    }
    faults.sort();
    faults.dedup();
    cx.quit();
    faults
}

#[test]
fn adr_0097_the_overlays_fit_at_the_two_widths() {
    let mut failures = Vec::new();
    for width in WIDTHS {
        for case in SHEETS {
            let context = format!("{}, {} px", case.name, f32::from(width));
            failures.extend(
                overlay_faults(width, case)
                    .into_iter()
                    .map(|fault| format!("{context}:\n{fault}")),
            );
        }
    }
    assert_known_faults(failures, &known_faults());
}

/// Task 011 owns these faults. A new fault or a removed fault fails the test.
fn known_faults() -> Vec<KnownFault> {
    const OWNER: &str = "docs/tasks/adr-0097-task-011-overlay-content-and-window-margins-fit.md";
    KNOWN_FAULTS
        .iter()
        .flat_map(|(context, fragments)| {
            fragments.iter().map(move |fragment| KnownFault {
                context: (*context).to_owned(),
                fragment: (*fragment).to_owned(),
                owner: OWNER,
            })
        })
        .collect()
}

const KNOWN_FAULTS: &[(&str, &[&str])] = &[
    ("All Live Items, 390 px", &[
        "musicindex ADR 0065 R-FIT-3: at 390 px \"Supercalifragilisticexpialidociousness40\" overflows its area",
        "musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts \"Delete…\"",
        "musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts \"Edit…\"",
        "musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts \"Refresh\"",
        "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"Delete…\" enters the window margin of 16 px.",
        "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"Edit…\" enters the window margin of 16 px.",
        "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"Refresh\" enters the window margin of 16 px.",
        "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"Supercalifragilisticexpialidociousness40\" enters the window margin of 16 px.",
        "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"All Live Items\" enters the window margin of 16 px.",
        "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"All Live Items\" is 448 px wide, and the window allows 358 px.",
    ]),
    ("Delete cached file, 390 px", &[
        "musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts \"You cannot undo this. To use the music again, download it again.\"",
        "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"You cannot undo this. To use the music again, download it again.\" enters the window margin of 16 px.",
        "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Delete cached file\" enters the window margin of 16 px.",
        "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Delete cached file\" is 448 px wide, and the window allows 358 px.",
    ]),
    ("Start in Studio, 390 px", &[
        "musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts \"Studio announces \"Supercalifragilisticexpialidociousness40\" as live to podcast apps.\"",
        "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"Studio announces \"Supercalifragilisticexpialidociousness40\" as live to podcast apps.\" enters the window margin of 16 px.",
        "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Start in Studio\" enters the window margin of 16 px.",
        "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Start in Studio\" is 448 px wide, and the window allows 358 px.",
    ]),
    ("End in Studio, 390 px", &[
        "musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts \"\"Supercalifragilisticexpialidociousness40\" ends in Studio. It cannot go live again.",
        "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"\"Supercalifragilisticexpialidociousness40\" ends in Studio. It cannot go live again.",
        "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"End in Studio\" enters the window margin of 16 px.",
        "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"End in Studio\" is 448 px wide, and the window allows 358 px.",
    ]),
    ("Delete live item, 390 px", &[
        "musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts \"Delete the live item \"Supercalifragilisticexpialidociousness40\" from Supercalifragilisticexpialidociousness40? Studio deletes it from the feed. You cannot undo this.\"",
        "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"Delete the live item \"Supercalifragilisticexpialidociousness40\" from Supercalifragilisticexpialidociousness40? Studio deletes it from the feed. You cannot undo this.\" enters the window margin of 16 px.",
        "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Delete live item\" enters the window margin of 16 px.",
        "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Delete live item\" is 448 px wide, and the window allows 358 px.",
    ]),
    ("Menu, Show feed, 390 px", &[
        "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40\" overflows the control box",
    ]),
    ("Menu, Show feed, 940 px", &[
        "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40\" overflows the control box",
    ]),

        ("Inspect Sources, 390 px", &[
            "musicindex ADR 0065 R-FIT-3: at 390 px \"Compare ID3\" overflows its area",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Inspect Sources\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Inspect Sources\" is 560 px wide, and the window allows 358 px.",
        ]),
        ("Update File Tags, 390 px", &[
            "musicindex ADR 0065 R-FIT-3: at 390 px \"Supercalifragilisticexpialidociousness40\" overflows its area",
            "musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts \"Review each change before the write.\"",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"Review each change before the write.\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"Supercalifragilisticexpialidociousness40\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Update File Tags\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Update File Tags\" is 448 px wide, and the window allows 358 px.",
        ]),
        ("Delete Playlist, row, 390 px", &[
            "musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts \"It has 3 entries. The tracks stay in the Library.\"",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"It has 3 entries. The tracks stay in the Library.\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Delete Playlist, row\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Delete Playlist, row\" is 448 px wide, and the window allows 358 px.",
        ]),
        ("Delete Playlist, page, 390 px", &[
            "musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts \"It has 3 entries. The tracks stay in the Library.\"",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"It has 3 entries. The tracks stay in the Library.\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Delete Playlist, page\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Delete Playlist, page\" is 448 px wide, and the window allows 358 px.",
        ]),
        ("Remove from All Playlists, 390 px", &[
            "musicindex ADR 0065 R-FIT-3: at 390 px \"Supercalifragilisticexpialidociousness40\" overflows its area",
            "musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts \"The app removes Supercalifragilisticexpialidociousness40 from 3 playlists. The track stays in the library.\"",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"Supercalifragilisticexpialidociousness40\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"The app removes Supercalifragilisticexpialidociousness40 from 3 playlists. The track stays in the library.\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Remove from All Playlists\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Remove from All Playlists\" is 448 px wide, and the window allows 358 px.",
        ]),
        ("Remove from Library, track, 390 px", &[
            "musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts \"Supercalifragilisticexpialidociousness40 is in 3 playlists.\"",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"Supercalifragilisticexpialidociousness40 is in 3 playlists.\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Remove from Library, track\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Remove from Library, track\" is 448 px wide, and the window allows 358 px.",
        ]),
        ("Remove from Library, release, 390 px", &[
            "musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts \"Supercalifragilisticexpialidociousness40 is in 3 playlists.\"",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"Supercalifragilisticexpialidociousness40 is in 3 playlists.\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Remove from Library, release\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Remove from Library, release\" is 448 px wide, and the window allows 358 px.",
        ]),
        ("Remove the selection, 390 px", &[
            "musicindex ADR 0065 R-FIT-3: at 390 px \"In: Supercalifragilisticexpialidociousness40, Supercalifragilisticexpialidociousness40, Supercalifragilisticexpialidociousness40\" overflows its area",
            "musicindex ADR 0065 R-FIT-3: at 390 px \"Supercalifragilisticexpialidociousness40\" overflows its area",
            "musicindex ADR 0065 R-FIT-3: at 390 px \"This track is in 3 playlists.\" overflows its area",
            "musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts \"Review each item below. \"Remove\" takes every one out of the Library.\"",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"In: Supercalifragilisticexpialidociousness40, Supercalifragilisticexpialidociousness40, Supercalifragilisticexpialidociousness40\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"Review each item below. \"Remove\" takes every one out of the Library.\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"Supercalifragilisticexpialidociousness40\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"This track is in 3 playlists.\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Remove the selection\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Remove the selection\" is 448 px wide, and the window allows 358 px.",
        ]),
        ("Delete Saved Search, row, 390 px", &[
            "musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts \"Delete the saved search \"Supercalifragilisticexpialidociousness40\"? The Library and the downloads do not change.\"",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"Delete the saved search \"Supercalifragilisticexpialidociousness40\"? The Library and the downloads do not change.\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Delete Saved Search, row\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Delete Saved Search, row\" is 448 px wide, and the window allows 358 px.",
        ]),
        ("Delete Saved Search, page, 390 px", &[
            "musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts \"Delete the saved search \"Supercalifragilisticexpialidociousness40\"? The Library and the downloads do not change.\"",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"Delete the saved search \"Supercalifragilisticexpialidociousness40\"? The Library and the downloads do not change.\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Delete Saved Search, page\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Delete Saved Search, page\" is 448 px wide, and the window allows 358 px.",
        ]),
        ("Use Defaults, 390 px", &[
            "musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts \"This resets the General and Library settings to the defaults and saves them. You cannot undo this.\"",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"This resets the General and Library settings to the defaults and saves them. You cannot undo this.\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Use Defaults\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Use Defaults\" is 448 px wide, and the window allows 358 px.",
        ]),
        ("Clear the Show Cue, 390 px", &[
            "musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts \"This removes the stored cue.\"",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"This removes the stored cue.\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Clear the Show Cue\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Clear the Show Cue\" is 448 px wide, and the window allows 358 px.",
        ]),
        ("Copy Public Playlist, 390 px", &[
            "musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts \"Copy Supercalifragilisticexpialidociousness40 to a new local playlist. The copy downloads no file.\"",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the overlay content \"Copy Supercalifragilisticexpialidociousness40 to a new local playlist. The copy downloads no file.\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Copy Public Playlist\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Copy Public Playlist\" is 448 px wide, and the window allows 358 px.",
        ]),
        ("Search field list, fields, 390 px", &[
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Search field list, fields\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Search field list, fields\" is 480 px wide, and the window allows 358 px.",
        ]),
        ("Search field list, matching fields, 390 px", &[
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Search field list, matching fields\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Search field list, matching fields\" is 480 px wide, and the window allows 358 px.",
        ]),
        ("Search field list, error, 390 px", &[
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Search field list, error\" enters the window margin of 16 px.",
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Search field list, error\" is 480 px wide, and the window allows 358 px.",
        ]),
        ("Add to playlist, list, 390 px", &[
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 0\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 1\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 2\" overflows the control box",
        ]),
        ("Add to playlist, long list, 390 px", &[
            "musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts \"Supercalifragilisticexpialidociousness40 12\"",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 0\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 1\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 10\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 11\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 12\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 13\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 14\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 15\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 16\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 17\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 18\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 19\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 2\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 20\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 21\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 22\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 23\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 24\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 25\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 26\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 27\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 28\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 29\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 3\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 4\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 5\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 6\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 7\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 8\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 9\" overflows the control box",
        ]),
        ("Menu, tab bar More, 390 px", &[
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Menu, tab bar More\" enters the window margin of 16 px.",
        ]),
        ("Menu, Show event picker, 390 px", &[
            "musicindex ADR 0065 R-FIT-3: at 390 px the label \"Supercalifragilisticexpialidociousness40 · Selected\" breaks inside the word \"Supercalifragilisticexpialidociousness40\".",
            "musicindex ADR 0065 R-FIT-3: at 390 px the label \"Supercalifragilisticexpialidociousness40\" breaks inside the word \"Supercalifragilisticexpialidociousness40\".",
        ]),
        ("Menu, Show More, 390 px", &[
            "musicindex ADR 0077 R-SHEET-2: at 390 px the sheet \"Menu, Show More\" enters the window margin of 16 px.",
        ]),
        ("Row menu, Add to Playlist, 390 px", &[
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 0\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 1\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 390 px the text of the control \"Supercalifragilisticexpialidociousness40 2\" overflows the control box",
        ]),
        ("Inspect Sources, 940 px", &[
            "musicindex ADR 0077 R-SHEET-2: at 940 px the sheet \"Inspect Sources\" enters the window margin of 20 px.",
        ]),
        ("Add to playlist, list, 940 px", &[
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 0\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 1\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 2\" overflows the control box",
        ]),
        ("Add to playlist, long list, 940 px", &[
            "musicindex ADR 0065 R-FIT-3: at 940 px an edge cuts \"Supercalifragilisticexpialidociousness40 12\"",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 0\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 1\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 10\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 11\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 12\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 13\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 14\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 15\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 16\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 17\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 18\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 19\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 2\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 20\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 21\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 22\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 23\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 24\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 25\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 26\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 27\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 28\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 29\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 3\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 4\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 5\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 6\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 7\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 8\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 9\" overflows the control box",
        ]),
        ("Menu, Show event picker, 940 px", &[
            "musicindex ADR 0065 R-FIT-3: at 940 px the label \"Supercalifragilisticexpialidociousness40 · Selected\" breaks inside the word \"Supercalifragilisticexpialidociousness40\".",
            "musicindex ADR 0065 R-FIT-3: at 940 px the label \"Supercalifragilisticexpialidociousness40\" breaks inside the word \"Supercalifragilisticexpialidociousness40\".",
        ]),
        ("Row menu, Add to Playlist, 940 px", &[
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 0\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 1\" overflows the control box",
            "musicindex ADR 0065 R-FIT-3: at 940 px the text of the control \"Supercalifragilisticexpialidociousness40 2\" overflows the control box",
        ]),
    ];

/// The same event and Studio list serve the row and sheet checks (ADR 0123 Decision 6).
pub(super) fn put_studio_show(app: &mut TopApp, status: &str) {
    use crate::broadcast::studio::{
        FeedGrant, FeedList, LiveItem, LiveItemFields, LiveValue, Paired, StudioReply,
    };
    use crate::view_models::show::{ShowCardKind, ShowLogPaneDisplay, ShowPageVm};
    let mut input = event_input();
    input.selected_event.as_mut().unwrap().show_feed_guid = Some("show-feed".into());
    input.registry.events[0].show_feed_guid = Some("show-feed".into());
    app.studio_settings.apply(
        &Ok(StudioReply::Feeds(FeedList {
            connection: Paired {
                address: "https://studio.example".into(),
                app_name: "HitIt".into(),
                ..Paired::default()
            },
            feeds: vec![FeedGrant {
                grant_id: 7,
                feed_guid: Some("show-feed".into()),
                feed_title: Some(LONG_TITLE.into()),
                live_value_origin: "https://example.invalid".into(),
                ..FeedGrant::default()
            }],
        })),
        std::time::UNIX_EPOCH,
    );
    app.studio_show.grant_id = Some(7);
    app.studio_show.read_at = Some(std::time::UNIX_EPOCH);
    app.studio_show.items = if status.is_empty() {
        vec![]
    } else {
        [status, "ended"]
            .into_iter()
            .enumerate()
            .map(|(index, status)| LiveItem {
                guid: format!("item-{index}"),
                status: status.into(),
                fields: LiveItemFields {
                    title: Some(LONG_TITLE.into()),
                    start: Some("2026-12-08T12:00:00Z".into()),
                    ..LiveItemFields::default()
                },
                live_values: if index == 0 {
                    vec![
                        LiveValue {
                            protocol: "socket.io".into(),
                            uri: "https://example.invalid/event?event_id=fit-event-0".into(),
                        },
                        LiveValue {
                            protocol: "musicindex".into(),
                            uri: "https://example.invalid/v1/liveitems/fit-event-0".into(),
                        },
                    ]
                } else {
                    vec![]
                },
            })
            .collect()
    };
    app.show_page = ShowPageVm::from_queue_publisher_readiness_and_event(
        crate::view_models::queue_now_playing::QueueNowPlayingPageVm::builder().build(),
        None,
        ShowLogPaneDisplay::closed(),
        None,
        Some(&input),
    )
    .show_card_detail(ShowCardKind::LiveMetadata);
    app.event_section_input = Some(input);
    app.tab = crate::app::AppTab::Show;
}
