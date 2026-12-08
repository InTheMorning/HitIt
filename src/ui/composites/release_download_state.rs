//! The shared Library icon and ring (ADR 0124 Decision 6).

#![warn(clippy::pedantic)]

use gpui::{canvas, div, point, prelude::*, AnyElement, App, ElementId, PathBuilder};

use crate::ui::icons::{Icon, IconName, IconSize};
use crate::ui::primitives::{Label, Tooltip};
use crate::ui::tokens::{color, FontSize, SemanticColor, Spacing};
use crate::view_models::release_download_state::{
    LibraryIcon, LibraryIconColor, ReleaseDownloadState, ReleaseDownloadStateVm,
};

/// Draws the state that the view model supplies.
#[must_use]
pub(crate) fn render_release_download_state(
    vm: &ReleaseDownloadStateVm,
    id: impl Into<ElementId>,
    cx: &App,
) -> AnyElement {
    let role = match vm.color {
        LibraryIconColor::SecondaryLabel => SemanticColor::SecondaryLabel,
        LibraryIconColor::Accent => SemanticColor::Accent,
        LibraryIconColor::WarningLabel => SemanticColor::WarningLabel,
    };
    let ink = color(cx, role);
    let tooltip = Tooltip::new(vm.tooltip);
    let size = IconSize::Action.scaled(cx);
    let shape = match vm.icon {
        LibraryIcon::CirclePlus => Icon::new(IconName::CirclePlus)
            .color(ink)
            .into_any_element(),
        LibraryIcon::CircleCheck => Icon::new(IconName::CircleCheck)
            .color(ink)
            .into_any_element(),
        LibraryIcon::CircleDashed => Icon::new(IconName::CircleDashed)
            .color(ink)
            .into_any_element(),
        LibraryIcon::CircleAlert => Icon::new(IconName::CircleAlert)
            .color(ink)
            .into_any_element(),
        LibraryIcon::CircleArrowDown => {
            render_downloaded(size, ink, color(cx, SemanticColor::SystemBackground))
        }
        LibraryIcon::Ring => render_ring(vm, size, ink),
    };
    div()
        .id(id.into())
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(Spacing::XXS.scaled(cx))
        .tooltip(move |window, cx| tooltip.build(window, cx))
        .aria_label(vm.a11y_label.clone())
        .child(shape)
        .when_some(vm.count_text.clone(), |cell, count| {
            cell.child(Label::new(count).size(FontSize::Micro).color(role))
        })
        .into_any_element()
}

/// Gives a release icon the actions of its row (ADR 0124 Decision 6).
pub(crate) fn render_release_library_control(
    vm: &ReleaseDownloadStateVm,
    id: impl Into<ElementId>,
    target: &crate::view_models::release_row_actions::ReleaseRowTarget,
    menu: Option<&crate::view_models::release_row_actions::ReleaseRowMenuVm>,
    context: &crate::ui::composites::release_row_menu::ReleaseRowMenuContext,
) -> AnyElement {
    let command = match vm.tap {
        crate::view_models::release_download_state::DownloadTap::Add => {
            Some(crate::view_models::release_row_actions::ReleaseRowCommand::Download)
        }
        crate::view_models::release_download_state::DownloadTap::Stop => {
            Some(crate::view_models::release_row_actions::ReleaseRowCommand::StopDownload)
        }
        crate::view_models::release_download_state::DownloadTap::Retry => {
            Some(crate::view_models::release_row_actions::ReleaseRowCommand::RetryDownload)
        }
        crate::view_models::release_download_state::DownloadTap::Menu => None,
    };
    let target = target.clone();
    let dispatch = std::rc::Rc::clone(&context.on_command);
    ReleaseLibraryControl {
        vm: vm.clone().with_title(&target.title),
        id: id.into(),
        menu: crate::ui::composites::release_row_menu::release_row_menu(menu, context),
        menu_items: None,
        menu_id: None,
        on_action: command.map(|command| {
            std::rc::Rc::new(move |window: &mut gpui::Window, cx: &mut App| {
                dispatch(&target, command.clone(), window, cx);
            }) as LibraryControlHandler
        }),
    }
    .into_any_element()
}

