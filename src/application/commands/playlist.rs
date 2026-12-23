//! Playlist command family.

use std::sync::{Arc, Mutex};

use rusqlite::Connection;

use crate::api::Client;
use crate::application::command_bus::{ApplicationCommand, CommandOutcome, CommandResult};
use crate::application::command_context::CommandContext;
use crate::application::errors::command::CommandError;
use crate::application::events::library::LibraryEvent;
use crate::application::events::playlist::PlaylistEvent;
use crate::application::events::ApplicationEvent;
use crate::application::request_profiles::INDEX_PUBLIC_PLAYLIST_DETAIL;
use crate::config::MusicIndexEndpoint;
use crate::db::removal_undo::{self, RemovedRows, UndoResult};
use crate::public_playlist_copy::{self, CopyError, CopyOutcome};
use crate::runtime::{PlaylistRssCheckHandle, RssCheckTrigger};
use crate::{db, playlist_service};

type SharedConnection = Arc<Mutex<Connection>>;

pub(crate) const fn cue_load_rss_check_trigger(
    loaded: bool,
) -> Option<crate::runtime::RssCheckTrigger> {
    if loaded {
        Some(crate::runtime::RssCheckTrigger::CueLoad)
    } else {
        None
    }
}

/// Loads a playlist into the stored Show cue without starting playback.
#[derive(Clone, Debug)]
pub struct LoadShowCue {
    conn: SharedConnection,
    playlist_id: i64,
    loaded_at_us: i64,
}

impl LoadShowCue {
    #[must_use]
    pub fn new(conn: SharedConnection, playlist_id: i64, loaded_at_us: i64) -> Self {
        Self {
            conn,
            playlist_id,
            loaded_at_us,
        }
    }
}

impl ApplicationCommand for LoadShowCue {
    type Output = bool;

    fn execute(self, _context: &CommandContext) -> CommandResult<Self::Output> {
        let mut conn = self.conn.lock().map_err(|_| poisoned_lock())?;
        let loaded = db::load_show_cue(&mut conn, self.playlist_id, self.loaded_at_us, false)
            .map_err(|error| CommandError::Playlist(error.to_string()))?;
        Ok(CommandOutcome::without_events(loaded))
    }
}

/// Replaces the stored Show cue with a playlist snapshot.
#[derive(Clone, Debug)]
pub struct ReplaceShowCue(LoadShowCue);

impl ReplaceShowCue {
    #[must_use]
    pub fn new(conn: SharedConnection, playlist_id: i64, loaded_at_us: i64) -> Self {
        Self(LoadShowCue::new(conn, playlist_id, loaded_at_us))
    }
}

impl ApplicationCommand for ReplaceShowCue {
    type Output = bool;

    fn execute(self, _context: &CommandContext) -> CommandResult<Self::Output> {
        let command = self.0;
        let mut conn = command.conn.lock().map_err(|_| poisoned_lock())?;
        let loaded = db::load_show_cue(&mut conn, command.playlist_id, command.loaded_at_us, true)
            .map_err(|error| CommandError::Playlist(error.to_string()))?;
        Ok(CommandOutcome::without_events(loaded))
    }
}

/// Clears the stored Show cue while Show playback is stopped.
#[derive(Clone, Debug)]
pub struct ClearShowCue {
    conn: SharedConnection,
}

impl ClearShowCue {
    #[must_use]
    pub fn new(conn: SharedConnection) -> Self {
        Self { conn }
    }
}

impl ApplicationCommand for ClearShowCue {
    type Output = ();

    fn execute(self, _context: &CommandContext) -> CommandResult<Self::Output> {
        let mut conn = self.conn.lock().map_err(|_| poisoned_lock())?;
        db::clear_show_cue(&mut conn).map_err(|error| CommandError::Playlist(error.to_string()))?;
        Ok(CommandOutcome::without_events(()))
    }
}

/// Command result for creating a playlist.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CreatePlaylistResult {
    playlist_id: i64,
}

impl CreatePlaylistResult {
    /// Creates a result for a newly-created playlist.
    #[must_use]
    pub const fn new(playlist_id: i64) -> Self {
        Self { playlist_id }
    }

    /// Returns the new playlist id.
    #[must_use]
    pub const fn playlist_id(self) -> i64 {
        self.playlist_id
    }
}

/// Command result for appending existing tracks to a playlist.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AppendTracksToPlaylistResult {
    appended: usize,
}

impl AppendTracksToPlaylistResult {
    /// Creates an append result.
    #[must_use]
    pub const fn new(appended: usize) -> Self {
        Self { appended }
    }

    /// Returns how many tracks were appended.
    #[must_use]
    pub const fn appended(self) -> usize {
        self.appended
    }
}

/// Creates a playlist.
#[derive(Clone, Debug)]
pub struct CreatePlaylist {
    conn: SharedConnection,
    name: String,
}

