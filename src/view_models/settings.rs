//! Session-local Settings navigation and existing control contracts (ADR 0069).

#![warn(clippy::pedantic)]

use musicindex_node::Service;

use crate::config::UiScale;
use crate::node_services::{NodeError, NodeSettings, StoredBases};
use crate::theme_profile::ThemeProfile;

use super::form_field::{form_can_submit, FormFieldLabel, RequiredFieldState};
use super::maintenance::{MaintenanceView, PageChoice};
use super::startup::StartupAvailability;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum SettingsGroup {
    #[default]
    General,
    Audio,
    Library,
    Studio,
    Diagnostics,
}

impl SettingsGroup {
    pub(crate) const ALL: [Self; 5] = [
        Self::General,
        Self::Audio,
        Self::Library,
        Self::Studio,
        Self::Diagnostics,
    ];
    /// The most groups that the tab row can hold (ADR 0093 Decision 2).
    pub(crate) const MAX_GROUPS: usize = 5;

    const fn id(self) -> &'static str {
        match self {
            Self::General => "settings-group-general",
            Self::Audio => "settings-group-audio",
            Self::Library => "settings-group-library",
            Self::Studio => "settings-group-studio",
            Self::Diagnostics => "settings-group-diagnostics",
        }
    }

    const fn a11y_label(self) -> &'static str {
        match self {
            Self::General => "Show General settings",
            Self::Audio => "Show Audio settings",
            Self::Library => "Show Library settings",
            Self::Studio => "Show Studio settings",
            Self::Diagnostics => "Show Diagnostics tools",
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Audio => "Audio",
            Self::Library => "Library",
            Self::Studio => "Studio",
            Self::Diagnostics => "Diagnostics",
        }
    }

    /// The sections and rows of the group (ADR 0093 Decision 7). Diagnostics
    /// holds tools, not settings, so it has no section.
    pub(crate) const fn sections(self) -> &'static [SettingsSection] {
        use SettingsContent::{CachedFiles, Defaults, FlacPath, MusicDirectory, Scale, Theme};
        match self {
            Self::General => &[
                SettingsSection {
                    heading: "Appearance",
                    rows: &[Scale, Theme],
                },
                SettingsSection {
                    heading: "Defaults",
                    rows: &[Defaults],
                },
            ],
            Self::Audio => &[SettingsSection {
                heading: "Show player",
                rows: &[
                    SettingsContent::ShowPlayer,
                    SettingsContent::MpvStatus,
                    SettingsContent::TestSound,
                ],
            }],
            Self::Library => &[
                SettingsSection {
                    heading: "Music Index",
                    rows: &SettingsContent::NODE_FIELDS,
                },
                SettingsSection {
                    heading: "Files",
                    rows: &[MusicDirectory, FlacPath],
                },
                // Operator choice, 2026-11-18 (ADR 0093 Decision 7): the audio
                // cache of ADR 0100 is a Library section, not a Diagnostics page.
                SettingsSection {
                    heading: "Audio cache",
                    rows: &[CachedFiles],
                },
            ],
            Self::Studio | Self::Diagnostics => &[],
        }
    }
}

/// One section of a group. The heading is the section heading of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SettingsSection {
    pub(crate) heading: &'static str,
    pub(crate) rows: &'static [SettingsContent],
}

/// One Diagnostics page is mounted at a time (ADR 0074).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum DiagnosticPage {
    #[default]
    Database,
    Configuration,
    Background,
    Session,
}

impl DiagnosticPage {
    pub(crate) const ALL: [Self; 4] = [
        Self::Database,
        Self::Configuration,
        Self::Background,
        Self::Session,
    ];

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Database => "Database",
            Self::Configuration => "Configuration",
            Self::Background => "Background tools",
            Self::Session => "App session",
        }
    }

    pub(crate) const fn contents(self) -> &'static [SettingsContent] {
        match self {
            Self::Database => &[SettingsContent::DatabaseTools],
            Self::Configuration => &[],
            Self::Background => &[SettingsContent::BackgroundReports],
            Self::Session => &[SettingsContent::SessionMaintenance],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsContent {
    ShowPlayer,
    MpvStatus,
    TestSound,
    Scale,
    Theme,
    NodeAddress,
    IndexOverride,
    ImageCacheOverride,
    RelayOverride,
    MusicDirectory,
    FlacPath,
    Defaults,
    BackgroundReports,
    CachedFiles,
    SessionMaintenance,
    DatabaseTools,
}

/// The control of one row (ADR 0093 Decision 7).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsRowControl {
    /// A set of choices, such as the UI scale.
    Choices,
    /// One action.
    Action,
    /// A text field. It is always below the name of its row.
    TextField,
    /// The current value and one action.
    ValueAndAction,
}

impl SettingsRowControl {
    /// True when the control must go below the name, whatever the width.
    pub(crate) const fn always_below(self) -> bool {
        matches!(self, Self::TextField)
    }
}

impl SettingsContent {
    pub(crate) fn form_field_label(self) -> FormFieldLabel {
        if self == Self::NodeAddress {
            FormFieldLabel::required(self.label(), "Add the node address.")
        } else {
            FormFieldLabel::optional(self.label())
        }
    }

    /// The fields of the Settings draft, which one Save writes.
    pub(crate) const DRAFT_FIELDS: [Self; 6] = [
        Self::Scale,
        Self::Theme,
        Self::NodeAddress,
        Self::IndexOverride,
        Self::ImageCacheOverride,
        Self::RelayOverride,
    ];

    pub(crate) const NODE_FIELDS: [Self; 4] = [
        Self::NodeAddress,
        Self::IndexOverride,
        Self::ImageCacheOverride,
        Self::RelayOverride,
    ];

