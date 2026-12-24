//! The release page shell of the Library and of the Index (ADR 0084
//! Decision 4, packet 021).
//!
//! `render_release_page` renders the release page body and its track rows
//! for both origins, from `view_models::release_page`. The host entity
//! gives the view model, the resolved images and one dispatch function.
//! This shell sends each command through that function. It holds no state.

#![warn(clippy::pedantic)]

use crate::localization::label;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    prelude::*, AnyElement, App, ClickEvent, ClipboardItem, ElementId, FocusHandle, Image,
    Modifiers, ScrollHandle, SharedString, Window,
};

use crate::media::header_glow::GlowImage;
use crate::ui::composites::music_column_scroll::ScrollReveal;
use crate::ui::composites::release_section_list::{render_podroll_section, OpenPodrollCallback};
use crate::ui::composites::{
    identity_action_button, ActionRow, ActionRowDisplay, AddToPlaylistDisplay,
    AddToPlaylistPopover, DisclosureTextPanel, DisclosureTextPanelDisplay,
    IdentityActionButtonDisplay, IdentityActionKind, PlaylistOption, PlaylistOptionDisplay,
    ReleaseSurfaceElement, TrackRow, TrackRowMenuHandlers,
};
use crate::ui::control_styles::ControlStyle;
use crate::ui::primitives::{
    Button as UiButton, ContextMenu, ContextMenuItem, ContextMenuItemDisplay, ContextMenuScope,
};
use crate::ui::shells::entity::{
    render_album_name_links, render_contributor_panel, render_feed_identity_actions,
    render_named_feed_rows, render_release_detail_shell, ContributorRowSlot,
    ReleaseDetailBehaviorSlots,
};
use crate::view_models::album_page::{album_page_menu_a11y_label, AlbumPageAction};
use crate::view_models::entity_detail::{
    ContributorIdentityActionDisplay, ContributorIdentityActionKind, ContributorRowVm,
};
use crate::view_models::release_page::{
    ReleaseDescriptionId, ReleaseDescriptionVm, ReleasePageActionVm, ReleasePageActionsVm,
    ReleasePageCommand, ReleasePageVm, ReleaseTrackRowVm, RowClickModifiers,
};
use crate::view_models::PlaylistOptionDisplayVm;

/// The one dispatch function of a release page. The host entity builds it
/// from `cx.entity()`. It runs each command on the data that the host
/// holds at the time of the click.
pub(crate) type ReleasePageDispatch = Rc<dyn Fn(ReleasePageCommand, &mut Window, &mut App)>;

/// The values of a release page that the host resolves before the render:
/// the images, the scroll probes and the scroll handle.
pub(crate) struct ReleasePageImages<'a> {
    pub(crate) hero_image: Option<Arc<Image>>,
    /// The prepared glow of the cover (ADR 0101 Decision 4, task 002).
    pub(crate) header_glow: Option<Arc<GlowImage>>,
    /// The thumbnail of each row, resolved only for the windowed rows.
    pub(crate) row_thumbnails: Vec<Option<Arc<Image>>>,
    /// Images of the recommended feeds in the podroll.
    pub(crate) podroll_thumbnails: BTreeMap<String, Option<Arc<Image>>>,
    /// The indexed reveal state of the detail column.
    pub(crate) row_reveal: ScrollReveal,
    /// The contributor thumbnails by image URL. `None` when the page shows
    /// no contributors panel.
    pub(crate) contributor_thumbnails: Option<&'a BTreeMap<String, Option<Arc<Image>>>>,
    /// The held scroll handle of the Music detail column.
    pub(crate) scroll_handle: ScrollHandle,
    /// The focus that the right-click menu of a row gives back on its
    /// dismissal: the focus of the Music detail column (ADR 0083 task
    /// 006). `None` attaches no row menu.
    pub(crate) row_menu_focus: Option<FocusHandle>,
    /// The list bar above the track rows (ADR 0090 Decision 1). `None`
    /// when the release has no selectable row.
    pub(crate) list_bar: Option<AnyElement>,
    /// The pinned copy of the list bar, which overlays the rows while the
    /// bar has scrolled away (ADR 0090 Decision 5).
    pub(crate) pinned_list_bar: Option<AnyElement>,
}

