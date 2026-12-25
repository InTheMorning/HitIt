//! Shared session-maintenance explanation, actions and report layout (ADR 0066).

use std::rc::Rc;

use gpui::{div, prelude::*, AnyElement, App, Window};
use gpui_component::StyleSized as _;

use crate::ui::composites::log_frame::{LogFrame, LogFrames};
use crate::ui::composites::maintenance_page::{
    instructions, MaintenanceControl, MaintenancePage, PageCallback, PageMenu, PageNavigation,
};
use crate::ui::control_styles::ControlStyle;
use crate::ui::layouts::{scaled_dimension, CONFIGURATION_EDITOR_HEIGHT};
use crate::ui::primitives::primary_selection::PrimarySelectionExt as _;
use crate::ui::primitives::Button;
use crate::ui::sizable_bridge::SizableScaled as _;
use crate::ui::tokens::{color, FontSize, SemanticColor, Spacing};
use crate::view_models::log_view::LogSource;
use crate::view_models::settings::{DiagnosticPage, SettingsContent};
use crate::view_models::startup::session::{SessionAction, SessionActionDisplay, SessionReportVm};
use crate::view_models::startup::StartupAvailability;

pub(crate) type CorrectionCallback =
    Rc<dyn Fn(crate::view_models::startup::correction::CorrectionAction, &mut Window, &mut App)>;

/// The same editor geometry is mounted in Settings and core recovery.
pub(crate) fn configuration_correction(
    vm: &crate::view_models::startup::correction::CorrectionVm,
    input: &gpui::Entity<gpui_component::input::TextareaState>,
    callback: &CorrectionCallback,
    logs: &LogFrames,
    disclosure_focus: &gpui::FocusHandle,
    navigation: PageNavigation,
    cx: &App,
) -> AnyElement {
    use crate::view_models::startup::correction::{CorrectionAction, CorrectionVm};
    let close = vm.action(CorrectionAction::CloseEditor);
    let close_focus = disclosure_focus.clone();
    let mut actions = Vec::new();
    if vm.editor_open() {
        actions.push(
            correction_button(vm.action(CorrectionAction::CloseEditor), callback.clone())
                .track_focus(disclosure_focus)
                .into_any_element(),
        );
    }
    let mut body = div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .w_full()
        .min_w_0()
        .when(
            close.availability == StartupAvailability::Available,
            |body| {
                body.on_action(move |_: &gpui_component::input::Escape, window, cx| {
                    cx.stop_propagation();
                    close_focus.focus(window, cx);
                })
            },
        )
        .gap(Spacing::SM.scaled(cx))
        .text_size(FontSize::Body.scaled(cx))
        .child(div().whitespace_normal().child(CorrectionVm::explanation()));
    if !vm.editor_open() {
        actions.push(
            correction_button(vm.entry_action(), callback.clone())
                .track_focus(disclosure_focus)
                .into_any_element(),
        );
    } else if vm.source.is_none() {
        actions.push(
            correction_button(vm.action(CorrectionAction::Load), callback.clone())
                .into_any_element(),
        );
    } else {
        let mut fields = div()
            .flex()
            .flex_wrap()
            .min_w_0()
            .gap(Spacing::XS.scaled(cx));
        for field in vm.fields() {
            fields = fields.child(correction_button(
                vm.action(CorrectionAction::Select(field)),
                callback.clone(),
            ));
        }
        body = body.child(fields);
        if vm.converter_selected() {
            body = body.child(converter_help(vm, cx));
        }
        body = body
            .child(div().whitespace_normal().child(CorrectionVm::close_help()))
            .child(div().whitespace_normal().child(vm.input_help()))
            .child(configuration_input_frame(vm, input, cx));
        if vm.converter_selected() {
            actions.push(
                correction_button(vm.action(CorrectionAction::TestConverter), callback.clone())
                    .into_any_element(),
            );
        }
        for action in [
            CorrectionAction::Validate,
            CorrectionAction::Save,
            CorrectionAction::CopyDraft,
            CorrectionAction::Reload,
        ] {
            actions.push(correction_button(vm.action(action), callback.clone()).into_any_element());
        }
        if vm.needs_maintenance() {
            actions.push(
                correction_button(vm.action(CorrectionAction::EndSession), callback.clone())
                    .into_any_element(),
            );
        }
    }
    if let Some(message) = vm.work_message() {
        body = body.child(div().whitespace_normal().child(message));
    }
    actions.push(
        correction_button(vm.action(CorrectionAction::CopyReport), callback.clone())
            .into_any_element(),
    );
    MaintenancePage::new(
        CorrectionVm::title(),
        navigation,
        actions,
        body.into_any_element(),
        configuration_report(vm, logs).into_any_element(),
    )
    .into_any_element()
}