/// A row supplies the typed menu and the handler (ADR 0124 Decision 6).
pub(crate) fn render_library_control(
    vm: ReleaseDownloadStateVm,
    id: impl Into<ElementId>,
    menu: Option<crate::ui::composites::list_row::RowMenu>,
    on_action: Option<LibraryControlHandler>,
) -> AnyElement {
    ReleaseLibraryControl {
        vm,
        id: id.into(),
        menu,
        menu_items: None,
        menu_id: None,
        on_action,
    }
    .into_any_element()
}

/// Uses the same hit target for a track slot (ADR 0124 Decision 6).
pub(crate) fn render_track_library_control(
    slot: crate::view_models::release_page::DownloadSlotVm,
    on_action: Option<LibraryControlHandler>,
    menu_id: Option<String>,
) -> Option<AnyElement> {
    Some(
        ReleaseLibraryControl {
            vm: slot.shared?,
            id: slot.id.into(),
            menu: None,
            menu_items: None,
            menu_id,
            on_action,
        }
        .into_any_element(),
    )
}

/// Gives the page menu the shared icon trigger (ADR 0124 Decision 6).
pub(crate) fn render_page_library_control(
    vm: ReleaseDownloadStateVm,
    id: String,
    items: Vec<crate::ui::primitives::ContextMenuItem>,
    on_action: Option<LibraryControlHandler>,
) -> AnyElement {
    ReleaseLibraryControl {
        vm,
        id: id.into(),
        menu: None,
        menu_id: None,
        menu_items: Some(items),
        on_action,
    }
    .into_any_element()
}

pub(crate) type LibraryControlHandler = std::rc::Rc<dyn Fn(&mut gpui::Window, &mut App)>;

#[derive(IntoElement)]
struct ReleaseLibraryControl {
    vm: ReleaseDownloadStateVm,
    id: ElementId,
    menu: Option<crate::ui::composites::list_row::RowMenu>,
    menu_id: Option<String>,
    menu_items: Option<Vec<crate::ui::primitives::ContextMenuItem>>,
    on_action: Option<LibraryControlHandler>,
}

impl gpui::RenderOnce for ReleaseLibraryControl {
    fn render(self, window: &mut gpui::Window, cx: &mut App) -> impl IntoElement {
        let icon = div()
            .id((self.id.clone(), "tap"))
            .min_w(crate::ui::tokens::Size::MinHitTarget.scaled(cx))
            .min_h(crate::ui::tokens::Size::MinHitTarget.scaled(cx))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .child(render_release_download_state(&self.vm, self.id.clone(), cx));
        if self.vm.tap == crate::view_models::release_download_state::DownloadTap::Menu {
            if let Some(id) = self.menu_id {
                return icon
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        crate::ui::composites::track_row_menu::request_row_menu_open(&id, cx);
                        cx.refresh_windows();
                    })
                    .into_any_element();
            }
        } else if let Some(action) = self.on_action {
            return icon
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    action(window, cx);
                })
                .into_any_element();
        }
        if let Some(items) = self.menu_items {
            return crate::ui::primitives::ContextMenu::new(
                format!("{:?}-menu", self.id),
                crate::ui::primitives::ContextMenuScope::TrackList,
                self.vm.a11y_label,
            )
            .custom_trigger(icon.into_any_element())
            .items(items)
            .into_any_element();
        }
        let Some(menu) = self.menu else {
            return icon
                .on_click(|_, _, cx| cx.stop_propagation())
                .into_any_element();
        };
        let state =
            crate::ui::composites::track_row_menu::row_menu_state(&menu.menu.id, window, cx);
        let items = crate::ui::composites::track_row_menu::track_row_menu_items(
            &menu.menu,
            &menu.playlists,
            &menu.handlers,
            &state,
        );
        crate::ui::primitives::ContextMenu::new(
            format!("{:?}-menu", self.id),
            crate::ui::primitives::ContextMenuScope::TrackList,
            self.vm.a11y_label,
        )
        .custom_trigger(icon.into_any_element())
        .items(items)
        .into_any_element()
    }
}

