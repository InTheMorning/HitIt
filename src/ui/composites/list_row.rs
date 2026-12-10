#![warn(clippy::pedantic)]
//! Generic list row layout — a horizontal stack with HIG-conformant padding,
//! gap, and corner radius. Callers fill it with arbitrary children
//! (thumbnail, title, trailing actions). All dimensions scale.
//!
//! Accessibility note (ADR 0038 task 005): clickable rows can carry a
//! VM-sourced `a11y_label`. GPUI 0.2.x does not expose a row-level label sink
//! for `div`; the field is retained as contract data until the framework can
//! consume it.
//!
//! ADR 0101 Decision 6, task 007: a row can have one menu cell. The cell
//! is the last fixed column. It holds the "⋯" button, which shows on a
//! hover of the row and on the keyboard focus of the row. A right-click on
//! the row opens a menu with the same items. [`RowMenu`] and
//! [`row_menu_parts`] give the same menu to the playlist row.

use std::rc::Rc;

use gpui::{
    div, prelude::*, App, ClickEvent, Div, ElementId, Entity, FocusHandle, InteractiveElement,
    IntoElement, MouseButton, ParentElement, RenderOnce, Styled, Window,
};

use crate::ui::composites::playlist_popover::PlaylistOption;
use crate::ui::composites::track_drag::{
    attach_playlist_row_drag, attach_track_drag, drag_handle, PlaylistRowDragPayload,
    TrackDragPayload,
};
use crate::ui::composites::track_row_menu::{
    row_menu_state, track_row_menu_items, track_row_pointer_menu, TrackRowMenuCell,
    TrackRowMenuHandlers, TrackRowMenuState, TRACK_ROW_GROUP,
};
use crate::ui::primitives::selected_look::selected_look;
use crate::ui::primitives::{HStack, Label, PointerContextMenu};
use crate::ui::tokens::{color, FontSize, Radius, SemanticColor, Size, Spacing, TrackRowColumn};
use crate::view_models::library::TrackDragVm;
use crate::view_models::playlist_curation::PlaylistRowDragVm;
use crate::view_models::release_page::TrackRowMenuVm;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ListRowA11yLabel {
    pub label: gpui::SharedString,
}

/// Vertical density for a [`ListRow`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ListRowDensity {
    /// Tight rows for dense lists (e.g., track tables).
    Compact,
    /// Default — comfortable for most lists.
    #[default]
    Comfortable,
}

impl ListRowDensity {
    fn padding(self) -> Spacing {
        match self {
            Self::Compact => Spacing::XS,
            Self::Comfortable => Spacing::SM,
        }
    }

    fn gap(self) -> Spacing {
        match self {
            Self::Compact => Spacing::SM,
            Self::Comfortable => Spacing::MD,
        }
    }
}

/// The owner of the click of a row. A row with a click shows the hover
/// fill of a clickable row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RowClickOwner {
    /// The row owns the click, when it has an `on_click` handler.
    Row,
    /// A child of the row owns the click, for example the body of a
    /// `TrackRow`.
    Child,
}

