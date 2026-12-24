#![warn(clippy::pedantic)]

//! Publisher grant command control for ADR 0127 Decisions 1 to 4
//!
//! The publisher owns grant requests and token files on the selected host.
//! This module passes paths and reads command results without restarting units.

use std::error::Error;
use std::fmt;

use chrono::{DateTime, Utc};
use serde::{de::DeserializeOwned, Deserialize};

use crate::broadcast::control::{CommandOutput, CommandRunner, ProcessCommandRunner};
use crate::broadcast::publisher_targets::{
    command_detail, host_path_arg, operator_text_arg, publisher_config_path_arg,
    PublisherTargetCommandError, PublisherTargetControl,
};
use crate::broadcast::transport::Transport;
use crate::localization::{label, message, Value};

/// A result from a publisher grant command
pub type GrantResult<T> = Result<T, PublisherGrantCommandError>;

/// A grant duration in whole seconds
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GrantDuration(u32);

impl GrantDuration {
    /// Check a duration against the publisher limits
    ///
    /// # Errors
    /// Returns `InvalidInput` outside 60 to 31,622,400 seconds.
    pub fn new(seconds: u32) -> GrantResult<Self> {
        if !(60..=31_622_400).contains(&seconds) {
            return Err(PublisherGrantCommandError::InvalidDuration);
        }
        Ok(Self(seconds))
    }

    /// Give the duration in whole seconds
    #[must_use]
    pub const fn seconds(self) -> u32 {
        self.0
    }
}

