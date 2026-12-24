//! The one download queue of the Library and the Index (ADR 0084
//! Decision 10, packet 022).
//!
//! This is a pure scheduler. It holds no GPUI type and does no I/O.
//! `LibraryApp` owns one [`DownloadQueue`], starts each job that
//! [`DownloadQueue::start_next`] gives, and reports each completion
//! through [`DownloadQueue::finish`]. The rules:
//!
//! - At most [`MAX_IN_FLIGHT`] jobs run at the same time.
//! - Two jobs of one [`FeedKey`] never run at the same time.
//! - The jobs start in their order. A job of a busy release waits, and the
//!   jobs after it can start.
//! - A failure records the item name and its error text. The queue
//!   continues.
//! - [`DownloadQueue::stop_queued`] removes each waiting job and leaves
//!   each running job to finish (ADR 0084 Decision 10, packet 027).
//! - The RSS request of a job waits for its host (ADR 0084 Decision 10 as
//!   amended 2026-10-24, task 039). One RSS request runs at a time to each
//!   host, [`HOST_MIN_INTERVAL`] apart. After HTTP 429 the queue waits for
//!   the `Retry-After` value, or [`HOST_WAIT_WITHOUT_RETRY_AFTER`]. A job
//!   has [`MAX_TRIES`] tries. A longer `Retry-After` stops the host for the
//!   batch. A waiting job keeps its slot. The host state is pure: the
//!   caller passes the time and asks the queue for each answer.

#![warn(clippy::pedantic)]

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use chrono::{DateTime, Local};

use crate::api;
use crate::localization::message;
use crate::metadata::TrackContext;
use crate::view_models::download_progress::{
    DownloadActivity, DownloadBatch, DownloadBatchWait, DownloadFailure, FeedKey,
};

/// The maximum number of downloads that run at the same time.
pub(crate) const MAX_IN_FLIGHT: usize = 3;

/// ADR 0084 Decision 10 as amended 2026-10-24 (Q2): the minimum interval
/// between two RSS requests to one host.
pub(crate) const HOST_MIN_INTERVAL: Duration = Duration::from_secs(2);

/// ADR 0084 Decision 10 as amended 2026-10-24 (Q2): the wait after HTTP 429
/// with no `Retry-After` value, and the longest `Retry-After` value that
/// the queue obeys. A longer value stops the host for the batch.
pub(crate) const HOST_WAIT_WITHOUT_RETRY_AFTER: Duration = Duration::from_mins(1);

/// See [`HOST_WAIT_WITHOUT_RETRY_AFTER`].
pub(crate) const HOST_MAX_RETRY_AFTER: Duration = Duration::from_mins(1);

/// ADR 0084 Decision 10 as amended 2026-10-24 (Q2): the tries of one job,
/// the first request and two more.
pub(crate) const MAX_TRIES: u32 = 3;

/// How often a job asks again while another RSS request to its host runs.
/// The job waits in its slot (ADR 0084 Decision 10 as amended 2026-10-24).
pub(crate) const HOST_BUSY_RECHECK: Duration = Duration::from_secs(1);

/// One download job.
#[derive(Clone, Debug)]
pub(crate) enum DownloadJob {
    /// A Library release, by its Library feed id.
    LibraryFeed { feed_id: i64 },
    /// A Library track, by its Library track id.
    LibraryTrack { track_id: i64 },
    /// An Index track. `context` holds the track and its feed, built from
    /// the Index views when the job was queued. With `context: None`, the
    /// job reads the feed of `feed_guid` from `MusicIndex` in its own slot
    /// first, then finds the track by its GUID (ADR 0084 packet 010).
    IndexTrack {
        feed_guid: Option<String>,
        track_guid: String,
        context: Option<Box<TrackContext>>,
    },
    /// An Index release. With `feed: None`, the job reads the feed from
    /// `MusicIndex` in its own slot first.
    IndexRelease {
        feed_guid: Option<String>,
        feed_url: Option<String>,
        feed: Option<Box<api::Feed>>,
    },
}

impl DownloadJob {
    const fn is_release(&self) -> bool {
        matches!(self, Self::LibraryFeed { .. } | Self::IndexRelease { .. })
    }

    const fn library_track_id(&self) -> Option<i64> {
        match self {
            Self::LibraryTrack { track_id } => Some(*track_id),
            Self::LibraryFeed { .. } | Self::IndexTrack { .. } | Self::IndexRelease { .. } => None,
        }
    }
}

impl IndexTrackIdentity {
    /// The identity of a track: the track GUID first, then the enclosure
    /// URL, then a new unique number.
    fn new(track_guid: &str, enclosure_url: Option<&str>) -> Self {
        static NEXT_UNIQUE: AtomicU64 = AtomicU64::new(0);
        let present = |value: &str| {
            let value = value.trim();
            (!value.is_empty()).then(|| value.to_owned())
        };
        present(track_guid)
            .map(Self::Guid)
            .or_else(|| enclosure_url.and_then(present).map(Self::EnclosureUrl))
            .unwrap_or_else(|| Self::Unique(NEXT_UNIQUE.fetch_add(1, Ordering::Relaxed)))
    }
}

pub(crate) use crate::view_models::download_progress::{IndexTrackIdentity, JobIdentity};

/// A job with its identity, its release key and its item name.
#[derive(Clone, Debug)]
pub(crate) struct QueuedJob {
    pub(crate) identity: JobIdentity,
    pub(crate) feed_key: FeedKey,
    pub(crate) label: String,
    pub(crate) job: DownloadJob,
    /// The number of the current try, from 1 (task 039).
    pub(crate) tries: u32,
}

/// A job that the queue refused, with the report for the operator.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct DownloadRefusal {
    pub(crate) label: String,
    pub(crate) reason: String,
}

impl QueuedJob {
    /// A Library release job.
    pub(crate) fn library_feed(feed_id: i64, feed_key: FeedKey, label: String) -> Self {
        Self {
            identity: JobIdentity::Release(feed_key.clone()),
            feed_key,
            label,
            job: DownloadJob::LibraryFeed { feed_id },
            tries: 1,
        }
    }

    /// A Library track job.
    pub(crate) fn library_track(track_id: i64, feed_key: FeedKey, label: String) -> Self {
        Self {
            identity: JobIdentity::LibraryTrack(track_id),
            feed_key,
            label,
            job: DownloadJob::LibraryTrack { track_id },
            tries: 1,
        }
    }

    /// An Index track job.
    ///
    /// # Errors
    ///
    /// Refuses a track whose feed has no GUID and no URL, because such a
    /// track has no queue key.
    pub(crate) fn index_track(
        feed_guid: Option<String>,
        feed_url: Option<&str>,
        track_guid: String,
        context: TrackContext,
        label: String,
    ) -> Result<Self, DownloadRefusal> {
        let Some(feed_key) = FeedKey::new(feed_guid.as_deref(), feed_url, None) else {
            return Err(DownloadRefusal {
                reason: message(
                    "playlist-download-track-no-feed-key",
                    &[("title", label.as_str().into())],
                ),
                label,
            });
        };
        Ok(Self {
            identity: JobIdentity::IndexTrack {
                feed_key: feed_key.clone(),
                track: IndexTrackIdentity::new(&track_guid, context.track.enclosure_url.as_deref()),
            },
            feed_key,
            label,
            job: DownloadJob::IndexTrack {
                feed_guid,
                track_guid,
                context: Some(Box::new(context)),
            },
            tries: 1,
        })
    }

    /// An Index track job that reads its feed from `MusicIndex` when it
    /// starts (ADR 0084 packet 010 decision D10). The search finds the
    /// track with no feed, so the job has no context. Its identity follows
    /// the rules of [`Self::index_track`]: the feed GUID gives the key,
    /// and the track GUID gives the track.
    ///
    /// # Errors
    ///
    /// Refuses an empty feed GUID or an empty track GUID, because the job
    /// then cannot find its feed or its track.
    pub(crate) fn index_track_by_guid(
        feed_guid: &str,
        track_guid: &str,
        label: String,
    ) -> Result<Self, DownloadRefusal> {
        let feed_guid = feed_guid.trim().to_owned();
        let track_guid = track_guid.trim().to_owned();
        let feed_key = FeedKey::new(Some(&feed_guid), None, None);
        let track_present = !track_guid.is_empty();
        let (Some(feed_key), true) = (feed_key, track_present) else {
            return Err(DownloadRefusal {
                reason: message(
                    "playlist-download-track-no-guids",
                    &[("title", label.as_str().into())],
                ),
                label,
            });
        };
        Ok(Self {
            identity: JobIdentity::IndexTrack {
                feed_key: feed_key.clone(),
                track: IndexTrackIdentity::new(&track_guid, None),
            },
            feed_key,
            label,
            job: DownloadJob::IndexTrack {
                feed_guid: Some(feed_guid),
                track_guid,
                context: None,
            },
            tries: 1,
        })
    }

