//! Publisher Studio command and status boundary (ADR 0122 Decisions 1 to 6).

#![warn(clippy::pedantic)]

use std::collections::BTreeMap;
use std::fmt;
use std::fs;

use chrono::{DateTime, Utc};
use directories::BaseDirs;
use serde::Deserialize;

use super::control::{CommandRunner, ProcessCommandRunner};
use super::publisher_targets::{
    operator_text_arg, operator_text_value, publisher_config_path_arg,
    remote_publisher_config_path, PublisherTargetCommandError, PublisherTargetControl,
};
use super::transport::{Reachability, Transport};

macro_rules! string_enum {
    ($name:ident, $other:ident, {$($variant:ident => $text:literal),+ $(,)?}) => {
        #[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
        #[serde(from = "String")]
        pub enum $name { $($variant,)+ $other(String) }
        impl From<String> for $name {
            fn from(value: String) -> Self {
                match value.as_str() { $($text => Self::$variant,)+ _ => Self::$other(value) }
            }
        }
    };
}

string_enum!(StudioState, Unknown, {
    NotPaired => "not_paired", NoGrant => "no_grant", Starting => "starting",
    Waiting => "waiting", Live => "live", Failed => "failed", Stopped => "stopped",
    Ending => "ending", Ended => "ended"
});