/// One row in a list. Wraps an [`HStack`] with padding, gap, and rounding.
#[derive(IntoElement)]
#[must_use]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one row state (selected, focused, marked, menu cell), read by the row outline"
)]
pub struct ListRow {
    id: ElementId,
    density: ListRowDensity,
    selected: bool,
    focused: bool,
    /// The row opens the page that Back left open (R-NAV-2 item 2). It
    /// shows the mark: the outline of a selected row and a leading bar.
    marked: bool,
    a11y_label: Option<gpui::SharedString>,
    on_click: Option<ClickHandler>,
    /// The leading selection checkbox (ADR 0084 Decision 10, amended
    /// 2026-10-19 for selection mode). `None` hides it and reserves no
    /// space: a `Normal`-mode row, and a row with no selection model,
    /// both give `None`.
    checkbox: Option<gpui::AnyElement>,
    /// The audition control position of a track row (ADR 0084 Decision
    /// 11). `None` shows no control and reserves no space, until
    /// [ADR 0068](../../../docs/adr/0068-show-cue-and-audition-isolation.md)
    /// fills it.
    audition: Option<gpui::AnyElement>,
    /// The scroll probe of the focused row of a detail page (ADR 0084
    /// Decision 10, packet 018). It paints nothing.
    scroll_probe: Option<gpui::AnyElement>,
    /// The row has a menu cell (ADR 0083 task 007). A cell with no
    /// `menu` is empty and keeps its width.
    has_menu_cell: bool,
    /// The owner of the click, which sets the hover fill.
    click_owner: RowClickOwner,
    /// The last column of the row, after the menu cell: the download
    /// state icon of a release row (operator decision of 2026-10-23).
    trailing: Option<gpui::AnyElement>,
    /// The time column, before the menu cell (ADR 0089 Decision 6). It keeps
    /// its width when `time` is `None`, so the columns of a list align.
    has_time_column: bool,
    time: Option<gpui::SharedString>,
    /// The library column, the last fixed column (ADR 0089 Decision 6). It
    /// keeps its width when `library` is `None`.
    has_library_column: bool,
    library: Option<gpui::AnyElement>,
    /// The menu of the menu cell.
    menu: Option<RowMenu>,
    /// The drag of one track to a playlist (ADR 0083 task 008). `None`
    /// starts no drag.
    drag: Option<TrackDragVm>,
    /// The drag of one playlist row to a new place in My playlists (ADR 0089
    /// amendment of 2026-11-08). `None` starts no drag.
    playlist_drag: Option<PlaylistRowDragVm>,
    children: Vec<gpui::AnyElement>,
}