    pub(crate) fn node_field_index(self) -> usize {
        Self::NODE_FIELDS
            .iter()
            .position(|field| *field == self)
            .expect("node settings field")
    }

    fn for_service(service: Option<Service>) -> Self {
        match service {
            // HitIt gives no lyrics override (musicindex ADR 0157 R-NODE-4 item 5).
            None | Some(Service::Lyrics) => Self::NodeAddress,
            Some(Service::Index) => Self::IndexOverride,
            Some(Service::ImageCache) => Self::ImageCacheOverride,
            Some(Service::Relay) => Self::RelayOverride,
        }
    }

    /// True when the Settings draft shows the required marks (ADR 0120
    /// Decision 2).
    #[must_use]
    pub(crate) fn draft_shows_marks() -> bool {
        FormFieldLabel::shows_marks(&Self::DRAFT_FIELDS.map(Self::form_field_label))
    }

    /// The control type of a setting row, or `None` for a Diagnostics item.
    pub(crate) const fn control(self) -> Option<SettingsRowControl> {
        match self {
            Self::Scale | Self::Theme | Self::ShowPlayer => Some(SettingsRowControl::Choices),
            Self::Defaults | Self::CachedFiles | Self::TestSound => {
                Some(SettingsRowControl::Action)
            }
            Self::NodeAddress
            | Self::IndexOverride
            | Self::ImageCacheOverride
            | Self::RelayOverride => Some(SettingsRowControl::TextField),
            Self::MusicDirectory | Self::FlacPath => Some(SettingsRowControl::ValueAndAction),
            Self::MpvStatus
            | Self::BackgroundReports
            | Self::SessionMaintenance
            | Self::DatabaseTools => None,
        }
    }

    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Scale => "UI scale",
            Self::ShowPlayer => "Show player",
            Self::MpvStatus => "mpv status",
            Self::TestSound => "Test sound",
            Self::Theme => "Theme",
            Self::NodeAddress => "Node address",
            Self::IndexOverride => "Index override",
            Self::ImageCacheOverride => "Image cache override",
            Self::RelayOverride => "Relay override",
            Self::MusicDirectory => "Music directory",
            Self::FlacPath => "Audio converter",
            Self::Defaults => "Default values",
            Self::BackgroundReports => "Background tools",
            Self::CachedFiles => "Cached files",
            Self::SessionMaintenance => "App session",
            Self::DatabaseTools => "Database tools",
        }
    }

    pub(crate) const fn help(self) -> &'static str {
        match self {
            Self::Scale => "Scales the interface. Applies immediately; click Save to persist.",
            Self::ShowPlayer => "\"No sound\" is for tests only. Nothing plays, and the Show cannot start.",
            Self::TestSound => "Play a tone to check the speakers.",
            Self::Theme => "Applies immediately. Click Save to persist.",
            Self::NodeAddress => "The address of a Music Index node, for example https://musicindex.org.",
            Self::MusicDirectory => "Current session folder. Open Configuration repair to test and save a different existing folder after ending this session.",
            Self::FlacPath => "Test FLAC and ffmpeg availability, edit the FLAC executable path, and save it with an original-file backup in Converter setup.",
            Self::Defaults => "Resets the General and Library settings to the defaults and saves them.",
            Self::CachedFiles => "Files that a Library removal moved out of the music folder. Delete removes a file for good.",
            Self::IndexOverride => "HitIt uses this base for Index requests.",
            Self::ImageCacheOverride => "HitIt stores this base for a later image cache client.",
            Self::RelayOverride => "HitIt uses this base to create broadcast events.",
            Self::MpvStatus
            | Self::BackgroundReports
            | Self::SessionMaintenance
            | Self::DatabaseTools => "",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsAction {
    Open,
    OpenReport,
    OpenRepair,
    OpenConverter,
    SelectGroup(SettingsGroup),
    SelectDiagnostic(DiagnosticPage),
    SelectView(MaintenanceView),
    Save,
    ResetNode,
    CopyVersion,
    UseDefaults,
    SetScale(UiScale),
    SetTheme(ThemeProfile),
    SelectDriver(crate::config::PlaybackDriver),
    PlayTestSound,
    ContinueFirstStart,
    AnswerTestSound(bool),
    CheckMpv,
}

impl SettingsAction {
    /// True for an action that changes stored data with no undo. "Use
    /// Defaults…" resets and saves the defaults, so it is destructive: it has
    /// the red tint and a confirmation (ADR 0020 R-ACT-3 items 1 and 4,
    /// musicindex ADR 0064 R-ACT-12).
    #[must_use]
    pub(crate) const fn is_destructive(self) -> bool {
        matches!(self, Self::UseDefaults)
    }
}

/// The text of the confirmation of "Use Defaults…".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct UseDefaultsConfirmation {
    pub(crate) title: &'static str,
    pub(crate) message: &'static str,
    pub(crate) cancel_button_id: &'static str,
    pub(crate) cancel_label: &'static str,
    pub(crate) cancel_a11y_label: &'static str,
    pub(crate) confirm_button_id: &'static str,
    pub(crate) confirm_label: &'static str,
    pub(crate) confirm_a11y_label: &'static str,
}

/// The confirmation of "Use Defaults…". Only its confirm button resets and
/// saves the defaults.
#[must_use]
pub(crate) const fn use_defaults_confirmation() -> UseDefaultsConfirmation {
    UseDefaultsConfirmation {
        title: "Use the default settings?",
        message: "This resets the General and Library settings to the defaults and saves them. You cannot undo this.",
        cancel_button_id: "settings-default-cancel",
        cancel_label: "Cancel",
        cancel_a11y_label: "Keep the current settings",
        confirm_button_id: "settings-default-confirm",
        confirm_label: "Use Defaults",
        confirm_a11y_label: "Reset and save the General and Library defaults",
    }
}

