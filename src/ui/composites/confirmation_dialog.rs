//! Confirmation dialog composite for focused, content-affecting choices.
//!
//! The composite owns the app's dialog body contract: token-driven text,
//! shared button primitives, explicit Cancel affordance, and no domain logic.
//! Screens provide display-ready strings and callbacks.
//!
//! The composite also owns the order of the button row and the keyboard of a
//! destructive confirmation (musicindex ADR 0064 R-ACT-8 and R-ACT-9).

#![warn(clippy::pedantic)]

use std::rc::Rc;

use gpui::{
    div, prelude::*, App, ClipboardItem, Entity, FocusHandle, FontWeight, ScrollHandle,
    SharedString, Window,
};
use gpui_component::{dialog::Dialog, input::InputState, WindowExt};

use crate::ui::composites::settings::settings_text_input_enabled;
use crate::ui::composites::{DisclosureGroup, DisclosureGroupDisplay};
use crate::ui::control_styles::ControlStyle;
use crate::ui::focus_ring::focus_ring_shows;
use crate::ui::layouts as layout;
use crate::ui::primitives::{
    field_label::caption_field_label, Button, ButtonSize, Checkbox, CheckboxState, Label,
    LabelVariant,
};
use crate::ui::tokens::{color, Radius, SemanticColor, Size, Spacing};

type DialogActionHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;
/// The handler of a click on a check box. It gets the box.
type CheckHandler = Rc<dyn Fn(&ConfirmationDialogCheck, &mut Window, &mut App) + 'static>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfirmationDialogDisplay {
    pub title: SharedString,
    pub message: SharedString,
    pub cancel_button_id: SharedString,
    pub cancel_label: SharedString,
    pub cancel_a11y_label: SharedString,
    pub confirm_button_id: SharedString,
    pub confirm_label: SharedString,
    pub confirm_a11y_label: SharedString,
    pub destructive: bool,
    /// The error below a missing required selection (ADR 0120 Decision 6).
    pub selection_error: Option<&'static str>,
    /// The typed submit state (ADR 0120 Decision 8).
    pub confirm_state: crate::view_models::form_field::FormSubmitState,
    /// The items that the choice affects. The dialog lists them in a
    /// scrolling column below the message. An empty list shows no column.
    pub items: Vec<ConfirmationDialogItem>,
    /// A folded section below the items, or `None` for no section.
    pub section: Option<ConfirmationDialogSection>,
    /// Text fields, a text with a Copy button and a result line, or `None`
    /// for a dialog that only asks.
    pub form: Option<ConfirmationDialogForm>,
}

/// The parts of a dialog that also takes text. The screen owns each input
/// and the result. The dialog owns only the layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfirmationDialogForm {
    /// More form rows, with choices and repeatable fields (ADR 0123).
    pub rows: Vec<ConfirmationDialogFormRow>,
    /// The text fields, from top to bottom. Each has a label above it.
    pub fields: Vec<ConfirmationDialogField>,
    /// A text that the operator can copy, or `None`.
    pub copy_text: Option<ConfirmationDialogCopyText>,
    /// A result line below the fields. `true` marks a failure. The text
    /// states its meaning, so its color is never the only signal.
    pub result: Option<(SharedString, bool)>,
    /// `true` keeps the dialog open after a click on the confirm button, so
    /// that the result stays visible. Enter in a field then does nothing.
    pub keeps_open: bool,
    /// Hide the confirm button when the form has no action (ADR 0127).
    pub hide_confirm: bool,
}

/// A text field with its label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfirmationDialogField {
    /// The label, the required flag and the error words (ADR 0120).
    pub(crate) label: crate::view_models::form_field::FormFieldLabel,
    pub input: Entity<InputState>,
    /// True when the field is required, touched and empty (ADR 0120
    /// Decision 6 item 3).
    pub missing: bool,
    /// A server refusal at this field (ADR 0123 Decision 7).
    pub error: Option<String>,
}

/// These rows use the same controls as the primary form (ADR 0123).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfirmationDialogFormRow {
    Field(ConfirmationDialogField),
    /// A field with its unit next to the input (ADR 0128 Decision 1).
    FieldWithUnit(ConfirmationDialogField, SharedString),
    Note(SharedString),
    Heading(SharedString),
    Error(SharedString),
    Choice {
        check: ConfirmationDialogCheck,
        label: SharedString,
    },
    Action(ConfirmationDialogFormAction),
    Actions(Vec<ConfirmationDialogFormAction>),
    ReadOnly(ConfirmationDialogReadOnly),
}

impl ConfirmationDialogFormRow {
    fn field_label(&self) -> Option<&crate::view_models::form_field::FormFieldLabel> {
        match self {
            Self::Field(field) | Self::FieldWithUnit(field, _) => Some(&field.label),
            Self::ReadOnly(value) => Some(&value.label),
            _ => None,
        }
    }
}

/// A labeled value that the operator cannot type (ADR 0123).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfirmationDialogReadOnly {
    pub(crate) label: crate::view_models::form_field::FormFieldLabel,
    pub text: SharedString,
}

/// Display state for an action in a repeatable form (ADR 0123).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfirmationDialogFormAction {
    pub id: SharedString,
    pub label: SharedString,
    pub enabled: bool,
}

type FormActionHandler = Rc<dyn Fn(&ConfirmationDialogFormAction, &mut Window, &mut App) + 'static>;

/// A text with a Copy button that puts the text on the clipboard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfirmationDialogCopyText {
    pub label: SharedString,
    pub text: SharedString,
    pub button_id: SharedString,
    pub button_label: SharedString,
    pub button_a11y_label: SharedString,
    /// `false` disables the button, for a text that is not ready.
    pub enabled: bool,
}

/// A check box of an item or of a line. The screen supplies the state and
/// the accessibility label. The dialog owns no selection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfirmationDialogCheck {
    /// The focus target of the choice row (ADR 0120 Decision 8).
    pub focus: Option<FocusHandle>,
    /// The id of the box. A click on the box gives it to the check handler.
    pub id: SharedString,
    pub state: CheckboxState,
    pub a11y_label: SharedString,
}

/// One line of an item with its own check box.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfirmationDialogCheckedLine {
    pub text: SharedString,
    pub check: Option<ConfirmationDialogCheck>,
}

