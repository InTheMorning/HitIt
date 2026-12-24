//! Monitor state, command availability and header roles (ADR 0068, ADR 0124 Decision 5).

use crate::audition_owner::{AuditionSnapshot, AuditionState};
use crate::localization::label;
use crate::view_models::startup::StartupAvailability;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuditionAction {
    Start,
    Pause,
    Resume,
    Seek,
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderButtonStyle {
    Filled {
        fill: HeaderColor,
        label: HeaderColor,
    },
    Neutral,
}

/// Named design tokens without a renderer type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeaderColor {
    Text,
    Background,
}

#[derive(Clone, Debug)]
pub struct AuditionActionDisplay {
    pub action: AuditionAction,
    pub label: &'static str,
    pub a11y_label: &'static str,
    pub availability: StartupAvailability,
}

#[derive(Clone, Debug, Default)]
pub struct AuditionVm {
    pub snapshot: AuditionSnapshot,
    pub unavailable_reason: Option<String>,
}

impl AuditionVm {
    #[must_use]
    pub fn unavailable(reason: String) -> Self {
        Self {
            unavailable_reason: Some(reason),
            ..Self::default()
        }
    }

    /// Rejects a snapshot from an earlier audition.
    pub fn apply(&mut self, snapshot: AuditionSnapshot) {
        if snapshot.generation >= self.snapshot.generation {
            self.snapshot = snapshot;
        }
    }

    #[must_use]
    pub fn simulation_label(&self) -> Option<&'static str> {
        self.snapshot
            .simulation
            .then_some(label("show-audition-simulation"))
    }

    #[must_use]
    pub fn state_label(&self) -> &str {
        if let Some(reason) = &self.unavailable_reason {
            return reason;
        }
        match &self.snapshot.state {
            AuditionState::Idle => label("show-audition-stopped"),
            AuditionState::Starting => label("show-audition-starting"),
            AuditionState::Playing => {
                if self.snapshot.simulation {
                    label("show-audition-simulation-playing")
                } else {
                    label("show-audition-playing")
                }
            }
            AuditionState::Paused => {
                if self.snapshot.simulation {
                    label("show-audition-simulation-paused")
                } else {
                    label("show-audition-paused")
                }
            }
            AuditionState::Failed(reason) => reason,
        }
    }

    #[must_use]
    pub fn action(&self, action: AuditionAction) -> AuditionActionDisplay {
        let active = matches!(
            self.snapshot.state,
            AuditionState::Starting | AuditionState::Playing | AuditionState::Paused
        );
        let (label, a11y_label, available) = match action {
            AuditionAction::Start => (
                label("show-audition-start"),
                label("show-audition-start-accessible"),
                true,
            ),
            AuditionAction::Pause => (
                label("playlist-player-pause"),
                label("show-audition-pause-accessible"),
                self.snapshot.state == AuditionState::Playing,
            ),
            AuditionAction::Resume => (
                label("playlist-player-resume"),
                label("show-audition-resume-accessible"),
                self.snapshot.state == AuditionState::Paused,
            ),
            AuditionAction::Seek => (
                label("show-audition-seek"),
                label("show-audition-seek-accessible"),
                matches!(
                    self.snapshot.state,
                    AuditionState::Playing | AuditionState::Paused
                ),
            ),
            AuditionAction::Stop => (
                label("playlist-player-stop"),
                label("show-audition-stop-accessible"),
                active,
            ),
        };
        AuditionActionDisplay {
            action,
            label,
            a11y_label,
            availability: if available && self.unavailable_reason.is_none() {
                StartupAvailability::Available
            } else {
                StartupAvailability::Unavailable
            },
        }
    }

    /// Only the audition action has the filled role in a header with a glow.
    #[must_use]
    pub fn header_style(action: Option<AuditionAction>, glow: bool) -> HeaderButtonStyle {
        if glow && action == Some(AuditionAction::Start) {
            HeaderButtonStyle::Filled {
                fill: HeaderColor::Text,
                label: HeaderColor::Background,
            }
        } else {
            HeaderButtonStyle::Neutral
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr_0124_decision_5_only_audition_has_the_filled_header_role() {
        assert_eq!(
            AuditionVm::header_style(Some(AuditionAction::Start), true),
            HeaderButtonStyle::Filled {
                fill: HeaderColor::Text,
                label: HeaderColor::Background
            }
        );
        for action in [
            None,
            Some(AuditionAction::Pause),
            Some(AuditionAction::Resume),
            Some(AuditionAction::Seek),
            Some(AuditionAction::Stop),
        ] {
            assert_eq!(
                AuditionVm::header_style(action, true),
                HeaderButtonStyle::Neutral
            );
        }
        assert_eq!(
            AuditionVm::default().action(AuditionAction::Start).label,
            "Audition"
        );
    }

    #[test]
    fn adr_0068_old_audition_snapshot_cannot_replace_the_current_state() {
        let mut vm = AuditionVm::default();
        vm.apply(AuditionSnapshot {
            generation: 3,
            state: AuditionState::Playing,
            simulation: true,
            ..AuditionSnapshot::default()
        });
        vm.apply(AuditionSnapshot {
            generation: 2,
            state: AuditionState::Idle,
            ..AuditionSnapshot::default()
        });
        assert_eq!(vm.snapshot.state, AuditionState::Playing);
        assert_eq!(vm.state_label(), "Audition simulation playing");
        assert_eq!(
            vm.simulation_label(),
            Some("Audition simulation (no audio)")
        );
        assert_eq!(
            vm.action(AuditionAction::Pause).availability,
            StartupAvailability::Available
        );
        assert_eq!(
            vm.action(AuditionAction::Resume).availability,
            StartupAvailability::Unavailable
        );
    }
}
