//! The drag of tracks to a playlist (ADR 0101 Decision 6, task 008).
//!
//! This composite holds the two drag payloads, the one drag preview, the
//! drag source of a track row and the drop target of a playlist row.
//!
//! - A `TrackRow` and a Tracks list row start a [`TrackDragPayload`]. In
//!   selection mode, a checked row carries each checked track (ADR 0101
//!   Decision 6, amended 2026-10-21; ADR 0084 task 031).
//! - The drag handle of a playlist entry starts a
//!   [`PlaylistTrackDragPayload`].
//! - Both drags show [`TrackDragPreview`].
//! - [`playlist_drop_target`] gives each drop to the handler of its host.
//!
//! The drag cursors and the handle follow musicindex ADR 0080 R-LIST-2 and
//! R-LIST-3. A drag that changes the order of a list starts only from a
//! [`drag_handle`] at the left side of the row: a playlist entry, a row of
//! My playlists and a cue row. A drag that adds a track to a playlist keeps
//! the full row (R-LIST-2 item 4). The part that starts a drag shows the open
//! hand, and the drag shows the closed hand (R-LIST-3 items 2 and 3).
//!
//! The drag is for the mouse only (decision D11). The row menu and the
//! action bar stay the paths for the keyboard (ADR 0084 Decision 10).

#![warn(clippy::pedantic)]

use std::rc::Rc;

use gpui::{
    div, prelude::*, AnyElement, App, BorderStyle, Context, CursorStyle, Div, Entity, FontWeight,
    Hsla, MouseButton, Pixels, Point, SharedString, Stateful, StyleRefinement, Window,
};

use gpui_base::GlobalState;

use crate::ui::icons::{Icon, IconName, IconSize};
use crate::ui::primitives::Tooltip;
use crate::ui::style::color;
use crate::ui::tokens::{
    color as token_color, FontSize, Radius, SemanticColor, Size as TokenSize, Spacing,
};
use crate::view_models::library::{playlist_accepts_drop, TrackDragVm};
use crate::view_models::playlist_curation::PlaylistRowDragVm;

/// The drag of tracks from a `TrackRow` or from a Tracks list row
/// (decision D2). The payload keeps its own data, so the drop adds each
/// track after the source row unmounts.
#[derive(Clone, Debug)]
pub(crate) struct TrackDragPayload {
    /// The Library track ids, in list order.
    pub(crate) track_ids: Vec<i64>,
    /// The text of the preview: a title, or a count such as "3 tracks".
    pub(crate) label: SharedString,
}

impl TrackDragPayload {
    /// The payload of the drag fact of a row.
    #[must_use]
    pub(crate) fn from_vm(drag: &TrackDragVm) -> Self {
        Self {
            track_ids: drag.track_ids.clone(),
            label: SharedString::from(drag.label.clone()),
        }
    }
}

/// The drag of one playlist entry by its drag handle (ADR 0044). The
/// playlist rows of the same playlist use it to reorder. The playlist rows
/// of the Playlists list use `track_id` to add a copy of the track
/// (decision D2).
#[derive(Clone, Debug)]
pub(crate) struct PlaylistTrackDragPayload {
    pub(crate) playlist_id: i64,
    pub(crate) from_position: i64,
    pub(crate) track_id: i64,
    pub(crate) title: SharedString,
}

/// The drag of one playlist row of My playlists, to move it in the curator
/// order (ADR 0116 Decision 5). Only a row in the Rows view starts it.
#[derive(Clone, Debug)]
pub(crate) struct PlaylistRowDragPayload {
    pub(crate) playlist_id: i64,
    /// The place of the dragged row in the shown list.
    pub(crate) from_index: usize,
    pub(crate) label: SharedString,
}

impl PlaylistRowDragPayload {
    /// The payload of the drag fact of a playlist row.
    #[must_use]
    pub(crate) fn from_vm(drag: &PlaylistRowDragVm) -> Self {
        Self {
            playlist_id: drag.playlist_id,
            from_index: drag.from_index,
            label: SharedString::from(drag.label.clone()),
        }
    }
}

/// The drag of one Show cue row, to move its entry (ADR 0106 Decision 2).
/// Only a row that `can_move` starts it.
#[derive(Clone, Debug)]
pub(crate) struct CueRowDragPayload {
    pub(crate) entry_id: i64,
    /// The place of the dragged row in the cue.
    pub(crate) from_index: usize,
    pub(crate) label: SharedString,
}

/// The kind of the active row drag. A drop target reads it when it renders,
/// so it can show the quiet mark from the start of the drag (musicindex
/// ADR 0080 R-LIST-3 item 4.1).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum RowDragKind {
    /// No row drag is active.
    #[default]
    None,
    /// A drag of tracks from a track row. It adds the tracks to a playlist.
    Tracks,
    /// A drag of one entry of the playlist `playlist_id`. It adds the track
    /// to another playlist, or it moves the entry in its own playlist.
    PlaylistEntry { playlist_id: i64 },
    /// A drag that only changes the order of a list (R-LIST-2): a row of My
    /// playlists or a cue row. It has no quiet mark (R-LIST-3 item 4.4).
    Reorder,
}

