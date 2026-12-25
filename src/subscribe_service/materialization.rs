//! One subscription/materialization path for original work and explicit retry (ADR 0066).
//!
//! ADR 0076 Decision 10: each run builds the tag edits from the stored row,
//! with the projection of the "Update n file(s)" scan. The live request
//! context only finds and fetches the enclosure.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use anyhow::{anyhow, Context, Result};
use rusqlite::Connection;

use super::{DownloadWarning, PreparedTrack, SubscribeTrackOutcome};
use crate::audio_format::AudioFormat;
use crate::audio_tags::write_id3v24_edits;
use crate::config::DownloadConfig;
use crate::db::{self, TrackRow};
use crate::library_path::LibraryRelativePath;
use crate::localization::message;
use crate::metadata::TrackContext;
use crate::metadata_service::{
    id3_edits_for_track_context, with_stored_route_frame, RouteFrameWrite,
};
use crate::track_compare::retained::{stage_existing, RetainedArtifact};
use crate::track_compare::{select_audio_enclosure, SelectedEnclosure};
use musicindex_convert::ConversionOutcome;

/// The class of a materialization failure. The step that fails sets it (ADR 0066 task 014).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FailureClass {
    /// The app could not download the original enclosure.
    Download,
    /// The configured converter could not convert the WAV input.
    Conversion,
    /// A database or file operation failed.
    Storage(StorageOperation),
}

/// The storage operation that failed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StorageOperation {
    Database,
    File,
}

pub(crate) struct Materialization {
    row: TrackRow,
    context: TrackContext,
    music_dir: PathBuf,
    audio_cache_dir: PathBuf,
    enclosure: Option<SelectedEnclosure>,
    prepared: Option<PreparedTrack>,
    binding: Option<RetainedArtifact>,
    failure: Option<FailureClass>,
    pub(super) return_tag_compare: bool,
    pub(super) reconcile_feed: Option<String>,
    control: crate::track_compare::DownloadControl,
    cache_restore: Option<(crate::audio_cache::PreparedMove, i64, PathBuf)>,
}

impl std::fmt::Debug for Materialization {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Materialization")
            .field("track_id", &self.row.id)
            .finish_non_exhaustive()
    }
}

impl Materialization {
    pub(super) fn new(
        row: TrackRow,
        context: TrackContext,
        music_dir: PathBuf,
        audio_cache_dir: PathBuf,
    ) -> Self {
        let enclosure = select_audio_enclosure(&context.track);
        Self {
            row,
            context,
            music_dir,
            audio_cache_dir,
            enclosure,
            prepared: None,
            binding: None,
            failure: None,
            return_tag_compare: false,
            reconcile_feed: None,
            cache_restore: None,
            control: crate::track_compare::DownloadControl::default(),
        }
    }

    pub(crate) fn track_id(&self) -> i64 {
        self.row.id
    }
    pub(crate) fn title(&self) -> String {
        crate::diagnostics::redact_endpoint_details(
            self.context
                .track
                .title
                .as_deref()
                .unwrap_or(&self.row.item_guid),
        )
    }

    /// The class of the failure of the last run, or `None` after a success.
    pub(crate) fn failure(&self) -> Option<FailureClass> {
        self.failure
    }

    /// True when the downloaded or bound input still exists and is valid.
    pub(crate) fn has_retained_input(&self) -> bool {
        self.validate_input().is_ok()
    }

    pub(crate) fn validate_subject(&self, conn: &Connection, cfg: &DownloadConfig) -> Result<()> {
        anyhow::ensure!(
            cfg.music_dir == self.music_dir,
            "music storage changed; start a new download of the intended track"
        );
        let row = db::track_row_by_id(conn, self.row.id)?.context("original track was removed")?;
        anyhow::ensure!(row.item_guid == self.row.item_guid && row.feed_id == self.row.feed_id
            && row.enclosure_url == self.row.enclosure_url && row.local_path == self.row.local_path
            && row.is_in_library == self.row.is_in_library,
            "original track identity or library binding changed; start a new download of the intended track");
        anyhow::ensure!(
            select_audio_enclosure(&self.context.track) == self.enclosure,
            "original enclosure changed"
        );
        Ok(())
    }

    /// ADR 0076 Decision 10: the stored context of the track. The scan
    /// uses the same projection.
    fn stored_context(&self, conn: &Connection) -> Result<TrackContext> {
        let row = db::track_row_by_id(conn, self.row.id)?.context("original track was removed")?;
        crate::feed_service::track_row_to_track_context_with_local_identity(conn, &row)
    }

    pub(crate) fn validate_input(&self) -> Result<()> {
        if let Some(binding) = &self.binding {
            binding.validate()?;
        }
        match &self.prepared {
            Some(PreparedTrack::Downloaded(download)) => download.validate_input(),
            _ if self.binding.is_some() => Ok(()),
            _ => Err(anyhow!("downloaded input is no longer available")),
        }
    }

