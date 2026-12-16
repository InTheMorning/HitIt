#![warn(clippy::pedantic)]

//! Publisher show value commands for ADR 0128 Decisions 4 and 6
//!
//! The publisher owns the show payments file on the selected host.
//! This module runs commands through the target boundary without restarting units.

use std::error::Error;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::api::PaymentRoute;
use crate::broadcast::control::{CommandOutput, CommandRunner, ProcessCommandRunner};
use crate::broadcast::publisher_targets::{
    command_detail, operator_text_arg, publisher_config_path_arg, PublisherTargetCommandError,
    PublisherTargetControl,
};
use crate::broadcast::transport::Transport;

/// A result from a publisher show value command
pub type ShowValueResult<T> = Result<T, PublisherShowValueCommandError>;

/// One payment route with the seven keys of drop file version 3
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ShowValueRoute {
    pub recipient_name: Option<String>,
    pub route_type: Option<String>,
    pub address: Option<String>,
    pub split: Option<f64>,
    pub fee: Option<bool>,
    pub custom_key: Option<String>,
    pub custom_value: Option<String>,
}

impl From<&PaymentRoute> for ShowValueRoute {
    fn from(route: &PaymentRoute) -> Self {
        Self {
            recipient_name: route.recipient_name.clone(),
            route_type: route.route_type.clone(),
            address: route.address.clone(),
            split: route.split,
            fee: route.fee,
            custom_key: route.custom_key.clone(),
            custom_value: route.custom_value.clone(),
        }
    }
}

/// The song part as a whole number from 0 to 100
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RemotePercentage(u32);

impl RemotePercentage {
    /// Check the song part against the publisher limits
    ///
    /// # Errors
    /// Returns `InvalidInput` when the value exceeds 100.
    pub fn new(value: u32) -> ShowValueResult<Self> {
        if value > 100 {
            return Err(PublisherShowValueCommandError::InvalidInput {
                detail: "Use a whole number from 0 to 100.".to_owned(),
            });
        }
        Ok(Self(value))
    }

    /// Give the song part as a whole number
    #[must_use]
    pub const fn value(self) -> u32 {
        self.0
    }
}

impl fmt::Display for RemotePercentage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

/// A typed publisher show value failure
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PublisherShowValueCommandError {
    NotReachable,
    CommandsUnavailable,
    CommandIo { detail: String },
    InvalidInput { detail: String },
    Other { code: Option<i32>, error: String },
    InputRefused { error: String },
    ConfigNotFound { error: String },
    WriteFailed { error: String },
}

impl PublisherShowValueCommandError {
    /// Give the operator report with the publisher instance name
    #[must_use]
    pub fn for_instance<'a>(&'a self, instance: &'a str) -> impl fmt::Display + 'a {
        InstanceError {
            error: self,
            instance,
        }
    }

    fn fmt_for_instance(&self, formatter: &mut fmt::Formatter<'_>, instance: &str) -> fmt::Result {
        match self {
            Self::NotReachable => write!(
                formatter,
                "The publisher host of {instance} cannot be reached."
            ),
            Self::CommandsUnavailable => write!(
                formatter,
                "The publisher of {instance} cannot pay show recipients. Update the publisher."
            ),
            Self::CommandIo { detail } => write!(
                formatter,
                "The publisher command for {instance} could not run: {detail}"
            ),
            Self::InvalidInput { detail } => write!(
                formatter,
                "The show payments for {instance} are not valid: {detail}"
            ),
            Self::Other { error, .. } => write!(
                formatter,
                "The publisher of {instance} could not change the show payments: {error}"
            ),
            Self::InputRefused { error } => write!(
                formatter,
                "The publisher of {instance} refused the show payments: {error}"
            ),
            Self::ConfigNotFound { .. } => write!(
                formatter,
                "{instance} has no publisher configuration. Make the show instance again."
            ),
            Self::WriteFailed { error } => write!(
                formatter,
                "The publisher of {instance} could not write the show payments file: {error}"
            ),
        }
    }
}

struct InstanceError<'a> {
    error: &'a PublisherShowValueCommandError,
    instance: &'a str,
}

impl fmt::Display for InstanceError<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.error.fmt_for_instance(formatter, self.instance)
    }
}

