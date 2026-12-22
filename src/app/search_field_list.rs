//! The field list view of the toolbar search field (ADR 0087 Decision 3).
//!
//! `SearchFieldListView` reads the text and the selection of the search
//! field, keeps the open state of the list, and composes the shared
//! composite. The keyboard focus stays in the search field. The field
//! wrapper captures the list keys before the input gets them, and stops a
//! key only when the list used it.
//!
//! The view is its own entity. The input notifies on each caret blink, so
//! the view compares the text and the selection, and draws again only on a
//! change.
//!
//! The view keeps one Music Index name request (ADR 0126 Decision 23). After each
//! change, a new key arms the pause of `Motion::SearchPause` with a new run
//! generation. When the pause ends, the view emits [`FieldValueRequest`].
//! `TopApp` sends the request through `present_command`, so no code here
//! calls `cx.spawn` (ADR 0040). An answer of an older generation or of
//! another key changes nothing.

#![warn(clippy::pedantic)]

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use gpui::Div;
use gpui::{
    prelude::*, App, Bounds, Context, Empty, Entity, EventEmitter, MouseButton, Pixels, Point,
    ScrollHandle, SharedString, Stateful, Subscription, WeakEntity, Window,
};
use gpui_component::input::{
    Enter, Escape, IndentInline, InputEvent, InputState, MoveDown, MoveUp,
};

use crate::application::queries::name_lists::FetchFieldNameValues;
use crate::application::CommandContext;
use crate::library::LibraryApp;
use crate::presentation::delayed_presenter::present_after;
use crate::presentation::present_command;
use crate::ui::composites::search_field_list::SearchFieldList;
use crate::ui::tokens::Motion;
use crate::view_models::live_run::{LiveRunGate, RunGeneration};
use crate::view_models::search_field_list::{
    FieldExampleKind, FieldListEdit, FieldListEvent, FieldListKey, FieldListKeyOutcome,
    FieldListOpening, FieldListState, FieldListVm,
};
use crate::view_models::search_field_values::{
    field_value_request_key, FieldValueRequestKey, FieldValueRows, IndexFieldValues,
    IndexValueField,
};

use super::TopApp;

/// The view emits this Music Index request when the pause ends.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct FieldValueRequest {
    /// The field and sort key of the typed value.
    pub(crate) key: FieldValueRequestKey,
    /// The run generation of the request.
    pub(crate) generation: RunGeneration,
}

/// The field list under the toolbar search field.
pub(crate) struct SearchFieldListView {
    input: Entity<InputState>,
    /// The Library. The view reads its field values at each draw.
    library: Entity<LibraryApp>,
    state: FieldListState,
    /// The state of the `MusicIndex` name request.
    index_values: IndexFieldValues,
    /// The pause and the run generation of the name request.
    gate: LiveRunGate,
    scroll: ScrollHandle,
    /// The drawn area of the list. The list draws over the other content,
    /// outside the field wrapper, so a click test of the wrapper cannot see it.
    list_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The bottom edge of the field, for the height of the list.
    field_bottom: Rc<Cell<Option<Pixels>>>,
    last_text: SharedString,
    last_selection: Range<usize>,
    /// The text at the last Enter that ran the search, until the next
    /// input event.
    submitted_text: Option<SharedString>,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<FieldValueRequest> for SearchFieldListView {}

impl SearchFieldListView {
    /// Makes the view for the search field `input`. `library` gives the
    /// Library values of the fields.
    pub(crate) fn new(
        input: Entity<InputState>,
        library: Entity<LibraryApp>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let events = cx.subscribe_in(&input, window, |this, input, event: &InputEvent, _, cx| {
            let submitted_text = this.submitted_text.take();
            let event = match event {
                InputEvent::Focus => FieldListEvent::Focus,
                InputEvent::Blur => FieldListEvent::Blur,
                InputEvent::Change => {
                    // After Enter runs the search, the input can send a
                    // `Change` with the same text. That is not typing, so
                    // the list stays closed.
                    if submitted_text.is_some_and(|text| text == input.read(cx).value()) {
                        return;
                    }
                    FieldListEvent::Change
                }
                InputEvent::PressEnter { .. } => {
                    this.submitted_text = Some(input.read(cx).value());
                    FieldListEvent::Submit
                }
            };
            this.state.apply(event);
            this.refresh_index_request(cx);
            cx.notify();
        });
        let observer = cx.observe(&input, |this, input, cx| {
            let (text, selection) = read_input(&input, cx);
            if text != this.last_text || selection != this.last_selection {
                this.last_text = text;
                this.last_selection = selection;
                this.state.apply(FieldListEvent::CursorMoved);
                this.refresh_index_request(cx);
                cx.notify();
            }
        });
        // The Library gives the current node capability and the local rows.
        let library_observer = cx.observe(&library, |this, _, cx| {
            this.refresh_index_request(cx);
            cx.notify();
        });
        let (last_text, last_selection) = read_input(&input, cx);
        Self {
            input,
            library,
            state: FieldListState {
                // The first visit of each run seeds the examples from the
                // clock, so a run does not start with the same example.
                visit: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |elapsed| u64::try_from(elapsed.as_nanos()).unwrap_or(0)),
                ..FieldListState::default()
            },
            index_values: IndexFieldValues::NotRequested,
            gate: LiveRunGate::default(),
            scroll: ScrollHandle::new(),
            list_bounds: Rc::new(Cell::new(None)),
            field_bottom: Rc::new(Cell::new(None)),
            last_text,
            last_selection,
            submitted_text: None,
            _subscriptions: [events, observer, library_observer],
        }
    }