    pub(crate) fn cleanup(&mut self) -> Result<()> {
        if let Some(PreparedTrack::Downloaded(download)) = &mut self.prepared {
            download.cleanup()?;
        }
        self.prepared = None;
        // ADR 0100 Decision 5: a restore that did not reach its commit puts
        // nothing below `music_dir`.
        if let Some((moved, _, _)) = self.cache_restore.take() {
            crate::audio_cache::undo_put(&[moved]);
        }
        Ok(())
    }

    pub(crate) fn has_owned_staging(&self) -> bool {
        matches!(self.prepared, Some(PreparedTrack::Downloaded(_)))
    }

    /// Runs a queue job with its stop and progress sink (ADR 0124 Decision 6).
    pub(crate) fn run_observed(
        &mut self,
        conn: &Arc<Mutex<Connection>>,
        cfg: &DownloadConfig,
        control: &crate::track_compare::DownloadControl,
    ) -> Result<SubscribeTrackOutcome> {
        control.set_current_track(self.row.id, self.context.track.track_guid.clone());
        self.control = control.clone();
        let result = self.run(conn, cfg, false, false);
        self.control = crate::track_compare::DownloadControl::default();
        if result.is_err() && control.claim_ending().is_err() {
            self.cleanup()?;
            return Err(musicindex_fetch::DownloadError::Stopped.into());
        }
        result
    }

    /// Retry passes retained input explicitly. Source lookup does not run
    /// again. Each run reads the stored values again for its tag edits.
    pub(crate) fn run(
        &mut self,
        conn: &Arc<Mutex<Connection>>,
        cfg: &DownloadConfig,
        retry: bool,
        redownload: bool,
    ) -> Result<SubscribeTrackOutcome> {
        let mut class = FailureClass::Storage(StorageOperation::Database);
        let result = self.run_steps(conn, cfg, retry, redownload, &mut class);
        self.failure = result.as_ref().err().map(|_| class);
        result
    }