    /// An Index release job. With `feed: None`, the job reads the feed
    /// from `MusicIndex` when it starts.
    ///
    /// # Errors
    ///
    /// Refuses a release with no feed GUID and no feed URL, because such
    /// a release has no queue key.
    pub(crate) fn index_release(
        feed_guid: Option<String>,
        feed_url: Option<String>,
        feed: Option<api::Feed>,
        label: String,
    ) -> Result<Self, DownloadRefusal> {
        let Some(feed_key) = FeedKey::new(feed_guid.as_deref(), feed_url.as_deref(), None) else {
            return Err(DownloadRefusal {
                reason: message(
                    "playlist-download-release-no-feed-key",
                    &[("title", label.as_str().into())],
                ),
                label,
            });
        };
        if feed.is_none() && feed_guid.is_none() {
            return Err(DownloadRefusal {
                reason: message(
                    "playlist-download-release-no-guid",
                    &[("title", label.as_str().into())],
                ),
                label,
            });
        }
        Ok(Self {
            identity: JobIdentity::Release(feed_key.clone()),
            feed_key,
            label,
            job: DownloadJob::IndexRelease {
                feed_guid,
                feed_url,
                feed: feed.map(Box::new),
            },
            tries: 1,
        })
    }
}

/// The result of one job, for [`DownloadQueue::finish`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum DownloadOutcome {
    Succeeded,
    Stopped,
    Failed { error: String },
}

/// What [`DownloadQueue::enqueue`] did with a job.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum EnqueueResult {
    Queued,
    /// The same job, or a release job of its key, is queued or in flight.
    Dropped,
}

/// The wait of a job for its RSS host (ADR 0084 Decision 10 as amended
/// 2026-10-24, task 039). The progress item reads it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct HostWait {
    /// The lowercase host of the RSS URL.
    pub(crate) host: String,
    /// The time of the next ask. `None` while another RSS request to the
    /// host runs.
    pub(crate) until: Option<DateTime<Local>>,
    /// The time of the HTTP 429 that starts this wait, if any.
    pub(crate) throttled_at: Option<DateTime<Local>>,
    /// The number of the current try.
    pub(crate) try_number: u32,
}

/// The answer of the queue to a job that asks to send its RSS request.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum HostTurn {
    /// The job sends its RSS request now. The queue marks the host busy.
    Go,
    /// Another RSS request to the host runs. The job keeps its slot and
    /// asks again after [`HOST_BUSY_RECHECK`].
    Busy,
    /// The job keeps its slot and asks again at this time.
    WaitUntil(DateTime<Local>),
    /// The queue sends no RSS request to the host in this batch. The text
    /// names the host and the reason.
    Stopped(String),
}

/// The state of one RSS host in the open batch (task 039). Each host gets
/// one map entry, and the batch clears the map when it opens.
#[derive(Clone, Debug, Default)]
struct HostState {
    /// One RSS request to this host runs now.
    busy: bool,
    /// The earliest time of the next RSS request to this host.
    not_before: Option<DateTime<Local>>,
    /// The time of the last HTTP 429 from this host in this batch.
    throttled_at: Option<DateTime<Local>>,
    /// The reason when the queue sends no more RSS requests to this host.
    stopped: Option<String>,
}

/// A job that runs. The runner holds the job data.
#[derive(Clone, Debug)]
struct InFlight {
    control: crate::track_compare::DownloadControl,
    identity: JobIdentity,
    feed_key: FeedKey,
    label: String,
    release: bool,
    library_track_id: Option<i64>,
    /// The try of this job, from 1.
    tries: u32,
    /// The RSS host that this job holds busy, once it sent a request.
    host: Option<String>,
    /// The wait of this job for its host, while it waits.
    wait: Option<HostWait>,
}

/// The counts of the open batch.
#[derive(Clone, Debug, Default)]
struct BatchState {
    total: usize,
    done: usize,
    failures: Vec<DownloadFailure>,
    /// Each job that the operator stopped while it waited (ADR 0084
    /// Decision 10, packet 027).
    stopped: usize,
    finished_at: Option<DateTime<Local>>,
}

impl BatchState {
    const fn is_finished(&self) -> bool {
        self.finished_at.is_some()
    }
}

/// The download queue (ADR 0084 Decision 10).
#[derive(Debug, Default)]
pub(crate) struct DownloadQueue {
    queued: VecDeque<QueuedJob>,
    /// The jobs that run, oldest first.
    in_flight: Vec<InFlight>,
    batch: Option<BatchState>,
    /// The RSS host state of the open batch (task 039), by lowercase host.
    hosts: BTreeMap<String, HostState>,
    /// The feed key of each release whose latest job failed (ADR 0124
    /// Decision 6). A later successful job of the key removes it. The set
    /// is session state and is not saved.
    failed_keys: BTreeSet<FeedKey>,
    failed_tracks: BTreeMap<JobIdentity, FeedKey>,
    /// Each failure that no reader took yet, oldest first. The status bar
    /// event list takes them (ADR 0101 Decision 7).
    new_failures: Vec<DownloadFailure>,
}

impl DownloadQueue {
    /// Takes each failure that was recorded since the last call.
    pub(crate) fn take_new_failures(&mut self) -> Vec<DownloadFailure> {
        std::mem::take(&mut self.new_failures)
    }

    /// Adds `job` at the end of the queue. The first job with no running
    /// batch opens a batch. A job queued during a running batch joins it.
    pub(crate) fn enqueue(&mut self, job: QueuedJob) -> EnqueueResult {
        if self.holds_identity(&job.identity)
            || (!job.job.is_release() && self.release_holds_key(&job.feed_key))
        {
            return EnqueueResult::Dropped;
        }
        self.open_batch_slot().total += 1;
        self.queued.push_back(job);
        EnqueueResult::Queued
    }

    /// Records a refused job as a failure of the batch, so the progress
    /// item names it.
    pub(crate) fn refuse(&mut self, refusal: DownloadRefusal, now: DateTime<Local>) {
        let failure = DownloadFailure {
            label: refusal.label,
            error: refusal.reason,
        };
        let batch = self.open_batch_slot();
        batch.total += 1;
        batch.failures.push(failure.clone());
        self.new_failures.push(failure);
        self.close_batch_when_idle(now);
    }