/// Only explicit editing actions can produce an effect outside navigation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SettingsEffect {
    Navigate,
    ConfigureConverter,
    Save,
    ResetNode,
    /// Opens the confirmation of "Use Defaults…". Its confirm button resets
    /// and saves the defaults.
    ConfirmUseDefaults,
    CopyVersion,
    SetScale(UiScale),
    SetTheme(ThemeProfile),
    ContinueFirstStart,
    AnswerTestSound(bool),
    CheckMpv,
}

#[derive(Clone, Debug)]
pub(crate) struct SettingsActionDisplay {
    pub(crate) action: SettingsAction,
    pub(crate) id: String,
    pub(crate) label: String,
    pub(crate) a11y_label: String,
    pub(crate) availability: StartupAvailability,
    pub(crate) selected: bool,
}

/// One segment of the group control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SettingsGroupSegment {
    pub(crate) group: SettingsGroup,
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    pub(crate) a11y_label: &'static str,
}

/// The group control below the page bar (ADR 0093 Decision 1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SettingsGroupControl {
    pub(crate) selected: SettingsGroup,
    pub(crate) segments: Vec<SettingsGroupSegment>,
}

#[derive(Debug, Default)]
pub(crate) struct SettingsVm {
    selected: SettingsGroup,
    diagnostic: DiagnosticPage,
    views: [MaintenanceView; 4],
    /// The touched flag of the node address (ADR 0120 Decision 6 item 2).
    endpoint_required: RequiredFieldState,
    saved_node_values: [String; 4],
    node_checking: bool,
    node_error: Option<(SettingsContent, String)>,
}

impl SettingsVm {
    pub(crate) const TITLE: &'static str = "Settings";
    pub(crate) const DIAGNOSTIC_MENU: &'static str = "Choose diagnostics page";
    pub(crate) const SAVE_SCOPE: &'static str =
        "Save applies General and Library controls together. Use Defaults resets and saves these controls; core paths use Configuration repair.";

    pub(crate) fn version_line() -> String {
        crate::build_values::info().version_line()
    }

    /// musicindex ADR 0083 R-VERSION-4. Operator choice of 2026-11-18 (ADR
    /// 0093 Decision 2): the version line is the first row of Diagnostics.
    pub(crate) const fn shows_version(&self) -> bool {
        matches!(self.selected, SettingsGroup::Diagnostics)
    }

    pub(crate) fn version_copy_action() -> Vec<SettingsActionDisplay> {
        vec![SettingsActionDisplay {
            action: SettingsAction::CopyVersion,
            id: "settings-copy-version".into(),
            label: "Copy".into(),
            a11y_label: "Copy the version line".into(),
            availability: StartupAvailability::Available,
            selected: false,
        }]
    }

    pub(crate) const fn shows_configuration_repair(&self) -> bool {
        matches!(self.selected, SettingsGroup::Diagnostics)
            && matches!(self.diagnostic, DiagnosticPage::Configuration)
    }

    pub(crate) const fn diagnostic(&self) -> DiagnosticPage {
        self.diagnostic
    }

    pub(crate) const fn view(&self) -> MaintenanceView {
        self.views[self.diagnostic as usize]
    }