fn configuration_report(
    vm: &crate::view_models::startup::correction::CorrectionVm,
    logs: &LogFrames,
) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .children(
            vm.work_message()
                .map(|message| div().whitespace_normal().child(message)),
        )
        .child(LogFrame::new(logs, LogSource::Configuration, vm.report.clone()).fill())
}

fn converter_help(
    vm: &crate::view_models::startup::correction::CorrectionVm,
    cx: &App,
) -> gpui::Div {
    use crate::view_models::startup::converter;
    instructions(cx)
        .child(
            div()
                .text_size(FontSize::Headline.scaled(cx))
                .child(converter::title()),
        )
        .child(vm.configured_converter())
        .child(converter::help())
        .child(converter::installation())
}

fn configuration_input_frame(
    vm: &crate::view_models::startup::correction::CorrectionVm,
    input: &gpui::Entity<gpui_component::input::TextareaState>,
    cx: &App,
) -> gpui::Div {
    let widget = gpui_component::input::Textarea::new(input)
        .disabled(!vm.input_enabled())
        .input_text_size(crate::ui::sizable_bridge::scaled(
            gpui_component::Size::Small,
            cx,
        ))
        .h_full()
        .absolute()
        .inset_0()
        .w_auto()
        .min_w_0()
        .with_primary_selection(input);
    // Percentage width resolved to zero here while auto-width siblings
    // stretched correctly. Let the column allocate this viewport (ADR 0066 V1).
    let mut frame = div()
        .relative()
        .w_auto()
        .h(scaled_dimension(CONFIGURATION_EDITOR_HEIGHT, cx))
        .flex_shrink_0()
        .min_w_0()
        .child(widget);
    frame.style().align_self = Some(gpui::AlignItems::Stretch);
    frame
}

fn correction_button(
    display: crate::view_models::startup::correction::CorrectionActionDisplay,
    callback: CorrectionCallback,
) -> Button {
    let action = display.action;
    Button::styled(
        gpui::SharedString::from(format!("correction-{action:?}")),
        ControlStyle::by_result(action.changes_stored_data()),
    )
    .label(display.label)
    .a11y_label(display.a11y_label)
    .disabled(display.availability != StartupAvailability::Available)
    .on_activate(move |window, cx| callback(action, window, cx))
}

pub(crate) type SessionCallback = Rc<dyn Fn(SessionAction, &mut Window, &mut App)>;

pub(crate) fn session_entry(
    display: SessionActionDisplay,
    generation: u64,
    previous_report: &str,
    logs: &LogFrames,
    callback: SessionCallback,
    navigation: PageNavigation,
    cx: &App,
) -> AnyElement {
    MaintenancePage::new(
        DiagnosticPage::Session.label(),
        navigation,
        vec![session_button(display, callback).into_any_element()],
        instructions(cx)
            .child(SessionReportVm::explanation())
            .child(SessionReportVm::generation_label(generation))
            .into_any_element(),
        LogFrame::new(logs, LogSource::Session, previous_report)
            .fill()
            .into_any_element(),
    )
    .into_any_element()
}

pub(crate) fn session_drain(
    vm: &SessionReportVm,
    callback: &SessionCallback,
    logs: &LogFrames,
    cx: &App,
) -> AnyElement {
    let mut actions = div().flex().flex_wrap().gap(Spacing::SM.scaled(cx));
    for action in [
        SessionAction::RetryDrain,
        SessionAction::CopyReport,
        SessionAction::Quit,
    ] {
        actions = actions.child(session_button(vm.action(action), callback.clone()));
    }
    div()
        .size_full()
        .min_w_0()
        .min_h_0()
        .flex()
        .flex_col()
        .p(Spacing::LG.scaled(cx))
        .gap(Spacing::MD.scaled(cx))
        .bg(color(cx, SemanticColor::SystemBackground))
        .text_color(color(cx, SemanticColor::Label))
        .child(
            div()
                .text_size(FontSize::Title2.scaled(cx))
                .child(DiagnosticPage::Session.label()),
        )
        .child(div().whitespace_normal().child(SessionReportVm::waiting()))
        .child(LogFrame::new(logs, LogSource::Session, vm.report.clone()).fill())
        .child(actions)
        .into_any_element()
}

fn session_button(display: SessionActionDisplay, callback: SessionCallback) -> Button {
    let action = display.action;
    Button::styled(
        gpui::SharedString::from(format!("session-{action:?}")),
        ControlStyle::by_result(action.changes_stored_data()),
    )
    .label(display.label)
    .a11y_label(display.a11y_label)
    .disabled(display.availability != StartupAvailability::Available)
    .busy(display.availability == StartupAvailability::Working)
    .on_activate(move |window, cx| callback(action, window, cx))
}

