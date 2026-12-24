//! Edit sheet wiring through the Studio worker (ADR 0123 Decisions 5, 7 and 10).

use gpui::{AppContext, Context, Entity, Window};
use gpui_component::input::{InputEvent, InputState};

use super::{studio_show::StudioShowRequest, TopApp};
use crate::broadcast::studio::StudioReportAction;
use crate::localization::message;
use crate::ui::composites::confirmation_dialog::{
    open_confirmation_dialog_from, ConfirmationDialogCheck, ConfirmationDialogDisplay,
    ConfirmationDialogField, ConfirmationDialogForm, ConfirmationDialogFormAction,
    ConfirmationDialogFormRow, ConfirmationDialogHandlers, ConfirmationDialogReadOnly,
};
use crate::ui::primitives::CheckboxState;
use crate::view_models::show::studio_edit::{self, StudioEditVm};
use crate::view_models::startup::StartupAvailability;

pub(super) struct StudioEditDialog {
    pub(super) vm: StudioEditVm,
    fields: Vec<Option<Entity<InputState>>>,
    time_fields: Vec<Entity<InputState>>,
    song_part: Entity<InputState>,
    recipients: Vec<Vec<Entity<InputState>>>,
    subscriptions: Vec<gpui::Subscription>,
    grant_id: i64,
    feed: String,
    event_id: String,
}

impl TopApp {
    pub(super) fn open_studio_edit(
        &mut self,
        guid: Option<&str>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(feed_guid) = self
            .event_section_input
            .as_ref()
            .and_then(|input| input.selected_event.as_ref())
            .and_then(|event| event.show_feed_guid.clone())
        else {
            return;
        };
        let command = super::studio_show_value::ReadSongPart {
            conn: std::sync::Arc::clone(&self.conn),
            feed_guid: feed_guid.clone(),
        };
        let guid = guid.map(str::to_owned);
        let owner = cx.weak_entity();
        crate::presentation::present_command(
            &self.command_runner,
            command,
            crate::application::CommandContext::next(),
            cx,
            move |_, part, cx| {
                cx.defer(move |cx| {
                    if let Some(handle) = cx.windows().first().copied() {
                        let _ = handle.update(cx, |_, window, cx| {
                            let _ = owner.update(cx, |this, cx| {
                                if this
                                    .event_section_input
                                    .as_ref()
                                    .and_then(|input| input.selected_event.as_ref())
                                    .and_then(|event| event.show_feed_guid.as_ref())
                                    == Some(&feed_guid)
                                {
                                    this.open_studio_edit_with_part(
                                        guid.as_deref(),
                                        part,
                                        window,
                                        cx,
                                    );
                                }
                            });
                        });
                    }
                });
            },
            |this, error, cx| {
                this.record_studio_show_report(
                    message(
                        "studio-song-part-read-failed",
                        &[("error", error.to_string().into())],
                    ),
                    std::time::SystemTime::now(),
                    cx,
                );
            },
        );
    }

