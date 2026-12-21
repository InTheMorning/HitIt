//! The rows of the search results in the Music list column (ADR 0084
//! Decision 2, packet 010).
//!
//! The view model gives each text, each state word, each badge and the
//! selection facts of each row. This shell lays out the row in the order
//! of a Releases list row: the checkbox, the thumbnail, the title and the
//! second line, the state word and the badge.

#![warn(clippy::pedantic)]

use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    div, AnyElement, App, ClickEvent, FontWeight, Image, IntoElement, Modifiers, ParentElement,
    SharedString, Styled, Window,
};
use musicindex_publisher::row_text::RowDot;

use crate::ui::composites::{
    CollectionArt, CollectionArtImage, EntityKind, ListRow, ListRowA11yLabel, TagBadge,
    TagBadgeDisplay, Thumbnail, ThumbnailSize,
};
use crate::ui::primitives::{Checkbox, CheckboxState, Label};
use crate::ui::shells::library::destination_row_second_line::destination_row_second_line;
use crate::ui::shells::library::window_groups::{
    render_window_group_badges, render_window_group_row_art, BadgePlace,
};
use crate::ui::tokens::{FontSize, SemanticColor};
use crate::view_models::collection_art::CollectionKind;
use crate::view_models::detail_selection::DetailRowKey;
use crate::view_models::list_selection::RowCheckState;
use crate::view_models::search_results::SearchLibraryCommand;
use crate::view_models::search_results::{
    SearchResultOrigin, SearchResultRowVm, SearchResultsTab, SearchRowBadge,
};
use crate::view_models::window_groups::WindowGroupTileVm;

/// A click on the body of a search row: the tab, the row id, the selection
/// key of the row and the modifier keys. The app layer opens the page, or
/// changes the selection in selection mode.
pub(crate) type SearchResultSelectHandler = Rc<
    dyn Fn(SearchResultsTab, String, Option<DetailRowKey>, Modifiers, &mut Window, &mut App)
        + 'static,
>;

/// A click on the checkbox of a search row.
pub(crate) type SearchResultToggleHandler = Rc<dyn Fn(DetailRowKey, &mut Window, &mut App)>;

pub(crate) type SearchLibraryHandler =
    Rc<dyn Fn(DetailRowKey, SearchLibraryCommand, &mut Window, &mut App)>;

/// The callbacks of one search row.
#[derive(Clone, Copy)]
pub(crate) struct SearchResultRowHandlers<'a> {
    pub(crate) select: Option<&'a SearchResultSelectHandler>,
    pub(crate) toggle: Option<&'a SearchResultToggleHandler>,
    pub(crate) library: Option<&'a SearchLibraryHandler>,
    pub(crate) library_playlists: &'a Rc<Vec<crate::ui::composites::PlaylistOption>>,
    pub(crate) library_focus: Option<&'a gpui::FocusHandle>,
}

/// The leading image of one search row: the thumbnail, or the logo frame of
/// a row that has art in its view model (packet 028 D3).
pub(crate) enum SearchRowLeading {
    /// The thumbnail, with its image when it loaded.
    Thumbnail(Option<Arc<Image>>),
    /// The logo frame of a Library name row, as the Artists list shows it.
    /// The view model gives the kind of the frame.
    Collection {
        image: CollectionArtImage,
        kind: CollectionKind,
    },
}