impl CreatePlaylist {
    /// Creates a playlist command.
    #[must_use]
    pub fn new(conn: SharedConnection, name: impl Into<String>) -> Self {
        Self {
            conn,
            name: name.into(),
        }
    }
}

impl ApplicationCommand for CreatePlaylist {
    type Output = CreatePlaylistResult;

    fn execute(self, _context: &CommandContext) -> CommandResult<Self::Output> {
        let conn = self.conn.lock().map_err(|_| poisoned_lock())?;
        let playlist_id = playlist_service::create(&conn, &self.name)
            .map_err(|error| playlist_command_error(&error))?;
        Ok(CommandOutcome::new(
            CreatePlaylistResult::new(playlist_id),
            playlist_changed_events(),
        ))
    }
}

/// The answer of [`CopyPublicPlaylistToMyPlaylists`] (ADR 0089 packet 010).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CopyPublicPlaylistResult {
    /// The local playlist was made. The counts name what was copied.
    Copied(CopyOutcome),
    /// A playlist with this name exists. Nothing was written.
    NameTaken(String),
    /// No item gave a readable track. No playlist was made.
    NoReadableTracks,
}

/// Copies a public playlist of the Index into a new local playlist. It
/// reads the playlist with its remote items, then the RSS feeds of its
/// items. It downloads no file (ADR 0089 Decision 1).
#[derive(Clone, Debug)]
pub struct CopyPublicPlaylistToMyPlaylists {
    conn: SharedConnection,
    endpoint: MusicIndexEndpoint,
    feed_guid: String,
    name: String,
}

impl CopyPublicPlaylistToMyPlaylists {
    /// Creates the copy command for the playlist `feed_guid`, with the name
    /// `name` for the local playlist.
    #[must_use]
    pub fn new(
        conn: SharedConnection,
        endpoint: MusicIndexEndpoint,
        feed_guid: impl Into<String>,
        name: impl Into<String>,
    ) -> Self {
        Self {
            conn,
            endpoint,
            feed_guid: feed_guid.into(),
            name: name.into(),
        }
    }
}

impl ApplicationCommand for CopyPublicPlaylistToMyPlaylists {
    type Output = CopyPublicPlaylistResult;

    fn execute(self, context: &CommandContext) -> CommandResult<Self::Output> {
        if context.cancellation().is_cancelled() {
            return Err(CommandError::Cancelled);
        }
        let client = Client::new_with_base_url(self.endpoint.clone());
        let feed = client
            .fetch_feed_with_profile(&self.feed_guid, &INDEX_PUBLIC_PLAYLIST_DETAIL)
            .map_err(|error| CommandError::Query(format!("{error:#}")))?;
        let remote_items = feed.remote_items.unwrap_or_default();
        let fetch = crate::http_client::feed_fetch(
            self.endpoint
                .require()
                .map_err(|issue| CommandError::Query(issue.to_string()))?,
        )
        .map_err(|error| CommandError::Query(format!("{error:#}")))?;
        let result = public_playlist_copy::copy_public_playlist(
            &self.conn,
            &self.endpoint,
            &self.name,
            &remote_items,
            fetch,
            musicindex_fetch::RSS_HOST_INTERVAL,
        );
        let result = match result {
            Ok(outcome) => CopyPublicPlaylistResult::Copied(outcome),
            Err(CopyError::NameTaken(name)) => CopyPublicPlaylistResult::NameTaken(name),
            Err(CopyError::NoReadableTracks) => CopyPublicPlaylistResult::NoReadableTracks,
            Err(CopyError::Failed(error)) => return Err(playlist_command_error(&error)),
        };
        Ok(CommandOutcome::new(result, playlist_changed_events()))
    }
}

/// Renames a playlist.
#[derive(Clone, Debug)]
pub struct RenamePlaylist {
    conn: SharedConnection,
    playlist_id: i64,
    new_name: String,
}

impl RenamePlaylist {
    /// Creates a playlist rename command.
    #[must_use]
    pub fn new(conn: SharedConnection, playlist_id: i64, new_name: impl Into<String>) -> Self {
        Self {
            conn,
            playlist_id,
            new_name: new_name.into(),
        }
    }
}

impl ApplicationCommand for RenamePlaylist {
    type Output = ();

    fn execute(self, _context: &CommandContext) -> CommandResult<Self::Output> {
        let conn = self.conn.lock().map_err(|_| poisoned_lock())?;
        playlist_service::rename(&conn, self.playlist_id, &self.new_name)
            .map_err(|error| playlist_command_error(&error))?;
        Ok(CommandOutcome::new((), playlist_changed_events()))
    }
}

/// Deletes a playlist.
#[derive(Clone, Debug)]
pub struct DeletePlaylist {
    conn: SharedConnection,
    playlist_id: i64,
}