impl fmt::Display for GrantDuration {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// The publisher result for an issued grant
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct IssuedGrant {
    pub target: String,
    pub event_id: String,
    pub grant_id: String,
    pub label: String,
    pub issued_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
    pub token_file: String,
}

/// The publisher result for a grant list
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct GrantList {
    pub target: String,
    pub event_id: String,
    pub grants: Vec<GrantRow>,
}

/// A grant row without token text
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct GrantRow {
    pub grant_id: String,
    pub label: String,
    pub issued_at: DateTime<Utc>,
    pub expires_at: Option<DateTime<Utc>>,
}

/// The publisher result for a revoked grant
#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
pub struct RevokedGrant {
    pub target: String,
    pub event_id: String,
    pub grant_id: String,
    pub revoked: bool,
    pub end_block_served: bool,
}

/// Give a grant token path on the publisher host
#[must_use]
pub fn grant_out_path(instance: &str, label: &str, now: DateTime<Utc>) -> String {
    let mut slug = String::new();
    let mut separator = false;
    for character in label.chars() {
        if character.is_ascii_alphanumeric() {
            if separator && !slug.is_empty() && slug.len() < 40 {
                slug.push('-');
            }
            if slug.len() == 40 {
                break;
            }
            slug.push(character.to_ascii_lowercase());
            separator = false;
        } else {
            separator = true;
        }
    }
    let slug = slug.trim_end_matches('-');
    let slug = if slug.is_empty() { "grant" } else { slug };
    format!(
        "~/.config/musicindex-live-publisher/{instance}/grants/{slug}-{}.token",
        now.format("%Y%m%dT%H%M%SZ")
    )
}

/// A typed publisher grant failure
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PublisherGrantCommandError {
    NotReachable,
    CommandsUnavailable,
    CommandIo {
        detail: String,
    },
    InvalidInput {
        detail: String,
    },
    InvalidDuration,
    MissingTarget,
    MissingLabel,
    MissingOutPath,
    MissingGrantId,
    PathReservationFailed,
    PathAlreadyReserved,
    InvalidOutput {
        detail: String,
    },
    Other {
        operation: &'static str,
        code: Option<i32>,
        error: String,
        relay_error: Option<String>,
    },
    TargetNotFound {
        error: String,
        relay_error: Option<String>,
    },
    OutPathRefused {
        error: String,
        relay_error: Option<String>,
    },
    GrantCannotManage {
        error: String,
        relay_error: Option<String>,
    },
    GrantNotFound {
        error: String,
        relay_error: Option<String>,
    },
    EventNotReserved {
        error: String,
        relay_error: Option<String>,
    },
    GrantLimitReached {
        error: String,
        relay_error: Option<String>,
    },
    ResultUnknown {
        operation: &'static str,
        error: String,
        relay_error: Option<String>,
    },
    TokenOrEventNotValid {
        error: String,
        relay_error: Option<String>,
    },
}

impl fmt::Display for PublisherGrantCommandError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::NotReachable => label("settings-grant-error-host-unreachable").into(),
            Self::CommandsUnavailable => label("settings-grant-error-commands-unavailable").into(),
            Self::InvalidDuration => label("settings-grant-error-invalid-duration").into(),
            Self::MissingTarget => label("settings-grant-error-missing-target").into(),
            Self::MissingLabel => label("settings-grant-error-missing-label").into(),
            Self::MissingOutPath => label("settings-grant-error-missing-path").into(),
            Self::MissingGrantId => label("settings-grant-error-missing-id").into(),
            Self::PathReservationFailed => {
                label("settings-grant-error-path-reservation-failed").into()
            }
            Self::PathAlreadyReserved => label("settings-grant-error-path-already-reserved").into(),
            Self::CommandIo { detail } => message(
                "settings-grant-error-command-io",
                &[("detail", detail.as_str().into())],
            ),
            Self::InvalidInput { detail } => message(
                "settings-grant-error-invalid-input",
                &[("detail", detail.as_str().into())],
            ),
            Self::InvalidOutput { detail } => message(
                "settings-grant-error-invalid-output",
                &[("detail", detail.as_str().into())],
            ),
            Self::TargetNotFound { error, relay_error } => match relay_error {
                Some(relay) => message(
                    "settings-grant-error-target-not-found-relay",
                    &relay_values(error, relay),
                ),
                None => message("settings-grant-error-target-not-found", &error_value(error)),
            },
            Self::OutPathRefused { error, relay_error } => match relay_error {
                Some(relay) => message(
                    "settings-grant-error-path-refused-relay",
                    &relay_values(error, relay),
                ),
                None => message("settings-grant-error-path-refused", &error_value(error)),
            },
            Self::GrantCannotManage { error, relay_error } => match relay_error {
                Some(relay) => message(
                    "settings-grant-error-cannot-manage-relay",
                    &relay_values(error, relay),
                ),
                None => message("settings-grant-error-cannot-manage", &error_value(error)),
            },
            Self::GrantNotFound { error, relay_error } => match relay_error {
                Some(relay) => message(
                    "settings-grant-error-grant-not-found-relay",
                    &relay_values(error, relay),
                ),
                None => message("settings-grant-error-grant-not-found", &error_value(error)),
            },
            Self::EventNotReserved { error, relay_error } => match relay_error {
                Some(relay) => message(
                    "settings-grant-error-event-not-reserved-relay",
                    &relay_values(error, relay),
                ),
                None => message(
                    "settings-grant-error-event-not-reserved",
                    &error_value(error),
                ),
            },
            Self::GrantLimitReached { error, relay_error } => match relay_error {
                Some(relay) => message(
                    "settings-grant-error-limit-reached-relay",
                    &relay_values(error, relay),
                ),
                None => message("settings-grant-error-limit-reached", &error_value(error)),
            },
            Self::TokenOrEventNotValid { error, relay_error } => match relay_error {
                Some(relay) => message(
                    "settings-grant-error-token-or-event-invalid-relay",
                    &relay_values(error, relay),
                ),
                None => message(
                    "settings-grant-error-token-or-event-invalid",
                    &error_value(error),
                ),
            },
            Self::Other {
                operation,
                code,
                error,
                relay_error,
            } => other_command_error(operation, *code, error, relay_error.as_deref()),
            Self::ResultUnknown {
                operation,
                error,
                relay_error,
            } => unknown_command_result(operation, error, relay_error.as_deref()),
        };
        formatter.write_str(&text)
    }
}

fn error_value(error: &str) -> [(&'static str, Value<'_>); 1] {
    [("error", error.into())]
}

fn relay_values<'a>(error: &'a str, relay: &'a str) -> [(&'static str, Value<'a>); 2] {
    [("error", error.into()), ("relay", relay.into())]
}

fn operation_selector(operation: &str) -> &'static str {
    match operation {
        "grant list" => "list",
        "grant issue" => "issue",
        "grant revoke" => "revoke",
        _ => "other",
    }
}

fn other_command_error(
    operation: &str,
    code: Option<i32>,
    error: &str,
    relay_error: Option<&str>,
) -> String {
    let mut values = vec![
        ("operation", operation_selector(operation).into()),
        ("command", operation.into()),
        ("error", error.into()),
    ];
    if let Some(code) = code {
        values.push(("code", code.to_string().into()));
    }
    if let Some(relay) = relay_error {
        values.push(("relay", relay.into()));
    }
    match (code, relay_error) {
        (Some(_), Some(_)) => message("settings-grant-error-exit-relay", &values),
        (Some(_), None) => message("settings-grant-error-exit", &values),
        (None, Some(_)) => message("settings-grant-error-no-exit-relay", &values),
        (None, None) => message("settings-grant-error-no-exit", &values),
    }
}

