//! Button primitive — Apple HIG-aligned variants and sizes.
//!
//! Implemented natively (no `gpui_component::Button` dependency) so the
//! token system fully owns the visual contract: every color, padding, and
//! radius resolves through [`crate::ui::tokens`]. Click handlers are plain
//! callbacks — the primitive owns no state.
//! Keyboard actions share visible focus chrome (ADRs 0033/0034/0069).
//! Focused action buttons reserve Enter from pane shortcuts (ADR 0071).
//! A button with a label is a pill and an icon button is a circle
//! (musicindex ADR 0020 R-ACT-2).
//!
//! Size selection follows the HIG button rule: every variant ships with
//! ≥ 14pt **semibold** label text so filled / tinted variants qualify as
//! "large text" and meet WCAG AA at the 3:1 threshold (which our
//! `OnAccent` / `OnSuccess` / etc. tokens are designed to clear).

#![warn(clippy::pedantic)]

use std::rc::Rc;
use std::time::Duration;

use gpui::{
    div, prelude::*, px, App, ClickEvent, ElementId, FontWeight, IntoElement, KeyDownEvent,
    MouseButton, RenderOnce, Rgba, Window,
};

use crate::localization;
use crate::ui::control_styles::ControlStyle;
use crate::ui::focus_ring::{focus_ring_shows, focused_control_probe};
use crate::ui::icons::{Icon, IconName, IconSize};
use crate::ui::layouts as layout;
use crate::ui::tokens::{
    flatten_over, resolve_color, Appearance, Environment, FontSize, Radius, ScaleFactor,
    SemanticColor, Size, Spacing,
};

use super::selected_look::selected_look;
use super::tooltip::Tooltip;

/// HIG button styles.
///
/// * **Filled** — high-emphasis primary action. Solid accent fill.
/// * **Tinted** — medium-emphasis. The accent tint with accent text.
/// * **Plain** — an icon button or a menu item. Transparent background. An icon
///   button is accent. A menu item has the text color, and its icon is accent
///   (musicindex ADR 0043 R-LIST-6 item 3). With a text label and centered content
///   it draws as Neutral (musicindex ADR 0042 R-ACT-6).
/// * **Neutral** — a command that changes no stored data. The text color on the
///   neutral fill (musicindex ADR 0042 R-ACT-5).
/// * **Selected** — a selected tab, segment or letter. The selected look of
///   musicindex ADR 0051 R-SELECT-1 with the text color. Only an icon is
///   accent.
/// * **Destructive** — dangerous action. A red label on the danger tint, never
///   a fill (musicindex ADR 0020 R-ACT-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonVariant {
    Filled,
    Tinted,
    Plain,
    Neutral,
    Selected,
    Destructive,
}

/// Button visual-height tier. The primitive wraps every size in the shared
/// 44pt minimum hit-target contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonSize {
    /// 28pt height — toolbar, inline list actions.
    Sm,
    /// 32pt height — default.
    Md,
    /// 40pt height — primary CTAs in dialogs / sheets.
    Lg,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ButtonContentAlignment {
    Center,
    Leading,
}

/// Text treatment applied to a button label.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ButtonLabelTreatment {
    /// Render the label without text decoration.
    #[default]
    Plain,
    /// Render the label with strike-through text decoration.
    LineThrough,
}