    /// The first queued job whose key is not in flight. `None` when
    /// [`MAX_IN_FLIGHT`] jobs run. [`Self::start_next`] starts this job.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn next_startable(&self) -> Option<&QueuedJob> {
        self.next_startable_index().map(|index| &self.queued[index])
    }

    /// Moves the next startable job in flight and gives it to the runner.
    pub(crate) fn start_next(&mut self) -> Option<QueuedJob> {
        let index = self.next_startable_index()?;
        let job = self.queued.remove(index)?;
        self.in_flight.push(InFlight {
            control: crate::track_compare::DownloadControl::default(),
            identity: job.identity.clone(),
            feed_key: job.feed_key.clone(),
            label: job.label.clone(),
            release: job.job.is_release(),
            library_track_id: job.job.library_track_id(),
            tries: job.tries,
            host: None,
            wait: None,
        });
        Some(job)
    }

    /// Records the result of the job `identity`. When no job is queued or
    /// in flight after it, the batch is finished at `now`.
    pub(crate) fn finish(
        &mut self,
        identity: &JobIdentity,
        outcome: DownloadOutcome,
        now: DateTime<Local>,
    ) {
        let Some(position) = self
            .in_flight
            .iter()
            .position(|job| &job.identity == identity)
        else {
            return;
        };
        let job = self.in_flight.remove(position);
        self.end_host_request(job.host.as_deref(), now + host_interval());
        match &outcome {
            DownloadOutcome::Stopped => {}
            DownloadOutcome::Succeeded => {
                self.failed_keys.remove(&job.feed_key);
            }
            DownloadOutcome::Failed { .. } => {
                self.failed_keys.insert(job.feed_key.clone());
            }
        }
        match outcome {
            DownloadOutcome::Succeeded => {
                self.failed_tracks.remove(identity);
            }
            DownloadOutcome::Failed { .. } if !job.release => {
                self.failed_tracks
                    .insert(identity.clone(), job.feed_key.clone());
            }
            DownloadOutcome::Failed { .. } | DownloadOutcome::Stopped => {}
        }
        if let Some(batch) = self.batch.as_mut() {
            match outcome {
                DownloadOutcome::Succeeded => batch.done += 1,
                DownloadOutcome::Stopped => batch.stopped += 1,
                DownloadOutcome::Failed { error } => {
                    let failure = DownloadFailure {
                        label: job.label,
                        error,
                    };
                    batch.failures.push(failure.clone());
                    self.new_failures.push(failure);
                }
            }
        }
        self.close_batch_when_idle(now);
    }

    /// Clears the Index failure after a Library track succeeds (ADR 0124 Decision 6).
    pub(crate) fn clear_index_track_failure(&mut self, key: FeedKey, guid: String) {
        self.failed_tracks.remove(&JobIdentity::IndexTrack {
            feed_key: key,
            track: IndexTrackIdentity::Guid(guid),
        });
    }

    /// Changes the item name of the job `identity`, for example after an
    /// Index release job reads its title from `MusicIndex`.
    pub(crate) fn rename(&mut self, identity: &JobIdentity, label: &str) {
        if let Some(job) = self
            .in_flight
            .iter_mut()
            .find(|job| &job.identity == identity)
        {
            label.clone_into(&mut job.label);
        }
    }

    /// `true` while a job of `key` is queued or in flight.
    #[must_use]
    pub(crate) fn is_active(&self, key: &FeedKey) -> bool {
        self.in_flight.iter().any(|job| &job.feed_key == key)
            || self.queued.iter().any(|job| &job.feed_key == key)
    }

    /// The report that refuses a removal of the release `release_name`
    /// while a job of its `key` is queued or in flight.
    #[must_use]
    pub(crate) fn removal_refusal(&self, key: &FeedKey, release_name: &str) -> Option<String> {
        self.is_active(key).then(|| {
            message(
                "playlist-download-removal-blocked",
                &[("title", release_name.into())],
            )
        })
    }

    /// The busy state of each page: the tracks and the keys of each queued
    /// or running job.
    #[must_use]
    pub(crate) fn activity(&self) -> DownloadActivity {
        let mut activity = DownloadActivity {
            failed_keys: self.failed_keys.clone(),
            ..DownloadActivity::default()
        };
        for identity in self.failed_tracks.keys() {
            match identity {
                JobIdentity::LibraryTrack(id) => {
                    activity.failed_tracks.insert(*id);
                }
                JobIdentity::IndexTrack {
                    feed_key,
                    track: IndexTrackIdentity::Guid(guid),
                } => {
                    activity
                        .failed_index_tracks
                        .insert((feed_key.clone(), guid.clone()));
                }
                _ => {}
            }
        }
        let queued = self.queued.iter().map(|job| {
            (
                &job.identity,
                &job.feed_key,
                job.job.is_release(),
                job.job.library_track_id(),
                false,
            )
        });
        let in_flight = self
            .in_flight
            .iter()
            .filter(|job| !job.control.is_stopped())
            .map(|job| {
                (
                    &job.identity,
                    &job.feed_key,
                    job.release,
                    job.library_track_id,
                    true,
                )
            });
        for job in self
            .in_flight
            .iter()
            .filter(|job| !job.control.is_stopped())
        {
            if job.release {
                if let Some((id, guid, bytes)) = job.control.current_track_bytes() {
                    activity.bytes.insert(JobIdentity::LibraryTrack(id), bytes);
                    if let Some(guid) = guid {
                        activity.bytes.insert(
                            JobIdentity::IndexTrack {
                                feed_key: job.feed_key.clone(),
                                track: IndexTrackIdentity::Guid(guid),
                            },
                            bytes,
                        );
                    }
                }
            } else if let Some(bytes) = job.control.bytes() {
                activity.bytes.insert(job.identity.clone(), bytes);
            }
            if let (Some(track_id), Some(wait)) = (job.library_track_id, job.wait.as_ref()) {
                activity.waiting_tracks.insert(track_id, wait.until);
            }
        }
        for (identity, key, release, track_id, running) in queued.chain(in_flight) {
            activity.keys.insert(key.clone());
            if running {
                activity.in_flight_keys.insert(key.clone());
            }
            if release {
                activity.release_keys.insert(key.clone());
                if running {
                    activity.in_flight_release_keys.insert(key.clone());
                }
            }
            if let Some(track_id) = track_id {
                activity.tracks.insert(track_id);
                if running {
                    activity.in_flight_tracks.insert(track_id);
                }
            }
            // ADR 0083 task 006, decision D8: an Index track row reads the
            // phase of its own job by the track GUID.
            if let JobIdentity::IndexTrack {
                feed_key,
                track: IndexTrackIdentity::Guid(guid),
            } = identity
            {
                let entry = (feed_key.clone(), guid.clone());
                activity.index_tracks.insert(entry.clone());
                if running {
                    activity.in_flight_index_tracks.insert(entry);
                }
            }
        }
        activity
    }

    /// A snapshot of the batch for the progress item. `None` when no batch
    /// is open.
    #[must_use]
    pub(crate) fn batch(&self) -> Option<DownloadBatch> {
        let batch = self.batch.as_ref()?;
        Some(DownloadBatch {
            total: batch.total,
            done: batch.done,
            failures: batch.failures.clone(),
            stopped: batch.stopped,
            queued: self.queued.len(),
            current_label: self.in_flight.first().map(|job| job.label.clone()),
            finished_at: batch.finished_at,
            waiting: self.timed_host_wait(),
        })
    }

    /// Closes a finished batch. A running batch stays. Returns `true` when
    /// the batch closed.
    pub(crate) fn dismiss(&mut self) -> bool {
        if self.batch.as_ref().is_some_and(BatchState::is_finished) {
            self.batch = None;
            return true;
        }
        false
    }

    /// Removes each queued job and adds their count to the `stopped` count
    /// of the batch. A job in flight does not change (ADR 0084 Decision
    /// 10, packet 027: the operator decision of 2026-10-20). When no job
    /// stays in flight, the batch is finished at `now`. Returns the count
    /// of the jobs this call removes.
    pub(crate) fn stop_queued(&mut self, now: DateTime<Local>) -> usize {
        // ADR 0084 Decision 10 as amended 2026-10-24, task 039 (D5): a job
        // that waits for its host is a waiting job too.
        let waiting_running = self
            .in_flight
            .iter()
            .filter(|job| job.wait.is_some())
            .count();
        let stopped = self.queued.len() + waiting_running;
        if stopped == 0 {
            return 0;
        }
        self.queued.clear();
        self.in_flight.retain(|job| job.wait.is_none());
        if let Some(batch) = self.batch.as_mut() {
            batch.stopped += stopped;
        }
        self.close_batch_when_idle(now);
        stopped
    }

    /// The stop and progress sink of a running job (ADR 0124 Decision 6).
    pub(crate) fn control(
        &self,
        identity: &JobIdentity,
    ) -> Option<crate::track_compare::DownloadControl> {
        self.in_flight
            .iter()
            .find(|job| &job.identity == identity)
            .map(|job| job.control.clone())
    }

    /// Stops waiting and running jobs of one item (ADR 0124 Decision 6).
    pub(crate) fn stop_item(&mut self, identity: &JobIdentity, now: DateTime<Local>) -> usize {
        let matches = |candidate: &JobIdentity, key: &FeedKey| match identity {
            JobIdentity::Release(release) => key == release,
            _ => candidate == identity,
        };
        let before = self.queued.len() + self.in_flight.len();
        self.queued
            .retain(|job| !matches(&job.identity, &job.feed_key));
        self.in_flight.retain(|job| {
            let remove =
                job.wait.is_some() && matches(&job.identity, &job.feed_key) && job.control.stop();
            !remove
        });
        let removed = before - self.queued.len() - self.in_flight.len();
        let mut stopping = 0;
        for job in &self.in_flight {
            if matches(&job.identity, &job.feed_key) && job.control.stop() {
                stopping += 1;
            }
        }
        if let Some(batch) = self.batch.as_mut() {
            batch.stopped += removed;
        }
        self.close_batch_when_idle(now);
        removed + stopping
    }

    /// Queues a new try of the item (ADR 0124 Decision 6).
    pub(crate) fn retry(&mut self, mut job: QueuedJob) -> EnqueueResult {
        job.tries = 1;
        self.enqueue(job)
    }

    /// Asks the queue for the RSS host of the job `identity` before the
    /// job sends its RSS request (ADR 0084 Decision 10 as amended
    /// 2026-10-24, task 039). `host: None` means that the job has no RSS
    /// request to wait for, so the answer is [`HostTurn::Go`].
    pub(crate) fn host_turn(
        &mut self,
        identity: &JobIdentity,
        host: Option<&str>,
        now: DateTime<Local>,
    ) -> HostTurn {
        let Some(host) = host else {
            return HostTurn::Go;
        };
        let state = self.hosts.entry(host.to_owned()).or_default();
        let turn = if let Some(reason) = &state.stopped {
            HostTurn::Stopped(reason.clone())
        } else if state.busy {
            HostTurn::Busy
        } else {
            match state.not_before {
                Some(not_before) if now < not_before => HostTurn::WaitUntil(not_before),
                _ => HostTurn::Go,
            }
        };
        let throttled_at = state.throttled_at;
        let Some(job) = self
            .in_flight
            .iter_mut()
            .find(|job| &job.identity == identity)
        else {
            return turn;
        };
        match &turn {
            HostTurn::Go => {
                state.busy = true;
                job.host = Some(host.to_owned());
                job.wait = None;
            }
            HostTurn::Busy => {
                job.wait = Some(HostWait {
                    host: host.to_owned(),
                    until: None,
                    throttled_at,
                    try_number: job.tries,
                });
            }
            HostTurn::WaitUntil(until) => {
                job.wait = Some(HostWait {
                    host: host.to_owned(),
                    until: Some(*until),
                    throttled_at,
                    try_number: job.tries,
                });
            }
            HostTurn::Stopped(_) => job.wait = None,
        }
        turn
    }

    /// `true` while the job `identity` waits for its host until `until`.
    /// A timer checks this before it asks again, so a job that "Stop
    /// queued" removed does not run.
    #[must_use]
    pub(crate) fn is_waiting_for(
        &self,
        identity: &JobIdentity,
        until: Option<DateTime<Local>>,
    ) -> bool {
        self.in_flight.iter().any(|job| {
            &job.identity == identity && job.wait.as_ref().is_some_and(|wait| wait.until == until)
        })
    }

    /// Records the HTTP 429 of the job `identity` from `host` at `now`
    /// (ADR 0084 Decision 10 as amended 2026-10-24, task 039). The job
    /// goes back to the front of the queue for its next try, or it fails
    /// when it has no try left or when the host asked for a longer wait
    /// than [`HOST_MAX_RETRY_AFTER`]. The queue sends no more RSS requests
    /// to a host that asked for a longer wait, in this batch.
    pub(crate) fn host_throttled(
        &mut self,
        identity: &JobIdentity,
        job: DownloadJob,
        host: &str,
        retry_after: Option<Duration>,
        now: DateTime<Local>,
    ) {
        let Some(position) = self
            .in_flight
            .iter()
            .position(|running| &running.identity == identity)
        else {
            return;
        };
        let running = self.in_flight.remove(position);
        let too_long = retry_after.is_some_and(|wait| wait > HOST_MAX_RETRY_AFTER);
        let stop_reason = too_long.then(|| {
            let seconds = retry_after.map_or(0, |wait| wait.as_secs());
            message(
                "playlist-download-host-wait-limit",
                &[
                    ("host", host.into()),
                    (
                        "seconds",
                        usize::try_from(seconds)
                            .map_or_else(|_| seconds.to_string().into(), Into::into),
                    ),
                ],
            )
        });
        let state = self.hosts.entry(host.to_owned()).or_default();
        state.busy = false;
        state.throttled_at = Some(now);
        if let Some(reason) = &stop_reason {
            state.stopped = Some(reason.clone());
        } else {
            let wait = retry_after.unwrap_or(HOST_WAIT_WITHOUT_RETRY_AFTER);
            state.not_before = Some(now + host_duration(wait));
        }
        if stop_reason.is_some() || running.tries >= MAX_TRIES {
            self.failed_keys.insert(running.feed_key.clone());
            if !running.release {
                self.failed_tracks
                    .insert(running.identity.clone(), running.feed_key.clone());
            }
        }
        if let Some(reason) = stop_reason {
            self.fail_running(running.label, reason, now);
        } else if running.tries >= MAX_TRIES {
            let error = message(
                "playlist-download-tries-exhausted",
                &[
                    ("host", host.into()),
                    (
                        "tries",
                        usize::try_from(MAX_TRIES)
                            .expect("the maximum tries fit in usize")
                            .into(),
                    ),
                ],
            );
            self.fail_running(running.label, error, now);
        } else {
            self.queued.push_front(QueuedJob {
                identity: running.identity,
                feed_key: running.feed_key,
                label: running.label,
                job,
                tries: running.tries + 1,
            });
        }
    }

    /// The first timed host wait of a running job, for the progress item.
    fn timed_host_wait(&self) -> Option<DownloadBatchWait> {
        self.in_flight.iter().find_map(|job| {
            let wait = job.wait.as_ref()?;
            Some(DownloadBatchWait {
                host: wait.host.clone(),
                until: wait.until?,
                throttled_at: wait.throttled_at,
                try_number: wait.try_number,
                max_tries: MAX_TRIES,
            })
        })
    }

    /// Ends the RSS request of a host: the host is free from `not_before`.
    fn end_host_request(&mut self, host: Option<&str>, not_before: DateTime<Local>) {
        let Some(host) = host else {
            return;
        };
        if let Some(state) = self.hosts.get_mut(host) {
            state.busy = false;
            state.not_before = Some(not_before);
        }
    }

    /// Records a failed job of the batch, without a completion of the job.
    fn fail_running(&mut self, label: String, error: String, now: DateTime<Local>) {
        let failure = DownloadFailure { label, error };
        self.open_batch_slot().failures.push(failure.clone());
        self.new_failures.push(failure);
        self.close_batch_when_idle(now);
    }

    fn next_startable_index(&self) -> Option<usize> {
        if self.in_flight.len() >= MAX_IN_FLIGHT {
            return None;
        }
        self.queued.iter().position(|job| {
            !self
                .in_flight
                .iter()
                .any(|running| running.feed_key == job.feed_key)
        })
    }

    fn holds_identity(&self, identity: &JobIdentity) -> bool {
        self.in_flight.iter().any(|job| &job.identity == identity)
            || self.queued.iter().any(|job| &job.identity == identity)
    }

    fn release_holds_key(&self, key: &FeedKey) -> bool {
        self.in_flight
            .iter()
            .any(|job| job.release && &job.feed_key == key)
            || self
                .queued
                .iter()
                .any(|job| job.job.is_release() && &job.feed_key == key)
    }

    /// The running batch, or a new batch when none runs.
    fn open_batch_slot(&mut self) -> &mut BatchState {
        if self.batch.as_ref().is_none_or(BatchState::is_finished) {
            self.batch = Some(BatchState::default());
            self.hosts.clear();
        }
        self.batch.get_or_insert_with(BatchState::default)
    }

    fn close_batch_when_idle(&mut self, now: DateTime<Local>) {
        if !self.queued.is_empty() || !self.in_flight.is_empty() {
            return;
        }
        if let Some(batch) = self.batch.as_mut() {
            batch.finished_at.get_or_insert(now);
        }
    }
}

