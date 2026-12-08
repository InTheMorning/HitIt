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
        "live_item_invalid" | "app_code_invalid" | "app_code_used" | "clock_wrong"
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
            .map(|feed| {
                format!(
                    "{} — {}",
                    feed.feed_title.as_deref().unwrap_or("Untitled feed"),
                    feed.live_value_origin
                )
            })
            .collect()
    }

    pub(crate) fn begin_pairing(
        &mut self,
        text: &str,
        connect_again: bool,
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
        assert!(vm.begin_pairing("  ", false).is_none());
        assert!(vm.pairing_required.is_missing("  "));
        assert!(vm.pairing_error.is_none());
        let text = "https://studio.example#pair=SECRET";
        assert!(vm.begin_pairing(text, false).is_none());
        assert!(!vm.running);
        let expected = failure_words(
            &crate::broadcast::studio::PairingText::parse(text).unwrap_err(),
            "",
            "",
        );
        assert_eq!(vm.pairing_error, Some(expected));
        assert!(!format!("{vm:?}").contains("SECRET"));
        assert!(matches!(
            vm.begin_pairing("https://studio.example#pair=K7M2-Q9XD", true),
            Some(StudioCommand::Pair {
                connect_again: true,
                ..
            })
        ));
        assert!(vm.running);
        assert!(vm
            .begin_pairing("https://studio.example#pair=K7M2-Q9XD", false)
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