impl ListRow {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            density: ListRowDensity::default(),
            selected: false,
            focused: false,
            marked: false,
            a11y_label: None,
            on_click: None,
            checkbox: None,
            audition: None,
            scroll_probe: None,
            has_menu_cell: false,
            click_owner: RowClickOwner::Row,
            trailing: None,
            has_time_column: false,
            time: None,
            has_library_column: false,
            library: None,
            menu: None,
            drag: None,
            playlist_drag: None,
            children: Vec::new(),
        }
    }

    pub fn compact(id: impl Into<ElementId>) -> Self {
        Self::new(id).density(ListRowDensity::Compact)
    }

    pub fn density(mut self, density: ListRowDensity) -> Self {
        self.density = density;
        self
    }

    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    pub fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// The mark of a row that Back left open (R-NAV-2 item 2).
    pub(crate) fn marked(mut self, marked: bool) -> Self {
        self.marked = marked;
        self
    }

    pub fn a11y_label(mut self, label: ListRowA11yLabel) -> Self {
        self.a11y_label = Some(label.label);
        self
    }

    /// The leading selection checkbox (ADR 0084 Decision 10, amended
    /// 2026-10-19). A caller shows this only in selection mode: a caller
    /// with no selection model, or a `Normal`-mode row, never calls
    /// this, so the row reserves no checkbox space.
    pub fn checkbox(mut self, checkbox: gpui::AnyElement) -> Self {
        self.checkbox = Some(checkbox);
        self
    }

    /// The audition control position of a track row (ADR 0084 Decision
    /// 11). No packet fills this yet, so no caller passes one.
    pub fn audition(mut self, audition: gpui::AnyElement) -> Self {
        self.audition = Some(audition);
        self
    }

    /// The scroll probe of the focused row of a detail page (ADR 0084
    /// Decision 10, packet 018), from `ScrollReveal::probe`. The row gives
    /// it its own bounds, so the column can keep the row in view.
    pub(crate) fn scroll_probe(mut self, probe: Option<gpui::AnyElement>) -> Self {
        self.scroll_probe = probe;
        self
    }

    /// A child of the row owns the click, so the row shows the hover fill
    /// of a clickable row. The two Music list columns and the detail
    /// column thus show the same hover fill (operator walk of 2026-10-22).
    pub(crate) const fn child_click(mut self) -> Self {
        self.click_owner = RowClickOwner::Child;
        self
    }

    /// Puts `element` in the last column, after the menu cell. A release
    /// row puts its download state icon here, so the icon is at the right
    /// edge and the hover "⋯" shows to its left (operator decision of
    /// 2026-10-23).
    pub(crate) fn trailing(mut self, element: impl IntoElement) -> Self {
        self.trailing = Some(element.into_any_element());
        self
    }

    /// The time column of the row (ADR 0089 Decision 6). The column has the
    /// width of the duration text, and it holds `time` when the row knows it.
    pub(crate) fn time_column(mut self, time: Option<gpui::SharedString>) -> Self {
        self.has_time_column = true;
        self.time = time;
        self
    }

    /// The library column of the row (ADR 0089 Decision 6). It has the width
    /// of one icon control, and it holds `element` when the row has one.
    pub(crate) fn library_column(mut self, element: Option<gpui::AnyElement>) -> Self {
        self.has_library_column = true;
        self.library = element;
        self
    }

    /// The menu cell of the row (ADR 0083 task 007). The cell is the last
    /// fixed column. It keeps its width when `menu` is `None`, so each cell
    /// of a list starts at the same position. A row with a menu is the
    /// hover group of the cell and opens the same menu on a right-click.
    pub(crate) fn menu_cell(mut self, menu: Option<RowMenu>) -> Self {
        self.has_menu_cell = true;
        self.menu = menu;
        self
    }

    /// The drag fact of a track row (ADR 0083 task 008). With `Some`, a
    /// drag of the row starts a drag of the track to a playlist.
    pub(crate) fn drag(mut self, drag: Option<TrackDragVm>) -> Self {
        self.drag = drag;
        self
    }

    /// The drag fact of a playlist row of My playlists (ADR 0089 amendment
    /// of 2026-11-08). With `Some`, a drag of the row moves the playlist in
    /// the curator order. A row that has a track drag keeps it.
    pub(crate) fn playlist_drag(mut self, drag: Option<PlaylistRowDragVm>) -> Self {
        self.playlist_drag = drag;
        self
    }

    pub fn on_click<F>(mut self, handler: F) -> Self
    where
        F: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for ListRow {
    fn extend(&mut self, elements: impl IntoIterator<Item = gpui::AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ListRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pad_x = self.density.padding().scaled(cx);
        let pad_y = self.density.padding().scaled(cx);
        let radius = Radius::SM.scaled(cx);
        let stack = HStack::new().spacing(self.density.gap()).center();
        let selected = self.selected;
        let focused = self.focused;
        let marked = self.marked;
        let on_click = self.on_click.clone();
        let focus = color(cx, SemanticColor::Focus);
        let hover_bg = color(cx, SemanticColor::GroupBackground);
        let has_click_action = on_click.is_some();
        // A hover fill would replace the gradient of the selected look.
        let hover_fill =
            matches!(self.click_owner, RowClickOwner::Child) && !has_click_action && !selected;

        // ADR 0084 Decision 10 Amendment, 2026-10-19: the checkbox shows
        // only in selection mode. The caller gives one only then, so it
        // always renders, with no hover reveal.
        let checkbox = self.checkbox;

        // Musicindex ADR 0080 R-LIST-2: a row of My playlists moves only from
        // its drag handle, the first item at the left side of the row.
        let playlist_handle = self.playlist_drag.as_ref().map(|drag| {
            attach_playlist_row_drag(
                drag_handle(
                    format!("playlist-row-drag-handle-{}", drag.playlist_id),
                    drag.a11y_label.clone(),
                    cx,
                ),
                PlaylistRowDragPayload::from_vm(drag),
            )
            .into_any_element()
        });

        // ADR 0083 task 007: the menu cell is the last fixed column.
        let has_menu_cell = self.has_menu_cell;
        let (menu_cell, menu_root) = if has_menu_cell {
            let (cell, root) = row_menu_parts(self.menu, menu_cell(cx), focused, window, cx);
            (Some(cell.into_any_element()), root)
        } else {
            (None, RowMenuRoot::empty())
        };

        // ADR 0089 Decision 6: the time and the library columns keep their
        // width on each row of a list, also when the row has no value.
        let time_column = self
            .has_time_column
            .then(|| time_column_cell(self.time, cx));
        let library_column = self
            .has_library_column
            .then(|| library_column_cell(self.library, cx));

        // ADR 0084 Decision 1: a row in a scrolling list keeps its content
        // height. A list column has a fixed height, and a flex child shrinks
        // by default, so a row without this overlaps the next row.
        let mut row = div()
            .id(self.id)
            .flex_shrink_0()
            .px(pad_x)
            .py(pad_y)
            .when(has_click_action, |el| {
                el.min_h(Size::MinHitTarget.scaled(cx))
            })
            .rounded(radius)
            // The border always takes its space, so an outline moves no row.
            .border_2()
            .border_color(gpui::transparent_black())
            // musicindex ADR 0051 R-SELECT-1: a selected row has the selected
            // look. The border stays free for the focus ring.
            .when(selected, |el| selected_look(el, radius, None, cx))
            .when(row_border_is_focus(selected, focused), |el| {
                el.border_color(focus)
            })
            .child(
                stack.children(
                    // ADR 0084 Decision 10: the checkbox leads the row.
                    // Decision 11: the audition slot trails it. Each is
                    // `None` until its owning decision fills it, so neither
                    // reserves space here.
                    playlist_handle
                        .into_iter()
                        .chain(checkbox)
                        .chain(self.children)
                        .chain(self.audition)
                        .chain(time_column)
                        .chain(menu_cell)
                        .chain(library_column)
                        .chain(self.trailing),
                ),
            )
            // R-NAV-2 item 2: the leading bar of a marked row. It sits over
            // the row padding, so the mark moves no content.
            .when_some(row_mark_bar(marked, cx), |el, bar| el.relative().child(bar))
            .when(has_menu_cell, |el| el.group(TRACK_ROW_GROUP))
            .when_some(self.scroll_probe, |el, probe| el.relative().child(probe));
        row = menu_root.attach(row);
        if hover_fill {
            row = row.hover(move |el| el.bg(hover_bg));
        }

        if let Some(handler) = on_click {
            row = row
                .cursor_pointer()
                .when(!selected, |el| el.hover(move |el| el.bg(hover_bg)))
                .on_click(move |event, window, cx| {
                    handler(event, window, cx);
                });
        }

        // ADR 0083 task 008, decision D12: the drag starts on the same
        // element as the click, so a drag clears the pending click.
        if let Some(drag) = &self.drag {
            row = attach_track_drag(row, TrackDragPayload::from_vm(drag));
        }

        row
    }
}

