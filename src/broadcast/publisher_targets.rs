#![warn(clippy::pedantic)]

//! Publisher target command control for ADR 0113.
//!
//! This module owns the `musicindex-live-publisher target` command boundary.
//! It runs every command through a task 010 transport, passes broadcaster
//! token file paths only, and restarts the selected publisher unit through
//! `broadcast::control` after a successful target mutation.

use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};

use directories::BaseDirs;
use serde::{Deserialize, Serialize};

use crate::broadcast::control::{
    CommandOutput, CommandRunner, ProcessCommandRunner, ServiceControl, UnitRef,
};
use crate::broadcast::transport::{Reachability, Transport};

const PUBLISHER_BINARY: &str = "musicindex-live-publisher";
const TARGET_EXISTS_EXIT_CODE: i32 = 2;
const TARGET_NOT_FOUND_EXIT_CODE: i32 = 3;
/// A publisher that has no `target` commands never reaches its `target` parser.
/// The word falls through to the run-mode parser, which prints this.
const UNEXPECTED_TARGET_ARGUMENT: &str = "unexpected argument target";

type TargetResult<T> = std::result::Result<T, PublisherTargetCommandError>;

/// Redacted target summary returned by the publisher CLI.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct PublisherTarget {
    /// Configured target name.
    pub name: String,
    /// Relay event identifier used by this target.
    pub event_id: String,
    /// Token file path on the publisher host.
    pub token_file: PathBuf,
    /// The delay, in seconds, that a podcast app gets on Socket.IO. The relay
    /// applies it to Socket.IO and `GET /remoteValue` only. SSE, the metadata
    /// read and the display routes do not wait for it
    /// (`musicindex-live-publisher` ADR 0011, `musicindex-live-relay` ADR 0004).
    pub stream_delay_secs: f64,
}

/// Redacted target list returned by the publisher CLI.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
pub struct PublisherTargetList {
    /// Target rows from the publisher configuration.
    pub targets: Vec<PublisherTarget>,
}

/// Publisher target command failure with stable unavailable states.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PublisherTargetCommandError {
    /// The selected host cannot be reached through its transport.
    NotReachable,
    /// The installed publisher does not expose target commands yet.
    CommandsUnavailable,
    /// A target add tried to create an existing target.
    TargetExists {
        /// Target name reported by the caller.
        name: String,
    },
    /// A target remove tried to delete an absent target.
    TargetNotFound {
        /// Target name reported by the caller.
        name: String,
    },
    /// The action targets the private instance (ADR 0111 Decision 4).
    PrivateInstance {
        /// Private instance name.
        instance: String,
    },
    /// A caller supplied an invalid command input.
    InvalidInput {
        /// Validation failure detail.
        detail: String,
    },
    /// A command could not be spawned or waited on.
    CommandIo {
        /// Command runner failure detail.
        detail: String,
    },
    /// The publisher command failed without a narrower state.
    CommandFailed {
        /// Publisher subcommand that failed.
        operation: &'static str,
        /// Process exit code, when the platform reported one.
        code: Option<i32>,
        /// Stderr/stdout detail from the command.
        detail: String,
    },
    /// The publisher list output was not the shipped JSON contract.
    InvalidOutput {
        /// JSON parse failure detail.
        detail: String,
    },
    /// Target mutation succeeded but the publisher service restart failed.
    RestartFailed {
        /// Restart failure detail.
        detail: String,
    },
}

impl fmt::Display for PublisherTargetCommandError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotReachable => formatter.write_str("publisher host is not reachable"),
            Self::CommandsUnavailable => {
                formatter.write_str("publisher target commands are unavailable")
            }
            Self::TargetExists { name } => write!(formatter, "publisher target {name} exists"),
            Self::TargetNotFound { name } => {
                write!(formatter, "publisher target {name} not found")
            }
            Self::PrivateInstance { instance } => write!(
                formatter,
                "ADR 0111 Decision 4: HitIt does not attach or detach a target on the private instance {instance}. Use a show instance."
            ),
            Self::InvalidInput { detail }
            | Self::CommandIo { detail }
            | Self::InvalidOutput { detail }
            | Self::RestartFailed { detail } => formatter.write_str(detail),
            Self::CommandFailed {
                operation,
                code,
                detail,
            } => match code {
                Some(code) if detail.is_empty() => {
                    write!(formatter, "{operation} failed with exit {code}")
                }
                Some(code) => write!(formatter, "{operation} failed with exit {code}: {detail}"),
                None if detail.is_empty() => write!(formatter, "{operation} failed"),
                None => write!(formatter, "{operation} failed: {detail}"),
            },
        }
    }
}