/// Renders the release page of `vm` for each origin.
pub(crate) fn render_release_page(
    vm: &ReleasePageVm<'_>,
    images: ReleasePageImages<'_>,
    dispatch: &ReleasePageDispatch,
    on_open_podroll: impl Fn(&str, &mut Window, &mut App) + 'static,
    cx: &App,
) -> AnyElement {
    let ReleasePageImages {
        hero_image,
        header_glow,
        row_thumbnails,
        podroll_thumbnails,
        row_reveal,
        contributor_thumbnails,
        scroll_handle,
        row_menu_focus,
        list_bar,
        pinned_list_bar,
    } = images;
    let open_name_link = {
        let dispatch = Rc::clone(dispatch);
        move |target: &_, window: &mut Window, cx: &mut App| {
            dispatch(
                ReleasePageCommand::OpenNameLink(Clone::clone(target)),
                window,
                cx,
            );
        }
    };
    let name_links = render_album_name_links(vm.name_links.clone(), open_name_link.clone(), cx);
    let named_feed_rows = render_named_feed_rows(vm.named_feed_rows.clone(), open_name_link, cx);
    let on_open_podroll: OpenPodrollCallback = Rc::new(on_open_podroll);
    let track_rows = crate::ui::shells::entity::ReleaseTrackRows {
        count: vm.rows.len(),
        row_space: crate::ui::tokens::Spacing::XXS.scaled(cx),
        initial_row_height: crate::ui::tokens::Size::MinHitTarget.scaled(cx),
        reveal: row_reveal.clone(),
        make_row: Box::new(|index| {
            let row = &vm.rows[index];
            let thumbnail = row_thumbnails.get(index).cloned().flatten();
            let probe = row.selection.focused.then(|| row_reveal.probe_row(index));
            render_release_page_track_row(
                row,
                index,
                thumbnail,
                probe,
                &vm.playlists,
                row_menu_focus.as_ref(),
                dispatch,
                cx,
            )
        }),
    };
    let mut slots = ReleaseDetailBehaviorSlots {
        hero_image,
        header_glow,
        name_links,
        named_feed_rows,
        primary_actions: vec![ReleaseSurfaceElement::from_element(
            render_release_page_actions(
                &vm.actions,
                &vm.playlists,
                &vm.download_state,
                vm.download_icon_visible,
                dispatch,
                cx,
            ),
        )],
        identity_actions: render_feed_identity_actions(&vm.page),
        track_rows: (track_rows.count > 0).then_some(track_rows),
        list_bar: list_bar.map(ReleaseSurfaceElement::from_element),
        pinned_list_bar,
        scroll_handle,
        ..ReleaseDetailBehaviorSlots::default()
    };
    if vm.contributors_panel {
        if let Some(panel) = render_release_page_contributors(vm, contributor_thumbnails) {
            slots
                .after_section
                .push(ReleaseSurfaceElement::from_element(panel));
        }
    }
    if let Some(description) = vm.description.as_ref() {
        slots.description_panel = Some(ReleaseSurfaceElement::from_element(
            render_release_page_description(description, dispatch),
        ));
    }
    if let Some(section) = &vm.podroll {
        slots
            .after_section
            .push(ReleaseSurfaceElement::from_element(render_podroll_section(
                section,
                &podroll_thumbnails,
                &on_open_podroll,
                cx,
            )));
    }
    render_release_detail_shell(&vm.page, slots)
}

/// The action row of a release page (ADR 0101 Decision 5): the filled
/// button when the page has one, the plain buttons and the "⋯" menu. Each
/// plain button has the role of its result.
fn render_release_page_actions(
    actions: &ReleasePageActionsVm,
    playlists: &[PlaylistOptionDisplayVm],
    state: &crate::view_models::release_download_state::ReleaseDownloadStateVm,
    icon_visible: bool,
    dispatch: &ReleasePageDispatch,
    cx: &App,
) -> AnyElement {
    let mut controls: Vec<AnyElement> = actions
        .filled
        .iter()
        .map(|action| {
            render_release_page_button(
                action,
                ControlStyle::Primary,
                actions.playlist_popover_id.as_deref(),
                playlists,
                dispatch,
            )
        })
        .collect();
    controls.extend(actions.plain.iter().map(|action| {
        render_release_page_button(
            action,
            ControlStyle::by_result(action.action.changes_stored_data()),
            actions.playlist_popover_id.as_deref(),
            playlists,
            dispatch,
        )
    }));
    if icon_visible {
        controls.push(render_release_page_library_icon(
            state, actions, dispatch, cx,
        ));
    } else {
        controls.push(
            gpui::div()
                .w(crate::ui::tokens::Size::MinHitTarget.scaled(cx))
                .into_any_element(),
        );
    }
    if !actions.menu.is_empty() {
        controls.push(render_release_page_menu(
            &actions.menu,
            &actions.menu_id,
            dispatch,
        ));
    }
    ActionRow::new(ActionRowDisplay {
        a11y_label: SharedString::from(label("item-album-actions-accessible")),
    })
    .control_group(controls)
    .into_any_element()
}

