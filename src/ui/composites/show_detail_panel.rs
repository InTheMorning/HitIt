//! Show side-panel composite.
//!
//! ADR 0063 moves card detail and the cuelist into one trailing panel. This
//! composite owns panel geometry, scrolling, detail row layout, and the action
//! buttons for section detail. The caller supplies already-projected display
//! state and command slots.

#![warn(clippy::pedantic)]

use std::rc::Rc;

use gpui::{
    div, prelude::*, AnyElement, App, ClickEvent, ClipboardItem, FontWeight, InteractiveElement,
    IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window,
};

use crate::localization;
use crate::ui::control_styles::ControlStyle;
use crate::ui::icons::IconName;
use crate::ui::primitives::{
    status_badge::render_state_badge, Button, ContextMenu, ContextMenuItem, ContextMenuItemDisplay,
    ContextMenuScope, Label, LabelVariant,
};
use crate::ui::shells::queue_now_playing::{render_queue_cuelist, QueueNowPlayingSlots};
use crate::ui::tokens::{color, FontSize, SemanticColor, Size, Spacing};
use crate::view_models::queue_now_playing::{CueMoveTarget, QueueNowPlayingPageVm};
use crate::view_models::show::{
    EventActionDisplay, EventControlDisplay, EventControlIntent, EventSectionDisplay,
    PublisherActionDisplay, PublisherSectionDisplay, PublisherServiceDisplay, PublisherServiceRole,
    ShowCardDisplay, ShowCardKind, ShowItemBadge, ShowPanelActionDisplay, ShowPanelChromeDisplay,
    ShowPanelMode, ShowPanelPlacement, ShowPlayer, ShowPlayerDisplay, SourceReadinessActionDisplay,
    SourceSectionDisplay, StreamActionDisplay, StreamSectionDisplay,
};

use crate::view_models::show::studio::{StudioItemDisplay, StudioShowAction, StudioShowDisplay};
use crate::view_models::startup::StartupAvailability;
type StudioFeedHandler = Rc<dyn Fn(Option<String>, &mut Window, &mut App)>;
type StudioActionHandler = Rc<dyn Fn(StudioShowAction, Option<String>, &mut Window, &mut App)>;

type EventSelectHandler = Rc<dyn Fn(String, &mut Window, &mut App)>;
type PlayerSelectHandler = Rc<dyn Fn(ShowPlayer, &mut Window, &mut App)>;

type EventControlHandler = Rc<dyn Fn(EventControlIntent, &ClickEvent, &mut Window, &mut App)>;
type PanelClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;
type PublisherClickHandler =
    Rc<dyn Fn(PublisherServiceRole, &ClickEvent, &mut Window, &mut App) + 'static>;

/// Display inputs for the Show side panel.
#[derive(Clone, Debug, PartialEq)]
#[must_use]
pub(crate) struct ShowDetailPanelDisplay {
    /// Current panel mode.
    pub(crate) panel_mode: ShowPanelMode,
    /// Whether the trailing panel is open.
    pub(crate) panel_open: bool,
    /// Panel placement supplied by the view model.
    pub(crate) panel_placement: ShowPanelPlacement,
    /// Display-ready panel chrome actions.
    pub(crate) panel_chrome: ShowPanelChromeDisplay,
    /// Queue display used by cuelist mode.
    pub(crate) queue: QueueNowPlayingPageVm,
    /// Source detail display, when available.
    pub(crate) source: Option<SourceSectionDisplay>,
    /// Live Metadata detail display, when available.
    pub(crate) publisher: Option<PublisherSectionDisplay>,
    /// Stream detail display, when available.
    pub(crate) stream: Option<StreamSectionDisplay>,
    pub(crate) show_information_on: bool,
    pub(crate) failure_card: Option<ShowCardKind>,
    pub(crate) failure_text: Option<String>,
    pub(crate) card_status: Option<ShowCardDisplay>,
}

/// Callback slots for the Show side panel.
#[derive(Clone, Default)]
#[must_use]
pub(crate) struct ShowDetailPanelSlots {
    studio_feed: Option<StudioFeedHandler>,
    studio_action: Option<StudioActionHandler>,
    queue: QueueNowPlayingSlots,
    open_panel: Option<PanelClickHandler>,
    close_panel: Option<PanelClickHandler>,
    show_cuelist: Option<PanelClickHandler>,
    open_readiness: Option<PanelClickHandler>,
    change_stream: Option<PanelClickHandler>,
    publisher_start: Option<PublisherClickHandler>,
    publisher_stop: Option<PublisherClickHandler>,
    publisher_reset: Option<PublisherClickHandler>,
    publisher_open_logs: Option<PublisherClickHandler>,
    event_select: Option<EventSelectHandler>,
    event_logs: Option<PanelClickHandler>,
    event_control: Option<EventControlHandler>,
    stream_connect: Option<PanelClickHandler>,
    stream_disconnect: Option<PanelClickHandler>,
    toggle_show_information: Option<PanelClickHandler>,
    select_player: Option<PlayerSelectHandler>,
    select_instance: Option<EventSelectHandler>,
    make_instance: Option<PanelClickHandler>,
    dj_grants: Option<PanelClickHandler>,
    retry_show: Option<PanelClickHandler>,
}

