//! The item page of a public playlist (ADR 0089 Decision 1, packet 009).
//!
//! The view model gives the title, the art, each entry and each text. This
//! shell owns only the layout and the click wiring. It reads no data. The
//! status of the page (loading, failed) is drawn here from the view model
//! state, with its "Try again" action.

#![warn(clippy::pedantic)]

use gpui::{
    div, prelude::*, AnyElement, App, ClickEvent, Context, Entity, FontWeight, ScrollHandle,
    SharedString, Styled, WeakEntity,
};
use gpui_component::dialog::Dialog;
use gpui_component::input::{Input, InputState};
use gpui_component::WindowExt;

use crate::library::LibraryApp;
use crate::localization::label;
use crate::ui::composites::content_tile::tile_text_line;
use crate::ui::composites::list_row::RowMenu;
use crate::ui::composites::page_scroll_content::page_scroll_content;
use crate::ui::composites::selectable_tile::SelectableTile;
use crate::ui::composites::EntityKind;
use crate::ui::composites::{
    CollectionArt, CollectionArtImage, ListRow, ListRowA11yLabel, TagBadge, TagBadgeDisplay,
    ThumbnailSize,
};
use crate::ui::control_styles::ControlStyle;
use crate::ui::primitives::primary_selection::PrimarySelectionExt as _;
use crate::ui::primitives::{Button as UiButton, ButtonSize, Label};
use crate::ui::shells::library::destination_lists::{
    collection_art, render_destination_list_row, DestinationRowMenu, LeadingDisclosure, RowArt,
};
use crate::ui::shells::library::index_list_status::{
    render_index_list_status_row, IndexListActions,
};
use crate::ui::style::spacing;
use crate::ui::tokens::{FontSize, SemanticColor};
use crate::view_models::collection_art::CollectionKind;
use crate::view_models::library::DestinationListRowVm;
use crate::view_models::playlist_curators::{
    curator_row_label, CuratorBadgeVm, PlaylistCuratorVm, PlaylistGroupHeadingVm,
};
use crate::view_models::public_playlists::{
    copy_cancel_label, copy_confirm_label, copy_dialog_title, public_playlist_item_label,
    PublicPlaylistCopyDialogVm, PublicPlaylistItemVm, PublicPlaylistListItemVm,
    PublicPlaylistPageVm,
};
use crate::view_models::workspace::NavigationPathStart;

/// Builds the copy dialog of a public playlist (ADR 0089 packet 010). The
/// name field, "Cancel" and "Copy" are here. "Copy" keeps the dialog open
/// when the name is rejected, and the message shows in it. The Library
/// decides the name, so this shell reads no playlist data.
pub(crate) fn public_playlist_copy_dialog(
    dialog: Dialog,
    display: PublicPlaylistCopyDialogVm,
    input: &Entity<InputState>,
    weak: WeakEntity<LibraryApp>,
    _cx: &App,
) -> Dialog {
    let cancel_weak = weak.clone();
    let button_cancel_weak = weak.clone();
    let confirm_weak = weak;
    #[cfg(test)]
    let dialog = dialog.child(crate::ui::primitives::fit_probe::panel_probe(
        "dialog-panel",
        crate::ui::primitives::fit_probe::PanelBorder::Dialog,
    ));
    dialog
        .title(copy_dialog_title())
        .overlay_closable(false)
        .close_button(false)
        .on_cancel(move |_, _window, cx| {
            let _ = cancel_weak.update(cx, LibraryApp::cancel_public_playlist_copy);
            true
        })
        .child({
            let body = div()
                .w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(spacing::MD)
                .child(
                    Label::new(display.body)
                        .size(FontSize::Body)
                        .color(SemanticColor::SecondaryLabel),
                )
                .child(Input::new(input).with_primary_selection(input))
                .when_some(display.message, |el, message| {
                    el.child(
                        Label::new(message)
                            .size(FontSize::Caption)
                            .color(SemanticColor::Danger),
                    )
                })
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .flex_wrap()
                        .justify_end()
                        .gap(spacing::SM)
                        .child(
                            UiButton::styled(
                                SharedString::from("public-playlist-copy-cancel"),
                                ControlStyle::Neutral,
                            )
                            .size(ButtonSize::Md)
                            .label(copy_cancel_label())
                            .a11y_label(label("playlist-copy-cancel-accessible"))
                            .on_click(move |_, window, cx| {
                                let _ = button_cancel_weak
                                    .update(cx, LibraryApp::cancel_public_playlist_copy);
                                window.close_dialog(cx);
                            }),
                        )
                        .child(
                            UiButton::styled(
                                SharedString::from("public-playlist-copy-confirm"),
                                ControlStyle::Primary,
                            )
                            .size(ButtonSize::Md)
                            .label(copy_confirm_label())
                            .a11y_label(label("playlist-copy-confirm-accessible"))
                            .on_click(move |_, window, cx| {
                                let copied = confirm_weak
                                    .update(cx, LibraryApp::submit_public_playlist_copy)
                                    .unwrap_or(false);
                                window.refresh();
                                if copied {
                                    window.close_dialog(cx);
                                }
                            }),
                        ),
                );
            #[cfg(test)]
            let body =
                crate::ui::primitives::fit_probe::overlay_layer("scope-dialog-content", body);
            body
        })
}