impl ButtonLabelTreatment {
    const fn line_through(self) -> bool {
        matches!(self, Self::LineThrough)
    }
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;
type ActivateHandler = Rc<dyn Fn(&mut Window, &mut App) + 'static>;

const BUTTON_KEY_CONTEXT: &str = "ActionButton";

gpui::actions!(
    pointer_context_menu_entry,
    [
        /// Runs the focused button. A pointer menu binds Return and Space to it.
        MenuActivate
    ]
);

/// A tint grows by this alpha under the pointer. A press shows the same
/// fill, because the button sets no fill of its own for a press (musicindex
/// ADR 0131 R-ACT-14 item 2: .03 or less).
pub(crate) const TINT_HOVER_ALPHA_STEP: f32 = 0.03;

/// Marks the layout of a page header with a glow (musicindex ADR 0131
/// R-ACT-14 item 1). A tinted button in it draws a tint plate.
#[derive(Clone, Copy, Default)]
struct InGlowHeader(bool);

impl gpui::Global for InGlowHeader {}

fn in_glow_header(cx: &App) -> bool {
    cx.try_global::<InGlowHeader>().is_some_and(|scope| scope.0)
}

/// Wraps a part of a page that draws over a glow box: the header, or a row
/// below it such as the actions row. Each tinted button in it has an opaque
/// tint plate of `background` below its tint, so the label contrast does not
/// depend on the cover (musicindex ADR 0131 R-ACT-14 item 1). With no glow,
/// the part is unchanged (item 4).
pub(crate) fn glow_plate_scope_if(glow: bool, row: gpui::AnyElement) -> gpui::AnyElement {
    if glow {
        GlowPlateScope(row).into_any_element()
    } else {
        row
    }
}

/// GPUI renders a `RenderOnce` child during the layout of its parent, so the
/// mark holds while each button of the header renders.
struct GlowPlateScope(gpui::AnyElement);

impl IntoElement for GlowPlateScope {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl gpui::Element for GlowPlateScope {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&gpui::GlobalElementId>,
        _inspector: Option<&gpui::InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (gpui::LayoutId, ()) {
        let outer = in_glow_header(cx);
        cx.set_global(InGlowHeader(true));
        let layout_id = self.0.request_layout(window, cx);
        cx.set_global(InGlowHeader(outer));
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&gpui::GlobalElementId>,
        _inspector: Option<&gpui::InspectorElementId>,
        _bounds: gpui::Bounds<gpui::Pixels>,
        _state: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&gpui::GlobalElementId>,
        _inspector: Option<&gpui::InspectorElementId>,
        _bounds: gpui::Bounds<gpui::Pixels>,
        _state: &mut (),
        _prepaint: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0.paint(window, cx);
    }
}

#[derive(IntoElement)]
#[must_use]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each flag is one independent builder option of the button"
)]
pub struct Button {
    id: ElementId,
    variant: ButtonVariant,
    size: ButtonSize,
    label: Option<gpui::SharedString>,
    description: Option<gpui::SharedString>,
    a11y_label: Option<gpui::SharedString>,
    leading_icon: Option<IconName>,
    narrow_hit_target: bool,
    out_of_tab_sequence: bool,
    keep_in_tab_sequence: bool,
    tab_index: isize,
    compact_inset: bool,
    segment_inset: bool,
    on_click: Option<ClickHandler>,
    on_activate: Option<ActivateHandler>,
    on_key_activate: Option<ActivateHandler>,
    focus_handle: Option<gpui::FocusHandle>,
    disabled_focus_target: Option<gpui::FocusHandle>,
    appearance: Option<Appearance>,
    font_size: Option<FontSize>,
    foreground: Option<SemanticColor>,
    border: Option<SemanticColor>,
    control_style: Option<ControlStyle>,
    tooltip: Option<Tooltip>,
    tooltip_show_delay: Option<Duration>,
    full_width: bool,
    truncate_label: bool,
    content_alignment: ButtonContentAlignment,
    disabled: bool,
    looks_off: bool,
    busy: bool,
    selected: bool,
    label_treatment: ButtonLabelTreatment,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, variant: ButtonVariant) -> Self {
        Self {
            id: id.into(),
            variant,
            size: ButtonSize::Md,
            label: None,
            description: None,
            a11y_label: None,
            leading_icon: None,
            narrow_hit_target: false,
            out_of_tab_sequence: false,
            keep_in_tab_sequence: false,
            tab_index: 0,
            compact_inset: false,
            segment_inset: false,
            on_click: None,
            on_activate: None,
            on_key_activate: None,
            focus_handle: None,
            disabled_focus_target: None,
            appearance: None,
            font_size: None,
            foreground: None,
            border: None,
            control_style: None,
            tooltip: None,
            tooltip_show_delay: None,
            full_width: false,
            truncate_label: false,
            content_alignment: ButtonContentAlignment::Center,
            disabled: false,
            looks_off: false,
            busy: false,
            selected: false,
            label_treatment: ButtonLabelTreatment::Plain,
        }
    }

    /// Secondary text for a menu choice; the shared control grows to fit both lines.
    pub fn description(mut self, description: impl Into<gpui::SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn filled(id: impl Into<ElementId>) -> Self {
        Self::new(id, ButtonVariant::Filled)
    }
    pub fn tinted(id: impl Into<ElementId>) -> Self {
        Self::new(id, ButtonVariant::Tinted)
    }
    pub fn plain(id: impl Into<ElementId>) -> Self {
        Self::new(id, ButtonVariant::Plain)
    }
    pub fn destructive(id: impl Into<ElementId>) -> Self {
        Self::new(id, ButtonVariant::Destructive)
    }

    pub fn label(mut self, label: impl Into<gpui::SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn a11y_label(mut self, label: impl Into<gpui::SharedString>) -> Self {
        self.a11y_label = Some(label.into());
        self
    }

    pub fn tooltip(mut self, label: impl Into<gpui::SharedString>) -> Self {
        self.tooltip = Tooltip::non_empty(label);
        self
    }

    pub fn tooltip_show_delay(mut self, delay: Duration) -> Self {
        self.tooltip_show_delay = Some(delay);
        self
    }

    /// Removes the minimum width of the hit area, for a row of one-letter
    /// buttons that must fit on one line. The minimum height stays.
    /// Keeps the button out of the Tab sequence. Its click and its visual
    /// stay. A second copy of a control uses this, so only one copy is a
    /// tab stop (ADR 0090 Decision 5).
    pub const fn out_of_tab_sequence(mut self) -> Self {
        self.out_of_tab_sequence = true;
        self
    }

    /// Sets the Tab index of the button. GPUI sorts the Tab stops by index,
    /// then by paint order. A button inside a list that is one Tab stop with
    /// index 1 uses index 1, so Tab reaches it after the list (ADR 0092
    /// Decision 1).
    pub const fn tab_index(mut self, index: isize) -> Self {
        self.tab_index = index;
        self
    }

    /// Keeps the button in the Tab sequence with the style of a row action. A
    /// link pill in a page header uses this, because it is not in a row (ADR
    /// 0090 invariant "keyboard reach").
    pub const fn keep_in_tab_sequence(mut self) -> Self {
        self.keep_in_tab_sequence = true;
        self
    }

    pub const fn narrow_hit_target(mut self) -> Self {
        self.narrow_hit_target = true;
        self
    }

    /// Gives a pill the smaller side space of a menu item, for a menu trigger in
    /// a header that must stay on one line at each UI scale (ADR 0074).
    pub const fn compact_inset(mut self) -> Self {
        self.compact_inset = true;
        self
    }

    /// The compact segment uses the minimum side space (musicindex ADR 0051 R-SEG-1 item 5).
    pub(crate) const fn compact_segment(mut self) -> Self {
        self.segment_inset = true;
        self.size = ButtonSize::Sm;
        self.font_size = Some(FontSize::Caption);
        self
    }

    pub const fn leading_icon(mut self, icon: IconName) -> Self {
        self.leading_icon = Some(icon);
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn control_style(mut self, style: ControlStyle) -> Self {
        let spec = style.spec();
        self.variant = spec.variant;
        self.size = spec.size;
        self.font_size = Some(spec.font_size);
        self.foreground = spec.foreground;
        self.border = spec.border;
        self.control_style = Some(style);
        self
    }

    pub fn styled(id: impl Into<ElementId>, style: ControlStyle) -> Self {
        Self::new(id, style.spec().variant).control_style(style)
    }

    pub fn danger(self) -> Self {
        self.control_style(ControlStyle::Destructive)
    }

    pub(crate) fn truncate_label(mut self) -> Self {
        self.truncate_label = true;
        self
    }

    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    pub fn align_leading(mut self) -> Self {
        self.content_alignment = ButtonContentAlignment::Leading;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Keep activation with the off look (ADR 0120 Decision 8).
    pub const fn looks_off(mut self, looks_off: bool) -> Self {
        self.looks_off = looks_off;
        self
    }

    fn accessibility_label(&self) -> gpui::SharedString {
        let label = self
            .a11y_label
            .clone()
            .or_else(|| self.label.clone())
            .unwrap_or_default();
        if self.looks_off && !self.disabled && !self.busy {
            localization::message(
                "shell-button-unavailable-accessible",
                &[("button", label.as_ref().into())],
            )
            .into()
        } else {
            label
        }
    }

    /// Marks the button as busy while its action runs (ADR 0101 Decision 12,
    /// musicindex ADR 0026 R-LOADING-1 item 2). A busy button is disabled and
    /// shows a turning spinner in place of its leading icon. The caller gives
    /// the busy label, which ends with "…", through [`Self::label`].
    /// Reduce Motion stops the turn, and the label stays.
    pub const fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// The leading icon. A busy button shows the spinner.
    const fn leading_mark(&self) -> Option<IconName> {
        if self.busy {
            Some(IconName::InProgress)
        } else {
            self.leading_icon
        }
    }

    pub const fn foreground(mut self, color: SemanticColor) -> Self {
        self.foreground = Some(color);
        self
    }

    pub const fn label_treatment(mut self, treatment: ButtonLabelTreatment) -> Self {
        self.label_treatment = treatment;
        self
    }

    pub fn appearance(mut self, appearance: Appearance) -> Self {
        self.appearance = Some(appearance);
        self
    }

    pub fn on_click<F>(mut self, handler: F) -> Self
    where
        F: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// The keyboard activation of a menu trigger. The popover of the trigger
    /// owns its click, so Enter and Space run this handler, and the click does
    /// not. The button takes a tab stop (ADR 0090 invariant "keyboard reach").
    pub fn on_key_activate<F>(mut self, handler: F) -> Self
    where
        F: Fn(&mut Window, &mut App) + 'static,
    {
        self.on_key_activate = Some(Rc::new(handler));
        self
    }

    pub fn on_activate<F>(mut self, handler: F) -> Self
    where
        F: Fn(&mut Window, &mut App) + 'static,
    {
        self.on_activate = Some(Rc::new(handler));
        self
    }

    /// Names the handle that takes the keyboard focus when this button has
    /// it while it is disabled or busy. A disabled button is not a Tab stop,
    /// so the focus must not stay on it (ADR 0101 task 015).
    pub fn focus_target_when_disabled(mut self, target: &gpui::FocusHandle) -> Self {
        self.disabled_focus_target = Some(target.clone());
        self
    }

    /// Track a caller-owned focus handle for keyboard activation and focus restoration.
    pub fn track_focus(mut self, focus_handle: &gpui::FocusHandle) -> Self {
        self.focus_handle = Some(focus_handle.clone());
        self
    }
}

impl gpui_component::Selectable for Button {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}

impl Button {
    fn height(&self, cx: &App) -> gpui::Pixels {
        match self.size {
            ButtonSize::Sm => Size::ButtonSm.scaled(cx),
            ButtonSize::Md => Size::ButtonMd.scaled(cx),
            ButtonSize::Lg => Size::ButtonLg.scaled(cx),
        }
    }

    /// The focus handle of a button in the Tab sequence, and the probe that
    /// gives its bounds while it has the keyboard focus. A keyed handle tells
    /// the render if the button has the focus, so the column can show it (ADR
    /// 0090 invariant "keyboard reach").
    fn focus_for_reveal(
        &self,
        window: &mut Window,
        cx: &mut App,
    ) -> (Option<gpui::FocusHandle>, Option<impl IntoElement>) {
        let focus = self.focus_handle.clone().or_else(|| {
            self.in_tab_sequence().then(|| {
                let key = format!("{:?}-focus", self.id);
                window
                    .use_keyed_state(gpui::SharedString::from(key), cx, |_, cx| cx.focus_handle())
                    .read(cx)
                    .clone()
            })
        });
        let probe = focus
            .as_ref()
            .is_some_and(|focus| focus.is_focused(window) && focus_ring_shows(cx))
            .then(focused_control_probe);
        (focus, probe)
    }

    /// WCAG 2.1.1: each action outside a list row is reachable with Tab. A row
    /// action stays out, or Tab must pass each button of each row, and so does
    /// a letter of the letter bar.
    fn in_tab_sequence(&self) -> bool {
        if self.out_of_tab_sequence {
            return false;
        }
        if self.keep_in_tab_sequence || self.on_key_activate.is_some() {
            return true;
        }
        let row_action = matches!(
            self.control_style,
            Some(ControlStyle::RowAction | ControlStyle::DestructiveRowAction)
        );
        self.on_activate.is_some()
            || self.focus_handle.is_some()
            || (self.on_click.is_some() && !self.narrow_hit_target && !row_action)
    }

    fn min_hit_target(cx: &App) -> gpui::Pixels {
        Size::MinHitTarget.scaled(cx)
    }

    /// R-ACT-2 items 1 and 2: a label gives a pill, and an icon alone gives a
    /// circle. A menu item is a row, so it has the radius of a row
    /// (musicindex ADR 0024).
    const fn radius(&self) -> Radius {
        match self.content_alignment {
            ButtonContentAlignment::Center => Radius::Full,
            ButtonContentAlignment::Leading => Radius::LG,
        }
    }

    /// An icon with no text. Its width is its height, so it is a circle.
    fn is_icon_only(&self) -> bool {
        self.leading_icon.is_some()
            && self.description.is_none()
            && self.label.as_ref().is_none_or(|label| label.is_empty())
    }

    /// The border token. Increase Contrast gives each control a 1 px outline
    /// (musicindex ADR 0068 R-A11Y-1 item 2).
    fn border_token(&self, cx: &App) -> Option<SemanticColor> {
        self.border.or_else(|| {
            Environment::current(cx)
                .increase_contrast
                .then_some(SemanticColor::OpaqueSeparator)
        })
    }

    fn border_width(&self, cx: &App) -> gpui::Pixels {
        if self.border_token(cx).is_some() {
            px(1.0)
        } else {
            px(0.0)
        }
    }

    /// A border takes its width from the inset, so that a selected tab has the
    /// width of the same tab when it is not selected.
    fn with_width(&self, visual: gpui::Div, cx: &App) -> gpui::Div {
        if self.is_icon_only() {
            visual.w(self.height(cx)).flex_none()
        } else {
            visual.px(self.px_inset().scaled(cx) - self.border_width(cx))
        }
    }

    /// A pill has more space at each side than a menu item or a letter of the
    /// letter bar, because the round end cuts into that space.
    fn px_inset(&self) -> Spacing {
        if self.segment_inset {
            return Spacing::XS;
        }
        let compact = self.narrow_hit_target
            || self.compact_inset
            || matches!(self.content_alignment, ButtonContentAlignment::Leading);
        match (self.size, compact) {
            (ButtonSize::Sm, true) => Spacing::SM,
            (ButtonSize::Sm, false) | (ButtonSize::Md | ButtonSize::Lg, true) => Spacing::MD,
            (ButtonSize::Md | ButtonSize::Lg, false) => Spacing::LG,
        }
    }

    fn font_size(&self) -> FontSize {
        match self.size {
            ButtonSize::Sm => FontSize::Caption,
            ButtonSize::Md => FontSize::Body,
            ButtonSize::Lg => FontSize::Headline,
        }
    }

    fn effective_tooltip(&self) -> Option<Tooltip> {
        // R-TOOLTIP-1 item 3: a control with a text label has no tooltip.
        if self.label.as_ref().is_some_and(|label| !label.is_empty()) {
            return None;
        }
        if let Some(tooltip) = self.tooltip.clone() {
            return Some(tooltip);
        }

        if !self
            .control_style
            .is_some_and(ControlStyle::prefers_tooltip)
        {
            return None;
        }

        self.a11y_label
            .clone()
            .or_else(|| self.label.clone())
            .and_then(Tooltip::non_empty)
    }

    /// ADR 0039 task 002: the single label line at `font_role` must fit
    /// inside this button's fixed `.h(self.height(cx))` cap at the active
    /// scale step, before it clips silently. Always holds when `description`
    /// is set: that path swaps in `.h_auto()`, which is not a fixed-height
    /// cap. Debug-only — never changes what release builds render. If this
    /// ever fires, bring the measured mismatch back to ADR 0039; never
    /// shrink the font or grow chrome here to silence it.
    fn debug_assert_label_reservation_fits(&self, font_role: FontSize, cx: &App) {
        let border_width = self.border_width(cx);
        debug_assert!(
            self.description.is_some()
                || layout::button_label_reservation(font_role, ScaleFactor::current(cx))
                    <= layout::available_inner_height(self.height(cx), px(0.0), border_width),
            "ADR 0039 (docs/adr/archive/0039-dynamic-type-ramp.md#wrapping-and-fixed-height-reservation): \
             Button {:?} label at {font_role:?} cannot fit inside its fixed height at this scale \
             step. Fix: report the measured mismatch to ADR 0039; do not shrink the font or grow \
             chrome to pass this check.",
            self.size,
        );
    }

    fn visual_base(&self, radius: gpui::Pixels, cx: &App) -> gpui::Div {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(Spacing::XS.scaled(cx))
            .h(self.height(cx))
            .rounded(radius)
            .font_weight(FontWeight::SEMIBOLD)
    }

    /// A row of a menu or a list of choices: plain, with its content at the
    /// leading edge.
    fn is_menu_item(&self) -> bool {
        matches!(self.variant, ButtonVariant::Plain)
            && matches!(self.content_alignment, ButtonContentAlignment::Leading)
    }

    /// R-LIST-6 item 3: the check mark of a menu item is accent, and each other
    /// icon has the color of its label. A foreground of the caller, such as the
    /// red of a destructive item, stays on its icon too.
    fn icon_color(&self, label_color: Rgba, cx: &App, appearance: Option<Appearance>) -> Rgba {
        if (self.is_menu_item() || matches!(self.variant, ButtonVariant::Selected))
            && self.foreground.is_none()
        {
            resolve_color(cx, SemanticColor::Accent, appearance)
        } else {
            label_color
        }
    }

    /// R-ACT-6 item 1: a button with a text label has a fill. A menu item is a
    /// row, and `Unfilled` names the other items of item 2.
    fn effective_variant(&self) -> ButtonVariant {
        let has_text = self.label.as_ref().is_some_and(|label| !label.is_empty());
        let centered = matches!(self.content_alignment, ButtonContentAlignment::Center);
        match self.variant {
            ButtonVariant::Plain if has_text && centered => match self.control_style {
                Some(ControlStyle::Unfilled) => ButtonVariant::Plain,
                Some(ControlStyle::DestructiveRowAction) => ButtonVariant::Destructive,
                _ => ButtonVariant::Neutral,
            },
            variant => variant,
        }
    }

    fn resolved_colors(&self, cx: &App, appearance: Option<Appearance>) -> (Rgba, Rgba, Rgba) {
        let (mut bg, mut fg, mut hover_bg) = match self.effective_variant() {
            ButtonVariant::Filled => (
                resolve_color(cx, SemanticColor::Accent, appearance),
                resolve_color(cx, SemanticColor::OnAccent, appearance),
                resolve_color(cx, SemanticColor::AccentHover, appearance),
            ),
            ButtonVariant::Tinted => {
                let mut tint = resolve_color(cx, SemanticColor::AccentTint, appearance);
                let mut hover = tint;
                hover.a += TINT_HOVER_ALPHA_STEP;
                // musicindex ADR 0131 R-ACT-14 items 1 and 4: in a header with
                // a glow, the tint and the hover tint lie on an opaque plate
                // of `background` in the shape of the button.
                if in_glow_header(cx) {
                    let plate = resolve_color(cx, SemanticColor::SystemBackground, appearance);
                    tint = flatten_over(tint, plate);
                    hover = flatten_over(hover, plate);
                }
                // musicindex ADR 0130 R-ACT-13: the label of a tinted button.
                (
                    tint,
                    resolve_color(cx, SemanticColor::AccentOnTint, appearance),
                    hover,
                )
            }
            ButtonVariant::Plain => {
                let mut hover = resolve_color(cx, SemanticColor::GroupBackground, appearance);
                hover.a = 0.6;
                let foreground = if self.is_menu_item() {
                    SemanticColor::Label
                } else {
                    SemanticColor::Accent
                };
                (
                    gpui::transparent_black().into(),
                    resolve_color(cx, foreground, appearance),
                    hover,
                )
            }
            ButtonVariant::Neutral => (
                resolve_color(cx, SemanticColor::ButtonFill, appearance),
                resolve_color(cx, SemanticColor::Label, appearance),
                resolve_color(cx, SemanticColor::ButtonFillHover, appearance),
            ),
            // The look draws the fill. A hover keeps the look.
            ButtonVariant::Selected => (
                gpui::transparent_black().into(),
                resolve_color(cx, SemanticColor::Label, appearance),
                gpui::transparent_black().into(),
            ),
            ButtonVariant::Destructive => {
                let tint = resolve_color(cx, SemanticColor::DangerTint, appearance);
                let mut hover = tint;
                hover.a += TINT_HOVER_ALPHA_STEP;
                (
                    tint,
                    resolve_color(cx, SemanticColor::DangerLabel, appearance),
                    hover,
                )
            }
        };
        if let Some(foreground) = self.foreground {
            fg = resolve_color(cx, foreground, appearance);
        }
        // ADR 0125 Decision 1: the selected control has a tint.
        if self.selected {
            bg = resolve_color(cx, SemanticColor::AccentTint, appearance);
        }
        // Reduce Transparency: the hover fill that the variant tunes by alpha
        // becomes opaque. A transparent fill of no color stays as it is.
        if Environment::current(cx).reduce_transparency && hover_bg.a < 1.0 {
            let page = resolve_color(cx, SemanticColor::SystemBackground, appearance);
            hover_bg = flatten_over(hover_bg, page);
        }
        (bg, fg, hover_bg)
    }
}

/// ADR 0097 Decision 4: the fit probe names a button by its label, or by its
/// id when it has no label. The id is the key of the control.
#[cfg(test)]
fn fit_probe_name(id: &ElementId, label: &gpui::SharedString) -> gpui::SharedString {
    if label.is_empty() {
        id.to_string().into()
    } else {
        label.clone()
    }
}

/// In a test binary, the box of the button records a control fit probe.
#[cfg(test)]
fn with_control_fit_probe<E: ParentElement>(
    el: E,
    id: &ElementId,
    label: &gpui::SharedString,
) -> E {
    el.child(super::fit_probe::control_probe(
        fit_probe_name(id, label),
        id.to_string().into(),
    ))
}

#[cfg(not(test))]
fn with_control_fit_probe<E>(el: E, _: &ElementId, _: &gpui::SharedString) -> E {
    el
}

/// `text_box` with the label text. In a test binary, the text also records a
/// fit probe that is linked to the button.
fn text_with_fit_probe(
    text_box: gpui::Div,
    id: &ElementId,
    label: gpui::SharedString,
) -> gpui::Div {
    #[cfg(test)]
    let name = fit_probe_name(id, &label);
    let text = gpui::StyledText::new(label);
    #[cfg(test)]
    let text_box = text_box.child(super::fit_probe::control_text_probe(
        name,
        id.to_string().into(),
        text.layout().clone(),
    ));
    #[cfg(not(test))]
    let _ = id;
    text_box.child(text)
}

impl RenderOnce for Button {
    #[expect(
        clippy::too_many_lines,
        reason = "the button renderer applies its shared visual and interaction contract in one pass"
    )]
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let min_hit_target = Self::min_hit_target(cx);
        let font_role = self.font_size.unwrap_or_else(|| self.font_size());
        let font = font_role.scaled(cx);
        let radius = self.radius().scaled(cx);
        let appearance = self.appearance;

        self.debug_assert_label_reservation_fits(font_role, cx);

        let (bg, fg, hover_bg) = self.resolved_colors(cx, appearance);
        let border = self.border_token(cx);
        let icon_color = self.icon_color(fg, cx, appearance);
        // ADR 0120 Decision 8 item 1: the off look fades the fill, the
        // label, the icon and the border. The focus ring keeps its full
        // color, so it is not under a group opacity.
        let off_look = self.looks_off && !self.disabled && !self.busy;
        let fade = |color: Rgba| {
            if off_look {
                Rgba {
                    a: color.a * OFF_LOOK_OPACITY,
                    ..color
                }
            } else {
                color
            }
        };
        let ring_fill = bg;
        let (bg, fg, icon_color) = (fade(bg), fade(fg), fade(icon_color));

        let label = self.label.clone().unwrap_or_default();
        let on_click = self.on_click.clone();
        let on_activate = self.on_activate.clone();
        let on_key_activate = self.on_key_activate.clone();
        let (focus, reveal_probe) = self.focus_for_reveal(window, cx);
        let disabled = self.disabled || self.busy;
        if let (true, Some(own), Some(target)) = (
            disabled,
            focus.as_ref(),
            self.disabled_focus_target.as_ref(),
        ) {
            if own.is_focused(window) {
                window.focus(target, cx);
            }
        }
        // The probe exists only while the keyboard focus shows the ring.
        let ring = (reveal_probe.is_some() && !disabled)
            .then(|| RingPlacement::for_fill(ring_fill, appearance, cx));
        let full_width = self.full_width;
        let content_alignment = self.content_alignment;
        let label_treatment = self.label_treatment;
        let tooltip = self.effective_tooltip();
        let in_tab_sequence = self.in_tab_sequence();
        let tab_index = self.tab_index;
        let leading_icon = self.leading_mark();
        let turning = self.busy;
        let icon_only = self.is_icon_only();

        let selected_look_shown = matches!(self.effective_variant(), ButtonVariant::Selected);
        let mut visual = self
            .visual_base(radius, cx)
            .bg(bg)
            .text_color(fg)
            .text_size(font);

        visual = self.with_width(visual, cx);
        if self.truncate_label {
            visual = visual.min_w_0();
        }
        // The look comes before the ring, so the ring shows over it.
        if selected_look_shown {
            visual = selected_look(visual, radius, appearance, cx);
        }
        visual = shown_button_marks(visual, &self.id, ring, (radius, appearance), cx);

        visual = match content_alignment {
            ButtonContentAlignment::Center => visual.justify_center(),
            ButtonContentAlignment::Leading => visual.justify_start(),
        };

        if let Some(border) = border {
            visual = visual
                .border_1()
                .border_color(fade(resolve_color(cx, border, appearance)));
        }

        if full_width {
            visual = visual.w_full();
        }

        let hit_target = hit_target_base(self.id.clone())
            .aria_label(self.accessibility_label())
            .children(reveal_probe);
        let mut hit_target = with_control_fit_probe(hit_target, &self.id, &label)
            .when(!self.narrow_hit_target, |el| el.min_w(min_hit_target))
            .min_h(min_hit_target)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer();

        if full_width {
            hit_target = hit_target.w_full();
        }
        if self.truncate_label {
            hit_target = hit_target.min_w_0();
        }

        if let Some(tooltip) = tooltip {
            if let Some(delay) = self.tooltip_show_delay {
                hit_target = hit_target.tooltip_show_delay(delay);
            }
            hit_target = hit_target.tooltip(move |window, cx| tooltip.build(window, cx));
        }

        if disabled {
            hit_target = hit_target.opacity(OFF_LOOK_OPACITY).cursor_default();
        } else {
            // A hover fill would replace the gradient of the selected look.
            if !selected_look_shown && !self.looks_off {
                visual = visual.hover(move |s| s.bg(hover_bg));
            }
            if on_click.is_some() || on_activate.is_some() {
                hit_target = hit_target.on_mouse_down(MouseButton::Left, move |_, _, _| {});
            }
            if let Some(handler) = on_activate.clone() {
                hit_target = hit_target.on_click(move |event, window, cx| {
                    // GPUI also clicks on key-up. Key-down below already
                    // owns keyboard activation (ADR 0069).
                    if pointer_activation_click(event) {
                        handler(window, cx);
                    }
                });
            } else if let Some(handler) = on_click {
                hit_target = hit_target.on_click(move |event, window, cx| {
                    handler(event, window, cx);
                });
            }
            // Menu triggers delegate activation to their popover, but keep
            // the shared focus chrome and tab stop (ADR 0074).
            if in_tab_sequence {
                hit_target = keyboard_button_focus(hit_target, focus, tab_index, cx)
                    .tab_index(tab_index)
                    .rounded(radius);
            }
            if let Some(handler) = on_activate.or(on_key_activate) {
                hit_target = on_keyboard_activate(hit_target, handler);
            }
        }

        if let Some(icon) = leading_icon {
            visual = visual.child(button_icon(icon, icon_color, turning));
        }
        let text_box = div()
            .when(label_treatment.line_through(), Styled::line_through)
            .when(self.truncate_label, |el| el.min_w_0().truncate());
        let label = text_with_fit_probe(text_box, &self.id, label);
        // An empty label takes a gap of its own, and that gap moves the icon of
        // an icon button away from the center of its circle.
        if icon_only {
            return hit_target.child(visual);
        }
        if let Some(description) = self.description {
            visual = visual.h_auto().py(Spacing::SM.scaled(cx)).min_w_0();
            hit_target.child(visual.child(button_description(label, description, cx)))
        } else {
            hit_target.child(visual.child(label))
        }
    }
}

