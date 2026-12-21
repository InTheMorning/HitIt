//! Connection states and refusal words for Studio (ADR 0123 Decisions 2 and 11).

#![warn(clippy::pedantic)]

use crate::broadcast::studio::{StudioFailure, StudioRefusal, UnsafeKeyFile};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum StudioConnectionState {
    NotConnected,
    Connected { host: String, app_name: String },
    KeyFileNotSafe(UnsafeKeyFile),
}

impl StudioConnectionState {
    #[must_use]
    pub fn words(&self) -> String {
        match self {
            Self::NotConnected => "Not connected to Studio.".into(),
            Self::Connected { host, app_name } => {
                format!("Connected to Studio at {host} as {app_name}.")
            }
            Self::KeyFileNotSafe(_) => {
                "The Studio key file is not safe. HitIt does not use it.".into()
            }
        }
    }
}

/// Words of Decision 11. The client retries a stale grant key one time.
#[must_use]
pub fn refusal_words(refusal: &StudioRefusal, feed: &str, title: &str) -> String {
    match refusal.code.as_str() {
        "no_grant" => format!("Studio does not let HitIt manage {feed} now. In Studio, open the feed, select Live Shows and allow HitIt again."),
        "draft_open" => format!("{feed} has a draft in Studio. Write or discard the draft in Studio, then select Try again."),
        "item_live" => format!("\"{title}\" is live. End it before you delete it."),
        "too_many_pending" => format!("{feed} has 20 live items that wait. Delete one, then select Try again."),
        "grant_key_stale" => "Studio changed the access of HitIt. Select Try again.".into(),
        "live_item_invalid" | "field_required" | "app_code_invalid" | "app_code_used" | "clock_wrong"
        | "app_key_in_use" | "too_many_attempts" | "pairing_text_invalid"
        | "origin_invalid" | "live_value_origin_invalid" => refusal.message.clone(),
        "grant_vault_incomplete" => "Open the vault in Studio one time. Studio then completes the access of HitIt.".into(),
        "app_signature_invalid" => "Studio did not accept the HitIt key. Studio removed the app, or the clock of this computer differs from Studio by more than 60 seconds. Correct the clock and select Try again. If that fails, connect again.".into(),
        _ => format!("Studio refused the change. {}: {}", refusal.code, refusal.message),
    }
}

/// A transport failure becomes display text without a transport error.
#[must_use]
pub fn failure_words(failure: &StudioFailure, feed: &str, title: &str) -> String {
    match failure {
        StudioFailure::Refused(refusal) => refusal_words(refusal, feed, title),
        StudioFailure::NoAnswer { host } => {
            format!("HitIt could not reach Studio at {host}. The live item did not change.")
        }
        StudioFailure::NotConnected => StudioConnectionState::NotConnected.words(),
        StudioFailure::KeyFileNotSafe(problem) => format!(
            "{} {}. {}",
            StudioConnectionState::KeyFileNotSafe(problem.clone()).words(),
            problem.path.display(),
            problem.chmod_command
        ),
        StudioFailure::LocalFailure { message } => message.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr_0123_t1_04_each_refusal_has_the_decision_11_words() {
        for (code, expected) in [
            ("no_grant", "Studio does not let HitIt manage FEED now. In Studio, open the feed, select Live Shows and allow HitIt again."),
            ("draft_open", "FEED has a draft in Studio. Write or discard the draft in Studio, then select Try again."),
            ("item_live", "\"TITLE\" is live. End it before you delete it."),
            ("too_many_pending", "FEED has 20 live items that wait. Delete one, then select Try again."),
            ("grant_key_stale", "Studio changed the access of HitIt. Select Try again."),
            ("live_item_invalid", "The start field is invalid."),
            ("grant_vault_incomplete", "Open the vault in Studio one time. Studio then completes the access of HitIt."),
            ("app_signature_invalid", "Studio did not accept the HitIt key. Studio removed the app, or the clock of this computer differs from Studio by more than 60 seconds. Correct the clock and select Try again. If that fails, connect again."),
            ("new_code", "Studio refused the change. new_code: The start field is invalid."),
        ] {
            let refusal = StudioRefusal { code: code.into(), message: "The start field is invalid.".into(), field: Some("start".into()) };
            assert_eq!(refusal_words(&refusal, "FEED", "TITLE"), expected);
            assert_eq!(failure_words(&StudioFailure::Refused(refusal), "FEED", "TITLE"), expected);
        }
        assert_eq!(
            failure_words(
                &StudioFailure::NoAnswer {
                    host: "HOST".into()
                },
                "FEED",
                "TITLE"
            ),
            "HitIt could not reach Studio at HOST. The live item did not change."
        );
    }

    #[test]
    fn adr_0123_connection_words_keep_host_name_and_mode_correction() {
        assert_eq!(
            StudioConnectionState::NotConnected.words(),
            "Not connected to Studio."
        );
        assert_eq!(
            StudioConnectionState::Connected {
                host: "HOST".into(),
                app_name: "APP_NAME".into()
            }
            .words(),
            "Connected to Studio at HOST as APP_NAME."
        );
        let problem = UnsafeKeyFile {
            path: "/config/studio.key".into(),
            chmod_command: "chmod 0600 -- '/config/studio.key'".into(),
        };
        assert_eq!(
            StudioConnectionState::KeyFileNotSafe(problem.clone()).words(),
            "The Studio key file is not safe. HitIt does not use it."
        );
        assert!(
            failure_words(&StudioFailure::KeyFileNotSafe(problem), "", "").contains("chmod 0600")
        );
    }
}

/// Settings actions outside the Save bar (ADR 0123 Decision 2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum StudioSettingsAction {
    Connect,
    ConnectAgain,
    Refresh,
    Disconnect,
}