string_enum!(StudioCode, Other, {
    DraftOpen => "draft_open", StreamNotLive => "stream_not_live", Network => "network",
    TooManyAttempts => "too_many_attempts", ClockWrong => "clock_wrong",
    NotGranted => "not_granted", GrantEnded => "grant_ended", VaultLocked => "vault_locked",
    LiveValueInvalid => "live_value_invalid", AppSignatureInvalid => "app_signature_invalid",
    AppKeyRequired => "app_key_required", AppNotActive => "app_not_active",
    BadStatus => "bad_status", NoGrant => "no_grant", Usage => "usage",
    ClipboardUnavailable => "clipboard_unavailable", NoTerminal => "no_terminal",
    InputFailed => "input_failed", PairingTextInvalid => "pairing_text_invalid",
    OriginInvalid => "origin_invalid", AppCodeInvalid => "app_code_invalid",
    AppCodeUsed => "app_code_used", AppKeyInUse => "app_key_in_use",
    SignerFailed => "signer_failed", StudioConnectFailed => "studio_connect_failed",
    TargetNotFound => "target_not_found", NoLiveItemGuid => "no_live_item_guid",
    NotPaired => "not_paired", StudioEndFailed => "studio_end_failed"
});

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct StudioTargetStatus {
    pub item_guid: String,
    pub state: StudioState,
    pub code: Option<StudioCode>,
    pub message: Option<String>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct StudioStatusFile {
    pub version: u32,
    pub clock_warning_secs: Option<i64>,
    pub targets: BTreeMap<String, StudioTargetStatus>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StudioStatusRead {
    Available(StudioStatusFile),
    NotAvailable,
    NotReadable { detail: String },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct StudioConnection {
    pub studio_origin: String,
    pub short_key: String,
    pub live_value_origin: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StudioCommandError {
    RemoteTarget,
    Target(PublisherTargetCommandError),
    Rejected {
        state: Option<StudioState>,
        code: StudioCode,
        error: String,
    },
    InvalidOutput {
        detail: String,
    },
}

impl fmt::Display for StudioCommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::RemoteTarget => {
                f.write_str("The publisher reads the clipboard of its own computer")
            }
            Self::Target(error) => error.fmt(f),
            Self::Rejected { error, .. } => f.write_str(error),
            Self::InvalidOutput { detail } => f.write_str(detail),
        }
    }
}
impl std::error::Error for StudioCommandError {}
impl From<PublisherTargetCommandError> for StudioCommandError {
    fn from(value: PublisherTargetCommandError) -> Self {
        Self::Target(value)
    }
}

type StudioResult<T> = Result<T, StudioCommandError>;

/// Return the command that the operator can run on the publisher computer.
#[must_use]
pub fn connect_command(instance: &str) -> String {
    format!(
        "musicindex-live-publisher studio connect --config {}",
        remote_publisher_config_path(instance)
    )
}

/// Return the state folder of the selected publisher instance.
///
/// # Errors
/// Returns an input error when the instance or the local home directory is unavailable.
pub fn publisher_state_dir(
    transport: &Transport,
    instance: &str,
) -> Result<String, PublisherTargetCommandError> {
    // Validate the instance through the shared configuration path boundary.
    publisher_config_path_arg(transport, instance)?;
    let instance = instance.trim();
    if matches!(transport, Transport::Ssh { .. }) {
        return Ok(format!(
            "~/.local/state/musicindex-live-publisher/{instance}"
        ));
    }
    let dirs = BaseDirs::new().ok_or_else(|| PublisherTargetCommandError::InvalidInput {
        detail: "The publisher home directory is not available.".to_owned(),
    })?;
    let root = dirs.state_dir().map_or_else(
        || dirs.home_dir().join(".local/state"),
        std::path::Path::to_path_buf,
    );
    root.join("musicindex-live-publisher")
        .join(instance)
        .into_os_string()
        .into_string()
        .map_err(|_| PublisherTargetCommandError::InvalidInput {
            detail: "The publisher state path is not UTF-8.".to_owned(),
        })
}

/// Cancellable Studio command transport (ADR 0122).
#[derive(Clone)]
pub(crate) struct CancellableStudioRunner<R> {
    pub(crate) runner: R,
    pub(crate) cancellation: crate::application::CancellationToken,
}

impl<R: CommandRunner> CommandRunner for CancellableStudioRunner<R> {
    fn run(&self, program: &str, args: &[String]) -> anyhow::Result<super::control::CommandOutput> {
        self.runner
            .run_cancellable(program, args, &|| self.cancellation.is_cancelled(), &|| {
                if program == "ssh" {
                    // The process on the host has the values without the shell quotes.
                    let line = args[5..]
                        .iter()
                        .map(|arg| operator_text_value(arg))
                        .collect::<Vec<_>>()
                        .join(" ");
                    let pattern = line.chars().fold(String::from("^"), |mut pattern, ch| {
                        if ".[]\\*^$()+?{}|".contains(ch) {
                            pattern.push('\\');
                        }
                        pattern.push(ch);
                        pattern
                    }) + "$";
                    // The remote shell expands `~` before the publisher starts.
                    // Match any home folder, so that no remote text goes into the
                    // pattern unescaped.
                    let pattern = pattern.replace("~/", "/.*/");
                    let quoted = format!("'{}'", pattern.replace('\'', "'\"'\"'"));
                    let mut stop_args = args[..5].to_vec();
                    // A dead connection ends after 3 missed answers of 5 seconds.
                    stop_args.splice(
                        0..0,
                        [
                            "-o".to_owned(),
                            "ServerAliveInterval=5".to_owned(),
                            "-o".to_owned(),
                            "ServerAliveCountMax=3".to_owned(),
                        ],
                    );
                    stop_args.push(format!("pkill -TERM -f -- {quoted}"));
                    let output = self.runner.run("ssh", &stop_args)?;
                    if !output.status.success() && output.status.code() != Some(1) {
                        anyhow::bail!("Remote Studio cancellation failed: {}", output.stderr);
                    }
                }
                Ok(())
            })
    }
}

impl<R: CommandRunner + Clone> PublisherTargetControl<R> {
    /// Run local pairing through the publisher.
    ///
    /// # Errors
    /// Returns a remote-target, command, or publisher response error.
    pub fn connect(&self, transport: &Transport, instance: &str) -> StudioResult<StudioConnection> {
        if matches!(transport, Transport::Ssh { .. }) {
            return Err(StudioCommandError::RemoteTarget);
        }
        let args = vec![
            "studio".into(),
            "connect".into(),
            "--config".into(),
            publisher_config_path_arg(transport, instance)?,
            "--json".into(),
        ];
        self.studio_command(transport, "studio connect", &args)
    }

    /// End the Studio show after the caller stops the publisher service.
    ///
    /// # Errors
    /// Returns a command error or the typed publisher response error.
    pub fn end_show(
        &self,
        transport: &Transport,
        instance: &str,
        target: &str,
    ) -> StudioResult<StudioState> {
        #[derive(Deserialize)]
        struct Ended {
            state: StudioState,
        }
        let args = vec![
            "studio".into(),
            "end".into(),
            "--config".into(),
            publisher_config_path_arg(transport, instance)?,
            "--state-dir".into(),
            publisher_state_dir(transport, instance)?,
            "--target".into(),
            operator_text_arg(transport, target),
            "--json".into(),
        ];
        let result: Ended = self.studio_command(transport, "studio end", &args)?;
        if result.state != StudioState::Ended {
            return Err(StudioCommandError::InvalidOutput {
                detail: "The publisher did not report an ended Studio show.".into(),
            });
        }
        Ok(result.state)
    }

    /// Read the status file without changing the publisher.
    #[must_use]
    pub fn read_studio_status(&self, transport: &Transport, instance: &str) -> StudioStatusRead {
        let path = match publisher_state_dir(transport, instance) {
            Ok(path) => format!("{path}/studio.json"),
            Err(error) => {
                return StudioStatusRead::NotReadable {
                    detail: error.to_string(),
                }
            }
        };
        let text = match transport {
            Transport::Local => match fs::read_to_string(path) {
                Ok(text) => text,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    return StudioStatusRead::NotAvailable
                }
                Err(error) => {
                    return StudioStatusRead::NotReadable {
                        detail: error.to_string(),
                    }
                }
            },
            Transport::Ssh { .. } => match transport.run(
                &self.runner,
                "env",
                // The C locale keeps the text of a missing file in English.
                &["LC_ALL=C".to_owned(), "cat".to_owned(), path],
            ) {
                Ok(run)
                    if run.reachability == Reachability::Reachable
                        && run.output.status.success() =>
                {
                    run.output.stdout
                }
                Ok(run)
                    if run.reachability == Reachability::Reachable
                        && run.output.stderr.contains("No such file or directory") =>
                {
                    return StudioStatusRead::NotAvailable
                }
                Ok(run) => {
                    return StudioStatusRead::NotReadable {
                        detail: run.output.stderr,
                    }
                }
                Err(error) => {
                    return StudioStatusRead::NotReadable {
                        detail: error.to_string(),
                    }
                }
            },
        };
        match serde_json::from_str::<StudioStatusFile>(&text) {
            Ok(file) if file.version == 1 => StudioStatusRead::Available(file),
            Ok(file) => StudioStatusRead::NotReadable {
                detail: format!("Studio status version {} is not supported.", file.version),
            },
            Err(error) => StudioStatusRead::NotReadable {
                detail: error.to_string(),
            },
        }
    }

    fn studio_command<T: serde::de::DeserializeOwned>(
        &self,
        transport: &Transport,
        operation: &'static str,
        args: &[String],
    ) -> StudioResult<T> {
        #[derive(Deserialize)]
        struct Envelope {
            ok: bool,
        }
        #[derive(Deserialize)]
        struct Failure {
            state: Option<StudioState>,
            code: StudioCode,
            error: String,
        }
        let output = self.run_publisher_command(transport, operation, args)?;
        let invalid = |error: serde_json::Error| StudioCommandError::InvalidOutput {
            detail: error.to_string(),
        };
        let envelope: Envelope = serde_json::from_str(&output.stdout).map_err(invalid)?;
        if output.status.success() && envelope.ok {
            return serde_json::from_str(&output.stdout).map_err(invalid);
        }
        if output.status.code() != Some(1) || envelope.ok {
            return Err(StudioCommandError::InvalidOutput {
                detail: format!("Publisher {operation} returned inconsistent output."),
            });
        }
        let failure: Failure = serde_json::from_str(&output.stdout).map_err(invalid)?;
        Err(StudioCommandError::Rejected {
            state: failure.state,
            code: failure.code,
            error: failure.error,
        })
    }
}

