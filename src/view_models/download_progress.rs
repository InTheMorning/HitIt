//! The download progress item and the queue key of a release (ADR 0084
//! Decision 10, packet 022).
//!
//! The download queue in `src/library/download_queue.rs` gives a
//! [`DownloadBatch`] snapshot. [`DownloadProgressDisplay::project`] makes
//! each text, count, time and action of the progress item from it. The
//! projection is pure: it reads no clock, and the renderer makes no text.

#![warn(clippy::pedantic)]

use std::collections::{BTreeMap, BTreeSet};

use chrono::{DateTime, Local};

use crate::localization;

use super::progress_count::ProgressCount;

/// The identity of a job. The queue drops a job whose identity is
/// already queued or in flight.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum JobIdentity {
    /// A release job. A Library job and an Index job of one release have
    /// one identity.
    Release(FeedKey),
    /// A Library track job.
    LibraryTrack(i64),
    /// An Index track job.
    IndexTrack {
        feed_key: FeedKey,
        track: IndexTrackIdentity,
    },
}

/// The identity of an Index track in its release (orchestrator correction
/// of 2026-10-20). Two tracks of one release with no track GUID are two
/// jobs.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) enum IndexTrackIdentity {
    /// The track GUID.
    Guid(String),
    /// The enclosure URL, when the track has no track GUID.
    EnclosureUrl(String),
    /// A unique number, when the track has no track GUID and no enclosure
    /// URL. The queue drops no such job as a duplicate.
    Unique(u64),
}

/// The queue key of a release (ADR 0084 Decision 10). A Library release
/// and the Index copy of that release have the same key.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) enum FeedKey {
    /// The feed GUID. The queue uses it first.
    Guid(String),
    /// The feed URL, when the release has no feed GUID.
    Url(String),
    /// The Library feed id, when the release has no GUID and no URL.
    LibraryFeed(i64),
}

impl FeedKey {
    /// The key of a release: the feed GUID first, then the feed URL, then
    /// the Library feed id. `None` when the release has none of them.
    #[must_use]
    pub(crate) fn new(
        feed_guid: Option<&str>,
        feed_url: Option<&str>,
        library_feed_id: Option<i64>,
    ) -> Option<Self> {
        fn present(value: Option<&str>) -> Option<&str> {
            value.map(str::trim).filter(|value| !value.is_empty())
        }
        present(feed_guid)
            .map(|guid| Self::Guid(guid.to_owned()))
            .or_else(|| present(feed_url).map(|url| Self::Url(url.to_owned())))
            .or_else(|| library_feed_id.map(Self::LibraryFeed))
    }
}

/// The phase of a download job (orchestrator correction of 2026-10-20).
/// A queued job and a job in flight show different state words.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DownloadPhase {
    /// The job waits in the queue.
    Queued,
    /// The job runs.
    InFlight,
    /// The job holds its slot and waits for its RSS host (ADR 0084
    /// Decision 10 as amended 2026-10-24, task 039). `until` is the time of
    /// the next try, or `None` while another request to the host runs.
    WaitingForHost { until: Option<DateTime<Local>> },
}

impl DownloadPhase {
    const fn of(active: bool, in_flight: bool) -> Option<Self> {
        if in_flight {
            Some(Self::InFlight)
        } else if active {
            Some(Self::Queued)
        } else {
            None
        }
    }
}

