//! Studio requests and private key access (ADR 0123 Decisions 1, 3, 11 and 12).

#![warn(clippy::pedantic)]

use std::fmt;
use std::fs;
use std::path::PathBuf;

use studio_app_client::{Client, FileSigner};

use crate::config::{self, StudioConfig};
use crate::localization::label;

/// The data types of the client crate. This app makes no copy of them (ADR 0123 Decision 12).
pub use studio_app_client::{
    Created, FeedGrant, FieldPatch, LiveContentLink, LiveEnclosure, LiveItem, LiveItemFields,
    LiveItemPatch, LiveItemValue, LiveRecipient, LiveValue, ShowStatus, WriteResult,
};

use super::{live_value::live_value_uri, tokens::private_file_mode_problem};

/// Parsed pairing text. Debug does not include the origin or code.
pub struct PairingText(studio_app_client::PairingText);

impl fmt::Debug for PairingText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("PairingText(<hidden>)")
    }
}

impl PairingText {
    /// Parse the text without a Studio request.
    ///
    /// # Errors
    /// Returns a refusal if the client parser rejects the text.
    pub fn parse(text: &str) -> Result<Self, StudioFailure> {
        studio_app_client::PairingText::parse(text)
            .map(Self)
            .map_err(|error| map_error(&error))
    }
}

struct StudioKey(FileSigner);