    /// Each step sets `class` before it starts, so an error keeps the class of its step.
    fn run_steps(
        &mut self,
        conn: &Arc<Mutex<Connection>>,
        cfg: &DownloadConfig,
        retry: bool,
        redownload: bool,
        class: &mut FailureClass,
    ) -> Result<SubscribeTrackOutcome> {
        self.control.check()?;
        const DATABASE: FailureClass = FailureClass::Storage(StorageOperation::Database);
        const FILE: FailureClass = FailureClass::Storage(StorageOperation::File);
        *class = DATABASE;
        let (stored, edits) = {
            let db = conn.lock().map_err(|_| anyhow!("database lock poisoned"))?;
            self.validate_subject(&db, cfg)?;
            let stored = self.stored_context(&db)?;
            // ADR 0076 Decision 9: the route frame comes from the stored route.
            // The MusicIndex route of the request goes into the database only
            // when the track has no stored route.
            let edits = with_stored_route_frame(
                &db,
                self.row.id,
                self.context.track.payment_routes.as_deref(),
                id3_edits_for_track_context(&stored),
                RouteFrameWrite::Always,
            )?;
            (stored, edits)
        };
        if retry && !redownload {
            // Input that is not available needs a new download.
            *class = FailureClass::Download;
            self.validate_input()?;
        }
        if redownload {
            *class = FILE;
            self.cleanup()?;
            self.binding = None;
            *class = FailureClass::Download;
            self.prepared = Some(PreparedTrack::Downloaded(Box::new(
                crate::track_compare::download_track_observed(
                    cfg,
                    &self.context.track,
                    &self.control,
                )?,
            )));
        } else if let Some(PreparedTrack::Downloaded(download)) = &mut self.prepared {
            *class = FailureClass::Conversion;
            download.retry_conversion(cfg)?;
        } else {
            *class = FailureClass::Download;
            let restored = self.restore_cached_file(conn, cfg)?;
            let existing = restored.or_else(|| {
                self.row
                    .local_path
                    .as_ref()
                    .map(|path| path.resolve(&cfg.music_dir))
            });
            self.prepared = Some(super::prepare_track_for_subscription_observed(
                cfg,
                &self.context.track,
                existing.as_deref(),
                &self.control,
            )?);
            if let Some(PreparedTrack::Existing { path }) = &self.prepared {
                *class = FILE;
                if AudioFormat::detect_from_file(path)? == AudioFormat::Wav {
                    let binding = RetainedArtifact::capture(&cfg.music_dir, path)?;
                    let enclosure = self
                        .enclosure
                        .clone()
                        .context("original track has no supported enclosure")?;
                    let staged = stage_existing(cfg, &binding, enclosure)?;
                    self.binding = Some(binding);
                    self.prepared = Some(PreparedTrack::Downloaded(Box::new(staged)));
                }
            }
        }

        self.control.check()?;
        let prepared = self.prepared.as_ref().expect("prepared materialization");
        let conversion = match prepared {
            PreparedTrack::Existing { .. } => ConversionOutcome::NotRequired,
            PreparedTrack::Downloaded(download) => download.conversion,
        };
        let warning = prepared.format_warning();
        if conversion == ConversionOutcome::WavRetained {
            *class = FILE;
            if self.cache_restore.is_some() {
                // The file is a WAV from the audio cache and has no row in
                // `local_files`. `cleanup` moves nothing: it removes the copy
                // below `music_dir`, and the cache file stays.
                self.binding = None;
                self.cleanup()?;
                *class = FailureClass::Conversion;
                anyhow::bail!("conversion failed; the WAV file stays in the audio cache");
            }
            if let Some(binding) = &self.binding {
                binding.validate()?;
                let path = binding.path().to_path_buf();
                self.cleanup()?;
                return self.outcome(path, &stored, conversion, warning, 0);
            }
            // On retry, a previously materialized file (even now invalid) is never overwritten.
            *class = FailureClass::Conversion;
            anyhow::ensure!(!retry || self.row.local_path.is_none(), "conversion failed; original library file was preserved and downloaded WAV input is retained for another retry");
        }

        let working_path = prepared.working_path().to_path_buf();
        *class = FILE;
        let mut warning = warning;
        // ADR 0080 task 019: a credit that the crate cannot build as a `TMCL`
        // text gives no frame. The download result shows the crate error.
        if conversion != ConversionOutcome::WavRetained {
            let credits = stored
                .track
                .source_contributors
                .as_deref()
                .unwrap_or_default();
            for error in crate::metadata::tmcl_causes(credits) {
                DownloadWarning {
                    view_text: crate::metadata::tmcl_warning(&error),
                    report_text: format!("App wrote no TMCL frame: {error}"),
                }
                .append_to(&mut warning);
            }
        }
        let applied_edits = if conversion == ConversionOutcome::WavRetained {
            0
        } else if retry || self.binding.is_some() {
            // Musicindex ADR 0101 R-TAG-10 item 1: the write runs also with no
            // edit, so that the crate repairs the tag. A bad tag header
            // stays a warning (R-TAG-7 item 5); each other error stops.
            match write_id3v24_edits(&working_path, &edits) {
                Ok(write) => {
                    if let Some(skipped) = super::skipped_tags_warning(&write.skipped) {
                        skipped.append_to(&mut warning);
                    }
                    write.applied
                }
                Err(error) if error.downcast_ref::<crate::audio_tags::BadTag>().is_some() => {
                    super::tag_write_warning(&error).append_to(&mut warning);
                    0
                }
                Err(error) => return Err(error),
            }
        } else {
            let (applied, tag_warning) = super::apply_id3_edits_nonfatal(&working_path, &edits);
            if let Some(tag_warning) = tag_warning {
                tag_warning.append_to(&mut warning);
            }
            applied
        };

        *class = DATABASE;
        let mut db = conn.lock().map_err(|_| anyhow!("database lock poisoned"))?;
        self.validate_subject(&db, cfg)?;
        *class = FILE;
        if let Some(binding) = &self.binding {
            binding.validate()?;
        }
        self.control.claim_ending()?;
        let prepared = self.prepared.as_mut().expect("prepared materialization");
        let path = match prepared {
            PreparedTrack::Existing { path } => path.clone(),
            PreparedTrack::Downloaded(download) => {
                download.promote()?;
                download.path.clone()
            }
        };
        let relative_path = LibraryRelativePath::from_absolute(&cfg.music_dir, &path)?;
        *class = DATABASE;
        let save = (|| -> Result<()> {
            let transaction = db.transaction()?;
            let size = std::fs::metadata(&path)?.len().try_into().ok();
            crate::library_service::mark_track_downloaded(
                &transaction,
                self.row.id,
                &relative_path,
                size,
            )?;
            if let Some(previous) = self
                .row
                .local_path
                .as_ref()
                .filter(|previous| *previous != &relative_path)
            {
                // ADR 0066 replaces this binding inside the same transaction; the original WAV remains a preserved source file.
                db::delete_local_file(&transaction, previous)?;
            }
            if let Some(feed_url) = &self.reconcile_feed {
                db::reconcile_feed_subscription_by_url(&transaction, feed_url)?;
            }
            if let Some((_, cached_id, _)) = &self.cache_restore {
                transaction.execute("DELETE FROM cached_files WHERE id = ?1", [cached_id])?;
            }
            transaction.commit()?;
            Ok(())
        })();
        if let Err(error) = save {
            if let Some((moved, _, _)) = self.cache_restore.take() {
                crate::audio_cache::undo_put(&[moved]);
            }
            *class = FILE;
            if let PreparedTrack::Downloaded(download) = prepared {
                download.undo_promotion(&working_path)?;
            }
            *class = DATABASE;
            return Err(error);
        }
        *class = FILE;
        self.row.local_path = Some(relative_path);
        self.row.is_in_library = true;
        drop(db);
        if let Some((moved, _, cache_root)) = self.cache_restore.take() {
            // The commit is complete. A cache file that stays is an orphan
            // that the subsequent removal replaces.
            if let Err(error) = crate::audio_cache::remove_sources(&[moved], &cache_root) {
                eprintln!("ADR 0100: could not remove a restored cache file: {error:#}");
            }
        }
        self.binding = if conversion == ConversionOutcome::WavRetained {
            Some(RetainedArtifact::capture(&cfg.music_dir, &path)?)
        } else {
            None
        };
        if let Err(error) = self.cleanup() {
            let error = format!("{error:#}");
            DownloadWarning {
                view_text: message("tag-download-staging-release-failed", &[("error", error.as_str().into())]),
                report_text: format!("App saved the track but could not release its staging: {error}. Dismiss retries cleanup of owned staging only."),
            }
            .append_to(&mut warning);
        }
        self.outcome(path, &stored, conversion, warning, applied_edits)
    }

