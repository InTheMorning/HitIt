//! Song parts stored for each show feed (ADR 0128 Decision 2).

use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};

pub(crate) const COLUMNS: &[(&str, &[&str])] = &[("show_value_split", &["feed_guid", "song_part"])];

pub(crate) fn apply(conn: &Connection) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE show_value_split (
            feed_guid TEXT PRIMARY KEY NOT NULL,
            song_part INTEGER NOT NULL CHECK (typeof(song_part) = 'integer' AND song_part BETWEEN 0 AND 100)
        )",
    )
    .context("create the show value split table")
}

pub(crate) fn read(conn: &Connection, feed_guid: &str) -> Result<Option<u32>> {
    conn.query_row(
        "SELECT song_part FROM show_value_split WHERE feed_guid = ?1",
        [feed_guid],
        |row| row.get(0),
    )
    .optional()
    .context("read the song part of the show feed")
}

pub(crate) fn write(conn: &Connection, feed_guid: &str, song_part: u32) -> Result<()> {
    conn.execute(
        "INSERT INTO show_value_split (feed_guid, song_part) VALUES (?1, ?2)
         ON CONFLICT(feed_guid) DO UPDATE SET song_part = excluded.song_part",
        params![feed_guid, song_part],
    )
    .context("store the song part of the show feed")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr_0128_migration_37_stores_one_valid_song_part_per_feed() {
        let conn = Connection::open_in_memory().unwrap();
        super::super::upgrades::create_fixture(&conn, 36).unwrap();
        super::super::migrate_schema_to(&conn, 37).unwrap();
        super::super::upgrades::verify_target(&conn, 37).unwrap();
        assert_eq!(read(&conn, "first").unwrap(), None);
        for part in [0, 90, 100] {
            write(&conn, "first", part).unwrap();
            assert_eq!(read(&conn, "first").unwrap(), Some(part));
        }
        write(&conn, "second", 80).unwrap();
        assert!(write(&conn, "first", 101).is_err());
        for part in ["-1", "9.5"] {
            assert!(conn
                .execute("UPDATE show_value_split SET song_part = ?1", [part])
                .is_err());
        }
        assert_eq!(read(&conn, "first").unwrap(), Some(100));
        assert_eq!(read(&conn, "second").unwrap(), Some(80));
    }
}