    pub(super) fn open_studio_edit_with_part(
        &mut self,
        guid: Option<&str>,
        song_part: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.studio_settings.running {
            return;
        }
        let Some(event) = self
            .event_section_input
            .as_ref()
            .and_then(|input| input.selected_event.as_ref())
        else {
            return;
        };
        let Some(grant) =
            self.studio_settings.feeds.iter().find(|feed| {
                feed.feed_guid == event.show_feed_guid && event.show_feed_guid.is_some()
            })
        else {
            return;
        };
        let items = if self.studio_show.grant_id == Some(grant.grant_id) {
            self.studio_show.items.as_slice()
        } else {
            &[]
        };
        let editing = guid.and_then(|guid| items.iter().find(|item| item.guid == guid));
        if guid.is_some() && editing.is_none() {
            return;
        }
        let vm = match StudioEditVm::new(
            event,
            items,
            editing,
            studio_edit::StudioEditDefaults {
                now: chrono::Utc::now(),
                song_part,
            },
        ) {
            Ok(vm) => vm,
            Err(message) => {
                self.record_studio_show_report(message, std::time::SystemTime::now(), cx);
                return;
            }
        };
        let event_id = event.event_id.clone();
        let grant_id = grant.grant_id;
        let feed = crate::view_models::show::studio::feed_name(grant);
        let fields: Vec<_> = vm
            .values
            .iter()
            .enumerate()
            .map(|(index, value)| (!matches!(index, 3 | 4)).then(|| new_input(value, window, cx)))
            .collect();
        let time_fields: Vec<_> = vm
            .time_fields
            .iter()
            .map(|value| new_input(value, window, cx))
            .collect();
        let song_part = new_input(&vm.song_part, window, cx);
        let state = cx.new(|_| StudioEditDialog {
            song_part: song_part.clone(),
            vm,
            fields: fields.clone(),
            time_fields: time_fields.clone(),
            recipients: Vec::new(),
            subscriptions: Vec::new(),
            grant_id,
            feed,
            event_id,
        });
        self.studio_edit = Some(state.clone());
        Self::subscribe_studio_edit_fields(&state, &fields, window, cx);
        Self::subscribe_studio_time_fields(&state, &time_fields, window, cx);
        let subscription = cx.subscribe_in(&song_part, window, |this, input, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                let value = input.read(cx).value().to_string();
                if let Some(editor) = &this.studio_edit {
                    editor.update(cx, |editor, _| {
                        if editor.vm.controls_available() == StartupAvailability::Available {
                            editor.vm.song_part = value;
                        }
                    });
                    cx.refresh_windows();
                }
            }
        });
        state.update(cx, |editor, _| editor.subscriptions.push(subscription));
        self.build_studio_recipient_inputs(window, cx);
        Self::show_studio_edit_dialog(state, window, cx);
    }

    fn show_studio_edit_dialog(
        state: Entity<StudioEditDialog>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let cancel = cx.weak_entity();
        let save = cx.weak_entity();
        let choice = cx.weak_entity();
        let action = cx.weak_entity();
        open_confirmation_dialog_from(
            window,
            cx,
            false,
            move |cx| edit_display(state.read(cx)),
            ConfirmationDialogHandlers::new(
                move |_, cx| {
                    let _ = cancel.update(cx, |this, _| this.studio_edit = None);
                },
                move |window, cx| {
                    let _ = save.update(cx, |this, cx| this.save_studio_edit(window, cx));
                },
            )
            .with_check_handler(move |check, _, cx| {
                let _ = choice.update(cx, |this, cx| {
                    if let Some(editor) = &this.studio_edit {
                        editor.update(cx, |editor, _| {
                            if editor.vm.controls_available() == StartupAvailability::Available {
                                editor.vm.feed_payments =
                                    check.id.as_ref() == "studio-feed-payments";
                            }
                        });
                        cx.refresh_windows();
                    }
                });
            })
            .with_form_action_handler(move |form_action, window, cx| {
                let _ = action.update(cx, |this, cx| {
                    this.studio_recipient_action(&form_action.id, window, cx);
                });
            }),
        );
    }

    fn subscribe_studio_edit_fields(
        state: &Entity<StudioEditDialog>,
        fields: &[Option<Entity<InputState>>],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for (index, input) in fields.iter().enumerate() {
            let Some(input) = input else {
                continue;
            };
            let subscription = cx.subscribe_in(input, window, move |this, input, event, _, cx| {
                if let Some(editor) = &this.studio_edit {
                    let value = input.read(cx).value().to_string();
                    editor.update(cx, |editor, _| match event {
                        InputEvent::Change => {
                            editor.vm.required[index].on_change(&value);
                            editor.vm.errors[index] = None;
                            editor.vm.values[index] = value;
                        }
                        InputEvent::Blur => editor.vm.required[index].on_blur(&value),
                        _ => {}
                    });
                    cx.refresh_windows();
                }
            });
            state.update(cx, |editor, _| editor.subscriptions.push(subscription));
        }
    }

    fn subscribe_studio_time_fields(
        state: &Entity<StudioEditDialog>,
        fields: &[Entity<InputState>],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for (index, input) in fields.iter().enumerate() {
            let subscription =
                cx.subscribe_in(input, window, move |this, input, event, window, cx| {
                    if !matches!(event, InputEvent::Change | InputEvent::Blur) {
                        return;
                    }
                    let Some(editor) = this.studio_edit.clone() else {
                        return;
                    };
                    let value = input.read(cx).value().to_string();
                    editor.update(cx, |editor, _| match event {
                        InputEvent::Change => editor.vm.edit_time_field(index, value),
                        InputEvent::Blur => editor.vm.blur_time_field(index),
                        _ => {}
                    });
                    sync_time_inputs(&editor, window, cx);
                    cx.refresh_windows();
                });
            state.update(cx, |editor, _| editor.subscriptions.push(subscription));
        }
    }

    fn build_studio_recipient_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.studio_edit.clone() else {
            return;
        };
        let recipients = state.read(cx).vm.recipients.clone();
        let mut inputs = Vec::new();
        for (index, recipient) in recipients.iter().enumerate() {
            let values = [&recipient.name, &recipient.address, &recipient.split];
            let mut row = Vec::new();
            for (field, value) in values.into_iter().enumerate() {
                let input = new_input(value.as_deref().unwrap_or_default(), window, cx);
                let subscription =
                    cx.subscribe_in(&input, window, move |this, input, event, _, cx| {
                        if !matches!(event, InputEvent::Change | InputEvent::Blur) {
                            return;
                        }
                        if let Some(editor) = &this.studio_edit {
                            let value = input.read(cx).value().to_string();
                            editor.update(cx, |editor, _| {
                                if let Some(states) = editor.vm.recipient_required.get_mut(index) {
                                    match event {
                                        InputEvent::Change => states[field].on_change(&value),
                                        InputEvent::Blur => states[field].on_blur(&value),
                                        _ => {}
                                    }
                                }
                                if !matches!(event, InputEvent::Change) {
                                    return;
                                }
                                if let Some(recipient) = editor.vm.recipients.get_mut(index) {
                                    let target = match field {
                                        0 => &mut recipient.name,
                                        1 => &mut recipient.address,
                                        _ => &mut recipient.split,
                                    };
                                    *target = (!value.trim().is_empty()).then_some(value);
                                    recipient.recipient_type = recipient
                                        .address
                                        .as_deref()
                                        .and_then(studio_edit::recipient_type)
                                        .map(str::to_owned);
                                    editor.vm.message = None;
                                    editor.vm.payment_error = None;
                                }
                            });
                            cx.refresh_windows();
                        }
                    });
                state.update(cx, |editor, _| editor.subscriptions.push(subscription));
                row.push(input);
            }
            inputs.push(row);
        }
        state.update(cx, |editor, _| editor.recipients = inputs);
    }

    fn studio_recipient_action(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.studio_edit.clone() else {
            return;
        };
        if editor.read(cx).vm.controls_available() != StartupAvailability::Available {
            return;
        }
        if editor.update(cx, |editor, _| editor.vm.step_time(id)) {
            sync_time_inputs(&editor, window, cx);
            cx.refresh_windows();
            return;
        }
        editor.update(cx, |editor, _| {
            if id == "studio-add-recipient" {
                editor.vm.add_recipient();
            } else if let Some(index) = id
                .strip_prefix("studio-remove-recipient-")
                .and_then(|s| s.parse::<usize>().ok())
            {
                editor.vm.remove_recipient(index);
            }
            // Keep the field subscriptions. Create the recipient subscriptions again.
            editor
                .subscriptions
                .truncate(studio_edit::FIELD_COUNT - 2 + 4 + 1);
        });
        self.build_studio_recipient_inputs(window, cx);
        cx.refresh_windows();
    }

    pub(super) fn sync_studio_edit_activity(&self, cx: &mut Context<Self>) {
        if let Some(editor) = &self.studio_edit {
            editor.update(cx, |editor, _| {
                editor.vm.worker_busy = self.studio_settings.running;
            });
        }
    }

    pub(super) fn focus_studio_edit_error(
        &self,
        editor: &Entity<StudioEditDialog>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.studio_edit.as_ref() != Some(editor) {
            return;
        }
        let state = editor.read(cx);
        if let Some(index) = (0..4).find(|&index| state.vm.time_field_error(index).is_some()) {
            let input = state.time_fields[index].clone();
            input.update(cx, |input, cx| input.focus(window, cx));
        } else if state.vm.song_part_error().is_some() {
            let input = state.song_part.clone();
            input.update(cx, |input, cx| input.focus(window, cx));
        } else if let Some(index) = state.vm.errors.iter().position(Option::is_some) {
            if let Some(input) = state.fields[index].clone() {
                input.update(cx, |input, cx| input.focus(window, cx));
            }
        }
    }

    fn save_studio_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.studio_settings.running {
            return;
        }
        let Some(editor) = self.studio_edit.clone() else {
            return;
        };
        let state = editor.read(cx);
        let valid = self
            .event_section_input
            .as_ref()
            .and_then(|input| input.selected_event.as_ref())
            .is_some_and(|event| {
                event.event_id == state.event_id
                    && self.studio_settings.feeds.iter().any(|feed| {
                        feed.grant_id == state.grant_id && feed.feed_guid == event.show_feed_guid
                    })
            });
        if !valid {
            editor.update(cx, |editor, _| {
                editor.vm.message = Some(studio_edit::subject_changed().into());
            });
            cx.refresh_windows();
            return;
        }
        let host = match self.broadcast.selected_host() {
            Ok(host) => host.clone(),
            Err(error) => {
                self.record_studio_show_report(
                    message(
                        "studio-publisher-host-selection-failed",
                        &[("error", error.to_string().into())],
                    ),
                    std::time::SystemTime::now(),
                    cx,
                );
                return;
            }
        };
        let state = editor.read(cx);
        let show_value = super::studio_show_value::ShowValueSave {
            host,
            feed_guid: self
                .event_section_input
                .as_ref()
                .and_then(|input| input.selected_event.as_ref())
                .and_then(|event| event.show_feed_guid.clone())
                .unwrap_or_default(),
            live_values: state.vm.live_values.clone(),
            payments: if state.vm.feed_payments {
                None
            } else {
                state
                    .vm
                    .song_part_value()
                    .map(|part| (part, state.vm.show_value_routes()))
            },
        };
        let request = StudioShowRequest {
            grant_id: state.grant_id,
            feed: state.feed.clone(),
            title: state.vm.values[0].clone(),
            action: StudioReportAction::Save,
            write: true,
            editor: Some(editor.clone()),
            show_value: Some(show_value),
            status: None,
        };
        let command = editor.update(cx, |editor, _| editor.vm.command(editor.grant_id));
        if let Some(command) = command {
            self.submit_studio_request(command, Some(request), window, cx);
        } else {
            let first = crate::view_models::form_field::first_missing(
                &studio_edit::labels(),
                &editor.read(cx).vm.values,
            );
            if let Some(index) = first {
                if let Some(input) = editor.read(cx).fields[index].clone() {
                    input.update(cx, |input, cx| input.focus(window, cx));
                }
            } else if (0..4).any(|index| editor.read(cx).vm.time_field_error(index).is_some()) {
                self.focus_studio_edit_error(&editor, window, cx);
            } else if let Some((recipient, field)) = editor.read(cx).vm.first_missing_recipient() {
                let input = editor.read(cx).recipients[recipient][field].clone();
                input.update(cx, |input, cx| input.focus(window, cx));
            }
        }
        cx.refresh_windows();
    }
}

