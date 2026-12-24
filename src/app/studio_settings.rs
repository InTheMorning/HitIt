//! Settings wiring for Studio pairing and feed reads (ADR 0123 Decisions 2 and 3).

use gpui::{App, AppContext, Context, Entity, IntoElement, ParentElement, Styled, Window};
use gpui_component::{
    input::{InputEvent, InputState},
    WindowExt,
};

use crate::broadcast::studio::{StudioCommand, StudioFailure, StudioReply, StudioService};
use crate::ui::composites::confirmation_dialog::{
    open_confirmation_dialog, open_confirmation_dialog_from, ConfirmationDialogDisplay,
    ConfirmationDialogField, ConfirmationDialogForm, ConfirmationDialogHandlers,
};
use crate::ui::composites::settings::settings_message;
use crate::ui::control_styles::ControlStyle;
use crate::ui::primitives::Button;
use crate::view_models::form_field::FormSubmitState;
use crate::view_models::show::studio::{
    failure_words, StudioConnectionState, StudioPairingDisplay, StudioSettingsAction,
    StudioSettingsVm,
};
use crate::view_models::startup::StartupAvailability;

use super::TopApp;

pub(super) struct StudioPairingDialog {
    input: Entity<InputState>,
    display: Entity<StudioPairingDisplay>,
    connect_again: bool,
    _subscription: gpui::Subscription,
}

pub(super) fn dialog_display(
    title: &str,
    message: &str,
    confirm: &str,
    destructive: bool,
) -> ConfirmationDialogDisplay {
    ConfirmationDialogDisplay {
        title: title.to_owned().into(),
        message: message.to_owned().into(),
        cancel_button_id: "studio-cancel".into(),
        cancel_label: StudioSettingsVm::cancel().into(),
        cancel_a11y_label: StudioSettingsVm::cancel().into(),
        confirm_button_id: "studio-confirm".into(),
        confirm_label: confirm.to_owned().into(),
        confirm_a11y_label: confirm.to_owned().into(),
        destructive,
        selection_error: None,
        confirm_state: FormSubmitState::On,
        items: Vec::new(),
        section: None,
        form: None,
    }
}

impl TopApp {
    pub(super) fn read_studio_feeds(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.studio_settings.running {
            self.submit_studio(StudioCommand::RefreshFeeds, window, cx);
        }
    }

    fn submit_studio(
        &mut self,
        command: StudioCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.submit_studio_request(command, None, window, cx);
    }

    pub(super) fn submit_studio_request(
        &mut self,
        command: StudioCommand,
        show: Option<super::studio_show::StudioShowRequest>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pairing = matches!(command, StudioCommand::Pair { .. });
        let receiver = (|| {
            if self.studio_worker.is_none() {
                let host =
                    self.runtime_host
                        .as_ref()
                        .ok_or_else(|| StudioFailure::LocalFailure {
                            message: "The Studio worker is not available. Open HitIt again.".into(),
                        })?;
                let service = StudioService::new().map_err(|_| StudioFailure::LocalFailure {
                    message: "HitIt could not open the Studio configuration folder.".into(),
                })?;
                let _enter = host.handle().enter();
                self.studio_worker = Some(crate::runtime::studio_live_items::spawn(
                    service,
                    self.command_runner.session(),
                ));
            }
            self.studio_worker
                .as_ref()
                .expect("Studio worker is ready")
                .submit(command)
        })();
        match receiver {
            Ok(receiver) => {
                self.studio_settings.running = true;
                crate::presentation::studio_settings::present(
                    receiver,
                    window,
                    cx,
                    move |this, result, at, window, cx| {
                        this.apply_studio_result(&result, at, pairing, window, cx);
                        if let Some(show) = show {
                            this.apply_studio_show_result(show, &result, at, window, cx);
                        }
                    },
                );
            }
            Err(failure) => {
                let at = std::time::SystemTime::now();
                let result = Err(failure);
                self.apply_studio_result(&result, at, pairing, window, cx);
                if let Some(show) = show {
                    self.apply_studio_show_result(show, &result, at, window, cx);
                }
            }
        }
        self.sync_studio_all(cx);
        self.sync_studio_edit_activity(cx);
        cx.notify();
    }