    /// The Diagnostics items of the mounted page. The other groups show
    /// their rows through `sections`.
    pub(crate) const fn contents(&self) -> &'static [SettingsContent] {
        match self.selected {
            SettingsGroup::Diagnostics => self.diagnostic.contents(),
            _ => &[],
        }
    }

    /// The sections and rows of the selected group.
    pub(crate) const fn sections(&self) -> &'static [SettingsSection] {
        self.selected.sections()
    }

    pub(crate) const fn selected(&self) -> SettingsGroup {
        self.selected
    }

    pub(crate) const fn editable(&self) -> bool {
        matches!(
            self.selected,
            SettingsGroup::General | SettingsGroup::Library
        )
    }

    pub(crate) fn dispatch(&mut self, action: SettingsAction) -> SettingsEffect {
        match action {
            SettingsAction::Open => SettingsEffect::Navigate,
            SettingsAction::OpenConverter => SettingsEffect::ConfigureConverter,
            SettingsAction::OpenRepair => {
                self.selected = SettingsGroup::Diagnostics;
                self.diagnostic = DiagnosticPage::Configuration;
                SettingsEffect::Navigate
            }
            SettingsAction::OpenReport => {
                self.diagnostic = DiagnosticPage::Background;
                self.views[self.diagnostic as usize] = MaintenanceView::Report;
                self.selected = SettingsGroup::Diagnostics;
                SettingsEffect::Navigate
            }
            SettingsAction::SelectGroup(group) => {
                if group != self.selected {
                    self.endpoint_required.reset();
                }
                self.selected = group;
                SettingsEffect::Navigate
            }
            SettingsAction::SelectDiagnostic(page) => {
                self.diagnostic = page;
                SettingsEffect::Navigate
            }
            SettingsAction::SelectView(view) => {
                self.views[self.diagnostic as usize] = view;
                SettingsEffect::Navigate
            }
            SettingsAction::Save => SettingsEffect::Save,
            SettingsAction::ResetNode => SettingsEffect::ResetNode,
            SettingsAction::CopyVersion => SettingsEffect::CopyVersion,
            SettingsAction::UseDefaults => SettingsEffect::ConfirmUseDefaults,
            SettingsAction::SetScale(scale) => SettingsEffect::SetScale(scale),
            SettingsAction::SetTheme(profile) => SettingsEffect::SetTheme(profile),
            SettingsAction::SelectDriver(_) | SettingsAction::PlayTestSound => {
                SettingsEffect::Navigate
            }
            SettingsAction::ContinueFirstStart => SettingsEffect::ContinueFirstStart,
            SettingsAction::AnswerTestSound(heard) => SettingsEffect::AnswerTestSound(heard),
            SettingsAction::CheckMpv => SettingsEffect::CheckMpv,
        }
    }

    /// The group control: one segment for each group, in the sequence of
    /// `SettingsGroup::ALL`.
    pub(crate) fn group_control(&self) -> SettingsGroupControl {
        debug_assert!(SettingsGroup::ALL.len() <= SettingsGroup::MAX_GROUPS);
        SettingsGroupControl {
            selected: self.selected,
            segments: SettingsGroup::ALL
                .into_iter()
                .map(|group| SettingsGroupSegment {
                    group,
                    id: group.id(),
                    label: group.label(),
                    a11y_label: group.a11y_label(),
                })
                .collect(),
        }
    }

    pub(crate) fn diagnostic_navigation(&self) -> Vec<PageChoice<SettingsAction>> {
        DiagnosticPage::ALL
            .into_iter()
            .map(|page| {
                PageChoice::new(
                    SettingsAction::SelectDiagnostic(page),
                    page.label(),
                    page == self.diagnostic,
                )
            })
            .collect()
    }

    pub(crate) fn repair_entry() -> Vec<SettingsActionDisplay> {
        vec![SettingsActionDisplay {
            action: SettingsAction::OpenRepair,
            id: "settings-configuration-page".into(),
            label: "Configuration repair".into(),
            a11y_label: "Open Configuration repair".into(),
            availability: StartupAvailability::Available,
            selected: false,
        }]
    }

    pub(crate) fn converter_setup() -> Vec<SettingsActionDisplay> {
        vec![SettingsActionDisplay {
            action: SettingsAction::OpenConverter,
            id: "settings-converter".into(),
            label: super::startup::converter::TITLE.into(),
            a11y_label: "Open Converter setup to edit and test the FLAC executable path".into(),
            availability: StartupAvailability::Available,
            selected: false,
        }]
    }

    fn form_availability(correction_idle: bool) -> StartupAvailability {
        if correction_idle {
            StartupAvailability::Available
        } else {
            StartupAvailability::Working
        }
    }

    /// The action of the row "Default values". It has the red tint and its
    /// confirmation (musicindex ADR 0064 R-ACT-12).
    pub(crate) fn defaults_action(&self, correction_idle: bool) -> Vec<SettingsActionDisplay> {
        if !self.editable() {
            return Vec::new();
        }
        vec![SettingsActionDisplay {
            action: SettingsAction::UseDefaults,
            id: "settings-default".into(),
            label: "Use Defaults…".into(),
            a11y_label: "Reset and save General and Library defaults".into(),
            availability: Self::form_availability(correction_idle && !self.node_checking),
            selected: false,
        }]
    }

    /// The Save action. It stays at the end of the form until ADR 0069 task
    /// 002 moves it to the page bar. Save is off while the node address is empty
    /// (ADR 0120 Decision 7).
    pub(crate) fn edit_actions(
        &self,
        correction_idle: bool,
        endpoint: &str,
    ) -> Vec<SettingsActionDisplay> {
        if !self.editable() {
            return Vec::new();
        }
        let idle = correction_idle && !self.node_checking;
        let availability = if idle && Self::save_off_cause(endpoint).is_some() {
            StartupAvailability::LooksOff
        } else {
            Self::form_availability(idle)
        };
        vec![SettingsActionDisplay {
            action: SettingsAction::Save,
            id: "settings-save".into(),
            label: "Save".into(),
            a11y_label: "Save General and Library settings".into(),
            availability,
            selected: false,
        }]
    }

    /// The cause for Save to be off that ADR 0120 adds to ADR 0118 Decision
    /// 11: the error line of the empty node address.
    #[must_use]
    pub(crate) fn save_off_cause(endpoint: &str) -> Option<&'static str> {
        let label = SettingsContent::NodeAddress.form_field_label();
        (!form_can_submit(std::slice::from_ref(&label), &[endpoint.to_owned()]))
            .then_some(label.error_line)
    }

    /// A press on Save touches the node address (ADR 0120 Decision 8).
    pub(crate) fn touch_endpoint(&mut self) {
        self.endpoint_required.touch();
    }

    /// The focus left the node address field (ADR 0120 Decision 6 item 2).
    pub(crate) fn endpoint_blur(&mut self, endpoint: &str) {
        self.endpoint_required.on_blur(endpoint);
    }

    /// The node address changed (ADR 0120 Decision 6 item 2).
    pub(crate) fn endpoint_change(&mut self, endpoint: &str) {
        self.endpoint_required.on_change(endpoint);
    }

    /// True when the node address row shows red (ADR 0120 Decision 6 item 3).
    #[must_use]
    pub(crate) fn endpoint_missing(&self, endpoint: &str) -> bool {
        SettingsContent::draft_shows_marks() && self.endpoint_required.is_missing(endpoint)
    }

    pub(crate) fn reset_node_action(&self, correction_idle: bool) -> Vec<SettingsActionDisplay> {
        vec![SettingsActionDisplay {
            action: SettingsAction::ResetNode,
            id: "settings-reset-node".into(),
            label: "Reset".into(),
            a11y_label: "Reset the node address and overrides".into(),
            availability: Self::form_availability(correction_idle && !self.node_checking),
            selected: false,
        }]
    }

    pub(crate) fn default_node_values() -> [String; 4] {
        NodeSettings::default().field_values()
    }

    pub(crate) fn set_saved_node_values(&mut self, values: [String; 4]) {
        self.saved_node_values = values;
        self.clear_node_errors();
    }

    pub(crate) fn saved_node_values(&self) -> &[String; 4] {
        &self.saved_node_values
    }

    pub(crate) fn begin_node_check(&mut self) {
        self.clear_node_errors();
        self.node_checking = true;
    }

    pub(crate) fn finish_node_check(
        &mut self,
        result: Result<StoredBases, NodeError>,
    ) -> Option<StoredBases> {
        self.node_checking = false;
        match result {
            Ok(bases) => Some(bases),
            Err(error) => {
                self.node_error = Some((
                    SettingsContent::for_service(error.override_service()),
                    error.to_string(),
                ));
                None
            }
        }
    }

    pub(crate) fn node_worker_stopped(&mut self) {
        self.node_checking = false;
        self.node_error = Some((
            SettingsContent::NodeAddress,
            "HitIt could not check the node. Open HitIt again.".into(),
        ));
    }

    pub(crate) fn node_checking(&self) -> bool {
        self.node_checking
    }

    pub(crate) fn node_check_message(&self) -> Option<&'static str> {
        self.node_checking.then_some("Checking the node…")
    }

    pub(crate) fn clear_node_errors(&mut self) {
        self.node_error = None;
        self.endpoint_required.reset();
    }

    pub(crate) fn clear_node_error_on_edit(&mut self, field: SettingsContent) {
        if self
            .node_error
            .as_ref()
            .is_some_and(|(row, _)| *row == field)
        {
            self.node_error = None;
        }
    }

    pub(crate) fn node_field_error(&self, field: SettingsContent, value: &str) -> Option<&str> {
        if let Some((row, message)) = &self.node_error {
            if *row == field {
                return Some(message);
            }
        }
        (field == SettingsContent::NodeAddress && self.endpoint_missing(value))
            .then_some(field.form_field_label().error_line)
    }

    pub(crate) fn scale_choices(current: UiScale) -> Vec<SettingsActionDisplay> {
        [
            (UiScale::XSmall, "XS", "Extra small"),
            (UiScale::Small, "S", "Small"),
            (UiScale::Medium, "M", "Medium"),
            (UiScale::Large, "L", "Large"),
            (UiScale::XLarge, "XL", "Extra large"),
        ]
        .into_iter()
        .map(|(scale, label, full_label)| SettingsActionDisplay {
            action: SettingsAction::SetScale(scale),
            id: format!("ui-scale-{}", scale.as_str()),
            label: label.into(),
            a11y_label: format!("{full_label} UI scale"),
            availability: StartupAvailability::Available,
            selected: current == scale,
        })
        .collect()
    }

    pub(crate) fn theme_choices(current: ThemeProfile) -> Vec<SettingsActionDisplay> {
        ThemeProfile::USER_SELECTABLE
            .into_iter()
            .map(|profile| SettingsActionDisplay {
                action: SettingsAction::SetTheme(profile),
                id: profile.as_str().into(),
                label: profile.settings_label().into(),
                a11y_label: format!("{} theme profile", profile.settings_label()),
                availability: StartupAvailability::Available,
                selected: current == profile,
            })
            .collect()
    }

    pub(crate) fn player_choices(
        current: crate::config::PlaybackDriver,
    ) -> Vec<SettingsActionDisplay> {
        [
            (
                crate::config::PlaybackDriver::Mpv,
                "Speakers of this computer (mpv)",
                "Play the Show through mpv on this computer.",
            ),
            (
                crate::config::PlaybackDriver::Null,
                "No sound",
                "For tests only. Nothing plays, and the Show cannot start.",
            ),
        ]
        .into_iter()
        .map(|(driver, label, description)| SettingsActionDisplay {
            action: SettingsAction::SelectDriver(driver),
            id: format!("audio-driver-{}", driver.as_str()),
            label: label.into(),
            a11y_label: format!("{label}. {description}"),
            availability: StartupAvailability::Available,
            selected: driver == current,
        })
        .collect()
    }

    pub(crate) fn first_start_continue() -> Vec<SettingsActionDisplay> {
        vec![SettingsActionDisplay {
            action: SettingsAction::ContinueFirstStart,
            id: "audio-first-start-continue".into(),
            label: "Continue".into(),
            a11y_label: "Continue to Music".into(),
            availability: StartupAvailability::Available,
            selected: false,
        }]
    }
}

