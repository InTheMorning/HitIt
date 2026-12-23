//! The Inspect Sources sheet (ADR 0089 Decision 8, ADR 0101 Decision 8).
//!
//! The sheet shows the source values of one track in a `Root` sheet, over
//! the track page. The body is a view that observes its source entity, so a
//! change of the source redraws the open sheet in place. The sheet closes
//! with Close, Escape or a click on the overlay, and `Root` returns the
//! focus to the control that opened it. The host passes the body and the
//! close function. This composite holds no domain state.

#![warn(clippy::pedantic)]

use gpui::{
    div, prelude::*, AnyElement, App, AppContext, Context, Entity, FocusHandle, IntoElement,
    Render, ScrollHandle, Subscription, Window,
};
use gpui_component::WindowExt;

use crate::ui::composites::music_column_scroll::music_column_tracked_scrollbar;
use crate::ui::composites::page_scroll_content::page_scroll_content;
use crate::ui::focus_ring::track_focus_ring_mouse;
use crate::ui::layouts::INSPECT_SOURCES_SHEET_WIDTH;
use crate::ui::tokens::Spacing;

/// The title of the sheet. It is the item menu label (ADR 0089 Decision 8).
const INSPECT_SOURCES_SHEET_TITLE: &str = "Inspect Sources";

/// The host of one sheet. `body` renders the content from the source at
/// each render. `on_close` runs when the sheet closes.
pub(crate) struct InspectSourcesSheet<T: 'static> {
    pub(crate) source: Entity<T>,
    pub(crate) body: fn(&mut T, &mut Context<T>) -> AnyElement,
    pub(crate) on_close: fn(&mut T, &mut Context<T>),
}

impl<T: 'static> InspectSourcesSheet<T> {
    /// Opens the sheet over the window. A sheet that is open is replaced.
    pub(crate) fn open(self, window: &mut Window, cx: &mut App) {
        let Self {
            source,
            body,
            on_close,
        } = self;
        let view = cx.new(|cx| {
            cx.observe(&source, |_, _, cx| cx.notify()).detach();
            InspectSourcesSheetBody::new(source.clone(), body, window, cx)
        });
        let close_source = source;
        window.open_sheet(cx, move |sheet, window, _cx| {
            let close_source = close_source.clone();
            #[cfg(test)]
            let sheet = sheet.child(crate::ui::primitives::fit_probe::panel_probe(
                "sheet-panel",
                crate::ui::primitives::fit_probe::PanelBorder::RightSheet,
            ));
            sheet
                .title(INSPECT_SOURCES_SHEET_TITLE)
                .size(crate::ui::layouts::sheet_width(
                    INSPECT_SOURCES_SHEET_WIDTH,
                    window.viewport_size().width,
                ))
                .mr(crate::ui::tokens::window_margin(
                    window.viewport_size().width,
                ))
                .on_close(move |_, _, cx| {
                    close_source.update(cx, on_close);
                })
                .child(view.clone())
        });
    }
}

/// The view of the sheet body. It reads the source at each render.
///
/// The body keeps a focus handle of its own. A control of the body can lose
/// its focus when its label or its state changes, for example when Compare
/// ID3 waits for its result and the button is disabled. Then GPUI moves the
/// focus to the nearest focusable ancestor, which is this body. Thus Escape
/// still reaches the sheet (ADR 0089 Decision 8, ADR 0069).
///
/// The body fills the sheet and scrolls its content itself. Thus a control
/// that takes the focus from a key comes into view.
struct InspectSourcesSheetBody<T: 'static> {
    source: Entity<T>,
    body: fn(&mut T, &mut Context<T>) -> AnyElement,
    focus: FocusHandle,
    scroll: ScrollHandle,
    _focus_lost: Subscription,
}

impl<T: 'static> InspectSourcesSheetBody<T> {
    fn new(
        source: Entity<T>,
        body: fn(&mut T, &mut Context<T>) -> AnyElement,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        // GPUI gives the restore target: the nearest focusable ancestor of
        // the control that lost the focus (`focus_lost_restore_target`). A
        // fast click can disable a button before a frame shows its focus.
        // Then GPUI gives no target, and the body takes the focus.
        let focus_lost = cx.on_focus_lost(window, |this, window, cx| {
            if let Some(target) = window.focus_lost_restore_target(cx) {
                window.focus(&target, cx);
            } else if window.has_active_sheet(cx) && !window.has_active_dialog(cx) {
                window.focus(&this.focus, cx);
            }
        });
        Self {
            source,
            body,
            focus,
            scroll: ScrollHandle::new(),
            _focus_lost: focus_lost,
        }
    }
}