impl ShowDetailPanelSlots {
    pub(crate) fn on_studio_feed(
        mut self,
        handler: impl Fn(Option<String>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.studio_feed = Some(Rc::new(handler));
        self
    }
    pub(crate) fn on_studio_action(
        mut self,
        handler: impl Fn(StudioShowAction, Option<String>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.studio_action = Some(Rc::new(handler));
        self
    }

    pub(crate) fn on_select_cue_entry(
        mut self,
        handler: impl Fn(i64, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.queue = self.queue.on_select_entry(handler);
        self
    }
    pub(crate) fn on_move_cue_entry(
        mut self,
        handler: impl Fn(i64, CueMoveTarget, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.queue = self.queue.on_move_entry(handler);
        self
    }
    pub(crate) fn on_clear_cue(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.queue = self.queue.on_clear(handler);
        self
    }
    pub(crate) fn on_select_event(
        mut self,
        handler: impl Fn(String, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.event_select = Some(Rc::new(handler));
        self
    }
    pub(crate) fn on_open_event_logs(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.event_logs = Some(Rc::new(handler));
        self
    }
    pub(crate) fn on_event_control(
        mut self,
        handler: impl Fn(EventControlIntent, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.event_control = Some(Rc::new(handler));
        self
    }

    /// Creates empty side-panel slots.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Supplies the panel-open callback.
    pub(crate) fn on_open_panel(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.open_panel = Some(Rc::new(handler));
        self
    }

    /// Supplies the panel-close callback.
    pub(crate) fn on_close_panel(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.close_panel = Some(Rc::new(handler));
        self
    }

    /// Supplies the callback that returns detail mode to the cuelist.
    pub(crate) fn on_show_cuelist(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.show_cuelist = Some(Rc::new(handler));
        self
    }

    /// Supplies the Source readiness open callback.
    pub(crate) fn on_open_broadcast_readiness(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.open_readiness = Some(Rc::new(handler));
        self
    }

    /// Supplies the Stream "Change" callback.
    pub(crate) fn on_change_stream(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.change_stream = Some(Rc::new(handler));
        self
    }

    /// Supplies the publisher service start callback.
    pub(crate) fn on_start_publisher_service(
        mut self,
        handler: impl Fn(PublisherServiceRole, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.publisher_start = Some(Rc::new(handler));
        self
    }

    /// Supplies the publisher service stop callback.
    pub(crate) fn on_stop_publisher_service(
        mut self,
        handler: impl Fn(PublisherServiceRole, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.publisher_stop = Some(Rc::new(handler));
        self
    }

    /// Supplies the publisher service reset callback.
    pub(crate) fn on_reset_publisher_service(
        mut self,
        handler: impl Fn(PublisherServiceRole, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.publisher_reset = Some(Rc::new(handler));
        self
    }

    /// Supplies the publisher log open callback.
    pub(crate) fn on_open_publisher_logs(
        mut self,
        handler: impl Fn(PublisherServiceRole, &ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.publisher_open_logs = Some(Rc::new(handler));
        self
    }

    /// Supplies the stream connect callback.
    pub(crate) fn on_connect_stream(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.stream_connect = Some(Rc::new(handler));
        self
    }

    /// Supplies the stream disconnect callback.
    pub(crate) fn on_disconnect_stream(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.stream_disconnect = Some(Rc::new(handler));
        self
    }

    pub(crate) fn on_toggle_show_information(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.toggle_show_information = Some(Rc::new(handler));
        self
    }

    /// Supplies the player selection (ADR 0111 Decision 6).
    pub(crate) fn on_select_player(
        mut self,
        handler: impl Fn(ShowPlayer, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.select_player = Some(Rc::new(handler));
        self
    }

    /// Supplies the show instance selection (ADR 0111 Decision 6).
    pub(crate) fn on_select_show_instance(
        mut self,
        handler: impl Fn(String, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.select_instance = Some(Rc::new(handler));
        self
    }

    /// Supplies the action "Make show instance" (ADR 0111 Decision 3).
    pub(crate) fn on_make_instance(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.make_instance = Some(Rc::new(handler));
        self
    }

    pub(crate) fn on_dj_grants(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.dj_grants = Some(Rc::new(handler));
        self
    }

    pub(crate) fn on_retry_show(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.retry_show = Some(Rc::new(handler));
        self
    }
}

/// Collapsible trailing panel for Show cuelist and card detail.
#[derive(IntoElement)]
#[must_use]
pub(crate) struct ShowDetailPanel {
    display: ShowDetailPanelDisplay,
    slots: ShowDetailPanelSlots,
}

struct ShowDetailSections {
    source: Option<SourceSectionDisplay>,
    publisher: Option<PublisherSectionDisplay>,
    stream: Option<StreamSectionDisplay>,
}

#[derive(Clone)]
struct ShowDetailStatus {
    show_information_on: bool,
    failure_card: Option<ShowCardKind>,
    failure_text: Option<String>,
    card_status: Option<ShowCardDisplay>,
}

impl ShowDetailPanel {
    /// Creates a Show detail panel.
    pub(crate) fn new(display: ShowDetailPanelDisplay, slots: ShowDetailPanelSlots) -> Self {
        Self { display, slots }
    }
}

impl RenderOnce for ShowDetailPanel {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let slots = self.slots;
        let ShowDetailPanelDisplay {
            panel_mode,
            panel_open,
            panel_placement,
            panel_chrome,
            queue,
            source,
            publisher,
            stream,
            show_information_on,
            failure_card,
            failure_text,
            card_status,
        } = self.display;
        let sections = ShowDetailSections {
            source,
            publisher,
            stream,
        };

        if !panel_open {
            return render_closed_panel(panel_chrome.open_panel, &slots, cx).into_any_element();
        }

        div()
            .id("show-detail-panel")
            .debug_selector(|| "show-detail-panel".to_owned())
            .when(panel_placement == ShowPanelPlacement::Beside, |el| {
                el.h_full()
                    .w(Size::ColumnRegular.scaled(cx))
                    .min_w(Size::ColumnShort.scaled(cx))
                    .flex_shrink_0()
                    .border_l_1()
            })
            .when(panel_placement == ShowPanelPlacement::Below, |el| {
                el.w_full()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .border_t_1()
            })
            .flex()
            .flex_col()
            .min_h_0()
            .border_color(color(cx, SemanticColor::Separator))
            .bg(color(cx, SemanticColor::GroupBackground))
            .child(render_panel_header(panel_mode, panel_chrome, &slots, cx))
            .child(render_panel_body(
                panel_mode,
                queue,
                sections,
                ShowDetailStatus {
                    show_information_on,
                    failure_card,
                    failure_text,
                    card_status,
                },
                &slots,
                cx,
            ))
            .into_any_element()
    }
}

fn render_closed_panel(
    open_panel: ShowPanelActionDisplay,
    slots: &ShowDetailPanelSlots,
    cx: &App,
) -> impl IntoElement {
    // A layout child, never absolute. An overlaid rail clips the card beneath it.
    div()
        .id("show-detail-panel")
        .h_full()
        .w(Size::MinHitTarget.scaled(cx))
        .flex()
        .flex_col()
        .flex_shrink_0()
        .items_center()
        .border_l_1()
        .border_color(color(cx, SemanticColor::Separator))
        .bg(color(cx, SemanticColor::GroupBackground))
        .pt(Spacing::XS.scaled(cx))
        .child(panel_icon_button(
            open_panel,
            IconName::ChevronLeft,
            slots.open_panel.clone(),
        ))
}

fn render_panel_header(
    panel_mode: ShowPanelMode,
    panel_chrome: ShowPanelChromeDisplay,
    slots: &ShowDetailPanelSlots,
    cx: &App,
) -> impl IntoElement {
    div()
        .id("show-detail-panel-header")
        .flex()
        .flex_row()
        .items_center()
        .justify_between()
        .gap(Spacing::SM.scaled(cx))
        .flex_shrink_0()
        .px(Spacing::MD.scaled(cx))
        .py(Spacing::SM.scaled(cx))
        .border_b_1()
        .border_color(color(cx, SemanticColor::Separator))
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(Spacing::XS.scaled(cx))
                .min_w_0()
                .when(matches!(panel_mode, ShowPanelMode::Detail(_)), |el| {
                    el.child(panel_label_button(
                        panel_chrome.show_cuelist,
                        IconName::Back,
                        slots.show_cuelist.clone(),
                    ))
                })
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .text_size(FontSize::Headline.scaled(cx))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(color(cx, SemanticColor::Label))
                        .child(SharedString::from(panel_mode.title())),
                ),
        )
        .child(panel_icon_button(
            panel_chrome.close_panel,
            IconName::ChevronRight,
            slots.close_panel.clone(),
        ))
}

fn render_panel_body(
    panel_mode: ShowPanelMode,
    queue: QueueNowPlayingPageVm,
    sections: ShowDetailSections,
    status: ShowDetailStatus,
    slots: &ShowDetailPanelSlots,
    cx: &App,
) -> AnyElement {
    match panel_mode {
        ShowPanelMode::Cuelist => div()
            .id("show-detail-panel-cuelist")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(render_queue_cuelist(queue, slots.queue.clone()))
            .into_any_element(),
        ShowPanelMode::Detail(kind) => div()
            .id("show-detail-panel-detail")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_y_scroll()
            .child(render_card_detail(kind, sections, status, slots, cx))
            .into_any_element(),
    }
}

fn render_card_detail(
    kind: ShowCardKind,
    sections: ShowDetailSections,
    status: ShowDetailStatus,
    slots: &ShowDetailPanelSlots,
    cx: &App,
) -> AnyElement {
    let mut detail = match kind {
        ShowCardKind::Source => sections.source.map_or_else(
            || render_missing_detail(kind, cx),
            |section| render_source_detail(section, slots, cx).into_any_element(),
        ),
        ShowCardKind::LiveMetadata => sections.publisher.map_or_else(
            || render_missing_detail(kind, cx),
            |section| {
                render_publisher_detail(section, status.show_information_on, slots, cx)
                    .into_any_element()
            },
        ),
        ShowCardKind::Stream => sections.stream.map_or_else(
            || render_missing_detail(kind, cx),
            |section| render_stream_detail(section, slots, cx).into_any_element(),
        ),
    };
    if let Some(card_status) = status
        .card_status
        .filter(|card_status| card_status.kind == kind)
    {
        let summary = detail_status_summary(card_status.primary, card_status.secondary);
        detail = div()
            .flex()
            .flex_col()
            .min_w_0()
            .child(
                div()
                    .px(Spacing::MD.scaled(cx))
                    .pt(Spacing::MD.scaled(cx))
                    .child(render_detail_row(
                        localization::label("show-detail-status"),
                        card_status.state_label,
                        Some(summary),
                        cx,
                    )),
            )
            .child(detail)
            .into_any_element();
    }
    if status.failure_card == Some(kind) {
        if let Some(message) = status.failure_text {
            let handler = slots.retry_show.clone();
            detail = div()
                .flex()
                .flex_col()
                .gap(Spacing::SM.scaled(cx))
                .child(
                    Label::new(message)
                        .variant(LabelVariant::Caption)
                        .color(SemanticColor::DangerLabel),
                )
                .child(
                    Button::plain("show-try-again")
                        .label(localization::label("show-go-retry"))
                        .on_click(move |event, window, app| {
                            if let Some(handler) = &handler {
                                handler(event, window, app);
                            }
                        }),
                )
                .child(detail)
                .into_any_element();
        }
    }
    detail
}

fn detail_status_summary(primary: String, secondary: String) -> String {
    match (primary.is_empty(), secondary.is_empty()) {
        (true, _) => secondary,
        (false, true) => primary,
        (false, false) => localization::message(
            "show-detail-status-summary",
            &[("primary", primary.into()), ("secondary", secondary.into())],
        ),
    }
}

fn render_source_detail(
    section: SourceSectionDisplay,
    slots: &ShowDetailPanelSlots,
    cx: &App,
) -> impl IntoElement {
    let mut detail = detail_stack(cx)
        .child(render_detail_row(
            localization::label("show-source-host"),
            section.host_name,
            Some(section.summary),
            cx,
        ))
        .child(render_detail_row(
            localization::label("show-source-reachability"),
            section.reachability.label,
            Some(section.reachability.detail.to_owned()),
            cx,
        ));
    if let Some(player) = section.player {
        detail = detail.child(render_player_setting(player, slots, cx));
    }
    let cuelist = slots.show_cuelist.clone();
    detail = detail.child(
        Button::plain("show-open-playlists")
            .label(localization::label("show-source-open-playlists"))
            .on_click(move |event, window, app| {
                if let Some(handler) = &cuelist {
                    handler(event, window, app);
                }
            }),
    );

    detail = if let Some(readiness) = section.readiness {
        detail
            .child(render_detail_row(
                localization::label("show-source-readiness"),
                readiness.count_label,
                Some(readiness.detail),
                cx,
            ))
            .child(render_controls(
                vec![
                    source_action_button(readiness.action, slots.open_readiness.clone())
                        .into_any_element(),
                ],
                cx,
            ))
    } else {
        detail.child(render_detail_row(
            localization::label("show-source-readiness"),
            localization::label("show-page-unchecked"),
            Some(localization::label("show-source-no-snapshot").to_owned()),
            cx,
        ))
    };

    detail
}

/// The visible label and the accessible name of one show instance choice.
fn instance_menu_labels(name: &str, private: bool) -> (String, String) {
    let args = [("instance", name.into())];
    if private {
        (
            localization::message("show-instance-picker-private", &args),
            localization::message("show-instance-picker-private-accessible", &args),
        )
    } else {
        (
            name.to_owned(),
            localization::message("show-instance-picker-choice-accessible", &args),
        )
    }
}

/// The player setting and the show instance picker (ADR 0111 Decisions 4 and 6).
fn render_player_setting(
    player: ShowPlayerDisplay,
    slots: &ShowDetailPanelSlots,
    cx: &App,
) -> impl IntoElement {
    let mut player_menu = ContextMenu::new(
        "show-player-picker",
        ContextMenuScope::WorkspaceFrame,
        localization::label("show-player-picker-accessible"),
    )
    .trigger_label(localization::message(
        "show-player-picker",
        &[("player", player.player.label().into())],
    ))
    .trigger_icon(IconName::ChevronDown);
    for choice in [ShowPlayer::HitIt, ShowPlayer::Mixxx] {
        let handler = slots.select_player.clone();
        player_menu = player_menu.item(
            ContextMenuItem::new(ContextMenuItemDisplay {
                id: SharedString::from(format!("show-player-{}", choice.label())),
                label: choice.label().into(),
                a11y_label: localization::message(
                    "show-player-choice-accessible",
                    &[("player", choice.label().into())],
                )
                .into(),
                destructive: false,
                disabled: false,
            })
            .on_select(move |window, cx| {
                if let Some(handler) = &handler {
                    handler(choice, window, cx);
                }
            }),
        );
    }
    let selected = player.options.iter().find(|option| option.selected);
    let instance_label = selected.map_or_else(
        || localization::label("show-instance-picker-empty").to_owned(),
        |option| {
            localization::message(
                "show-instance-picker",
                &[("instance", option.name.as_str().into())],
            )
        },
    );
    let mut instance_menu = ContextMenu::new(
        "show-instance-picker",
        ContextMenuScope::WorkspaceFrame,
        localization::label("show-instance-picker-accessible"),
    )
    .trigger_label(instance_label)
    .truncate_trigger_label()
    .trigger_icon(IconName::ChevronDown);
    for option in player.options {
        let handler = slots.select_instance.clone();
        let name = option.name.clone();
        let (label, a11y_label) = instance_menu_labels(&name, option.private);
        instance_menu = instance_menu.item(
            ContextMenuItem::new(ContextMenuItemDisplay {
                id: SharedString::from(format!("show-instance-{}", option.name)),
                a11y_label: a11y_label.into(),
                label: label.into(),
                destructive: false,
                disabled: false,
            })
            .on_select(move |window, cx| {
                if let Some(handler) = &handler {
                    handler(name.clone(), window, cx);
                }
            }),
        );
    }
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .gap(Spacing::XS.scaled(cx))
        .child(render_controls(
            vec![
                player_menu.into_any_element(),
                div()
                    .min_w_0()
                    .max_w_full()
                    .child(instance_menu)
                    .into_any_element(),
            ],
            cx,
        ))
        .child(compact_detail(player.instance_text, cx))
        .children(
            player
                .mixxx_note
                .map(|note| compact_detail(note.to_owned(), cx)),
        )
        .children(player.refusal.map(|text| {
            Label::new(text)
                .variant(LabelVariant::Caption)
                .color(SemanticColor::DangerLabel)
        }))
}

fn render_publisher_detail(
    section: PublisherSectionDisplay,
    show_information_on: bool,
    slots: &ShowDetailPanelSlots,
    cx: &App,
) -> impl IntoElement {
    let mut detail = detail_stack(cx);
    let handler = slots.toggle_show_information.clone();
    detail = detail.child(
        Button::plain("show-information-switch")
            .label(if show_information_on {
                localization::label("show-information-turn-off")
            } else {
                localization::label("show-information-turn-on")
            })
            .on_click(move |event, window, app| {
                if let Some(handler) = &handler {
                    handler(event, window, app);
                }
            }),
    );
    if section.make_instance_available {
        let make_instance = slots.make_instance.clone();
        detail = detail.child(
            Button::plain("show-make-instance")
                .label(localization::label("show-instance-make"))
                .on_click(move |event, window, app| {
                    if let Some(handler) = &make_instance {
                        handler(event, window, app);
                    }
                }),
        );
    }
    for line in &section.instances {
        let mut row = detail_stack(cx).child(compact_detail(line.text(), cx));
        if let Some(action) = section.dj_grants.as_ref().filter(|_| {
            section
                .stop_confirmation
                .as_ref()
                .is_some_and(|station| station.instance == line.name)
        }) {
            let handler = slots.dj_grants.clone();
            row = row.child(
                Button::plain(action.id.clone())
                    .label(action.label)
                    .a11y_label(action.a11y_label.clone())
                    .disabled(action.disabled())
                    .on_click(move |event, window, cx| {
                        if let Some(handler) = &handler {
                            handler(event, window, cx);
                        }
                    }),
            );
        }
        detail = detail.child(row);
    }
    if let Some(text) = section.service_refusal.clone() {
        detail = detail.child(
            Label::new(text)
                .variant(LabelVariant::Caption)
                .color(SemanticColor::DangerLabel),
        );
    }
    if let Some(event) = section.event {
        detail = detail.child(render_event_detail(event, slots, cx));
    }
    if let Some(studio) = section.studio {
        detail = detail.child(render_studio_show(studio, slots, cx));
    }
    for service in section.services {
        detail = detail.child(render_publisher_service(service, slots, cx));
    }

    detail
}

fn render_publisher_service(
    service: PublisherServiceDisplay,
    slots: &ShowDetailPanelSlots,
    cx: &App,
) -> impl IntoElement {
    let PublisherServiceDisplay {
        role,
        id,
        label,
        unit_name,
        badge,
        state: _,
        actions,
        logs,
    } = service;

    div()
        .id(SharedString::from(id))
        .flex()
        .flex_col()
        .gap(Spacing::XS.scaled(cx))
        .py(Spacing::SM.scaled(cx))
        .border_t_1()
        .border_color(color(cx, SemanticColor::Separator))
        .child(render_item_header(label, badge, None, cx))
        .child(compact_detail(unit_name, cx))
        .child(render_controls(
            vec![
                publisher_action_button(
                    actions.start,
                    ControlStyle::CompactAction,
                    role,
                    slots.publisher_start.clone(),
                )
                .into_any_element(),
                publisher_action_button(
                    actions.stop,
                    ControlStyle::CompactAction,
                    role,
                    slots.publisher_stop.clone(),
                )
                .into_any_element(),
                publisher_action_button(
                    actions.reset,
                    ControlStyle::CompactAction,
                    role,
                    slots.publisher_reset.clone(),
                )
                .into_any_element(),
                publisher_action_button(
                    logs.action,
                    ControlStyle::RowAction,
                    role,
                    slots.publisher_open_logs.clone(),
                )
                .into_any_element(),
            ],
            cx,
        ))
}

fn render_item_header(
    label: &'static str,
    badge: ShowItemBadge,
    activity: Option<&'static str>,
    cx: &App,
) -> impl IntoElement {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(Spacing::SM.scaled(cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_size(FontSize::Body.scaled(cx))
                .font_weight(FontWeight::MEDIUM)
                .child(label),
        )
        .children(activity.map(|text| {
            compact_detail(text.to_owned(), cx)
                .flex_shrink_0()
                .whitespace_nowrap()
        }))
        .child(render_state_badge(badge.label.to_owned(), badge.kind, cx))
}

fn compact_detail(text: String, cx: &App) -> gpui::Div {
    div()
        .min_w_0()
        .text_size(FontSize::Micro.scaled(cx))
        .text_color(color(cx, SemanticColor::SecondaryLabel))
        .child(SharedString::from(text))
}

/// The role of an event control by its typed intent: a command that
/// creates, replaces, attaches or detaches is `CompactAction` (musicindex
/// ADR 0042 R-ACT-4). Other intents keep `RowAction`.
fn event_control_style(intent: EventControlIntent) -> ControlStyle {
    match intent {
        EventControlIntent::Create
        | EventControlIntent::Replace
        | EventControlIntent::Attach
        | EventControlIntent::Detach => ControlStyle::CompactAction,
        EventControlIntent::AddReserved
        | EventControlIntent::Check
        | EventControlIntent::ReadTargets
        | EventControlIntent::Refresh
        | EventControlIntent::CopyFeedTag => ControlStyle::RowAction,
    }
}

fn event_handler(
    intent: EventControlIntent,
    slots: &ShowDetailPanelSlots,
) -> Option<PanelClickHandler> {
    slots.event_control.clone().map(|handler| {
        Rc::new(
            move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                handler(intent, event, window, cx);
            },
        ) as PanelClickHandler
    })
}

fn event_menu_item(
    control: EventControlDisplay,
    slots: &ShowDetailPanelSlots,
    feed_tag: Option<String>,
) -> ContextMenuItem {
    let disabled = control.action.disabled();
    let display = ContextMenuItemDisplay {
        id: control.action.id.into(),
        label: control.action.label.into(),
        a11y_label: control.action.a11y_label.into(),
        destructive: false,
        disabled,
    };
    let handler = event_handler(control.intent, slots);
    ContextMenuItem::new(display).on_select(move |window, cx| {
        if control.intent == EventControlIntent::CopyFeedTag {
            if let Some(tag) = &feed_tag {
                cx.write_to_clipboard(ClipboardItem::new_string(tag.clone()));
            }
        } else if let Some(handler) = &handler {
            handler(&ClickEvent::default(), window, cx);
        }
    })
}

pub(crate) fn render_event_detail(
    section: EventSectionDisplay,
    slots: &ShowDetailPanelSlots,
    cx: &App,
) -> impl IntoElement {
    let picker_disabled = section.picker.availability.disabled();
    let mut picker = ContextMenu::new(
        "show-event-picker",
        ContextMenuScope::WorkspaceFrame,
        section.picker.a11y_label,
    )
    .trigger_label(section.picker.label)
    .trigger_icon(IconName::ChevronDown)
    .disabled(picker_disabled);
    for entry in section.picker.entries {
        let handler = slots.event_select.clone();
        picker = picker.item(
            ContextMenuItem::new(ContextMenuItemDisplay {
                id: SharedString::from(entry.event_id.clone()),
                label: entry.label.into(),
                a11y_label: entry.a11y_label.into(),
                destructive: false,
                disabled: picker_disabled,
            })
            .description(entry.detail)
            .on_select(move |window, cx| {
                if let Some(handler) = &handler {
                    handler(entry.event_id.clone(), window, cx);
                }
            }),
        );
    }
    let overflow = ContextMenu::new(
        "show-event-actions",
        ContextMenuScope::WorkspaceFrame,
        localization::label("show-event-more-accessible"),
    )
    .trigger_label(localization::label("show-event-more"))
    .items(
        section
            .overflow
            .into_iter()
            .map(|control| event_menu_item(control, slots, section.feed_tag.clone())),
    );
    let mut controls = Vec::new();
    if let Some(primary) = section.primary {
        controls.push(
            event_action_button(
                primary.action,
                event_control_style(primary.intent),
                event_handler(primary.intent, slots),
            )
            .into_any_element(),
        );
    }
    controls.push(
        event_action_button(
            section.logs,
            ControlStyle::RowAction,
            slots.event_logs.clone(),
        )
        .into_any_element(),
    );
    controls.push(
        event_action_button(
            section.actions.add_reserved,
            ControlStyle::RowAction,
            event_handler(EventControlIntent::AddReserved, slots),
        )
        .into_any_element(),
    );
    controls.push(overflow.into_any_element());
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .gap(Spacing::XS.scaled(cx))
        .child(render_item_header(
            localization::label("show-event-title"),
            section.badge,
            section.activity,
            cx,
        ))
        .child(picker)
        .children(section.event.kind.map(|kind| {
            compact_detail(
                localization::message("show-event-kind", &[("kind", kind.label().into())]),
                cx,
            )
        }))
        .child(render_controls(controls, cx))
        .children(section.hint.map(|hint| compact_detail(hint, cx)))
        .children(section.instance_notice.map(|text| {
            Label::new(text)
                .variant(LabelVariant::Caption)
                .color(SemanticColor::DangerLabel)
        }))
}

fn render_stream_detail(
    section: StreamSectionDisplay,
    slots: &ShowDetailPanelSlots,
    cx: &App,
) -> impl IntoElement {
    let mut detail = detail_stack(cx)
        .child(render_detail_row(
            localization::label("show-stream-server"),
            section.server_label,
            None,
            cx,
        ))
        .child(render_detail_row(
            localization::label("show-stream-connection"),
            section.connection.label,
            Some(section.connection.detail.to_owned()),
            cx,
        ))
        .child(render_detail_row(
            localization::label("show-stream-signal"),
            section.signal.label,
            Some(section.signal.detail.to_owned()),
            cx,
        ))
        .child(render_detail_row(
            localization::label("show-stream-recording-field"),
            section.recording.label,
            Some(section.recording.detail.to_owned()),
            cx,
        ))
        .child(render_detail_row(
            localization::label("show-stream-listeners"),
            section.listeners.label,
            Some(section.listeners.detail.to_owned()),
            cx,
        ));

    if let Some(elapsed) = section.recording.elapsed_label {
        detail = detail.child(render_detail_row(
            localization::label("show-stream-recording-elapsed"),
            elapsed,
            None,
            cx,
        ));
    }
    if let Some(path) = section.recording.path {
        detail = detail.child(render_detail_row(
            localization::label("show-stream-recording-file"),
            path,
            None,
            cx,
        ));
    }
    if let Some(song) = section.encoder_song {
        detail = detail.child(render_detail_row(
            localization::label("show-stream-encoder-song"),
            song,
            None,
            cx,
        ));
    }
    if let Some(elapsed) = section.stream_elapsed_label {
        detail = detail.child(render_detail_row(
            localization::label("show-stream-elapsed"),
            elapsed,
            None,
            cx,
        ));
    }
    let mut controls = vec![Button::plain("show-stream-change")
        .label(localization::label("show-stream-change"))
        .on_click({
            let handler = slots.change_stream.clone();
            move |event, window, app| {
                if let Some(handler) = &handler {
                    handler(event, window, app);
                }
            }
        })
        .into_any_element()];
    if let Some(actions) = section.actions {
        controls.push(
            stream_action_button(actions.connect, slots.stream_connect.clone()).into_any_element(),
        );
        controls.push(
            stream_action_button(actions.disconnect, slots.stream_disconnect.clone())
                .into_any_element(),
        );
    }
    detail = detail.child(render_controls(controls, cx));

    detail
}

fn render_missing_detail(kind: ShowCardKind, cx: &App) -> AnyElement {
    detail_stack(cx)
        .child(render_detail_row(
            kind.title(),
            localization::label("show-detail-missing"),
            Some(localization::label("show-detail-no-data").to_owned()),
            cx,
        ))
        .into_any_element()
}

fn detail_stack(cx: &App) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .p(Spacing::MD.scaled(cx))
        .gap(Spacing::SM.scaled(cx))
}

fn render_detail_row(
    label: &'static str,
    value: impl Into<SharedString>,
    detail: Option<String>,
    cx: &App,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .gap(Spacing::XXS.scaled(cx))
        .child(
            div()
                .text_size(FontSize::Micro.scaled(cx))
                .font_weight(FontWeight::MEDIUM)
                .text_color(color(cx, SemanticColor::TertiaryLabel))
                .child(SharedString::from(label)),
        )
        .child(
            div()
                .overflow_hidden()
                .text_size(FontSize::Body.scaled(cx))
                .text_color(color(cx, SemanticColor::Label))
                .child(value.into()),
        )
        .when_some(detail, |el, detail| {
            el.child(
                div()
                    .min_w_0()
                    .text_size(FontSize::Micro.scaled(cx))
                    .text_color(color(cx, SemanticColor::SecondaryLabel))
                    .child(SharedString::from(detail)),
            )
        })
}

fn render_controls(controls: Vec<AnyElement>, cx: &App) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .min_w_0()
        .items_center()
        .gap(Spacing::SM.scaled(cx))
        .flex_wrap()
        .children(controls)
}

fn panel_icon_button(
    display: ShowPanelActionDisplay,
    icon: IconName,
    handler: Option<PanelClickHandler>,
) -> Button {
    let disabled = display.disabled() || handler.is_none();
    let mut button = Button::styled(display.id, ControlStyle::ToolbarIcon)
        .leading_icon(icon)
        .a11y_label(display.a11y_label)
        .tooltip(display.a11y_label)
        .disabled(disabled);

    if !disabled {
        if let Some(handler) = handler {
            button = button.on_click(move |event, window, cx| {
                handler(event, window, cx);
            });
        }
    }

    button
}

fn panel_label_button(
    display: ShowPanelActionDisplay,
    icon: IconName,
    handler: Option<PanelClickHandler>,
) -> Button {
    let disabled = display.disabled() || handler.is_none();
    let mut button = Button::styled(display.id, ControlStyle::RowAction)
        .leading_icon(icon)
        .label(display.label)
        .a11y_label(display.a11y_label)
        .tooltip(display.a11y_label)
        .disabled(disabled);

    if !disabled {
        if let Some(handler) = handler {
            button = button.on_click(move |event, window, cx| {
                handler(event, window, cx);
            });
        }
    }

    button
}

fn source_action_button(
    display: SourceReadinessActionDisplay,
    handler: Option<PanelClickHandler>,
) -> Button {
    let style = ControlStyle::RowAction;
    let disabled = display.disabled() || handler.is_none();
    detail_action_button(
        display.id,
        style,
        display.label,
        display.a11y_label,
        disabled,
        handler,
    )
}

fn event_action_button(
    display: EventActionDisplay,
    style: ControlStyle,
    handler: Option<PanelClickHandler>,
) -> Button {
    let disabled = display.disabled() || handler.is_none();
    detail_action_button(
        display.id,
        style,
        display.label,
        display.a11y_label,
        disabled,
        handler,
    )
}

fn stream_action_button(
    display: StreamActionDisplay,
    handler: Option<PanelClickHandler>,
) -> Button {
    let style = ControlStyle::CompactAction;
    let disabled = display.disabled() || handler.is_none();
    detail_action_button(
        display.id,
        style,
        display.label,
        display.a11y_label,
        disabled,
        handler,
    )
}

fn publisher_action_button(
    display: PublisherActionDisplay,
    style: ControlStyle,
    role: PublisherServiceRole,
    handler: Option<PublisherClickHandler>,
) -> Button {
    let disabled = display.disabled() || handler.is_none();
    let mut button = Button::styled(SharedString::from(display.id), style)
        .label(display.label)
        .a11y_label(display.a11y_label.clone())
        .tooltip(display.a11y_label)
        .disabled(disabled);

    if !disabled {
        if let Some(handler) = handler {
            button = button.on_click(move |event, window, cx| {
                handler(role, event, window, cx);
            });
        }
    }

    button
}

fn detail_action_button(
    id: impl Into<gpui::ElementId>,
    style: ControlStyle,
    label: &'static str,
    a11y_label: String,
    disabled: bool,
    handler: Option<PanelClickHandler>,
) -> Button {
    let mut button = Button::styled(id, style)
        .label(label)
        .a11y_label(a11y_label.clone())
        .tooltip(a11y_label)
        .disabled(disabled);

    if !disabled {
        if let Some(handler) = handler {
            button = button.on_click(move |event, window, cx| {
                handler(event, window, cx);
            });
        }
    }

    button
}

/// The show feed and live item precede the services (ADR 0123 Decision 6).
pub(crate) fn render_studio_show(
    display: StudioShowDisplay,
    slots: &ShowDetailPanelSlots,
    cx: &App,
) -> impl IntoElement {
    let information_state = display.information_state();
    let mut menu = ContextMenu::new(
        "studio-show-feed",
        ContextMenuScope::WorkspaceFrame,
        StudioShowDisplay::show_feed(),
    )
    .trigger_label(display.feed_label.clone())
    .truncate_trigger_label()
    .trigger_icon(IconName::ChevronDown);
    for (guid, name) in display.feeds {
        let handler = slots.studio_feed.clone();
        menu = menu.item(
            ContextMenuItem::new(ContextMenuItemDisplay {
                id: format!("studio-feed-{}", guid.as_deref().unwrap_or("none")).into(),
                label: name.clone().into(),
                a11y_label: name.into(),
                destructive: false,
                disabled: display.feed_available != StartupAvailability::Available,
            })
            .on_select(move |window, cx| {
                if let Some(handler) = &handler {
                    handler(guid.clone(), window, cx);
                }
            }),
        );
    }
    let mut row = div()
        .flex()
        .flex_col()
        .min_w_0()
        .gap(Spacing::SM.scaled(cx))
        .child(menu);
    if let Some(refusal) = display.refusal {
        row = row.child(compact_detail(refusal, cx));
    }
    if display.working {
        row = row.child(compact_detail(
            crate::view_models::show::studio::StudioSettingsVm::working().into(),
            cx,
        ));
    }
    if display.feed_guid.is_none() {
        return row;
    }
    row = row
        .child(render_detail_row(
            StudioShowDisplay::show_information(),
            information_state,
            display.information_error,
            cx,
        ))
        .child(studio_action_controls(
            display.information_actions,
            None,
            slots,
            cx,
        ));
    row = row.child(render_detail_row(
        StudioShowDisplay::live_item(),
        display.feed,
        Some(display.read_time),
        cx,
    ));
    let guid = display.current.as_ref().map(|item| item.guid.clone());
    if let Some(item) = display.current {
        row = row.child(studio_item_text(&item, cx));
    }
    row.child(studio_action_controls(
        display.actions,
        guid.as_deref(),
        slots,
        cx,
    ))
}

fn studio_item_text(item: &StudioItemDisplay, cx: &App) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .gap(Spacing::XS.scaled(cx))
        .child(Label::new(item.title.clone()).variant(LabelVariant::Body))
        .child(compact_detail(
            format!("{} · {}", item.status, item.start),
            cx,
        ))
}

fn studio_action_controls(
    actions: Vec<(StudioShowAction, StartupAvailability)>,
    guid: Option<&str>,
    slots: &ShowDetailPanelSlots,
    cx: &App,
) -> impl IntoElement {
    let controls = actions
        .into_iter()
        .map(|(action, available)| {
            let handler = slots.studio_action.clone();
            let guid = guid.map(str::to_owned);
            Button::styled(
                SharedString::from(format!(
                    "studio-{:?}-{}",
                    action,
                    guid.as_deref().unwrap_or("current")
                )),
                if action == StudioShowAction::Delete {
                    ControlStyle::Destructive
                } else if action.is_main() {
                    ControlStyle::Primary
                } else {
                    ControlStyle::Neutral
                },
            )
            .label(action.label())
            .a11y_label(action.label())
            .disabled(available != StartupAvailability::Available)
            .on_activate(move |window, cx| {
                if let Some(handler) = &handler {
                    handler(action, guid.clone(), window, cx);
                }
            })
            .into_any_element()
        })
        .collect();
    render_controls(controls, cx)
}

pub(crate) fn render_studio_all(
    display: StudioShowDisplay,
    slots: &ShowDetailPanelSlots,
    cx: &App,
) -> impl IntoElement {
    let mut list = div()
        .flex()
        .flex_col()
        .min_w_0()
        .gap(Spacing::MD.scaled(cx))
        .child(compact_detail(display.feed, cx))
        .child(compact_detail(display.read_time, cx))
        .child(studio_action_controls(
            vec![(StudioShowAction::Refresh, display.feed_available)],
            None,
            slots,
            cx,
        ));
    if display.working {
        list = list.child(compact_detail(
            crate::view_models::show::studio::StudioSettingsVm::working().into(),
            cx,
        ));
    }
    for item in display.items {
        list = list.child(
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .gap(Spacing::SM.scaled(cx))
                .child(studio_item_text(&item, cx))
                .child(compact_detail(item.event.clone(), cx))
                .child(studio_action_controls(
                    item.actions,
                    Some(&item.guid),
                    slots,
                    cx,
                )),
        );
    }
    list
}

/// The list sheet uses the same row controls as the Show panel (ADR 0123 Decision 6).
pub(crate) fn studio_all_dialog(
    dialog: gpui_component::dialog::Dialog,
    display: StudioShowDisplay,
    slots: &ShowDetailPanelSlots,
    cx: &App,
) -> gpui_component::dialog::Dialog {
    #[cfg(test)]
    let dialog = dialog.child(crate::ui::primitives::fit_probe::panel_probe(
        "studio-all-panel",
        crate::ui::primitives::fit_probe::PanelBorder::Dialog,
    ));
    let body = div()
        .id("studio-all-items")
        .max_h(Size::ColumnTall.scaled(cx))
        .min_w_0()
        .overflow_y_scroll()
        .child(render_studio_all(display, slots, cx));
    #[cfg(test)]
    let body = crate::ui::primitives::fit_probe::overlay_layer("scope-dialog-studio-all", body);
    dialog.title(StudioShowDisplay::all_title()).child(body)
}

#[cfg(test)]
mod tests {
    use super::{detail_status_summary, instance_menu_labels};

    #[test]
    fn adr_0162_card_status_summary_formats_each_detail_form() {
        for (primary, secondary, expected) in [
            ("", "", ""),
            ("Ready", "", "Ready"),
            ("", "Active", "Active"),
            ("Ready", "Active", "Ready · Active"),
        ] {
            assert_eq!(
                detail_status_summary(primary.to_owned(), secondary.to_owned()),
                expected
            );
        }
    }

    #[test]
    fn adr_0162_instance_options_name_each_kind() {
        assert_eq!(
            instance_menu_labels("main", false),
            ("main".to_owned(), "Select instance main".to_owned()),
        );
        assert_eq!(
            instance_menu_labels("mixxx", true),
            (
                "mixxx (private instance)".to_owned(),
                "Select instance mixxx (private instance)".to_owned()
            ),
        );
    }
}
