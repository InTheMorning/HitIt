//! Shared form composition for station grants (ADR 0127 Decision 5).

#![warn(clippy::pedantic)]

use gpui::{App, Entity};
use gpui_component::input::InputState;

use crate::ui::composites::confirmation_dialog::{
    ConfirmationDialogCheck, ConfirmationDialogCopyText, ConfirmationDialogDisplay,
    ConfirmationDialogField, ConfirmationDialogForm, ConfirmationDialogFormAction,
    ConfirmationDialogFormRow as Row,
};
use crate::ui::primitives::CheckboxState;
use crate::view_models::dj_grants::{DjGrantsDisplay, EndTime, IssueForm, TargetState};
use crate::view_models::form_field::FormSubmitState;

pub(crate) fn panel(
    display: &DjGrantsDisplay,
    input: &Entity<InputState>,
    cx: &App,
) -> ConfirmationDialogDisplay {
    let mut rows = Vec::new();
    match &display.targets {
        TargetState::Loading => rows.push(Row::Note("Reading the station targets…".into())),
        TargetState::Failed(error) => rows.push(Row::Error(error.clone().into())),
        TargetState::Empty => rows.push(Row::Note("The station instance has no target.".into())),
        TargetState::Ready { names, selected } => {
            for (index, name) in names.iter().enumerate() {
                if names.len() > 1 {
                    rows.push(choice(format!("target-{index}"), name, name == selected));
                } else {
                    rows.push(Row::Heading(format!("Target: {name}").into()));
                }
            }
        }
    }
    if let Some(form) = &display.form {
        rows.push(Row::Field(ConfirmationDialogField {
            label: IssueForm::label(),
            input: input.clone(),
            missing: form.touched && input.read(cx).value().trim().is_empty(),
            error: None,
        }));
        rows.push(Row::Heading("End time".into()));
        for (index, end) in EndTime::ALL.iter().enumerate() {
            rows.push(choice(
                format!("end-{index}"),
                end.label(),
                *end == form.end,
            ));
        }
    } else {
        for grant in &display.grants {
            rows.push(Row::Heading(grant.label.clone().into()));
            rows.push(Row::Note(
                format!("Issued: {} · End time: {}", grant.issued, grant.expires).into(),
            ));
            rows.push(Row::Action(ConfirmationDialogFormAction {
                id: grant.id.clone().into(),
                label: "Revoke".into(),
                enabled: grant.revoke_enabled,
            }));
        }
        if display.target().is_some() && display.grants.is_empty() && !display.working {
            rows.push(Row::Note("The target has no grants.".into()));
        }
    }
    let enabled = display.issue_enabled();
    let mut result = base(
        if display.form.is_some() {
            "Issue grant"
        } else {
            "DJ grants"
        },
        "",
    );
    result.confirm_label = if display.form.is_some() {
        "Issue grant"
    } else {
        "Issue grant…"
    }
    .into();
    result.confirm_a11y_label = result.confirm_label.clone();
    result.confirm_state = if !enabled {
        FormSubmitState::Disabled
    } else if display.form.is_some() && input.read(cx).value().trim().is_empty() {
        FormSubmitState::LooksOff
    } else {
        FormSubmitState::On
    };
    result.form = Some(ConfirmationDialogForm {
        rows,
        fields: Vec::new(),
        copy_text: display
            .issued_path
            .as_ref()
            .map(|path| ConfirmationDialogCopyText {
                label: "Token file on the publisher host".into(),
                text: path.clone().into(),
                button_id: "grant-copy-path".into(),
                button_label: "Copy path".into(),
                button_a11y_label: "Copy the grant token file path".into(),
                enabled: true,
            }),
        result: if display.working {
            Some(("Working…".into(), false))
        } else {
            display
                .result
                .as_ref()
                .map(|(text, failure)| (text.clone().into(), *failure))
        },
        keeps_open: true,
        hide_confirm: display.target().is_none(),
    });
    result
}

fn choice(id: String, label: &str, selected: bool) -> Row {
    Row::Choice {
        check: ConfirmationDialogCheck {
            focus: None,
            id: id.into(),
            state: if selected {
                CheckboxState::Checked
            } else {
                CheckboxState::NotChecked
            },
            a11y_label: label.to_owned().into(),
        },
        label: label.to_owned().into(),
    }
}

pub(crate) fn revoke(label: &str) -> ConfirmationDialogDisplay {
    let mut display = base(&format!("Revoke grant {label}?"), "The DJ who has this grant can no longer send to the station. HitIt does not delete the token file.");
    display.destructive = true;
    display.confirm_label = "Revoke".into();
    display.confirm_a11y_label = format!("Revoke grant {label}").into();
    display.cancel_label = "Cancel".into();
    display
}

fn base(title: &str, message: &str) -> ConfirmationDialogDisplay {
    ConfirmationDialogDisplay {
        title: title.to_owned().into(),
        message: message.to_owned().into(),
        cancel_button_id: "grant-close".into(),
        cancel_label: "Close".into(),
        cancel_a11y_label: "Close the grant dialog".into(),
        confirm_button_id: "grant-confirm".into(),
        confirm_label: "Issue grant…".into(),
        confirm_a11y_label: "Issue a DJ grant".into(),
        destructive: false,
        selection_error: None,
        confirm_state: FormSubmitState::On,
        form: None,
        section: None,
        items: Vec::new(),
    }
}
