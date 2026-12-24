//! The download jobs of `LibraryApp` (ADR 0084 Decision 10, packets 022
//! and 027).
//!
//! Each download entry point queues a job here: the action bars, the
//! release page, the track page, the playlist page and the singles group
//! page. [`LibraryApp::pump_downloads`] starts jobs while fewer than
//! [`MAX_IN_FLIGHT`](super::download_queue::MAX_IN_FLIGHT) run. Each job
//! runs through `present_command` on the ADR 0040 command runner. An Index
//! completion sends [`LibraryAppEvent::IndexDownloadFinished`], and
//! `TopApp` updates its open pages in place.
//! [`LibraryApp::stop_queued_downloads`] removes each waiting job. A
//! running job keeps writing its file.

#![warn(clippy::pedantic)]

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, Local};
use gpui::{AnyElement, Context, IntoElement};

use super::app_impl::command_error_detail;
use super::download_queue::{
    DownloadJob, DownloadOutcome, DownloadRefusal, HostTurn, JobIdentity, QueuedJob,
    HOST_BUSY_RECHECK,
};
use super::{LibraryApp, LibraryAppEvent};
use crate::application::commands::download::SubscribeTrack;
use crate::application::commands::feed::{SubscribeFeed, SubscribeFeedResult};
use crate::application::errors::command::CommandError;
use crate::application::queries::search::FetchIndexFeedDetail;
use crate::application::CommandContext;
use crate::db;
use crate::localization::{label, message};
use crate::metadata::TrackContext;
use crate::presentation::delayed_presenter::present_after;
use crate::presentation::present_command;
use crate::subscribe_service::{SubscribeFeedRequest, SubscribeTrackRequest};
use crate::ui::composites::download_status_item;
use crate::view_models::app_events::AppEventOwner;
use crate::view_models::detail_selection::index_track_guid;
use crate::view_models::download_progress::{DownloadProgressDisplay, FeedKey};
use crate::view_models::library::LibraryTrackRowVm;
use crate::view_models::release_page::index_feed_guid;
use crate::view_models::releases_everything::ReleasesDownloadPlan;
use crate::view_models::workspace::{ReleaseKey, TrackKey};
use crate::views::{FeedView, TrackView};

impl LibraryApp {
    /// Queues a download of each Library release of `feed_ids` (ADR 0084
    /// Decision 10).
    pub(crate) fn download_library_feeds(&mut self, feed_ids: &[i64], cx: &mut Context<Self>) {
        let jobs: Vec<_> = feed_ids
            .iter()
            .map(|&feed_id| Ok(self.library_feed_job(feed_id)))
            .collect();
        self.queue_downloads(jobs, cx);
    }

    /// Queues the jobs of `plan`: the Library jobs first, then one Index
    /// release job with no feed for each `MusicIndex` release (packet 016
    /// Required Change 15). Each job reads its feed in its own queue slot.
    /// The Releases action bar and the singles group page use it (packet
    /// 026 Part B).
    pub(crate) fn download_release_plan(
        &mut self,
        plan: ReleasesDownloadPlan,
        cx: &mut Context<Self>,
    ) {
        self.download_library_feeds(&plan.library_feed_ids, cx);
        let index_jobs = plan
            .index_releases
            .into_iter()
            .map(|(feed_guid, title)| index_release_job_by_guid(feed_guid, title))
            .collect();
        self.queue_downloads(index_jobs, cx);
    }

    /// Queues a download of each Library track of `track_ids` (ADR 0084
    /// Decision 10).
    pub(crate) fn download_library_tracks(&mut self, track_ids: &[i64], cx: &mut Context<Self>) {
        let jobs: Vec<_> = track_ids
            .iter()
            .map(|&track_id| self.library_track_job(track_id))
            .collect();
        self.queue_downloads(jobs, cx);
    }

    /// Queues each job of `jobs`, records each refusal in the batch, and
    /// starts the jobs that can start.
    pub(crate) fn queue_downloads(
        &mut self,
        jobs: Vec<Result<QueuedJob, DownloadRefusal>>,
        cx: &mut Context<Self>,
    ) {
        for job in jobs {
            match job {
                // A dropped job is the same job, or a release job of its
                // key, that is queued or in flight already.
                Ok(job) => {
                    self.download_queue.enqueue(job);
                }
                Err(refusal) => self.download_queue.refuse(refusal, chrono::Local::now()),
            }
        }
        self.pump_downloads(cx);
    }

    /// Stops waiting jobs of the item (ADR 0124 Decision 6, Part 1).
    pub(crate) fn stop_item_download(&mut self, identity: &JobIdentity, cx: &mut Context<Self>) {
        self.download_queue
            .stop_item(identity, chrono::Local::now());
        self.pump_downloads(cx);
        cx.notify();
    }