fn sync_time_inputs(
    editor: &Entity<StudioEditDialog>,
    window: &mut Window,
    cx: &mut Context<TopApp>,
) {
    let fields = editor.read(cx).time_fields.clone();
    let values = editor.read(cx).vm.time_fields.clone();
    for (input, value) in fields.iter().zip(values) {
        if input.read(cx).value().as_ref() != value.as_str() {
            input.update(cx, |input, cx| input.set_value(value, window, cx));
        }
    }
}

fn new_input(value: &str, window: &mut Window, cx: &mut Context<TopApp>) -> Entity<InputState> {
    cx.new(|cx| {
        let mut input = InputState::new(window, cx);
        input.set_value(value, window, cx);
        input
    })
}

fn edit_display(editor: &StudioEditDialog) -> ConfirmationDialogDisplay {
    let vm = &editor.vm;
    let mut display = super::studio_settings::dialog_display(
        vm.title(),
        studio_edit::announcement(),
        vm.confirm_label(),
        false,
    );
    display.confirm_state = vm.submit_state();
    let mut rows = Vec::new();
    for (index, label) in studio_edit::labels().into_iter().enumerate() {
        if let Some(input) = &editor.fields[index] {
            rows.push(ConfirmationDialogFormRow::Field(ConfirmationDialogField {
                label,
                input: input.clone(),
                missing: vm.field_missing(index),
                error: vm.field_error(index),
            }));
        } else {
            let offset = if index == 3 { 0 } else { 2 };
            for field in offset..offset + 2 {
                rows.push(ConfirmationDialogFormRow::Field(ConfirmationDialogField {
                    label: StudioEditVm::time_labels()[field].clone(),
                    input: editor.time_fields[field].clone(),
                    missing: false,
                    error: vm.time_field_error(field),
                }));
            }
            rows.push(ConfirmationDialogFormRow::ReadOnly(
                ConfirmationDialogReadOnly {
                    // The date and time fields above carry the required mark.
                    label: crate::view_models::form_field::FormFieldLabel::optional(label.text),
                    text: vm.time_text(index).into(),
                },
            ));
            rows.push(ConfirmationDialogFormRow::Actions(
                vm.time_actions(index)
                    .into_iter()
                    .map(|(id, label, enabled)| ConfirmationDialogFormAction {
                        id: id.into(),
                        label: label.into(),
                        enabled,
                    })
                    .collect(),
            ));
        }
    }
    rows.extend(
        vm.live_value_lines()
            .into_iter()
            .map(|line| ConfirmationDialogFormRow::Note(line.into())),
    );
    rows.extend(payment_rows(editor));
    display.form = Some(ConfirmationDialogForm {
        fields: Vec::new(),
        rows,
        copy_text: None,
        result: vm.message.clone().map(|text| (text.into(), true)),
        keeps_open: true,
        hide_confirm: false,
    });
    display
}

