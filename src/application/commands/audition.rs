//! Typed monitor commands without Show events (ADR 0068).

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rusqlite::Connection;

use crate::application::command_bus::{ApplicationCommand, CommandOutcome, CommandResult};
use crate::application::command_context::CommandContext;
use crate::application::errors::command::CommandError;
use crate::audition_owner::{
    AuditionCommand, AuditionOwner, AuditionSnapshot, AuditionSource, AuditionTrack,
};
use crate::playback_driver::PlaybackDriver;

pub enum AuditionSelection {
    Track(i64),
    Album(i64),
}

/// Reads the tracks with the database lock, then validates the files with no lock.
/// A Stop or a new Start that comes during the validation makes this Start out of date.
pub struct StartAudition<D: PlaybackDriver> {
    pub connection: Arc<Mutex<Connection>>,
    pub owner: Arc<Mutex<AuditionOwner<D>>>,
    pub music_dir: PathBuf,
    pub selection: AuditionSelection,
}

impl<D: PlaybackDriver + 'static> ApplicationCommand for StartAudition<D> {
    type Output = AuditionSnapshot;

    fn execute(self, context: &CommandContext) -> CommandResult<Self::Output> {
        if context.cancellation().is_cancelled() {
            return Err(CommandError::Cancelled);
        }
        let request = self
            .owner
            .lock()
            .map_err(|_| error("Audition could not read its player lock."))?
            .begin_request();
        let sources = {
            let conn = self
                .connection
                .lock()
                .map_err(|_| error("Audition could not read the library lock."))?;
            let ids = match self.selection {
                AuditionSelection::Track(id) => vec![id],
                AuditionSelection::Album(feed_id) => crate::db::track_ids_ordered_by(
                    &conn,
                    crate::db::TrackListing::Feed { feed_id },
                )
                .map_err(error)?
                .into_iter()
                .map(|(id, _)| id)
                .collect(),
            };
            ids.into_iter()
                .map(|id| AuditionSource::read(&conn, id))
                .collect::<anyhow::Result<Vec<_>>>()
                .map_err(error)?
        };
        let tracks = sources
            .into_iter()
            .map(|source| AuditionTrack::resolve(source, &self.music_dir))
            .collect::<anyhow::Result<Vec<_>>>()
            .map_err(error)?;
        if context.cancellation().is_cancelled() {
            return Err(CommandError::Cancelled);
        }
        let mut owner = self
            .owner
            .lock()
            .map_err(|_| error("Audition could not read its player lock."))?;
        if !owner.start_if_current(request, tracks).map_err(error)? {
            return Err(CommandError::Cancelled);
        }
        Ok(CommandOutcome::without_events(owner.snapshot()))
    }
}

pub struct ControlAudition<D: PlaybackDriver> {
    pub owner: Arc<Mutex<AuditionOwner<D>>>,
    pub command: AuditionCommand,
}

impl<D: PlaybackDriver + 'static> ApplicationCommand for ControlAudition<D> {
    type Output = AuditionSnapshot;

    fn execute(self, context: &CommandContext) -> CommandResult<Self::Output> {
        if context.cancellation().is_cancelled() {
            return Err(CommandError::Cancelled);
        }
        let mut owner = self
            .owner
            .lock()
            .map_err(|_| error("Audition could not read its player lock."))?;
        if context.cancellation().is_cancelled() {
            return Err(CommandError::Cancelled);
        }
        owner.execute(self.command).map_err(error)?;
        Ok(CommandOutcome::without_events(owner.snapshot()))
    }
}

fn error(message: impl std::fmt::Display) -> CommandError {
    CommandError::Playback(format!("Audition player: {message}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::command_bus::CommandBus;
    use crate::audition_owner::AuditionState;
    use crate::playback_driver::NullDriver;

    #[test]
    fn adr_0068_album_start_uses_library_order_and_emits_no_show_event() -> anyhow::Result<()> {
        let directory = tempfile::tempdir_in("target")?;
        let conn = Connection::open_in_memory()?;
        crate::db::init_schema(&conn)?;
        crate::db::migrate_schema(&conn)?;
        conn.execute("INSERT INTO feeds (id, feed_url, feed_guid) VALUES (1, 'https://example.test/feed', 'feed')", [])?;
        for (id, disc, number) in [(1, 2, 1), (2, 1, 2), (3, 1, 1)] {
            conn.execute("INSERT INTO tracks (id, feed_id, item_guid, track_title, disc_number, track_number, is_in_library, extra_json) VALUES (?1, 1, ?2, ?2, ?3, ?4, 1, '{}')", rusqlite::params![id, format!("Track {id}"), disc, number])?;
            let path = directory.path().join(format!("{id}.mp3"));
            std::fs::write(&path, b"audio")?;
            let relative = crate::library_path::LibraryRelativePath::for_test(&format!("{id}.mp3"));
            crate::db::mark_track_downloaded(&conn, id, &relative, None)?;
        }
        let writes = conn.total_changes();
        let connection = Arc::new(Mutex::new(conn));
        let owner = Arc::new(Mutex::new(AuditionOwner::new(NullDriver::new(), true)));
        let bus = CommandBus::new();
        let outcome = bus.execute(
            StartAudition {
                connection: connection.clone(),
                owner: owner.clone(),
                music_dir: directory.path().into(),
                selection: AuditionSelection::Album(1),
            },
            &CommandContext::next(),
        )?;
        assert_eq!(outcome.value().track_id, Some(3));
        assert!(outcome.events().is_empty());
        assert_eq!(connection.lock().unwrap().total_changes(), writes);
        owner.lock().unwrap().poll();
        let outcome = bus.execute(
            ControlAudition {
                owner: owner.clone(),
                command: AuditionCommand::Pause,
            },
            &CommandContext::next(),
        )?;
        assert_eq!(outcome.value().state, AuditionState::Paused);
        assert!(outcome.events().is_empty());
        let context = CommandContext::next();
        context.cancellation().cancel();
        assert!(matches!(
            bus.execute(
                ControlAudition {
                    owner: owner.clone(),
                    command: AuditionCommand::Stop
                },
                &context
            ),
            Err(CommandError::Cancelled)
        ));
        assert_eq!(
            owner.lock().unwrap().snapshot().state,
            AuditionState::Paused
        );
        std::fs::remove_file(directory.path().join("2.mp3"))?;
        assert!(bus
            .execute(
                StartAudition {
                    connection,
                    owner,
                    music_dir: directory.path().into(),
                    selection: AuditionSelection::Album(1),
                },
                &CommandContext::next()
            )
            .is_err());
        Ok(())
    }
}