/// Renders one playlist tile in the Tiles view (ADR 0089 packet 009). The
/// tile shows the art, the title and the secondary text. A click opens the
/// playlist page, and the marked tile is the page that Back left open.
pub(crate) fn render_public_playlist_tile(
    row: DestinationListRowVm,
    art: Option<CollectionArtImage>,
    badge: Option<&CuratorBadgeVm>,
    cx: &mut Context<LibraryApp>,
) -> AnyElement {
    let artwork_size = crate::ui::tokens::Size::ContentTileArtwork.scaled(cx);
    let artwork = CollectionArt::new(
        art.unwrap_or(CollectionArtImage::EntityColor),
        if badge.is_some() {
            CollectionKind::Artist
        } else {
            CollectionKind::Playlist
        },
        ThumbnailSize::Xl,
    )
    .into_any_element();
    let target = row.open.clone();
    let mut caption = div()
        .flex()
        .items_center()
        .gap(spacing::XXS)
        .w(artwork_size)
        .min_w_0();
    if let Some(badge) = badge {
        caption = caption.child(curator_dot(badge));
    }
    caption = caption.child(
        div().flex_1().min_w_0().child(
            Label::new(row.label)
                .size(FontSize::Caption)
                .weight(FontWeight::MEDIUM)
                .truncated(),
        ),
    );
    let mut tile = SelectableTile::new(SharedString::from(row.element_id.clone()), artwork)
        .selected(false)
        .focused(false)
        .marked(row.marked)
        .child(caption);
    if badge.is_none() && !row.secondary_text.is_empty() {
        tile = tile.child(tile_text_line(
            row.secondary_text,
            FontSize::Micro,
            FontWeight::NORMAL,
            SemanticColor::TertiaryLabel,
            artwork_size,
        ));
    }
    tile.on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
        this.open_destination_row(&target, cx);
    }))
    .into_any_element()
}

/// The page of a public playlist, with its title and art at the top and
/// its entries below. `header_art` is the loaded art of the playlist.
/// `header_menu` is the "More actions" cell of the page. `status` is the
/// busy text while a copy runs (ADR 0089 packet 010). `heading` is the
/// heading row above the entries, or `None` for a short playlist (musicindex
/// ADR 0053 R-LIST-11 item 3). `rows` holds the entries near the view,
/// each from [`render_public_playlist_item`]. `scroll` is the scroll of
/// the page, from which the caller selects those entries.
#[expect(
    clippy::too_many_arguments,
    reason = "the page body takes each already-resolved part of the page"
)]
pub(crate) fn render_public_playlist_page_body(
    page: &PublicPlaylistPageVm,
    header_art: CollectionArtImage,
    header_menu: AnyElement,
    status: Option<&str>,
    above_rows: Vec<AnyElement>,
    rows: AnyElement,
    scroll: &ScrollHandle,
    cx: &mut Context<LibraryApp>,
) -> AnyElement {
    let header = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(spacing::MD)
        .child(
            CollectionArt::new(header_art, CollectionKind::Playlist, ThumbnailSize::Xl)
                .into_any_element(),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    Label::new(page.title.clone())
                        .size(FontSize::Title2)
                        .weight(FontWeight::SEMIBOLD)
                        .truncated(),
                )
                .when_some(status, |el, status| {
                    el.child(
                        Label::new(status.to_owned())
                            .size(FontSize::Caption)
                            .color(SemanticColor::TertiaryLabel),
                    )
                }),
        )
        .child(header_menu);
    let content = page_scroll_content(cx)
        .gap(spacing::SM)
        .child(header)
        .children(above_rows)
        .child(rows);
    div()
        .id("public-playlist-page")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .px(spacing::MD)
        .pb(spacing::MD)
        .child(
            div()
                .id("public-playlist-page-scroll")
                .track_scroll(scroll)
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(content),
        )
        .into_any_element()
}

