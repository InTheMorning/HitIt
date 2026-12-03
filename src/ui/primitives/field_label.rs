//! Text for a form field label with a colored mark (`HitIt` ADR 0120).

use std::ops::Range;

use gpui::{div, prelude::*, App, HighlightStyle, SharedString, StyledText};

use crate::ui::tokens::{color, resolve_color, FontSize, SemanticColor};
use crate::view_models::form_field::FormFieldLabel;

/// A text input with the red edge and the error line of a missing field
/// (ADR 0120 Decision 6 items 3 and 5).
///
/// The edge is a 2 px border in `Danger` on a shape that covers the input,
/// so it is inside the shape of the input. The focus ring of gpui-component
/// is outside the input, so the edge does not cover it. The error line has
/// no element id. The accessibility label of the input holds its words.
#[must_use]
pub(crate) fn missing_field(
    control: impl IntoElement,
    missing: bool,
    error_line: &'static str,
    cx: &App,
) -> impl IntoElement {
    use crate::ui::layouts::{scaled_dimension, CONTROL_FOCUS_RING_WIDTH};
    use crate::ui::tokens::{text_input_radius, Spacing};

    div()
        .w_full()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(Spacing::XXS.scaled(cx))
        .child(
            div()
                .relative()
                .w_full()
                .min_w_0()
                .child(control)
                .when(missing, |field| {
                    field.child(
                        div()
                            .absolute()
                            .inset_0()
                            .rounded(text_input_radius(cx))
                            .border(scaled_dimension(CONTROL_FOCUS_RING_WIDTH, cx))
                            .border_color(color(cx, SemanticColor::Danger)),
                    )
                }),
        )
        .when(missing, |body| {
            body.child(
                div()
                    .whitespace_normal()
                    .text_size(FontSize::Caption.scaled(cx))
                    .text_color(color(cx, SemanticColor::DangerLabel))
                    .child(error_line),
            )
        })
}

/// Builds label text with an optional danger-colored range.
#[must_use]
pub(crate) fn field_label(
    text: impl Into<SharedString>,
    mark: Option<Range<usize>>,
    cx: &App,
) -> StyledText {
    let text = StyledText::new(text);
    match mark {
        Some(range) => text.with_highlights([(
            range,
            HighlightStyle {
                color: Some(resolve_color(cx, SemanticColor::Danger, None).into()),
                ..Default::default()
            },
        )]),
        None => text,
    }
}

/// The legend "* Required" at the caption size, above the first field of a
/// form with marks (ADR 0120 Decision 3).
#[must_use]
pub(crate) fn required_legend(cx: &App) -> impl IntoElement {
    let (legend, range) = FormFieldLabel::legend();
    div()
        .text_size(FontSize::Caption.scaled(cx))
        .text_color(color(cx, SemanticColor::SecondaryLabel))
        .child(field_label(legend, Some(range), cx))
}

/// The label of a form field at the caption size, with the mark when the
/// form shows marks (ADR 0120 Decision 3).
#[must_use]
pub(crate) fn caption_field_label(
    label: &FormFieldLabel,
    marks: bool,
    cx: &App,
) -> impl IntoElement {
    let (text, range) = label.marked_label(marks);
    div()
        .text_size(FontSize::Caption.scaled(cx))
        .text_color(color(cx, SemanticColor::SecondaryLabel))
        .child(field_label(text, range, cx))
}