/// The minimum interval between two RSS requests to one host, as a
/// `chrono` duration.
fn host_interval() -> chrono::Duration {
    host_duration(HOST_MIN_INTERVAL)
}

/// Converts a host wait to a `chrono` duration. A value that does not fit
/// gives a zero wait.
fn host_duration(wait: Duration) -> chrono::Duration {
    chrono::Duration::from_std(wait).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;
    use crate::view_models::download_progress::DownloadPhase;

    fn recorded_time() -> DateTime<Local> {
        Local
            .with_ymd_and_hms(2026, 10, 20, 14, 2, 0)
            .single()
            .expect("the recorded time is not ambiguous")
    }

    fn guid_key(guid: &str) -> FeedKey {
        FeedKey::Guid(guid.to_owned())
    }

    fn feed_job(feed_id: i64, guid: &str) -> QueuedJob {
        QueuedJob::library_feed(feed_id, guid_key(guid), format!("Release {feed_id}"))
    }

    fn track_job(track_id: i64, guid: &str) -> QueuedJob {
        QueuedJob::library_track(track_id, guid_key(guid), format!("Track {track_id}"))
    }

    fn start_all(queue: &mut DownloadQueue) -> Vec<JobIdentity> {
        std::iter::from_fn(|| queue.start_next())
            .map(|job| job.identity)
            .collect()
    }

    #[test]
    fn adr_0162_download_refusals_report_the_complete_reason() {
        let context = TrackContext::new(api::Track::default(), None);
        let failures = [
            QueuedJob::index_track(None, None, "t1".into(), context, "Song".into()),
            QueuedJob::index_track_by_guid("feed", "", "Song".into()),
            QueuedJob::index_release(None, None, None, "Album".into()),
            QueuedJob::index_release(
                None,
                Some("https://rss.test/feed".into()),
                None,
                "Album".into(),
            ),
        ];
        for (result, expected) in failures.into_iter().zip([
            "The app did not download Song: its feed has no feed GUID and no feed URL.",
            "The app did not download Song: the app needs a feed GUID and a track GUID to read the track from Music Index.",
            "The app did not download Album: the release has no feed GUID and no feed URL.",
            "The app did not download Album: the app needs a feed GUID to read the release from Music Index.",
        ]) {
            assert_eq!(result.unwrap_err().reason, expected);
        }
        let mut queue = DownloadQueue::default();
        let job = feed_job(1, "guid");
        let key = job.feed_key.clone();
        queue.enqueue(job);
        assert_eq!(
            queue.removal_refusal(&key, "Album").as_deref(),
            Some("The app did not remove Album: a download of this release is queued or running. Remove it after the download ends.")
        );
    }

    #[test]
    fn adr_0162_download_throttle_reports_include_the_wait_and_retry_counts() {
        let mut queue = DownloadQueue::default();
        queue.enqueue(feed_job(1, "guid"));
        let job = queue.start_next().unwrap();
        queue.host_throttled(
            &job.identity,
            job.job,
            "rss.test",
            Some(Duration::from_secs(1_000)),
            recorded_time(),
        );
        assert_eq!(
            queue.batch().unwrap().failures[0].error,
            "rss.test sent HTTP 429 (Too Many Requests) and asked for a wait of 1,000 seconds. The app stopped the downloads from rss.test for this batch."
        );
        for (count, expected) in [
            (1_usize, "rss.test sent HTTP 429 (Too Many Requests) 1 time. The app stopped the download of this release."),
            (2, "rss.test sent HTTP 429 (Too Many Requests) 2 times. The app stopped the download of this release."),
        ] {
            assert_eq!(
                message("playlist-download-tries-exhausted", &[("host", "rss.test".into()), ("tries", count.into())]),
                expected
            );
        }
        let mut queue = DownloadQueue::default();
        let mut job = feed_job(1, "guid");
        job.tries = MAX_TRIES;
        queue.enqueue(job);
        let job = queue.start_next().unwrap();
        queue.host_throttled(&job.identity, job.job, "rss.test", None, recorded_time());
        assert_eq!(
            queue.batch().unwrap().failures[0].error,
            "rss.test sent HTTP 429 (Too Many Requests) 3 times. The app stopped the download of this release."
        );
    }

    /// ADR 0124 Decision 6: the latest job of a release decides its failed
    /// state. A failed job keeps the key failed, and a later successful job
    /// of the key clears it. Another key stays unaffected.
    #[test]
    fn adr_0089_list_page_failed_key_clears_on_later_success() {
        let mut queue = DownloadQueue::default();
        queue.enqueue(feed_job(1, "g1"));
        queue.enqueue(feed_job(2, "g2"));
        let first = start_one(&mut queue);
        queue.finish(
            &first.identity,
            DownloadOutcome::Failed { error: "x".into() },
            at(0),
        );
        assert!(queue.activity().key_failed(&first.feed_key));
        let second = start_one(&mut queue);
        assert!(!queue.activity().key_failed(&second.feed_key));
        assert!(queue.activity().key_failed(&first.feed_key));

        assert_eq!(
            queue.enqueue(feed_job(1, "g1")),
            EnqueueResult::Queued,
            "the failed key accepts a new job"
        );
        let retry = start_one(&mut queue);
        assert_eq!(retry.feed_key, first.feed_key);
        queue.finish(&retry.identity, DownloadOutcome::Succeeded, at(1));
        assert!(!queue.activity().key_failed(&first.feed_key));
    }

    /// R22-01: no job starts when three are in flight.
    #[test]
    fn adr_0084_download_queue_r22_01_no_job_starts_with_three_in_flight() {
        let mut queue = DownloadQueue::default();
        for feed_id in 1..=5 {
            assert_eq!(
                queue.enqueue(feed_job(feed_id, &format!("g{feed_id}"))),
                EnqueueResult::Queued
            );
        }
        let started = start_all(&mut queue);
        assert_eq!(started.len(), MAX_IN_FLIGHT);
        assert!(queue.next_startable().is_none());
        assert!(queue.start_next().is_none());
    }

    /// R22-02: two jobs of one key are never in flight together. A Library
    /// feed id and its Index GUID give the same key.
    #[test]
    fn adr_0084_download_queue_r22_02_one_key_never_runs_twice() {
        let mut queue = DownloadQueue::default();
        let library_key =
            FeedKey::new(Some("g1"), Some("https://feed.test/a"), Some(7)).expect("a key");
        queue.enqueue(QueuedJob::library_track(
            70,
            library_key,
            "Track 70".to_owned(),
        ));
        let index = QueuedJob::index_release(
            Some("g1".to_owned()),
            None,
            Some(api::Feed::default()),
            "Release g1".to_owned(),
        )
        .expect("a key");
        assert_eq!(index.feed_key, guid_key("g1"));
        queue.enqueue(index);
        let started = start_all(&mut queue);
        assert_eq!(started, vec![JobIdentity::LibraryTrack(70)]);
        assert!(queue.next_startable().is_none());

        queue.finish(
            &JobIdentity::LibraryTrack(70),
            DownloadOutcome::Succeeded,
            recorded_time(),
        );
        assert_eq!(
            start_all(&mut queue),
            vec![JobIdentity::Release(guid_key("g1"))]
        );
    }

    /// R22-03: the jobs start in their order. A job of a busy key does not
    /// stop a later job of another key.
    #[test]
    fn adr_0084_download_queue_r22_03_busy_key_does_not_stop_later_jobs() {
        let mut queue = DownloadQueue::default();
        queue.enqueue(track_job(1, "a"));
        queue.enqueue(track_job(2, "a"));
        queue.enqueue(track_job(3, "b"));
        queue.enqueue(track_job(4, "c"));
        assert_eq!(
            start_all(&mut queue),
            vec![
                JobIdentity::LibraryTrack(1),
                JobIdentity::LibraryTrack(3),
                JobIdentity::LibraryTrack(4),
            ]
        );
        queue.finish(
            &JobIdentity::LibraryTrack(1),
            DownloadOutcome::Succeeded,
            recorded_time(),
        );
        assert_eq!(start_all(&mut queue), vec![JobIdentity::LibraryTrack(2)]);
    }

    /// R22-04: a job whose identity is queued or in flight is dropped. A
    /// track job is dropped when a release job of its key is queued.
    #[test]
    fn adr_0084_download_queue_r22_04_duplicate_jobs_are_dropped() {
        let mut queue = DownloadQueue::default();
        assert_eq!(queue.enqueue(feed_job(1, "a")), EnqueueResult::Queued);
        assert_eq!(queue.enqueue(feed_job(1, "a")), EnqueueResult::Dropped);
        assert_eq!(queue.enqueue(track_job(10, "a")), EnqueueResult::Dropped);
        assert_eq!(queue.enqueue(track_job(20, "b")), EnqueueResult::Queued);
        start_all(&mut queue);
        assert_eq!(queue.enqueue(track_job(20, "b")), EnqueueResult::Dropped);
        assert_eq!(queue.enqueue(feed_job(1, "a")), EnqueueResult::Dropped);
        assert_eq!(queue.batch().expect("a batch").total, 2);
    }

    /// R10-12: an Index track job with no context reads its feed in its
    /// slot. Its identity follows the rules of R22-04: the same track
    /// queued from a release page with a context is a duplicate, and a
    /// release job of its key drops it.
    #[test]
    fn adr_0084_download_queue_r10_12_index_track_job_with_no_context() {
        let by_guid = || {
            QueuedJob::index_track_by_guid("g1", "t1", "Track".to_owned())
                .expect("a feed GUID and a track GUID")
        };
        let job = by_guid();
        assert!(matches!(
            job.job,
            DownloadJob::IndexTrack {
                ref feed_guid,
                context: None,
                ..
            } if feed_guid.as_deref() == Some("g1")
        ));
        assert_eq!(
            job.identity,
            JobIdentity::IndexTrack {
                feed_key: guid_key("g1"),
                track: IndexTrackIdentity::Guid("t1".to_owned()),
            }
        );

        let with_context = QueuedJob::index_track(
            Some("g1".to_owned()),
            None,
            "t1".to_owned(),
            TrackContext::new(api::Track::default(), None),
            "Track".to_owned(),
        )
        .expect("a key");
        assert_eq!(with_context.identity, job.identity);

        let mut queue = DownloadQueue::default();
        assert_eq!(queue.enqueue(job), EnqueueResult::Queued);
        assert_eq!(queue.enqueue(with_context), EnqueueResult::Dropped);
        assert_eq!(queue.enqueue(by_guid()), EnqueueResult::Dropped);

        let mut queue = DownloadQueue::default();
        let release = QueuedJob::index_release(Some("g1".to_owned()), None, None, "R".to_owned())
            .expect("a key");
        assert_eq!(queue.enqueue(release), EnqueueResult::Queued);
        assert_eq!(queue.enqueue(by_guid()), EnqueueResult::Dropped);

        let padded =
            QueuedJob::index_track_by_guid(" g1 ", " t1 ", "T".to_owned()).expect("trimmed GUIDs");
        assert_eq!(padded.identity, by_guid().identity);
        assert!(matches!(
            padded.job,
            DownloadJob::IndexTrack { ref feed_guid, ref track_guid, .. }
                if feed_guid.as_deref() == Some("g1") && track_guid == "t1"
        ));

        for (feed, track) in [("", "t1"), ("g1", " ")] {
            assert!(QueuedJob::index_track_by_guid(feed, track, "T".to_owned()).is_err());
        }
    }

    /// R22-05: a failure adds to the failed count, and the queue starts
    /// the next job.
    #[test]
    fn adr_0084_download_queue_r22_05_failure_counts_and_queue_continues() {
        let mut queue = DownloadQueue::default();
        for feed_id in 1..=4 {
            queue.enqueue(feed_job(feed_id, &format!("g{feed_id}")));
        }
        start_all(&mut queue);
        queue.finish(
            &JobIdentity::Release(guid_key("g1")),
            DownloadOutcome::Failed {
                error: "connection refused".to_owned(),
            },
            recorded_time(),
        );
        let batch = queue.batch().expect("a batch");
        assert_eq!(
            batch.failures,
            vec![DownloadFailure {
                label: "Release 1".to_owned(),
                error: "connection refused".to_owned(),
            }]
        );
        assert_eq!(batch.finished_at, None);
        assert_eq!(
            start_all(&mut queue),
            vec![JobIdentity::Release(guid_key("g4"))]
        );
    }

    /// R22-06: a job queued during a running batch adds to the total. The
    /// first job after a finished batch opens a new batch.
    #[test]
    fn adr_0084_download_queue_r22_06_batch_grows_then_reopens() {
        let mut queue = DownloadQueue::default();
        queue.enqueue(feed_job(1, "a"));
        start_all(&mut queue);
        queue.enqueue(feed_job(2, "b"));
        assert_eq!(queue.batch().expect("a batch").total, 2);
        start_all(&mut queue);
        for key in ["a", "b"] {
            queue.finish(
                &JobIdentity::Release(guid_key(key)),
                DownloadOutcome::Succeeded,
                recorded_time(),
            );
        }
        let finished = queue.batch().expect("a batch");
        assert_eq!((finished.total, finished.done), (2, 2));
        assert_eq!(finished.finished_at, Some(recorded_time()));

        queue.enqueue(feed_job(3, "c"));
        let reopened = queue.batch().expect("a batch");
        assert_eq!((reopened.total, reopened.done), (1, 0));
        assert_eq!(reopened.finished_at, None);
    }

    /// R22-08: a finished batch stays until "Dismiss". A running batch
    /// does not close.
    #[test]
    fn adr_0084_download_queue_r22_08_finished_batch_stays_until_dismiss() {
        let mut queue = DownloadQueue::default();
        queue.enqueue(feed_job(1, "a"));
        start_all(&mut queue);
        assert!(!queue.dismiss(), "a running batch does not close");
        assert!(queue.batch().is_some());
        queue.finish(
            &JobIdentity::Release(guid_key("a")),
            DownloadOutcome::Succeeded,
            recorded_time(),
        );
        assert!(queue.batch().is_some(), "the finished batch stays");
        assert!(queue.dismiss());
        assert!(queue.batch().is_none());
    }

    /// R22-09: the activity holds each key and each Library track that is
    /// queued or in flight. A job in flight gives `InFlight`, and a job
    /// that only waits gives `Queued` (orchestrator correction of
    /// 2026-10-20).
    #[test]
    fn adr_0084_download_queue_r22_09_activity_holds_queued_and_running_jobs() {
        let mut queue = DownloadQueue::default();
        for feed_id in 1..=3 {
            queue.enqueue(feed_job(feed_id, &format!("g{feed_id}")));
        }
        queue.enqueue(track_job(40, "g4"));
        start_all(&mut queue);
        let activity = queue.activity();
        assert!(activity.is_active(&guid_key("g1")), "a running release");
        assert!(activity.is_active(&guid_key("g4")), "a queued track");
        assert_eq!(
            activity.release_phase(&guid_key("g2")),
            Some(DownloadPhase::InFlight)
        );
        assert_eq!(activity.release_phase(&guid_key("g4")), None);
        assert_eq!(activity.track_phase(40), Some(DownloadPhase::Queued));
        assert_eq!(
            activity.key_phase(&guid_key("g4")),
            Some(DownloadPhase::Queued)
        );
        queue.finish(
            &JobIdentity::Release(guid_key("g1")),
            DownloadOutcome::Succeeded,
            recorded_time(),
        );
        let activity = queue.activity();
        assert!(!activity.is_active(&guid_key("g1")));
        assert_eq!(activity.key_phase(&guid_key("g1")), None);
        start_all(&mut queue);
        let activity = queue.activity();
        assert_eq!(activity.track_phase(40), Some(DownloadPhase::InFlight));
        assert_eq!(
            activity.key_phase(&guid_key("g4")),
            Some(DownloadPhase::InFlight)
        );
    }

    /// R22-10: a removal is refused while its key is queued or in flight.
    #[test]
    fn adr_0084_download_queue_r22_10_removal_refused_while_active() {
        let mut queue = DownloadQueue::default();
        for feed_id in 1..=4 {
            queue.enqueue(feed_job(feed_id, &format!("g{feed_id}")));
        }
        start_all(&mut queue);
        let running = queue
            .removal_refusal(&guid_key("g1"), "Face Pale")
            .expect("a running release is refused");
        assert!(running.contains("Face Pale"));
        assert!(running.contains("queued or running"));
        assert!(queue.removal_refusal(&guid_key("g4"), "Queued").is_some());
        assert_eq!(queue.removal_refusal(&guid_key("g9"), "Other"), None);
    }

    /// An Index track with no feed GUID and no feed URL has no key. The
    /// refusal names the track, and the batch counts it as a failure.
    #[test]
    fn adr_0084_download_queue_index_track_without_key_is_refused() {
        let context = TrackContext::new(api::Track::default(), None);
        let refusal =
            QueuedJob::index_track(None, None, "t1".to_owned(), context, "Face Pale".to_owned())
                .expect_err("no key");
        assert!(refusal.reason.contains("Face Pale"));
        let mut queue = DownloadQueue::default();
        queue.refuse(refusal, recorded_time());
        let batch = queue.batch().expect("a batch");
        assert_eq!((batch.total, batch.failures.len()), (1, 1));
        assert_eq!(batch.finished_at, Some(recorded_time()));
    }

    fn guidless_index_track(enclosure_url: Option<&str>, label: &str) -> QueuedJob {
        let track = api::Track {
            enclosure_url: enclosure_url.map(str::to_owned),
            ..api::Track::default()
        };
        QueuedJob::index_track(
            Some("g1".to_owned()),
            None,
            String::new(),
            TrackContext::new(track, None),
            label.to_owned(),
        )
        .expect("a key")
    }

    /// Orchestrator correction of 2026-10-20: two tracks of one release
    /// with no track GUID are two jobs. The enclosure URL is the identity.
    /// With no enclosure URL, each job has a unique identity.
    #[test]
    fn adr_0084_download_queue_guidless_tracks_of_one_release_are_two_jobs() {
        let mut queue = DownloadQueue::default();
        let first = guidless_index_track(Some("https://example.test/a.mp3"), "A");
        let second = guidless_index_track(Some("https://example.test/b.mp3"), "B");
        assert_ne!(first.identity, second.identity);
        assert_eq!(queue.enqueue(first), EnqueueResult::Queued);
        assert_eq!(queue.enqueue(second), EnqueueResult::Queued);
        let same = guidless_index_track(Some("https://example.test/a.mp3"), "A");
        assert_eq!(queue.enqueue(same), EnqueueResult::Dropped);

        let third = guidless_index_track(None, "C");
        let fourth = guidless_index_track(None, "D");
        assert_ne!(third.identity, fourth.identity);
        assert_eq!(queue.enqueue(third), EnqueueResult::Queued);
        assert_eq!(queue.enqueue(fourth), EnqueueResult::Queued);
        assert_eq!(queue.batch().expect("a batch").total, 4);
    }

    fn guid_index_track(track_guid: &str) -> QueuedJob {
        QueuedJob::index_track(
            Some("g1".to_owned()),
            None,
            track_guid.to_owned(),
            TrackContext::new(api::Track::default(), None),
            format!("Track {track_guid}"),
        )
        .expect("a key")
    }

    /// R83-6-06 (ADR 0101 Decision 6, task 006): the activity gives the
    /// phase of each Index track job by its release key and its track
    /// GUID. A track with no job has no phase.
    #[test]
    fn adr_0083_row_actions_index_track_phase_follows_the_queue() {
        let mut queue = DownloadQueue::default();
        queue.enqueue(guid_index_track("t1"));
        queue.enqueue(guid_index_track("t2"));
        let activity = queue.activity();
        assert_eq!(
            activity.index_track_phase(&guid_key("g1"), "t1"),
            Some(DownloadPhase::Queued)
        );
        assert_eq!(activity.index_track_phase(&guid_key("g1"), "t3"), None);

        // One job of the key runs at a time, so only "t1" starts.
        start_all(&mut queue);
        let activity = queue.activity();
        assert_eq!(
            activity.index_track_phase(&guid_key("g1"), "t1"),
            Some(DownloadPhase::InFlight)
        );
        assert_eq!(
            activity.index_track_phase(&guid_key("g1"), "t2"),
            Some(DownloadPhase::Queued)
        );
        assert_eq!(activity.release_phase(&guid_key("g1")), None);
    }

    /// R27-01: `stop_queued` removes each queued job and changes no job
    /// in flight. It returns the count of the jobs it removes.
    #[test]
    fn adr_0084_stop_queued_removes_each_queued_job_and_returns_its_count() {
        let mut queue = DownloadQueue::default();
        for feed_id in 1..=5 {
            queue.enqueue(feed_job(feed_id, &format!("g{feed_id}")));
        }
        start_all(&mut queue); // "g1" to "g3" run; "g4" and "g5" wait.
        assert_eq!(queue.batch().expect("a batch").queued, 2);

        let stopped = queue.stop_queued(recorded_time());

        assert_eq!(stopped, 2);
        let batch = queue.batch().expect("a batch");
        assert_eq!((batch.queued, batch.stopped), (0, 2));
        assert_eq!(batch.finished_at, None, "three releases still run");
        let activity = queue.activity();
        for feed_id in 1..=3 {
            assert_eq!(
                activity.release_phase(&guid_key(&format!("g{feed_id}"))),
                Some(DownloadPhase::InFlight),
                "a running release does not change"
            );
        }
        for feed_id in 4..=5 {
            assert_eq!(
                activity.release_phase(&guid_key(&format!("g{feed_id}"))),
                None,
                "a stopped release has no phase"
            );
        }
    }

    /// R27-02: a batch with no job in flight after the stop is finished,
    /// with the time that the caller gives. A batch with running jobs
    /// finishes when its last job ends.
    #[test]
    fn adr_0084_stop_queued_finishes_the_batch_only_when_idle() {
        let mut idle_queue = DownloadQueue::default();
        idle_queue.enqueue(feed_job(1, "a"));
        idle_queue.enqueue(feed_job(2, "b"));
        idle_queue.stop_queued(recorded_time());
        let batch = idle_queue.batch().expect("a batch");
        assert_eq!(batch.finished_at, Some(recorded_time()));
        assert_eq!((batch.done, batch.stopped), (0, 2));

        let mut running_queue = DownloadQueue::default();
        for feed_id in 1..=4 {
            running_queue.enqueue(feed_job(feed_id, &format!("g{feed_id}")));
        }
        start_all(&mut running_queue); // "g1" to "g3" run; "g4" waits.
        running_queue.stop_queued(recorded_time());
        assert_eq!(
            running_queue.batch().expect("a batch").finished_at,
            None,
            "a running job stays, so the batch does not finish yet"
        );
        for feed_id in 1..=3 {
            running_queue.finish(
                &JobIdentity::Release(guid_key(&format!("g{feed_id}"))),
                DownloadOutcome::Succeeded,
                recorded_time(),
            );
        }
        let batch = running_queue.batch().expect("a batch");
        assert_eq!(batch.finished_at, Some(recorded_time()));
        assert_eq!((batch.done, batch.stopped), (3, 1));
    }

    /// R27-05: after the stop, `DownloadActivity` gives no `Queued`
    /// phase for a stopped key.
    #[test]
    fn adr_0084_stop_queued_activity_has_no_queued_phase_for_a_stopped_key() {
        let mut queue = DownloadQueue::default();
        for feed_id in 1..=4 {
            queue.enqueue(feed_job(feed_id, &format!("g{feed_id}")));
        }
        start_all(&mut queue); // "g1" to "g3" run; "g4" waits.
        queue.stop_queued(recorded_time());
        let activity = queue.activity();
        assert_eq!(activity.key_phase(&guid_key("g4")), None);
        assert_eq!(activity.release_phase(&guid_key("g4")), None);
    }

    /// The RSS host of the test jobs.
    const WAVLAKE: &str = "wavlake.com";

    /// A time `seconds` after the recorded time of the tests.
    fn at(seconds: i64) -> DateTime<Local> {
        recorded_time() + chrono::Duration::seconds(seconds)
    }

    /// Starts the next job and gives it.
    fn start_one(queue: &mut DownloadQueue) -> QueuedJob {
        queue.start_next().expect("a job starts")
    }

    /// ADR 0084 Decision 10 as amended 2026-10-24, task 039 (R39-01). With
    /// two jobs of one host, the first job gets the RSS request and the
    /// second job waits for the busy host.
    /// Failure: the download queue sends one RSS request at a time to each
    /// host (ADR 0084 Decision 10 as amended 2026-10-24, task 039).
    #[test]
    fn adr_0084_task_039_r39_01_one_rss_request_at_a_time_per_host() {
        let mut queue = DownloadQueue::default();
        queue.enqueue(feed_job(1, "g1"));
        queue.enqueue(feed_job(2, "g2"));
        let first = start_one(&mut queue);
        assert_eq!(
            queue.host_turn(&first.identity, Some(WAVLAKE), at(0)),
            HostTurn::Go
        );
        let second = start_one(&mut queue);
        assert_eq!(
            queue.host_turn(&second.identity, Some(WAVLAKE), at(0)),
            HostTurn::Busy,
            "a busy host gives no end time, so the job waits without one"
        );
    }

    /// ADR 0084 Decision 10 as amended 2026-10-24, task 039 (R39-02). After
    /// the first RSS request ends at `t`, the next request to the host waits
    /// until `t + 2 s`.
    #[test]
    fn adr_0084_task_039_r39_02_minimum_interval_between_two_requests() {
        let mut queue = DownloadQueue::default();
        queue.enqueue(feed_job(1, "g1"));
        queue.enqueue(feed_job(2, "g2"));
        let first = start_one(&mut queue);
        assert_eq!(
            queue.host_turn(&first.identity, Some(WAVLAKE), at(0)),
            HostTurn::Go
        );
        queue.finish(&first.identity, DownloadOutcome::Succeeded, at(10));
        let second = start_one(&mut queue);
        assert_eq!(
            queue.host_turn(&second.identity, Some(WAVLAKE), at(10)),
            HostTurn::WaitUntil(at(12))
        );
        assert_eq!(
            queue.host_turn(&second.identity, Some(WAVLAKE), at(12)),
            HostTurn::Go
        );
    }

    /// ADR 0084 Decision 10 as amended 2026-10-24, task 039 (R39-03). A job
    /// of a second host gets its RSS request while a job of the first host
    /// runs.
    #[test]
    fn adr_0084_task_039_r39_03_other_host_is_not_held() {
        let mut queue = DownloadQueue::default();
        queue.enqueue(feed_job(1, "g1"));
        queue.enqueue(feed_job(2, "g2"));
        let first = start_one(&mut queue);
        assert_eq!(
            queue.host_turn(&first.identity, Some(WAVLAKE), at(0)),
            HostTurn::Go
        );
        let second = start_one(&mut queue);
        assert_eq!(
            queue.host_turn(&second.identity, Some("example.test"), at(0)),
            HostTurn::Go
        );
    }

    /// ADR 0084 Decision 10 as amended 2026-10-24, task 039 (R39-04). A job
    /// with HTTP 429 and `Retry-After` 30 seconds goes back to the front
    /// with its second try. Each job of the host waits until `t + 30 s`.
    /// With no `Retry-After` the wait is 60 seconds.
    #[test]
    fn adr_0084_task_039_r39_04_throttle_wait_and_second_try() {
        let mut queue = DownloadQueue::default();
        queue.enqueue(feed_job(1, "g1"));
        queue.enqueue(feed_job(2, "g2"));
        let first = start_one(&mut queue);
        assert_eq!(
            queue.host_turn(&first.identity, Some(WAVLAKE), at(0)),
            HostTurn::Go
        );
        queue.host_throttled(
            &first.identity,
            first.job.clone(),
            WAVLAKE,
            Some(Duration::from_secs(30)),
            at(0),
        );
        let retry = queue.next_startable().expect("the retry is first").clone();
        assert_eq!(retry.identity, first.identity);
        assert_eq!(retry.tries, 2);
        let retry = start_one(&mut queue);
        assert_eq!(
            queue.host_turn(&retry.identity, Some(WAVLAKE), at(0)),
            HostTurn::WaitUntil(at(30))
        );
        queue.finish(
            &retry.identity,
            DownloadOutcome::Failed { error: "x".into() },
            at(0),
        );

        let mut no_header = DownloadQueue::default();
        no_header.enqueue(feed_job(1, "g1"));
        let job = start_one(&mut no_header);
        assert_eq!(
            no_header.host_turn(&job.identity, Some(WAVLAKE), at(0)),
            HostTurn::Go
        );
        no_header.host_throttled(&job.identity, job.job.clone(), WAVLAKE, None, at(0));
        let retry = start_one(&mut no_header);
        assert_eq!(
            no_header.host_turn(&retry.identity, Some(WAVLAKE), at(0)),
            HostTurn::WaitUntil(at(60))
        );
    }

    /// ADR 0084 Decision 10 as amended 2026-10-24, task 039 (R39-05). The
    /// third HTTP 429 of one job records one failure. The text names the
    /// host, HTTP 429 and the try count.
    #[test]
    fn adr_0084_task_039_r39_05_third_throttle_records_one_failure() {
        let mut queue = DownloadQueue::default();
        queue.enqueue(feed_job(1, "g1"));
        for try_number in 1..=MAX_TRIES {
            let job = start_one(&mut queue);
            assert_eq!(job.tries, try_number);
            let now = at(i64::from(try_number) * 100);
            assert_eq!(
                queue.host_turn(&job.identity, Some(WAVLAKE), now),
                HostTurn::Go
            );
            queue.host_throttled(
                &job.identity,
                job.job.clone(),
                WAVLAKE,
                Some(Duration::from_secs(1)),
                now,
            );
        }
        assert!(queue.next_startable().is_none(), "no try is left");
        let batch = queue.batch().expect("the batch is open");
        assert_eq!(batch.failures.len(), 1, "one failure for the job");
        let error = &batch.failures[0].error;
        assert!(error.contains("wavlake.com"), "{error}");
        assert!(error.contains("HTTP 429"), "{error}");
        assert!(error.contains("3 times"), "{error}");
    }

    /// ADR 0126 Decision 14: the host still waits after the last try of one
    /// job, so the next job of that host does not start at once.
    #[test]
    fn adr_0126_d14_the_last_try_of_a_job_keeps_the_wait_of_its_host() {
        let mut queue = DownloadQueue::default();
        queue.enqueue(feed_job(1, "g1"));
        queue.enqueue(feed_job(2, "g2"));
        for try_number in 1..=MAX_TRIES {
            let job = start_one(&mut queue);
            let now = at(i64::from(try_number) * 100);
            assert_eq!(
                queue.host_turn(&job.identity, Some(WAVLAKE), now),
                HostTurn::Go
            );
            queue.host_throttled(
                &job.identity,
                job.job.clone(),
                WAVLAKE,
                Some(Duration::from_secs(30)),
                now,
            );
        }
        let next = start_one(&mut queue);
        let last = i64::from(MAX_TRIES) * 100;
        assert_eq!(
            queue.host_turn(&next.identity, Some(WAVLAKE), at(last)),
            HostTurn::WaitUntil(at(last + 30))
        );
    }

    /// ADR 0084 Decision 10 as amended 2026-10-24, task 039 (R39-06). A
    /// `Retry-After` of 61 seconds stops the host for the batch. Each queued
    /// job of that host then stops with a text that names the host and the
    /// wait. Jobs of other hosts continue.
    #[test]
    fn adr_0084_task_039_r39_06_long_retry_after_stops_the_host() {
        let mut queue = DownloadQueue::default();
        queue.enqueue(feed_job(1, "g1"));
        queue.enqueue(feed_job(2, "g2"));
        queue.enqueue(feed_job(3, "g3"));
        let first = start_one(&mut queue);
        assert_eq!(
            queue.host_turn(&first.identity, Some(WAVLAKE), at(0)),
            HostTurn::Go
        );
        queue.host_throttled(
            &first.identity,
            first.job.clone(),
            WAVLAKE,
            Some(Duration::from_secs(61)),
            at(0),
        );
        let second = start_one(&mut queue);
        match queue.host_turn(&second.identity, Some(WAVLAKE), at(0)) {
            HostTurn::Stopped(reason) => {
                assert!(reason.contains("wavlake.com"), "{reason}");
                assert!(reason.contains("61 seconds"), "{reason}");
            }
            other => panic!("expected Stopped, got {other:?}"),
        }
        let other = start_one(&mut queue);
        assert_eq!(
            queue.host_turn(&other.identity, Some("example.test"), at(0)),
            HostTurn::Go,
            "a job of another host continues"
        );
    }

    /// ADR 0084 Decision 10 as amended 2026-10-24, task 039 (R39-07). "Stop
    /// queued" removes a job that waits for its host, and the batch counts
    /// it as stopped. The phase of that job is `WaitingForHost` before it.
    #[test]
    fn adr_0084_task_039_r39_07_stop_queued_removes_a_waiting_job() {
        let mut queue = DownloadQueue::default();
        queue.enqueue(track_job(40, "g1"));
        queue.enqueue(feed_job(2, "g2"));
        let first = start_one(&mut queue);
        assert_eq!(
            queue.host_turn(&first.identity, Some(WAVLAKE), at(0)),
            HostTurn::Go
        );
        queue.host_throttled(
            &first.identity,
            first.job.clone(),
            WAVLAKE,
            Some(Duration::from_secs(30)),
            at(0),
        );
        let retry = start_one(&mut queue);
        assert_eq!(
            queue.host_turn(&retry.identity, Some(WAVLAKE), at(0)),
            HostTurn::WaitUntil(at(30))
        );
        assert_eq!(
            queue.activity().track_phase(40),
            Some(DownloadPhase::WaitingForHost {
                until: Some(at(30))
            })
        );
        let stopped = queue.stop_queued(at(1));
        assert_eq!(stopped, 2, "the waiting job and the queued job");
        assert_eq!(queue.batch().expect("batch").stopped, 2);
        assert_eq!(queue.activity().track_phase(40), None);
        assert!(!queue.is_waiting_for(&retry.identity, Some(at(30))));
    }
}