    /// Updates the `MusicIndex` name request for the text and the cursor
    /// (packet 005 "The request").
    ///
    /// With no key, no request applies, and a new generation drops the
    /// answer of a running request. The same key changes nothing. A new
    /// key starts a new generation and the pause. When the pause ends with
    /// the same generation, the view emits [`FieldValueRequest`].
    fn refresh_index_request(&mut self, cx: &mut Context<Self>) {
        let (text, selection) = read_input(&self.input, cx);
        match field_value_request_key(&text, selection.start, true) {
            Some(key)
                if key.field == IndexValueField::Host
                    && !self.library.read(cx).index_lists_hosts() =>
            {
                self.index_values = IndexFieldValues::NotRequested;
                self.gate.next_run();
                self.library.update(cx, LibraryApp::request_index_sorts);
            }
            None => {
                self.index_values = IndexFieldValues::NotRequested;
                self.gate.next_run();
            }
            Some(key) if self.index_values.key() == Some(&key) => {}
            Some(key) => {
                let generation = self.gate.next_run();
                self.index_values = IndexFieldValues::Loading { key: key.clone() };
                let ticket = self.gate.text_changed();
                present_after(Motion::SearchPause.duration(), cx, move |this, cx| {
                    if this.gate.pause_ended(ticket) && this.gate.is_current(generation) {
                        cx.emit(FieldValueRequest { key, generation });
                    }
                });
            }
        }
    }

    /// Puts the answer rows of the request for `key` into the list. An
    /// answer of an older generation or of another key changes nothing.
    pub(crate) fn apply_index_names(
        &mut self,
        generation: RunGeneration,
        key: &FieldValueRequestKey,
        names: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        if self.answer_is_current(generation, key) {
            self.index_values = IndexFieldValues::loaded(key.clone(), names);
            cx.notify();
        }
    }

    /// Shows the error row for the failed request for `key`. A failure of
    /// an older generation or of another key changes nothing. The error
    /// text does not go into the list, because it can hold endpoint
    /// details.
    pub(crate) fn apply_index_failure(
        &mut self,
        generation: RunGeneration,
        key: &FieldValueRequestKey,
        cx: &mut Context<Self>,
    ) {
        if self.answer_is_current(generation, key) {
            self.index_values = IndexFieldValues::Failed { key: key.clone() };
            cx.notify();
        }
    }

    /// `true` when `generation` is current and `key` is the key of the
    /// request state (packet 005 decision D10).
    fn answer_is_current(&self, generation: RunGeneration, key: &FieldValueRequestKey) -> bool {
        self.gate.is_current(generation) && self.index_values.key() == Some(key)
    }

    /// Acts on one list key. Returns `true` when the list used the key.
    pub(crate) fn handle_key(
        &mut self,
        key: FieldListKey,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(vm) = self.view_model(cx) else {
            return false;
        };
        match vm.key(key) {
            FieldListKeyOutcome::Select(index) => {
                self.state.select(Some(index));
                self.scroll.scroll_to_item(index);
                cx.notify();
                true
            }
            FieldListKeyOutcome::Apply(edit) => {
                self.apply_edit(&edit, window, cx);
                true
            }
            FieldListKeyOutcome::Close => {
                self.state.apply(FieldListEvent::Escape);
                cx.notify();
                true
            }
            FieldListKeyOutcome::Pass => false,
        }
    }