/// Run pairing with the process runner.
///
/// # Errors
/// Returns the typed publisher or command error.
pub fn connect(transport: &Transport, instance: &str) -> StudioResult<StudioConnection> {
    PublisherTargetControl::<ProcessCommandRunner>::default().connect(transport, instance)
}

/// End a Studio show with the process runner.
///
/// # Errors
/// Returns the typed publisher or command error.
pub fn end_show(transport: &Transport, instance: &str, target: &str) -> StudioResult<StudioState> {
    PublisherTargetControl::<ProcessCommandRunner>::default().end_show(transport, instance, target)
}

/// Read publisher Studio state with the process runner.
#[must_use]
pub fn read_studio_status(transport: &Transport, instance: &str) -> StudioStatusRead {
    PublisherTargetControl::<ProcessCommandRunner>::default()
        .read_studio_status(transport, instance)
}

#[cfg(test)]
mod tests {
    use super::super::control::CommandOutput;
    use super::*;
    use std::cell::RefCell;

    const EXAMPLE: &str = r#"{"version":1,"clock_warning_secs":null,"targets":{"NAME":{"item_guid":"GUID","state":"live","code":null,"message":null,"updated_at":"2026-12-07T20:00:00.000Z"}}}"#;

    #[derive(Default)]
    struct Stub {
        outputs: RefCell<Vec<CommandOutput>>,
        calls: RefCell<Vec<(String, Vec<String>)>>,
    }
    impl CommandRunner for &Stub {
        fn run(&self, program: &str, args: &[String]) -> anyhow::Result<CommandOutput> {
            self.calls
                .borrow_mut()
                .push((program.into(), args.to_vec()));
            Ok(self.outputs.borrow_mut().remove(0))
        }
    }
    fn stub(outputs: Vec<CommandOutput>) -> Stub {
        Stub {
            outputs: RefCell::new(outputs),
            ..Stub::default()
        }
    }