impl DeletePlaylist {
    /// Creates a playlist delete command.
    #[must_use]
    pub const fn new(conn: SharedConnection, playlist_id: i64) -> Self {
        Self { conn, playlist_id }
    }
}

impl ApplicationCommand for DeletePlaylist {
    type Output = ();

    fn execute(self, _context: &CommandContext) -> CommandResult<Self::Output> {
        let conn = self.conn.lock().map_err(|_| poisoned_lock())?;
        playlist_service::delete(&conn, self.playlist_id)
            .map_err(|error| playlist_command_error(&error))?;
        Ok(CommandOutcome::new((), playlist_changed_events()))
    }
}

/// Removes a track at a playlist position.
#[derive(Clone, Debug)]
pub struct RemovePlaylistTrackAt {
    conn: SharedConnection,
    playlist_id: i64,
    position: i64,
}

impl RemovePlaylistTrackAt {
    /// Creates a playlist track removal command.
    #[must_use]
    pub const fn new(conn: SharedConnection, playlist_id: i64, position: i64) -> Self {
        Self {
            conn,
            playlist_id,
            position,
        }
    }
}

impl ApplicationCommand for RemovePlaylistTrackAt {
    type Output = Option<RemovedRows>;

    fn execute(self, _context: &CommandContext) -> CommandResult<Self::Output> {
        let mut conn = self.conn.lock().map_err(|_| poisoned_lock())?;
        let removed = playlist_service::remove_track_at(&mut conn, self.playlist_id, self.position)
            .map_err(|error| playlist_command_error(&error))?;
        let events = removed.as_ref().map_or_else(Vec::new, removal_events);
        Ok(CommandOutcome::new(removed, events))
    }
}

/// Reorders a track inside a playlist.
#[derive(Clone, Debug)]
pub struct ReorderPlaylistTrack {
    conn: SharedConnection,
    playlist_id: i64,
    from: i64,
    to: i64,
}

impl ReorderPlaylistTrack {
    /// Creates a playlist track reorder command.
    #[must_use]
    pub const fn new(conn: SharedConnection, playlist_id: i64, from: i64, to: i64) -> Self {
        Self {
            conn,
            playlist_id,
            from,
            to,
        }
    }
}

impl ApplicationCommand for ReorderPlaylistTrack {
    type Output = ();

    fn execute(self, _context: &CommandContext) -> CommandResult<Self::Output> {
        let mut conn = self.conn.lock().map_err(|_| poisoned_lock())?;
        playlist_service::reorder(&mut conn, self.playlist_id, self.from, self.to)
            .map_err(|error| playlist_command_error(&error))?;
        Ok(CommandOutcome::new(
            (),
            playlist_tracks_changed_events(self.playlist_id),
        ))
    }
}

/// Moves one playlist to a new place in the curator order of My playlists,
/// in one transaction (ADR 0089 amendment of 2026-11-08, musicindex ADR
/// 0053 R-LIST-9).
#[derive(Clone, Debug)]
pub struct MovePlaylist {
    conn: SharedConnection,
    playlist_id: i64,
    to_index: usize,
}

impl MovePlaylist {
    /// Creates a command that moves `playlist_id` to `to_index`.
    #[must_use]
    pub const fn new(conn: SharedConnection, playlist_id: i64, to_index: usize) -> Self {
        Self {
            conn,
            playlist_id,
            to_index,
        }
    }
}

impl ApplicationCommand for MovePlaylist {
    type Output = ();

    fn execute(self, _context: &CommandContext) -> CommandResult<Self::Output> {
        let conn = self.conn.lock().map_err(|_| poisoned_lock())?;
        playlist_service::move_to(&conn, self.playlist_id, self.to_index)
            .map_err(|error| playlist_command_error(&error))?;
        Ok(CommandOutcome::new((), playlist_changed_events()))
    }
}

/// Moves the selected entries of a playlist to its top or its bottom, in
/// one transaction (ADR 0084 Decision 10, packet 025). The output is the
/// number of entries in the playlist.
#[derive(Clone, Debug)]
pub struct MovePlaylistEntries {
    conn: SharedConnection,
    playlist_id: i64,
    entries: Vec<db::PlaylistEntryKey>,
    edge: db::PlaylistEdge,
}

impl MovePlaylistEntries {
    /// Creates a command that moves `entries` to `edge`.
    #[must_use]
    pub const fn new(
        conn: SharedConnection,
        playlist_id: i64,
        entries: Vec<db::PlaylistEntryKey>,
        edge: db::PlaylistEdge,
    ) -> Self {
        Self {
            conn,
            playlist_id,
            entries,
            edge,
        }
    }
}

impl ApplicationCommand for MovePlaylistEntries {
    type Output = usize;

