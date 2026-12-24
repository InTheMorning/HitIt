//! Show surface display contract.
//!
//! ADR 0060 mounts `Show` beside the curation and settings sections. This
//! module wraps the existing Queue/Now Playing projection with page-level
//! show state while keeping renderer and playback handles out of the view
//! model layer.
//! ADR 0070 gives an open log priority over card height under space pressure.

#![warn(clippy::pedantic)]

mod event_report;
pub mod studio;
pub(crate) mod studio_edit;
pub(crate) use event_report::{EventCheckResponse, EventReportOperation};

use std::collections::HashMap;
use std::time::Instant;

use crate::application::queries::broadcast::BroadcastReadinessSummary;
use crate::broadcast::{
    control::ServiceState,
    encoder::{AudioSignalState, EncoderState, ListenerCount, RecordingState},
    live_value::{live_item_uri, live_value_uri},
};
use crate::config::ProducerKind;
use crate::localization::{label as tr_label, message as tr_message};
use crate::runtime::{broadcast_service_watch, BroadcastReadinessSnapshot};
use crate::view_models::form_field::FormFieldLabel;
use crate::view_models::format::fmt_duration;
use crate::view_models::queue_now_playing::{
    QueueNowPlayingPageVm, QueueRowDisplay, TransportState,
};

pub(crate) const PUBLISHER_LOG_LINE_COUNT: usize = 50;

pub(crate) use crate::application::capability_recovery::{
    PublisherServiceOperation, StreamEncoderOperation,
};

/// Gives the reason that a Show Play does not start, or `None` when it may start.
///
/// The `null` driver plays no sound, so the Show does not start with it (ADR 0104
/// Decision 2). The Show state does not become "Starting" in that case.
#[must_use]
pub(crate) const fn show_play_refusal(driver_is_live: bool) -> Option<&'static str> {
    if driver_is_live {
        None
    } else {
        Some(crate::view_models::audio_setup::NO_SOUND_REASON)
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum ShowCommandTarget {
    Service(PublisherServiceRole),
    Stream,
}

/// Identity of one press; obsolete completions cannot release a later press.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ShowCommandId {
    target: ShowCommandTarget,
    sequence: u64,
}

#[derive(Clone, Copy, Debug)]
enum ShowCommandIntent {
    Service(PublisherServiceRole, PublisherServiceOperation),
    Stream(StreamEncoderOperation),
}

impl ShowCommandIntent {
    fn target(self) -> ShowCommandTarget {
        match self {
            Self::Service(role, _) => ShowCommandTarget::Service(role),
            Self::Stream(_) => ShowCommandTarget::Stream,
        }
    }

    fn resolved_by(
        self,
        snapshot: &broadcast_service_watch::BroadcastServiceWatchSnapshot,
    ) -> bool {
        match self {
            Self::Service(role, operation) => snapshot
                .units
                .iter()
                .find(|unit| unit.role == role)
                .is_some_and(|unit| match unit.state {
                    ServiceState::Failed { .. }
                    | ServiceState::NotInstalled
                    | ServiceState::ProgramNotInstalled
                    | ServiceState::NotReachable => true,
                    ServiceState::Active => operation != PublisherServiceOperation::Stop,
                    ServiceState::Inactive => operation != PublisherServiceOperation::Start,
                    ServiceState::Starting | ServiceState::Stopping | ServiceState::Unknown => {
                        false
                    }
                }),
            Self::Stream(operation) => match snapshot.encoder.status.state {
                EncoderState::Connected => operation == StreamEncoderOperation::Connect,
                EncoderState::Disconnected => operation == StreamEncoderOperation::Disconnect,
                EncoderState::NotInstalled | EncoderState::NotReachable => true,
                EncoderState::Connecting | EncoderState::Unknown => false,
            },
        }
    }
}

#[derive(Debug)]
struct ShowCommandProgress {
    id: ShowCommandId,
    intent: ShowCommandIntent,
    /// None means the command still owns its controls. Only its result releases ownership.
    returned_at: Option<Instant>,
    last_read_started_at: Option<Instant>,
    fresh_samples: u8,
}

/// Retained command ownership and observation release policy for Show (ADR 0113).
#[derive(Debug, Default)]
pub(crate) struct ShowCommandState {
    next_sequence: u64,
    progress: HashMap<ShowCommandTarget, ShowCommandProgress>,
}

impl ShowCommandState {
    pub(crate) fn intent(&self, id: ShowCommandId) -> Option<(Option<PublisherServiceRole>, bool)> {
        self.progress.get(&id.target).and_then(|progress| {
            (progress.id == id).then_some(match progress.intent {
                ShowCommandIntent::Service(role, operation) => {
                    (Some(role), operation == PublisherServiceOperation::Start)
                }
                ShowCommandIntent::Stream(operation) => {
                    (None, operation == StreamEncoderOperation::Connect)
                }
            })
        })
    }
    pub(crate) fn repair_blocked(&self) -> Vec<crate::application::capability::Dependency> {
        use crate::application::capability::Dependency;
        let mut blocked = Vec::new();
        if self
            .progress
            .keys()
            .any(|target| matches!(target, ShowCommandTarget::Service(_)))
        {
            blocked.push(Dependency::Publisher);
        }
        if self.progress.contains_key(&ShowCommandTarget::Stream) {
            blocked.push(Dependency::Encoder);
        }
        blocked
    }

    /// Begin one service operation, rejecting another operation on the same role.
    pub(crate) fn begin_service(
        &mut self,
        role: PublisherServiceRole,
        operation: PublisherServiceOperation,
    ) -> Option<ShowCommandId> {
        self.begin(ShowCommandIntent::Service(role, operation))
    }

    /// Begin one stream operation, rejecting another operation on the stream.
    pub(crate) fn begin_stream(
        &mut self,
        operation: StreamEncoderOperation,
    ) -> Option<ShowCommandId> {
        self.begin(ShowCommandIntent::Stream(operation))
    }

    fn begin(&mut self, intent: ShowCommandIntent) -> Option<ShowCommandId> {
        let target = intent.target();
        if self.progress.contains_key(&target) {
            return None;
        }
        self.next_sequence = self.next_sequence.checked_add(1)?;
        let id = ShowCommandId {
            target,
            sequence: self.next_sequence,
        };
        self.progress.insert(
            target,
            ShowCommandProgress {
                id,
                intent,
                returned_at: None,
                last_read_started_at: None,
                fresh_samples: 0,
            },
        );
        Some(id)
    }

    /// Apply only the matching result. Success waits for readback; failure restores observed state.
    pub(crate) fn complete(
        &mut self,
        id: ShowCommandId,
        returned_at: Instant,
        succeeded: bool,
    ) -> bool {
        let Some(progress) = self.progress.get_mut(&id.target) else {
            return false;
        };
        if progress.id != id || progress.returned_at.is_some() {
            return false;
        }
        if succeeded {
            progress.returned_at = Some(returned_at);
        } else {
            self.progress.remove(&id.target);
        }
        true
    }

    /// Reconcile a watch delivery once; projection alone must not count as another sample.
    ///
    /// Returns `true` when a command's progress changed, which is the only
    /// visible effect of this call (ADR 0113).
    pub(crate) fn observe(
        &mut self,
        snapshot: &broadcast_service_watch::BroadcastServiceWatchSnapshot,
    ) -> bool {
        const MAX_FRESH_SAMPLES: u8 = 3;
        let before = self.progress.len();
        self.progress.retain(|_, progress| {
            let Some(returned_at) = progress.returned_at else {
                return true;
            };
            if snapshot.read_started_at <= returned_at
                || progress
                    .last_read_started_at
                    .is_some_and(|last| snapshot.read_started_at <= last)
            {
                return true;
            }
            progress.last_read_started_at = Some(snapshot.read_started_at);
            progress.fresh_samples += 1;
            !progress.intent.resolved_by(snapshot) && progress.fresh_samples < MAX_FRESH_SAMPLES
        });
        before != self.progress.len()
    }

    /// Whether a command still waits for its result or for fresh confirming reads (ADR 0113).
    #[must_use]
    pub(crate) fn has_waiting(&self) -> bool {
        !self.progress.is_empty()
    }

    /// Invalidate the old host's commands without reusing their sequence numbers.
    pub(crate) fn clear(&mut self) {
        self.progress.clear();
    }
}

/// Pace the broadcast service watch should read at (ADR 0113).
///
/// The Show section wants a fast view. Each other section wants a slow
/// read, unless one of its commands still waits for its result.
#[must_use]
pub(crate) fn broadcast_service_watch_pace(
    show_is_open: bool,
    commands: &ShowCommandState,
) -> broadcast_service_watch::BroadcastServiceWatchPace {
    if show_is_open || commands.has_waiting() {
        broadcast_service_watch::BroadcastServiceWatchPace::Viewed
    } else {
        broadcast_service_watch::BroadcastServiceWatchPace::Background
    }
}

/// Whether a service-watch snapshot changed what the Show page would show (ADR 0113).
///
/// A changed read time alone is not a reason to redraw. The caller passes
/// the result of `ShowCommandState::observe` and whether it started a
/// publisher or producer log read; this combines those with a comparison of
/// the observed unit and encoder state.
#[must_use]
pub(crate) fn broadcast_service_snapshot_redraw(
    previous: Option<&broadcast_service_watch::BroadcastServiceWatchSnapshot>,
    next: &broadcast_service_watch::BroadcastServiceWatchSnapshot,
    command_progress_changed: bool,
    log_read_started: bool,
) -> bool {
    let observed_state_changed = previous.is_none_or(|stored| {
        stored.units != next.units
            || stored.encoder != next.encoder
            || stored.instances != next.instances
    });
    observed_state_changed || command_progress_changed || log_read_started
}

/// Display-ready empty state for an idle show surface.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ShowEmptyStateDisplay {
    /// Stable element identifier for the empty state.
    pub(crate) id: &'static str,
    /// Primary empty-state label.
    pub(crate) title: &'static str,
    /// Secondary empty-state label. `None` gives no second line.
    pub(crate) subtitle: Option<&'static str>,
}

/// One playlist row of the empty Show page (ADR 0106 Decision 4). The rows
/// come in the Curator Order of My playlists.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ShowPlaylistRowDisplay {
    /// The playlist that the row action loads.
    pub(crate) playlist_id: i64,
    /// Stable element identifier of the row.
    pub(crate) element_id: String,
    /// The playlist name.
    pub(crate) name: String,
    /// The track count line, for example "3 tracks".
    pub(crate) track_count_label: String,
    /// The label of the row action.
    pub(crate) action_label: &'static str,
    /// The accessible label of the row action.
    pub(crate) action_a11y_label: String,
}

/// Display-ready now-playing summary for the show header.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ShowNowPlayingDisplay {
    /// Primary listener-facing track title.
    pub(crate) title: String,
    /// Optional listener-facing artist label.
    pub(crate) artist: Option<String>,
    /// Optional duration label projected by the queue view model.
    pub(crate) duration_label: Option<String>,
    /// Accessibility label summarizing the now-playing track.
    pub(crate) a11y_label: String,
}

/// Display-ready Source section for the `Show` screen mount.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SourceSectionDisplay {
    /// Stable section title.
    pub(crate) title: &'static str,
    /// Selected host summary.
    pub(crate) summary: String,
    /// Curator-facing host name.
    pub(crate) host_name: String,
    /// Host reachability display.
    pub(crate) reachability: SourceReachabilityDisplay,
    /// Payment-route readiness for the cue or Library.
    pub(crate) readiness: Option<SourceReadinessDisplay>,
    /// Player and show instance setting (ADR 0111 Decision 6). The on-air projection sets it.
    pub(crate) player: Option<ShowPlayerDisplay>,
}

/// Display-ready player and show instance setting (ADR 0111 Decisions 4 and 6).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ShowPlayerDisplay {
    /// Selected player.
    pub(crate) player: ShowPlayer,
    /// The private instance and each show instance, in config order.
    pub(crate) options: Vec<ShowInstanceOption>,
    /// One line about the selected instance.
    pub(crate) instance_text: String,
    /// Line for the Mixxx player about the track data.
    pub(crate) mixxx_note: Option<&'static str>,
    /// Why a refused action on the private instance is not available.
    pub(crate) refusal: Option<String>,
}

/// One instance that the operator can select (ADR 0111 Decision 6).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ShowInstanceOption {
    /// Instance name.
    pub(crate) name: String,
    /// The private instance. It is listed to show why it is refused.
    pub(crate) private: bool,
    /// The selected instance.
    pub(crate) selected: bool,
}

impl ShowPlayerDisplay {
    fn from_facts(facts: &ShowPlayerFacts<'_>) -> Self {
        let selected_name = match facts.selected {
            SelectedInstance::None => None,
            SelectedInstance::Private(name) | SelectedInstance::Show(name) => Some(name),
        };
        let mut options = vec![ShowInstanceOption {
            name: facts.private_instance.to_owned(),
            private: true,
            selected: matches!(facts.selected, SelectedInstance::Private(_)),
        }];
        options.extend(facts.instances.iter().map(|name| ShowInstanceOption {
            name: name.clone(),
            private: false,
            selected: selected_name == Some(name.as_str()),
        }));
        let station = facts.producer == ProducerKind::Liquidsoap;
        let refusal = if station {
            // ADR 0112 Decision 3: Attach, Detach and Go on air are not available on a station.
            Some(format!(
                "ADR 0112 Decision 3: {} is a station instance. Attach, Detach and Go on air are \
                 not available on a station host.",
                facts.private_instance
            ))
        } else if matches!(facts.selected, SelectedInstance::Private(_)) {
            Some(format!(
                "ADR 0111 Decision 4: Attach, Detach, Start, Stop, Reset and Go on air are not \
                 available on the private instance {}. Select a show instance.",
                facts.private_instance
            ))
        } else if facts.player == ShowPlayer::HitIt {
            facts.drop_folder_problem.map(str::to_owned)
        } else {
            None
        };
        let instance_text = match facts.selected {
            _ if station => tr_message(
                "show-instance-station-selection",
                &[("instance", facts.private_instance.into())],
            ),
            SelectedInstance::None => tr_label("show-instance-none").to_owned(),
            SelectedInstance::Private(name) => tr_message(
                "show-instance-private-selection",
                &[("instance", name.into())],
            ),
            SelectedInstance::Show(name) => {
                tr_message("show-instance-show-selection", &[("instance", name.into())])
            }
        };
        Self {
            player: facts.player,
            options,
            instance_text,
            mixxx_note: (facts.player == ShowPlayer::Mixxx)
                .then_some(tr_label("show-instance-mixxx-track-data")),
            refusal,
        }
    }
}

/// Display-ready host reachability state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SourceReachabilityDisplay {
    /// Stable reachability kind.
    pub(crate) state: SourceReachabilityState,
    /// Curator-facing label.
    pub(crate) label: &'static str,
    /// Curator-facing detail.
    pub(crate) detail: &'static str,
}

/// Stable host reachability state for the Source section.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SourceReachabilityState {
    /// The selected host accepted at least one broadcast service read.
    Reachable,
    /// The selected host did not answer the SSH transport.
    NotReachable,
    /// No service read has established host reachability yet.
    Unknown,
}

/// Source readiness for the cue or Library (ADR 0107 task 002).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SourceReadinessDisplay {
    /// Stable row identifier.
    pub(crate) id: &'static str,
    /// Curator-facing count label.
    pub(crate) count_label: String,
    /// Curator-facing detail.
    pub(crate) detail: String,
    /// Stable readiness state.
    pub(crate) state: SourceReadinessState,
    /// Action that opens the Music readiness list.
    pub(crate) action: SourceReadinessActionDisplay,
}

/// Stable readiness state for the cue or Library.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SourceReadinessState {
    /// Readiness scan is pending.
    Checking,
    /// No tracks are present in the selected source.
    Empty,
    /// Each track in the selected source is ready.
    Ready,
    /// Some scanned tracks need routes or files.
    NeedsAttention,
    /// The readiness scan failed.
    Failed,
}

/// Typed availability for the Source readiness action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SourceReadinessActionAvailability {
    /// The action can be run.
    Available,
    /// The action is visible but unavailable in this state.
    Unavailable,
}

impl SourceReadinessActionAvailability {
    #[must_use]
    pub(crate) const fn disabled(self) -> bool {
        matches!(self, Self::Unavailable)
    }
}

/// Display-ready action state for opening readiness problems in Music.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct SourceReadinessActionDisplay {
    /// Stable element identifier.
    pub(crate) id: &'static str,
    /// Visible action label.
    pub(crate) label: &'static str,
    /// Accessibility label for the action.
    pub(crate) a11y_label: String,
    /// Typed action availability.
    pub(crate) availability: SourceReadinessActionAvailability,
}

impl SourceReadinessActionDisplay {
    #[must_use]
    pub(crate) const fn disabled(&self) -> bool {
        self.availability.disabled()
    }
}

impl SourceReachabilityState {
    fn display(self) -> SourceReachabilityDisplay {
        match self {
            Self::Reachable => SourceReachabilityDisplay {
                state: self,
                label: tr_label("show-source-reachable"),
                detail: tr_label("show-source-reachable-detail"),
            },
            Self::NotReachable => SourceReachabilityDisplay {
                state: self,
                label: tr_label("show-source-not-reachable"),
                detail: tr_label("show-source-not-reachable-detail"),
            },
            Self::Unknown => SourceReachabilityDisplay {
                state: self,
                label: tr_label("show-source-unknown"),
                detail: tr_label("show-source-unknown-detail"),
            },
        }
    }
}

/// Role of one publisher-side service in the show surface.
pub(crate) type PublisherServiceRole = broadcast_service_watch::BroadcastServiceRole;

/// One command in the ordered Go on air sequence (ADR 0105).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum OnAirStep {
    StartService(PublisherServiceRole),
    AttachEvent,
    ConnectStream,
    StartStudioLiveItem,
    PlayCue,
    /// Mixxx show: stop the private producer and start the show producer (ADR 0111 Decision 6).
    SwitchProducer,
    /// Mixxx show: check the event of the show instance (ADR 0111 Decision 6).
    CheckEvent,
    /// Mixxx show: start the recording of the encoder (ADR 0111 Decision 6).
    StartRecording,
}

/// The player of a show (ADR 0111 Decision 6). `HitIt` is the default.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ShowPlayer {
    /// `HitIt` plays the Show cue.
    #[default]
    HitIt,
    /// The operator plays the tracks in Mixxx.
    Mixxx,
}

impl ShowPlayer {
    /// Operator-facing name.
    #[must_use]
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::HitIt => "HitIt",
            Self::Mixxx => "Mixxx",
        }
    }
}

/// The show instance that the Show page uses (ADR 0111 Decision 6).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum SelectedInstance<'a> {
    /// No instance is selected.
    #[default]
    None,
    /// The private instance. Attach, Detach and the show are refused (ADR 0111 Decision 4).
    Private(&'a str),
    /// A show instance.
    Show(&'a str),
}

/// Player and instance facts of the Show page (ADR 0111 Decision 6).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ShowPlayerFacts<'a> {
    pub(crate) player: ShowPlayer,
    pub(crate) selected: SelectedInstance<'a>,
    /// Name of the private instance, for the texts of the page.
    pub(crate) private_instance: &'a str,
    /// Names of the show instances of the host.
    pub(crate) instances: &'a [String],
    /// Why a show instance has no drop folder for the player `HitIt`, for example an SSH host.
    pub(crate) drop_folder_problem: Option<&'a str>,
    /// Producer kind of the selected host (ADR 0112 Decision 1).
    pub(crate) producer: ProducerKind,
    /// The selected event is the event of a station target (ADR 0112 Decision 6).
    pub(crate) selected_event_on_station: bool,
}

impl ShowPlayerFacts<'_> {
    /// Why the selection cannot run a show, or `None` for a show instance.
    #[must_use]
    pub(crate) fn instance_cause(&self) -> Option<String> {
        match self.selected {
            // ADR 0112 Decision 3: a station host has no show instances.
            _ if self.producer == ProducerKind::Liquidsoap => {
                Some(tr_label("show-instance-station-host-refusal").to_owned())
            }
            SelectedInstance::None => Some(tr_label("show-instance-select").to_owned()),
            SelectedInstance::Private(name) => Some(tr_message(
                "show-instance-private-cause",
                &[("instance", name.into())],
            )),
            SelectedInstance::Show(_) => {
                if self.player == ShowPlayer::HitIt {
                    self.drop_folder_problem.map(str::to_owned)
                } else {
                    None
                }
            }
        }
    }

    /// Why Start, Stop and Reset of the role units are not available (ADR 0111 Decision 4).
    #[must_use]
    pub(crate) fn service_refusal(&self) -> Option<String> {
        match self.selected {
            // ADR 0112 Decision 4: on a station host these commands act on the station instance.
            _ if self.producer == ProducerKind::Liquidsoap => None,
            SelectedInstance::None => Some(tr_label("show-instance-service-select").to_owned()),
            SelectedInstance::Private(name) => Some(format!(
                "ADR 0111 Decision 4: Start, Stop and Reset are not available on the private \
                 instance {name}. Select a show instance."
            )),
            SelectedInstance::Show(_) => None,
        }
    }
}

/// A failed Go on air step and the row that owns its error (ADR 0105).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct OnAirFailure {
    pub(crate) row: OnAirRow,
    pub(crate) error: String,
}

/// A checklist row that owns an on-air failure (ADR 0105).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum OnAirRow {
    Sound,
    ShowCue,
    Stream,
    ShowInformation,
}

/// Pure ordering for the Go on air command sequence (ADR 0105).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct OnAirSequence {
    steps: Vec<OnAirStep>,
    next: usize,
    pub(crate) failure: Option<OnAirFailure>,
}

/// The host switch "Show information" (ADR 0105 Decision 2). It is on by default.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ShowInformationSwitch {
    #[default]
    On,
    Off,
}

impl ShowInformationSwitch {
    /// Whether the sequence attaches the event.
    #[must_use]
    pub(crate) const fn is_on(self) -> bool {
        matches!(self, Self::On)
    }

    /// The other state.
    #[must_use]
    pub(crate) const fn toggled(self) -> Self {
        match self {
            Self::On => Self::Off,
            Self::Off => Self::On,
        }
    }
}

/// Host facts that the on-air band reads (ADR 0105).
#[derive(Clone, Copy, Debug)]
pub(crate) struct OnAirFacts<'a> {
    pub(crate) player_is_mpv: bool,
    pub(crate) mpv_ping_succeeded: bool,
    pub(crate) show_information: ShowInformationSwitch,
    pub(crate) studio_feed_guid: Option<&'a str>,
    pub(crate) studio: Option<&'a studio::StudioShowDisplay>,
    pub(crate) sequence: Option<&'a OnAirSequence>,
    pub(crate) run_active: bool,
    pub(crate) end: EndShowFacts<'a>,
    pub(crate) started: &'a StartedParts,
    pub(crate) show_player: ShowPlayerFacts<'a>,
}

/// The time that a stream Connect has to show the stream as connected.
pub(crate) const STREAM_CONNECT_LIMIT: std::time::Duration = std::time::Duration::from_secs(15);

/// Parts that `HitIt` started or connected during this app run (ADR 0107 Decision 3).
///
/// A Connect or a Start returns before the watch shows the part on. Thus a new record waits
/// until the watch shows the part on. After that, a watch that shows the part off removes it.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct StartedParts {
    pub(crate) stream: bool,
    pub(crate) services: Vec<PublisherServiceRole>,
    /// True when the watch showed the recorded stream as connected.
    pub(crate) stream_seen_on: bool,
    /// When `HitIt` recorded the stream. A record that the watch does not show as connected
    /// in `STREAM_CONNECT_LIMIT` goes.
    pub(crate) stream_recorded_at: Option<std::time::Instant>,
    /// The recorded services that the watch showed as active.
    pub(crate) services_seen_on: Vec<PublisherServiceRole>,
    /// `HitIt` started the recording of the encoder (ADR 0111 Decision 7).
    pub(crate) recording: bool,
    /// Wall clock start of the recording (ADR 0111 Decision 6).
    pub(crate) recording_started_at: Option<chrono::DateTime<chrono::Utc>>,
    /// Show instance whose producer and publisher `HitIt` started (ADR 0111 Decision 7).
    pub(crate) show_instance: Option<String>,
    /// The switch of this show stopped the private producer. The stored fact (ADR 0111
    /// Decision 7). It holds the private instance name.
    pub(crate) private_stopped: Option<String>,
}

impl StartedParts {
    /// True when a Mixxx show has a part that "End show" stops or starts.
    #[must_use]
    pub(crate) fn has_mixxx_parts(&self) -> bool {
        self.recording || self.show_instance.is_some() || self.private_stopped.is_some()
    }

    /// A recording that started stays a part of the show when a later write
    /// of the same step fails, so "End show" stops it (ADR 0111 Decision 7).
    pub(crate) fn record_recording(&mut self, started_at: Option<chrono::DateTime<chrono::Utc>>) {
        if started_at.is_some() {
            self.recording = true;
            self.recording_started_at = started_at;
        }
    }

    pub(crate) fn record_stream(&mut self, connected: bool, now: std::time::Instant) {
        self.stream = connected;
        self.stream_seen_on = false;
        self.stream_recorded_at = connected.then_some(now);
    }

    /// A successful Disconnect. The record stays until the watch shows the stream off, so the
    /// Stream card does not show the outside state while the watch is late. A record that
    /// the watch never showed on goes after `STREAM_CONNECT_LIMIT` from now.
    pub(crate) fn release_stream(&mut self, now: std::time::Instant) {
        if self.stream {
            self.stream_recorded_at = Some(now);
        }
    }

    pub(crate) fn record_service(&mut self, role: PublisherServiceRole, started: bool) {
        self.services.retain(|known| *known != role);
        self.services_seen_on.retain(|known| *known != role);
        if started {
            self.services.push(role);
        }
    }

    pub(crate) fn reconcile(
        &mut self,
        stream_on: bool,
        services_on: &[PublisherServiceRole],
        now: std::time::Instant,
    ) {
        if self.stream {
            let expired = self.stream_recorded_at.is_some_and(|recorded_at| {
                now.saturating_duration_since(recorded_at) >= STREAM_CONNECT_LIMIT
            });
            if stream_on {
                self.stream_seen_on = true;
            } else if self.stream_seen_on || expired {
                self.record_stream(false, now);
            }
        }
        let seen = &mut self.services_seen_on;
        self.services.retain(|role| {
            if services_on.contains(role) {
                if !seen.contains(role) {
                    seen.push(*role);
                }
                true
            } else if seen.contains(role) {
                seen.retain(|known| known != role);
                false
            } else {
                true
            }
        });
    }
}

/// Display state and actions for the on-air band (ADR 0105).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct OnAirBandDisplay {
    pub(crate) go_available: bool,
    pub(crate) go_label: &'static str,
    pub(crate) confirmation_title: &'static str,
    pub(crate) confirmation_message: String,
    pub(crate) show_information_off: bool,
    pub(crate) end_show_available: bool,
    pub(crate) end_confirmation: EndShowConfirmation,
    pub(crate) end_band: Option<EndBandDisplay>,
    pub(crate) go_cause: Option<String>,
    pub(crate) go_a11y_label: String,
    pub(crate) failure_card: Option<ShowCardKind>,
    pub(crate) failure_text: Option<String>,
}

/// Confirmation text and parts for End show (ADR 0105 Decision 5).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct EndShowConfirmation {
    pub(crate) parts: Vec<&'static str>,
    pub(crate) notes: Vec<String>,
}

/// Text and countdown state for the last-track end band (ADR 0105 Decision 6).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct EndBandDisplay {
    pub(crate) message: &'static str,
    pub(crate) seconds_left: u64,
}

/// One action in the End show flow (ADR 0105 Decisions 5 and 6).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EndShowAction {
    Confirm,
    EndNow,
    KeepOnAir,
}

/// Inputs from current playback and broadcast observations for the on-air band.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EndShowFacts<'a> {
    pub(crate) music_is_on: bool,
    pub(crate) stream_is_on: bool,
    pub(crate) started: &'a StartedParts,
    pub(crate) services_that_are_on: &'a [PublisherServiceRole],
    pub(crate) sequence: Option<&'a EndShowSequence>,
    pub(crate) end_band: Option<EndBand>,
    pub(crate) now: std::time::Instant,
}

/// Selects the Live Metadata services that Go on air starts. A service that
/// already runs is not in the list (ADR 0105 Decision 3).
#[must_use]
pub(crate) fn services_to_start(running: &[PublisherServiceRole]) -> Vec<PublisherServiceRole> {
    [
        PublisherServiceRole::Producer,
        PublisherServiceRole::Publisher,
    ]
    .into_iter()
    .filter(|role| !running.contains(role))
    .collect()
}

impl OnAirSequence {
    /// Build the sequence from services that need a start and the event switch.
    #[must_use]
    pub(crate) fn new(services_to_start: Vec<PublisherServiceRole>, event_is_on: bool) -> Self {
        let mut steps = services_to_start
            .into_iter()
            .map(OnAirStep::StartService)
            .collect::<Vec<_>>();
        if event_is_on {
            steps.push(OnAirStep::AttachEvent);
        }
        steps.extend([
            OnAirStep::ConnectStream,
            OnAirStep::StartStudioLiveItem,
            OnAirStep::PlayCue,
        ]);
        Self {
            steps,
            next: 0,
            failure: None,
        }
    }

    /// Build the sequence of a show that Mixxx plays (ADR 0111 Decision 6). It has no
    /// `AttachEvent` and no `PlayCue`.
    #[must_use]
    pub(crate) fn for_mixxx() -> Self {
        Self {
            steps: vec![
                OnAirStep::SwitchProducer,
                OnAirStep::CheckEvent,
                OnAirStep::ConnectStream,
                OnAirStep::StartStudioLiveItem,
                OnAirStep::StartRecording,
            ],
            next: 0,
            failure: None,
        }
    }

    /// Return the command that must run next.
    #[must_use]
    pub(crate) fn next_step(&self) -> Option<OnAirStep> {
        self.failure
            .is_none()
            .then(|| self.steps.get(self.next).copied())
            .flatten()
    }

    /// Stop the sequence with an error on a chosen row. The next step does not run.
    pub(crate) fn fail(&mut self, row: OnAirRow, error: String) {
        if self.next_step().is_some() {
            self.failure = Some(OnAirFailure { row, error });
        }
    }

    /// Record one result. A Studio failure does not stop the music (ADR 0123 Decision 8).
    pub(crate) fn complete(&mut self, result: Result<(), String>) {
        let Some(step) = self.next_step() else { return };
        match result {
            Ok(()) => self.next += 1,
            Err(_) if step == OnAirStep::StartStudioLiveItem => self.next += 1,
            Err(error) => {
                let row = match step {
                    OnAirStep::StartService(_)
                    | OnAirStep::AttachEvent
                    | OnAirStep::SwitchProducer
                    | OnAirStep::CheckEvent
                    | OnAirStep::StartStudioLiveItem => OnAirRow::ShowInformation,
                    OnAirStep::ConnectStream | OnAirStep::StartRecording => OnAirRow::Stream,
                    OnAirStep::PlayCue => OnAirRow::ShowCue,
                };
                self.failure = Some(OnAirFailure { row, error });
            }
        }
    }
}

/// One command in the ordered End show sequence (ADR 0105 Decision 5).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EndShowStep {
    StopMusic,
    DisconnectStream,
    StopService(PublisherServiceRole),
    EndStudioLiveItem,
    /// Mixxx show: stop the recording of the encoder (ADR 0111 Decision 7).
    StopRecording,
    /// Mixxx show: stop the producer of the show instance.
    StopShowProducer,
    /// Mixxx show: stop the publisher of the show instance.
    StopShowPublisher,
    /// Mixxx show: start the producer of the private instance.
    StartPrivateProducer,
}

/// A part that can fail while the app ends a show.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EndShowPart {
    Music,
    Stream,
    ShowInformation,
}

/// One failed End show command and its owning part.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct EndShowFailure {
    pub(crate) part: EndShowPart,
    pub(crate) error: String,
}

/// Pure ordering for the End show command sequence (ADR 0105 Decision 5).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct EndShowSequence {
    steps: Vec<EndShowStep>,
    next: usize,
    pub(crate) failures: Vec<EndShowFailure>,
}

impl EndShowSequence {
    /// Build the sequence from the parts that are on.
    #[must_use]
    pub(crate) fn new(
        music_is_on: bool,
        stream_is_on: bool,
        services_that_are_on: Vec<PublisherServiceRole>,
    ) -> Self {
        let mut steps = Vec::new();
        if music_is_on {
            steps.push(EndShowStep::StopMusic);
        }
        if stream_is_on {
            steps.push(EndShowStep::DisconnectStream);
        }
        steps.extend(
            services_that_are_on
                .into_iter()
                .map(EndShowStep::StopService),
        );
        steps.push(EndShowStep::EndStudioLiveItem);
        Self {
            steps,
            next: 0,
            failures: Vec::new(),
        }
    }

    /// Build the Mixxx end sequence from the parts that `HitIt` started (ADR 0111 Decision 7).
    /// Studio follows those parts (ADR 0123 Decision 9).
    #[must_use]
    pub(crate) fn for_mixxx(started: &StartedParts, stream_is_on: bool) -> Self {
        let mut steps = Vec::new();
        if started.recording {
            steps.push(EndShowStep::StopRecording);
        }
        if stream_is_on && started.stream {
            steps.push(EndShowStep::DisconnectStream);
        }
        if started.show_instance.is_some() {
            steps.push(EndShowStep::StopShowProducer);
            steps.push(EndShowStep::StopShowPublisher);
        }
        if started.private_stopped.is_some() {
            steps.push(EndShowStep::StartPrivateProducer);
        }
        steps.push(EndShowStep::EndStudioLiveItem);
        Self {
            steps,
            next: 0,
            failures: Vec::new(),
        }
    }

    /// Return the command that must run next.
    #[must_use]
    pub(crate) fn next_step(&self) -> Option<EndShowStep> {
        self.steps.get(self.next).copied()
    }

    /// Record a result and continue after a failed command.
    pub(crate) fn complete(&mut self, result: Result<(), String>) {
        let Some(step) = self.next_step() else {
            return;
        };
        if let Err(error) = result {
            let part = match step {
                EndShowStep::StopMusic => EndShowPart::Music,
                EndShowStep::DisconnectStream | EndShowStep::StopRecording => EndShowPart::Stream,
                EndShowStep::StopService(_)
                | EndShowStep::StopShowProducer
                | EndShowStep::StopShowPublisher
                | EndShowStep::StartPrivateProducer
                | EndShowStep::EndStudioLiveItem => EndShowPart::ShowInformation,
            };
            self.failures.push(EndShowFailure { part, error });
        }
        self.next += 1;
    }
}

/// The end band start time and its 60-second delay (ADR 0105 Decision 6).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct EndBand {
    pub(crate) started_at: std::time::Instant,
}

pub(crate) const END_BAND_DELAY: std::time::Duration = std::time::Duration::from_mins(1);

impl EndBand {
    /// Return the seconds left, or `None` when the delay has ended.
    #[must_use]
    pub(crate) fn seconds_left(self, now: std::time::Instant) -> Option<u64> {
        let elapsed = now.saturating_duration_since(self.started_at);
        if elapsed >= END_BAND_DELAY {
            return None;
        }
        END_BAND_DELAY.checked_sub(elapsed).map(|left| {
            left.as_secs()
                .saturating_add(u64::from(left.subsec_nanos() > 0))
        })
    }
}

/// Return whether a last-entry stop opens the end band while on air.
#[must_use]
pub(crate) const fn end_band_for_last_track(stopped_at_last_entry: bool, on_air: bool) -> bool {
    stopped_at_last_entry && on_air
}

/// Display state for one publisher-side service.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum PublisherServiceStateDisplay {
    /// The service is installed and running.
    Active,
    /// The service is installed and stopped.
    Inactive,
    /// The service manager is starting the unit.
    Starting,
    /// The service manager is stopping the unit.
    Stopping,
    /// The service is failed and needs reset before start.
    Failed {
        /// Failure reason from the service manager result.
        reason: String,
    },
    /// The unit file is absent.
    NotInstalled,
    /// The local SSH program is absent.
    ProgramNotInstalled,
    /// The host that owns the unit cannot be reached.
    NotReachable,
    /// The service manager reported a state this surface does not know.
    Unknown,
    /// This app sent a command and has no answer yet.
    ///
    /// Display only. No `ServiceState` maps to it. It holds the row between the
    /// moment an operator presses an action and the moment the next snapshot
    /// arrives, so the surface answers the press at once.
    Working,
}

impl PublisherServiceStateDisplay {
    #[cfg(test)]
    const ALL_KINDS: [PublisherServiceStateKind; 10] = [
        PublisherServiceStateKind::Active,
        PublisherServiceStateKind::Inactive,
        PublisherServiceStateKind::Starting,
        PublisherServiceStateKind::Stopping,
        PublisherServiceStateKind::Failed,
        PublisherServiceStateKind::NotInstalled,
        PublisherServiceStateKind::ProgramNotInstalled,
        PublisherServiceStateKind::NotReachable,
        PublisherServiceStateKind::Unknown,
        PublisherServiceStateKind::Working,
    ];

    fn from_service_state(state: &ServiceState) -> Self {
        match state {
            ServiceState::Active => Self::Active,
            ServiceState::Inactive => Self::Inactive,
            ServiceState::Starting => Self::Starting,
            ServiceState::Stopping => Self::Stopping,
            ServiceState::Failed { reason } => Self::Failed {
                reason: reason.clone(),
            },
            ServiceState::NotInstalled => Self::NotInstalled,
            ServiceState::ProgramNotInstalled => Self::ProgramNotInstalled,
            ServiceState::NotReachable => Self::NotReachable,
            ServiceState::Unknown => Self::Unknown,
        }
    }

    #[must_use]
    pub(crate) const fn kind(&self) -> PublisherServiceStateKind {
        match self {
            Self::Active => PublisherServiceStateKind::Active,
            Self::Inactive => PublisherServiceStateKind::Inactive,
            Self::Starting => PublisherServiceStateKind::Starting,
            Self::Stopping => PublisherServiceStateKind::Stopping,
            Self::Failed { .. } => PublisherServiceStateKind::Failed,
            Self::NotInstalled => PublisherServiceStateKind::NotInstalled,
            Self::ProgramNotInstalled => PublisherServiceStateKind::ProgramNotInstalled,
            Self::NotReachable => PublisherServiceStateKind::NotReachable,
            Self::Unknown => PublisherServiceStateKind::Unknown,
            Self::Working => PublisherServiceStateKind::Working,
        }
    }

    #[must_use]
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::Active => tr_label("show-service-active"),
            Self::Inactive => tr_label("show-service-inactive"),
            Self::Starting => tr_label("show-service-starting"),
            Self::Stopping => tr_label("show-service-stopping"),
            Self::Failed { .. } => tr_label("show-service-failed"),
            Self::NotInstalled => tr_label("show-service-not-installed"),
            Self::ProgramNotInstalled => tr_label("show-service-program-not-installed"),
            Self::NotReachable => tr_label("show-service-not-reachable"),
            Self::Unknown => tr_label("show-service-unknown"),
            Self::Working => tr_label("show-service-working"),
        }
    }

    /// Curator-facing detail for this state.
    #[must_use]
    pub(crate) fn detail(&self) -> String {
        match self {
            Self::Failed { reason } => tr_message(
                "show-service-failure-detail",
                &[("cause", reason.as_str().into())],
            ),
            Self::NotInstalled => tr_label("show-service-no-unit").to_owned(),
            Self::ProgramNotInstalled => tr_label("show-service-install-ssh").to_owned(),
            Self::NotReachable => tr_label("show-source-not-reachable-detail").to_owned(),
            Self::Unknown => tr_label("show-service-unclassified").to_owned(),
            Self::Active => tr_label("show-service-running-detail").to_owned(),
            Self::Inactive => tr_label("show-service-stopped-detail").to_owned(),
            Self::Starting => tr_label("show-service-starting-detail").to_owned(),
            Self::Stopping => tr_label("show-service-stopping-detail").to_owned(),
            Self::Working => tr_label("show-service-working-detail").to_owned(),
        }
    }
}

/// Stable kind set for publisher service states.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PublisherServiceStateKind {
    /// The service is installed and running.
    Active,
    /// The service is installed and stopped.
    Inactive,
    /// The service manager is starting the unit.
    Starting,
    /// The service manager is stopping the unit.
    Stopping,
    /// The service is failed and needs reset before start.
    Failed,
    /// The unit file is absent.
    NotInstalled,
    /// The local SSH program is absent.
    ProgramNotInstalled,
    /// The host that owns the unit cannot be reached.
    NotReachable,
    /// The service manager reported a state this surface does not know.
    Unknown,
    /// This app sent a command and has no answer yet.
    Working,
}

/// Typed availability for publisher service actions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PublisherActionAvailability {
    /// The action can be run.
    Available,
    /// The action is visible but unavailable in this state.
    Unavailable,
}

impl PublisherActionAvailability {
    #[must_use]
    pub(crate) const fn disabled(self) -> bool {
        matches!(self, Self::Unavailable)
    }
}

/// Display-ready action state for publisher service controls.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PublisherActionDisplay {
    /// Stable element identifier.
    pub(crate) id: String,
    /// Visible action label.
    pub(crate) label: &'static str,
    /// Accessibility label for the action.
    pub(crate) a11y_label: String,
    /// Typed action availability.
    pub(crate) availability: PublisherActionAvailability,
}

impl PublisherActionDisplay {
    #[must_use]
    pub(crate) fn disabled(&self) -> bool {
        self.availability.disabled()
    }
}

/// Display-ready publisher service actions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PublisherServiceActionsDisplay {
    /// Start action.
    pub(crate) start: PublisherActionDisplay,
    /// Stop action.
    pub(crate) stop: PublisherActionDisplay,
    /// Reset failed unit action.
    pub(crate) reset: PublisherActionDisplay,
}

/// Display-ready log action for one service.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PublisherLogsDisplay {
    /// Complete service unit name.
    pub(crate) unit_name: String,
    /// Number of journal lines requested.
    pub(crate) line_count: usize,
    /// Whether this unit's bottom log pane is open.
    pub(crate) open: bool,
    /// Action that cycles the bottom log pane.
    pub(crate) action: PublisherActionDisplay,
}

/// Display-ready service row for the Publisher section.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PublisherServiceDisplay {
    pub(crate) badge: ShowItemBadge,
    /// Role this unit plays in the broadcast chain.
    pub(crate) role: PublisherServiceRole,
    /// Stable row identifier.
    pub(crate) id: String,
    /// Curator-facing service label.
    pub(crate) label: &'static str,
    /// Complete service unit name.
    pub(crate) unit_name: String,
    /// Service state display.
    pub(crate) state: PublisherServiceStateDisplay,
    /// Start, stop, and reset actions.
    pub(crate) actions: PublisherServiceActionsDisplay,
    /// Log action display.
    pub(crate) logs: PublisherLogsDisplay,
}

/// Identifies one log read, including successive reads of the same service.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ShowLogRequestId(u64);

/// Display-ready bottom pane and request state owned by Show (ADR 0063).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ShowLogPaneDisplay {
    pub(crate) source: crate::view_models::log_view::LogSource,
    pub(crate) open: bool,
    pub(crate) unit_name: String,
    pub(crate) text: String,
    pub(crate) line_count: usize,
    pub(crate) line_count_label: String,
    /// Allocated pane height in unscaled layout units.
    pub(crate) height: f32,
    preferred_height: f32,
    /// Last allocated split height, excluding the transport.
    pub(crate) region_height: f32,
    available_height: f32,
    pub(crate) close: PublisherActionDisplay,
    role: Option<PublisherServiceRole>,
    event_source: Option<String>,
    pub(crate) service_detail: Option<String>,
    pub(crate) header_status: Option<&'static str>,
    pub(crate) feed_tag: Option<String>,
    pub(crate) copy_feed_tag: Option<EventActionDisplay>,
    request: Option<ShowLogRequestId>,
    next_request: u64,
}

pub(crate) const SHOW_LOG_DEFAULT_HEIGHT: f32 = 200.0;
/// ADR 0070: budget for the source header, log text and following controls.
pub(crate) const SHOW_LOG_MIN_HEIGHT: f32 = 200.0;
pub(crate) const SHOW_LOG_MAX_HEIGHT: f32 = 600.0;
/// ADR 0070: keep a card viewport when it fits beside the minimum log budget.
const SHOW_CARD_VIEWPORT_MIN_HEIGHT: f32 = 64.0;

impl ShowLogPaneDisplay {
    /// Creates a closed pane with no outstanding read.
    #[must_use]
    pub(crate) fn closed() -> Self {
        Self {
            source: crate::view_models::log_view::LogSource::Service {
                host: String::new(),
                unit: String::new(),
            },
            open: false,
            unit_name: String::new(),
            text: String::new(),
            line_count: 0,
            line_count_label: String::new(),
            height: SHOW_LOG_DEFAULT_HEIGHT,
            preferred_height: SHOW_LOG_DEFAULT_HEIGHT,
            region_height: 0.0,
            available_height: SHOW_LOG_MAX_HEIGHT,
            close: PublisherActionDisplay {
                id: "show-log-pane-close".to_owned(),
                label: tr_label("show-logs-close"),
                a11y_label: tr_label("show-logs-close-accessible").to_owned(),
                availability: PublisherActionAvailability::Unavailable,
            },
            role: None,
            event_source: None,
            service_detail: None,
            header_status: None,
            feed_tag: None,
            copy_feed_tag: None,
            request: None,
            next_request: 0,
        }
    }

    #[must_use]
    pub(crate) fn shows_role(&self, role: PublisherServiceRole) -> bool {
        self.open && self.role == Some(role)
    }

    fn begin_read(&mut self, role: PublisherServiceRole, unit_name: String) -> ShowLogRequestId {
        self.source = crate::view_models::log_view::LogSource::Service {
            host: String::new(),
            unit: unit_name.clone(),
        };
        self.next_request += 1;
        let request = ShowLogRequestId(self.next_request);
        self.request = Some(request);
        self.role = Some(role);
        self.feed_tag = None;
        self.copy_feed_tag = None;
        self.service_detail = None;
        self.header_status = None;
        self.event_source = None;
        self.open = true;
        self.unit_name = unit_name;
        tr_label("show-logs-reading-service").clone_into(&mut self.text);
        self.line_count = 0;
        tr_label("show-logs-reading").clone_into(&mut self.line_count_label);
        self.close.availability = PublisherActionAvailability::Available;
        request
    }

    fn close(&mut self) {
        self.open = false;
        self.request = None;
        self.role = None;
        self.event_source = None;
        self.close.availability = PublisherActionAvailability::Unavailable;
    }

    /// Service reading identity uses transport and instance, never the display name.
    pub(crate) fn bind_service_source(&mut self, host: &crate::config::BroadcastHostConfig) {
        let transport = match &host.transport {
            crate::broadcast::transport::Transport::Local => "local".to_owned(),
            crate::broadcast::transport::Transport::Ssh { destination } => {
                format!("ssh:{destination}")
            }
        };
        if let crate::view_models::log_view::LogSource::Service {
            host: source_host, ..
        } = &mut self.source
        {
            *source_host = format!("{transport}/{}", host.instance_name);
        }
    }

    /// Visible service snapshots refresh without replacing their reading state with loading text.
    pub(crate) fn reading(&self) -> bool {
        self.request.is_some()
    }

    /// Only one read for the visible service can be admitted at a time.
    pub(crate) fn refresh_request(&mut self) -> Option<(PublisherServiceRole, ShowLogRequestId)> {
        if !self.open || self.request.is_some() {
            return None;
        }
        let role = self.role?;
        self.next_request += 1;
        let request = ShowLogRequestId(self.next_request);
        self.request = Some(request);
        Some((role, request))
    }

    /// Applies only the current read, including its failure, without reopening a pane.
    pub(crate) fn apply_result(
        &mut self,
        request: ShowLogRequestId,
        result: Result<String, String>,
    ) -> bool {
        if !self.open || self.request != Some(request) {
            return false;
        }
        self.request = None;
        match result {
            Ok(text) => {
                self.line_count = text.lines().count();
                self.line_count_label = tr_message(
                    "show-logs-service-count",
                    &[("count", self.line_count.into())],
                );
                self.text = if text.is_empty() {
                    tr_label("show-logs-empty").to_owned()
                } else {
                    text
                };
            }
            Err(message) => {
                self.line_count = 0;
                tr_label("show-logs-failed").clone_into(&mut self.line_count_label);
                self.text = message;
            }
        }
        true
    }

    /// Stores the user's bounded preference and fits it to the current log allocation.
    pub(crate) fn resize(&mut self, height: f32) {
        if height.is_finite() {
            self.preferred_height = height.clamp(SHOW_LOG_MIN_HEIGHT, SHOW_LOG_MAX_HEIGHT);
            self.height = self.preferred_height.min(self.available_height);
        }
    }

    /// ADR 0070: card space yields before log text; window resizing keeps the preference.
    pub(crate) fn update_geometry(&mut self, region_height: f32, handle_height: f32) -> bool {
        if !region_height.is_finite() || !handle_height.is_finite() {
            return false;
        }
        let region_height = region_height.max(0.0);
        let content_height = (region_height - handle_height.max(0.0)).max(0.0);
        let card_height =
            SHOW_CARD_VIEWPORT_MIN_HEIGHT.min((content_height - SHOW_LOG_MIN_HEIGHT).max(0.0));
        let available_height = content_height - card_height;
        let changed = (self.region_height - region_height).abs() > f32::EPSILON
            || (self.available_height - available_height).abs() > f32::EPSILON;
        self.region_height = region_height;
        self.available_height = available_height;
        self.height = self.preferred_height.min(available_height);
        changed
    }
}

/// Display-ready Publisher section for the `Show` screen mount.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PublisherSectionDisplay {
    pub(crate) studio: Option<studio::StudioShowDisplay>,
    /// Stable section title.
    pub(crate) title: &'static str,
    /// Combined readiness of the event, attachment, and services.
    pub(crate) summary: String,
    /// Event setup precedes the producer and publisher (ADR 0113).
    pub(crate) event: Option<EventSectionDisplay>,
    /// Observed service rows, in fixed section order.
    pub(crate) services: Vec<PublisherServiceDisplay>,
    /// One line for the private instance and each show instance (ADR 0111
    /// Decision 8).
    pub(crate) instances: Vec<ShowInstanceLine>,
    /// Why Start, Stop and Reset are not available for the selection (ADR 0111 Decision 4).
    pub(crate) service_refusal: Option<String>,
    /// The action "Make show instance" is available. A `liquidsoap` host has none
    /// (ADR 0112 Decision 3).
    pub(crate) make_instance_available: bool,
    /// The button "DJ grants…" on the station line. A Mixxx host has none
    /// (ADR 0127 Decision 5).
    pub(crate) dj_grants: Option<PublisherActionDisplay>,
    /// Stop of a station unit asks first (ADR 0112 Decision 4). A Mixxx host has none.
    pub(crate) stop_confirmation: Option<StopConfirmationDisplay>,
}

/// The question before Stop of a unit of a station instance (ADR 0112 Decision 4).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct StopConfirmationDisplay {
    /// Name of the station instance.
    pub(crate) instance: String,
    /// Dialog title.
    pub(crate) title: String,
    /// Dialog message.
    pub(crate) message: String,
}

impl StopConfirmationDisplay {
    fn for_station(instance: &str) -> Self {
        Self {
            instance: instance.to_owned(),
            title: tr_message("show-instance-stop-title", &[("instance", instance.into())]),
            message: tr_message(
                "show-instance-stop-message",
                &[("instance", instance.into())],
            ),
        }
    }
}

/// State of one instance on the Live Metadata card (ADR 0111 Decision 8).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ShowInstanceLine {
    /// Instance name.
    pub(crate) name: String,
    /// State of the publisher unit.
    pub(crate) publisher: PublisherServiceStateDisplay,
    /// State of the producer unit.
    pub(crate) producer: PublisherServiceStateDisplay,
    /// The producer of this instance holds Mixxx. Only one line has the mark.
    pub(crate) holds_mixxx: bool,
}

impl ShowInstanceLine {
    /// One line of text: the name, the two states and the mark for the holder of Mixxx.
    #[must_use]
    pub(crate) fn text(&self) -> String {
        let values = [
            ("instance", self.name.as_str().into()),
            ("relay", self.publisher.label().into()),
            ("producer", self.producer.label().into()),
        ];
        if self.holds_mixxx {
            tr_message("show-instance-services-with-mixxx", &values)
        } else {
            tr_message("show-instance-services", &values)
        }
    }

    /// Build one line for each instance of the snapshot.
    fn from_snapshot(
        snapshot: Option<&broadcast_service_watch::BroadcastServiceWatchSnapshot>,
    ) -> Vec<Self> {
        let Some(snapshot) = snapshot else {
            return Vec::new();
        };
        snapshot
            .instances
            .iter()
            .map(|instance| Self {
                name: instance.name.clone(),
                publisher: PublisherServiceStateDisplay::from_service_state(&instance.publisher),
                producer: PublisherServiceStateDisplay::from_service_state(&instance.producer),
                holds_mixxx: snapshot.mixxx_holder.as_deref() == Some(instance.name.as_str()),
            })
            .collect()
    }
}

/// Display-ready Event section for the `Show` screen mount.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct EventSectionDisplay {
    pub(crate) context: String,
    pub(crate) badge: ShowItemBadge,
    pub(crate) activity: Option<&'static str>,
    pub(crate) picker: EventPickerDisplay,
    pub(crate) primary: Option<EventControlDisplay>,
    pub(crate) overflow: Vec<EventControlDisplay>,
    pub(crate) logs: EventActionDisplay,
    pub(crate) diagnostics: String,
    /// Stable section title.
    pub(crate) title: &'static str,
    /// Summary label for the selected broadcast event.
    pub(crate) summary: String,
    /// Selected event label and identifiers.
    pub(crate) event: EventSelectionDisplay,
    /// Publisher target attachment state.
    pub(crate) target: EventTargetAttachmentDisplay,
    /// Complete listener feed tag, built outside the renderer.
    pub(crate) feed_tag: Option<String>,
    /// Operational hint for remote token-file setup.
    pub(crate) hint: Option<String>,
    /// Registration result, independent of the liveness check.
    pub(crate) registration_message: Option<String>,
    /// Liveness progress or result.
    pub(crate) check_message: Option<String>,
    /// Event setup and target action state.
    pub(crate) actions: EventActionsDisplay,
    /// Attach asks first when the target carries a different event (ADR 0110 Decision 7).
    pub(crate) attach_confirmation: Option<AttachConfirmationDisplay>,
    attach_target_name: String,
    replaced_event_id: Option<String>,
    /// Why Attach and Detach are not available on the private instance (ADR 0111 Decision 4).
    pub(crate) instance_notice: Option<String>,
}

/// Display-ready selected broadcast event facts.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct EventSelectionDisplay {
    /// Curator-facing event label.
    pub(crate) label: String,
    /// Relay event identifier, when one is selected.
    pub(crate) event_id: Option<String>,
    /// Relay endpoint for the event.
    pub(crate) endpoint: Option<String>,
    /// Stored token file path.
    pub(crate) token_path: Option<String>,
    /// Stored event liveness state.
    pub(crate) state: EventStateDisplay,
    /// Kind of the selected row, when one is selected (ADR 0110 Decision 1).
    pub(crate) kind: Option<EventKind>,
}

/// Display-ready event liveness state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct EventStateDisplay {
    /// Stable state.
    pub(crate) state: EventState,
    /// Curator-facing state label.
    pub(crate) label: &'static str,
    /// Curator-facing state detail.
    pub(crate) detail: &'static str,
}

/// How a registry row came to exist (ADR 0110 Decision 1).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EventKind {
    /// `HitIt` made the event with `Create` or `Replace`.
    Created,
    /// The operator reserved the event with the relay command.
    Reserved,
}

impl EventKind {
    /// Operator-facing name of the kind.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Created => tr_label("show-event-created"),
            Self::Reserved => tr_label("show-event-reserved"),
        }
    }
}

/// Stable event liveness states.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EventState {
    /// No event is selected.
    None,
    /// Event liveness has not been checked.
    Unknown,
    /// The relay still has the event.
    Live,
    /// The relay reports the event as dead.
    Dead,
}

struct EventReportStateDisplay {
    label: &'static str,
}

impl EventState {
    // The app event list compares report text to identify duplicate events.
    const fn display(self) -> EventReportStateDisplay {
        EventReportStateDisplay {
            label: match self {
                Self::None => "No event",
                Self::Unknown => "Unknown",
                Self::Live => "Live",
                Self::Dead => "Dead",
            },
        }
    }

    fn localized_display(self) -> EventStateDisplay {
        match self {
            Self::None => EventStateDisplay {
                state: self,
                label: tr_label("show-event-none"),
                detail: tr_label("show-event-none-detail"),
            },
            Self::Unknown => EventStateDisplay {
                state: self,
                label: tr_label("show-event-unknown"),
                detail: tr_label("show-event-unknown-detail"),
            },
            Self::Live => EventStateDisplay {
                state: self,
                label: tr_label("show-event-live"),
                detail: tr_label("show-event-live-detail"),
            },
            Self::Dead => EventStateDisplay {
                state: self,
                label: tr_label("show-event-dead"),
                detail: tr_label("show-event-dead-detail"),
            },
        }
    }
}

/// Publisher target attachment display for the selected event.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct EventTargetAttachmentDisplay {
    /// Stable attachment state.
    pub(crate) state: EventTargetAttachmentState,
    /// Target name or a non-empty state label.
    pub(crate) label: String,
    /// Attached target name, only when known.
    pub(crate) target_name: Option<String>,
    /// Curator-facing detail.
    pub(crate) detail: String,
}

/// Stable publisher target attachment state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EventTargetAttachmentState {
    /// The selected event is attached to a target.
    Attached,
    /// The selected event is not attached to any listed target.
    NotAttached,
    /// Target command output is not available yet.
    Unknown,
    /// The publisher is too old to expose target commands.
    CommandsUnavailable,
    /// The publisher host cannot be reached.
    NotReachable,
    /// Target list failed without a narrower state.
    Failed,
}

/// Typed availability for event target actions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EventActionAvailability {
    /// The action can be run.
    Available,
    /// The action is visible but unavailable in this state.
    Unavailable,
}

impl EventActionAvailability {
    #[must_use]
    pub(crate) const fn disabled(self) -> bool {
        matches!(self, Self::Unavailable)
    }
}

/// Display-ready event target action state.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct EventActionDisplay {
    /// Stable element identifier.
    pub(crate) id: &'static str,
    /// Visible action label.
    pub(crate) label: &'static str,
    /// Accessibility label for the action.
    pub(crate) a11y_label: String,
    /// Typed action availability.
    pub(crate) availability: EventActionAvailability,
}

impl EventActionDisplay {
    #[must_use]
    pub(crate) const fn disabled(&self) -> bool {
        self.availability.disabled()
    }
}

/// Display-ready event target actions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct EventActionsDisplay {
    /// Register the first event.
    pub(crate) create: EventActionDisplay,
    /// Register a replacement for a dead event.
    pub(crate) replace: EventActionDisplay,
    /// Check an unknown event, including retries.
    pub(crate) check: EventActionDisplay,
    /// Copy the listener feed tag.
    pub(crate) copy_feed_tag: EventActionDisplay,
    /// Attach action.
    pub(crate) attach: EventActionDisplay,
    /// Detach action.
    pub(crate) detach: EventActionDisplay,
    /// Add a reserved event (ADR 0110 Decision 2).
    pub(crate) add_reserved: EventActionDisplay,
}

/// Operator intent for registry commands (ADR 0113).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EventRegistryAction {
    Create,
    Replace,
    Check,
}

/// A command result retained across mounted-view reprojection.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) enum EventCommandState {
    #[default]
    Idle,
    Working,
    Succeeded,
    Failed {
        detail: String,
    },
}

/// Registration and checking have independent results (ADR 0113).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct EventCommandFeedback {
    report: event_report::EventReport,
    pub(crate) check_response: EventCheckResponse,
    pub(crate) verification_failure: Option<String>,
    pub(crate) selection: EventCommandState,
    pub(crate) target_read: EventCommandState,
    pub(crate) target_mutation: EventCommandState,
    pub(crate) active_action: Option<EventControlIntent>,
    pub(crate) registration: EventCommandState,
    pub(crate) check: EventCommandState,
}

impl EventCommandFeedback {
    pub(crate) fn working(&self) -> bool {
        matches!(self.registration, EventCommandState::Working)
            || matches!(self.check, EventCommandState::Working)
            || matches!(self.selection, EventCommandState::Working)
            || matches!(self.target_read, EventCommandState::Working)
            || matches!(self.target_mutation, EventCommandState::Working)
    }

    fn registration_message(&self) -> Option<String> {
        match &self.registration {
            EventCommandState::Idle => None,
            EventCommandState::Working => Some(tr_label("show-event-register-working").to_owned()),
            EventCommandState::Succeeded => {
                Some(tr_label("show-event-register-success").to_owned())
            }
            EventCommandState::Failed { detail } => Some(tr_message(
                "show-event-register-failed",
                &[("cause", detail.as_str().into())],
            )),
        }
    }

    fn check_message(&self) -> Option<String> {
        match &self.check {
            EventCommandState::Idle => None,
            EventCommandState::Working => Some(tr_label("show-event-check-working").to_owned()),
            EventCommandState::Succeeded => Some(tr_label("show-event-check-success").to_owned()),
            EventCommandState::Failed { detail } => Some(tr_message(
                "show-event-check-failure",
                &[("cause", detail.as_str().into())],
            )),
        }
    }
}

impl EventActionsDisplay {
    pub(crate) fn registry_action(&self, action: EventRegistryAction) -> &EventActionDisplay {
        match action {
            EventRegistryAction::Create => &self.create,
            EventRegistryAction::Replace => &self.replace,
            EventRegistryAction::Check => &self.check,
        }
    }
}

/// Input for projecting an Event section.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct EventSectionInput {
    pub(crate) publisher_instance: String,
    pub(crate) liveness_confirmed: bool,
    pub(crate) registry: EventRegistryInput,
    pub(crate) context: String,
    pub(crate) request: u64,
    /// Independent registration and liveness results.
    pub(crate) feedback: EventCommandFeedback,
    /// Selected event, if the registry has one.
    pub(crate) selected_event: Option<EventSelectionInput>,
    /// Latest target-list read for the selected publisher host.
    pub(crate) targets: EventTargetListInput,
    /// Target name chosen by the app surface for an attach command.
    pub(crate) attach_target_name: String,
    /// Whether the selected publisher host uses a remote transport.
    pub(crate) remote_host: bool,
}

/// Input for projecting a selected broadcast event.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct EventSelectionInput {
    pub(crate) show_feed_guid: Option<String>,
    pub(crate) created_at: i64,
    pub(crate) last_checked_at: Option<i64>,
    /// Optional operator label.
    pub(crate) label: Option<String>,
    /// Relay event identifier.
    pub(crate) event_id: String,
    /// Relay endpoint.
    pub(crate) endpoint: String,
    /// Stored token file path.
    pub(crate) token_path: String,
    /// Stored liveness state.
    pub(crate) state: EventState,
    /// Whether the local token path is missing.
    pub(crate) token_file_missing: bool,
    /// Kind of the row (ADR 0110 Decision 1).
    pub(crate) kind: EventKind,
}

/// Input target list state.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum EventTargetListInput {
    /// No target command has completed yet.
    Unknown,
    /// Target list read from the publisher.
    Loaded {
        /// Listed targets.
        targets: Vec<EventTargetInput>,
    },
    /// The selected publisher is too old for target commands.
    CommandsUnavailable,
    /// The selected host did not answer.
    NotReachable,
    /// Target listing failed without a narrower state.
    Failed {
        /// Failure detail.
        detail: String,
    },
}

/// Input target row from the publisher target list.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct EventTargetInput {
    /// Configured target name.
    pub(crate) name: String,
    /// Event identifier currently attached to the target.
    pub(crate) event_id: String,
}

/// Display-ready Stream section for the `Show` screen mount.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct StreamSectionDisplay {
    /// Stable section title.
    pub(crate) title: &'static str,
    /// Summary label for the encoder.
    pub(crate) summary: String,
    /// Configured server label.
    pub(crate) server_label: String,
    /// Stream connection state.
    pub(crate) connection: StreamConnectionDisplay,
    /// Audio-signal state.
    pub(crate) signal: StreamSignalDisplay,
    /// Recording state.
    pub(crate) recording: StreamRecordingDisplay,
    /// Listener-count display.
    pub(crate) listeners: StreamListenersDisplay,
    /// Optional encoder song title cross-check.
    pub(crate) encoder_song: Option<String>,
    /// Optional stream elapsed timer.
    pub(crate) stream_elapsed_label: Option<String>,
    /// Connect and disconnect actions, absent when no command should be shown.
    pub(crate) actions: Option<StreamActionsDisplay>,
}

/// Display-ready stream connection state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct StreamConnectionDisplay {
    /// Stable connection state.
    pub(crate) state: StreamConnectionState,
    /// Curator-facing state label.
    pub(crate) label: &'static str,
    /// Curator-facing state detail.
    pub(crate) detail: &'static str,
    /// Icon role paired with the state label.
    pub(crate) icon_role: StreamStateIconRole,
}

/// Stable stream connection states.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StreamConnectionState {
    /// The encoder is connected to a stream server.
    Connected,
    /// The encoder is connecting to a stream server.
    Connecting,
    /// The encoder is running and disconnected.
    Disconnected,
    /// This app sent a connect or a disconnect and has no answer yet.
    Working,
    /// No encoder binary or configured target is available.
    NotInstalled,
    /// The addressed encoder instance did not answer.
    NotReachable,
    /// The connection state was not classified.
    Unknown,
}

impl StreamConnectionState {
    fn display(self) -> StreamConnectionDisplay {
        match self {
            Self::Connected => StreamConnectionDisplay {
                state: self,
                label: tr_label("show-stream-connected"),
                detail: tr_label("show-stream-connected-detail"),
                icon_role: StreamStateIconRole::Success,
            },
            Self::Connecting => StreamConnectionDisplay {
                state: self,
                label: tr_label("show-stream-connecting"),
                detail: tr_label("show-stream-connecting-detail"),
                icon_role: StreamStateIconRole::Warning,
            },
            Self::Disconnected => StreamConnectionDisplay {
                state: self,
                label: tr_label("show-stream-disconnected"),
                detail: tr_label("show-stream-disconnected-detail"),
                icon_role: StreamStateIconRole::Info,
            },
            Self::Working => StreamConnectionDisplay {
                state: self,
                label: tr_label("show-stream-working"),
                detail: tr_label("show-stream-working-detail"),
                icon_role: StreamStateIconRole::Info,
            },
            Self::NotInstalled => StreamConnectionDisplay {
                state: self,
                label: tr_label("show-stream-no-control-state"),
                detail: tr_label("show-stream-no-control"),
                icon_role: StreamStateIconRole::Warning,
            },
            Self::NotReachable => StreamConnectionDisplay {
                state: self,
                label: tr_label("show-stream-not-reachable"),
                detail: tr_label("show-stream-not-reachable-detail"),
                icon_role: StreamStateIconRole::Warning,
            },
            Self::Unknown => StreamConnectionDisplay {
                state: self,
                label: tr_label("show-stream-unknown"),
                detail: tr_label("show-stream-unclassified"),
                icon_role: StreamStateIconRole::Info,
            },
        }
    }
}

/// Display-ready stream audio-signal state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct StreamSignalDisplay {
    /// Stable signal state.
    pub(crate) state: StreamSignalState,
    /// Curator-facing state label.
    pub(crate) label: &'static str,
    /// Curator-facing state detail.
    pub(crate) detail: &'static str,
    /// Icon role paired with the state label.
    pub(crate) icon_role: StreamStateIconRole,
}

/// Stable stream audio-signal states.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StreamSignalState {
    /// Audio signal is present.
    Present,
    /// Audio signal is absent.
    Absent,
    /// Audio-signal state was not classified.
    Unknown,
}

impl StreamSignalState {
    fn display(self) -> StreamSignalDisplay {
        match self {
            Self::Present => StreamSignalDisplay {
                state: self,
                label: tr_label("show-stream-sound-present"),
                detail: tr_label("show-stream-sound-present-detail"),
                icon_role: StreamStateIconRole::Success,
            },
            Self::Absent => StreamSignalDisplay {
                state: self,
                label: tr_label("show-stream-silent"),
                detail: tr_label("show-stream-silent-detail"),
                icon_role: StreamStateIconRole::Warning,
            },
            Self::Unknown => StreamSignalDisplay {
                state: self,
                label: tr_label("show-stream-sound-unknown"),
                detail: tr_label("show-stream-sound-unknown-detail"),
                icon_role: StreamStateIconRole::Info,
            },
        }
    }
}

/// Display-ready stream recording state.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct StreamRecordingDisplay {
    /// Stable recording state.
    pub(crate) state: StreamRecordingState,
    /// Curator-facing state label.
    pub(crate) label: &'static str,
    /// Curator-facing state detail.
    pub(crate) detail: &'static str,
    /// Optional elapsed recording timer.
    pub(crate) elapsed_label: Option<String>,
    /// Optional recording file path.
    pub(crate) path: Option<String>,
    /// Icon role paired with the state label.
    pub(crate) icon_role: StreamStateIconRole,
}

/// Stable stream recording states.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StreamRecordingState {
    /// The encoder is recording.
    Recording,
    /// The encoder is not recording.
    Stopped,
    /// Recording state was not classified.
    Unknown,
}

/// Display-ready stream listener count.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct StreamListenersDisplay {
    /// Curator-facing label.
    pub(crate) label: String,
    /// Curator-facing detail.
    pub(crate) detail: &'static str,
    /// True when the encoder reported a count.
    pub(crate) known: bool,
}

/// Stream state icon roles used by shells.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StreamStateIconRole {
    /// Informational state.
    Info,
    /// Healthy state.
    Success,
    /// State that needs attention.
    Warning,
}

/// Typed availability for stream actions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StreamActionAvailability {
    /// The action can be run.
    Available,
    /// The action is visible but unavailable in this state.
    Unavailable,
}

impl StreamActionAvailability {
    #[must_use]
    pub(crate) const fn disabled(self) -> bool {
        matches!(self, Self::Unavailable)
    }
}

/// Display-ready action state for stream controls.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct StreamActionDisplay {
    /// Stable element identifier.
    pub(crate) id: &'static str,
    /// Visible action label.
    pub(crate) label: &'static str,
    /// Accessibility label for the action.
    pub(crate) a11y_label: String,
    /// Typed action availability.
    pub(crate) availability: StreamActionAvailability,
}

impl StreamActionDisplay {
    #[must_use]
    pub(crate) const fn disabled(&self) -> bool {
        self.availability.disabled()
    }
}

/// Display-ready stream actions.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct StreamActionsDisplay {
    /// Connect action.
    pub(crate) connect: StreamActionDisplay,
    /// Disconnect action.
    pub(crate) disconnect: StreamActionDisplay,
}

/// The Show card that shows a setup issue of `dependency` (ADR 0066), or
/// `None` when a show does not need the dependency. The Inbox Setup section
/// reads the same mapping (ADR 0089 Decision 3).
#[must_use]
pub(crate) const fn show_card_for_dependency(
    dependency: crate::application::capability::Dependency,
) -> Option<ShowCardKind> {
    use crate::application::capability::Dependency;
    match dependency {
        Dependency::Playback | Dependency::Producer | Dependency::LibraryPaths => {
            Some(ShowCardKind::Source)
        }
        Dependency::Publisher => Some(ShowCardKind::LiveMetadata),
        Dependency::Encoder => Some(ShowCardKind::Stream),
        _ => None,
    }
}

/// Stable card identities for the Show dashboard.
///
/// The order of this enum is the ADR 0113 section order.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ShowCardKind {
    /// Source host and library readiness.
    Source,
    /// Live metadata producer and publisher services.
    LiveMetadata,
    /// Stream encoder status.
    Stream,
}

impl ShowCardKind {
    const ORDER: [Self; 3] = [Self::Source, Self::LiveMetadata, Self::Stream];

    /// Returns the stable visible title for this card kind.
    #[must_use]
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Source => tr_label("show-card-source"),
            Self::LiveMetadata => tr_label("show-card-live-metadata"),
            Self::Stream => tr_label("show-card-stream"),
        }
    }
}

/// Summary state for a Show dashboard card.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ShowCardStateKind {
    /// The section summary is healthy.
    Ok,
    /// The section needs operator attention.
    Attention,
    /// The section reports a failed state.
    Failed,
    /// The section state is not known.
    Unknown,
}

/// Display-ready summary for one Show dashboard card.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ShowCardDisplay {
    /// Stable card identity.
    pub(crate) kind: ShowCardKind,
    /// Visible card title.
    pub(crate) title: &'static str,
    /// Visible state badge label.
    pub(crate) state_label: String,
    /// Typed state for semantic card styling.
    pub(crate) state: ShowCardStateKind,
    /// Primary summary line. Always present and non-empty.
    pub(crate) primary: String,
    /// Secondary summary line. Always present, empty when unused.
    pub(crate) secondary: String,
    /// Accessibility label for the whole card.
    pub(crate) a11y_label: String,
}

/// Side-panel mode for the Show screen.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ShowPanelMode {
    /// The panel shows the cuelist.
    #[default]
    Cuelist,
    /// The panel shows detail for one dashboard card.
    Detail(ShowCardKind),
}

impl ShowPanelMode {
    /// Returns the visible title for the current panel mode.
    #[must_use]
    pub(crate) fn title(self) -> &'static str {
        match self {
            Self::Cuelist => tr_label("show-panel-cue-title"),
            Self::Detail(kind) => kind.title(),
        }
    }
}

/// Typed availability for Show panel controls.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ShowPanelActionAvailability {
    /// The control can be run.
    Available,
    /// The control is visible but unavailable for the current mode.
    Unavailable,
}

impl ShowPanelActionAvailability {
    #[must_use]
    pub(crate) const fn disabled(self) -> bool {
        matches!(self, Self::Unavailable)
    }
}

/// Display-ready state for a Show panel chrome action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ShowPanelActionDisplay {
    /// Stable element identifier.
    pub(crate) id: &'static str,
    /// Visible action label.
    pub(crate) label: &'static str,
    /// Accessibility label for the action.
    pub(crate) a11y_label: &'static str,
    /// Typed action availability.
    pub(crate) availability: ShowPanelActionAvailability,
}

impl ShowPanelActionDisplay {
    #[must_use]
    pub(crate) const fn disabled(self) -> bool {
        self.availability.disabled()
    }
}

/// Display-ready chrome actions for the Show side panel.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ShowPanelChromeDisplay {
    /// Action that opens the panel.
    pub(crate) open_panel: ShowPanelActionDisplay,
    /// Action that closes the panel.
    pub(crate) close_panel: ShowPanelActionDisplay,
    /// Action that returns detail mode to the cuelist.
    pub(crate) show_cuelist: ShowPanelActionDisplay,
}

impl ShowPanelChromeDisplay {
    fn for_mode(mode: ShowPanelMode) -> Self {
        Self {
            open_panel: ShowPanelActionDisplay {
                id: "show-panel-open",
                label: tr_label("show-panel-open"),
                a11y_label: tr_label("show-panel-open-accessible"),
                availability: ShowPanelActionAvailability::Available,
            },
            close_panel: ShowPanelActionDisplay {
                id: "show-panel-close",
                label: tr_label("show-panel-close"),
                a11y_label: tr_label("show-panel-close-accessible"),
                availability: ShowPanelActionAvailability::Available,
            },
            show_cuelist: ShowPanelActionDisplay {
                id: "show-panel-cuelist",
                label: tr_label("show-panel-cue-title"),
                a11y_label: tr_label("show-panel-return-cue-accessible"),
                availability: if matches!(mode, ShowPanelMode::Detail(_)) {
                    ShowPanelActionAvailability::Available
                } else {
                    ShowPanelActionAvailability::Unavailable
                },
            },
        }
    }
}

impl Default for ShowPanelChromeDisplay {
    fn default() -> Self {
        Self::for_mode(ShowPanelMode::default())
    }
}

/// Panel placement from the available card width (ADR 0063 task 006).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ShowPanelPlacement {
    /// The panel is beside the cards.
    #[default]
    Beside,
    /// The panel is below the cards.
    Below,
}

/// Plain layout dimensions supplied by the app (ADR 0063 task 006).
#[derive(Clone, Copy, Debug)]
pub(crate) struct ShowLayoutMetrics {
    pub(crate) sidebar_width: f32,
    pub(crate) sidebar_breakpoint: f32,
    pub(crate) panel_width: f32,
    pub(crate) closed_panel_width: f32,
}

/// Width class for the Show dashboard card grid.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum ShowWidthClass {
    /// One dashboard column.
    Compact,
    /// Two dashboard columns.
    Medium,
    /// Three dashboard columns.
    #[default]
    Wide,
}

const SHOW_GRID_MEDIUM_MIN: f32 = 712.0;
const SHOW_GRID_WIDE_MIN: f32 = 1_056.0;

impl ShowWidthClass {
    /// Returns the dashboard width class for a window width.
    #[must_use]
    pub(crate) fn for_window_width(window_width: f32) -> Self {
        if window_width < SHOW_GRID_MEDIUM_MIN {
            Self::Compact
        } else if window_width < SHOW_GRID_WIDE_MIN {
            Self::Medium
        } else {
            Self::Wide
        }
    }

    /// Returns the dashboard grid column count.
    #[must_use]
    pub(crate) const fn columns(self) -> u16 {
        match self {
            Self::Compact => 1,
            Self::Medium => 2,
            Self::Wide => 3,
        }
    }
}

/// Display-ready state for the `Show` screen mount.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ShowPageVm {
    /// Stable page title.
    pub(crate) title: &'static str,
    /// Current show playback state label.
    pub(crate) state_label: &'static str,
    /// Now-playing summary, present only while show playback is active.
    pub(crate) now_playing: Option<ShowNowPlayingDisplay>,
    /// Whether show playback is active (playing or paused).
    pub(crate) active: bool,
    /// Empty state shown when the cue is empty (ADR 0106 Decision 4).
    pub(crate) empty_state: Option<ShowEmptyStateDisplay>,
    /// The playlists of My playlists in the Curator Order. They show only
    /// with an empty cue (ADR 0106 Decision 4). The caller gives the rows
    /// from `playlist_curation::show_playlist_rows`.
    pub(crate) cue_playlists: Vec<ShowPlaylistRowDisplay>,
    /// Optional Source section; absent sections render nothing.
    pub(crate) source: Option<SourceSectionDisplay>,
    /// Optional Publisher section; absent sections render nothing.
    pub(crate) publisher: Option<PublisherSectionDisplay>,
    /// Optional Stream section; absent sections render nothing.
    pub(crate) stream: Option<StreamSectionDisplay>,
    /// Dashboard card summaries in `ShowCardKind` order.
    pub(crate) cards: Vec<ShowCardDisplay>,
    /// Checklist and controls above the cards (ADR 0105).
    pub(crate) on_air: Option<OnAirBandDisplay>,
    /// Available width before card padding and scrollbar clearance.
    pub(crate) card_area_width: f32,
    /// Panel placement from the available width.
    pub(crate) panel_placement: ShowPanelPlacement,
    /// Dashboard width class.
    pub(crate) width_class: ShowWidthClass,
    /// Current side-panel mode.
    pub(crate) panel_mode: ShowPanelMode,
    /// Whether the side panel is open.
    pub(crate) panel_open: bool,
    /// Side-panel chrome action display state.
    pub(crate) panel_chrome: ShowPanelChromeDisplay,
    /// Bottom log pane, independent of the side-panel mode.
    pub(crate) log_pane: ShowLogPaneDisplay,
    /// Queue and transport display projected by the existing queue VM.
    pub(crate) queue: QueueNowPlayingPageVm,
    /// Last command message, shown on this screen.
    ///
    /// Every broadcast command wrote its error to a field that only `Settings`
    /// rendered, so a failed action on `Show` looked like no action at all.
    pub(crate) status_message: Option<String>,
}

impl ShowPageVm {
    /// Apply scoped command dependencies without inventing remote service observations.
    #[must_use]
    pub(crate) fn with_feature_availability(
        mut self,
        features: crate::application::capability::FeatureAvailability,
        observations: &crate::application::capability::CapabilitySnapshot,
    ) -> Self {
        use crate::application::capability::Dependency;
        self.queue
            .apply_playback_availability(features.require(Dependency::Playback));
        if let Some(publisher) = &mut self.publisher {
            if features.require(Dependency::Publisher).is_err() {
                for service in &mut publisher.services {
                    for action in [
                        &mut service.actions.start,
                        &mut service.actions.stop,
                        &mut service.actions.reset,
                    ] {
                        action.availability = PublisherActionAvailability::Available;
                        action.label = tr_label("show-service-repair");
                        action.a11y_label = tr_label("show-service-repair-accessible").into();
                    }
                }
            }
            if let Some(event) = &mut publisher.event {
                if features.require(Dependency::MusicIndex).is_err() {
                    event.actions.create.availability = EventActionAvailability::Unavailable;
                    event.actions.replace.availability = EventActionAvailability::Unavailable;
                }
                if features.require(Dependency::Publisher).is_err() {
                    event.actions.attach.availability = EventActionAvailability::Unavailable;
                    event.actions.detach.availability = EventActionAvailability::Unavailable;
                }
                if features.require(Dependency::BackgroundRuntime).is_err() {
                    event.actions.check.availability = EventActionAvailability::Unavailable;
                    event.picker.availability = EventActionAvailability::Unavailable;
                }
                event.apply_repair_labels(features);
            }
        }
        if features.require(Dependency::Encoder).is_err() {
            if let Some(actions) = self
                .stream
                .as_mut()
                .and_then(|stream| stream.actions.as_mut())
            {
                actions.connect.availability = StreamActionAvailability::Available;
                actions.connect.label = tr_label("show-stream-repair");
                actions.connect.a11y_label =
                    tr_label("show-stream-repair-connect-accessible").into();
                actions.disconnect.availability = StreamActionAvailability::Available;
                actions.disconnect.label = tr_label("show-stream-repair");
                actions.disconnect.a11y_label =
                    tr_label("show-stream-repair-disconnect-accessible").into();
            }
        }
        for observation in observations
            .values()
            .filter(|entry| entry.failure.is_some())
        {
            let dependency = match observation.dependency {
                Dependency::Configuration(field) => {
                    super::startup::capabilities::configuration_dependency(field)
                }
                dependency => dependency,
            };
            let Some(kind) = show_card_for_dependency(dependency) else {
                continue;
            };
            if let Some(card) = self.cards.iter_mut().find(|card| card.kind == kind) {
                if !card.secondary.is_empty() {
                    card.secondary.push(' ');
                }
                card.secondary
                    .push_str(&super::startup::capabilities::observation_text(observation));
                card.state = ShowCardStateKind::Attention;
                tr_label("show-card-repair-needed").clone_into(&mut card.state_label);
                card.a11y_label = show_card_a11y_label(
                    card.title,
                    &card.state_label,
                    &card.primary,
                    &card.secondary,
                );
            }
        }
        self
    }

    /// ADR 0066: an unavailable query cannot establish that no show is active.
    #[must_use]
    pub(crate) fn with_execution_availability(
        mut self,
        availability: Result<(), crate::application::capability::ExecutionUnavailable>,
    ) -> Self {
        if let Err(reason) = availability {
            self.state_label = tr_label("show-page-unchecked");
            self.empty_state = Some(ShowEmptyStateDisplay {
                id: "show-unavailable-state",
                title: tr_label("show-page-unavailable"),
                subtitle: Some(tr_label("show-page-unavailable-detail")),
            });
            self.active = false;
            self.cue_playlists.clear();
            self.status_message = Some(reason.to_string());
        }
        self
    }

    /// Creates an idle Show page with no active playback.
    #[must_use]
    pub(crate) fn idle() -> Self {
        Self::from_queue(QueueNowPlayingPageVm::builder().build())
    }

    /// Projects the Show page from the existing queue display contract.
    #[must_use]
    pub(crate) fn from_queue(queue: QueueNowPlayingPageVm) -> Self {
        Self::from_queue_and_publisher(queue, None, ShowLogPaneDisplay::closed())
    }

    /// Projects the Show page from queue display and publisher service state.
    #[must_use]
    pub(crate) fn from_queue_and_publisher(
        queue: QueueNowPlayingPageVm,
        publisher_snapshot: Option<&broadcast_service_watch::BroadcastServiceWatchSnapshot>,
        log_pane: ShowLogPaneDisplay,
    ) -> Self {
        Self::from_queue_publisher_and_readiness(queue, publisher_snapshot, log_pane, None)
    }

    /// Projects the Show page from queue, publisher state, and readiness state.
    #[must_use]
    pub(crate) fn from_queue_publisher_and_readiness(
        queue: QueueNowPlayingPageVm,
        publisher_snapshot: Option<&broadcast_service_watch::BroadcastServiceWatchSnapshot>,
        log_pane: ShowLogPaneDisplay,
        readiness_snapshot: Option<&BroadcastReadinessSnapshot>,
    ) -> Self {
        Self::from_queue_publisher_readiness_and_event(
            queue,
            publisher_snapshot,
            log_pane,
            readiness_snapshot,
            None,
        )
    }

    /// Projects the Show page from queue, publisher, readiness, and event state.
    #[must_use]
    pub(crate) fn from_queue_publisher_readiness_and_event(
        queue: QueueNowPlayingPageVm,
        publisher_snapshot: Option<&broadcast_service_watch::BroadcastServiceWatchSnapshot>,
        log_pane: ShowLogPaneDisplay,
        readiness_snapshot: Option<&BroadcastReadinessSnapshot>,
        event_input: Option<&EventSectionInput>,
    ) -> Self {
        let state_label = transport_state_label(queue.transport.play_pause_state);
        let now_playing = queue
            .rows
            .iter()
            .find(|row| row.now_playing)
            .map(ShowNowPlayingDisplay::from_queue_row);
        let active = queue.transport.play_pause_state.is_active();
        let source = publisher_snapshot
            .and_then(|snapshot| SourceSectionDisplay::from_snapshot(snapshot, readiness_snapshot));
        let publisher_reachable = publisher_snapshot.is_some_and(|snapshot| {
            matches!(
                source_reachability(snapshot.units.as_slice()),
                SourceReachabilityState::Reachable
            )
        });
        let event =
            event_input.map(|input| EventSectionDisplay::from_input(input, publisher_reachable));
        let publisher =
            PublisherSectionDisplay::from_snapshot(publisher_snapshot, &log_pane, event);
        let stream = publisher_snapshot.map(StreamSectionDisplay::from_snapshot);
        let cards = show_cards(source.as_ref(), publisher.as_ref(), stream.as_ref());
        Self {
            title: tr_label("shell-sidebar-show"),
            state_label,
            now_playing,
            active,
            empty_state: queue.cue_is_empty().then_some(ShowEmptyStateDisplay {
                id: "show-empty-state",
                title: tr_label("show-page-select-playlist"),
                subtitle: None,
            }),
            cue_playlists: Vec::new(),
            source,
            publisher,
            stream,
            cards,
            on_air: None,
            card_area_width: 0.0,
            panel_placement: ShowPanelPlacement::default(),
            width_class: ShowWidthClass::default(),
            panel_mode: ShowPanelMode::default(),
            panel_open: true,
            status_message: None,
            panel_chrome: ShowPanelChromeDisplay::default(),
            log_pane,
            queue,
        }
    }

    /// Selects the cue or Library readiness count (ADR 0107 task 002)
    #[must_use]
    pub(crate) fn with_source_readiness(
        mut self,
        snapshot: Option<&BroadcastReadinessSnapshot>,
        player: ShowPlayer,
    ) -> Self {
        if let Some(source) = &mut self.source {
            let cue = (player == ShowPlayer::HitIt).then(|| self.queue.track_ids());
            source.readiness = snapshot
                .map(|snapshot| SourceReadinessDisplay::for_tracks(snapshot, cue.as_deref()));
            self.cards = show_cards(
                self.source.as_ref(),
                self.publisher.as_ref(),
                self.stream.as_ref(),
            );
        }
        self
    }

    /// Projects the on-air band and card state from readiness and host facts.
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "This projection builds card state and band actions from one snapshot."
    )]
    pub(crate) fn with_on_air_band(mut self, facts: OnAirFacts<'_>) -> Self {
        let cue_ready = !self.queue.cue_is_empty() && self.queue.cue_all_available();
        let stream_ready = self.stream.as_ref().is_some_and(|stream| {
            stream.actions.is_some()
                && !matches!(
                    stream.connection.state,
                    StreamConnectionState::NotInstalled | StreamConnectionState::NotReachable
                )
        });
        let event_live = self
            .publisher
            .as_ref()
            .and_then(|publisher| publisher.event.as_ref())
            .is_some_and(|event| event.event.state.state == EventState::Live);
        let event_selected = self
            .publisher
            .as_ref()
            .and_then(|publisher| publisher.event.as_ref())
            .is_some_and(|event| event.event.event_id.is_some());
        let information_ready = if facts.studio_feed_guid.is_some() {
            facts.studio.is_some_and(|studio| studio.information_ready)
        } else {
            event_live
        };
        let mixxx = facts.show_player.player == ShowPlayer::Mixxx;
        let sound_ready = facts.player_is_mpv && facts.mpv_ping_succeeded;
        let failure = facts
            .sequence
            .and_then(|sequence| sequence.failure.as_ref());
        let end_failures = facts
            .end
            .sequence
            .map_or(&[][..], |sequence| sequence.failures.as_slice());
        let instance_cause = facts.show_player.instance_cause();
        let go_cause = if let Some(cause) = instance_cause.clone() {
            Some(cause)
        } else if mixxx {
            if !stream_ready {
                Some(tr_label("show-stream-not-ready").to_owned())
            } else if !event_selected {
                Some(tr_label("show-go-no-event").to_owned())
            } else if facts.studio_feed_guid.is_some() && !information_ready {
                Some(tr_label("show-go-metadata-not-ready").to_owned())
            } else {
                None
            }
        } else if !(sound_ready && cue_ready) {
            Some(tr_label("show-source-not-ready").to_owned())
        } else if !stream_ready {
            Some(tr_label("show-stream-not-ready").to_owned())
        } else if !information_ready && facts.show_information.is_on() {
            Some(tr_label("show-go-metadata-not-ready").to_owned())
        } else {
            None
        };
        for card in &mut self.cards {
            // ADR 0105 Decision 5: each failed part shows on its card.
            let card_errors: Vec<&str> = end_failures
                .iter()
                .filter(|failure| {
                    card.kind
                        == match failure.part {
                            EndShowPart::Music => ShowCardKind::Source,
                            EndShowPart::Stream => ShowCardKind::Stream,
                            EndShowPart::ShowInformation => ShowCardKind::LiveMetadata,
                        }
                })
                .map(|failure| failure.error.as_str())
                .collect();
            let end_failed = !card_errors.is_empty();
            if end_failed {
                card.state = ShowCardStateKind::Failed;
                tr_label("show-card-failed").clone_into(&mut card.state_label);
                card.primary = card_errors.join(" ");
            }
            if let Some(failure) = failure {
                let owner = match failure.row {
                    OnAirRow::Sound | OnAirRow::ShowCue => ShowCardKind::Source,
                    OnAirRow::Stream => ShowCardKind::Stream,
                    OnAirRow::ShowInformation => ShowCardKind::LiveMetadata,
                };
                if card.kind == owner {
                    card.state = ShowCardStateKind::Failed;
                    tr_label("show-card-failed").clone_into(&mut card.state_label);
                    card.primary.clone_from(&failure.error);
                }
            }
            match card.kind {
                _ if end_failed => {}
                ShowCardKind::Source if !mixxx && (!sound_ready || !cue_ready) => {
                    card.state = ShowCardStateKind::Attention;
                    tr_label("show-card-attention").clone_into(&mut card.state_label);
                    if sound_ready {
                        tr_label("show-source-repair-needed").clone_into(&mut card.primary);
                    } else {
                        tr_label("show-source-select-mpv").clone_into(&mut card.primary);
                    }
                }
                ShowCardKind::LiveMetadata
                    if !mixxx && !information_ready && facts.show_information.is_on() =>
                {
                    card.state = ShowCardStateKind::Attention;
                    tr_label("show-card-attention").clone_into(&mut card.state_label);
                    card.primary = if event_live {
                        studio::StudioShowAction::Prepare.label().into()
                    } else {
                        tr_label("show-event-current-missing").into()
                    };
                }
                ShowCardKind::Stream => {
                    if !stream_ready {
                        card.state = ShowCardStateKind::Attention;
                        tr_label("show-card-attention").clone_into(&mut card.state_label);
                        tr_label("show-stream-unconfigured").clone_into(&mut card.primary);
                    } else if facts.end.stream_is_on {
                        if !facts.started.stream {
                            tr_label("show-stream-connected-elsewhere")
                                .clone_into(&mut card.state_label);
                        }
                        card.primary = self.stream.as_ref().map_or_else(
                            || tr_label("show-stream-unknown-signal").to_owned(),
                            |stream| stream.signal.label.to_owned(),
                        );
                        card.secondary = self
                            .stream
                            .as_ref()
                            .map_or_else(String::new, |stream| stream.listeners.label.clone());
                        if self
                            .stream
                            .as_ref()
                            .is_some_and(|stream| stream.signal.state == StreamSignalState::Absent)
                        {
                            card.state = ShowCardStateKind::Attention;
                            tr_label("show-card-attention").clone_into(&mut card.state_label);
                        }
                    }
                }
                _ => {}
            }
            if card.kind == ShowCardKind::LiveMetadata {
                if let Some(error) = facts
                    .studio
                    .and_then(|studio| studio.information_error.as_ref())
                {
                    card.state = ShowCardStateKind::Failed;
                    tr_label("show-card-failed").clone_into(&mut card.state_label);
                    card.primary.clone_from(error);
                }
            }
            card.a11y_label = show_card_a11y_label(
                card.title,
                &card.state_label,
                &card.primary,
                &card.secondary,
            );
        }
        let player_display = ShowPlayerDisplay::from_facts(&facts.show_player);
        // ADR 0111 Decision 8: the Live Metadata card shows each instance.
        if let Some(lines) = self
            .publisher
            .as_ref()
            .map(|publisher| &publisher.instances)
            .filter(|lines| !lines.is_empty())
        {
            let text = lines
                .iter()
                .map(ShowInstanceLine::text)
                .collect::<Vec<_>>()
                .join(". ");
            if let Some(card) = self
                .cards
                .iter_mut()
                .find(|card| card.kind == ShowCardKind::LiveMetadata)
            {
                card.secondary = if card.secondary.is_empty() {
                    text
                } else {
                    format!("{} {text}", card.secondary)
                };
                card.a11y_label = show_card_a11y_label(
                    card.title,
                    &card.state_label,
                    &card.primary,
                    &card.secondary,
                );
            }
        }
        if let Some(source) = &mut self.source {
            source.player = Some(player_display.clone());
        }
        if let Some(event) = self
            .publisher
            .as_mut()
            .and_then(|publisher| publisher.event.as_mut())
        {
            event.instance_notice.clone_from(&player_display.refusal);
        }
        if let Some(publisher) = &mut self.publisher {
            let station = facts.show_player.producer == ProducerKind::Liquidsoap;
            publisher.make_instance_available = !station;
            publisher.dj_grants = station.then(|| PublisherActionDisplay {
                id: "show-dj-grants".into(),
                label: tr_label("show-instance-dj-grants"),
                a11y_label: tr_label("show-instance-dj-grants-accessible").into(),
                availability: PublisherActionAvailability::Available,
            });
            publisher.stop_confirmation = station
                .then(|| StopConfirmationDisplay::for_station(facts.show_player.private_instance));
            if station {
                // ADR 0112 Decision 4: the station line has no Mixxx mark.
                for line in &mut publisher.instances {
                    line.holds_mixxx = false;
                }
            }
            publisher.service_refusal = facts.show_player.service_refusal();
            if publisher.service_refusal.is_some() {
                for service in &mut publisher.services {
                    service.actions.start.availability = PublisherActionAvailability::Unavailable;
                    service.actions.stop.availability = PublisherActionAvailability::Unavailable;
                    service.actions.reset.availability = PublisherActionAvailability::Unavailable;
                }
            }
        }
        let selected_title = self.queue.selected_cue_title();
        self.on_air = Some(OnAirBandDisplay {
            go_available: instance_cause.is_none()
                && if mixxx {
                    stream_ready
                        && event_selected
                        && (facts.studio_feed_guid.is_none() || information_ready)
                } else {
                    sound_ready
                        && cue_ready
                        && stream_ready
                        && (information_ready || !facts.show_information.is_on())
                }
                && (!facts.run_active || failure.is_some())
                && facts
                    .end
                    .sequence
                    .is_none_or(|sequence| sequence.next_step().is_none()),
            go_label: if failure.is_some() {
                tr_label("show-go-retry")
            } else {
                tr_label("show-go-action")
            },
            confirmation_title: tr_label("show-go-title"),
            confirmation_message: if mixxx {
                mixxx_go_confirmation(&facts.show_player)
            } else if let Some(title) = selected_title {
                tr_message("show-go-listeners-track", &[("title", title.into())])
            } else {
                tr_label("show-go-listeners-no-track").to_owned()
            },
            show_information_off: !facts.show_information.is_on(),
            end_show_available: (facts.end.music_is_on
                || (mixxx && facts.end.started.has_mixxx_parts())
                || (!mixxx && facts.end.started.private_stopped.is_some())
                || (facts.end.stream_is_on && facts.end.started.stream)
                || facts
                    .end
                    .services_that_are_on
                    .iter()
                    .any(|role| facts.end.started.services.contains(role)))
                && facts
                    .end
                    .sequence
                    .is_none_or(|sequence| sequence.next_step().is_none())
                && facts
                    .sequence
                    .is_none_or(|sequence| sequence.next_step().is_none()),
            end_confirmation: if mixxx || facts.end.started.private_stopped.is_some() {
                mixxx_end_confirmation(&facts.end)
            } else {
                EndShowConfirmation {
                    parts: [
                        facts
                            .end
                            .music_is_on
                            .then_some(tr_label("show-end-part-music")),
                        (facts.end.stream_is_on && facts.end.started.stream)
                            .then_some(tr_label("show-end-part-stream")),
                        facts
                            .end
                            .services_that_are_on
                            .iter()
                            .any(|role| facts.end.started.services.contains(role))
                            .then_some(tr_label("show-end-part-relay")),
                    ]
                    .into_iter()
                    .flatten()
                    .collect(),
                    notes: vec![
                        tr_label("show-end-relay-note").into(),
                        tr_label("show-end-cue-note").into(),
                    ],
                }
            },
            end_band: facts.end.end_band.and_then(|band| {
                band.seconds_left(facts.end.now)
                    .map(|seconds_left| EndBandDisplay {
                        message: tr_label("show-end-countdown-notice"),
                        seconds_left,
                    })
            }),
            go_cause: go_cause.clone(),
            go_a11y_label: go_cause.map_or_else(
                || tr_label("show-go-action").to_owned(),
                |cause| tr_message("show-go-unavailable-accessible", &[("cause", cause.into())]),
            ),
            failure_card: failure
                .map(|failure| match failure.row {
                    OnAirRow::Sound | OnAirRow::ShowCue => ShowCardKind::Source,
                    OnAirRow::Stream => ShowCardKind::Stream,
                    OnAirRow::ShowInformation => ShowCardKind::LiveMetadata,
                })
                .or_else(|| {
                    end_failures.first().map(|failure| match failure.part {
                        EndShowPart::Music => ShowCardKind::Source,
                        EndShowPart::Stream => ShowCardKind::Stream,
                        EndShowPart::ShowInformation => ShowCardKind::LiveMetadata,
                    })
                }),
            failure_text: failure
                .map(|failure| failure.error.clone())
                .or_else(|| end_failures.first().map(|failure| failure.error.clone())),
        });
        if let Some(item) = facts.studio.and_then(|studio| studio.current.as_ref()) {
            if let Some(band) = &mut self.on_air {
                let announcement = tr_message(
                    "show-go-studio-announcement",
                    &[("title", item.title.as_str().into())],
                );
                band.confirmation_message =
                    [band.confirmation_message.as_str(), &announcement].join("\n");
                band.end_confirmation.notes[0] = tr_label("show-end-studio-feed-note").into();
                band.end_confirmation.notes.push(tr_message(
                    "show-end-studio-item",
                    &[("title", item.title.as_str().into())],
                ));
            }
        }
        self
    }

    /// Cycles the Logs action and returns an identifier only when a read is needed.
    pub(crate) fn toggle_publisher_logs(
        &mut self,
        role: PublisherServiceRole,
    ) -> Option<ShowLogRequestId> {
        if self.log_pane.shows_role(role) {
            self.close_publisher_logs();
            return None;
        }
        let service = self
            .publisher
            .as_ref()?
            .services
            .iter()
            .find(|service| service.role == role)?;
        if service.logs.action.disabled() {
            return None;
        }
        let request = self
            .log_pane
            .begin_read(role, service.logs.unit_name.clone());
        self.log_pane.unit_name.clone_from(&service.unit_name);
        self.log_pane.header_status = Some(service.state.label());
        let heading = service_status(service.role, service.state.label());
        self.log_pane.service_detail = Some([heading, service.state.detail()].join("\n"));
        self.refresh_log_actions();
        Some(request)
    }

    /// Closes logs and invalidates the pending read without changing the detail panel.
    pub(crate) fn close_publisher_logs(&mut self) {
        self.log_pane.close();
        self.refresh_log_actions();
    }

    fn refresh_log_actions(&mut self) {
        if let Some(publisher) = &mut self.publisher {
            for service in &mut publisher.services {
                service.logs = service_logs(
                    service.role,
                    &service.logs.unit_name,
                    &service.state,
                    &self.log_pane,
                );
            }
        }
    }

    /// Applies a window-width projection to the Show dashboard.
    #[must_use]
    pub(crate) fn with_window_width(
        mut self,
        window_width: f32,
        metrics: ShowLayoutMetrics,
    ) -> Self {
        let content_width = (window_width
            - if window_width >= metrics.sidebar_breakpoint {
                metrics.sidebar_width
            } else {
                0.0
            })
        .max(0.0);
        self.panel_placement = if self.panel_open
            && content_width - metrics.panel_width < SHOW_GRID_MEDIUM_MIN / 2.0
        {
            ShowPanelPlacement::Below
        } else {
            ShowPanelPlacement::Beside
        };
        self.card_area_width = match (self.panel_open, self.panel_placement) {
            (true, ShowPanelPlacement::Below) => content_width,
            (true, ShowPanelPlacement::Beside) => content_width - metrics.panel_width,
            (false, _) => content_width - metrics.closed_panel_width,
        }
        .max(0.0);
        self.width_class = ShowWidthClass::for_window_width(self.card_area_width);
        self
    }

    /// Preserves panel mode and open state across a fresh Show projection.
    #[must_use]
    pub(crate) fn with_panel_state(mut self, panel_mode: ShowPanelMode, panel_open: bool) -> Self {
        self.set_panel_mode(panel_mode);
        self.panel_open = panel_open;
        self
    }

    /// Opens the panel in detail mode for a selected dashboard card.
    #[must_use]
    /// Selects a card, or closes the panel when that card is already open.
    ///
    /// A second select on the open card closes the panel, so the card behaves
    /// like the panel close control.
    pub(crate) fn select_card(self, kind: ShowCardKind) -> Self {
        if self.panel_open && self.panel_mode == ShowPanelMode::Detail(kind) {
            let mut closed = self;
            closed.panel_open = false;
            return closed;
        }
        self.show_card_detail(kind)
    }

    /// Marks one service as working, and disables its actions.
    ///
    /// An operator presses an action and the answer takes seconds: the command
    /// blocks, and then the watch actor reads the new state. This holds the row
    /// in the meantime. The retained command state determines when readback
    /// can replace it (ADR 0113).
    #[must_use]
    pub(crate) fn mark_service_working(mut self, role: PublisherServiceRole) -> Self {
        if let Some(publisher) = self.publisher.as_mut() {
            for service in &mut publisher.services {
                if service.role == role {
                    service.state = PublisherServiceStateDisplay::Working;
                    service.badge = service_badge(&service.state);
                    service.actions = service_actions(role, &service.state);
                }
            }
        }
        if let Some(publisher) = self.publisher.as_mut() {
            if role == PublisherServiceRole::Publisher {
                if let Some(event) = &mut publisher.event {
                    event.actions.attach.availability = EventActionAvailability::Unavailable;
                    event.actions.detach.availability = EventActionAvailability::Unavailable;
                    if let Some(primary) = &mut event.primary {
                        if matches!(
                            primary.intent,
                            EventControlIntent::Attach | EventControlIntent::Detach
                        ) {
                            primary.action.availability = EventActionAvailability::Unavailable;
                        }
                    }
                    for control in &mut event.overflow {
                        if control.intent == EventControlIntent::Detach {
                            control.action.availability = EventActionAvailability::Unavailable;
                        }
                    }
                }
            }
            publisher.update_summary();
        }
        self.cards = show_cards(
            self.source.as_ref(),
            self.publisher.as_ref(),
            self.stream.as_ref(),
        );
        self
    }

    /// Marks the stream encoder as working, and disables its actions.
    ///
    /// The connect command blocks and the watch actor then reads the new state,
    /// so without this a press has no visible effect for seconds.
    #[must_use]
    pub(crate) fn mark_stream_working(mut self) -> Self {
        if let Some(stream) = self.stream.as_mut() {
            stream.connection = StreamConnectionState::Working.display();
            stream.actions = stream_actions(true, StreamConnectionState::Working);
            stream.summary = tr_message(
                "show-stream-server-summary",
                &[
                    ("server", stream.server_label.as_str().into()),
                    ("state", stream.connection.label.into()),
                ],
            );
        }
        self.cards = show_cards(
            self.source.as_ref(),
            self.publisher.as_ref(),
            self.stream.as_ref(),
        );
        self
    }

    /// Apply retained transitions after every projection, including queue and event refreshes.
    #[must_use]
    pub(crate) fn with_command_state(mut self, commands: &ShowCommandState) -> Self {
        for target in commands.progress.keys() {
            self = match target {
                ShowCommandTarget::Service(role) => self.mark_service_working(*role),
                ShowCommandTarget::Stream => self.mark_stream_working(),
            };
        }
        self
    }

    /// Sets the message this screen shows, or clears it when the text is empty.
    #[must_use]
    pub(crate) fn with_status_message(mut self, message: &str) -> Self {
        let message = message.trim();
        self.status_message = (!message.is_empty()).then(|| message.to_owned());
        self
    }

    /// Opens one card's detail. Never toggles.
    ///
    /// An action that must land on a card, such as opening the log, calls this.
    /// `select_card` toggles, so it would close the panel the action needs.
    #[must_use]
    pub(crate) fn show_card_detail(mut self, kind: ShowCardKind) -> Self {
        self.set_panel_mode(ShowPanelMode::Detail(kind));
        self.panel_open = true;
        self
    }

    /// Returns the panel to cuelist mode and leaves it open.
    #[must_use]
    pub(crate) fn show_cuelist_panel(mut self) -> Self {
        self.set_panel_mode(ShowPanelMode::Cuelist);
        self.panel_open = true;
        self
    }

    /// Closes the side panel without changing its current mode.
    #[must_use]
    pub(crate) fn close_panel(mut self) -> Self {
        self.panel_open = false;
        self
    }

    /// Opens the side panel without changing its current mode.
    #[must_use]
    pub(crate) fn open_panel(mut self) -> Self {
        self.panel_open = true;
        self
    }

    /// Returns whether the page represents active show playback.
    #[must_use]
    pub(crate) const fn is_active(&self) -> bool {
        self.active
    }

    /// Gives the empty page the playlists to list. The rows show only with
    /// an empty cue (ADR 0106 Decision 4). The rows come from
    /// `playlist_curation::show_playlist_rows`.
    #[must_use]
    pub(crate) fn with_cue_playlists(mut self, rows: Vec<ShowPlaylistRowDisplay>) -> Self {
        if self
            .empty_state
            .is_some_and(|empty| empty.id == "show-empty-state")
        {
            self.cue_playlists = rows;
        }
        self
    }

    fn set_panel_mode(&mut self, panel_mode: ShowPanelMode) {
        self.panel_mode = panel_mode;
        self.panel_chrome = ShowPanelChromeDisplay::for_mode(panel_mode);
    }
}

fn show_cards(
    source: Option<&SourceSectionDisplay>,
    publisher: Option<&PublisherSectionDisplay>,
    stream: Option<&StreamSectionDisplay>,
) -> Vec<ShowCardDisplay> {
    ShowCardKind::ORDER
        .into_iter()
        .filter_map(|kind| match kind {
            ShowCardKind::Source => source.map(ShowCardDisplay::from_source),
            ShowCardKind::LiveMetadata => publisher.map(ShowCardDisplay::from_live_metadata),
            ShowCardKind::Stream => stream.map(ShowCardDisplay::from_stream),
        })
        .collect()
}

impl ShowCardDisplay {
    fn from_source(section: &SourceSectionDisplay) -> Self {
        Self::new(
            ShowCardKind::Source,
            section.reachability.label,
            source_card_state(section.reachability.state),
            non_empty_summary_line(&section.host_name, tr_label("show-source-unknown-host")),
            section
                .readiness
                .as_ref()
                .map_or_else(String::new, |readiness| readiness.count_label.clone()),
        )
    }

    fn from_live_metadata(section: &PublisherSectionDisplay) -> Self {
        let (state, primary) = live_metadata_card_state(section);
        let state_label = if state == ShowCardStateKind::Ok {
            tr_label("show-card-ready")
        } else {
            tr_label("show-card-not-ready")
        };
        Self::new(
            ShowCardKind::LiveMetadata,
            state_label,
            state,
            primary,
            section.summary.clone(),
        )
    }

    fn from_stream(section: &StreamSectionDisplay) -> Self {
        Self::new(
            ShowCardKind::Stream,
            section.connection.label,
            stream_card_state(section.connection.state),
            non_empty_summary_line(
                section.connection.label,
                tr_label("show-stream-unknown-connection"),
            ),
            section.listeners.label.clone(),
        )
    }

    fn new(
        kind: ShowCardKind,
        state_label: impl Into<String>,
        state: ShowCardStateKind,
        primary: String,
        secondary: String,
    ) -> Self {
        let title = kind.title();
        let state_label = state_label.into();
        let a11y_label = show_card_a11y_label(title, &state_label, &primary, &secondary);
        Self {
            kind,
            title,
            state_label,
            state,
            primary,
            secondary,
            a11y_label,
        }
    }
}

fn non_empty_summary_line(value: &str, fallback: &str) -> String {
    if value.trim().is_empty() {
        fallback.to_owned()
    } else {
        value.to_owned()
    }
}

fn show_card_a11y_label(title: &str, state_label: &str, primary: &str, secondary: &str) -> String {
    if secondary.trim().is_empty() {
        tr_message(
            "show-card-accessible",
            &[
                ("title", title.into()),
                ("state", state_label.into()),
                ("primary", primary.into()),
            ],
        )
    } else {
        tr_message(
            "show-card-with-detail-accessible",
            &[
                ("title", title.into()),
                ("state", state_label.into()),
                ("primary", primary.into()),
                ("secondary", secondary.into()),
            ],
        )
    }
}

const fn source_card_state(state: SourceReachabilityState) -> ShowCardStateKind {
    match state {
        SourceReachabilityState::Reachable => ShowCardStateKind::Ok,
        SourceReachabilityState::NotReachable => ShowCardStateKind::Failed,
        SourceReachabilityState::Unknown => ShowCardStateKind::Unknown,
    }
}

fn live_metadata_card_state(section: &PublisherSectionDisplay) -> (ShowCardStateKind, String) {
    let Some(event) = &section.event else {
        return (
            ShowCardStateKind::Unknown,
            tr_label("show-metadata-event-loading").to_owned(),
        );
    };
    if event.badge.kind != ShowCardStateKind::Ok {
        return (
            event.badge.kind,
            tr_message(
                "show-metadata-event-summary",
                &[("state", event.badge.label.into())],
            ),
        );
    }
    // The earliest unready row names the remedy; failures decide the section state.
    let first_unready = section
        .services
        .iter()
        .find(|service| service.badge.kind != ShowCardStateKind::Ok);
    if let Some(service) = first_unready {
        let state = if section
            .services
            .iter()
            .any(|service| service.badge.kind == ShowCardStateKind::Failed)
        {
            ShowCardStateKind::Failed
        } else {
            ShowCardStateKind::Attention
        };
        return (state, service_status(service.role, service.badge.label));
    }
    (
        ShowCardStateKind::Ok,
        tr_label("show-metadata-all-ready").to_owned(),
    )
}

const fn stream_card_state(state: StreamConnectionState) -> ShowCardStateKind {
    match state {
        StreamConnectionState::Connected => ShowCardStateKind::Ok,
        StreamConnectionState::Connecting
        | StreamConnectionState::Disconnected
        | StreamConnectionState::NotInstalled
        | StreamConnectionState::NotReachable => ShowCardStateKind::Attention,
        StreamConnectionState::Unknown | StreamConnectionState::Working => {
            ShowCardStateKind::Unknown
        }
    }
}

impl ShowNowPlayingDisplay {
    fn from_queue_row(row: &QueueRowDisplay) -> Self {
        Self {
            title: row.title.clone(),
            artist: row.artist.clone(),
            duration_label: row.duration_label.clone(),
            a11y_label: row.a11y_label.clone(),
        }
    }
}

impl SourceSectionDisplay {
    fn from_snapshot(
        snapshot: &broadcast_service_watch::BroadcastServiceWatchSnapshot,
        readiness_snapshot: Option<&BroadcastReadinessSnapshot>,
    ) -> Option<Self> {
        let host_name = snapshot.units.first()?.host_name.clone();
        let reachability = source_reachability(snapshot.units.as_slice()).display();
        let summary = tr_message(
            "show-source-host-summary",
            &[
                ("host", host_name.as_str().into()),
                ("state", reachability.label.into()),
            ],
        );
        Some(Self {
            title: tr_label("show-card-source"),
            summary,
            host_name,
            reachability,
            readiness: readiness_snapshot.map(SourceReadinessDisplay::from_snapshot),
            player: None,
        })
    }
}

impl SourceReadinessDisplay {
    const ID: &'static str = "source-readiness-row";
    const ACTION_ID: &'static str = "source-readiness-open";

    fn from_snapshot(snapshot: &BroadcastReadinessSnapshot) -> Self {
        Self::for_tracks(snapshot, None)
    }

    fn for_tracks(snapshot: &BroadcastReadinessSnapshot, cue: Option<&[i64]>) -> Self {
        if cue.is_some_and(<[i64]>::is_empty) {
            return Self {
                id: Self::ID,
                count_label: tr_label("show-source-empty-cue").to_owned(),
                detail: tr_label("show-source-add-cue").to_owned(),
                state: SourceReadinessState::Empty,
                action: Self::action(SourceReadinessActionAvailability::Unavailable),
            };
        }
        if let Some(error) = snapshot.error.as_ref() {
            return Self {
                id: Self::ID,
                count_label: tr_label("show-source-unavailable").to_owned(),
                detail: error.clone(),
                state: SourceReadinessState::Failed,
                action: Self::action(SourceReadinessActionAvailability::Unavailable),
            };
        }
        let Some(report) = snapshot.report.as_ref() else {
            return Self::checking();
        };

        let summary = cue.map_or(report.summary, |ids| report.summary_for_tracks(ids));
        let problem_count = summary.problem_count();
        let total = summary.ready + problem_count + summary.not_checked;
        if total == 0 {
            return Self {
                id: Self::ID,
                count_label: tr_label("show-source-empty-library").to_owned(),
                detail: tr_label("show-source-empty-library-detail").to_owned(),
                state: SourceReadinessState::Empty,
                action: Self::action(SourceReadinessActionAvailability::Unavailable),
            };
        }

        if problem_count == 0 && summary.not_checked == 0 {
            return Self {
                id: Self::ID,
                count_label: if cue.is_some() {
                    tr_message("show-source-cue-ready", &[("count", summary.ready.into())])
                } else {
                    tr_message(
                        "show-source-library-ready",
                        &[("count", summary.ready.into())],
                    )
                },
                detail: if cue.is_some() {
                    tr_label("show-source-ready-cue-detail")
                } else {
                    tr_label("show-source-ready-library-detail")
                }
                .to_owned(),
                state: SourceReadinessState::Ready,
                action: Self::action(SourceReadinessActionAvailability::Unavailable),
            };
        }

        Self {
            id: Self::ID,
            count_label: if summary.not_checked > 0 {
                if cue.is_some() {
                    tr_message(
                        "show-source-cue-not-checked",
                        &[("count", summary.not_checked.into())],
                    )
                } else {
                    tr_message(
                        "show-source-library-not-checked",
                        &[("count", summary.not_checked.into())],
                    )
                }
            } else {
                if cue.is_some() {
                    tr_message(
                        "show-source-cue-not-ready",
                        &[("count", problem_count.into())],
                    )
                } else {
                    tr_message(
                        "show-source-library-not-ready",
                        &[("count", problem_count.into())],
                    )
                }
            },
            detail: readiness_detail_label(&summary),
            state: SourceReadinessState::NeedsAttention,
            action: Self::action(SourceReadinessActionAvailability::Available),
        }
    }

    fn checking() -> Self {
        Self {
            id: Self::ID,
            count_label: tr_label("show-source-checking").to_owned(),
            detail: tr_label("show-source-checking-detail").to_owned(),
            state: SourceReadinessState::Checking,
            action: Self::action(SourceReadinessActionAvailability::Unavailable),
        }
    }

    fn action(availability: SourceReadinessActionAvailability) -> SourceReadinessActionDisplay {
        SourceReadinessActionDisplay {
            id: Self::ACTION_ID,
            label: tr_label("show-source-issues-open"),
            a11y_label: tr_label("show-source-issues-accessible").to_owned(),
            availability,
        }
    }
}

impl EventSectionDisplay {
    fn apply_repair_labels(
        &mut self,
        features: crate::application::capability::FeatureAvailability,
    ) {
        use crate::application::capability::Dependency;
        let primary = self.primary.iter_mut().map(|control| (control, false));
        let overflow = self.overflow.iter_mut().map(|control| (control, true));
        for (control, in_overflow) in primary.chain(overflow) {
            let dependency = match control.intent {
                EventControlIntent::Create | EventControlIntent::Replace => Dependency::MusicIndex,
                EventControlIntent::ReadTargets
                | EventControlIntent::Attach
                | EventControlIntent::Detach => Dependency::Publisher,
                EventControlIntent::CopyFeedTag => continue,
                _ => Dependency::BackgroundRuntime,
            };
            if features.require(dependency).is_err() && !control.action.disabled() {
                control.action.label = tr_label("show-event-repair");
                control.action.a11y_label = repair_event_accessible(
                    control.intent,
                    in_overflow,
                    &self.attach_target_name,
                    self.replaced_event_id.as_deref(),
                    self.target.target_name.as_deref(),
                );
            }
        }
    }

    fn from_input(input: &EventSectionInput, publisher_reachable: bool) -> Self {
        let event = EventSelectionDisplay::from_input(input.selected_event.as_ref());
        let target = EventTargetAttachmentDisplay::from_input(input);
        let feed_tag = input.selected_event.as_ref().and_then(feed_tag_for_event);
        let hint = event_hint(input)
            .or_else(|| dead_reserved_hint(input))
            .or_else(|| event_result_hint(input));
        let mut actions = EventActionsDisplay::from_state(
            &event,
            &target,
            input.attach_target_name.trim(),
            publisher_reachable,
            &input.feedback,
            feed_tag.is_some(),
        );
        if input.registry.status != EventRegistryStatus::Loaded
            || input.registry.selected_id.is_some()
            || !input.registry.events.is_empty()
        {
            actions.create.availability = EventActionAvailability::Unavailable;
        }
        if input.registry.status != EventRegistryStatus::Loaded {
            actions.add_reserved.availability = EventActionAvailability::Unavailable;
        }
        if input.feedback.verification_failure.is_some() {
            actions.attach.availability = EventActionAvailability::Unavailable;
            actions.replace.availability = EventActionAvailability::Unavailable;
        }
        let replaced_event_id = match &input.targets {
            EventTargetListInput::Loaded { targets } => targets
                .iter()
                .find(|target| target.name == input.attach_target_name.trim())
                .filter(|target| Some(target.event_id.as_str()) != event.event_id.as_deref())
                .map(|target| target.event_id.clone()),
            _ => None,
        };
        if let Some(event_id) = &replaced_event_id {
            actions.attach.a11y_label = tr_message(
                "show-event-attach-replace-accessible",
                &[
                    ("event", event_id.as_str().into()),
                    ("target", input.attach_target_name.trim().into()),
                ],
            );
        }
        let summary = match &event.event_id {
            Some(event_id) => tr_message(
                "show-event-target-summary",
                &[
                    ("event", event_id.as_str().into()),
                    ("state", target.label.as_str().into()),
                ],
            ),
            None => event.state.label.to_owned(),
        };

        Self {
            context: input.context.clone(),
            badge: event_badge(input, &target),
            activity: (input.feedback.check == EventCommandState::Working
                || input.feedback.target_read == EventCommandState::Working)
                .then_some(tr_label("show-event-checking")),
            picker: event_picker(input, &event),
            primary: event_primary(input, &actions),
            overflow: event_overflow(input, &actions),
            logs: event_control("show-event-logs", tr_label("show-logs-action"), true),
            diagnostics: event_diagnostics(input),
            title: tr_label("show-event-title"),
            registration_message: input.feedback.registration_message(),
            check_message: input.feedback.check_message(),
            summary,
            event,
            target,
            feed_tag,
            hint,
            actions,
            attach_confirmation: attach_confirmation(input),
            attach_target_name: input.attach_target_name.trim().to_owned(),
            replaced_event_id,
            instance_notice: None,
        }
    }
}

impl EventSelectionDisplay {
    fn from_input(input: Option<&EventSelectionInput>) -> Self {
        let Some(input) = input else {
            return Self {
                label: tr_label("show-event-selection-empty").to_owned(),
                event_id: None,
                endpoint: None,
                token_path: None,
                state: EventState::None.localized_display(),
                kind: None,
            };
        };

        Self {
            label: input
                .label
                .as_deref()
                .map(str::trim)
                .filter(|label| !label.is_empty())
                .unwrap_or(&input.event_id)
                .to_owned(),
            event_id: Some(input.event_id.clone()),
            endpoint: Some(input.endpoint.clone()),
            token_path: Some(input.token_path.clone()),
            state: input.state.localized_display(),
            kind: Some(input.kind),
        }
    }
}

impl EventTargetAttachmentDisplay {
    fn from_input(input: &EventSectionInput) -> Self {
        let Some(selected_event) = input.selected_event.as_ref() else {
            return Self::not_attached(tr_label("show-event-target-no-event"));
        };

        match &input.targets {
            EventTargetListInput::Loaded { targets } => targets
                .iter()
                .find(|target| {
                    !input.attach_target_name.trim().is_empty()
                        && target.name == input.attach_target_name.trim()
                        && target.event_id == selected_event.event_id
                })
                .map_or_else(
                    || Self::not_attached(tr_label("show-event-target-different")),
                    |target| Self::attached(&target.name),
                ),
            EventTargetListInput::Unknown => Self {
                state: EventTargetAttachmentState::Unknown,
                label: tr_label("show-event-target-unknown").to_owned(),
                target_name: None,
                detail: tr_label("show-event-target-unread").to_owned(),
            },
            EventTargetListInput::CommandsUnavailable => Self {
                state: EventTargetAttachmentState::CommandsUnavailable,
                label: tr_label("show-event-target-commands-missing").to_owned(),
                target_name: None,
                detail: tr_label("show-event-target-commands-detail").to_owned(),
            },
            EventTargetListInput::NotReachable => Self {
                state: EventTargetAttachmentState::NotReachable,
                label: tr_label("show-event-target-host-unreachable").to_owned(),
                target_name: None,
                detail: tr_label("show-event-target-host-unreachable-detail").to_owned(),
            },
            EventTargetListInput::Failed { detail } => Self {
                state: EventTargetAttachmentState::Failed,
                label: tr_label("show-event-target-list-failed").to_owned(),
                target_name: None,
                detail: detail.clone(),
            },
        }
    }

    fn attached(target_name: &str) -> Self {
        let target_name = target_name.trim();
        if target_name.is_empty() {
            return Self::not_attached(tr_label("show-event-target-empty-name"));
        }
        Self {
            state: EventTargetAttachmentState::Attached,
            label: target_name.to_owned(),
            target_name: Some(target_name.to_owned()),
            detail: tr_label("show-event-target-attached-detail").to_owned(),
        }
    }

    fn not_attached(detail: &str) -> Self {
        Self {
            state: EventTargetAttachmentState::NotAttached,
            label: tr_label("show-event-target-not-attached-summary").to_owned(),
            target_name: None,
            detail: detail.to_owned(),
        }
    }
}

impl EventActionsDisplay {
    fn from_state(
        event: &EventSelectionDisplay,
        target: &EventTargetAttachmentDisplay,
        attach_target_name: &str,
        publisher_reachable: bool,
        feedback: &EventCommandFeedback,
        feed_tag_ready: bool,
    ) -> Self {
        let has_event = event.event_id.is_some();
        let event_live_enough = matches!(event.state.state, EventState::Live);
        let commands_ready = matches!(
            target.state,
            EventTargetAttachmentState::Attached | EventTargetAttachmentState::NotAttached
        );
        let attach_available = !feedback.working()
            && has_event
            && event_live_enough
            && publisher_reachable
            && commands_ready
            && matches!(target.state, EventTargetAttachmentState::NotAttached)
            && !attach_target_name.is_empty();
        let detach_available = !feedback.working()
            && has_event
            && publisher_reachable
            && commands_ready
            && matches!(target.state, EventTargetAttachmentState::Attached);

        Self {
            create: registry_action_display(
                "event-create",
                tr_label("show-event-create"),
                tr_label("show-event-create-accessible"),
                event.state.state == EventState::None && !feedback.working(),
            ),
            replace: registry_action_display(
                "event-replace",
                tr_label("show-event-replace"),
                tr_label("show-event-replace-accessible"),
                // ADR 0110 Decision 5: a reserved row has no Replace.
                event.state.state == EventState::Dead
                    && event.kind == Some(EventKind::Created)
                    && !feedback.working(),
            ),
            check: registry_action_display(
                "event-check",
                if matches!(feedback.check, EventCommandState::Failed { .. }) {
                    tr_label("show-event-retry-check")
                } else {
                    tr_label("show-event-check")
                },
                tr_label("show-event-check-accessible"),
                event.state.state != EventState::None && !feedback.working(),
            ),
            copy_feed_tag: registry_action_display(
                "event-copy-feed-tag",
                tr_label("show-event-copy-tag"),
                if has_event && !feed_tag_ready {
                    tr_label("show-event-copy-tag-no-host-accessible")
                } else {
                    tr_label("show-event-copy-tag-accessible")
                },
                feed_tag_ready,
            ),
            attach: EventActionDisplay {
                id: "event-target-attach",
                label: tr_label("show-event-attach"),
                a11y_label: if attach_target_name.is_empty() {
                    tr_label("show-event-attach-accessible").to_owned()
                } else {
                    tr_message(
                        "show-event-attach-target-accessible",
                        &[("target", attach_target_name.into())],
                    )
                },
                availability: event_action_availability(attach_available),
            },
            detach: EventActionDisplay {
                id: "event-target-detach",
                label: tr_label("show-event-detach"),
                a11y_label: target.target_name.as_ref().map_or_else(
                    || tr_label("show-event-detach-accessible").to_owned(),
                    |target_name| {
                        tr_message(
                            "show-event-detach-target-accessible",
                            &[("target", target_name.as_str().into())],
                        )
                    },
                ),
                availability: event_action_availability(detach_available),
            },
            add_reserved: registry_action_display(
                "event-add-reserved",
                tr_label("show-event-add-reserved"),
                tr_label("show-event-add-reserved-accessible"),
                !feedback.working(),
            ),
        }
    }
}

fn registry_action_display(
    id: &'static str,
    label: &'static str,
    a11y_label: &str,
    available: bool,
) -> EventActionDisplay {
    EventActionDisplay {
        id,
        label,
        a11y_label: a11y_label.to_owned(),
        availability: event_action_availability(available),
    }
}

fn event_hint(input: &EventSectionInput) -> Option<String> {
    let event = input.selected_event.as_ref()?;
    (input.remote_host && event.token_file_missing)
        .then(|| tr_label("show-event-token-missing").to_owned())
}

/// The two `podcast:liveValue` tags name the relay of the event (ADR 0113 §The Broadcast
/// Sections Live In Show, changed by Studio ADR 0323 item 13).
///
/// The Socket.IO tag is first, because a listener app reads the first tag that it can
/// parse. The `musicindex` tag follows on the next line. The tags are absent when the
/// stored endpoint of the event gives no URI.
fn feed_tag_for_event(event: &EventSelectionInput) -> Option<String> {
    let socket_io = live_value_uri(&event.endpoint, &event.event_id).ok()?;
    let musicindex = live_item_uri(&event.endpoint, &event.event_id).ok()?;
    Some(format!(
        "<podcast:liveValue uri=\"{}\" protocol=\"socket.io\"/>\n\
         <podcast:liveValue uri=\"{}\" protocol=\"musicindex\"/>",
        escape_xml_attribute(&socket_io),
        escape_xml_attribute(&musicindex)
    ))
}

fn escape_xml_attribute(value: &str) -> String {
    value.chars().fold(String::new(), |mut escaped, character| {
        match character {
            '&' => escaped.push_str("&amp;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            _ => escaped.push(character),
        }
        escaped
    })
}

const fn event_action_availability(available: bool) -> EventActionAvailability {
    if available {
        EventActionAvailability::Available
    } else {
        EventActionAvailability::Unavailable
    }
}

/// Confirmation text of "Go on air" for a show that Mixxx plays (ADR 0111 Decision 6).
fn mixxx_go_confirmation(facts: &ShowPlayerFacts<'_>) -> String {
    let SelectedInstance::Show(instance) = facts.selected else {
        return String::new();
    };
    let mut sentences = Vec::new();
    if facts.selected_event_on_station {
        sentences.push(tr_label("show-go-station-connect-audio"));
        sentences.push(tr_label("show-go-station-hear-dj"));
    }
    let switch = tr_message(
        "show-go-mixxx-switch",
        &[
            ("private", facts.private_instance.into()),
            ("instance", instance.into()),
        ],
    );
    sentences.extend([
        switch.as_str(),
        tr_label("show-instance-mixxx-track-data"),
        tr_label("show-go-mixxx-prior-track"),
    ]);
    sentences.join(" ")
}

/// Confirmation text of "End show" for a show that Mixxx plays (ADR 0111 Decision 7).
fn mixxx_end_confirmation(facts: &EndShowFacts<'_>) -> EndShowConfirmation {
    EndShowConfirmation {
        parts: [
            facts
                .started
                .recording
                .then_some(tr_label("show-end-part-recording")),
            (facts.stream_is_on && facts.started.stream)
                .then_some(tr_label("show-end-part-stream")),
            facts
                .started
                .show_instance
                .is_some()
                .then_some(tr_label("show-end-part-show-services")),
            facts
                .started
                .private_stopped
                .is_some()
                .then_some(tr_label("show-end-part-private-producer")),
        ]
        .into_iter()
        .flatten()
        .collect(),
        notes: vec![
            tr_label("show-end-relay-note").into(),
            tr_label("show-end-mixxx-note").into(),
        ],
    }
}

impl PublisherSectionDisplay {
    fn from_snapshot(
        snapshot: Option<&broadcast_service_watch::BroadcastServiceWatchSnapshot>,
        log_pane: &ShowLogPaneDisplay,
        event: Option<EventSectionDisplay>,
    ) -> Option<Self> {
        if snapshot.is_none_or(|snapshot| snapshot.units.is_empty()) && event.is_none() {
            return None;
        }
        let event = event.or_else(|| {
            Some(EventSectionDisplay::from_input(
                &EventSectionInput {
                    publisher_instance: String::new(),
                    liveness_confirmed: true,
                    registry: EventRegistryInput {
                        status: EventRegistryStatus::Loading,
                        ..EventRegistryInput::default()
                    },
                    feedback: EventCommandFeedback::default(),
                    selected_event: None,
                    targets: EventTargetListInput::Unknown,
                    attach_target_name: String::new(),
                    context: String::new(),
                    request: 0,
                    remote_host: false,
                },
                false,
            ))
        });
        let services = [
            PublisherServiceRole::Producer,
            PublisherServiceRole::Publisher,
        ]
        .into_iter()
        .map(|role| {
            let units: Vec<_> = snapshot
                .into_iter()
                .flat_map(|snapshot| &snapshot.units)
                .filter(|unit| unit.role == role)
                .collect();
            if let [unit] = units.as_slice() {
                PublisherServiceDisplay::from_snapshot(unit, log_pane)
            } else {
                let state =
                    PublisherServiceStateDisplay::from_service_state(&ServiceState::Unknown);
                let label = service_label(role);
                PublisherServiceDisplay {
                    role,
                    id: format!("publisher-service-{}", service_id_seed(role)),
                    label,
                    unit_name: tr_label("show-service-unavailable").to_owned(),
                    badge: ShowItemBadge::new(
                        ShowCardStateKind::Unknown,
                        tr_label("show-service-unavailable"),
                    ),
                    actions: service_actions(role, &state),
                    logs: service_logs(role, "Status unavailable", &state, log_pane),
                    state,
                }
            }
        })
        .collect();
        let mut section = Self {
            studio: None,
            title: tr_label("show-card-live-metadata"),
            summary: String::new(),
            event,
            services,
            instances: ShowInstanceLine::from_snapshot(snapshot),
            service_refusal: None,
            make_instance_available: true,
            dj_grants: None,
            stop_confirmation: None,
        };
        section.update_summary();
        Some(section)
    }

    fn update_summary(&mut self) {
        if live_metadata_card_state(self).0 == ShowCardStateKind::Ok {
            tr_label("show-metadata-ready")
        } else {
            tr_label("show-metadata-not-ready")
        }
        .clone_into(&mut self.summary);
    }
}

impl PublisherServiceDisplay {
    fn from_snapshot(
        snapshot: &broadcast_service_watch::BroadcastServiceUnitSnapshot,
        log_pane: &ShowLogPaneDisplay,
    ) -> Self {
        let state = PublisherServiceStateDisplay::from_service_state(&snapshot.state);
        let label = service_label(snapshot.role);
        let id_seed = service_id_seed(snapshot.role);
        let unit_name = snapshot.unit_name.clone();
        Self {
            badge: service_badge(&state),
            role: snapshot.role,
            id: format!("publisher-service-{id_seed}"),
            label,
            unit_name: unit_name.clone(),
            actions: service_actions(snapshot.role, &state),
            logs: service_logs(snapshot.role, &unit_name, &state, log_pane),
            state,
        }
    }
}

impl StreamSectionDisplay {
    fn from_snapshot(snapshot: &broadcast_service_watch::BroadcastServiceWatchSnapshot) -> Self {
        let encoder = &snapshot.encoder;
        let connection = stream_connection_state(encoder.status.state).display();
        let signal = stream_signal_state(encoder.status.signal).display();
        let recording = stream_recording_display(&encoder.status.recording);
        let summary = tr_message(
            "show-stream-server-summary",
            &[
                ("server", encoder.server_name.as_str().into()),
                ("state", connection.label.into()),
            ],
        );
        Self {
            title: tr_label("show-card-stream"),
            summary,
            server_label: encoder.server_name.clone(),
            connection,
            signal,
            recording,
            listeners: stream_listeners_display(encoder.status.listeners),
            encoder_song: encoder.status.song.clone(),
            stream_elapsed_label: encoder.status.stream_seconds.map(elapsed_label),
            actions: stream_actions(encoder.configured, connection.state),
        }
    }
}

fn stream_connection_state(state: EncoderState) -> StreamConnectionState {
    match state {
        EncoderState::Connected => StreamConnectionState::Connected,
        EncoderState::Connecting => StreamConnectionState::Connecting,
        EncoderState::Disconnected => StreamConnectionState::Disconnected,
        EncoderState::NotInstalled => StreamConnectionState::NotInstalled,
        EncoderState::NotReachable => StreamConnectionState::NotReachable,
        EncoderState::Unknown => StreamConnectionState::Unknown,
    }
}

fn stream_signal_state(state: AudioSignalState) -> StreamSignalState {
    match state {
        AudioSignalState::Present => StreamSignalState::Present,
        AudioSignalState::Absent => StreamSignalState::Absent,
        AudioSignalState::Unknown => StreamSignalState::Unknown,
    }
}

fn stream_recording_display(recording: &RecordingState) -> StreamRecordingDisplay {
    match recording {
        RecordingState::Recording { seconds, path } => StreamRecordingDisplay {
            state: StreamRecordingState::Recording,
            label: tr_label("show-stream-recording"),
            detail: tr_label("show-stream-recording-detail"),
            elapsed_label: seconds.map(elapsed_label),
            path: path.clone(),
            icon_role: StreamStateIconRole::Success,
        },
        RecordingState::Stopped { seconds, path } => StreamRecordingDisplay {
            state: StreamRecordingState::Stopped,
            label: tr_label("show-stream-recording-stopped"),
            detail: tr_label("show-stream-recording-stopped-detail"),
            elapsed_label: seconds.map(elapsed_label),
            path: path.clone(),
            icon_role: StreamStateIconRole::Info,
        },
        RecordingState::Unknown => StreamRecordingDisplay {
            state: StreamRecordingState::Unknown,
            label: tr_label("show-stream-recording-unknown"),
            detail: tr_label("show-stream-recording-unknown-detail"),
            elapsed_label: None,
            path: None,
            icon_role: StreamStateIconRole::Info,
        },
    }
}

fn stream_listeners_display(listeners: ListenerCount) -> StreamListenersDisplay {
    match listeners {
        ListenerCount::Known(count) => StreamListenersDisplay {
            label: tr_message(
                "show-stream-listener-count",
                &[(
                    "count",
                    (usize::try_from(count).unwrap_or(usize::MAX)).into(),
                )],
            ),
            detail: tr_label("show-stream-listeners-detail"),
            known: true,
        },
        ListenerCount::Unknown => StreamListenersDisplay {
            label: tr_label("show-stream-listeners-unknown").to_owned(),
            detail: tr_label("show-stream-listeners-unknown-detail"),
            known: false,
        },
    }
}

/// Names each reason a track is not ready, and drops a reason with no tracks.
///
/// A library row with no download is not a missing file. The operator fixes the
/// two with different actions, so the two never share a phrase. ADR 0076
/// Decisions 7 and 9 add the removed track and the out-of-date route.
fn readiness_detail_label(summary: &BroadcastReadinessSummary) -> String {
    let BroadcastReadinessSummary {
        no_route_tag,
        no_routes_upstream,
        file_missing,
        not_downloaded,
        route_out_of_date,
        removed_from_feed,
        ready: _,
        not_checked,
    } = *summary;
    let mut parts = Vec::new();
    if not_checked > 0 {
        parts.push(tr_message(
            "show-source-problem-not-checked",
            &[("count", not_checked.into())],
        ));
    }
    if removed_from_feed > 0 {
        parts.push(tr_message(
            "show-source-problem-removed-from-feed",
            &[("count", removed_from_feed.into())],
        ));
    }
    if route_out_of_date > 0 {
        parts.push(tr_message(
            "show-source-problem-route-out-of-date",
            &[("count", route_out_of_date.into())],
        ));
    }
    if no_route_tag > 0 {
        parts.push(tr_message(
            "show-source-problem-no-route-tag",
            &[("count", no_route_tag.into())],
        ));
    }
    if no_routes_upstream > 0 {
        parts.push(tr_message(
            "show-source-problem-no-routes-upstream",
            &[("count", no_routes_upstream.into())],
        ));
    }
    if file_missing > 0 {
        parts.push(tr_message(
            "show-source-problem-file-missing",
            &[("count", file_missing.into())],
        ));
    }
    if not_downloaded > 0 {
        parts.push(tr_message(
            "show-source-problem-not-downloaded",
            &[("count", not_downloaded.into())],
        ));
    }
    if parts.is_empty() {
        return tr_label("show-source-ready-detail").to_owned();
    }
    tr_message(
        "show-source-problem-summary",
        &[(
            "parts",
            (parts.join(tr_label("show-source-problem-separator"))).into(),
        )],
    )
}

fn stream_actions(
    configured: bool,
    connection: StreamConnectionState,
) -> Option<StreamActionsDisplay> {
    if !configured || matches!(connection, StreamConnectionState::NotInstalled) {
        return None;
    }

    Some(StreamActionsDisplay {
        connect: StreamActionDisplay {
            id: "stream-connect",
            label: tr_label("show-stream-connect"),
            a11y_label: tr_label("show-stream-connect-accessible").to_owned(),
            availability: stream_action_availability(matches!(
                connection,
                StreamConnectionState::Disconnected
            )),
        },
        disconnect: StreamActionDisplay {
            id: "stream-disconnect",
            label: tr_label("show-stream-disconnect"),
            a11y_label: tr_label("show-stream-disconnect-accessible").to_owned(),
            availability: stream_action_availability(matches!(
                connection,
                StreamConnectionState::Connected
            )),
        },
    })
}

const fn stream_action_availability(available: bool) -> StreamActionAvailability {
    if available {
        StreamActionAvailability::Available
    } else {
        StreamActionAvailability::Unavailable
    }
}

fn elapsed_label(seconds: u64) -> String {
    fmt_duration(i64::try_from(seconds).unwrap_or(i64::MAX))
}

fn service_role_key(role: PublisherServiceRole) -> &'static str {
    match role {
        PublisherServiceRole::Publisher => "relay-sender",
        PublisherServiceRole::Producer => "producer",
    }
}

fn service_status(role: PublisherServiceRole, state: &str) -> String {
    tr_message(
        "show-service-summary",
        &[
            ("role", service_role_key(role).into()),
            ("state", state.into()),
        ],
    )
}

fn service_actions(
    role: PublisherServiceRole,
    state: &PublisherServiceStateDisplay,
) -> PublisherServiceActionsDisplay {
    let id_seed = service_id_seed(role);
    PublisherServiceActionsDisplay {
        start: PublisherActionDisplay {
            id: format!("publisher-{id_seed}-start"),
            label: tr_label("show-service-start"),
            a11y_label: tr_message(
                "show-service-start-accessible",
                &[("role", service_role_key(role).into())],
            ),
            availability: availability(matches!(state, PublisherServiceStateDisplay::Inactive)),
        },
        stop: PublisherActionDisplay {
            id: format!("publisher-{id_seed}-stop"),
            label: tr_label("show-service-stop"),
            a11y_label: tr_message(
                "show-service-stop-accessible",
                &[("role", service_role_key(role).into())],
            ),
            availability: availability(matches!(state, PublisherServiceStateDisplay::Active)),
        },
        reset: PublisherActionDisplay {
            id: format!("publisher-{id_seed}-reset"),
            label: tr_label("show-service-reset"),
            a11y_label: tr_message(
                "show-service-reset-accessible",
                &[("role", service_role_key(role).into())],
            ),
            availability: availability(matches!(
                state,
                PublisherServiceStateDisplay::Failed { .. }
            )),
        },
    }
}

fn service_logs(
    role: PublisherServiceRole,
    unit_name: &str,
    state: &PublisherServiceStateDisplay,
    log_pane: &ShowLogPaneDisplay,
) -> PublisherLogsDisplay {
    let id_seed = service_id_seed(role);
    PublisherLogsDisplay {
        unit_name: unit_name.to_owned(),
        line_count: PUBLISHER_LOG_LINE_COUNT,
        open: log_pane.shows_role(role),
        action: PublisherActionDisplay {
            id: format!("publisher-{id_seed}-logs"),
            label: tr_label("show-logs-action"),
            a11y_label: tr_message(
                "show-service-logs-accessible",
                &[("role", service_role_key(role).into())],
            ),
            availability: availability(
                log_pane.shows_role(role)
                    || !matches!(state, PublisherServiceStateDisplay::NotReachable),
            ),
        },
    }
}

fn source_reachability(
    units: &[broadcast_service_watch::BroadcastServiceUnitSnapshot],
) -> SourceReachabilityState {
    if units
        .iter()
        .any(|unit| matches!(unit.state, ServiceState::ProgramNotInstalled))
    {
        return SourceReachabilityState::Unknown;
    }
    if units
        .iter()
        .any(|unit| matches!(unit.state, ServiceState::NotReachable))
    {
        return SourceReachabilityState::NotReachable;
    }
    if units
        .iter()
        .all(|unit| matches!(unit.state, ServiceState::Unknown))
    {
        return SourceReachabilityState::Unknown;
    }
    SourceReachabilityState::Reachable
}

const fn availability(available: bool) -> PublisherActionAvailability {
    if available {
        PublisherActionAvailability::Available
    } else {
        PublisherActionAvailability::Unavailable
    }
}

fn service_label(role: PublisherServiceRole) -> &'static str {
    match role {
        PublisherServiceRole::Publisher => tr_label("show-service-relay-sender"),
        PublisherServiceRole::Producer => tr_label("show-service-producer"),
    }
}

const fn service_id_seed(role: PublisherServiceRole) -> &'static str {
    match role {
        PublisherServiceRole::Publisher => "relay sender",
        PublisherServiceRole::Producer => "producer",
    }
}

fn transport_state_label(state: TransportState) -> &'static str {
    match state {
        TransportState::Empty | TransportState::Stopped => tr_label("show-transport-idle"),
        TransportState::Starting => tr_label("playlist-player-starting"),
        TransportState::Playing => tr_label("playlist-cue-playing"),
        TransportState::Paused => tr_label("show-transport-paused"),
        TransportState::Failed => tr_label("show-transport-failed"),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn adr_0162_show_counts_apply_english_plurals_and_grouping() {
        for (key, one, two) in [
            ("show-source-cue-ready", "1 track ready", "2 tracks ready"),
            (
                "show-source-library-ready",
                "1 Library track ready",
                "2 Library tracks ready",
            ),
            (
                "show-source-cue-not-checked",
                "1 track not checked",
                "2 tracks not checked",
            ),
            (
                "show-source-library-not-checked",
                "1 Library track not checked",
                "2 Library tracks not checked",
            ),
            (
                "show-source-cue-not-ready",
                "1 track not ready",
                "2 tracks not ready",
            ),
            (
                "show-source-library-not-ready",
                "1 Library track not ready",
                "2 Library tracks not ready",
            ),
            (
                "show-source-problem-not-checked",
                "1 not checked",
                "2 not checked",
            ),
            (
                "show-source-problem-removed-from-feed",
                "1 removed from feed",
                "2 removed from feed",
            ),
            (
                "show-source-problem-route-out-of-date",
                "1 with an out-of-date payment route",
                "2 with an out-of-date payment route",
            ),
            (
                "show-source-problem-no-route-tag",
                "1 without payment routes",
                "2 without payment routes",
            ),
            (
                "show-source-problem-no-routes-upstream",
                "1 needs relay sender routes",
                "2 need relay sender routes",
            ),
            (
                "show-source-problem-file-missing",
                "1 with a missing file",
                "2 with a missing file",
            ),
            (
                "show-source-problem-not-downloaded",
                "1 not downloaded",
                "2 not downloaded",
            ),
        ] {
            assert_eq!(tr_message(key, &[("count", 1usize.into())]), one);
            assert_eq!(tr_message(key, &[("count", 2usize.into())]), two);
        }

        for (count, listeners, service, event) in [
            (0usize, "0 listeners", "0 log lines", "0 lines"),
            (1, "1 listener", "1 log line", "1 line"),
            (2, "2 listeners", "2 log lines", "2 lines"),
            (1_000, "1,000 listeners", "1,000 log lines", "1,000 lines"),
        ] {
            assert_eq!(
                stream_listeners_display(ListenerCount::Known(count as u64)).label,
                listeners
            );
            assert_eq!(
                tr_message("show-logs-service-count", &[("count", count.into())]),
                service
            );
            assert_eq!(
                tr_message("show-logs-event-count", &[("count", count.into())]),
                event
            );
        }
    }

    #[test]
    fn adr_0162_show_instance_line_marks_the_holder_of_mixxx() {
        let mut line = ShowInstanceLine {
            name: "show-1".into(),
            publisher: PublisherServiceStateDisplay::Active,
            producer: PublisherServiceStateDisplay::Inactive,
            holds_mixxx: false,
        };
        assert_eq!(
            line.text(),
            "show-1: relay sender Active, producer Inactive"
        );
        line.holds_mixxx = true;
        assert_eq!(
            line.text(),
            "show-1: relay sender Active, producer Inactive. Holds Mixxx"
        );
    }

    #[test]
    fn adr_0162_show_readiness_summary_joins_only_nonzero_counts() {
        assert_eq!(
            readiness_detail_label(&BroadcastReadinessSummary::default()),
            "Every scanned track carries payment routes."
        );
        assert_eq!(
            readiness_detail_label(&BroadcastReadinessSummary {
                not_checked: 1,
                removed_from_feed: 2,
                route_out_of_date: 3,
                no_route_tag: 4,
                no_routes_upstream: 5,
                file_missing: 6,
                not_downloaded: 1_000,
                ..BroadcastReadinessSummary::default()
            }),
            concat!(
                "1 not checked, 2 removed from feed, 3 with an out-of-date payment route, ",
                "4 without payment routes, 5 need relay sender routes, ",
                "6 with a missing file, 1,000 not downloaded."
            )
        );
    }

    #[test]
    fn adr_0162_show_repair_accessible_names_each_action() {
        use EventControlIntent::{
            AddReserved, Attach, Check, Create, Detach, ReadTargets, Refresh, Replace,
        };

        for (intent, overflow, attach, replaced, detach, expected) in [
            (Create, false, "", None, None, "Repair before Create broadcast event"),
            (Replace, false, "", None, None, "Repair before Replace dead broadcast event"),
            (Check, false, "", None, None, "Repair before Check whether the relay still has the selected event"),
            (Check, true, "", None, None, "Repair before Check whether the relay still has this event and read the publisher configuration again"),
            (ReadTargets, false, "", None, None, "Repair before Retry config"),
            (Refresh, false, "", None, None, "Repair before Retry events"),
            (AddReserved, false, "", None, None, "Repair before Add a reserved relay event from its event ID and token file"),
            (Attach, false, "", None, None, "Repair before Attach selected event to relay sender target"),
            (Attach, false, "main", None, None, "Repair before Attach selected event to relay sender target main"),
            (Attach, false, "main", Some("old"), None, "Repair before Attach this event; replace old on target main and restart the relay sender"),
            (Detach, true, "", None, None, "Repair before Detach selected event from relay sender target"),
            (Detach, true, "", None, Some("main"), "Repair before Detach selected event from relay sender target main"),
        ] {
            assert_eq!(repair_event_accessible(intent, overflow, attach, replaced, detach), expected);
        }
    }

    #[test]
    fn adr_0162_show_service_actions_name_each_role() {
        for (role, heading, start, stop, reset, logs) in [
            (
                PublisherServiceRole::Producer,
                "Producer: Active",
                "Start Producer service",
                "Stop Producer service",
                "Reset failed Producer service",
                "Open Producer service logs",
            ),
            (
                PublisherServiceRole::Publisher,
                "Relay sender: Active",
                "Start Relay sender service",
                "Stop Relay sender service",
                "Reset failed Relay sender service",
                "Open Relay sender service logs",
            ),
        ] {
            let state = PublisherServiceStateDisplay::Active;
            let actions = service_actions(role, &state);
            let pane = ShowLogPaneDisplay::closed();
            assert_eq!(service_status(role, state.label()), heading);
            assert_eq!(actions.start.a11y_label, start);
            assert_eq!(actions.stop.a11y_label, stop);
            assert_eq!(actions.reset.a11y_label, reset);
            assert_eq!(
                service_logs(role, "unit", &state, &pane).action.a11y_label,
                logs
            );
        }
    }

    #[test]
    fn adr_0162_show_picker_marks_selected_and_configured_events() {
        let mut input = ready_event_input();
        let selected = input.selected_event.clone().unwrap();
        let mut second = selected.clone();
        second.event_id = "event-two".into();
        input.registry.events = vec![selected, second];
        for (selected, configured, first, second) in [
            (
                "event-one",
                "event-one",
                "event-one · Selected · Configured",
                "event-two",
            ),
            (
                "event-one",
                "event-two",
                "event-one · Selected",
                "event-two · Configured",
            ),
        ] {
            input.registry.selected_id = Some(selected.into());
            input.targets = adr_0110_targets(configured);
            let display = EventSelectionDisplay::from_input(input.selected_event.as_ref());
            let picker = event_picker(&input, &display);
            assert_eq!(picker.entries[0].label, first);
            assert_eq!(picker.entries[1].label, second);
        }
    }

    #[test]
    fn adr_0162_go_on_air_confirmation_keeps_each_complete_sentence() {
        let mut facts = on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        );
        let message = |page: ShowPageVm, facts| {
            page.with_on_air_band(facts)
                .on_air
                .unwrap()
                .confirmation_message
        };
        assert_eq!(
            message(ShowPageVm::idle(), facts),
            "Listeners hear \"the selected track\" after the stream connects."
        );
        let cue = QueueNowPlayingPageVm::builder()
            .tracks([QueueTrackInput {
                selected: true,
                ..track(7, "Opening", false)
            }])
            .build();
        assert_eq!(
            message(ShowPageVm::from_queue(cue), facts),
            "Listeners hear \"Opening\" after the stream connects."
        );

        facts.show_player.player = ShowPlayer::Mixxx;
        let expected = concat!(
            "HitIt stops the producer of mixxx and starts the producer of show-1. ",
            "The show sends track data only from the next track that starts in Mixxx. ",
            "A track that started before the switch gets no link."
        );
        assert_eq!(mixxx_go_confirmation(&facts.show_player), expected);
        facts.show_player.selected_event_on_station = true;
        assert_eq!(
            mixxx_go_confirmation(&facts.show_player),
            format!(
                "Connect the DJ audio to the station first. The station event plays the DJ only after the audio is connected. {expected}"
            )
        );
    }

    #[test]
    fn adr_0162_show_accessible_card_summary_includes_nonempty_details() {
        assert_eq!(
            show_card_a11y_label("Source", "Reachable", "studio", ""),
            "Source, Reachable, studio"
        );
        assert_eq!(
            show_card_a11y_label("Source", "Reachable", "studio", "1 track ready"),
            "Source, Reachable, studio, 1 track ready"
        );
    }

    #[test]
    fn adr_0162_event_report_state_keeps_its_english_words() {
        for (state, expected) in [
            (EventState::None, "No event"),
            (EventState::Unknown, "Unknown"),
            (EventState::Live, "Live"),
            (EventState::Dead, "Dead"),
        ] {
            assert_eq!(state.display().label, expected);
            assert_eq!(state.localized_display().label, expected);
        }
    }

    #[test]
    fn adr_0162_show_reserved_event_result_includes_each_cause() {
        for (check, select, expected, failure) in [
            (None, None, "Added reserved event event-one. The relay has it.", false),
            (None, Some("locked"), "Added reserved event event-one. The relay has it. HitIt could not select the event: locked", true),
            (Some("timeout"), None, "Added reserved event event-one with the status Unknown. The relay check failed: timeout", true),
            (Some("timeout"), Some("locked"), "Added reserved event event-one with the status Unknown. The relay check failed: timeout HitIt could not select the event: locked", true),
        ] {
            assert_eq!(
                ReservedAddOutcome::Added {
                    event_id: "event-one".into(),
                    check_failure: check.map(str::to_owned),
                    selection_error: select.map(str::to_owned),
                }.message(),
                Some((expected.into(), failure))
            );
        }
        assert_eq!(
            ReservedAddOutcome::Failed("invalid token file".into()).message(),
            Some(("No row stored. invalid token file".into(), true))
        );
    }

    #[test]
    fn adr_0120_show_instance_selection_requires_a_choice_only_with_events() {
        assert_eq!(
            super::show_instance_selection_error(true, false, false),
            Some("Select a reserved event.")
        );
        assert_eq!(
            super::show_instance_selection_error(false, false, false),
            None
        );
        assert_eq!(
            super::show_instance_selection_error(true, true, false),
            None
        );
        assert_eq!(
            super::show_instance_selection_error(true, false, true),
            None
        );
    }

    #[test]
    fn adr_0120_add_reserved_event_needs_the_event_id_and_the_token_path() {
        use crate::view_models::form_field::form_can_submit;
        let fields = super::reserved_event_fields();
        let values =
            |id: &str, path: &str| [String::new(), id.to_owned(), path.to_owned(), String::new()];
        assert!(!form_can_submit(&fields, &values("", "/t")));
        assert!(!form_can_submit(&fields, &values("e", "  ")));
        assert!(form_can_submit(&fields, &values("e", "/t")));
        assert_eq!(fields[1].error_line, "Add the event ID.");
        assert_eq!(fields[2].error_line, "Add the token file path.");
        assert!(!fields[0].required && !fields[3].required);
    }

    #[test]
    fn adr_0120_make_show_instance_needs_both_names() {
        use crate::view_models::form_field::form_can_submit;
        let fields = super::show_instance_fields();
        assert!(!form_can_submit(&fields, &["a".to_owned(), String::new()]));
        assert!(!form_can_submit(&fields, &[String::new(), "b".to_owned()]));
        assert!(form_can_submit(&fields, &["a".to_owned(), "b".to_owned()]));
    }

    #[test]
    fn show_play_with_the_null_driver_gives_the_no_sound_reason() {
        assert_eq!(
            show_play_refusal(false),
            Some("No sound is selected. Select a player in Settings, Audio.")
        );
        assert_eq!(show_play_refusal(true), None);
    }

    #[test]
    fn adr_0066_show_projects_paired_availability_and_retains_setup_reports() {
        use crate::application::capability::{
            CapabilityFailure, CapabilityObservation, Dependency, FeatureAvailability,
        };
        let snapshot = publisher_snapshot([(
            PublisherServiceRole::Publisher,
            "publisher.service",
            ServiceState::Active,
        )]);
        let config = crate::config::ConfigSnapshot::from_bytes(std::path::Path::new("fixture.toml"), b"musicindex_endpoint = false\n[broadcast]\nhosts = false\ndrop_directory = '/tmp/drop'\n[broadcast.encoder]\nbinary_path = 'butt'\n".to_vec()).unwrap();
        let configured = FeatureAvailability::from_resources(
            &crate::config::MusicIndexEndpoint::from_field(config.musicindex_endpoint.clone()),
            &config.broadcast(),
            true,
        );
        let observation = CapabilityObservation {
            dependency: Dependency::Producer,
            failure: Some(CapabilityFailure::Preparation),
            resource: None,
            observed_at: std::time::SystemTime::UNIX_EPOCH,
        };
        let observations = [(Dependency::Producer, observation)].into_iter().collect();
        let make_page = |features| {
            ShowPageVm::from_queue_and_publisher(
                QueueNowPlayingPageVm::builder()
                    .tracks([track(1, "Playable", true)])
                    .transport_state(TransportState::Playing)
                    .build(),
                Some(&snapshot),
                ShowLogPaneDisplay::closed(),
            )
            .with_feature_availability(features, &observations)
            .with_panel_state(ShowPanelMode::Detail(ShowCardKind::Source), true)
        };
        let page = make_page(configured);
        assert!(!command_service(&page, PublisherServiceRole::Publisher)
            .actions
            .stop
            .disabled());
        assert!(!page.queue.transport.disabled);
        assert!(page
            .cards
            .iter()
            .any(|card| card.kind == ShowCardKind::Source
                && card.secondary.contains("Drop-file publication")
                && card.state == ShowCardStateKind::Attention));
        let valid = crate::config::ConfigSnapshot::from_bytes(
            std::path::Path::new("fixture.toml"),
            Vec::new(),
        )
        .unwrap();
        let no_player = make_page(FeatureAvailability::from_resources(
            &"https://index.test".into(),
            &valid.broadcast(),
            false,
        ));
        assert!(!no_player.queue.transport.disabled);
        assert_eq!(
            no_player.queue.transport.play_pause_label,
            "Repair playback"
        );
        assert!(
            !command_service(&no_player, PublisherServiceRole::Publisher)
                .actions
                .stop
                .disabled()
        );
    }

    #[test]
    fn adr_0066_unavailable_show_query_does_not_claim_idle_playback() {
        use crate::application::capability::ExecutionUnavailable;
        let unavailable = super::ShowPageVm::idle()
            .with_execution_availability(Err(ExecutionUnavailable::RUNTIME));
        assert_eq!(unavailable.state_label, "Not checked");
        assert_eq!(
            unavailable.empty_state.as_ref().unwrap().title,
            "Show status unavailable"
        );
        assert!(unavailable
            .status_message
            .as_ref()
            .unwrap()
            .contains("Check again"));
        assert!(unavailable.publisher.is_none());
        assert!(unavailable.source.is_none());
        assert!(unavailable.stream.is_none());
        assert!(unavailable.cards.is_empty());
        assert_eq!(
            super::ShowPageVm::idle().with_execution_availability(Ok(())),
            super::ShowPageVm::idle()
        );
    }
    use crate::application::queries::broadcast::{
        BroadcastReadinessReport, BroadcastReadinessState, BroadcastReadinessSummary,
        BroadcastReadinessTrack,
    };
    use crate::broadcast::encoder::EncoderStatus;
    use crate::view_models::queue_now_playing::{QueueTrackInput, TransportState};

    use super::*;

    #[test]
    fn adr_0123_t1_12_studio_refusal_does_not_stop_either_player() {
        use crate::broadcast::studio::{
            StudioCommand, StudioFailure, StudioPort, StudioRefusal, StudioReply,
        };
        struct Refuse;
        impl StudioPort for Refuse {
            fn execute(&mut self, command: StudioCommand) -> Result<StudioReply, StudioFailure> {
                assert!(matches!(
                    command,
                    StudioCommand::SetStatus {
                        status: crate::broadcast::studio::ShowStatus::Live,
                        ..
                    }
                ));
                Err(StudioFailure::Refused(StudioRefusal {
                    code: "draft_open".into(),
                    message: String::new(),
                    field: None,
                }))
            }
        }
        for mut sequence in [OnAirSequence::new(vec![], true), OnAirSequence::for_mixxx()] {
            let stream = sequence
                .steps
                .iter()
                .position(|step| *step == OnAirStep::ConnectStream)
                .unwrap();
            assert_eq!(sequence.steps[stream + 1], OnAirStep::StartStudioLiveItem);
            while sequence.next_step() != Some(OnAirStep::StartStudioLiveItem) {
                sequence.complete(Ok(()));
            }
            let change = studio::StudioStatusChange {
                grant_id: 7,
                feed_guid: "feed".into(),
                event_id: "event".into(),
                feed: "Feed".into(),
                guid: "item".into(),
                title: "Show".into(),
                status: crate::broadcast::studio::ShowStatus::Live,
            };
            let result = Refuse.execute(change.command());
            let mut vm = studio::StudioShowVm::default();
            vm.record_status_result(&change, &result);
            let (retry, error) = vm.status_retry.as_ref().unwrap();
            assert_eq!(retry.guid, "item");
            assert!(error.contains("has a draft in Studio"));
            sequence.complete(Err(error.clone()));
            assert!(sequence.failure.is_none());
            assert!(matches!(
                sequence.next_step(),
                Some(OnAirStep::PlayCue | OnAirStep::StartRecording)
            ));
            vm.record_status_result(
                &change,
                &Ok(StudioReply::Written(
                    crate::broadcast::studio::WriteResult::default(),
                )),
            );
            assert!(vm.status_retry.is_none());
        }
    }

    #[test]
    fn adr_0123_t1_13_end_show_and_end_band_end_studio_after_services() {
        let started = StartedParts {
            show_instance: Some("show".into()),
            private_stopped: Some("private".into()),
            recording: true,
            stream: true,
            ..Default::default()
        };
        let band = EndBand {
            started_at: std::time::Instant::now(),
        };
        assert!(band
            .seconds_left(band.started_at + END_BAND_DELAY)
            .is_none());
        for mut sequence in [
            EndShowSequence::new(
                true,
                true,
                vec![
                    PublisherServiceRole::Producer,
                    PublisherServiceRole::Publisher,
                ],
            ),
            EndShowSequence::for_mixxx(&started, true),
        ] {
            assert_eq!(sequence.steps.last(), Some(&EndShowStep::EndStudioLiveItem));
            while sequence.next_step() != Some(EndShowStep::EndStudioLiveItem) {
                sequence.complete(Err("The service did not stop.".into()));
            }
            sequence.complete(Err("Studio did not answer.".into()));
            assert!(sequence.next_step().is_none());
            assert_eq!(
                sequence.failures.last().unwrap().part,
                EndShowPart::ShowInformation
            );
        }
    }

    #[test]
    fn adr_0123_confirmations_name_the_current_studio_item() {
        let mut settings = studio::StudioSettingsVm::default();
        settings.connection = studio::StudioConnectionState::Connected {
            host: "studio.example".into(),
            app_name: "HitIt".into(),
        };
        settings.feeds.push(crate::broadcast::studio::FeedGrant {
            grant_id: 7,
            feed_guid: Some("feed".into()),
            ..Default::default()
        });
        let mut event = ready_event_input().selected_event.unwrap();
        event.show_feed_guid = Some("feed".into());
        let mut vm = studio::StudioShowVm {
            grant_id: Some(7),
            ..Default::default()
        };
        vm.items.push(crate::broadcast::studio::LiveItem {
            guid: "item".into(),
            status: "pending".into(),
            fields: crate::broadcast::studio::LiveItemFields {
                title: Some("Evening show".into()),
                ..Default::default()
            },
            live_values: super::studio_edit::event_values(&event).unwrap(),
        });
        let display = vm.display(&settings, &event, &[]).unwrap();
        for player in [ShowPlayer::HitIt, ShowPlayer::Mixxx] {
            let mut facts = on_air_facts(
                crate::view_models::audio_setup::TestSoundOutcome::NotTested,
                true,
            );
            facts.show_player.player = player;
            facts.studio_feed_guid = Some("feed");
            facts.studio = Some(&display);
            let band = ready_page(true, AudioSignalState::Present)
                .with_on_air_band(facts)
                .on_air
                .unwrap();
            assert!(band.go_available);
            assert!(band
                .confirmation_message
                .contains("Studio announces \"Evening show\" as live to podcast apps."));
            assert!(band
                .end_confirmation
                .notes
                .iter()
                .any(|line| line == "\"Evening show\" ends in Studio. It cannot go live again."));
            assert_eq!(
                band.end_confirmation.notes[0],
                "Podcast apps get the end of the show from the feed."
            );
            facts.studio = None;
            let band = ready_page(true, AudioSignalState::Present)
                .with_on_air_band(facts)
                .on_air
                .unwrap();
            assert!(!band.go_available);
            assert!(!band.confirmation_message.contains("Studio announces"));
            assert!(!band
                .end_confirmation
                .notes
                .iter()
                .any(|line| line.contains("ends in Studio")));
        }
    }

    fn on_air_facts(
        _test_sound: crate::view_models::audio_setup::TestSoundOutcome,
        show_information_on: bool,
    ) -> OnAirFacts<'static> {
        static STARTED: StartedParts = StartedParts {
            stream: false,
            services: Vec::new(),
            stream_seen_on: false,
            stream_recorded_at: None,
            services_seen_on: Vec::new(),
            recording: false,
            recording_started_at: None,
            show_instance: None,
            private_stopped: None,
        };
        OnAirFacts {
            studio_feed_guid: None,
            studio: None,
            player_is_mpv: true,
            mpv_ping_succeeded: true,
            show_information: if show_information_on {
                ShowInformationSwitch::On
            } else {
                ShowInformationSwitch::Off
            },
            sequence: None,
            run_active: false,
            end: EndShowFacts {
                music_is_on: false,
                stream_is_on: false,
                services_that_are_on: &[],
                started: &STARTED,
                sequence: None,
                end_band: None,
                now: std::time::Instant::now(),
            },
            started: &STARTED,
            show_player: ShowPlayerFacts {
                player: ShowPlayer::HitIt,
                selected: SelectedInstance::Show("show-1"),
                private_instance: "mixxx",
                instances: &[],
                drop_folder_problem: None,
                producer: ProducerKind::Mixxx,
                selected_event_on_station: false,
            },
        }
    }

    fn encoder_snapshot(
        signal: AudioSignalState,
    ) -> broadcast_service_watch::BroadcastServiceWatchSnapshot {
        snapshot_with_encoder(
            Vec::new(),
            broadcast_service_watch::BroadcastEncoderSnapshot {
                server_name: "Main".to_owned(),
                configured: true,
                status: EncoderStatus {
                    state: EncoderState::Disconnected,
                    recording: RecordingState::Stopped {
                        seconds: Some(0),
                        path: None,
                    },
                    signal,
                    listeners: ListenerCount::Known(3),
                    song: None,
                    stream_seconds: None,
                },
            },
        )
    }

    /// A page with a ready cue and stream. The event is Live when `with_event` is true.
    fn ready_page(with_event: bool, signal: AudioSignalState) -> ShowPageVm {
        let mut snapshot = publisher_snapshot([
            (
                PublisherServiceRole::Producer,
                "producer.service",
                ServiceState::Active,
            ),
            (
                PublisherServiceRole::Publisher,
                "publisher.service",
                ServiceState::Active,
            ),
        ]);
        snapshot.encoder = encoder_snapshot(signal).encoder;
        let input = ready_event_input();
        ShowPageVm::from_queue_publisher_readiness_and_event(
            QueueNowPlayingPageVm::builder()
                .tracks([track(7, "Opening", false)])
                .build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
            None,
            with_event.then_some(&input),
        )
    }

    #[test]
    fn adr_0107_band_has_only_actions_and_end_band() {
        let now = std::time::Instant::now();
        let mut facts = on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        );
        facts.end.end_band = Some(EndBand { started_at: now });
        facts.end.now = now;
        let band = ready_page(true, AudioSignalState::Absent)
            .with_on_air_band(facts)
            .on_air
            .unwrap();
        assert!(band.go_available);
        assert_eq!(band.go_label, "Go on air");
        assert_eq!(
            band.end_band.as_ref().map(|end| end.message),
            Some("The last track ended. The show ends in 60 seconds.")
        );
    }

    #[test]
    fn adr_0107_each_readiness_fact_marks_its_card() {
        let facts = on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        );
        let page = ready_page(true, AudioSignalState::Present).with_on_air_band(OnAirFacts {
            player_is_mpv: false,
            mpv_ping_succeeded: false,
            ..facts
        });
        let source = page
            .cards
            .iter()
            .find(|card| card.kind == ShowCardKind::Source)
            .unwrap();
        assert_eq!(source.state, ShowCardStateKind::Attention);
        assert!(source.primary.contains("mpv"));
        assert!(!page.on_air.unwrap().go_available);

        let page = ready_page(false, AudioSignalState::Absent).with_on_air_band(on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        ));
        let metadata = page
            .cards
            .iter()
            .find(|card| card.kind == ShowCardKind::LiveMetadata)
            .unwrap();
        assert_eq!(metadata.state, ShowCardStateKind::Attention);
        assert!(metadata.primary.contains("event"));
        assert_eq!(
            page.on_air.unwrap().go_cause.as_deref(),
            Some("Live Metadata is not ready")
        );
    }

    #[test]
    fn adr_0107_cue_and_stream_readiness_facts_mark_their_cards() {
        let mut cue_track = track(9, "Unavailable", false);
        cue_track.unavailable_reason =
            Some(crate::view_models::queue_now_playing::QueueUnavailableReason::MissingFile);
        let mut page = ready_page(true, AudioSignalState::Present);
        page.queue = QueueNowPlayingPageVm::builder().tracks([cue_track]).build();
        let page = page.with_on_air_band(on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        ));
        let source = page
            .cards
            .iter()
            .find(|card| card.kind == ShowCardKind::Source)
            .unwrap();
        assert_eq!(source.state, ShowCardStateKind::Attention);
        assert!(source.primary.contains("cue"));
        assert!(!page.on_air.unwrap().go_available);

        let mut page = ready_page(true, AudioSignalState::Present);
        page.stream.as_mut().unwrap().actions = None;
        let page = page.with_on_air_band(on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        ));
        let stream = page
            .cards
            .iter()
            .find(|card| card.kind == ShowCardKind::Stream)
            .unwrap();
        assert_eq!(stream.state, ShowCardStateKind::Attention);
        assert!(stream.primary.contains("not configured"));
        assert!(!page.on_air.unwrap().go_available);

        let mut facts = on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        );
        facts.end.stream_is_on = true;
        let page = ready_page(true, AudioSignalState::Absent).with_on_air_band(facts);
        let stream = page
            .cards
            .iter()
            .find(|card| card.kind == ShowCardKind::Stream)
            .unwrap();
        assert_eq!(stream.state, ShowCardStateKind::Attention);
        assert_eq!(stream.primary, "The stream gets silence");

        let facts = on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        );
        let mut facts = facts;
        facts.end.stream_is_on = true;
        let page = ready_page(true, AudioSignalState::Unknown).with_on_air_band(facts);
        let mut baseline_facts = on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        );
        baseline_facts.end.stream_is_on = true;
        let baseline = ready_page(true, AudioSignalState::Present).with_on_air_band(baseline_facts);
        let stream = page
            .cards
            .iter()
            .find(|card| card.kind == ShowCardKind::Stream)
            .unwrap();
        assert_eq!(
            stream.state,
            baseline
                .cards
                .iter()
                .find(|card| card.kind == ShowCardKind::Stream)
                .unwrap()
                .state
        );
        assert_eq!(stream.primary, "Sound at the stream is not known");

        let mut sequence = OnAirSequence::new(Vec::new(), false);
        sequence.fail(OnAirRow::Stream, "The stream did not connect.".to_owned());
        let page = ready_page(true, AudioSignalState::Present).with_on_air_band(OnAirFacts {
            sequence: Some(&sequence),
            ..on_air_facts(
                crate::view_models::audio_setup::TestSoundOutcome::NotTested,
                true,
            )
        });
        let stream = page
            .cards
            .iter()
            .find(|card| card.kind == ShowCardKind::Stream)
            .unwrap();
        assert_eq!(stream.state, ShowCardStateKind::Failed);
        assert_eq!(stream.primary, "The stream did not connect.");
    }

    #[test]
    fn adr_0107_go_failures_mark_the_card_for_each_part() {
        for (row, kind) in [
            (OnAirRow::Sound, ShowCardKind::Source),
            (OnAirRow::ShowCue, ShowCardKind::Source),
            (OnAirRow::Stream, ShowCardKind::Stream),
            (OnAirRow::ShowInformation, ShowCardKind::LiveMetadata),
        ] {
            let mut sequence = OnAirSequence::new(Vec::new(), false);
            sequence.fail(row, "The part failed.".to_owned());
            let page = ready_page(true, AudioSignalState::Present).with_on_air_band(OnAirFacts {
                sequence: Some(&sequence),
                ..on_air_facts(
                    crate::view_models::audio_setup::TestSoundOutcome::NotTested,
                    true,
                )
            });
            let card = page.cards.iter().find(|card| card.kind == kind).unwrap();
            assert_eq!(card.state, ShowCardStateKind::Failed);
            assert_eq!(card.primary, "The part failed.");
            assert_eq!(page.on_air.unwrap().failure_card, Some(kind));
        }
    }

    #[test]
    fn adr_0107_end_failures_mark_the_card_for_each_part() {
        let cases = [
            (
                EndShowSequence::new(true, false, Vec::new()),
                EndShowPart::Music,
                ShowCardKind::Source,
            ),
            (
                EndShowSequence::new(false, true, Vec::new()),
                EndShowPart::Stream,
                ShowCardKind::Stream,
            ),
            (
                EndShowSequence::new(false, false, vec![PublisherServiceRole::Publisher]),
                EndShowPart::ShowInformation,
                ShowCardKind::LiveMetadata,
            ),
        ];
        for (mut sequence, part, kind) in cases {
            sequence.complete(Err("The part failed.".into()));
            let mut facts = on_air_facts(
                crate::view_models::audio_setup::TestSoundOutcome::NotTested,
                true,
            );
            facts.end.sequence = Some(&sequence);
            let page = ready_page(true, AudioSignalState::Present).with_on_air_band(facts);
            let card = page.cards.iter().find(|card| card.kind == kind).unwrap();
            assert_eq!(card.state, ShowCardStateKind::Failed);
            assert_eq!(card.primary, "The part failed.");
            assert_eq!(page.on_air.unwrap().failure_card, Some(kind));
            assert_eq!(sequence.failures[0].part, part);
        }
    }

    /// ADR 0105 Decision 5: "End show" continues after a failed step, and
    /// the card of each part shows its failure.
    #[test]
    fn adr_0105_each_end_failure_goes_to_its_card() {
        let mut sequence = EndShowSequence::new(true, true, vec![PublisherServiceRole::Publisher]);
        while let Some(step) = sequence.next_step() {
            sequence.complete(Err(format!("{step:?} failed.")));
        }
        let mut facts = on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        );
        facts.end.sequence = Some(&sequence);
        facts.end.stream_is_on = true;
        let page = ready_page(true, AudioSignalState::Present).with_on_air_band(facts);
        for (kind, part) in [
            (ShowCardKind::Source, EndShowPart::Music),
            (ShowCardKind::Stream, EndShowPart::Stream),
            (ShowCardKind::LiveMetadata, EndShowPart::ShowInformation),
        ] {
            let card = page.cards.iter().find(|card| card.kind == kind).unwrap();
            let errors: Vec<&str> = sequence
                .failures
                .iter()
                .filter(|failure| failure.part == part)
                .map(|failure| failure.error.as_str())
                .collect();
            assert!(!errors.is_empty(), "{kind:?}");
            assert_eq!(card.state, ShowCardStateKind::Failed, "{kind:?}");
            assert_eq!(card.primary, errors.join(" "), "{kind:?}");
        }
    }

    #[test]
    fn on_air_show_information_row_blocks_go_only_when_on_and_not_ready() {
        let on = ready_page(false, AudioSignalState::Present).with_on_air_band(on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        ));
        assert_eq!(
            on.on_air.as_ref().unwrap().go_cause.as_deref(),
            Some("Live Metadata is not ready")
        );
        assert_eq!(
            on.cards
                .iter()
                .find(|card| card.kind == ShowCardKind::LiveMetadata)
                .unwrap()
                .state,
            ShowCardStateKind::Attention
        );
        let off = ready_page(false, AudioSignalState::Present).with_on_air_band(on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            false,
        ));
        assert!(off.on_air.unwrap().go_available);
    }

    #[test]
    fn adr_0107_missing_test_sound_does_not_block_go_or_warn() {
        let page = ready_page(true, AudioSignalState::Present).with_on_air_band(on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        ));
        assert!(page.on_air.unwrap().go_available);
        assert!(page
            .cards
            .iter()
            .all(|card| !card.primary.contains("test sound")));
    }

    #[test]
    fn adr_0107_no_card_summary_contains_encoder_address() {
        let page = ready_page(true, AudioSignalState::Absent).with_on_air_band(on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        ));
        for card in &page.cards {
            assert!(!card.primary.contains("stream.example:8000"));
            assert!(!card.secondary.contains("stream.example:8000"));
        }
        assert!(!format!("{page:?}").contains("stream.example:8000"));
    }

    #[test]
    fn adr_0107_connected_stream_card_shows_signal_and_listener_count() {
        let mut facts = on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        );
        facts.end.stream_is_on = true;
        let page = ready_page(true, AudioSignalState::Present).with_on_air_band(facts);
        let stream = page
            .cards
            .iter()
            .find(|card| card.kind == ShowCardKind::Stream)
            .unwrap();
        assert_eq!(stream.primary, "Sound reaches the stream");
        assert_eq!(stream.secondary, "3 listeners");
    }

    #[test]
    fn adr_0107_go_cause_names_the_unready_card() {
        let mut facts = on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        );
        facts.player_is_mpv = true;
        let band = ShowPageVm::idle().with_on_air_band(facts).on_air.unwrap();
        assert_eq!(band.go_cause.as_deref(), Some("Source is not ready"));
        assert!(band.go_a11y_label.contains("Source"));
    }

    #[test]
    fn adr_0111_d7_a_started_recording_stays_a_part_after_a_later_failure() {
        let mut started = StartedParts::default();
        started.record_recording(None);
        assert!(!started.has_mixxx_parts());
        let started_at = chrono::Utc::now();
        started.record_recording(Some(started_at));
        // The step ran again after its failure and started no recording.
        started.record_recording(None);
        assert!(started.recording && started.has_mixxx_parts());
        assert_eq!(started.recording_started_at, Some(started_at));
    }

    #[test]
    fn adr_0107_started_parts_record_and_reconcile_commands() {
        let now = std::time::Instant::now();
        let mut started = StartedParts::default();
        started.record_stream(true, now);
        started.record_service(PublisherServiceRole::Producer, true);
        assert!(started.stream);
        assert_eq!(started.services, [PublisherServiceRole::Producer]);
        // The watch does not show the parts on yet: the records stay.
        started.reconcile(false, &[], now);
        assert!(started.stream);
        assert_eq!(started.services, [PublisherServiceRole::Producer]);
        // The watch shows the parts on, and then off: the records go.
        started.reconcile(true, &[PublisherServiceRole::Producer], now);
        started.reconcile(true, &[], now);
        assert!(started.stream);
        assert!(started.services.is_empty());
        started.reconcile(false, &[], now);
        assert!(!started.stream);
        started.record_service(PublisherServiceRole::Publisher, true);
        started.record_stream(false, now);
        assert!(!started.stream);
        // A Disconnect keeps the record until the watch shows the stream off.
        started.record_stream(true, now);
        started.reconcile(true, &[], now);
        started.release_stream(now);
        started.reconcile(true, &[], now);
        assert!(
            started.stream,
            "the watch is late: the stream is not outside HitIt"
        );
        started.reconcile(false, &[], now);
        assert!(!started.stream);
        // A Disconnect before the watch showed the stream on: the record goes at the limit.
        started.record_stream(true, now);
        started.release_stream(now + STREAM_CONNECT_LIMIT);
        started.reconcile(
            false,
            &[],
            now + STREAM_CONNECT_LIMIT + STREAM_CONNECT_LIMIT / 2,
        );
        assert!(started.stream);
        started.reconcile(false, &[], now + STREAM_CONNECT_LIMIT * 2);
        assert!(!started.stream);
        started.record_service(PublisherServiceRole::Publisher, false);
        assert!(started.services.is_empty());
    }

    #[test]
    fn adr_0107_stream_record_goes_when_the_stream_does_not_connect_in_time() {
        let now = std::time::Instant::now();
        let mut started = StartedParts::default();
        started.record_stream(true, now);
        started.reconcile(false, &[], now + STREAM_CONNECT_LIMIT / 2);
        assert!(started.stream);
        started.reconcile(false, &[], now + STREAM_CONNECT_LIMIT);
        assert!(!started.stream);
        // A later connection from a different program is not a HitIt part.
        started.reconcile(true, &[], now + STREAM_CONNECT_LIMIT * 2);
        assert!(!started.stream);
    }

    #[test]
    fn adr_0107_command_intents_record_only_successful_start_and_connect() {
        let mut commands = ShowCommandState::default();
        let mut started = StartedParts::default();
        let role = PublisherServiceRole::Producer;
        let start = commands
            .begin_service(role, PublisherServiceOperation::Start)
            .unwrap();
        assert_eq!(commands.intent(start), Some((Some(role), true)));
        started.record_service(role, commands.intent(start).unwrap().1);
        assert_eq!(started.services, [role]);
        let mut commands = ShowCommandState::default();
        let stop = commands
            .begin_service(role, PublisherServiceOperation::Stop)
            .unwrap();
        assert_eq!(commands.intent(stop), Some((Some(role), false)));
        started.record_service(role, commands.intent(stop).unwrap().1);
        assert!(started.services.is_empty());
        let mut commands = ShowCommandState::default();
        let connect = commands
            .begin_stream(StreamEncoderOperation::Connect)
            .unwrap();
        assert_eq!(commands.intent(connect), Some((None, true)));
        started.record_stream(
            commands.intent(connect).unwrap().1,
            std::time::Instant::now(),
        );
        assert!(started.stream);
        let mut commands = ShowCommandState::default();
        let disconnect = commands
            .begin_stream(StreamEncoderOperation::Disconnect)
            .unwrap();
        started.record_stream(
            commands.intent(disconnect).unwrap().1,
            std::time::Instant::now(),
        );
        assert!(!started.stream);
    }

    #[test]
    fn adr_0107_connected_unrecorded_stream_is_not_endable() {
        let mut facts = on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            false,
        );
        facts.end.stream_is_on = true;
        let page = ready_page(true, AudioSignalState::Present).with_on_air_band(facts);
        let stream = page
            .cards
            .iter()
            .find(|card| card.kind == ShowCardKind::Stream)
            .unwrap();
        assert_eq!(stream.state_label, "Connected outside HitIt");
        assert!(!page.on_air.as_ref().unwrap().end_show_available);
        let sequence = EndShowSequence::new(false, false, vec![]);
        assert_eq!(sequence.next_step(), Some(EndShowStep::EndStudioLiveItem));
        assert!(!page
            .on_air
            .unwrap()
            .end_confirmation
            .parts
            .iter()
            .any(|part| part.starts_with("The stream")));
    }

    #[test]
    fn adr_0107_end_sequence_stops_only_recorded_parts() {
        let mut started = StartedParts::default();
        started.record_stream(true, std::time::Instant::now());
        let services = [
            PublisherServiceRole::Producer,
            PublisherServiceRole::Publisher,
        ];
        let facts = OnAirFacts {
            end: EndShowFacts {
                music_is_on: false,
                stream_is_on: true,
                services_that_are_on: &services,
                started: &started,
                sequence: None,
                end_band: None,
                now: std::time::Instant::now(),
            },
            ..on_air_facts(
                crate::view_models::audio_setup::TestSoundOutcome::NotTested,
                false,
            )
        };
        let band = ready_page(true, AudioSignalState::Present)
            .with_on_air_band(facts)
            .on_air
            .unwrap();
        assert_eq!(
            band.end_confirmation.parts,
            ["The stream. Listeners hear nothing after this."]
        );
        let recorded_services_that_are_on: Vec<_> = services
            .iter()
            .copied()
            .filter(|role| started.services.contains(role))
            .collect();
        let mut sequence =
            EndShowSequence::new(false, started.stream, recorded_services_that_are_on);
        assert_eq!(sequence.next_step(), Some(EndShowStep::DisconnectStream));
        sequence.complete(Ok(()));
        assert_eq!(sequence.next_step(), Some(EndShowStep::EndStudioLiveItem));
        sequence.complete(Ok(()));
        assert_eq!(sequence.next_step(), None);
        assert!(sequence
            .failures
            .iter()
            .all(|failure| failure.part != EndShowPart::ShowInformation));
    }

    /// Criterion 3: a running service is not in the list.
    #[test]
    fn on_air_services_to_start_leave_out_a_running_service() {
        assert_eq!(
            services_to_start(&[PublisherServiceRole::Producer]),
            [PublisherServiceRole::Publisher]
        );
        assert!(services_to_start(&[
            PublisherServiceRole::Producer,
            PublisherServiceRole::Publisher
        ])
        .is_empty());
        assert_eq!(services_to_start(&[]).len(), 2);
    }

    /// Criterion 3: the order is service start, attach, connect, play.
    #[test]
    fn on_air_sequence_runs_only_requested_parts_in_order() {
        let mut sequence = OnAirSequence::new(
            vec![
                PublisherServiceRole::Producer,
                PublisherServiceRole::Publisher,
            ],
            true,
        );
        for expected in [
            OnAirStep::StartService(PublisherServiceRole::Producer),
            OnAirStep::StartService(PublisherServiceRole::Publisher),
            OnAirStep::AttachEvent,
            OnAirStep::ConnectStream,
            OnAirStep::StartStudioLiveItem,
            OnAirStep::PlayCue,
        ] {
            assert_eq!(sequence.next_step(), Some(expected));
            sequence.complete(Ok(()));
        }
        assert_eq!(sequence.next_step(), None);

        let no_event = OnAirSequence::new(Vec::new(), false);
        assert_eq!(no_event.next_step(), Some(OnAirStep::ConnectStream));
    }

    /// Criterion 4: play does not come after a connect failure.
    #[test]
    fn on_air_sequence_stops_on_connect_failure_and_does_not_play() {
        let mut sequence = OnAirSequence::new(vec![PublisherServiceRole::Publisher], true);
        sequence.complete(Ok(()));
        sequence.complete(Ok(()));
        assert_eq!(sequence.next_step(), Some(OnAirStep::ConnectStream));
        sequence.complete(Err("The stream did not connect.".to_owned()));
        assert_eq!(sequence.next_step(), None);
        sequence.complete(Ok(()));
        assert_eq!(sequence.next_step(), None);
        assert_eq!(
            sequence.failure,
            Some(OnAirFailure {
                row: OnAirRow::Stream,
                error: "The stream did not connect.".to_owned(),
            })
        );
        let page = ready_page(true, AudioSignalState::Absent).with_on_air_band(OnAirFacts {
            sequence: Some(&sequence),
            run_active: true,
            ..on_air_facts(
                crate::view_models::audio_setup::TestSoundOutcome::Heard,
                true,
            )
        });
        let band = page.on_air.expect("band");
        assert!(band.go_available);
        assert!(band.go_a11y_label.starts_with("Go on air"));
    }

    /// A refusal of the play step puts the error on a chosen row.
    #[test]
    fn on_air_sequence_fail_names_the_row() {
        let mut sequence = OnAirSequence::new(Vec::new(), false);
        sequence.complete(Ok(()));
        assert_eq!(sequence.next_step(), Some(OnAirStep::StartStudioLiveItem));
        sequence.complete(Ok(()));
        assert_eq!(sequence.next_step(), Some(OnAirStep::PlayCue));
        sequence.fail(OnAirRow::Sound, "mpv is not installed.".to_owned());
        assert_eq!(sequence.next_step(), None);
        assert_eq!(
            sequence.failure.map(|failure| failure.row),
            Some(OnAirRow::Sound)
        );
    }

    #[test]
    fn end_show_confirmation_lists_only_active_parts_and_keeps_both_notes() {
        let services = [PublisherServiceRole::Publisher];
        let started = StartedParts {
            stream: false,
            services: vec![PublisherServiceRole::Publisher],
            ..StartedParts::default()
        };
        let facts = OnAirFacts {
            end: EndShowFacts {
                music_is_on: true,
                stream_is_on: false,
                services_that_are_on: &services,
                started: &started,
                sequence: None,
                end_band: None,
                now: std::time::Instant::now(),
            },
            ..on_air_facts(
                crate::view_models::audio_setup::TestSoundOutcome::Heard,
                true,
            )
        };
        let band = ready_page(true, AudioSignalState::Absent)
            .with_on_air_band(facts)
            .on_air
            .expect("on-air band");

        assert_eq!(
            band.end_confirmation.parts,
            ["The music", "The track names to the relay"]
        );
        assert_eq!(
            band.end_confirmation.notes,
            [
                "The show information stays until the relay removes it. Podcast apps can show the show as live for some time.",
                "The Show cue stays as it is.",
            ]
        );
    }

    #[test]
    fn end_show_sequence_keeps_order_and_continues_after_failure() {
        let mut sequence = EndShowSequence::new(false, true, vec![]);
        assert_eq!(sequence.next_step(), Some(EndShowStep::DisconnectStream));
        sequence.complete(Err("disconnect failed".into()));
        assert_eq!(sequence.next_step(), Some(EndShowStep::EndStudioLiveItem));
        sequence.complete(Ok(()));
        assert_eq!(sequence.next_step(), None);
        assert_eq!(sequence.failures.len(), 1);
        assert_eq!(sequence.failures[0].part, EndShowPart::Stream);
    }

    #[test]
    fn last_track_end_opens_band_only_while_on_air() {
        assert!(end_band_for_last_track(true, true));
        assert!(!end_band_for_last_track(true, false));
        assert!(!end_band_for_last_track(false, true));
    }

    #[test]
    fn end_band_counts_down_and_expires_at_sixty_seconds() {
        let started_at = std::time::Instant::now();
        let band = EndBand { started_at };

        assert_eq!(band.seconds_left(started_at), Some(60));
        assert_eq!(
            band.seconds_left(started_at + std::time::Duration::from_secs(1)),
            Some(59)
        );
        assert_eq!(band.seconds_left(started_at + END_BAND_DELAY), None);
    }

    /// One listener uses the singular label.
    #[test]
    fn one_listener_has_the_singular_word() {
        assert_eq!(
            stream_listeners_display(ListenerCount::Known(1)).label,
            "1 listener"
        );
        assert_eq!(
            stream_listeners_display(ListenerCount::Known(2)).label,
            "2 listeners"
        );
    }

    fn command_snapshot(
        state: ServiceState,
        read_started_at: Instant,
    ) -> broadcast_service_watch::BroadcastServiceWatchSnapshot {
        let mut snapshot = publisher_snapshot([
            (
                PublisherServiceRole::Producer,
                "producer.service",
                ServiceState::Active,
            ),
            (PublisherServiceRole::Publisher, "publisher.service", state),
        ]);
        snapshot.read_started_at = read_started_at;
        snapshot.at = read_started_at + std::time::Duration::from_millis(100);
        snapshot.encoder.configured = true;
        snapshot.encoder.status.state = EncoderState::Disconnected;
        snapshot
    }

    fn command_page(
        snapshot: &broadcast_service_watch::BroadcastServiceWatchSnapshot,
        commands: &ShowCommandState,
    ) -> ShowPageVm {
        ShowPageVm::from_queue_and_publisher(
            QueueNowPlayingPageVm::builder().build(),
            Some(snapshot),
            ShowLogPaneDisplay::closed(),
        )
        .with_command_state(commands)
    }

    fn command_service(page: &ShowPageVm, role: PublisherServiceRole) -> &PublisherServiceDisplay {
        page.publisher
            .as_ref()
            .unwrap()
            .services
            .iter()
            .find(|service| service.role == role)
            .unwrap()
    }

    /// ADR 0113: a fresh matching read releases a completed command.
    #[test]
    fn show_command_transition_requires_fresh_read_and_matching_direction() {
        let returned_at = Instant::now();
        let later = returned_at + std::time::Duration::from_secs(1);
        for (operation, old, expected) in [
            (
                PublisherServiceOperation::Stop,
                ServiceState::Active,
                ServiceState::Inactive,
            ),
            (
                PublisherServiceOperation::Start,
                ServiceState::Inactive,
                ServiceState::Active,
            ),
        ] {
            let mut commands = ShowCommandState::default();
            let id = commands
                .begin_service(PublisherServiceRole::Publisher, operation)
                .unwrap();
            let agreeing = command_snapshot(expected.clone(), later);
            commands.observe(&agreeing);
            let page = command_page(&agreeing, &commands);
            let service = command_service(&page, PublisherServiceRole::Publisher);
            assert_eq!(service.state, PublisherServiceStateDisplay::Working);
            assert!(service.actions.start.disabled() && service.actions.stop.disabled());
            assert!(commands
                .begin_service(PublisherServiceRole::Publisher, operation)
                .is_none());
            assert!(commands.complete(id, returned_at, true));
            // A batch begun before return but finished afterwards is not fresh, even if agreeing.
            let mut stale = command_snapshot(
                expected.clone(),
                returned_at
                    .checked_sub(std::time::Duration::from_millis(1))
                    .expect("test timestamp supports an earlier observation"),
            );
            stale.at = later;
            commands.observe(&stale);
            assert_eq!(
                command_service(
                    &command_page(&stale, &commands),
                    PublisherServiceRole::Publisher
                )
                .state,
                PublisherServiceStateDisplay::Working
            );
            let old_sample = command_snapshot(old, later);
            commands.observe(&old_sample);
            assert_eq!(
                command_service(
                    &command_page(&old_sample, &commands),
                    PublisherServiceRole::Publisher
                )
                .state,
                PublisherServiceStateDisplay::Working
            );
            let fresh =
                command_snapshot(expected.clone(), later + std::time::Duration::from_secs(1));
            commands.observe(&fresh);
            assert_eq!(
                command_service(
                    &command_page(&fresh, &commands),
                    PublisherServiceRole::Publisher
                )
                .state,
                PublisherServiceStateDisplay::from_service_state(&expected)
            );
        }
    }

    /// Situational ADR 0113: failures end transitions without clearing another role or a newer press.
    #[test]
    fn show_command_failures_and_old_results_keep_role_ownership_separate() {
        let mut commands = ShowCommandState::default();
        let now = Instant::now();
        let first = commands
            .begin_service(
                PublisherServiceRole::Publisher,
                PublisherServiceOperation::Start,
            )
            .unwrap();
        let producer = commands
            .begin_service(
                PublisherServiceRole::Producer,
                PublisherServiceOperation::Stop,
            )
            .unwrap();
        assert!(commands.complete(first, now, false));
        let failed = command_snapshot(
            ServiceState::Failed {
                reason: "exit-code".to_owned(),
            },
            now,
        );
        let page = command_page(&failed, &commands);
        assert_eq!(
            command_service(&page, PublisherServiceRole::Publisher)
                .state
                .kind(),
            PublisherServiceStateKind::Failed
        );
        assert_eq!(
            command_service(&page, PublisherServiceRole::Producer).state,
            PublisherServiceStateDisplay::Working
        );
        let second = commands
            .begin_service(
                PublisherServiceRole::Publisher,
                PublisherServiceOperation::Reset,
            )
            .unwrap();
        assert_ne!(first, second);
        assert!(!commands.complete(first, now, true));
        assert!(!commands.complete(first, now, false));
        assert_eq!(
            command_service(
                &command_page(&failed, &commands),
                PublisherServiceRole::Publisher
            )
            .state,
            PublisherServiceStateDisplay::Working
        );
        assert!(commands.complete(second, now, true));
        let fresh = command_snapshot(
            ServiceState::Inactive,
            now + std::time::Duration::from_secs(1),
        );
        commands.observe(&fresh);
        assert_eq!(
            command_service(
                &command_page(&fresh, &commands),
                PublisherServiceRole::Publisher
            )
            .state,
            PublisherServiceStateDisplay::Inactive
        );
        assert!(commands.complete(producer, now, false));
        assert!(commands.progress.is_empty());
        let old_host = commands
            .begin_stream(StreamEncoderOperation::Connect)
            .unwrap();
        commands.clear();
        let new_host = commands
            .begin_stream(StreamEncoderOperation::Connect)
            .unwrap();
        assert!(!commands.complete(old_host, now, false));
        assert!(commands.complete(new_host, now, false));
    }

    /// Situational ADR 0113: a failed start or inaccessible unit is an answer, even without agreement.
    #[test]
    fn show_command_fresh_settled_failure_releases_immediately() {
        let now = Instant::now();
        for state in [
            ServiceState::Failed {
                reason: "crashed".to_owned(),
            },
            ServiceState::NotInstalled,
            ServiceState::NotReachable,
        ] {
            let mut commands = ShowCommandState::default();
            let id = commands
                .begin_service(
                    PublisherServiceRole::Publisher,
                    PublisherServiceOperation::Start,
                )
                .unwrap();
            assert!(commands.complete(id, now, true));
            let sample = command_snapshot(state.clone(), now + std::time::Duration::from_secs(1));
            commands.observe(&sample);
            assert_eq!(
                command_service(
                    &command_page(&sample, &commands),
                    PublisherServiceRole::Publisher
                )
                .state,
                PublisherServiceStateDisplay::from_service_state(&state)
            );
        }
    }

    /// Situational ADR 0113: three distinct fresh samples bound a transition; reprojection is not a sample.
    #[test]
    fn show_command_transition_is_bounded_and_duplicate_reads_do_not_count() {
        let now = Instant::now();
        for state in [
            ServiceState::Active,
            ServiceState::Starting,
            ServiceState::Stopping,
            ServiceState::Unknown,
        ] {
            let mut commands = ShowCommandState::default();
            let id = commands
                .begin_service(
                    PublisherServiceRole::Publisher,
                    PublisherServiceOperation::Stop,
                )
                .unwrap();
            assert!(commands.complete(id, now, true));
            for n in 1..=3 {
                let sample =
                    command_snapshot(state.clone(), now + std::time::Duration::from_secs(n));
                commands.observe(&sample);
                for _ in 0..4 {
                    commands.observe(&sample);
                    let page = command_page(&sample, &commands);
                    let expected = if n < 3 {
                        PublisherServiceStateDisplay::Working
                    } else {
                        PublisherServiceStateDisplay::from_service_state(&state)
                    };
                    assert_eq!(
                        command_service(&page, PublisherServiceRole::Publisher).state,
                        expected
                    );
                }
            }
        }
    }

    /// R59-18-06 (ADR 0113): the pace function prefers Show, then a waiting command.
    #[test]
    fn adr_0059_watch_pace_function_prefers_show_then_waiting_command() {
        let mut commands = ShowCommandState::default();
        assert_eq!(
            broadcast_service_watch_pace(true, &commands),
            broadcast_service_watch::BroadcastServiceWatchPace::Viewed,
            "Show gives Viewed"
        );
        assert_eq!(
            broadcast_service_watch_pace(false, &commands),
            broadcast_service_watch::BroadcastServiceWatchPace::Background,
            "no waiting command outside Show gives Background"
        );
        commands
            .begin_service(
                PublisherServiceRole::Publisher,
                PublisherServiceOperation::Start,
            )
            .unwrap();
        assert_eq!(
            broadcast_service_watch_pace(false, &commands),
            broadcast_service_watch::BroadcastServiceWatchPace::Viewed,
            "a waiting command outside Show gives Viewed"
        );
    }

    /// R59-18-07 (ADR 0113): only an observed-state, command, or log-read change redraws.
    #[test]
    fn adr_0059_watch_pace_redraw_ignores_read_time_alone() {
        let base = command_snapshot(ServiceState::Active, Instant::now());
        let mut later_only = base.clone();
        later_only.read_started_at = base.read_started_at + std::time::Duration::from_secs(1);
        later_only.at = later_only.read_started_at + std::time::Duration::from_millis(100);

        assert!(
            !broadcast_service_snapshot_redraw(Some(&base), &later_only, false, false),
            "a changed read time alone must not redraw"
        );
        assert!(
            broadcast_service_snapshot_redraw(None, &later_only, false, false),
            "no stored snapshot yet must redraw"
        );

        let mut changed_state = later_only.clone();
        changed_state.units[0].state = ServiceState::Inactive;
        assert!(
            broadcast_service_snapshot_redraw(Some(&base), &changed_state, false, false),
            "a changed unit state must redraw"
        );

        let mut changed_encoder = later_only.clone();
        changed_encoder.encoder.status.state = EncoderState::Connected;
        assert!(
            broadcast_service_snapshot_redraw(Some(&base), &changed_encoder, false, false),
            "a changed encoder status must redraw"
        );

        assert!(
            broadcast_service_snapshot_redraw(Some(&base), &later_only, true, false),
            "changed command progress must redraw"
        );
        assert!(
            broadcast_service_snapshot_redraw(Some(&base), &later_only, false, true),
            "a started log read must redraw"
        );
    }

    /// R59-18-08 (ADR 0113): three fresh Viewed reads end a waiting command,
    /// even when its service state never resolves.
    #[test]
    fn adr_0059_watch_pace_three_fresh_viewed_reads_release_a_waiting_command() {
        let mut commands = ShowCommandState::default();
        let id = commands
            .begin_service(
                PublisherServiceRole::Publisher,
                PublisherServiceOperation::Start,
            )
            .unwrap();
        let returned_at = Instant::now();
        assert!(commands.complete(id, returned_at, true));
        assert!(commands.has_waiting());

        let viewed_unit_interval = std::time::Duration::from_secs(1);
        for n in 1u32..3 {
            let sample = command_snapshot(
                ServiceState::Unknown,
                returned_at + viewed_unit_interval * n,
            );
            commands.observe(&sample);
            assert!(
                commands.has_waiting(),
                "fewer than 3 fresh reads keep the command waiting"
            );
        }
        let sample = command_snapshot(
            ServiceState::Unknown,
            returned_at + viewed_unit_interval * 3,
        );
        commands.observe(&sample);
        assert!(
            !commands.has_waiting(),
            "the third fresh read ends the wait"
        );
    }

    /// Situational ADR 0113: stream actions stay mounted and disabled until command readback resolves.
    #[test]
    fn show_command_stream_keeps_controls_and_uses_the_service_release_policy() {
        let now = Instant::now();
        for (operation, expected) in [
            (StreamEncoderOperation::Connect, EncoderState::Connected),
            (
                StreamEncoderOperation::Disconnect,
                EncoderState::Disconnected,
            ),
        ] {
            let mut commands = ShowCommandState::default();
            let id = commands.begin_stream(operation).unwrap();
            let mut sample = command_snapshot(ServiceState::Active, now);
            sample.encoder.status.state = expected;
            commands.observe(&sample);
            let stream = command_page(&sample, &commands).stream.unwrap();
            assert_eq!(stream.connection.state, StreamConnectionState::Working);
            let actions = stream.actions.unwrap();
            assert!(actions.connect.disabled() && actions.disconnect.disabled());
            assert!(commands.begin_stream(operation).is_none());
            assert!(commands.complete(id, now, true));
            commands.observe(&sample);
            assert_eq!(
                command_page(&sample, &commands)
                    .stream
                    .unwrap()
                    .connection
                    .state,
                StreamConnectionState::Working
            );
            sample.read_started_at = now + std::time::Duration::from_secs(1);
            commands.observe(&sample);
            assert_eq!(
                command_page(&sample, &commands)
                    .stream
                    .unwrap()
                    .connection
                    .state,
                stream_connection_state(expected)
            );
            assert!(commands.begin_stream(operation).is_some());
        }
        let mut commands = ShowCommandState::default();
        let id = commands
            .begin_stream(StreamEncoderOperation::Connect)
            .unwrap();
        assert!(commands.complete(id, now, true));
        for n in 1..=3 {
            commands.observe(&command_snapshot(
                ServiceState::Active,
                now + std::time::Duration::from_secs(n),
            ));
        }
        assert!(commands.progress.is_empty());
        let id = commands
            .begin_stream(StreamEncoderOperation::Connect)
            .unwrap();
        assert!(commands.complete(id, now, false));
        assert!(commands.progress.is_empty());
    }

    fn track(id: i64, title: &str, now_playing: bool) -> QueueTrackInput {
        QueueTrackInput {
            id,
            entry_id: None,
            selected: false,
            selectable: false,
            unavailable_reason: None,
            title: Some(title.to_string()),
            artist: Some("Artist".to_string()),
            duration_seconds: Some(125),
            now_playing,
            position_ms: None,
        }
    }

    fn readiness_track(id: i64, state: BroadcastReadinessState) -> BroadcastReadinessTrack {
        BroadcastReadinessTrack {
            track_id: id,
            title: "Track".to_owned(),
            artist: Some("Artist".to_owned()),
            album: Some("Album".to_owned()),
            path: Some("/tmp/track.mp3".to_owned()),
            state,
            reason: "Embedded Podcast Value Routes tag is missing.".to_owned(),
        }
    }

    #[test]
    fn stopped_queue_projects_idle_empty_state() {
        let vm = ShowPageVm::idle();

        assert!(!vm.is_active());
        assert_eq!(vm.title, "Show");
        assert_eq!(vm.state_label, "Idle");
        assert_eq!(
            vm.empty_state,
            Some(ShowEmptyStateDisplay {
                id: "show-empty-state",
                title: "Select a playlist for your show.",
                subtitle: None,
            })
        );
        assert!(vm.now_playing.is_none());
        assert!(vm.source.is_none());
        assert!(vm.publisher.is_none());
        assert!(vm.stream.is_none());
        assert!(vm.cards.is_empty());
        assert_eq!(vm.width_class, ShowWidthClass::default());
        assert_eq!(vm.panel_mode, ShowPanelMode::default());
        assert!(vm.panel_open);
        assert!(vm.queue.rows.is_empty());
    }

    fn playlist_row(id: i64, name: &str) -> ShowPlaylistRowDisplay {
        ShowPlaylistRowDisplay {
            playlist_id: id,
            element_id: format!("show-playlist-{id}"),
            name: name.to_owned(),
            track_count_label: "3 tracks".to_owned(),
            action_label: crate::view_models::playlist_curation::load_into_show_cue_label(),
            action_a11y_label: format!("Load the playlist \"{name}\" into the Show cue"),
        }
    }

    /// ADR 0106 Decision 4: an empty cue gives the text and the playlist
    /// rows. The rows keep the order that the caller gives.
    #[test]
    fn adr_0106_empty_cue_gives_the_text_and_the_playlist_rows() {
        let vm = ShowPageVm::idle()
            .with_cue_playlists(vec![playlist_row(2, "Zulu"), playlist_row(1, "Alpha")]);

        let empty = vm.empty_state.expect("an empty cue gives the empty state");
        assert_eq!(empty.title, "Select a playlist for your show.");
        assert_eq!(empty.subtitle, None);
        let ids: Vec<i64> = vm.cue_playlists.iter().map(|row| row.playlist_id).collect();
        assert_eq!(ids, [2, 1]);
        assert!(vm
            .cue_playlists
            .iter()
            .all(|row| row.action_label == "Load into Show cue"));
    }

    /// ADR 0106 Decision 4: a cue that has entries gives no playlist rows.
    #[test]
    fn adr_0106_a_cue_with_entries_gives_no_playlist_rows() {
        let vm = ShowPageVm::from_queue(
            QueueNowPlayingPageVm::builder()
                .tracks([track(7, "Opening", false)])
                .build(),
        )
        .with_cue_playlists(vec![playlist_row(1, "Alpha")]);

        assert!(vm.empty_state.is_none());
        assert!(vm.cue_playlists.is_empty());
        assert!(!vm.is_active());

        // A text filter that hides each row does not make the cue empty.
        let mut queue = QueueNowPlayingPageVm::builder()
            .tracks([track(7, "Opening", false)])
            .build();
        queue.set_text_filter(Some("no match".to_owned()));
        let vm = ShowPageVm::from_queue(queue).with_cue_playlists(vec![playlist_row(1, "Alpha")]);
        assert!(vm.empty_state.is_none());
        assert!(vm.cue_playlists.is_empty());
    }

    #[test]
    fn playing_queue_projects_now_playing_summary() {
        let vm = ShowPageVm::from_queue(
            QueueNowPlayingPageVm::builder()
                .tracks([track(7, "Opening", true), track(8, "Next", false)])
                .transport_state(TransportState::Playing)
                .build(),
        );

        assert!(vm.is_active());
        assert_eq!(vm.state_label, "Playing");
        assert!(vm.empty_state.is_none());
        assert_eq!(
            vm.now_playing,
            Some(ShowNowPlayingDisplay {
                title: "Opening".to_string(),
                artist: Some("Artist".to_string()),
                duration_label: Some("2:05".to_string()),
                a11y_label: "Now playing, Opening, by Artist, 2:05".to_string(),
            })
        );
        assert_eq!(vm.queue.rows.len(), 2);
    }

    #[test]
    fn paused_queue_remains_active() {
        let vm = ShowPageVm::from_queue(
            QueueNowPlayingPageVm::builder()
                .tracks([track(7, "Opening", true)])
                .transport_state(TransportState::Paused)
                .build(),
        );

        assert!(vm.is_active());
        assert_eq!(vm.state_label, "Paused");
        assert!(vm.empty_state.is_none());
    }

    #[test]
    fn card_summaries_have_uniform_lines_for_each_section_state() {
        let mut cards = Vec::new();

        for state in [
            SourceReachabilityState::Reachable,
            SourceReachabilityState::NotReachable,
            SourceReachabilityState::Unknown,
        ] {
            cards.push(ShowCardDisplay::from_source(&SourceSectionDisplay {
                title: "Source",
                summary: "Local".to_owned(),
                host_name: "Local".to_owned(),
                reachability: state.display(),
                readiness: None,
                player: None,
            }));
        }

        cards.push(ShowCardDisplay::from_source(&SourceSectionDisplay {
            title: "Source",
            summary: "Local".to_owned(),
            host_name: "Local".to_owned(),
            reachability: SourceReachabilityState::Reachable.display(),
            readiness: Some(SourceReadinessDisplay::checking()),
            player: None,
        }));

        for state in service_states() {
            let snapshot = publisher_snapshot([(
                PublisherServiceRole::Publisher,
                "musicindex-live-publisher@mixxx.service",
                state,
            )]);
            let publisher = PublisherSectionDisplay::from_snapshot(
                Some(&snapshot),
                &ShowLogPaneDisplay::closed(),
                None,
            )
            .expect("publisher section");
            cards.push(ShowCardDisplay::from_live_metadata(&publisher));
        }

        for state in [
            EventState::None,
            EventState::Unknown,
            EventState::Live,
            EventState::Dead,
        ] {
            let selected_event =
                (!matches!(state, EventState::None)).then(|| EventSelectionInput {
                    show_feed_guid: None,
                    kind: EventKind::Created,
                    created_at: 0,
                    last_checked_at: None,
                    label: None,
                    event_id: "event-one".to_owned(),
                    endpoint: "https://relay.example".to_owned(),
                    token_path: "/tmp/event-one.token".to_owned(),
                    state,
                    token_file_missing: false,
                });
            let input = event_input(
                selected_event,
                EventTargetListInput::Loaded {
                    targets: Vec::new(),
                },
            );
            let event = EventSectionDisplay::from_input(&input, true);
            let publisher = PublisherSectionDisplay::from_snapshot(
                None,
                &ShowLogPaneDisplay::closed(),
                Some(event),
            )
            .unwrap();
            cards.push(ShowCardDisplay::from_live_metadata(&publisher));
        }

        for state in [
            EncoderState::Connected,
            EncoderState::Connecting,
            EncoderState::Disconnected,
            EncoderState::NotInstalled,
            EncoderState::NotReachable,
            EncoderState::Unknown,
        ] {
            let stream = StreamSectionDisplay::from_snapshot(&snapshot_with_encoder(
                Vec::new(),
                broadcast_service_watch::BroadcastEncoderSnapshot {
                    server_name: "Main".to_owned(),
                    configured: true,
                    status: EncoderStatus {
                        state,
                        recording: RecordingState::Unknown,
                        signal: AudioSignalState::Unknown,
                        listeners: ListenerCount::Unknown,
                        song: None,
                        stream_seconds: None,
                    },
                },
            ));
            cards.push(ShowCardDisplay::from_stream(&stream));
        }

        for card in &cards {
            assert_uniform_card(card);
        }
    }

    #[test]
    fn absent_sections_leave_no_card_cell() {
        let snapshot = snapshot_with_encoder(
            Vec::new(),
            broadcast_service_watch::BroadcastEncoderSnapshot {
                server_name: "Not configured".to_owned(),
                configured: false,
                status: EncoderStatus::not_installed(),
            },
        );

        let vm = ShowPageVm::from_queue_and_publisher(
            QueueNowPlayingPageVm::builder().build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
        );

        assert!(vm.source.is_none());
        assert!(vm.publisher.is_none());
        assert_eq!(
            vm.cards.iter().map(|card| card.kind).collect::<Vec<_>>(),
            vec![ShowCardKind::Stream]
        );
    }

    #[test]
    fn cards_follow_show_card_kind_order() {
        let snapshot = publisher_snapshot([
            (
                PublisherServiceRole::Publisher,
                "musicindex-live-publisher@mixxx.service",
                ServiceState::Active,
            ),
            (
                PublisherServiceRole::Producer,
                "mixxx-now-playing@mixxx.service",
                ServiceState::Active,
            ),
        ]);
        let input = event_input(
            Some(EventSelectionInput {
                show_feed_guid: None,
                kind: EventKind::Created,
                created_at: 0,
                last_checked_at: None,
                label: Some("Late Night".to_owned()),
                event_id: "event-one".to_owned(),
                endpoint: "https://relay.example".to_owned(),
                token_path: "/tmp/event-one.token".to_owned(),
                state: EventState::Live,
                token_file_missing: false,
            }),
            EventTargetListInput::Loaded {
                targets: Vec::new(),
            },
        );

        let vm = ShowPageVm::from_queue_publisher_readiness_and_event(
            QueueNowPlayingPageVm::builder().build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
            None,
            Some(&input),
        );

        assert_eq!(
            vm.cards.iter().map(|card| card.kind).collect::<Vec<_>>(),
            ShowCardKind::ORDER.to_vec()
        );
    }

    fn layout_metrics() -> ShowLayoutMetrics {
        ShowLayoutMetrics {
            sidebar_width: 220.0,
            sidebar_breakpoint: 940.0,
            panel_width: 320.0,
            closed_panel_width: 44.0,
        }
    }

    #[test]
    fn adr_0063_task_006_card_area_selects_placement_and_columns() {
        for (width, open, placement, area, columns) in [
            (390.0, true, ShowPanelPlacement::Below, 390.0, 1),
            (940.0, true, ShowPanelPlacement::Beside, 400.0, 1),
            (1120.0, true, ShowPanelPlacement::Beside, 580.0, 1),
            (1440.0, true, ShowPanelPlacement::Beside, 900.0, 2),
            (1440.0, false, ShowPanelPlacement::Beside, 1176.0, 3),
            (675.0, true, ShowPanelPlacement::Below, 675.0, 1),
            (676.0, true, ShowPanelPlacement::Beside, 356.0, 1),
        ] {
            let vm = ShowPageVm::idle()
                .with_panel_state(ShowPanelMode::Cuelist, open)
                .with_window_width(width, layout_metrics());
            assert_eq!(vm.panel_placement, placement, "width={width}, open={open}");
            assert!((vm.card_area_width - area).abs() < f32::EPSILON);
            assert_eq!(vm.width_class.columns(), columns);
        }
    }

    #[test]
    fn show_width_classes_return_column_counts() {
        assert_eq!(ShowWidthClass::Compact.columns(), 1);
        assert_eq!(ShowWidthClass::Medium.columns(), 2);
        assert_eq!(ShowWidthClass::Wide.columns(), 3);
    }

    #[test]
    fn window_width_selects_show_width_class() {
        assert_eq!(
            ShowWidthClass::for_window_width(711.0),
            ShowWidthClass::Compact
        );
        assert_eq!(
            ShowWidthClass::for_window_width(712.0),
            ShowWidthClass::Medium
        );
        assert_eq!(
            ShowWidthClass::for_window_width(1_055.0),
            ShowWidthClass::Medium
        );
        assert_eq!(
            ShowWidthClass::for_window_width(1_056.0),
            ShowWidthClass::Wide
        );
        assert_eq!(
            ShowPageVm::idle()
                .with_window_width(711.0, layout_metrics())
                .width_class,
            ShowWidthClass::Compact
        );
    }

    #[test]
    fn show_panel_mode_defaults_to_cuelist_and_detail_holds_one_card() {
        assert_eq!(ShowPanelMode::default(), ShowPanelMode::Cuelist);

        let detail = ShowPanelMode::Detail(ShowCardKind::LiveMetadata);
        let ShowPanelMode::Detail(kind) = detail else {
            panic!("detail mode must hold one card kind");
        };
        assert_eq!(kind, ShowCardKind::LiveMetadata);
    }

    #[test]
    fn selecting_show_card_sets_detail_panel_mode() {
        let vm = ShowPageVm::idle().select_card(ShowCardKind::Stream);

        assert_eq!(vm.panel_mode, ShowPanelMode::Detail(ShowCardKind::Stream));
        assert!(vm.panel_open);
        assert!(!vm.panel_chrome.show_cuelist.disabled());
    }

    #[test]
    fn closing_show_detail_returns_to_cuelist_and_leaves_panel_open() {
        let vm = ShowPageVm::idle()
            .select_card(ShowCardKind::LiveMetadata)
            .show_cuelist_panel();

        assert_eq!(vm.panel_mode, ShowPanelMode::Cuelist);
        assert!(vm.panel_open);
        assert!(vm.panel_chrome.show_cuelist.disabled());
    }

    #[test]
    fn selecting_show_card_while_panel_closed_reopens_panel() {
        let vm = ShowPageVm::idle()
            .close_panel()
            .select_card(ShowCardKind::Source);

        assert_eq!(vm.panel_mode, ShowPanelMode::Detail(ShowCardKind::Source));
        assert!(vm.panel_open);
    }

    #[test]
    fn show_panel_mode_is_exclusive_and_preserved_across_projection() {
        let detail = ShowPanelMode::Detail(ShowCardKind::LiveMetadata);
        assert!(!matches!(detail, ShowPanelMode::Cuelist));

        let vm = ShowPageVm::from_queue(QueueNowPlayingPageVm::builder().build())
            .with_panel_state(detail, false);

        assert_eq!(vm.panel_mode, detail);
        assert!(!vm.panel_open);
        assert!(!vm.panel_chrome.show_cuelist.disabled());
    }

    #[test]
    fn live_metadata_card_failed_when_any_service_failed() {
        let snapshot = publisher_snapshot([
            (
                PublisherServiceRole::Publisher,
                "musicindex-live-publisher@mixxx.service",
                ServiceState::Active,
            ),
            (
                PublisherServiceRole::Producer,
                "mixxx-now-playing@mixxx.service",
                ServiceState::Failed {
                    reason: "exit-code".to_owned(),
                },
            ),
        ]);
        let vm = ShowPageVm::from_queue_publisher_readiness_and_event(
            QueueNowPlayingPageVm::builder().build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
            None,
            Some(&ready_event_input()),
        );
        let card = vm
            .cards
            .iter()
            .find(|card| card.kind == ShowCardKind::LiveMetadata)
            .expect("live metadata card");

        assert_eq!(card.state, ShowCardStateKind::Failed);
        assert_eq!(card.state_label, "Not ready");
    }

    #[test]
    fn live_metadata_card_names_earliest_unready_row_and_section_state() {
        let snapshot = publisher_snapshot([
            (
                PublisherServiceRole::Publisher,
                "musicindex-live-publisher@mixxx.service",
                ServiceState::Active,
            ),
            (
                PublisherServiceRole::Producer,
                "mixxx-now-playing@mixxx.service",
                ServiceState::Inactive,
            ),
        ]);
        let vm = ShowPageVm::from_queue_publisher_readiness_and_event(
            QueueNowPlayingPageVm::builder().build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
            None,
            Some(&ready_event_input()),
        );
        let card = vm
            .cards
            .iter()
            .find(|card| card.kind == ShowCardKind::LiveMetadata)
            .expect("live metadata card");

        assert_eq!(card.primary, "Producer: Inactive");
        assert_eq!(card.secondary, "Live Metadata: not ready");
    }

    #[test]
    fn publisher_section_projects_active_and_inactive_services() {
        let snapshot = publisher_snapshot([
            (
                PublisherServiceRole::Publisher,
                "musicindex-live-publisher@mixxx.service",
                ServiceState::Active,
            ),
            (
                PublisherServiceRole::Producer,
                "mixxx-now-playing@mixxx.service",
                ServiceState::Inactive,
            ),
        ]);
        let vm = ShowPageVm::from_queue_and_publisher(
            QueueNowPlayingPageVm::builder().build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
        );
        let publisher = vm.publisher.expect("publisher section");

        assert_eq!(
            vm.source,
            Some(SourceSectionDisplay {
                title: "Source",
                summary: "Local - Reachable".to_owned(),
                host_name: "Local".to_owned(),
                reachability: SourceReachabilityDisplay {
                    state: SourceReachabilityState::Reachable,
                    label: "Reachable",
                    detail: "Host accepts broadcast control.",
                },
                readiness: None,
                player: None,
            })
        );
        assert_eq!(publisher.title, "Live Metadata");
        assert_eq!(publisher.summary, "Live Metadata: not ready");
        assert_eq!(publisher.services.len(), 2);
        assert_eq!(
            publisher.services[1].state,
            PublisherServiceStateDisplay::Active
        );
        assert!(publisher.services[1].actions.start.disabled());
        assert!(!publisher.services[1].actions.stop.disabled());
        assert_eq!(
            publisher.services[0].state,
            PublisherServiceStateDisplay::Inactive
        );
        assert!(!publisher.services[0].actions.start.disabled());
        assert!(publisher.services[0].actions.stop.disabled());
        assert_eq!(
            vm.stream.expect("stream section").connection.state,
            StreamConnectionState::NotInstalled
        );
    }

    #[test]
    fn publisher_failed_state_carries_reason_and_offers_reset() {
        let snapshot = publisher_snapshot([(
            PublisherServiceRole::Publisher,
            "musicindex-live-publisher@mixxx.service",
            ServiceState::Failed {
                reason: "exit-code".to_owned(),
            },
        )]);
        let vm = ShowPageVm::from_queue_and_publisher(
            QueueNowPlayingPageVm::builder().build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
        );
        let service = &vm.publisher.expect("publisher section").services[1];

        assert_eq!(
            service.state,
            PublisherServiceStateDisplay::Failed {
                reason: "exit-code".to_owned(),
            }
        );
        assert_eq!(service.state.detail(), "Reason: exit-code");
        assert!(service.actions.start.disabled());
        assert!(!service.actions.reset.disabled());
    }

    #[test]
    fn every_publisher_service_state_returns_a_detail_line() {
        // Situational ADR 0063: each service state retains an explanation in Logs.
        let states = [
            PublisherServiceStateDisplay::Active,
            PublisherServiceStateDisplay::Inactive,
            PublisherServiceStateDisplay::Failed {
                reason: "start-limit-hit".to_owned(),
            },
            PublisherServiceStateDisplay::NotInstalled,
            PublisherServiceStateDisplay::NotReachable,
            PublisherServiceStateDisplay::Unknown,
        ];

        for state in states {
            assert!(
                !state.detail().trim().is_empty(),
                "state {state:?} returns an empty detail line"
            );
        }
    }

    #[test]
    fn publisher_not_installed_state_disables_service_commands() {
        let snapshot = publisher_snapshot([(
            PublisherServiceRole::Publisher,
            "musicindex-live-publisher@mixxx.service",
            ServiceState::NotInstalled,
        )]);
        let vm = ShowPageVm::from_queue_and_publisher(
            QueueNowPlayingPageVm::builder().build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
        );
        let service = &vm.publisher.expect("publisher section").services[1];

        assert_eq!(service.state, PublisherServiceStateDisplay::NotInstalled);
        assert_eq!(service.state.detail(), "Unit file not found.");
        assert!(service.actions.start.disabled());
        assert!(service.actions.stop.disabled());
        assert!(service.actions.reset.disabled());
    }

    #[test]
    fn source_section_projects_not_reachable_host_state() {
        let snapshot = publisher_snapshot_on_host(
            "Studio",
            [(
                PublisherServiceRole::Publisher,
                "musicindex-live-publisher@mixxx.service",
                ServiceState::NotReachable,
            )],
        );
        let vm = ShowPageVm::from_queue_and_publisher(
            QueueNowPlayingPageVm::builder().build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
        );

        assert_eq!(
            vm.source,
            Some(SourceSectionDisplay {
                title: "Source",
                summary: "Studio - Not reachable".to_owned(),
                host_name: "Studio".to_owned(),
                reachability: SourceReachabilityDisplay {
                    state: SourceReachabilityState::NotReachable,
                    label: "Not reachable",
                    detail: "Host cannot be reached.",
                },
                readiness: None,
                player: None,
            })
        );
        assert_eq!(
            vm.publisher.expect("publisher section").services[1].state,
            PublisherServiceStateDisplay::NotReachable
        );
    }

    fn cue_readiness_page(
        ids: &[i64],
        snapshot: &BroadcastReadinessSnapshot,
        player: ShowPlayer,
        filter: bool,
    ) -> ShowPageVm {
        let publisher = publisher_snapshot([(
            PublisherServiceRole::Publisher,
            "musicindex-live-publisher@mixxx.service",
            ServiceState::Active,
        )]);
        let tracks = ids
            .iter()
            .map(|id| track(*id, "Cue track", false))
            .collect::<Vec<_>>();
        let mut queue = QueueNowPlayingPageVm::builder().tracks(tracks).build();
        if filter {
            queue.set_text_filter(Some("absent".to_owned()));
            assert!(queue.rows.is_empty());
        }
        ShowPageVm::from_queue_publisher_and_readiness(
            queue,
            Some(&publisher),
            ShowLogPaneDisplay::closed(),
            Some(snapshot),
        )
        .with_source_readiness(Some(snapshot), player)
    }

    fn cue_readiness_snapshot() -> BroadcastReadinessSnapshot {
        BroadcastReadinessSnapshot {
            report: Some(BroadcastReadinessReport {
                summary: BroadcastReadinessSummary {
                    ready: 5,
                    ..Default::default()
                },
                tracks: (1..=5)
                    .map(|id| readiness_track(id, BroadcastReadinessState::Ready))
                    .collect(),
            }),
            error: None,
        }
    }

    #[test]
    fn adr_0107_source_counts_cue_or_library_and_refreshes_card() {
        let snapshot = cue_readiness_snapshot();
        for (ids, player, label) in [
            (vec![1, 2], ShowPlayer::HitIt, "2 tracks ready"),
            (vec![1, 2], ShowPlayer::Mixxx, "5 Library tracks ready"),
            (vec![1, 2, 3], ShowPlayer::HitIt, "3 tracks ready"),
            (vec![1, 1], ShowPlayer::HitIt, "2 tracks ready"),
        ] {
            let page = cue_readiness_page(&ids, &snapshot, player, false);
            let display = page.source.as_ref().unwrap().readiness.as_ref().unwrap();
            assert_eq!(display.count_label, label);
            assert_eq!(display.state, SourceReadinessState::Ready);
            if player == ShowPlayer::HitIt {
                assert_eq!(display.detail, "Each track in the cue has payment routes.");
            }
            assert!(page
                .cards
                .iter()
                .find(|card| card.kind == ShowCardKind::Source)
                .unwrap()
                .secondary
                .contains(label));
        }
    }

    #[test]
    fn adr_0107_source_ignores_problem_outside_cue_and_text_filter() {
        let mut snapshot = cue_readiness_snapshot();
        let report = snapshot.report.as_mut().unwrap();
        report
            .tracks
            .push(readiness_track(6, BroadcastReadinessState::FileMissing));
        report.summary.file_missing = 1;
        for filter in [false, true] {
            let page = cue_readiness_page(&[1, 2], &snapshot, ShowPlayer::HitIt, filter);
            let display = page.source.unwrap().readiness.unwrap();
            assert_eq!(display.count_label, "2 tracks ready");
            assert_eq!(display.state, SourceReadinessState::Ready);
        }
        let page = cue_readiness_page(&[6], &snapshot, ShowPlayer::HitIt, false);
        let display = page.source.unwrap().readiness.unwrap();
        assert_eq!(display.count_label, "1 track not ready");
        assert_eq!(display.detail, "1 with a missing file.");
        assert_eq!(display.state, SourceReadinessState::NeedsAttention);
        assert!(!display.action.disabled());
    }

    #[test]
    fn adr_0107_source_empty_and_unchecked_cue_never_show_ready() {
        let snapshot = cue_readiness_snapshot();
        let page = cue_readiness_page(&[], &snapshot, ShowPlayer::HitIt, false);
        let display = page.source.unwrap().readiness.unwrap();
        assert_eq!(display.count_label, "No tracks in the cue");
        assert_eq!(display.state, SourceReadinessState::Empty);
        for ids in [&[9][..], &[1, 9][..]] {
            let page = cue_readiness_page(ids, &snapshot, ShowPlayer::HitIt, false);
            let display = page.source.unwrap().readiness.unwrap();
            assert_eq!(display.count_label, "1 track not checked");
            assert_eq!(display.state, SourceReadinessState::NeedsAttention);
        }
    }

    #[test]
    fn source_section_projects_cached_broadcast_readiness() {
        let snapshot = publisher_snapshot([(
            PublisherServiceRole::Publisher,
            "musicindex-live-publisher@mixxx.service",
            ServiceState::Active,
        )]);
        let readiness = BroadcastReadinessSnapshot {
            report: Some(BroadcastReadinessReport {
                summary: BroadcastReadinessSummary {
                    ready: 3,
                    no_route_tag: 1,
                    no_routes_upstream: 1,
                    file_missing: 1,
                    not_downloaded: 0,
                    ..BroadcastReadinessSummary::default()
                },
                tracks: vec![readiness_track(7, BroadcastReadinessState::NoRouteTag)],
            }),
            error: None,
        };

        let vm = ShowPageVm::from_queue_publisher_and_readiness(
            QueueNowPlayingPageVm::builder().build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
            Some(&readiness),
        );
        let readiness = vm
            .source
            .expect("source section")
            .readiness
            .expect("readiness display");

        assert_eq!(readiness.count_label, "3 Library tracks not ready");
        assert_eq!(
            readiness.detail,
            "1 without payment routes, 1 needs relay sender routes, 1 with a missing file."
        );
        assert_eq!(readiness.state, SourceReadinessState::NeedsAttention);
        assert!(!readiness.action.disabled());
    }

    /// R3-09: the Source card counts both new states as not ready and names
    /// them in its detail.
    #[test]
    fn adr_0076_route_readiness_source_card_names_both_new_states() {
        let snapshot = publisher_snapshot([(
            PublisherServiceRole::Publisher,
            "musicindex-live-publisher@mixxx.service",
            ServiceState::Active,
        )]);
        let readiness = BroadcastReadinessSnapshot {
            report: Some(BroadcastReadinessReport {
                summary: BroadcastReadinessSummary {
                    ready: 2,
                    route_out_of_date: 2,
                    removed_from_feed: 1,
                    ..BroadcastReadinessSummary::default()
                },
                tracks: vec![
                    readiness_track(7, BroadcastReadinessState::RouteOutOfDate),
                    readiness_track(8, BroadcastReadinessState::RemovedFromFeed),
                ],
            }),
            error: None,
        };

        let vm = ShowPageVm::from_queue_publisher_and_readiness(
            QueueNowPlayingPageVm::builder().build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
            Some(&readiness),
        );
        let readiness = vm
            .source
            .expect("source section")
            .readiness
            .expect("readiness display");

        assert_eq!(readiness.count_label, "3 Library tracks not ready");
        assert_eq!(
            readiness.detail,
            "1 removed from feed, 2 with an out-of-date payment route."
        );
        assert_eq!(readiness.state, SourceReadinessState::NeedsAttention);
        assert!(!readiness.action.disabled());
    }

    #[test]
    fn publisher_service_state_exposes_ten_variants_without_transport_error_payload() {
        assert_eq!(PublisherServiceStateDisplay::ALL_KINDS.len(), 10);
        assert_eq!(
            PublisherServiceStateDisplay::from_service_state(&ServiceState::ProgramNotInstalled),
            PublisherServiceStateDisplay::ProgramNotInstalled
        );
        assert_eq!(
            PublisherServiceStateDisplay::from_service_state(&ServiceState::NotReachable),
            PublisherServiceStateDisplay::NotReachable
        );
        assert_eq!(
            PublisherServiceStateDisplay::from_service_state(&ServiceState::Unknown),
            PublisherServiceStateDisplay::Unknown
        );
    }

    #[test]
    fn event_section_projects_attached_target_and_feed_tag() {
        let snapshot = publisher_snapshot([(
            PublisherServiceRole::Publisher,
            "musicindex-live-publisher@mixxx.service",
            ServiceState::Active,
        )]);
        let mut input = event_input(
            Some(EventSelectionInput {
                show_feed_guid: None,
                kind: EventKind::Created,
                created_at: 0,
                last_checked_at: None,
                label: Some("Late Night".to_owned()),
                event_id: "event&one".to_owned(),
                endpoint: "https://relay.example".to_owned(),
                token_path: "/tmp/event-one.token".to_owned(),
                state: EventState::Live,
                token_file_missing: false,
            }),
            EventTargetListInput::Loaded {
                targets: vec![EventTargetInput {
                    name: "late-night".to_owned(),
                    event_id: "event&one".to_owned(),
                }],
            },
        );

        input.attach_target_name = "late-night".to_owned();
        let vm = ShowPageVm::from_queue_publisher_readiness_and_event(
            QueueNowPlayingPageVm::builder().build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
            None,
            Some(&input),
        );
        let event = vm
            .publisher
            .expect("live metadata")
            .event
            .expect("event row");

        assert_eq!(event.title, "Event");
        assert_eq!(event.event.label, "Late Night");
        assert_eq!(event.event.state.state, EventState::Live);
        assert_eq!(event.target.state, EventTargetAttachmentState::Attached);
        assert_eq!(event.target.label, "late-night");
        assert_eq!(event.target.target_name.as_deref(), Some("late-night"));
        assert_eq!(
            event.feed_tag.as_deref(),
            Some(
                "<podcast:liveValue uri=\"https://relay.example/event?event_id=event%26one\" protocol=\"socket.io\"/>\n\
                 <podcast:liveValue uri=\"https://relay.example/v1/liveitems/event&amp;one\" protocol=\"musicindex\"/>"
            )
        );
        assert!(event.actions.attach.disabled());
        assert!(!event.actions.detach.disabled());
    }

    #[test]
    fn event_section_projects_not_attached_without_empty_target_label() {
        let snapshot = publisher_snapshot([(
            PublisherServiceRole::Publisher,
            "musicindex-live-publisher@mixxx.service",
            ServiceState::Active,
        )]);
        let input = event_input(
            Some(EventSelectionInput {
                show_feed_guid: None,
                kind: EventKind::Created,
                created_at: 0,
                last_checked_at: None,
                label: None,
                event_id: "event-one".to_owned(),
                endpoint: "https://relay.example".to_owned(),
                token_path: "/tmp/event-one.token".to_owned(),
                state: EventState::Live,
                token_file_missing: false,
            }),
            EventTargetListInput::Loaded {
                targets: vec![EventTargetInput {
                    name: "default".to_owned(),
                    event_id: "event-two".to_owned(),
                }],
            },
        );

        let vm = ShowPageVm::from_queue_publisher_readiness_and_event(
            QueueNowPlayingPageVm::builder().build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
            None,
            Some(&input),
        );
        let event = vm
            .publisher
            .expect("live metadata")
            .event
            .expect("event row");

        assert_eq!(event.target.state, EventTargetAttachmentState::NotAttached);
        assert_eq!(event.target.label, "not attached");
        assert!(!event.target.label.is_empty());
        assert_eq!(event.target.target_name, None);
        assert!(!event.actions.attach.disabled());
        assert!(event.actions.detach.disabled());
    }

    #[test]
    fn event_section_disables_attach_for_dead_event_or_unreachable_publisher() {
        let reachable = publisher_snapshot([(
            PublisherServiceRole::Publisher,
            "musicindex-live-publisher@mixxx.service",
            ServiceState::Active,
        )]);
        let unreachable = publisher_snapshot_on_host(
            "Studio",
            [(
                PublisherServiceRole::Publisher,
                "musicindex-live-publisher@mixxx.service",
                ServiceState::NotReachable,
            )],
        );
        let input = event_input(
            Some(EventSelectionInput {
                show_feed_guid: None,
                kind: EventKind::Created,
                created_at: 0,
                last_checked_at: None,
                label: None,
                event_id: "event-one".to_owned(),
                endpoint: "https://relay.example".to_owned(),
                token_path: "/tmp/event-one.token".to_owned(),
                state: EventState::Dead,
                token_file_missing: false,
            }),
            EventTargetListInput::Loaded {
                targets: Vec::new(),
            },
        );

        let dead_vm = ShowPageVm::from_queue_publisher_readiness_and_event(
            QueueNowPlayingPageVm::builder().build(),
            Some(&reachable),
            ShowLogPaneDisplay::closed(),
            None,
            Some(&input),
        );
        let live_input = EventSectionInput {
            publisher_instance: String::new(),
            selected_event: Some(EventSelectionInput {
                show_feed_guid: None,
                kind: EventKind::Created,
                state: EventState::Live,
                ..input.selected_event.clone().expect("event")
            }),
            ..input.clone()
        };
        let unreachable_vm = ShowPageVm::from_queue_publisher_readiness_and_event(
            QueueNowPlayingPageVm::builder().build(),
            Some(&unreachable),
            ShowLogPaneDisplay::closed(),
            None,
            Some(&live_input),
        );

        assert!(dead_vm
            .publisher
            .expect("live metadata")
            .event
            .expect("dead event section")
            .actions
            .attach
            .disabled());
        assert!(unreachable_vm
            .publisher
            .expect("live metadata")
            .event
            .expect("unreachable event section")
            .actions
            .attach
            .disabled());
    }

    #[test]
    fn event_section_reports_unavailable_target_commands() {
        let snapshot = publisher_snapshot([(
            PublisherServiceRole::Publisher,
            "musicindex-live-publisher@mixxx.service",
            ServiceState::Active,
        )]);
        let input = event_input(
            Some(EventSelectionInput {
                show_feed_guid: None,
                kind: EventKind::Created,
                created_at: 0,
                last_checked_at: None,
                label: None,
                event_id: "event-one".to_owned(),
                endpoint: "https://relay.example".to_owned(),
                token_path: "/tmp/event-one.token".to_owned(),
                state: EventState::Live,
                token_file_missing: false,
            }),
            EventTargetListInput::CommandsUnavailable,
        );

        let vm = ShowPageVm::from_queue_publisher_readiness_and_event(
            QueueNowPlayingPageVm::builder().build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
            None,
            Some(&input),
        );
        let event = vm
            .publisher
            .expect("live metadata")
            .event
            .expect("event row");

        assert_eq!(
            event.target.state,
            EventTargetAttachmentState::CommandsUnavailable
        );
        assert_eq!(event.target.label, "Target commands unavailable");
        assert!(event.actions.attach.disabled());
        assert!(event.actions.detach.disabled());
    }

    #[test]
    fn event_section_hints_when_remote_token_file_is_missing() {
        let snapshot = publisher_snapshot_on_host(
            "Studio",
            [(
                PublisherServiceRole::Publisher,
                "musicindex-live-publisher@mixxx.service",
                ServiceState::Active,
            )],
        );
        let mut input = event_input(
            Some(EventSelectionInput {
                show_feed_guid: None,
                kind: EventKind::Created,
                created_at: 0,
                last_checked_at: None,
                label: None,
                event_id: "event-one".to_owned(),
                endpoint: "https://relay.example".to_owned(),
                token_path: "/tmp/event-one.token".to_owned(),
                state: EventState::Live,
                token_file_missing: true,
            }),
            EventTargetListInput::Loaded {
                targets: Vec::new(),
            },
        );
        input.remote_host = true;

        let vm = ShowPageVm::from_queue_publisher_readiness_and_event(
            QueueNowPlayingPageVm::builder().build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
            None,
            Some(&input),
        );

        assert_eq!(
            vm.publisher
                .expect("live metadata")
                .event
                .expect("event row")
                .hint
                .as_deref(),
            Some("Token file is missing locally; copy it to the relay sender host.")
        );
    }

    #[test]
    fn stream_section_projects_connected_signal_recording_and_actions() {
        let snapshot = snapshot_with_encoder(
            Vec::new(),
            broadcast_service_watch::BroadcastEncoderSnapshot {
                server_name: "Main".to_owned(),
                configured: true,
                status: EncoderStatus {
                    state: EncoderState::Connected,
                    recording: RecordingState::Stopped {
                        seconds: Some(0),
                        path: None,
                    },
                    signal: AudioSignalState::Present,
                    listeners: ListenerCount::Known(12),
                    song: Some("Artist - Title".to_owned()),
                    stream_seconds: Some(3_725),
                },
            },
        );
        let vm = ShowPageVm::from_queue_and_publisher(
            QueueNowPlayingPageVm::builder().build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
        );
        let stream = vm.stream.expect("stream section");
        let actions = stream.actions.expect("stream actions");

        assert!(vm.source.is_none());
        assert!(vm.publisher.is_none());
        assert_eq!(stream.title, "Stream");
        assert_eq!(stream.summary, "Main - Connected");
        assert_eq!(stream.connection.state, StreamConnectionState::Connected);
        assert_eq!(stream.signal.state, StreamSignalState::Present);
        assert_eq!(stream.signal.icon_role, StreamStateIconRole::Success);
        assert_eq!(stream.recording.state, StreamRecordingState::Stopped);
        assert_eq!(stream.listeners.label, "12 listeners");
        assert_eq!(stream.encoder_song.as_deref(), Some("Artist - Title"));
        assert_eq!(stream.stream_elapsed_label.as_deref(), Some("1:02:05"));
        assert!(actions.connect.disabled());
        assert!(!actions.disconnect.disabled());
    }

    #[test]
    fn stream_section_distinguishes_connected_without_audio_signal() {
        let with_signal = StreamSignalState::Present.display();
        let without_signal = StreamSignalState::Absent.display();

        assert_ne!(with_signal.label, without_signal.label);
        assert_ne!(with_signal.icon_role, without_signal.icon_role);

        let snapshot = snapshot_with_encoder(
            Vec::new(),
            broadcast_service_watch::BroadcastEncoderSnapshot {
                server_name: "Main".to_owned(),
                configured: true,
                status: EncoderStatus {
                    state: EncoderState::Connected,
                    recording: RecordingState::Stopped {
                        seconds: Some(0),
                        path: None,
                    },
                    signal: AudioSignalState::Absent,
                    listeners: ListenerCount::Unknown,
                    song: None,
                    stream_seconds: None,
                },
            },
        );
        let vm = ShowPageVm::from_queue_and_publisher(
            QueueNowPlayingPageVm::builder().build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
        );
        let stream = vm.stream.expect("stream section");

        assert_eq!(stream.connection.state, StreamConnectionState::Connected);
        assert_eq!(stream.signal.state, StreamSignalState::Absent);
        assert_eq!(stream.signal.label, "The stream gets silence");
        assert_eq!(stream.signal.icon_role, StreamStateIconRole::Warning);
    }

    #[test]
    fn stream_section_projects_connecting_and_recording_file_path() {
        let snapshot = snapshot_with_encoder(
            Vec::new(),
            broadcast_service_watch::BroadcastEncoderSnapshot {
                server_name: "Main".to_owned(),
                configured: true,
                status: EncoderStatus {
                    state: EncoderState::Connecting,
                    recording: RecordingState::Recording {
                        seconds: Some(42),
                        path: Some("/recordings/show.mp3".to_owned()),
                    },
                    signal: AudioSignalState::Unknown,
                    listeners: ListenerCount::Unknown,
                    song: None,
                    stream_seconds: None,
                },
            },
        );
        let vm = ShowPageVm::from_queue_and_publisher(
            QueueNowPlayingPageVm::builder().build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
        );
        let stream = vm.stream.expect("stream section");
        let actions = stream.actions.expect("stream actions");

        assert_eq!(stream.connection.state, StreamConnectionState::Connecting);
        assert_eq!(stream.recording.state, StreamRecordingState::Recording);
        assert_eq!(stream.recording.elapsed_label.as_deref(), Some("0:42"));
        assert_eq!(
            stream.recording.path.as_deref(),
            Some("/recordings/show.mp3")
        );
        assert!(actions.connect.disabled());
        assert!(actions.disconnect.disabled());
    }

    #[test]
    fn stream_not_installed_is_empty_state_without_actions() {
        let snapshot = snapshot_with_encoder(
            Vec::new(),
            broadcast_service_watch::BroadcastEncoderSnapshot {
                server_name: "Not configured".to_owned(),
                configured: false,
                status: EncoderStatus::not_installed(),
            },
        );
        let vm = ShowPageVm::from_queue_and_publisher(
            QueueNowPlayingPageVm::builder().build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
        );
        let stream = vm.stream.expect("stream section");

        assert_eq!(stream.connection.state, StreamConnectionState::NotInstalled);
        assert_eq!(stream.recording.state, StreamRecordingState::Unknown);
        assert!(stream.actions.is_none());
    }

    #[test]
    fn show_page_carries_a_command_message() {
        // Every broadcast command wrote its error to `settings_status`, which
        // only `Settings` rendered. A failed Connect on `Show` looked like a
        // press that did nothing at all.
        let vm = ShowPageVm::idle();
        assert_eq!(vm.status_message, None);

        let vm = vm.with_status_message("Stream command error: butt refused");
        assert_eq!(
            vm.status_message.as_deref(),
            Some("Stream command error: butt refused")
        );

        let vm = vm.with_status_message("   ");
        assert_eq!(vm.status_message, None, "blank text clears the message");
    }

    #[test]
    fn selecting_the_open_card_again_closes_the_panel() {
        let vm = ShowPageVm::idle().select_card(ShowCardKind::Source);
        assert!(vm.panel_open);
        assert_eq!(vm.panel_mode, ShowPanelMode::Detail(ShowCardKind::Source));

        let vm = vm.select_card(ShowCardKind::Source);
        assert!(!vm.panel_open, "a second select closes the panel");

        let vm = vm.select_card(ShowCardKind::Source);
        assert!(vm.panel_open, "a third select opens it again");
    }

    #[test]
    fn selecting_a_different_card_keeps_the_panel_open() {
        let vm = ShowPageVm::idle()
            .select_card(ShowCardKind::Source)
            .select_card(ShowCardKind::Stream);
        assert!(vm.panel_open);
        assert_eq!(vm.panel_mode, ShowPanelMode::Detail(ShowCardKind::Stream));
    }

    fn show_with_log_services() -> ShowPageVm {
        let snapshot = publisher_snapshot([
            (
                PublisherServiceRole::Producer,
                "mixxx-now-playing@mixxx.service",
                ServiceState::Active,
            ),
            (
                PublisherServiceRole::Publisher,
                "musicindex-live-publisher@mixxx.service",
                ServiceState::Active,
            ),
        ]);
        ShowPageVm::from_queue_and_publisher(
            QueueNowPlayingPageVm::builder().build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
        )
    }

    /// Situational ADR 0063: log intent is independent of card/panel selection.
    #[test]
    fn show_logs_name_each_unit_and_survive_card_selection_and_panel_close() {
        for role in [
            PublisherServiceRole::Producer,
            PublisherServiceRole::Publisher,
        ] {
            let mut vm = show_with_log_services();
            let request = vm.toggle_publisher_logs(role).expect("read requested");
            let service = vm
                .publisher
                .as_ref()
                .unwrap()
                .services
                .iter()
                .find(|service| service.role == role)
                .unwrap();
            assert_eq!(vm.log_pane.unit_name, service.unit_name);
            // Situational ADR 0070: header state is separate from the complete identity.
            assert_eq!(vm.log_pane.header_status, Some(service.state.label()));
            assert!(service.logs.open);
            assert!(!service.logs.action.a11y_label.is_empty());
            assert!(!vm.log_pane.close.disabled());
            assert!(!vm.log_pane.close.a11y_label.is_empty());
            assert!(vm
                .log_pane
                .apply_result(request, Ok("first line\nsecond line\n".to_owned())));
            assert_eq!(vm.log_pane.line_count, 2);
            assert_eq!(vm.log_pane.line_count_label, "2 log lines");
            let pane = vm.log_pane.clone();
            vm = vm.select_card(ShowCardKind::Stream).close_panel();
            assert_eq!(vm.log_pane, pane);
            let mode = vm.panel_mode;
            let queue = vm.queue.clone();
            vm.close_publisher_logs();
            assert!(!vm.log_pane.open);
            assert!(vm.log_pane.close.disabled());
            assert_eq!(vm.panel_mode, mode);
            assert!(!vm.panel_open);
            assert_eq!(vm.queue, queue);
        }
    }

    /// Situational ADR 0063: repeated Logs presses cycle even during a pending read.
    #[test]
    fn show_logs_cycle_same_unit_and_switch_other_unit() {
        let mut vm = show_with_log_services();
        let first = vm
            .toggle_publisher_logs(PublisherServiceRole::Producer)
            .unwrap();
        assert!(vm
            .toggle_publisher_logs(PublisherServiceRole::Producer)
            .is_none());
        assert!(!vm.log_pane.open);
        assert!(!vm.log_pane.apply_result(first, Ok("late".to_owned())));
        let second = vm
            .toggle_publisher_logs(PublisherServiceRole::Producer)
            .unwrap();
        let third = vm
            .toggle_publisher_logs(PublisherServiceRole::Publisher)
            .unwrap();
        assert_ne!(first, second);
        assert_ne!(second, third);
        assert!(vm.log_pane.shows_role(PublisherServiceRole::Publisher));
        assert!(!vm
            .log_pane
            .apply_result(second, Err("late failure".to_owned())));
        assert!(vm.log_pane.apply_result(third, Ok("current".to_owned())));
        assert!(!vm
            .log_pane
            .apply_result(second, Ok("late success".to_owned())));
        assert_eq!(vm.log_pane.text, "current");
        assert!(vm
            .toggle_publisher_logs(PublisherServiceRole::Publisher)
            .is_none());
        assert!(!vm.log_pane.open);
    }

    /// Situational ADR 0063: a close/reopen of the same unit invalidates its earlier read.
    #[test]
    fn show_logs_discard_old_and_duplicate_results_after_close_and_reprojection() {
        let mut vm = show_with_log_services();
        let old = vm
            .toggle_publisher_logs(PublisherServiceRole::Producer)
            .unwrap();
        vm.close_publisher_logs();
        assert!(!vm
            .log_pane
            .apply_result(old, Err("closed failure".to_owned())));
        let current = vm
            .toggle_publisher_logs(PublisherServiceRole::Producer)
            .unwrap();
        vm = ShowPageVm::from_queue_and_publisher(vm.queue.clone(), None, vm.log_pane.clone())
            .with_panel_state(ShowPanelMode::Detail(ShowCardKind::LiveMetadata), false);
        let pane = vm.log_pane.clone();
        assert!(!vm
            .log_pane
            .apply_result(old, Ok("old unit result".to_owned())));
        assert_eq!(vm.log_pane, pane);
        assert!(vm
            .log_pane
            .apply_result(current, Err("current failure".to_owned())));
        assert_eq!(vm.log_pane.text, "current failure");
        assert_eq!(vm.log_pane.line_count_label, "Log read failed");
        assert!(!vm
            .log_pane
            .apply_result(current, Ok("duplicate".to_owned())));
        assert_eq!(
            vm.panel_mode,
            ShowPanelMode::Detail(ShowCardKind::LiveMetadata)
        );
        assert!(!vm.panel_open);
    }

    /// Situational ADR 0063: losing a host does not disable the action that closes its logs.
    #[test]
    fn show_logs_can_close_after_the_service_becomes_unreachable() {
        let mut vm = show_with_log_services();
        vm.toggle_publisher_logs(PublisherServiceRole::Publisher)
            .unwrap();
        let snapshot = publisher_snapshot([(
            PublisherServiceRole::Publisher,
            "musicindex-live-publisher@mixxx.service",
            ServiceState::NotReachable,
        )]);
        vm = ShowPageVm::from_queue_and_publisher(vm.queue, Some(&snapshot), vm.log_pane);
        assert!(!vm.publisher.as_ref().unwrap().services[0]
            .logs
            .action
            .disabled());
        assert!(vm
            .toggle_publisher_logs(PublisherServiceRole::Publisher)
            .is_none());
        assert!(!vm.log_pane.open);
        assert!(vm.publisher.as_ref().unwrap().services[1]
            .logs
            .action
            .disabled());
    }

    /// Situational ADR 0063: a successful empty journal has display-ready feedback.
    #[test]
    fn show_logs_empty_read_is_display_ready() {
        let mut vm = show_with_log_services();
        let request = vm
            .toggle_publisher_logs(PublisherServiceRole::Producer)
            .unwrap();
        assert!(vm.log_pane.apply_result(request, Ok(String::new())));
        assert_eq!(vm.log_pane.text, "No log lines returned.");
        assert_eq!(vm.log_pane.line_count, 0);
        assert_eq!(vm.log_pane.line_count_label, "0 log lines");
    }

    /// Situational ADR 0070: bounded dragging and closing preserve the log preference.
    #[test]
    fn adr_0070_log_height_is_bounded_and_survives_close() {
        let mut vm = show_with_log_services();
        vm.toggle_publisher_logs(PublisherServiceRole::Producer)
            .unwrap();
        assert!(vm.log_pane.update_geometry(500.0, 4.0));
        vm.log_pane.resize(800.0);
        assert!((vm.log_pane.height - 432.0).abs() < f32::EPSILON);
        vm.log_pane.resize(-100.0);
        assert!((vm.log_pane.height - SHOW_LOG_MIN_HEIGHT).abs() < f32::EPSILON);
        vm.log_pane.resize(f32::NAN);
        assert!(vm.log_pane.height.is_finite());
        let height = vm.log_pane.height;
        vm.close_publisher_logs();
        vm.toggle_publisher_logs(PublisherServiceRole::Producer)
            .unwrap();
        assert!((vm.log_pane.height - height).abs() < f32::EPSILON);
        assert!(!vm.log_pane.update_geometry(500.0, 4.0));
    }

    /// Situational ADR 0070: short regions spend card space first and restore log height.
    #[test]
    fn adr_0070_log_space_precedes_cards_and_restores_after_resize() {
        let mut pane = ShowLogPaneDisplay::closed();
        pane.update_geometry(700.0, 4.0);
        pane.resize(360.0);
        for (region, expected_log) in [
            (500.0, 360.0),
            (270.0, 202.0),
            (230.0, 200.0),
            (180.0, 176.0),
            (0.0, 0.0),
            (-10.0, 0.0),
            (700.0, 360.0),
        ] {
            pane.update_geometry(region, 4.0);
            assert!((pane.height - expected_log).abs() < f32::EPSILON);
            assert!(pane.height <= (region - 4.0).max(0.0));
        }
        let before = pane.clone();
        assert!(!pane.update_geometry(f32::NAN, 4.0));
        assert!(!pane.update_geometry(500.0, f32::INFINITY));
        assert_eq!(pane, before);
    }

    /// ADR 0111 criterion 3: the Live Metadata card data has one line for each
    /// instance, and the mark is on the lock holder only.
    #[test]
    fn adr_0111_live_metadata_card_has_one_line_for_each_instance_and_one_mark() {
        let mut snapshot = publisher_snapshot([
            (
                PublisherServiceRole::Producer,
                "producer.service",
                ServiceState::Active,
            ),
            (
                PublisherServiceRole::Publisher,
                "publisher.service",
                ServiceState::Active,
            ),
        ]);
        snapshot.instances = ["mixxx", "show-1", "show-2"]
            .into_iter()
            .map(|name| broadcast_service_watch::BroadcastInstanceSnapshot {
                name: name.to_owned(),
                publisher: ServiceState::Active,
                producer: if name == "show-2" {
                    ServiceState::NotInstalled
                } else {
                    ServiceState::Inactive
                },
            })
            .collect();
        snapshot.mixxx_holder = Some("show-1".to_owned());

        let section = PublisherSectionDisplay::from_snapshot(
            Some(&snapshot),
            &ShowLogPaneDisplay::closed(),
            Some(EventSectionDisplay::from_input(&ready_event_input(), true)),
        )
        .expect("section");

        let names: Vec<_> = section
            .instances
            .iter()
            .map(|line| line.name.as_str())
            .collect();
        assert_eq!(names, ["mixxx", "show-1", "show-2"]);
        let marked: Vec<_> = section
            .instances
            .iter()
            .filter(|line| line.holds_mixxx)
            .map(|line| line.name.as_str())
            .collect();
        assert_eq!(marked, ["show-1"]);
        assert_eq!(section.instances[2].producer.label(), "Not installed");
    }

    fn publisher_snapshot<const N: usize>(
        units: [(PublisherServiceRole, &str, ServiceState); N],
    ) -> broadcast_service_watch::BroadcastServiceWatchSnapshot {
        publisher_snapshot_on_host("Local", units)
    }

    fn publisher_snapshot_on_host<const N: usize>(
        host_name: &str,
        units: [(PublisherServiceRole, &str, ServiceState); N],
    ) -> broadcast_service_watch::BroadcastServiceWatchSnapshot {
        snapshot_with_encoder(
            units
                .into_iter()
                .map(|(role, unit_name, state)| {
                    broadcast_service_watch::BroadcastServiceUnitSnapshot {
                        role,
                        host_name: host_name.to_owned(),
                        unit_name: unit_name.to_owned(),
                        state,
                    }
                })
                .collect(),
            broadcast_service_watch::BroadcastEncoderSnapshot {
                server_name: "Not configured".to_owned(),
                configured: false,
                status: EncoderStatus::not_installed(),
            },
        )
    }

    fn snapshot_with_encoder(
        units: Vec<broadcast_service_watch::BroadcastServiceUnitSnapshot>,
        encoder: broadcast_service_watch::BroadcastEncoderSnapshot,
    ) -> broadcast_service_watch::BroadcastServiceWatchSnapshot {
        broadcast_service_watch::BroadcastServiceWatchSnapshot {
            read_started_at: std::time::Instant::now(),
            at: std::time::Instant::now(),
            units,
            instances: Vec::new(),
            mixxx_holder: None,
            encoder,
        }
    }

    fn ready_event_input() -> EventSectionInput {
        event_input(
            Some(EventSelectionInput {
                show_feed_guid: None,
                kind: EventKind::Created,
                created_at: 0,
                last_checked_at: None,
                label: None,
                event_id: "event-one".to_owned(),
                endpoint: "https://relay.example".to_owned(),
                token_path: "/tmp/event-one.token".to_owned(),
                state: EventState::Live,
                token_file_missing: false,
            }),
            EventTargetListInput::Loaded {
                targets: vec![EventTargetInput {
                    name: "default".to_owned(),
                    event_id: "event-one".to_owned(),
                }],
            },
        )
    }

    fn adr_0110_event(kind: EventKind, state: EventState) -> EventSelectionInput {
        EventSelectionInput {
            kind,
            state,
            event_id: "event-one".to_owned(),
            ..ready_event_input().selected_event.expect("event")
        }
    }

    fn adr_0110_event_display(input: &EventSectionInput) -> EventSectionDisplay {
        let snapshot = publisher_snapshot([(
            PublisherServiceRole::Publisher,
            "publisher.service",
            ServiceState::Active,
        )]);
        ShowPageVm::from_queue_publisher_readiness_and_event(
            QueueNowPlayingPageVm::builder().build(),
            Some(&snapshot),
            ShowLogPaneDisplay::closed(),
            None,
            Some(input),
        )
        .publisher
        .and_then(|publisher| publisher.event)
        .expect("event section")
    }

    fn adr_0110_targets(event_id: &str) -> EventTargetListInput {
        EventTargetListInput::Loaded {
            targets: vec![EventTargetInput {
                name: "default".to_owned(),
                event_id: event_id.to_owned(),
            }],
        }
    }

    /// ADR 0110 Decision 5: a Dead reserved row gives Check and no Replace. A Dead created row keeps Replace.
    #[test]
    fn adr_0110_dead_reserved_row_gives_check_and_no_replace() {
        let reserved = adr_0110_event_display(&event_input(
            Some(adr_0110_event(EventKind::Reserved, EventState::Dead)),
            adr_0110_targets("event-one"),
        ));
        assert!(reserved.actions.replace.disabled());
        assert!(!reserved.actions.check.disabled());
        let primary = reserved.primary.expect("primary control");
        assert_eq!(primary.intent, EventControlIntent::Check);
        assert_ne!(primary.action.label, "Replace");
        assert_eq!(
            reserved.hint.as_deref(),
            Some("The relay no longer has this reserved event. Reserve a new event with the relay command, then add it.")
        );
        assert_eq!(reserved.event.kind, Some(EventKind::Reserved));

        let created = adr_0110_event_display(&event_input(
            Some(adr_0110_event(EventKind::Created, EventState::Dead)),
            adr_0110_targets("event-one"),
        ));
        assert!(!created.actions.replace.disabled());
        assert_eq!(
            created.primary.expect("primary control").intent,
            EventControlIntent::Replace
        );
        assert_eq!(created.hint, None);
    }

    /// ADR 0110 Decision 1: the event list and the inspector name the kind.
    #[test]
    fn adr_0110_the_picker_and_the_selection_name_the_kind() {
        let mut input = event_input(
            Some(adr_0110_event(EventKind::Reserved, EventState::Live)),
            adr_0110_targets("event-one"),
        );
        input.registry.events = vec![
            adr_0110_event(EventKind::Reserved, EventState::Live),
            EventSelectionInput {
                show_feed_guid: None,
                event_id: "event-two".to_owned(),
                ..adr_0110_event(EventKind::Created, EventState::Live)
            },
        ];
        let display = adr_0110_event_display(&input);
        assert!(display.picker.entries[0].detail.contains("Reserved"));
        assert!(display.picker.entries[1].detail.contains("Created"));
        assert_eq!(display.event.kind.map(EventKind::label), Some("Reserved"));
    }

    /// ADR 0110 Decision 3: the suggested path and the command text.
    #[test]
    fn adr_0110_suggested_path_and_relay_command() {
        let folder = std::path::Path::new("/fixture/tokens");
        let path = suggested_token_path(folder, "friday-show").expect("path");
        assert_eq!(
            path,
            std::path::PathBuf::from("/fixture/tokens/reserved/friday-show.token")
        );
        let command = relay_command("friday-show", &path.to_string_lossy()).expect("command");
        assert_eq!(
            command,
            "tools/relay-event reserve friday-show /fixture/tokens/reserved/friday-show.token"
        );
        assert!(command.contains(&*path.to_string_lossy()));
        // A path with a space gets quotes. A single quote is escaped.
        assert_eq!(
            relay_command("show", "/a b/it's.token").as_deref(),
            Some("tools/relay-event reserve show '/a b/it'\\''s.token'")
        );
        // An empty or unsafe name gives no path and no command.
        for name in ["", ".hidden", "a/b", "a b", "../x"] {
            assert_eq!(suggested_token_path(folder, name), None, "{name:?}");
            assert_eq!(relay_command(name, "/x"), None, "{name:?}");
        }
    }

    /// ADR 0110 Decision 2: the dialog shows the stored row or the failed check.
    #[test]
    fn adr_0110_add_reserved_outcome_lines() {
        assert_eq!(ReservedAddOutcome::Idle.message(), None);
        let (stored, failure) = ReservedAddOutcome::Added {
            event_id: "event-one".to_owned(),
            check_failure: None,
            selection_error: None,
        }
        .message()
        .expect("line");
        assert!(stored.contains("event-one") && !failure);
        let (unknown, failure) = ReservedAddOutcome::Added {
            event_id: "event-one".to_owned(),
            check_failure: Some("no answer".to_owned()),
            selection_error: None,
        }
        .message()
        .expect("line");
        assert!(unknown.contains("Unknown") && unknown.contains("no answer") && failure);
        let (refused, failure) =
            ReservedAddOutcome::Failed("add reserved event check 4 (mode): bad".to_owned())
                .message()
                .expect("line");
        assert!(refused.contains("check 4") && refused.contains("No row stored") && failure);
    }

    /// ADR 0110 Decision 2: "Add reserved event" is available unless a command runs or the registry is not loaded.
    #[test]
    fn adr_0110_add_reserved_action_availability() {
        let mut input = event_input(None, EventTargetListInput::Unknown);
        assert!(!adr_0110_event_display(&input)
            .actions
            .add_reserved
            .disabled());
        assert_eq!(
            adr_0110_event_display(&input).actions.add_reserved.label,
            "Add reserved event"
        );
        input.feedback.check = EventCommandState::Working;
        assert!(adr_0110_event_display(&input)
            .actions
            .add_reserved
            .disabled());
        input.feedback.check = EventCommandState::Idle;
        input.registry.status = EventRegistryStatus::Loading;
        assert!(adr_0110_event_display(&input)
            .actions
            .add_reserved
            .disabled());
    }

    /// ADR 0110 Decision 7: Attach asks only when the target carries a different event.
    #[test]
    fn adr_0110_attach_asks_only_for_a_different_event_on_the_target() {
        let event = Some(adr_0110_event(EventKind::Created, EventState::Live));
        let different =
            adr_0110_event_display(&event_input(event.clone(), adr_0110_targets("event-other")));
        assert_eq!(
            different.attach_confirmation,
            Some(AttachConfirmationDisplay {
                target_name: "default".to_owned(),
                target_event_id: "event-other".to_owned(),
                selected_event_id: "event-one".to_owned(),
            })
        );
        let same =
            adr_0110_event_display(&event_input(event.clone(), adr_0110_targets("event-one")));
        assert_eq!(same.attach_confirmation, None);
        let empty = adr_0110_event_display(&event_input(event.clone(), adr_0110_targets("")));
        assert_eq!(empty.attach_confirmation, None);
        let no_target = adr_0110_event_display(&event_input(
            event.clone(),
            EventTargetListInput::Loaded {
                targets: Vec::new(),
            },
        ));
        assert_eq!(no_target.attach_confirmation, None);
        let unread = adr_0110_event_display(&event_input(event, EventTargetListInput::Unknown));
        assert_eq!(unread.attach_confirmation, None);
    }

    /// Situational ADR 0113: event liveness and attachment precede running services.
    #[test]
    fn show_event_readiness_table_covers_liveness_and_every_attachment_result() {
        let snapshot = publisher_snapshot([
            (
                PublisherServiceRole::Publisher,
                "publisher.service",
                ServiceState::Active,
            ),
            (
                PublisherServiceRole::Producer,
                "producer.service",
                ServiceState::Active,
            ),
        ]);
        for (state, expected, action) in [
            (
                EventState::None,
                ShowCardStateKind::Attention,
                Some(EventRegistryAction::Create),
            ),
            (
                EventState::Dead,
                ShowCardStateKind::Failed,
                Some(EventRegistryAction::Replace),
            ),
            (
                EventState::Unknown,
                ShowCardStateKind::Unknown,
                Some(EventRegistryAction::Check),
            ),
            (EventState::Live, ShowCardStateKind::Ok, None),
        ] {
            let mut input = ready_event_input();
            if state == EventState::None {
                input.selected_event = None;
            } else {
                input.selected_event.as_mut().unwrap().state = state;
            }
            let vm = ShowPageVm::from_queue_publisher_readiness_and_event(
                QueueNowPlayingPageVm::builder().build(),
                Some(&snapshot),
                ShowLogPaneDisplay::closed(),
                None,
                Some(&input),
            );
            assert_eq!(vm.cards.len(), 3);
            let card = vm
                .cards
                .iter()
                .find(|card| card.kind == ShowCardKind::LiveMetadata)
                .unwrap();
            assert_eq!(card.state, expected);
            let section = vm.publisher.unwrap();
            assert_eq!(
                section.services.iter().map(|s| s.label).collect::<Vec<_>>(),
                ["Producer", "Relay sender"]
            );
            let event = section.event.unwrap();
            for candidate in [
                EventRegistryAction::Create,
                EventRegistryAction::Replace,
                EventRegistryAction::Check,
            ] {
                let display = event.actions.registry_action(candidate);
                assert_eq!(
                    !display.disabled(),
                    action == Some(candidate)
                        || (candidate == EventRegistryAction::Check && state != EventState::None)
                );
                assert!(!display.a11y_label.is_empty());
            }
            assert_eq!(
                event.actions.copy_feed_tag.disabled(),
                state == EventState::None
            );
            if state != EventState::None {
                assert!(event.feed_tag.unwrap().contains("event-one"));
            }
        }
        assert_event_attachment_readiness(&snapshot);
    }

    /// Situational ADR 0113: attachment query failures cannot claim confirmed absence.
    fn assert_event_attachment_readiness(
        snapshot: &broadcast_service_watch::BroadcastServiceWatchSnapshot,
    ) {
        for (targets, expected, attach) in [
            (
                EventTargetListInput::Unknown,
                ShowCardStateKind::Unknown,
                false,
            ),
            (
                EventTargetListInput::CommandsUnavailable,
                ShowCardStateKind::Unknown,
                false,
            ),
            (
                EventTargetListInput::NotReachable,
                ShowCardStateKind::Unknown,
                false,
            ),
            (
                EventTargetListInput::Failed {
                    detail: "query rejected".to_owned(),
                },
                ShowCardStateKind::Unknown,
                false,
            ),
            (
                EventTargetListInput::Loaded { targets: vec![] },
                ShowCardStateKind::Attention,
                true,
            ),
        ] {
            let mut input = ready_event_input();
            input.targets = targets;
            let event = EventSectionDisplay::from_input(&input, true);
            assert_eq!(!event.actions.attach.disabled(), attach);
            assert!(!event.target.detail.is_empty());
            let section = PublisherSectionDisplay::from_snapshot(
                Some(snapshot),
                &ShowLogPaneDisplay::closed(),
                Some(event),
            )
            .unwrap();
            assert_eq!(live_metadata_card_state(&section).0, expected);
        }
    }

    /// Situational ADR 0113: stopped, transient, absent, and unknown services cannot read Ready.
    #[test]
    fn show_event_readiness_table_covers_every_service_state() {
        for state in [
            PublisherServiceStateDisplay::Active,
            PublisherServiceStateDisplay::Inactive,
            PublisherServiceStateDisplay::Starting,
            PublisherServiceStateDisplay::Stopping,
            PublisherServiceStateDisplay::Working,
            PublisherServiceStateDisplay::Unknown,
            PublisherServiceStateDisplay::NotInstalled,
            PublisherServiceStateDisplay::NotReachable,
            PublisherServiceStateDisplay::Failed {
                reason: "exit-code".to_owned(),
            },
        ] {
            for role in [
                PublisherServiceRole::Producer,
                PublisherServiceRole::Publisher,
            ] {
                let snapshot = publisher_snapshot([
                    (
                        PublisherServiceRole::Publisher,
                        "publisher.service",
                        ServiceState::Active,
                    ),
                    (
                        PublisherServiceRole::Producer,
                        "producer.service",
                        ServiceState::Active,
                    ),
                ]);
                let mut section = PublisherSectionDisplay::from_snapshot(
                    Some(&snapshot),
                    &ShowLogPaneDisplay::closed(),
                    Some(EventSectionDisplay::from_input(&ready_event_input(), true)),
                )
                .unwrap();
                let service = section
                    .services
                    .iter_mut()
                    .find(|service| service.role == role)
                    .unwrap();
                service.state = state.clone();
                service.badge = service_badge(&state);
                section.update_summary();
                let card = ShowCardDisplay::from_live_metadata(&section);
                let expected = match state {
                    PublisherServiceStateDisplay::Active => ShowCardStateKind::Ok,
                    PublisherServiceStateDisplay::Failed { .. } => ShowCardStateKind::Failed,
                    _ => ShowCardStateKind::Attention,
                };
                assert_eq!(card.state, expected, "{role:?}: {state:?}");
                if state != PublisherServiceStateDisplay::Active {
                    assert!(card.primary.starts_with(service_label(role)));
                    assert_eq!(card.secondary, "Live Metadata: not ready");
                }
            }
        }
    }

    /// Situational ADR 0113: busy commands serialize; a failed check preserves registration success.
    #[test]
    fn show_event_unknown_check_retry_and_working_actions_are_typed() {
        let mut input = ready_event_input();
        input.selected_event.as_mut().unwrap().state = EventState::Unknown;
        input.targets = EventTargetListInput::Loaded { targets: vec![] };
        let event = EventSectionDisplay::from_input(&input, true);
        assert_eq!(event.actions.check.label, "Check");
        assert!(!event.actions.check.disabled());
        assert!(
            event.actions.create.disabled()
                && event.actions.replace.disabled()
                && event.actions.attach.disabled()
        );
        for state in [EventState::None, EventState::Dead, EventState::Unknown] {
            let mut busy = input.clone();
            if state == EventState::None {
                busy.selected_event = None;
            } else {
                busy.selected_event.as_mut().unwrap().state = state;
            }
            for feedback in [
                EventCommandFeedback {
                    verification_failure: None,
                    selection: EventCommandState::Idle,
                    target_read: EventCommandState::Idle,
                    target_mutation: EventCommandState::Idle,
                    active_action: None,
                    registration: EventCommandState::Working,
                    check: EventCommandState::Idle,
                    ..EventCommandFeedback::default()
                },
                EventCommandFeedback {
                    verification_failure: None,
                    selection: EventCommandState::Idle,
                    target_read: EventCommandState::Idle,
                    target_mutation: EventCommandState::Idle,
                    active_action: None,
                    registration: EventCommandState::Succeeded,
                    check: EventCommandState::Working,
                    ..EventCommandFeedback::default()
                },
            ] {
                busy.feedback = feedback;
                let event = EventSectionDisplay::from_input(&busy, true);
                assert!(
                    event.actions.create.disabled()
                        && event.actions.replace.disabled()
                        && event.actions.check.disabled()
                );
                assert!(event.registration_message.is_some() || event.check_message.is_some());
            }
        }
        input.feedback = EventCommandFeedback {
            verification_failure: None,
            selection: EventCommandState::Idle,
            target_read: EventCommandState::Idle,
            target_mutation: EventCommandState::Idle,
            active_action: None,
            registration: EventCommandState::Succeeded,
            check: EventCommandState::Failed {
                detail: "connection lost".to_owned(),
            },
            ..EventCommandFeedback::default()
        };
        let event = EventSectionDisplay::from_input(&input, true);
        assert_eq!(event.event.state.state, EventState::Unknown);
        assert_eq!(event.actions.check.label, "Retry check");
        assert!(!event.actions.check.disabled());
        assert!(
            event.actions.create.disabled()
                && event.actions.replace.disabled()
                && event.actions.attach.disabled()
        );
        assert!(event.registration_message.unwrap().contains("registered"));
        assert!(event.check_message.unwrap().contains("connection lost"));
    }

    fn event_input(
        selected_event: Option<EventSelectionInput>,
        targets: EventTargetListInput,
    ) -> EventSectionInput {
        EventSectionInput {
            publisher_instance: String::new(),
            liveness_confirmed: true,
            registry: EventRegistryInput::default(),
            context: String::new(),
            request: 0,
            feedback: EventCommandFeedback::default(),
            selected_event,
            targets,
            attach_target_name: "default".to_owned(),
            remote_host: false,
        }
    }

    fn service_states() -> Vec<ServiceState> {
        vec![
            ServiceState::Active,
            ServiceState::Inactive,
            ServiceState::Starting,
            ServiceState::Stopping,
            ServiceState::Failed {
                reason: "exit-code".to_owned(),
            },
            ServiceState::NotInstalled,
            ServiceState::NotReachable,
            ServiceState::Unknown,
        ]
    }

    fn assert_uniform_card(card: &ShowCardDisplay) {
        assert!(card.a11y_label.contains(&card.primary));
        assert!(card.a11y_label.contains(&card.secondary));
        assert!(
            !card.title.trim().is_empty(),
            "card {card:?} has an empty title"
        );
        assert!(
            !card.state_label.trim().is_empty(),
            "card {card:?} has an empty state label"
        );
        assert!(
            !card.primary.trim().is_empty(),
            "card {card:?} has an empty primary line"
        );
        assert!(
            card.secondary.is_empty() || !card.secondary.trim().is_empty(),
            "card {card:?} has a whitespace-only secondary line"
        );
        assert!(
            !card.a11y_label.trim().is_empty(),
            "card {card:?} has an empty accessibility label"
        );
    }
    /// Situational ADR 0113: configured name AND ID decide attachment, including an empty name.
    #[test]
    fn compact_event_configured_target_and_remote_hint() {
        let mut input = ready_event_input();
        let EventTargetListInput::Loaded { targets } = &mut input.targets else {
            unreachable!()
        };
        targets[0].name = "unused".to_owned();
        let event = EventSectionDisplay::from_input(&input, true);
        assert_eq!(
            event.badge,
            ShowItemBadge::new(ShowCardStateKind::Attention, "Not attached")
        );
        assert!(event.actions.detach.disabled());
        assert!(!event.actions.attach.disabled());
        for name in ["", "   "] {
            input.attach_target_name = name.to_owned();
            let event = EventSectionDisplay::from_input(&input, true);
            assert_eq!(event.badge.label, "Target not set");
            assert!(event.actions.attach.disabled() && event.actions.detach.disabled());
        }
        input.attach_target_name = " default ".to_owned();
        let EventTargetListInput::Loaded { targets } = &mut input.targets else {
            unreachable!()
        };
        targets.push(EventTargetInput {
            name: "default".to_owned(),
            event_id: "event-one".to_owned(),
        });
        input.remote_host = true;
        input.selected_event.as_mut().unwrap().token_file_missing = true;
        let event = EventSectionDisplay::from_input(&input, true);
        assert_eq!(
            event.badge,
            ShowItemBadge::new(ShowCardStateKind::Ok, "Attached")
        );
        assert_eq!(event.target.target_name.as_deref(), Some("default"));
        assert!(event.hint.unwrap().contains("missing locally"));
        input.remote_host = false;
        assert!(event_hint(&input).is_none());
        input.remote_host = true;
        input.selected_event.as_mut().unwrap().token_file_missing = false;
        assert!(event_hint(&input).is_none());
        input.selected_event = None;
        assert!(event_hint(&input).is_none());
    }

    /// Situational ADR 0113: independently completed read failures override retained confirmation.
    #[test]
    fn compact_event_passive_checks_and_mutations_have_distinct_readiness() {
        let mut input = ready_event_input();
        input.feedback.check = EventCommandState::Working;
        input.feedback.target_read = EventCommandState::Working;
        let event = EventSectionDisplay::from_input(&input, true);
        assert_eq!(event.badge.kind, ShowCardStateKind::Ok);
        assert_eq!(event.activity, Some("Checking"));
        assert!(event.primary.unwrap().action.disabled());
        input.liveness_confirmed = false;
        assert_eq!(
            EventSectionDisplay::from_input(&input, true).badge.label,
            "Checking"
        );
        input.liveness_confirmed = true;
        input.targets = EventTargetListInput::Failed {
            detail: "private diagnostic body".to_owned(),
        };
        let event = EventSectionDisplay::from_input(&input, true);
        assert_eq!(event.badge.label, "Target read failed");
        input.feedback.check = EventCommandState::Failed {
            detail: "relay query failed".to_owned(),
        };
        input.feedback.verification_failure = Some("relay query failed".to_owned());
        input.targets = ready_event_input().targets;
        assert_eq!(
            EventSectionDisplay::from_input(&input, true).badge.label,
            "Check failed"
        );
        // Retrying preserves the failed confirmation until a new answer.
        input.feedback.check = EventCommandState::Working;
        assert_eq!(
            EventSectionDisplay::from_input(&input, true).badge.label,
            "Check failed"
        );
        input.feedback = EventCommandFeedback::default();
        input.selected_event.as_mut().unwrap().state = EventState::Unknown;
        input.feedback.check = EventCommandState::Working;
        assert_eq!(
            EventSectionDisplay::from_input(&input, true).badge.label,
            "Checking"
        );
        for (intent, expected) in [
            (EventControlIntent::Create, "Creating"),
            (EventControlIntent::Replace, "Replacing"),
            (EventControlIntent::Attach, "Attaching"),
            (EventControlIntent::Detach, "Detaching"),
        ] {
            let mut input = ready_event_input();
            input.feedback.active_action = Some(intent);
            if matches!(
                intent,
                EventControlIntent::Create | EventControlIntent::Replace
            ) {
                input.feedback.registration = EventCommandState::Working;
            } else {
                input.feedback.target_mutation = EventCommandState::Working;
            }
            let event = EventSectionDisplay::from_input(&input, true);
            assert_eq!(
                event.badge,
                ShowItemBadge::new(ShowCardStateKind::Unknown, expected)
            );
            assert!(
                event.actions.create.disabled()
                    && event.actions.replace.disabled()
                    && event.actions.check.disabled()
                    && event.actions.attach.disabled()
                    && event.actions.detach.disabled()
            );
            let expected_id = match intent {
                EventControlIntent::Create => event.actions.create.id,
                EventControlIntent::Replace => event.actions.replace.id,
                EventControlIntent::Attach => event.actions.attach.id,
                EventControlIntent::Detach => event.actions.detach.id,
                _ => unreachable!(),
            };
            assert_eq!(event.primary.as_ref().unwrap().action.id, expected_id);
            assert!(!event.logs.disabled() && !event.actions.copy_feed_tag.disabled());
        }
    }

    /// Situational ADR 0113: event badge labels distinguish unknown facts from absence.
    fn assert_compact_event_badge_table() {
        use ShowCardStateKind::{Attention, Failed, Ok, Unknown};
        let ready = ready_event_input();
        for (targets, kind, label) in [
            (EventTargetListInput::Unknown, Unknown, "Target unknown"),
            (
                EventTargetListInput::CommandsUnavailable,
                Unknown,
                "Commands unavailable",
            ),
            (EventTargetListInput::NotReachable, Unknown, "Not reachable"),
            (
                EventTargetListInput::Failed {
                    detail: "bad json".to_owned(),
                },
                Unknown,
                "Target read failed",
            ),
            (
                EventTargetListInput::Loaded { targets: vec![] },
                Attention,
                "Not attached",
            ),
            (ready.targets.clone(), Ok, "Attached"),
        ] {
            let mut input = ready.clone();
            input.targets = targets;
            assert_eq!(
                EventSectionDisplay::from_input(&input, true).badge,
                ShowItemBadge::new(kind, label)
            );
        }
        for (state, kind, label) in [
            (EventState::Dead, Failed, "Dead"),
            (EventState::Unknown, Unknown, "Unknown"),
            (EventState::None, Attention, "No event"),
        ] {
            let mut input = ready.clone();
            if state == EventState::None {
                input.selected_event = None;
            } else {
                input.selected_event.as_mut().unwrap().state = state;
            }
            assert_eq!(
                EventSectionDisplay::from_input(&input, true).badge,
                ShowItemBadge::new(kind, label)
            );
        }
        for (status, label) in [
            (EventRegistryStatus::Loading, "Loading"),
            (
                EventRegistryStatus::Failed("locked".to_owned()),
                "Events unavailable",
            ),
        ] {
            let mut input = ready.clone();
            input.registry.status = status;
            assert_eq!(
                EventSectionDisplay::from_input(&input, true).badge,
                ShowItemBadge::new(Unknown, label)
            );
        }
        let mut missing = ready.clone();
        missing.selected_event = None;
        missing.registry.selected_id = Some("gone".to_owned());
        let event = EventSectionDisplay::from_input(&missing, true);
        assert_eq!(event.badge.label, "Event unavailable");
        assert!(event.actions.create.disabled());
    }

    /// Situational ADR 0113: every label and every role combination uses the same badge facts.
    #[test]
    fn compact_event_badge_tables_and_card_equivalence() {
        use ShowCardStateKind::{Attention, Failed, Ok, Unknown};
        assert_compact_event_badge_table();
        let ready = ready_event_input();
        let states = [
            PublisherServiceStateDisplay::Active,
            PublisherServiceStateDisplay::Inactive,
            PublisherServiceStateDisplay::Starting,
            PublisherServiceStateDisplay::Stopping,
            PublisherServiceStateDisplay::Failed {
                reason: "exit-code".to_owned(),
            },
            PublisherServiceStateDisplay::NotInstalled,
            PublisherServiceStateDisplay::NotReachable,
            PublisherServiceStateDisplay::Unknown,
            PublisherServiceStateDisplay::Working,
        ];
        for (state, (kind, label)) in states.iter().zip([
            (Ok, "Active"),
            (Attention, "Inactive"),
            (Attention, "Starting"),
            (Attention, "Stopping"),
            (Failed, "Failed"),
            (Attention, "Not installed"),
            (Attention, "Not reachable"),
            (Unknown, "Unknown"),
            (Unknown, "Working"),
        ]) {
            assert_eq!(service_badge(state), ShowItemBadge::new(kind, label));
        }
        let snapshot = publisher_snapshot([
            (PublisherServiceRole::Producer, "p", ServiceState::Active),
            (PublisherServiceRole::Publisher, "q", ServiceState::Active),
        ]);
        for event_ok in [false, true] {
            for producer in &states {
                for publisher in &states {
                    let mut input = ready.clone();
                    if !event_ok {
                        input.selected_event.as_mut().unwrap().state = EventState::Dead;
                    }
                    let mut section = PublisherSectionDisplay::from_snapshot(
                        Some(&snapshot),
                        &ShowLogPaneDisplay::closed(),
                        Some(EventSectionDisplay::from_input(&input, true)),
                    )
                    .unwrap();
                    section.services[0].badge = service_badge(producer);
                    section.services[1].badge = service_badge(publisher);
                    let card_ok = live_metadata_card_state(&section).0 == Ok;
                    assert_eq!(
                        card_ok,
                        event_ok
                            && producer.kind() == PublisherServiceStateKind::Active
                            && publisher.kind() == PublisherServiceStateKind::Active
                    );
                }
            }
        }
        for units in [
            vec![],
            vec![snapshot.units[0].clone()],
            vec![snapshot.units[0].clone(), snapshot.units[0].clone()],
            vec![
                snapshot.units[0].clone(),
                snapshot.units[1].clone(),
                snapshot.units[1].clone(),
            ],
        ] {
            let mut snapshot = snapshot.clone();
            snapshot.units = units;
            let section = PublisherSectionDisplay::from_snapshot(
                Some(&snapshot),
                &ShowLogPaneDisplay::closed(),
                Some(EventSectionDisplay::from_input(&ready, true)),
            )
            .unwrap();
            assert_eq!(section.services.len(), 2);
            assert!(section
                .services
                .iter()
                .any(|service| service.badge.label == "Status unavailable"));
            assert_ne!(live_metadata_card_state(&section).0, Ok);
        }
    }

    /// Situational ADR 0063: snapshot/source switching preserves exact text and rejects stale journals.
    #[test]
    fn compact_event_logs_picker_and_diagnostics_are_identity_scoped() {
        let mut input = ready_event_input();
        input.registry.events = vec![input.selected_event.clone().unwrap()];
        input.registry.selected_id = Some("event-one".to_owned());
        let mut other = input.selected_event.clone().unwrap();
        other.event_id = "event-two".to_owned();
        other.label = Some("Same label".to_owned());
        input.registry.events.insert(0, other.clone());
        input.feedback.registration = EventCommandState::Succeeded;
        input.feedback.check = EventCommandState::Failed {
            detail: "HTTP 503 diagnostic body".to_owned(),
        };
        input.record_event_report(EventReportOperation::Registration, chrono::Utc::now());
        input.record_event_report(EventReportOperation::Check, chrono::Utc::now());
        let event = EventSectionDisplay::from_input(&input, true);
        assert!(event.picker.entries[0].detail.contains("event-two"));
        assert!(event.picker.entries[1]
            .label
            .contains("Selected · Configured"));
        assert!(!event.summary.contains("token") && !event.summary.contains("503"));
        assert!(
            event.diagnostics.contains("/tmp/event-one.token")
                && event.diagnostics.contains("HTTP 503 diagnostic body")
        );
        assert!(event
            .diagnostics
            .contains(event.feed_tag.as_deref().unwrap()));
        let mut colliding = input.registry.events.clone();
        colliding[0].event_id = "aaaaaaaaaaaaaaaaaa1-same-suffix".to_owned();
        colliding[1].event_id = "bbbbbbbbbbbbbbbbbb2-same-suffix".to_owned();
        assert_ne!(
            picker_event_id(&colliding[0].event_id, &colliding),
            picker_event_id(&colliding[1].event_id, &colliding)
        );
        assert!(
            compact_event_label(&"long label ".repeat(20))
                .chars()
                .count()
                <= 33
        );
        let mut pane = ShowLogPaneDisplay::closed();
        let stale = pane.begin_read(
            PublisherServiceRole::Producer,
            "producer.service".to_owned(),
        );
        // Situational ADR 0070: switching to Event must clear the service header state.
        pane.header_status = Some("Active");
        pane.show_event(&input);
        assert_eq!(pane.header_status, None);
        let event_source = pane.source.clone();
        input.registry.revision += 1;
        pane.show_event(&input);
        assert_eq!(pane.source, event_source);
        assert!(!pane.close.disabled());
        assert!(!pane.apply_result(stale, Ok("old journal".to_owned())));
        let first_text = pane.text.clone();
        input.selected_event = Some(other);
        input.registry.selected_id = Some("event-two".to_owned());
        input.registry.revision += 1;
        pane.show_event(&input);
        assert!(pane.unit_name.contains("event-two"));
        assert_ne!(pane.source, event_source);
        assert_ne!(pane.text, first_text);
        assert!(pane.text.contains("App selected event event-two."));
        let current = pane.begin_read(
            PublisherServiceRole::Publisher,
            "publisher.service".to_owned(),
        );
        assert!(!pane.shows_event());
        assert!(pane.apply_result(current, Ok("line one\nline two\n".to_owned())));
        assert_eq!(pane.text, "line one\nline two\n");
    }

    /// R19-06: the Event section, Event Logs and the diagnostics give the same two tags,
    /// Socket.IO first (Studio ADR 0323 item 13).
    #[test]
    fn adr_0059_task_019_event_section_logs_and_diagnostics_give_one_url_tag() {
        let socket_io = "<podcast:liveValue uri=\"https://relay.example/event?event_id=event%26one\" protocol=\"socket.io\"/>";
        let musicindex = "<podcast:liveValue uri=\"https://relay.example/v1/liveitems/event&amp;one\" protocol=\"musicindex\"/>";
        let expected = format!("{socket_io}\n{musicindex}");
        let expected = expected.as_str();
        let mut input = ready_event_input();
        let event = input.selected_event.as_mut().unwrap();
        event.event_id = "event&one".to_owned();
        let event = EventSectionDisplay::from_input(&input, true);
        assert_eq!(event.feed_tag.as_deref(), Some(expected));
        assert!(!event.actions.copy_feed_tag.disabled());
        assert_eq!(
            event.actions.copy_feed_tag.a11y_label,
            "Copy listener feed tag"
        );
        let lines: Vec<&str> = event.diagnostics.lines().collect();
        let first = lines
            .iter()
            .position(|line| *line == socket_io)
            .expect("Socket.IO tag line");
        assert_eq!(lines.get(first + 1), Some(&musicindex));
        let mut pane = ShowLogPaneDisplay::closed();
        pane.show_event(&input);
        assert_eq!(pane.feed_tag.as_deref(), Some(expected));
        assert!(pane.copy_feed_tag.is_some_and(|action| !action.disabled()));
    }

    /// R19-08: an endpoint with no usable host gives no tag and an unavailable copy action.
    #[test]
    fn adr_0059_task_019_endpoint_without_usable_host_gives_no_tag() {
        let mut input = ready_event_input();
        input.selected_event.as_mut().unwrap().endpoint = "ftp://relay.example".to_owned();
        let event = EventSectionDisplay::from_input(&input, true);
        assert_eq!(event.feed_tag, None);
        assert!(event.actions.copy_feed_tag.disabled());
        assert_eq!(
            event.actions.copy_feed_tag.a11y_label,
            "Copy listener feed tag. The stored relay endpoint of this event has no host."
        );
        assert!(event.diagnostics.contains(
            "App cannot make the feed tag for event event-one, because its relay endpoint \
             ftp://relay.example has no usable host."
        ));
        assert!(!event.diagnostics.contains("podcast:liveValue"));
        let mut pane = ShowLogPaneDisplay::closed();
        pane.show_event(&input);
        assert_eq!(pane.feed_tag, None);
        assert!(pane.copy_feed_tag.is_none());
    }

    /// ADR 0111 criterion 7: the "Go on air" model for Mixxx gives the steps of
    /// Decision 6 in order and stops at a failed step.
    #[test]
    fn adr_0111_go_on_air_for_mixxx_gives_the_steps_in_order_and_stops_at_a_failure() {
        let mut sequence = OnAirSequence::for_mixxx();
        assert_eq!(
            sequence.steps,
            [
                OnAirStep::SwitchProducer,
                OnAirStep::CheckEvent,
                OnAirStep::ConnectStream,
                OnAirStep::StartStudioLiveItem,
                OnAirStep::StartRecording,
            ]
        );
        assert_eq!(sequence.next_step(), Some(OnAirStep::SwitchProducer));
        sequence.complete(Ok(()));
        assert_eq!(sequence.next_step(), Some(OnAirStep::CheckEvent));
        sequence.complete(Ok(()));
        assert_eq!(sequence.next_step(), Some(OnAirStep::ConnectStream));
        sequence.complete(Err("The stream did not connect.".to_owned()));
        assert_eq!(
            sequence.next_step(),
            None,
            "a failed step stops the sequence"
        );
        assert_eq!(
            sequence.failure.as_ref().map(|failure| failure.row),
            Some(OnAirRow::Stream)
        );
        assert!(!sequence
            .steps
            .iter()
            .any(|step| matches!(step, OnAirStep::AttachEvent | OnAirStep::PlayCue)));
    }

    /// ADR 0111 criterion 8: the "End show" model for Mixxx gives only the steps
    /// for the parts that `HitIt` started, in the order of Decision 7, and
    /// continues after a failed step.
    #[test]
    fn adr_0111_end_show_for_mixxx_gives_only_started_parts_and_continues_after_a_failure() {
        let all = StartedParts {
            stream: true,
            recording: true,
            show_instance: Some("show-1".to_owned()),
            private_stopped: Some("mixxx".to_owned()),
            ..StartedParts::default()
        };
        let mut sequence = EndShowSequence::for_mixxx(&all, true);
        assert_eq!(
            sequence.steps,
            [
                EndShowStep::StopRecording,
                EndShowStep::DisconnectStream,
                EndShowStep::StopShowProducer,
                EndShowStep::StopShowPublisher,
                EndShowStep::StartPrivateProducer,
                EndShowStep::EndStudioLiveItem,
            ]
        );
        sequence.complete(Err("no encoder".to_owned()));
        assert_eq!(
            sequence.next_step(),
            Some(EndShowStep::DisconnectStream),
            "a failed step does not stop the sequence"
        );
        let started_show_only = StartedParts {
            show_instance: Some("show-1".to_owned()),
            ..StartedParts::default()
        };
        assert_eq!(
            EndShowSequence::for_mixxx(&started_show_only, true).steps,
            [
                EndShowStep::StopShowProducer,
                EndShowStep::StopShowPublisher,
                EndShowStep::EndStudioLiveItem
            ]
        );
        assert_eq!(
            EndShowSequence::for_mixxx(&StartedParts::default(), true).steps,
            [EndShowStep::EndStudioLiveItem]
        );
    }

    /// ADR 0111 criteria 5 and 12: with `HitIt` the sequences are as before. "Go
    /// on air" needs a selected show instance.
    #[test]
    fn adr_0111_hitit_sequence_is_unchanged_and_go_needs_a_selected_show_instance() {
        assert_eq!(
            OnAirSequence::new(Vec::new(), true).steps,
            [
                OnAirStep::AttachEvent,
                OnAirStep::ConnectStream,
                OnAirStep::StartStudioLiveItem,
                OnAirStep::PlayCue
            ]
        );
        let facts = on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        );
        let selected = ready_page(true, AudioSignalState::Present)
            .with_on_air_band(facts)
            .on_air
            .unwrap();
        assert!(selected.go_available);
        let mut none = facts;
        none.show_player.selected = SelectedInstance::None;
        let page = ready_page(true, AudioSignalState::Present).with_on_air_band(none);
        let band = page.on_air.unwrap();
        assert!(!band.go_available);
        assert!(band
            .go_cause
            .as_deref()
            .is_some_and(|cause| cause.contains("show instance")));
        let mut private = facts;
        private.show_player.selected = SelectedInstance::Private("mixxx");
        let page = ready_page(true, AudioSignalState::Present).with_on_air_band(private);
        assert!(!page.on_air.unwrap().go_available);
        let refusal = page
            .source
            .and_then(|source| source.player)
            .unwrap()
            .refusal;
        assert!(refusal
            .is_some_and(|text| text.contains("ADR 0111 Decision 4") && text.contains("mixxx")));
    }

    /// ADR 0111 Decision 6 (operator choice of 2026-11-21): a drop folder problem, for example
    /// an SSH host, makes "Go on air" with `HitIt` unavailable and the Source inspector says why.
    /// With Mixxx the problem does not apply.
    #[test]
    fn adr_0111_drop_folder_problem_blocks_go_on_air_with_hitit_only() {
        let facts = on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        );
        let mut problem = facts;
        problem.show_player.drop_folder_problem = Some("The drop folder is local.");
        let page = ready_page(true, AudioSignalState::Present).with_on_air_band(problem);
        let band = page.on_air.clone().unwrap();
        assert!(!band.go_available);
        assert_eq!(band.go_cause.as_deref(), Some("The drop folder is local."));
        let note = page
            .source
            .and_then(|source| source.player)
            .unwrap()
            .refusal;
        assert_eq!(note.as_deref(), Some("The drop folder is local."));
        let mut mixxx = problem;
        mixxx.show_player.player = ShowPlayer::Mixxx;
        let page = ready_page(true, AudioSignalState::Present).with_on_air_band(mixxx);
        assert!(page.on_air.unwrap().go_available);
    }

    /// ADR 0112 Decision 3: the view model gives no "Make show instance" action
    /// for a `liquidsoap` host, and keeps it for a Mixxx host.
    #[test]
    fn adr_0112_make_show_instance_is_not_available_on_a_station_host() {
        let facts = on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        );
        let page = ready_page(true, AudioSignalState::Present).with_on_air_band(facts);
        let publisher = page.publisher.unwrap();
        assert!(publisher.make_instance_available);
        assert!(publisher.dj_grants.is_none());
        let mut station = facts;
        station.show_player.producer = ProducerKind::Liquidsoap;
        let page = ready_page(true, AudioSignalState::Present).with_on_air_band(station);
        let publisher = page.publisher.unwrap();
        assert!(!publisher.make_instance_available);
        assert!(!publisher.dj_grants.unwrap().disabled());
    }

    /// ADR 0112 Decision 4: a station host has no refusal text and has its controls. The line
    /// of the station instance has no Mixxx mark. Stop gives a confirmation with the instance
    /// name. A Mixxx host has no confirmation.
    #[test]
    fn adr_0112_station_host_has_controls_one_line_and_a_stop_confirmation() {
        let facts = on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        );
        let mut station = facts;
        station.show_player.producer = ProducerKind::Liquidsoap;
        station.show_player.selected = SelectedInstance::None;
        station.show_player.private_instance = "my-station";
        let mut page = ready_page(true, AudioSignalState::Present);
        page.publisher.as_mut().unwrap().instances = vec![ShowInstanceLine {
            name: "my-station".to_owned(),
            publisher: PublisherServiceStateDisplay::Active,
            producer: PublisherServiceStateDisplay::Active,
            holds_mixxx: true,
        }];
        let section = page.with_on_air_band(station).publisher.unwrap();
        assert_eq!(section.service_refusal, None);
        assert!(section
            .services
            .iter()
            .any(|service| !service.actions.stop.disabled()));
        assert_eq!(section.instances.len(), 1);
        assert!(!section.instances[0].holds_mixxx);
        assert!(!section.instances[0].text().contains("Mixxx"));
        let question = section.stop_confirmation.unwrap();
        assert_eq!(question.instance, "my-station");
        assert!(question.title.contains("my-station"));
        assert!(question.message.contains("my-station"));
        assert!(question.message.contains("listeners pay nobody"));
        let player = ShowPlayerDisplay::from_facts(&station.show_player);
        assert_eq!(player.instance_text, "Station instance: my-station");
        assert!(player.refusal.unwrap().contains("ADR 0112 Decision 3"));
        assert!(station
            .show_player
            .instance_cause()
            .unwrap()
            .contains("station host"));
        let page = ready_page(true, AudioSignalState::Present).with_on_air_band(facts);
        assert_eq!(page.publisher.unwrap().stop_confirmation, None);
    }

    /// ADR 0111 Decision 4: with no selection or the private instance, Start, Stop and Reset of
    /// the role units are unavailable and the inspector says why. A show instance keeps them.
    #[test]
    fn adr_0111_service_controls_are_refused_on_the_private_instance() {
        let facts = on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        );
        let page = ready_page(true, AudioSignalState::Present).with_on_air_band(facts);
        let section = page.publisher.unwrap();
        assert_eq!(section.service_refusal, None);
        assert!(section
            .services
            .iter()
            .any(|service| !service.actions.stop.disabled()));
        for selected in [SelectedInstance::Private("mixxx"), SelectedInstance::None] {
            let mut refused = facts;
            refused.show_player.selected = selected;
            let page = ready_page(true, AudioSignalState::Present).with_on_air_band(refused);
            let section = page.publisher.unwrap();
            assert!(section.service_refusal.is_some());
            assert!(section.services.iter().all(|service| {
                service.actions.start.disabled()
                    && service.actions.stop.disabled()
                    && service.actions.reset.disabled()
            }));
        }
        let mut private = facts;
        private.show_player.selected = SelectedInstance::Private("mixxx");
        let text = ready_page(true, AudioSignalState::Present)
            .with_on_air_band(private)
            .publisher
            .unwrap()
            .service_refusal
            .unwrap();
        assert!(text.contains("ADR 0111 Decision 4") && text.contains("mixxx"));
    }

    /// ADR 0111 Decision 6: with Mixxx, "Go on air" needs the stream and the event, not mpv or a cue.
    #[test]
    fn adr_0111_mixxx_go_needs_no_mpv_and_names_the_track_data_rule() {
        let mut facts = on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        );
        facts.show_player.player = ShowPlayer::Mixxx;
        facts.player_is_mpv = false;
        facts.mpv_ping_succeeded = false;
        let page = ready_page(true, AudioSignalState::Present).with_on_air_band(facts);
        let band = page.on_air.as_ref().unwrap();
        assert!(band.go_available, "{:?}", band.go_cause);
        assert!(band.confirmation_message.contains("next track"));
        let note = page
            .source
            .and_then(|source| source.player)
            .unwrap()
            .mixxx_note;
        assert!(note.is_some_and(|text| text.contains("next track")));
    }

    /// ADR 0112 criterion 5: the DJ audio text shows only for an event on a station target.
    #[test]
    fn adr_0112_go_confirmation_has_the_dj_audio_text_only_for_a_station_event() {
        let mut facts = on_air_facts(
            crate::view_models::audio_setup::TestSoundOutcome::NotTested,
            true,
        );
        facts.show_player.player = ShowPlayer::Mixxx;
        let message = |facts: OnAirFacts<'static>| {
            ready_page(true, AudioSignalState::Present)
                .with_on_air_band(facts)
                .on_air
                .unwrap()
                .confirmation_message
        };
        let plain = message(facts);
        assert!(!plain.contains("DJ audio"), "{plain}");
        facts.show_player.selected_event_on_station = true;
        let station = message(facts);
        assert!(station.starts_with("Connect the DJ audio to the station first."));
        assert!(station.contains("only after the audio is connected"));
        assert!(station.ends_with(&plain), "{station}");
    }
}

/// Renderer-free badge shared by card and item projections (ADR 0113/0063).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ShowItemBadge {
    pub(crate) kind: ShowCardStateKind,
    pub(crate) label: &'static str,
}

impl ShowItemBadge {
    const fn new(kind: ShowCardStateKind, label: &'static str) -> Self {
        Self { kind, label }
    }
}

/// Registry loading is distinct from a successfully read empty registry.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) enum EventRegistryStatus {
    Loading,
    Failed(String),
    #[default]
    Loaded,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct EventRegistryInput {
    pub(crate) status: EventRegistryStatus,
    pub(crate) events: Vec<EventSelectionInput>,
    pub(crate) selected_id: Option<String>,
    pub(crate) revision: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EventControlIntent {
    Create,
    Replace,
    Check,
    ReadTargets,
    Attach,
    Detach,
    Refresh,
    CopyFeedTag,
    /// Open the dialog that adds a reserved event (ADR 0110 Decision 2).
    AddReserved,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct EventControlDisplay {
    pub(crate) intent: EventControlIntent,
    pub(crate) action: EventActionDisplay,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct EventPickerEntry {
    pub(crate) detail: String,
    pub(crate) event_id: String,
    pub(crate) label: String,
    pub(crate) a11y_label: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct EventPickerDisplay {
    pub(crate) label: String,
    pub(crate) a11y_label: String,
    pub(crate) availability: EventActionAvailability,
    pub(crate) entries: Vec<EventPickerEntry>,
}

fn event_control(id: &'static str, label: &'static str, available: bool) -> EventActionDisplay {
    registry_action_display(id, label, label, available)
}

fn event_badge(input: &EventSectionInput, target: &EventTargetAttachmentDisplay) -> ShowItemBadge {
    use ShowCardStateKind::{Attention, Failed, Ok, Unknown};
    let feedback = &input.feedback;
    let value = if feedback.registration == EventCommandState::Working {
        (
            Unknown,
            if feedback.active_action == Some(EventControlIntent::Replace) {
                tr_label("show-event-replacing")
            } else {
                tr_label("show-event-creating")
            },
        )
    } else if feedback.target_mutation == EventCommandState::Working {
        (
            Unknown,
            if feedback.active_action == Some(EventControlIntent::Detach) {
                tr_label("show-event-detaching")
            } else {
                tr_label("show-event-attaching")
            },
        )
    } else {
        match &input.registry.status {
            EventRegistryStatus::Loading => {
                return ShowItemBadge::new(Unknown, tr_label("show-event-loading"))
            }
            EventRegistryStatus::Failed(_) => {
                return ShowItemBadge::new(Unknown, tr_label("show-event-unavailable"))
            }
            EventRegistryStatus::Loaded => {}
        }
        let Some(event) = &input.selected_event else {
            return ShowItemBadge::new(
                Attention,
                if input.registry.selected_id.is_some() {
                    tr_label("show-event-selection-unavailable")
                } else {
                    tr_label("show-event-none")
                },
            );
        };
        if feedback.verification_failure.is_some()
            || matches!(feedback.check, EventCommandState::Failed { .. })
        {
            (Unknown, tr_label("show-event-check-failed"))
        } else if feedback.check == EventCommandState::Working && !input.liveness_confirmed {
            (Unknown, tr_label("show-event-checking"))
        } else {
            match event.state {
                EventState::None => (Attention, tr_label("show-event-none")),
                EventState::Dead => (Failed, tr_label("show-event-dead")),
                EventState::Unknown => (
                    Unknown,
                    if feedback.check == EventCommandState::Working {
                        tr_label("show-event-checking")
                    } else {
                        tr_label("show-event-unknown")
                    },
                ),
                EventState::Live if input.attach_target_name.trim().is_empty() => {
                    (Attention, tr_label("show-event-target-unset"))
                }
                EventState::Live => match target.state {
                    EventTargetAttachmentState::Attached => {
                        (Ok, tr_label("show-event-target-attached"))
                    }
                    EventTargetAttachmentState::NotAttached => {
                        (Attention, tr_label("show-event-target-not-attached"))
                    }
                    EventTargetAttachmentState::Unknown => {
                        (Unknown, tr_label("show-event-target-unknown"))
                    }
                    EventTargetAttachmentState::CommandsUnavailable => {
                        (Unknown, tr_label("show-event-commands-unavailable"))
                    }
                    EventTargetAttachmentState::NotReachable => {
                        (Unknown, tr_label("show-event-target-not-reachable"))
                    }
                    EventTargetAttachmentState::Failed => {
                        (Unknown, tr_label("show-event-target-read-failed"))
                    }
                },
            }
        }
    };
    ShowItemBadge::new(value.0, value.1)
}

fn service_badge(state: &PublisherServiceStateDisplay) -> ShowItemBadge {
    let kind = match state.kind() {
        PublisherServiceStateKind::Active => ShowCardStateKind::Ok,
        PublisherServiceStateKind::Failed => ShowCardStateKind::Failed,
        PublisherServiceStateKind::Unknown | PublisherServiceStateKind::Working => {
            ShowCardStateKind::Unknown
        }
        PublisherServiceStateKind::Inactive
        | PublisherServiceStateKind::Starting
        | PublisherServiceStateKind::Stopping
        | PublisherServiceStateKind::NotInstalled
        | PublisherServiceStateKind::ProgramNotInstalled
        | PublisherServiceStateKind::NotReachable => ShowCardStateKind::Attention,
    };
    ShowItemBadge::new(kind, state.label())
}

fn event_primary(
    input: &EventSectionInput,
    actions: &EventActionsDisplay,
) -> Option<EventControlDisplay> {
    use EventControlIntent::{Attach, Check, Create, Detach, ReadTargets, Refresh, Replace};
    if input.feedback.working() {
        let intent = input.feedback.active_action.unwrap_or(Check);
        let label = match intent {
            Create => tr_label("show-event-creating"),
            Replace => tr_label("show-event-replacing"),
            Attach => tr_label("show-event-attaching"),
            Detach => tr_label("show-event-detaching"),
            _ => tr_label("show-event-checking"),
        };
        let mut action = match intent {
            Create => actions.create.clone(),
            Replace => actions.replace.clone(),
            Check => actions.check.clone(),
            Attach => actions.attach.clone(),
            Detach => actions.detach.clone(),
            ReadTargets => event_control("event-read-targets", label, false),
            Refresh => event_control("event-refresh", label, false),
            EventControlIntent::CopyFeedTag => actions.copy_feed_tag.clone(),
            EventControlIntent::AddReserved => actions.add_reserved.clone(),
        };
        action.label = label;
        match intent {
            Create => tr_label("show-event-creating-accessible"),
            Replace => tr_label("show-event-replacing-accessible"),
            Attach => tr_label("show-event-attaching-accessible"),
            Detach => tr_label("show-event-detaching-accessible"),
            _ => tr_label("show-event-checking-accessible"),
        }
        .clone_into(&mut action.a11y_label);
        action.availability = EventActionAvailability::Unavailable;
        return Some(EventControlDisplay { intent, action });
    }
    let (intent, action) = match &input.registry.status {
        EventRegistryStatus::Loading => (
            Refresh,
            event_control("event-refresh", tr_label("show-event-loading"), false),
        ),
        EventRegistryStatus::Failed(_) => (
            Refresh,
            event_control("event-refresh", tr_label("show-event-retry-registry"), true),
        ),
        EventRegistryStatus::Loaded => match &input.selected_event {
            None if input.registry.events.is_empty() && input.registry.selected_id.is_none() => {
                (Create, actions.create.clone())
            }
            None => return None,
            Some(_)
                if input.feedback.verification_failure.is_some()
                    || matches!(input.feedback.check, EventCommandState::Failed { .. }) =>
            {
                (Check, actions.check.clone())
            }
            Some(event) => match event.state {
                EventState::None => return None,
                EventState::Unknown => (Check, actions.check.clone()),
                // ADR 0110 Decision 5: a Dead reserved row gives Check and no Replace.
                EventState::Dead if event.kind == EventKind::Reserved => {
                    (Check, actions.check.clone())
                }
                EventState::Dead => (Replace, actions.replace.clone()),
                EventState::Live => match &input.targets {
                    EventTargetListInput::Loaded { .. } if actions.attach.disabled() => {
                        return None
                    }
                    EventTargetListInput::Loaded { .. } => (Attach, actions.attach.clone()),
                    _ => (
                        ReadTargets,
                        event_control(
                            "event-read-targets",
                            tr_label("show-event-retry-targets"),
                            true,
                        ),
                    ),
                },
            },
        },
    };
    Some(EventControlDisplay { intent, action })
}

fn repair_event_accessible(
    intent: EventControlIntent,
    in_overflow: bool,
    attach_target: &str,
    replaced_event: Option<&str>,
    detach_target: Option<&str>,
) -> String {
    use EventControlIntent::{
        AddReserved, Attach, Check, CopyFeedTag, Create, Detach, ReadTargets, Refresh, Replace,
    };
    match intent {
        Create => tr_label("show-event-repair-create").to_owned(),
        Replace => tr_label("show-event-repair-replace").to_owned(),
        Check if in_overflow => tr_label("show-event-repair-check-again").to_owned(),
        Check => tr_label("show-event-repair-check").to_owned(),
        ReadTargets => tr_label("show-event-repair-targets").to_owned(),
        Refresh => tr_label("show-event-repair-registry").to_owned(),
        AddReserved => tr_label("show-event-repair-add-reserved").to_owned(),
        Attach => match replaced_event {
            Some(event) => tr_message(
                "show-event-repair-attach-replace",
                &[("event", event.into()), ("target", attach_target.into())],
            ),
            None if attach_target.is_empty() => tr_label("show-event-repair-attach").to_owned(),
            None => tr_message(
                "show-event-repair-attach-target",
                &[("target", attach_target.into())],
            ),
        },
        Detach => match detach_target {
            Some(target) => tr_message(
                "show-event-repair-detach-target",
                &[("target", target.into())],
            ),
            None => tr_label("show-event-repair-detach").to_owned(),
        },
        CopyFeedTag => unreachable!("The feed tag does not use a repair action"),
    }
}

fn event_overflow(
    input: &EventSectionInput,
    actions: &EventActionsDisplay,
) -> Vec<EventControlDisplay> {
    if input.selected_event.is_none() {
        return Vec::new();
    }
    let mut check = actions.check.clone();
    check.label = tr_label("show-event-check-again");
    tr_label("show-event-check-again-accessible").clone_into(&mut check.a11y_label);
    vec![
        EventControlDisplay {
            intent: EventControlIntent::CopyFeedTag,
            action: actions.copy_feed_tag.clone(),
        },
        EventControlDisplay {
            intent: EventControlIntent::Check,
            action: check,
        },
        EventControlDisplay {
            intent: EventControlIntent::Detach,
            action: actions.detach.clone(),
        },
    ]
}

fn event_picker(input: &EventSectionInput, event: &EventSelectionDisplay) -> EventPickerDisplay {
    let configured_id = match &input.targets {
        EventTargetListInput::Loaded { targets } if !input.attach_target_name.trim().is_empty() => {
            targets
                .iter()
                .find(|target| target.name == input.attach_target_name.trim())
                .map(|target| target.event_id.as_str())
        }
        _ => None,
    };
    let entries = input
        .registry
        .events
        .iter()
        .map(|entry| {
            let selected = input.registry.selected_id.as_deref() == Some(&entry.event_id);
            let configured = configured_id == Some(&entry.event_id);
            let id = picker_event_id(&entry.event_id, &input.registry.events);
            let name = entry.label.as_deref().unwrap_or(&id);
            let label = match (selected, configured) {
                (true, true) => tr_message(
                    "show-event-picker-selected-configured",
                    &[("name", name.into())],
                ),
                (true, false) => tr_message("show-event-picker-selected", &[("name", name.into())]),
                (false, true) => {
                    tr_message("show-event-picker-configured", &[("name", name.into())])
                }
                (false, false) => name.to_owned(),
            };
            let detail = tr_message(
                "show-event-picker-detail",
                &[
                    ("date", event_date(entry.created_at).into()),
                    ("state", entry.state.localized_display().label.into()),
                    ("kind", entry.kind.label().into()),
                    ("id", id.as_str().into()),
                ],
            );
            EventPickerEntry {
                event_id: entry.event_id.clone(),
                a11y_label: tr_message(
                    "show-event-picker-entry-accessible",
                    &[
                        ("name", label.as_str().into()),
                        ("detail", detail.as_str().into()),
                        ("id", entry.event_id.as_str().into()),
                    ],
                ),
                label,
                detail,
            }
        })
        .collect();
    let label = if input.selected_event.is_none() && input.registry.selected_id.is_some() {
        tr_label("show-event-picker-choose").to_owned()
    } else if let Some(selected) = &input.selected_event {
        selected
            .label
            .as_deref()
            .filter(|label| !label.trim().is_empty())
            .map_or_else(
                || {
                    let date = chrono::DateTime::from_timestamp(selected.created_at, 0)
                        .map_or_else(String::new, |date| date.format("%m-%d %H:%M").to_string());
                    tr_message(
                        "show-event-picker-date-and-id",
                        &[
                            ("date", date.into()),
                            (
                                "id",
                                (picker_event_id(&selected.event_id, &input.registry.events))
                                    .into(),
                            ),
                        ],
                    )
                },
                compact_event_label,
            )
    } else {
        event.label.clone()
    };
    EventPickerDisplay {
        a11y_label: tr_message(
            "show-event-picker-accessible",
            &[("name", event.label.as_str().into())],
        ),
        label,
        entries,
        availability: event_action_availability(
            !input.feedback.working()
                && !input.registry.events.is_empty()
                && input.registry.status == EventRegistryStatus::Loaded,
        ),
    }
}

fn event_date(timestamp: i64) -> String {
    chrono::DateTime::from_timestamp(timestamp, 0).map_or_else(
        || timestamp.to_string(),
        |date| date.format("%Y-%m-%d %H:%M UTC").to_string(),
    )
}

fn event_diagnostics(input: &EventSectionInput) -> String {
    event_report::render(input)
}

impl ShowLogPaneDisplay {
    pub(crate) fn shows_event(&self) -> bool {
        self.open && self.event_source.is_some()
    }

    /// Source and text move together; old journal responses lose their request ownership.
    pub(crate) fn show_event(&mut self, input: &EventSectionInput) {
        self.source = crate::view_models::log_view::LogSource::Event {
            endpoint: input
                .selected_event
                .as_ref()
                .map_or_else(String::new, |event| event.endpoint.clone()),
            event: input
                .selected_event
                .as_ref()
                .map_or_else(String::new, |event| event.event_id.clone()),
        };
        self.open = true;
        self.close.availability = PublisherActionAvailability::Available;
        self.service_detail = None;
        self.header_status = None;
        self.role = None;
        self.request = None;
        self.event_source = Some(format!(
            "{}:{}:{}",
            input.context,
            input.registry.revision,
            input.registry.selected_id.as_deref().unwrap_or("none")
        ));
        self.unit_name = tr_message(
            "show-logs-event-title",
            &[(
                "event",
                (input
                    .selected_event
                    .as_ref()
                    .map_or(tr_label("show-event-none"), |event| event.event_id.as_str()))
                .into(),
            )],
        );
        self.text = event_diagnostics(input);
        self.feed_tag = input.selected_event.as_ref().and_then(feed_tag_for_event);
        self.copy_feed_tag = self.feed_tag.as_ref().map(|_| {
            event_control(
                "event-log-copy-feed-tag",
                tr_label("show-event-copy-tag"),
                true,
            )
        });
        self.line_count = self.text.lines().count();
        self.line_count_label = tr_message(
            "show-logs-event-count",
            &[("count", self.line_count.into())],
        );
    }
}

fn event_result_hint(input: &EventSectionInput) -> Option<String> {
    if matches!(input.feedback.selection, EventCommandState::Failed { .. }) {
        Some(tr_label("show-event-selection-failed").to_owned())
    } else if matches!(
        input.feedback.registration,
        EventCommandState::Failed { .. }
    ) {
        Some(tr_label("show-event-creation-failed").to_owned())
    } else if matches!(
        input.feedback.target_mutation,
        EventCommandState::Failed { .. }
    ) {
        Some(tr_label("show-event-configuration-failed").to_owned())
    } else if let EventTargetListInput::Loaded { targets } = &input.targets {
        targets
            .iter()
            .find(|target| {
                target.name == input.attach_target_name.trim()
                    && input
                        .selected_event
                        .as_ref()
                        .is_some_and(|event| target.event_id != event.event_id)
            })
            .map(|target| {
                tr_message(
                    "show-event-target-replace-hint",
                    &[(
                        "event",
                        (picker_event_id(&target.event_id, &input.registry.events)).into(),
                    )],
                )
            })
    } else {
        None
    }
}

fn dead_reserved_hint(input: &EventSectionInput) -> Option<String> {
    let event = input.selected_event.as_ref()?;
    (event.kind == EventKind::Reserved && event.state == EventState::Dead)
        .then(|| tr_label("show-event-dead-reserved-hint").to_owned())
}

/// The question of Attach when the target carries a different event (ADR 0110 Decision 7).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AttachConfirmationDisplay {
    /// The configured target.
    pub(crate) target_name: String,
    /// The event on the target.
    pub(crate) target_event_id: String,
    /// The selected event.
    pub(crate) selected_event_id: String,
}

/// Attach asks only when the configured target carries a different event.
///
/// No question follows when the target list is unread, the target carries
/// no event, or it carries the selected event.
pub(crate) fn attach_confirmation(input: &EventSectionInput) -> Option<AttachConfirmationDisplay> {
    let selected = input.selected_event.as_ref()?;
    let EventTargetListInput::Loaded { targets } = &input.targets else {
        return None;
    };
    let name = input.attach_target_name.trim();
    let target = targets.iter().find(|target| target.name == name)?;
    (!name.is_empty() && !target.event_id.trim().is_empty() && target.event_id != selected.event_id)
        .then(|| AttachConfirmationDisplay {
            target_name: target.name.clone(),
            target_event_id: target.event_id.clone(),
            selected_event_id: selected.event_id.clone(),
        })
}

/// The fields of the dialog "Add reserved event": Show name, Event ID,
/// Token file path and Label (ADR 0110 Decision 2). ADR 0120 Decision 2 makes
/// the event ID and the token file path required.
#[must_use]
pub(crate) fn reserved_event_fields() -> [FormFieldLabel; 4] {
    [
        FormFieldLabel::optional(tr_label("show-event-form-show-name")),
        FormFieldLabel::required(
            tr_label("show-event-form-id"),
            tr_label("show-event-form-id-required"),
        ),
        FormFieldLabel::required(
            tr_label("show-event-form-token-path"),
            tr_label("show-event-form-token-path-required"),
        ),
        FormFieldLabel::optional(tr_label("show-event-form-label")),
    ]
}

/// The fields of the dialog "Make show instance": Instance name and Target
/// name (ADR 0111). ADR 0120 Decision 2 makes both required.
#[must_use]
pub(crate) fn show_instance_fields() -> [FormFieldLabel; 2] {
    [
        FormFieldLabel::required(
            tr_label("show-instance-form-name"),
            tr_label("show-instance-form-name-required"),
        ),
        FormFieldLabel::required(
            tr_label("show-instance-form-target"),
            tr_label("show-instance-form-target-required"),
        ),
    ]
}

/// The required event selection error (ADR 0120 Decision 6 item 10).
pub(crate) fn show_instance_selection_error(
    touched: bool,
    selected: bool,
    empty_registry: bool,
) -> Option<&'static str> {
    (touched && !selected && !empty_registry)
        .then_some(tr_label("show-instance-form-event-required"))
}

/// The relay command that reserves an event (ADR 0110 Decision 3).
const RELAY_RESERVE_COMMAND: &str = "tools/relay-event reserve";

/// A show name is one file name part. It has letters, digits, `-`, `_` and `.`,
/// and does not start with a dot. Thus the suggested path stays in the
/// folder `reserved` and the command needs no quotes for the name.
pub(crate) fn show_name_is_valid(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// `TOKEN_FOLDER/reserved/SHOW_NAME.token` (ADR 0110 Decision 3).
///
/// Returns `None` when the show name is empty or not valid.
pub(crate) fn suggested_token_path(
    token_folder: &std::path::Path,
    show_name: &str,
) -> Option<std::path::PathBuf> {
    show_name_is_valid(show_name).then(|| {
        token_folder
            .join("reserved")
            .join(format!("{show_name}.token"))
    })
}

/// `tools/relay-event reserve SHOW_NAME TOKEN_PATH`, with the path quoted for a shell
/// when it has a character outside the safe set.
///
/// Returns `None` when the show name is empty or not valid.
pub(crate) fn relay_command(show_name: &str, token_path: &str) -> Option<String> {
    show_name_is_valid(show_name).then(|| {
        format!(
            "{RELAY_RESERVE_COMMAND} {show_name} {}",
            shell_word(token_path)
        )
    })
}

fn shell_word(text: &str) -> String {
    let safe = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | ':' | '='));
    if safe {
        text.to_owned()
    } else {
        format!("'{}'", text.replace('\'', "'\\''"))
    }
}

/// The result line of the dialog "Add reserved event" (ADR 0110 Decision 2).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) enum ReservedAddOutcome {
    #[default]
    Idle,
    Working,
    /// The row is stored. The relay check can have failed.
    Added {
        event_id: String,
        check_failure: Option<String>,
        selection_error: Option<String>,
    },
    /// A check failed, and no row is stored. The text names the check.
    Failed(String),
}

impl ReservedAddOutcome {
    /// The line for the operator and whether it reports a failure.
    pub(crate) fn message(&self) -> Option<(String, bool)> {
        match self {
            Self::Idle => None,
            Self::Working => Some((tr_label("show-event-form-add-working").to_owned(), false)),
            Self::Added {
                event_id,
                check_failure,
                selection_error,
            } => {
                let mut text = match check_failure {
                    None => tr_message(
                        "show-event-add-success",
                        &[("event", event_id.as_str().into())],
                    ),
                    Some(failure) => tr_message(
                        "show-event-add-unknown",
                        &[
                            ("event", event_id.as_str().into()),
                            ("cause", failure.as_str().into()),
                        ],
                    ),
                };
                if let Some(error) = selection_error {
                    text.push(' ');
                    text.push_str(&tr_message(
                        "show-event-add-selection-error",
                        &[("cause", error.as_str().into())],
                    ));
                }
                Some((text, check_failure.is_some() || selection_error.is_some()))
            }
            Self::Failed(text) => Some((
                tr_message("show-event-add-failed", &[("cause", text.as_str().into())]),
                true,
            )),
        }
    }
}

/// Shorten IDs only when the displayed suffix distinguishes every stored entry.
fn picker_event_id(id: &str, events: &[EventSelectionInput]) -> String {
    let chars: Vec<char> = id.chars().collect();
    if chars.len() <= 20 {
        return id.to_owned();
    }
    for count in 8..chars.len() {
        let suffix: String = chars[chars.len() - count..].iter().collect();
        if !events
            .iter()
            .any(|event| event.event_id != id && event.event_id.ends_with(&suffix))
        {
            return format!("…{suffix}");
        }
    }
    id.to_owned()
}

fn compact_event_label(label: &str) -> String {
    let mut chars = label.trim().chars();
    let prefix: String = chars.by_ref().take(32).collect();
    if chars.next().is_some() {
        format!("{prefix}…")
    } else {
        prefix
    }
}

#[cfg(test)]
mod log_refresh_tests {
    use super::*;

    #[test]
    fn adr_0063_journal_identity_uses_transport_instance_and_unit() {
        let mut pane = ShowLogPaneDisplay::closed();
        pane.begin_read(PublisherServiceRole::Producer, "producer.service".into());
        let mut host = crate::config::BroadcastHostConfig::default_local();
        pane.bind_service_source(&host);
        let first = pane.source.clone();
        host.name = "Renamed display title".into();
        pane.bind_service_source(&host);
        assert_eq!(pane.source, first);
        host.instance_name = "another-instance".into();
        pane.bind_service_source(&host);
        assert_ne!(pane.source, first);
        let second = pane.source.clone();
        host.transport = crate::broadcast::transport::Transport::ssh("other-host").unwrap();
        pane.bind_service_source(&host);
        assert_ne!(pane.source, second);
        let third = pane.source.clone();
        pane.begin_read(PublisherServiceRole::Publisher, "publisher.service".into());
        pane.bind_service_source(&host);
        assert_ne!(pane.source, third);
    }

    /// Situational ADR 0063: polling keeps the visible snapshot and rejects stale/closed reads.
    #[test]
    fn adr_0063_visible_journal_refresh_is_single_flight_and_does_not_reopen() {
        let mut pane = ShowLogPaneDisplay::closed();
        assert!(pane.refresh_request().is_none());
        let first = pane.begin_read(PublisherServiceRole::Producer, "producer.service".into());
        assert!(pane.refresh_request().is_none());
        assert!(pane.apply_result(first, Ok("old\n".into())));
        let (role, refresh) = pane.refresh_request().unwrap();
        assert_eq!(role, PublisherServiceRole::Producer);
        assert_eq!(pane.text, "old\n");
        assert!(pane.refresh_request().is_none());
        pane.close();
        assert!(!pane.apply_result(refresh, Ok("late\n".into())));
        assert!(pane.refresh_request().is_none());
        let second = pane.begin_read(PublisherServiceRole::Publisher, "publisher.service".into());
        assert!(!pane.apply_result(first, Ok("wrong source\n".into())));
        assert!(pane.apply_result(second, Ok("current\n".into())));
        assert_eq!(pane.text, "current\n");
    }
}