/// The kind of the last row drag that started. [`active_row_drag`] reads it
/// only while GPUI has an active drag.
#[derive(Default)]
struct ActiveRowDrag(RowDragKind);

impl gpui::Global for ActiveRowDrag {}

/// Records the kind of a row drag. Each drag source calls it when its drag
/// starts.
pub(crate) fn note_row_drag(kind: RowDragKind, cx: &mut App) {
    cx.set_global(ActiveRowDrag(kind));
}

/// The kind of the active row drag, or [`RowDragKind::None`] when no drag
/// is active.
#[must_use]
pub(crate) fn active_row_drag(cx: &App) -> RowDragKind {
    if !cx.has_active_drag() {
        return RowDragKind::None;
    }
    cx.try_global::<ActiveRowDrag>()
        .map_or(RowDragKind::None, |active| active.0)
}

/// True when the playlist `playlist_id` shows the quiet mark during `drag`
/// (musicindex ADR 0080 R-LIST-3 item 4.1). Only a drag that adds a row to
/// a different place gives the quiet mark, and only on a playlist that
/// takes the drop.
#[must_use]
pub(crate) fn playlist_shows_quiet_mark(drag: RowDragKind, playlist_id: i64) -> bool {
    match drag {
        RowDragKind::Tracks => true,
        RowDragKind::PlaylistEntry {
            playlist_id: source,
        } => playlist_accepts_drop(Some(source), playlist_id),
        RowDragKind::None | RowDragKind::Reorder => false,
    }
}

/// The quiet mark of a drop target (musicindex ADR 0080 R-LIST-3 item 4.1):
/// a 1 px dashed outline in `color`, the color of the strong mark (item
/// 4.3).
pub(crate) fn quiet_drop_mark<E: Styled>(el: E, color: impl Into<Hsla>) -> E {
    el.border_1().border_dashed().border_color(color)
}

/// The strong mark of the drop target under the pointer (musicindex ADR
/// 0080 R-LIST-3 item 4.2): a 2 px solid outline in `color`. It replaces the
/// quiet mark.
pub(crate) fn strong_drop_mark(el: StyleRefinement, color: impl Into<Hsla>) -> StyleRefinement {
    let mut el = el.border_2().border_color(color);
    el.border_style = Some(BorderStyle::Solid);
    el
}

/// The side of a row where a reorder drop puts the dragged row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum InsertionEdge {
    Before,
    After,
}

/// The insertion edge of a drop on the row at `to` of a row that was at
/// `from`. The dragged row takes the place of the target row, so a row that
/// moves down goes after it and a row that moves up goes before it. A drop
/// on the dragged row itself has no edge.
#[must_use]
pub(crate) fn insertion_edge<T: Ord + Copy>(from: T, to: T) -> Option<InsertionEdge> {
    match to.cmp(&from) {
        std::cmp::Ordering::Greater => Some(InsertionEdge::After),
        std::cmp::Ordering::Less => Some(InsertionEdge::Before),
        std::cmp::Ordering::Equal => None,
    }
}

/// The strong mark of a reorder drop (musicindex ADR 0080 R-LIST-3 item
/// 4.4): an insertion line of `width` at the `edge` of the target row.
pub(crate) fn insertion_line(
    el: StyleRefinement,
    edge: Option<InsertionEdge>,
    width: Pixels,
    color: impl Into<Hsla>,
) -> StyleRefinement {
    match edge {
        Some(InsertionEdge::Before) => el.border_t(width).border_color(color),
        Some(InsertionEdge::After) => el.border_b(width).border_color(color),
        None => el,
    }
}

/// One drop of a playlist row on another playlist row. The host moves the
/// playlist to `to_index`, the place of the row that took the drop.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PlaylistReorder {
    pub(crate) playlist_id: i64,
    pub(crate) to_index: usize,
}

/// The handler of a drop of a playlist row on a playlist row.
pub(crate) type PlaylistReorderHandler = Rc<dyn Fn(&PlaylistReorder, &mut Window, &mut App)>;

/// The one drag preview of a track (decision D9): the label in bold
/// `FontSize::Micro` text, with an accent border. The label is a title or
/// the count of a selection.
pub(crate) struct TrackDragPreview {
    title: SharedString,
    offset: Point<Pixels>,
}