/// A section below the items that the host can fold.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfirmationDialogSection {
    pub id: SharedString,
    pub label: SharedString,
    pub a11y_label: SharedString,
    pub folded: bool,
    /// The dialog shows the items only when the section is not folded.
    pub items: Vec<ConfirmationDialogItem>,
}

/// One affected item of a confirmation. The screen supplies display-ready
/// text. The mark text states its meaning, so its color is never the only
/// signal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfirmationDialogItem {
    pub title: SharedString,
    pub subtitle: Option<SharedString>,
    pub mark: Option<(SharedString, SemanticColor)>,
    pub lines: Vec<SharedString>,
    /// The check box of the item, or `None` for an item with no box.
    pub check: Option<ConfirmationDialogCheck>,
    /// The lines that have an optional check box. They follow `lines`.
    pub checked_lines: Vec<ConfirmationDialogCheckedLine>,
}

#[derive(Clone)]
pub struct ConfirmationDialogHandlers {
    cancel: DialogActionHandler,
    confirm: DialogActionHandler,
    check: Option<CheckHandler>,
    toggle_section: Option<DialogActionHandler>,
    form_action: Option<FormActionHandler>,
}

impl ConfirmationDialogHandlers {
    pub fn new(
        on_cancel: impl Fn(&mut Window, &mut App) + 'static,
        on_confirm: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            cancel: Rc::new(on_cancel),
            confirm: Rc::new(on_confirm),
            check: None,
            toggle_section: None,
            form_action: None,
        }
    }

    /// Send a repeatable form action by its ID (ADR 0123 Decision 7).
    #[must_use]
    pub fn with_form_action_handler(
        mut self,
        handler: impl Fn(&ConfirmationDialogFormAction, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.form_action = Some(Rc::new(handler));
        self
    }

    /// Sets the handler of a click on a check box. It gets the box. Its `id`
    /// names the target.
    #[must_use]
    pub fn with_check_handler(
        mut self,
        on_check: impl Fn(&ConfirmationDialogCheck, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.check = Some(Rc::new(on_check));
        self
    }

    /// Sets the handler of a click on the header of the folded section.
    #[must_use]
    pub fn with_section_toggle_handler(
        mut self,
        on_toggle: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.toggle_section = Some(Rc::new(on_toggle));
        self
    }
}

/// One button of the confirmation row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfirmationButton {
    /// The safe action. It closes the dialog with no change.
    Cancel,
    /// The action that the dialog asks about.
    Confirm,
}

/// The order and the first focus of the confirmation row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConfirmationButtonRow {
    /// The buttons from left to right.
    pub order: [ConfirmationButton; 2],
    /// A larger space follows the first button (musicindex ADR 0064 R-ACT-8
    /// item 4).
    pub space_after_first: bool,
    /// The button that has the focus when the dialog opens (musicindex ADR
    /// 0064 R-ACT-9 item 1).
    pub first_focus: Option<ConfirmationButton>,
}

/// Gives the button row of a confirmation.
///
/// A destructive confirmation puts the destructive button first, a larger
/// space after it, and Cancel last. Cancel has the first focus (musicindex
/// ADR 0064 R-ACT-8 and R-ACT-9). Each other confirmation puts Cancel first
/// and the primary action last.
#[must_use]
pub const fn confirmation_button_row(destructive: bool) -> ConfirmationButtonRow {
    if destructive {
        ConfirmationButtonRow {
            order: [ConfirmationButton::Confirm, ConfirmationButton::Cancel],
            space_after_first: true,
            first_focus: Some(ConfirmationButton::Cancel),
        }
    } else {
        ConfirmationButtonRow {
            order: [ConfirmationButton::Cancel, ConfirmationButton::Confirm],
            space_after_first: false,
            first_focus: None,
        }
    }
}

/// Opens a confirmation dialog.
///
/// Escape and Enter with no focused button run the safe action. When the
/// row gives a first focus, that button has the focus after the dialog
/// opens (musicindex ADR 0064 R-ACT-9).
pub fn open_confirmation_dialog(
    window: &mut Window,
    cx: &mut App,
    display: ConfirmationDialogDisplay,
    handlers: ConfirmationDialogHandlers,
) {
    open_confirmation_dialog_with_focus(window, cx, display, handlers);
}

/// Opens a confirmation dialog whose display comes from a function.
///
/// The dialog builder of gpui-component runs at each render of `Root`. Thus
/// the dialog calls `display` at each render and shows the current state of
/// the screen. After a change of that state, the caller calls
/// `window.refresh()`. `destructive` sets the button row. The `destructive`
/// field of each display must have the same value.
///
/// This function does not call `display`. The caller can be in the update of
/// the entity that `display` reads. A read of that entity in its own update
/// stops the app (walk of 2026-11-21).
pub fn open_confirmation_dialog_from(
    window: &mut Window,
    cx: &mut App,
    destructive: bool,
    display: impl Fn(&App) -> ConfirmationDialogDisplay + 'static,
    handlers: ConfirmationDialogHandlers,
) {
    open_dialog_from(window, cx, destructive, display, handlers);
}

/// Opens the dialog and gives the focus handle of Cancel.
fn open_confirmation_dialog_with_focus(
    window: &mut Window,
    cx: &mut App,
    display: ConfirmationDialogDisplay,
    handlers: ConfirmationDialogHandlers,
) -> FocusHandle {
    let destructive = display.destructive;
    open_dialog_from(window, cx, destructive, move |_| display.clone(), handlers)
}