    /// Puts the edit of the row `index` into the text. An unavailable row
    /// does nothing.
    pub(crate) fn click_row(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vm) = self.view_model(cx) else {
            return;
        };
        let Some(row) = vm.rows.get(index) else {
            return;
        };
        if row.availability.is_available() {
            self.apply_edit(&row.edit, window, cx);
        }
    }

    /// Puts the example `example` of the row `index` into the text and
    /// selects its range. A placeholder runs no search: the person types the
    /// value (musicindex ADR 0058 R-QUERY-11 item 3). An unavailable row does
    /// nothing.
    pub(crate) fn click_example(
        &mut self,
        index: usize,
        example: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(vm) = self.view_model(cx) else {
            return;
        };
        let Some(row) = vm.rows.get(index) else {
            return;
        };
        let Some(click) = row.examples.get(example).and_then(|e| e.click.as_ref()) else {
            return;
        };
        if !row.availability.is_available() {
            return;
        }
        let select = click.select.clone();
        if row.examples[example].kind == FieldExampleKind::Placeholder {
            // `set_value` sends no change event, so no live run starts. The
            // search runs when the person types over the selected
            // placeholder.
            let text = click.edit.apply(&self.input.read(cx).value());
            self.input.update(cx, |input, cx| {
                input.set_value(text, window, cx);
                input.set_selected_range(select, cx);
                input.focus(window, cx);
            });
            self.state.apply(FieldListEvent::Inserted);
            cx.notify();
            return;
        }
        self.apply_edit(&click.edit, window, cx);
        self.input.update(cx, |input, cx| {
            input.set_selected_range(select, cx);
        });
    }

    /// Sends one open state event, for example a click in the field.
    fn send(&mut self, event: FieldListEvent, cx: &mut Context<Self>) {
        self.state.apply(event);
        cx.notify();
    }

    /// Closes the list after a mouse down outside the field wrapper, unless
    /// the mouse is in the list (ADR 0087 Decision 3). The keyboard focus
    /// stays in the field, so the next key opens the list again.
    fn click_outside_field(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let in_list = self
            .list_bounds
            .get()
            .is_some_and(|bounds| bounds.contains(&position));
        if !in_list && self.state.opening == FieldListOpening::Open {
            self.send(FieldListEvent::OutsideClick, cx);
        }
    }

    fn view_model(&self, cx: &App) -> Option<FieldListVm> {
        let (text, selection) = read_input(&self.input, cx);
        let library = self.library.read(cx);
        let local_values = library.search_field_values();
        let values = FieldValueRows {
            library: &local_values,
            index: &self.index_values,
            host_list: library.index_lists_hosts(),
        };
        FieldListVm::build_with(
            &text,
            selection,
            &self.state,
            &values,
            library.search_options(),
        )
    }

    fn apply_edit(&mut self, edit: &FieldListEdit, window: &mut Window, cx: &mut Context<Self>) {
        self.input.update(cx, |input, cx| {
            input.set_selected_range(edit.range.clone(), cx);
            input.replace(edit.text.clone(), window, cx);
            input.set_selected_range(edit.cursor..edit.cursor, cx);
            input.focus(window, cx);
        });
        self.state.apply(FieldListEvent::Inserted);
        cx.notify();
    }
}

impl Render for SearchFieldListView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(vm) = self.view_model(cx) else {
            self.list_bounds.set(None);
            return Empty.into_any_element();
        };
        let view = cx.entity().downgrade();
        SearchFieldList::new(
            vm,
            self.scroll.clone(),
            self.list_bounds.clone(),
            self.field_bottom.clone(),
        )
        .on_row({
            let view = view.clone();
            move |index, window, cx| {
                // The view is gone only when the window closes.
                let _ = view.update(cx, |view, cx| view.click_row(index, window, cx));
            }
        })
        .on_example(move |index, example, window, cx| {
            // The view is gone only when the window closes.
            let _ = view.update(cx, |view, cx| {
                view.click_example(index, example, window, cx);
            });
        })
        .into_any_element()
    }
}