    fn apply_studio_result(
        &mut self,
        result: &crate::runtime::studio_live_items::StudioResult,
        at: std::time::SystemTime,
        pairing: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.studio_settings.apply(result, at);
        if matches!(
            result,
            Ok(StudioReply::Paired(_) | StudioReply::Disconnected)
        ) {
            self.studio_show = crate::view_models::show::studio::StudioShowVm::default();
        }
        if pairing {
            if let Err(failure) = result {
                self.studio_settings.pairing_error = Some(failure_words(failure, "", ""));
            } else if self.studio_pairing.take().is_some() {
                window.close_dialog(cx);
            }
        }
        if matches!(result, Ok(StudioReply::Disconnected)) {
            let event = crate::view_models::app_events::AppEvent::at(
                crate::view_models::app_events::AppEventOwner::Studio,
                StudioSettingsVm::disconnected(),
                at.into(),
            );
            self.app_events.record(event.clone());
            self.library
                .update(cx, |library, cx| library.set_studio_report(Some(event), cx));
        }
        if matches!(result, Ok(StudioReply::Paired(_))) {
            self.read_studio_feeds(window, cx);
        }
        if matches!(result, Ok(StudioReply::Feeds(_))) && self.tab == super::AppTab::Show {
            self.read_studio_show_items(window, cx);
        }
        self.sync_studio_pairing_display(cx);
        self.sync_studio_edit_activity(cx);
        cx.refresh_windows();
    }

    fn studio_settings_action(
        &mut self,
        action: StudioSettingsAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self
            .studio_settings
            .actions()
            .contains(&(action, StartupAvailability::Available))
        {
            return;
        }
        match action {
            StudioSettingsAction::Connect => self.open_studio_pairing(false, window, cx),
            StudioSettingsAction::Refresh => self.read_studio_feeds(window, cx),
            StudioSettingsAction::ConnectAgain | StudioSettingsAction::Disconnect => {
                let again = action == StudioSettingsAction::ConnectAgain;
                let display = dialog_display(
                    action.label(),
                    if again {
                        StudioSettingsVm::again()
                    } else {
                        StudioSettingsVm::disconnect()
                    },
                    if again {
                        StudioSettingsAction::ConnectAgain.label()
                    } else {
                        StudioSettingsVm::disconnect_button()
                    },
                    !again,
                );
                let owner = cx.weak_entity();
                open_confirmation_dialog(
                    window,
                    cx,
                    display,
                    ConfirmationDialogHandlers::new(
                        |_, _| {},
                        move |window, cx| {
                            let _ = owner.update(cx, |this, cx| {
                                // Open the next sheet after the confirmation closes.
                                if again {
                                    let owner = cx.weak_entity();
                                    window.defer(cx, move |window, cx| {
                                        let _ = owner.update(cx, |this, cx| {
                                            this.open_studio_pairing(true, window, cx);
                                        });
                                    });
                                } else {
                                    this.submit_studio(StudioCommand::Disconnect, window, cx);
                                }
                            });
                        },
                    ),
                );
            }
        }
    }