fn open_dialog_from(
    window: &mut Window,
    cx: &mut App,
    destructive: bool,
    display: impl Fn(&App) -> ConfirmationDialogDisplay + 'static,
    handlers: ConfirmationDialogHandlers,
) -> FocusHandle {
    let row = confirmation_button_row(destructive);
    let cancel_focus = cx.focus_handle();
    let dialog_focus = cancel_focus.clone();
    let form_scroll = ScrollHandle::new();
    window.open_dialog(cx, move |dialog, window, cx| {
        let display = display(cx);
        let dialog = if display
            .form
            .as_ref()
            .is_some_and(|form| !form.rows.is_empty())
        {
            let viewport = window.viewport_size().width;
            let padding = Spacing::LG.scaled(cx);
            let margin = if viewport < layout::SHELL_TAB_BAR_BREAKPOINT {
                padding
            } else {
                Spacing::LGPlus.scaled(cx)
            };
            let width =
                (Size::ColumnRegular.scaled(cx) + padding * 2.0).min(viewport - margin * 2.0);
            dialog.w(width)
        } else {
            dialog
        };
        confirmation_dialog(
            dialog,
            display,
            handlers.clone(),
            &dialog_focus,
            &form_scroll,
            cx,
        )
    });
    if row.first_focus == Some(ConfirmationButton::Cancel) {
        // `open_dialog` focuses the dialog container. This call moves the
        // focus to Cancel, inside the focus trap of the dialog.
        cancel_focus.focus(window, cx);
    }
    cancel_focus
}

#[expect(
    clippy::too_many_lines,
    reason = "The shared dialog composes its form, feedback, button row and fit probes."
)]
fn confirmation_dialog(
    dialog: Dialog,
    display: ConfirmationDialogDisplay,
    handlers: ConfirmationDialogHandlers,
    cancel_focus: &FocusHandle,
    form_scroll: &ScrollHandle,
    cx: &App,
) -> Dialog {
    #[cfg(test)]
    let fit_layer = format!("scope-dialog-{}", display.confirm_button_id);
    let ConfirmationDialogHandlers {
        cancel: on_cancel,
        confirm: on_confirm,
        check: on_check,
        toggle_section: on_toggle_section,
        form_action,
    } = handlers;
    let escape_cancel = on_cancel.clone();
    let enter_cancel = on_cancel.clone();
    let keeps_open = display.form.as_ref().is_some_and(|form| form.keeps_open);
    let hide_confirm = display.form.as_ref().is_some_and(|form| form.hide_confirm);
    let extended_form = display
        .form
        .as_ref()
        .is_some_and(|form| !form.rows.is_empty());
    let row = confirmation_button_row(display.destructive);
    let confirm_style = if display.destructive {
        ControlStyle::Destructive
    } else {
        ControlStyle::Primary
    };

    let fields_enabled = !display.confirm_state.disables_fields();
    let mut cancel_button = Some(
        Button::styled(display.cancel_button_id, ControlStyle::Neutral)
            .size(ButtonSize::Md)
            .label(display.cancel_label)
            .a11y_label(display.cancel_a11y_label)
            .track_focus(cancel_focus)
            .on_click(move |_, window, cx| {
                on_cancel(window, cx);
                window.close_dialog(cx);
            }),
    );
    let mut confirm_button = Some(
        Button::styled(display.confirm_button_id, confirm_style)
            .size(ButtonSize::Md)
            .label(display.confirm_label)
            .a11y_label(display.confirm_a11y_label)
            .disabled(display.confirm_state.disables_submit())
            .looks_off(
                display.confirm_state == crate::view_models::form_field::FormSubmitState::LooksOff,
            )
            .on_click(move |_, window, cx| {
                on_confirm(window, cx);
                if !keeps_open {
                    window.close_dialog(cx);
                }
            }),
    );
    if hide_confirm {
        confirm_button = None;
    }
    let mut buttons = div()
        .flex()
        .flex_row()
        .justify_end()
        .gap(Spacing::SM.scaled(cx));
    for (index, which) in row.order.into_iter().enumerate() {
        let button = match which {
            ConfirmationButton::Cancel => cancel_button.take(),
            ConfirmationButton::Confirm => confirm_button.take(),
        };
        buttons = buttons.children(button);
        if index == 0 && row.space_after_first {
            buttons = buttons.child(destructive_button_space(cx));
        }
    }

    #[cfg(test)]
    let dialog = dialog.child(crate::ui::primitives::fit_probe::panel_probe(
        "dialog-panel",
        crate::ui::primitives::fit_probe::PanelBorder::Dialog,
    ));
    dialog
        .title(display.title)
        .overlay_closable(false)
        .close_button(false)
        .on_cancel(move |_, window, cx| {
            escape_cancel(window, cx);
            true
        })
        // Enter with no focused button runs the safe action (musicindex ADR
        // 0064 R-ACT-9 item 2). A focused button takes Enter first.
        .on_ok(move |_, window, cx| {
            // Enter in a text field of a form must not close the dialog.
            if keeps_open {
                return false;
            }
            enter_cancel(window, cx);
            true
        })
        .child({
            let body = div()
                .w(Size::ColumnRegular.scaled(cx))
                .when(extended_form, gpui::Styled::w_full)
                .max_w(Size::ColumnTall.scaled(cx))
                .flex()
                .flex_col()
                .gap(Spacing::MD.scaled(cx))
                .child(
                    Label::new(display.message)
                        .variant(LabelVariant::Body)
                        .color(SemanticColor::SecondaryLabel),
                )
                .when(
                    !display.items.is_empty() || display.section.is_some(),
                    |el| {
                        el.child(crate::ui::primitives::field_label::missing_field(
                            confirmation_items(
                                display.items,
                                display.section,
                                on_check.clone().as_ref(),
                                on_toggle_section,
                                cx,
                            ),
                            display.selection_error.is_some(),
                            display.selection_error.unwrap_or(""),
                            cx,
                        ))
                    },
                )
                .when_some(display.form, |el, form| {
                    el.child(confirmation_form(
                        form,
                        fields_enabled,
                        form_scroll,
                        on_check.as_ref(),
                        form_action.as_ref(),
                        cx,
                    ))
                })
                .child(buttons);
            #[cfg(test)]
            let body = crate::ui::primitives::fit_probe::overlay_layer(fit_layer, body);
            body
        })
}