impl StudioSettingsAction {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Connect => "Connect to Studio…",
            Self::ConnectAgain => "Connect Again…",
            Self::Refresh => "Refresh",
            Self::Disconnect => "Disconnect…",
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct StudioSettingsVm {
    pub(crate) connection: StudioConnectionState,
    pub(crate) feeds: Vec<crate::broadcast::studio::FeedGrant>,
    pub(crate) read_at: Option<std::time::SystemTime>,
    pub(crate) running: bool,
    pub(crate) message: Option<String>,
    pub(crate) pairing_error: Option<String>,
    pub(crate) pairing_required: super::super::form_field::RequiredFieldState,
    paired_this_session: bool,
}

impl Default for StudioSettingsVm {
    fn default() -> Self {
        Self {
            connection: StudioConnectionState::NotConnected,
            feeds: Vec::new(),
            read_at: None,
            running: false,
            message: None,
            pairing_error: None,
            pairing_required: super::super::form_field::RequiredFieldState::default(),
            paired_this_session: false,
        }
    }
}

/// The pairing sheet reads this projection without reading the app (ADR 0123 Decision 3).
#[derive(Clone, Debug)]
pub(crate) struct StudioPairingDisplay {
    pub(crate) label: super::super::form_field::FormFieldLabel,
    pub(crate) confirm: &'static str,
    pub(crate) submit: super::super::form_field::FormSubmitState,
    pub(crate) missing: bool,
    pub(crate) error: Option<String>,
}

impl StudioSettingsVm {
    pub(crate) const EMPTY_FEEDS: &'static str = "HitIt cannot manage a feed yet. In Studio, open a feed, select the tab Live Shows, and select Let an App Manage Live Shows…";
    pub(crate) const NEXT: &'static str =
        "Next: in Studio, let HitIt manage the live shows of a feed.";
    pub(crate) const PAIR_TITLE: &'static str = "Connect to Studio";
    pub(crate) const CONNECT: &'static str = "Connect";
    pub(crate) const CONNECTING: &'static str = "Connecting…";
    pub(crate) const CANCEL: &'static str = "Cancel";
    pub(crate) const DISCONNECT_BUTTON: &'static str = "Disconnect";
    pub(crate) const WORKING: &'static str =
        "HitIt is reading Studio or waiting for a request to finish.";

    pub(crate) fn read_time_words(&self) -> Option<String> {
        self.read_at.map(|at| {
            let at: chrono::DateTime<chrono::Utc> = at.into();
            let time = crate::view_models::format::fmt_date_time_zone(at.timestamp())
                .unwrap_or_else(|| at.to_rfc3339());
            format!("Studio feed list read at {time}.")
        })
    }

    pub(crate) const PAIR_STEPS: &'static str =
        "In Studio, open Connected apps and add an app. Copy the pairing text.";
    pub(crate) const AGAIN: &'static str =
        "HitIt makes a new Studio key. The old key stops when you remove the old app in Studio.";
    pub(crate) const DISCONNECT: &'static str = "Disconnect HitIt from Studio? HitIt deletes its Studio key. Studio keeps the app until you remove it there.";
    pub(crate) const DISCONNECTED: &'static str = "HitIt deleted its Studio key. Studio keeps the app until you remove it there. In Studio, open Connected apps.";

    pub(crate) fn pairing_display(&self, value: &str) -> StudioPairingDisplay {
        StudioPairingDisplay {
            label: Self::pairing_label(),
            confirm: if self.running {
                Self::CONNECTING
            } else {
                Self::CONNECT
            },
            submit: super::super::form_field::FormSubmitState::for_form(
                self.running,
                !value.trim().is_empty(),
            ),
            missing: self.pairing_required.is_missing(value),
            error: self.pairing_error.clone(),
        }
    }

    pub(crate) fn pairing_label() -> super::super::form_field::FormFieldLabel {
        super::super::form_field::FormFieldLabel::required("Pairing text", "Add the pairing text.")
    }

    pub(crate) fn actions(
        &self,
    ) -> Vec<(
        StudioSettingsAction,
        super::super::startup::StartupAvailability,
    )> {
        use StudioSettingsAction::{Connect, ConnectAgain, Disconnect, Refresh};
        let actions = match self.connection {
            StudioConnectionState::NotConnected => vec![Connect],
            StudioConnectionState::Connected { .. } => vec![Disconnect, ConnectAgain, Refresh],
            StudioConnectionState::KeyFileNotSafe(_) => vec![Disconnect],
        };
        actions
            .into_iter()
            .map(|action| {
                (
                    action,
                    if self.running {
                        super::super::startup::StartupAvailability::Unavailable
                    } else {
                        super::super::startup::StartupAvailability::Available
                    },
                )
            })
            .collect()
    }