impl fmt::Display for PublisherShowValueCommandError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.fmt_for_instance(formatter, "this instance")
    }
}

impl Error for PublisherShowValueCommandError {}

/// Blocking control for publisher show value commands
#[derive(Clone, Debug)]
pub struct PublisherShowValueControl<R> {
    runner: R,
}

impl Default for PublisherShowValueControl<ProcessCommandRunner> {
    fn default() -> Self {
        Self::new(ProcessCommandRunner)
    }
}

impl<R: CommandRunner + Clone> PublisherShowValueControl<R> {
    /// Make show value control with a command runner
    #[must_use]
    pub const fn new(runner: R) -> Self {
        Self { runner }
    }

    /// Set the song part and show recipients on the publisher host
    ///
    /// # Errors
    /// Returns a typed failure for invalid input, transport errors, or publisher refusal.
    pub fn set_show_value(
        &self,
        transport: &Transport,
        instance: &str,
        remote_percentage: RemotePercentage,
        routes: &[ShowValueRoute],
    ) -> ShowValueResult<()> {
        let mut args = show_value_args(transport, instance, "set")?;
        let routes_json = serde_json::to_string(routes).map_err(|error| {
            PublisherShowValueCommandError::InvalidInput {
                detail: error.to_string(),
            }
        })?;
        args.extend([
            "--remote-percentage".to_owned(),
            remote_percentage.to_string(),
            "--routes-json".to_owned(),
            operator_text_arg(transport, &routes_json),
        ]);
        self.run(transport, "show-value set", &args)
    }

    /// Clear the show payments on the publisher host
    ///
    /// # Errors
    /// Returns a typed failure for invalid input, transport errors, or publisher refusal.
    pub fn clear_show_value(&self, transport: &Transport, instance: &str) -> ShowValueResult<()> {
        self.run(
            transport,
            "show-value clear",
            &show_value_args(transport, instance, "clear")?,
        )
    }

    fn run(
        &self,
        transport: &Transport,
        operation: &'static str,
        args: &[String],
    ) -> ShowValueResult<()> {
        let output = PublisherTargetControl::new(self.runner.clone())
            .run_publisher_command(transport, operation, args)
            .map_err(|error| match error {
                PublisherTargetCommandError::NotReachable => {
                    PublisherShowValueCommandError::NotReachable
                }
                PublisherTargetCommandError::CommandIo { detail } => {
                    PublisherShowValueCommandError::CommandIo { detail }
                }
                error => PublisherShowValueCommandError::CommandIo {
                    detail: format!("{operation}: {error}"),
                },
            })?;
        if output.status.success() {
            Ok(())
        } else {
            Err(classify_failure(&output))
        }
    }
}

fn show_value_args(
    transport: &Transport,
    instance: &str,
    command: &str,
) -> ShowValueResult<Vec<String>> {
    let config = publisher_config_path_arg(transport, instance).map_err(|error| {
        let detail = match error {
            PublisherTargetCommandError::InvalidInput { detail } => detail,
            error => error.to_string(),
        };
        PublisherShowValueCommandError::InvalidInput { detail }
    })?;
    Ok(vec![
        "show-value".to_owned(),
        command.to_owned(),
        "--config".to_owned(),
        config,
        "--json".to_owned(),
    ])
}

#[derive(Deserialize)]
struct ErrorOutput {
    error: String,
}

