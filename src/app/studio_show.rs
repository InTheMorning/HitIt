//! Show feed and live item commands (ADR 0123 Decisions 4 to 6 and 11).

#![warn(clippy::pedantic)]

use gpui::{AppContext, Context, Window};
use gpui_component::WindowExt;

use crate::broadcast::studio::{ShowStatus, StudioCommand, StudioReply};
use crate::runtime::studio_live_items::StudioResult;
use crate::ui::composites::confirmation_dialog::{
    open_confirmation_dialog, ConfirmationDialogHandlers,
};
use crate::ui::composites::show_detail_panel::{studio_all_dialog, ShowDetailPanelSlots};
use crate::view_models::app_events::{AppEvent, AppEventOwner};
use crate::view_models::show::studio::{
    feed_name, show_confirmation, show_report, StudioShowAction, StudioShowDisplay, StudioShowVm,
};
use crate::view_models::startup::StartupAvailability;

use super::TopApp;

#[derive(Clone)]
pub(super) struct StudioShowRequest {
    grant_id: i64,
    feed: String,
    title: String,
    action: &'static str,
    write: bool,
}

impl TopApp {
    pub(super) fn studio_show_display(&self) -> Option<StudioShowDisplay> {
        let input = self.event_section_input.as_ref()?;
        self.studio_show.display(
            &self.studio_settings,
            input.selected_event.as_ref()?,
            &input.registry.events,
        )
    }

    pub(super) fn select_studio_show_feed(
        &mut self,
        guid: Option<String>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(display) = self.studio_show_display() else {
            return;
        };
        if display.feed_available != StartupAvailability::Available
            || !display.feeds.iter().any(|(id, _)| id == &guid)
        {
            return;
        }
        let Some(event) = self
            .event_section_input
            .as_ref()
            .and_then(|input| input.selected_event.as_ref())
        else {
            return;
        };
        let event_id = event.event_id.clone();
        let command = StoreShowFeed {
            conn: std::sync::Arc::clone(&self.conn),
            event_id: event_id.clone(),
            guid: guid.clone(),
        };
        crate::presentation::present_command(
            &self.command_runner,
            command,
            crate::application::CommandContext::next(),
            cx,
            move |this, (), cx| {
                if let Some(input) = &mut this.event_section_input {
                    if let Some(event) = &mut input.selected_event {
                        if event.event_id == event_id {
                            event.show_feed_guid.clone_from(&guid);
                        }
                    }
                    for row in &mut input.registry.events {
                        if row.event_id == event_id {
                            row.show_feed_guid.clone_from(&guid);
                        }
                    }
                }
                this.studio_show = StudioShowVm::default();
                this.schedule_studio_show_read(cx);
                cx.notify();
            },
            |this, error, cx| {
                this.record_studio_show_report(
                    format!("HitIt could not store the show feed: {error}"),
                    std::time::SystemTime::now(),
                    cx,
                );
            },
        );
        cx.notify();
    }

    pub(super) fn schedule_studio_show_read(&self, cx: &mut Context<Self>) {
        if self.tab != super::AppTab::Show {
            return;
        }
        let owner = cx.weak_entity();
        cx.defer(move |cx| {
            if let Some(handle) = cx.windows().first().copied() {
                let _ = handle.update(cx, |_, window, cx| {
                    let _ = owner.update(cx, |this, cx| this.read_studio_show_items(window, cx));
                });
            }
        });
    }

    pub(super) fn read_studio_show_items(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.studio_settings.running {
            return;
        }
        let Some(display) = self.studio_show_display() else {
            return;
        };
        let Some(guid) = display.feed_guid else {
            return;
        };
        let Some(grant) = self
            .studio_settings
            .feeds
            .iter()
            .find(|feed| feed.feed_guid.as_ref() == Some(&guid))
        else {
            self.studio_show = StudioShowVm::default();
            let at = std::time::SystemTime::now();
            let failure = crate::broadcast::studio::StudioFailure::Refused(
                crate::broadcast::studio::StudioRefusal {
                    code: "no_grant".into(),
                    message: String::new(),
                    field: None,
                },
            );
            let message = show_report(&guid, "Live item list", "Refresh", &Err(failure), at);
            self.record_studio_show_report(message, at, cx);
            return;
        };
        let request = StudioShowRequest {
            grant_id: grant.grant_id,
            feed: feed_name(grant),
            title: "Live item list".into(),
            action: "Refresh",
            write: false,
        };
        self.submit_studio_request(
            StudioCommand::ListLiveItems {
                grant_id: grant.grant_id,
            },
            Some(request),
            window,
            cx,
        );
    }