    pub(crate) fn feed_lines(&self) -> Vec<String> {
        if self.feeds.is_empty() {
            let mut lines = vec![Self::EMPTY_FEEDS.into()];
            if self.paired_this_session {
                lines.push(Self::NEXT.into());
            }
            return lines;
        }
        self.feeds
            .iter()
            .map(|feed| format!("{} — {}", feed_name(feed), feed.live_value_origin))
            .collect()
    }

    pub(crate) fn begin_pairing(
        &mut self,
        text: &str,
        connect_again: bool,
        relay_base: crate::config::ConfigField<String>,
    ) -> Option<crate::broadcast::studio::StudioCommand> {
        if self.running {
            return None;
        }
        self.pairing_required.touch();
        if text.trim().is_empty() {
            self.pairing_error = None;
            return None;
        }
        match crate::broadcast::studio::PairingText::parse(text) {
            Ok(text) => {
                self.pairing_error = None;
                self.running = true;
                Some(crate::broadcast::studio::StudioCommand::Pair {
                    relay_base,
                    text,
                    connect_again,
                })
            }
            Err(failure) => {
                self.pairing_error = Some(failure_words(&failure, "", ""));
                None
            }
        }
    }

    pub(crate) fn apply(
        &mut self,
        result: &crate::runtime::studio_live_items::StudioResult,
        at: std::time::SystemTime,
    ) {
        use crate::broadcast::studio::StudioReply;
        self.running = false;
        match result {
            Ok(StudioReply::Paired(paired)) => {
                self.set_connected(paired);
                self.feeds.clear();
                self.read_at = None;
                self.paired_this_session = true;
                self.message = None;
                self.pairing_error = None;
            }
            Ok(StudioReply::Feeds(list)) => {
                self.set_connected(&list.connection);
                self.feeds.clone_from(&list.feeds);
                self.read_at = Some(at);
                self.message = None;
            }
            Ok(StudioReply::Disconnected) => {
                *self = Self::default();
                self.message = Some(Self::DISCONNECTED.into());
            }
            Err(failure) => {
                match failure {
                    StudioFailure::NotConnected => {
                        self.connection = StudioConnectionState::NotConnected;
                    }
                    StudioFailure::KeyFileNotSafe(problem) => {
                        self.connection = StudioConnectionState::KeyFileNotSafe(problem.clone());
                    }
                    _ => {}
                }
                self.message = match failure {
                    StudioFailure::NotConnected => None,
                    StudioFailure::KeyFileNotSafe(problem) => Some(format!(
                        "{}\n{}",
                        problem.path.display(),
                        problem.chmod_command
                    )),
                    _ => Some(failure_words(failure, "", "")),
                };
            }
            _ => {}
        }
    }

    fn set_connected(&mut self, paired: &crate::broadcast::studio::Paired) {
        self.connection = StudioConnectionState::Connected {
            host: paired.host(),
            app_name: paired.app_name.clone(),
        };
    }
}

#[cfg(test)]
mod settings_tests {
    use super::*;
    use crate::broadcast::studio::{FeedGrant, FeedList, Paired, StudioCommand, StudioReply};
    use crate::view_models::startup::StartupAvailability;
    use std::time::{Duration, SystemTime};

    #[test]
    fn adr_0123_t1_05_settings_states_feeds_actions_and_recorded_time() {
        let mut vm = StudioSettingsVm::default();
        assert_eq!(vm.connection.words(), "Not connected to Studio.");
        assert_eq!(
            vm.actions(),
            vec![(
                StudioSettingsAction::Connect,
                StartupAvailability::Available
            )]
        );
        let at = SystemTime::UNIX_EPOCH + Duration::from_secs(1234);
        vm.apply(&Err(StudioFailure::NotConnected), at);
        assert!(
            vm.message.is_none(),
            "the connection row already gives this state"
        );
        let paired = Paired {
            address: "https://studio.example:8443".into(),
            app_name: "HitIt desk".into(),
            ..Paired::default()
        };
        vm.apply(&Ok(StudioReply::Paired(paired.clone())), at);
        assert_eq!(
            vm.connection.words(),
            "Connected to Studio at studio.example:8443 as HitIt desk."
        );
        assert_eq!(
            vm.feed_lines(),
            vec![StudioSettingsVm::EMPTY_FEEDS, StudioSettingsVm::NEXT]
        );
        let feed = FeedGrant {
            feed_title: Some("Show feed".into()),
            live_value_origin: "https://relay.example".into(),
            ..FeedGrant::default()
        };
        vm.apply(
            &Ok(StudioReply::Feeds(FeedList {
                connection: paired,
                feeds: vec![feed],
            })),
            at,
        );
        assert_eq!(vm.feed_lines(), vec!["Show feed — https://relay.example"]);
        assert_eq!(vm.read_at, Some(at));
        assert_eq!(
            vm.actions()
                .iter()
                .map(|(action, _)| *action)
                .collect::<Vec<_>>(),
            vec![
                StudioSettingsAction::Disconnect,
                StudioSettingsAction::ConnectAgain,
                StudioSettingsAction::Refresh
            ]
        );
        vm.running = true;
        assert!(vm
            .actions()
            .iter()
            .all(|(_, available)| *available == StartupAvailability::Unavailable));
        let problem = UnsafeKeyFile {
            path: "/config/studio.key".into(),
            chmod_command: "chmod 0600 -- '/config/studio.key'".into(),
        };
        vm.apply(&Err(StudioFailure::KeyFileNotSafe(problem)), at);
        assert_eq!(
            vm.connection.words(),
            "The Studio key file is not safe. HitIt does not use it."
        );
        assert_eq!(
            vm.actions(),
            vec![(
                StudioSettingsAction::Disconnect,
                StartupAvailability::Available
            )]
        );
        assert!(vm
            .message
            .as_ref()
            .unwrap()
            .contains("chmod 0600 -- '/config/studio.key'"));
    }