/// Renders one search row. The row carries its group tab, so a row of the
/// tab All opens with the tab of its own group.
pub(crate) fn render_result_row(
    row: SearchResultRowVm,
    leading: SearchRowLeading,
    handlers: SearchResultRowHandlers<'_>,
    _cx: &App,
) -> AnyElement {
    let tab = row.tab;
    let kind = entity_kind_for_tab(tab);
    let row_id = row.id.clone();
    let element_id = format!("search-results-{}-{row_id}", tab_id(tab));
    let selection = row.selection.clone();
    let mut list_row = ListRow::new(SharedString::from(element_id.clone()))
        .a11y_label(ListRowA11yLabel {
            label: SharedString::from(row.a11y_label.clone()),
        })
        .selected(selection.is_marked())
        .focused(selection.focused)
        .marked(row.marked);

    // ADR 0084 Decision 10 Amendment, 2026-10-19: the checkbox shows only
    // in selection mode, as on a Releases list row.
    if let (true, Some(key), Some(toggle)) =
        (selection.checkbox_visible, row.key.clone(), handlers.toggle)
    {
        let toggle = Rc::clone(toggle);
        list_row = list_row.checkbox(
            Checkbox::new(
                SharedString::from(format!("{element_id}-checkbox")),
                checkbox_state_for(selection.check_state),
            )
            .a11y_label(selection.checkbox_a11y_label.clone())
            .on_click(move |_event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                toggle(key.clone(), window, cx);
            })
            .into_any_element(),
        );
    }

    list_row = match leading {
        SearchRowLeading::Thumbnail(thumbnail) => {
            list_row.child(Thumbnail::new(kind, ThumbnailSize::Sm).image(thumbnail))
        }
        SearchRowLeading::Collection { image, kind } => {
            list_row.child(CollectionArt::new(image, kind, ThumbnailSize::Sm))
        }
    };
    list_row = list_row.child(result_row_text(&row));
    // ADR 0089 Decision 6: the search rows use the time and library columns
    // of a Releases row. A search row has no duration.
    list_row = list_row
        .time_column(None)
        .library_column(search_library_cell(&row, &handlers, &element_id));
    if let Some(badge) = &row.badge {
        list_row = list_row.child(TagBadge::new(TagBadgeDisplay {
            kind: entity_kind_for_badge(badge),
            label: Some(SharedString::from(badge.label().to_owned())),
        }));
    }

    if let Some(handler) = handlers.select.cloned() {
        let key = row.key;
        list_row = list_row.on_click(move |event: &ClickEvent, window, cx| {
            handler(
                tab,
                row_id.clone(),
                key.clone(),
                event.modifiers(),
                window,
                cx,
            );
        });
    }

    list_row.into_any_element()
}

/// The search row uses the shared icon and its typed menu (ADR 0124 Decision 6).
fn search_library_cell(
    row: &SearchResultRowVm,
    handlers: &SearchResultRowHandlers<'_>,
    element_id: &str,
) -> Option<AnyElement> {
    let state = row.download_state.as_ref()?;
    Some({
        let on_action = handlers
            .library
            .zip(row.key.as_ref())
            .map(|(handler, key)| {
                let handler = Rc::clone(handler);
                let key = key.clone();
                let tap = state.tap;
                Rc::new(move |window: &mut Window, cx: &mut App| {
                    handler(key.clone(), SearchLibraryCommand::Tap(tap), window, cx);
                })
                    as crate::ui::composites::release_download_state::LibraryControlHandler
            })
            .filter(|_| state.tap != crate::view_models::release_download_state::DownloadTap::Menu);
        let menu = row
            .library_menu
            .as_ref()
            .zip(row.key.as_ref())
            .zip(handlers.library)
            .zip(handlers.library_focus)
            .map(|(((menu, key), handler), focus)| {
                let action_key = key.clone();
                let action_handler = Rc::clone(handler);
                let select_key = key.clone();
                let select_handler = Rc::clone(handler);
                let create_key = key.clone();
                let create_handler = Rc::clone(handler);
                crate::ui::composites::list_row::RowMenu {
                    menu: menu.clone(),
                    playlists: Rc::clone(handlers.library_playlists),
                    return_focus: focus.clone(),
                    handlers: crate::ui::composites::TrackRowMenuHandlers {
                        action: Rc::new(move |action, window, cx| {
                            action_handler(
                                action_key.clone(),
                                SearchLibraryCommand::Menu(action),
                                window,
                                cx,
                            );
                        }),
                        select_playlist: Rc::new(move |id, window, cx| {
                            select_handler(
                                select_key.clone(),
                                SearchLibraryCommand::AddToPlaylist(*id),
                                window,
                                cx,
                            );
                        }),
                        create_playlist: Rc::new(move |name, window, cx| {
                            create_handler(
                                create_key.clone(),
                                SearchLibraryCommand::CreatePlaylist(name.clone()),
                                window,
                                cx,
                            );
                        }),
                    },
                }
            });
        crate::ui::composites::release_download_state::render_library_control(
            state.clone(),
            format!("{element_id}-download-state"),
            menu,
            on_action,
        )
    })
}