    pub(super) fn apply_studio_show_result(
        &mut self,
        request: StudioShowRequest,
        result: &StudioResult,
        at: std::time::SystemTime,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.record_studio_show_report(
            show_report(&request.feed, &request.title, request.action, result, at),
            at,
            cx,
        );
        if let Ok(StudioReply::LiveItems(list)) = result {
            self.studio_show.grant_id = Some(request.grant_id);
            self.studio_show.items.clone_from(&list.items);
            self.studio_show.read_at = Some(at);
        }
        let read_grant = request.grant_id;
        if request.write {
            // Read the same feed after each write, even if the selected event changed.
            let read = StudioShowRequest {
                title: "Live item list".into(),
                action: "Refresh",
                write: false,
                ..request
            };
            self.submit_studio_request(
                StudioCommand::ListLiveItems {
                    grant_id: read.grant_id,
                },
                Some(read),
                window,
                cx,
            );
        } else if self
            .studio_show_display()
            .and_then(|display| display.feed_guid)
            .is_some_and(|guid| {
                self.studio_settings.feeds.iter().any(|feed| {
                    feed.feed_guid.as_ref() == Some(&guid) && feed.grant_id != read_grant
                })
            })
        {
            self.read_studio_show_items(window, cx);
        }
        self.sync_studio_all(cx);
        cx.refresh_windows();
    }

    pub(super) fn sync_studio_all(&self, cx: &mut Context<Self>) {
        if let Some(entity) = &self.studio_all {
            let display = self.studio_show_display();
            entity.update(cx, |current, cx| {
                if let Some(display) = display {
                    *current = display;
                } else {
                    current.feed_available = StartupAvailability::Unavailable;
                    for (_, available) in &mut current.actions {
                        *available = StartupAvailability::Unavailable;
                    }
                    for item in &mut current.items {
                        for (_, available) in &mut item.actions {
                            *available = StartupAvailability::Unavailable;
                        }
                    }
                }
                cx.notify();
            });
        }
    }

    fn record_studio_show_report(
        &mut self,
        message: String,
        at: std::time::SystemTime,
        cx: &mut Context<Self>,
    ) {
        let event = AppEvent::at(AppEventOwner::Studio, message, at.into());
        self.app_events.record(event.clone());
        self.library
            .update(cx, |library, cx| library.set_studio_report(Some(event), cx));
    }

    pub(super) fn studio_show_action(
        &mut self,
        action: StudioShowAction,
        guid: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(display) = self.studio_show_display() else {
            return;
        };
        let item = guid.and_then(|guid| display.items.iter().find(|item| item.guid == guid));
        let actions = if guid == display.current.as_ref().map(|item| item.guid.as_str()) {
            &display.actions
        } else {
            item.map_or(&display.actions, |item| &item.actions)
        };
        if !actions.contains(&(action, StartupAvailability::Available)) {
            return;
        }
        match action {
            StudioShowAction::Prepare | StudioShowAction::Edit => {
                // Part 2 of packet d opens the edit sheet.
            }
            StudioShowAction::Refresh => self.read_studio_show_items(window, cx),
            StudioShowAction::All => self.open_studio_all(window, cx),
            StudioShowAction::Start | StudioShowAction::End | StudioShowAction::Delete => {
                if let Some(item) = item {
                    self.confirm_studio_show_action(action, &display, item, window, cx);
                }
            }
        }
    }