/// The ring has a fixed position and a two-unit stroke (ADR 0124 Decision 6).
fn render_ring(vm: &ReleaseDownloadStateVm, size: gpui::Pixels, ink: gpui::Rgba) -> AnyElement {
    let fraction = vm.ring_fraction();
    let square = vm.state == ReleaseDownloadState::Downloading;
    canvas(
        move |_, _, _| (),
        move |bounds, (), window, _| {
            let scale = bounds.size.width / 24.0;
            let center = bounds.origin + point(scale * 12.0, scale * 12.0);
            let radius = scale * 10.0;
            for (amount, opacity) in [(1.0_f32, 0.25), (fraction, 1.0)] {
                if amount <= 0.0 {
                    continue;
                }
                let mut path = PathBuilder::stroke(scale * 2.0);
                path.move_to(center + point(gpui::Pixels::ZERO, -radius));
                // Two arcs draw a complete circle from the same point.
                for part in 1_u8..=2 {
                    let angle = std::f32::consts::TAU * amount * (f32::from(part) / 2.0);
                    path.arc_to(
                        point(radius, radius),
                        gpui::Pixels::ZERO,
                        false,
                        true,
                        center + point(radius * angle.sin(), -radius * angle.cos()),
                    );
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, ink.opacity(opacity));
                }
            }
            if square {
                let mut path = PathBuilder::stroke(scale * 2.0);
                for (index, (x, y)) in [
                    (8.0, 8.0),
                    (16.0, 8.0),
                    (16.0, 16.0),
                    (8.0, 16.0),
                    (8.0, 8.0),
                ]
                .into_iter()
                .enumerate()
                {
                    let at = bounds.origin + point(scale * x, scale * y);
                    if index == 0 {
                        path.move_to(at);
                    } else {
                        path.line_to(at);
                    }
                }
                if let Ok(path) = path.build() {
                    window.paint_path(path, ink);
                }
            }
        },
    )
    .size(size)
    .into_any_element()
}

/// Draws the filled circle and the Lucide arrow (ADR 0124 Decision 6).
fn render_downloaded(size: gpui::Pixels, ink: gpui::Rgba, page: gpui::Rgba) -> AnyElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, _| {
            let unit = bounds.size.width / 24.0;
            let center = bounds.origin + point(unit * 12.0, unit * 12.0);
            let radius = unit * 10.0;
            let mut disc = PathBuilder::fill();
            disc.move_to(center + point(gpui::Pixels::ZERO, -radius));
            disc.arc_to(
                point(radius, radius),
                gpui::Pixels::ZERO,
                false,
                true,
                center + point(gpui::Pixels::ZERO, radius),
            );
            disc.arc_to(
                point(radius, radius),
                gpui::Pixels::ZERO,
                false,
                true,
                center + point(gpui::Pixels::ZERO, -radius),
            );
            if let Ok(path) = disc.build() {
                window.paint_path(path, ink);
            }
            let mut arrow = PathBuilder::stroke(unit * 2.0);
            arrow.move_to(bounds.origin + point(unit * 8.0, unit * 12.0));
            arrow.line_to(bounds.origin + point(unit * 12.0, unit * 16.0));
            arrow.line_to(bounds.origin + point(unit * 16.0, unit * 12.0));
            arrow.move_to(bounds.origin + point(unit * 12.0, unit * 8.0));
            arrow.line_to(bounds.origin + point(unit * 12.0, unit * 16.0));
            if let Ok(path) = arrow.build() {
                window.paint_path(path, page);
            }
        },
    )
    .size(size)
    .into_any_element()
}