pub(crate) type DatabaseCallback =
    Rc<dyn Fn(crate::view_models::startup::database::DatabaseAction, &mut Window, &mut App)>;

/// The input of one Database tools field, with the red of a missing field
/// (ADR 0120 Decision 6).
fn database_field_input(
    input: &gpui::Entity<gpui_component::input::InputState>,
    label: &crate::view_models::form_field::FormFieldLabel,
    marks: bool,
    missing: bool,
    enabled: bool,
    cx: &App,
) -> impl IntoElement {
    crate::ui::primitives::field_label::missing_field(
        div().w_full().min_w_0().flex().flex_row().child(
            gpui_component::input::Input::new(input)
                .aria_label(label.accessibility_label(marks, missing))
                .scaled(gpui_component::Size::Small, cx)
                .flex_1()
                .min_w_0()
                .disabled(!enabled)
                .input_text_size(crate::ui::sizable_bridge::scaled(
                    gpui_component::Size::Small,
                    cx,
                ))
                .with_primary_selection(input),
        ),
        missing,
        label.error_line,
        cx,
    )
}

/// Database tools use the same geometry and log owner in Settings and core recovery.
pub(crate) fn database_tools(
    vm: &crate::view_models::startup::database::DatabaseVm,
    inputs: [&gpui::Entity<gpui_component::input::InputState>; 3],
    callback: &DatabaseCallback,
    logs: &LogFrames,
    navigation: PageNavigation,
    task_callback: &PageCallback<crate::view_models::startup::database::DatabaseTask>,
    cx: &App,
) -> AnyElement {
    use crate::view_models::form_field::FormFieldLabel;
    use crate::view_models::startup::database::{DatabaseAction, DatabaseVm};
    let mut body = instructions(cx)
        .child(div().whitespace_normal().child(vm.task.help()))
        .child(
            div()
                .whitespace_normal()
                .text_size(FontSize::Caption.scaled(cx))
                .child(DatabaseVm::scope()),
        );
    let field_labels = vm.task.field_labels();
    let marks = FormFieldLabel::shows_marks(&field_labels);
    for (&field, label) in vm.task.fields().iter().zip(&field_labels) {
        body = body
            .child(crate::ui::primitives::field_label::caption_field_label(
                label, marks, cx,
            ))
            .child(database_field_input(
                inputs[field as usize],
                label,
                marks,
                vm.field_missing(field),
                vm.input_enabled(),
                cx,
            ));
    }
    body = body.child(
        div()
            .text_size(FontSize::Caption.scaled(cx))
            .child(vm.task.limits()),
    );
    if let Some(confirmation) = vm.restore_confirmation() {
        if vm.task == crate::view_models::startup::database::DatabaseTask::Restore {
            body = body.child(div().whitespace_normal().child(confirmation));
        }
    }
    let mut actions = Vec::new();
    for &action in vm
        .task
        .actions()
        .iter()
        .chain([DatabaseAction::Cancel, DatabaseAction::CopyReport].iter())
    {
        let display = vm.action(action);
        if !display.visible {
            continue;
        }
        let callback = callback.clone();
        let destructive = display.destructive;
        let button = Button::styled(
            gpui::SharedString::from(format!("database-{:?}", display.action)),
            if display.destructive {
                ControlStyle::Destructive
            } else {
                ControlStyle::by_result(display.action.changes_stored_data())
            },
        )
        .label(display.label)
        .a11y_label(display.a11y_label)
        .looks_off(display.availability == StartupAvailability::LooksOff)
        .disabled(!matches!(
            display.availability,
            StartupAvailability::Available | StartupAvailability::LooksOff
        ))
        .on_activate(move |window, cx| callback(action, window, cx));
        actions.push(if destructive {
            MaintenanceControl::destructive(button)
        } else {
            MaintenanceControl::from(button.into_any_element())
        });
    }
    let mut report = div().flex().flex_col().flex_1().min_h_0().min_w_0();
    if let Some(message) = vm.working_message() {
        report = report.child(div().whitespace_normal().child(message));
    }
    report = report.child(LogFrame::new(logs, LogSource::Database, vm.report.clone()).fill());
    MaintenancePage::new(
        SettingsContent::DatabaseTools.label(),
        navigation,
        actions,
        body.into_any_element(),
        report.into_any_element(),
    )
    .selector(PageMenu::new(
        "database-task-menu",
        DatabaseVm::task_menu(),
        vm.task.choices(),
        task_callback.clone(),
    ))
    .into_any_element()
}
