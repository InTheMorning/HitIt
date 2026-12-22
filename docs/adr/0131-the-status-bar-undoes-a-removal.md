# ADR 0131: The Status Bar Undoes A Removal

## Status

Proposed - 2026-12-22. The orchestrator session asked for this record. It
changes no code. The operator accepts it before a task builds it.

- Bar: crosses modules. The rule binds each removal of the app, the status bar
  and the keyboard. An agent can also make the opposite choice by mistake and
  add a confirmation to a removal that has an undo.
- Applies: musicindex ADR 0139 R-NOTICE-3 and R-NOTICE-5 items 2 and 3.
- Uses: musicindex ADR 0080 R-ACT-3 and ADR 0085 R-CONFIRM-1 for each removal
  that keeps its confirmation.
- Uses: [ADR 0124](0124-the-design-language-follows-the-shared-rules.md)
  Decision 7, the one status bar.

Terms:

- **Undo**: the action that puts back the state before the last removal.
- **Exact state**: each stored row that the removal deleted or changed, with
  the same id and the same position. The time of the last change of a playlist
  is not part of it.

## Context

HitIt has no undo of a removal. The key Ctrl+Z does an undo only in a text
field (`src/app/keyboard.rs`). The removal of entries from a playlist has no
confirmation and no undo. The deletion of a saved search has a confirmation.

## Decision

### 1. The status bar shows Undo

After a removal of the first table in Decision 4, the status bar shows the
result of the removal and the button **Undo**. HitIt adds no other surface for
the undo.

### 2. Ctrl+Z does the same undo

Ctrl+Z (Cmd+Z on macOS) does the undo of Decision 1. When a text field has the
focus, Ctrl+Z undoes the text and does not undo the removal.

### 3. There is one undo

HitIt keeps one undo. There is no redo and no timer. A new removal of the first
table in Decision 4 replaces the undo. The end of the app ends the undo.

### 4. An undo gives back the exact state

These removals have an undo:

| Removal | State that the undo puts back |
|---|---|
| Remove one track or the selected tracks from a playlist | The entries, at their earlier positions |
| "Remove from all playlists" of a track that its feed removed | The entries in each playlist, at their earlier positions |
| Delete a saved search | The saved search with its id, its name, its query, its first tab and its time, and its list of seen results |

When the playlist changed after the removal, the earlier positions can be
incorrect. The undo then changes nothing, and the status bar gives the cause.

These removals have no undo:

| Removal | Cause |
|---|---|
| Delete a playlist | The deletion also deletes the RSS check runs of the playlist, and the Show cue that came from it. |
| Remove a track or a release from the Library | The removal moves files to the audio cache, and a different program can delete the files there ([ADR 0100](0100-a-removal-moves-the-audio-file-to-the-audio-cache.md)). |
| Delete cached files | The files are not on the disk after the deletion. |
| Clear the Show cue | The cue has its own transport state (ADR 0068), and playback can start from a different source after the clear. |

A new removal has no undo until this table names it.

### 5. A removal with an undo has no confirmation

A removal of the first table has no confirmation. Each other removal keeps the
confirmation that it has now.

### 6. A later event does not end the undo

A later event can replace the text and the button in the status bar. Ctrl+Z
then still does the undo.

## Open Points For The Operator

1. Decisions 3, 4 and 5 are an orchestrator proposal, open for the operator,
   2026-12-11.
2. Decision 6 is a choice of the website session, open for the operator.
3. The two tables of Decision 4 are a proposal of the HitIt session.

## Consequences

- The deletion of a saved search loses its confirmation.
- The store gets one function that reads the rows of a removal before it
  deletes them, and one function that puts them back in one transaction.
- The status bar view model gets the undo as a typed action.

## Verification

This record has no test, because no code applies it. The task that builds it
gives these tests:

- Mechanical: for each removal of the first table, a store test compares the
  rows before the removal with the rows after the undo.
- Mechanical: an undo after a change of the playlist changes no row.
- Mechanical: Ctrl+Z in a text field does not send the undo action.
- Visual: the status bar shows the result and Undo at normal and narrow widths.
