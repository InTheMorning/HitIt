//! Shared inert drafts, action admission and recorded correction reports (ADR 0066).

#![warn(clippy::pedantic)]

use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::Arc;

use crate::application::commands::maintenance::{
    CorrectionAccess, CorrectionCommand, CorrectionOperation, CorrectionResult,
};
use crate::config::correction::{CorrectionDraft, CorrectionField, CorrectionSource};
use crate::config::ConfigSnapshot;
use crate::localization::{label, message};

use super::StartupAvailability;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CorrectionAction {
    Load,
    Reload,
    CloseEditor,
    ReopenEditor,
    Select(CorrectionField),
    Validate,
    TestConverter,
    Save,
    EndSession,
    CopyDraft,
    CopyReport,
}

impl CorrectionAction {
    /// Whether the command writes stored data. The renderer maps the result
    /// to a role through `ControlStyle::by_result` (musicindex ADR 0042
    /// R-ACT-4).
    #[must_use]
    pub(crate) const fn changes_stored_data(self) -> bool {
        matches!(self, Self::Save | Self::EndSession)
    }
}

#[derive(Debug)]
pub(crate) struct CorrectionActionDisplay {
    pub(crate) action: CorrectionAction,
    pub(crate) label: String,
    pub(crate) a11y_label: String,
    pub(crate) availability: StartupAvailability,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditorDisclosure {
    Closed,
    Open,
}

pub(crate) struct CorrectionVm {
    pub(crate) view: crate::view_models::maintenance::MaintenanceView,
    pub(crate) source: Option<Arc<CorrectionSource>>,
    pub(crate) selected: Option<CorrectionField>,
    draft: CorrectionDraft,
    pub(crate) access: CorrectionAccess,
    generation: u64,
    working: Option<CorrectionOperation>,
    pub(crate) report: String,
    pub(crate) worker_available: bool,
    pub(crate) suspended: bool,
    saved: bool,
    disclosure: EditorDisclosure,
}

impl CorrectionVm {
    pub(crate) fn saved(&self) -> bool {
        self.saved
    }

    pub(crate) fn focus_field(&mut self, requested: CorrectionField) {
        let field = self
            .source
            .as_ref()
            .and_then(|source| source.snapshot.as_ref())
            .and_then(|snapshot| {
                snapshot
                    .issues()
                    .iter()
                    .find(|issue| requested.0.starts_with(issue.field))
                    .map(|issue| CorrectionField(issue.field))
            })
            .unwrap_or(requested);
        self.select(field);
    }

    pub(crate) fn changed_dependencies(
        &self,
        result: &CorrectionResult,
    ) -> Vec<crate::application::capability::Dependency> {
        use crate::application::capability::Dependency;
        use crate::application::capability_recovery::CapabilityRevision;
        let CorrectionResult::Saved(receipt) = result else {
            return Vec::new();
        };
        let Some(old) = self
            .source
            .as_ref()
            .and_then(|source| source.snapshot.as_ref())
        else {
            return Vec::new();
        };
        [
            Dependency::MusicIndex,
            Dependency::Playback,
            Dependency::Publisher,
            Dependency::Producer,
            Dependency::Encoder,
            Dependency::Presentation,
            Dependency::Converter,
        ]
        .into_iter()
        .filter(|dependency| {
            CapabilityRevision::of(old, *dependency)
                != CapabilityRevision::of(&receipt.fresh, *dependency)
        })
        .collect()
    }

    pub(crate) fn title() -> &'static str {
        label("settings-configuration-repair")
    }