/// The hit area of a button with the element id `id`. In a test, the id is
/// also the debug selector, so a test can find the button by its id (ADR
/// 0084 task 030).
fn hit_target_base(id: ElementId) -> gpui::Stateful<gpui::Div> {
    #[cfg(test)]
    let selector = id.to_string();
    // Relative, so the focus probe of a focused button covers the hit area.
    let target = div().id(id).relative();
    #[cfg(test)]
    let target = target.debug_selector(move || selector);
    target
}

fn button_icon(icon: IconName, color: Rgba, turning: bool) -> gpui::Div {
    let element = div().flex().flex_none().child(
        Icon::new(icon)
            .size(IconSize::Transport)
            .color(color)
            .turning(turning),
    );
    #[cfg(test)]
    let element = element.debug_selector(|| "button-icon".to_owned());
    element
}

/// The test selector of the shown button, and its ring while the keyboard
/// focus shows it. ADR 0101 Decision 1: the ring touches the shown button, not
/// the larger hit target.
/// The opacity of a disabled button and of the off look (ADR 0120 Decision
/// 8 item 1).
const OFF_LOOK_OPACITY: f32 = 0.4;

fn shown_button_marks(
    visual: gpui::Div,
    id: &ElementId,
    ring: Option<RingPlacement>,
    (radius, appearance): (gpui::Pixels, Option<Appearance>),
    cx: &App,
) -> gpui::Div {
    #[cfg(test)]
    let visual = {
        let selector = format!("{id}-shown");
        visual.debug_selector(move || selector)
    };
    #[cfg(not(test))]
    let _ = id;
    match ring {
        Some(placement) => visual
            .relative()
            .child(focus_ring_layer(radius, appearance, placement, cx)),
        None => visual,
    }
}