impl<T: 'static> Render for InspectSourcesSheetBody<T> {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = self.body;
        let content = self.source.update(cx, body);
        let content = div().child(content);
        #[cfg(test)]
        let content =
            crate::ui::primitives::fit_probe::overlay_layer("scope-sheet-content", content);
        // The content area of `Sheet` is as high as its content, with the
        // visible height as its minimum. The absolute layer adds no height,
        // so the scroll column gets the visible height. The layer covers the
        // right padding of `Sheet`, which keeps the scrollbar at the edge.
        let gutter = Spacing::LG.scaled(cx);
        // The sheet covers the root of the window, so the mouse listener of
        // the root does not see a click here. A click hides the ring.
        track_focus_ring_mouse(div().track_focus(&self.focus).flex_1().relative()).child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .right(-gutter)
                .flex()
                .flex_col()
                .child(music_column_tracked_scrollbar(
                    div()
                        .id("inspect-sources-scroll")
                        .child(page_scroll_content(cx).child(content)),
                    &self.scroll,
                    None,
                )),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::prelude::*;
    use gpui::{
        div, AnyElement, Context, Entity, FocusHandle, InputEvent, IntoElement, Render, Window,
    };
    use gpui_component::WindowExt;

    use crate::ui::composites::action_button::{action_button, ActionButtonDisplay};

    use super::InspectSourcesSheetBody;

    /// The source of the body. While `busy`, Compare ID3 is disabled, as it
    /// is while its result loads.
    struct Source {
        busy: bool,
    }

    fn compare_body(source: &mut Source, cx: &mut Context<Source>) -> AnyElement {
        let entity = cx.entity();
        let busy = source.busy;
        let label = if busy {
            "Reading ID3..."
        } else {
            "Compare ID3"
        };
        let mut button = action_button(
            ActionButtonDisplay {
                key: "compare-id3",
                label: label.into(),
                a11y_label: "Compare ID3 tags".into(),
            },
            cx,
        )
        .disabled(busy);
        if !busy {
            button = button.on_click(move |_, _, cx| {
                entity.update(cx, |source, cx| {
                    source.busy = true;
                    cx.notify();
                });
            });
        }
        button.into_any_element()
    }

    /// A window with one sheet body, as the sheet shows it.
    struct Host {
        body: Entity<InspectSourcesSheetBody<Source>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            div().child(self.body.clone())
        }
    }

    /// ADR 0089 Decision 8 and ADR 0069: the Compare button has the focus. It
    /// becomes disabled while its result loads, and its focus must not be
    /// lost there. The body keeps the focus, so Escape still closes the sheet.
    #[gpui::test]
    fn sheet_keeps_the_focus_when_compare_is_disabled_while_it_loads(
        cx: &mut gpui::TestAppContext,
    ) {
        cx.update(gpui_component::init);
        let source = cx.update(|cx| cx.new(|_| Source { busy: false }));
        let (host, cx) = cx.add_window_view(|window, cx| {
            let body =
                cx.new(|cx| InspectSourcesSheetBody::new(source.clone(), compare_body, window, cx));
            Host { body }
        });
        let body_focus: FocusHandle = cx.update(|_, cx| host.read(cx).body.read(cx).focus.clone());
        cx.update(|window, cx| {
            window.activate_window();
            window.focus(&body_focus, cx);
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
        // Tab moves the focus from the body to the Compare button.
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        assert!(
            cx.update(|window, _| !body_focus.is_focused(window)),
            "Tab moves the focus from the body to the Compare button"
        );

        cx.update(|_, cx| {
            source.update(cx, |source, cx| {
                source.busy = true;
                cx.notify();
            });
        });
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(
                body_focus.is_focused(window),
                "the focus moves to the body when the Compare button is disabled"
            );
        });
    }

    fn tall_body(_: &mut Source, cx: &mut Context<Source>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .child(div().flex_none().h(gpui::px(3000.)))
            .child(
                div()
                    .flex_none()
                    .debug_selector(|| "last-control".to_owned())
                    .child(
                        action_button(
                            ActionButtonDisplay {
                                key: "last",
                                label: "Last".into(),
                                a11y_label: "Last".into(),
                            },
                            cx,
                        )
                        .on_click(|_, _, _| {}),
                    ),
            )
            .into_any_element()
    }

    struct Page;

    impl Render for Page {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .children(gpui_component::Root::render_sheet_layer(window, cx))
        }
    }

    /// Opens a sheet with `body` in a `Root` window.
    fn open_sheet(
        cx: &mut gpui::TestAppContext,
        source: Entity<Source>,
        body: fn(&mut Source, &mut Context<Source>) -> AnyElement,
    ) -> &mut gpui::VisualTestContext {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::ui::focus_ring::init(cx);
        });
        let (_root, cx) = cx.add_window_view(|window, cx| {
            let page = cx.new(|_| Page);
            gpui_component::Root::new(page, window, cx)
        });
        cx.update(|window, cx| {
            window.activate_window();
            super::InspectSourcesSheet {
                source,
                body,
                on_close: |_, _| {},
            }
            .open(window, cx);
        });
        draw(cx);
        cx
    }

    fn draw(cx: &mut gpui::VisualTestContext) {
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    }

    /// The agent walk of 2026-12-23: after a mouse click on Compare ID3, Tab
    /// and Escape had no effect. The press gives the focus to the button, and
    /// a fast click disables it before a frame shows that focus. Thus GPUI
    /// gives no restore target.
    #[gpui::test]
    fn sheet_keeps_the_focus_after_a_mouse_click_disables_compare(cx: &mut gpui::TestAppContext) {
        let source = cx.update(|cx| cx.new(|_| Source { busy: false }));
        let cx = open_sheet(cx, source.clone(), compare_body);
        let compare = cx
            .debug_bounds("metadata-action:compare-id3")
            .expect("the Compare button");
        let position = compare.center();
        cx.simulate_mouse_move(position, None, gpui::Modifiers::none());
        // `simulate_click` draws between the press and the release. A fast
        // click gives the two events before the next frame.
        cx.update(|window, cx| {
            let press = gpui::MouseDownEvent {
                position,
                click_count: 1,
                ..Default::default()
            };
            let release = gpui::MouseUpEvent {
                position,
                click_count: 1,
                ..Default::default()
            };
            window.dispatch_event(press.to_platform_input(), cx);
            window.dispatch_event(release.to_platform_input(), cx);
        });
        draw(cx);
        assert!(
            source.read_with(cx, |source, _| source.busy),
            "the click operates Compare"
        );

        cx.simulate_keystrokes("escape");
        draw(cx);
        assert!(
            !cx.update(WindowExt::has_active_sheet),
            "ADR 0089 Decision 8: keep the focus in the sheet, so Escape closes it"
        );
    }

    /// The agent walk of 2026-12-23: Tab moved the focus to a payment row
    /// below the visible part of the sheet, and the sheet did not scroll.
    #[gpui::test]
    fn sheet_scrolls_to_a_control_that_takes_the_focus_from_a_key(cx: &mut gpui::TestAppContext) {
        let source = cx.update(|cx| cx.new(|_| Source { busy: false }));
        let cx = open_sheet(cx, source, tall_body);
        let height = cx.update(|window, _| window.viewport_size().height);
        let top = |cx: &mut gpui::VisualTestContext| {
            cx.debug_bounds("last-control").expect("the control").top()
        };
        assert!(top(cx) > height, "the control starts below the window");
        // The Tab stops are Close and the last control.
        for _ in 0..5 {
            cx.simulate_keystrokes("tab");
            draw(cx);
            if top(cx) < height {
                break;
            }
        }
        let bounds = cx.debug_bounds("last-control").expect("the control");
        assert!(
            bounds.bottom() <= height,
            "ADR 0090 invariant: scroll the sheet to the focused control"
        );

        // The walk of 2026-12-23: a click on a payment row showed the ring.
        assert!(cx.update(|_, cx| crate::ui::focus_ring::focus_ring_shows(cx)));
        cx.simulate_mouse_down(
            bounds.center(),
            gpui::MouseButton::Left,
            gpui::Modifiers::none(),
        );
        assert!(
            !cx.update(|_, cx| crate::ui::focus_ring::focus_ring_shows(cx)),
            "musicindex ADR 0026 R-FOCUS-1: a mouse click in the sheet shows no ring"
        );
    }
}