/// One entry of a public playlist page (ADR 0089 packet 009). A row with a
/// target opens its track page or its release page. A row with no target
/// shows its text only.
pub(crate) fn render_public_playlist_item(
    item: &PublicPlaylistItemVm,
    art: CollectionArtImage,
    cx: &mut Context<LibraryApp>,
) -> AnyElement {
    let label = public_playlist_item_label(item.number, &item.label);
    let row =
        ListRow::new(SharedString::from(item.element_id.clone())).a11y_label(ListRowA11yLabel {
            label: SharedString::from(item.a11y_label.clone()),
        });
    let row = match item.target.clone() {
        Some(target) => row.on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
            this.open_page(target.entry(), NavigationPathStart::CurrentPath, cx);
        })),
        None => row,
    };
    row.child(
        CollectionArt::new(art, CollectionKind::SinglesGroup, ThumbnailSize::Sm).into_any_element(),
    )
    .child(
        div()
            .flex_1()
            .min_w_0()
            .child(
                Label::new(label)
                    .size(FontSize::Micro)
                    .weight(FontWeight::MEDIUM)
                    .truncated(),
            )
            .when(!item.secondary_text.is_empty(), |el| {
                el.child(
                    Label::new(item.secondary_text.clone())
                        .size(FontSize::Micro)
                        .color(SemanticColor::TertiaryLabel)
                        .truncated(),
                )
            }),
    )
    .into_any_element()
}

/// The loading state of a public playlist page (ADR 0089 packet 009).
pub(crate) fn render_public_playlist_loading() -> AnyElement {
    div()
        .flex()
        .flex_1()
        .items_center()
        .justify_center()
        .p(spacing::LG)
        .child(
            Label::new(label("playlist-public-page-loading"))
                .size(FontSize::Caption)
                .color(SemanticColor::TertiaryLabel),
        )
        .into_any_element()
}

/// The state of a public playlist page when the index does not hold the
/// feed (musicindex ADR 0081 task 003). It shows no HTTP text and no
/// "Try again", because a new read gets the same reply.
pub(crate) fn render_public_playlist_not_indexed() -> AnyElement {
    div()
        .flex()
        .flex_1()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(spacing::XS)
        .p(spacing::LG)
        .child(
            Label::new(label("playlist-public-not-indexed"))
                .size(FontSize::Caption)
                .color(SemanticColor::SecondaryLabel),
        )
        .child(
            Label::new(label("playlist-public-feed-missing"))
                .size(FontSize::Micro)
                .color(SemanticColor::TertiaryLabel),
        )
        .into_any_element()
}

/// The error state of a public playlist page, with "Try again" (ADR 0089
/// packet 009). `detail` names the cause, and `retry` sends the read
/// again.
pub(crate) fn render_public_playlist_failed(
    detail: String,
    cx: &mut Context<LibraryApp>,
) -> AnyElement {
    div()
        .flex()
        .flex_1()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(spacing::XS)
        .p(spacing::LG)
        .child(
            Label::new(label("playlist-public-load-failed"))
                .size(FontSize::Caption)
                .color(SemanticColor::Danger),
        )
        .child(
            Label::new(detail)
                .size(FontSize::Micro)
                .color(SemanticColor::TertiaryLabel),
        )
        .child(
            UiButton::styled(
                SharedString::from("music-public-playlist-retry"),
                ControlStyle::Neutral,
            )
            .label(label("library-index-retry"))
            .a11y_label(label("playlist-public-retry-accessible"))
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                this.retry_public_playlist(cx);
            })),
        )
        .into_any_element()
}