/// The page uses the shared Library icon (ADR 0124 Decision 6).
fn render_release_page_library_icon(
    state: &crate::view_models::release_download_state::ReleaseDownloadStateVm,
    actions: &ReleasePageActionsVm,
    dispatch: &ReleasePageDispatch,
    _cx: &App,
) -> AnyElement {
    let dispatch_for_menu = dispatch;
    let dispatch = Rc::clone(dispatch);
    let command = state.release_command();
    let on_action = command.map(|command| {
        Rc::new(move |window: &mut Window, cx: &mut App| {
            dispatch(command.clone(), window, cx);
        }) as crate::ui::composites::release_download_state::LibraryControlHandler
    });
    crate::ui::composites::release_download_state::render_page_library_control(
        state.clone(),
        format!("{}-library-icon", actions.menu_id),
        release_page_menu_items(&actions.menu, dispatch_for_menu),
        on_action,
    )
}

/// One button of a release page. "Add to playlist" opens the shared
/// playlist popover.
fn render_release_page_button(
    action: &ReleasePageActionVm,
    style: ControlStyle,
    playlist_popover_id: Option<&str>,
    playlists: &[PlaylistOptionDisplayVm],
    dispatch: &ReleasePageDispatch,
) -> AnyElement {
    if let (AlbumPageAction::AddToPlaylist, Some(popover_id)) = (action.action, playlist_popover_id)
    {
        let select = Rc::clone(dispatch);
        let create = Rc::clone(dispatch);
        return AddToPlaylistPopover::new(AddToPlaylistDisplay {
            id: SharedString::from(popover_id.to_owned()),
            playlists: playlist_choices(playlists),
            trigger_label: SharedString::from(action.label.clone()),
            trigger_a11y_label: SharedString::from(action.a11y_label.clone()),
            new_playlist_a11y_label: SharedString::from(label(
                "library-playlist-create-accessible",
            )),
            back_a11y_label: SharedString::from(label("library-playlist-choices-back-accessible")),
            create_a11y_label: SharedString::from(label(
                "item-playlist-create-and-add-album-accessible",
            )),
        })
        .trigger_style(style)
        .disabled(!action.available)
        .on_select(move |playlist_id: &i64, window, cx| {
            select(
                ReleasePageCommand::AddReleaseToPlaylist(*playlist_id),
                window,
                cx,
            );
        })
        .on_create(move |name: &String, window, cx| {
            create(
                ReleasePageCommand::CreatePlaylistForRelease(name.clone()),
                window,
                cx,
            );
        })
        .into_any_element();
    }
    let button = UiButton::styled(SharedString::from(action.id.clone()), style)
        .label(action.label.clone())
        .a11y_label(action.a11y_label.clone())
        .disabled(!action.available);
    let (true, Some(command)) = (action.available, action.command.clone()) else {
        return button.into_any_element();
    };
    let dispatch = Rc::clone(dispatch);
    button
        .on_click(move |_, window, cx| dispatch(command.clone(), window, cx))
        .into_any_element()
}

/// The "⋯" menu of a release page. The context menu draws a divider before
/// the destructive item.
pub(crate) fn render_release_page_menu(
    items: &[ReleasePageActionVm],
    menu_id: &str,
    dispatch: &ReleasePageDispatch,
) -> AnyElement {
    release_page_menu_with_trigger(items, menu_id, dispatch, None)
}

fn release_page_menu_items(
    items: &[ReleasePageActionVm],
    dispatch: &ReleasePageDispatch,
) -> Vec<ContextMenuItem> {
    items
        .iter()
        .map(|action| {
            let mut item = ContextMenuItem::new(ContextMenuItemDisplay {
                id: SharedString::from(action.id.clone()),
                label: SharedString::from(action.label.clone()),
                a11y_label: SharedString::from(action.a11y_label.clone()),
                destructive: action.destructive,
                disabled: !action.available,
            });
            if let (true, Some(command)) = (action.available, action.command.clone()) {
                let dispatch = Rc::clone(dispatch);
                item = item.on_select(move |window, cx| dispatch(command.clone(), window, cx));
            }
            if let Some(label) = action.result_label {
                item = item.result_label(label);
            }
            item
        })
        .collect()
}