    fn restore_cached_file(
        &mut self,
        conn: &Arc<Mutex<Connection>>,
        cfg: &DownloadConfig,
    ) -> Result<Option<PathBuf>> {
        if let Some((moved, _, _)) = &self.cache_restore {
            // A retry uses the file that the first run put below `music_dir`.
            return Ok(Some(moved.destination().to_path_buf()));
        }
        let cached_rows = {
            let db = conn.lock().map_err(|_| anyhow!("database lock poisoned"))?;
            db::cached_audio_files_for_track(&db, self.row.id)?
        };
        for row in cached_rows {
            let source = row.path.resolve(&self.audio_cache_dir);
            if !source.is_file() {
                let db = conn.lock().map_err(|_| anyhow!("database lock poisoned"))?;
                db::delete_cached_audio_file(&db, &row.path)?;
                continue;
            }
            let moves = crate::audio_cache::put_files(
                &self.audio_cache_dir,
                &cfg.music_dir,
                std::slice::from_ref(&row.path),
                crate::audio_cache::ExistingDestination::Fail,
            )?;
            let Some(moved) = moves.into_iter().next() else {
                continue;
            };
            self.cache_restore = Some((moved, row.id, self.audio_cache_dir.clone()));
            return Ok(Some(row.path.resolve(&cfg.music_dir)));
        }
        Ok(None)
    }