/// The downloads that are queued or in flight, for the busy state of each
/// page (ADR 0084 Decision 10). The `in_flight_*` sets hold only the jobs
/// that run. Each one is a part of the set of the same name without the
/// prefix.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct DownloadActivity {
    pub(crate) bytes: BTreeMap<JobIdentity, crate::track_compare::DownloadBytes>,
    /// The Library track ids of each queued or running track job.
    pub(crate) tracks: BTreeSet<i64>,
    /// The key of each queued or running job.
    pub(crate) keys: BTreeSet<FeedKey>,
    /// The key of each queued or running release job.
    pub(crate) release_keys: BTreeSet<FeedKey>,
    /// The Library track ids of each running track job.
    pub(crate) in_flight_tracks: BTreeSet<i64>,
    /// The Library track ids of each running job that waits for its RSS
    /// host, with the time of its next try (task 039).
    pub(crate) waiting_tracks: BTreeMap<i64, Option<DateTime<Local>>>,
    /// The key of each running job.
    pub(crate) in_flight_keys: BTreeSet<FeedKey>,
    /// The key of each running release job.
    pub(crate) in_flight_release_keys: BTreeSet<FeedKey>,
    /// The release key and the track GUID of each queued or running Index
    /// track job (ADR 0083 task 006, decision D8). A job of a track with
    /// no track GUID is not in this set.
    pub(crate) index_tracks: BTreeSet<(FeedKey, String)>,
    /// The release key and the track GUID of each running Index track job.
    pub(crate) in_flight_index_tracks: BTreeSet<(FeedKey, String)>,
    /// The key of each release whose latest job failed, until a later job
    /// of the key succeeds (ADR 0124 Decision 6).
    pub(crate) failed_keys: BTreeSet<FeedKey>,
    /// Failed track jobs (ADR 0124 Decision 6).
    pub(crate) failed_tracks: BTreeSet<i64>,
    pub(crate) failed_index_tracks: BTreeSet<(FeedKey, String)>,
}

impl DownloadActivity {
    /// `true` while a job of `key` is queued or in flight.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn is_active(&self, key: &FeedKey) -> bool {
        self.keys.contains(key)
    }

    /// The phase of the jobs of `key`. `InFlight` when a job of `key`
    /// runs, `Queued` when a job of `key` only waits.
    #[must_use]
    pub(crate) fn key_phase(&self, key: &FeedKey) -> Option<DownloadPhase> {
        DownloadPhase::of(self.keys.contains(key), self.in_flight_keys.contains(key))
    }

    /// `true` when the latest job of `key` failed and no later job of the
    /// key succeeded (ADR 0124 Decision 6).
    #[must_use]
    pub(crate) fn key_failed(&self, key: &FeedKey) -> bool {
        self.failed_keys.contains(key)
    }

    /// The phase of the release jobs of `key`.
    #[must_use]
    pub(crate) fn release_phase(&self, key: &FeedKey) -> Option<DownloadPhase> {
        DownloadPhase::of(
            self.release_keys.contains(key),
            self.in_flight_release_keys.contains(key),
        )
    }

    /// The phase of the Index track job of the track GUID `guid` in the
    /// release `key` (ADR 0083 task 006, decision D8).
    #[must_use]
    pub(crate) fn index_track_phase(&self, key: &FeedKey, guid: &str) -> Option<DownloadPhase> {
        let entry = (key.clone(), guid.to_owned());
        DownloadPhase::of(
            self.index_tracks.contains(&entry),
            self.in_flight_index_tracks.contains(&entry),
        )
    }

    /// The phase of the job of the Library track `track_id`.
    #[must_use]
    pub(crate) fn track_phase(&self, track_id: i64) -> Option<DownloadPhase> {
        if let Some(until) = self.waiting_tracks.get(&track_id) {
            return Some(DownloadPhase::WaitingForHost { until: *until });
        }
        DownloadPhase::of(
            self.tracks.contains(&track_id),
            self.in_flight_tracks.contains(&track_id),
        )
    }
}

/// The title and the item line of a running batch (task 039). A job that
/// waits for its RSS host shows the host, the time of the next try and the
/// detail of the wait.
fn running_title_and_item(batch: &DownloadBatch, position: usize) -> (String, Option<String>) {
    match &batch.waiting {
        Some(wait) => (
            localization::message(
                "shell-download-waiting-title",
                &[
                    ("position", position.into()),
                    ("total", batch.total.into()),
                    ("host", wait.host.as_str().into()),
                    ("until", wait.until.format("%H:%M:%S").to_string().into()),
                ],
            ),
            Some(waiting_detail(wait)),
        ),
        None => (
            localization::message(
                "shell-download-running-title",
                &[("position", position.into()), ("total", batch.total.into())],
            ),
            batch.current_label.clone(),
        ),
    }
}

/// The detail line of a wait for an RSS host (task 039). It names the
/// host, the HTTP status, the recorded times and the try count.
fn waiting_detail(wait: &DownloadBatchWait) -> String {
    let until = wait.until.format("%H:%M:%S");
    let detail = match wait.throttled_at {
        Some(at) => localization::message(
            "shell-download-throttled",
            &[
                ("host", wait.host.as_str().into()),
                ("time", at.format("%H:%M:%S").to_string().into()),
                ("until", until.to_string().into()),
            ],
        ),
        None => localization::message(
            "shell-download-waiting",
            &[
                ("host", wait.host.as_str().into()),
                ("until", until.to_string().into()),
            ],
        ),
    };
    let tries = localization::message(
        "shell-download-try",
        &[
            ("current", (wait.try_number as usize).into()),
            ("total", (wait.max_tries as usize).into()),
        ],
    );
    format!("{detail} {tries}")
}