impl Error for PublisherTargetCommandError {}

/// Blocking publisher target control boundary.
#[derive(Clone, Debug)]
pub struct PublisherTargetControl<R> {
    pub(crate) runner: R,
}

impl Default for PublisherTargetControl<ProcessCommandRunner> {
    fn default() -> Self {
        Self {
            runner: ProcessCommandRunner,
        }
    }
}

impl<R: CommandRunner + Clone> PublisherTargetControl<R> {
    /// Build target control with an explicit command runner.
    #[must_use]
    pub const fn new(runner: R) -> Self {
        Self { runner }
    }

    /// List publisher targets for one service instance.
    ///
    /// # Errors
    ///
    /// Returns `CommandsUnavailable` for an older publisher without target
    /// commands, `NotReachable` for an unreachable host, or an output error if
    /// the JSON shape is not the shipped target-list contract.
    pub fn list_targets(
        &self,
        transport: &Transport,
        instance: &str,
    ) -> TargetResult<PublisherTargetList> {
        let args = target_list_args(transport, instance)?;
        let output = self.run_publisher_command(transport, "target list", &args)?;
        if !output.status.success() {
            return Err(classify_failure("target list", None, &output));
        }
        serde_json::from_str::<PublisherTargetList>(&output.stdout).map_err(|error| {
            PublisherTargetCommandError::InvalidOutput {
                detail: format!("parse publisher target list JSON: {error}"),
            }
        })
    }

    /// Attach an event to a publisher target and restart the publisher.
    ///
    /// # Errors
    ///
    /// Returns a stable target-command state or a restart failure. The token
    /// path is passed as a path argument; token contents are never read here.
    #[expect(
        clippy::too_many_arguments,
        reason = "ADR 0122 adds the live item guid to the existing Attach boundary"
    )]
    pub fn attach_event(
        &self,
        transport: &Transport,
        private_instance: &str,
        instance: &str,
        target_name: &str,
        event_id: &str,
        token_path: &Path,
        live_item_guid: Option<&str>,
    ) -> TargetResult<()> {
        refuse_private_instance(private_instance, instance)?;
        let target_name = normalize_required("target name", target_name)?;
        let args = target_add_args(transport, instance, &target_name, event_id, token_path)?;
        let output = self.run_publisher_command(transport, "target add", &args)?;
        if !output.status.success() {
            return Err(classify_failure("target add", Some(&target_name), &output));
        }
        let mut studio_args = vec![
            "target".to_owned(),
            "studio".to_owned(),
            "--config".to_owned(),
            publisher_config_path_arg(transport, instance)?,
            "--target".to_owned(),
            operator_text_arg(transport, &target_name),
        ];
        match live_item_guid {
            Some(guid) => studio_args.extend([
                "--live-item-guid".to_owned(),
                operator_text_arg(transport, guid),
            ]),
            None => studio_args.push("--clear".to_owned()),
        }
        let output = self.run_publisher_command(transport, "target studio", &studio_args)?;
        if !output.status.success() {
            return Err(classify_failure(
                "target studio",
                Some(&target_name),
                &output,
            ));
        }
        self.restart_publisher(transport, instance)
    }

    /// Detach a publisher target and restart the publisher.
    ///
    /// # Errors
    ///
    /// Returns a stable target-command state or a restart failure.
    pub fn detach_target(
        &self,
        transport: &Transport,
        private_instance: &str,
        instance: &str,
        target_name: &str,
    ) -> TargetResult<()> {
        refuse_private_instance(private_instance, instance)?;
        let target_name = normalize_required("target name", target_name)?;
        let args = target_remove_args(transport, instance, &target_name)?;
        let output = self.run_publisher_command(transport, "target remove", &args)?;
        if !output.status.success() {
            return Err(classify_failure(
                "target remove",
                Some(&target_name),
                &output,
            ));
        }
        self.restart_publisher(transport, instance)
    }

    pub(crate) fn run_publisher_command(
        &self,
        transport: &Transport,
        operation: &'static str,
        args: &[String],
    ) -> TargetResult<CommandOutput> {
        let run = transport
            .run(&self.runner, PUBLISHER_BINARY, args)
            .map_err(|error| PublisherTargetCommandError::CommandIo {
                detail: format!("{operation}: {error:#}"),
            })?;
        if matches!(run.reachability, Reachability::NotReachable) {
            return Err(PublisherTargetCommandError::NotReachable);
        }
        Ok(run.output)
    }

    fn restart_publisher(&self, transport: &Transport, instance: &str) -> TargetResult<()> {
        let instance = normalize_required("publisher instance name", instance)?;
        let unit = UnitRef::publisher(&instance).map_err(|error| {
            PublisherTargetCommandError::InvalidInput {
                detail: format!("{error:#}"),
            }
        })?;
        ServiceControl::new(self.runner.clone())
            .restart(transport, &unit)
            .map_err(|error| PublisherTargetCommandError::RestartFailed {
                detail: format!("restart publisher after target change: {error:#}"),
            })
    }
}