impl TrackDragPreview {
    /// The preview entity that GPUI draws at the pointer during the drag.
    ///
    /// Musicindex ADR 0080 R-LIST-3 item 3: the drag shows the closed hand.
    /// GPUI starts the drag with the cursor of its source, the open hand, so
    /// a deferred call sets the closed hand when the drag is active. A GPUI
    /// drag in the window is not a native drag of the platform, so item 6
    /// does not apply.
    pub(crate) fn build(
        title: &SharedString,
        offset: Point<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> Entity<Self> {
        window.defer(cx, |window, cx| {
            cx.set_active_drag_cursor_style(CursorStyle::ClosedHand, window);
        });
        let title = title.clone();
        cx.new(|_| Self { title, offset })
    }
}

impl Render for TrackDragPreview {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = div()
            .rounded(Radius::MD.scaled(cx))
            .border_1()
            .border_color(color::accent())
            .bg(color::bg_floating())
            .px(Spacing::MD.scaled(cx))
            .py(Spacing::SM.scaled(cx))
            .text_size(FontSize::Micro.scaled(cx))
            .font_weight(FontWeight::BOLD)
            .text_color(color::text_primary())
            .child(self.title.clone());
        #[cfg(test)]
        let label = label.debug_selector(|| "track-drag-preview-label".to_owned());
        div()
            .pl(self.offset.x + Spacing::SM.scaled(cx))
            .pt(self.offset.y + Spacing::SM.scaled(cx))
            .child(label)
    }
}

/// The drag handle at the left side of a row that the user drags to change
/// the order of a list (musicindex ADR 0080 R-LIST-2). The caller attaches
/// the drag to the handle. The handle has the minimum target size and shows
/// the open hand (R-LIST-3 item 2). It takes the left mouse-down, so the
/// window root starts no text selection (ADR 0044).
pub(crate) fn drag_handle(
    id: impl Into<SharedString>,
    a11y_label: impl Into<SharedString>,
    cx: &App,
) -> Stateful<Div> {
    let label: SharedString = a11y_label.into();
    div()
        .id(id.into())
        .flex_shrink_0()
        .min_w(TokenSize::MinHitTarget.scaled(cx))
        .min_h(TokenSize::MinHitTarget.scaled(cx))
        .flex()
        .items_center()
        .justify_center()
        .rounded(Radius::SM.scaled(cx))
        .text_color(color::text_muted())
        .cursor_grab()
        .hover(|el| el.bg(color::bg_group()))
        .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
        .on_mouse_down(MouseButton::Left, |_, _, cx| {
            cx.stop_propagation();
        })
        .child(
            Icon::new(IconName::DragHandle)
                .size(IconSize::Action)
                .color(color::text_muted()),
        )
}

/// Attaches the drag of one track to `el`, the clickable element of a row
/// (decision D12). The full row starts the drag and shows the open hand
/// (musicindex ADR 0080 R-LIST-2 item 4 and R-LIST-3 item 2).
///
/// - The drag starts only after the pointer moves. GPUI then clears the
///   pending click of `el`, so a drag never opens the row page.
/// - The left mouse-down of `el` suppresses the text selection of the
///   window root, so the drag selects no text. The controls in `el` get
///   the mouse-down before `el`.
/// - The mouse-down continues to the ancestors of `el`. Thus a click on
///   the row gives the focus to its list column or detail column, also in
///   selection mode (ADR 0084 task 031, review correction C of
///   2026-10-21). Do not stop the propagation and do not prevent the
///   default here: GPUI then does not move the focus.
pub(crate) fn attach_track_drag(el: Stateful<Div>, payload: TrackDragPayload) -> Stateful<Div> {
    el.cursor_grab()
        .on_mouse_down(MouseButton::Left, |_, _, cx| {
            if cx.has_global::<GlobalState>() {
                GlobalState::suppress_text_selection(cx);
            }
        })
        .on_drag(
            payload,
            |payload: &TrackDragPayload,
             offset: Point<Pixels>,
             window: &mut Window,
             cx: &mut App| {
                note_row_drag(RowDragKind::Tracks, cx);
                TrackDragPreview::build(&payload.label, offset, window, cx)
            },
        )
}

/// Attaches the drag of a row of My playlists to `handle`, the
/// [`drag_handle`] of the row (musicindex ADR 0080 R-LIST-2).
pub(crate) fn attach_playlist_row_drag(
    handle: Stateful<Div>,
    payload: PlaylistRowDragPayload,
) -> Stateful<Div> {
    handle.on_drag(
        payload,
        |payload: &PlaylistRowDragPayload,
         offset: Point<Pixels>,
         window: &mut Window,
         cx: &mut App| {
            note_row_drag(RowDragKind::Reorder, cx);
            TrackDragPreview::build(&payload.label, offset, window, cx)
        },
    )
}