    pub(crate) fn explanation() -> &'static str {
        label("startup-configuration-explanation")
    }

    pub(crate) fn close_help() -> &'static str {
        label("startup-configuration-close-help")
    }

    pub(crate) fn new(worker_available: bool) -> Self {
        Self {
            source: None,
            view: crate::view_models::maintenance::MaintenanceView::default(),
            selected: None,
            draft: CorrectionDraft::default(),
            access: CorrectionAccess::CoreRecovery,
            generation: 0,
            working: None,
            report: String::new(),
            worker_available,
            suspended: false,
            saved: false,
            disclosure: EditorDisclosure::Closed,
        }
    }

    pub(crate) fn editor_open(&self) -> bool {
        self.disclosure == EditorDisclosure::Open
    }

    pub(crate) fn entry_action(&self) -> CorrectionActionDisplay {
        self.action(if self.source.is_some() || self.is_working() {
            CorrectionAction::ReopenEditor
        } else {
            CorrectionAction::Load
        })
    }

    pub(crate) fn close_editor(&mut self) {
        self.disclosure = EditorDisclosure::Closed;
    }

    pub(crate) fn reopen_editor(&mut self) {
        if self.action(CorrectionAction::ReopenEditor).availability
            == StartupAvailability::Available
        {
            self.disclosure = EditorDisclosure::Open;
        }
    }

    pub(crate) fn is_working(&self) -> bool {
        self.working.is_some()
    }

    pub(crate) fn work_message(&self) -> Option<&'static str> {
        self.working.map(|operation| match operation {
            CorrectionOperation::Load => label("startup-configuration-working-load"),
            CorrectionOperation::Validate => label("startup-configuration-working-validate"),
            CorrectionOperation::TestConverter => {
                label("startup-configuration-working-test-converter")
            }
            CorrectionOperation::Save => label("startup-configuration-working-save"),
        })
    }

    pub(crate) fn needs_maintenance(&self) -> bool {
        !self.saved
            && self.access == CorrectionAccess::OptionalOnly
            && (self.selected.is_some_and(CorrectionField::core)
                || self.draft.raw.is_some()
                || self.draft.fields.iter().any(|(field, _)| field.core()))
    }

    pub(crate) fn action(&self, action: CorrectionAction) -> CorrectionActionDisplay {
        let label: String = match action {
            CorrectionAction::Load => label("startup-configuration-edit").into(),
            CorrectionAction::Reload => label("startup-configuration-reload").into(),
            CorrectionAction::CloseEditor => label("startup-configuration-close").into(),
            CorrectionAction::ReopenEditor => label("startup-configuration-reopen").into(),
            CorrectionAction::Select(CorrectionField("flac_path")) => {
                super::converter::title().into()
            }
            CorrectionAction::Select(field) => field.0.into(),
            CorrectionAction::Validate => label("startup-configuration-validate").into(),
            CorrectionAction::TestConverter => {
                label("startup-configuration-test-converters").into()
            }
            CorrectionAction::Save => label("startup-configuration-save").into(),
            CorrectionAction::EndSession => super::session::end_session_label().into(),
            CorrectionAction::CopyDraft => label("startup-configuration-copy-draft").into(),
            CorrectionAction::CopyReport => label("startup-configuration-copy-report").into(),
        };
        let allowed = match action {
            CorrectionAction::CopyReport => !self.report.is_empty(),
            CorrectionAction::CopyDraft => self.source.is_some(),
            CorrectionAction::CloseEditor => self.editor_open(),
            CorrectionAction::ReopenEditor => {
                !self.editor_open() && (self.source.is_some() || self.is_working())
            }
            CorrectionAction::Load | CorrectionAction::Reload => self.worker_available,
            CorrectionAction::Select(_) => {
                self.source
                    .as_ref()
                    .is_some_and(|source| source.snapshot.is_some())
                    && !self.saved
            }
            CorrectionAction::EndSession => self.worker_available && self.needs_maintenance(),
            CorrectionAction::TestConverter => {
                self.worker_available
                    && self.converter_selected()
                    && self
                        .source
                        .as_ref()
                        .is_some_and(|source| source.snapshot.is_some())
            }
            CorrectionAction::Save | CorrectionAction::Validate => {
                self.worker_available
                    && self.source.is_some()
                    && !self.saved
                    && !self.needs_maintenance()
                    && (self.draft.raw.is_some() || !self.draft.fields.is_empty())
            }
        };
        let independent = matches!(
            action,
            CorrectionAction::CopyReport
                | CorrectionAction::CopyDraft
                | CorrectionAction::CloseEditor
                | CorrectionAction::ReopenEditor
        );
        let availability = if !independent && (self.is_working() || self.suspended) {
            StartupAvailability::Working
        } else if allowed {
            StartupAvailability::Available
        } else {
            StartupAvailability::Unavailable
        };
        CorrectionActionDisplay {
            action,
            a11y_label: label.clone(),
            label,
            availability,
        }
    }

    pub(crate) fn fields(&self) -> Vec<CorrectionField> {
        let Some(snapshot) = self
            .source
            .as_ref()
            .and_then(|source| source.snapshot.as_ref())
        else {
            return Vec::new();
        };
        // Whole-table editors appear only when field extraction is impossible.
        CorrectionField::ALL
            .into_iter()
            .filter(|field| {
                !matches!(
                    field.0,
                    "playback" | "broadcast" | "workspace" | "workspace.layout"
                ) || snapshot.issues().iter().any(|issue| issue.field == field.0)
            })
            .collect()
    }

    pub(crate) fn converter_selected(&self) -> bool {
        self.selected == Some(CorrectionField("flac_path"))
    }

    pub(crate) fn configured_converter(&self) -> String {
        let setting = self
            .source
            .as_ref()
            .and_then(|source| source.snapshot.as_ref())
            .map(|snapshot| &snapshot.flac_path);
        let text = match setting {
            Some(Ok(Some(path))) => message(
                "startup-converter-configured-path",
                &[("path", path.display().to_string().into())],
            ),
            Some(Ok(None)) => label("startup-converter-configured-unset").to_owned(),
            _ => label("startup-converter-configured-invalid").to_owned(),
        };
        crate::diagnostics::redact_endpoint_details(&text)
    }

    pub(crate) fn select(&mut self, field: CorrectionField) -> bool {
        if self.action(CorrectionAction::Select(field)).availability
            != StartupAvailability::Available
        {
            return false;
        }
        self.selected = Some(field);
        true
    }

    pub(crate) fn value(&self) -> String {
        let Some(source) = &self.source else {
            return String::new();
        };
        match self.selected {
            None => self
                .draft
                .raw
                .clone()
                .unwrap_or_else(|| source.raw().into()),
            Some(field) => self
                .draft
                .fields
                .iter()
                .find(|(key, _)| *key == field)
                .map_or_else(|| source.value(field), |(_, value)| value.clone()),
        }
    }

    pub(crate) fn edit(&mut self, value: String) {
        if !self.editor_open()
            || self.saved
            || self.suspended
            || self.working == Some(CorrectionOperation::Save)
            || self.working == Some(CorrectionOperation::Load)
        {
            return;
        }
        if let Some(field) = self.selected {
            self.draft.fields.retain(|(key, _)| *key != field);
            if self
                .source
                .as_ref()
                .is_some_and(|source| source.value(field) != value)
            {
                self.draft.fields.push((field, value));
            }
        } else if let Some(source) = &self.source {
            self.draft.raw = (value != source.raw()).then_some(value);
        }
        if matches!(
            self.working,
            Some(CorrectionOperation::Validate | CorrectionOperation::TestConverter)
        ) {
            self.generation += 1;
            self.working = None;
        }
    }

    pub(crate) fn input_enabled(&self) -> bool {
        self.editor_open()
            && self.source.is_some()
            && !self.saved
            && !self.suspended
            && !self.is_working()
    }

    pub(crate) fn copy_draft(&self) -> String {
        self.source
            .as_ref()
            .map_or_else(String::new, |source| source.copy_draft(&self.draft))
    }

    pub(crate) fn input_help(&self) -> String {
        match self.selected {
            None => label("startup-configuration-input-document").into(),
            Some(field) if field.text() => message(
                "startup-configuration-input-text",
                &[("field", field.0.into())],
            ),
            Some(field) => message(
                "startup-configuration-input-toml",
                &[("field", field.0.into())],
            ),
        }
    }

    pub(crate) fn begin(
        &mut self,
        action: CorrectionAction,
        path: PathBuf,
    ) -> Option<(u64, CorrectionCommand)> {
        if self.action(action).availability != StartupAvailability::Available {
            return None;
        }
        let operation = match action {
            CorrectionAction::Load | CorrectionAction::Reload => CorrectionOperation::Load,
            CorrectionAction::Validate => CorrectionOperation::Validate,
            CorrectionAction::TestConverter => CorrectionOperation::TestConverter,
            CorrectionAction::Save => CorrectionOperation::Save,
            _ => return None,
        };
        if action == CorrectionAction::Load {
            self.disclosure = EditorDisclosure::Open;
        }
        self.generation += 1;
        self.working = Some(operation);
        Some((
            self.generation,
            CorrectionCommand {
                path,
                source: self.source.clone(),
                draft: self.draft.clone(),
                access: self.access,
                operation,
            },
        ))
    }

    pub(crate) fn complete(
        &mut self,
        generation: u64,
        result: CorrectionResult,
    ) -> Option<Arc<ConfigSnapshot>> {
        if generation != self.generation || self.working.is_none() {
            return None;
        }
        let operation = self.working.take().expect("current operation");
        let mut fresh = None;
        let message = match result {
            CorrectionResult::Loaded(source) => {
                self.draft = CorrectionDraft::default();
                self.saved = false;
                self.selected = source.snapshot.as_ref().map(|snapshot| {
                    Self::fields_for_issue(snapshot).unwrap_or(CorrectionField("musicindex_endpoint"))
                });
                let mut message = format!("App loaded configuration {}. Resolved destination: {}.", source.path.display(), source.destination().display());
                if let Some(parse) = &source.parse_report { write!(message, "\n{parse}").expect("string write"); }
                if let Some(snapshot) = &source.snapshot { append_report_issues(&mut message, snapshot); }
                self.source = Some(source);
                message
            }
            CorrectionResult::Validated => "App validated the draft and tested any changed core paths. No configuration was saved. Save correction performs validation again before preserving and replacing the file.".into(),
            CorrectionResult::ConverterTested(observation) => {
                self.report.push_str(&super::converter::report(&observation));
                return None;
            }
            CorrectionResult::Saved(receipt) => {
                self.saved = true;
                let mut message = format!("App saved the configuration correction. Original bytes are preserved in {}. Save did not retry an operation. Core changes need Check again, then Open app. Optional tools retain their current session state until reinitialized.", receipt.backup.display());
                append_report_issues(&mut message, &receipt.fresh);
                message.push_str(if receipt.fresh.issues().is_empty() { "\nA fresh read found no configuration issues; ordinary persistence is permitted again." } else { "\nOrdinary persistence remains paused until all configuration issues are corrected." });
                fresh = Some(Arc::new(receipt.fresh));
                message
            }
            CorrectionResult::Failed(message) => {
                if operation == CorrectionOperation::Load { self.source = None; self.draft = CorrectionDraft::default(); self.selected = None; }
                format!("App could not complete configuration {operation:?}. {message}")
            }
        };
        let at = chrono::Utc::now();
        write!(
            self.report,
            "{} — {message}\n\n",
            at.format("%Y-%m-%d %H:%M:%S UTC")
        )
        .expect("string write");
        fresh
    }

    fn fields_for_issue(snapshot: &ConfigSnapshot) -> Option<CorrectionField> {
        snapshot.issues().iter().find_map(|issue| {
            CorrectionField::ALL
                .into_iter()
                .find(|field| field.0 == issue.field)
        })
    }
}