/// List targets with the real command runner.
///
/// # Errors
///
/// Returns a stable target-command state when the host, command, or output
/// cannot satisfy the publisher control-surface contract.
pub fn list_targets(transport: &Transport, instance: &str) -> TargetResult<PublisherTargetList> {
    PublisherTargetControl::default().list_targets(transport, instance)
}

/// Attach an event with the real command runner.
///
/// # Errors
///
/// Returns a stable target-command state when attach or restart fails.
pub fn attach_event(
    transport: &Transport,
    private_instance: &str,
    instance: &str,
    target_name: &str,
    event_id: &str,
    token_path: &Path,
    live_item_guid: Option<&str>,
) -> TargetResult<()> {
    PublisherTargetControl::default().attach_event(
        transport,
        private_instance,
        instance,
        target_name,
        event_id,
        token_path,
        live_item_guid,
    )
}

/// Detach a target with the real command runner.
///
/// # Errors
///
/// Returns a stable target-command state when detach or restart fails.
pub fn detach_target(
    transport: &Transport,
    private_instance: &str,
    instance: &str,
    target_name: &str,
) -> TargetResult<()> {
    PublisherTargetControl::default().detach_target(
        transport,
        private_instance,
        instance,
        target_name,
    )
}

/// Refuse an action on the private instance (ADR 0111 Decision 4).
///
/// Attach, Detach and Replace on a target all run through the functions of
/// this module. Each one calls this check before it runs a command.
///
/// # Errors
///
/// Returns `PrivateInstance` when `instance` is the private instance.
pub fn refuse_private_instance(private_instance: &str, instance: &str) -> TargetResult<()> {
    if private_instance.trim() == instance.trim() {
        return Err(PublisherTargetCommandError::PrivateInstance {
            instance: instance.trim().to_owned(),
        });
    }
    Ok(())
}

fn target_list_args(transport: &Transport, instance: &str) -> TargetResult<Vec<String>> {
    let config_path = publisher_config_path_arg(transport, instance)?;
    Ok(vec![
        "target".to_owned(),
        "list".to_owned(),
        "--config".to_owned(),
        config_path,
        "--json".to_owned(),
    ])
}

fn target_add_args(
    transport: &Transport,
    instance: &str,
    target_name: &str,
    event_id: &str,
    token_path: &Path,
) -> TargetResult<Vec<String>> {
    let config_path = publisher_config_path_arg(transport, instance)?;
    let event_id = normalize_required("event id", event_id)?;
    let token_path = host_path_arg(transport, &path_arg("token file path", token_path)?);
    Ok(vec![
        "target".to_owned(),
        "add".to_owned(),
        "--config".to_owned(),
        config_path,
        "--name".to_owned(),
        operator_text_arg(transport, target_name),
        "--event-id".to_owned(),
        operator_text_arg(transport, &event_id),
        "--token-file".to_owned(),
        token_path,
        "--replace".to_owned(),
    ])
}

fn target_remove_args(
    transport: &Transport,
    instance: &str,
    target_name: &str,
) -> TargetResult<Vec<String>> {
    let config_path = publisher_config_path_arg(transport, instance)?;
    Ok(vec![
        "target".to_owned(),
        "remove".to_owned(),
        "--config".to_owned(),
        config_path,
        "--name".to_owned(),
        operator_text_arg(transport, target_name),
    ])
}

pub(crate) fn publisher_config_path_arg(
    transport: &Transport,
    instance: &str,
) -> TargetResult<String> {
    let instance = normalize_required("publisher instance name", instance)?;
    let path = match transport {
        Transport::Local => local_publisher_config_path(&instance)?,
        Transport::Ssh { .. } => remote_publisher_config_path(&instance),
    };
    Ok(path)
}

pub(crate) fn remote_publisher_config_path(instance: &str) -> String {
    format!("~/.config/musicindex-live-publisher/{instance}/config.toml")
}