    #[test]
    fn adr_0123_t1_06_invalid_pairing_text_returns_field_error_and_no_command() {
        let mut vm = StudioSettingsVm::default();
        assert!(vm
            .begin_pairing("  ", false, Ok("https://relay.example".into()))
            .is_none());
        assert!(vm.pairing_required.is_missing("  "));
        assert!(vm.pairing_error.is_none());
        let text = "https://studio.example#pair=SECRET";
        assert!(vm
            .begin_pairing(text, false, Ok("https://relay.example".into()))
            .is_none());
        assert!(!vm.running);
        let expected = failure_words(
            &crate::broadcast::studio::PairingText::parse(text).unwrap_err(),
            "",
            "",
        );
        assert_eq!(vm.pairing_error, Some(expected));
        assert!(!format!("{vm:?}").contains("SECRET"));
        assert!(matches!(
            vm.begin_pairing(
                "https://studio.example#pair=K7M2-Q9XD",
                true,
                Ok("https://relay.example".into())
            ),
            Some(StudioCommand::Pair {
                connect_again: true,
                ..
            })
        ));
        assert!(vm.running);
        assert!(vm
            .begin_pairing(
                "https://studio.example#pair=K7M2-Q9XD",
                false,
                Ok("https://relay.example".into())
            )
            .is_none());
    }

    #[test]
    fn adr_0123_pairing_refusals_keep_the_cause_and_next_step() {
        for code in [
            "app_code_invalid",
            "app_code_used",
            "clock_wrong",
            "app_key_in_use",
            "too_many_attempts",
            "pairing_text_invalid",
            "origin_invalid",
            "live_value_origin_invalid",
        ] {
            let refusal = StudioRefusal {
                code: code.into(),
                message: "The code expired. Add an app in Studio again.".into(),
                field: None,
            };
            assert_eq!(refusal_words(&refusal, "", ""), refusal.message);
        }
    }

    #[test]
    fn adr_0123_studio_tab_is_outside_the_settings_save_scope() {
        use crate::view_models::settings::{SettingsAction, SettingsGroup, SettingsVm};
        let mut settings = SettingsVm::default();
        settings.dispatch(SettingsAction::SelectGroup(SettingsGroup::Studio));
        assert!(!settings.editable());
        assert!(settings.sections().is_empty());
        assert_eq!(
            SettingsGroup::ALL.map(SettingsGroup::label),
            ["General", "Audio", "Library", "Studio", "Diagnostics"]
        );
    }
}

/// Studio controls of the event (ADR 0123 Decisions 4 to 6).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StudioShowAction {
    Prepare,
    Edit,
    Start,
    End,
    Delete,
    All,
    Refresh,
    RetryStatus,
}

impl StudioShowAction {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Prepare => "Prepare Live Item…",
            Self::Edit => "Edit…",
            Self::Start => "Start in Studio…",
            Self::End => "End in Studio…",
            Self::Delete => "Delete…",
            Self::All => "All Live Items…",
            Self::Refresh => "Refresh",
            Self::RetryStatus => "Try again",
        }
    }
}

impl StudioShowAction {
    pub(crate) const fn is_main(self) -> bool {
        matches!(self, Self::Prepare | Self::Edit)
    }

