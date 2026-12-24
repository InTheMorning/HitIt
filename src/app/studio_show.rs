//! Show feed and live item commands (ADR 0123 Decisions 4 to 6 and 11).

#![warn(clippy::pedantic)]

use gpui::{AppContext, Context, Window};
use gpui_component::WindowExt;

use crate::broadcast::studio::{ShowStatus, StudioCommand, StudioReply, StudioReportAction};
use crate::localization::{label, message};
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
    pub(super) grant_id: i64,
    pub(super) feed: String,
    pub(super) title: String,
    pub(super) action: StudioReportAction,
    pub(super) write: bool,
    pub(super) status: Option<(crate::view_models::show::studio::StudioStatusChange, bool)>,
    pub(super) show_value: Option<super::studio_show_value::ShowValueSave>,
    pub(super) editor: Option<gpui::Entity<super::studio_edit::StudioEditDialog>>,
}

impl TopApp {
    pub(super) fn run_studio_status_step(&mut self, status: ShowStatus, cx: &mut Context<Self>) {
        let change = self
            .event_section_input
            .as_ref()
            .and_then(|input| input.selected_event.as_ref())
            .and_then(|event| {
                self.studio_show
                    .status_change(&self.studio_settings, event, status)
            });
        let Some(change) = change else {
            self.advance_on_air(None, Ok(()), cx);
            return;
        };
        let owner = cx.weak_entity();
        cx.defer(move |cx| {
            if let Some(handle) = cx.windows().first().copied() {
                let _ = handle.update(cx, |_, window, cx| {
                    let _ = owner.update(cx, |this, cx| {
                        this.submit_studio_status(change, true, window, cx);
                    });
                });
            }
        });
    }

    fn submit_studio_status(
        &mut self,
        change: crate::view_models::show::studio::StudioStatusChange,
        sequence: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let command = change.command();
        let request = StudioShowRequest {
            grant_id: change.grant_id,
            feed: change.feed.clone(),
            title: change.title.clone(),
            action: if change.status == ShowStatus::Live {
                StudioReportAction::Start
            } else {
                StudioReportAction::End
            },
            write: true,
            editor: None,
            show_value: None,
            status: Some((change, sequence)),
        };
        self.submit_studio_request(command, Some(request), window, cx);
    }