/// Where the ring of a focused button goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RingPlacement {
    /// The ring is on the edge of the shown button, with no gap.
    OnEdge,
    /// The ring is 2 px outside the shown button, and the page background
    /// shows in the gap. A ring in the color of the fill does not show on the
    /// fill.
    Outside,
}

impl RingPlacement {
    /// musicindex ADR 0073 R-FOCUS-2 item 6: a control whose fill is the accent color or the focus color
    /// has its ring 2 px outside the control. Each other control has the ring
    /// on its edge (ADR 0101 Decision 1).
    fn for_fill(fill: Rgba, appearance: Option<Appearance>, cx: &App) -> Self {
        let accent = resolve_color(cx, SemanticColor::Accent, appearance);
        let focus = resolve_color(cx, SemanticColor::Focus, appearance);
        if fill == accent || fill == focus {
            Self::Outside
        } else {
            Self::OnEdge
        }
    }
}

/// The ring of a focused button. It takes no pointer input. Only keyboard
/// focus makes the caller add it (R-FOCUS-1).
fn focus_ring_layer(
    radius: gpui::Pixels,
    appearance: Option<Appearance>,
    placement: RingPlacement,
    cx: &App,
) -> gpui::Div {
    let width = layout::scaled_dimension(layout::CONTROL_FOCUS_RING_WIDTH, cx);
    let layer = div().absolute();
    let layer = match placement {
        RingPlacement::OnEdge => layer.inset_0().rounded(radius),
        RingPlacement::Outside => {
            let out =
                width + layout::scaled_dimension(layout::CONTROL_FOCUS_RING_FILLED_OFFSET, cx);
            layer
                .top(-out)
                .left(-out)
                .right(-out)
                .bottom(-out)
                .rounded(radius + out)
        }
    };
    let layer =
        layer
            .border(width)
            .border_color(resolve_color(cx, SemanticColor::Focus, appearance));
    #[cfg(test)]
    let layer = layer.debug_selector(|| "button-focus-ring".to_owned());
    layer
}

