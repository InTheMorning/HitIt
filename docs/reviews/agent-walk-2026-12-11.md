# Agent Walk Of The Open Checks - 2026-12-11

Status: record of an agent walk. This walk closes no gate. Each visual gate stays open until a person walks it.
[Pending human checks](../pending-human-checks.md) owns each check, and this record gives the agent results.

## Method

- Binary: the release build of HEAD `9636b42`.
- Six walks used the Xvfb displays :92 to :98 with openbox. Each walk had its own scratch `HOME`, `XDG_CONFIG_HOME`,
  `XDG_DATA_HOME`, `XDG_CACHE_HOME` and music folder. No walk touched the Library of the operator.
- mpv had a null audio output, so no walk proves sound.
- A stub of the desktop settings service (`org.freedesktop.portal.Settings`) changed high contrast and reduced motion
  while HitIt ran.
- Five walks had a ChatGPT walker. The main agent did the walk of the animated cover. It also examined the screenshots
  of each defect and of most Pass results. The results that come only from a walker report have the mark (W).
- [screenshots/agent-walk-2026-12-11](screenshots/agent-walk-2026-12-11/) keeps only the screenshots of the defects.

## Defects Found

1. **The Show cards are not readable at 390 px while the side panel is open.** The cards Source, Live Metadata and
   Stream become strips of about 25 px, in Dark and Light. The panel is the Cuelist or the details of a card, and it
   is open first. With the panel closed, the cards are readable. Screenshots: `show-390-panel-open.png`,
   `show-390-panel-closed.png`.
2. **The status lines of the Show cards are cut with no ellipsis.** At 940 px, a line shows "The encoder is not con".
   The second line of Live Metadata is also cut at 1440 px. Screenshot: `show-940-cut-status-lines.png`.
3. **An animated cover does not move on an Index release page** (section 30 V3). The cover of "18 Sundays" is a GIF of
   6 frames, and the rays of its sun turn. In 9 screenshots the glow changes, but the cover stays on its first
   frame.

   `index_remote_detail_hero_image` in `src/app/search_dispatch.rs` always asks for the still image. No walk
   examined a Library page with an animated cover. Screenshots: `animated-cover-source-frames.png`,
   `animated-cover-page-first.png`, `animated-cover-page-later.png`.
4. **A failed download gives no cause** (section 8, packet 039 V3). The line reads "The app could not download The
   Path: feed command failed: Downloaded feed had 1 tracks but none could be downloaded/tagged; reverted download".
   V3 asks for the host and the HTTP status, and it does not permit "feed command failed". The text comes from
   `src/subscribe_service.rs`. Screenshot: `window-group-after-download.png`.
   The cause is known now, and it was not an HTTP error. MusicIndex had an older copy of the feed with a different item
   GUID, so the app did not find the track in the RSS. The task file gives the two GUIDs and the dates.
5. **The Releases page shows the raw HTML of an error response.** When the Index gives HTTP 503 with an HTML body, the
   full body shows below the sentence "MusicIndex did not answer the request for more releases." The walk used a
   local test endpoint. Screenshot: `releases-raw-html-error.png`.
6. **A sort change does not go to the top of the list.** On Releases, "In Library", at the top of the list, "Newest" to
   "A to Z" starts at "Jimmy V" and not at "Aged Friends & Old Whiskey". A change to "Oldest" shows the end of the list.
   The database walk below found it. Public playlists and Artists, "In Library", started at the top. The screenshots show
   the Library of the operator, so they are not in the repository.

7. **The sidebar keeps the mark of a later list after Back.** Steps: Releases, a release page, Artists, Back. The
   release page shows, and the sidebar marks Artists. The task file gives the cause.
8. **A drag held over "My playlists" opens nothing from a playlist page.** An entry of one playlist thus cannot go to a
   different playlist by a drag (ADR 0083 task 008 V4). After defect 7, the same occurs from a release page.
9. **The drag preview is not at the pointer.** It was approximately 100 to 190 px to the left of the pointer.

### Fix Tasks

| Defect | Task |
| --- | --- |
| 1 and 2 | [ADR 0063 task 006](../tasks/adr-0063-task-006-show-cards-readable-beside-the-panel.md) |
| 3 | [ADR 0124 task 002](../tasks/adr-0124-task-002-an-animated-cover-moves-in-the-page-header.md) |
| 4 | [ADR 0116 task 001](../tasks/adr-0116-task-001-a-failed-download-names-its-cause.md) |
| 5 | [ADR 0116 task 002](../tasks/adr-0116-task-002-an-http-error-shows-no-page-source.md) |
| 6 | [ADR 0116 task 004](../tasks/adr-0116-task-004-a-sort-change-starts-at-the-top.md) |
| 7 and 8 | [ADR 0116 task 005](../tasks/adr-0116-task-005-the-sidebar-marks-the-list-of-the-page.md) |
| 9 | [ADR 0124 task 003](../tasks/adr-0124-task-003-the-drag-preview-stays-at-the-pointer.md) |
| Open point 5 | [ADR 0116 task 006](../tasks/adr-0116-task-006-each-submitted-search-keeps-its-page.md) |
| ADR 0116 task 001, open point 1 | [ADR 0116 task 007](../tasks/adr-0116-task-007-a-release-download-takes-the-present-rss.md) |
| Open point 2 | [ADR 0116 task 003](../tasks/adr-0116-task-003-a-group-keeps-the-name-of-its-feed.md) |