    /// Queues a new track try (ADR 0124 Decision 6).
    pub(crate) fn retry_track_download(&mut self, track_id: i64, cx: &mut Context<Self>) {
        match self.library_track_job(track_id) {
            Ok(job) => {
                self.retry_item_download(job, cx);
                return;
            }
            Err(refusal) => self.download_queue.refuse(refusal, chrono::Local::now()),
        }
        self.pump_downloads(cx);
    }

    /// Starts a new try through the queue (ADR 0124 Decision 6).
    pub(crate) fn retry_item_download(&mut self, job: QueuedJob, cx: &mut Context<Self>) {
        self.download_queue.retry(job);
        self.pump_downloads(cx);
    }

    /// Stops release jobs through their canonical key (ADR 0124 Decision 6).
    pub(crate) fn stop_release_download(
        &mut self,
        key: &crate::view_models::workspace::ReleaseKey,
        cx: &mut Context<Self>,
    ) {
        let key = match key {
            crate::view_models::workspace::ReleaseKey::FeedGuid(guid) => {
                FeedKey::Guid(guid.clone())
            }
            crate::view_models::workspace::ReleaseKey::LibraryFeed(id) => {
                self.library_feed_job(*id).feed_key
            }
        };
        self.stop_item_download(&JobIdentity::Release(key), cx);
    }

    /// `true` while a job of the Library track `track_id` is queued or in
    /// flight.
    pub(crate) fn library_track_download_active(&self, track_id: i64) -> bool {
        self.download_queue
            .activity()
            .track_phase(track_id)
            .is_some()
    }

    /// Starts jobs while fewer than three run, then updates the busy state
    /// of each page.
    pub(crate) fn pump_downloads(&mut self, cx: &mut Context<Self>) {
        // ADR 0101 Decision 7: a failed download has no visible action.
        // It goes to the app event list, with the words of the progress item.
        for failure in self.download_queue.take_new_failures() {
            self.emit_app_event(AppEventOwner::Download, failure.words(), cx);
        }
        while let Some(job) = self.download_queue.start_next() {
            let identity = job.identity.clone();
            self.run_download_job(job, cx);
            self.watch_download_progress(identity, cx);
        }
        self.vm
            .set_download_activity(self.download_queue.activity());
        cx.notify();
    }

    /// Refreshes mounted views from the worker progress (ADR 0124 Decision 6).
    fn watch_download_progress(&mut self, identity: JobIdentity, cx: &mut Context<Self>) {
        let Some(control) = self.download_queue.control(&identity) else {
            return;
        };
        present_after(Duration::from_millis(250), cx, move |this, cx| {
            if this
                .download_queue
                .control(&identity)
                .is_some_and(|current| current.same_job(&control) && !current.is_stopped())
            {
                let activity = this.download_queue.activity();
                if &activity != this.vm.busy_items().download_activity() {
                    this.vm.set_download_activity(activity);
                    cx.notify();
                }
                this.watch_download_progress(identity, cx);
            }
        });
    }

    /// Passes the queue job control through the command (ADR 0124 Decision 6).
    pub(super) fn download_context(&self, identity: &JobIdentity) -> CommandContext {
        let mut context = CommandContext::next();
        context.download = self.download_queue.control(identity);
        context
    }