    pub(super) fn schedule_studio_replace(
        &mut self,
        old: &crate::view_models::show::EventSelectionInput,
        new: &crate::view_models::show::EventSelectionInput,
        cx: &mut Context<Self>,
    ) {
        let Some(feed_guid) = &old.show_feed_guid else {
            return;
        };
        let Some(grant) = self
            .studio_settings
            .feeds
            .iter()
            .find(|feed| feed.feed_guid.as_ref() == Some(feed_guid))
        else {
            self.record_studio_show_report(
                message("studio-no-grant", &[("feed", feed_guid.as_str().into())]),
                std::time::SystemTime::now(),
                cx,
            );
            return;
        };
        let values = crate::view_models::show::studio_edit::event_values;
        let (Ok(old), Ok(new)) = (values(old), values(new)) else {
            return;
        };
        let command = StudioCommand::ReplaceLiveValues {
            grant_id: grant.grant_id,
            old,
            new,
        };
        let request = StudioShowRequest {
            grant_id: grant.grant_id,
            feed: feed_name(grant),
            title: label("studio-replace-report-title").into(),
            action: StudioReportAction::Replace,
            write: true,
            editor: None,
            show_value: None,
            status: None,
        };
        let owner = cx.weak_entity();
        cx.defer(move |cx| {
            if let Some(handle) = cx.windows().first().copied() {
                let _ = handle.update(cx, |_, window, cx| {
                    let _ = owner.update(cx, |this, cx| {
                        this.submit_studio_request(command, Some(request), window, cx);
                    });
                });
            }
        });
    }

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
                this.reproject_show_page_from_current_queue();
                this.schedule_studio_show_read(cx);
                cx.notify();
            },
            |this, error, cx| {
                this.record_studio_show_report(
                    message(
                        "studio-show-feed-store-failed",
                        &[("error", error.to_string().into())],
                    ),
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
            let message = show_report(
                &guid,
                live_item_list_title(),
                StudioReportAction::Refresh,
                &Err(failure),
                at,
            );
            self.record_studio_show_report(message, at, cx);
            return;
        };
        let request = StudioShowRequest {
            grant_id: grant.grant_id,
            feed: feed_name(grant),
            title: live_item_list_title().into(),
            action: StudioReportAction::Refresh,
            write: false,
            editor: None,
            show_value: None,
            status: None,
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
        self.apply_studio_show_value(&request, result, cx);
        if let Some(editor) = &request.editor {
            if let Ok(StudioReply::Operations {
                created_guid: Some(guid),
                ..
            }) = result
            {
                editor.update(cx, |editor, _| editor.vm.created_guid = Some(guid.clone()));
            }
            let failure = match result {
                Err(failure) => Some(failure.clone()),
                Ok(StudioReply::Operations {
                    results: operations,
                    ..
                }) => operations
                    .iter()
                    .find_map(|operation| operation.result.as_ref().err().cloned()),
                _ => None,
            };
            if let Some(failure) = failure {
                editor.update(cx, |editor, _| editor.vm.apply_failure(&failure));
                self.focus_studio_edit_error(editor, window, cx);
            } else if self.studio_edit.as_ref() == Some(editor) {
                self.studio_edit = None;
                window.close_dialog(cx);
            }
        }
        if let Ok(StudioReply::Operations {
            results: operations,
            ..
        }) = result
        {
            for operation in operations {
                let outcome = operation.result.clone().map(|()| {
                    StudioReply::Written(crate::broadcast::studio::WriteResult::default())
                });
                self.record_studio_show_report(
                    show_report(
                        &request.feed,
                        &operation.title,
                        operation.action,
                        &outcome,
                        operation.at,
                    ),
                    operation.at,
                    cx,
                );
            }
        }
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
        let status = request.status.clone();
        let read_grant = request.grant_id;
        if request.write {
            // Read the same feed after each write, even if the selected event changed.
            let read = StudioShowRequest {
                title: live_item_list_title().into(),
                action: StudioReportAction::Refresh,
                write: false,
                editor: None,
                show_value: None,
                status: None,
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
        self.finish_studio_status(status, result, cx);
        self.reproject_show_page_from_current_queue();
        self.sync_studio_all(cx);
        cx.refresh_windows();
    }

    fn finish_studio_status(
        &mut self,
        status: Option<(crate::view_models::show::studio::StudioStatusChange, bool)>,
        result: &StudioResult,
        cx: &mut Context<Self>,
    ) {
        if let Some((change, _)) = &status {
            self.studio_show.record_status_result(change, result);
        }
        if let Some((change, sequence)) = status {
            if sequence {
                let expected = if change.status == ShowStatus::Live {
                    self.on_air_sequence
                        .as_ref()
                        .and_then(crate::view_models::show::OnAirSequence::next_step)
                        == Some(crate::view_models::show::OnAirStep::StartStudioLiveItem)
                } else {
                    self.end_show_sequence
                        .as_ref()
                        .and_then(crate::view_models::show::EndShowSequence::next_step)
                        == Some(crate::view_models::show::EndShowStep::EndStudioLiveItem)
                };
                if expected {
                    self.advance_on_air(
                        None,
                        result.as_ref().map(|_| ()).map_err(|failure| {
                            crate::view_models::show::studio::failure_words(
                                failure,
                                &change.feed,
                                &change.title,
                            )
                        }),
                        cx,
                    );
                }
            }
        }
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

    pub(super) fn record_studio_show_report(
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
        if action != StudioShowAction::RetryStatus
            && !actions.contains(&(action, StartupAvailability::Available))
        {
            return;
        }
        if action == StudioShowAction::RetryStatus {
            if display
                .information_actions
                .contains(&(action, StartupAvailability::Available))
            {
                if let Some((change, _)) = &self.studio_show.status_retry {
                    self.submit_studio_status(change.clone(), false, window, cx);
                }
            }
            return;
        }
        match action {
            StudioShowAction::RetryStatus => unreachable!(),
            StudioShowAction::Prepare | StudioShowAction::Edit => {
                self.open_studio_edit(
                    if action == StudioShowAction::Edit {
                        guid
                    } else {
                        None
                    },
                    window,
                    cx,
                );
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
            action: match action {
                StudioShowAction::Start => StudioReportAction::StartFromDialog,
                StudioShowAction::End => StudioReportAction::EndFromDialog,
                StudioShowAction::Delete => StudioReportAction::Delete,
                _ => return,
            },
            write: true,
            editor: None,
            show_value: None,
            status: None,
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
        window.open_dialog(cx, move |dialog, window, cx| {
            let dialog = dialog.w(crate::ui::layouts::sheet_width(
                crate::ui::layouts::DIALOG_WIDTH,
                window.viewport_size().width,
            ));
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

fn live_item_list_title() -> &'static str {
    label("studio-items-report-title")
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
                label("studio-event-registry-open-failed").into(),
            )
        })?;
        let stored =
            crate::db::set_broadcast_event_show_feed(&conn, &self.event_id, self.guid.as_deref())
                .map_err(|error| crate::application::CommandError::Query(error.to_string()))?;
        if !stored {
            return Err(crate::application::CommandError::Query(
                label("studio-event-registry-event-missing").into(),
            ));
        }
        Ok(crate::application::CommandOutcome::without_events(()))
    }
}