fn unknown_command_result(operation: &str, error: &str, relay_error: Option<&str>) -> String {
    let mut values = vec![
        ("operation", operation_selector(operation).into()),
        ("command", operation.into()),
        ("error", error.into()),
    ];
    match relay_error {
        Some(relay) => {
            values.push(("relay", relay.into()));
            message("settings-grant-error-result-unknown-relay", &values)
        }
        None => message("settings-grant-error-result-unknown", &values),
    }
}

impl Error for PublisherGrantCommandError {}

/// Blocking control for publisher grant commands
#[derive(Clone, Debug)]
pub struct PublisherGrantControl<R> {
    runner: R,
}

impl Default for PublisherGrantControl<ProcessCommandRunner> {
    fn default() -> Self {
        Self::new(ProcessCommandRunner)
    }
}

impl<R: CommandRunner + Clone> PublisherGrantControl<R> {
    /// Make grant control with a command runner
    #[must_use]
    pub const fn new(runner: R) -> Self {
        Self { runner }
    }

    /// Issue a grant with a new token path on the publisher host
    ///
    /// # Errors
    /// Returns a typed failure for invalid input, transport, command, or JSON errors.
    pub fn issue_grant(
        &self,
        transport: &Transport,
        instance: &str,
        target_name: &str,
        label: &str,
        expires: Option<GrantDuration>,
        out_path: &str,
    ) -> GrantResult<IssuedGrant> {
        let mut args = grant_args(transport, instance, target_name, "issue")?;
        let label = required_input(label, PublisherGrantCommandError::MissingLabel)?;
        let out_path = required_input(out_path, PublisherGrantCommandError::MissingOutPath)?;
        args.extend([
            "--label".to_owned(),
            operator_text_arg(transport, label),
            "--out".to_owned(),
            host_path_arg(transport, out_path),
        ]);
        if let Some(expires) = expires {
            args.extend(["--expires".to_owned(), expires.to_string()]);
        }
        self.run(transport, "grant issue", &args)
    }

    /// List the grants of a configured target
    ///
    /// # Errors
    /// Returns a typed failure for invalid input, transport, command, or JSON errors.
    pub fn list_grants(
        &self,
        transport: &Transport,
        instance: &str,
        target_name: &str,
    ) -> GrantResult<GrantList> {
        let args = grant_args(transport, instance, target_name, "list")?;
        self.run(transport, "grant list", &args)
    }

    /// Revoke one grant of a configured target
    ///
    /// # Errors
    /// Returns a typed failure for invalid input, transport, command, or JSON errors.
    pub fn revoke_grant(
        &self,
        transport: &Transport,
        instance: &str,
        target_name: &str,
        grant_id: &str,
    ) -> GrantResult<RevokedGrant> {
        let mut args = grant_args(transport, instance, target_name, "revoke")?;
        let grant_id = required_input(grant_id, PublisherGrantCommandError::MissingGrantId)?;
        args.extend(["--grant".to_owned(), operator_text_arg(transport, grant_id)]);
        self.run(transport, "grant revoke", &args)
    }

    fn run<T: DeserializeOwned>(
        &self,
        transport: &Transport,
        operation: &'static str,
        args: &[String],
    ) -> GrantResult<T> {
        // The target command boundary owns the transport and the reachability
        // result (ADR 0127 Decision 3).
        let output = PublisherTargetControl::new(self.runner.clone())
            .run_publisher_command(transport, operation, args)
            .map_err(|error| match error {
                PublisherTargetCommandError::NotReachable => {
                    PublisherGrantCommandError::NotReachable
                }
                PublisherTargetCommandError::CommandIo { detail } => {
                    PublisherGrantCommandError::CommandIo { detail }
                }
                error => PublisherGrantCommandError::CommandIo {
                    detail: format!("{operation}: {error}"),
                },
            })?;
        if !output.status.success() {
            return Err(classify_failure(operation, &output));
        }
        serde_json::from_str(&output.stdout).map_err(|error| {
            PublisherGrantCommandError::InvalidOutput {
                detail: format!("{operation}: {error}"),
            }
        })
    }
}

fn required_input(value: &str, error: PublisherGrantCommandError) -> GrantResult<&str> {
    let value = value.trim();
    if value.is_empty() {
        return Err(error);
    }
    Ok(value)
}

fn input_error(error: PublisherTargetCommandError) -> PublisherGrantCommandError {
    let detail = match error {
        PublisherTargetCommandError::InvalidInput { detail } => detail,
        error => error.to_string(),
    };
    PublisherGrantCommandError::InvalidInput { detail }
}