#[cfg(test)]
mod tests {

    #[test]
    fn adr_0130_node_check_keeps_saved_fields_after_a_bad_list_or_index_status() {
        use crate::node_services::tests::FakeNetwork;
        use musicindex_node::ListResponse;

        let saved = NodeSettings::default().field_values();
        let draft = NodeSettings {
            node: "https://node.example".into(),
            ..NodeSettings::default()
        };
        let mut vm = SettingsVm::default();
        vm.set_saved_node_values(saved.clone());
        for (network, expected, capability_calls) in [
            (
                FakeNetwork::new(ListResponse::Body(b"broken".to_vec()), 200),
                "The service list of https://node.example is not valid JSON.",
                0,
            ),
            (
                FakeNetwork::good(503),
                "The index at https://index.example gave HTTP 503.",
                1,
            ),
        ] {
            vm.begin_node_check();
            assert_eq!(vm.node_check_message(), Some("Checking the node…"));
            assert_eq!(
                vm.edit_actions(true, &draft.node)[0].availability,
                StartupAvailability::Working
            );
            assert_eq!(
                vm.reset_node_action(true)[0].availability,
                StartupAvailability::Working
            );
            let checked =
                crate::node_services::check_change(&network, &draft.node, &draft.overrides);
            assert!(vm.finish_node_check(checked).is_none());
            assert_eq!(vm.saved_node_values(), &saved);
            assert_eq!(
                vm.node_field_error(SettingsContent::NodeAddress, &saved[0]),
                Some(expected)
            );
            assert_eq!(network.lists.get(), 1);
            assert_eq!(network.capabilities.get(), capability_calls);
            assert_eq!(vm.node_check_message(), None);
        }
    }