/// The text fields, the copy text and the result line of a form dialog.
fn confirmation_form(
    form: ConfirmationDialogForm,
    enabled: bool,
    form_scroll: &ScrollHandle,
    on_check: Option<&CheckHandler>,
    on_action: Option<&FormActionHandler>,
    cx: &App,
) -> impl IntoElement {
    let ConfirmationDialogForm {
        fields,
        rows,
        copy_text,
        result,
        ..
    } = form;
    let field_labels = fields
        .iter()
        .map(|field| field.label.clone())
        .chain(
            rows.iter()
                .filter_map(ConfirmationDialogFormRow::field_label)
                .cloned(),
        )
        .collect::<Vec<_>>();
    let marks = crate::view_models::form_field::FormFieldLabel::shows_marks(&field_labels);
    let scrolling = !rows.is_empty();
    let mut body = div()
        .id("confirmation-form")
        .flex()
        .flex_col()
        .gap(Spacing::SM.scaled(cx))
        .min_w_0();
    body = body.children(fields.into_iter().map(|field| {
        div()
            .flex_shrink_0()
            .child(confirmation_form_field(&field, marks, enabled, None, cx))
    }));
    for row in rows {
        let content = confirmation_form_row(row, marks, enabled, on_check, on_action, cx);
        body = body.child(div().flex_shrink_0().min_w_0().child(content));
    }
    let body = body
        .when_some(copy_text, |el, copy| {
            let text = copy.text.clone();
            el.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(Spacing::XXS.scaled(cx))
                    .min_w_0()
                    .child(
                        Label::new(copy.label)
                            .variant(LabelVariant::Caption)
                            .color(SemanticColor::SecondaryLabel),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(Spacing::SM.scaled(cx))
                            .min_w_0()
                            .child(
                                div().flex_1().min_w_0().child(
                                    Label::new(copy.text)
                                        .variant(LabelVariant::Caption)
                                        .color(SemanticColor::Label),
                                ),
                            )
                            .child(
                                Button::styled(copy.button_id, ControlStyle::Neutral)
                                    .size(ButtonSize::Md)
                                    .label(copy.button_label)
                                    .a11y_label(copy.button_a11y_label)
                                    .disabled(!copy.enabled)
                                    .on_click(move |_, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(
                                            text.to_string(),
                                        ));
                                    }),
                            ),
                    ),
            )
        })
        .when_some(result, |el, (text, failure)| {
            el.child(
                Label::new(text)
                    .variant(LabelVariant::Caption)
                    .color(if failure {
                        SemanticColor::DangerLabel
                    } else {
                        SemanticColor::SuccessLabel
                    }),
            )
        });
    if scrolling {
        crate::ui::composites::music_column_scroll::content_height_tracked_scrollbar(
            div()
                .id("confirmation-form-scroll")
                .max_h(Size::ColumnTall.scaled(cx))
                .child(
                    crate::ui::composites::page_scroll_content::page_scroll_content(cx).child(body),
                ),
            form_scroll,
        )
    } else {
        body.into_any_element()
    }
}

fn confirmation_form_row(
    row: ConfirmationDialogFormRow,
    marks: bool,
    enabled: bool,
    on_check: Option<&CheckHandler>,
    on_action: Option<&FormActionHandler>,
    cx: &App,
) -> gpui::AnyElement {
    match row {
        ConfirmationDialogFormRow::Field(field) => {
            confirmation_form_field(&field, marks, enabled, None, cx).into_any_element()
        }
        ConfirmationDialogFormRow::FieldWithUnit(field, unit) => {
            confirmation_form_field(&field, marks, enabled, Some(unit), cx).into_any_element()
        }
        ConfirmationDialogFormRow::Heading(text) => Label::new(text)
            .variant(LabelVariant::Headline)
            .into_any_element(),
        ConfirmationDialogFormRow::Error(text) => Label::new(text)
            .variant(LabelVariant::Caption)
            .color(SemanticColor::DangerLabel)
            .into_any_element(),
        ConfirmationDialogFormRow::Note(text) => Label::new(text)
            .variant(LabelVariant::Caption)
            .into_any_element(),
        ConfirmationDialogFormRow::Choice { check, label } => check_row(
            check,
            on_check,
            Label::new(label).variant(LabelVariant::Body),
            cx,
        )
        .into_any_element(),
        ConfirmationDialogFormRow::ReadOnly(value) => div()
            .flex()
            .flex_col()
            .min_w_0()
            .gap(Spacing::XXS.scaled(cx))
            .child(caption_field_label(&value.label, marks, cx))
            .child(Label::new(value.text).variant(LabelVariant::Body))
            .into_any_element(),
        ConfirmationDialogFormRow::Actions(actions) => div()
            .flex()
            .flex_wrap()
            .gap(Spacing::XS.scaled(cx))
            .children(actions.into_iter().map(|action| {
                confirmation_form_row(
                    ConfirmationDialogFormRow::Action(action),
                    marks,
                    enabled,
                    on_check,
                    on_action,
                    cx,
                )
            }))
            .into_any_element(),
        ConfirmationDialogFormRow::Action(action) => {
            let target = action.clone();
            let handler = on_action.cloned();
            Button::styled(action.id, ControlStyle::Neutral)
                .label(action.label.clone())
                .a11y_label(action.label)
                .disabled(!action.enabled)
                .on_click(move |_, window, cx| {
                    if let Some(handler) = &handler {
                        handler(&target, window, cx);
                    }
                })
                .into_any_element()
        }
    }
}

fn confirmation_form_field(
    field: &ConfirmationDialogField,
    marks: bool,
    enabled: bool,
    unit: Option<SharedString>,
    cx: &App,
) -> impl IntoElement {
    let label = &field.label;
    let missing = field.missing || field.error.is_some();
    let mut accessibility_label =
        label.accessibility_label(marks, field.missing && field.error.is_none());
    if let Some(error) = &field.error {
        accessibility_label.push_str(". ");
        accessibility_label.push_str(error);
    }
    if let Some(unit) = &unit {
        accessibility_label.push(' ');
        accessibility_label.push_str(unit);
    }
    let accessibility_label: SharedString = accessibility_label.into();
    let control = settings_text_input_enabled(&field.input, Some(accessibility_label), enabled, cx);
    let control = if let Some(unit) = unit {
        div()
            .flex()
            .items_center()
            .gap(Spacing::XS.scaled(cx))
            .min_w_0()
            .child(div().flex_1().min_w_0().child(control))
            .child(Label::new(unit).variant(LabelVariant::Body))
            .into_any_element()
    } else {
        control
    };
    div()
        .flex()
        .flex_col()
        .gap(Spacing::XXS.scaled(cx))
        .min_w_0()
        .child(caption_field_label(label, marks, cx))
        .child(crate::ui::primitives::field_label::missing_field(
            control,
            missing,
            field
                .error
                .clone()
                .unwrap_or_else(|| label.error_line.to_owned()),
            cx,
        ))
}