/// Renders one item of the Public playlists list in the Rows view (ADR 0089
/// packet 009): a playlist row with the logo frame `art`, or the status row
/// of the page. A row opens its playlist page. `row_menu` is the menu cell of
/// a row (ADR 0089 packet 010).
pub(crate) fn render_public_playlist_list_item(
    item: PublicPlaylistListItemVm,
    art: Option<CollectionArtImage>,
    row_menu: Option<RowMenu>,
    actions: &IndexListActions,
    cx: &mut Context<LibraryApp>,
) -> AnyElement {
    match item {
        PublicPlaylistListItemVm::Row(row) => {
            let art = RowArt::Collection(collection_art(art, CollectionKind::Playlist));
            render_destination_list_row(
                row.row,
                art,
                LeadingDisclosure::None,
                DestinationRowMenu::Playlist(row_menu),
                cx,
            )
        }
        PublicPlaylistListItemVm::Curator(curator) => render_destination_list_row(
            curator.row,
            RowArt::BadgedCollection(
                collection_art(art, CollectionKind::Artist),
                curator_dot(&curator.badge),
            ),
            LeadingDisclosure::None,
            DestinationRowMenu::None,
            cx,
        ),
        PublicPlaylistListItemVm::Heading(heading) => render_playlist_group_heading(&heading, cx),
        PublicPlaylistListItemVm::Status(row) => render_index_list_status_row(row, actions, cx),
    }
}

/// The dot and the role words of a curator feed (musicindex ADR 0032
/// R-DOT-1). The words show with the dot, so color is never the only
/// signal (ADR 0101 Decision 2).
fn curator_badge(badge: &CuratorBadgeVm) -> TagBadge {
    TagBadge::new(TagBadgeDisplay {
        kind: EntityKind::from_row_dot(badge.dot),
        label: Some(SharedString::from(badge.word.clone())),
    })
    .hollow(badge.hollow)
}

/// The role dot of a curator row or tile (musicindex ADR 0119 R-CURATOR-8).
fn curator_dot(badge: &CuratorBadgeVm) -> TagBadge {
    TagBadge::new(TagBadgeDisplay {
        kind: EntityKind::from_row_dot(badge.dot),
        label: None,
    })
    .hollow(badge.hollow)
    .dot_only()
}

/// The heading fills a grid line (musicindex ADR 0119 R-CURATOR-7, ADR 0116 Decision 26).
pub(crate) fn render_playlist_group_heading(
    heading: &PlaylistGroupHeadingVm,
    _cx: &mut Context<LibraryApp>,
) -> AnyElement {
    div()
        .id(SharedString::from(heading.element_id.clone()))
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap(spacing::SM)
        .pt(spacing::LG)
        .pb(spacing::XS)
        .child(
            Label::new(heading.title.to_owned())
                .size(FontSize::Caption)
                .weight(FontWeight::MEDIUM)
                .color(SemanticColor::SecondaryLabel),
        )
        .into_any_element()
}

/// The Curator row of a playlist page (musicindex ADR 0081 R-CURATOR-4). A
/// confirmed link opens the feed page in the current path.
pub(crate) fn render_playlist_curator_row(
    curator: &PlaylistCuratorVm,
    cx: &mut Context<LibraryApp>,
) -> AnyElement {
    let row = div()
        .id("public-playlist-curator")
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap(spacing::SM)
        .child(
            Label::new(curator_row_label())
                .size(FontSize::Caption)
                .color(SemanticColor::SecondaryLabel),
        );
    match curator {
        PlaylistCuratorVm::Feed {
            feed_guid,
            title,
            badge,
            a11y_label,
        } => {
            let feed_guid = feed_guid.clone();
            row.child(curator_badge(badge))
                .child(
                    UiButton::styled("public-playlist-curator-open", ControlStyle::Unfilled)
                        .label(title.clone())
                        .a11y_label(a11y_label.clone())
                        .on_click(cx.listener(move |_this, _: &ClickEvent, _window, cx| {
                            cx.emit(crate::library::LibraryAppEvent::OpenIndexPublisherPage {
                                publisher_feed_guid: feed_guid.clone(),
                                start: NavigationPathStart::CurrentPath,
                            });
                        })),
                )
                .into_any_element()
        }
        PlaylistCuratorVm::Author { text } => row
            .child(Label::new(text.clone()).size(FontSize::Caption))
            .into_any_element(),
    }
}