/// Attaches the drag of a Show cue row to `handle`, the [`drag_handle`] of
/// the row (musicindex ADR 0080 R-LIST-2).
pub(crate) fn attach_cue_row_drag(
    handle: Stateful<Div>,
    payload: CueRowDragPayload,
) -> Stateful<Div> {
    handle.on_drag(
        payload,
        |payload: &CueRowDragPayload, offset: Point<Pixels>, window: &mut Window, cx: &mut App| {
            note_row_drag(RowDragKind::Reorder, cx);
            TrackDragPreview::build(&payload.label, offset, window, cx)
        },
    )
}

/// One drop of tracks on a playlist row (ADR 0083 task 008, ADR 0084
/// task 031). The host adds each track of `track_ids`, in this order,
/// through one append.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PlaylistDrop {
    pub(crate) track_ids: Vec<i64>,
    pub(crate) playlist_id: i64,
}

/// The handler of a drop on a playlist row.
pub(crate) type PlaylistDropHandler = Rc<dyn Fn(&PlaylistDrop, &mut Window, &mut App)>;

/// The shared handler of the drop targets of one list.
pub(crate) fn playlist_drop_handler(
    handler: impl Fn(&PlaylistDrop, &mut Window, &mut App) + 'static,
) -> PlaylistDropHandler {
    Rc::new(handler)
}

/// Makes `row` the drop target of a dragged track for the playlist
/// `playlist_id` (ADR 0101 Decision 6, task 008).
///
/// - The row accepts a track from a track row, and an entry of another
///   playlist (decision D7). It does not accept an entry of its own
///   playlist.
/// - Musicindex ADR 0080 R-LIST-3 item 4: from the start of a drag that it
///   takes, an accepting row shows the quiet mark, a 1 px dashed accent
///   outline. The row under the pointer shows the strong mark, a 2 px solid
///   accent outline, in its place. The marks are on a layer over the row,
///   so the row does not move.
/// - A drop gives one [`PlaylistDrop`] to `on_drop`, with each dragged
///   track.
/// - The row also takes the drop of another playlist row of My playlists
///   when `reorder` is `Some` (ADR 0089 amendment of 2026-11-08). `reorder`
///   holds the place of this row in the shown list and the handler. A row
///   does not take its own drag. This drag changes the order of the list,
///   so it has no quiet mark. Its strong mark is an insertion line at the
///   side where the dragged row goes (R-LIST-3 item 4.4).
pub(crate) fn playlist_drop_target(
    row: AnyElement,
    playlist_id: i64,
    on_drop: &PlaylistDropHandler,
    reorder: Option<(usize, &PlaylistReorderHandler)>,
    cx: &App,
) -> AnyElement {
    let accent = token_color(cx, SemanticColor::Accent);
    let line = Spacing::XS.scaled(cx);
    let quiet = playlist_shows_quiet_mark(active_row_drag(cx), playlist_id);
    let on_track_drop = Rc::clone(on_drop);
    let on_drop = Rc::clone(on_drop);
    let reorder_index = reorder.map(|(to_index, _)| to_index);
    let accepts_reorder = reorder.is_some();
    let on_reorder = reorder.map(|(to_index, handler)| (to_index, Rc::clone(handler)));
    let target = div()
        .absolute()
        .inset_0()
        .rounded(Radius::SM.scaled(cx))
        .when(quiet, |el| quiet_drop_mark(el, accent))
        .can_drop(move |drag, _window, _cx| {
            drag.downcast_ref::<TrackDragPayload>().is_some()
                || drag
                    .downcast_ref::<PlaylistTrackDragPayload>()
                    .is_some_and(|entry| {
                        playlist_accepts_drop(Some(entry.playlist_id), playlist_id)
                    })
                || (accepts_reorder
                    && drag
                        .downcast_ref::<PlaylistRowDragPayload>()
                        .is_some_and(|entry| entry.playlist_id != playlist_id))
        })
        .drag_over::<PlaylistRowDragPayload>(move |el, payload, _, _| match reorder_index {
            Some(to_index) => insertion_line(
                el,
                insertion_edge(payload.from_index, to_index),
                line,
                accent,
            ),
            None => el,
        })
        .drag_over::<TrackDragPayload>(move |el, _, _, _| strong_drop_mark(el, accent))
        .drag_over::<PlaylistTrackDragPayload>(move |el, _, _, _| strong_drop_mark(el, accent))
        .on_drop(
            move |payload: &TrackDragPayload, window: &mut Window, cx: &mut App| {
                let drop = PlaylistDrop {
                    track_ids: payload.track_ids.clone(),
                    playlist_id,
                };
                on_track_drop(&drop, window, cx);
            },
        )
        .on_drop(
            move |payload: &PlaylistTrackDragPayload, window: &mut Window, cx: &mut App| {
                let drop = PlaylistDrop {
                    track_ids: vec![payload.track_id],
                    playlist_id,
                };
                on_drop(&drop, window, cx);
            },
        )
        .on_drop(
            move |payload: &PlaylistRowDragPayload, window: &mut Window, cx: &mut App| {
                if let Some((to_index, handler)) = &on_reorder {
                    let reorder = PlaylistReorder {
                        playlist_id: payload.playlist_id,
                        to_index: *to_index,
                    };
                    handler(&reorder, window, cx);
                }
            },
        );
    div()
        .relative()
        .flex_shrink_0()
        .child(row)
        .child(target)
        .into_any_element()
}