/// The space after the destructive button of a button row. With the gap of
/// the row on each side, it is larger than the space between the other
/// buttons (musicindex ADR 0064 R-ACT-8 item 4).
pub fn destructive_button_space(cx: &App) -> impl IntoElement {
    div().flex_shrink_0().w(Spacing::LG.scaled(cx))
}

/// The scrolling item column. Stacked text uses `overflow_hidden()` and no
/// truncation (ADR 0063).
///
/// Each item carries `flex_shrink_0()`.
///
/// A flex child with `overflow_hidden()` and no `flex_shrink_0()` has a
/// minimum height of zero. When the items are taller than `max_h`, the
/// layout shrinks each item to zero height. `flex_shrink_0()` keeps each
/// item at its own height. The column then scrolls to show the items that
/// do not fit (ADR 0076 Decision 8).
fn confirmation_items(
    items: Vec<ConfirmationDialogItem>,
    section: Option<ConfirmationDialogSection>,
    on_check: Option<&CheckHandler>,
    on_toggle_section: Option<DialogActionHandler>,
    cx: &App,
) -> impl IntoElement {
    div()
        .id("confirmation-dialog-items")
        .debug_selector(|| "confirmation-dialog-items".to_owned())
        .flex()
        .flex_col()
        .gap(Spacing::SM.scaled(cx))
        .max_h(Size::ColumnRegular.scaled(cx))
        .overflow_y_scroll()
        .children(items.into_iter().enumerate().map(|(index, item)| {
            confirmation_item(
                format!("confirmation-dialog-item-{index}"),
                item,
                on_check,
                cx,
            )
        }))
        .when_some(section, |el, section| {
            let ConfirmationDialogSection {
                id,
                label,
                a11y_label,
                folded,
                items,
            } = section;
            let header = DisclosureGroup::new(DisclosureGroupDisplay {
                id: id.into(),
                label,
                a11y_label,
            })
            .collapsed(folded);
            let header = match on_toggle_section {
                Some(handler) => header.on_toggle(move |_, window, cx| handler(window, cx)),
                None => header,
            };
            el.child(div().flex_shrink_0().child(header))
                .when(!folded, |el| {
                    el.children(items.into_iter().enumerate().map(|(index, item)| {
                        confirmation_item(
                            format!("confirmation-dialog-section-item-{index}"),
                            item,
                            on_check,
                            cx,
                        )
                    }))
                })
        })
}

/// The row of a check box and its text. The box and the text are one click
/// target (musicindex ADR 0063 R-CHECK-2). The box has no handler of its own,
/// so a click on it reaches the row.
fn check_row(
    check: ConfirmationDialogCheck,
    on_check: Option<&CheckHandler>,
    body: impl IntoElement,
    cx: &App,
) -> impl IntoElement {
    let target = check.clone();
    let ring_width = layout::scaled_dimension(layout::CONTROL_FOCUS_RING_WIDTH, cx);
    let ring_color = color(cx, SemanticColor::Focus);
    // The row is the Tab stop of the box. GPUI turns Space on a focused row
    // into a click. The ring shows only after a key press (R-FOCUS-1). The
    // transparent border keeps the layout the same when the ring shows.
    let row = div()
        .id(SharedString::from(format!("{}-row", check.id)))
        .debug_selector({
            let id = check.id.clone();
            move || format!("{id}-row")
        })
        .tab_index(0)
        .when_some(check.focus.as_ref(), gpui::InteractiveElement::track_focus)
        .flex()
        .flex_row()
        .items_start()
        .gap(Spacing::XS.scaled(cx))
        .min_w_0()
        .rounded(Radius::SM.scaled(cx))
        .border(ring_width)
        .border_color(gpui::transparent_black())
        .when(focus_ring_shows(cx), |row| {
            row.focus(move |style| style.border_color(ring_color))
        })
        .child(
            div()
                .flex_none()
                .child(Checkbox::new(check.id, check.state).a11y_label(check.a11y_label)),
        )
        .child(div().flex_1().min_w_0().child(body));
    match on_check {
        Some(handler) => {
            let handler = handler.clone();
            row.cursor_pointer().on_click(move |_, window, cx| {
                // A line row is inside the row of its file. GPUI gives the
                // click to each row under the pointer, so the line row stops
                // it. In the other condition, one click toggles the line and
                // the file.
                cx.stop_propagation();
                handler(&target, window, cx);
            })
        }
        None => row,
    }
}