#[cfg(test)]
mod adr_0124_tests {
    use super::*;

    #[test]
    fn adr_0124_m6_stop_one_item_keeps_other_jobs() {
        let mut queue = DownloadQueue::default();
        let key = FeedKey::Guid("release".into());
        let other = FeedKey::Guid("other".into());
        let first = QueuedJob::library_track(1, key.clone(), "First".into());
        let identity = first.identity.clone();
        queue.enqueue(first);
        queue.enqueue(QueuedJob::library_track(2, key.clone(), "Second".into()));
        queue.enqueue(QueuedJob::library_track(3, other.clone(), "Other".into()));
        queue.start_next().unwrap();
        assert_eq!(
            queue.stop_item(&JobIdentity::Release(key.clone()), Local::now()),
            2
        );
        assert!(queue.holds_identity(&identity));
        assert!(queue.is_active(&other));
        assert!(!queue.activity().tracks.contains(&2));
        assert_eq!(queue.batch().unwrap().stopped, 1);
    }

    #[test]
    fn adr_0124_m6_track_stop_and_retry_clear_only_its_failure() {
        let mut queue = DownloadQueue::default();
        let key = FeedKey::Guid("release".into());
        let make_job = |id| QueuedJob::library_track(id, key.clone(), "Track".into());
        queue.enqueue(make_job(1));
        queue.enqueue(make_job(2));
        assert_eq!(
            queue.stop_item(&JobIdentity::LibraryTrack(2), Local::now()),
            1
        );
        let job = queue.start_next().unwrap();
        queue.finish(
            &job.identity,
            DownloadOutcome::Failed {
                error: "Failed".into(),
            },
            Local::now(),
        );
        assert!(queue.activity().failed_tracks.contains(&1));
        assert!(!queue.activity().failed_tracks.contains(&2));
        assert_eq!(queue.retry(make_job(1)), EnqueueResult::Queued);
        assert_eq!(
            queue.activity().track_phase(1),
            Some(crate::view_models::download_progress::DownloadPhase::Queued)
        );
        let retry = queue.start_next().unwrap();
        queue.finish(&retry.identity, DownloadOutcome::Succeeded, Local::now());
        assert!(!queue.activity().failed_tracks.contains(&1));
    }
}