    #[test]
    fn adr_0122_ssh_cancel_matches_exact_studio_end_argument_line() {
        type Calls = std::rc::Rc<std::cell::RefCell<Vec<(String, Vec<String>)>>>;
        #[derive(Clone, Default)]
        struct CancelRunner(Calls);
        impl CommandRunner for CancelRunner {
            fn run(
                &self,
                program: &str,
                args: &[String],
            ) -> anyhow::Result<super::super::control::CommandOutput> {
                self.0.borrow_mut().push((program.into(), args.to_vec()));
                Ok(super::super::control::CommandOutput::success(""))
            }
            fn run_cancellable(
                &self,
                _: &str,
                _: &[String],
                _: &dyn Fn() -> bool,
                before_terminate: &dyn Fn() -> anyhow::Result<()>,
            ) -> anyhow::Result<super::super::control::CommandOutput> {
                before_terminate()?;
                anyhow::bail!("Command cancelled.")
            }
        }
        let runner = CancelRunner::default();
        let publisher = PublisherTargetControl::new(CancellableStudioRunner {
            runner: runner.clone(),
            cancellation: crate::application::CancellationToken::new(),
        });
        assert!(publisher
            .end_show(&Transport::ssh("fixture-host").unwrap(), "show-1", "target")
            .is_err());
        let calls = runner.0.borrow();
        assert_eq!(calls.len(), 1);
        assert_eq!(calls[0].0, "ssh");
        assert_eq!(
            calls[0].1,
            [
                "-o",
                "ServerAliveInterval=5",
                "-o",
                "ServerAliveCountMax=3",
                "-o",
                "BatchMode=yes",
                "-o",
                "ConnectTimeout=5",
                "fixture-host",
                r"pkill -TERM -f -- '^musicindex-live-publisher studio end --config /.*/\.config/musicindex-live-publisher/show-1/config\.toml --state-dir /.*/\.local/state/musicindex-live-publisher/show-1 --target target --json$'"
            ]
        );
    }

    /// ADR 0113 §Remote Control Uses SSH First and ADR 0122 Decision 5: a remote
    /// `studio end` gets the target name as one argument, and the cancel pattern
    /// matches the command line of that process.
    #[test]
    fn adr_0122_ssh_cancel_matches_a_target_name_with_a_space_and_a_metacharacter() {
        type Calls = std::rc::Rc<std::cell::RefCell<Vec<(String, Vec<String>)>>>;
        #[derive(Clone, Default)]
        struct CancelRunner(Calls);
        impl CommandRunner for CancelRunner {
            fn run(
                &self,
                program: &str,
                args: &[String],
            ) -> anyhow::Result<super::super::control::CommandOutput> {
                self.0.borrow_mut().push((program.into(), args.to_vec()));
                Ok(super::super::control::CommandOutput::success(""))
            }
            fn run_cancellable(
                &self,
                program: &str,
                args: &[String],
                _: &dyn Fn() -> bool,
                before_terminate: &dyn Fn() -> anyhow::Result<()>,
            ) -> anyhow::Result<super::super::control::CommandOutput> {
                self.0.borrow_mut().push((program.into(), args.to_vec()));
                before_terminate()?;
                anyhow::bail!("Command cancelled.")
            }
        }
        let name = "late show; echo $(id) 'x'";
        let runner = CancelRunner::default();
        let publisher = PublisherTargetControl::new(CancellableStudioRunner {
            runner: runner.clone(),
            cancellation: crate::application::CancellationToken::new(),
        });
        assert!(publisher
            .end_show(&Transport::ssh("fixture-host").unwrap(), "show-1", name)
            .is_err());
        let calls = runner.0.borrow();
        assert_eq!(calls.len(), 2);
        let end = &calls[0].1;
        let target = end.iter().position(|arg| arg == "--target").unwrap() + 1;
        assert_eq!(end[target], r"'late show; echo $(id) '\''x'\'''");
        // The process on the host has this command line after the shell removes the quotes.
        let process = format!(
            "musicindex-live-publisher studio end --config /home/op/.config/musicindex-live-publisher/show-1/config.toml --state-dir /home/op/.local/state/musicindex-live-publisher/show-1 --target {name} --json"
        );
        let stop = calls[1].1.last().unwrap();
        let pattern = stop.strip_prefix("pkill -TERM -f -- ").unwrap();
        let output = std::process::Command::new("sh")
            .arg("-c")
            .arg(format!("printf '%s\\n' \"$1\" | grep -E -x -- {pattern}"))
            .arg("sh")
            .arg(&process)
            .output()
            .expect("sh runs");
        assert!(
            output.status.success(),
            "ADR 0122 Decision 5: the cancel pattern {pattern} does not match `{process}`. \
             Build the pattern from operator_text_value of each argument."
        );
    }