fn release_page_menu_with_trigger(
    items: &[ReleasePageActionVm],
    menu_id: &str,
    dispatch: &ReleasePageDispatch,
    trigger: Option<AnyElement>,
) -> AnyElement {
    let menu_items = release_page_menu_items(items, dispatch);
    ContextMenu::new(
        SharedString::from(menu_id.to_owned()),
        ContextMenuScope::TrackList,
        SharedString::from(album_page_menu_a11y_label()),
    )
    .trigger_label("")
    .items(menu_items)
    .when_some(trigger, ContextMenu::custom_trigger)
    .into_any_element()
}

/// The description panel of a release page. The host keeps its disclosure
/// state.
fn render_release_page_description(
    description: &ReleaseDescriptionVm,
    dispatch: &ReleasePageDispatch,
) -> AnyElement {
    let id: ElementId = match &description.id {
        ReleaseDescriptionId::Library(feed_id) => ("library-feed-description", *feed_id).into(),
        ReleaseDescriptionId::Index(feed_guid) => {
            SharedString::from(format!("index-feed-description:{feed_guid}")).into()
        }
    };
    let display = description.display.clone();
    let dispatch = Rc::clone(dispatch);
    DisclosureTextPanel::new(DisclosureTextPanelDisplay {
        id,
        label: SharedString::from(label("item-metadata-description")),
        a11y_label: SharedString::from(label("item-feed-toggle-description-accessible")),
        collapsed: display.collapsed,
        body: display.body.map(SharedString::from),
        show_more: display.show_more.map(|show_more| {
            (
                SharedString::from(show_more.label),
                SharedString::from(show_more.a11y_label),
            )
        }),
    })
    .on_toggle(move |_, window, cx| dispatch(ReleasePageCommand::ToggleDescription, window, cx))
    .into_any_element()
}

/// The contributors panel of a release page.
fn render_release_page_contributors(
    vm: &ReleasePageVm<'_>,
    thumbnails: Option<&BTreeMap<String, Option<Arc<Image>>>>,
) -> Option<AnyElement> {
    let display = vm.detail.contributor_panel_display();
    render_contributor_panel(
        display.id,
        display.title,
        vm.detail.contributors(),
        |contributor| {
            let thumbnail = contributor
                .image_url()
                .and_then(|url| thumbnails?.get(url))
                .and_then(Clone::clone);
            ContributorRowSlot {
                thumbnail,
                actions: contributor_identity_actions(contributor),
            }
        },
    )
}

fn contributor_identity_actions(contributor: &ContributorRowVm<'_>) -> Vec<ReleaseSurfaceElement> {
    contributor
        .identity_actions()
        .into_iter()
        .map(|action| {
            let ContributorIdentityActionDisplay {
                id,
                kind,
                target,
                a11y_label,
            } = action;
            let target_for_click = target;
            let a11y_label = SharedString::from(a11y_label);
            match kind {
                ContributorIdentityActionKind::Website => {
                    identity_action_button(IdentityActionButtonDisplay {
                        id: SharedString::from(id),
                        kind: IdentityActionKind::Website,
                        a11y_label,
                        label: None,
                        tooltip: None,
                    })
                    .tab_index(1)
                    .on_click(move |_, _, _| {
                        let _ = open::that(&target_for_click);
                    })
                    .into_any_element()
                }
                ContributorIdentityActionKind::Nostr => {
                    identity_action_button(IdentityActionButtonDisplay {
                        id: SharedString::from(id),
                        kind: IdentityActionKind::Nostr,
                        a11y_label,
                        label: None,
                        tooltip: None,
                    })
                    .tab_index(1)
                    .on_click(move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(target_for_click.clone()));
                    })
                    .into_any_element()
                }
            }
        })
        .map(ReleaseSurfaceElement::from_element)
        .collect()
}

