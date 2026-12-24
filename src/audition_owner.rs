//! Isolated monitor playback without Show publication authority (ADR 0068).

use std::path::{Path, PathBuf};

use anyhow::{ensure, Context, Result};
use rusqlite::Connection;

use crate::library_path::LibraryRelativePath;
use crate::localization::{label, message};
use crate::playback_driver::{ConfiguredPlaybackDriver, PlaybackDriver};

/// A local track resolved through the library read service.
#[derive(Clone, Debug)]
pub struct AuditionTrack {
    pub track_id: i64,
    pub title: String,
    album_id: i64,
    path: PathBuf,
}

/// The stored facts of one audition track. Reading them needs the database lock.
#[derive(Clone, Debug)]
pub struct AuditionSource {
    track_id: i64,
    title: String,
    album_id: i64,
    local_path: LibraryRelativePath,
}

impl AuditionSource {
    /// Reads one library track without changing the database (ADR 0064).
    pub fn read(conn: &Connection, track_id: i64) -> Result<Self> {
        ensure!(
            crate::db::track_row_by_id(conn, track_id)?.is_some_and(|track| track.is_in_library),
            "Audition track is not in the Library."
        );
        let identity = crate::track_identity::local_track_identity(conn, track_id)?;
        Ok(Self {
            track_id,
            title: identity.title,
            album_id: identity.feed_id,
            local_path: identity.local_path,
        })
    }
}