    #[test]
    fn t20_01_status_example_preserves_target_and_time() {
        let file: StudioStatusFile = serde_json::from_str(EXAMPLE).unwrap();
        assert_eq!(file.version, 1);
        assert_eq!(file.clock_warning_secs, None);
        let target = &file.targets["NAME"];
        assert_eq!(target.item_guid, "GUID");
        assert_eq!(target.state, StudioState::Live);
        assert_eq!(target.code, None);
        assert_eq!(target.message, None);
        assert_eq!(target.updated_at.to_rfc3339(), "2026-12-07T20:00:00+00:00");
    }

    #[test]
    fn t20_01_all_states_and_unknown_are_typed() {
        for (text, state) in [
            ("not_paired", StudioState::NotPaired),
            ("no_grant", StudioState::NoGrant),
            ("starting", StudioState::Starting),
            ("waiting", StudioState::Waiting),
            ("live", StudioState::Live),
            ("failed", StudioState::Failed),
            ("stopped", StudioState::Stopped),
            ("ending", StudioState::Ending),
            ("ended", StudioState::Ended),
        ] {
            assert_eq!(StudioState::from(text.to_owned()), state);
        }
        assert_eq!(
            StudioState::from("future".to_owned()),
            StudioState::Unknown("future".into())
        );
    }

    #[test]
    fn t20_02_all_status_codes_and_unknown_are_typed() {
        for (text, code) in [
            ("draft_open", StudioCode::DraftOpen),
            ("stream_not_live", StudioCode::StreamNotLive),
            ("network", StudioCode::Network),
            ("too_many_attempts", StudioCode::TooManyAttempts),
            ("clock_wrong", StudioCode::ClockWrong),
            ("not_granted", StudioCode::NotGranted),
            ("grant_ended", StudioCode::GrantEnded),
            ("vault_locked", StudioCode::VaultLocked),
            ("live_value_invalid", StudioCode::LiveValueInvalid),
            ("app_signature_invalid", StudioCode::AppSignatureInvalid),
            ("app_key_required", StudioCode::AppKeyRequired),
            ("app_not_active", StudioCode::AppNotActive),
            ("bad_status", StudioCode::BadStatus),
            ("no_grant", StudioCode::NoGrant),
        ] {
            assert_eq!(StudioCode::from(text.to_owned()), code);
        }
        assert_eq!(
            StudioCode::from("future".to_owned()),
            StudioCode::Other("future".into())
        );
    }