/// The one track row of a release page and of a singles group page, for
/// each origin. `index` is the row index that each row command carries.
/// `menu_focus` is the focus that the right-click menu gives back. With no
/// focus, the row shows no menu.
#[expect(
    clippy::too_many_arguments,
    reason = "the row takes each already-resolved value of the host"
)]
pub(crate) fn render_release_page_track_row(
    vm: &ReleaseTrackRowVm,
    index: usize,
    thumbnail: Option<Arc<Image>>,
    probe: Option<AnyElement>,
    playlists: &[PlaylistOptionDisplayVm],
    menu_focus: Option<&FocusHandle>,
    dispatch: &ReleasePageDispatch,
    _cx: &App,
) -> AnyElement {
    let download = Rc::clone(dispatch);
    let download_command = vm.download.command(index);
    let mut row = TrackRow::from_vm(SharedString::from(vm.row_id.clone()), &vm.row)
        .thumbnail(thumbnail)
        .selection(vm.selection.clone())
        .scroll_probe(probe)
        .badges(vm.badges.clone())
        .mb_status(vm.mb_status)
        .download_slot(vm.download.clone())
        .on_download(move |window, cx| {
            if let Some(command) = &download_command {
                download(command.clone(), window, cx);
            }
        })
        .menu(vm.menu.clone(), playlist_choices(playlists))
        .drag(vm.drag.clone());
    // ADR 0101 Decision 6: the "⋯" menu and the right-click menu send each
    // item through the one dispatch function.
    if let Some(menu) =
        menu_focus.and_then(|focus| release_track_row_menu(vm, index, playlists, focus, dispatch))
    {
        row = row.on_menu_action(menu.handlers, menu.return_focus);
    }
    // ADR 0084 Decision 4 and packet 018: a row with a key opens its page.
    // In `Selecting` mode, a click changes the selection instead.
    if vm.row_key.is_some() {
        let toggle = Rc::clone(dispatch);
        let click = Rc::clone(dispatch);
        row = row
            .on_toggle_selection(move |_: &ClickEvent, window, cx| {
                toggle(ReleasePageCommand::ToggleRow(index), window, cx);
            })
            .on_click(move |event: &ClickEvent, window, cx| {
                click(
                    ReleasePageCommand::ClickRow(index, row_click_modifiers(event.modifiers())),
                    window,
                    cx,
                );
            });
    }
    row.into_any_element()
}

/// Gives a tile the same typed menu as its row (ADR 0124 Decision 6).
pub(crate) fn release_track_row_menu(
    vm: &ReleaseTrackRowVm,
    index: usize,
    playlists: &[PlaylistOptionDisplayVm],
    focus: &FocusHandle,
    dispatch: &ReleasePageDispatch,
) -> Option<crate::ui::composites::list_row::RowMenu> {
    let action = Rc::clone(dispatch);
    let select = Rc::clone(dispatch);
    let create = Rc::clone(dispatch);
    Some(crate::ui::composites::list_row::RowMenu {
        menu: vm.menu.clone()?,
        playlists: Rc::new(playlist_choices(playlists)),
        return_focus: focus.clone(),
        handlers: TrackRowMenuHandlers {
            action: Rc::new(move |item, window, cx| {
                if let Some(command) = item.command(index) {
                    action(command, window, cx);
                }
            }),
            select_playlist: Rc::new(move |id: &i64, window, cx| {
                select(
                    ReleasePageCommand::AddTrackToPlaylist(index, *id),
                    window,
                    cx,
                );
            }),
            create_playlist: Rc::new(move |name: &String, window, cx| {
                create(
                    ReleasePageCommand::CreatePlaylistForTrack(index, name.clone()),
                    window,
                    cx,
                );
            }),
        },
    })
}

/// The playlist choices of a playlist popover.
fn playlist_choices(playlists: &[PlaylistOptionDisplayVm]) -> Vec<PlaylistOption> {
    playlists
        .iter()
        .map(|option| {
            PlaylistOption::new(PlaylistOptionDisplay {
                id: option.id,
                name: SharedString::from(option.name.clone()),
                a11y_label: SharedString::from(option.a11y_label.clone()),
            })
        })
        .collect()
}

/// Copies the modifier keys of a click event into the view model type.
#[must_use]
pub(crate) const fn row_click_modifiers(modifiers: Modifiers) -> RowClickModifiers {
    RowClickModifiers {
        control: modifiers.control,
        alt: modifiers.alt,
        shift: modifiers.shift,
        platform: modifiers.platform,
        function: modifiers.function,
    }
}

/// Copies the modifier keys of a row command back into the GPUI type, for
/// the click routes of packet 018.
#[must_use]
pub(crate) const fn click_modifiers(modifiers: RowClickModifiers) -> Modifiers {
    Modifiers {
        control: modifiers.control,
        alt: modifiers.alt,
        shift: modifiers.shift,
        platform: modifiers.platform,
        function: modifiers.function,
    }
}