## Open Points

The operator accepted the recommendations of points 1, 3 and 4 on 2026-12-11.

1. **The Source card counts the full Library, not the cue.** The cue had 2 tracks, and the card showed "5 tracks
   ready". The Library had 5 tracks.

   `src/view_models/show.rs` takes the count from the report of the Library tracks that
   have payment routes. The main agent found no rule for this count. Recommendation: count the tracks of the cue when
   HitIt is the player. Screenshot: `source-card-count.png`.
   Answer, 2026-12-11: yes. [ADR 0107 task 002](../tasks/adr-0107-task-002-the-source-card-counts-the-cue.md) owns the change.
2. **The heading of a window group changes after a download.** The heading changed from "zaza · 2 singles" to
   "Zazawowow · 2 singles" after one of its singles came into the Library.

   `row_window_facts` in `src/view_models/window_groups.rs` takes the artist name of the Library when the Library has
   the feed, and the title of the named feed when it does not. Screenshots:
   `window-group-before-download.png`, `window-group-after-download.png`.
   Answer, 2026-12-11: ADR 0116 Decision 9.3 already gives the rule. The title is the artist name of the key.
   The key is the feed, so "zaza" must stay. The code of the singles groups has the same fault.
3. **Section 29 V3 and the unit of the count.** The count is of releases. A batch of 3 releases shows "1 of 3 done", but
   one album shows "0 of 1 done" until its last track. The check text speaks of an album with "1 of 9 done".
   ADR 0101 task 007 records the count of jobs as a choice of the main agent. Recommendation: change the check text.
   Answer, 2026-12-11: yes. The text of V3 now names releases.
4. **Section 3 has no procedure that can run.** Its fixture needs schema 12, and the app has schema 36. Decision 6
   of the Operator Run Sheet asked about it.
   Answer, 2026-12-11: retire the check.
5. **A second submitted search replaces the first one in the history.** Steps: search "deathdreams" with Enter, search
   "ledbetter" with Enter, Back. Artists shows, the page before the first search. ADR 0084 task 030 V4 expects the first
   search.

   The records do not agree. ADR 0087 task 003 says that Enter on the search page replaces its text in place, and
   `replace_active_search_or_push` in `src/view_models/workspace/nav.rs` does this. ADR 0116 Decision 24 says that Enter
   keeps the page in the stack. Recommendation: after Enter, the next different search gets a new history entry. A run
   while the curator types still replaces the text in place.
   Answer, 2026-12-11: yes. [ADR 0116 task 006](../tasks/adr-0116-task-006-each-submitted-search-keeps-its-page.md) owns the change.
6. **The sidebar mark of the results page.** A results page keeps the mark of the list before it. Recommendation: mark
   "Search".
   Answer, 2026-12-11: yes. [ADR 0116 task 005](../tasks/adr-0116-task-005-the-sidebar-marks-the-list-of-the-page.md) owns the change.

## Results By Section

| Section | Pass | Fail, not proven or not walked |
| --- | --- | --- |
| 4 | - | V3 not proven: the app got HTTP 503 from `musicbrainz.org` for several lookups, and one lookup found no match |
| 6, ADR 0086 | - | Packet 001 V1 and V2 and packet 003 V1 and V8: the walk did not record the loading states. Packet 003 V10: the rows stay and the error has "Try again", but no screenshot proves the new page. Packet 004 V6: the row and the main action change in place, but one of the two downloads failed. Packet 005 V6: "2+ Singles" selects 2 releases |
| 6, ADR 0087 | Packet 005 V6. Packet 004 V7 (W) | Packet 003 V2: no row of the old text in the screenshots, which have gaps of 0.55 to 0.96 s (W). Packet 004 V8: the click on a row was not recorded |
| 7 | Packet 035 V3 | Packet 035 V2: the visible rows stay in the group. Not each row was examined |
| 8, packet 038 | V4 | V1 needs the operator database. V2 and V3: as packet 035 V2. V5: the visible results are correct |
| 8, packet 039 | V2. V4: "Downloaded 10 of 40, 30 stopped" | V1: 57 Fountain singles completed with no failure, but the check asks for Wavlake singles. V3: fail, defect 4 |
| 14 | The two items, in Light | - |
| 18 | Names with and without spaces, in Releases, search, saved searches and the Inbox | - |
| 19 | Steps 7 to 13 | Audio: no walk can prove silence |
| 27 | V1 (System in Dark), V3 | V2: weak evidence. The download ring of ADR 0124 task 001 must not turn in any setting |
| 28 | V1: one release shows Dec 7 in Auckland and Dec 6 in Los Angeles | - |
| 29 | V3 for a batch of 3 releases, in Light and Dark | V1 and V4: a local playlist has no loading rows |
| 30 | V4 in Dark and Light: brown for a release, teal for a track, purple for an artist. V6 | V3: fail, defect 3. V1: no comparison with musicindex.org |
| 56 | Steps 3 to 6 at 390 px, in Dark and Light | Step 7: no fault in the control or the buttons. No earlier picture was available. Defects 1 and 2 are on the same page |
| 58, Light | V2, V3, V4 and the empty registry. V1 for each form that the walk reached | V1 for the Studio live item editor: it needs a Studio pairing |