    #[test]
    fn adr_0130_good_check_saves_and_reset_clears_the_overrides() {
        use crate::node_services::tests::FakeNetwork;

        let path = tempfile::tempdir().unwrap();
        let config = path.path().join("config.toml");
        let music = path.path().join("music");
        std::fs::write(
            &config,
            format!("music_dir = {music:?}\ndb_path = '/tmp/test.sqlite'\n"),
        )
        .unwrap();
        let values = [
            "https://node.example".into(),
            "https://index-override.example".into(),
            "https://cache-override.example".into(),
            "https://relay-override.example".into(),
        ];
        let draft = NodeSettings::from_values(values.clone());
        assert_eq!(draft.field_values(), values);
        let mut vm = SettingsVm::default();
        vm.set_saved_node_values(NodeSettings::default().field_values());
        vm.begin_node_check();
        let network = FakeNetwork::good(200);
        let checked = crate::node_services::check_change(&network, &draft.node, &draft.overrides);
        let bases = vm.finish_node_check(checked).unwrap();
        let (saved, ..) = crate::config::save_app_settings(
            &config,
            &draft,
            Some(&NodeSettings::default()),
            music.to_str().unwrap(),
            "",
            UiScale::Medium,
            ThemeProfile::Dark,
        )
        .unwrap();
        vm.set_saved_node_values(saved.field_values());
        assert_eq!(vm.saved_node_values(), &draft.field_values());
        assert_eq!(bases.settings, saved);
        assert_eq!(bases.services.index, "https://index-override.example");
        assert_eq!(bases.services.relay, "https://relay-override.example");
        assert_eq!(network.capabilities.get(), 1);
        assert_eq!(
            SettingsVm::default_node_values(),
            [
                musicindex_node::DEFAULT_NODE.to_owned(),
                String::new(),
                String::new(),
                String::new()
            ],
        );
        let reset = NodeSettings::from_values(SettingsVm::default_node_values());
        crate::config::save_app_settings(
            &config,
            &reset,
            Some(&draft),
            music.to_str().unwrap(),
            "",
            UiScale::Medium,
            ThemeProfile::Dark,
        )
        .unwrap();
        let written = std::fs::read_to_string(&config).unwrap();
        assert!(!written.contains("_override"));
    }

    #[test]
    fn adr_0130_capabilities_failures_show_on_the_index_override_row() {
        use crate::node_services::tests::FakeNetwork;

        let draft = NodeSettings::from_values([
            "https://node.example".into(),
            "https://override.example".into(),
            String::new(),
            String::new(),
        ]);
        for (status, expected) in [
            (
                Ok(503),
                "The index at https://override.example gave HTTP 503.",
            ),
            (
                Err("connection refused".into()),
                "HitIt could not reach the index at https://override.example: connection refused.",
            ),
        ] {
            let mut network = FakeNetwork::good(200);
            network.status = status;
            let mut vm = SettingsVm::default();
            vm.begin_node_check();
            let checked =
                crate::node_services::check_change(&network, &draft.node, &draft.overrides);
            assert!(vm.finish_node_check(checked).is_none());
            assert_eq!(
                vm.node_field_error(SettingsContent::NodeAddress, &draft.node),
                None
            );
            assert_eq!(
                vm.node_field_error(SettingsContent::IndexOverride, ""),
                Some(expected)
            );
        }
    }

    #[test]
    fn adr_0130_bad_override_has_its_own_error_row() {
        let mut vm = SettingsVm::default();
        let draft = NodeSettings::from_values([
            "https://node.example".into(),
            String::new(),
            "bad-address".into(),
            String::new(),
        ]);
        let network = crate::node_services::tests::FakeNetwork::good(200);
        vm.begin_node_check();
        let checked = crate::node_services::check_change(&network, &draft.node, &draft.overrides);
        assert!(vm.finish_node_check(checked).is_none());
        assert_eq!(network.lists.get(), 0);
        assert_eq!(
            vm.node_field_error(SettingsContent::NodeAddress, &draft.node),
            None
        );
        assert_eq!(
            vm.node_field_error(SettingsContent::ImageCacheOverride, ""),
            Some("The address must start with https://."),
        );
    }

    #[test]
    fn adr_0130_settings_expose_no_lyrics_override() {
        let section = SettingsGroup::Library
            .sections()
            .iter()
            .find(|section| section.heading == "Music Index")
            .unwrap();
        assert_eq!(section.rows, SettingsContent::NODE_FIELDS);
        assert!(SettingsContent::NODE_FIELDS
            .iter()
            .chain(&SettingsContent::DRAFT_FIELDS)
            .all(|field| !field.label().contains("Lyrics")));
    }

    #[test]
    fn adr_0130_relay_override_is_last_and_has_its_own_error_row() {
        let section = SettingsGroup::Library
            .sections()
            .iter()
            .find(|section| section.heading == "Music Index")
            .unwrap();
        assert!(section.rows.ends_with(&[
            SettingsContent::ImageCacheOverride,
            SettingsContent::RelayOverride
        ]));
        assert_eq!(SettingsContent::RelayOverride.label(), "Relay override");

        let mut vm = SettingsVm::default();
        let mut draft = NodeSettings::default();
        draft.overrides.relay = Some("bad-address".into());
        let network = crate::node_services::tests::FakeNetwork::good(200);
        vm.begin_node_check();
        let checked = crate::node_services::check_change(&network, &draft.node, &draft.overrides);
        assert!(vm.finish_node_check(checked).is_none());
        assert_eq!(network.lists.get(), 0);
        for (field, value) in section.rows.iter().copied().zip(draft.field_values()) {
            assert_eq!(
                vm.node_field_error(field, &value),
                (field == SettingsContent::RelayOverride)
                    .then_some("The address must start with https://.")
            );
        }
    }