    pub(super) fn open_studio_pairing(
        &mut self,
        connect_again: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.studio_settings.running {
            return;
        }
        self.studio_settings.pairing_required.reset();
        self.studio_settings.pairing_error = None;
        let input = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            input.set_masked(true, window, cx);
            input
        });
        let subscription = cx.subscribe_in(&input, window, |this, input, event, _, cx| {
            let value = input.read(cx).value();
            match event {
                InputEvent::Blur => this.studio_settings.pairing_required.on_blur(&value),
                InputEvent::Change => {
                    this.studio_settings.pairing_required.on_change(&value);
                    this.studio_settings.pairing_error = None;
                }
                _ => {}
            }
            this.sync_studio_pairing_display(cx);
            cx.notify();
        });
        let display = cx.new(|_| self.studio_settings.pairing_display(""));
        self.studio_pairing = Some(StudioPairingDialog {
            input: input.clone(),
            display: display.clone(),
            connect_again,
            _subscription: subscription,
        });
        let cancel_owner = cx.weak_entity();
        let confirm_owner = cx.weak_entity();
        open_confirmation_dialog_from(
            window,
            cx,
            false,
            move |cx| studio_pairing_display(&input, &display, cx),
            ConfirmationDialogHandlers::new(
                move |_, cx| {
                    let _ = cancel_owner.update(cx, |this, _| this.studio_pairing = None);
                },
                move |window, cx| {
                    let _ = confirm_owner.update(cx, |this, cx| this.connect_studio(window, cx));
                },
            ),
        );
    }

    fn sync_studio_pairing_display(&self, cx: &mut Context<Self>) {
        if let Some(dialog) = &self.studio_pairing {
            let value = dialog.input.read(cx).value();
            let display = self.studio_settings.pairing_display(&value);
            dialog.display.update(cx, |current, cx| {
                *current = display;
                cx.notify();
            });
        }
    }

    fn connect_studio(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = &self.studio_pairing else {
            return;
        };
        let value = dialog.input.read(cx).value();
        let input = dialog.input.clone();
        let command = self.studio_settings.begin_pairing(
            &value,
            dialog.connect_again,
            self.relay_base.clone(),
        );
        if let Some(command) = command {
            self.submit_studio(command, window, cx);
        } else {
            input.update(cx, |input, cx| {
                input.focus(window, cx);
            });
        }
        self.sync_studio_pairing_display(cx);
        cx.refresh_windows();
    }
}

fn studio_pairing_display(
    input: &Entity<InputState>,
    state: &Entity<StudioPairingDisplay>,
    cx: &App,
) -> ConfirmationDialogDisplay {
    let state = state.read(cx);
    let mut display = dialog_display(
        StudioSettingsVm::pair_title(),
        StudioSettingsVm::pair_steps(),
        state.confirm,
        false,
    );
    display.confirm_state = state.submit;
    display.form = Some(ConfirmationDialogForm {
        rows: Vec::new(),
        fields: vec![ConfirmationDialogField {
            error: None,
            label: state.label.clone(),
            input: input.clone(),
            missing: state.missing,
        }],
        copy_text: None,
        result: state.error.clone().map(|error| (error.into(), true)),
        keeps_open: true,
        hide_confirm: false,
    });
    display
}

pub(super) fn render_studio_settings(
    app: &TopApp,
    cx: &mut Context<TopApp>,
) -> Vec<gpui::AnyElement> {
    let vm = &app.studio_settings;
    let mut content = vec![settings_message(vm.connection.words(), cx)];
    for (action, availability) in vm.actions() {
        let owner = cx.weak_entity();
        let style = match action {
            StudioSettingsAction::Connect => ControlStyle::Primary,
            StudioSettingsAction::Disconnect => ControlStyle::Destructive,
            _ => ControlStyle::Neutral,
        };
        content.push(
            gpui::div()
                .flex()
                .child(
                    Button::styled(
                        gpui::SharedString::from(format!("studio-{action:?}")),
                        style,
                    )
                    .label(action.label())
                    .a11y_label(action.label())
                    .disabled(availability != StartupAvailability::Available)
                    .on_activate(move |window, cx| {
                        let _ = owner.update(cx, |this, cx| {
                            this.studio_settings_action(action, window, cx);
                        });
                    }),
                )
                .into_any_element(),
        );
    }
    if vm.running {
        content.push(settings_message(StudioSettingsVm::working(), cx));
    }
    if matches!(vm.connection, StudioConnectionState::Connected { .. }) {
        for line in vm.feed_lines() {
            content.push(settings_message(line, cx));
        }
        if let Some(words) = vm.read_time_words() {
            content.push(settings_message(words, cx));
        }
    }
    if let Some(message) = &vm.message {
        content.push(settings_message(message.clone(), cx));
    }
    content
}