    #[test]
    fn t20_03_connect_exact_arguments_and_typed_responses() {
        let runner = stub(vec![CommandOutput::success(
            r#"{"ok":true,"studio_origin":"https://studio.example","short_key":"short","live_value_origin":"https://value.example"}"#,
        )]);
        let result = PublisherTargetControl::new(&runner)
            .connect(&Transport::Local, "show-1")
            .unwrap();
        assert_eq!(result.short_key, "short");
        assert_eq!(connect_command("show-1"), "musicindex-live-publisher studio connect --config ~/.config/musicindex-live-publisher/show-1/config.toml");
        assert_eq!(
            runner.calls.borrow()[0],
            (
                "musicindex-live-publisher".into(),
                vec![
                    "studio".into(),
                    "connect".into(),
                    "--config".into(),
                    publisher_config_path_arg(&Transport::Local, "show-1").unwrap(),
                    "--json".into()
                ]
            )
        );
        for (code, expected) in [
            ("app_code_used", StudioCode::AppCodeUsed),
            ("clipboard_unavailable", StudioCode::ClipboardUnavailable),
        ] {
            let runner = stub(vec![CommandOutput::failure(
                Some(1),
                format!(r#"{{"ok":false,"error":"rejected","code":"{code}"}}"#),
                "",
            )]);
            assert_eq!(
                PublisherTargetControl::new(&runner).connect(&Transport::Local, "show-1"),
                Err(StudioCommandError::Rejected {
                    state: None,
                    code: expected,
                    error: "rejected".into()
                })
            );
        }
    }

    #[test]
    fn t20_04_remote_connect_runs_no_command() {
        let runner = Stub::default();
        assert_eq!(
            PublisherTargetControl::new(&runner)
                .connect(&Transport::ssh("host").unwrap(), "show-1"),
            Err(StudioCommandError::RemoteTarget)
        );
        assert!(runner.calls.borrow().is_empty());
    }

    #[test]
    fn t20_06_end_local_and_ssh_arguments_and_responses() {
        for transport in [Transport::Local, Transport::ssh("host").unwrap()] {
            let runner = stub(vec![CommandOutput::success(
                r#"{"ok":true,"state":"ended"}"#,
            )]);
            assert_eq!(
                PublisherTargetControl::new(&runner)
                    .end_show(&transport, "show-1", "NAME")
                    .unwrap(),
                StudioState::Ended
            );
            let calls = runner.calls.borrow();
            let args = &calls[0].1;
            let offset = if matches!(transport, Transport::Local) {
                0
            } else {
                6
            };
            assert_eq!(
                &args[offset..],
                &[
                    "studio".to_owned(),
                    "end".into(),
                    "--config".into(),
                    publisher_config_path_arg(&transport, "show-1").unwrap(),
                    "--state-dir".into(),
                    publisher_state_dir(&transport, "show-1").unwrap(),
                    "--target".into(),
                    operator_text_arg(&transport, "NAME"),
                    "--json".into()
                ]
            );
            assert_eq!(calls.len(), 1, "The caller stops the service.");
        }
        for (code, expected, state) in [
            ("no_live_item_guid", StudioCode::NoLiveItemGuid, None),
            (
                "draft_open",
                StudioCode::DraftOpen,
                Some(StudioState::Waiting),
            ),
        ] {
            let state_json = if state.is_some() {
                "\"waiting\""
            } else {
                "null"
            };
            let runner = stub(vec![CommandOutput::failure(
                Some(1),
                format!(
                    r#"{{"ok":false,"state":{state_json},"code":"{code}","error":"rejected"}}"#
                ),
                "",
            )]);
            assert_eq!(
                PublisherTargetControl::new(&runner).end_show(&Transport::Local, "show-1", "NAME"),
                Err(StudioCommandError::Rejected {
                    state,
                    code: expected,
                    error: "rejected".into()
                })
            );
        }
    }

    #[test]
    fn t20_07_remote_status_reads_cat_and_classifies_missing_and_invalid_files() {
        let transport = Transport::ssh("host").unwrap();
        for (output, expected) in [
            (
                CommandOutput::success(EXAMPLE),
                StudioStatusRead::Available(serde_json::from_str(EXAMPLE).unwrap()),
            ),
            (
                CommandOutput::failure(Some(1), "", "cat: file: No such file or directory"),
                StudioStatusRead::NotAvailable,
            ),
        ] {
            let runner = stub(vec![output]);
            assert_eq!(
                PublisherTargetControl::new(&runner).read_studio_status(&transport, "show-1"),
                expected
            );
            let calls = runner.calls.borrow();
            assert_eq!(calls[0].0, "ssh");
            assert_eq!(
                &calls[0].1[5..],
                &[
                    "env",
                    "LC_ALL=C",
                    "cat",
                    "~/.local/state/musicindex-live-publisher/show-1/studio.json"
                ]
            );
        }
        let runner = stub(vec![CommandOutput::success("invalid")]);
        assert!(matches!(
            PublisherTargetControl::new(&runner).read_studio_status(&transport, "show-1"),
            StudioStatusRead::NotReadable { .. }
        ));
    }

    #[test]
    fn t20_status_rejects_inconsistent_command_envelopes() {
        for output in [
            CommandOutput::success(r#"{"ok":false}"#),
            CommandOutput::failure(Some(2), r#"{"ok":false,"code":"usage","error":"bad"}"#, ""),
            CommandOutput::success("invalid"),
        ] {
            let runner = stub(vec![output]);
            assert!(matches!(
                PublisherTargetControl::new(&runner).connect(&Transport::Local, "show-1"),
                Err(StudioCommandError::InvalidOutput { .. })
            ));
        }
    }
}