    #[test]
    fn adr_0120_save_is_off_while_the_endpoint_is_empty() {
        let mut vm = SettingsVm::default();
        vm.dispatch(SettingsAction::SelectGroup(SettingsGroup::Library));
        for endpoint in ["", "   "] {
            assert_eq!(
                vm.edit_actions(true, endpoint)[0].availability,
                StartupAvailability::LooksOff
            );
            assert_eq!(
                SettingsVm::save_off_cause(endpoint),
                Some("Add the node address.")
            );
        }
        assert_eq!(
            SettingsVm::save_off_cause("https://api.musicindex.org"),
            None
        );
        assert!(!vm.endpoint_missing(""));
        vm.endpoint_change("");
        assert!(vm.endpoint_missing(""));
        vm.endpoint_change("h");
        assert!(!vm.endpoint_missing("h"));
        vm.dispatch(SettingsAction::SelectGroup(SettingsGroup::General));
        assert!(!vm.endpoint_missing(""));
    }

    #[test]
    fn adr_0120_settings_marks_the_endpoint_in_the_library_group() {
        assert!(SettingsContent::draft_shows_marks());
        assert!(SettingsContent::NodeAddress.form_field_label().required);
        assert!(!SettingsContent::Scale.form_field_label().required);
    }
    use super::*;

    #[test]
    fn musicindex_adr_0083_settings_exposes_version_line_and_copy_action() {
        let info = crate::build_values::info();
        let line = SettingsVm::version_line();
        assert_eq!(line, info.version_line());
        assert!(line.starts_with("HitIt 0.1.0"));
        if let Some(revision) = info.git_revision {
            assert!(line.contains(revision));
        }
        if let Some(built_at) = info.built_at {
            assert!(line.contains(&built_at[..10]));
        }

        // Operator choice of 2026-11-18: the line shows on Diagnostics only.
        let mut vm = SettingsVm::default();
        for group in SettingsGroup::ALL {
            vm.dispatch(SettingsAction::SelectGroup(group));
            assert_eq!(vm.shows_version(), group == SettingsGroup::Diagnostics);
        }

        let copy = SettingsVm::version_copy_action();
        assert_eq!(copy.len(), 1);
        assert_eq!(copy[0].action, SettingsAction::CopyVersion);
        assert_eq!(copy[0].label, "Copy");
        assert_eq!(
            SettingsVm::default().dispatch(copy[0].action),
            SettingsEffect::CopyVersion
        );
    }

    #[test]
    fn adr_0074_diagnostics_selects_one_page_without_edit_effects() {
        let mut vm = SettingsVm::default();
        vm.dispatch(SettingsAction::SelectGroup(SettingsGroup::Diagnostics));
        for page in DiagnosticPage::ALL {
            assert_eq!(
                vm.dispatch(SettingsAction::SelectDiagnostic(page)),
                SettingsEffect::Navigate
            );
            assert!(vm.contents().len() <= 1);
            assert_eq!(
                vm.shows_configuration_repair(),
                page == DiagnosticPage::Configuration
            );
            assert_eq!(
                vm.dispatch(SettingsAction::SelectView(MaintenanceView::Report)),
                SettingsEffect::Navigate
            );
            assert!(vm
                .edit_actions(true, "https://api.musicindex.org")
                .is_empty());
        }
        for page in DiagnosticPage::ALL {
            vm.dispatch(SettingsAction::SelectDiagnostic(page));
            assert_eq!(vm.view(), MaintenanceView::Report);
        }
        vm.dispatch(SettingsAction::OpenRepair);
        assert_eq!(vm.diagnostic(), DiagnosticPage::Configuration);
        vm.dispatch(SettingsAction::OpenReport);
        assert_eq!(vm.diagnostic(), DiagnosticPage::Background);
    }

    #[test]
    fn adr_0093_group_control_has_stable_segments_and_accessible_labels() {
        let mut vm = SettingsVm::default();
        assert_eq!(vm.selected(), SettingsGroup::General);
        for group in SettingsGroup::ALL {
            assert_eq!(
                vm.dispatch(SettingsAction::SelectGroup(group)),
                SettingsEffect::Navigate
            );
            let control = vm.group_control();
            assert_eq!(control.selected, group);
            assert!(control.segments.len() <= SettingsGroup::MAX_GROUPS);
            assert_eq!(
                control
                    .segments
                    .iter()
                    .map(|segment| segment.label)
                    .collect::<Vec<_>>(),
                ["General", "Audio", "Library", "Studio", "Diagnostics"]
            );
            assert_eq!(
                control
                    .segments
                    .iter()
                    .map(|segment| segment.group)
                    .collect::<Vec<_>>(),
                SettingsGroup::ALL
            );
            for segment in &control.segments {
                assert!(!segment.a11y_label.is_empty());
                assert!(!segment.id.is_empty());
            }
        }
    }

