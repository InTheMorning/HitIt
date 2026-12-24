//! Station grant display state (ADR 0127 Decision 5).

#![warn(clippy::pedantic)]

use chrono::Local;

use crate::broadcast::publisher_grants::{GrantDuration, GrantList, IssuedGrant};
use crate::broadcast::publisher_targets::{PublisherTargetCommandError, PublisherTargetList};
use crate::localization::{label, message};
use crate::view_models::form_field::FormFieldLabel;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum EndTime {
    #[default]
    FourHours,
    EightHours,
    OneDay,
    OneWeek,
    None,
}

impl EndTime {
    pub(crate) const ALL: [Self; 5] = [
        Self::FourHours,
        Self::EightHours,
        Self::OneDay,
        Self::OneWeek,
        Self::None,
    ];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::FourHours => label("settings-dj-grants-duration-four-hours"),
            Self::EightHours => label("settings-dj-grants-duration-eight-hours"),
            Self::OneDay => label("settings-dj-grants-duration-one-day"),
            Self::OneWeek => label("settings-dj-grants-duration-one-week"),
            Self::None => label("settings-dj-grants-duration-no-end-time"),
        }
    }

    pub(crate) fn duration(self) -> Option<GrantDuration> {
        let seconds = match self {
            Self::FourHours => 14_400,
            Self::EightHours => 28_800,
            Self::OneDay => 86_400,
            Self::OneWeek => 604_800,
            Self::None => return None,
        };
        Some(
            GrantDuration::new(seconds)
                .expect("the fixed grant durations are within the publisher limits"),
        )
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct IssueForm {
    pub(crate) end: EndTime,
    pub(crate) touched: bool,
}

impl IssueForm {
    pub(crate) fn label() -> FormFieldLabel {
        FormFieldLabel::required(
            label("settings-dj-grants-label"),
            label("settings-dj-grants-label-required"),
        )
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum TargetState {
    Loading,
    Failed(String),
    Empty,
    Ready {
        names: Vec<String>,
        selected: String,
    },
}

#[derive(Clone, Debug)]
pub(crate) struct GrantDisplay {
    pub(crate) id: String,
    pub(crate) label: String,
    issued: String,
    expires: Option<String>,
    pub(crate) revoke_enabled: bool,
}

impl GrantDisplay {
    pub(crate) fn times(&self) -> String {
        match &self.expires {
            Some(expires) => message(
                "settings-dj-grants-row-times",
                &[
                    ("issued", self.issued.as_str().into()),
                    ("expires", expires.as_str().into()),
                ],
            ),
            None => message(
                "settings-dj-grants-row-times-no-end",
                &[("issued", self.issued.as_str().into())],
            ),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct DjGrantsDisplay {
    pub(crate) targets: TargetState,
    pub(crate) grants: Vec<GrantDisplay>,
    pub(crate) working: bool,
    pub(crate) result: Option<(String, bool)>,
    pub(crate) issued_path: Option<String>,
    pub(crate) form: Option<IssueForm>,
}

impl Default for DjGrantsDisplay {
    fn default() -> Self {
        Self {
            targets: TargetState::Loading,
            grants: Vec::new(),
            working: true,
            result: None,
            issued_path: None,
            form: None,
        }
    }
}

impl DjGrantsDisplay {
    pub(crate) fn target(&self) -> Option<&str> {
        match &self.targets {
            TargetState::Ready { selected, .. } => Some(selected),
            _ => None,
        }
    }

    pub(crate) fn targets_finished(
        &mut self,
        result: Result<PublisherTargetList, PublisherTargetCommandError>,
    ) {
        self.set_working(false);
        self.targets = match result {
            Err(error) => TargetState::Failed(match error {
                PublisherTargetCommandError::NotReachable => {
                    label("settings-dj-grants-target-unreachable").into()
                }
                PublisherTargetCommandError::CommandsUnavailable => {
                    label("settings-dj-grants-target-commands-unavailable").into()
                }
                error => error.to_string(),
            }),
            Ok(list) if list.targets.is_empty() => TargetState::Empty,
            Ok(list) => TargetState::Ready {
                selected: list.targets[0].name.clone(),
                names: list.targets.into_iter().map(|target| target.name).collect(),
            },
        };
    }

    pub(crate) fn issue_enabled(&self) -> bool {
        !self.working && self.target().is_some()
    }

    pub(crate) fn set_working(&mut self, working: bool) {
        self.working = working;
        for row in &mut self.grants {
            row.revoke_enabled = !working;
        }
    }

    pub(crate) fn listed(&mut self, list: GrantList) {
        self.grants = list
            .grants
            .into_iter()
            .map(|row| GrantDisplay {
                id: row.grant_id,
                label: row.label,
                issued: row
                    .issued_at
                    .with_timezone(&Local)
                    .format("%Y-%m-%d %H:%M")
                    .to_string(),
                expires: row.expires_at.map(|time| {
                    time.with_timezone(&Local)
                        .format("%Y-%m-%d %H:%M")
                        .to_string()
                }),
                revoke_enabled: !self.working,
            })
            .collect();
    }

    pub(crate) fn issued(&mut self, grant: IssuedGrant) {
        self.issued_path = Some(grant.token_file);
        self.result = Some((
            message(
                "settings-dj-grants-issued",
                &[("label", grant.label.into())],
            ),
            false,
        ));
        self.form = None;
    }

    pub(crate) fn revoked(&mut self, grant_id: &str) {
        let label = self
            .grants
            .iter()
            .find(|row| row.id == grant_id)
            .map_or(grant_id, |row| row.label.as_str());
        self.result = Some((
            message("settings-dj-grants-revoked", &[("label", label.into())]),
            false,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::broadcast::publisher_grants::GrantRow;
    use chrono::{TimeZone, Utc};

    #[test]
    fn adr_0127_end_time_defaults_and_durations() {
        assert_eq!(IssueForm::default().end, EndTime::FourHours);
        assert_eq!(
            EndTime::ALL.map(|end| end.duration().map(GrantDuration::seconds)),
            [
                Some(14_400),
                Some(28_800),
                Some(86_400),
                Some(604_800),
                None
            ]
        );
    }

    #[test]
    fn adr_0162_grant_row_times_cover_both_end_time_forms() {
        let issued = "2026-12-15 17:40";
        let expires = "2026-12-15 21:40";
        let mut row = GrantDisplay {
            id: "dj".into(),
            label: "DJ".into(),
            issued: issued.into(),
            expires: None,
            revoke_enabled: true,
        };
        assert_eq!(
            row.times(),
            "Issued: 2026-12-15 17:40 · End time: no end time"
        );
        row.expires = Some(expires.into());
        assert_eq!(
            row.times(),
            "Issued: 2026-12-15 17:40 · End time: 2026-12-15 21:40"
        );
    }

    #[test]
    fn adr_0127_rows_use_local_time_and_disable_mutations_during_commands() {
        let time = Utc.with_ymd_and_hms(2026, 12, 15, 22, 40, 0).unwrap();
        let mut display = DjGrantsDisplay {
            targets: TargetState::Ready {
                names: vec!["station".into()],
                selected: "station".into(),
            },
            ..DjGrantsDisplay::default()
        };
        display.listed(GrantList {
            target: "station".into(),
            event_id: "event".into(),
            grants: vec![
                GrantRow {
                    grant_id: "dj".into(),
                    label: "DJ".into(),
                    issued_at: time,
                    expires_at: None,
                },
                GrantRow {
                    grant_id: "later".into(),
                    label: "Later".into(),
                    issued_at: time,
                    expires_at: Some(time),
                },
            ],
        });
        let local_time = time.with_timezone(&Local).format("%Y-%m-%d %H:%M");
        assert_eq!(
            display.grants[0].times(),
            format!("Issued: {local_time} · End time: no end time")
        );
        assert_eq!(
            display.grants[1].times(),
            format!("Issued: {local_time} · End time: {local_time}")
        );
        assert!(!display.issue_enabled());
        assert!(display.grants.iter().all(|row| !row.revoke_enabled));
        display.set_working(false);
        assert!(display.issue_enabled());
        assert!(display.grants.iter().all(|row| row.revoke_enabled));
    }
}