fn local_publisher_config_path(instance: &str) -> TargetResult<String> {
    let home = BaseDirs::new()
        .map(|dirs| dirs.home_dir().to_path_buf())
        .ok_or_else(|| PublisherTargetCommandError::InvalidInput {
            detail: "could not determine user home directory".to_owned(),
        })?;
    path_arg(
        "publisher config path",
        &home
            .join(".config")
            .join("musicindex-live-publisher")
            .join(instance)
            .join("config.toml"),
    )
}

/// Give operator text as one argument on the publisher host.
///
/// SSH joins its arguments into one remote shell line. Thus a remote value
/// gets single quotes, so that a space or a `;` in a target name or in a
/// Studio live item `guid` stays in the value (ADR 0113 §Remote Control Uses
/// SSH First, ADR 0122 Decision 4).
pub(crate) fn operator_text_arg(transport: &Transport, value: &str) -> String {
    match transport {
        Transport::Local => value.to_owned(),
        Transport::Ssh { .. } => format!("'{}'", value.replace('\'', "'\\''")),
    }
}

/// Give a path as one argument on the publisher host.
///
/// Over SSH, a path that starts with `~/` keeps the tilde expansion of the
/// remote shell, and the rest of the path gets single quotes. `~` alone stays
/// as it is. Each other path gets single quotes in full, so a `~user` path is
/// not expanded (ADR 0113 §Remote Control Uses SSH First).
pub(crate) fn host_path_arg(transport: &Transport, path: &str) -> String {
    match transport {
        Transport::Local => path.to_owned(),
        Transport::Ssh { .. } if path == "~" || path == "~/" => path.to_owned(),
        Transport::Ssh { .. } => match path.strip_prefix("~/") {
            Some(rest) => format!("~/{}", operator_text_arg(transport, rest)),
            None => operator_text_arg(transport, path),
        },
    }
}

/// Give the value that the remote shell makes from one argument of
/// [`operator_text_arg`]. Other arguments stay as they are.
pub(crate) fn operator_text_value(arg: &str) -> String {
    match arg
        .strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''))
    {
        Some(inner) if arg.len() >= 2 => inner.replace("'\\''", "'"),
        _ => arg.to_owned(),
    }
}

fn path_arg(label: &str, path: &Path) -> TargetResult<String> {
    path.to_str()
        .map(str::to_owned)
        .ok_or_else(|| PublisherTargetCommandError::InvalidInput {
            detail: format!("{label} must be UTF-8: {}", path.display()),
        })
}

fn normalize_required(label: &str, value: &str) -> TargetResult<String> {
    let value = value.trim();
    if value.is_empty() {
        return Err(PublisherTargetCommandError::InvalidInput {
            detail: format!("{label} cannot be empty"),
        });
    }
    Ok(value.to_owned())
}

fn classify_failure(
    operation: &'static str,
    target_name: Option<&str>,
    output: &CommandOutput,
) -> PublisherTargetCommandError {
    if target_commands_unavailable(output) {
        return PublisherTargetCommandError::CommandsUnavailable;
    }
    match (operation, output.status.code(), target_name) {
        ("target add", Some(TARGET_EXISTS_EXIT_CODE), Some(name)) => {
            PublisherTargetCommandError::TargetExists {
                name: name.to_owned(),
            }
        }
        ("target remove" | "target studio", Some(TARGET_NOT_FOUND_EXIT_CODE), Some(name)) => {
            PublisherTargetCommandError::TargetNotFound {
                name: name.to_owned(),
            }
        }
        _ => PublisherTargetCommandError::CommandFailed {
            operation,
            code: output.status.code(),
            detail: command_detail(output),
        },
    }
}

fn target_commands_unavailable(output: &CommandOutput) -> bool {
    // Only the run-mode message means the commands are absent.
    //
    // `unknown target subcommand` says the opposite: the publisher holds the
    // command group and rejected the subcommand this app sent. Reading that as
    // "too old" sends the operator to upgrade a publisher that is current.
    let message = format!("{}\n{}", output.stdout, output.stderr).to_ascii_lowercase();
    message.contains(UNEXPECTED_TARGET_ARGUMENT)
}

