//! `MusicBrainz` lookup panel composite.
//!
//! Owns the shared lookup presentation: release picker, selected recording
//! summary, empty-state copy, and artwork placement. Screens provide the
//! pre-resolved image and selection callback.

#![warn(clippy::pedantic)]

use crate::localization::label;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    div, AnyElement, App, Focusable, FontWeight, Image, InteractiveElement, IntoElement,
    ParentElement, RenderOnce, SharedString, Styled, Window,
};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::menu::{PopupMenu, PopupMenuItem};
use gpui_component::{Disableable, Size};

use crate::ui::layouts as layout;
use crate::ui::sizable_bridge::SizableScaled;
use crate::ui::tokens::{resolve_color, Appearance, FontSize, Radius, SemanticColor, Spacing};
use crate::view_models::musicbrainz_panel::MusicBrainzPanelVm;

use super::{EntityKind, Thumbnail, ThumbnailSize};

type SelectHandler = Rc<dyn Fn(usize, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
#[must_use]
pub struct MusicBrainzPanel {
    vm: MusicBrainzPanelVm,
    image: Option<Arc<Image>>,
    on_select: Option<SelectHandler>,
    appearance: Option<Appearance>,
}

impl MusicBrainzPanel {
    pub fn new(vm: MusicBrainzPanelVm) -> Self {
        Self {
            vm,
            image: None,
            on_select: None,
            appearance: None,
        }
    }

    pub fn image(mut self, image: Option<Arc<Image>>) -> Self {
        self.image = image;
        self
    }

    pub fn on_select<F>(mut self, handler: F) -> Self
    where
        F: Fn(usize, &mut Window, &mut App) + 'static,
    {
        self.on_select = Some(Rc::new(handler));
        self
    }

    pub fn appearance(mut self, appearance: Appearance) -> Self {
        self.appearance = Some(appearance);
        self
    }
}

impl RenderOnce for MusicBrainzPanel {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let title_color = resolve_color(cx, SemanticColor::Label, self.appearance);
        let subtitle_color = resolve_color(cx, SemanticColor::SecondaryLabel, self.appearance);

        match (self.vm.candidate_title(), self.vm.candidate_subtitle()) {
            (Some(title), Some(subtitle)) => div()
                .flex()
                .flex_row()
                .items_start()
                .gap(Spacing::LG.scaled(cx))
                .child(Thumbnail::new(EntityKind::Track, ThumbnailSize::Lg).image(self.image))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(title_bar(&self.vm, self.on_select, self.appearance, cx))
                        .child(
                            div()
                                .text_size(FontSize::Title3.scaled(cx))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(title_color)
                                .child(SharedString::from(title.to_string())),
                        )
                        .child(
                            div()
                                .text_color(subtitle_color)
                                .text_size(FontSize::Micro.scaled(cx))
                                .line_clamp(2)
                                .child(SharedString::from(subtitle.to_string())),
                        ),
                )
                .into_any_element(),
            _ => div()
                .flex()
                .flex_col()
                .gap(Spacing::SM.scaled(cx))
                .child(title_bar(&self.vm, self.on_select, self.appearance, cx))
                .child(
                    div()
                        .text_size(FontSize::Micro.scaled(cx))
                        .text_color(subtitle_color)
                        .child(label("item-musicbrainz-no-recording")),
                )
                .into_any_element(),
        }
    }
}