    pub(crate) const fn confirm_label(self) -> &'static str {
        match self {
            Self::Start => "Start in Studio",
            Self::End => "End in Studio",
            Self::Delete => "Delete",
            _ => self.label(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct StudioItemDisplay {
    pub(crate) guid: String,
    pub(crate) title: String,
    pub(crate) status: String,
    pub(crate) start: String,
    pub(crate) event: String,
    pub(crate) actions: Vec<(StudioShowAction, super::super::startup::StartupAvailability)>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct StudioShowDisplay {
    pub(crate) working: bool,
    pub(crate) information_ready: bool,
    pub(crate) information_error: Option<String>,
    pub(crate) information_actions:
        Vec<(StudioShowAction, super::super::startup::StartupAvailability)>,
    pub(crate) feeds: Vec<(Option<String>, String)>,
    pub(crate) feed: String,
    pub(crate) feed_label: String,
    pub(crate) feed_guid: Option<String>,
    pub(crate) feed_available: super::super::startup::StartupAvailability,
    pub(crate) refusal: Option<String>,
    pub(crate) current: Option<StudioItemDisplay>,
    pub(crate) items: Vec<StudioItemDisplay>,
    pub(crate) actions: Vec<(StudioShowAction, super::super::startup::StartupAvailability)>,
    pub(crate) read_time: String,
}

impl StudioShowDisplay {
    pub(crate) const SHOW_INFORMATION: &'static str = "Show information";

    pub(crate) const fn information_state(&self) -> &'static str {
        if self.information_error.is_some() {
            "Not sent"
        } else if self.information_ready {
            "Ready"
        } else {
            "Not ready"
        }
    }

    pub(crate) const SHOW_FEED: &'static str = "Show feed";
    pub(crate) const LIVE_ITEM: &'static str = "Live item";
    pub(crate) const ALL_TITLE: &'static str = "All Live Items";
}

#[derive(Clone, Debug, Default)]
pub(crate) struct StudioShowVm {
    pub(crate) grant_id: Option<i64>,
    pub(crate) items: Vec<crate::broadcast::studio::LiveItem>,
    pub(crate) read_at: Option<std::time::SystemTime>,
    pub(crate) status_retry: Option<(StudioStatusChange, String)>,
}

/// A status change keeps its item for a retry (ADR 0123 Decision 8).
#[derive(Clone, Debug)]
pub(crate) struct StudioStatusChange {
    pub(crate) grant_id: i64,
    pub(crate) feed_guid: String,
    pub(crate) event_id: String,
    pub(crate) feed: String,
    pub(crate) guid: String,
    pub(crate) title: String,
    pub(crate) status: crate::broadcast::studio::ShowStatus,
}

impl StudioStatusChange {
    pub(crate) fn command(&self) -> crate::broadcast::studio::StudioCommand {
        crate::broadcast::studio::StudioCommand::SetStatus {
            grant_id: self.grant_id,
            guid: self.guid.clone(),
            status: self.status,
        }
    }
}

pub(crate) fn feed_name(feed: &crate::broadcast::studio::FeedGrant) -> String {
    feed.feed_title
        .as_ref()
        .filter(|title| !title.is_empty())
        .or(feed.feed_guid.as_ref())
        .cloned()
        .unwrap_or_default()
}

/// The two addresses must name this event (ADR 0123 Decision 5).
pub(crate) fn item_names_event(
    item: &crate::broadcast::studio::LiveItem,
    event: &super::EventSelectionInput,
) -> bool {
    use crate::broadcast::live_value::{live_item_uri, live_value_uri};
    let (Ok(socket), Ok(index)) = (
        live_value_uri(&event.endpoint, &event.event_id),
        live_item_uri(&event.endpoint, &event.event_id),
    ) else {
        return false;
    };
    [("socket.io", socket), ("musicindex", index)]
        .iter()
        .all(|(protocol, uri)| {
            item.live_values
                .iter()
                .any(|value| value.protocol == *protocol && value.uri == *uri)
        })
}

pub(crate) fn current_live_item<'a>(
    items: &'a [crate::broadcast::studio::LiveItem],
    event: &super::EventSelectionInput,
) -> Option<&'a crate::broadcast::studio::LiveItem> {
    let matching = || items.iter().filter(|item| item_names_event(item, event));
    matching().find(|item| item.status == "live").or_else(|| {
        matching()
            .filter(|item| item.status == "pending")
            .min_by_key(|item| {
                item.fields
                    .start
                    .as_deref()
                    .and_then(|start| chrono::DateTime::parse_from_rfc3339(start).ok())
                    .map_or(chrono::DateTime::<chrono::Utc>::MAX_UTC, |start| {
                        start.to_utc()
                    })
            })
    })
}

fn status_words(status: &str) -> String {
    match status {
        "pending" => "Pending",
        "live" => "Live",
        "ended" => "Ended",
        other => other,
    }
    .into()
}

fn item_actions(
    status: &str,
    all: bool,
    available: super::super::startup::StartupAvailability,
) -> Vec<(StudioShowAction, super::super::startup::StartupAvailability)> {
    use StudioShowAction::{Delete, Edit, End, Prepare, Start};
    let actions = match (status, all) {
        ("pending", false) => vec![Edit, Start, Delete],
        ("live", false) => vec![Edit, End],
        ("pending", true) => vec![Edit, Delete],
        ("live", true) => vec![Edit],
        ("ended", true) => vec![Delete],
        (_, true) => vec![],
        _ => vec![Prepare],
    };
    actions
        .into_iter()
        .map(|action| (action, available))
        .collect()
}

fn project_item(
    item: &crate::broadcast::studio::LiveItem,
    events: &[super::EventSelectionInput],
    all: bool,
    available: super::super::startup::StartupAvailability,
) -> StudioItemDisplay {
    StudioItemDisplay {
        guid: item.guid.clone(),
        title: item
            .fields
            .title
            .clone()
            .unwrap_or_else(|| item.guid.clone()),
        status: status_words(&item.status),
        start: item
            .fields
            .start
            .as_deref()
            .and_then(|time| chrono::DateTime::parse_from_rfc3339(time).ok())
            .and_then(|time| crate::view_models::format::fmt_date_time_zone(time.timestamp()))
            .unwrap_or_else(|| "Start time not available".into()),
        event: events
            .iter()
            .find(|event| item_names_event(item, event))
            .map_or_else(
                || "Not for this event".into(),
                |event| {
                    event
                        .label
                        .clone()
                        .unwrap_or_else(|| event.event_id.clone())
                },
            ),
        actions: item_actions(&item.status, all, available),
    }
}

impl StudioShowVm {
    pub(crate) fn record_status_result(
        &mut self,
        change: &StudioStatusChange,
        result: &crate::runtime::studio_live_items::StudioResult,
    ) {
        match result {
            Err(failure) if change.status == crate::broadcast::studio::ShowStatus::Live => {
                self.status_retry = Some((
                    change.clone(),
                    failure_words(failure, &change.feed, &change.title),
                ));
            }
            Ok(_) => self.status_retry = None,
            Err(_) => {}
        }
    }

