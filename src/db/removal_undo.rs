//! Stored rows for one removal (ADR 0131).

use std::collections::{BTreeMap, BTreeSet};

use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};

use super::saved_searches::StoredSavedSearch;
use super::{saved_search_seen, saved_searches};
use super::{PlaylistEntryKey, PLAYLIST_CHANGED_ERROR};

#[derive(Debug)]
pub enum RemovedRows {
    Playlists(PlaylistRemoval),
    SavedSearch(SavedSearchRemoval),
}

#[derive(Debug)]
pub struct PlaylistRemoval {
    pub(crate) playlists: Vec<RemovedPlaylist>,
    pub(crate) track_title: Option<String>,
}

#[derive(Debug)]
pub struct SavedSearchRemoval {
    pub(crate) search: StoredSavedSearch,
    pub(crate) seen: BTreeSet<String>,
}

type PlaylistRows = Vec<(i64, i64)>;

#[derive(Debug)]
pub(crate) struct RemovedPlaylist {
    pub(crate) id: i64,
    created_at: i64,
    pub(crate) name: String,
    before: PlaylistRows,
    after: PlaylistRows,
}

impl RemovedPlaylist {
    pub(crate) fn removed_count(&self) -> usize {
        self.before.len() - self.after.len()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum UndoResult {
    Restored,
    PlaylistChanged(String),
    SavedSearchChanged,
}

fn playlist_identity(conn: &Connection, id: i64) -> Result<Option<(i64, String)>> {
    conn.query_row(
        "SELECT created_at, name FROM playlists WHERE id = ?1",
        [id],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
    .context("Read the playlist")
}

fn playlist_rows(conn: &Connection, id: i64) -> Result<PlaylistRows> {
    let mut statement = conn.prepare(
        "SELECT track_id, position FROM playlist_tracks WHERE playlist_id = ?1 ORDER BY position",
    )?;
    let rows = statement
        .query_map([id], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows)
}

pub(super) fn remove_playlist_rows(
    tx: &rusqlite::Transaction<'_>,
    entries: BTreeMap<i64, Vec<PlaylistEntryKey>>,
) -> Result<Option<RemovedRows>> {
    let mut playlists = Vec::new();
    let mut first_track = None;
    for (id, entries) in entries {
        if entries.is_empty() {
            continue;
        }
        let (created_at, name) = playlist_identity(tx, id)?.context(PLAYLIST_CHANGED_ERROR)?;
        let before = playlist_rows(tx, id).context("Read the playlist entries")?;
        let mut positions = BTreeSet::new();
        for entry in entries {
            let index = before.binary_search_by_key(&entry.position, |&(_, position)| position);
            if index.ok().map(|index| before[index].0) != Some(entry.track_id) {
                anyhow::bail!(PLAYLIST_CHANGED_ERROR);
            }
            positions.insert(entry.position);
        }
        let mut shift = 0;
        for &(track_id, position) in &before {
            if positions.contains(&position) {
                first_track.get_or_insert(track_id);
                tx.execute(
                    "DELETE FROM playlist_tracks WHERE playlist_id = ?1 AND position = ?2",
                    params![id, position],
                )
                .context("Delete the playlist entry")?;
                shift += 1;
            } else if shift > 0 {
                tx.execute(
                    "UPDATE playlist_tracks SET position = ?3 WHERE playlist_id = ?1 AND position = ?2",
                    params![id, position, position - shift],
                )
                .context("Shift the playlist entry")?;
            }
        }
        touch_playlist(tx, id)?;
        playlists.push(RemovedPlaylist {
            id,
            created_at,
            name,
            before,
            after: playlist_rows(tx, id).context("Read the remaining playlist entries")?,
        });
    }
    let Some(track_id) = first_track else {
        return Ok(None);
    };
    let track_title = tx
        .query_row(
            "SELECT track_title FROM tracks WHERE id = ?1",
            [track_id],
            |row| row.get(0),
        )
        .optional()
        .context("Read the track title")?
        .flatten();
    Ok(Some(RemovedRows::Playlists(PlaylistRemoval {
        playlists,
        track_title,
    })))
}

fn touch_playlist(conn: &Connection, id: i64) -> Result<()> {
    conn.execute(
        "UPDATE playlists SET updated_at = strftime('%s','now') WHERE id = ?1",
        [id],
    )
    .context("Update the playlist timestamp")?;
    Ok(())
}

pub(crate) fn restore(conn: &mut Connection, removed: &RemovedRows) -> Result<UndoResult> {
    let tx = conn
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .context("Start the undo transaction")?;
    let result = match removed {
        RemovedRows::Playlists(removal) => restore_playlists(&tx, &removal.playlists)?,
        RemovedRows::SavedSearch(removal) => restore_saved_search(&tx, removal)?,
    };
    if result == UndoResult::Restored {
        tx.commit().context("Commit the undo")?;
    }
    Ok(result)
}

fn restore_playlists(conn: &Connection, playlists: &[RemovedPlaylist]) -> Result<UndoResult> {
    let mut track_exists = conn.prepare("SELECT EXISTS(SELECT 1 FROM tracks WHERE id = ?1)")?;
    for playlist in playlists {
        let Some((created_at, name)) = playlist_identity(conn, playlist.id)? else {
            return Ok(UndoResult::PlaylistChanged(playlist.name.clone()));
        };
        if created_at != playlist.created_at || playlist_rows(conn, playlist.id)? != playlist.after
        {
            return Ok(UndoResult::PlaylistChanged(name));
        }
        for &(track_id, _) in &playlist.before {
            if !track_exists.query_row([track_id], |row| row.get::<_, bool>(0))? {
                return Ok(UndoResult::PlaylistChanged(name));
            }
        }
    }
    let mut insert = conn.prepare(
        "INSERT INTO playlist_tracks (playlist_id, track_id, position) VALUES (?1, ?2, ?3)",
    )?;
    for playlist in playlists {
        conn.execute(
            "DELETE FROM playlist_tracks WHERE playlist_id = ?1",
            [playlist.id],
        )?;
        for &(track_id, position) in &playlist.before {
            insert.execute(params![playlist.id, track_id, position])?;
        }
        touch_playlist(conn, playlist.id)?;
    }
    Ok(UndoResult::Restored)
}

fn restore_saved_search(conn: &Connection, removal: &SavedSearchRemoval) -> Result<UndoResult> {
    if !saved_searches::try_restore_row(conn, &removal.search)? {
        return Ok(UndoResult::SavedSearchChanged);
    }
    saved_search_seen::restore_rows(conn, removal.search.id, &removal.seen)?;
    Ok(UndoResult::Restored)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{self, saved_search_seen, saved_searches, PlaylistEntryKey};

    fn fixture() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.pragma_update(None, "foreign_keys", true).unwrap();
        db::init_schema(&conn).unwrap();
        db::migrate_schema(&conn).unwrap();
        conn.execute_batch(
            "INSERT INTO feeds (id, feed_url) VALUES (1, 'https://example.test/feed');
             INSERT INTO tracks (id, feed_id, item_guid, track_title)
             VALUES (1, 1, 'one', 'Title'), (2, 1, 'two', 'Second'), (3, 1, 'three', NULL);
             INSERT INTO playlists (id, name, created_at, updated_at)
             VALUES (1, 'First', 20, 20), (2, 'Second', 21, 21);
             INSERT INTO playlist_tracks (playlist_id, track_id, position)
             VALUES (1, 2, 13), (1, 1, 10), (1, 1, 12), (1, 3, 14),
                    (2, 2, 0), (2, 1, 1), (2, 3, 2);",
        )
        .unwrap();
        conn
    }

    fn all_playlist_rows(conn: &Connection) -> [PlaylistRows; 2] {
        [
            playlist_rows(conn, 1).unwrap(),
            playlist_rows(conn, 2).unwrap(),
        ]
    }

    #[test]
    fn adr_0131_playlist_removals_restore_raw_positions_and_duplicate_tracks() {
        let mut conn = fixture();
        let before = all_playlist_rows(&conn);
        let single = db::playlist_remove_at(&mut conn, 1, 12).unwrap().unwrap();
        assert_eq!(
            playlist_rows(&conn, 1).unwrap(),
            [(1, 10), (2, 12), (3, 13)]
        );
        assert!(db::playlist_remove_at(&mut conn, 1, 11).unwrap().is_none());
        assert_eq!(restore(&mut conn, &single).unwrap(), UndoResult::Restored);
        assert_eq!(all_playlist_rows(&conn), before);

        let entries = [
            PlaylistEntryKey {
                track_id: 1,
                position: 10,
            },
            PlaylistEntryKey {
                track_id: 2,
                position: 13,
            },
            PlaylistEntryKey {
                track_id: 1,
                position: 12,
            },
        ];
        let selection = db::playlist_remove_entries(&mut conn, 1, &entries)
            .unwrap()
            .unwrap();
        assert_eq!(
            restore(&mut conn, &selection).unwrap(),
            UndoResult::Restored
        );
        assert_eq!(all_playlist_rows(&conn), before);

        let everywhere = db::playlist_remove_track_everywhere(&mut conn, 1)
            .unwrap()
            .unwrap();
        assert!(db::playlist_remove_track_everywhere(&mut conn, 1)
            .unwrap()
            .is_none());
        db::playlist_rename(&conn, 2, "Renamed").unwrap();
        conn.execute("UPDATE playlists SET updated_at = 0", [])
            .unwrap();
        assert_eq!(
            restore(&mut conn, &everywhere).unwrap(),
            UndoResult::Restored
        );
        assert_eq!(all_playlist_rows(&conn), before);
        let updated: i64 = conn
            .query_row("SELECT MIN(updated_at) FROM playlists", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert!(updated > 0);
        assert_eq!(
            playlist_identity(&conn, 2).unwrap(),
            Some((21, "Renamed".into()))
        );
    }

    #[test]
    fn adr_0131_playlist_conflicts_refuse_the_whole_undo() {
        for change in 0..5 {
            let mut conn = fixture();
            let removed = db::playlist_remove_track_everywhere(&mut conn, 1)
                .unwrap()
                .unwrap();
            match change {
                0 => db::playlist_append(&conn, 2, 3).unwrap(),
                1 => db::playlist_reorder(&mut conn, 2, 0, 1).unwrap(),
                2 => {
                    db::playlist_remove_at(&mut conn, 2, 0).unwrap();
                }
                3 => db::playlist_delete(&conn, 2).unwrap(),
                _ => {
                    conn.execute("UPDATE playlists SET created_at = 22 WHERE id = 2", [])
                        .unwrap();
                }
            }
            let before = all_playlist_rows(&conn);
            assert_eq!(
                restore(&mut conn, &removed).unwrap(),
                UndoResult::PlaylistChanged("Second".into()),
                "{change}",
            );
            assert_eq!(all_playlist_rows(&conn), before, "{change}");
        }

        let mut conn = fixture();
        let removed = db::playlist_remove_track_everywhere(&mut conn, 1)
            .unwrap()
            .unwrap();
        conn.execute("DELETE FROM tracks WHERE id = 1", []).unwrap();
        let before = all_playlist_rows(&conn);
        assert_eq!(
            restore(&mut conn, &removed).unwrap(),
            UndoResult::PlaylistChanged("First".into())
        );
        assert_eq!(all_playlist_rows(&conn), before);
    }

    #[test]
    fn adr_0131_saved_search_restores_the_row_and_seen_results() {
        let mut conn = fixture();
        for keys in [
            None,
            Some(BTreeSet::new()),
            Some(BTreeSet::from(["result".into()])),
        ] {
            let id = saved_searches::insert_saved_search(
                &conn,
                "ambient",
                saved_searches::StoredStartTab::Tracks,
                123,
            )
            .unwrap();
            saved_searches::rename_saved_search(&conn, id, "Ambient set").unwrap();
            if let Some(keys) = keys {
                saved_search_seen::mark_seen(&conn, id, &keys).unwrap();
            }
            let before = saved_searches::saved_searches(&conn).unwrap();
            let seen = saved_search_seen::read_seen(&conn, id).unwrap();
            let removed = saved_searches::delete_saved_search(&conn, id)
                .unwrap()
                .unwrap();
            assert!(saved_search_seen::read_seen(&conn, id).unwrap().is_none());
            assert!(saved_searches::delete_saved_search(&conn, id)
                .unwrap()
                .is_none());
            assert_eq!(restore(&mut conn, &removed).unwrap(), UndoResult::Restored);
            assert_eq!(saved_searches::saved_searches(&conn).unwrap(), before);
            assert_eq!(saved_search_seen::read_seen(&conn, id).unwrap(), seen);
            saved_searches::delete_saved_search(&conn, id).unwrap();
        }
    }

    #[test]
    fn adr_0131_saved_search_conflicts_refuse_an_existing_id_or_name() {
        for (id, name) in [(1, "Other name"), (2, "éTÉ")] {
            let mut conn = fixture();
            let old_id = saved_searches::insert_saved_search(
                &conn,
                "old",
                saved_searches::StoredStartTab::Releases,
                1,
            )
            .unwrap();
            assert_eq!(old_id, 1);
            saved_searches::rename_saved_search(&conn, old_id, "Été").unwrap();
            saved_search_seen::mark_seen(&conn, old_id, &BTreeSet::from(["old-result".into()]))
                .unwrap();
            let removed = saved_searches::delete_saved_search(&conn, old_id)
                .unwrap()
                .unwrap();
            let conflict = StoredSavedSearch {
                id,
                name: name.into(),
                query: "new".into(),
                start_tab: saved_searches::StoredStartTab::Artists,
                created_at: 2,
            };
            assert!(saved_searches::try_restore_row(&conn, &conflict).unwrap());
            saved_search_seen::mark_seen(&conn, id, &BTreeSet::from(["new-result".into()]))
                .unwrap();
            let before = saved_searches::saved_searches(&conn).unwrap();
            let seen = saved_search_seen::read_seen(&conn, id).unwrap();
            assert_eq!(
                restore(&mut conn, &removed).unwrap(),
                UndoResult::SavedSearchChanged
            );
            assert_eq!(saved_searches::saved_searches(&conn).unwrap(), before);
            assert_eq!(saved_search_seen::read_seen(&conn, id).unwrap(), seen);
        }
    }

    #[test]
    fn adr_0131_removal_and_undo_messages() {
        use crate::view_models::app_events::RemovalWords;

        let mut conn = fixture();
        let cases = [
            (
                db::playlist_remove_at(&mut conn, 1, 12).unwrap().unwrap(),
                false,
                "Removed \"Title\" from \"First\".",
                "Put back \"Title\" in \"First\".",
            ),
            (
                db::playlist_remove_at(&mut conn, 1, 13).unwrap().unwrap(),
                false,
                "Removed this track from \"First\".",
                "Put back this track in \"First\".",
            ),
            (
                db::playlist_remove_track_everywhere(&mut conn, 1)
                    .unwrap()
                    .unwrap(),
                true,
                "Removed \"Title\" from 2 playlists.",
                "Put back \"Title\" in 2 playlists.",
            ),
        ];
        for (removed, from_all_playlists, removed_words, restored_words) in cases {
            let words = RemovalWords::for_rows(&removed, from_all_playlists);
            assert_eq!(words.removed, removed_words);
            assert_eq!(words.undo_result(Ok(UndoResult::Restored)), restored_words);
        }

        let mut conn = fixture();
        db::playlist_remove_at(&mut conn, 2, 1).unwrap();
        let removed = db::playlist_remove_track_everywhere(&mut conn, 1)
            .unwrap()
            .unwrap();
        let words = RemovalWords::for_rows(&removed, true);
        assert_eq!(words.removed, "Removed \"Title\" from \"First\".");
        assert_eq!(words.restored, "Put back \"Title\" in \"First\".");
        assert_eq!(
            words.undo_result(Ok(UndoResult::PlaylistChanged("Other".into()))),
            "Undo changed nothing. The playlist \"Other\" changed after the removal.",
        );
        assert_eq!(
            words.undo_result(Err("Read failed.".into())),
            "Undo changed nothing. Read failed."
        );

        let mut conn = fixture();
        let entries = [
            PlaylistEntryKey {
                track_id: 1,
                position: 10,
            },
            PlaylistEntryKey {
                track_id: 1,
                position: 12,
            },
            PlaylistEntryKey {
                track_id: 2,
                position: 13,
            },
        ];
        let removed = db::playlist_remove_entries(&mut conn, 1, &entries)
            .unwrap()
            .unwrap();
        let words = RemovalWords::for_rows(&removed, false);
        assert_eq!(words.removed, "Removed 3 tracks from \"First\".");
        assert_eq!(words.restored, "Put back 3 tracks in \"First\".");

        let id = saved_searches::insert_saved_search(
            &conn,
            "query",
            saved_searches::StoredStartTab::Artists,
            1,
        )
        .unwrap();
        saved_searches::rename_saved_search(&conn, id, "Name").unwrap();
        let removed = saved_searches::delete_saved_search(&conn, id)
            .unwrap()
            .unwrap();
        let words = RemovalWords::for_rows(&removed, false);
        assert_eq!(words.removed, "Deleted the saved search \"Name\".");
        assert_eq!(words.restored, "Put back the saved search \"Name\".");
        assert_eq!(
            words.undo_result(Ok(UndoResult::SavedSearchChanged)),
            "Undo changed nothing. The saved searches changed after the deletion.",
        );
    }
}