    fn execute(self, _context: &CommandContext) -> CommandResult<Self::Output> {
        let mut conn = self.conn.lock().map_err(|_| poisoned_lock())?;
        let total =
            playlist_service::move_entries(&mut conn, self.playlist_id, &self.entries, self.edge)
                .map_err(|error| playlist_command_error(&error))?;
        Ok(CommandOutcome::new(
            total,
            playlist_tracks_changed_events(self.playlist_id),
        ))
    }
}

/// Removes the selected entries from a playlist in one transaction (ADR
/// 0084 Decision 10, packet 025). The tracks stay in the Library.
#[derive(Clone, Debug)]
pub struct RemovePlaylistEntries {
    conn: SharedConnection,
    playlist_id: i64,
    entries: Vec<db::PlaylistEntryKey>,
}

impl RemovePlaylistEntries {
    /// Creates a command that removes `entries`.
    #[must_use]
    pub const fn new(
        conn: SharedConnection,
        playlist_id: i64,
        entries: Vec<db::PlaylistEntryKey>,
    ) -> Self {
        Self {
            conn,
            playlist_id,
            entries,
        }
    }
}

impl ApplicationCommand for RemovePlaylistEntries {
    type Output = Option<RemovedRows>;

    fn execute(self, _context: &CommandContext) -> CommandResult<Self::Output> {
        let mut conn = self.conn.lock().map_err(|_| poisoned_lock())?;
        let removed = playlist_service::remove_entries(&mut conn, self.playlist_id, &self.entries)
            .map_err(|error| playlist_command_error(&error))?;
        let events = removed.as_ref().map_or_else(Vec::new, removal_events);
        Ok(CommandOutcome::new(removed, events))
    }
}

/// Appends existing tracks to a playlist without subscription/download work.
#[derive(Clone, Debug)]
pub struct AppendTracksToPlaylist {
    conn: SharedConnection,
    playlist_id: i64,
    track_ids: Vec<i64>,
}

impl AppendTracksToPlaylist {
    /// Creates a playlist append command for existing local tracks.
    #[must_use]
    pub const fn new(conn: SharedConnection, playlist_id: i64, track_ids: Vec<i64>) -> Self {
        Self {
            conn,
            playlist_id,
            track_ids,
        }
    }
}

impl ApplicationCommand for AppendTracksToPlaylist {
    type Output = AppendTracksToPlaylistResult;

    fn execute(self, _context: &CommandContext) -> CommandResult<Self::Output> {
        let conn = self.conn.lock().map_err(|_| poisoned_lock())?;
        let mut appended = 0;
        for track_id in self.track_ids {
            playlist_service::append_track(&conn, self.playlist_id, track_id)
                .map_err(|error| playlist_command_error(&error))?;
            appended += 1;
        }
        Ok(CommandOutcome::new(
            AppendTracksToPlaylistResult::new(appended),
            playlist_tracks_changed_events(self.playlist_id),
        ))
    }
}

/// Starts the RSS check of a playlist (ADR 0076 Decision 2).
///
/// The command sends `Start` to the playlist RSS check actor and returns at
/// once. It does not wait for the check. A start for a playlist with a
/// running check joins that check.
#[derive(Clone, Debug)]
pub struct CheckPlaylistRss {
    checker: PlaylistRssCheckHandle,
    playlist_id: i64,
    trigger: RssCheckTrigger,
}

impl CheckPlaylistRss {
    /// Creates a playlist RSS check command.
    #[must_use]
    pub fn new(
        checker: PlaylistRssCheckHandle,
        playlist_id: i64,
        trigger: RssCheckTrigger,
    ) -> Self {
        Self {
            checker,
            playlist_id,
            trigger,
        }
    }
}

impl ApplicationCommand for CheckPlaylistRss {
    type Output = ();

    fn execute(self, _context: &CommandContext) -> CommandResult<Self::Output> {
        if self.checker.start(self.playlist_id, self.trigger) {
            Ok(CommandOutcome::new((), Vec::new()))
        } else {
            Err(CommandError::Playlist(
                "The RSS check actor stopped, or it has too many waiting requests. Try again."
                    .to_owned(),
            ))
        }
    }
}

/// Records that the operator confirmed a track with the "removed from feed"
/// mark for the show (ADR 0076 Decision 7). The track keeps its mark, and its
/// readiness row then shows its route state.
#[derive(Clone, Debug)]
pub(crate) struct ConfirmRemovedTrack {
    conn: SharedConnection,
    track_id: i64,
}

impl ConfirmRemovedTrack {
    /// Creates a removed-track confirmation command.
    #[must_use]
    pub(crate) const fn new(conn: SharedConnection, track_id: i64) -> Self {
        Self { conn, track_id }
    }
}

impl ApplicationCommand for ConfirmRemovedTrack {
    /// Whether the command changed the track. A track that has no
    /// unconfirmed mark stays unchanged.
    type Output = bool;