A download of a Wavlake single works again. The HTTP 403 of the walk of 2026-11-17 did not occur.

## Walk With A Copy Of The Operator Database

The operator gave a copy of the database on 2026-12-11. The walk used working copies of it, with the show event rows
removed, in Dark at 1120 px. The debug build of `35d976c` ran. The copy held no audio files.

| Check | Agent result |
| --- | --- |
| Section 8, packet 038 V1 | Correct on a copy where the walk put the Haleen singles back into the Library. "In Library" shows two Haleen groups, with 56 and 20 singles. In "All", the second group shows "20 of 40". The operator database holds feeds 109 to 128, but none of their tracks is in the Library now |
| Section 12, packet 1 | Fail on Releases, "In Library": defect 6 |
| Section 12, packet 3, migration | The operator database was at schema 35, so migration 24 ran before. Migration 36 ran on the copy with no error, and the playlist sequence stayed |
| Section 12, packet 3, moves | Correct: the two menu entries, Alt+Up, Alt+Down, and a drag with the focus on a row. After the drop, a tooltip showed the name of the row that was there before |
| Section 12, packet 5 | Correct: on "Red Wings" (8 tracks) with "Reverse", the tracks 8, 6 and 3 went into the playlist in this sequence |
| Section 12, packet 6 | Not proven: the Haleen feed page shows "A to Z" and no "Newest", because its Index rows have no date. No feed page with only Library rows and no name level page with 8 releases is in the database |
| Section 12, packet 7 | Not proven: "DFB Volume 2" is the only Library release name with a number |

## Section 2 With The Same Database

This walk used the release build of `9636b42` at 1440 px in Dark, and a part in Light and at 480 px. The mark (W) shows a
result that comes only from a walker report. The packets are older than the present shell, so some steps have a different
place now. The Walk Log of the [run record](orchestrated-run-2026-10-20.md) holds the earlier results.

| Packet | Correct | Not correct, in part or replaced |
| --- | --- | --- |
| ADR 0083 task 006 | V1, V3, V4, V10, V11 | V9 in part: no comparison with an Index release page. V12 in part: Light at 480 px has no overlap, and the larger type sizes were not examined |
| ADR 0083 task 007 | V1, V2, V4, V5 (no click on "Move Up") | V6 replaced (ADR 0116 Decision 1). The Play icon of V1 is replaced (ADR 0116 Decision 16). V11 in part, as task 006 V12 |
| ADR 0083 task 008 | V1a, V1b, V1c, V2, V3, V6 (W) | V1d: defect 7. V4 and V5: defect 8. V1 shows the title, with defect 9 |
| ADR 0084 packet 010 | V6 | V7 in part: correct for Back. After Forward, the tab was "All" and not "Releases" |
| Packet 012 | V4 (W) | - |
| Packets 016, 017 and 028 | - | 016 V7, 017 V7 and 028 V4 in part: the Library rows stay, and "Try again" shows |
| Packet 021 | V2 | - |
| Packet 022 | V2, V3 | - |
| Packet 025 | V1, V2, V4 (W) | - |
| Packet 029 | V3, V5 (W) | - |
| Packet 030 | V1, V2 (W) | V4: open point 5. V5 in part: Back keeps the scroll position, and a new open starts at the top |
| Packet 031 | V4, V5, V6, V7, V8 (W) | V1: the singles group row was not examined. V2 in part: the menus were not compared. V9 replaced (ADR 0116 Decision 1) |
| Packet 032 | V1, V3, V4 | V2 in part: no row that is not downloaded had a known duration. V5 in part: the section "Matched by name" and its note show, on a group that also has an artist feed. V7 in part, as task 006 V12 |
| Packet 033 | V6 | V8 replaced (ADR 0116 Decision 1) |

Each check of section 2 that is not in this table and not in the Walk Log was not walked.

### Observations With No Conclusion

- "New Playlist" in a row menu puts the focus on "Back" and not in the name field. Text that a person types is lost until
  a click in the field.
- The page "This Is It" shows the line "Also named: 83685084-baf9-5932-ba75-08453d6eedc1". This is a GUID and not a name.
- At 480 px, the toolbar title has the width of one or two characters.
- On Artists, "All", the row "Jimmy V" says "Not in Library", and the release "Jimmy V - Music" is in the Library.
- The feed pages of Haleen show the words "(itunes_author)" and "(channel)" on each release row.