/// One failed download of a batch: the item name and its error text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct DownloadFailure {
    pub(crate) label: String,
    pub(crate) error: String,
}

impl DownloadFailure {
    /// The report line of the failure. The progress item and the status
    /// bar event list use these words.
    #[must_use]
    pub(crate) fn words(&self) -> String {
        localization::message(
            "shell-download-error",
            &[
                ("item", self.label.as_str().into()),
                ("cause", self.error.as_str().into()),
            ],
        )
    }
}

/// A snapshot of the download batch. The queue makes it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct DownloadBatch {
    /// Each job that joined the batch.
    pub(crate) total: usize,
    /// Each job that completed with no error.
    pub(crate) done: usize,
    /// Each job that failed, in completion order.
    pub(crate) failures: Vec<DownloadFailure>,
    /// Each job that the operator stopped while it waited (ADR 0084
    /// Decision 10, packet 027: "Stop queued").
    pub(crate) stopped: usize,
    /// Each job that still waits. The "Stop queued" action shows this
    /// count, and shows only while it is more than zero.
    pub(crate) queued: usize,
    /// The name of the oldest job in flight.
    pub(crate) current_label: Option<String>,
    /// The first job that waits for its RSS host until a known time (task
    /// 039). `None` when no job waits with a known time.
    pub(crate) waiting: Option<DownloadBatchWait>,
    /// The time that the last completion handler recorded. `None` while
    /// the batch runs.
    pub(crate) finished_at: Option<DateTime<Local>>,
}

/// A job of the batch that waits for its RSS host until a known time (ADR
/// 0084 Decision 10 as amended 2026-10-24, task 039). The queue makes it
/// from its own records, and the projection makes the text.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct DownloadBatchWait {
    /// The lowercase host of the RSS URL.
    pub(crate) host: String,
    /// The time of the next try.
    pub(crate) until: DateTime<Local>,
    /// The time of the HTTP 429 that starts the wait, if the wait has one.
    pub(crate) throttled_at: Option<DateTime<Local>>,
    /// The number of the next try, from 1.
    pub(crate) try_number: u32,
    /// The tries of one job.
    pub(crate) max_tries: u32,
}

/// The state of the progress item.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DownloadProgressState {
    /// One or more jobs are queued or in flight.
    Running,
    /// Each job completed. The item stays until the operator dismisses it.
    Finished,
}

/// The icon role of the progress item. The composite maps it to a named
/// icon and a named color.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DownloadProgressIconRole {
    /// The batch runs.
    InProgress,
    /// The batch finished with no failure.
    Success,
    /// One or more jobs failed.
    Warning,
}

/// The typed "Dismiss" action of a finished batch.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct DownloadProgressDismissAction {
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    pub(crate) a11y_label: &'static str,
}

fn dismiss_action() -> DownloadProgressDismissAction {
    DownloadProgressDismissAction {
        id: "download-progress-dismiss",
        label: localization::label("shell-download-dismiss"),
        a11y_label: localization::label("shell-download-dismiss-accessible"),
    }
}

/// The typed "Stop queued" action (ADR 0084 Decision 10, packet 027: the
/// operator decision of 2026-10-20). It removes each job that waits. A
/// job in flight keeps writing its file, because a stop during a write
/// leaves a partial file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct DownloadProgressStopQueuedAction {
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    /// Names the count of the jobs that wait, for example "Stop 6 queued
    /// downloads".
    pub(crate) a11y_label: String,
}

const STOP_QUEUED_ACTION_ID: &str = "download-progress-stop-queued";