fn confirmation_item(
    selector: String,
    item: ConfirmationDialogItem,
    on_check: Option<&CheckHandler>,
    cx: &App,
) -> impl IntoElement {
    let ConfirmationDialogItem {
        title,
        subtitle,
        mark,
        lines,
        check,
        checked_lines,
    } = item;
    let body = div()
        .flex()
        .flex_col()
        .gap(Spacing::XXS.scaled(cx))
        .min_w_0()
        .overflow_hidden()
        .child(
            Label::new(title)
                .variant(LabelVariant::Body)
                .weight(FontWeight::SEMIBOLD),
        )
        .when_some(subtitle, |el, subtitle| {
            el.child(
                Label::new(subtitle)
                    .variant(LabelVariant::Caption)
                    .color(SemanticColor::SecondaryLabel),
            )
        })
        .when_some(mark, |el, (mark, color)| {
            el.child(
                Label::new(mark)
                    .variant(LabelVariant::Caption)
                    .weight(FontWeight::SEMIBOLD)
                    .color(color),
            )
        })
        .children(lines.into_iter().map(|line| {
            Label::new(line)
                .variant(LabelVariant::Caption)
                .color(SemanticColor::TertiaryLabel)
        }))
        .children(checked_lines.into_iter().map(|line| {
            let text = Label::new(line.text)
                .variant(LabelVariant::Caption)
                .color(SemanticColor::TertiaryLabel);
            match line.check {
                Some(check) => check_row(check, on_check, text, cx).into_any_element(),
                None => text.into_any_element(),
            }
        }));
    let content = match check {
        Some(check) => check_row(check, on_check, body, cx).into_any_element(),
        None => body.into_any_element(),
    };
    div()
        .debug_selector(move || selector.clone())
        .flex()
        .flex_col()
        .flex_shrink_0()
        .min_w_0()
        .overflow_hidden()
        .child(content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmation_display_keeps_cancel_and_confirm_identity() {
        let display = ConfirmationDialogDisplay {
            title: SharedString::from("Remove Track from Library?"),
            message: SharedString::from("This track is in a playlist."),
            cancel_button_id: SharedString::from("cancel"),
            cancel_label: SharedString::from("Cancel"),
            cancel_a11y_label: SharedString::from("Cancel removing track from library"),
            confirm_button_id: SharedString::from("remove"),
            confirm_label: SharedString::from("Remove"),
            confirm_a11y_label: SharedString::from("Remove track from library"),
            destructive: true,
            items: Vec::new(),
            selection_error: None,
            confirm_state: crate::view_models::form_field::FormSubmitState::On,
            form: None,
            section: None,
        };

        assert_eq!(display.cancel_label, "Cancel");
        assert_eq!(
            display.cancel_a11y_label,
            SharedString::from("Cancel removing track from library")
        );
        assert_eq!(display.confirm_label, "Remove");
        assert_eq!(
            display.confirm_a11y_label,
            SharedString::from("Remove track from library")
        );
        assert!(display.destructive);
    }

    // -------------------------------------------------------------------
    // ADR 0076 task 008: the item column scrolls instead of shrinking each
    // item to zero height.
    // -------------------------------------------------------------------

    use gpui::{px, AppContext, Context, Render, TestAppContext};
    use gpui_component::Root;

    fn sample_items(count: usize) -> Vec<ConfirmationDialogItem> {
        (0..count)
            .map(|index| ConfirmationDialogItem {
                title: SharedString::from(format!("Track {index}.mp3")),
                subtitle: Some(SharedString::from("Example Album")),
                mark: Some((
                    SharedString::from("Title, Artist"),
                    SemanticColor::SuccessLabel,
                )),
                lines: vec![
                    SharedString::from("TIT2: title"),
                    SharedString::from("TPE1: artist"),
                ],
                check: None,
                checked_lines: Vec::new(),
            })
            .collect()
    }

    fn empty_display() -> ConfirmationDialogDisplay {
        ConfirmationDialogDisplay {
            title: SharedString::from("Remove Track from Library?"),
            message: SharedString::from("This track is in a playlist."),
            cancel_button_id: SharedString::from("cancel"),
            cancel_label: SharedString::from("Cancel"),
            cancel_a11y_label: SharedString::from("Cancel removing track from library"),
            confirm_button_id: SharedString::from("remove"),
            confirm_label: SharedString::from("Remove"),
            confirm_a11y_label: SharedString::from("Remove track from library"),
            destructive: true,
            selection_error: None,
            confirm_state: crate::view_models::form_field::FormSubmitState::On,
            form: None,
            section: None,
            items: Vec::new(),
        }
    }

    /// Leaks a selector name so a name built at test time satisfies
    /// `VisualTestContext::debug_bounds`'s `'static` key. The test process
    /// ends after the test, so the leak carries no lasting cost.
    fn leaked_selector(name: String) -> &'static str {
        Box::leak(name.into_boxed_str())
    }

    struct ConfirmationItemsTest {
        items: Vec<ConfirmationDialogItem>,
        section: Option<ConfirmationDialogSection>,
        on_check: Option<CheckHandler>,
    }

    impl Render for ConfirmationItemsTest {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().size_full().child(confirmation_items(
                self.items.clone(),
                self.section.clone(),
                self.on_check.as_ref(),
                None,
                cx,
            ))
        }
    }

    /// R76-8-01 and R76-8-02 (ADR 0076 Decision 8).
    ///
    /// Each item keeps its height when 40 items are taller than the
    /// scrolling column. The first item's height stays the same as in a
    /// one-item dialog. The column does not grow past its `max_h`.
    #[gpui::test]
    fn adr_0076_confirmation_list_keeps_item_height_with_many_items(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);

        let (view, cx) = cx.add_window_view(|_, _| ConfirmationItemsTest {
            items: sample_items(1),
            section: None,
            on_check: None,
        });
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        let one_item_height = cx
            .debug_bounds(leaked_selector("confirmation-dialog-item-0".to_owned()))
            .expect("the single item renders")
            .size
            .height;

        view.update(cx, |view, cx| {
            view.items = sample_items(40);
            cx.notify();
        });
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });

        let mut first_item_height = None;
        for index in 0..40 {
            let selector = leaked_selector(format!("confirmation-dialog-item-{index}"));
            let bounds = cx
                .debug_bounds(selector)
                .unwrap_or_else(|| panic!("item {index} did not render"));
            assert!(
                bounds.size.height > px(0.0),
                "item {index} has zero height with 40 items"
            );
            if index == 0 {
                first_item_height = Some(bounds.size.height);
            }
        }
        assert_eq!(
            first_item_height,
            Some(one_item_height),
            "the first item's height changed between one item and 40 items"
        );

        let max_height = cx.update(|_, cx| Size::ColumnRegular.scaled(cx));
        let column = cx
            .debug_bounds(leaked_selector("confirmation-dialog-items".to_owned()))
            .expect("the item column renders");
        assert!(
            column.size.height <= max_height,
            "the item column grew past its max_h: {:?} > {max_height:?}",
            column.size.height
        );
    }

    fn checked_item(id: &str) -> ConfirmationDialogItem {
        ConfirmationDialogItem {
            title: SharedString::from("Song"),
            subtitle: None,
            mark: None,
            lines: Vec::new(),
            check: Some(ConfirmationDialogCheck {
                focus: None,
                id: SharedString::from(format!("{id}-file")),
                state: CheckboxState::Mixed,
                a11y_label: SharedString::from("Write all changes of Song"),
            }),
            checked_lines: vec![ConfirmationDialogCheckedLine {
                text: SharedString::from("TIT2: New (file: Old)"),
                check: Some(ConfirmationDialogCheck {
                    focus: None,
                    id: SharedString::from(format!("{id}-line")),
                    state: CheckboxState::Checked,
                    a11y_label: SharedString::from("Write TIT2 of Song"),
                }),
            }],
        }
    }

    /// ADR 0108 task 002: a check box has a row with its text. A folded
    /// section shows its header and no item. An unfolded section shows its
    /// items. A display with no check box and no section is unchanged.
    #[gpui::test]
    fn adr_0108_confirmation_section_shows_items_only_when_unfolded(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let section = |folded| ConfirmationDialogSection {
            id: SharedString::from("section"),
            label: SharedString::from("Skipped (1)"),
            a11y_label: SharedString::from("Show or hide the skipped changes"),
            folded,
            items: vec![checked_item("skip")],
        };
        let (view, cx) = cx.add_window_view(|_, _| ConfirmationItemsTest {
            items: vec![checked_item("open")],
            section: Some(section(true)),
            on_check: None,
        });
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        assert!(cx
            .debug_bounds(leaked_selector("confirmation-dialog-item-0".to_owned()))
            .is_some());
        assert!(cx
            .debug_bounds(leaked_selector(
                "confirmation-dialog-section-item-0".to_owned()
            ))
            .is_none());
        view.update(cx, |view, cx| {
            view.section = Some(section(false));
            cx.notify();
        });
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        assert!(cx
            .debug_bounds(leaked_selector(
                "confirmation-dialog-section-item-0".to_owned()
            ))
            .is_some());
        // A section with no item still shows the column.
        view.update(cx, |view, cx| {
            view.items = Vec::new();
            cx.notify();
        });
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        assert!(cx
            .debug_bounds(leaked_selector("confirmation-dialog-items".to_owned()))
            .is_some());
    }

    /// ADR 0108 task 002, walk of 2026-11-21: a line row is inside the row
    /// of its file. A click on the line gives only the id of the line. Before
    /// the fix, the click also toggled the file.
    #[gpui::test]
    fn adr_0108_click_on_a_line_does_not_toggle_its_file(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let clicks = Rc::new(std::cell::RefCell::new(Vec::<SharedString>::new()));
        let record = Rc::clone(&clicks);
        let handler: CheckHandler = Rc::new(move |check, _, _| {
            record.borrow_mut().push(check.id.clone());
        });
        let (_view, cx) = cx.add_window_view(|_, _| ConfirmationItemsTest {
            items: vec![checked_item("open")],
            section: None,
            on_check: Some(handler),
        });
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });
        let line = cx
            .debug_bounds("open-line-row")
            .expect("the row of the line");
        cx.simulate_click(line.center(), gpui::Modifiers::default());
        assert_eq!(*clicks.borrow(), vec![SharedString::from("open-line")]);
    }

    struct ConfirmationDialogTest {
        display: ConfirmationDialogDisplay,
        cancel_focus: FocusHandle,
    }

    impl Render for ConfirmationDialogTest {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let handlers = ConfirmationDialogHandlers::new(|_, _| {}, |_, _| {});
            div().size_full().child(confirmation_dialog(
                Dialog::new(cx),
                self.display.clone(),
                handlers,
                &self.cancel_focus,
                &ScrollHandle::new(),
                cx,
            ))
        }
    }

    /// R76-8-03: a confirmation with no item shows no item column. The fix
    /// for many items must not change this present behavior.
    #[gpui::test]
    fn adr_0076_confirmation_list_with_no_item_shows_no_column(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);

        let (_, cx) = cx.add_window_view(|window, cx| {
            let inner = cx.new(|cx| ConfirmationDialogTest {
                display: empty_display(),
                cancel_focus: cx.focus_handle(),
            });
            Root::new(inner, window, cx)
        });
        cx.update(|window, cx| {
            let _ = window.draw(cx);
        });

        assert!(
            cx.debug_bounds(leaked_selector("confirmation-dialog-items".to_owned()))
                .is_none(),
            "an empty confirmation rendered an item column"
        );
    }

    // -------------------------------------------------------------------
    // musicindex ADR 0064: the order of the row and the keyboard of a
    // destructive confirmation.
    // -------------------------------------------------------------------

    use crate::view_models::button_row::{adr_0064_violation, ButtonRowRole};
    use std::cell::Cell;

    fn row_roles(destructive: bool) -> Vec<ButtonRowRole> {
        confirmation_button_row(destructive)
            .order
            .iter()
            .map(|button| match button {
                ConfirmationButton::Cancel => ButtonRowRole::Safe,
                ConfirmationButton::Confirm if destructive => ButtonRowRole::Destructive,
                ConfirmationButton::Confirm => ButtonRowRole::Other,
            })
            .collect()
    }

    /// musicindex ADR 0064 R-ACT-8 and R-ACT-9 item 1. Each destructive
    /// confirmation of this app (library removal, selection removal, remove from
    /// all playlists, playlist delete and saved search delete) uses this row.
    #[test]
    fn adr_0064_r_act_8_destructive_confirmation_puts_the_safe_action_last() {
        for destructive in [true, false] {
            if let Some(violation) = adr_0064_violation(&row_roles(destructive)) {
                panic!("{violation}");
            }
        }
        let row = confirmation_button_row(true);
        assert!(
            row.space_after_first,
            "musicindex ADR 0064 R-ACT-8 item 4: a larger space follows the destructive button. \
             Set `space_after_first` in `confirmation_button_row`."
        );
        assert_eq!(
            row.first_focus,
            Some(ConfirmationButton::Cancel),
            "musicindex ADR 0064 R-ACT-9 item 1: the safe action has the focus when the dialog \
             opens. Give Cancel the first focus in `confirmation_button_row`."
        );
    }

    /// The app shell draws the dialog layer of `Root` (`render_window_layers`).
    /// This host does the same, so the dialog gets the keys.
    struct DialogHost;

    impl Render for DialogHost {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .children(Root::render_dialog_layer(window, cx))
        }
    }

    struct Calls {
        cancel: Rc<Cell<usize>>,
        confirm: Rc<Cell<usize>>,
    }

    impl Calls {
        fn new() -> Self {
            Self {
                cancel: Rc::new(Cell::new(0)),
                confirm: Rc::new(Cell::new(0)),
            }
        }

        fn handlers(&self) -> ConfirmationDialogHandlers {
            let cancel = self.cancel.clone();
            let confirm = self.confirm.clone();
            ConfirmationDialogHandlers::new(
                move |_, _| cancel.set(cancel.get() + 1),
                move |_, _| confirm.set(confirm.get() + 1),
            )
        }
    }

    fn open_in_root<'a>(
        cx: &'a mut TestAppContext,
        display: ConfirmationDialogDisplay,
        calls: &Calls,
    ) -> (FocusHandle, &'a mut gpui::VisualTestContext) {
        cx.update(gpui_component::init);
        let (_, cx) = cx.add_window_view(|window, cx| {
            let inner = cx.new(|_| DialogHost);
            Root::new(inner, window, cx)
        });
        let handlers = calls.handlers();
        let cancel_focus = cx.update(|window, cx| {
            open_confirmation_dialog_with_focus(window, cx, display, handlers)
        });
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        (cancel_focus, cx)
    }

    /// The state that a display function reads in the test below.
    struct DisplayOwner {
        title: SharedString,
    }

    /// Walk of 2026-11-21, ADR 0108 task 002: the Library app opens the tag
    /// popup in its own update, and the display function reads the Library
    /// app. The open must not call the display function, because GPUI stops
    /// the app on a read of an entity in its own update. The dialog calls the
    /// function at the next render.
    #[gpui::test]
    fn adr_0108_open_from_the_update_of_the_display_owner(cx: &mut TestAppContext) {
        cx.update(gpui_component::init);
        let (_, cx) = cx.add_window_view(|window, cx| {
            let inner = cx.new(|_| DialogHost);
            Root::new(inner, window, cx)
        });
        let owner = cx.update(|_, cx| {
            cx.new(|_| DisplayOwner {
                title: SharedString::from("From the owner"),
            })
        });
        let calls = Calls::new();
        let handlers = calls.handlers();
        let read_owner = owner.downgrade();
        cx.update(|window, cx| {
            owner.update(cx, |_, cx| {
                open_confirmation_dialog_from(
                    window,
                    cx,
                    false,
                    move |cx: &App| {
                        let mut display = empty_display();
                        display.destructive = false;
                        if let Ok(title) = read_owner.read_with(cx, |owner, _| owner.title.clone())
                        {
                            display.title = title;
                        }
                        display
                    },
                    handlers,
                );
            });
        });
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(cx.update(gpui_component::WindowExt::has_active_dialog));
    }

    /// ADR 0127: an empty target list has only the Close button.
    #[gpui::test]
    fn adr_0127_a_form_without_an_action_hides_confirm(cx: &mut TestAppContext) {
        let mut display = empty_display();
        display.destructive = false;
        display.form = Some(ConfirmationDialogForm {
            rows: vec![ConfirmationDialogFormRow::Note(
                "The station instance has no target.".into(),
            )],
            fields: Vec::new(),
            copy_text: None,
            result: None,
            keeps_open: true,
            hide_confirm: true,
        });
        let (_, cx) = open_in_root(cx, display, &Calls::new());
        assert!(cx.debug_bounds("remove").is_none());
        assert!(cx.debug_bounds("cancel").is_some());
    }

    /// musicindex ADR 0064 R-ACT-9 items 1 and 2: Cancel has the focus when
    /// a destructive confirmation opens, and Enter runs Cancel, not the
    /// destructive action.
    #[gpui::test]
    fn adr_0064_r_act_9_enter_in_a_new_destructive_confirmation_cancels(cx: &mut TestAppContext) {
        let calls = Calls::new();
        let (cancel_focus, cx) = open_in_root(cx, empty_display(), &calls);

        assert!(
            cx.update(|window, _| cancel_focus.is_focused(window)),
            "musicindex ADR 0064 R-ACT-9 item 1: the safe action has the focus when the dialog \
             opens. Focus Cancel in `open_confirmation_dialog`."
        );

        cx.simulate_keystrokes("enter");
        cx.run_until_parked();

        assert_eq!(
            calls.confirm.get(),
            0,
            "musicindex ADR 0064 R-ACT-9 item 2: Enter does not start the destructive action. \
             Give the first focus to Cancel and send Enter with no focus to the safe action."
        );
        assert_eq!(
            calls.cancel.get(),
            1,
            "musicindex ADR 0064 R-ACT-9 item 2: Enter runs the safe action once. Make `on_ok` of the confirmation dialog run Cancel."
        );
        assert!(
            !cx.update(WindowExt::has_active_dialog),
            "Enter closes the dialog"
        );
    }

    /// musicindex ADR 0064 R-ACT-9 item 2: Enter with no focused button
    /// runs the safe action.
    #[gpui::test]
    fn adr_0064_r_act_9_enter_with_no_focused_button_cancels(cx: &mut TestAppContext) {
        let calls = Calls::new();
        let display = ConfirmationDialogDisplay {
            destructive: false,
            ..empty_display()
        };
        let (_, cx) = open_in_root(cx, display, &calls);

        cx.simulate_keystrokes("enter");
        cx.run_until_parked();

        assert_eq!(
            calls.confirm.get(),
            0,
            "musicindex ADR 0064 R-ACT-9 item 2: Enter with no focused button starts the safe \
             action. Make `on_ok` of the confirmation dialog run Cancel."
        );
        assert_eq!(
            calls.cancel.get(),
            1,
            "musicindex ADR 0064 R-ACT-9 item 2: Enter runs the safe action once. Make `on_ok` of the confirmation dialog run Cancel."
        );
    }

    /// musicindex ADR 0064 R-ACT-9 item 3: Escape closes the dialog with no
    /// action.
    #[gpui::test]
    fn adr_0064_r_act_9_escape_closes_with_no_action(cx: &mut TestAppContext) {
        let calls = Calls::new();
        let (_, cx) = open_in_root(cx, empty_display(), &calls);

        cx.simulate_keystrokes("escape");
        cx.run_until_parked();

        assert_eq!(
            calls.confirm.get(),
            0,
            "musicindex ADR 0064 R-ACT-9 item 3: Escape closes the dialog with no action."
        );
        assert!(
            !cx.update(WindowExt::has_active_dialog),
            "Escape closes the dialog"
        );
    }
}