fn grant_args(
    transport: &Transport,
    instance: &str,
    target_name: &str,
    command: &str,
) -> GrantResult<Vec<String>> {
    let target_name = required_input(target_name, PublisherGrantCommandError::MissingTarget)?;
    Ok(vec![
        "grant".to_owned(),
        command.to_owned(),
        "--config".to_owned(),
        publisher_config_path_arg(transport, instance).map_err(input_error)?,
        "--target".to_owned(),
        operator_text_arg(transport, target_name),
        "--json".to_owned(),
    ])
}

#[derive(Deserialize)]
struct ErrorOutput {
    error: String,
    relay_error: Option<String>,
}

fn classify_failure(operation: &'static str, output: &CommandOutput) -> PublisherGrantCommandError {
    let message = format!("{}\n{}", output.stdout, output.stderr).to_ascii_lowercase();
    if message.contains("unexpected argument grant") {
        return PublisherGrantCommandError::CommandsUnavailable;
    }
    let ErrorOutput { error, relay_error } = serde_json::from_str(&output.stdout)
        .or_else(|_| serde_json::from_str(&output.stderr))
        .unwrap_or_else(|_| ErrorOutput {
            error: command_detail(output),
            relay_error: None,
        });
    match output.status.code() {
        Some(3) => PublisherGrantCommandError::TargetNotFound { error, relay_error },
        Some(4) => PublisherGrantCommandError::OutPathRefused { error, relay_error },
        Some(5) => PublisherGrantCommandError::GrantCannotManage { error, relay_error },
        Some(6) => PublisherGrantCommandError::GrantNotFound { error, relay_error },
        Some(7) => PublisherGrantCommandError::EventNotReserved { error, relay_error },
        Some(8) => PublisherGrantCommandError::GrantLimitReached { error, relay_error },
        Some(9) => PublisherGrantCommandError::ResultUnknown {
            operation,
            error,
            relay_error,
        },
        Some(10) => PublisherGrantCommandError::TokenOrEventNotValid { error, relay_error },
        code => PublisherGrantCommandError::Other {
            operation,
            code,
            error,
            relay_error,
        },
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use anyhow::{anyhow, Result};
    use chrono::TimeZone;
    use serde_json::json;

    use super::*;

    #[derive(Debug)]
    struct StubRunner {
        output: RefCell<Option<CommandOutput>>,
        calls: RefCell<Vec<(String, Vec<String>)>>,
    }

    impl StubRunner {
        fn new(output: CommandOutput) -> Self {
            Self {
                output: RefCell::new(Some(output)),
                calls: RefCell::new(Vec::new()),
            }
        }
    }

    impl CommandRunner for &StubRunner {
        fn run(&self, program: &str, args: &[String]) -> Result<CommandOutput> {
            self.calls
                .borrow_mut()
                .push((program.to_owned(), args.to_vec()));
            self.output
                .borrow_mut()
                .take()
                .ok_or_else(|| anyhow!("stub command output missing"))
        }
    }

    fn success_json(command: &str, expires: Option<&str>) -> String {
        let mut value = json!({"target": "station", "event_id": "event-one"});
        let row = json!({
            "grant_id": "grant-one", "label": "DJ Sam's set",
            "issued_at": "2026-12-14T18:00:00Z", "expires_at": expires,
        });
        match command {
            "issue" => {
                value
                    .as_object_mut()
                    .unwrap()
                    .extend(row.as_object().unwrap().clone());
                value["token_file"] =
                    json!("~/.config/musicindex-live-publisher/station/grants/sam.token");
            }
            "list" => value["grants"] = json!([row]),
            "revoke" => {
                value["grant_id"] = json!("grant-one");
                value["revoked"] = json!(true);
                value["end_block_served"] = json!(false);
            }
            _ => panic!("unknown test command"),
        }
        value.to_string()
    }

    #[test]
    fn adr_0127_commands_have_exact_local_and_ssh_arguments() -> Result<()> {
        for transport in [Transport::Local, Transport::ssh("radio-host")?] {
            for command in ["issue", "list", "revoke"] {
                for expires in [None, Some(GrantDuration::new(14_400)?)] {
                    let runner =
                        StubRunner::new(CommandOutput::success(success_json(command, None)));
                    let control = PublisherGrantControl::new(&runner);
                    match command {
                        "issue" => {
                            control.issue_grant(
                                &transport,
                                "station",
                                "DJ Sam's set",
                                "DJ Sam's set",
                                expires,
                                "~/DJ Sam's set.token",
                            )?;
                        }
                        "list" => {
                            control.list_grants(&transport, "station", "DJ Sam's set")?;
                        }
                        "revoke" => {
                            control.revoke_grant(
                                &transport,
                                "station",
                                "DJ Sam's set",
                                "DJ Sam's set",
                            )?;
                        }
                        _ => unreachable!(),
                    }
                    let remote = matches!(transport, Transport::Ssh { .. });
                    let text = if remote {
                        "'DJ Sam'\\''s set'"
                    } else {
                        "DJ Sam's set"
                    };
                    let path = if remote {
                        "~/'DJ Sam'\\''s set.token'"
                    } else {
                        "~/DJ Sam's set.token"
                    };
                    let config = if remote {
                        "~/.config/musicindex-live-publisher/station/config.toml".to_owned()
                    } else {
                        directories::BaseDirs::new()
                            .unwrap()
                            .home_dir()
                            .join(".config/musicindex-live-publisher/station/config.toml")
                            .to_str()
                            .unwrap()
                            .to_owned()
                    };
                    let mut expected: Vec<String> = [
                        "grant", command, "--config", &config, "--target", text, "--json",
                    ]
                    .into_iter()
                    .map(str::to_owned)
                    .collect();
                    if command == "issue" {
                        expected.extend(["--label", text, "--out", path].map(str::to_owned));
                        if let Some(expires) = expires {
                            expected.extend(["--expires".to_owned(), expires.to_string()]);
                        }
                    } else if command == "revoke" {
                        expected.extend(["--grant", text].map(str::to_owned));
                    }
                    let program = if remote {
                        let mut prefix = [
                            "-o",
                            "BatchMode=yes",
                            "-o",
                            "ConnectTimeout=5",
                            "radio-host",
                            "musicindex-live-publisher",
                        ]
                        .map(str::to_owned)
                        .to_vec();
                        prefix.extend(expected);
                        expected = prefix;
                        "ssh"
                    } else {
                        "musicindex-live-publisher"
                    };
                    assert_eq!(*runner.calls.borrow(), vec![(program.to_owned(), expected)]);
                }
            }
        }
        Ok(())
    }

    #[test]
    fn adr_0127_success_outputs_parse_times_and_paths() -> Result<()> {
        for expires in [None, Some("2026-12-15T18:00:00Z")] {
            let issued: IssuedGrant = serde_json::from_str(&success_json("issue", expires))?;
            let list: GrantList = serde_json::from_str(&success_json("list", expires))?;
            assert_eq!(issued.target, "station");
            assert_eq!(issued.event_id, "event-one");
            assert_eq!(issued.grant_id, "grant-one");
            assert_eq!(issued.label, "DJ Sam's set");
            assert_eq!(
                issued.issued_at,
                Utc.with_ymd_and_hms(2026, 12, 14, 18, 0, 0).unwrap()
            );
            assert_eq!(
                issued.expires_at,
                expires.map(|time| time.parse::<DateTime<Utc>>().unwrap())
            );
            assert!(issued.token_file.ends_with("/grants/sam.token"));
            assert_eq!(list.target, issued.target);
            assert_eq!(list.event_id, issued.event_id);
            assert_eq!(
                list.grants,
                vec![GrantRow {
                    grant_id: issued.grant_id,
                    label: issued.label,
                    issued_at: issued.issued_at,
                    expires_at: issued.expires_at,
                }]
            );
        }
        let revoked: RevokedGrant = serde_json::from_str(&success_json("revoke", None))?;
        assert_eq!(
            revoked,
            RevokedGrant {
                target: "station".to_owned(),
                event_id: "event-one".to_owned(),
                grant_id: "grant-one".to_owned(),
                revoked: true,
                end_block_served: false,
            }
        );
        Ok(())
    }

    #[test]
    fn adr_0127_exit_1_gives_other() {
        let runner = StubRunner::new(CommandOutput::failure(
            Some(1),
            r#"{"error":"publisher failure","relay_error":"relay_code"}"#,
            "",
        ));
        let error = PublisherGrantControl::new(&runner)
            .list_grants(&Transport::Local, "station", "station")
            .unwrap_err();
        assert_eq!(
            error,
            PublisherGrantCommandError::Other {
                operation: "grant list",
                code: Some(1),
                error: "publisher failure".to_owned(),
                relay_error: Some("relay_code".to_owned()),
            }
        );
        assert!(error.to_string().contains("relay_code"));
    }

    #[test]
    fn adr_0127_exit_3_gives_targetnotfound() {
        let runner = StubRunner::new(CommandOutput::failure(
            Some(3),
            r#"{"error":"publisher failure","relay_error":"relay_code"}"#,
            "",
        ));
        let error = PublisherGrantControl::new(&runner)
            .list_grants(&Transport::Local, "station", "station")
            .unwrap_err();
        assert_eq!(
            error,
            PublisherGrantCommandError::TargetNotFound {
                error: "publisher failure".to_owned(),
                relay_error: Some("relay_code".to_owned()),
            }
        );
        assert!(error.to_string().contains("relay_code"));
    }

    #[test]
    fn adr_0127_exit_4_gives_outpathrefused() {
        let runner = StubRunner::new(CommandOutput::failure(
            Some(4),
            r#"{"error":"publisher failure","relay_error":"relay_code"}"#,
            "",
        ));
        let error = PublisherGrantControl::new(&runner)
            .list_grants(&Transport::Local, "station", "station")
            .unwrap_err();
        assert_eq!(
            error,
            PublisherGrantCommandError::OutPathRefused {
                error: "publisher failure".to_owned(),
                relay_error: Some("relay_code".to_owned()),
            }
        );
        assert!(error.to_string().contains("relay_code"));
    }

    #[test]
    fn adr_0127_exit_5_gives_grantcannotmanage() {
        let runner = StubRunner::new(CommandOutput::failure(
            Some(5),
            r#"{"error":"publisher failure","relay_error":"relay_code"}"#,
            "",
        ));
        let error = PublisherGrantControl::new(&runner)
            .list_grants(&Transport::Local, "station", "station")
            .unwrap_err();
        assert_eq!(
            error,
            PublisherGrantCommandError::GrantCannotManage {
                error: "publisher failure".to_owned(),
                relay_error: Some("relay_code".to_owned()),
            }
        );
        assert!(error.to_string().contains("relay_code"));
    }

    #[test]
    fn adr_0127_exit_6_gives_grantnotfound() {
        let runner = StubRunner::new(CommandOutput::failure(
            Some(6),
            r#"{"error":"publisher failure","relay_error":"relay_code"}"#,
            "",
        ));
        let error = PublisherGrantControl::new(&runner)
            .list_grants(&Transport::Local, "station", "station")
            .unwrap_err();
        assert_eq!(
            error,
            PublisherGrantCommandError::GrantNotFound {
                error: "publisher failure".to_owned(),
                relay_error: Some("relay_code".to_owned()),
            }
        );
        assert!(error.to_string().contains("relay_code"));
    }

    #[test]
    fn adr_0127_exit_7_gives_eventnotreserved() {
        let runner = StubRunner::new(CommandOutput::failure(
            Some(7),
            r#"{"error":"publisher failure","relay_error":"relay_code"}"#,
            "",
        ));
        let error = PublisherGrantControl::new(&runner)
            .list_grants(&Transport::Local, "station", "station")
            .unwrap_err();
        assert_eq!(
            error,
            PublisherGrantCommandError::EventNotReserved {
                error: "publisher failure".to_owned(),
                relay_error: Some("relay_code".to_owned()),
            }
        );
        assert!(error.to_string().contains("relay_code"));
    }

    #[test]
    fn adr_0127_exit_8_gives_grantlimitreached() {
        let runner = StubRunner::new(CommandOutput::failure(
            Some(8),
            r#"{"error":"publisher failure","relay_error":"relay_code"}"#,
            "",
        ));
        let error = PublisherGrantControl::new(&runner)
            .list_grants(&Transport::Local, "station", "station")
            .unwrap_err();
        assert_eq!(
            error,
            PublisherGrantCommandError::GrantLimitReached {
                error: "publisher failure".to_owned(),
                relay_error: Some("relay_code".to_owned()),
            }
        );
        assert!(error.to_string().contains("relay_code"));
    }

    #[test]
    fn adr_0127_exit_9_gives_resultunknown() {
        let runner = StubRunner::new(CommandOutput::failure(
            Some(9),
            r#"{"error":"publisher failure","relay_error":"relay_code"}"#,
            "",
        ));
        let error = PublisherGrantControl::new(&runner)
            .list_grants(&Transport::Local, "station", "station")
            .unwrap_err();
        assert_eq!(
            error,
            PublisherGrantCommandError::ResultUnknown {
                operation: "grant list",
                error: "publisher failure".to_owned(),
                relay_error: Some("relay_code".to_owned()),
            }
        );
        assert!(error.to_string().contains("relay_code"));
    }

    #[test]
    fn adr_0127_exit_10_gives_tokenoreventnotvalid() {
        let runner = StubRunner::new(CommandOutput::failure(
            Some(10),
            r#"{"error":"publisher failure","relay_error":"relay_code"}"#,
            "",
        ));
        let error = PublisherGrantControl::new(&runner)
            .list_grants(&Transport::Local, "station", "station")
            .unwrap_err();
        assert_eq!(
            error,
            PublisherGrantCommandError::TokenOrEventNotValid {
                error: "publisher failure".to_owned(),
                relay_error: Some("relay_code".to_owned()),
            }
        );
        assert!(error.to_string().contains("relay_code"));
    }

    #[test]
    fn adr_0127_error_streams_and_unknown_exit_codes_keep_details() {
        for code in [Some(1), Some(2), Some(11), None] {
            for (stdout, stderr, error, relay_error) in [
                (
                    r#"{"error":"stdout","relay_error":"first"}"#,
                    r#"{"error":"stderr"}"#,
                    "stdout",
                    Some("first"),
                ),
                (
                    "bad JSON",
                    r#"{"error":"stderr","relay_error":"second"}"#,
                    "stderr",
                    Some("second"),
                ),
                ("stdout", " stderr ", "stderr", None),
                (" stdout ", "", "stdout", None),
            ] {
                let output = CommandOutput::failure(code, stdout, stderr);
                assert_eq!(
                    classify_failure("grant revoke", &output),
                    PublisherGrantCommandError::Other {
                        operation: "grant revoke",
                        code,
                        error: error.to_owned(),
                        relay_error: relay_error.map(str::to_owned),
                    }
                );
            }
        }
    }

    #[test]
    fn adr_0127_old_publisher_has_no_grant_commands() {
        for (stdout, stderr) in [
            ("unexpected argument grant", ""),
            ("", "Unexpected argument grant"),
        ] {
            let runner = StubRunner::new(CommandOutput::failure(Some(1), stdout, stderr));
            assert_eq!(
                PublisherGrantControl::new(&runner).list_grants(
                    &Transport::Local,
                    "station",
                    "station"
                ),
                Err(PublisherGrantCommandError::CommandsUnavailable)
            );
        }
        assert!(matches!(
            classify_failure(
                "grant list",
                &CommandOutput::failure(Some(1), "", "unknown grant subcommand")
            ),
            PublisherGrantCommandError::Other { .. }
        ));
    }

    #[test]
    fn adr_0162_grant_error_messages_cover_each_fixed_form() {
        use PublisherGrantCommandError as Failure;

        for (error, expected) in [
            (Failure::NotReachable, "The publisher host is not reachable."),
            (Failure::CommandsUnavailable, "The publisher grant commands are unavailable."),
            (Failure::InvalidDuration, "The grant input is not valid: The grant duration must be 60 to 31,622,400 seconds."),
            (Failure::MissingTarget, "The grant input is not valid: target name cannot be empty"),
            (Failure::MissingLabel, "The grant input is not valid: grant label cannot be empty"),
            (Failure::MissingOutPath, "The grant input is not valid: grant output path cannot be empty"),
            (Failure::MissingGrantId, "The grant input is not valid: grant identifier cannot be empty"),
            (Failure::PathReservationFailed, "The grant input is not valid: HitIt could not reserve a new grant path."),
            (Failure::PathAlreadyReserved, "The grant input is not valid: HitIt already used this grant path. Wait one second before a new issue."),
            (Failure::CommandIo { detail: "detail".into() }, "The publisher command could not run: detail"),
            (Failure::InvalidInput { detail: "detail".into() }, "The grant input is not valid: detail"),
            (Failure::InvalidOutput { detail: "detail".into() }, "The publisher output is not valid: detail"),
        ] {
            assert_eq!(error.to_string(), expected);
        }
    }

    #[test]
    fn adr_0162_grant_error_messages_cover_optional_relay_codes() {
        for (code, expected) in [
            (3, "The target is absent from the publisher configuration: publisher failure"),
            (4, "The output path exists or its folder is not private, so the relay received no request: publisher failure"),
            (5, "The target uses a grant, but only the primary token can manage grants: publisher failure"),
            (6, "The grant is absent or ended, so read the grant list again: publisher failure"),
            (7, "Only a reserved event can have grants: publisher failure"),
            (8, "The event has the maximum number of grants: publisher failure"),
            (10, "The target token or event is not valid: publisher failure"),
        ] {
            for (json, suffix) in [
                (r#"{"error":"publisher failure"}"#, ""),
                (r#"{"error":"publisher failure","relay_error":"relay_code"}"#, " (relay code relay_code)"),
            ] {
                let output = CommandOutput::failure(Some(code), json, "");
                assert_eq!(
                    classify_failure("grant list", &output).to_string(),
                    format!("{expected}{suffix}"),
                );
            }
        }
    }

    #[test]
    fn adr_0162_grant_error_messages_cover_operation_and_exit_forms() {
        for operation in [
            "grant list",
            "grant issue",
            "grant revoke",
            "other operation",
        ] {
            for (json, suffix) in [
                (r#"{"error":"publisher failure"}"#, ""),
                (
                    r#"{"error":"publisher failure","relay_error":"relay_code"}"#,
                    " (relay code relay_code)",
                ),
            ] {
                let revoke_warning = if operation == "grant revoke" {
                    " The grant can still be valid."
                } else {
                    ""
                };
                for (code, expected) in [
                    (Some(1), format!("The publisher {operation} command failed with exit code 1: publisher failure{suffix}")),
                    (None, format!("The publisher {operation} command stopped with no exit code: publisher failure{suffix}")),
                    (Some(9), format!("The result of the publisher {operation} command is not known, so read the grant list again: publisher failure{revoke_warning}{suffix}")),
                ] {
                    let output = CommandOutput::failure(code, json, "");
                    assert_eq!(classify_failure(operation, &output).to_string(), expected);
                }
            }
        }
    }

    #[test]
    fn adr_0127_duration_limits_are_inclusive() {
        for seconds in [0, 59, 31_622_401, u32::MAX] {
            assert!(GrantDuration::new(seconds).is_err());
        }
        for seconds in [60, 31_622_400] {
            let duration = GrantDuration::new(seconds).unwrap();
            assert_eq!(duration.seconds(), seconds);
            assert_eq!(duration.to_string(), seconds.to_string());
        }
    }

    #[test]
    fn adr_0127_output_paths_use_bounded_ascii_slugs_and_utc() {
        let now = Utc.with_ymd_and_hms(2026, 12, 14, 18, 0, 0).unwrap();
        for (label, slug) in [
            ("DJ Sam, Friday".to_owned(), "dj-sam-friday".to_owned()),
            (" !☀ -- ".to_owned(), "grant".to_owned()),
            ("A".repeat(100), "a".repeat(40)),
            (format!("{} B", "a".repeat(39)), "a".repeat(39)),
            ("--ÉDJ---SAM  ".to_owned(), "dj-sam".to_owned()),
        ] {
            assert_eq!(grant_out_path("station", &label, now),
                format!("~/.config/musicindex-live-publisher/station/grants/{slug}-20261214T180000Z.token"));
        }
    }

    #[test]
    fn adr_0127_transport_and_invalid_output_have_typed_errors() -> Result<()> {
        let runner = StubRunner::new(CommandOutput::failure(
            Some(255),
            "",
            "ssh: connection refused",
        ));
        assert_eq!(
            PublisherGrantControl::new(&runner).list_grants(
                &Transport::ssh("radio-host")?,
                "station",
                "station"
            ),
            Err(PublisherGrantCommandError::NotReachable)
        );
        let runner = StubRunner::new(CommandOutput::success("not JSON"));
        let control = PublisherGrantControl::new(&runner);
        assert!(matches!(
            control.list_grants(&Transport::Local, "station", "station"),
            Err(PublisherGrantCommandError::InvalidOutput { .. })
        ));
        assert!(matches!(
            control.list_grants(&Transport::Local, "station", "station"),
            Err(PublisherGrantCommandError::CommandIo { .. })
        ));
        Ok(())
    }

    #[test]
    fn adr_0127_empty_inputs_run_no_command() {
        use PublisherGrantCommandError as Failure;

        let runner = StubRunner::new(CommandOutput::success(""));
        let control = PublisherGrantControl::new(&runner);
        let local = Transport::Local;
        let results = [
            control.list_grants(&local, " ", "station").map(|_| ()),
            control.list_grants(&local, "station", " ").map(|_| ()),
            control
                .issue_grant(&local, "station", "station", " ", None, "~/out.token")
                .map(|_| ()),
            control
                .issue_grant(&local, "station", "station", "DJ", None, " ")
                .map(|_| ()),
            control
                .revoke_grant(&local, "station", "station", " ")
                .map(|_| ()),
        ];
        for (result, error) in results.into_iter().zip([
            Failure::InvalidInput {
                detail: "publisher instance name cannot be empty".into(),
            },
            Failure::MissingTarget,
            Failure::MissingLabel,
            Failure::MissingOutPath,
            Failure::MissingGrantId,
        ]) {
            assert_eq!(result, Err(error));
        }
        assert!(runner.calls.borrow().is_empty());
    }
}