/// The display facts of the progress item.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct DownloadProgressDisplay {
    pub(crate) id: &'static str,
    pub(crate) state: DownloadProgressState,
    pub(crate) icon_role: DownloadProgressIconRole,
    /// "Downloading 3 of 9", or "Downloaded 8 of 9, 1 failed. Finished
    /// 14:02".
    pub(crate) title: String,
    /// The name of the oldest job in flight, while the batch runs.
    pub(crate) item_name: Option<String>,
    /// "1 failed", while the batch runs and a job failed.
    pub(crate) failure_text: Option<String>,
    /// One report line for each failed job, with its name and its error.
    pub(crate) failure_lines: Vec<String>,
    pub(crate) a11y_label: String,
    /// The bar and the count text of a running batch: the jobs that ended,
    /// with or without an error, of all jobs. `None` when the batch is
    /// finished.
    pub(crate) progress: Option<ProgressCount>,
    /// Present only while the batch runs and one or more jobs wait.
    pub(crate) stop_queued: Option<DownloadProgressStopQueuedAction>,
    /// Present only when the batch is finished.
    pub(crate) dismiss: Option<DownloadProgressDismissAction>,
}

impl DownloadProgressDisplay {
    /// Projects the progress item of `batch`. `None` when the batch holds
    /// no job.
    #[must_use]
    pub(crate) fn project(batch: &DownloadBatch) -> Option<Self> {
        if batch.total == 0 {
            return None;
        }
        let failed = batch.failures.len();
        let failure_lines = batch.failures.iter().map(DownloadFailure::words).collect();
        let icon_role = |finished: bool| {
            if failed > 0 {
                DownloadProgressIconRole::Warning
            } else if finished {
                DownloadProgressIconRole::Success
            } else {
                DownloadProgressIconRole::InProgress
            }
        };
        let display = match batch.finished_at {
            None => {
                let position = (batch.done + failed + 1).min(batch.total);
                let mut a11y_label = match batch.current_label.as_deref() {
                    Some(item) => localization::message(
                        "shell-download-running-item-accessible",
                        &[
                            ("position", position.into()),
                            ("total", batch.total.into()),
                            ("item", item.into()),
                        ],
                    ),
                    None => localization::message(
                        "shell-download-running-accessible",
                        &[("position", position.into()), ("total", batch.total.into())],
                    ),
                };
                if failed > 0 {
                    a11y_label.push(' ');
                    a11y_label.push_str(&failed_downloads(failed));
                }
                let stop_queued = (batch.queued > 0).then(|| DownloadProgressStopQueuedAction {
                    id: STOP_QUEUED_ACTION_ID,
                    label: localization::label("shell-download-stop-queued"),
                    a11y_label: stop_queued_a11y_label(batch.queued),
                });
                let (title, item_name) = running_title_and_item(batch, position);
                Self {
                    id: "download-progress-item",
                    state: DownloadProgressState::Running,
                    icon_role: icon_role(false),
                    title,
                    item_name,
                    failure_text: (failed > 0).then(|| {
                        localization::message(
                            "shell-download-failed-count",
                            &[("count", failed.into())],
                        )
                    }),
                    failure_lines,
                    a11y_label,
                    progress: Some(ProgressCount {
                        done: batch.done + failed,
                        total: batch.total,
                    }),
                    stop_queued,
                    dismiss: None,
                }
            }
            Some(finished_at) => {
                let (title, a11y_label) = finished_title_and_accessibility(batch, finished_at);
                Self {
                    id: "download-progress-item",
                    state: DownloadProgressState::Finished,
                    icon_role: icon_role(true),
                    title,
                    item_name: None,
                    failure_text: None,
                    failure_lines,
                    a11y_label,
                    progress: None,
                    stop_queued: None,
                    dismiss: Some(dismiss_action()),
                }
            }
        };
        Some(display)
    }
}

fn finished_title_and_accessibility(
    batch: &DownloadBatch,
    finished_at: DateTime<Local>,
) -> (String, String) {
    let done = batch.done;
    let total = batch.total;
    let failed = batch.failures.len();
    let stopped = batch.stopped;
    let time = finished_at.format("%H:%M").to_string();
    let values = [
        ("done", done.into()),
        ("total", total.into()),
        ("time", time.as_str().into()),
        ("failed", failed.into()),
        ("stopped", stopped.into()),
    ];
    let title = match (failed > 0, stopped > 0) {
        (false, false) => localization::message("shell-download-finished-title", &values),
        (true, false) => {
            localization::message("shell-download-finished-with-failures-title", &values)
        }
        (false, true) => localization::message("shell-download-finished-with-stops-title", &values),
        (true, true) => localization::message(
            "shell-download-finished-with-failures-and-stops-title",
            &values,
        ),
    };
    let mut a11y_label = localization::message("shell-download-finished-accessible", &values);
    if failed > 0 {
        a11y_label.push(' ');
        a11y_label.push_str(&failed_downloads(failed));
    }
    if stopped > 0 {
        a11y_label.push(' ');
        a11y_label.push_str(&stopped_downloads(stopped));
    }
    (title, a11y_label)
}