impl TopApp {
    /// Sends the `MusicIndex` name request of the field list through the
    /// command runner, with the current endpoint (packet 005 decision D15).
    /// The answer goes back to the field list view with its generation and
    /// its key.
    pub(crate) fn dispatch_field_value_request(
        &mut self,
        request: &FieldValueRequest,
        cx: &mut Context<Self>,
    ) {
        let command =
            FetchFieldNameValues::new(self.musicindex_endpoint.clone(), request.key.clone());
        let generation = request.generation;
        let names_list = self.search_field_list.downgrade();
        let failure_list = names_list.clone();
        let names_key = request.key.clone();
        let failure_key = request.key.clone();
        present_command(
            &self.command_runner,
            command,
            CommandContext::next(),
            cx,
            move |_, names, cx| {
                // The view is gone only when the window closes.
                let _ = names_list.update(cx, |view, cx| {
                    view.apply_index_names(generation, &names_key, names, cx);
                });
            },
            move |_, _error, cx| {
                // The view is gone only when the window closes.
                let _ = failure_list.update(cx, |view, cx| {
                    view.apply_index_failure(generation, &failure_key, cx);
                });
            },
        );
    }
}

/// Reads the text and the selection of the search field.
fn read_input(input: &Entity<InputState>, cx: &App) -> (SharedString, Range<usize>) {
    let input = input.read(cx);
    (input.value(), input.selected_range())
}

/// Adds the list keys and the click event to the field wrapper.
///
/// The listeners run in the capture phase, before the input. A listener
/// stops a key only when the list used it. Otherwise the input gets the key.
pub(crate) fn install_field_list_keys(
    wrapper: Stateful<Div>,
    list: &Entity<SearchFieldListView>,
) -> Stateful<Div> {
    let up = list.downgrade();
    let down = list.downgrade();
    let tab = list.downgrade();
    let enter = list.downgrade();
    let escape = list.downgrade();
    let click = list.downgrade();
    let outside = list.downgrade();
    wrapper
        .capture_action(move |_: &MoveUp, window, cx| {
            capture_key(&up, FieldListKey::Up, window, cx);
        })
        .capture_action(move |_: &MoveDown, window, cx| {
            capture_key(&down, FieldListKey::Down, window, cx);
        })
        .capture_action(move |_: &IndentInline, window, cx| {
            capture_key(&tab, FieldListKey::Tab, window, cx);
        })
        .capture_action(move |action: &Enter, window, cx| {
            if !action.secondary && !action.shift {
                capture_key(&enter, FieldListKey::Enter, window, cx);
            }
        })
        .capture_action(move |_: &Escape, window, cx| {
            capture_key(&escape, FieldListKey::Escape, window, cx);
        })
        .capture_any_mouse_down(move |event, _, cx| {
            if event.button == MouseButton::Left {
                // The view is gone only when the window closes.
                let _ = click.update(cx, |view, cx| view.send(FieldListEvent::Click, cx));
            }
        })
        .on_mouse_down_out(move |event, _, cx| {
            // The view is gone only when the window closes.
            let _ = outside.update(cx, |view, cx| view.click_outside_field(event.position, cx));
        })
}