fn title_bar(
    vm: &MusicBrainzPanelVm,
    on_select: Option<SelectHandler>,
    appearance: Option<Appearance>,
    cx: &mut App,
) -> AnyElement {
    // ADR 0101 Decision 2: an entity color never carries text. The track
    // entity color stays as a quiet border accent. The trigger label reads
    // in the normal label color.
    let track_accent = EntityKind::Track.fill_color(cx);
    let label_color = resolve_color(cx, SemanticColor::Label, appearance);
    // CONTROL-COMPAT(reason): The native trigger keeps the full width, left text position and custom MusicBrainz badge styles.
    let trigger = Button::new("musicbrainz-release-picker")
        .label(SharedString::from(vm.trigger_label().to_string()))
        .scaled(Size::XSmall, cx)
        .compact()
        .ghost()
        .w_full()
        .justify_start()
        .text_color(label_color)
        .text_size(FontSize::Micro.scaled(cx))
        .font_weight(FontWeight::BOLD)
        .px(Spacing::SM.scaled(cx))
        .py(Spacing::XXS.scaled(cx))
        .border_1()
        .border_color(track_accent)
        .rounded(Radius::SM.scaled(cx))
        .mb(Spacing::SM.scaled(cx));

    if !vm.has_candidates() {
        return trigger.disabled(true).into_any_element();
    }

    let options = vm.options().to_vec();
    gpui_component::popover::Popover::new("musicbrainz-release-menu")
        .appearance(false)
        .overlay_closable(false)
        .trigger(trigger)
        .content(move |_, window, cx| {
            let popover = cx.entity();
            let width = window.viewport_size().width;
            let menu = window.use_keyed_state(
                SharedString::from(format!("musicbrainz-menu-{width:?}")),
                cx,
                |window, cx| {
                    let menu = PopupMenu::build(window, cx, |menu, _, _| {
                        release_picker_menu(menu, &options, on_select.as_ref(), width)
                    });
                    window
                        .subscribe(&menu, cx, move |_, _: &gpui::DismissEvent, window, cx| {
                            popover.update(cx, |state, cx| state.dismiss(window, cx));
                        })
                        .detach();
                    menu.focus_handle(cx).focus(window, cx);
                    menu
                },
            );
            // The menu opens below the trigger at its left edge. The padding is
            // only on the sides away from the trigger (ADR 0124, R-SHEET-1).
            let extra = crate::ui::tokens::window_margin(width)
                - crate::ui::layouts::COMPONENT_POPUP_WINDOW_MARGIN;
            div().pr(extra).pb(extra).child(
                div()
                    .debug_selector(|| "musicbrainz-picker-menu".to_owned())
                    .child(menu.read(cx).clone()),
            )
        })
        .into_any_element()
}

/// Builds the native release picker (ADR 0097 task 005).
pub(crate) fn release_picker_menu(
    menu: gpui_component::menu::PopupMenu,
    options: &[crate::view_models::musicbrainz_panel::MusicBrainzCandidateOptionVm],
    on_select: Option<&SelectHandler>,
    window_width: gpui::Pixels,
) -> gpui_component::menu::PopupMenu {
    let border = crate::ui::primitives::surface::SURFACE_BORDER_WIDTH * 2.0;
    options.iter().enumerate().fold(
        menu.min_w(layout::sheet_width(layout::MENU_MIN_WIDTH + border, window_width) - border)
            .max_w(layout::sheet_width(layout::MENU_MAX_WIDTH + border, window_width) - border)
            .scrollable(true),
        |menu, (idx, option)| {
            let on_select = on_select.cloned();
            menu.item(
                PopupMenuItem::new(SharedString::from(option.label.clone()))
                    .checked(option.selected)
                    .on_click(move |_, window, cx| {
                        if let Some(on_select) = &on_select {
                            on_select(idx, window, cx);
                        }
                    }),
            )
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    struct PickerTest;

    impl gpui::Render for PickerTest {
        fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
            let result = crate::metadata::MusicBrainzLookupResult {
                lookup: crate::musicbrainz::MusicBrainzLookup {
                    query: "release".into(),
                    candidates: vec![crate::musicbrainz::MusicBrainzCandidate {
                        title: "A long release title with several words ".repeat(5),
                        ..Default::default()
                    }],
                },
                image: None,
            };
            // The page padding puts the trigger inside the window margin, as in the app.
            div().pl(gpui::px(20.0)).child(title_bar(
                &MusicBrainzPanelVm::new(&result, 0),
                None,
                None,
                cx,
            ))
        }
    }

    /// ADR 0124 R-SHEET-1: the native picker keeps its margin after a resize.
    #[gpui::test]
    fn adr_0101_musicbrainz_picker_keeps_the_window_margin(cx: &mut gpui::TestAppContext) {
        cx.update(gpui_component::init);
        let (_, cx) = cx.add_window_view(|_, _| PickerTest);
        cx.simulate_resize(gpui::size(gpui::px(940.0), gpui::px(700.0)));
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        cx.simulate_click(
            gpui::point(gpui::px(50.0), gpui::px(12.0)),
            gpui::Modifiers::default(),
        );
        cx.run_until_parked();
        for width in [940.0, 390.0, 940.0] {
            cx.simulate_resize(gpui::size(gpui::px(width), gpui::px(700.0)));
            cx.run_until_parked();
            cx.update(|window, cx| {
                let _ = window.draw(cx);
            });
            let bounds = cx
                .debug_bounds("musicbrainz-picker-menu")
                .expect("the picker is open");
            let margin = crate::ui::tokens::window_margin(gpui::px(width));
            assert!(bounds.left() >= margin);
            assert!(bounds.right() <= gpui::px(width) - margin);
        }
    }
}