#[cfg(test)]
mod adr_0124_failure_alias_tests {
    use super::*;

    #[test]
    fn adr_0124_track_projection_stops_its_queued_release() {
        let mut queue = DownloadQueue::default();
        let key = FeedKey::Guid("release".into());
        let job = QueuedJob::library_feed(7, key.clone(), "Release".into());
        let identity = job.identity.clone();
        queue.enqueue(job);
        let busy = crate::view_models::library::BusyItems::new(
            queue.activity(),
            std::collections::BTreeSet::new(),
        );
        let (work, target) = busy.index_track_download(&key, "track");
        assert_eq!(work, crate::view_models::library::TrackRowWork::Queued);
        assert_eq!(target, Some(identity));
        assert_eq!(queue.stop_item(&target.unwrap(), Local::now()), 1);
        assert!(queue.activity().release_keys.is_empty());
    }

    #[test]
    fn adr_0124_release_success_keeps_track_failures() {
        let mut queue = DownloadQueue::default();
        let key = FeedKey::Guid("release".into());
        let index = QueuedJob::index_track_by_guid("release", "track", "Track".into()).unwrap();
        queue.enqueue(index);
        let job = queue.start_next().unwrap();
        queue.finish(
            &job.identity,
            DownloadOutcome::Failed {
                error: "Failed".into(),
            },
            Local::now(),
        );
        assert!(queue
            .activity()
            .failed_index_tracks
            .contains(&(key.clone(), "track".into())));
        queue.clear_index_track_failure(key.clone(), "track".into());
        assert!(queue.activity().failed_index_tracks.is_empty());
        queue.enqueue(QueuedJob::library_track(1, key.clone(), "Track".into()));
        let job = queue.start_next().unwrap();
        queue.finish(
            &job.identity,
            DownloadOutcome::Failed {
                error: "Failed".into(),
            },
            Local::now(),
        );
        queue.enqueue(QueuedJob::library_feed(1, key, "Release".into()));
        let job = queue.start_next().unwrap();
        queue.finish(&job.identity, DownloadOutcome::Succeeded, Local::now());
        assert!(queue.activity().failed_tracks.contains(&1));
        assert!(queue.activity().failed_keys.is_empty());
    }
}

