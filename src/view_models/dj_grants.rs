//! Station grant display state (ADR 0127 Decision 5).

#![warn(clippy::pedantic)]

use chrono::Local;

use crate::broadcast::publisher_grants::{GrantDuration, GrantList, IssuedGrant};
use crate::broadcast::publisher_targets::{PublisherTargetCommandError, PublisherTargetList};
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
            Self::FourHours => "4 hours",
            Self::EightHours => "8 hours",
            Self::OneDay => "24 hours",
            Self::OneWeek => "7 days",
            Self::None => "No end time",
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
        FormFieldLabel::required("Label", "Enter a label.")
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
    pub(crate) issued: String,
    pub(crate) expires: String,
    pub(crate) revoke_enabled: bool,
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
            Err(error) => TargetState::Failed(error.to_string()),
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
                expires: row.expires_at.map_or_else(
                    || "no end time".into(),
                    |time| {
                        time.with_timezone(&Local)
                            .format("%Y-%m-%d %H:%M")
                            .to_string()
                    },
                ),
                revoke_enabled: !self.working,
            })
            .collect();
    }

    pub(crate) fn issued(&mut self, grant: IssuedGrant) {
        self.issued_path = Some(grant.token_file);
        self.result = Some((
            format!("The publisher issued grant {}.", grant.label),
            false,
        ));
        self.form = None;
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
        assert_eq!(display.grants[0].expires, "no end time");
        assert_eq!(
            display.grants[1].expires,
            time.with_timezone(&Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        );
        assert_eq!(display.grants[0].issued, display.grants[1].expires);
        assert!(!display.issue_enabled());
        assert!(display.grants.iter().all(|row| !row.revoke_enabled));
        display.set_working(false);
        assert!(display.issue_enabled());
        assert!(display.grants.iter().all(|row| row.revoke_enabled));
    }
}