    /// The tag comparison reads the stored context, so that it compares the
    /// file with the values that the run wrote.
    fn outcome(
        &self,
        path: PathBuf,
        stored: &TrackContext,
        conversion: ConversionOutcome,
        mut format_warning: Option<DownloadWarning>,
        applied_edits: usize,
    ) -> Result<SubscribeTrackOutcome> {
        let compare = if self.return_tag_compare {
            match super::compare_downloaded_track_path(&path, stored) {
                Ok(compare) => Some(compare),
                Err(error) => {
                    let error = format!("{error:#}");
                    let view_text = message(
                        "tag-download-tag-comparison-failed",
                        &[("error", error.as_str().into())],
                    );
                    let report_text = format!(
                        "App saved the track but could not read its tag comparison: {error}"
                    );
                    DownloadWarning {
                        view_text: crate::diagnostics::redact_endpoint_details(&view_text),
                        report_text: crate::diagnostics::redact_endpoint_details(&report_text),
                    }
                    .append_to(&mut format_warning);
                    None
                }
            }
        } else {
            None
        };
        let (format_warning, format_warning_report) = format_warning
            .map(|warning| (warning.view_text, warning.report_text))
            .unzip();
        Ok(SubscribeTrackOutcome {
            relative_path: Some(LibraryRelativePath::from_absolute(&self.music_dir, &path)?),
            path,
            format_warning,
            format_warning_report,
            conversion,
            applied_edits,
            marked_downloaded: true,
            compare,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio_tags::Id3v24Edit;
    use std::fs;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    fn fixture() -> (
        tempfile::TempDir,
        DownloadConfig,
        Arc<Mutex<Connection>>,
        Materialization,
    ) {
        let temp = tempfile::tempdir().unwrap();
        let cfg = crate::config::ConfigSnapshot::from_bytes(
            Path::new("test.toml"),
            format!("music_dir = {:?}\nflac_path = false\n", temp.path()).into_bytes(),
        )
        .unwrap()
        .downloads()
        .unwrap();
        let conn = Connection::open_in_memory().unwrap();
        db::init_schema(&conn).unwrap();
        db::migrate_schema(&conn).unwrap();
        conn.execute("INSERT INTO feeds (id, feed_url, title) VALUES (1, 'https://example.test/rss', 'Feed')", []).unwrap();
        conn.execute("INSERT INTO tracks (id, feed_id, item_guid, track_title, enclosure_url, enclosure_type, is_in_library) VALUES (1, 1, 'original', 'Original', 'https://example.test/original.wav', 'audio/wav', 1)", []).unwrap();
        conn.execute(
            "INSERT INTO local_files (path, track_id) VALUES ('original.wav', 1)",
            [],
        )
        .unwrap();
        fs::write(temp.path().join("original.wav"), b"RIFF\x24\0\0\0WAVEfmt ").unwrap();
        let row = db::track_row_by_id(&conn, 1).unwrap().unwrap();
        let context = TrackContext::new(super::super::track_row_to_api_track(&row), None);
        let operation = Materialization::new(
            row,
            context,
            cfg.music_dir.clone(),
            temp.path().join("audio"),
        );
        (temp, cfg, Arc::new(Mutex::new(conn)), operation)
    }

    #[test]
    fn adr_0124_stop_before_ending_discards_staging_without_publication() {
        let (temp, cfg, conn, mut operation) = fixture();
        let binding =
            RetainedArtifact::capture(&cfg.music_dir, &temp.path().join("original.wav")).unwrap();
        let download =
            stage_existing(&cfg, &binding, operation.enclosure.clone().unwrap()).unwrap();
        let staged = download.path.clone();
        operation.prepared = Some(PreparedTrack::Downloaded(Box::new(download)));
        {
            let db = conn.lock().unwrap();
            db.execute("DELETE FROM local_files", []).unwrap();
            db.execute("UPDATE tracks SET is_in_library = 0", [])
                .unwrap();
            operation.row = db::track_row_by_id(&db, 1).unwrap().unwrap();
        }
        let control = crate::track_compare::DownloadControl::default();
        assert!(control.stop());
        assert!(control.claim_ending().is_err());
        let error = operation
            .run_observed(&conn, &cfg, &control)
            .err()
            .expect("stopped materialization");
        assert!(crate::track_compare::download_stopped(&error));
        assert!(!staged.exists());
        assert!(temp.path().join("original.wav").exists());
        assert!(!operation.has_owned_staging());
        let db = conn.lock().unwrap();
        let row = db::track_row_by_id(&db, 1).unwrap().unwrap();
        assert!(!row.is_in_library);
        assert!(row.local_path.is_none());
    }

    #[test]
    fn adr_0124_release_stop_keeps_the_published_track_of_three() {
        let (temp, cfg, conn, mut operation) = fixture();
        fs::write(
            temp.path().join("original.wav"),
            include_bytes!("../../docs/runbooks/fixtures/conversion.flac"),
        )
        .unwrap();
        let control = crate::track_compare::DownloadControl::default();
        control.set_more_tracks(true);
        let outcome = operation.run_observed(&conn, &cfg, &control).unwrap();
        assert!(outcome.marked_downloaded);
        assert!(control.stop());
        assert!(crate::track_compare::download_stopped(
            &control.finish_track().unwrap_err()
        ));
        assert!(control.claim_ending().is_err());
        let db = conn.lock().unwrap();
        assert!(db::track_row_by_id(&db, 1).unwrap().unwrap().is_in_library);
        assert!(outcome.path.exists());
    }

    #[test]
    fn adr_0124_m8_stopped_materialization_records_no_download() {
        let (_temp, cfg, conn, mut operation) = fixture();
        {
            let db = conn.lock().unwrap();
            db.execute("DELETE FROM local_files", []).unwrap();
            db.execute("UPDATE tracks SET is_in_library = 0", [])
                .unwrap();
            operation.row = db::track_row_by_id(&db, 1).unwrap().unwrap();
        }
        let control = crate::track_compare::DownloadControl::default();
        control.stop();
        let error = operation
            .run_observed(&conn, &cfg, &control)
            .err()
            .expect("stopped materialization");
        assert!(crate::track_compare::download_stopped(&error));
        let db = conn.lock().unwrap();
        let row = db::track_row_by_id(&db, 1).unwrap().unwrap();
        assert!(!row.is_in_library);
        assert!(row.local_path.is_none());
        assert!(!operation.has_owned_staging());
    }

    #[test]
    fn adr_0100_cached_download_restores_file_without_network() -> Result<()> {
        let (temp, mut cfg, conn, mut operation) = fixture();
        let relative = LibraryRelativePath::from_stored("original.wav")?;
        let cache_root = temp.path().join("audio");
        let cache_file = relative.resolve(&cache_root);
        fs::create_dir_all(cache_file.parent().unwrap())?;
        let audio = include_bytes!("../../docs/runbooks/fixtures/conversion.flac");
        fs::write(&cache_file, audio)?;
        fs::remove_file(temp.path().join("original.wav"))?;
        {
            let db = conn.lock().unwrap();
            db.execute("UPDATE tracks SET is_in_library = 0, enclosure_type = 'audio/flac', enclosure_url = 'http://127.0.0.1:9/no-request.flac' WHERE id = 1", [])?;
            db.execute("DELETE FROM local_files WHERE track_id = 1", [])?;
            db.execute(
                "INSERT INTO cached_files (path, track_id) VALUES ('original.wav', 1)",
                [],
            )?;
        }
        operation.row.local_path = None;
        operation.row.is_in_library = false;
        operation.row.enclosure_url = Some("http://127.0.0.1:9/no-request.flac".into());
        operation.context.track.enclosure_url = Some("http://127.0.0.1:9/no-request.flac".into());
        operation.enclosure =
            crate::track_compare::select_audio_enclosure(&operation.context.track);
        cfg.music_dir = temp.path().to_path_buf();

        let outcome = operation.run(&conn, &cfg, false, false)?;

        assert_eq!(fs::read(temp.path().join("original.wav"))?, audio);
        assert!(
            !cache_file.exists(),
            "ADR 0100 removes the cache source after commit"
        );
        let db = conn.lock().unwrap();
        assert_eq!(
            db.query_row(
                "SELECT count(*) FROM local_files WHERE track_id = 1",
                [],
                |row| row.get::<_, i64>(0)
            )?,
            1
        );
        assert_eq!(
            db.query_row(
                "SELECT count(*) FROM cached_files WHERE track_id = 1",
                [],
                |row| row.get::<_, i64>(0)
            )?,
            0
        );
        assert!(outcome.marked_downloaded);
        Ok(())
    }

    #[test]
    fn adr_0100_missing_cache_file_deletes_row_and_uses_network() -> Result<()> {
        use std::io::{Read, Write};

        use std::thread;

        let (temp, cfg, conn, mut operation) = fixture();
        let listener = crate::test_ports::fresh_local_listener()?;
        let url = format!("http://{}/audio.flac", listener.local_addr()?);
        let audio = include_bytes!("../../docs/runbooks/fixtures/conversion.flac").to_vec();
        let response_audio = audio.clone();
        let worker = thread::spawn(move || -> std::io::Result<()> {
            let (mut stream, _) = listener.accept()?;
            let mut request = [0; 2048];
            assert!(
                stream.read(&mut request)? > 0,
                "ADR 0100 network path receives a request"
            );
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                response_audio.len()
            )?;
            stream.write_all(&response_audio)
        });
        {
            let db = conn.lock().unwrap();
            db.execute("UPDATE tracks SET is_in_library = 0, enclosure_type = 'audio/flac', enclosure_url = ?1 WHERE id = 1", [&url])?;
            db.execute("DELETE FROM local_files WHERE track_id = 1", [])?;
            db.execute(
                "INSERT INTO cached_files (path, track_id) VALUES ('original.wav', 1)",
                [],
            )?;
        }
        operation.row.local_path = None;
        operation.row.is_in_library = false;
        operation.row.enclosure_url = Some(url.clone());
        operation.context.track.enclosure_url = Some(url);
        operation.enclosure =
            crate::track_compare::select_audio_enclosure(&operation.context.track);
        fs::remove_file(temp.path().join("original.wav"))?;

        let outcome = operation.run(&conn, &cfg, false, false)?;
        worker.join().unwrap()?;

        assert!(
            outcome.marked_downloaded,
            "ADR 0100 downloads after it finds a lost cache file"
        );
        let db = conn.lock().unwrap();
        assert_eq!(
            db.query_row(
                "SELECT count(*) FROM cached_files WHERE track_id = 1",
                [],
                |row| row.get::<_, i64>(0)
            )?,
            0
        );
        Ok(())
    }

    #[cfg(unix)]
    fn converter(directory: &Path) -> PathBuf {
        let binary = directory.join("flac-stub");
        // Real 80-sample silent FLAC, encoded once; tests need no installed encoder.
        let flac = include_bytes!("../../docs/runbooks/fixtures/conversion.flac");
        fs::write(directory.join("encoded.flac"), flac).unwrap();
        fs::write(&binary, format!("#!/bin/sh\n[ \"$1\" = --version ] && exit 0\nwhile [ \"$1\" != -o ]; do shift; done\nshift\n/bin/cp '{}' \"$1\"\n", directory.join("encoded.flac").display())).unwrap();
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o700)).unwrap();
        binary
    }