#[cfg(test)]
mod track_drag_tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::{
        div, prelude::*, AppContext, Modifiers, MouseButton, Pixels, Point, TestAppContext,
        VisualTestContext,
    };

    use super::{playlist_drop_target, PlaylistDrop, PlaylistDropHandler, TrackDragPreview};
    use crate::ui::composites::{ListRow, SelectableText, TrackRow};
    use crate::view_models::library::TrackDragVm;
    use crate::view_models::list_selection::RowSelectionVm;
    use crate::view_models::playlist_curation::PlaylistRowDragVm;
    use crate::view_models::track_detail::TrackRowVm;

    #[gpui::test]
    fn adr_0124_task_003_preview_label_keeps_its_distance_from_the_pointer(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_component::init);
        let (view, cx) = cx.add_window_view(|_, _| TrackDragPreview {
            title: "Track".into(),
            offset: gpui::point(gpui::px(20.), gpui::px(10.)),
        });
        let mut distances = Vec::new();
        for x in [20., 190.] {
            view.update(cx, |preview, cx| {
                preview.offset.x = gpui::px(x);
                cx.notify();
            });
            cx.update(|window, cx| {
                let _ = window.draw(cx);
            });
            let label = cx.debug_bounds("track-drag-preview-label").unwrap();
            distances.push(label.left() - gpui::px(x));
        }
        assert_eq!(distances[0], distances[1]);
        assert!(distances[0] > gpui::px(0.));
    }

    /// The recorded results of one test window.
    #[derive(Default)]
    struct Record {
        drops: Vec<PlaylistDrop>,
        clicks: usize,
    }

    struct DropTest {
        record: Rc<RefCell<Record>>,
        /// The focus of the column that holds the source row.
        column_focus: gpui::FocusHandle,
        drag: Option<TrackDragVm>,
        /// The selection facts of the source row. A checkbox shows in
        /// `Selecting`.
        selection: RowSelectionVm,
        show_source: bool,
    }

    fn row_vm() -> TrackRowVm {
        TrackRowVm {
            element_key: "track:42".to_owned(),
            number: Some("1".to_owned()),
            title: "Face Pale".to_owned(),
            subtitle: None,
            duration: Some("3:00".to_owned()),
            date_text: None,
            a11y_label: "Face Pale".to_owned(),
        }
    }

    impl gpui::Render for DropTest {
        fn render(
            &mut self,
            _window: &mut gpui::Window,
            cx: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            let drops = Rc::clone(&self.record);
            let on_drop: PlaylistDropHandler = Rc::new(move |drop, _, _| {
                drops.borrow_mut().drops.push(drop.clone());
            });
            let clicks = Rc::clone(&self.record);
            let source = self.show_source.then(|| {
                TrackRow::from_vm("drag-source", &row_vm())
                    .selection(self.selection.clone())
                    .drag(self.drag.clone())
                    .on_click(move |_, _, _| clicks.borrow_mut().clicks += 1)
            });
            div()
                .size_full()
                .flex()
                .flex_col()
                .child(SelectableText::new(
                    "drop-text-before",
                    "Text before the track row",
                ))
                .child(
                    div()
                        .w(gpui::px(400.))
                        .track_focus(&self.column_focus)
                        .children(source),
                )
                .child(div().debug_selector(|| "drop-target-7".to_owned()).child(
                    playlist_drop_target(
                        ListRow::new("playlist-7").child("Mix").into_any_element(),
                        7,
                        &on_drop,
                        None,
                        cx,
                    ),
                ))
                .child(
                    div()
                        .debug_selector(|| "drop-text".to_owned())
                        .child(SelectableText::new(
                            "drop-text",
                            "Text after the playlist rows",
                        )),
                )
        }
    }

    struct DropRoot(gpui::Entity<gpui_component::Root>);

    impl gpui::Render for DropRoot {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            div().size_full().child(self.0.clone())
        }
    }

    fn open(
        cx: &mut TestAppContext,
        drag: Option<TrackDragVm>,
    ) -> (
        Rc<RefCell<Record>>,
        gpui::Entity<DropTest>,
        &mut VisualTestContext,
    ) {
        open_with(cx, drag, RowSelectionVm::none())
    }

    fn open_with(
        cx: &mut TestAppContext,
        drag: Option<TrackDragVm>,
        selection: RowSelectionVm,
    ) -> (
        Rc<RefCell<Record>>,
        gpui::Entity<DropTest>,
        &mut VisualTestContext,
    ) {
        cx.update(gpui_component::init);
        let record = Rc::new(RefCell::new(Record::default()));
        let state_record = Rc::clone(&record);
        let state = Rc::new(RefCell::new(None));
        let state_out = Rc::clone(&state);
        let (_root, cx) = cx.add_window_view(move |window, cx| {
            let view = cx.new(|cx| DropTest {
                record: state_record,
                column_focus: cx.focus_handle(),
                drag,
                selection,
                show_source: true,
            });
            *state_out.borrow_mut() = Some(view.clone());
            DropRoot(cx.new(|cx| gpui_component::Root::new(view, window, cx)))
        });
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        let view = state.borrow_mut().take().expect("the test view");
        (record, view, cx)
    }

    fn drag_fact() -> TrackDragVm {
        TrackDragVm::one(42, "Face Pale")
    }

    /// A point on the title of the source row, in its clickable body.
    fn source_point(cx: &mut VisualTestContext) -> Point<Pixels> {
        let row = cx.debug_bounds("track-row").expect("the source row");
        row.origin + gpui::point(gpui::px(120.), row.size.height / 2.)
    }

    fn target_point(cx: &mut VisualTestContext) -> Point<Pixels> {
        cx.debug_bounds("drop-target-7")
            .expect("the playlist row")
            .center()
    }

    /// R83-8-03 (ADR 0101 Decision 6, task 008): a drag from a `TrackRow`
    /// onto a playlist row calls the drop handler one time, with the track
    /// id and the playlist id. The drag does not open the row page.
    #[gpui::test]
    fn adr_0083_track_drag_r83_8_03_track_row_drops_on_a_playlist_row(cx: &mut TestAppContext) {
        let (record, _view, cx) = open(cx, Some(drag_fact()));
        let source = source_point(cx);
        let target = target_point(cx);
        cx.simulate_mouse_down(source, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(target, MouseButton::Left, Modifiers::default());
        cx.update(|_, cx| assert!(cx.has_active_drag()));
        // Musicindex ADR 0080 R-LIST-3 item 3: the drag shows the closed hand.
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        cx.update(|_, cx| {
            assert_eq!(
                cx.active_drag_cursor_style(),
                Some(gpui::CursorStyle::ClosedHand),
                "musicindex ADR 0080 R-LIST-3 item 3: the drag must show the closed hand"
            );
            assert_eq!(
                super::active_row_drag(cx),
                super::RowDragKind::Tracks,
                "musicindex ADR 0080 R-LIST-3 item 4.1: a target must know the drag kind \
                 from the start of the drag, to show the quiet mark"
            );
        });
        cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::default());
        cx.update(|_, cx| {
            assert!(!cx.has_active_drag());
            assert_eq!(
                super::active_row_drag(cx),
                super::RowDragKind::None,
                "musicindex ADR 0080 R-LIST-3 item 4.1: the quiet mark ends with the drag"
            );
        });
        assert_eq!(
            record.borrow().drops,
            vec![PlaylistDrop {
                track_ids: vec![42],
                playlist_id: 7,
            }]
        );
        assert_eq!(record.borrow().clicks, 0, "a drag opens no page");
    }

    /// A row of My playlists with a drag (musicindex ADR 0080 R-LIST-2).
    struct HandleTest;

    impl gpui::Render for HandleTest {
        fn render(
            &mut self,
            _window: &mut gpui::Window,
            _cx: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            div().size_full().child(
                div()
                    .w(gpui::px(400.))
                    .debug_selector(|| "reorder-row".to_owned())
                    .child(
                        ListRow::new("playlist-9")
                            .playlist_drag(Some(PlaylistRowDragVm::new(9, 0, "Mix")))
                            .on_click(|_, _, _| {})
                            .child("Mix"),
                    ),
            )
        }
    }

    /// Musicindex ADR 0080 R-LIST-2 items 1 and 2: a row of My playlists
    /// moves only from the drag handle at its left side. A drag from the
    /// body of the row starts no drag.
    #[gpui::test]
    fn musicindex_adr_0080_r_list_2_playlist_row_drags_only_from_its_handle(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui_component::init);
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|_| HandleTest);
            DropRoot(cx.new(|cx| gpui_component::Root::new(view, window, cx)))
        });
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        let row = cx.debug_bounds("reorder-row").expect("the playlist row");
        let middle = row.size.height / 2.;
        let body = row.origin + gpui::point(gpui::px(200.), middle);
        let handle = row.origin + gpui::point(gpui::px(16.), middle);
        let away = gpui::point(gpui::px(60.), gpui::px(0.));

        cx.simulate_mouse_down(body, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(body + away, MouseButton::Left, Modifiers::default());
        cx.update(|_, cx| {
            assert!(
                !cx.has_active_drag(),
                "musicindex ADR 0080 R-LIST-2 item 2: the drag starts only from the handle"
            );
        });
        cx.simulate_mouse_up(body + away, MouseButton::Left, Modifiers::default());

        cx.simulate_mouse_down(handle, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(handle + away, MouseButton::Left, Modifiers::default());
        cx.update(|_, cx| {
            assert!(cx.has_active_drag(), "the handle starts the drag");
            assert_eq!(
                super::active_row_drag(cx),
                super::RowDragKind::Reorder,
                "musicindex ADR 0080 R-LIST-3 item 4.4: a reorder drag gives no quiet mark"
            );
        });
        cx.simulate_mouse_up(handle + away, MouseButton::Left, Modifiers::default());
    }

    /// Musicindex ADR 0080 R-LIST-3 item 4.1: a drag of tracks gives the
    /// quiet mark to each playlist. A drag of a playlist entry gives it to
    /// each other playlist. A reorder drag gives it to no playlist (item
    /// 4.4).
    #[test]
    fn musicindex_adr_0080_r_list_3_quiet_mark_shows_on_each_accepting_playlist() {
        use super::{playlist_shows_quiet_mark, RowDragKind};
        assert!(playlist_shows_quiet_mark(RowDragKind::Tracks, 7));
        assert!(playlist_shows_quiet_mark(
            RowDragKind::PlaylistEntry { playlist_id: 3 },
            7
        ));
        assert!(
            !playlist_shows_quiet_mark(RowDragKind::PlaylistEntry { playlist_id: 7 }, 7),
            "a playlist does not take an entry of its own"
        );
        assert!(!playlist_shows_quiet_mark(RowDragKind::Reorder, 7));
        assert!(!playlist_shows_quiet_mark(RowDragKind::None, 7));
    }

    /// Musicindex ADR 0080 R-LIST-3 item 4.4: the insertion line is at the
    /// side where the dragged row goes.
    #[test]
    fn musicindex_adr_0080_r_list_3_insertion_edge_follows_the_move_direction() {
        use super::{insertion_edge, InsertionEdge};
        assert_eq!(insertion_edge(1_usize, 3), Some(InsertionEdge::After));
        assert_eq!(insertion_edge(3_usize, 1), Some(InsertionEdge::Before));
        assert_eq!(insertion_edge(2_usize, 2), None);
    }

    /// R83-8-03, decision D1: the drag continues after its source row
    /// unmounts, as when the spring-load clears the detail column or
    /// replaces the Tracks list. The drop still reaches the playlist row.
    #[gpui::test]
    fn adr_0083_track_drag_r83_8_03_drag_continues_after_the_source_unmounts(
        cx: &mut TestAppContext,
    ) {
        let (record, view, cx) = open(cx, Some(drag_fact()));
        let source = source_point(cx);
        cx.simulate_mouse_down(source, MouseButton::Left, Modifiers::default());
        let moved = source + gpui::point(gpui::px(40.), gpui::px(0.));
        cx.simulate_mouse_move(moved, MouseButton::Left, Modifiers::default());
        cx.update(|_, cx| assert!(cx.has_active_drag()));
        view.update(cx, |this, cx| {
            this.show_source = false;
            cx.notify();
        });
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        assert!(cx.debug_bounds("track-row").is_none(), "the source is gone");
        let target = target_point(cx);
        cx.simulate_mouse_move(target, MouseButton::Left, Modifiers::default());
        cx.update(|_, cx| assert!(cx.has_active_drag(), "the drag continues"));
        cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::default());
        assert_eq!(
            record.borrow().drops,
            vec![PlaylistDrop {
                track_ids: vec![42],
                playlist_id: 7,
            }]
        );
    }

    /// R83-8-05 (decision D12): a drag from a `TrackRow` does not start a
    /// text selection. A click with no move still opens the page.
    #[gpui::test]
    fn adr_0083_track_drag_r83_8_05_drag_starts_no_text_selection(cx: &mut TestAppContext) {
        let (record, _view, cx) = open(cx, Some(drag_fact()));
        let source = source_point(cx);
        let target = target_point(cx);
        cx.simulate_mouse_down(source, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(target, MouseButton::Left, Modifiers::default());
        let text = cx.debug_bounds("drop-text").expect("the text").center();
        cx.simulate_mouse_move(text, MouseButton::Left, Modifiers::default());
        cx.update(|window, cx| {
            assert!(
                !gpui_base::TextSelection::has_selection(window, cx),
                "a track drag must not select text"
            );
        });
        cx.simulate_mouse_up(text, MouseButton::Left, Modifiers::default());
        cx.update(|window, cx| {
            assert!(!gpui_base::TextSelection::has_selection(window, cx));
        });
        // ADR 0044: after a drop, a plain move must not extend a selection.
        cx.simulate_mouse_down(source, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(target, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(text, None, Modifiers::default());
        cx.update(|window, cx| {
            assert!(
                !gpui_base::TextSelection::has_selection(window, cx),
                "a track drag left the root selecting text after the drop"
            );
        });
        record.borrow_mut().drops.clear();

        cx.simulate_mouse_down(source, MouseButton::Left, Modifiers::default());
        cx.update(|_, cx| assert!(!cx.has_active_drag()));
        cx.simulate_mouse_up(source, MouseButton::Left, Modifiers::default());
        assert_eq!(record.borrow().clicks, 1, "a click with no move opens");
        assert!(record.borrow().drops.is_empty());
    }

    /// R83-8-06 (decisions D3 and D5): a `TrackRow` with no drag fact
    /// starts no drag.
    #[gpui::test]
    fn adr_0083_track_drag_r83_8_06_row_with_no_drag_fact_starts_no_drag(cx: &mut TestAppContext) {
        let (record, _view, cx) = open(cx, None);
        let source = source_point(cx);
        let target = target_point(cx);
        cx.simulate_mouse_down(source, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(target, MouseButton::Left, Modifiers::default());
        cx.update(|_, cx| assert!(!cx.has_active_drag()));
        cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::default());
        assert!(record.borrow().drops.is_empty());
        assert_eq!(record.borrow().clicks, 0);
    }

    /// R31-10 (ADR 0101 Decision 6, amended 2026-10-21): a drag from a
    /// checked `TrackRow` in `Selecting` onto a playlist row calls the
    /// drop handler one time, with each checked track id in list order.
    #[gpui::test]
    fn adr_0083_selection_drag_r31_10_checked_row_drops_the_selection(cx: &mut TestAppContext) {
        let drag = TrackDragVm::selection(true, &[42, 7, 19]);
        let checked = RowSelectionVm::for_row("Face Pale", true, false, true);
        let (record, _view, cx) = open_with(cx, drag, checked);
        let source = source_point(cx);
        let target = target_point(cx);
        cx.simulate_mouse_down(source, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(target, MouseButton::Left, Modifiers::default());
        cx.update(|_, cx| assert!(cx.has_active_drag()));
        cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::default());
        assert_eq!(
            record.borrow().drops,
            vec![PlaylistDrop {
                track_ids: vec![42, 7, 19],
                playlist_id: 7,
            }]
        );
        assert_eq!(record.borrow().clicks, 0, "a drag changes no selection");
    }

    /// Review correction C of 2026-10-21 (ADR 0084 task 031): a click on
    /// a checked `TrackRow` in `Selecting` gives the focus to its column.
    /// The drag of the same row still starts and selects no text.
    #[gpui::test]
    fn adr_0083_selection_drag_click_on_a_checked_row_focuses_its_column(cx: &mut TestAppContext) {
        let drag = TrackDragVm::selection(true, &[42, 7]);
        let checked = RowSelectionVm::for_row("Face Pale", true, false, true);
        let (record, view, cx) = open_with(cx, drag, checked);
        let focus = cx.update(|_, cx| view.read(cx).column_focus.clone());
        let source = source_point(cx);
        cx.update(|window, _| assert!(!focus.is_focused(window)));
        cx.simulate_mouse_down(source, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(source, MouseButton::Left, Modifiers::default());
        cx.update(|window, _| {
            assert!(
                focus.is_focused(window),
                "a click on a checked row must focus its column"
            );
        });
        assert_eq!(record.borrow().clicks, 1);

        let target = target_point(cx);
        cx.simulate_mouse_down(source, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(target, MouseButton::Left, Modifiers::default());
        cx.update(|window, cx| {
            assert!(cx.has_active_drag(), "the drag still starts");
            assert!(
                !gpui_base::TextSelection::has_selection(window, cx),
                "the drag must not select text"
            );
        });
        cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::default());
        assert_eq!(
            record.borrow().drops,
            vec![PlaylistDrop {
                track_ids: vec![42, 7],
                playlist_id: 7,
            }]
        );
    }

    /// R31-11 (ADR 0101 Decision 6, amended 2026-10-21): a `TrackRow` that
    /// is not checked in `Selecting` starts no drag. Its drag fact is
    /// `None`.
    #[gpui::test]
    fn adr_0083_selection_drag_r31_11_unchecked_row_starts_no_drag(cx: &mut TestAppContext) {
        let drag = TrackDragVm::selection(false, &[42, 7]);
        assert_eq!(drag, None);
        let unchecked = RowSelectionVm::for_row("Face Pale", false, false, true);
        let (record, _view, cx) = open_with(cx, drag, unchecked);
        let source = source_point(cx);
        let target = target_point(cx);
        cx.simulate_mouse_down(source, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(target, MouseButton::Left, Modifiers::default());
        cx.update(|_, cx| assert!(!cx.has_active_drag()));
        cx.simulate_mouse_up(target, MouseButton::Left, Modifiers::default());
        assert!(record.borrow().drops.is_empty());
    }
}