    fn execute(self, _context: &CommandContext) -> CommandResult<Self::Output> {
        let conn = self.conn.lock().map_err(|_| poisoned_lock())?;
        let confirmed_at_us = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| {
                i64::try_from(elapsed.as_micros()).unwrap_or(i64::MAX)
            });
        let changed = crate::db::rss_field_holds::confirm_removed_track(
            &conn,
            self.track_id,
            confirmed_at_us,
        )
        .map_err(|error| playlist_command_error(&error))?;
        Ok(CommandOutcome::new(changed, Vec::new()))
    }
}

/// Removes a track from each playlist that holds it (ADR 0131 Decision 4).
#[derive(Clone, Debug)]
pub(crate) struct RemoveTrackFromAllPlaylists {
    conn: SharedConnection,
    track_id: i64,
}

impl RemoveTrackFromAllPlaylists {
    /// Creates a removal command for each playlist entry of one track.
    #[must_use]
    pub(crate) const fn new(conn: SharedConnection, track_id: i64) -> Self {
        Self { conn, track_id }
    }
}

impl ApplicationCommand for RemoveTrackFromAllPlaylists {
    type Output = Option<RemovedRows>;

    fn execute(self, _context: &CommandContext) -> CommandResult<Self::Output> {
        let mut conn = self.conn.lock().map_err(|_| poisoned_lock())?;
        let removed = playlist_service::remove_track_everywhere(&mut conn, self.track_id)
            .map_err(|error| playlist_command_error(&error))?;
        let events = removed.as_ref().map_or_else(Vec::new, removal_events);
        Ok(CommandOutcome::new(removed, events))
    }
}

pub(crate) struct UndoPlaylistRemoval {
    pub(crate) conn: SharedConnection,
    pub(crate) removed: Arc<RemovedRows>,
}

impl ApplicationCommand for UndoPlaylistRemoval {
    type Output = UndoResult;

    fn execute(self, _context: &CommandContext) -> CommandResult<Self::Output> {
        let mut conn = self.conn.lock().map_err(|_| poisoned_lock())?;
        let result = removal_undo::restore(&mut conn, &self.removed)
            .map_err(|error| playlist_command_error(&error))?;
        let events = if result == UndoResult::Restored {
            removal_events(&self.removed)
        } else {
            Vec::new()
        };
        Ok(CommandOutcome::new(result, events))
    }
}

fn removal_events(removed: &RemovedRows) -> Vec<ApplicationEvent> {
    match removed {
        RemovedRows::Playlists(removal) => removal
            .playlists
            .iter()
            .flat_map(|playlist| playlist_tracks_changed_events(playlist.id))
            .collect(),
        RemovedRows::SavedSearch(_) => Vec::new(),
    }
}

fn playlist_changed_events() -> Vec<ApplicationEvent> {
    vec![
        ApplicationEvent::Playlist(PlaylistEvent::Changed),
        ApplicationEvent::Library(LibraryEvent::Changed),
    ]
}

fn playlist_tracks_changed_events(playlist_id: i64) -> Vec<ApplicationEvent> {
    vec![
        ApplicationEvent::Playlist(PlaylistEvent::TracksChanged { playlist_id }),
        ApplicationEvent::Library(LibraryEvent::Changed),
    ]
}

fn poisoned_lock() -> CommandError {
    CommandError::Playlist("database lock poisoned".to_string())
}

