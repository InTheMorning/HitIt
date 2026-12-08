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
        "live_item_invalid" => refusal.message.clone(),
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