fn append_report_issues(message: &mut String, snapshot: &ConfigSnapshot) {
    for issue in snapshot.issues() {
        write!(message, "\n{issue}").expect("string write");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Musicindex ADR 0042 R-ACT-4: Save and End session write data. A check
    /// writes nothing.
    #[test]
    fn adr_0042_correction_save_changes_stored_data_and_validate_does_not() {
        assert!(CorrectionAction::Save.changes_stored_data());
        assert!(!CorrectionAction::Validate.changes_stored_data());
    }

    fn loaded() -> (tempfile::TempDir, PathBuf, CorrectionVm) {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        std::fs::write(&path, "music_dir = '/music'\ndb_path = '/library.sqlite'\nmusicindex_endpoint = 42\nflac_path = false\n").unwrap();
        let mut vm = CorrectionVm::new(true);
        vm.access = CorrectionAccess::OptionalOnly;
        let (generation, command) = vm.begin(CorrectionAction::Load, path.clone()).unwrap();
        vm.complete(generation, command.execute());
        (temp, path, vm)
    }

    #[test]
    fn adr_0162_configured_converter_shows_each_loaded_setting() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        let mut vm = CorrectionVm::new(true);
        for (config, expected) in [
            (
                "flac_path = '/usr/local/bin/flac custom'\n",
                "FLAC setting when the editor loaded: /usr/local/bin/flac custom. Test converters uses the draft below.",
            ),
            (
                "",
                "FLAC setting when the editor loaded: unset; use flac on PATH. Test converters uses the draft below.",
            ),
            (
                "flac_path = false\n",
                "FLAC setting when the editor loaded: invalid flac_path; correct the draft before testing. Test converters uses the draft below.",
            ),
        ] {
            std::fs::write(&path, config).unwrap();
            vm.source = Some(Arc::new(CorrectionSource::read(&path).unwrap()));
            assert_eq!(vm.configured_converter(), expected);
        }
    }

    #[test]
    fn adr_0162_configuration_input_help_shows_each_field_form() {
        let mut vm = CorrectionVm::new(true);
        assert_eq!(
            vm.input_help(),
            "Document text. Correct the TOML syntax at the reported line and column."
        );
        vm.selected = Some(CorrectionField("flac_path"));
        assert_eq!(
            vm.input_help(),
            "flac_path: enter the value as text, without quotes. Other edited fields stay in this draft."
        );
        vm.selected = Some(CorrectionField("playback"));
        assert_eq!(
            vm.input_help(),
            "playback: edit the TOML value assignment below. Leave blank to remove this optional field. Other edited fields stay in this draft."
        );
    }

    #[test]
    #[cfg(unix)]
    fn adr_0066_converter_edit_test_and_guarded_save_are_separate() {
        use std::os::unix::fs::PermissionsExt;
        let (temp, path, mut vm) = loaded();
        let original = std::fs::read(&path).unwrap();
        let tool = temp.path().join("flac");
        let calls = temp.path().join("calls");
        vm.focus_field(CorrectionField("flac_path"));
        vm.edit(tool.display().to_string());
        assert!(!calls.exists());
        assert_eq!(std::fs::read(&path).unwrap(), original);
        let (generation, command) = vm
            .begin(CorrectionAction::TestConverter, path.clone())
            .unwrap();
        assert!(vm
            .begin(CorrectionAction::TestConverter, path.clone())
            .is_none());
        vm.complete(generation, command.execute());
        assert!(vm.report.contains("executable was not found"));
        std::fs::write(
            &tool,
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$*\" >> '{}'\nexit 0\n",
                calls.display()
            ),
        )
        .unwrap();
        std::fs::set_permissions(&tool, std::fs::Permissions::from_mode(0o700)).unwrap();
        let (generation, command) = vm
            .begin(CorrectionAction::TestConverter, path.clone())
            .unwrap();
        vm.complete(generation, command.execute());
        assert!(vm.report.contains("version check succeeded"));
        assert_eq!(std::fs::read_to_string(&calls).unwrap(), "--version\n");
        assert_eq!(std::fs::read(&path).unwrap(), original);
        assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 3);
        let (generation, command) = vm.begin(CorrectionAction::Save, path.clone()).unwrap();
        let CorrectionResult::Saved(receipt) = command.execute() else {
            panic!("save expected");
        };
        assert_eq!(std::fs::read(&receipt.backup).unwrap(), original);
        assert_eq!(
            receipt.fresh.flac_path.as_ref().unwrap().as_ref(),
            Some(&tool)
        );
        assert!(receipt.fresh.musicindex_endpoint.is_err());
        vm.complete(generation, CorrectionResult::Saved(receipt));
        assert_eq!(std::fs::read_to_string(&calls).unwrap(), "--version\n");
        assert_eq!(
            vm.action(CorrectionAction::TestConverter).availability,
            StartupAvailability::Available
        );
        assert!(vm.report.contains("Save did not retry an operation"));
    }

    #[test]
    fn adr_0066_converter_rejects_stale_tests_and_conflicting_saves() {
        let (temp, path, mut vm) = loaded();
        vm.focus_field(CorrectionField("flac_path"));
        vm.edit(temp.path().join("first-missing").display().to_string());
        let (generation, command) = vm
            .begin(CorrectionAction::TestConverter, path.clone())
            .unwrap();
        vm.edit(temp.path().join("second-missing").display().to_string());
        let before = vm.report.clone();
        vm.complete(generation, command.execute());
        assert_eq!(vm.report, before);
        let external = "music_dir = '/music'\ndb_path = '/library.sqlite'\nfuture = 'external'\n";
        std::fs::write(&path, external).unwrap();
        let (generation, command) = vm.begin(CorrectionAction::Save, path.clone()).unwrap();
        vm.complete(generation, command.execute());
        assert!(vm.report.contains("Configuration changed"));
        assert_eq!(std::fs::read_to_string(path).unwrap(), external);
    }

    #[test]
    fn adr_0066_focused_repair_keeps_other_drafts_and_names_only_changed_tools() {
        let (_temp, path, mut vm) = loaded();
        vm.focus_field(CorrectionField("flac_path"));
        vm.edit("/draft/flac".into());
        vm.focus_field(CorrectionField("musicindex_endpoint"));
        vm.edit("https://repaired.test".into());
        vm.focus_field(CorrectionField("flac_path"));
        assert_eq!(vm.value(), "/draft/flac");
        let (_, command) = vm.begin(CorrectionAction::Save, path).unwrap();
        let result = command.execute();
        assert_eq!(
            vm.changed_dependencies(&result),
            vec![
                crate::application::capability::Dependency::MusicIndex,
                crate::application::capability::Dependency::Converter
            ]
        );
    }

    #[test]
    fn adr_0066_editing_is_inert_and_save_is_single_flight_without_retry() {
        let (_temp, path, mut vm) = loaded();
        let original = std::fs::read(&path).unwrap();
        vm.select(CorrectionField("musicindex_endpoint"));
        vm.edit("https://example.test".into());
        assert_eq!(std::fs::read(&path).unwrap(), original);
        let (generation, command) = vm.begin(CorrectionAction::Save, path.clone()).unwrap();
        assert!(vm.begin(CorrectionAction::Save, path.clone()).is_none());
        let snapshot = vm.complete(generation, command.execute()).unwrap();
        assert_eq!(snapshot.issues().len(), 1);
        assert_eq!(snapshot.issues()[0].field, "flac_path");
        assert!(vm.report.contains("Ordinary persistence remains paused"));
        assert!(vm.report.contains("UTC"));
        assert!(vm.begin(CorrectionAction::Save, path).is_none());
        assert!(!vm.input_enabled());
        assert!(vm.report.contains("Save did not retry an operation"));
    }

    #[test]
    fn adr_0066_validation_generations_reject_old_drafts_and_core_edits_need_drain() {
        let (_temp, path, mut vm) = loaded();
        vm.select(CorrectionField("musicindex_endpoint"));
        vm.edit("https://first.test".into());
        let (generation, command) = vm.begin(CorrectionAction::Validate, path.clone()).unwrap();
        let prior = vm.report.clone();
        vm.edit("https://second.test".into());
        assert!(vm.complete(generation, command.execute()).is_none());
        assert_eq!(vm.report, prior);
        assert_eq!(vm.value(), "https://second.test");
        vm.select(CorrectionField("music_dir"));
        vm.edit("/new/music".into());
        assert!(vm.needs_maintenance());
        assert!(vm.begin(CorrectionAction::Save, path.clone()).is_none());
        assert_eq!(
            vm.action(CorrectionAction::EndSession).availability,
            StartupAvailability::Available
        );
        vm.access = CorrectionAccess::CoreRecovery;
        assert!(vm.begin(CorrectionAction::Save, path).is_some());
    }

    #[test]
    fn adr_0066_conflict_preserves_draft_and_reload_never_invents_unreadable_contents() {
        let (_temp, path, mut vm) = loaded();
        vm.select(CorrectionField("musicindex_endpoint"));
        vm.edit("https://draft.test".into());
        std::fs::write(&path, "external = 'keep'\n").unwrap();
        let (generation, command) = vm.begin(CorrectionAction::Save, path.clone()).unwrap();
        vm.complete(generation, command.execute());
        assert_eq!(vm.value(), "https://draft.test");
        assert!(vm.report.contains("kept your draft"));
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "external = 'keep'\n"
        );
        std::fs::remove_file(&path).unwrap();
        let (generation, command) = vm.begin(CorrectionAction::Reload, path).unwrap();
        vm.complete(generation, command.execute());
        assert!(vm.source.is_none());
        assert!(!vm.input_enabled());
        assert_eq!(vm.value(), "");
    }

    #[test]
    fn adr_0066_closing_retains_raw_and_field_drafts_until_explicit_reload() {
        for raw in [false, true] {
            let (_temp, path, mut vm) = loaded();
            if raw {
                std::fs::write(&path, "invalid = [\n").unwrap();
                let (generation, command) =
                    vm.begin(CorrectionAction::Reload, path.clone()).unwrap();
                vm.complete(generation, command.execute());
                vm.edit("# café\ninvalid = [\n\n".into());
            } else {
                vm.select(CorrectionField("musicindex_endpoint"));
                vm.edit("https://draft.test/café".into());
                vm.select(CorrectionField("flac_path"));
                vm.edit("/fixture/flac".into());
            }
            let source = vm.source.clone().unwrap();
            let selected = vm.selected;
            let value = vm.value();
            let fields = vm.draft.fields.clone();
            let raw_draft = vm.draft.raw.clone();
            let report = vm.report.clone();
            let generation = vm.generation;
            let original = std::fs::read(&path).unwrap();
            assert_eq!(
                vm.action(CorrectionAction::CloseEditor).label,
                "Close editor"
            );
            vm.close_editor();
            vm.close_editor();
            assert!(!vm.editor_open());
            assert_eq!(
                vm.action(CorrectionAction::CloseEditor).availability,
                StartupAvailability::Unavailable
            );
            assert_eq!(vm.entry_action().action, CorrectionAction::ReopenEditor);
            assert!(!vm.input_enabled());
            assert_eq!(std::fs::read(&path).unwrap(), original);
            // Reopening must not reread a concurrent external revision.
            std::fs::write(&path, "external = 'keep'\n").unwrap();
            assert_eq!(vm.entry_action().label, "Reopen editor");
            vm.edit("hidden input callback".into());
            vm.reopen_editor();
            vm.reopen_editor();
            assert!(vm.editor_open());
            assert_eq!(
                vm.action(CorrectionAction::ReopenEditor).availability,
                StartupAvailability::Unavailable
            );
            assert!(vm.input_enabled());
            assert!(Arc::ptr_eq(vm.source.as_ref().unwrap(), &source));
            assert_eq!(vm.selected, selected);
            assert_eq!(vm.value(), value);
            assert_eq!(vm.draft.fields, fields);
            assert_eq!(vm.draft.raw, raw_draft);
            assert_eq!(vm.report, report);
            assert_eq!(vm.generation, generation);
            assert_eq!(
                std::fs::read_to_string(&path).unwrap(),
                "external = 'keep'\n"
            );
            assert_eq!(
                std::fs::read_dir(path.parent().unwrap()).unwrap().count(),
                1
            );
            let (generation, command) = vm.begin(CorrectionAction::Reload, path).unwrap();
            vm.complete(generation, command.execute());
            assert!(vm.draft.fields.is_empty());
            assert!(vm.draft.raw.is_none());
            assert_eq!(vm.source.as_ref().unwrap().raw(), "external = 'keep'\n");
        }
    }

    #[test]
    fn adr_0066_closed_editor_accepts_admitted_validation_and_save_without_reopening() {
        for action in [CorrectionAction::Validate, CorrectionAction::Save] {
            let (_temp, path, mut vm) = loaded();
            vm.edit("https://draft.test".into());
            let value = vm.value();
            let (generation, command) = vm.begin(action, path.clone()).unwrap();
            vm.worker_available = false;
            vm.suspended = true;
            assert_eq!(
                vm.action(CorrectionAction::CloseEditor).availability,
                StartupAvailability::Available
            );
            vm.close_editor();
            assert!(!vm.editor_open());
            assert!(vm.is_working());
            assert_eq!(vm.generation, generation);
            vm.edit("hidden input callback".into());
            assert_eq!(vm.value(), value);
            let fresh = vm.complete(generation, command.execute());
            assert!(!vm.editor_open());
            assert!(!vm.is_working());
            assert_eq!(fresh.is_some(), action == CorrectionAction::Save);
            assert!(vm.report.contains(if action == CorrectionAction::Save {
                "App saved the configuration correction."
            } else {
                "App validated the draft"
            }));
            assert_eq!(
                vm.entry_action().availability,
                StartupAvailability::Available
            );
            vm.reopen_editor();
            assert!(vm.editor_open());
            assert_eq!(vm.value(), value);
            assert!(!vm.input_enabled());
        }
    }

    #[test]
    fn adr_0066_load_completion_keeps_closed_editor_closed_on_success_or_failure() {
        for readable in [false, true] {
            let temp = tempfile::tempdir().unwrap();
            let path = temp.path().join("config.toml");
            if readable {
                std::fs::write(&path, "invalid = [\n").unwrap();
            }
            let mut vm = CorrectionVm::new(true);
            vm.reopen_editor();
            assert!(!vm.editor_open());
            assert_eq!(vm.entry_action().action, CorrectionAction::Load);
            let (generation, command) = vm.begin(CorrectionAction::Load, path).unwrap();
            assert!(vm.editor_open());
            vm.close_editor();
            assert!(!vm.editor_open());
            assert_eq!(vm.entry_action().action, CorrectionAction::ReopenEditor);
            vm.complete(generation, command.execute());
            assert!(!vm.editor_open());
            assert!(!vm.report.is_empty());
            assert_eq!(vm.source.is_some(), readable);
            assert_eq!(
                vm.entry_action().action,
                if readable {
                    CorrectionAction::ReopenEditor
                } else {
                    CorrectionAction::Load
                }
            );
        }
    }
}