impl AuditionTrack {
    /// Validates the local file of one source. The caller holds no database lock,
    /// because a slow Library folder must not stop the Show watch (ADR 0068).
    pub fn resolve(source: AuditionSource, music_dir: &Path) -> Result<Self> {
        let path = source.local_path.resolve(music_dir);
        let root = music_dir
            .canonicalize()
            .context("Read the audition library folder")?;
        let path = path
            .canonicalize()
            .context("Read the audition audio file")?;
        LibraryRelativePath::from_absolute(&root, &path)?;
        ensure!(path.is_file(), "Audition needs a local audio file.");
        Ok(Self {
            track_id: source.track_id,
            title: source.title,
            album_id: source.album_id,
            path,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum AuditionState {
    #[default]
    Idle,
    Starting,
    Playing,
    Paused,
    Failed(String),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AuditionSnapshot {
    pub generation: u64,
    pub state: AuditionState,
    pub track_id: Option<i64>,
    pub title: Option<String>,
    pub position_ms: u64,
    pub simulation: bool,
}

/// Commands address the monitor owner only.
pub enum AuditionCommand {
    /// One track, or the ordered tracks of one album.
    Start(Vec<AuditionTrack>),
    Pause,
    Resume,
    Seek(u64),
    Stop,
}

/// The owner has no database connection or broadcast resource.
pub struct AuditionOwner<D: PlaybackDriver> {
    driver: D,
    /// Each Start and Stop request takes a new value. A Start that finds a later value
    /// is out of date and does not play (ADR 0068).
    request: u64,
    tracks: Vec<AuditionTrack>,
    index: usize,
    snapshot: AuditionSnapshot,
}

impl<D: PlaybackDriver> AuditionOwner<D> {
    pub fn new(driver: D, simulation: bool) -> Self {
        Self {
            driver,
            request: 0,
            tracks: Vec::new(),
            index: 0,
            snapshot: AuditionSnapshot {
                simulation,
                ..AuditionSnapshot::default()
            },
        }
    }

    /// Records a new Start or Stop request and gives its value.
    pub fn begin_request(&mut self) -> u64 {
        self.request += 1;
        self.request
    }

    /// Runs a Start only when no later Start or Stop request exists.
    pub fn start_if_current(&mut self, request: u64, tracks: Vec<AuditionTrack>) -> Result<bool> {
        if request != self.request {
            return Ok(false);
        }
        self.execute(AuditionCommand::Start(tracks)).map(|()| true)
    }

    pub fn snapshot(&self) -> AuditionSnapshot {
        self.snapshot.clone()
    }

    pub fn execute(&mut self, command: AuditionCommand) -> Result<()> {
        self.snapshot.generation += 1;
        let result = self.apply(command);
        if let Err(error) = &result {
            self.fail(error);
        }
        result
    }

    fn apply(&mut self, command: AuditionCommand) -> Result<()> {
        match command {
            AuditionCommand::Start(tracks) => {
                ensure!(!tracks.is_empty(), label("show-audition-needs-tracks"));
                ensure!(
                    tracks
                        .iter()
                        .all(|track| track.album_id == tracks[0].album_id),
                    label("show-audition-needs-one-album")
                );
                self.request += 1;
                self.driver.stop()?;
                self.tracks = tracks;
                self.index = 0;
                self.load_current()?;
            }
            AuditionCommand::Stop => {
                self.request += 1;
                self.driver.stop()?;
                self.clear();
            }
            AuditionCommand::Pause => {
                ensure!(
                    self.snapshot.state == AuditionState::Playing,
                    label("show-audition-not-playing")
                );
                self.driver.pause(true)?;
                self.snapshot.state = AuditionState::Paused;
            }
            AuditionCommand::Resume => {
                ensure!(
                    self.snapshot.state == AuditionState::Paused,
                    label("show-audition-not-paused")
                );
                self.driver.pause(false)?;
                self.snapshot.state = AuditionState::Playing;
            }
            AuditionCommand::Seek(position) => {
                ensure!(
                    matches!(
                        self.snapshot.state,
                        AuditionState::Playing | AuditionState::Paused
                    ),
                    label("show-audition-no-active-track")
                );
                self.driver.seek(position)?;
                self.snapshot.position_ms = position;
            }
        }
        Ok(())
    }

    fn load_current(&mut self) -> Result<()> {
        let track = &self.tracks[self.index];
        ensure!(track.path.is_file(), label("show-audition-missing-file"));
        self.snapshot.state = AuditionState::Starting;
        self.snapshot.track_id = Some(track.track_id);
        self.snapshot.title = Some(track.title.clone());
        self.snapshot.position_ms = 0;
        self.driver.load(&track.path, 0)
    }

    /// Polls one generation with the owner lock. Earlier snapshots cannot change this owner.
    pub fn poll(&mut self) -> AuditionSnapshot {
        if !matches!(
            self.snapshot.state,
            AuditionState::Starting | AuditionState::Playing | AuditionState::Paused
        ) {
            return self.snapshot();
        }
        let result = self.poll_active();
        if let Err(error) = result {
            self.fail(&error);
        }
        self.snapshot()
    }

    fn poll_active(&mut self) -> Result<()> {
        let status = self.driver.poll()?;
        if let Some(error) = status.error {
            anyhow::bail!("{error}");
        }
        if status.eof && status.end_error {
            anyhow::bail!(label("show-audition-mpv-end-error"));
        }
        if status.eof {
            self.snapshot.generation += 1;
            if self.index + 1 < self.tracks.len() {
                self.index += 1;
                self.load_current()?;
            } else {
                self.driver.stop()?;
                self.clear();
            }
        } else {
            self.snapshot.position_ms = status.position_ms;
            self.snapshot.state = if status.paused {
                AuditionState::Paused
            } else {
                AuditionState::Playing
            };
        }
        Ok(())
    }

    fn clear(&mut self) {
        self.tracks.clear();
        self.index = 0;
        self.snapshot.state = AuditionState::Idle;
        self.snapshot.track_id = None;
        self.snapshot.title = None;
        self.snapshot.position_ms = 0;
    }

    fn fail(&mut self, error: &anyhow::Error) {
        let stop = self.driver.shutdown();
        self.clear();
        self.snapshot.generation += 1;
        let cause = format!("{error:#}");
        self.snapshot.state = AuditionState::Failed(match stop {
            Ok(()) => message("show-audition-failed", &[("cause", cause.into())]),
            Err(error) => message(
                "show-audition-failed-and-stop",
                &[
                    ("cause", cause.into()),
                    ("stop_cause", format!("{error:#}").into()),
                ],
            ),
        });
    }
}

impl AuditionOwner<ConfiguredPlaybackDriver> {
    /// Releases the monitor child before session recovery. No audition state is stored.
    pub(crate) fn shutdown(&mut self) -> Result<()> {
        self.driver.shutdown_for_maintenance()?;
        self.clear();
        self.snapshot.generation += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;
    use crate::playback_driver::{DriverStatus, NullDriver};

    #[derive(Default)]
    struct RecordingDriver {
        calls: Mutex<Vec<String>>,
        status: Mutex<DriverStatus>,
        fail_stop: Mutex<bool>,
    }

    impl PlaybackDriver for RecordingDriver {
        fn load(&self, path: &Path, _: u64) -> Result<()> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("load {}", path.display()));
            *self.status.lock().unwrap() = DriverStatus::default();
            Ok(())
        }
        fn pause(&self, paused: bool) -> Result<()> {
            self.calls.lock().unwrap().push(format!("pause {paused}"));
            self.status.lock().unwrap().paused = paused;
            Ok(())
        }
        fn seek(&self, position: u64) -> Result<()> {
            self.calls.lock().unwrap().push(format!("seek {position}"));
            self.status.lock().unwrap().position_ms = position;
            Ok(())
        }
        fn stop(&self) -> Result<()> {
            self.calls.lock().unwrap().push("stop".into());
            ensure!(!*self.fail_stop.lock().unwrap(), "driver stop failed");
            Ok(())
        }
        fn poll(&self) -> Result<DriverStatus> {
            Ok(self.status.lock().unwrap().clone())
        }
    }

    fn tracks(directory: &Path) -> Vec<AuditionTrack> {
        (1..=2)
            .map(|id| {
                let path = directory.join(format!("{id}.mp3"));
                std::fs::write(&path, b"audio").unwrap();
                AuditionTrack {
                    track_id: id,
                    title: format!("Track {id}"),
                    album_id: 1,
                    path,
                }
            })
            .collect()
    }

    #[test]
    fn adr_0068_audition_commands_and_eof_leave_show_state_and_metadata_unchanged() -> Result<()> {
        let directory = tempfile::tempdir_in("target")?;
        let conn = Connection::open_in_memory()?;
        crate::db::init_schema(&conn)?;
        crate::db::migrate_schema(&conn)?;
        conn.execute("INSERT INTO feeds (id, feed_url, feed_guid, title) VALUES (1, 'https://example.test/feed', 'feed', 'Album')", [])?;
        conn.execute("INSERT INTO tracks (id, feed_id, item_guid, track_title, artist_name, extra_json) VALUES (1, 1, 'one', 'One', 'Artist', '{}')", [])?;
        conn.execute("INSERT INTO tracks (id, feed_id, item_guid, track_title, artist_name, extra_json) VALUES (2, 1, 'two', 'Two', 'Artist', '{}')", [])?;
        for id in 1..=2 {
            let relative = LibraryRelativePath::for_test(&format!("{id}.mp3"));
            crate::db::mark_track_downloaded(&conn, id, &relative, None)?;
        }
        let producer = crate::broadcast::producer::DropFileProducer::new(
            directory.path().join("drop"),
            "fixture",
        )?;
        producer.prepare_directory()?;
        let mut show = crate::playback_owner::PlaybackOwner::new(
            NullDriver::new(),
            crate::playback::DEFAULT_SESSION_ID,
            directory.path(),
        )
        .with_drop_file_producer(Some(producer));
        let tracks = tracks(directory.path());
        for track in &tracks {
            crate::audio_tags::write_id3v24_edits(
                &track.path,
                &[crate::audio_tags::Id3v24Edit {
                    frame_label: "TXXX:Podcast Value Routes".into(),
                    value: "[]".into(),
                }],
            )?;
        }
        show.load_track(&conn, 1, 0)?;
        // The producer owns the filename. Compare all files in its folder.
        let metadata = || -> Result<Vec<(PathBuf, Vec<u8>)>> {
            std::fs::read_dir(directory.path().join("drop"))?
                .map(|entry| {
                    let path = entry?.path();
                    let bytes = std::fs::read(&path)?;
                    Ok((path, bytes))
                })
                .collect()
        };
        let before = metadata()?;
        let writes_before = conn.total_changes();
        assert!(!before.is_empty());
        let mut audition = AuditionOwner::new(RecordingDriver::default(), false);
        audition.execute(AuditionCommand::Start(tracks.clone()))?;
        assert_eq!(audition.snapshot().state, AuditionState::Starting);
        audition.poll();
        assert_eq!(metadata()?, before);
        assert_eq!(conn.total_changes(), writes_before);
        show.load_track(&conn, 2, 0)?;
        assert_eq!(audition.snapshot().state, AuditionState::Playing);
        let show_before = crate::db::playback_session(&conn, crate::playback::DEFAULT_SESSION_ID)?;
        let after_show_change = metadata()?;
        assert_ne!(after_show_change, before);
        let writes_after_show_change = conn.total_changes();
        audition.execute(AuditionCommand::Pause)?;
        audition.execute(AuditionCommand::Seek(1200))?;
        assert_eq!(audition.snapshot().position_ms, 1200);
        audition.execute(AuditionCommand::Resume)?;
        audition.driver.status.lock().unwrap().eof = true;
        assert_eq!(audition.poll().track_id, Some(2));
        audition.driver.status.lock().unwrap().eof = true;
        assert_eq!(audition.poll().state, AuditionState::Idle);
        audition.execute(AuditionCommand::Start(tracks.clone()))?;
        audition.execute(AuditionCommand::Start(vec![tracks[1].clone()]))?;
        audition.driver.status.lock().unwrap().error = Some("output unavailable".into());
        assert!(matches!(audition.poll().state, AuditionState::Failed(_)));
        audition.execute(AuditionCommand::Stop)?;
        assert_eq!(
            format!(
                "{:?}",
                crate::db::playback_session(&conn, crate::playback::DEFAULT_SESSION_ID)?
            ),
            format!("{show_before:?}")
        );
        assert_eq!(metadata()?, after_show_change);
        assert_eq!(conn.total_changes(), writes_after_show_change);
        assert!(!show.driver().snapshot().stopped);
        show.seek(&conn, 3000)?;
        assert_eq!(show.driver().snapshot().position_ms, 3000);
        assert!(audition
            .driver
            .calls
            .lock()
            .unwrap()
            .iter()
            .any(|call| call == "seek 1200"));
        Ok(())
    }

    #[test]
    fn adr_0162_audition_failure_reports_include_the_player_causes() {
        let mut owner = AuditionOwner::new(RecordingDriver::default(), false);
        let cause = anyhow::anyhow!("output unavailable").context("could not load the file");
        owner.fail(&cause);
        assert_eq!(
            owner.snapshot().state,
            AuditionState::Failed(
                "Audition player failed: could not load the file: output unavailable".into(),
            ),
        );

        *owner.driver.fail_stop.lock().unwrap() = true;
        owner.fail(&cause);
        assert_eq!(
            owner.snapshot().state,
            AuditionState::Failed(
                "Audition player failed: could not load the file: output unavailable. Audition could not stop its player: driver stop failed".into(),
            ),
        );
    }

    #[test]
    fn adr_0068_a_file_that_mpv_cannot_play_stops_the_album() -> Result<()> {
        let directory = tempfile::tempdir_in("target")?;
        let mut owner = AuditionOwner::new(RecordingDriver::default(), false);
        owner.execute(AuditionCommand::Start(tracks(directory.path())))?;
        {
            let mut status = owner.driver.status.lock().unwrap();
            status.eof = true;
            status.end_error = true;
        }
        assert!(matches!(owner.poll().state, AuditionState::Failed(_)));
        assert!(owner.tracks.is_empty());
        assert_eq!(
            owner
                .driver
                .calls
                .lock()
                .unwrap()
                .iter()
                .filter(|call| call.starts_with("load"))
                .count(),
            1
        );
        Ok(())
    }

    #[test]
    fn adr_0068_a_start_after_a_later_stop_does_not_play() -> Result<()> {
        let directory = tempfile::tempdir_in("target")?;
        let tracks = tracks(directory.path());
        let mut owner = AuditionOwner::new(RecordingDriver::default(), false);
        let late = owner.begin_request();
        owner.execute(AuditionCommand::Stop)?;
        assert!(!owner.start_if_current(late, tracks.clone())?);
        assert_eq!(owner.snapshot().state, AuditionState::Idle);
        let older = owner.begin_request();
        let newer = owner.begin_request();
        assert!(!owner.start_if_current(older, tracks.clone())?);
        assert!(owner.start_if_current(newer, tracks)?);
        assert_eq!(owner.snapshot().state, AuditionState::Starting);
        Ok(())
    }

    #[test]
    fn adr_0068_missing_next_file_stops_the_album_without_skipping() -> Result<()> {
        let directory = tempfile::tempdir_in("target")?;
        let tracks = tracks(directory.path());
        let mut owner = AuditionOwner::new(RecordingDriver::default(), false);
        owner.execute(AuditionCommand::Start(tracks.clone()))?;
        std::fs::remove_file(&tracks[1].path)?;
        owner.driver.status.lock().unwrap().eof = true;
        assert!(
            matches!(owner.poll().state, AuditionState::Failed(message) if message.contains("missing"))
        );
        assert!(owner.tracks.is_empty());
        assert_eq!(owner.driver.calls.lock().unwrap().last().unwrap(), "stop");
        Ok(())
    }
}
