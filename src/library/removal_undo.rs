//! The undo of the latest removal in the Library (ADR 0131).

use std::sync::Arc;

use gpui::Context;

use super::LibraryApp;
use crate::application::command_context::CommandContext;
use crate::application::commands::playlist::UndoPlaylistRemoval;
use crate::db::removal_undo::{self, RemovedRows, UndoResult};
use crate::presentation::present_command;
use crate::view_models::app_events::{AppEvent, AppEventOwner, RemovalWords};
use crate::view_models::search_results::SavedSearchId;

#[derive(Clone)]
struct UndoRecord {
    id: u64,
    rows: Arc<RemovedRows>,
    words: RemovalWords,
}

#[derive(Default)]
pub(super) struct RemovalUndo {
    last_id: u64,
    held: Option<UndoRecord>,
}

impl RemovalUndo {
    fn record(&mut self, rows: RemovedRows, from_all_playlists: bool) -> AppEvent {
        self.last_id += 1;
        let id = self.last_id;
        let words = RemovalWords::for_rows(&rows, from_all_playlists);
        let mut event = AppEvent::now(AppEventOwner::Removal, words.removed.clone());
        event.undo_id = Some(id);
        self.held = Some(UndoRecord {
            id,
            rows: Arc::new(rows),
            words,
        });
        event
    }

    fn take(&mut self, expected_id: Option<u64>) -> Option<UndoRecord> {
        if expected_id.is_some() && expected_id != self.id() {
            return None;
        }
        self.held.take()
    }

    fn id(&self) -> Option<u64> {
        self.held.as_ref().map(|record| record.id)
    }

    fn finish(&mut self, record: UndoRecord, result: Result<UndoResult, String>) -> AppEvent {
        let restored = matches!(result, Ok(UndoResult::Restored));
        let event = AppEvent::now(AppEventOwner::Removal, record.words.undo_result(result));
        if !restored && self.last_id == record.id {
            self.held = Some(record);
        }
        event
    }
}

impl LibraryApp {
    pub(crate) fn removal_undo_id(&self) -> Option<u64> {
        self.removal_undo.id()
    }

    pub(super) fn record_removal(
        &mut self,
        rows: RemovedRows,
        from_all_playlists: bool,
        cx: &mut Context<Self>,
    ) {
        let event = self.removal_undo.record(rows, from_all_playlists);
        cx.emit(super::LibraryAppEvent::AppEvent(event));
    }

    pub(crate) fn undo_removal(
        &mut self,
        expected_id: Option<u64>,
        cx: &mut Context<Self>,
    ) -> Option<SavedSearchId> {
        let record = self.removal_undo.take(expected_id)?;
        cx.notify();
        match record.rows.as_ref() {
            RemovedRows::Playlists(removal) => {
                let ids = removal
                    .playlists
                    .iter()
                    .map(|playlist| playlist.id)
                    .collect();
                let command = UndoPlaylistRemoval {
                    conn: Arc::clone(&self.conn),
                    removed: Arc::clone(&record.rows),
                };
                let error_record = record.clone();
                present_command(
                    &self.command_runner,
                    command,
                    CommandContext::next(),
                    cx,
                    move |this, result, cx| {
                        if result == UndoResult::Restored {
                            this.reload_changed_playlists(ids, cx);
                        }
                        this.finish_removal_undo(record, Ok(result), cx);
                    },
                    move |this, error, cx| {
                        this.finish_removal_undo(error_record, Err(error.to_string()), cx);
                    },
                );
                None
            }
            RemovedRows::SavedSearch(removal) => {
                let id = SavedSearchId(removal.search.id);
                let result = self
                    .conn
                    .lock()
                    .map_err(|error| error.to_string())
                    .and_then(|mut conn| {
                        removal_undo::restore(&mut conn, &record.rows)
                            .map_err(|error| format!("{error:#}"))
                    });
                let restored = matches!(result, Ok(UndoResult::Restored));
                if restored {
                    self.reload_saved_searches();
                }
                self.finish_removal_undo(record, result, cx);
                restored.then_some(id)
            }
        }
    }

    fn finish_removal_undo(
        &mut self,
        record: UndoRecord,
        result: Result<UndoResult, String>,
        cx: &mut Context<Self>,
    ) {
        let event = self.removal_undo.finish(record, result);
        cx.emit(super::LibraryAppEvent::AppEvent(event));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::removal_undo::SavedSearchRemoval;
    use crate::db::saved_searches::{StoredSavedSearch, StoredStartTab};

    fn removed(id: i64) -> RemovedRows {
        RemovedRows::SavedSearch(SavedSearchRemoval {
            search: StoredSavedSearch {
                id,
                query: "ambient".into(),
                start_tab: StoredStartTab::Tracks,
                created_at: 1,
                name: format!("Search {id}"),
            },
            seen: std::collections::BTreeSet::new(),
        })
    }

    #[test]
    fn adr_0131_only_the_latest_removal_can_be_undone() {
        let mut undo = RemovalUndo::default();
        assert!(undo.take(None).is_none());
        let first = undo.record(removed(1), false);
        let second = undo.record(removed(2), false);
        assert!(second.undo_id > first.undo_id);
        assert!(undo.take(first.undo_id).is_none());
        let record = undo.take(None).unwrap();
        assert_eq!(Some(record.id), second.undo_id);
        assert!(undo.take(None).is_none());
        undo.finish(record, Ok(UndoResult::SavedSearchChanged));
        assert_eq!(undo.id(), second.undo_id);
        let record = undo.take(None).unwrap();
        undo.finish(record, Err("Database error.".into()));
        let record = undo.take(None).unwrap();
        undo.finish(record, Ok(UndoResult::Restored));
        assert!(undo.take(None).is_none());
    }

    #[test]
    fn adr_0131_undo_failure_cannot_replace_a_later_removal() {
        let mut undo = RemovalUndo::default();
        undo.record(removed(1), false);
        let older = undo.take(None).unwrap();
        let later = undo.record(removed(2), false);
        let newer = undo.take(None).unwrap();
        undo.finish(older, Ok(UndoResult::SavedSearchChanged));
        assert!(undo.take(None).is_none());
        undo.finish(newer, Ok(UndoResult::SavedSearchChanged));
        assert_eq!(undo.id(), later.undo_id);
    }
}