    fn confirm_studio_show_action(
        &mut self,
        action: StudioShowAction,
        display: &StudioShowDisplay,
        item: &crate::view_models::show::studio::StudioItemDisplay,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(grant) = self
            .studio_settings
            .feeds
            .iter()
            .find(|feed| feed.feed_guid == display.feed_guid)
        else {
            return;
        };
        let request = StudioShowRequest {
            grant_id: grant.grant_id,
            feed: display.feed.clone(),
            title: item.title.clone(),
            action: action.label(),
            write: true,
        };
        let guid = item.guid.clone();
        let message = show_confirmation(action, &display.feed, item);
        let owner = cx.weak_entity();
        open_confirmation_dialog(
            window,
            cx,
            super::studio_settings::dialog_display(
                action.confirm_label(),
                &message,
                action.confirm_label(),
                action == StudioShowAction::Delete,
            ),
            ConfirmationDialogHandlers::new(
                |_, _| {},
                move |window, cx| {
                    let _ = owner.update(cx, |this, cx| {
                        // Check the latest state before the confirmed write.
                        let Some(display) = this.studio_show_display() else {
                            return;
                        };
                        if this.studio_settings.running
                            || !this.studio_settings.feeds.iter().any(|feed| {
                                feed.feed_guid == display.feed_guid
                                    && feed.grant_id == request.grant_id
                            })
                            || !display.items.iter().any(|item| {
                                item.guid == guid
                                    && (item
                                        .actions
                                        .contains(&(action, StartupAvailability::Available))
                                        || display
                                            .current
                                            .as_ref()
                                            .is_some_and(|current| current.guid == guid)
                                            && display.actions.contains(&(
                                                action,
                                                StartupAvailability::Available,
                                            )))
                            })
                        {
                            return;
                        }
                        let command = match action {
                            StudioShowAction::Delete => StudioCommand::Delete {
                                grant_id: request.grant_id,
                                guid: guid.clone(),
                            },
                            _ => StudioCommand::SetStatus {
                                grant_id: request.grant_id,
                                guid: guid.clone(),
                                status: if action == StudioShowAction::Start {
                                    ShowStatus::Live
                                } else {
                                    ShowStatus::Ended
                                },
                            },
                        };
                        this.submit_studio_request(command, Some(request.clone()), window, cx);
                    });
                },
            ),
        );
    }

    pub(super) fn open_studio_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(display) = self.studio_show_display() else {
            return;
        };
        let state = cx.new(|_| display);
        self.studio_all = Some(state.clone());
        let owner = cx.entity();
        window.open_dialog(cx, move |dialog, _, cx| {
            let display = state.read(cx).clone();
            let action_owner = owner.clone();
            let slots =
                ShowDetailPanelSlots::new().on_studio_action(move |action, guid, window, cx| {
                    action_owner.update(cx, |this, cx| {
                        this.studio_show_action(action, guid.as_deref(), window, cx);
                    });
                });
            studio_all_dialog(dialog, display, &slots, cx)
        });
    }
}

struct StoreShowFeed {
    conn: std::sync::Arc<std::sync::Mutex<rusqlite::Connection>>,
    event_id: String,
    guid: Option<String>,
}

impl crate::application::ApplicationCommand for StoreShowFeed {
    type Output = ();
    fn execute(
        self,
        context: &crate::application::CommandContext,
    ) -> crate::application::CommandResult<()> {
        if context.cancellation().is_cancelled() {
            return Err(crate::application::CommandError::Cancelled);
        }
        let conn = self.conn.lock().map_err(|_| {
            crate::application::CommandError::Query(
                "HitIt could not open the event registry.".into(),
            )
        })?;
        let stored =
            crate::db::set_broadcast_event_show_feed(&conn, &self.event_id, self.guid.as_deref())
                .map_err(|error| crate::application::CommandError::Query(error.to_string()))?;
        if !stored {
            return Err(crate::application::CommandError::Query(
                "The event is no longer in the registry.".into(),
            ));
        }
        Ok(crate::application::CommandOutcome::without_events(()))
    }
}
