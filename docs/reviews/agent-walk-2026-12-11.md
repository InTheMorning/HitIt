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
   `src/subscribe_service.rs`. The cause of the failed download is not known. Screenshot:
   `window-group-after-download.png`.
5. **The Releases page shows the raw HTML of an error response.** When the Index gives HTTP 503 with an HTML body, the
   full body shows below the sentence "MusicIndex did not answer the request for more releases." The walk used a
   local test endpoint. Screenshot: `releases-raw-html-error.png`.

### Fix Tasks

| Defect | Task |
| --- | --- |
| 1 and 2 | [ADR 0063 task 006](../tasks/adr-0063-task-006-show-cards-readable-beside-the-panel.md) |
| 3 | [ADR 0124 task 002](../tasks/adr-0124-task-002-an-animated-cover-moves-in-the-page-header.md) |
| 4 | [ADR 0116 task 001](../tasks/adr-0116-task-001-a-failed-download-names-its-cause.md) |
| 5 | [ADR 0116 task 002](../tasks/adr-0116-task-002-an-http-error-shows-no-page-source.md) |

## Open Points

The operator accepted the recommendations of points 1, 3 and 4 on 2026-12-11. Point 2 stays open.

1. **The Source card counts the full Library, not the cue.** The cue had 2 tracks, and the card showed "5 tracks
   ready". The Library had 5 tracks.

   `src/view_models/show.rs` takes the count from the report of the Library tracks that
   have payment routes. The main agent found no rule for this count. Recommendation: count the tracks of the cue when
   HitIt is the player. Screenshot: `source-card-count.png`.
   Answer, 2026-12-11: yes. [ADR 0107 task 002](../tasks/adr-0107-task-002-the-source-card-counts-the-cue.md) owns the change.
2. **The heading of a window group changes after a download.** The heading changed from "zaza · 2 singles" to
   "Zazawowow · 2 singles" after one of its singles came into the Library.

   `row_window_facts` in `src/view_models/window_groups.rs` takes the artist name of the Library when the Library has
   the feed, and the name of the Index row when it does not. Inference: the Library gives "Zazawowow" for this feed,
   and the Index row gives "zaza". The walk did not read the two stored names. Screenshots:
   `window-group-before-download.png`, `window-group-after-download.png`.
3. **Section 29 V3 and the unit of the count.** The count is of releases. A batch of 3 releases shows "1 of 3 done", but
   one album shows "0 of 1 done" until its last track. The check text speaks of an album with "1 of 9 done".
   ADR 0101 task 007 records the count of jobs as a choice of the main agent. Recommendation: change the check text.
   Answer, 2026-12-11: yes. The text of V3 now names releases.
4. **Section 3 has no procedure that can run.** Its fixture needs schema 12, and the app has schema 36. Decision 6
   of the Operator Run Sheet asked about it.
   Answer, 2026-12-11: retire the check.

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

Sections 2 and 12 and section 8 packet 038 V1 wait for a copy of the operator database.
