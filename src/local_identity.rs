//! Local identity source-fact hydration helpers.
//!
//! This module maps `SQLite` source-fact rows into the GPUI-free `views` fact
//! types. It is intentionally below screen code and above raw DB helpers so
//! Library and local metadata sources do not duplicate provenance mapping.

#![warn(clippy::pedantic)]

use anyhow::Result;
use rusqlite::Connection;

use crate::db::{self, LocalIdentityOwner};
use crate::views::{IdentityIdFact, IdentityLinkFact, LocalIdentityFacts};

/// The identity links and identifiers of one owner, with the rows of each
/// source. The credit list is not here: the stored value projection owns it
/// (ADR 0076 packet 006).
pub(crate) fn facts_for_owner(
    conn: &Connection,
    identity_owner: LocalIdentityOwner,
) -> Result<LocalIdentityFacts> {
    let source_links = db::local_identity_links(conn, identity_owner)?
        .into_iter()
        .map(|row| IdentityLinkFact {
            entity_type: row.entity_type,
            entity_id: row.entity_id,
            position: row.position,
            link_type: row.link_type,
            url: row.url,
            label: crate::views::link_label_from_raw_json(row.raw_json.as_deref()),
            source: Some(row.source),
            extraction_path: row.extraction_path,
            observed_at: row.observed_at,
        })
        .collect();
    let source_ids = db::local_identity_ids(conn, identity_owner)?
        .into_iter()
        .map(|row| IdentityIdFact {
            entity_type: row.entity_type,
            entity_id: row.entity_id,
            position: row.position,
            scheme: row.scheme,
            value: row.value,
            source: Some(row.source),
            extraction_path: row.extraction_path,
            observed_at: row.observed_at,
        })
        .collect();
    Ok(LocalIdentityFacts {
        source_links,
        source_ids,
    })
}

pub(crate) fn feed_facts(conn: &Connection, feed_id: i64) -> Result<LocalIdentityFacts> {
    facts_for_owner(conn, LocalIdentityOwner::Feed(feed_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adr_0117_facts_for_owner_reads_label_from_stored_raw_json() -> anyhow::Result<()> {
        let conn = Connection::open_in_memory()?;
        db::init_schema(&conn)?;
        db::migrate_schema(&conn)?;
        conn.execute(
            "INSERT INTO feeds (feed_url, feed_guid, title) VALUES (?1, ?2, ?3)",
            rusqlite::params!["https://example.test/feed.xml", "feed-guid", "Feed"],
        )?;
        let feed_id = conn.last_insert_rowid();
        let mut conn = conn;
        db::replace_local_identity_links(
            &mut conn,
            LocalIdentityOwner::Feed(feed_id),
            "rss",
            &[db::LocalIdentityLinkInput {
                link_type: Some("funding".into()),
                url: Some("https://example.test/tip".into()),
                raw_json: Some(r#"{"label":"Tip jar"}"#.into()),
                ..Default::default()
            }],
        )?;

        let facts = facts_for_owner(&conn, LocalIdentityOwner::Feed(feed_id))?;

        assert_eq!(facts.source_links.len(), 1);
        assert_eq!(facts.source_links[0].label.as_deref(), Some("Tip jar"));
        Ok(())
    }
}
