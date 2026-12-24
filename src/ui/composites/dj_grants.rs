//! Shared form composition for station grants (ADR 0127 Decision 5).

#![warn(clippy::pedantic)]

use gpui::{App, Entity};
use gpui_component::input::InputState;

use crate::localization::{label, message};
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
        TargetState::Loading => rows.push(Row::Note(
            label("settings-dj-grants-targets-loading").into(),
        )),
        TargetState::Failed(error) => rows.push(Row::Error(error.clone().into())),
        TargetState::Empty => {
            rows.push(Row::Note(label("settings-dj-grants-targets-empty").into()));
        }
        TargetState::Ready { names, selected } => {
            for (index, name) in names.iter().enumerate() {
                if names.len() > 1 {
                    rows.push(choice(format!("target-{index}"), name, name == selected));
                } else {
                    rows.push(Row::Heading(
                        message(
                            "settings-dj-grants-target",
                            &[("name", name.as_str().into())],
                        )
                        .into(),
                    ));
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
        rows.push(Row::Heading(label("settings-dj-grants-end-time").into()));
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
            rows.push(Row::Note(grant.times().into()));
            rows.push(Row::Action(ConfirmationDialogFormAction {
                id: grant.id.clone().into(),
                label: label("settings-dj-grants-revoke").into(),
                enabled: grant.revoke_enabled,
            }));
        }
        if display.target().is_some() && display.grants.is_empty() && !display.working {
            rows.push(Row::Note(label("settings-dj-grants-list-empty").into()));
        }
    }
    let enabled = display.issue_enabled();
    let (title, confirm) = if display.form.is_some() {
        (
            label("settings-dj-grants-issue-title"),
            label("settings-dj-grants-issue"),
        )
    } else {
        (
            label("settings-dj-grants-title"),
            label("settings-dj-grants-issue-open"),
        )
    };
    let mut result = base(title, "", confirm, confirm, label("show-dialog-close"));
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
                label: label("settings-dj-grants-token-file").into(),
                text: path.clone().into(),
                button_id: "grant-copy-path".into(),
                button_label: label("settings-dj-grants-token-copy").into(),
                button_a11y_label: label("settings-dj-grants-token-copy-accessible").into(),
                enabled: true,
            }),
        result: if display.working {
            Some((label("settings-dj-grants-working").into(), false))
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

pub(crate) fn revoke(grant_label: &str) -> ConfirmationDialogDisplay {
    let values = &[("label", grant_label.into())];
    let mut display = base(
        &message("settings-dj-grants-revoke-title", values),
        label("settings-dj-grants-revoke-description"),
        label("settings-dj-grants-revoke"),
        &message("settings-dj-grants-revoke-accessible", values),
        label("show-dialog-cancel"),
    );
    display.destructive = true;
    display
}

fn base(
    title: &str,
    message: &str,
    confirm_label: &str,
    confirm_a11y_label: &str,
    cancel_label: &str,
) -> ConfirmationDialogDisplay {
    ConfirmationDialogDisplay {
        title: title.to_owned().into(),
        message: message.to_owned().into(),
        cancel_button_id: "grant-close".into(),
        cancel_label: cancel_label.to_owned().into(),
        cancel_a11y_label: label("settings-dj-grants-close-accessible").into(),
        confirm_button_id: "grant-confirm".into(),
        confirm_label: confirm_label.to_owned().into(),
        confirm_a11y_label: confirm_a11y_label.to_owned().into(),
        destructive: false,
        selection_error: None,
        confirm_state: FormSubmitState::On,
        form: None,
        section: None,
        items: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr_0162_grant_revoke_dialog_keeps_both_names_and_the_complete_description() {
        let display = revoke("DJ Sam");
        assert_eq!(display.title.as_ref(), "Revoke grant DJ Sam?");
        assert_eq!(display.confirm_a11y_label.as_ref(), "Revoke grant DJ Sam");
        assert_eq!(display.message.as_ref(), "The DJ who has this grant can no longer send to the station. HitIt does not delete the token file.");
    }
}