#[cfg(test)]
mod adr_0124_stop_tests {
    use super::*;

    #[test]
    fn adr_0124_final_ending_keeps_its_queue_phase() {
        let mut queue = DownloadQueue::default();
        queue.enqueue(QueuedJob::library_track(
            1,
            FeedKey::Guid("release".into()),
            "Track".into(),
        ));
        let job = queue.start_next().unwrap();
        let control = queue.control(&job.identity).unwrap();
        control.claim_ending().unwrap();
        let phase = queue.activity().track_phase(1);
        assert!(phase.is_some());
        assert_eq!(queue.stop_item(&job.identity, Local::now()), 0);
        assert_eq!(queue.activity().track_phase(1), phase);
    }

    #[test]
    fn adr_0124_release_bytes_belong_only_to_the_current_track() {
        let mut queue = DownloadQueue::default();
        let key = FeedKey::Guid("release".into());
        queue.enqueue(QueuedJob::library_feed(7, key.clone(), "Release".into()));
        let job = queue.start_next().unwrap();
        let control = queue.control(&job.identity).unwrap();
        control.set_current_track(1, Some("first".into()));
        control.report(
            crate::track_compare::DownloadBytes {
                received: 25,
                length: Some(100),
            },
            std::time::Instant::now(),
            false,
        );
        let busy = crate::view_models::library::BusyItems::new(
            queue.activity(),
            std::collections::BTreeSet::new(),
        );
        assert!((busy.library_track_bytes(1).unwrap().fraction() - 0.25).abs() < f32::EPSILON);
        assert!(
            (busy.index_track_bytes(&key, "first").unwrap().fraction() - 0.25).abs() < f32::EPSILON
        );
        assert!(busy.library_track_bytes(2).is_none());
        assert!(busy.index_track_bytes(&key, "second").is_none());
        assert!(!queue.activity().bytes.contains_key(&job.identity));
        control.set_current_track(2, Some("second".into()));
        assert!(queue.activity().bytes.is_empty());
    }

    #[test]
    fn adr_0124_m8_running_stop_is_immediate_and_records_no_failure() {
        let mut queue = DownloadQueue::default();
        let key = FeedKey::Guid("release".into());
        queue.enqueue(QueuedJob::library_track(1, key.clone(), "Track".into()));
        let job = queue.start_next().unwrap();
        let control = queue.control(&job.identity).unwrap();
        assert!(queue.activity().track_phase(1).is_some());
        assert_eq!(queue.stop_item(&job.identity, Local::now()), 1);
        assert!(control.is_stopped());
        assert_eq!(queue.activity().track_phase(1), None);
        assert_eq!(queue.stop_item(&job.identity, Local::now()), 0);
        queue.finish(&job.identity, DownloadOutcome::Stopped, Local::now());
        let activity = queue.activity();
        assert!(activity.failed_keys.is_empty());
        assert!(activity.failed_tracks.is_empty());
        assert!(activity.failed_index_tracks.is_empty());
        assert!(queue.take_new_failures().is_empty());
        let batch = queue.batch().unwrap();
        assert!(batch.failures.is_empty());
        assert_eq!(batch.done, 0);
        assert_eq!(batch.stopped, 1);
    }
}
