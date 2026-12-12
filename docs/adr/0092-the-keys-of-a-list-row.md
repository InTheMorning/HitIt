# ADR 0092: The Keys Of A List Row

## Status

Accepted - 2026-11-08. The orchestrator session made this decision on 2026-11-08 to apply the keyboard reach invariant of [ADR 0090](archive/0090-one-list-bar-above-the-rows.md). The orchestrator session relayed it to this session, and on that date no person checked the keys. Implemented on 2026-11-08 for My playlists, Releases and the Inbox.

- Revised: 2026-11-14: each citation of a live rule of the six archived Music shell ADRs names the item of [ADR 0098](archive/0098-the-music-shell-pages-lists-and-search.md) that restates it. No rule changes.
- Changed by: [ADR 0102](0102-the-arrow-keys-move-in-a-grid-of-tiles.md), 2026-11-15. In a Tiles view, the arrow keys follow musicindex ADR 0078 R-GRIDKEY-1.
- Changed by: [ADR 0116](archive/0116-the-music-shell-pages-lists-and-search.md), 2026-11-25. My playlists has no sort and no reverse (Decision 5). Alt+Up and Alt+Down apply in the Rows view. Decision 3 states the change.

Artists has the list focus in its Rows view and its Tiles view. Public playlists, Live and Search have no list focus. Each has the keys when it has a list focus.

Public playlists, Live and Search differ from musicindex ADR 0061 R-LISTKEY-1 item 1, because they are not one Tab stop. [Task 001](../tasks/adr-0092-task-001-artists-list-focus.md) gave Artists the list focus. A subsequent task gives it to Public playlists, Live and Search.

A pointer menu owns its keys while it is open. The first entry takes the focus. Up and Down move through the entries, and Home and End go to the first and the last entry. Return and Space run the entry. No key of the list goes to the pane.

Uses: musicindex ADR 0061 R-LISTKEY-1.

## Context

ADR 0098 Invariants require that each control keeps its keyboard reach. The agent screenshot run of 2026-11-08 found these faults:

1. My playlists has no row in the Tab sequence. Tab goes from "New Playlist" back to the sidebar. A keyboard user cannot open a playlist, its row menu, "Move up" or "Move down".
2. A row menu opens only from its "…" button, which shows on a pointer hover. The menu of a list row stays out of the Tab sequence (ADR 0098 Invariants), so a keyboard user cannot open it.
3. The Curator Order of [ADR 0098](archive/0098-the-music-shell-pages-lists-and-search.md) Decision 5 has a drag, and the row menu has "Move up" and "Move down". With faults 1 and 2, no key moves a playlist.

## Decision

1. **My playlists takes the list focus of Releases.** Tab reaches the list, and the list is one Tab stop (R-LISTKEY-1 item 1). Up and Down move the focused row. Home and End go to the first and the last row (R-LISTKEY-1 item 2). Enter opens the focused row (R-LISTKEY-1 item 4). The focused row shows the focus ring, as on Releases.
2. **Shift+F10 and the Menu key open the row menu of the focused row.** These are the platform keys for a context menu. They apply to each list with a row menu on its rows. Escape closes the menu and gives the focus back to the row.
3. **Alt+Up and Alt+Down move the focused row in Curator Order.** They apply to My playlists in the view Rows ([ADR 0116](archive/0116-the-music-shell-pages-lists-and-search.md) Decision 5). The drag and "Move up" and "Move down" apply in the same condition. The focus stays on the moved row. In each other condition the keys do nothing.
4. The view model gives the availability of each key action. The renderer decides none of them (the Durable Set: typed action state).
5. **Right and Left on a tree row (R-LISTKEY-1 item 3).** On Releases, Right opens the focused singles group row and Left closes it. Left on a single of an open group gives the focus to its group row. ADR 0094 Decision 9 gives these keys for the singles group row.
6. **A chevron has no Tab stop (R-LISTKEY-1 item 6).** A chevron of a list row is not a Tab stop of its own.
7. **Other keys.** A list in v4vmm also has these keys: Shift+F10, the Menu key, Alt+Up, Alt+Down, Page Up, Page Down, Space and Cmd+A. R-LISTKEY-1 does not give them, and they do not conflict with it.

## Invariants

- Each row that has a row menu can open it from the keyboard.
- Each move that a drag can make, a key can also make.

## Non-Goals

- A key to move a track of a playlist. The playlist page has its own ADRs.
- A change of the Tab sequence of a page header.

## Verification

Mechanical: view-model tests give the availability of each key action in each state. Visual: the main agent checks each key on its own Xvfb display, and a person checks the keys in a desktop session.