fn classify_failure(output: &CommandOutput) -> PublisherShowValueCommandError {
    let message = format!("{}\n{}", output.stdout, output.stderr).to_ascii_lowercase();
    if output.status.code() == Some(1) && message.contains("unexpected argument show-value") {
        return PublisherShowValueCommandError::CommandsUnavailable;
    }
    let error = serde_json::from_str::<ErrorOutput>(&output.stdout)
        .or_else(|_| serde_json::from_str(&output.stderr))
        .map_or_else(|_| command_detail(output), |output| output.error);
    match output.status.code() {
        Some(11) => PublisherShowValueCommandError::InputRefused { error },
        Some(12) => PublisherShowValueCommandError::ConfigNotFound { error },
        Some(13) => PublisherShowValueCommandError::WriteFailed { error },
        code => PublisherShowValueCommandError::Other { code, error },
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use anyhow::{Context, Result};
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
                .context("Stub command output is missing.")
        }
    }

    fn routes() -> Vec<ShowValueRoute> {
        [
            PaymentRoute {
                recipient_name: Some("DJ O'Brien".to_owned()),
                route_type: Some("node".to_owned()),
                address: Some("node-address".to_owned()),
                split: Some(80.5),
                fee: Some(false),
                custom_key: Some("7629169".to_owned()),
                custom_value: Some("recipient".to_owned()),
            },
            PaymentRoute {
                recipient_name: Some("Station".to_owned()),
                route_type: Some("lnaddress".to_owned()),
                address: Some("station@example.org".to_owned()),
                split: Some(19.5),
                fee: Some(true),
                ..PaymentRoute::default()
            },
        ]
        .iter()
        .map(ShowValueRoute::from)
        .collect()
    }

    #[test]
    fn adr_0128_routes_keep_all_seven_keys_and_payment_types() -> Result<()> {
        assert_eq!(
            serde_json::to_value(routes())?,
            json!([
                {"recipient_name":"DJ O'Brien", "route_type":"node", "address":"node-address", "split":80.5, "fee":false, "custom_key":"7629169", "custom_value":"recipient"},
                {"recipient_name":"Station", "route_type":"lnaddress", "address":"station@example.org", "split":19.5, "fee":true, "custom_key":null, "custom_value":null}
            ])
        );
        Ok(())
    }

    #[test]
    fn adr_0128_commands_keep_local_and_ssh_arguments_without_restart() -> Result<()> {
        for transport in [Transport::Local, Transport::ssh("radio-host")?] {
            for command in ["set", "clear"] {
                let runner = StubRunner::new(CommandOutput::success("{}"));
                let control = PublisherShowValueControl::new(&runner);
                if command == "set" {
                    control.set_show_value(
                        &transport,
                        "show",
                        RemotePercentage::new(90)?,
                        &routes(),
                    )?;
                } else {
                    control.clear_show_value(&transport, "show")?;
                }
                let mut expected = vec![
                    "show-value".to_owned(),
                    command.to_owned(),
                    "--config".to_owned(),
                ];
                let remote = matches!(transport, Transport::Ssh { .. });
                expected.push(if remote {
                    "~/.config/musicindex-live-publisher/show/config.toml".to_owned()
                } else {
                    directories::BaseDirs::new()
                        .context("Home directory is missing.")?
                        .home_dir()
                        .join(".config/musicindex-live-publisher/show/config.toml")
                        .to_string_lossy()
                        .into_owned()
                });
                expected.push("--json".to_owned());
                if command == "set" {
                    let json = serde_json::to_string(&routes())?;
                    expected.extend([
                        "--remote-percentage".to_owned(),
                        "90".to_owned(),
                        "--routes-json".to_owned(),
                        if remote {
                            format!("'{}'", json.replace('\'', "'\\''"))
                        } else {
                            json
                        },
                    ]);
                }
                let program = if remote {
                    let mut prefix: Vec<String> = [
                        "-o",
                        "BatchMode=yes",
                        "-o",
                        "ConnectTimeout=5",
                        "radio-host",
                        "musicindex-live-publisher",
                    ]
                    .into_iter()
                    .map(str::to_owned)
                    .collect();
                    prefix.extend(expected);
                    expected = prefix;
                    "ssh"
                } else {
                    "musicindex-live-publisher"
                };
                assert_eq!(*runner.calls.borrow(), vec![(program.to_owned(), expected)]);
            }
        }
        Ok(())
    }

    fn failure(code: Option<i32>, stdout: &str, stderr: &str) -> PublisherShowValueCommandError {
        let runner = StubRunner::new(CommandOutput::failure(code, stdout, stderr));
        PublisherShowValueControl::new(&runner)
            .clear_show_value(&Transport::Local, "show")
            .unwrap_err()
    }

    #[test]
    fn adr_0128_exit_1_is_other() {
        assert_eq!(
            failure(Some(1), r#"{"error":"bad flag"}"#, ""),
            PublisherShowValueCommandError::Other {
                code: Some(1),
                error: "bad flag".to_owned()
            }
        );
    }

    #[test]
    fn adr_0128_exit_11_is_input_refused() {
        assert_eq!(
            failure(Some(11), r#"{"error":"too large"}"#, ""),
            PublisherShowValueCommandError::InputRefused {
                error: "too large".to_owned()
            }
        );
    }

    #[test]
    fn adr_0128_exit_12_is_config_not_found() {
        assert_eq!(
            failure(Some(12), "", r#"{"error":"missing config"}"#),
            PublisherShowValueCommandError::ConfigNotFound {
                error: "missing config".to_owned()
            }
        );
    }

    #[test]
    fn adr_0128_exit_13_is_write_failed() {
        assert_eq!(
            failure(Some(13), r#"{"error":"permission denied"}"#, ""),
            PublisherShowValueCommandError::WriteFailed {
                error: "permission denied".to_owned()
            }
        );
    }

    #[test]
    fn adr_0128_old_publisher_requires_exit_1_and_command_message() {
        assert_eq!(
            failure(Some(1), "", "unexpected argument show-value"),
            PublisherShowValueCommandError::CommandsUnavailable
        );
        assert!(matches!(
            failure(Some(11), "", "unexpected argument show-value"),
            PublisherShowValueCommandError::InputRefused { .. }
        ));
        assert!(matches!(
            failure(Some(1), "", "unknown show-value subcommand"),
            PublisherShowValueCommandError::Other { .. }
        ));
    }

    #[test]
    fn adr_0128_error_text_uses_json_then_command_detail() {
        assert_eq!(
            failure(Some(20), r#"{"error":"stdout"}"#, r#"{"error":"stderr"}"#),
            PublisherShowValueCommandError::Other {
                code: Some(20),
                error: "stdout".to_owned()
            }
        );
        assert_eq!(
            failure(None, "", " terminated "),
            PublisherShowValueCommandError::Other {
                code: None,
                error: "terminated".to_owned()
            }
        );
        assert_eq!(
            failure(Some(1), " plain output ", ""),
            PublisherShowValueCommandError::Other {
                code: Some(1),
                error: "plain output".to_owned()
            }
        );
    }

    #[test]
    fn adr_0128_remote_percentage_accepts_only_0_to_100() -> Result<()> {
        for value in [0, 100] {
            assert_eq!(RemotePercentage::new(value)?.value(), value);
        }
        for value in [101, u32::MAX] {
            assert!(matches!(
                RemotePercentage::new(value),
                Err(PublisherShowValueCommandError::InvalidInput { .. })
            ));
        }
        Ok(())
    }

    #[test]
    fn adr_0128_transport_and_input_failures_stay_typed() -> Result<()> {
        let runner = StubRunner::new(CommandOutput::failure(
            Some(255),
            "",
            "ssh: connection refused",
        ));
        let control = PublisherShowValueControl::new(&runner);
        assert_eq!(
            control.clear_show_value(&Transport::ssh("radio-host")?, "show"),
            Err(PublisherShowValueCommandError::NotReachable)
        );
        assert!(matches!(
            control.clear_show_value(&Transport::Local, "show"),
            Err(PublisherShowValueCommandError::CommandIo { .. })
        ));
        let runner = StubRunner::new(CommandOutput::success(""));
        let control = PublisherShowValueControl::new(&runner);
        assert!(matches!(
            control.clear_show_value(&Transport::Local, " "),
            Err(PublisherShowValueCommandError::InvalidInput { .. })
        ));
        assert!(matches!(
            control.set_show_value(&Transport::Local, " ", RemotePercentage::new(90)?, &[]),
            Err(PublisherShowValueCommandError::InvalidInput { .. })
        ));
        assert!(runner.calls.borrow().is_empty());
        Ok(())
    }

    #[test]
    fn adr_0128_operator_words_name_the_instance() {
        assert_eq!(
            PublisherShowValueCommandError::CommandsUnavailable
                .for_instance("show-1")
                .to_string(),
            "The publisher of show-1 cannot pay show recipients. Update the publisher."
        );
        assert_eq!(
            PublisherShowValueCommandError::ConfigNotFound {
                error: "missing".to_owned()
            }
            .for_instance("show-1")
            .to_string(),
            "show-1 has no publisher configuration. Make the show instance again."
        );
    }
}