    /// ADR 0093 Decision 7: the sections and rows of General and Library,
    /// and no row for Diagnostics.
    #[test]
    fn adr_0093_sections_give_the_rows_of_decision_7() {
        let rows = |group: SettingsGroup| {
            group
                .sections()
                .iter()
                .map(|section| (section.heading, section.rows.to_vec()))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            rows(SettingsGroup::General),
            [
                (
                    "Appearance",
                    vec![SettingsContent::Scale, SettingsContent::Theme]
                ),
                ("Defaults", vec![SettingsContent::Defaults]),
            ]
        );
        assert_eq!(
            rows(SettingsGroup::Audio),
            [(
                "Show player",
                vec![
                    SettingsContent::ShowPlayer,
                    SettingsContent::MpvStatus,
                    SettingsContent::TestSound
                ]
            )]
        );
        let choices = SettingsVm::player_choices(crate::config::PlaybackDriver::Mpv);
        assert_eq!(
            choices
                .iter()
                .map(|choice| choice.label.as_str())
                .collect::<Vec<_>>(),
            ["Speakers of this computer (mpv)", "No sound"]
        );
        assert!(choices
            .iter()
            .all(|choice| !choice.a11y_label.contains("PlaybackDriver")));
        assert_eq!(
            rows(SettingsGroup::Library),
            [
                ("Music Index", SettingsContent::NODE_FIELDS.to_vec()),
                (
                    "Files",
                    vec![SettingsContent::MusicDirectory, SettingsContent::FlacPath]
                ),
                ("Audio cache", vec![SettingsContent::CachedFiles]),
            ]
        );
        assert!(SettingsGroup::Diagnostics.sections().is_empty());
        for group in [SettingsGroup::General, SettingsGroup::Library] {
            for content in group.sections().iter().flat_map(|section| section.rows) {
                assert!(content.control().is_some());
                assert!(!content.label().is_empty());
                assert!(!content.help().is_empty());
                assert!(!content.help().contains('\n'));
            }
        }
        assert!(SettingsContent::NodeAddress
            .control()
            .is_some_and(SettingsRowControl::always_below));
        assert!(!SettingsContent::Scale
            .control()
            .is_some_and(SettingsRowControl::always_below));
    }

    #[test]
    fn adr_0069_navigation_and_reentry_emit_no_edit_effect() {
        let mut vm = SettingsVm::default();
        for group in SettingsGroup::ALL {
            assert_eq!(
                vm.dispatch(SettingsAction::SelectGroup(group)),
                SettingsEffect::Navigate
            );
            for _ in 0..3 {
                assert_eq!(vm.dispatch(SettingsAction::Open), SettingsEffect::Navigate);
                assert_eq!(vm.selected(), group);
            }
        }
        vm.dispatch(SettingsAction::SelectGroup(SettingsGroup::Library));
        assert_eq!(
            vm.dispatch(SettingsAction::OpenReport),
            SettingsEffect::Navigate
        );
        assert_eq!(vm.selected(), SettingsGroup::Diagnostics);
    }

    /// musicindex ADR 0064 R-ACT-12: "Use
    /// Defaults…" is destructive (ADR 0020 R-ACT-3 items 1 and 4). It opens
    /// a confirmation and does not save the defaults at once.
    #[test]
    fn adr_0020_r_act_3_use_defaults_is_destructive_and_asks_first() {
        const FIX: &str = "musicindex ADR 0064 R-ACT-12: \"Use Defaults…\" is destructive. Give it the red tint, and open the confirmation before the reset.";
        let mut vm = SettingsVm::default();
        vm.dispatch(SettingsAction::SelectGroup(SettingsGroup::General));
        let use_defaults = vm
            .defaults_action(true)
            .into_iter()
            .next()
            .expect("General has Use Defaults");
        assert!(use_defaults.action.is_destructive(), "{FIX}");
        assert!(!SettingsAction::Save.is_destructive());
        assert_eq!(use_defaults.label, "Use Defaults…", "{FIX}");
        assert_eq!(
            vm.dispatch(SettingsAction::UseDefaults),
            SettingsEffect::ConfirmUseDefaults,
            "{FIX}"
        );
        let confirmation = use_defaults_confirmation();
        assert_eq!(confirmation.cancel_label, "Cancel");
        assert_eq!(confirmation.confirm_label, "Use Defaults");
        assert_ne!(
            confirmation.cancel_button_id,
            confirmation.confirm_button_id
        );
    }

    #[test]
    fn adr_0069_edit_actions_have_one_shared_whole_form_route() {
        let mut vm = SettingsVm::default();
        for group in [SettingsGroup::General, SettingsGroup::Library] {
            vm.dispatch(SettingsAction::SelectGroup(group));
            let actions = vm.edit_actions(true, "https://api.musicindex.org");
            let defaults = vm.defaults_action(true);
            assert!(vm
                .edit_actions(false, "https://api.musicindex.org")
                .iter()
                .chain(vm.defaults_action(false).iter())
                .all(|action| action.availability == StartupAvailability::Working));
            assert_eq!(actions.len(), 1);
            assert_eq!(defaults.len(), 1);
            assert_eq!(
                vm.dispatch(defaults[0].action),
                SettingsEffect::ConfirmUseDefaults
            );
            assert_eq!(vm.dispatch(actions[0].action), SettingsEffect::Save);
            assert!(actions
                .iter()
                .chain(defaults.iter())
                .all(|action| action.a11y_label.contains("General and Library")));
            assert_eq!(vm.selected(), group);
        }
        vm.dispatch(SettingsAction::OpenReport);
        assert!(vm
            .edit_actions(true, "https://api.musicindex.org")
            .is_empty());
        assert!(vm.defaults_action(true).is_empty());
        for (choices, expected) in [
            (
                SettingsVm::scale_choices(UiScale::Large),
                SettingsAction::SetScale(UiScale::Large),
            ),
            (
                SettingsVm::theme_choices(ThemeProfile::Light),
                SettingsAction::SetTheme(ThemeProfile::Light),
            ),
        ] {
            assert_eq!(choices.iter().filter(|choice| choice.selected).count(), 1);
            assert_eq!(
                choices
                    .iter()
                    .find(|choice| choice.selected)
                    .unwrap()
                    .action,
                expected
            );
            assert!(choices.iter().all(|choice| !choice.a11y_label.is_empty()));
        }
    }
}