fn payment_rows(editor: &StudioEditDialog) -> Vec<ConfirmationDialogFormRow> {
    let vm = &editor.vm;
    let mut rows = Vec::new();
    rows.push(ConfirmationDialogFormRow::Heading(
        studio_edit::payments().into(),
    ));
    if let Some(error) = &vm.payment_error {
        rows.push(ConfirmationDialogFormRow::Error(error.clone().into()));
    }
    for (id, label, selected) in [
        (
            "studio-feed-payments",
            studio_edit::feed_payments(),
            vm.feed_payments,
        ),
        (
            "studio-show-payments",
            studio_edit::show_payments(),
            !vm.feed_payments,
        ),
    ] {
        rows.push(ConfirmationDialogFormRow::Choice {
            check: ConfirmationDialogCheck {
                id: id.into(),
                a11y_label: label.into(),
                state: if selected {
                    CheckboxState::Checked
                } else {
                    CheckboxState::NotChecked
                },
                focus: None,
            },
            label: label.into(),
        });
    }
    if !vm.feed_payments {
        rows.push(ConfirmationDialogFormRow::Note(
            studio_edit::payment_explanation().into(),
        ));
        let summaries = vm.recipient_summaries();
        for (index, inputs) in editor.recipients.iter().enumerate() {
            for (field, (label, input)) in studio_edit::recipient_labels()
                .into_iter()
                .zip(inputs)
                .enumerate()
            {
                rows.push(ConfirmationDialogFormRow::Field(ConfirmationDialogField {
                    label,
                    input: input.clone(),
                    missing: vm.recipient_missing(index, field),
                    error: vm.recipient_error(index, field),
                }));
            }
            rows.push(ConfirmationDialogFormRow::Note(
                summaries[index].clone().into(),
            ));
            rows.push(ConfirmationDialogFormRow::Action(
                ConfirmationDialogFormAction {
                    id: format!("studio-remove-recipient-{index}").into(),
                    label: studio_edit::remove_recipient().into(),
                    enabled: vm.controls_available() == StartupAvailability::Available,
                },
            ));
        }
        rows.push(ConfirmationDialogFormRow::Action(
            ConfirmationDialogFormAction {
                id: "studio-add-recipient".into(),
                label: studio_edit::add_recipient().into(),
                enabled: vm.controls_available() == StartupAvailability::Available,
            },
        ));
        rows.push(ConfirmationDialogFormRow::FieldWithUnit(
            ConfirmationDialogField {
                label: crate::view_models::form_field::FormFieldLabel::optional(
                    studio_edit::song_part(),
                ),
                input: editor.song_part.clone(),
                missing: false,
                error: vm.song_part_error(),
            },
            studio_edit::song_part_unit().into(),
        ));
        rows.push(ConfirmationDialogFormRow::Note(
            studio_edit::song_part_explanation().into(),
        ));
        if let Some(result) = vm.song_part_result() {
            rows.push(ConfirmationDialogFormRow::Note(result.into()));
        }
    }
    rows
}