    pub(crate) fn status_change(
        &self,
        settings: &StudioSettingsVm,
        event: &super::EventSelectionInput,
        status: crate::broadcast::studio::ShowStatus,
    ) -> Option<StudioStatusChange> {
        let feed_guid = event.show_feed_guid.as_ref()?;
        let grant = settings.feeds.iter().find(|feed| {
            feed.feed_guid.as_ref() == Some(feed_guid) && Some(feed.grant_id) == self.grant_id
        })?;
        let item = current_live_item(&self.items, event)?;
        if status == crate::broadcast::studio::ShowStatus::Live && item.status == "live" {
            return None;
        }
        Some(StudioStatusChange {
            grant_id: grant.grant_id,
            feed_guid: feed_guid.clone(),
            event_id: event.event_id.clone(),
            feed: feed_name(grant),
            guid: item.guid.clone(),
            title: item
                .fields
                .title
                .clone()
                .unwrap_or_else(|| item.guid.clone()),
            status,
        })
    }

    pub(crate) fn display(
        &self,
        settings: &StudioSettingsVm,
        event: &super::EventSelectionInput,
        events: &[super::EventSelectionInput],
    ) -> Option<StudioShowDisplay> {
        use super::super::startup::StartupAvailability::{Available, Unavailable};
        let connected = matches!(settings.connection, StudioConnectionState::Connected { .. });
        let retry_for_event = self.status_retry.as_ref().filter(|(change, _)| {
            event.show_feed_guid.as_ref() == Some(&change.feed_guid)
                && event.event_id == change.event_id
        });
        if !connected && retry_for_event.is_none() {
            return None;
        }
        let grant = settings
            .feeds
            .iter()
            .find(|feed| feed.feed_guid == event.show_feed_guid && event.show_feed_guid.is_some());
        let available = if connected && grant.is_some() && !settings.running {
            Available
        } else {
            Unavailable
        };
        let feed = grant.map_or_else(
            || {
                event
                    .show_feed_guid
                    .clone()
                    .unwrap_or_else(|| "None".into())
            },
            feed_name,
        );
        let items = if grant.is_some_and(|grant| Some(grant.grant_id) == self.grant_id) {
            self.items.as_slice()
        } else {
            &[]
        };
        let current = current_live_item(items, event);
        let mut actions = item_actions(
            current.map_or("", |item| item.status.as_str()),
            false,
            available,
        );
        actions.extend([
            (StudioShowAction::All, available),
            (StudioShowAction::Refresh, available),
        ]);
        let retry = retry_for_event
            .filter(|(change, _)| grant.is_some_and(|grant| grant.grant_id == change.grant_id));
        Some(StudioShowDisplay {
            information_ready: event.state == super::EventState::Live && current.is_some(),
            information_error: retry.map(|(_, error)| error.clone()),
            information_actions: if retry.is_some() {
                vec![(
                    StudioShowAction::RetryStatus,
                    if settings.running {
                        Unavailable
                    } else {
                        Available
                    },
                )]
            } else if current.is_none() {
                vec![(StudioShowAction::Prepare, available)]
            } else {
                vec![]
            },
            working: settings.running,
            feeds: std::iter::once((None, "None".into()))
                .chain(
                    settings
                        .feeds
                        .iter()
                        .filter_map(|feed| Some((Some(feed.feed_guid.clone()?), feed_name(feed)))),
                )
                .collect(),
            feed_label: format!("Show feed: {feed}"),
            feed,
            feed_guid: event.show_feed_guid.clone(),
            feed_available: if settings.running {
                Unavailable
            } else {
                Available
            },
            refusal: event
                .show_feed_guid
                .as_ref()
                .filter(|_| grant.is_none())
                .map(|feed| format!("Studio does not let HitIt manage {feed} now.")),
            current: current.map(|item| project_item(item, events, false, available)),
            items: items
                .iter()
                .map(|item| project_item(item, events, true, available))
                .collect(),
            actions,
            read_time: live_items_read_time(
                self.read_at
                    .filter(|_| grant.is_some_and(|grant| Some(grant.grant_id) == self.grant_id)),
            ),
        })
    }
}

fn live_items_read_time(at: Option<std::time::SystemTime>) -> String {
    at.and_then(|at| {
        crate::view_models::format::fmt_date_time_zone(
            chrono::DateTime::<chrono::Utc>::from(at).timestamp(),
        )
    })
    .map_or_else(
        || "Live item list not read yet.".into(),
        |time| format!("Studio live item list read at {time}."),
    )
}

pub(crate) fn show_confirmation(
    action: StudioShowAction,
    feed: &str,
    item: &StudioItemDisplay,
) -> String {
    match action {
        StudioShowAction::Start => format!("Studio announces \"{}\" as live to podcast apps.", item.title),
        StudioShowAction::End => format!("\"{}\" ends in Studio. It cannot go live again.\nPodcast apps get the end of the show from the feed.", item.title),
        StudioShowAction::Delete => format!("Delete the live item \"{}\" from {feed}? Studio deletes it from the feed. You cannot undo this.", item.title),
        _ => String::new(),
    }
}

pub(crate) fn show_report(
    feed: &str,
    title: &str,
    action: &str,
    result: &crate::runtime::studio_live_items::StudioResult,
    at: std::time::SystemTime,
) -> String {
    let time = crate::view_models::format::fmt_date_time_zone(
        chrono::DateTime::<chrono::Utc>::from(at).timestamp(),
    )
    .unwrap_or_default();
    let outcome = match result {
        Err(failure) => failure_words(failure, feed, title),
        Ok(crate::broadcast::studio::StudioReply::Operations { results, .. }) => {
            if let Some(failure) = results
                .iter()
                .find_map(|operation| operation.result.as_ref().err())
            {
                failure_words(failure, feed, title)
            } else if results.is_empty() {
                "No pending or live item had the old live values.".into()
            } else {
                "Studio completed the request.".into()
            }
        }
        _ => "Studio completed the request.".into(),
    };
    format!("{time}: {feed} — {title}. {action}: {outcome}")
}

#[cfg(test)]
mod show_tests {
    use super::*;
    use crate::broadcast::studio::{FeedGrant, LiveItem, LiveItemFields, LiveValue};
    use crate::view_models::show::{EventKind, EventSelectionInput, EventState};
    use crate::view_models::startup::StartupAvailability::{Available, Unavailable};