/// Renders one group row of a saved search (ADR 0086 Decision 6, packet
/// 005 decision D10). The row has the layout of a release row of the page:
/// the checkbox in selection mode, the group art, the title and the date
/// span, then the state word, the Library count and the kind badge. The
/// view model gives each text and the checkbox state. A click selects the
/// members in selection mode, or opens the window group page.
pub(crate) fn render_window_group_result_row(
    tab: SearchResultsTab,
    tile: &WindowGroupTileVm,
    art: CollectionArtImage,
    handlers: SearchResultRowHandlers<'_>,
    cx: &App,
) -> AnyElement {
    let key = DetailRowKey::Release(tile.page_key.anchor.clone());
    let selection = &tile.selection;
    let mut list_row = ListRow::new(SharedString::from(tile.element_id.clone()))
        .a11y_label(ListRowA11yLabel {
            label: SharedString::from(tile.a11y_label.clone()),
        })
        .selected(selection.is_marked())
        .focused(selection.focused);
    if let (true, Some(toggle)) = (selection.checkbox_visible, handlers.toggle) {
        let toggle = Rc::clone(toggle);
        let checkbox_key = key.clone();
        list_row = list_row.checkbox(
            Checkbox::new(
                SharedString::from(format!("{}-checkbox", tile.element_id)),
                checkbox_state_for(selection.check_state),
            )
            .a11y_label(selection.checkbox_a11y_label.clone())
            .on_click(move |_event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                toggle(checkbox_key.clone(), window, cx);
            })
            .into_any_element(),
        );
    }
    let text = div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .child(
            Label::new(tile.title.clone())
                .size(FontSize::Micro)
                .weight(FontWeight::MEDIUM),
        )
        .child(
            Label::new(tile.date_span.clone())
                .size(FontSize::Micro)
                .color(SemanticColor::TertiaryLabel),
        );
    // ADR 0089 Decision 6: a group row has no time and no library state, and
    // it keeps the two columns of a Releases row.
    list_row = list_row
        .child(render_window_group_row_art(art))
        .child(text)
        .child(render_window_group_badges(tile, BadgePlace::Last, cx))
        .time_column(None)
        .library_column(None);
    if let Some(handler) = handlers.select.cloned() {
        let row_id = tile.open_row_id.clone();
        list_row = list_row.on_click(move |event: &ClickEvent, window, cx| {
            handler(
                tab,
                row_id.clone(),
                Some(key.clone()),
                event.modifiers(),
                window,
                cx,
            );
        });
    }
    list_row.into_any_element()
}

/// Renders one row that waits for the `MusicIndex` results.
pub(crate) fn render_pending_result_row(tab: SearchResultsTab, index: usize) -> AnyElement {
    let kind = entity_kind_for_tab(tab);
    ListRow::new(SharedString::from(format!(
        "search-results-{}-pending-{index}",
        tab_id(tab)
    )))
    .a11y_label(ListRowA11yLabel {
        label: SharedString::from("Loading search result"),
    })
    .child(Thumbnail::new(kind, ThumbnailSize::Sm))
    .child(
        div().flex_1().min_w_0().overflow_hidden().child(
            Label::new("Loading result")
                .size(FontSize::Micro)
                .color(SemanticColor::TertiaryLabel),
        ),
    )
    .into_any_element()
}

/// The title and the second line. The container is a block row item with
/// `flex_1()`, not a flex column, so the title can truncate (ADR 0063,
/// Column Text Does Not Truncate). A long title then stays on one line
/// (ADR 0097 task 007).
fn result_row_text(row: &SearchResultRowVm) -> AnyElement {
    let mut text = div().flex_1().min_w_0().overflow_hidden().child(
        Label::new(row.label.clone())
            .size(FontSize::Micro)
            .weight(FontWeight::MEDIUM)
            .truncated(),
    );

    text = text.children(destination_row_second_line(
        row.type_tag.clone(),
        row.secondary_text.clone(),
    ));

    text.into_any_element()
}

/// The origin word of an Index detail page header. A search row shows no
/// origin word (packet 010 decision D4).
pub(crate) fn origin_label(origin: SearchResultOrigin) -> Label {
    Label::new(origin_label_text(origin))
        .size(FontSize::Micro)
        .color(origin_label_color(origin))
}