fn command_detail(output: &CommandOutput) -> String {
    let detail = if output.stderr.trim().is_empty() {
        output.stdout.trim()
    } else {
        output.stderr.trim()
    };
    detail.to_owned()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::Path;

    use anyhow::{anyhow, Result};

    use super::*;

    #[derive(Clone, Debug, Eq, PartialEq)]
    struct RecordedCall {
        program: String,
        args: Vec<String>,
    }

    #[derive(Debug)]
    struct StubRunner {
        outputs: RefCell<Vec<CommandOutput>>,
        calls: RefCell<Vec<RecordedCall>>,
    }

    impl StubRunner {
        fn new(outputs: Vec<CommandOutput>) -> Self {
            Self {
                outputs: RefCell::new(outputs),
                calls: RefCell::new(Vec::new()),
            }
        }

        fn calls(&self) -> Vec<RecordedCall> {
            self.calls.borrow().clone()
        }
    }

    impl CommandRunner for &StubRunner {
        fn run(&self, program: &str, args: &[String]) -> Result<CommandOutput> {
            self.calls.borrow_mut().push(RecordedCall {
                program: program.to_owned(),
                args: args.to_vec(),
            });
            let mut outputs = self.outputs.borrow_mut();
            if outputs.is_empty() {
                return Err(anyhow!("stub command output missing"));
            }
            Ok(outputs.remove(0))
        }
    }

    #[test]
    fn list_targets_parses_publisher_json_envelope() -> Result<()> {
        let runner = StubRunner::new(vec![CommandOutput::success(
            r#"{"targets":[{"name":"default","event_id":"event-one","token_file":"/tmp/default.token","stream_delay_secs":0.0}]}"#,
        )]);
        let control = PublisherTargetControl::new(&runner);

        let targets = control.list_targets(&Transport::local(), "mixxx")?;

        assert_eq!(
            targets,
            PublisherTargetList {
                targets: vec![PublisherTarget {
                    name: "default".to_owned(),
                    event_id: "event-one".to_owned(),
                    token_file: PathBuf::from("/tmp/default.token"),
                    stream_delay_secs: 0.0,
                }],
            }
        );
        assert_eq!(runner.calls().len(), 1);
        assert_eq!(runner.calls()[0].program, PUBLISHER_BINARY);
        assert_eq!(runner.calls()[0].args[0..2], ["target", "list"]);
        assert!(runner.calls()[0].args.contains(&"--json".to_owned()));
        Ok(())
    }

    #[test]
    fn adr_0059_packet_014_attach_event_replaces_target_and_restarts_publisher() -> Result<()> {
        let runner = StubRunner::new(vec![
            CommandOutput::success("written"),
            CommandOutput::success(""),
            CommandOutput::success(""),
        ]);
        let control = PublisherTargetControl::new(&runner);
        let token_path = Path::new("/tmp/event-one.token");

        control.attach_event(
            &Transport::local(),
            "mixxx",
            "show-1",
            "late-night",
            "event-one",
            token_path,
            None,
        )?;

        let calls = runner.calls();
        assert_eq!(calls.len(), 3);
        assert_eq!(calls[0].program, PUBLISHER_BINARY);
        assert_eq!(calls[0].args[0..2], ["target", "add"]);
        assert!(calls[0].args.contains(&"--name".to_owned()));
        assert!(calls[0].args.contains(&"late-night".to_owned()));
        assert!(calls[0].args.contains(&"--event-id".to_owned()));
        assert!(calls[0].args.contains(&"event-one".to_owned()));
        assert!(calls[0].args.contains(&"--token-file".to_owned()));
        assert!(calls[0].args.contains(&token_path.display().to_string()));
        assert!(
            calls[0].args.contains(&"--replace".to_owned()),
            "target attach must replace an existing publisher target"
        );
        assert!(
            !calls[0].args.contains(&"secret-token-text".to_owned()),
            "target attach must not pass token text"
        );
        assert_eq!(calls[1].args[0..2], ["target", "studio"]);
        assert!(calls[1].args.contains(&"--clear".to_owned()));
        assert_eq!(calls[2].program, format!("{}{}", "system", "ctl"));
        assert_eq!(
            calls[2].args,
            vec![
                "--user".to_owned(),
                "restart".to_owned(),
                "musicindex-live-publisher@show-1.service".to_owned(),
            ]
        );
        Ok(())
    }

    #[test]
    fn detach_target_removes_by_name_and_restarts_publisher() -> Result<()> {
        let runner = StubRunner::new(vec![
            CommandOutput::success("removed"),
            CommandOutput::success(""),
        ]);
        let control = PublisherTargetControl::new(&runner);

        control.detach_target(&Transport::local(), "mixxx", "show-1", "late-night")?;

        let calls = runner.calls();
        assert_eq!(calls.len(), 2);
        assert_eq!(calls[0].program, PUBLISHER_BINARY);
        assert_eq!(calls[0].args[0..2], ["target", "remove"]);
        assert!(calls[0].args.contains(&"--name".to_owned()));
        assert!(calls[0].args.contains(&"late-night".to_owned()));
        assert_eq!(calls[1].program, format!("{}{}", "system", "ctl"));
        assert!(calls[1].args.contains(&"restart".to_owned()));
        Ok(())
    }

    /// A publisher that holds the command group and rejects the subcommand is a
    /// different answer from one that has no command group. Reading the first as
    /// "too old" sends an operator to upgrade a publisher that is current.
    #[test]
    fn unknown_subcommand_is_a_failure_and_not_an_absent_feature() {
        let runner = StubRunner::new(vec![CommandOutput::failure(
            Some(1),
            "",
            "unknown target subcommand attach",
        )]);
        let control = PublisherTargetControl::new(&runner);

        let error = control
            .attach_event(
                &Transport::local(),
                "mixxx",
                "show-1",
                "default",
                "event-one",
                Path::new("/tmp/token"),
                None,
            )
            .expect_err("unknown subcommand fails");

        assert!(
            !matches!(error, PublisherTargetCommandError::CommandsUnavailable),
            "an unknown subcommand is not an absent feature, got {error:?}"
        );
    }

    #[test]
    fn missing_target_command_reports_commands_unavailable_without_restart() {
        let runner = StubRunner::new(vec![CommandOutput::failure(
            Some(1),
            "",
            "Error: unexpected argument target",
        )]);
        let control = PublisherTargetControl::new(&runner);

        let error = control
            .attach_event(
                &Transport::local(),
                "mixxx",
                "show-1",
                "default",
                "event-one",
                Path::new("/tmp/event-one.token"),
                None,
            )
            .expect_err("old publisher should report command unavailability");

        assert_eq!(error, PublisherTargetCommandError::CommandsUnavailable);
        assert_eq!(
            runner.calls().len(),
            1,
            "unavailable command must not restart"
        );
    }

    #[test]
    fn adr_0059_packet_014_unexpected_target_argument_reports_commands_unavailable() {
        let runner = StubRunner::new(vec![CommandOutput::failure(
            Some(1),
            "",
            "Error: unexpected argument target",
        )]);
        let control = PublisherTargetControl::new(&runner);

        let error = control
            .list_targets(&Transport::local(), "mixxx")
            .expect_err("old publisher parser should report command unavailability");

        assert_eq!(error, PublisherTargetCommandError::CommandsUnavailable);
    }

    #[test]
    fn publisher_not_reachable_is_separate_from_command_failure() -> Result<()> {
        let runner = StubRunner::new(vec![CommandOutput::failure(
            Some(255),
            "",
            "ssh: connect to host studio port 22: Connection refused",
        )]);
        let control = PublisherTargetControl::new(&runner);

        let error = control
            .list_targets(&Transport::ssh("studio")?, "mixxx")
            .expect_err("ssh connect failure should be reachability");

        assert_eq!(error, PublisherTargetCommandError::NotReachable);
        Ok(())
    }

    #[test]
    fn target_exists_and_not_found_exit_codes_are_not_commands_unavailable() {
        let runner = StubRunner::new(vec![CommandOutput::failure(
            Some(TARGET_EXISTS_EXIT_CODE),
            "",
            "target default already exists",
        )]);
        let control = PublisherTargetControl::new(&runner);

        let error = control
            .attach_event(
                &Transport::local(),
                "mixxx",
                "show-1",
                "default",
                "event-one",
                Path::new("/tmp/event-one.token"),
                None,
            )
            .expect_err("duplicate target should stay distinct");

        assert_eq!(
            error,
            PublisherTargetCommandError::TargetExists {
                name: "default".to_owned(),
            }
        );

        let runner = StubRunner::new(vec![CommandOutput::failure(
            Some(TARGET_NOT_FOUND_EXIT_CODE),
            "",
            "target default not found",
        )]);
        let control = PublisherTargetControl::new(&runner);

        let error = control
            .detach_target(&Transport::local(), "mixxx", "show-1", "default")
            .expect_err("missing target should stay distinct");

        assert_eq!(
            error,
            PublisherTargetCommandError::TargetNotFound {
                name: "default".to_owned(),
            }
        );
    }

    #[test]
    fn ssh_target_commands_use_remote_instance_config_path() -> Result<()> {
        let runner = StubRunner::new(vec![CommandOutput::success(r#"{"targets":[]}"#)]);
        let control = PublisherTargetControl::new(&runner);

        control.list_targets(&Transport::ssh("studio")?, "mixxx")?;

        let calls = runner.calls();
        assert_eq!(calls[0].program, "ssh");
        assert!(calls[0]
            .args
            .contains(&"~/.config/musicindex-live-publisher/mixxx/config.toml".to_owned()));
        Ok(())
    }

    /// ADR 0111 criterion 5: Attach, Replace (Attach with a replacement) and
    /// Detach on the private instance give an error and run no command.
    #[test]
    fn adr_0111_attach_and_detach_refuse_the_private_instance() {
        let runner = StubRunner::new(vec![]);
        let control = PublisherTargetControl::new(&runner);

        let attach = control
            .attach_event(
                &Transport::local(),
                "mixxx",
                "mixxx",
                "default",
                "event-one",
                Path::new("/tmp/event-one.token"),
                None,
            )
            .expect_err("attach on the private instance");
        let detach = control
            .detach_target(&Transport::local(), "mixxx", "mixxx", "default")
            .expect_err("detach on the private instance");

        for error in [attach, detach] {
            assert!(
                matches!(error, PublisherTargetCommandError::PrivateInstance { .. }),
                "{error:?}"
            );
            assert!(error.to_string().contains("ADR 0111 Decision 4"));
        }
        assert!(runner.calls().is_empty(), "no command may run");
    }

    #[test]
    fn list_rejects_bare_array_contract_drift() {
        let runner = StubRunner::new(vec![CommandOutput::success(r"[]")]);
        let control = PublisherTargetControl::new(&runner);

        let error = control
            .list_targets(&Transport::local(), "mixxx")
            .expect_err("bare target array should not satisfy the contract");

        assert!(matches!(
            error,
            PublisherTargetCommandError::InvalidOutput { .. }
        ));
    }
}

#[cfg(test)]
mod studio_attach_tests {
    use super::*;
    use std::cell::RefCell;

    #[derive(Default)]
    struct Runner {
        calls: RefCell<Vec<(String, Vec<String>)>>,
        studio_exit: Option<i32>,
    }
    impl CommandRunner for &Runner {
        fn run(&self, program: &str, args: &[String]) -> anyhow::Result<CommandOutput> {
            self.calls
                .borrow_mut()
                .push((program.to_owned(), args.to_vec()));
            if args.get(1).is_some_and(|arg| arg == "studio") {
                if let Some(exit) = self.studio_exit {
                    return Ok(CommandOutput::failure(Some(exit), "", "target not found"));
                }
            }
            Ok(CommandOutput::success(""))
        }
    }

    #[test]
    fn t20_05_attach_sets_or_clears_guid_before_one_restart() {
        for guid in [Some("live item guid"), None] {
            let runner = Runner::default();
            PublisherTargetControl::new(&runner)
                .attach_event(
                    &Transport::Local,
                    "private",
                    "show-1",
                    "target",
                    "event",
                    Path::new("/tmp/token"),
                    guid,
                )
                .unwrap();
            let calls = runner.calls.borrow();
            assert_eq!(calls.len(), 3);
            assert_eq!(&calls[0].1[..2], &["target", "add"]);
            assert!(calls[0].1.contains(&"--replace".into()));
            let mut expected = vec![
                "target".to_owned(),
                "studio".into(),
                "--config".into(),
                publisher_config_path_arg(&Transport::Local, "show-1").unwrap(),
                "--target".into(),
                "target".into(),
            ];
            match guid {
                Some(guid) => expected.extend(["--live-item-guid".into(), guid.into()]),
                None => expected.push("--clear".into()),
            }
            assert_eq!(calls[1].1, expected);
            assert_eq!(
                calls[2].1,
                [
                    "--user",
                    "restart",
                    "musicindex-live-publisher@show-1.service"
                ]
            );
        }
    }

    #[test]
    fn t20_05_missing_studio_target_prevents_restart() {
        let runner = Runner {
            studio_exit: Some(3),
            ..Runner::default()
        };
        assert_eq!(
            PublisherTargetControl::new(&runner).attach_event(
                &Transport::Local,
                "private",
                "show-1",
                "target",
                "event",
                Path::new("/tmp/token"),
                Some("guid")
            ),
            Err(PublisherTargetCommandError::TargetNotFound {
                name: "target".into()
            })
        );
        assert_eq!(runner.calls.borrow().len(), 2);
    }

    /// Give the arguments that a POSIX shell makes from one SSH command line.
    fn remote_shell_words(line: &str) -> Vec<String> {
        remote_shell_words_with_home(line, "/home/op")
    }

    /// Give the arguments that a POSIX shell with `HOME` set to `home` makes
    /// from one SSH command line.
    fn remote_shell_words_with_home(line: &str, home: &str) -> Vec<String> {
        let output = std::process::Command::new("sh")
            .env("HOME", home)
            .arg("-c")
            .arg(format!(
                "for word in {line}; do printf '%s\\0' \"$word\"; done"
            ))
            .output()
            .expect("sh runs");
        assert!(output.status.success(), "sh failed: {output:?}");
        String::from_utf8(output.stdout)
            .expect("UTF-8")
            .split_terminator('\0')
            .map(str::to_owned)
            .collect()
    }

    /// ADR 0113 §Remote Control Uses SSH First: SSH gives one shell line to the host.
    /// Each target command gives the target name to that shell as one argument.
    #[test]
    fn adr_0113_ssh_target_name_with_a_space_and_a_metacharacter_is_one_argument() {
        let name = "late show; echo $HOME 'x'";
        let runner = Runner::default();
        let control = PublisherTargetControl::new(&runner);
        let ssh = Transport::ssh("publisher-host").unwrap();

        control
            .attach_event(
                &ssh,
                "mixxx",
                "show-1",
                name,
                "event-one",
                Path::new("/srv/t.token"),
                None,
            )
            .unwrap();
        control
            .detach_target(&ssh, "mixxx", "show-1", name)
            .unwrap();

        let calls = runner.calls.borrow();
        let mut checked = Vec::new();
        for (program, args) in calls.iter() {
            assert_eq!(program, "ssh");
            let Some(index) = args
                .iter()
                .position(|arg| arg == "--name" || arg == "--target")
            else {
                continue;
            };
            let line = args[5..].join(" ");
            let words = remote_shell_words(&line);
            let value = words
                .iter()
                .position(|word| word == &args[index])
                .and_then(|position| words.get(position + 1));
            assert_eq!(
                value.map(String::as_str),
                Some(name),
                "ADR 0113 §Remote Control Uses SSH First: the remote shell split or changed the \
                 target name in `{line}`. Pass the name through operator_text_arg."
            );
            checked.push(args[7].clone());
        }
        assert_eq!(checked, ["add", "studio", "remove"]);
        assert_eq!(calls.len(), 5);
    }

    /// ADR 0113 §Remote Control Uses SSH First: `target add` gives the event
    /// id and the token path to the remote shell as one argument each.
    #[test]
    fn adr_0113_ssh_event_id_and_token_path_are_one_argument_each() {
        let ssh = Transport::ssh("publisher-host").unwrap();
        let event_id = "event one; echo $HOME 'x'";
        let cases = [
            (
                "/srv/show one; $(id)/it's.token",
                "/srv/show one; $(id)/it's.token".to_owned(),
            ),
            (
                "~/tokens/show one; $(id).token",
                "/home/op/tokens/show one; $(id).token".to_owned(),
            ),
            ("~", "/home/op".to_owned()),
            ("~op/t.token", "~op/t.token".to_owned()),
        ];
        for (token_path, expected) in cases {
            let runner = Runner::default();
            PublisherTargetControl::new(&runner)
                .attach_event(
                    &ssh,
                    "mixxx",
                    "show-1",
                    "target",
                    event_id,
                    Path::new(token_path),
                    None,
                )
                .unwrap();
            let calls = runner.calls.borrow();
            let args = &calls[0].1;
            let line = args[5..].join(" ");
            let words = remote_shell_words_with_home(&line, "/home/op");
            let value_after = |flag: &str| {
                words
                    .iter()
                    .position(|word| word == flag)
                    .and_then(|position| words.get(position + 1))
                    .cloned()
            };
            assert_eq!(
                value_after("--event-id").as_deref(),
                Some(event_id),
                "ADR 0113 §Remote Control Uses SSH First: the remote shell split or changed \
                 the event id in `{line}`. Pass the event id through operator_text_arg."
            );
            assert_eq!(
                value_after("--token-file"),
                Some(expected),
                "ADR 0113 §Remote Control Uses SSH First: the remote shell gave a wrong token \
                 path from `{line}`. Pass the path through host_path_arg."
            );
        }
    }

    #[test]
    fn adr_0113_operator_text_value_gives_the_value_of_the_remote_shell() {
        let ssh = Transport::ssh("publisher-host").expect("ssh transport");
        for value in ["late show; echo $HOME 'x'", "it's", "plain", "''"] {
            assert_eq!(operator_text_value(&operator_text_arg(&ssh, value)), value);
        }
        assert_eq!(operator_text_value("--json"), "--json");
    }

    #[test]
    fn t20_05_remote_guid_is_one_quoted_argument() {
        let ssh = Transport::ssh("publisher-host").expect("ssh transport");
        assert_eq!(operator_text_arg(&ssh, "a b; c"), "'a b; c'");
        assert_eq!(operator_text_arg(&ssh, "it's"), "'it'\\''s'");
        assert_eq!(operator_text_arg(&Transport::Local, "a b"), "a b");
    }
}