    fn event() -> EventSelectionInput {
        EventSelectionInput {
            show_feed_guid: Some("feed".into()),
            created_at: 0,
            last_checked_at: None,
            label: Some("Event".into()),
            event_id: "event".into(),
            endpoint: "https://relay.example".into(),
            token_path: String::new(),
            state: EventState::Live,
            token_file_missing: false,
            kind: EventKind::Created,
        }
    }

    fn item(status: &str, start: &str) -> LiveItem {
        LiveItem {
            guid: format!("{status}-{start}"),
            status: status.into(),
            fields: LiveItemFields {
                title: Some("Show title".into()),
                start: Some(start.into()),
                ..Default::default()
            },
            live_values: vec![
                LiveValue {
                    protocol: "socket.io".into(),
                    uri: crate::broadcast::live_value::live_value_uri(
                        &event().endpoint,
                        &event().event_id,
                    )
                    .unwrap(),
                },
                LiveValue {
                    protocol: "musicindex".into(),
                    uri: crate::broadcast::live_value::live_item_uri(
                        &event().endpoint,
                        &event().event_id,
                    )
                    .unwrap(),
                },
            ],
        }
    }

    fn settings() -> StudioSettingsVm {
        StudioSettingsVm {
            connection: StudioConnectionState::Connected {
                host: "studio.example".into(),
                app_name: "HitIt".into(),
            },
            feeds: vec![FeedGrant {
                grant_id: 7,
                feed_guid: Some("feed".into()),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn adr_0123_information_state_reports_a_refused_status_change() {
        let mut vm = StudioShowVm {
            grant_id: Some(7),
            items: vec![item("pending", "2026-12-08T12:00:00Z")],
            ..Default::default()
        };
        let mut display = vm.display(&settings(), &event(), &[]).unwrap();
        assert!(display.information_ready);
        assert_eq!(display.information_state(), "Ready");
        display.information_error = Some("Studio refused the change.".into());
        assert_eq!(display.information_state(), "Not sent");
        assert!(display.information_ready);
        vm.items.clear();
        assert_eq!(
            vm.display(&settings(), &event(), &[])
                .unwrap()
                .information_state(),
            "Not ready"
        );
    }

    #[test]
    fn adr_0123_status_retry_keeps_its_item_and_survives_an_unsafe_key() {
        use crate::broadcast::studio::ShowStatus;
        let mut settings = settings();
        let event = event();
        let mut vm = StudioShowVm {
            grant_id: Some(7),
            items: vec![item("pending", "2026-12-08T12:00:00Z")],
            ..Default::default()
        };
        let change = vm
            .status_change(&settings, &event, ShowStatus::Live)
            .unwrap();
        let failure = StudioFailure::KeyFileNotSafe(UnsafeKeyFile {
            path: "/fixture/studio.key".into(),
            chmod_command: "chmod 0600 /fixture/studio.key".into(),
        });
        vm.record_status_result(&change, &Err(failure));
        vm.items = vec![item("pending", "2026-12-08T13:00:00Z")];
        settings.connection = StudioConnectionState::KeyFileNotSafe(UnsafeKeyFile {
            path: "/fixture/studio.key".into(),
            chmod_command: "chmod 0600 /fixture/studio.key".into(),
        });
        let display = vm.display(&settings, &event, &[]).unwrap();
        assert!(display.information_error.unwrap().contains("chmod 0600"));
        assert_eq!(
            display.information_actions,
            [(StudioShowAction::RetryStatus, Available)]
        );
        assert_eq!(vm.status_retry.as_ref().unwrap().0.guid, change.guid);
        let mut other = event;
        other.event_id = "other".into();
        assert!(vm.display(&settings, &other, &[]).is_none());
    }

    #[test]
    fn adr_0123_row_four_requires_live_event_and_current_item() {
        let settings = settings();
        let mut event = event();
        let mut vm = StudioShowVm {
            grant_id: Some(7),
            ..Default::default()
        };
        let display = vm.display(&settings, &event, &[]).unwrap();
        assert!(!display.information_ready);
        assert_eq!(
            display.information_actions,
            [(StudioShowAction::Prepare, Available)]
        );
        for status in ["pending", "live"] {
            vm.items = vec![item(status, "2026-12-08T12:00:00Z")];
            assert!(
                vm.display(&settings, &event, &[])
                    .unwrap()
                    .information_ready
            );
            let change = vm.status_change(
                &settings,
                &event,
                crate::broadcast::studio::ShowStatus::Live,
            );
            assert_eq!(change.is_some(), status == "pending");
            assert!(vm
                .status_change(
                    &settings,
                    &event,
                    crate::broadcast::studio::ShowStatus::Ended
                )
                .is_some());
            event.state = EventState::Unknown;
            assert!(
                !vm.display(&settings, &event, &[])
                    .unwrap()
                    .information_ready
            );
            event.state = EventState::Live;
        }
        vm.items[0].live_values.clear();
        assert!(
            !vm.display(&settings, &event, &[])
                .unwrap()
                .information_ready
        );
        assert!(vm
            .status_change(
                &settings,
                &event,
                crate::broadcast::studio::ShowStatus::Live
            )
            .is_none());
        event.show_feed_guid = None;
        assert!(vm
            .status_change(
                &settings,
                &event,
                crate::broadcast::studio::ShowStatus::Ended
            )
            .is_none());
    }

    #[test]
    fn adr_0123_t1_08_current_item_matches_both_values_and_orders_absolute_start_times() {
        let later = item("pending", "2026-12-08T12:00:00Z");
        let early = item("pending", "2026-12-08T12:30:00+01:00");
        let live = item("live", "2026-12-08T13:00:00Z");
        let ended = item("ended", "2026-12-08T10:00:00Z");
        let mut other = live.clone();
        other.live_values[1].uri.push_str("other");
        let items = vec![
            later.clone(),
            ended.clone(),
            early.clone(),
            other.clone(),
            live.clone(),
        ];
        assert_eq!(current_live_item(&items, &event()), Some(&live));
        let items = vec![later, ended.clone(), other.clone(), early.clone()];
        assert_eq!(current_live_item(&items, &event()), Some(&early));
        assert!(current_live_item(&[ended, other], &event()).is_none());
        let later_fraction = item("pending", "2026-12-08T12:00:00.2Z");
        let early_fraction = item("pending", "2026-12-08T12:00:00.1Z");
        assert_eq!(
            current_live_item(&[later_fraction, early_fraction.clone()], &event()),
            Some(&early_fraction)
        );
        let mut missing = live;
        missing.live_values.pop();
        assert!(current_live_item(&[missing], &event()).is_none());
    }

    #[test]
    fn adr_0123_t1_09_row_actions_and_all_item_actions_follow_status() {
        use StudioShowAction::{All, Delete, Edit, End, Prepare, Refresh, Start};
        let mut vm = StudioShowVm {
            grant_id: Some(7),
            read_at: Some(std::time::UNIX_EPOCH),
            ..Default::default()
        };
        let settings = settings();
        for (status, expected) in [
            ("", vec![Prepare, All, Refresh]),
            ("pending", vec![Edit, Start, Delete, All, Refresh]),
            ("live", vec![Edit, End, All, Refresh]),
        ] {
            vm.items = if status.is_empty() {
                vec![]
            } else {
                vec![item(status, "2026-12-08T12:00:00Z")]
            };
            let display = vm.display(&settings, &event(), &[event()]).unwrap();
            assert_eq!(
                display.actions,
                expected
                    .into_iter()
                    .map(|action| (action, Available))
                    .collect::<Vec<_>>()
            );
            assert_eq!(display.feed, "feed");
            assert!(display.read_time.contains("Studio live item list read at"));
        }
        vm.items = vec![
            item("pending", "2026-12-08T12:00:00Z"),
            item("live", "2026-12-08T12:00:00Z"),
            item("ended", "2026-12-08T12:00:00Z"),
        ];
        let display = vm.display(&settings, &event(), &[event()]).unwrap();
        assert_eq!(
            display
                .items
                .iter()
                .map(|item| item.actions.clone())
                .collect::<Vec<_>>(),
            vec![
                vec![(Edit, Available), (Delete, Available)],
                vec![(Edit, Available)],
                vec![(Delete, Available)]
            ]
        );
        let mut busy = settings.clone();
        busy.running = true;
        assert!(vm
            .display(&busy, &event(), &[])
            .unwrap()
            .actions
            .iter()
            .all(|(_, availability)| *availability == Unavailable));
        assert!(vm
            .display(&StudioSettingsVm::default(), &event(), &[])
            .is_none());
        let mut no_feed = event();
        no_feed.show_feed_guid = None;
        assert!(vm
            .display(&settings, &no_feed, &[])
            .unwrap()
            .feed_guid
            .is_none());
        let mut removed = settings;
        removed.feeds.clear();
        let display = vm.display(&removed, &event(), &[]).unwrap();
        assert_eq!(
            display.refusal.as_deref(),
            Some("Studio does not let HitIt manage feed now.")
        );
        assert!(display
            .actions
            .iter()
            .all(|(_, availability)| *availability == Unavailable));
        vm.items[0].live_values.clear();
        assert_eq!(
            vm.display(&busy, &event(), &[]).unwrap().items[0].event,
            "Not for this event"
        );
    }
}