pub(crate) const fn tab_id(tab: SearchResultsTab) -> &'static str {
    match tab {
        SearchResultsTab::All => "all",
        SearchResultsTab::Releases => "releases",
        SearchResultsTab::Tracks => "tracks",
        SearchResultsTab::Artists => "artists",
        SearchResultsTab::Backstage => "backstage",
    }
}

/// The kind of the placeholder of a row of a tab. The tab All has rows of
/// each group, so its loading rows show the release placeholder.
const fn entity_kind_for_tab(tab: SearchResultsTab) -> EntityKind {
    match tab {
        SearchResultsTab::All | SearchResultsTab::Releases => EntityKind::Release,
        SearchResultsTab::Tracks => EntityKind::Track,
        SearchResultsTab::Artists => EntityKind::Artist,
        SearchResultsTab::Backstage => EntityKind::Feed,
    }
}

/// Maps the shared role dot to the badge color (musicindex ADR 0158).
fn entity_kind_for_badge(badge: &SearchRowBadge) -> EntityKind {
    match badge {
        SearchRowBadge::Release(_) => EntityKind::Release,
        SearchRowBadge::Playlist => EntityKind::Playlist,
        SearchRowBadge::Artist => EntityKind::Artist,
        SearchRowBadge::Roles(label) => match label.dot {
            RowDot::Role(role) => EntityKind::from_legacy_str(role.word()),
            RowDot::Neutral => EntityKind::NeutralRole,
            RowDot::Feed => EntityKind::Feed,
            RowDot::Playlist => EntityKind::Playlist,
            RowDot::Track => EntityKind::Track,
        },
        SearchRowBadge::Feed => EntityKind::Feed,
    }
}

/// Maps the typed check state of the view model to the state of the
/// checkbox primitive. A search row has one member, so it never reads
/// mixed. A group row can read mixed.
fn checkbox_state_for(check_state: RowCheckState) -> CheckboxState {
    match check_state {
        RowCheckState::Checked => CheckboxState::Checked,
        RowCheckState::Mixed => CheckboxState::Mixed,
        RowCheckState::Clear => CheckboxState::NotChecked,
    }
}

const fn origin_label_text(origin: SearchResultOrigin) -> &'static str {
    match origin {
        SearchResultOrigin::Library => "In Library",
        SearchResultOrigin::Index => "Index",
    }
}

const fn origin_label_color(origin: SearchResultOrigin) -> SemanticColor {
    match origin {
        SearchResultOrigin::Library => SemanticColor::Accent,
        SearchResultOrigin::Index => SemanticColor::TertiaryLabel,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use musicindex_publisher::roles::agreed_values_label;

    #[test]
    fn tab_ids_are_stable() {
        assert_eq!(tab_id(SearchResultsTab::Releases), "releases");
        assert_eq!(tab_id(SearchResultsTab::Artists), "artists");
        assert_eq!(tab_id(SearchResultsTab::Tracks), "tracks");
        assert_eq!(tab_id(SearchResultsTab::All), "all");
        assert_eq!(tab_id(SearchResultsTab::Backstage), "backstage");
    }

    #[test]
    fn origin_labels_use_membership_language() {
        assert_eq!(origin_label_text(SearchResultOrigin::Library), "In Library");
        assert_eq!(origin_label_text(SearchResultOrigin::Index), "Index");
        assert_eq!(
            origin_label_color(SearchResultOrigin::Library),
            SemanticColor::Accent
        );
    }

    /// ADR 0098 task 002: a role badge has the color of its first role, and
    /// the "Feed" and "Artist" badges keep their colors.
    #[test]
    fn adr_0098_task_002_label_role_badge_has_the_label_color() {
        let badge = SearchRowBadge::Roles(agreed_values_label(&["label", "host"]));
        assert_eq!(entity_kind_for_badge(&badge), EntityKind::Label);
        assert_eq!(
            entity_kind_for_badge(&SearchRowBadge::Feed),
            EntityKind::Feed
        );
        assert_eq!(
            entity_kind_for_badge(&SearchRowBadge::Artist),
            EntityKind::Artist
        );
    }

    #[test]
    fn adr_0126_other_agreed_role_dot_uses_the_muted_text_color() {
        let badge = SearchRowBadge::Roles(agreed_values_label(&["studio"]));
        assert_eq!(
            entity_kind_for_badge(&badge).fill_token(),
            SemanticColor::SecondaryLabel
        );
    }
}