/// The menu of a list row: the view model of the menu, the playlists of
/// its "Add to playlist" level, its handlers and the focus that the
/// right-click menu gives back (ADR 0083 task 007).
#[derive(Clone)]
pub(crate) struct RowMenu {
    pub(crate) menu: TrackRowMenuVm,
    pub(crate) playlists: Rc<Vec<PlaylistOption>>,
    pub(crate) handlers: TrackRowMenuHandlers,
    pub(crate) return_focus: FocusHandle,
}

/// The part of a row menu that the row root holds: the right-click
/// handler and the open right-click menu.
pub(crate) struct RowMenuRoot {
    state: Option<Entity<TrackRowMenuState>>,
    pointer_menu: Option<PointerContextMenu>,
}

impl RowMenuRoot {
    /// A row with no menu: no right-click handler and no menu.
    pub(crate) const fn empty() -> Self {
        Self {
            state: None,
            pointer_menu: None,
        }
    }

    /// Attaches the right-click handler and the open right-click menu to
    /// `root`. A row with no menu does not change.
    pub(crate) fn attach<E: InteractiveElement + ParentElement>(self, root: E) -> E {
        let mut root = root;
        if let Some(state) = self.state {
            root = root.on_mouse_down(MouseButton::Right, move |event, _, cx| {
                state.update(cx, |state, cx| {
                    state.open_at(event.position);
                    cx.notify();
                });
                cx.stop_propagation();
            });
        }
        root.children(self.pointer_menu)
    }
}