fn failed_downloads(failed: usize) -> String {
    localization::message(
        "shell-download-failed-accessible",
        &[("count", failed.into())],
    )
}

fn stopped_downloads(stopped: usize) -> String {
    localization::message(
        "shell-download-stopped-accessible",
        &[("count", stopped.into())],
    )
}

fn stop_queued_a11y_label(queued: usize) -> String {
    localization::message(
        "shell-download-stop-queued-accessible",
        &[("count", queued.into())],
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn adr_0162_finished_download_reports_give_complete_count_forms() {
        for (done, failed, stopped, title, accessible) in [
            (1, 0, 0, "Downloaded 1 of 1. Finished 14:02", "Downloaded 1 of 1 items. Finished at 14:02."),
            (2, 0, 0, "Downloaded 2 of 2. Finished 14:02", "Downloaded 2 of 2 items. Finished at 14:02."),
            (0, 1, 0, "Downloaded 0 of 1, 1 failed. Finished 14:02", "Downloaded 0 of 1 items. Finished at 14:02. 1 download failed."),
            (0, 2, 0, "Downloaded 0 of 2, 2 failed. Finished 14:02", "Downloaded 0 of 2 items. Finished at 14:02. 2 downloads failed."),
            (0, 0, 1, "Downloaded 0 of 1, 1 stopped. Finished 14:02", "Downloaded 0 of 1 items. Finished at 14:02. 1 download stopped."),
            (0, 0, 2, "Downloaded 0 of 2, 2 stopped. Finished 14:02", "Downloaded 0 of 2 items. Finished at 14:02. 2 downloads stopped."),
            (1, 1, 1, "Downloaded 1 of 3, 1 failed, 1 stopped. Finished 14:02", "Downloaded 1 of 3 items. Finished at 14:02. 1 download failed. 1 download stopped."),
            (2, 2, 2, "Downloaded 2 of 6, 2 failed, 2 stopped. Finished 14:02", "Downloaded 2 of 6 items. Finished at 14:02. 2 downloads failed. 2 downloads stopped."),
        ] {
            let batch = DownloadBatch {
                total: done + failed + stopped,
                done,
                failures: (0..failed).map(|_| failure("Face Pale")).collect(),
                stopped,
                queued: 0,
                current_label: None,
                finished_at: Some(recorded_time()),
                waiting: None,
            };
            let display = DownloadProgressDisplay::project(&batch).unwrap();
            assert_eq!(display.title, title);
            assert_eq!(display.a11y_label, accessible);
        }
    }

    #[test]
    fn adr_0162_running_download_reports_give_complete_count_forms() {
        for (count, title, accessible, failed_text, progress, stop) in [
            (
                1,
                "Downloading 1 of 1",
                "Downloading item 1 of 1: Face Pale. 1 download failed.",
                "1 failed",
                "1 of 1 done",
                "Stop 1 queued download",
            ),
            (
                2,
                "Downloading 2 of 2",
                "Downloading item 2 of 2: Face Pale. 2 downloads failed.",
                "2 failed",
                "2 of 2 done",
                "Stop 2 queued downloads",
            ),
        ] {
            let batch = DownloadBatch {
                total: count,
                done: 0,
                failures: (0..count).map(|_| failure("Face Pale")).collect(),
                stopped: 0,
                queued: count,
                current_label: Some("Face Pale".into()),
                finished_at: None,
                waiting: None,
            };
            let display = DownloadProgressDisplay::project(&batch).unwrap();
            assert_eq!(display.title, title);
            assert_eq!(display.a11y_label, accessible);
            assert_eq!(display.failure_text.as_deref(), Some(failed_text));
            assert_eq!(display.progress.unwrap().count_text(), progress);
            assert_eq!(display.stop_queued.unwrap().a11y_label, stop);
        }
        assert_eq!(
            ProgressCount { done: 0, total: 2 }.count_text(),
            "0 of 2 done"
        );
    }

    #[test]
    fn adr_0162_retry_report_gives_the_full_wait_and_try_text() {
        let mut wait = DownloadBatchWait {
            host: "example.test".into(),
            until: recorded_time(),
            throttled_at: None,
            try_number: 1,
            max_tries: 2,
        };
        let mut batch = DownloadBatch {
            total: 1,
            done: 0,
            failures: Vec::new(),
            stopped: 0,
            queued: 0,
            current_label: None,
            finished_at: None,
            waiting: Some(wait.clone()),
        };
        let display = DownloadProgressDisplay::project(&batch).unwrap();
        assert_eq!(
            display.title,
            "Downloading 1 of 1. Waiting for example.test until 14:02:00"
        );
        assert_eq!(display.a11y_label, "Downloading item 1 of 1.");
        assert_eq!(
            display.item_name.as_deref(),
            Some("The app waits for example.test until 14:02:00. Try 1 of 2.")
        );

        wait.try_number = 2;
        wait.throttled_at = Some(recorded_time());
        batch.total = 2;
        batch.done = 1;
        batch.waiting = Some(wait);
        let display = DownloadProgressDisplay::project(&batch).unwrap();
        assert_eq!(
            display.title,
            "Downloading 2 of 2. Waiting for example.test until 14:02:00"
        );
        assert_eq!(display.item_name.as_deref(), Some("example.test sent HTTP 429 (Too Many Requests) at 14:02:00. The app tries again at 14:02:00. Try 2 of 2."));
    }

    use chrono::TimeZone;

    use super::*;

    fn recorded_time() -> DateTime<Local> {
        Local
            .with_ymd_and_hms(2026, 10, 20, 14, 2, 0)
            .single()
            .expect("the recorded time is not ambiguous")
    }

    fn failure(label: &str) -> DownloadFailure {
        DownloadFailure {
            label: label.to_owned(),
            error: "connection refused".to_owned(),
        }
    }

    /// R22-02 (key part): a Library feed id and its Index GUID give the
    /// same key. The GUID comes first, then the URL, then the feed id.
    #[test]
    fn adr_0084_download_queue_feed_key_prefers_guid_then_url_then_feed_id() {
        let library = FeedKey::new(Some("guid-1"), Some("https://feed.test/a"), Some(7));
        let index = FeedKey::new(Some("guid-1"), None, None);
        assert_eq!(library, index);
        assert_eq!(
            FeedKey::new(None, Some("https://feed.test/a"), Some(7)),
            Some(FeedKey::Url("https://feed.test/a".to_owned()))
        );
        assert_eq!(
            FeedKey::new(Some(" "), None, Some(7)),
            Some(FeedKey::LibraryFeed(7))
        );
        assert_eq!(FeedKey::new(None, None, None), None);
    }

    /// R22-07: a running batch gives its text, its failure text and its
    /// accessibility label. The position is done plus failed plus one.
    #[test]
    fn adr_0084_download_queue_progress_display_running_batch() {
        let batch = DownloadBatch {
            total: 9,
            done: 1,
            failures: vec![failure("Old Song")],
            stopped: 0,
            queued: 0,
            current_label: Some("Face Pale".to_owned()),
            finished_at: None,
            waiting: None,
        };
        let display = DownloadProgressDisplay::project(&batch).expect("a display");
        assert_eq!(display.state, DownloadProgressState::Running);
        assert_eq!(display.title, "Downloading 3 of 9");
        assert_eq!(display.item_name.as_deref(), Some("Face Pale"));
        assert_eq!(display.failure_text.as_deref(), Some("1 failed"));
        assert_eq!(
            display.failure_lines,
            vec!["The app could not download Old Song: connection refused".to_owned()]
        );
        assert_eq!(
            display.a11y_label,
            "Downloading item 3 of 9: Face Pale. 1 download failed."
        );
        assert_eq!(display.icon_role, DownloadProgressIconRole::Warning);
    }

    /// ADR 0101 Decision 12: a running batch of nine jobs with three ended
    /// jobs gives the bar the count text "3 of 9 done". A finished batch gives no
    /// bar.
    #[test]
    fn adr_0101_running_batch_gives_the_progress_bar_its_count() {
        let mut batch = DownloadBatch {
            total: 9,
            done: 2,
            failures: vec![failure("Old Song")],
            stopped: 0,
            queued: 0,
            current_label: None,
            finished_at: None,
            waiting: None,
        };
        let display = DownloadProgressDisplay::project(&batch).expect("a display");
        let progress = display.progress.expect("a running batch has a bar");
        assert_eq!(progress.count_text(), "3 of 9 done");
        batch.finished_at = Some(recorded_time());
        let display = DownloadProgressDisplay::project(&batch).expect("a display");
        assert_eq!(display.progress, None);
    }

    /// R22-07: the position is never more than the total.
    #[test]
    fn adr_0084_download_queue_progress_display_position_stays_in_total() {
        let batch = DownloadBatch {
            total: 2,
            done: 2,
            failures: Vec::new(),
            stopped: 0,
            queued: 0,
            current_label: None,
            finished_at: None,
            waiting: None,
        };
        let display = DownloadProgressDisplay::project(&batch).expect("a display");
        assert_eq!(display.title, "Downloading 2 of 2");
        assert_eq!(display.failure_text, None);
        assert_eq!(display.a11y_label, "Downloading item 2 of 2.");
        assert_eq!(display.icon_role, DownloadProgressIconRole::InProgress);
    }

    /// R22-07: a finished batch gives its recorded finish time. The time
    /// comes only from `finished_at`.
    #[test]
    fn adr_0084_download_queue_progress_display_finished_batch() {
        let batch = DownloadBatch {
            total: 9,
            done: 8,
            failures: vec![failure("Face Pale")],
            stopped: 0,
            queued: 0,
            current_label: None,
            finished_at: Some(recorded_time()),
            waiting: None,
        };
        let display = DownloadProgressDisplay::project(&batch).expect("a display");
        assert_eq!(display.state, DownloadProgressState::Finished);
        assert_eq!(display.title, "Downloaded 8 of 9, 1 failed. Finished 14:02");
        assert_eq!(display.item_name, None);
        assert_eq!(display.failure_text, None);
        assert_eq!(
            display.a11y_label,
            "Downloaded 8 of 9 items. Finished at 14:02. 1 download failed."
        );

        let clean = DownloadBatch {
            failures: Vec::new(),
            done: 9,
            ..batch
        };
        let display = DownloadProgressDisplay::project(&clean).expect("a display");
        assert_eq!(display.title, "Downloaded 9 of 9. Finished 14:02");
        assert_eq!(display.icon_role, DownloadProgressIconRole::Success);
    }

    /// R22-08: "Dismiss" is absent while the batch runs, and present when
    /// it is finished.
    #[test]
    fn adr_0084_download_queue_progress_display_dismiss_only_when_finished() {
        let running = DownloadBatch {
            total: 1,
            done: 0,
            failures: Vec::new(),
            stopped: 0,
            queued: 0,
            current_label: Some("Face Pale".to_owned()),
            finished_at: None,
            waiting: None,
        };
        assert_eq!(
            DownloadProgressDisplay::project(&running)
                .expect("a display")
                .dismiss,
            None
        );
        let finished = DownloadBatch {
            done: 1,
            current_label: None,
            finished_at: Some(recorded_time()),
            waiting: None,
            ..running
        };
        let dismiss = DownloadProgressDisplay::project(&finished)
            .expect("a display")
            .dismiss
            .expect("a finished batch has Dismiss");
        assert_eq!(dismiss.label, "Dismiss");
        assert_eq!(dismiss.a11y_label, "Dismiss the download report");
    }

    #[test]
    fn adr_0084_download_queue_progress_display_empty_batch_gives_none() {
        let batch = DownloadBatch {
            total: 0,
            done: 0,
            failures: Vec::new(),
            stopped: 0,
            queued: 0,
            current_label: None,
            finished_at: None,
            waiting: None,
        };
        assert_eq!(DownloadProgressDisplay::project(&batch), None);
    }

    /// R27-03: "Stop queued" shows only while the batch runs with one or
    /// more queued jobs. Its accessibility label names the count.
    #[test]
    fn adr_0084_stop_queued_progress_display_shows_the_action_only_while_jobs_wait() {
        let running_with_queue = DownloadBatch {
            total: 9,
            done: 3,
            failures: Vec::new(),
            stopped: 0,
            queued: 6,
            current_label: Some("Face Pale".to_owned()),
            finished_at: None,
            waiting: None,
        };
        let stop_queued = DownloadProgressDisplay::project(&running_with_queue)
            .expect("a display")
            .stop_queued
            .expect("one or more jobs wait");
        assert_eq!(stop_queued.label, "Stop queued");
        assert_eq!(stop_queued.a11y_label, "Stop 6 queued downloads");

        let running_without_queue = DownloadBatch {
            queued: 0,
            ..running_with_queue.clone()
        };
        assert_eq!(
            DownloadProgressDisplay::project(&running_without_queue)
                .expect("a display")
                .stop_queued,
            None,
            "no job waits"
        );

        let finished = DownloadBatch {
            finished_at: Some(recorded_time()),
            waiting: None,
            ..running_with_queue
        };
        assert_eq!(
            DownloadProgressDisplay::project(&finished)
                .expect("a display")
                .stop_queued,
            None,
            "the batch is finished"
        );
    }

    /// R27-03: the accessibility label uses the singular word for one
    /// queued job.
    #[test]
    fn adr_0084_stop_queued_progress_display_a11y_label_is_singular_for_one() {
        let batch = DownloadBatch {
            total: 2,
            done: 1,
            failures: Vec::new(),
            stopped: 0,
            queued: 1,
            current_label: Some("Face Pale".to_owned()),
            finished_at: None,
            waiting: None,
        };
        let stop_queued = DownloadProgressDisplay::project(&batch)
            .expect("a display")
            .stop_queued
            .expect("one job waits");
        assert_eq!(stop_queued.a11y_label, "Stop 1 queued download");
    }

    /// R27-04: the finished text names the stopped count, with and
    /// without failures.
    #[test]
    fn adr_0084_stop_queued_progress_display_finished_title_names_the_stopped_count() {
        let batch = DownloadBatch {
            total: 9,
            done: 3,
            failures: Vec::new(),
            stopped: 6,
            queued: 0,
            current_label: None,
            finished_at: Some(recorded_time()),
            waiting: None,
        };
        let display = DownloadProgressDisplay::project(&batch).expect("a display");
        assert_eq!(
            display.title,
            "Downloaded 3 of 9, 6 stopped. Finished 14:02"
        );
        assert!(display.a11y_label.contains("6 downloads stopped"));

        let with_failure = DownloadBatch {
            done: 2,
            failures: vec![failure("Face Pale")],
            ..batch
        };
        let display = DownloadProgressDisplay::project(&with_failure).expect("a display");
        assert_eq!(
            display.title,
            "Downloaded 2 of 9, 1 failed, 6 stopped. Finished 14:02"
        );
    }

    /// ADR 0084 Decision 10 as amended 2026-10-24, task 039 (R39-10). A batch
    /// with one job that waits for its host gives the title with the host
    /// and the time of the next try. The item names the HTTP 429, the
    /// recorded times and the try count.
    /// Failure: the progress item names the host and the time of the next
    /// try, while the job waits (ADR 0084 Decision 10 as amended 2026-10-24).
    #[test]
    fn adr_0084_task_039_r39_10_waiting_host_title_and_detail() {
        let at = |hour, minute, second| {
            chrono::TimeZone::with_ymd_and_hms(&Local, 2026, 10, 24, hour, minute, second)
                .single()
                .expect("the recorded time is not ambiguous")
        };
        let batch = DownloadBatch {
            total: 38,
            done: 20,
            failures: Vec::new(),
            stopped: 0,
            queued: 17,
            current_label: Some("Rise Up".to_owned()),
            finished_at: None,
            waiting: Some(DownloadBatchWait {
                host: "wavlake.com".to_owned(),
                until: at(18, 14, 5),
                throttled_at: Some(at(18, 13, 5)),
                try_number: 2,
                max_tries: 3,
            }),
        };
        let display = DownloadProgressDisplay::project(&batch).expect("a batch with jobs");
        assert_eq!(
            display.title,
            "Downloading 21 of 38. Waiting for wavlake.com until 18:14:05"
        );
        let detail = display.item_name.expect("the detail names the wait");
        assert_eq!(
            detail,
            "wavlake.com sent HTTP 429 (Too Many Requests) at 18:13:05. The app tries again at 18:14:05. Try 2 of 3."
        );
        assert!(display.a11y_label.contains("Downloading item 21 of 38"));
    }
}