/// The Tab stop and the key context of a button. The hit target keeps a
/// transparent border, so the layout stays the same as before (ADR 0069). The
/// visible ring is `focus_ring_layer` on the shown button.
fn keyboard_button_focus(
    target: gpui::Stateful<gpui::Div>,
    focus_handle: Option<gpui::FocusHandle>,
    tab_index: isize,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let focus_ring_width = layout::scaled_dimension(layout::CONTROL_FOCUS_RING_WIDTH, cx);
    target
        .key_context(BUTTON_KEY_CONTEXT)
        .border(focus_ring_width)
        .border_color(gpui::transparent_black())
        .when_some(focus_handle, |button, handle| {
            // GPUI skips its automatic tab-stop setup for supplied handles.
            button.track_focus(&handle.tab_index(tab_index).tab_stop(true))
        })
}

fn button_description(
    label: impl IntoElement,
    description: gpui::SharedString,
    cx: &App,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .gap(Spacing::XXS.scaled(cx))
        .child(label)
        .child(
            div()
                .text_size(FontSize::Micro.scaled(cx))
                .font_weight(FontWeight::NORMAL)
                .child(description),
        )
}

fn pointer_activation_click(event: &ClickEvent) -> bool {
    matches!(event, ClickEvent::Mouse(_))
}

/// Runs `handler` on Return and Space. A pointer menu binds those keys to
/// [`MenuActivate`], so the pane cannot take the key before the entry (ADR
/// 0092).
fn on_keyboard_activate(
    target: gpui::Stateful<gpui::Div>,
    handler: ActivateHandler,
) -> gpui::Stateful<gpui::Div> {
    let action_handler = handler.clone();
    target
        .on_action(move |_: &MenuActivate, window, cx| action_handler(window, cx))
        .on_key_down(move |event, window, cx| {
            // GPUI also clicks on key-up. Key-down owns keyboard activation
            // (ADR 0069).
            if keyboard_activation_key(event) {
                cx.stop_propagation();
                handler(window, cx);
            }
        })
}

fn keyboard_activation_key(event: &KeyDownEvent) -> bool {
    !event.is_held
        && (matches!(event.keystroke.key.as_str(), "enter" | "space")
            || event.keystroke.key_char.as_deref() == Some(" "))
}

#[cfg(test)]
mod tests {
    #[test]
    fn adr_0120_button_label_reports_only_the_off_look() {
        let button = super::Button::plain("submit")
            .label("Add")
            .a11y_label("Add the event");
        assert_eq!(button.accessibility_label().as_ref(), "Add the event");
        let button = button.looks_off(true);
        assert_eq!(
            button.accessibility_label().as_ref(),
            "Add the event, unavailable"
        );
        assert_eq!(
            button.disabled(true).accessibility_label().as_ref(),
            "Add the event"
        );
    }

    struct OffButtonRoot {
        focus: gpui::FocusHandle,
        clicks: std::rc::Rc<std::cell::Cell<usize>>,
        disabled: bool,
        busy: bool,
    }