/// The menu cell and the root part of a row menu for one render (ADR 0101
/// Decision 6). `cell` is the fixed column of the "⋯" button. With no
/// menu, the cell is empty and keeps its width, and the root part is
/// empty.
pub(crate) fn row_menu_parts(
    menu: Option<RowMenu>,
    cell: Div,
    focused: bool,
    window: &mut Window,
    cx: &mut App,
) -> (TrackRowMenuCell, RowMenuRoot) {
    let menu_cell = TrackRowMenuCell::new(cell, focused);
    let Some(RowMenu {
        menu,
        playlists,
        handlers,
        return_focus,
    }) = menu
    else {
        return (menu_cell, RowMenuRoot::empty());
    };
    let state = row_menu_state(&menu.id, window, cx);
    let items = track_row_menu_items(&menu, &playlists, &handlers, &state);
    let pointer_menu = state.read(cx).pointer().map(|position| {
        track_row_pointer_menu(&menu, position, return_focus, items.clone(), &state)
    });
    (
        menu_cell.menu(menu, items, state.clone()),
        RowMenuRoot {
            state: Some(state),
            pointer_menu,
        },
    )
}

/// The fixed menu column of a list row. Its width is the token width of
/// the menu column of a track row, so the hover fill of the button is not
/// cut. It has the height of a hit target, so each row has the same
/// height with or without a menu.
/// The time column cell of a list row (ADR 0089 Decision 6). The width is
/// the duration width of [`TrackRowColumn::Duration`].
fn time_column_cell(time: Option<gpui::SharedString>, cx: &App) -> gpui::AnyElement {
    div()
        .flex_none()
        .w(TrackRowColumn::Duration.scaled(cx))
        .flex()
        .justify_end()
        .when_some(time, |el, text| {
            el.child(
                Label::new(text)
                    .size(FontSize::Micro)
                    .color(SemanticColor::TertiaryLabel),
            )
        })
        .into_any_element()
}

/// The library column cell of a list row (ADR 0089 Decision 6). The width is
/// the icon width of [`TrackRowColumn::DownloadState`].
fn library_column_cell(element: Option<gpui::AnyElement>, cx: &App) -> gpui::AnyElement {
    div()
        .flex_none()
        .w(TrackRowColumn::DownloadState.scaled(cx))
        .flex()
        .items_center()
        .justify_center()
        .when_some(element, ParentElement::child)
        .into_any_element()
}

pub(crate) fn menu_cell(cx: &App) -> Div {
    div()
        .w(TrackRowColumn::Menu.scaled(cx))
        .flex_shrink_0()
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .min_h(Size::MinHitTarget.scaled(cx))
        .debug_selector(|| "list-row-menu-cell".to_owned())
}

/// The outline of a list row and of a selectable tile (ADR 0084 Decision
/// 10).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RowOutline {
    None,
    Selected,
    Focus,
}

/// The keyboard focus outline wins, so each focused row shows it, selected
/// or not. The operator found on 2026-10-19 that the focus showed only on a
/// selected row. The mark of the row that Back left open is not an outline
/// (R-NAV-2 item 2, operator choice 2026-12-09): see [`row_mark_bar`].
pub(crate) const fn row_outline(selected: bool, focused: bool) -> RowOutline {
    match (selected, focused) {
        (_, true) => RowOutline::Focus,
        (true, false) => RowOutline::Selected,
        (false, false) => RowOutline::None,
    }
}