/// Gives one key to the list, and stops the key when the list used it.
fn capture_key(
    list: &WeakEntity<SearchFieldListView>,
    key: FieldListKey,
    window: &mut Window,
    cx: &mut App,
) {
    let handled = list
        .update(cx, |view, cx| view.handle_key(key, window, cx))
        .unwrap_or(false);
    if handled {
        cx.stop_propagation();
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui::{div, Focusable as _, TestAppContext, VisualTestContext};
    use gpui_component::input::Input;

    use super::*;
    use crate::view_models::search_field_list::FieldListRowKind;

    struct FieldRoot {
        input: Entity<InputState>,
        list: Entity<SearchFieldListView>,
    }

    impl Render for FieldRoot {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            // The wrapper is as high as the search field, so the list starts under
            // the field and not at the bottom of the window.
            install_field_list_keys(
                div().id("field-wrapper").relative().h(gpui::px(36.0)),
                &self.list,
            )
            .child(Input::new(&self.input))
            .child(self.list.clone())
        }
    }

    fn setup(
        cx: &mut TestAppContext,
    ) -> (
        Entity<InputState>,
        Entity<SearchFieldListView>,
        Rc<Cell<usize>>,
        &mut VisualTestContext,
    ) {
        cx.update(gpui_component::init);
        let (root, cx) = cx.add_window_view(|window, cx| {
            let input = cx.new(|cx| InputState::new(window, cx));
            let library = cx.new(|cx| test_library(window, cx));
            let list = cx.new(|cx| SearchFieldListView::new(input.clone(), library, window, cx));
            FieldRoot { input, list }
        });
        let (input, list) = cx.update(|_, cx| {
            let root = root.read(cx);
            (root.input.clone(), root.list.clone())
        });
        let enters = Rc::new(Cell::new(0));
        cx.update(|_, cx| {
            let enters = enters.clone();
            cx.subscribe(&input, move |_, event: &InputEvent, _| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    enters.set(enters.get() + 1);
                }
            })
            .detach();
        });
        cx.update(|window, cx| {
            window.activate_window();
            input.update(cx, |input, cx| input.focus(window, cx));
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
        (input, list, enters, cx)
    }

    /// A Library over an empty database in memory, with no runtime.
    fn test_library(window: &mut Window, cx: &mut Context<LibraryApp>) -> LibraryApp {
        let conn = rusqlite::Connection::open_in_memory().expect("an in-memory database");
        crate::db::init_schema(&conn).expect("the schema");
        crate::db::migrate_schema(&conn).expect("the migrations");
        let dir = std::env::temp_dir().join("hitit-search-field-list-test");
        let services = crate::application::ApplicationServices::local_with_service_adapters()
            .expect("the local services");
        LibraryApp::new(
            std::sync::Arc::new(std::sync::Mutex::new(conn)),
            crate::media::ImageCache::new(dir.join("cache")),
            "http://127.0.0.1:9".into(),
            dir,
            std::sync::Arc::new(services),
            None,
            window,
            cx,
        )
    }

    fn set_text(input: &Entity<InputState>, text: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| {
            input.update(cx, |input, cx| {
                input.set_value(text.to_owned(), window, cx);
                input.set_selected_range(text.len()..text.len(), cx);
            });
        });
        cx.run_until_parked();
    }

    fn text_and_cursor(
        input: &Entity<InputState>,
        cx: &mut VisualTestContext,
    ) -> (String, Range<usize>) {
        cx.update(|_, cx| {
            let input = input.read(cx);
            (input.value().to_string(), input.selected_range())
        })
    }

    fn input_focused(input: &Entity<InputState>, cx: &mut VisualTestContext) -> bool {
        cx.update(|window, cx| input.read(cx).focus_handle(cx).is_focused(window))
    }

    fn list_shows(list: &Entity<SearchFieldListView>, cx: &mut VisualTestContext) -> bool {
        cx.update(|_, cx| list.read(cx).view_model(cx).is_some())
    }

    #[gpui::test]
    fn adr_0087_field_list_r87_4_17_keys_reach_the_list_before_the_input(cx: &mut TestAppContext) {
        let (input, list, enters, cx) = setup(cx);
        cx.simulate_keystrokes("a r");
        assert_eq!(text_and_cursor(&input, cx).0, "ar");
        assert!(list_shows(&list, cx));

        cx.simulate_keystrokes("down");
        assert_eq!(cx.update(|_, cx| list.read(cx).state.selected), Some(0));
        cx.simulate_keystrokes("tab");
        assert_eq!(text_and_cursor(&input, cx), ("artist:".to_owned(), 7..7));
        assert!(input_focused(&input, cx));

        cx.simulate_keystrokes("space k");
        assert_eq!(text_and_cursor(&input, cx).0, "artist: k");
        assert!(list_shows(&list, cx));
        cx.simulate_keystrokes("escape");
        assert!(!list_shows(&list, cx));
        assert_eq!(text_and_cursor(&input, cx).0, "artist: k");

        // Enter with a selected row puts the row into the text. The input
        // does not get the key, so it emits no `PressEnter`.
        cx.simulate_keystrokes("i");
        assert!(list_shows(&list, cx));
        cx.simulate_keystrokes("down enter");
        assert_eq!(
            text_and_cursor(&input, cx),
            ("artist: kind:".to_owned(), 13..13)
        );
        assert_eq!(enters.get(), 0);

        // Enter with no selected row runs the search, as before.
        assert!(list_shows(&list, cx));
        cx.simulate_keystrokes("enter");
        assert_eq!(enters.get(), 1);
        assert_eq!(text_and_cursor(&input, cx).0, "artist: kind:");
        assert!(!list_shows(&list, cx));
        assert!(input_focused(&input, cx));
    }

    /// R87-10-02 (ADR 0087 Decision 3, packet 010 decision D3): the Down key
    /// selects the last field, `has:`, and the row list scrolls it into view.
    /// The row keeps its height, and the list holds its maximum height.
    #[gpui::test]
    fn adr_0087_field_list_r87_10_02_down_keeps_the_selected_row_in_view(cx: &mut TestAppContext) {
        let (_input, list, _, cx) = setup(cx);
        cx.update(|_, cx| list.update(cx, |view, cx| view.send(FieldListEvent::Click, cx)));
        assert!(list_shows(&list, cx), "the empty field shows the list");
        cx.simulate_keystrokes("down down down down down down down down down down down down");
        cx.run_until_parked();
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();

        let vm = cx
            .update(|_, cx| list.read(cx).view_model(cx))
            .expect("the list shows");
        assert_eq!(vm.selected, Some(11));
        let row = &vm.rows[11];
        assert!(row.label.starts_with("has"), "row 11 is has:");
        let row_id: &'static str = Box::leak(row.element_id.clone().into_boxed_str());
        let row_bounds = cx.debug_bounds(row_id).expect("the selected row renders");
        let list_bounds = cx
            .debug_bounds(FieldListVm::LIST_ID)
            .expect("the row list renders");
        let slack = gpui::px(0.5);
        assert!(
            row_bounds.origin.y + slack >= list_bounds.origin.y
                && row_bounds.bottom() <= list_bounds.bottom() + slack,
            "R87-10-02: the selected row {row_bounds:?} is outside the row list {list_bounds:?}"
        );
        let max_height = cx.update(|_, cx| crate::ui::tokens::Size::ColumnRegular.scaled(cx));
        assert!(
            list_bounds.size.height <= max_height,
            "R87-10-02: the row list is {:?} high, above its maximum {max_height:?}",
            list_bounds.size.height
        );
    }

    /// Operator walk of 2026-11-06: the list stayed open until the mouse left
    /// the window. A click outside the field and the list closes it, and the
    /// field keeps the focus. A click in the list does not close it.
    #[gpui::test]
    fn adr_0087_field_list_outside_click_closes_and_a_list_click_does_not(cx: &mut TestAppContext) {
        let (input, list, _, cx) = setup(cx);
        assert!(!list_shows(&list, cx), "the focus alone opens no list");

        cx.simulate_keystrokes("a r");
        assert!(list_shows(&list, cx));
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        let in_list = cx
            .update(|_, cx| list.read(cx).list_bounds.get())
            .expect("the open list has a drawn area")
            .center();
        cx.simulate_mouse_down(in_list, MouseButton::Left, gpui::Modifiers::none());
        cx.simulate_mouse_up(in_list, MouseButton::Left, gpui::Modifiers::none());
        assert_eq!(
            cx.update(|_, cx| list.read(cx).state.opening),
            FieldListOpening::Open,
            "a click in the list keeps it open"
        );

        let viewport = cx.update(|window, _| window.viewport_size());
        let outside = gpui::point(
            viewport.width - gpui::px(5.0),
            viewport.height - gpui::px(5.0),
        );
        cx.simulate_mouse_down(outside, MouseButton::Left, gpui::Modifiers::none());
        cx.simulate_mouse_up(outside, MouseButton::Left, gpui::Modifiers::none());
        assert!(!list_shows(&list, cx), "a click outside closes the list");
        assert!(input_focused(&input, cx), "the field keeps the focus");

        cx.simulate_keystrokes("t");
        assert!(list_shows(&list, cx), "the next key opens the list again");
    }

    #[gpui::test]
    fn adr_0087_field_list_r87_4_18_click_row_puts_the_row_into_the_text(cx: &mut TestAppContext) {
        let (input, list, _, cx) = setup(cx);
        cx.simulate_keystrokes("a r");
        cx.update(|window, cx| {
            list.update(cx, |view, cx| view.click_row(0, window, cx));
        });
        assert_eq!(text_and_cursor(&input, cx), ("artist:".to_owned(), 7..7));
        assert!(input_focused(&input, cx));

        cx.update(|window, cx| {
            input.update(cx, |input, cx| {
                input.set_value("in:index ", window, cx);
                input.set_selected_range(9..9, cx);
            });
            list.update(cx, |view, cx| view.send(FieldListEvent::Click, cx));
        });
        // Row 9 is `is:`. `in:index` makes it unavailable.
        let unavailable = cx.update(|_, cx| {
            let vm = list.read(cx).view_model(cx).expect("the list shows");
            !vm.rows[9].availability.is_available()
        });
        assert!(unavailable);
        cx.update(|window, cx| {
            list.update(cx, |view, cx| view.click_row(9, window, cx));
        });
        assert_eq!(text_and_cursor(&input, cx).0, "in:index ");
        assert!(input_focused(&input, cx));
    }

    /// musicindex ADR 0058 R-QUERY-11 item 3: the click on a placeholder puts
    /// the placeholder into the text and selects it. The input sends no
    /// change event, so no live run starts (ADR 0087 Decision 4).
    #[gpui::test]
    fn adr_0058_placeholder_click_starts_no_live_run(cx: &mut TestAppContext) {
        let (input, list, enters, cx) = setup(cx);
        let changes = Rc::new(Cell::new(0));
        cx.update(|_, cx| {
            let changes = changes.clone();
            cx.subscribe(&input, move |_, event: &InputEvent, _| {
                if matches!(event, InputEvent::Change) {
                    changes.set(changes.get() + 1);
                }
            })
            .detach();
            list.update(cx, |view, cx| view.send(FieldListEvent::Click, cx));
        });
        let index = cx.update(|_, cx| {
            let vm = list.read(cx).view_model(cx).expect("the list shows");
            vm.rows
                .iter()
                .position(|row| row.label == "artist:")
                .expect("the artist: row")
        });
        cx.update(|window, cx| {
            list.update(cx, |view, cx| view.click_example(index, 0, window, cx));
        });
        cx.run_until_parked();
        let (text, selected) = text_and_cursor(&input, cx);
        assert_eq!(text, "artist:\"artist name\"");
        assert_eq!(&text[selected], "artist name");
        assert_eq!(
            changes.get(),
            0,
            "musicindex ADR 0058 R-QUERY-11 item 3: a placeholder click runs no search. \
             Set the text with `set_value`, which sends no change event."
        );
        assert_eq!(enters.get(), 0);
        assert!(input_focused(&input, cx));
    }

    /// Asserts that the list shows one `Field` row for each query field,
    /// and gives the view model.
    fn assert_list_shows_each_field(
        input: &Entity<InputState>,
        list: &Entity<SearchFieldListView>,
        cx: &mut VisualTestContext,
    ) -> FieldListVm {
        let text = text_and_cursor(input, cx).0;
        let vm = cx.update(|_, cx| list.read(cx).view_model(cx));
        let vm = vm.unwrap_or_else(|| panic!("{}", list_closed_message(&text)));
        assert_eq!(vm.rows.len(), 12, "{}", list_closed_message(&text));
        assert!(
            vm.rows
                .iter()
                .all(|row| matches!(row.kind, FieldListRowKind::Field { .. })),
            "{}",
            list_closed_message(&text)
        );
        vm
    }

    fn list_closed_message(text: &str) -> String {
        format!(
            "ADR 0087 Decision 3 (the field list is the help for the next term): the list closed \
             after {text:?}.\nAn empty field name after a space shows each field. Do not hide the \
             rows in FieldListVm::build, and do not close the list on FieldListEvent::Inserted."
        )
    }

    /// ADR 0087 Decision 3: the field list is the help for the next term.
    ///
    /// R87-8-05 (ADR 0087 packet 008) is the regression test of packet 003
    /// V6 and packet 004 V6. After a value row goes into the text, and after
    /// a typed space, the list stays open and shows each field. Escape and
    /// Enter with no selected row still close the list.
    #[gpui::test]
    fn adr_0087_field_list_r87_8_05_list_stays_open_for_the_next_term(cx: &mut TestAppContext) {
        let (input, list, enters, cx) = setup(cx);

        cx.simulate_keystrokes("k i n d :");
        cx.simulate_keystrokes("down enter");
        assert_eq!(
            text_and_cursor(&input, cx),
            ("kind:album ".to_owned(), 11..11)
        );
        assert_list_shows_each_field(&input, &list, cx);
        assert!(input_focused(&input, cx));
        assert_eq!(enters.get(), 0);

        cx.simulate_keystrokes("i n");
        let vm = cx.update(|_, cx| list.read(cx).view_model(cx));
        let vm = vm.unwrap_or_else(|| panic!("{}", list_closed_message("kind:album in")));
        let labels: Vec<&str> = vm.rows.iter().map(|row| row.label.as_str()).collect();
        assert_eq!(labels, vec!["in:"]);
        cx.simulate_keystrokes("tab i n d e x space");
        assert_eq!(text_and_cursor(&input, cx).0, "kind:album in:index ");
        let vm = assert_list_shows_each_field(&input, &list, cx);
        assert!(!vm.rows[9].availability.is_available());
        assert_eq!(vm.rows[9].label, "is:");

        set_text(&input, "kind:", cx);
        cx.update(|window, cx| {
            list.update(cx, |view, cx| view.click_row(2, window, cx));
        });
        assert_eq!(text_and_cursor(&input, cx).0, "kind:single ");
        assert_list_shows_each_field(&input, &list, cx);

        cx.simulate_keystrokes("escape");
        assert!(!list_shows(&list, cx));
        assert_eq!(text_and_cursor(&input, cx).0, "kind:single ");
        cx.simulate_keystrokes("a");
        assert!(
            list_shows(&list, cx),
            "{}",
            list_closed_message("kind:single a")
        );

        set_text(&input, "", cx);
        cx.simulate_keystrokes("h a l e e n");
        cx.simulate_keystrokes("enter");
        assert_eq!(enters.get(), 1);
        assert!(!list_shows(&list, cx));
    }

    /// R87-5-18 (ADR 0087 packet 005): an answer of an older generation
    /// changes nothing, also for the same key. An answer of the current
    /// generation gives `Loaded`.
    #[gpui::test]
    fn adr_0087_field_values_r87_5_18_old_generation_answer_is_dropped(cx: &mut TestAppContext) {
        let (input, list, _, cx) = setup(cx);
        let generation = |list: &Entity<SearchFieldListView>, cx: &mut VisualTestContext| {
            cx.update(|_, cx| list.read(cx).gate.current_run())
        };
        let index_values = |list: &Entity<SearchFieldListView>, cx: &mut VisualTestContext| {
            cx.update(|_, cx| list.read(cx).index_values.clone())
        };
        let key = |text: &str| field_value_request_key(text, text.len(), false).unwrap();
        let artist = key("artist:ha");
        let release = key("release:ha");
        let longer = key("artist:hal");
        set_text(&input, "artist:ha", cx);
        let first = generation(&list, cx);
        assert_eq!(
            index_values(&list, cx),
            IndexFieldValues::Loading {
                key: artist.clone()
            }
        );
        set_text(&input, "artist:hal", cx);
        set_text(&input, "artist:ha", cx);
        let current = generation(&list, cx);
        assert!(first < current);

        let names = || vec!["Haleen".to_owned()];
        cx.update(|_, cx| {
            list.update(cx, |view, cx| {
                view.apply_index_names(first, &artist, names(), cx);
            });
        });
        assert_eq!(
            index_values(&list, cx),
            IndexFieldValues::Loading {
                key: artist.clone()
            }
        );
        cx.update(|_, cx| {
            list.update(cx, |view, cx| view.apply_index_failure(first, &artist, cx));
        });
        assert!(matches!(
            index_values(&list, cx),
            IndexFieldValues::Loading { .. }
        ));
        cx.update(|_, cx| {
            list.update(cx, |view, cx| {
                view.apply_index_names(current, &longer, names(), cx);
            });
        });
        assert!(matches!(
            index_values(&list, cx),
            IndexFieldValues::Loading { .. }
        ));
        cx.update(|_, cx| {
            list.update(cx, |view, cx| {
                view.apply_index_names(current, &artist, names(), cx);
            });
        });
        assert_eq!(
            index_values(&list, cx),
            IndexFieldValues::Loaded {
                key: artist.clone(),
                names: vec!["Haleen".to_owned()],
            }
        );

        set_text(&input, "release:ha", cx);
        let current = generation(&list, cx);
        cx.update(|_, cx| {
            list.update(cx, |view, cx| {
                view.apply_index_names(current, &artist, names(), cx);
                view.apply_index_failure(current, &artist, cx);
            });
        });
        assert_eq!(
            index_values(&list, cx),
            IndexFieldValues::Loading { key: release }
        );

        set_text(&input, "title:x", cx);
        assert_eq!(index_values(&list, cx), IndexFieldValues::NotRequested);
    }
}