    impl gpui::Render for OffButtonRoot {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            let clicks = self.clicks.clone();
            div().size_full().track_focus(&self.focus).child(
                Button::plain("off-submit")
                    .label("Add")
                    .looks_off(true)
                    .disabled(self.disabled)
                    .busy(self.busy)
                    .on_activate(move |_, _| clicks.set(clicks.get() + 1)),
            )
        }
    }

    #[gpui::test]
    fn adr_0120_off_button_keeps_tab_click_and_keyboard_but_disabled_wins(
        cx: &mut gpui::TestAppContext,
    ) {
        cx.update(gpui_component::init);
        let clicks = std::rc::Rc::new(std::cell::Cell::new(0));
        let root_clicks = clicks.clone();
        let (root, cx) = cx.add_window_view(|_, cx| OffButtonRoot {
            focus: cx.focus_handle(),
            clicks: root_clicks,
            disabled: false,
            busy: false,
        });
        let focus = cx.update(|_, cx| root.read(cx).focus.clone());
        cx.update(|window, cx| {
            window.activate_window();
            window.focus(&focus, cx);
            window.draw(cx).clear(cx);
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        assert!(!cx.update(|window, _| focus.is_focused(window)));
        cx.simulate_keystrokes("enter");
        assert_eq!(clicks.get(), 1);
        let center = cx.debug_bounds("off-submit").unwrap().center();
        cx.simulate_click(center, gpui::Modifiers::none());
        assert_eq!(clicks.get(), 2);
        for busy in [false, true] {
            root.update(cx, |root, _| {
                root.disabled = !busy;
                root.busy = busy;
            });
            cx.update(|window, cx| {
                window.focus(&focus, cx);
                window.draw(cx).clear(cx);
                window.focus_next(cx);
                window.draw(cx).clear(cx);
            });
            assert!(cx.update(|window, _| focus.is_focused(window)));
            cx.simulate_click(center, gpui::Modifiers::none());
            assert_eq!(clicks.get(), 2);
        }
    }

    use super::*;

    /// R-LOADING-1 item 2: a busy button shows the turning spinner in place of
    /// its icon. Its label stays, and the button takes no click.
    #[test]
    fn a_busy_button_shows_the_spinner_and_keeps_its_label() {
        let idle = Button::styled("idle", ControlStyle::Primary)
            .leading_icon(IconName::Close)
            .label("Add");
        assert_eq!(idle.leading_mark(), Some(IconName::Close));
        let busy = Button::styled("busy", ControlStyle::Primary)
            .leading_icon(IconName::Close)
            .label("Adding…")
            .busy(true);
        assert_eq!(busy.leading_mark(), Some(IconName::InProgress));
        assert_eq!(busy.label.as_deref(), Some("Adding…"));
        let plain_busy = Button::styled("plain", ControlStyle::Primary)
            .label("Adding…")
            .busy(true);
        assert_eq!(plain_busy.leading_mark(), Some(IconName::InProgress));
    }

    /// ADR 0101 Decision 11, Increase Contrast: each control has a 1 px
    /// outline. Without the setting a plain button has none.
    #[gpui::test]
    fn increase_contrast_gives_each_button_a_one_pixel_outline(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            let button = Button::styled("outline", ControlStyle::Primary).label("Open");
            assert_eq!(button.border_token(cx), None);
            assert_eq!(button.border_width(cx), px(0.0));
            Environment {
                increase_contrast: true,
                ..Environment::default()
            }
            .install(cx);
            assert_eq!(
                button.border_token(cx),
                Some(SemanticColor::OpaqueSeparator)
            );
            assert_eq!(button.border_width(cx), px(1.0));
        });
    }

    /// musicindex ADR 0131 R-ACT-14 items 1 and 4: in a header with a glow,
    /// a tinted button lies on an opaque plate of `background`. Outside it,
    /// the tint stays part transparent. The label does not change.
    /// Fix: keep the plate in `resolved_colors` and the scope in `CoverBackdrop`.
    #[gpui::test]
    fn a_tinted_button_in_a_glow_header_has_a_tint_plate(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            let button = Button::tinted("plate").label("Download");
            let (bg, fg, hover) = button.resolved_colors(cx, None);
            assert!(
                bg.a < 1.0 && hover.a < 1.0,
                "no plate outside a glow header"
            );
            cx.set_global(InGlowHeader(true));
            let plate = resolve_color(cx, SemanticColor::SystemBackground, None);
            let (plated_fill, plated_label, plated_hover) = button.resolved_colors(cx, None);
            assert_eq!(plated_fill, flatten_over(bg, plate));
            assert_eq!(plated_hover, flatten_over(hover, plate));
            assert_eq!(plated_label, fg, "a plate does not change the label");
            cx.set_global(InGlowHeader(false));
            assert_eq!(button.resolved_colors(cx, None).0, bg);
        });
    }

    /// Reduce Transparency: the hover fill of a plain button is opaque.
    #[gpui::test]
    fn reduce_transparency_gives_a_button_an_opaque_hover_fill(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            let button = Button::plain("hover").label("Open");
            assert!(button.resolved_colors(cx, None).2.a < 1.0);
            Environment {
                reduce_transparency: true,
                ..Environment::default()
            }
            .install(cx);
            assert!((button.resolved_colors(cx, None).2.a - 1.0).abs() < f32::EPSILON);
        });
    }

    /// musicindex ADR 0020 R-ACT-2: each role gives a pill, a menu item keeps
    /// the radius of a row, and an icon alone is a circle.
    #[test]
    fn button_shape_follows_the_shared_rule() {
        for style in [
            ControlStyle::Primary,
            ControlStyle::Secondary,
            ControlStyle::Neutral,
            ControlStyle::Destructive,
            ControlStyle::RowAction,
            ControlStyle::MetadataAction,
            ControlStyle::SelectedTab,
        ] {
            assert_eq!(
                Button::styled("role", style).label("Open").radius(),
                Radius::Full,
                "musicindex ADR 0020 R-ACT-2: {style:?} must be a pill. Fix the radius in \
                 Button::radius, not at the caller."
            );
        }
        assert_eq!(Button::plain("menu").align_leading().radius(), Radius::LG);

        let icon = Button::styled("icon", ControlStyle::ToolbarIcon).leading_icon(IconName::Add);
        assert!(icon.is_icon_only());
        assert!(icon.label("").is_icon_only());
        assert!(!Button::plain("text")
            .leading_icon(IconName::Add)
            .label("Add")
            .is_icon_only());
    }

    /// musicindex ADR 0042 R-ACT-6: each role with a text label has a fill. Only
    /// `Unfilled`, a menu item and an icon button have none. Fix: give the button a
    /// role of R-ACT-4, or name the item in R-ACT-6 item 2.
    #[test]
    fn a_button_with_a_text_label_has_a_fill() {
        for style in [
            ControlStyle::Primary,
            ControlStyle::Secondary,
            ControlStyle::Neutral,
            ControlStyle::CompactAction,
            ControlStyle::Destructive,
            ControlStyle::RowAction,
            ControlStyle::ToolbarIcon,
            ControlStyle::DestructiveRowAction,
            ControlStyle::MetadataAction,
            ControlStyle::SelectedTab,
        ] {
            assert_ne!(
                Button::styled("role", style)
                    .label("Open")
                    .effective_variant(),
                ButtonVariant::Plain,
                "musicindex ADR 0042 R-ACT-6: {style:?} with a text label has no fill."
            );
        }
        assert_eq!(
            Button::plain("plain").label("Open").effective_variant(),
            ButtonVariant::Neutral
        );
        assert_eq!(
            Button::styled("remove", ControlStyle::DestructiveRowAction)
                .label("Remove")
                .effective_variant(),
            ButtonVariant::Destructive
        );
        assert_eq!(
            Button::styled("letter", ControlStyle::Unfilled)
                .label("A")
                .effective_variant(),
            ButtonVariant::Plain
        );
        assert_eq!(
            Button::plain("menu")
                .label("A to Z")
                .align_leading()
                .effective_variant(),
            ButtonVariant::Plain
        );
        assert_eq!(
            Button::styled("icon", ControlStyle::ToolbarIcon)
                .leading_icon(IconName::Add)
                .effective_variant(),
            ButtonVariant::Plain
        );
    }

    /// musicindex ADR 0043 R-LIST-6 item 3: a menu item has the text color and an
    /// accent icon. A destructive item keeps its red on both. Fix: `is_menu_item`.
    #[test]
    fn a_menu_item_has_the_text_color_and_an_accent_icon() {
        let item = Button::plain("menu").label("Newest").align_leading();
        assert!(item.is_menu_item());
        assert!(item.foreground.is_none());

        let centered = Button::plain("centered").label("Open");
        assert!(!centered.is_menu_item());

        let red = Button::styled("remove", ControlStyle::DestructiveRowAction)
            .label("Remove")
            .align_leading();
        assert_eq!(red.foreground, Some(SemanticColor::DangerLabel));
    }

    #[test]
    fn leading_icon_uses_semantic_icon_role() {
        let button = Button::plain("new-playlist").leading_icon(IconName::Add);

        assert_eq!(button.leading_icon, Some(IconName::Add));
    }

    #[test]
    fn menu_buttons_can_align_content_to_leading_edge() {
        let button = Button::plain("playlist-choice")
            .full_width()
            .align_leading();

        assert!(button.full_width);
        assert_eq!(button.content_alignment, ButtonContentAlignment::Leading);
    }

    #[test]
    fn button_carries_contract_accessibility_label() {
        let button = Button::plain("remove").a11y_label("Remove feed from library");

        assert_eq!(
            button.a11y_label,
            Some(gpui::SharedString::from("Remove feed from library"))
        );
    }

    #[test]
    fn row_action_tooltip_uses_accessibility_label() {
        let button = Button::styled("remove", ControlStyle::RowAction)
            .leading_icon(IconName::Close)
            .a11y_label("Remove feed from library");

        assert_eq!(
            button
                .effective_tooltip()
                .expect("row action has tooltip")
                .label(),
            gpui::SharedString::from("Remove feed from library")
        );
    }

    #[test]
    fn label_treatment_records_text_treatment() {
        let button = Button::plain("excluded").label_treatment(ButtonLabelTreatment::LineThrough);

        assert_eq!(button.label_treatment, ButtonLabelTreatment::LineThrough);
    }

    #[test]
    fn foreground_override_records_token_role() {
        let button = Button::plain("neutral").foreground(SemanticColor::SecondaryLabel);

        assert_eq!(button.foreground, Some(SemanticColor::SecondaryLabel));
    }

    /// ADR 0090 invariant "keyboard reach", walk of 2026-11-07: Tab did not
    /// reach "Add to playlist", "…", "Website" or "RSS" in a page header. A menu
    /// trigger has a key activation, and a link pill keeps its tab stop. A row
    /// action and an opted-out copy stay out.
    #[test]
    fn adr_0090_menu_triggers_and_header_links_take_a_tab_stop() {
        let trigger = Button::styled("menu", ControlStyle::RowAction).on_key_activate(|_, _| {});
        assert!(trigger.in_tab_sequence());
        let link = Button::styled("website", ControlStyle::RowAction)
            .keep_in_tab_sequence()
            .on_click(|_, _, _| {});
        assert!(link.in_tab_sequence());
        let row = Button::styled("row", ControlStyle::RowAction).on_click(|_, _, _| {});
        assert!(!row.in_tab_sequence());
        let copy = Button::styled("copy", ControlStyle::RowAction)
            .on_key_activate(|_, _| {})
            .out_of_tab_sequence();
        assert!(!copy.in_tab_sequence());
    }

    #[test]
    fn activate_handler_records_keyboard_activation_path() {
        let button = Button::plain("cycle-filter").on_activate(|_, _| {});

        assert!(button.on_activate.is_some());
    }

    #[test]
    fn adr_0069_keyboard_press_and_synthesized_release_activate_once() {
        for (key, button) in [
            ("enter", gpui::KeyboardButton::Enter),
            ("space", gpui::KeyboardButton::Space),
        ] {
            let press = KeyDownEvent {
                keystroke: gpui::Keystroke::parse(key).unwrap(),
                is_held: false,
                prefer_character_input: false,
            };
            let held = KeyDownEvent {
                is_held: true,
                ..press.clone()
            };
            let release_click = ClickEvent::Keyboard(gpui::KeyboardClickEvent {
                button,
                ..Default::default()
            });
            // One physical press, repeat events, then GPUI's key-up click.
            let activations = [&press, &held, &held]
                .into_iter()
                .filter(|event| keyboard_activation_key(event))
                .count()
                + usize::from(pointer_activation_click(&release_click));
            assert_eq!(activations, 1, "{key} must not toggle twice");
            assert!(pointer_activation_click(&ClickEvent::Mouse(
                gpui::MouseClickEvent::default()
            )));
        }
    }

    struct ListTabRoot {
        header: gpui::FocusHandle,
        list: gpui::FocusHandle,
        inner: gpui::FocusHandle,
    }

    struct DetailListTabRoot {
        first_control: gpui::FocusHandle,
        last_control: gpui::FocusHandle,
        list: gpui::FocusHandle,
        after_control: gpui::FocusHandle,
    }

    impl gpui::Render for DetailListTabRoot {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            div()
                .size_full()
                .track_focus(&self.list.clone().tab_index(1).tab_stop(true))
                .child(
                    Button::plain("first-page-control")
                        .label("Name")
                        .track_focus(&self.first_control)
                        .on_click(|_, _, _| {}),
                )
                .child(
                    Button::plain("last-page-control")
                        .label("Reverse")
                        .track_focus(&self.last_control)
                        .on_click(|_, _, _| {}),
                )
                .child(
                    Button::plain("after-list-control")
                        .label("Contributor website")
                        .track_focus(&self.after_control)
                        .tab_index(1)
                        .on_click(|_, _, _| {}),
                )
        }
    }

    /// ADR 0092 Decision 1: page controls precede the detail list, and
    /// controls painted after rows follow the list at Tab index 1.
    #[gpui::test]
    fn adr_0092_detail_list_follows_page_controls(cx: &mut gpui::TestAppContext) {
        cx.update(gpui_component::init);
        let (root, cx) = cx.add_window_view(|_, cx| DetailListTabRoot {
            first_control: cx.focus_handle(),
            last_control: cx.focus_handle(),
            list: cx.focus_handle(),
            after_control: cx.focus_handle(),
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
        let (first_control, last_control, list, after_control) = cx.update(|_, cx| {
            let root = root.read(cx);
            (
                root.first_control.clone(),
                root.last_control.clone(),
                root.list.clone(),
                root.after_control.clone(),
            )
        });

        cx.update(|window, cx| window.focus(&first_control, cx));
        cx.update(gpui::Window::focus_prev);
        assert!(
            !cx.update(|window, _| list.is_focused(window)),
            "Shift+Tab from the first page control does not focus the detail list"
        );

        cx.update(|window, cx| window.focus(&last_control, cx));
        cx.update(gpui::Window::focus_next);
        assert!(
            cx.update(|window, _| list.is_focused(window)),
            "Tab from the last page control focuses the detail list"
        );
        cx.update(gpui::Window::focus_next);
        assert!(
            cx.update(|window, _| after_control.is_focused(window)),
            "Tab from the detail list focuses a control after its rows"
        );
    }

    impl gpui::Render for ListTabRoot {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            div()
                .size_full()
                .track_focus(&self.list.clone().tab_index(1).tab_stop(true))
                .child(
                    Button::plain("header")
                        .label("A to Z")
                        .track_focus(&self.header)
                        .on_click(|_, _, _| {}),
                )
                .child(
                    Button::plain("show-more")
                        .label("Show more")
                        .track_focus(&self.inner)
                        .tab_index(1)
                        .on_click(|_, _, _| {}),
                )
        }
    }

    /// ADR 0092 Decision 1, walk of 2026-11-15 (pending human checks section
    /// 17 V2): Tab reached each "Show more" of Artists before the list. The
    /// list column has Tab index 1. A button inside the list with index 1
    /// follows the list, and a header button with index 0 comes first.
    #[gpui::test]
    fn adr_0092_a_button_in_the_list_follows_the_list(cx: &mut gpui::TestAppContext) {
        cx.update(gpui_component::init);
        let (root, cx) = cx.add_window_view(|_, cx| ListTabRoot {
            header: cx.focus_handle(),
            list: cx.focus_handle(),
            inner: cx.focus_handle(),
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
        let (header, list, inner) = cx.update(|_, cx| {
            let root = root.read(cx);
            (root.header.clone(), root.list.clone(), root.inner.clone())
        });
        cx.update(|window, cx| window.focus(&header, cx));
        cx.update(gpui::Window::focus_next);
        assert!(
            cx.update(|window, _| list.is_focused(window)),
            "Tab goes from the header button to the list"
        );
        cx.update(gpui::Window::focus_next);
        assert!(
            cx.update(|window, _| inner.is_focused(window)),
            "ADR 0092 Decision 1: a button inside a list with Tab index 1 \
             follows the list. Give it `Button::tab_index(1)`."
        );
    }

    struct IconRoot;

    impl gpui::Render for IconRoot {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            div().size_full().child(
                Button::styled("centered", ControlStyle::ToolbarIcon)
                    .leading_icon(IconName::Settings)
                    .a11y_label("Rows"),
            )
        }
    }

    /// Walk of 2026-11-06: an empty label took a gap, so the icon was off the
    /// center of its circle. Fix: an icon button renders no label.
    #[gpui::test]
    fn an_icon_is_in_the_center_of_its_circle(cx: &mut gpui::TestAppContext) {
        cx.update(gpui_component::init);
        let (_root, cx) = cx.add_window_view(|_, _| IconRoot);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
        let button = cx.debug_bounds("centered").expect("the button has bounds");
        let icon = cx.debug_bounds("button-icon").expect("the icon has bounds");
        let offset_x = f32::from(button.center().x) - f32::from(icon.center().x);
        let offset_y = f32::from(button.center().y) - f32::from(icon.center().y);
        assert!(
            offset_x.abs() < 0.5 && offset_y.abs() < 0.5,
            "the icon is {offset_x} px and {offset_y} px off the center"
        );
    }

    struct ClickRoot {
        focus: gpui::FocusHandle,
        clicks: std::rc::Rc<std::cell::Cell<usize>>,
    }

    impl gpui::Render for ClickRoot {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            let clicks = self.clicks.clone();
            div().size_full().track_focus(&self.focus).child(
                Button::plain("plain-click")
                    .label("Click")
                    .on_click(move |_, _, _| {
                        clicks.set(clicks.get() + 1);
                    }),
            )
        }
    }

    /// Walk of 2026-11-06: Tab reaches a button with a click handler, and a
    /// mouse click moves the focus to it (ADR 0069 keeps that focus transfer).
    #[gpui::test]
    fn tab_reaches_a_click_button_and_a_click_moves_the_focus(cx: &mut gpui::TestAppContext) {
        cx.update(gpui_component::init);
        let clicks = std::rc::Rc::new(std::cell::Cell::new(0));
        let root_clicks = clicks.clone();
        let (root, cx) = cx.add_window_view(|_, cx| ClickRoot {
            focus: cx.focus_handle(),
            clicks: root_clicks,
        });
        let focus = cx.update(|_, cx| root.read(cx).focus.clone());
        cx.update(|window, cx| {
            window.activate_window();
            window.focus(&focus, cx);
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
        let center = cx
            .debug_bounds("plain-click")
            .expect("the button has bounds")
            .center();
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        assert!(
            !cx.update(|window, _| focus.is_focused(window)),
            "Tab reaches the button"
        );

        cx.update(|window, cx| {
            window.focus(&focus, cx);
            window.draw(cx).clear(cx);
        });
        cx.simulate_click(center, gpui::Modifiers::none());
        assert_eq!(clicks.get(), 1);
        assert!(
            !cx.update(|window, _| focus.is_focused(window)),
            "a mouse click moves the focus to the button"
        );
    }

    struct RingRoot {
        focus: gpui::FocusHandle,
        filled: bool,
    }

    impl gpui::Render for RingRoot {
        fn render(
            &mut self,
            _: &mut gpui::Window,
            _: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            let button = if self.filled {
                Button::filled("ring").label("Download album")
            } else {
                Button::styled("ring", ControlStyle::Neutral).label("Website")
            };
            crate::ui::focus_ring::track_focus_ring_mouse(
                div().id("ring-root").size_full().p(px(20.)),
            )
            .child(button.track_focus(&self.focus).on_click(|_, _, _| {}))
        }
    }

    /// Gives the bounds of the shown button and of its ring after keyboard
    /// focus. It also proves that a click focus shows no ring layer.
    fn ring_and_shown_bounds(
        cx: &mut gpui::TestAppContext,
        filled: bool,
    ) -> (gpui::Bounds<gpui::Pixels>, gpui::Bounds<gpui::Pixels>) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::ui::focus_ring::init(cx);
        });
        let (root, cx) = cx.add_window_view(|_, cx| RingRoot {
            focus: cx.focus_handle(),
            filled,
        });
        let focus = cx.update(|_, cx| root.read(cx).focus.clone());
        cx.update(|window, cx| {
            window.activate_window();
            window.focus(&focus, cx);
            window.draw(cx).clear(cx);
        });
        assert!(
            cx.debug_bounds("button-focus-ring").is_none(),
            "R-FOCUS-1: only keyboard input shows the ring"
        );

        cx.simulate_keystrokes("shift");
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let shown = cx.debug_bounds("ring-shown").expect("the shown button");
        let hit = cx.debug_bounds("ring").expect("the hit target");
        let ring = cx
            .debug_bounds("button-focus-ring")
            .expect("keyboard focus shows the ring layer");
        assert!(hit.size.height > shown.size.height);

        cx.simulate_mouse_down(shown.center(), MouseButton::Left, gpui::Modifiers::none());
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(
            cx.debug_bounds("button-focus-ring").is_none(),
            "R-FOCUS-1 item 3: a click shows no ring layer"
        );
        (ring, shown)
    }

    /// ADR 0101 Decision 1, walk of 2026-11-16: a dark space showed between the
    /// ring and the button. On a neutral button the ring layer has the bounds
    /// of the shown button.
    #[gpui::test]
    fn adr_0101_the_ring_has_the_bounds_of_the_shown_button(cx: &mut gpui::TestAppContext) {
        let (ring, shown) = ring_and_shown_bounds(cx, false);
        assert_eq!(
            ring, shown,
            "ADR 0101 Decision 1: the ring must touch the shown button. Fix: paint it on the shown button."
        );
    }

    /// musicindex ADR 0073 R-FOCUS-2 item 6: on an accent fill the ring is 2 px outside the button, with
    /// a gap of 2 px. A ring in the color of the fill does not show on it.
    #[gpui::test]
    fn adr_0101_an_accent_fill_has_its_ring_outside(cx: &mut gpui::TestAppContext) {
        let (ring, shown) = ring_and_shown_bounds(cx, true);
        let out = px(4.);
        assert_eq!(
            ring,
            gpui::Bounds::new(
                gpui::point(shown.origin.x - out, shown.origin.y - out),
                gpui::size(shown.size.width + out * 2., shown.size.height + out * 2.),
            ),
            "musicindex ADR 0073 R-FOCUS-2 item 6: an accent fill \
             needs its ring 2 px outside. Fix: use RingPlacement::Outside for this fill."
        );
    }

    /// R-TOOLTIP-1 item 1: an icon button with an empty label keeps its tooltip.
    #[test]
    fn icon_button_with_an_empty_label_keeps_its_tooltip() {
        let button = Button::styled("download", ControlStyle::RowAction)
            .leading_icon(IconName::CloudDownload)
            .label("")
            .tooltip("Download");

        assert!(button.effective_tooltip().is_some());
    }

    /// R-TOOLTIP-1 item 3: a control with a text label has no tooltip, also
    /// when a caller gives one.
    #[test]
    fn button_with_a_text_label_has_no_tooltip() {
        let button = Button::styled("sort", ControlStyle::ToolbarIcon)
            .label("Sort A-Z")
            .a11y_label("Sort the list")
            .tooltip("Sort the list");

        assert!(button.effective_tooltip().is_none());
    }

    #[test]
    fn non_compact_button_does_not_invent_tooltip() {
        let button = Button::styled("search", ControlStyle::Primary).label("Search");

        assert!(button.effective_tooltip().is_none());
    }
}