/// The border color of a list row. Only the focus ring colors the border.
/// A selected row has no border color, because the look draws its edge
/// inside the border (musicindex ADR 0051 R-SELECT-1). A marked row has no
/// border color, so a Tab to the list adds a clear ring (R-NAV-2 item 2,
/// operator choice 2026-12-09).
const fn row_border_is_focus(selected: bool, focused: bool) -> bool {
    matches!(row_outline(selected, focused), RowOutline::Focus)
}

/// The mark of the row or tile that Back left open (musicindex ADR 0080
/// R-NAV-2 item 2, operator choice 2026-12-09): only a leading bar of
/// `Size::RowMarkBar` in the accent color, with no border color and no
/// fill. A focused marked row shows the bar and the full focus ring. The
/// caller puts the bar in an element with `relative()` positioning.
pub(crate) fn row_mark_bar(marked: bool, cx: &App) -> Option<Div> {
    marked.then(|| {
        div()
            .absolute()
            .left_0()
            .top_0()
            .bottom_0()
            .w(Size::RowMarkBar.scaled(cx))
            .bg(color(cx, SemanticColor::Accent))
            .debug_selector(|| "row-mark-bar".to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{px, Bounds, Pixels, TestAppContext, VisualTestContext};

    use crate::ui::tokens::ScaleFactor;
    use crate::view_models::release_page::TrackRowMenuFacts;

    /// The state of the menu cell under test.
    #[derive(Clone, Copy, Debug)]
    enum CellCase {
        /// The row has a menu cell with no menu.
        Empty,
        /// The row has a menu, and the cell is hidden until a hover.
        Hidden,
        /// The row has the keyboard focus, so the cell is visible.
        Visible,
    }

    struct MenuCellTest {
        case: CellCase,
        focus: FocusHandle,
    }

    impl gpui::Render for MenuCellTest {
        fn render(
            &mut self,
            _window: &mut Window,
            _cx: &mut gpui::Context<Self>,
        ) -> impl IntoElement {
            let menu = TrackRowMenuVm::project(&TrackRowMenuFacts {
                inspect_sources: true,
                ..TrackRowMenuFacts::new("row", "Song", false)
            })
            .map(|menu| RowMenu {
                menu,
                playlists: Rc::new(Vec::new()),
                handlers: TrackRowMenuHandlers {
                    action: Rc::new(|_, _, _| {}),
                    select_playlist: Rc::new(|_, _, _| {}),
                    create_playlist: Rc::new(|_, _, _| {}),
                },
                return_focus: self.focus.clone(),
            });
            let (menu, focused) = match self.case {
                CellCase::Empty => (None, false),
                CellCase::Hidden => (menu, false),
                CellCase::Visible => (menu, true),
            };
            div().w(px(600.0)).child(
                ListRow::new("row")
                    .focused(focused)
                    .child(div().flex_1().min_w_0().child("Song"))
                    .menu_cell(menu),
            )
        }
    }

    fn cell_bounds(cx: &mut VisualTestContext) -> Bounds<Pixels> {
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        cx.debug_bounds("list-row-menu-cell")
            .expect("the menu cell bounds are recorded")
    }

    /// R83-7-12 (ADR 0101 Decision 6, task 007): the menu cell of
    /// `ListRow` has its token width when it is empty, hidden or visible.
    /// The cell starts at the same position in each case.
    #[gpui::test]
    fn adr_0083_list_row_actions_r83_7_12_menu_cell_keeps_its_width(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let (view, cx) = cx.add_window_view(|_, cx| MenuCellTest {
            case: CellCase::Empty,
            focus: cx.focus_handle(),
        });
        let mut cases = Vec::new();
        for case in [CellCase::Empty, CellCase::Hidden, CellCase::Visible] {
            view.update(cx, |this, cx| {
                this.case = case;
                cx.notify();
            });
            cases.push((case, cell_bounds(cx)));
        }
        let first = cases[0].1;
        for (case, bounds) in cases {
            assert_eq!(
                bounds.size.width,
                TrackRowColumn::Menu.scaled_px(ScaleFactor::Medium),
                "{case:?}: the cell must have the token width"
            );
            // The focus outline is 1 px wider than the plain border, so a
            // focused row moves its content by at most 1 px.
            let shift = bounds.origin.x - first.origin.x;
            assert!(
                shift >= px(-1.0) && shift <= px(1.0),
                "{case:?}: the cell must start at the same position, moved by {shift:?}"
            );
        }
    }

    /// musicindex ADR 0051 R-SELECT-1 and ADR 0073 R-FOCUS-2: a selected and
    /// focused row has the focus ring as its border, over the selected look.
    /// A selected row has no accent border. Fix: `row_border_is_focus`.
    #[test]
    fn selected_and_focused_row_shows_the_focus_ring_over_the_look() {
        assert!(row_border_is_focus(true, true));
        assert!(!row_border_is_focus(true, false));
    }

    #[test]
    fn adr_0084_selection_focus_outline_shows_on_each_focused_row() {
        assert_eq!(row_outline(false, true), RowOutline::Focus);
        assert_eq!(row_outline(true, true), RowOutline::Focus);
        assert_eq!(row_outline(true, false), RowOutline::Selected);
        assert_eq!(row_outline(false, false), RowOutline::None);
    }

    struct MarkedRowTest {
        marked: bool,
        focused: bool,
    }

    impl gpui::Render for MarkedRowTest {
        fn render(
            &mut self,
            _window: &mut Window,
            _cx: &mut gpui::Context<Self>,
        ) -> impl IntoElement {
            div().w(px(600.0)).child(
                ListRow::new("row")
                    .marked(self.marked)
                    .focused(self.focused)
                    .child(div().flex_1().min_w_0().child("Release")),
            )
        }
    }

    /// musicindex ADR 0080 R-NAV-2 item 2, operator choice 2026-12-09: the
    /// mark of the row that Back left open is only the leading bar. A
    /// marked row without keyboard focus has no focus border, so a Tab to
    /// the list adds a clear ring (operator finding 2026-12-09, ADR 0125 V1).
    /// A focused marked row keeps the bar. Fix: `row_border_is_focus` and
    /// `row_mark_bar` in `list_row.rs`.
    #[gpui::test]
    fn r_nav_2_marked_row_shows_only_the_bar_until_the_keyboard_focus(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        assert!(
            !row_border_is_focus(false, false),
            "musicindex ADR 0080 §R-NAV-2 item 2: a marked row without keyboard focus shows only the leading bar. The focus border is for the ADR 0073 R-FOCUS-2 ring. Fix: row_border_is_focus in list_row.rs"
        );
        let (view, cx) = cx.add_window_view(|_, _| MarkedRowTest {
            marked: true,
            focused: false,
        });
        for (marked, focused) in [(true, false), (true, true), (false, false)] {
            view.update(cx, |this, cx| {
                this.marked = marked;
                this.focused = focused;
                cx.notify();
            });
            cx.update(|window, cx| {
                let _ = window.draw(cx);
            });
            assert_eq!(
                cx.debug_bounds("row-mark-bar").is_some(),
                marked,
                "musicindex ADR 0080 §R-NAV-2 item 2: marked {marked}, focused {focused}: the leading bar must show only on a marked row, also with the ADR 0073 R-FOCUS-2 ring. Fix: row_mark_bar in ListRow"
            );
        }
    }

    #[test]
    fn clickable_row_carries_accessibility_label() {
        let row = ListRow::new("result:1").a11y_label(ListRowA11yLabel {
            label: "Open search result".into(),
        });

        assert_eq!(
            row.a11y_label,
            Some(gpui::SharedString::from("Open search result"))
        );
    }
}