impl fmt::Debug for StudioKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("StudioKey(<hidden>)")
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StudioRefusal {
    pub code: String,
    pub message: String,
    pub field: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnsafeKeyFile {
    pub path: PathBuf,
    pub chmod_command: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StudioFailure {
    Refused(StudioRefusal),
    NoAnswer { host: String },
    KeyFileNotSafe(UnsafeKeyFile),
    NotConnected,
    LocalFailure { message: String },
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Paired {
    pub address: String,
    pub app_id: i64,
    pub app_name: String,
    pub state: Option<String>,
    pub live_value_origin: Option<String>,
    pub short_key: Option<String>,
}

impl Paired {
    /// The host of the stored Studio address (ADR 0123 Decision 2).
    pub(crate) fn host(&self) -> String {
        reqwest::Url::parse(&self.address)
            .map_or_else(|_| self.address.clone(), |url| url.authority().to_owned())
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct FeedList {
    pub connection: Paired,
    pub feeds: Vec<FeedGrant>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LiveItemList {
    pub items: Vec<LiveItem>,
}

/// One operation. Pairing text is consumed by the worker.
#[derive(Debug)]
pub enum StudioCommand {
    Pair {
        relay_base: config::ConfigField<String>,
        text: PairingText,
        connect_again: bool,
    },
    RefreshFeeds,
    ListLiveItems {
        grant_id: i64,
    },
    Create {
        grant_id: i64,
        fields: Box<LiveItemFields>,
    },
    Change {
        grant_id: i64,
        guid: String,
        fields: Box<LiveItemPatch>,
    },
    Prepare {
        existing: Option<String>,
        grant_id: i64,
        fields: Box<LiveItemFields>,
        values: Vec<LiveValue>,
    },
    ReplaceLiveValues {
        grant_id: i64,
        old: Vec<LiveValue>,
        new: Vec<LiveValue>,
    },
    SetStatus {
        grant_id: i64,
        guid: String,
        status: ShowStatus,
    },
    SetLiveValue {
        grant_id: i64,
        guid: String,
        value: LiveValue,
    },
    RemoveLiveValue {
        grant_id: i64,
        guid: String,
        protocol: Option<String>,
    },
    Delete {
        grant_id: i64,
        guid: String,
    },
    Disconnect,
}

#[derive(Clone, Debug, PartialEq)]
pub enum StudioReply {
    Paired(Paired),
    Feeds(FeedList),
    LiveItems(LiveItemList),
    Created(Created),
    Written(WriteResult),
    Disconnected,
    Operations {
        created_guid: Option<String>,
        results: Vec<StudioOperation>,
    },
}

/// The operation in a Studio report.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StudioReportAction {
    Start,
    End,
    StartFromDialog,
    EndFromDialog,
    Delete,
    Refresh,
    Replace,
    Save,
    SavePending,
    SetLiveValue,
}

/// One recorded write of a compound worker command (ADR 0123 Decision 11).
#[derive(Clone, Debug, PartialEq)]
pub struct StudioOperation {
    pub title: String,
    pub action: StudioReportAction,
    pub at: std::time::SystemTime,
    pub result: Result<(), StudioFailure>,
}

/// The runtime uses this port. Tests use a local implementation.
pub trait StudioPort: Send + 'static {
    /// Execute one blocking operation.
    ///
    /// # Errors
    /// Returns a typed refusal, connection failure or local file state.
    fn execute(&mut self, command: StudioCommand) -> Result<StudioReply, StudioFailure>;
}

/// The only owner of Studio client calls and key reads.
#[derive(Debug)]
pub struct StudioService {
    config_path: PathBuf,
    key_path: PathBuf,
}

impl StudioService {
    /// Resolve the same configuration base folder as the broadcast tokens.
    ///
    /// # Errors
    /// Returns an error if the configuration folder cannot be resolved.
    pub fn new() -> anyhow::Result<Self> {
        let config_path = config::config_path()?;
        let key_path = config_path
            .parent()
            .ok_or_else(|| anyhow::anyhow!("The configuration path has no folder."))?
            .join("studio")
            .join("studio.key");
        Ok(Self::at_paths(config_path, key_path))
    }

    /// Set explicit paths for an isolated configuration.
    #[must_use]
    pub fn at_paths(config_path: PathBuf, key_path: PathBuf) -> Self {
        Self {
            config_path,
            key_path,
        }
    }

    fn check_key(&self) -> Result<(), StudioFailure> {
        if let Some((path, mode)) = private_file_mode_problem(&self.key_path)
            .map_err(|_| local_failure(label("studio-key-check-failed")))?
        {
            let quoted = path.to_string_lossy().replace(char::from(39), "'\"'\"'");
            return Err(StudioFailure::KeyFileNotSafe(UnsafeKeyFile {
                chmod_command: format!("chmod {mode:04o} -- '{quoted}'"),
                path,
            }));
        }
        Ok(())
    }

    fn key(&self) -> Result<StudioKey, StudioFailure> {
        self.check_key()?;
        FileSigner::load_or_create(&self.key_path)
            .map(StudioKey)
            .map_err(|error| map_error(&error))
    }

    fn pairing_key(&self, connect_again: bool) -> Result<StudioKey, StudioFailure> {
        if connect_again {
            self.remove_key()?;
            self.save_connection(&StudioConfig::default())?;
        }
        self.key()
    }

    fn remove_key(&self) -> Result<(), StudioFailure> {
        match fs::remove_file(&self.key_path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(local_failure(label("studio-key-delete-failed"))),
        }
    }

    fn save_connection(&self, connection: &StudioConfig) -> Result<(), StudioFailure> {
        config::save_studio_config(&self.config_path, connection)
            .map_err(|_| local_failure(label("studio-connection-save-failed")))
    }

    fn identify(&self, client: &Client) -> Result<Paired, StudioFailure> {
        self.check_key()?;
        let me = client
            .whoami()
            .map_err(|error| client_error(&error, client))?;
        Ok(Paired {
            address: client.origin().to_owned(),
            app_id: me.id,
            app_name: me.name,
            state: me.state,
            live_value_origin: me.live_value_origin,
            short_key: me.short_key,
        })
    }
}

impl StudioPort for StudioService {
    fn execute(&mut self, command: StudioCommand) -> Result<StudioReply, StudioFailure> {
        if matches!(command, StudioCommand::Disconnect) {
            self.remove_key()?;
            self.save_connection(&StudioConfig::default())?;
            return Ok(StudioReply::Disconnected);
        }
        self.check_key()?;
        if let StudioCommand::Pair {
            relay_base,
            text,
            connect_again,
        } = command
        {
            let origin = pairing_live_value_origin(&relay_base)?;
            let key = self.pairing_key(connect_again)?;
            let client = Client::pair(&text.0, key.0, &origin)
                .map_err(|error| error_at(&error, text.0.origin()))?;
            let paired = self.identify(&client)?;
            self.save_connection(&StudioConfig {
                address: Some(paired.address.clone()),
                app_id: Some(paired.app_id),
            })?;
            return Ok(StudioReply::Paired(paired));
        }
        let connection = config::load_studio_config(&self.config_path)
            .map_err(|_| local_failure(label("studio-connection-read-failed")))?;
        let address = connection.address.ok_or(StudioFailure::NotConnected)?;
        if connection.app_id.is_none() || !self.key_path.exists() {
            return Err(StudioFailure::NotConnected);
        }
        let client = Client::connect(&address, self.key()?.0).map_err(|error| map_error(&error))?;
        self.check_key()?;
        let result = match command {
            StudioCommand::RefreshFeeds => {
                let connection = self.identify(&client)?;
                self.check_key()?;
                client
                    .feeds()
                    .map(|feeds| StudioReply::Feeds(FeedList { connection, feeds }))
            }
            StudioCommand::ListLiveItems { grant_id } => client
                .live_items(grant_id)
                .map(|items| StudioReply::LiveItems(LiveItemList { items })),
            StudioCommand::Create { grant_id, fields } => client
                .create_live_item(grant_id, &fields)
                .map(StudioReply::Created),
            StudioCommand::Change {
                grant_id,
                guid,
                fields,
            } => client
                .change_live_item(grant_id, &guid, &fields)
                .map(StudioReply::Written),
            StudioCommand::SetStatus {
                grant_id,
                guid,
                status,
            } => client
                .set_status(grant_id, &guid, status)
                .map(StudioReply::Written),
            StudioCommand::SetLiveValue {
                grant_id,
                guid,
                value,
            } => client
                .set_live_value(grant_id, &guid, &value)
                .map(StudioReply::Written),
            StudioCommand::RemoveLiveValue {
                grant_id,
                guid,
                protocol,
            } => client
                .remove_live_value(grant_id, &guid, protocol.as_deref())
                .map(StudioReply::Written),
            StudioCommand::Delete { grant_id, guid } => client
                .delete_live_item(grant_id, &guid)
                .map(StudioReply::Written),
            StudioCommand::Prepare { .. } | StudioCommand::ReplaceLiveValues { .. } => {
                return Err(local_failure("The Studio worker must run this command."));
            }
            StudioCommand::Pair { .. } | StudioCommand::Disconnect => {
                unreachable!("local commands returned above")
            }
        };
        result.map_err(|error| client_error(&error, &client))
    }
}

fn local_failure(message: &str) -> StudioFailure {
    StudioFailure::LocalFailure {
        message: message.to_owned(),
    }
}

fn pairing_live_value_origin(
    relay_base: &config::ConfigField<String>,
) -> Result<String, StudioFailure> {
    let relay_base = relay_base
        .as_deref()
        .map_err(|_| local_failure(label("studio-relay-base-read-failed")))?;
    let uri = live_value_uri(relay_base, "studio-origin")
        .map_err(|_| local_failure(label("studio-relay-base-invalid")))?;
    let url =
        reqwest::Url::parse(&uri).map_err(|_| local_failure(label("studio-relay-base-invalid")))?;
    if url.scheme() != "https" {
        return Err(StudioFailure::Refused(StudioRefusal {
            code: "live_value_origin_invalid".into(),
            message: label("studio-relay-base-https-required").into(),
            field: None,
        }));
    }
    Ok(url.origin().ascii_serialization())
}

fn client_error(error: &studio_app_client::Error, client: &Client) -> StudioFailure {
    error_at(error, client.origin())
}

fn error_at(error: &studio_app_client::Error, origin: &str) -> StudioFailure {
    if matches!(error, studio_app_client::Error::Network(_)) {
        return StudioFailure::NoAnswer {
            host: reqwest::Url::parse(origin)
                .map_or_else(|_| "Studio".into(), |url| url.authority().to_owned()),
        };
    }
    map_error(error)
}

fn map_error(error: &studio_app_client::Error) -> StudioFailure {
    use studio_app_client::Error;
    let code = match error {
        Error::SignatureInvalid => "app_signature_invalid",
        Error::DraftWithChanges => "draft_open",
        Error::NotGranted => "no_grant",
        Error::GrantKeyStale => "grant_key_stale",
        Error::GrantVaultIncomplete => "grant_vault_incomplete",
        Error::NoItem => "no_item",
        Error::ItemLive => "item_live",
        Error::TooManyPending => "too_many_pending",
        Error::BadStatus => "bad_status",
        Error::LiveItemInvalid { .. } => "live_item_invalid",
        Error::FieldRequired { .. } => "field_required",
        Error::CodeInvalid => "app_code_invalid",
        Error::CodeUsed => "app_code_used",
        Error::ClockWrong(_) => "clock_wrong",
        Error::KeyRequired => "app_key_required",
        Error::KeyInUse => "app_key_in_use",
        Error::LiveValueInvalid => "live_value_invalid",
        Error::TooManyAttempts => "too_many_attempts",
        Error::PairingTextInvalid(_) => "pairing_text_invalid",
        Error::OriginInvalid(_) => "origin_invalid",
        Error::Signer(_) => "signer_failed",
        Error::Other { code, .. } => code,
        _ => "unknown",
    }
    .to_owned();
    let field = if let Error::LiveItemInvalid { field } | Error::FieldRequired { field } = error {
        Some(field.clone())
    } else {
        None
    };
    StudioFailure::Refused(StudioRefusal {
        code,
        message: error.to_string(),
        field,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;

    fn service(temp: &tempfile::TempDir) -> StudioService {
        let config = temp.path().join("config.toml");
        fs::write(&config, "music_dir = '/tmp/music'\ndb_path = '/tmp/library.db'\nmusicindex_endpoint = 'https://relay.example/api'\ncustom = 'keep'\n").unwrap();
        StudioService::at_paths(config, temp.path().join("studio/studio.key"))
    }

    #[cfg(unix)]
    #[test]
    fn adr_0123_t1_02_unsafe_modes_stop_operations_before_configuration_or_requests() {
        let temp = tempfile::tempdir().unwrap();
        let mut service = service(&temp);
        let key = service.key().unwrap();
        drop(key);
        // The configuration is incorrect. Only the mode check can return this state.
        fs::write(&service.config_path, "[broken").unwrap();
        for (entry, mode) in [
            (service.key_path.parent().unwrap().to_owned(), 0o755),
            (service.key_path.clone(), 0o644),
            (service.key_path.clone(), 0o660),
            (service.key_path.clone(), 0o400),
        ] {
            fs::set_permissions(&entry, fs::Permissions::from_mode(mode)).unwrap();
            for command in [
                StudioCommand::RefreshFeeds,
                StudioCommand::ListLiveItems { grant_id: 1 },
                StudioCommand::Create {
                    grant_id: 1,
                    fields: Box::default(),
                },
                StudioCommand::Change {
                    grant_id: 1,
                    guid: "g".into(),
                    fields: Box::default(),
                },
                StudioCommand::SetStatus {
                    grant_id: 1,
                    guid: "g".into(),
                    status: ShowStatus::Live,
                },
                StudioCommand::SetLiveValue {
                    grant_id: 1,
                    guid: "g".into(),
                    value: LiveValue {
                        uri: String::new(),
                        protocol: String::new(),
                    },
                },
                StudioCommand::RemoveLiveValue {
                    grant_id: 1,
                    guid: "g".into(),
                    protocol: None,
                },
                StudioCommand::Delete {
                    grant_id: 1,
                    guid: "g".into(),
                },
                StudioCommand::Pair {
                    relay_base: Ok("http://127.0.0.1:9".into()),
                    text: PairingText::parse("https://studio.example#pair=K7M2-Q9XD").unwrap(),
                    connect_again: false,
                },
            ] {
                let Err(StudioFailure::KeyFileNotSafe(problem)) = service.execute(command) else {
                    panic!("unsafe modes must stop the operation")
                };
                assert_eq!(problem.path, entry);
                let expected_mode = if entry == service.key_path {
                    "0600"
                } else {
                    "0700"
                };
                assert_eq!(
                    problem.chmod_command,
                    format!("chmod {expected_mode} -- '{}'", entry.display())
                );
            }
            let correct = if entry == service.key_path {
                0o600
            } else {
                0o700
            };
            fs::set_permissions(&entry, fs::Permissions::from_mode(correct)).unwrap();
        }
    }

    #[cfg(unix)]
    #[test]
    fn adr_0123_t1_02_symlinks_are_not_safe_key_files() {
        let temp = tempfile::tempdir().unwrap();
        let service = service(&temp);
        let key = service.key().unwrap();
        drop(key);
        let other = temp.path().join("other.key");
        fs::rename(&service.key_path, &other).unwrap();
        std::os::unix::fs::symlink(other, &service.key_path).unwrap();
        assert!(matches!(
            service.check_key(),
            Err(StudioFailure::KeyFileNotSafe(_))
        ));
    }

    #[test]
    fn adr_0123_t1_03_debug_hides_key_and_pairing_text() {
        let temp = tempfile::tempdir().unwrap();
        let service = service(&temp);
        let key = service.key().unwrap();
        let secret = fs::read_to_string(&service.key_path).unwrap();
        assert_eq!(format!("{key:?}"), "StudioKey(<hidden>)");
        assert!(!format!("{key:?}").contains(secret.trim()));
        let pairing = PairingText::parse("https://studio.example#pair=K7M2-Q9XD").unwrap();
        assert_eq!(format!("{pairing:?}"), "PairingText(<hidden>)");
        assert!(!format!("{pairing:?}").contains("K7M2"));
        assert!(!format!("{pairing:?}").contains("Q9XD"));
        let command = StudioCommand::Pair {
            relay_base: Ok("http://127.0.0.1:9".into()),
            text: pairing,
            connect_again: true,
        };
        assert!(!format!("{command:?}").contains("K7M2"));
        assert!(PairingText::parse("not a pairing text").is_err());
    }

    #[test]
    fn adr_0123_pairing_origin_uses_only_https_host_and_port() {
        assert_eq!(
            pairing_live_value_origin(&Ok(
                "https://user:secret@relay.example:8443/api?q=1#f".into()
            ))
            .unwrap(),
            "https://relay.example:8443"
        );
        for endpoint in ["http://relay.example", "https://", "wss://relay.example"] {
            assert!(pairing_live_value_origin(&Ok(endpoint.into())).is_err());
        }
        let temp = tempfile::tempdir().unwrap();
        let mut service = service(&temp);
        let result = service.execute(StudioCommand::Pair {
            relay_base: Ok("http://127.0.0.1:9".into()),
            text: PairingText::parse("https://studio.example#pair=K7M2-Q9XD").unwrap(),
            connect_again: true,
        });
        assert!(
            matches!(result, Err(StudioFailure::Refused(StudioRefusal { code, .. })) if code == "live_value_origin_invalid")
        );
        assert!(!service.key_path.exists());
    }

    #[test]
    fn adr_0162_studio_pairing_keeps_the_local_relay_refusals() {
        for (relay, expected) in [
            (
                Err(config::ConfigFieldIssue {
                    field: "relay_base",
                    kind: config::ConfigIssueKind::InvalidValue,
                    explanation: "invalid setting",
                }),
                "HitIt could not read the relay base.",
            ),
            (Ok("https://".into()), "The relay base is invalid."),
            (
                Ok("http://relay.example".into()),
                "Studio requires an HTTPS relay base.",
            ),
        ] {
            let failure = pairing_live_value_origin(&relay).unwrap_err();
            assert_eq!(
                crate::view_models::show::studio::failure_words(&failure, "", ""),
                expected
            );
        }
    }

    #[test]
    fn adr_0130_pairing_and_live_value_use_the_relay_origin() {
        let node = crate::node_services::NodeStartup {
            endpoint: "https://index.example".into(),
            relay_base: Ok("https://relay.example".into()),
            stored: None,
            notice: None,
        };
        let event = crate::db::BroadcastEventInput {
            event_id: "fixture-event".into(),
            label: None,
            endpoint: "https://relay.example".into(),
            token_path: "fixture-event.token".into(),
            created_at: 0,
            last_checked_at: None,
            last_status: None,
            kind: crate::db::BroadcastEventKind::Created,
        };
        let pairing_origin = pairing_live_value_origin(&node.relay_base).unwrap();
        assert_eq!(pairing_origin, "https://relay.example");
        assert_ne!(pairing_origin, node.endpoint.require().unwrap());
        let uri = live_value_uri(&event.endpoint, &event.event_id).unwrap();
        let event_origin = reqwest::Url::parse(&uri).unwrap().origin();
        assert_eq!(event_origin.ascii_serialization(), pairing_origin);
    }

    #[test]
    fn adr_0123_replacement_key_and_disconnect_preserve_other_settings() {
        use studio_app_client::AppSigner;
        let temp = tempfile::tempdir().unwrap();
        let mut service = service(&temp);
        let old = service.key().unwrap().0.public_key();
        let new = service.pairing_key(true).unwrap().0.public_key();
        assert_ne!(old, new);
        service
            .save_connection(&StudioConfig {
                address: Some("https://studio.example".into()),
                app_id: Some(7),
            })
            .unwrap();
        assert_eq!(
            config::load_studio_config(&service.config_path)
                .unwrap()
                .app_id,
            Some(7)
        );
        assert_eq!(
            service.execute(StudioCommand::Disconnect),
            Ok(StudioReply::Disconnected)
        );
        assert!(!service.key_path.exists());
        assert_eq!(
            config::load_studio_config(&service.config_path).unwrap(),
            StudioConfig::default()
        );
        assert!(fs::read_to_string(&service.config_path)
            .unwrap()
            .contains("custom = \"keep\""));
        assert_eq!(
            service.execute(StudioCommand::RefreshFeeds),
            Err(StudioFailure::NotConnected)
        );
    }

    #[test]
    fn adr_0123_client_errors_keep_codes_fields_and_no_answer() {
        use studio_app_client::Error;
        for (error, code) in [
            (Error::SignatureInvalid, "app_signature_invalid"),
            (Error::DraftWithChanges, "draft_open"),
            (Error::NotGranted, "no_grant"),
            (Error::GrantKeyStale, "grant_key_stale"),
            (Error::GrantVaultIncomplete, "grant_vault_incomplete"),
            (Error::ItemLive, "item_live"),
            (Error::TooManyPending, "too_many_pending"),
            (
                Error::LiveItemInvalid {
                    field: "start".into(),
                },
                "live_item_invalid",
            ),
            (
                Error::Other {
                    status: 409,
                    code: "new_code".into(),
                },
                "new_code",
            ),
        ] {
            let StudioFailure::Refused(refusal) = map_error(&error) else {
                panic!("typed refusal")
            };
            assert_eq!(refusal.code, code);
            if code == "live_item_invalid" {
                assert_eq!(refusal.field.as_deref(), Some("start"));
            }
        }
        assert_eq!(
            error_at(
                &Error::Network("private transport details".into()),
                "https://studio.example:8443"
            ),
            StudioFailure::NoAnswer {
                host: "studio.example:8443".into()
            }
        );
    }
    #[test]
    fn adr_0123_field_required_and_invalid_keep_the_studio_field() {
        for error in [
            studio_app_client::Error::FieldRequired {
                field: "enclosure".into(),
            },
            studio_app_client::Error::LiveItemInvalid {
                field: "start".into(),
            },
        ] {
            let StudioFailure::Refused(refusal) = map_error(&error) else {
                panic!("field refusal")
            };
            assert!(refusal.field.is_some());
            assert!(matches!(
                refusal.code.as_str(),
                "field_required" | "live_item_invalid"
            ));
        }
    }
}