    /// Asks the queue for the RSS host of the job `identity` before the job
    /// sends its RSS request (ADR 0084 Decision 10 as amended 2026-10-24,
    /// task 039). Gives `true` when the job sends now. Otherwise the job
    /// keeps its slot, and `resume` runs again at its next ask. A stopped
    /// host fails the job.
    pub(super) fn await_host_turn(
        &mut self,
        identity: &JobIdentity,
        feed_url: Option<&str>,
        resume: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> bool {
        if self
            .download_queue
            .control(identity)
            .is_none_or(|control| control.is_stopped())
        {
            self.finish_download(identity, DownloadOutcome::Stopped, cx);
            return false;
        }
        let host = feed_url.and_then(crate::rss::host::feed_host);
        match self
            .download_queue
            .host_turn(identity, host.as_deref(), Local::now())
        {
            HostTurn::Go => true,
            HostTurn::Stopped(reason) => {
                self.finish_download(identity, DownloadOutcome::Failed { error: reason }, cx);
                false
            }
            HostTurn::Busy => {
                self.ask_host_again(identity.clone(), None, resume, cx);
                false
            }
            HostTurn::WaitUntil(until) => {
                self.ask_host_again(identity.clone(), Some(until), resume, cx);
                false
            }
        }
    }

    /// Shows the wait of the queue and asks the host again at `until`. A
    /// busy host (`until` is `None`) is asked after [`HOST_BUSY_RECHECK`].
    /// A job that "Stop queued" removed does not resume.
    fn ask_host_again(
        &mut self,
        identity: JobIdentity,
        until: Option<DateTime<Local>>,
        resume: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.vm
            .set_download_activity(self.download_queue.activity());
        cx.notify();
        let delay = match until {
            Some(until) => (until - Local::now()).to_std().unwrap_or_default(),
            None => HOST_BUSY_RECHECK,
        };
        present_after(delay, cx, move |this, cx| {
            if this.download_queue.is_waiting_for(&identity, until) {
                resume(this, cx);
            }
        });
    }

    /// Records an HTTP 429 of the job `identity` from `host`, then starts the
    /// next jobs. The queue keeps the job for its next try, or it fails the
    /// job (ADR 0084 Decision 10 as amended 2026-10-24, task 039).
    pub(super) fn finish_host_throttled(
        &mut self,
        identity: &JobIdentity,
        job: DownloadJob,
        host: &str,
        retry_after: Option<Duration>,
        cx: &mut Context<Self>,
    ) {
        if self
            .download_queue
            .control(identity)
            .is_some_and(|control| control.is_stopped())
        {
            self.finish_download(identity, DownloadOutcome::Stopped, cx);
            return;
        }
        self.download_queue
            .host_throttled(identity, job, host, retry_after, Local::now());
        self.pump_downloads(cx);
    }

    fn download_outcome(
        &self,
        identity: &JobIdentity,
        outcome: DownloadOutcome,
    ) -> DownloadOutcome {
        if matches!(outcome, DownloadOutcome::Failed { .. })
            && self
                .download_queue
                .control(identity)
                .is_some_and(|control| control.claim_ending().is_err())
        {
            DownloadOutcome::Stopped
        } else {
            outcome
        }
    }

    /// Tells the curator what a release download left out. The download has
    /// no failure, so the progress item does not show it.
    pub(super) fn report_incomplete_release(
        &self,
        title: Option<&str>,
        result: &SubscribeFeedResult,
        cx: &mut Context<Self>,
    ) {
        if let Some(notice) = result.notice() {
            let title = title.unwrap_or_else(|| label("library-release-row-untitled"));
            self.emit_app_event(
                AppEventOwner::Download,
                message(
                    "playlist-download-release-notice",
                    &[("title", title.into()), ("notice", notice.into())],
                ),
                cx,
            );
        }
    }

    /// Records the result of the job `identity` with the time of this
    /// completion, then starts the next jobs.
    pub(super) fn finish_download(
        &mut self,
        identity: &JobIdentity,
        outcome: DownloadOutcome,
        cx: &mut Context<Self>,
    ) {
        let outcome = self.download_outcome(identity, outcome);
        if outcome == DownloadOutcome::Stopped {
            if let JobIdentity::LibraryTrack(id) = identity {
                if let Some(frame) = self.selected_track_frame_mut() {
                    if frame.entity_id == *id {
                        frame.subscription_busy = false;
                    }
                }
            }
            self.start_async_reload_preserving_detail(cx);
        }
        if outcome == DownloadOutcome::Succeeded {
            if let JobIdentity::LibraryTrack(id) = identity {
                if let Some(key) = self.vm.library_track_key(*id) {
                    let feed_key = match key.release {
                        Some(crate::view_models::workspace::ReleaseKey::FeedGuid(guid)) => {
                            Some(FeedKey::Guid(guid))
                        }
                        Some(crate::view_models::workspace::ReleaseKey::LibraryFeed(id)) => {
                            Some(self.library_feed_job(id).feed_key)
                        }
                        None => None,
                    };
                    if let Some(feed_key) = feed_key {
                        self.download_queue
                            .clear_index_track_failure(feed_key, key.item_guid);
                    }
                }
            }
        }
        self.download_queue
            .finish(identity, outcome, chrono::Local::now());
        self.pump_downloads(cx);
    }

    /// The report of a removal of the Library release `feed_id` while a
    /// download of that release is queued or in flight (ADR 0084
    /// Decision 10). `None` when the removal can run.
    pub(super) fn release_removal_refusal(&self, feed_id: i64) -> Option<String> {
        let album = self.album_for_detail_by_feed_id(feed_id);
        let feed_guid = album.as_ref().and_then(|album| album.feed_guid.as_deref());
        let key = self.library_feed_key(feed_id, feed_guid);
        let name = album.as_ref().map_or_else(
            || label("library-release-row-untitled"),
            |album| album.name.as_str(),
        );
        self.download_queue.removal_refusal(&key, name)
    }

    /// The progress item of the download batch, when a batch is open.
    pub(crate) fn download_progress(&self) -> Option<DownloadProgressDisplay> {
        DownloadProgressDisplay::project(&self.download_queue.batch()?)
    }

    /// "Dismiss" of a finished batch. A running batch stays.
    pub(crate) fn dismiss_download_report(&mut self, cx: &mut Context<Self>) {
        if self.download_queue.dismiss() {
            cx.notify();
        }
    }

    /// "Stop queued" removes each job that waits. A running job keeps
    /// writing its file, because a stop during a write leaves a partial
    /// file (ADR 0084 Decision 10, packet 027: the operator decision of
    /// 2026-10-20).
    pub(crate) fn stop_queued_downloads(&mut self, cx: &mut Context<Self>) {
        let stopped = self.download_queue.stop_queued(chrono::Local::now());
        if stopped > 0 {
            self.vm
                .set_download_activity(self.download_queue.activity());
            cx.notify();
        }
    }

    /// Renders the progress item, or an empty element when no batch is
    /// open. `TopApp::render` mounts it on each section.
    pub(crate) fn render_download_status(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let Some(display) = self.download_progress() else {
            return gpui::Empty.into_any_element();
        };
        let stop_queued_entity = cx.entity();
        let dismiss_entity = cx.entity();
        download_status_item(
            display,
            move |_, _, cx| {
                stop_queued_entity.update(cx, LibraryApp::stop_queued_downloads);
            },
            move |_, _, cx| {
                dismiss_entity.update(cx, LibraryApp::dismiss_download_report);
            },
        )
        .into_any_element()
    }

    /// The queue key of a Library release: its feed GUID, then its feed
    /// URL, then its Library feed id.
    fn library_feed_key(&self, feed_id: i64, feed_guid: Option<&str>) -> FeedKey {
        let feed_url = self
            .find_album_by_feed_id(feed_id)
            .and_then(|album| album.feed_url.as_deref());
        FeedKey::new(feed_guid, feed_url, Some(feed_id)).unwrap_or(FeedKey::LibraryFeed(feed_id))
    }

    fn library_feed_job(&self, feed_id: i64) -> QueuedJob {
        let album = self.album_for_detail_by_feed_id(feed_id);
        let feed_guid = album.as_ref().and_then(|album| album.feed_guid.clone());
        let label = album.map_or_else(
            || label("library-release-row-untitled").to_owned(),
            |album| album.name,
        );
        let key = self.library_feed_key(feed_id, feed_guid.as_deref());
        QueuedJob::library_feed(feed_id, key, label)
    }

    fn library_track_job(&self, track_id: i64) -> Result<QueuedJob, DownloadRefusal> {
        let track = match self.conn.lock() {
            Ok(conn) => db::track_row_by_id(&conn, track_id),
            Err(_) => Err(anyhow::anyhow!("The database connection is not available.")),
        };
        let track = match track {
            Ok(Some(track)) => track,
            Ok(None) => {
                return Err(DownloadRefusal {
                    label: message(
                        "library-readiness-track-fallback",
                        &[("id", track_id.to_string().into())],
                    ),
                    reason: label("playlist-download-track-missing").to_owned(),
                })
            }
            Err(error) => {
                return Err(DownloadRefusal {
                    label: message(
                        "library-readiness-track-fallback",
                        &[("id", track_id.to_string().into())],
                    ),
                    reason: message(
                        "playlist-download-track-read-error",
                        &[("cause", format!("{error:#}").into())],
                    ),
                })
            }
        };
        let key = self.library_feed_key(track.feed_id, track.feed_guid.as_deref());
        let label = LibraryTrackRowVm::new(&track, None).display_title();
        Ok(QueuedJob::library_track(track_id, key, label))
    }

    fn run_download_job(&mut self, job: QueuedJob, cx: &mut Context<Self>) {
        let QueuedJob { identity, job, .. } = job;
        match job {
            DownloadJob::LibraryFeed { feed_id } => {
                self.run_library_feed_job(identity, feed_id, cx);
            }
            DownloadJob::LibraryTrack { track_id } => {
                self.run_library_track_job(identity, track_id, cx);
            }
            DownloadJob::IndexTrack {
                feed_guid,
                track_guid,
                context: Some(context),
            } => self.run_index_track_job(identity, feed_guid, track_guid, context, cx),
            DownloadJob::IndexTrack {
                feed_guid: Some(feed_guid),
                track_guid,
                context: None,
            } => self.read_index_track_job(identity, feed_guid, track_guid, cx),
            DownloadJob::IndexTrack {
                feed_guid: None,
                context: None,
                ..
            } => self.finish_download(
                &identity,
                DownloadOutcome::Failed {
                    error: "the app has no feed GUID to read the track from Music Index."
                        .to_owned(),
                },
                cx,
            ),
            DownloadJob::IndexRelease {
                feed_guid,
                feed_url,
                feed: Some(feed),
            } => self.run_index_release_job(identity, feed_guid, feed_url, *feed, cx),
            DownloadJob::IndexRelease {
                feed_guid: Some(feed_guid),
                feed: None,
                ..
            } => self.read_index_release_job(identity, feed_guid, cx),
            DownloadJob::IndexRelease {
                feed_guid: None,
                feed: None,
                ..
            } => self.finish_download(
                &identity,
                DownloadOutcome::Failed {
                    error: "the app has no feed GUID to read the release from Music Index."
                        .to_owned(),
                },
                cx,
            ),
        }
    }

    fn run_index_track_job(
        &mut self,
        identity: JobIdentity,
        feed_guid: Option<String>,
        track_guid: String,
        context: Box<TrackContext>,
        cx: &mut Context<Self>,
    ) {
        let feed_url = context.feed_url().map(str::to_owned);
        let resume_identity = identity.clone();
        let resume_guid = feed_guid.clone();
        let resume_track_guid = track_guid.clone();
        let resume_context = context.clone();
        if !self.await_host_turn(
            &identity,
            feed_url.as_deref(),
            move |this, cx| {
                this.run_index_track_job(
                    resume_identity,
                    resume_guid,
                    resume_track_guid,
                    resume_context,
                    cx,
                );
            },
            cx,
        ) {
            return;
        }
        // ADR 0084 task 034, decision D1: hydrate this track's feed after
        // the download succeeds, so it joins its feed group with no page
        // view.
        let hydrate_feed_guid = feed_guid.clone();
        let finished_job = DownloadJob::IndexTrack {
            feed_guid,
            track_guid,
            context: Some(context.clone()),
        };
        let failed_job = finished_job.clone();
        let retry_job = finished_job.clone();
        let failed_identity = identity.clone();
        let command = SubscribeTrack::new(
            Arc::clone(&self.conn),
            self.application_services.download_manager(),
            SubscribeTrackRequest::SearchTrack {
                track_context: context,
                musicindex_endpoint: self.musicindex_endpoint.clone(),
                mark_feed_subscribed: false,
                return_tag_compare: true,
            },
            "Downloaded track".to_string(),
        );
        present_command(
            &self.command_runner,
            command,
            self.download_context(&identity),
            cx,
            move |this, _result, cx| {
                this.hydrate_album_identity_by_feed_guid(hydrate_feed_guid, cx);
                this.finish_index_download(&identity, finished_job, DownloadOutcome::Succeeded, cx);
            },
            move |this, error, cx| {
                if error == CommandError::Cancelled {
                    this.finish_index_download(
                        &failed_identity,
                        failed_job,
                        DownloadOutcome::Stopped,
                        cx,
                    );
                    return;
                }
                if let CommandError::HostThrottled { host, retry_after } = &error {
                    this.finish_host_throttled(&failed_identity, retry_job, host, *retry_after, cx);
                    return;
                }
                let outcome = DownloadOutcome::Failed {
                    error: command_error_detail(error),
                };
                this.finish_index_download(&failed_identity, failed_job, outcome, cx);
            },
        );
    }

    fn run_index_release_job(
        &mut self,
        identity: JobIdentity,
        feed_guid: Option<String>,
        feed_url: Option<String>,
        feed: crate::api::Feed,
        cx: &mut Context<Self>,
    ) {
        let feed_url = feed_url.or_else(|| feed.feed_url.clone());
        let resume_identity = identity.clone();
        let resume_guid = feed_guid.clone();
        let resume_url = feed_url.clone();
        let resume_feed = feed.clone();
        if !self.await_host_turn(
            &identity,
            feed_url.as_deref(),
            move |this, cx| {
                this.run_index_release_job(
                    resume_identity,
                    resume_guid,
                    resume_url,
                    resume_feed,
                    cx,
                );
            },
            cx,
        ) {
            return;
        }
        // The retry keeps the feed, so the next try reads no MusicIndex again.
        let retry_job = DownloadJob::IndexRelease {
            feed_guid: feed_guid.clone(),
            feed_url: feed_url.clone(),
            feed: Some(Box::new(feed.clone())),
        };
        // ADR 0084 task 034, decision D1: hydrate this release's feed
        // after the download succeeds, so it joins its feed group with
        // no page view. This is the path that downloads a `MusicIndex`
        // single.
        let hydrate_feed_guid = feed_guid.clone();
        let finished_job = DownloadJob::IndexRelease {
            feed_guid,
            feed_url,
            feed: None,
        };
        let failed_job = finished_job.clone();
        let failed_identity = identity.clone();
        let title = feed.title.clone();
        let command = SubscribeFeed::new(
            Arc::clone(&self.conn),
            self.application_services.download_manager(),
            SubscribeFeedRequest {
                feed,
                musicindex_endpoint: self.musicindex_endpoint.clone(),
            },
        );
        present_command(
            &self.command_runner,
            command,
            self.download_context(&identity),
            cx,
            move |this, result, cx| {
                this.report_incomplete_release(title.as_deref(), &result, cx);
                this.hydrate_album_identity_by_feed_guid(hydrate_feed_guid, cx);
                this.finish_index_download(&identity, finished_job, DownloadOutcome::Succeeded, cx);
            },
            move |this, error, cx| {
                if error == CommandError::Cancelled {
                    this.finish_index_download(
                        &failed_identity,
                        failed_job,
                        DownloadOutcome::Stopped,
                        cx,
                    );
                    return;
                }
                if let CommandError::HostThrottled { host, retry_after } = &error {
                    this.finish_host_throttled(&failed_identity, retry_job, host, *retry_after, cx);
                    return;
                }
                let outcome = DownloadOutcome::Failed {
                    error: command_error_detail(error),
                };
                this.finish_index_download(&failed_identity, failed_job, outcome, cx);
            },
        );
    }

    /// An Index release job with no feed: it reads the feed from
    /// `MusicIndex` in its own slot, then downloads it (responsiveness
    /// item 6: the progress item now shows this read).
    fn read_index_release_job(
        &mut self,
        identity: JobIdentity,
        feed_guid: String,
        cx: &mut Context<Self>,
    ) {
        let failed_identity = identity.clone();
        let failed_job = DownloadJob::IndexRelease {
            feed_guid: Some(feed_guid.clone()),
            feed_url: None,
            feed: None,
        };
        let command =
            FetchIndexFeedDetail::new(self.musicindex_endpoint.clone(), feed_guid.clone());
        present_command(
            &self.command_runner,
            command,
            self.download_context(&identity),
            cx,
            move |this, feed, cx| {
                if let Some(title) = feed.title.as_deref() {
                    this.download_queue.rename(&identity, title);
                }
                let feed_url = feed.feed_url.clone();
                let api_feed = api_feed_from_view(&feed);
                this.run_index_release_job(identity, Some(feed_guid), feed_url, api_feed, cx);
            },
            move |this, error, cx| {
                let outcome = DownloadOutcome::Failed {
                    error: format!(
                        "the app could not read the release from Music Index. {}",
                        command_error_detail(error)
                    ),
                };
                this.finish_index_download(&failed_identity, failed_job, outcome, cx);
            },
        );
    }

    /// An Index track job with no context (ADR 0084 packet 010): it reads
    /// the feed of the track from `MusicIndex` in its own slot, finds the
    /// track by its GUID, then downloads it. The progress item shows the
    /// read, the same as for a release job with no feed.
    fn read_index_track_job(
        &mut self,
        identity: JobIdentity,
        feed_guid: String,
        track_guid: String,
        cx: &mut Context<Self>,
    ) {
        let failed_identity = identity.clone();
        let failed_job = DownloadJob::IndexTrack {
            feed_guid: Some(feed_guid.clone()),
            track_guid: track_guid.clone(),
            context: None,
        };
        let missing_job = failed_job.clone();
        let command =
            FetchIndexFeedDetail::new(self.musicindex_endpoint.clone(), feed_guid.clone());
        present_command(
            &self.command_runner,
            command,
            self.download_context(&identity),
            cx,
            move |this, feed, cx| {
                let Some(track) = feed
                    .tracks
                    .iter()
                    .find(|track| index_track_guid(track).as_deref() == Some(track_guid.as_str()))
                else {
                    let outcome = DownloadOutcome::Failed {
                        error: message(
                            "playlist-download-index-track-missing",
                            &[
                                ("release", feed_guid.as_str().into()),
                                ("track", track_guid.as_str().into()),
                            ],
                        ),
                    };
                    this.finish_index_download(&identity, missing_job, outcome, cx);
                    return;
                };
                if let Some(title) = track.title.as_deref() {
                    this.download_queue.rename(&identity, title);
                }
                let context = index_track_context(&feed, track);
                this.run_index_track_job(
                    identity,
                    Some(feed_guid),
                    track_guid,
                    Box::new(context),
                    cx,
                );
            },
            move |this, error, cx| {
                let outcome = DownloadOutcome::Failed {
                    error: format!(
                        "the app could not read the track from Music Index. {}",
                        command_error_detail(error)
                    ),
                };
                this.finish_index_download(&failed_identity, failed_job, outcome, cx);
            },
        );
    }

    /// Records an Index completion, then sends it to `TopApp`, which
    /// updates its open pages in place.
    fn finish_index_download(
        &mut self,
        identity: &JobIdentity,
        job: DownloadJob,
        outcome: DownloadOutcome,
        cx: &mut Context<Self>,
    ) {
        let outcome = self.download_outcome(identity, outcome);
        self.finish_download(identity, outcome.clone(), cx);
        cx.emit(LibraryAppEvent::IndexDownloadFinished { job, outcome });
    }
}

/// The download job of an Index release, from its `FeedView` (ADR 0084
/// Decision 10).
///
/// # Errors
///
/// Refuses a release with no feed GUID and no feed URL.
pub(crate) fn index_release_job(feed: &FeedView) -> Result<QueuedJob, DownloadRefusal> {
    QueuedJob::index_release(
        index_feed_guid(feed),
        feed.feed_url.clone(),
        Some(api_feed_from_view(feed)),
        feed.title
            .clone()
            .unwrap_or_else(|| label("library-release-row-untitled").to_owned()),
    )
}

/// The download job of an Index release that the app reads from
/// `MusicIndex` when the job starts. `title` names the release until the
/// read gives its title.
///
/// # Errors
///
/// Refuses an empty feed GUID.
pub(crate) fn index_release_job_by_guid(
    feed_guid: String,
    title: Option<String>,
) -> Result<QueuedJob, DownloadRefusal> {
    let label = title.unwrap_or_else(|| label("library-release-row-untitled").to_owned());
    QueuedJob::index_release(Some(feed_guid), None, None, label)
}

/// The download job of an Index track that the search found with no feed
/// (ADR 0084 packet 010 decision D10). The job reads the feed in its own
/// slot. `label` names the track until the read gives its title.
///
/// # Errors
///
/// Refuses a key with no feed GUID or no track GUID.
pub(crate) fn index_track_job_by_key(
    key: &TrackKey,
    label: String,
) -> Result<QueuedJob, DownloadRefusal> {
    let feed_guid = match &key.release {
        Some(ReleaseKey::FeedGuid(feed_guid)) => feed_guid.as_str(),
        Some(ReleaseKey::LibraryFeed(_)) | None => "",
    };
    QueuedJob::index_track_by_guid(feed_guid, &key.item_guid, label)
}

/// The download job of an Index track, from its `FeedView` and its
/// `TrackView` (ADR 0084 Decision 10).
///
/// # Errors
///
/// Refuses a track whose feed has no feed GUID and no feed URL.
pub(crate) fn index_track_job(
    feed: &FeedView,
    track: &TrackView,
) -> Result<QueuedJob, DownloadRefusal> {
    let context = index_track_context(feed, track);
    QueuedJob::index_track(
        index_feed_guid(feed),
        feed.feed_url.as_deref(),
        index_track_guid(track).unwrap_or_default(),
        context,
        track
            .title
            .clone()
            .unwrap_or_else(|| label("playlist-download-track-untitled").to_owned()),
    )
}

/// The `MusicIndex` feed of an Index `FeedView`, for a download.
pub(crate) fn api_feed_from_view(feed: &FeedView) -> crate::api::Feed {
    crate::api::Feed {
        feed_guid: index_feed_guid(feed),
        title: feed.title.clone(),
        feed_url: feed.feed_url.clone(),
        release_artist: feed.artist.clone(),
        release_kind: feed.release_kind.clone(),
        release_date: feed.release_date,
        publisher_text: feed.publisher_text.clone(),
        language: feed.language.clone(),
        explicit: feed.explicit,
        episode_count: feed.episode_count,
        description: feed.description.clone(),
        image_url: feed.image_url.clone(),
        tracks: Some(
            feed.tracks
                .iter()
                .map(|track| api_track_from_view(feed, track))
                .collect(),
        ),
        payment_routes: Some(feed.payment_routes.clone()),
        ..crate::api::Feed::default()
    }
}

/// The tag context of an Index track. ADR 0080 Decision 3: the confirmed
/// labels come from the named feeds that the Index `FeedView` holds. The
/// context sends no request.
fn index_track_context(feed: &FeedView, track: &TrackView) -> TrackContext {
    let mut context = TrackContext::new(
        api_track_from_view(feed, track),
        Some(api_feed_from_view(feed)),
    );
    context.confirmed_labels =
        crate::view_models::named_feeds::confirmed_label_titles(&feed.named_feeds);
    context
}

/// The `MusicIndex` track of an Index `TrackView` of `feed`, for a
/// download.
pub(crate) fn api_track_from_view(feed: &FeedView, track: &TrackView) -> crate::api::Track {
    crate::api::Track {
        track_guid: index_track_guid(track),
        feed_guid: track.feed_guid.clone().or_else(|| index_feed_guid(feed)),
        feed_title: track.feed_title.clone().or_else(|| feed.title.clone()),
        title: track.title.clone(),
        duration_secs: track.duration_secs,
        pub_date: track.pub_date,
        track_number: track.track_number,
        explicit: track.explicit,
        description: track.description.clone(),
        enclosure_url: track.audio_url.clone(),
        enclosure_type: track.mime.clone(),
        enclosure_bytes: track.bytes,
        image_url: track.image_url.clone().or_else(|| feed.image_url.clone()),
        // ADR 0075 packet 048: carry the track's own claimed image
        // forward. Never set it from the feed's image (Decision C).
        track_image_url: track.track_image_url.clone(),
        feed_image_url: track.feed_image_url.clone(),
        track_artist: track.artist.clone(),
        release_artist: feed.artist.clone(),
        publisher_text: track.publisher_text.clone(),
        payment_routes: Some(track.payment_routes.clone()),
        ..crate::api::Track::default()
    }
}

#[cfg(test)]
mod adr_0124_tests {
    use super::*;
    use crate::view_models::download_progress::{DownloadPhase, FeedKey};
    use gpui::AppContext as _;