    #[test]
    #[cfg(unix)]
    fn adr_0075_rss_materialization_retry_retains_the_original_observation() {
        use std::io::{Read, Write};

        use std::thread;
        use std::time::Duration;

        let (temp, mut cfg, conn, operation) = fixture();
        let listener = crate::test_ports::fresh_local_listener().unwrap();
        let url = format!("http://{}/rss", listener.local_addr().unwrap());
        let xml = b"<rss xmlns:podcast=\"https://podcastindex.org/namespace/1.0\"><channel><item><guid>original</guid><podcast:txt purpose=\"nostr\">retained rejected evidence</podcast:txt></item></channel></rss>";
        let worker = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let mut request = [0; 4096];
            assert!(stream.read(&mut request).unwrap() > 0);
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                xml.len()
            )
            .unwrap();
            stream.write_all(xml).unwrap();
        });
        let mut context = operation.context;
        crate::rss::enrich_track_from_feed_rss(&mut context, &url).unwrap();
        worker.join().unwrap();
        let observation = Arc::clone(context.rss_observation.as_ref().unwrap());
        let mut operation = Materialization::new(
            operation.row,
            context,
            operation.music_dir,
            operation.audio_cache_dir,
        );
        let first = operation.run(&conn, &cfg, false, false).unwrap();
        assert_eq!(first.conversion, ConversionOutcome::WavRetained);
        cfg.flac_path = Ok(Some(converter(temp.path())));
        let retried = operation.run(&conn, &cfg, true, false).unwrap();
        assert_eq!(retried.conversion, ConversionOutcome::Flac);
        let retained = operation.context.rss_observation.as_ref().unwrap();
        assert!(Arc::ptr_eq(&observation, retained));
        assert!(Arc::ptr_eq(
            &observation.response_bytes,
            &retained.response_bytes
        ));
        assert_eq!(retained.response_bytes.as_ref(), xml);
        assert_eq!(
            retained.txt_evidence[0].direct_text.as_deref(),
            Some("retained rejected evidence")
        );
        assert!(operation.context.track.source_ids.is_none());
    }

    #[test]
    #[cfg(unix)]
    fn adr_0066_conversion_retry_keeps_edits_one_binding_and_original_wav() {
        let (temp, mut cfg, conn, mut operation) = fixture();
        let original = fs::read(temp.path().join("original.wav")).unwrap();
        let first = operation.run(&conn, &cfg, false, false).unwrap();
        assert_eq!(first.conversion, ConversionOutcome::WavRetained);
        assert_eq!(first.applied_edits, 0);
        operation.validate_input().unwrap();
        cfg.flac_path = Ok(Some(converter(temp.path())));
        let result = operation.run(&conn, &cfg, true, false).unwrap();
        assert_eq!(result.conversion, ConversionOutcome::Flac);
        assert!(result.applied_edits > 0);
        assert_eq!(
            crate::audio_tags::read_audio_tags(&result.path)
                .unwrap()
                .title
                .as_deref(),
            Some("Original")
        );
        assert_eq!(
            fs::read(temp.path().join("original.wav")).unwrap(),
            original
        );
        let db = conn.lock().unwrap();
        assert_eq!(db::library_tracks(&db).unwrap().len(), 1);
        assert_eq!(
            db::track_row_by_id(&db, 1)
                .unwrap()
                .unwrap()
                .local_path
                .unwrap()
                .as_stored(),
            "original.flac"
        );
        assert!(fs::read_dir(temp.path().join(".hitit-staging"))
            .unwrap()
            .next()
            .is_none());
        assert!(operation.validate_input().is_err());
    }

    #[test]
    fn adr_0066_conversion_retry_rejects_changed_binding_context_and_input() {
        let (temp, cfg, conn, mut operation) = fixture();
        operation.run(&conn, &cfg, false, false).unwrap();
        let mut moved = cfg.clone();
        moved.music_dir = temp.path().join("elsewhere");
        assert!(operation
            .run(&conn, &moved, true, false)
            .err()
            .unwrap()
            .to_string()
            .contains("storage changed"));
        fs::write(temp.path().join("original.wav"), b"RIFF\x24\0\0\0WAVEbad!").unwrap();
        assert!(operation.validate_input().is_err());
        assert!(operation.run(&conn, &cfg, true, false).is_err());
        conn.lock()
            .unwrap()
            .execute("UPDATE tracks SET item_guid = 'different' WHERE id = 1", [])
            .unwrap();
        assert!(operation
            .run(&conn, &cfg, true, true)
            .err()
            .unwrap()
            .to_string()
            .contains("identity or library binding changed"));
    }

    #[test]
    #[cfg(unix)]
    fn adr_0066_failed_replacement_keeps_file_binding_and_retained_staging() {
        let (temp, mut cfg, conn, mut operation) = fixture();
        operation.run(&conn, &cfg, false, false).unwrap();
        cfg.flac_path = Ok(Some(converter(temp.path())));
        fs::write(
            temp.path().join("original.flac"),
            b"unrelated existing music",
        )
        .unwrap();
        assert!(operation
            .run(&conn, &cfg, true, false)
            .err()
            .unwrap()
            .to_string()
            .contains("existing destination"));
        operation.validate_input().unwrap();
        assert_eq!(
            fs::read(temp.path().join("original.flac")).unwrap(),
            b"unrelated existing music"
        );
        assert_eq!(
            db::track_row_by_id(&conn.lock().unwrap(), 1)
                .unwrap()
                .unwrap()
                .local_path
                .unwrap()
                .as_stored(),
            "original.wav"
        );
        operation.cleanup().unwrap();
        assert!(temp.path().join("original.wav").exists());
        assert!(temp.path().join("original.flac").exists());
    }

    #[test]
    #[cfg(unix)]
    fn adr_0066_database_rejection_restores_staging_and_original_binding() {
        let (temp, mut cfg, conn, mut operation) = fixture();
        operation.run(&conn, &cfg, false, false).unwrap();
        cfg.flac_path = Ok(Some(converter(temp.path())));
        conn.lock().unwrap().execute_batch("CREATE TRIGGER reject_binding BEFORE INSERT ON local_files BEGIN SELECT RAISE(FAIL, 'fixture write denied'); END;").unwrap();
        assert!(operation.run(&conn, &cfg, true, false).is_err());
        assert!(!temp.path().join("original.flac").exists());
        assert!(temp.path().join("original.wav").exists());
        operation.validate_input().unwrap();
        assert_eq!(
            db::track_row_by_id(&conn.lock().unwrap(), 1)
                .unwrap()
                .unwrap()
                .local_path
                .unwrap()
                .as_stored(),
            "original.wav"
        );
    }

    /// R3-03 (download write): the download writes the stored route. The
    /// MusicIndex route of the download context differs, and the file does
    /// not get it.
    #[test]
    fn adr_0076_route_readiness_download_writes_the_stored_route() {
        use crate::api::PaymentRoute;
        use crate::metadata::{audio_tags_value_routes, parse_value_routes};

        let route = |name: &str| PaymentRoute {
            recipient_name: Some(name.into()),
            route_type: Some("node".into()),
            split: Some(100.0),
            fee: Some(false),
            address: Some("03abcdef".into()),
            ..PaymentRoute::default()
        };
        let (temp, cfg, conn, _operation) = fixture();
        let path = temp.path().join("song.mp3");
        fs::write(&path, b"not really an mp3").unwrap();
        write_id3v24_edits(
            &path,
            &[Id3v24Edit {
                frame_label: "TIT2".into(),
                value: "Song".into(),
            }],
        )
        .unwrap();
        let row = {
            let db = conn.lock().unwrap();
            db.execute(
                "INSERT INTO tracks (id, feed_id, item_guid, track_title, enclosure_url, enclosure_type, is_in_library, payment_routes_json)
                 VALUES (2, 1, 'song', 'Song', 'https://example.test/song.mp3', 'audio/mpeg', 1, ?1)",
                [serde_json::to_string(&[route("Stored")]).unwrap()],
            )
            .unwrap();
            db.execute(
                "INSERT INTO local_files (path, track_id) VALUES ('song.mp3', 2)",
                [],
            )
            .unwrap();
            db::track_row_by_id(&db, 2).unwrap().unwrap()
        };
        let mut api_track = super::super::track_row_to_api_track(&row);
        api_track.payment_routes = Some(vec![route("MusicIndex")]);
        let context = TrackContext::new(api_track, None);

        let mut operation = Materialization::new(
            row,
            context,
            cfg.music_dir.clone(),
            temp.path().join("audio"),
        );
        let outcome = operation.run(&conn, &cfg, false, false).unwrap();

        let tags = crate::audio_tags::read_audio_tags(&outcome.path).unwrap();
        let names = parse_value_routes(audio_tags_value_routes(&tags).unwrap())
            .unwrap()
            .into_iter()
            .map(|route| route.recipient_name)
            .collect::<Vec<_>>();
        assert_eq!(names, vec![Some("Stored".to_owned())]);
    }

    /// R76-9-04: a retained conversion retry writes the stored edits. The
    /// stored title changes after the first run, and the retry writes the
    /// new stored value. The next scan gives no changed frame.
    #[test]
    #[cfg(unix)]
    fn adr_0076_download_stored_values_r76_9_04_retry_writes_stored_edits() {
        let (temp, mut cfg, conn, mut operation) = fixture();
        let first = operation.run(&conn, &cfg, false, false).unwrap();
        assert_eq!(first.conversion, ConversionOutcome::WavRetained);
        conn.lock()
            .unwrap()
            .execute(
                "UPDATE tracks SET track_title = 'Stored title' WHERE id = 1",
                [],
            )
            .unwrap();
        cfg.flac_path = Ok(Some(converter(temp.path())));

        let retried = operation.run(&conn, &cfg, true, false).unwrap();

        assert_eq!(retried.conversion, ConversionOutcome::Flac);
        let db = conn.lock().unwrap();
        let row = db::track_row_by_id(&db, 1).unwrap().unwrap();
        let context =
            crate::feed_service::track_row_to_track_context_with_local_identity(&db, &row).unwrap();
        let expected = id3_edits_for_track_context(&context);
        assert_eq!(retried.applied_edits, expected.len());
        assert_eq!(
            crate::audio_tags::read_audio_tags(&retried.path)
                .unwrap()
                .title
                .as_deref(),
            Some("Stored title")
        );
        let scan =
            crate::application::queries::tag_update::scan_tag_updates(&db, temp.path()).unwrap();
        assert_eq!(
            scan.count(),
            0,
            "the retry must write the stored edits: {:?}",
            scan.files
        );
    }

    /// R80-4-04: a download whose tag write fails saves the track. The
    /// result carries the tag-write warning, and the run is no failure. The
    /// fixture file starts like a FLAC file, but its tags cannot be read.
    #[test]
    fn adr_0080_old_itunes_frames_failed_tag_write_is_a_download_warning() {
        let (temp, cfg, conn, _operation) = fixture();
        let path = temp.path().join("song.flac");
        fs::write(&path, b"fLaCnot a real stream").unwrap();
        let row = {
            let db = conn.lock().unwrap();
            db.execute(
                "INSERT INTO tracks (id, feed_id, item_guid, track_title, enclosure_url, enclosure_type, is_in_library)
                 VALUES (2, 1, 'song', 'Song', 'https://example.test/song.flac', 'audio/flac', 1)",
                [],
            )
            .unwrap();
            db.execute(
                "INSERT INTO local_files (path, track_id) VALUES ('song.flac', 2)",
                [],
            )
            .unwrap();
            db::track_row_by_id(&db, 2).unwrap().unwrap()
        };
        let context = TrackContext::new(super::super::track_row_to_api_track(&row), None);
        let mut operation = Materialization::new(
            row,
            context,
            cfg.music_dir.clone(),
            temp.path().join("audio"),
        );

        let outcome = operation.run(&conn, &cfg, false, false).unwrap();

        assert!(outcome.marked_downloaded);
        assert_eq!(outcome.applied_edits, 0);
        let warning = outcome.format_warning.as_deref().unwrap_or_default();
        assert!(
            warning.starts_with("App saved the track but could not write its tags: "),
            "{warning}"
        );
        assert_eq!(fs::read(&path).unwrap(), b"fLaCnot a real stream");
        assert_eq!(
            db::track_row_by_id(&conn.lock().unwrap(), 2)
                .unwrap()
                .unwrap()
                .local_path
                .unwrap()
                .as_stored(),
            "song.flac"
        );
    }
}