fn playlist_command_error(error: &anyhow::Error) -> CommandError {
    CommandError::Playlist(format!("{error:#}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::command_bus::CommandBus;
    use crate::application::command_context::CommandContext;
    use crate::db;

    fn setup_test_db() -> anyhow::Result<SharedConnection> {
        let conn = Connection::open_in_memory()?;
        conn.pragma_update(None, "foreign_keys", "ON")?;
        db::init_schema(&conn)?;
        db::migrate_schema(&conn)?;
        Ok(Arc::new(Mutex::new(conn)))
    }

    fn create_feed(conn: &Connection) -> anyhow::Result<i64> {
        conn.execute(
            "INSERT INTO feeds (feed_url, feed_guid, title)
             VALUES (?1, ?2, ?3)",
            rusqlite::params!["https://example.test/feed.xml", "feed-guid", "Feed Title"],
        )?;
        Ok(conn.last_insert_rowid())
    }

    fn create_track(conn: &Connection, feed_id: i64, item_guid: &str) -> anyhow::Result<i64> {
        conn.execute(
            "INSERT INTO tracks (feed_id, item_guid, track_title, is_in_library)
             VALUES (?1, ?2, ?3, 1)",
            rusqlite::params![feed_id, item_guid, format!("Track {item_guid}")],
        )?;
        Ok(conn.last_insert_rowid())
    }

    #[test]
    fn create_playlist_emits_playlist_and_library_events() -> anyhow::Result<()> {
        let conn = setup_test_db()?;
        let result = CommandBus::new().execute(
            CreatePlaylist::new(Arc::clone(&conn), "Focus"),
            &CommandContext::next(),
        )?;

        let playlist_id = result.value().playlist_id();
        assert!(playlist_id > 0);
        assert_eq!(result.events(), playlist_changed_events());

        Ok(())
    }

    #[test]
    fn append_existing_tracks_preserves_order_and_emits_track_event() -> anyhow::Result<()> {
        let conn = setup_test_db()?;
        let (playlist_id, first_track_id, second_track_id) = {
            let db = conn.lock().expect("lock test db");
            let feed_id = create_feed(&db)?;
            let playlist_id = playlist_service::create(&db, "Focus")?;
            let first_track_id = create_track(&db, feed_id, "first")?;
            let second_track_id = create_track(&db, feed_id, "second")?;
            (playlist_id, first_track_id, second_track_id)
        };

        let result = CommandBus::new().execute(
            AppendTracksToPlaylist::new(
                Arc::clone(&conn),
                playlist_id,
                vec![first_track_id, second_track_id],
            ),
            &CommandContext::next(),
        )?;

        assert_eq!(result.value().appended(), 2);
        assert_eq!(result.events(), playlist_tracks_changed_events(playlist_id));
        let tracks = {
            let db = conn.lock().expect("lock test db");
            playlist_service::tracks(&db, playlist_id)?
        };
        assert_eq!(tracks[0].id, first_track_id);
        assert_eq!(tracks[1].id, second_track_id);

        Ok(())
    }

    #[test]
    fn invalid_rename_returns_shared_command_error() -> anyhow::Result<()> {
        let conn = setup_test_db()?;
        let playlist_id = {
            let db = conn.lock().expect("lock test db");
            playlist_service::create(&db, "Focus")?
        };

        let error = CommandBus::new()
            .execute(
                RenamePlaylist::new(Arc::clone(&conn), playlist_id, " "),
                &CommandContext::next(),
            )
            .expect_err("blank rename should fail");

        assert!(
            error.to_string().contains("playlist command failed"),
            "unexpected error: {error}"
        );

        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn adr_0068_successful_cue_loads_start_one_rss_check_each() -> anyhow::Result<()> {
        use crate::runtime::playlist_rss_check::test_support::{
            database, finished, finished_after, response, FakeClock, FakeFetcher, RSS,
        };
        use crate::runtime::playlist_rss_check::{spawn_with, CheckClock, RssDocumentFetcher};

        let url = "https://cue.test/rss-check/feed.xml";
        let (conn, playlist_id, _) = database(&[(url, 1)]);
        let clock = FakeClock::new();
        let fetcher =
            FakeFetcher::new(Arc::clone(&clock), |url| response(url, 200, &[], Some(RSS)));
        let session = crate::application::session_lifecycle::SessionLifecycle::new();
        let checker = spawn_with(
            Arc::clone(&conn),
            Arc::clone(&fetcher) as Arc<dyn RssDocumentFetcher>,
            Arc::clone(&clock) as Arc<dyn CheckClock>,
            &session,
        );
        let bus = CommandBus::new();
        // The test cannot call `finish_show_cue_load` without GPUI context. Both paths use `cue_load_rss_check_trigger`.
        let load_and_check = |result: CommandResult<bool>| -> anyhow::Result<()> {
            let loaded = result?.value().to_owned();
            if let Some(trigger) = cue_load_rss_check_trigger(loaded) {
                bus.execute(
                    CheckPlaylistRss::new(checker.clone(), playlist_id, trigger),
                    &CommandContext::next(),
                )?;
            }
            Ok(())
        };

        load_and_check(bus.execute(
            LoadShowCue::new(Arc::clone(&conn), playlist_id, 1),
            &CommandContext::next(),
        ))?;
        let first = finished(&checker, playlist_id).await;
        assert_eq!(first.trigger, RssCheckTrigger::CueLoad);

        load_and_check(bus.execute(
            ReplaceShowCue::new(Arc::clone(&conn), playlist_id, 2),
            &CommandContext::next(),
        ))?;
        let second = finished_after(&checker, playlist_id, first.run_id).await;
        assert_eq!(second.trigger, RssCheckTrigger::CueLoad);

        let empty_id = {
            let db = conn.lock().expect("lock test database");
            db::playlist_create(&db, "Empty")?
        };
        load_and_check(bus.execute(
            ReplaceShowCue::new(Arc::clone(&conn), empty_id, 3),
            &CommandContext::next(),
        ))?;
        assert!(bus
            .execute(
                LoadShowCue::new(Arc::clone(&conn), i64::MAX, 4),
                &CommandContext::next()
            )
            .is_err());
        assert_eq!(
            conn.lock().expect("lock test database").query_row(
                "SELECT COUNT(*) FROM rss_check_runs WHERE trigger = 'cue_load'",
                [],
                |row| row.get::<_, i64>(0)
            )?,
            2
        );
        Ok(())
    }

    #[test]
    fn clear_show_cue_runs_only_while_playback_is_stopped() -> anyhow::Result<()> {
        let conn = setup_test_db()?;
        let bus = CommandBus::new();
        let playlist_id = {
            let db = conn.lock().expect("lock test database");
            db.execute("INSERT INTO feeds(feed_url, feed_guid, title) VALUES ('https://cue.test/clear', 'clear', 'Clear')", [])?;
            let feed_id = db.last_insert_rowid();
            db.execute("INSERT INTO tracks(feed_id, item_guid, track_title, is_in_library) VALUES (?1, 'track', 'Track', 1)", [feed_id])?;
            let track_id = db.last_insert_rowid();
            db::mark_track_downloaded(
                &db,
                track_id,
                &crate::library_path::LibraryRelativePath::for_test("clear.mp3"),
                None,
            )?;
            let playlist_id = db::playlist_create(&db, "Clear")?;
            db::playlist_append(&db, playlist_id, track_id)?;
            playlist_id
        };
        bus.execute(
            LoadShowCue::new(Arc::clone(&conn), playlist_id, 1),
            &CommandContext::next(),
        )?;
        let session_state = |state: &str| -> anyhow::Result<()> {
            let db = conn.lock().expect("lock test database");
            let track_id: i64 =
                db.query_row("SELECT id FROM tracks LIMIT 1", [], |row| row.get(0))?;
            crate::playback::set_track(&db, track_id, crate::playback::DEFAULT_SESSION_ID)?;
            if state == "paused" {
                crate::playback::update_paused(&db, true, crate::playback::DEFAULT_SESSION_ID)?;
            }
            Ok(())
        };
        let cue_exists = || db::show_cue_exists(&conn.lock().expect("lock test database"));

        for state in ["playing", "paused"] {
            session_state(state)?;
            let error = bus
                .execute(
                    ClearShowCue::new(Arc::clone(&conn)),
                    &CommandContext::next(),
                )
                .expect_err("Clear must not run while playback is active");
            assert!(error.to_string().contains("playback is active"));
            assert!(cue_exists()?);
        }

        crate::playback::stop(
            &conn.lock().expect("lock test database"),
            crate::playback::DEFAULT_SESSION_ID,
        )?;
        bus.execute(
            ClearShowCue::new(Arc::clone(&conn)),
            &CommandContext::next(),
        )?;
        assert!(!cue_exists()?);
        Ok(())
    }

    /// Two playlists. "Friday Show" holds the removed track at positions 0
    /// and 2, and "Warm Up" holds it at position 1.
    fn removed_track_fixture(conn: &SharedConnection) -> anyhow::Result<(i64, i64, i64, i64)> {
        let db = conn.lock().expect("lock test db");
        let feed_id = create_feed(&db)?;
        let gone = create_track(&db, feed_id, "gone")?;
        let other = create_track(&db, feed_id, "other")?;
        let friday = playlist_service::create(&db, "Friday Show")?;
        let warm_up = playlist_service::create(&db, "Warm Up")?;
        for track_id in [gone, other, gone] {
            playlist_service::append_track(&db, friday, track_id)?;
        }
        for track_id in [other, gone] {
            playlist_service::append_track(&db, warm_up, track_id)?;
        }
        db.execute(
            "UPDATE tracks SET removed_from_feed_at = 1790244000000000 WHERE id = ?1",
            [gone],
        )?;
        Ok((gone, other, friday, warm_up))
    }

    fn track_ids(conn: &SharedConnection, playlist_id: i64) -> anyhow::Result<Vec<i64>> {
        let db = conn.lock().expect("lock test db");
        Ok(playlist_service::tracks(&db, playlist_id)?
            .into_iter()
            .map(|track| track.id)
            .collect())
    }

    /// R3-13: "Remove from playlist" removes only the entry of that row.
    #[test]
    fn adr_0076_route_readiness_remove_from_playlist_removes_only_that_entry() -> anyhow::Result<()>
    {
        let conn = setup_test_db()?;
        let (gone, other, friday, warm_up) = removed_track_fixture(&conn)?;

        CommandBus::new().execute(
            RemovePlaylistTrackAt::new(Arc::clone(&conn), friday, 2),
            &CommandContext::next(),
        )?;

        assert_eq!(track_ids(&conn, friday)?, vec![gone, other]);
        assert_eq!(track_ids(&conn, warm_up)?, vec![other, gone]);
        Ok(())
    }

    /// R3-14: the command removes the track from each playlist.
    #[test]
    fn adr_0076_route_readiness_remove_from_all_playlists_removes_each_entry() -> anyhow::Result<()>
    {
        let conn = setup_test_db()?;
        let (gone, other, friday, warm_up) = removed_track_fixture(&conn)?;
        let result = CommandBus::new().execute(
            RemoveTrackFromAllPlaylists::new(Arc::clone(&conn), gone),
            &CommandContext::next(),
        )?;

        let Some(RemovedRows::Playlists(removal)) = result.value() else {
            panic!("expected removed playlist rows");
        };
        let changed: Vec<_> = removal
            .playlists
            .iter()
            .map(|playlist| playlist.id)
            .collect();
        assert_eq!(changed, vec![friday, warm_up]);
        assert_eq!(track_ids(&conn, friday)?, vec![other]);
        assert_eq!(track_ids(&conn, warm_up)?, vec![other]);
        let positions: Vec<(i64, i64)> = {
            let db = conn.lock().expect("lock test db");
            let mut statement = db.prepare(
                "SELECT playlist_id, position FROM playlist_tracks ORDER BY playlist_id",
            )?;
            let rows = statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect::<rusqlite::Result<_>>()?;
            rows
        };
        assert_eq!(
            positions,
            vec![(friday, 0), (warm_up, 0)],
            "positions stay gapless"
        );
        let mut events = playlist_tracks_changed_events(friday);
        events.extend(playlist_tracks_changed_events(warm_up));
        assert_eq!(result.events(), events);
        {
            let db = conn.lock().expect("lock test db");
            assert!(
                db::track_row_by_id(&db, gone)?.is_some(),
                "the track stays in the library"
            );
        }
        Ok(())
    }

    /// A confirmed removed track leaves the playlist marks, so its playlist
    /// row shows no error.
    #[test]
    fn adr_0076_route_readiness_confirmed_track_has_no_playlist_row_error() -> anyhow::Result<()> {
        let conn = setup_test_db()?;
        let (gone, _other, friday, _warm_up) = removed_track_fixture(&conn)?;
        let marks = |conn: &SharedConnection| {
            let db = conn.lock().expect("lock test db");
            db::rss_field_holds::playlist_removed_marks(&db, friday)
        };
        assert_eq!(marks(&conn)?, vec![(gone, 1_790_244_000_000_000)]);

        let result = CommandBus::new().execute(
            ConfirmRemovedTrack::new(Arc::clone(&conn), gone),
            &CommandContext::next(),
        )?;

        assert!(result.value());
        assert!(marks(&conn)?.is_empty());
        Ok(())
    }

    /// R25-06 and R25-07 at the command layer: a move returns the entry
    /// count and emits the track event. A stale removal gives the recorded
    /// error and changes nothing.
    #[test]
    fn adr_0084_playlist_selection_commands_move_and_remove_entries() -> anyhow::Result<()> {
        let conn = setup_test_db()?;
        let (playlist_id, first, second) = {
            let db = conn.lock().expect("lock test db");
            let feed_id = create_feed(&db)?;
            let playlist_id = playlist_service::create(&db, "Packet 025")?;
            let first = create_track(&db, feed_id, "first")?;
            let second = create_track(&db, feed_id, "second")?;
            for track_id in [first, second, first] {
                playlist_service::append_track(&db, playlist_id, track_id)?;
            }
            (playlist_id, first, second)
        };
        let entry = |position, track_id| db::PlaylistEntryKey { position, track_id };
        let order = || -> anyhow::Result<Vec<i64>> {
            let db = conn.lock().expect("lock test db");
            Ok(playlist_service::tracks(&db, playlist_id)?
                .into_iter()
                .map(|track| track.id)
                .collect())
        };

        let result = CommandBus::new().execute(
            MovePlaylistEntries::new(
                Arc::clone(&conn),
                playlist_id,
                vec![entry(1, second)],
                db::PlaylistEdge::Bottom,
            ),
            &CommandContext::next(),
        )?;
        assert_eq!(*result.value(), 3);
        assert_eq!(result.events(), playlist_tracks_changed_events(playlist_id));
        assert_eq!(order()?, vec![first, first, second]);

        let stale = CommandBus::new().execute(
            RemovePlaylistEntries::new(Arc::clone(&conn), playlist_id, vec![entry(1, second)]),
            &CommandContext::next(),
        );
        assert_eq!(
            stale.expect_err("position 1 now holds the first track"),
            CommandError::Playlist(db::PLAYLIST_CHANGED_ERROR.to_owned())
        );
        assert_eq!(order()?, vec![first, first, second]);

        CommandBus::new().execute(
            RemovePlaylistEntries::new(
                Arc::clone(&conn),
                playlist_id,
                vec![entry(0, first), entry(2, second)],
            ),
            &CommandContext::next(),
        )?;
        assert_eq!(order()?, vec![first]);
        Ok(())
    }
}