    #[test]
    fn adr_0124_index_stop_matches_add_with_musicindex_ids() {
        use crate::views::{FeedRef, TrackRef};
        let mut feed = crate::views::FeedView {
            tracks: vec![crate::views::TrackView {
                id: Some(TrackRef::Musicindex("track".into())),
                ..crate::views::TrackView::default()
            }],
            ..crate::views::FeedView::default()
        };
        feed.feed_guid = None;
        feed.id = Some(FeedRef::Musicindex("feed".into()));
        let job = crate::library::index_track_job(&feed, &feed.tracks[0]).unwrap();
        let identity = job.identity.clone();
        let mut queue = crate::library::download_queue::DownloadQueue::default();
        queue.enqueue(job);
        let busy = crate::view_models::library::BusyItems::new(
            queue.activity(),
            std::collections::BTreeSet::new(),
        );
        let facts = crate::view_models::release_page::ReleasePageFacts::from_index_feed(feed, None)
            .with_index_track_work(&busy);
        let page = crate::view_models::release_page::release_page_vm(&facts);
        assert_eq!(page.rows[0].download.stop_target, Some(identity));
        assert_eq!(
            page.rows[0].download.shared.as_ref().unwrap().tooltip,
            "Queued"
        );
    }

    #[gpui::test]
    fn adr_0124_m6_library_handler_stops_and_retries_an_item(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::ui::focus_ring::init(cx);
        });
        let scratch = tempfile::tempdir().unwrap();
        let (_library, cx) = cx.add_window_view(|window, cx| {
            let conn = rusqlite::Connection::open_in_memory().unwrap();
            crate::db::init_schema(&conn).unwrap();
            crate::db::migrate_schema(&conn).unwrap();
            let services =
                crate::application::ApplicationServices::local_with_service_adapters().unwrap();
            let _library = cx.new(|cx| {
                let mut library = LibraryApp::new(
                    std::sync::Arc::new(std::sync::Mutex::new(conn)),
                    crate::media::ImageCache::new(scratch.path().join("cache")),
                    "http://127.0.0.1:9".into(),
                    scratch.path().into(),
                    std::sync::Arc::new(services),
                    None,
                    window,
                    cx,
                );
                for id in 1..=3 {
                    library.download_queue.enqueue(QueuedJob::library_feed(
                        id,
                        FeedKey::LibraryFeed(id),
                        "Running".into(),
                    ));
                    library.download_queue.start_next().unwrap();
                }
                let job = QueuedJob::library_track(4, FeedKey::LibraryFeed(4), "Waiting".into());
                library.download_queue.enqueue(job.clone());
                library.stop_item_download(&job.identity, cx);
                assert_eq!(library.download_queue.activity().track_phase(4), None);
                library.retry_item_download(job, cx);
                assert_eq!(
                    library.download_queue.activity().track_phase(4),
                    Some(DownloadPhase::Queued)
                );
                assert_eq!(library.download_queue.batch().unwrap().stopped, 1);
                library
            });
            gpui::Empty
        });
        cx.run_until_parked();
    }
}
