# Pending Human Checks

## Scheduling

The operator resumed visual checks on 2026-10-02. Walk a new check right after its packet.
The older checks below stay open until a person walks them. The operator walked part of a visual batch on 2026-10-02 and stopped after its Part A step 8.
The [agent walk of 2026-11-17](reviews/agent-walk-2026-11-17.md) walked sections 6 to 9, 11 and 22 to 33 on Xvfb. It lists the checks that only a person can do.
The [agent walk of 2026-11-18](reviews/agent-walk-2026-11-18.md) walked sections 11, 13, 15 to 17, 25 and 33. It took the items that the earlier walk left open for an agent.
The [second agent walk of 2026-11-18](reviews/agent-walk-2026-11-18-second.md) walked the items that the first walk of that day left open for an agent.
The [third agent walk of 2026-11-18](reviews/agent-walk-2026-11-18-third.md) walked the items that the second walk left open for an agent, and sections 35 and 36.
The [agent walk of 2026-12-11](reviews/agent-walk-2026-12-11.md) walked sections 4, 6 to 8, 14, 18, 19, 27 to 30, 56 and 58. It found five defects, and its record names their fix tasks.

The current evidence fixture is `/tmp/hitit-governance.ie6k8TQf`. Its cleanup remains unconfirmed.

## Purpose

Some acceptance criteria need a person. The main agent first makes its own
check on a private display (`AGENTS.md`), and an agent result does not pass a
check here.

This file holds the checks that are open today. It is not a history. When a
check passes, do all three in the same change:

1. Record it in the `Status:` line of the owning packet in `docs/tasks/`.
2. Record it in the row in `docs/plans/broadcast-chain-delivery-order.md`.
3. Remove the section from this file. Keep the numbers of the other sections,
   because other documents cite them. Do not use a free number again.

When no check is open, this file keeps the function and the method sections
only. A closed check leaves no entry here.

## Operator Run Sheet - 2026-11-09

This section is not a check. It gives the commands that each check below uses.
Run them in a terminal of the i3 desktop session. Each numbered section has a `Run:` block that refers to these commands.

### Start The App

Close each open HitIt window first. Then build and start the app:

```bash
cd ~/build/HitIt
cargo build --bin hitit
target/debug/hitit &
```

Run `cargo build --bin hitit` again after each `cargo test`, because a test build can replace the binary.

### Before A Migration

The build of 2026-11-09 has schema version 24. Migration 24 adds `playlists.position`. Before the first start of a new build, read the schema version of the database:

```bash
sqlite3 -readonly ~/.local/share/hitit/hitit.sqlite 'SELECT max(version) FROM schema_migrations;'
```

If the result is less than 24, close the app and make a backup:

```bash
sqlite3 ~/.local/share/hitit/hitit.sqlite ".backup '$HOME/.local/share/hitit/hitit-before-24.sqlite'"
```

To go back to an older build, close the app and copy the backup over `hitit.sqlite`.

### Set The Window Width

Type this function one time in each terminal. It sets the dimensions of the HitIt window:

```bash
v4w() { local wid; wid=$(xdotool search --onlyvisible --pid "$(pgrep -x hitit | head -1)" | head -1); i3-msg -q "[id=$wid] floating enable, resize set $1 $2"; }
```

Examples: `v4w 1440 845` for full width, `v4w 900 845` for a narrow window, `v4w 300 845` for the smallest width of section 12.

### Light And Dark

Open Settings with the sidebar row "Settings". Select "Theme", then "Light" or "Dark". The theme changes immediately.

### What The Agent Could Not Run

The agent checks run on an Xvfb display with scratch `XDG_CONFIG_HOME`, `XDG_DATA_HOME` and `XDG_CACHE_HOME` folders. They do not touch the Library of the operator. These items need the operator:

1. **The Library downloads.** Section 12 packet 6 needs a feed with 8 releases or more in the Library. The copy of the operator database of 2026-12-11 has none. Find candidates in your Library:

   ```bash
   sqlite3 -readonly ~/.local/share/hitit/hitit.sqlite "SELECT album_artist_name, count(DISTINCT feed_id) FROM tracks WHERE is_in_library = 1 GROUP BY album_artist_name HAVING count(DISTINCT feed_id) >= 8 ORDER BY 2 DESC LIMIT 10;"
   ```

   If the query gives no row, download 8 releases of one artist before the check.
2. **A hardware keyboard with the Menu key.** The agent sends keys with `xdotool`. ADR 0092 needs a person to push Shift+F10 and the Menu key on a hardware keyboard.
3. **A feed with more than 1 shared release.** The agent saw only the row text "1 shared release". The plural row text needs a feed page with 2 or more. On 2026-11-09, `/v1/artist-names` of the live node gives no `two_way_link_count`, so no command finds such a feed. If you know such a feed, open its page, or give its name to the agent.
4. **Names with numbers in the Library.** The Library had only one release name with a number on 2026-12-11. Packet 7 of section 12 needs them. Find candidates:

   ```bash
   sqlite3 -readonly ~/.local/share/hitit/hitit.sqlite "SELECT DISTINCT track_title FROM tracks WHERE is_in_library = 1 AND track_title GLOB '*[0-9]*' LIMIT 20;"
   ```

5. **Audio, mpv, a macOS desktop and `musicbrainz.org`.** Sections 1, 4 and 5 need them. The agent display has no audio, and the agent has no macOS desktop.

### Decisions For The Operator

Each item gives the recommendation of the agent. The operator decides.

1. **The badge of Sir Libre Records.** Must the header badge ignore a role word that it does not know, such as `recordLabel`? Recommendation: yes, and the orchestrator agrees. Then the badge reads "Label", and the section heading is "Artists on these releases". musicindex ADR 0102 R-WORD-3 owns this rule. A change needs a record in `../musicindex` first.
   Answer, 2026-11-14: yes. The operator accepted the recommendation. musicindex ADR 0066 (commit `df500dc`) records the rule. [ADR 0085 task 001](tasks/adr-0085-task-001-type-label-of-known-roles.md) builds it.
2. **The tiles icon at 300 px (section 12, packet 4).** Is the cut tiles icon a fault? Recommendation: yes. A control that a person cannot see is not available. Let the bar go on two lines when one line cannot hold the two ends.
3. **The cut second line of an artist tile (section 12, musicindex ADR 0057).** Is "2 albu…" satisfactory? Recommendation: accept it in tiles, because the rows view gives the full text.
4. **The stale strip in Dark (section 12, packet 4).** The agent saw one stale strip after a scroll. Recommendation: walk the step on your display. If the strip shows there, open a fix packet.
5. **Tab does not go to an artist tile (section 12, packet 8).** Recommendation: open a fix packet in ADR 0092 and ADR 0089 Decision 9. Do not close packet 8 before the fix.
6. **Section 3, the migration repair report.** Its fixture needs schema 12, and the build has schema 24. Recommendation: revise the fixture for schema 24 in a packet, then walk the check. The agent did not examine if a database below schema 12 exists.
   Answer, 2026-12-11: retire the check. Migrations 11 and 12 ran in September 2026, and the build has schema 36. Section 3 is removed.
7. **Section 5, macOS.** Recommendation: keep it open until a macOS desktop is available.
8. **The questions of the [shell run record](reviews/orchestrated-run-2026-11-05-shell.md#questions-for-the-final-walk).** The [ADR 0089 amendment of 2026-11-08](adr/archive/0089-the-shell-destinations-and-list-pages.md#amendment---2026-11-08-the-stored-curator-order) answers question 2. Questions 1 and 3 to 7 stay open. Recommendation: answer them during the walk of section 11.
9. **A feed or an enclosure on a local network (2026-12-19).** HitIt uses the fetch guard of musicindex ADR 0136, and each feed fetch and each download permits only public addresses, so a source on a local network fails. Must HitIt have a setting that permits such a source? Recommendation: no setting until you have a source on a local network. The [task file](tasks/archive/musicindex-lib-task-001-pin-ffd2899-and-fetch-guard.md) gives the change.
10. **A performer name that contains " / " (2026-11-22).** The performer rows (`TMCL`) divide such a name into two names. The crate `musicindex-tags` owns this text (musicindex ADR 0101). `TXXX:Podcast Contributors` does not have this fault. Recommendation: ask for a crate change when a release has such a name.
11. **The parts of musicindex ADR 0082 that HitIt does not meet (2026-11-17).** A segment of the value routes bar cannot get keyboard focus (R-ROUTES-1 item 7). GPUI has no accessibility tree (R-ROUTES-1 item 8, R-ROUTES-2 item 6) and no letter spacing, and the heading uses 11 px (R-ROUTES-3 item 3). The open panel shows in a row under the compare row (R-ROUTES-8 item 1). Must HitIt correct one of these? Recommendation: accept them.
    Answer, 2026-12-23: correct the keyboard part and the screen reader part. Accept the other differences: no focus on a bar segment, no letter spacing, 11 px headings, and the panel in a row under the compare row. The statement "GPUI has no accessibility tree" was incorrect: the GPUI version of this repository has one. [ADR 0124 task 004](tasks/adr-0124-task-004-value-routes-keyboard-and-names.md) builds the correction, and its checks are in section 86.
12. **The release page with rare content (2026-05-02).** No person examined a release page with no track, with 100 or more tracks, or with a description of two or more paragraphs ([ADR 0031](adr/0031-release-detail-presentation-contract.md)). The smoke set had no such release. Recommendation: examine one of each when you find it.

## 1. Optional Tool Isolation — ADR 0066 Task 004

Open - implementation and mechanical checks recorded 2026-09-11.

- Owner: [task 004](tasks/adr-0066-task-004-optional-tool-isolation.md).
- Run: the runbook section [Task 004](runbooks/startup-recovery-check.md#task-004-optional-tool-isolation) gives each command. It starts with this fixture setup:

```bash
cd ~/build/HitIt
recovery_dir="$(python3 docs/runbooks/startup-recovery-fixture.py setup)"
python3 docs/runbooks/startup-recovery-fixture.py verify "$recovery_dir"
```

  Expected: the runbook gives the result of each case. Do not walk the playback cases before ADR 0068 is implemented. You can walk the report cases at this time.
- Check: [Optional Tool Isolation](runbooks/startup-recovery-check.md#task-004-optional-tool-isolation).
- Needs a Linux desktop, Python 3.11+, this checkout's debug binary, installed
  mpv and working desktop audio for the producer-failure case. The fixture
  supplies local tracks, broken paths and external-service stubs.
- For paired Index/player failure, check local search, playlist visibility and
  retained reports. Check that Play and Ctrl+Alt+P cannot execute playback from Show.
  Task 007 supplies enabled repair routes while retaining the execution restriction.
- Check producer failure with audible playback. Check publisher failure with
  an independent producer and encoder. Check partially applied path repair.
- Check report copy and preservation for the publisher and path-repair cases.
  Record final fixture cleanup. Producer preservation passed on 2026-09-11.
  Its permitted workspace preference changes do not establish playback acceptance.
- Playback checks remain paused. The operator requires cue loading and playback
  from Show, with other Play buttons using a separate audition path.
  Current Music Play shares the Show session. The producer screenshot also
  reports an unresolved mpv IPC read error. Report-only checks cannot establish
  audio or publication behavior. See [task 004's correction](tasks/adr-0066-task-004-optional-tool-isolation.md#playback-workflow-correction--2026-09-11).
- [ADR 0068](adr/0068-show-cue-and-audition-isolation.md), Accepted on 2026-11-11, decides that separation.
  Its visual/audio check cannot run before implementation. The decision closes
  no gate and reopens no accepted case.
- Task 005's completion closes none of this packet's remaining checks.
  The phase plan retains its scheduling exception.
- The three groups that used to precede this packet moved to the [overhaul plan](plans/design-and-cleanup-overhaul-plan.md#visual-requirements-moved-from-pending-checks---2026-10-07) on 2026-10-07.

## 2. Final Walk Of The Run Of 2026-10-20

Open - the run closed on 2026-10-23. The Walk Log of the run record shows the checks that the operator passed. Each other check of these packets stays open until a person walks it.

- Owner: the [run record](reviews/orchestrated-run-2026-10-20.md#final-walk).
- Run: do "Before A Migration" of the Operator Run Sheet, then start the app:

```bash
cd ~/build/HitIt
cargo build --bin hitit
target/debug/hitit &
```

  Then open each packet file in the list below. Do the steps of its "Operator Visual Check" section in the sequence of the list. Each packet states what to look at and the expected result.
- The packets of the run. Each item names its packet and its open checks:
  - [ADR 0084 packet 021](tasks/adr-0084-task-021-one-release-page-assembly.md) V1 to V3
  - [ADR 0084 packet 022](tasks/adr-0084-task-022-download-queue.md) V1 to V6
  - [ADR 0084 packet 025](tasks/adr-0084-task-025-playlist-selection.md) V1 to V7
  - [ADR 0084 packet 011](tasks/adr-0084-task-011-logo-frame.md) V1 to V7
  - [ADR 0084 packet 024](tasks/adr-0084-task-024-artist-feed-image.md) V1 to V3
  - [ADR 0083 task 006](tasks/adr-0083-task-006-row-hover-actions.md) V1 to V12
  - [ADR 0084 packet 027](tasks/adr-0084-task-027-stop-queued-downloads.md) V1 to V3
  - [ADR 0084 packet 023](tasks/adr-0084-task-023-one-track-page-assembly.md) V1 to V5
  - [ADR 0083 task 007](tasks/adr-0083-task-007-list-and-playlist-row-actions.md) V1 to V11
  - [ADR 0083 task 008](tasks/adr-0083-task-008-drag-track-to-playlist.md) V1 to V9
  - [ADR 0116 task 005](tasks/adr-0116-task-005-the-sidebar-marks-the-list-of-the-page.md) V1 to V4. Implemented. Visual checks are open.
  - [ADR 0084 packet 016](tasks/adr-0084-task-016-library-and-everything-scopes.md) V1 to V8
  - [ADR 0084 packet 017](tasks/adr-0084-task-017-name-level-artist-page.md) V1 to V11
  - [ADR 0084 packet 010](tasks/adr-0084-task-010-search-results-list-column.md) V1 to V7
  - [ADR 0084 packet 012](tasks/adr-0084-task-012-saved-searches.md) V1 to V7
  - [ADR 0084 packet 028](tasks/adr-0084-task-028-search-open-defects.md) V1 to V4
  - [ADR 0084 packet 029](tasks/adr-0084-task-029-search-link-facts.md) V1 to V6
  - [ADR 0084 packet 026](tasks/adr-0084-task-026-index-singles-groups.md) V2 (the "You Are Enough" row only), V6, V7, V9 and V10. V6 and V10 failed on 2026-10-23 (run record, question 2 and walk log). Packet 035 V1 walks V6 again (section 7). The visual overhaul takes V10
  - [ADR 0084 packet 030](tasks/adr-0084-task-030-music-open-defects.md) V1 to V6
  - [ADR 0084 packet 031](tasks/adr-0084-task-031-release-row-actions-and-selection-drag.md) V1 to V9
  - [ADR 0084 packet 032](tasks/adr-0084-task-032-singles-group-rows.md) V1 to V7
  - [ADR 0084 packet 033](tasks/adr-0084-task-033-download-state-icons.md) V1 to V8
  - [ADR 0084 packet 034](tasks/adr-0084-task-034-store-feed-links-on-download.md) V1 to V4
- Packet 024 adds migration 20, and packet 012 adds migration 21. Before the first start of the new build, make the backup of the Rollback section of packet 012.
- Part B holds the deferred visual requirements of the overhaul plan that present screens can show.

The [agent walk of 2026-12-11](reviews/agent-walk-2026-12-11.md#section-2-with-the-same-database) used a copy of the operator database. Its table gives the result of each check that it walked. These checks were not correct:

- ADR 0083 task 008 V1d, V4 and V5: [ADR 0116 task 005](tasks/adr-0116-task-005-the-sidebar-marks-the-list-of-the-page.md) implements the fix. Its V1 to V4 remain open.
- The drag preview of ADR 0083 task 008 V1: [ADR 0124 task 003](tasks/adr-0124-task-003-the-drag-preview-stays-at-the-pointer.md) implements the fix. Its V1 to V3 are open.
- Packet 030 V4: [ADR 0116 task 006](tasks/adr-0116-task-006-each-submitted-search-keeps-its-page.md) is Implemented.
  Its V1 and V2 are open. Each submitted search keeps its history entry. The agent did not start the app.

[ADR 0126](adr/archive/0126-the-music-shell-pages-lists-and-search.md) Decision 1 (restated from ADR 0116) retires ADR 0083 task 007 V6, packet 031 V9 and packet 033 V8, because the Tracks list and Discover are no destinations now.

## Method: Reach A Publisher Service State

This section is not a check. It is the method that each publisher check needs.
It stays here when every check above is closed.

A temporary drop-in file makes the unit enter a test state. The cleanup removes
only the named test files. Before each setup, check whether `zz-force-fail.conf`
already exists at that path. If it exists, stop. Do not overwrite an existing drop-in.

| State | How to reach it |
|---|---|
| `Active` | override `ExecStart=/bin/sleep infinity` |
| `Inactive` | `systemctl --user stop <unit>` |
| `Starting` | override `ExecStartPre=/bin/sleep 60`, then look while it starts |
| `Stopping` | stop a unit that takes time to shut down |
| `Failed` | see the two variants below |
| `NotInstalled` | the unit files are not linked into `~/.config/systemd/user/` |
| `Unknown` | no normal operation reaches this state |

### Failed With A Start Limit

A revoked token drives the unit to `failed` with `Result=start-limit-hit`. The
unit file sets `StartLimitBurst=5` and `RestartSec=5s`. Systemd starts the unit
five times, then stops. The unit sits in `Starting` between attempts.

```bash
mkdir -p ~/.config/systemd/user/musicindex-live-publisher@mixxx.service.d
printf '[Service]\nExecStart=\nExecStart=/bin/false\n' \
  > ~/.config/systemd/user/musicindex-live-publisher@mixxx.service.d/zz-force-fail.conf
systemctl --user daemon-reload
systemctl --user start musicindex-live-publisher@mixxx.service
```

Wait about 25 seconds.

### Failed Immediately

Use this alternative when you need an immediate failure and do not need the
start limit. `Restart=no` stops the restart loop.

```bash
mkdir -p ~/.config/systemd/user/mixxx-now-playing.service.d
printf '[Service]\nExecStart=\nExecStart=/bin/false\nRestart=no\n' \
  > ~/.config/systemd/user/mixxx-now-playing.service.d/zz-force-fail.conf
systemctl --user daemon-reload
systemctl --user start mixxx-now-playing.service
systemctl --user show mixxx-now-playing.service \
  --property=LoadState,ActiveState,SubState,Result
```

The result is `ActiveState=failed` and `Result=exit-code`.

### Cleanup

Use only the cleanup for the method you ran. The methods do not change the
app configuration. They require no app configuration restore. Other drop-ins
must remain intact.

For **Failed With A Start Limit**:

```bash
rm -f -- ~/.config/systemd/user/musicindex-live-publisher@mixxx.service.d/zz-force-fail.conf
systemctl --user daemon-reload
systemctl --user reset-failed musicindex-live-publisher@mixxx.service
```

For **Failed Immediately**:

```bash
rm -f -- ~/.config/systemd/user/mixxx-now-playing.service.d/zz-force-fail.conf
systemctl --user daemon-reload
systemctl --user reset-failed mixxx-now-playing.service
```

## References

- `docs/adr/0061-executable-governance.md`, for the mechanical and visual rule
- `docs/plans/broadcast-chain-delivery-order.md`

## 4. MusicBrainz URL Relations By Type — ADR 0080 Task 002

Open and paused - implementation and mechanical checks are complete on 2026-09-29. Operator inspection is pending.

- Owner: [task 002](tasks/adr-0080-task-002-musicbrainz-url-relations-by-type.md#operator-visual-check).
- Run: build the app, then do the steps of the [Operator Visual Check](tasks/adr-0080-task-002-musicbrainz-url-relations-by-type.md#operator-visual-check) of task 002. They make an isolated database copy:

```bash
cd ~/build/HitIt
cargo build --bin hitit
```

  Look at: the `WOAR` and `WCOP` frames of the test copy in an external tag reader. Expected: plain URLs.
- Scheduling: run the procedure only after the operator resumes visual checks. It uses an isolated database copy and never writes to the Library. It needs network access to `musicbrainz.org`.
- V3: after a write of the homepage and the license on a test copy, an external tag reader shows plain URLs in `WOAR` and `WCOP`.
- V1, V2 and V4 moved to the [overhaul plan](plans/design-and-cleanup-overhaul-plan.md#visual-requirements-moved-from-pending-checks---2026-10-07) on 2026-10-07, under Phase 4: Inspect sources.

The [agent walk of 2026-12-11](reviews/agent-walk-2026-12-11.md) did not prove V3. The app got HTTP 503 from `musicbrainz.org` for several lookups, and one lookup found no match.

## 5. Forward Navigation — ADR 0046 Task 015

Open for macOS only - the operator passed V1, V3 and the Linux part of V2 on 2026-10-07, in Dark and Light, at UI scale L and at narrow width.

- Owner: [task 015](tasks/adr-0046-task-015-forward-navigation.md#operator-visual-check).
- Run: on a macOS desktop, build and start the app:

```bash
cd ~/build/HitIt
cargo build --bin hitit
target/debug/hitit &
```

  Open a release, then a second release. Push `cmd-[`, then `cmd-]`. Expected: Back, then Forward. Then put the cursor in a text box and push `cmd-]` and `cmd-[`. Expected: indent and outdent work, and the page does not change.
- Scheduling: it needs a macOS desktop session.
- V2, macOS part: `cmd-[` and `cmd-]` outside a text box do the same as Back and Forward. Indent and outdent still work in a macOS text box.

## 6. Final Walk Of The Run Of 2026-10-23

Open - the run closed on 2026-10-24 before the end of its walk. Each check below stays open. The fix packets of the walk come first. Walk the checks of a changed screen after its fix packet.

- Owner: the [run record](reviews/orchestrated-run-2026-10-23.md#final-walk).
- Run: start the app:

```bash
cd ~/build/HitIt
cargo build --bin hitit
target/debug/hitit &
```

  Then open each packet file in the list below. Do the steps of its "Operator Visual Check" section for the named checks only.
- The walk starts with ADR 0084 packet 026 (section 2). The operator passed its V1 to V5 and V8 on 2026-10-23, apart from the "You Are Enough" row of V2. The operator passed packet 020 V1 to V6 on 2026-10-23.
- The packets of the run. Each item names its packet and its open checks:
  - [ADR 0086 packet 001](tasks/adr-0086-task-001-parallel-new-releases-detail-reads.md) V1, V2 and V4
  - [ADR 0086 packet 002](tasks/adr-0086-task-002-new-releases-window-groups.md) V4, V6 and V8. Packet 004 replaced V5 and V7
  - [ADR 0086 packet 003](tasks/adr-0086-task-003-pager-closes-windows.md) V1 and V4 to V10
  - [ADR 0086 packet 004](tasks/adr-0086-task-004-window-group-page.md) V4, V6, V9 and V10
  - [ADR 0086 packet 005](tasks/adr-0086-task-005-saved-search-window-groups.md) V1 to V7
  - [ADR 0087 packet 002](tasks/adr-0087-task-002-library-fields-and-index-words.md) V8 and V9
  - [ADR 0087 packet 004](tasks/adr-0087-task-004-field-list.md) V9. Packet 010 V1 replaces V1 (section 9). Packet 008 V2 replaces V6 (section 7)
  - [ADR 0087 packet 003](tasks/adr-0087-task-003-live-results.md) V2, V8 and V9. Packet 007 V1 and V3 replace V3, and packet 008 V1 replaces V6 (section 7)
  - [ADR 0087 packet 005](tasks/adr-0087-task-005-field-list-values.md) V3 and V6. Packet 010 V3 replaces V7 (section 9)

The [agent walk of 2026-11-17](reviews/agent-walk-2026-11-17.md) passed ADR 0086 packet 002 V4, V6 and V8, packet 003 V4 to V7 in List, packet 004 V4, V9 and V10, packet 005 V3, and ADR 0087 packet 002 V6 and V8, packet 003 V8, packet 004 V9 and packet 005 V5. ADR 0098 replaced the screens of packet 004 V2, ADR 0087 packet 002 V2 to V4 and V9, and packet 003 V5. The record lists the checks that stay open. Most of them need downloads, timing or a network cut.

The [agent walk of 2026-12-11](reviews/agent-walk-2026-12-11.md) passed ADR 0087 packet 004 V7 and packet 005 V6. The other checks stay open. The record gives the part that each one showed.

## 7. Final Walk Of The Run Of 2026-10-24

Open - the run closed on 2026-10-24 after its walk. The operator passed ADR 0084 packets 036 and 037 and ADR 0087 packet 008. Those packets are Complete and archived. The items below stay open. Walk a check of a changed screen after its fix packet.

- Owner: the [run record](reviews/orchestrated-run-2026-10-24.md#final-walk).
- Run: start the app:

```bash
cd ~/build/HitIt
cargo build --bin hitit
target/debug/hitit &
```

  Then do the named checks in each packet file below. ADR 0059 packet 019 V4 also needs a published show feed.
- The open checks. Each item names its packet:
  - [ADR 0084 packet 035](tasks/adr-0084-task-035-download-stores-feed-links.md) V2 and V3. Packet 038 implements the fix of the V1 defect. Its checks V2 to V4 walk packet 035 V1 to V3 again (section 8). V1 walks packet 026 V6 again
  - [ADR 0087 packet 007](tasks/adr-0087-task-007-live-run-index-rows.md) V4. Packet 009 replaces this check (section 9). With MusicIndex not reachable, a live run gave two errors, and they show as retained actions in the top bar
  - [ADR 0059 packet 019](tasks/adr-0059-task-019-livevalue-uri-is-a-url.md) V2 to V4. The operator removed the fixture before the steps of V2 and V3. V4 needs a real show feed. Its step 9 replaces the tag in each feed that holds the old form, outside the app

The [agent walk of 2026-11-17](reviews/agent-walk-2026-11-17.md) passed ADR 0059 packet 019 V1 to V3 on the local fixture. Packet 009 V1 replaces ADR 0087 packet 007 V4, and it passed. Packet 035 V2 and V3 need downloads. Packet 019 step 8 and V4 need a real show feed.

The [agent walk of 2026-12-11](reviews/agent-walk-2026-12-11.md) passed packet 035 V3. For V2, the visible rows stay in the group, but the walk did not examine each row.

## 8. Packets 038 And 039 - Implemented 2026-10-25

Open - the packets are implemented. The mechanical suite is Green. No person checked these packets. Walk each check at a terminal in a desktop session. Each packet gives the commands.

- Owner: the packet files [038](tasks/adr-0084-task-038-downloaded-single-joins-its-group.md#operator-visual-check) and [039](tasks/adr-0084-task-039-download-queue-host-limit.md#operator-visual-check). Each file holds its steps and its cleanup.
- Run: start the app:

```bash
cd ~/build/HitIt
cargo build --bin hitit
target/debug/hitit &
```

  For packet 038 V5, push Ctrl+F, type `haleen d` and push Enter. For packet 039 V1, the app needs a connection to `https://api.musicindex.org`.
- [ADR 0084 packet 038](tasks/adr-0084-task-038-downloaded-single-joins-its-group.md): V1 to V5. V2, V3 and V4 walk [packet 035](tasks/adr-0084-task-035-download-stores-feed-links.md) V1, V2 and V3 again. V1 is the group rows of "Everything", and V5 is the search "haleen d".
- [ADR 0084 packet 039](tasks/adr-0084-task-039-download-queue-host-limit.md): V1 to V4, and the step 4 observation of the lag (responsiveness item 32). V1 needs one group of 30 or more Wavlake singles that are not in the Library.

The [agent walk of 2026-11-17](reviews/agent-walk-2026-11-17.md) could not download from `wavlake.com` (HTTP 403 in the sandbox). Each check of this section stays open for the operator desktop. Packet 038 V1 also needs feeds 109 to 128 of the operator database.

The [agent walk of 2026-12-11](reviews/agent-walk-2026-12-11.md) downloaded from Wavlake with no HTTP 403. Packet 038 V4 and packet 039 V2 and V4 passed.

Packet 039 V3 remains open for the operator. [ADR 0116 task 001](tasks/adr-0116-task-001-a-failed-download-names-its-cause.md) implements the cause text. Its Xvfb check showed the item, host, HTTP 403, and Library removal in both failure displays. The task report gives the operator steps.

Packet 039 V1 stays open: 57 Fountain singles completed with no failure, but the check asks for Wavlake singles. The subsequent walk with a copy of the operator database showed the two Haleen groups of packet 038 V1 correctly.

## 9. ADR 0087 Packets 009 And 010 - 2026-10-25

Open - both packets are implemented on 2026-10-25. The visual checks are not walked. A gate that no person walks is not met.

- Owner: the packet files of [packet 009](tasks/adr-0087-task-009-one-error-for-the-latest-text.md) and
  [packet 010](tasks/adr-0087-task-010-field-list-row-height.md). Each packet has its steps in "Operator Visual Check".
  [packet 010](tasks/adr-0087-task-010-field-list-row-height.md). Each packet has its steps in "Operator Visual Check".
- Run: for packet 009, close the app, then make MusicIndex not reachable and start the app:

```bash
cd ~/build/HitIt
cargo build --bin hitit
cp ~/.config/hitit/config.toml ~/.config/hitit/config.toml.v009-check
sed -i 's|^musicindex_endpoint = .*|musicindex_endpoint = "http://127.0.0.1:9"|' ~/.config/hitit/config.toml
grep musicindex_endpoint ~/.config/hitit/config.toml
target/debug/hitit &
```

  If `grep` shows no line, add the line `musicindex_endpoint = "http://127.0.0.1:9"` to the file. Then do steps 6 to 8 of the packet: type `haleen`, then ` d`. Expected: one note for `haleen d`, and no retained item. Push Enter. Expected: one retained item with "Edit endpoint". Cleanup: close the app, then put back the configuration:

```bash
mv ~/.config/hitit/config.toml.v009-check ~/.config/hitit/config.toml
```

  For packet 010, start the app with the usual configuration. Type `artist:a` in the search field and scroll the field list to its end. A click opens no list (ADR 0132 Decision 23).
- The open checks:
  - [ADR 0087 packet 009](tasks/adr-0087-task-009-one-error-for-the-latest-text.md) V1 and V2. V1 replaces packet 007 V4. With MusicIndex not reachable, a live run of `haleen` then `haleen d` shows one note for `haleen d` and no retained action for a live run. V2 checks that Enter keeps one retained action with "Edit endpoint".
  - [ADR 0087 packet 010](tasks/adr-0087-task-010-field-list-row-height.md) V1 to V5. V1 walks packet 004 V1 again. V3 walks packet 005 V7 again. Each row keeps its height, the list scrolls to its end, and the scroll bar covers no text.

The [agent walk of 2026-11-17](reviews/agent-walk-2026-11-17.md) passed packet 009 V1 and V2 and packet 010 V1, V2, V4 and V5. Packet 010 V3 and the Library rows of packet 009 V1 need Library names. Step 7 of packet 010 must say 12 Down presses, not 11.

## 10. ADR 0080 Packets 007 To 013 And ADR 0076 Packet 011 - Implemented 2026-11-05

Open - the packets are implemented, and the mechanical suite is Green. No person checked these packets. The [run record](reviews/orchestrated-run-2026-11-05.md#final-walk) gives the order and the setup.

- Owner: the "Operator Visual Check" section of each packet file. Each file holds its steps and its cleanup.
- Owner: the "Operator Visual Check" section of each packet file. Each file holds its steps and its cleanup.
- Run: start the app:

```bash
cd ~/build/HitIt
cargo build --bin hitit
target/debug/hitit &
```

  Then do the steps of each packet below in the sequence of the run record. Packets that write tags use a test copy of a file, as the packet states.
- [Packet 007](tasks/adr-0080-task-007-contributor-role-frames.md) V1: a `remixer` credit goes into `TPE4`.
- [Packet 008](tasks/adr-0080-task-008-rss-readers-agree.md) V1: a feed with a banner `podcast:image` shows its cover.
- [Packet 009](tasks/adr-0080-task-009-funding-link-frame.md) V1 and V2 passed on MP3 files on 2026-11-05. The close of the run removes this line.
- [Packet 010](tasks/adr-0080-task-010-license-frames.md) V1 and V2: the RSS license in its frames, and on its own compare rows.
- [Packet 011](tasks/adr-0080-task-011-confirmed-label-frame.md) V1 and V2 passed on 2026-11-05. The run record owns the results, and the close of the run removes this line.
- [Packet 012](tasks/adr-0080-task-012-language-frame.md) V1 passed on 2026-11-05. The close of the run removes this line.
- [Packet 014](tasks/adr-0080-task-014-reader-keeps-each-frame.md) V1 passed on 2026-11-05. The run record owns the result, and the close of the run removes this line.
- [Packet 013](tasks/adr-0080-task-013-mp4-date-shares-one-value.md) V1: an MP4 file settles after one write. The run record also asks for the format of the two files of the observation of 2026-10-16.
- [ADR 0076 packet 011](tasks/adr-0076-task-011-new-reader-reads-each-feed-once.md) V1 and V2: the first Check RSS of a feed reads its full document, and its license reaches the "Update n files" list.

The second [agent walk of 2026-11-17](reviews/agent-walk-2026-11-17.md#second-walk) passed packets 007, 008, 010 and 013 and ADR 0076 packet 011 on a local copy of a real feed. A person must still check a real remixer credit, a real MP4 file and the compare rows of packet 010.

## 11. ADR 0089 The Shell - Implemented 2026-11-06

Open - packets 001 to 015 are implemented, and the mechanical suite is Green. No person checked these packets. The [run record](reviews/orchestrated-run-2026-11-05-shell.md) lists the decisions and seven questions for the operator.

- Owner: the "Visual" list of each packet file in `docs/tasks/adr-0089-task-*.md`. Each check runs in Light and Dark, at normal width and below 940 px.
- Run: do "Before A Migration" of the Operator Run Sheet, then start the app:

```bash
cd ~/build/HitIt
cargo build --bin hitit
target/debug/hitit &
```

  The checks change no stored data, apart from the checks of packets 006, 007 and 010, and their cleanup in those packets. Use `v4w 1440 845` and `v4w 900 845` for the two widths, and Settings, Theme for Light and Dark.
- `~/.claude/scripts/v4vmm-shots.sh` holds click points of the old layout, so its scenarios need new points before use.
- [Packet 001](tasks/adr-0089-task-001-one-page-stack.md) V1 and V2: one page at full width, and no empty pane.
- [Packet 002](tasks/adr-0089-task-002-toolbar-history-and-marked-row.md) V1 to V3: the toolbar, the scroll and the mark after Back, and Forward.
- [Packet 003](tasks/adr-0089-task-003-one-sidebar.md) V1 to V3: the start page, the sidebar on each mount, and the shortcuts.
- [Packet 004](tasks/adr-0089-task-004-list-page-state.md) V1 to V4: the scope, the title row, the state of each page and a failed download.
- [Packet 005](tasks/adr-0089-task-005-releases-sort.md) V1 to V5: window groups, the letter bar, tiles, Load more and smooth scroll.
- [Packet 006](tasks/adr-0089-task-006-search-page.md) V1 to V4: the Search page.
- [Packet 007](tasks/adr-0089-task-007-saved-search-edits-and-new-counts.md) V1 to V4: the menu, the query field and the counts.
- [Packet 008](tasks/adr-0089-task-008-results-rows.md) V1 to V4: the rows of the results page.
- [Packet 009](tasks/adr-0089-task-009-public-playlists.md) V1 to V3: Public playlists.
- [Packet 010](tasks/adr-0089-task-010-copy-to-my-playlists.md) V1 to V3: the copy. Delete the test playlist after the check.
- [Packet 011](tasks/adr-0089-task-011-live-page.md) V1 to V3: Live.
- [Packet 012](tasks/adr-0089-task-012-inbox.md) V1 to V4: the Inbox.
- [Packet 013](tasks/adr-0089-task-013-narrow-tab-bar.md) V1 to V3: the tab bar.
- [Packet 014](tasks/adr-0089-task-014-row-rules.md) V1 to V4: the rows.
- [Packet 015](tasks/adr-0089-task-015-inspect-sources-sheet.md) V1 to V4: the sheet.
- The search field list (ADR 0087 Decision 3), reported in the walk of 2026-11-06: a click on the page or the sidebar closes the list. A click on a list row keeps it open. A click in the search field or on Search opens no list (ADR 0132 Decision 23), and no list opens when the window gets the focus again.
- The keyboard focus (ADR 0089 Decision 9): Tab reaches the sidebar rows and the list. A row shows the focus when the list gets it. A mouse click shows no ring.
- The letter bar (ADR 0089 Decision 9): Tab stops once at the bar. Left, Right, Home and End move the cursor with no request. Enter or Space runs the letter.
- Edit Query (ADR 0089 Decision 4): the toolbar field holds the query with its field list. The title shows "Editing: <name>" with Save Query and Cancel. Enter saves, Escape cancels, and leaving the page or a new search cancels.
- The list bar stays in view ([ADR 0090 task 002](tasks/adr-0090-task-002-list-bar-stays-in-view.md)): the screenshot run of 2026-11-07 shows the pinned bar, "Done" and "Select" on it, a click on its empty part, and a narrow window. The agent screenshot run of 2026-11-07 shows "Add to playlist" and a download from the pinned bar without a fault. It found a fault: with the bar pinned, Tab passed 7 stops above the viewport that showed no focus. A key that moves the focus to a button now scrolls the column to show it (ADR 0090 Invariants).
- The list bar on the release page ([ADR 0090 task 003](tasks/adr-0090-task-003-release-page-list-bar.md)): the Library form and the Index form, in its visual list.
- The search corrections of ADR 0091 step 2: a sort selected on the results page reloads the rows in that order, `-remix` alone shows its note and no error, and `haleen kind:single` shows Index rows. A live run keeps relevance. The operator accepted the look of the sort rows, of `in:library` with the reverse icon and of the scope All on 2026-11-07. The orchestrator session relayed this answer from the agent screenshots. The operator also accepted that each sort can change the rows two times.
  - The agent screenshot run of 2026-11-07 also shows three corrections: a saved search with no name of its own names what its query reads ("Library", "Index", "Library and Index" or "No results"), the two entries of a row menu have one text size in Light and Dark, and Tab scrolls a page to show a focused button. A later run shows two more: Tab reaches "Add to playlist", "…", "Website" and "RSS" of a page header, and Enter or Space opens the menus. Rows, tiles and page headers with no cover show the logo shape of musicindex ADR 0021 R-ART-2 in Light and Dark.
- Wrong: a pane with no content, a control that does nothing, a page change after a mutation, or a lost keyboard focus.

The [agent walk of 2026-11-17](reviews/agent-walk-2026-11-17.md) passed most checks of packets 001 to 015 in Light and Dark at 1440 and 900 px. **Packet 015 V3 fails**: a long value in the sheet ends in an ellipsis and does not wrap. The record lists the open checks, the evidence for questions 1 and 3 to 7 and the defects that the walk found.

The [agent walk of 2026-11-18](reviews/agent-walk-2026-11-18.md) passed most open items of packets 002 to 014 in Light at 1440 px. It passed most of them in Dark at 900 px too. **Packet 003 V3 fails at 900 px**: the section shortcuts stop on Show and Settings. The pinned list bar of ADR 0090 task 002 passed in Dark at 1440 px. A Space closes the New Playlist popover.

The [second agent walk of 2026-11-18](reviews/agent-walk-2026-11-18-second.md) passed the same items in Light at 900 px, and 007 V3. The pinned list bar passed in Light at 1440, 900 and 480 px. At 480 px, a band shows above the bar. A person must judge it.

The [third agent walk of 2026-11-18](reviews/agent-walk-2026-11-18-third.md) passed a row download and "Add to playlist" with the bar pinned, in Light. The band at 480 px also shows in Light. No agent item stays open for ADR 0090 task 002. The operator accepted the band of about 30 px above the pinned list bar, in Light at 480 px, on 2026-11-18 (question 3 of the walk record).

## 12. musicindex ADR 0053 The List Controls - 2026-11-08

Open - the packets below are implemented, and the mechanical suite is Green. The main agent checked each packet on its own Xvfb display in Light and Dark. No person checked them. The [phase plan](plans/musicindex-adr-0053-list-controls-phase-plan.md) owns the packets.

- Run: do "Before A Migration" of the Operator Run Sheet, then start the app:

```bash
cd ~/build/HitIt
cargo build --bin hitit
target/debug/hitit &
```

  The checks change no stored data, apart from migration 24 and the playlist moves of packet 3. Use these steps to open each page:

  | Item | How to open it |
  |---|---|
  | Packet 1 | Click the sidebar rows Releases, Artists and Public playlists. Select "All". Open the sort menu |
  | Packet 2 | Push Ctrl+F, type `haleen` and push Enter. Open the sort menu |
  | Packet 4 | Click Releases, then the row "Advocateworldwide · 6 singles". Use `v4w 900 845`, `v4w 420 845` and `v4w 300 845` |
  | Packet 5 | Click Releases and open "Reward". For the public playlist, click Public playlists, then "Boostagram Ball Playlist 1 to 25" |
  | Packet 6 | On the release page "Reward", click the artist link "Advocateworldwide" |
  | Packet 7 | Use item 4 of "What The Agent Could Not Run" to find names with numbers. Open a Library list that shows them, and select A to Z |
  | Packets 8 and 9, R-WORD-9, musicindex ADR 0057 | Click Artists and select "All". For R-WORD-9, click the letter `#` |
  | Packet 3 and ADR 0092 | Click My playlists. Push Tab until a row shows the focus |
  | The search pins | For `kind:foo` and `-remix`, push Ctrl+F, type the text and push Enter |
  | R-WORD-10 | Push Ctrl+F, type `Sir Libre Records` and push Enter. Open the Artists tab and the feed row. Do the same for `Crash Landing` |
  | R-WORD-9, search | Push Ctrl+F, type `olamide` and push Enter. Open the Artists tab. Do the same for `jsmovie` |
- musicindex ADR 0054 replaces the reverse icon of packets 1 to 9 on 2026-11-08. A sort menu lists the usual and the reversed direction of each sort. The tracks of a release and the entries of a public playlist have a text toggle "Reverse". The steps below use these controls.
- Packet 1: the sort menus of Releases All, Artists All and Public playlists list "Oldest" and "Z to A". "Oldest" starts at the oldest release. "Z to A" starts at Z, and a letter starts at the last name of that letter.
- Packet 2: search `haleen` shows "Relevance". The menu lists Relevance, A to Z and Newest, with no reversed entry in the scope All. "In Library" adds "Z to A" and "Oldest". `kind:single` starts with Newest. A saved search with a word, such as "haleen", opens with Newest.
- Packet 4: open a window group from Releases, for example "6 Singles". The list bar has Select at the left, and the sort menu, the rows icon and the tiles icon at the right. A to Z, Z to A and tiles change the page in place.
- Packet 4, tiles and Select: the tiles show the download icon. In Select mode the right end stays. The singles group page keeps its own sort and view.
- Packet 4, the narrow window: make the window narrower than 940 px. When the two ends of the bar are too wide for one line, each end goes on its own line. Scroll down until the bar pins, and use the sort menu on the pinned bar.
  - Agent Xvfb run of 2026-11-08, Light and Dark: at 900, 420 and 340 px the bar of "Advocateworldwide · 6 singles" stays on one line. At 300 px the tiles icon is cut off, and the bar stays on one line. The bar pins, and "Z to A" on the pinned bar changes the rows. In Dark, one stale strip of the row "Come As You Are" stayed below the rows after the scroll. A person decides if the cut at 300 px is a fault.
- Packet 5: open "Reward" from Releases (9 tracks). The list bar shows the toggle "Reverse" at the right. Pressed, it has the selected look, and the tracks come last to first, each with its own number. A release with 7 tracks shows Select only.
- Packet 5, public playlist: open "Boostagram Ball Playlist 1 to 25". The heading above the entries shows "278 items" and the toggle "Reverse". Pressed, the entries come last to first, each with its own number.
- musicindex ADR 0054: the toggle "Reverse" reads "Reverse, now Track Order" or "Reverse, now Track Order, Reversed" to a screen reader. The "Add to playlist" menus list the playlists in the Curator Order of My playlists.
- Packet 5, not checked by the agent: a Library release with 8 tracks or more. Select some tracks in the reversed sequence, and use "Add to playlist". The tracks go in the sequence of the selection.
- Packet 6 and [ADR 0090 task 004](tasks/adr-0090-task-004-feed-and-name-page-list-bar.md): open "Reward", then the artist link "Advocateworldwide". The Select bar is above "Albums and EPs", and the page has no bottom bar. "Singles" has "A to Z", rows and tiles at the right of its heading. "Albums and EPs" (4 rows) has no control.
- Packet 6, selection: select a row in "Albums and EPs" and a tile in "Singles": the bar shows "2 releases selected".
- Packet 6, not checked by the agent: a Library feed page with 8 releases or more shows Newest. A name level page with 8 releases or more.
  - Agent Xvfb run of 2026-11-08: at 900 and 400 px, the Select bar of the Advocateworldwide page stays on its own line with no overlap.
- Packet 7: on a Library list with A to Z, a name with a number such as "Track 2" comes before "Track 10", and "abba" and "ABBA" are adjacent. The agent screenshots of 2026-11-08 show no such names in the seeded Library.
- Packet 8: on Artists, the tiles icon shows the artists as tiles in All and In Library. A name with no feed shows the logo shape. The letter M, Z to A and Load more work with tiles.
- Packet 8, the end of the tiles and the keyboard: the agent Xvfb run of 2026-11-08 shows "Show more" at the end of the tiles in All, and more tiles come after a click.
  - Fault found by the agent run of 2026-11-08: Tab does not go to a tile. After "Show more", the focus goes back to the sidebar. Only the letter A of the letter bar takes the focus. This item stays open until a fix and a person check.
- Packet 3 (ADR 0089 amendment of 2026-11-08): back up the database first, because migration 24 adds `playlists.position`. My playlists keeps the sequence of today and starts with Curator Order.
- Packet 3, the drag: drag a playlist row onto a different row. It moves there, and it stays there after a restart of the app. A new playlist goes last. A to Z, Newest and tiles work. The row menu has "Move up" and "Move down" in Curator Order.
- Packet 3, not checked by the agent: the migration on the database of the operator, "Move up" and "Move down", and a drag with the keyboard focus on a row.
- [ADR 0092](adr/0092-the-keys-of-a-list-row.md): on My playlists, Tab reaches the list. Up and Down move the focus, and Return opens a playlist. Shift+F10 or the Menu key opens the row menu with its first entry focused. Down, Up and Return choose and run an entry, and Escape gives the focus back to the row.
- ADR 0092, more keys: Alt+Up and Alt+Down move a playlist in Curator Order. On Releases and the Inbox, Shift+F10 opens the menu of the focused row. The agent screenshots of 2026-11-08 show each of these. A person checks them with a hardware keyboard, also the Menu key.
- Packet 9: on Artists in All, the sort menu lists A to Z and Newest. Newest starts with the artists of the newest releases and shows no letter bar. The menu entry "Oldest" reverses it. In Library, Newest puts the artist of the newest Library release first.
- Packet 9, Show more and the scope: the agent Xvfb run of 2026-11-08 shows, in Light and Dark, that "Show more" with Newest in All adds rows after the last row. With Newest selected, "In Library" shows "No artists yet" in the empty Library, and "All" shows the rows again with Newest.
- The pin of `musicindex-search` at `634e4cc` (ADR 0091): Enter on `kind:foo` shows "This search cannot run". Enter on `-remix` shows the note "Music Index needs a word or a field to search for" above the Library rows. The Artists tab of `kind:single` shows "kind: does not apply to artists and labels". The agent screenshots of 2026-11-08 show these. A person checks that the words are clear.
- The pin at `e84bab5` (musicindex ADR 0058 R-QUERY-11 and R-QUERY-12): type `a`, `t` and `re` in the search field, one at a time (ADR 0132 Decision 23). The rows `artist:`, `title:` and `release:` show a muted placeholder such as `artist:"artist name"`. `artist:` and `release:` also show a darker example from the Library.
- The pin at `e84bab5`, the clicks: click the placeholder. The field shows `artist:"artist name"` with "artist name" selected, and no search runs. When you type a name, the search runs. When you click a darker example, the search runs.
- The pin at `e84bab5`, the visits: close and open the list again. The darker examples can change. The agent screenshots of 2026-11-08 show these in Light and Dark. A person checks that the placeholder and the example are easy to tell apart.
- musicindex ADR 0085 R-WORD-10: open the feed pages of Sir Libre Records and Crash Landing. Each page has a shared releases section below the releases.
  - Agent Xvfb run of 2026-11-08, Light and Dark: Crash Landing (badge "Artist") shows "Labels and other feeds" and the note. Its row reads "1 shared release · releases give rel="label"". This part agrees.
  - Fault found by the same run: Sir Libre Records lists "Roles: label" and "As label", but its header badge reads "Publisher". So the section has the heading "Shares releases with", not "Artists on these releases".
  - Cause: the badge joins the agreed role words with the words of one side (musicindex ADR 0102 R-WORD-3 item 3). Three albums of this feed give `rel="recordLabel"` on the album side, so the badge sees two roles. The orchestrator decides if the badge uses a role word that it does not know.
- R-WORD-10, the words: a label page has the heading "Artists on these releases". An artist page has "Labels and other feeds". A page of a different type has "Shares releases with".
- R-WORD-10, the note and the rows: the note below the heading is "The same release names each feed here and this feed. The two feeds of each link confirm it." A row reads "1 shared release · releases give rel="…"". Examine the section in Light and Dark.
- musicindex ADR 0085 R-WORD-9: open Artists, select All, and go to the letter #. The agent Xvfb run of 2026-11-08 shows these two rows with the text below in Dark. The row "$2 Holla" reads "Not in Library · by name · 1 album · 2 singles". The row "0$" reads "Not in Library · 1 album · 18 singles".
- R-WORD-9, search: search `olamide` and open the Artists tab. The feed row of OLAMIDE reads "14 albums · 38 singles". Search `jsmovie`. Its feed row reads "17 singles". Make sure that the text does not overflow in a narrow window, in Light and Dark.
  - The agent Xvfb run of 2026-11-08 shows the two rows with this text in Dark. It shows OLAMIDE in Light. Each row is correct at full width and at 700 px.
- [musicindex ADR 0057](adr/archive/0085-artists-by-confirmation.md) R-ARTIST-1: Artists in All, its tiles and the Artists tab of a search show three groups with a note each. The groups are "Stated artists · n", "Artists · role from the release" and "Artist names with no feed", in this sequence. Section 71 changed the second heading on 2026-12-12.
  - The agent Xvfb run of 2026-11-08 shows this in Light and Dark. "Show more" in the inferred group adds rows, and the other groups stay. A search with no stated artist, such as `haleen`, shows no empty group. The tiles cut their second line, for example "2 albu…" and "by na…". A person checks that the groups are clear and that the cut text is satisfactory.
- The [agent walk of 2026-12-11](reviews/agent-walk-2026-12-11.md#walk-with-a-copy-of-the-operator-database) used a copy of the operator database. Packet 1 failed on Releases, "In Library": a sort change does not go to the top. [ADR 0116 task 004](tasks/adr-0116-task-004-a-sort-change-starts-at-the-top.md) owns the fix. Its visual check remains open. The migration and the moves of packet 3 and the selection of packet 5 were correct. Packets 6 and 7 are not proven, because the Library has no correct data for them.
- Wrong: a control that does nothing, rows in an incorrect sequence, or no selection after a sort. A sort control on a list that R-LIST-9 does not give one is also wrong.

## 13. musicindex ADR 0064 The Destructive Button - 2026-11-12

- Delete a playlist. The dialog shows "Delete" on the left, a space, and "Cancel" on the right. Cancel has the focus ring. Enter and Escape close the dialog, and the playlist stays.
  - The agent Xvfb run of 2026-11-12, Dark: the dialog shows "Delete", a space and "Cancel". Enter and Escape close it, and the playlist stays. Tab moves the focus from Cancel to Delete. The page bar and the Settings row show the new sequence.
  - Open: the focus ring of Cancel shows only after a key press. A person decides if Cancel must show the ring when the dialog opens.
- Remove a track from the Library and update the tags of a file. Each dialog has the same sequence and the same focus.
- Settings: "Use Defaults" is on the left with a space after it, and "Save" is on the right.
- A playlist page: "Delete" is the first button of the page bar, and a space follows it.
- Select rows in the Library and in a playlist. The remove buttons are the first buttons of the selection bar, and a space follows them.
- Inspect Sources with a staged edit: "Discard staged" is on the left with a space, and "Apply" is on the right.
- R-ACT-12, Settings: "Use Defaults…" is red. A click opens the dialog "Use the default settings?" with "Use Defaults" on the left, a space, and "Cancel" on the right. Cancel and Escape keep the settings. "Use Defaults" resets and saves them.
- R-ACT-10, a playlist with a track that the RSS check marks "Removed from feed": the row shows one red button "Remove…". Its menu lists "Remove from playlist", then "Remove from all playlists…". Each item does its action, and the second item opens its confirmation.
- R-ACT-11, Settings, Diagnostics, Database, the task Restore: in a wide window, "Restore database" is the last control of the column, after a divider. Make the window narrower than 760 px. The controls wrap into a band, and "Restore database" is first, with a space after it.
- Wrong: a red or destructive button at the right end of a row, or Enter that removes data.

The [agent walk of 2026-11-18](reviews/agent-walk-2026-11-18.md) passed most items in Dark. **The Library selection bar fails**: no space follows the remove button. The record gives three questions about the text of this section.

The [second agent walk of 2026-11-18](reviews/agent-walk-2026-11-18-second.md) passed the open items in Light. **At 390 px, the restore band of Diagnostics, Database cuts its third row.**

## 14. ADR 0097 The Fit Check At Two Widths - 2026-11-13

- Open HitIt at a window width of 940 px. The sidebar shows, and no label breaks inside a word (musicindex ADR 0065).
- Make the window as narrow as possible. It stops at 390 px, and the tab bar shows each tab.
- The agent test of 2026-11-13 draws the shell at 390 px and at 940 px with Figtree and finds no fault. It does not use a real window manager, so a person checks the two items above.
- Wrong: a window narrower than 390 px, or a label with a part of a word on the next line.

The [agent walk of 2026-12-11](reviews/agent-walk-2026-12-11.md) passed the two items in Light.

## 15. ADR 0090 Task 005 Each Music Column Shows The Focus - 2026-11-14

[ADR 0090 task 005](tasks/adr-0090-task-005-each-music-column-shows-the-focus.md) gives the procedure. Make the window 600 px high, and use Tab only.

- V1: Tab through the destinations list. Each focused entry is in view with its focus ring.
  - Walk of 2026-11-15: V1 did not pass. The feed area hid the focused Inbox row. The correction of 2026-11-15 is in the task file. Do V1 again with the new build.
- V2: on an Index detail pane, Tab to a button below the visible part. The pane scrolls to show it.
- V3: on a search notice page, Tab to the last button. The page scrolls to show it.
- V4: in Settings, Tab to a control below the visible part. The page scrolls to show it. The padding and the scrollbar of Settings look as before.
- Wrong: a focused control is out of view, or its focus ring is cut at the edge of the column.

The [agent walk of 2026-11-18](reviews/agent-walk-2026-11-18.md) passed V1, V2 and V4 at a window height of 600 px. V3 stays open, because no notice page with buttons was found.

The [second agent walk of 2026-11-18](reviews/agent-walk-2026-11-18-second.md) did not walk V3. A search failure needs a failed network request.

The [third agent walk of 2026-11-18](reviews/agent-walk-2026-11-18-third.md) passed V3 at a window height of 600 px and 330 px. The notice "Music Index search unavailable" has "Show details" and "Copy report". Tab to "Copy report" showed its full ring.

## 16. ADR 0085 Task 001 The Type Label Of Known Roles - 2026-11-14

[ADR 0085 task 001](tasks/adr-0085-task-001-type-label-of-known-roles.md) gives the procedure.

- V1: the page of Sir Libre Records shows the badge and the title "Label". Its shared releases heading is "Artists on these releases".
- V2: a feed page with two or more known roles shows each role with " · ", and the dot has the color of the first role.
- V3: the page of Sir Libre Records still shows the role word `recordLabel` as RSS text, as `rel="recordLabel"` in a "Links that disagree on the role" row (ADR 0126 task 002). Operator choice of 2026-11-18: this check names the publisher page in place of Inspect sources.
- V4: on a feed page with an agreed role other than artist, the "Roles" fact and the "As" heading show only known roles, in the sequence artist, label, hosting, producer, host, author, network, sponsor (musicindex ADR 0066 R-ROLE-6).
- V5: a "Role from the release" or "Links that disagree on the role" row of a feed page, or a role row of a release page, shows an unknown word as `rel="…"`, for example "Sir Libre Records: label · the album: rel="recordLabel"" (R-ROLE-5 item 4).
- Wrong: a page shows "Publisher" for a feed with a known role, the Sir Libre Records page hides the role word `recordLabel`, a "Roles" fact or an "As" heading shows an unknown word, or a row that tells who stated which role shows an unknown word without `rel="…"`.

The [agent walk of 2026-11-18](reviews/agent-walk-2026-11-18.md) passed the badge and the title of V1, and V4 and V5, on Sir Libre Records. The heading of V1, V2 and V3 stay open.

The [second agent walk of 2026-11-18](reviews/agent-walk-2026-11-18-second.md) passed the heading of V1. V2 and V3 stay open, because no page with two known roles was found and no Sir Libre track can enter the Library.

The [third agent walk of 2026-11-18](reviews/agent-walk-2026-11-18-third.md) passed V2 on the publisher page "Ph@fe": "Label · Host" with the label color on the dot. A Sir Libre release can enter the Library when `cdn.kolomona.com` is reachable. V3 stays open for a person: Inspect Sources opens only from a track and shows no role word. Question 1 of the walk record asks if the check text or the sheet changes.

The [agent walk of 2026-11-19](reviews/agent-walk-2026-11-19.md) passed V3 on the page of Sir Libre Records: the "Role not confirmed" rows show `rel="recordLabel"`. V1 to V3 stay open for a person.

## 17. ADR 0092 Task 001 Artists Takes The List Focus - 2026-11-14

[ADR 0092 task 001](tasks/adr-0092-task-001-artists-list-focus.md) gives the procedure. Open Artists in the scope All.

- V1: in the Rows view, Tab reaches the list in one stop. Up and Down move the focus ring across the three groups. Enter opens the artist.
  - Walk of 2026-11-15: the keys had no fault. The ring had a fault: with the focus on the sort menu, the marked row also showed a ring. The correction of 2026-11-15 is in the task file. Do V1 again with the new build.
- V2: the same in the Tiles view. The focused tile shows the focus outline and is in view.
  - Walk of 2026-11-15: Tab went to each "Show more" first, and the grid did not scroll to the tile with the cursor. The correction of 2026-11-15 is in the task file. Do V2 again with the new build.
- V3: press "Show more" with the keyboard. The focus goes to the first new row of that group, not to the sidebar.
- Wrong: Tab skips the list, the focus ring does not show, or the focus goes to the sidebar.

The [agent walk of 2026-11-18](reviews/agent-walk-2026-11-18.md) passed V1 with the focus on the sort menu, V2, and V3 in Tiles. V3 in Rows stays open. The record gives a case of two rings that is not confirmed.

The [second agent walk of 2026-11-18](reviews/agent-walk-2026-11-18-second.md) passed V3 in Rows.

## 18. ADR 0097 Task 007 The List Rows Truncate A Long Name - 2026-11-14

- Make the window 390 px wide. Open the Inbox, Search and a search with results.
- A long name shows its first words and an ellipsis on one line. No part of a word goes to the next line.
- The agent test draws these pages with names of 40 letters and finds no fault. It cannot see an ellipsis with no words (ADR 0063), so a person checks this.
- Wrong: a row that shows only "...", or a name on two lines.

The [agent walk of 2026-12-11](reviews/agent-walk-2026-12-11.md) passed the rows of Releases, search, saved searches and the Inbox, with and without spaces in the name.

## 19. ADR 0068 Task 002 The Stored Show Cue - 2026-11-14

Use a database copy with a populated playlist. Use a Linux desktop session.

1. Compile HitIt with `cargo build --locked --offline --bin hitit`.
2. Set `database_path` from `db_path` with `database_path="$(sed -n 's/^db_path = \"\(.*\)\"/\1/p' ~/.config/hitit/config.toml)"`.
3. Make a scratch directory with `scratch="$(mktemp -d)"`.
4. Make its data folder with `mkdir -p "$scratch/data/hitit"`.
5. Use `cp "$database_path" "$scratch/data/hitit/hitit.sqlite"` to write the configured database to the scratch folder.
6. Start HitIt with `XDG_CONFIG_HOME="$scratch/config" XDG_DATA_HOME="$scratch/data" XDG_CACHE_HOME="$scratch/cache" target/debug/hitit`.
7. Open My playlists. Open the populated playlist menu, then select "Load into Show Cue".
8. Open Show. Make sure that each cue row appears and no audio plays.
9. Open the playlist menu again. Make sure that it says "Replace Show Cue". Select it and make sure that Show lists the playlist.
10. Make sure that an unavailable row stays in the list and names its cause. A track with no download reads "Not downloaded". A track with a file that is not on the disk reads "File missing".
11. Make an empty playlist. Open its menu, then select "Replace Show Cue". Make sure that the status reads "The playlist has no tracks. The Show cue did not change."
12. Open Show and start the cue with the Start button. Open a playlist menu and make sure that "Replace Show Cue" is not available.
13. Stop the playback. Open the playlist menu again and make sure that "Replace Show Cue" is available.
14. Close HitIt. Use `rm -rf "$scratch"` to remove the database copy and scratch files.

- Incorrect: no cue rows appear, a missing file hides its row, the menu label is incorrect, or audio starts.

The [agent walk of 2026-12-11](reviews/agent-walk-2026-12-11.md) passed steps 7 to 13 with a null audio output. A person must make sure that no audio plays in step 8.

## 20. ADR 0068 Task 003 Show Plays The Cue - 2026-11-15

Use the scratch setup of section 19, steps 1 to 6. Use a playlist with three or more downloaded tracks. The check needs mpv and an audio output.

1. Open My playlists. Open the playlist menu, then select "Load into Show Cue". Make sure that no row of the playlist page has a Play control.
2. Open Show. Make sure that the first cue row has the selection border, that the play control shows the play icon, and that no audio plays.
3. Select the second cue row. Make sure that the selection border moves and no audio plays.
4. Select Start. Make sure that the second row has the current mark, that audio plays, and that the play control shows the pause icon (V1).
5. Select Pause, then Next. Make sure that the third row has the current mark and that no sound occurs. Select Resume and make sure that the third track plays from its start (V2).
6. Select Previous. Make sure that the second track plays. Make sure that Previous is not available on the first row and that Next is not available on the last row (V2).
7. Select Stop. Make sure that the audio stops and that the cue rows and their order stay (V2).
8. Select Start, then open My playlists. Press `ctrl-alt-p` two times. On macOS the key is `cmd-alt-p`. Make sure that the show pauses and then resumes (V3).
9. Close HitIt while the track plays. Start HitIt again with the command of section 19 step 6. Open Show. Make sure that the cue shows, that the play control shows the play icon, and that no audio plays (V4).
10. Select Start. Make sure that the Clear button above the cuelist does not show. Select Stop.
11. Select Clear. Make sure that a confirmation opens with the focus on Cancel. Select Clear in the confirmation. Make sure that the cuelist is empty (V5).
12. Open My playlists and a playlist menu. Make sure that it says "Load into Show Cue" (V5).
13. Press `ctrl-alt-p`. Make sure that nothing plays.

- Incorrect: a sound at step 5 before Resume, a move by two entries at the end of a track, audio after the restart, a Clear button while a track plays, or a cue row that changes its order.
- Also examine: the selection border of a cue row is a new mark. Say if the border is acceptable next to the current mark.
- Also examine: after a Next, the current mark moves and the selection border stays on its row.
- Also examine: the status line of Show uses the error color for each message, for example "Playback stopped". After a Next in pause it reads "Playing" and the track title.
- Also examine: the tooltip of the play control stays "Start Show" until the pointer leaves the control.
- Also examine: the empty cuelist reads "Queue is empty".

The agent check of 2026-11-15 ran these steps on an Xvfb display with a null audio output. It read the stored session after each step. It cannot hear audio, so each audio statement stays open for a person.

## 21. ADR 0092 Task 002 The Detail List Follows The Page Controls - 2026-11-16

[ADR 0092 task 002](tasks/adr-0092-task-002-detail-list-follows-the-page-controls.md) gives the procedure. Use a Linux desktop session with the Index and Library release pages available.

1. Compile HitIt with `cargo build --release --bin hitit`.
2. Start HitIt with `target/release/hitit`.
3. Open an Index release page with tracks.
4. Push Tab until “Reverse” has focus. Push Tab again. Make sure the first track row has the focus ring (V1).
5. Push Down. Make sure keyboard focus moves in the track list.
6. Repeat steps 3 to 5 on a Library release page with tracks (V2).
7. Close HitIt. Remove scratch folders that you created for this check.

- Incorrect: Tab skips the first track row, or Down does not move keyboard focus in the list.

The agent walk of 2026-11-16 ran steps 3 to 5 on an Xvfb display with the release binary, on the Index release "Waltz Tunes Volume 2". Tab went from "Reverse" to the first track row, Down moved the ring, and Shift+Tab went back to "Reverse". V1 passed there. The scratch Library had no tracks, so V2 stays open for a person.

## 22. ADR 0092 Task 003 Keyboard Entry Puts The Cursor On The Marked Row - 2026-11-16

[ADR 0092 task 003](tasks/adr-0092-task-003-entry-puts-the-cursor-on-the-marked-row.md) gives the procedure.

1. Compile HitIt with `cargo build --release --bin hitit`.
2. Start HitIt with `target/release/hitit`.
3. On Releases, scroll down and open a release. Push Back.
4. Scroll the list to the top, so the marked row is out of view.
5. Click "Search" in the sidebar. Push Shift+Tab. Make sure the marked row has the focus ring and is in view (V2).
6. On Artists in the Tiles view, open an artist and push Back. Put the focus in the grid with Tab or Shift+Tab. Make sure the tile of that artist has the focus outline and is in view (V1).
7. Do step 6 again in the Rows view (V2).

- Incorrect: no row has the ring after keyboard entry, or the list does not scroll to the marked row.

The agent walk of 2026-11-16 ran steps 3 to 7 on an Xvfb display with the release binary. On Releases, entry scrolled to "The Dark Plains - 00001" and showed the ring. On Artists, entry showed "2140" in the Rows view and "888childish" in the Tiles view. All three passed there.

The [agent walk of 2026-11-17](reviews/agent-walk-2026-11-17.md) could not walk V2, because the scratch Library had one release only.

## 23. ADR 0084 Task 040 The Release Page Shows Only The Rows In View - 2026-11-16

[ADR 0084 task 040](tasks/adr-0084-task-040-release-page-draws-only-the-rows-in-view.md) gives the procedure.

1. Compile HitIt with `cargo build --release --bin hitit`.
2. Start HitIt with `target/release/hitit`.
3. Search for "Global Fedpilled Industrial Complex". Open the release "GLOBAL FEDPILLED INDUSTRIAL COMPLEX".
4. Scroll from the top to the end with the mouse wheel. Make sure that the scroll has no lag and that the scrollbar thumb keeps its length (V1).
5. Push Tab until "Reverse" has the focus. Push Tab again. Push End. Make sure that the last row has the ring and is in view (V2).
6. Scroll to the middle. Open a track, then push Back. Make sure that the release page shows the same rows at the same position (V3).
7. Scroll down until the list bar goes out of view. Make sure that the pinned list bar shows. Scroll to the top and make sure that it does not show (V4).

- Incorrect: the scroll lags, the thumb changes its length, End does not show the last row, Back does not keep the position, or the pinned bar stays at the top.

The agent walk of 2026-11-16 ran steps 3 to 7 on an Xvfb display with the release binary. V1, V3 and V4 passed there, and End in V2 passed. Home in V2 did not show the first row, because of defect E in the task file. [ADR 0084 task 041](tasks/adr-0084-task-041-the-row-reveal-clears-the-pinned-bar.md) corrects defect E. The agent walk of task 041 passed Home in V2.

## 24. ADR 0084 Task 041 The Row Reveal Clears The Pinned Bar - 2026-11-16

[ADR 0084 task 041](tasks/adr-0084-task-041-the-row-reveal-clears-the-pinned-bar.md) gives the procedure.

1. Compile HitIt with `cargo build --release --bin hitit`.
2. Start HitIt with `target/release/hitit`.
3. Search for "Global Fedpilled Industrial Complex". Open the release "GLOBAL FEDPILLED INDUSTRIAL COMPLEX".
4. Push Tab until "Reverse" has the focus. Push Tab again. Make sure that row 1 has the ring and that the full ring is in view (V1).
5. Push End, then Home. Make sure that row 1 has the ring and that the full ring is below the pinned list bar (V2).
6. Push Down 14 times. Then push Up until row 1 has the ring. Make sure that each row with the ring is fully below the pinned list bar (V3).

- Incorrect: the ring is out of view after Tab, or the pinned list bar covers a part of the ring.

The agent walk of 2026-11-16 ran steps 3 to 6 on an Xvfb display with the release binary. V1, V2 and V3 passed there.

## 25. ADR 0101 Task 001 The Shared Tokens - 2026-11-16

[ADR 0101 task 001](tasks/adr-0101-task-001-shared-tokens.md) gives the procedure. Do each step in Dark and Light at M, at the usual width and at a narrow width.

- V1: Tab through a page. The focus ring is 2 px with no space between the ring and the control, and has the new focus color. It shows fully on a list row, a tile and a dialog button at 390 px and at 940 px.
- V2: an album, a track and a playlist page title is 26 px bold. An artist and a label page name is 42 px bold. No title is clipped. The title of the track inspector is also 26 px bold.
- V3: chips, fields, rows, popovers and cards show the new radii.
- V4: the text of each list and page keeps its position, with no clipped text and no overlap.
- V5: Settings at XL in a narrow window. The title and the two menus are on one line, with a small space between them.
- Incorrect: a ring is cut or has a space in it, a title has an incorrect dimension or is clipped, or text overlaps.

Agent walk, 2026-11-16, Dark only. The task file gives the details.

- V2, V4 and V5 pass.
- V3 passes for the HitIt radii. A gpui-component field keeps a corner of approximately 4 px. This is an open point of the task.
- V1 fails: a space shows between the ring and a button. [ADR 0101 task 014](tasks/adr-0101-task-014-the-button-ring-has-no-gap.md) corrects it.
- Task 014 is implemented. Its agent walk passed in Dark and Light: the ring of "Download album" is outside the fill with a gap, and the ring touches "⋯" and "Website".


The [agent walk of 2026-11-17](reviews/agent-walk-2026-11-17.md) passed V1 for a row at 1440 px, V2, V3 for the HitIt radii and V4 at 1440 and 440 px in Light. At XL and 390 px the page title shows one letter on each line, and the tab bar labels overlap. V5 shows the "Check" menu on its own line.

The [agent walk of 2026-11-18](reviews/agent-walk-2026-11-18.md) passed V1 for the dialog buttons and a page button at 390 px. A tile, a list row at 390 px and Light stay open.

The [second agent walk of 2026-11-18](reviews/agent-walk-2026-11-18-second.md) passed a list row in Light at 1120 px. A tile stays open: no ring showed. **At 390 px, the Releases list is not a Tab stop**, so a row at 390 px stays open.

The [third agent walk of 2026-11-18](reviews/agent-walk-2026-11-18-third.md) passed V1 for a tile in Dark and Light at 940 px, after an arrow key. In Light at 390 px, the page buttons and the dialog buttons passed. A list row at 390 px waits for [ADR 0092 task 004](tasks/adr-0092-task-004-the-list-comes-before-the-tab-bar.md), section 38.

The [agent walk of 2026-11-19](reviews/agent-walk-2026-11-19.md) passed V1 for a list row at 390 px in Dark and Light. Each agent item of V1 is now walked. V1 to V5 stay open for a person.

## 26. ADR 0101 Task 003 The Art Radius And The Art Shadow - 2026-11-16

Task: [ADR 0101 task 003](tasks/adr-0101-task-003-art-radius.md). Do the check in Dark and in Light at M.

- V1: on Releases, compare a row image, a tile and the page header image of a release. Each corner has a curve in proportion to the image. A tile corner does not have the curve of a button.
- V2: in Light, the page header image has a larger shadow than a tile. A row image has no shadow.
- Incorrect: an image has square corners, a small image has a large curve, or a row image has a shadow.

Agent walk, 2026-11-16, Dark only. V1 passes after a correction in the task. V2 is open, because the shadow does not show clearly on the dark background.

The [agent walk of 2026-11-17](reviews/agent-walk-2026-11-17.md) passed V2 in Light.

## 27. ADR 0101 Task 005 The System Accessibility Settings - 2026-11-16

Task: [ADR 0101 task 005](tasks/adr-0101-task-005-system-accessibility-settings.md). Each step needs a change of a desktop setting while HitIt runs.

- V1: set the HitIt profile to System. Turn on high contrast in the desktop settings. HitIt changes to its high-contrast profile with no restart.
- V2: turn on reduced animation in the desktop settings. Start a download. The download icon does not turn, and its word stays.
- V3: set the HitIt profile to Dark, with high contrast on in the desktop settings. The separators and the control outlines are clear.
- Incorrect: HitIt needs a restart, an icon continues to turn, or a separator is not clear.

Agent check, 2026-11-16: the mechanical tests pass. The Xvfb display has no desktop settings, so the agent did not walk V1 to V3.

The [agent walk of 2026-12-11](reviews/agent-walk-2026-12-11.md) passed V1 and V3 with a stub of the desktop settings. V2 has weak evidence: the download ring of ADR 0124 task 001 does not turn in any setting.

## 28. ADR 0101 Task 006 Dates In The System Language - 2026-11-16

Task: [ADR 0101 task 006](tasks/adr-0101-task-006-dates-in-the-system-language.md).

- V1: with the system language English, a release page shows its date as "Nov 12, 2026". The day is the day in your time zone.
- V2: start HitIt with `LANG=fr_FR.UTF-8`. A release page shows the date in French, for example "12 nov. 2026".
- V3: a playlist of more than one hour shows "1 h 12 min" and not "1h 12m".
- Incorrect: a date is in English with a French system language, or a total time shows "1h 12m".

Agent walk, 2026-11-16: V2 passes on the Xvfb display. V1 and V3 are open.

The [agent walk of 2026-11-17](reviews/agent-walk-2026-11-17.md) passed V3: "1 h 16 min" and "7 h 40 min". V1 stays open for the day in the time zone of the operator.

The [agent walk of 2026-12-11](reviews/agent-walk-2026-12-11.md) passed V1: one release shows Dec 7 in Auckland and Dec 6 in Los Angeles.

## 29. ADR 0101 Task 007 Loading States - 2026-11-16

Task: [ADR 0101 task 007](tasks/adr-0101-task-007-loading-states.md).

- V1: in My playlists, open a playlist of more than 100 tracks and scroll down fast. The gray rows that wait for their tracks show a soft light band that moves from left to right. The tracks replace them in the same places.
- V3: download three releases or more together. The count is of releases, not of tracks. Below the title "Downloading 2 of 3", a bar and a count such as "1 of 3 done" show. One album shows "0 of 1 done" until its last track. You can see the track of the bar in Dark and in Light.
- V4: turn on reduced animation in the desktop settings and do V1 again. The band does not move. The words stay.
- Incorrect: you cannot see the track of the bar, or the band moves with reduced animation on.

Agent walk, 2026-11-16: V1 and V3 could not be walked with the test data. V2 of the packet ("Adding…") is not possible, because the add has no busy condition.

The [agent walk of 2026-11-17](reviews/agent-walk-2026-11-17.md) could not walk V1 or V3: a local playlist has no loading rows, and only one release was downloaded.

The [agent walk of 2026-12-11](reviews/agent-walk-2026-12-11.md) passed V3 for a batch of 3 releases: "1 of 3 done". V1 and V4 stay open, because a local playlist has no loading rows.

## 30. ADR 0101 Task 002 The Page Header Glow - 2026-11-16

Task: [ADR 0101 task 002](tasks/adr-0101-task-002-header-glow.md).

- V1: in Dark and in Light, open an album page. A soft glow from the cover, with small grain, fills the top of the page. It fades into the background before the track list. Compare it with the same album on musicindex.org.
- V2: open a track page, an artist page and a label page. Each one shows the same glow.
- V3: open a page with an animated cover. The glow moves with the cover.
- V4: open an item with no image. The glow has the color of the item type.
- V5: open a page with a white cover and a page with a black cover. The header text is easy to read on each.
- V6: open a page. The page shows immediately, and the glow comes in after it.
- Incorrect: the glow has a hard edge, the text is hard to read, or the page waits for the glow.

Agent walk, 2026-11-16: V1 passes in Dark and Light. The agent did not compare it with musicindex.org. V2 passes for the artist page and the track page. V5 passes for the walked pages. V3, V4 and V6 are open.

The [agent walk of 2026-11-17](reviews/agent-walk-2026-11-17.md) found no animated cover and no item with no image for V3 and V4. V6 stays open.

The [agent walk of 2026-12-11](reviews/agent-walk-2026-12-11.md) passed V4 in Dark and Light, and V6. **V3 failed:** on an Index release page the glow moves, but the cover stays on its first frame. [ADR 0124 task 002](tasks/adr-0124-task-002-an-animated-cover-moves-in-the-page-header.md) owns the fix. The fix is implemented. V3 stays open for the operator.

ADR 0124 task 002 checks V1 to V3 are open for Index covers, Library covers and reduced motion.
Its [operator procedure](tasks/adr-0124-task-002-an-animated-cover-moves-in-the-page-header.md#operator-visual-check) includes motion-setting changes while the page stays open.

## 31. ADR 0101 Task 009 Open On musicindex.org - 2026-11-16

[ADR 0101 task 009](tasks/adr-0101-task-009-open-on-musicindex.md) gives the steps. Walk them in Dark and Light at M.

- V1: a release page shows the ExternalLink icon button after RSS. Its tooltip shows immediately and reads "Open on musicindex.org".
- V2: the release and track buttons open the same item on musicindex.org.
- V3: the artist feed and name pages open the same item on musicindex.org.
- Incorrect: a link opens an incorrect item, button sequence changes, the tooltip does not show immediately, or a page without a GUID shows a button.

Agent walk, 2026-11-16: V1 passes in Light. The button shows on the artist page and the track page. V2 and V3 are open, because the test display has no browser.

## 32. ADR 0101 Task 010 The Selected Look - 2026-11-16

Task: [ADR 0101 task 010](tasks/adr-0101-task-010-selected-look.md).

- V1: do this step in Dark, Light and the two high-contrast profiles. Look at the selected sidebar item, the selected segment "All" and a checked row in the selection mode of Releases. The three items have the same look: a soft blue fill that is lighter at the top, and a thin edge.
- V2: the label of each selected item has the text color, not blue. Only the icon is blue.
- V3: push Tab until the ring is on the selected sidebar item. The full ring shows over the look. Do this again on a selected list row.
- Incorrect: two selected items have a different look, a label is blue, or the look hides a part of the ring.

Agent walk, 2026-11-16: V1 and V2 pass in Light and Dark. V3 passes for the sidebar in Dark. The high-contrast profiles and V3 on a list row are open.

The [agent walk of 2026-11-17](reviews/agent-walk-2026-11-17.md) passed V1 and V2 in both high-contrast profiles, and V3 for the sidebar and for a row in High Contrast Dark.

## 33. ADR 0101 Task 012 The Levels On The Surfaces - 2026-11-16

Task: [ADR 0101 task 012](tasks/adr-0101-task-012-light-levels-on-surfaces.md).

- V1: in Light, the page is white. The toolbar, the cards of Show and the Cuelist panel are light gray. Tell if the gray toolbar is correct.
- V2: in Light, open My playlists with one playlist or more. An open playlist entry is white in its gray group.
- V3: open the sort menu of Releases. Then type `a` in the search field. Each layer has one soft shadow, in Light and in Dark.
- V4: move the pointer over a row of Releases. The hover fill shows in Light and in Dark.
- V5: the Dark theme looks as before.
- V6: make the window 300 px high and type `artist:a` in the search field. The field list stops at the window bottom and scrolls.
- Incorrect: a group is white in Light, or a layer has no shadow or two shadows.
- Incorrect: a hover does not show on a list row, or the field list goes below the window.

Agent walk, 2026-11-16: V1, V3, V4, V5 and V6 pass. V2 is open, because the test data has no playlist.

The [agent walk of 2026-11-17](reviews/agent-walk-2026-11-17.md) moved a file out of the scratch music folder, but the screenshot does not show the playlist row of that file. V2 stays open.

The [agent walk of 2026-11-18](reviews/agent-walk-2026-11-18.md) did not walk V2. V2 is about the unavailable row of a playlist page, which has the open entry level.

The [second agent walk of 2026-11-18](reviews/agent-walk-2026-11-18-second.md) found the unavailable row white on the white page in Light, with no gray group. The record asks the operator if the check text or the level of the row changes.

## 34. ADR 0101 Task 011 The Main Action - 2026-11-16

Task: [ADR 0101 task 011](tasks/adr-0101-task-011-main-action.md).

- V1: open an Index release page. "Download Album" is a Secondary button with a light tint, not a blue fill.
- V2: open a downloaded track. "Add to Playlist" is a Secondary button. Open the "⋯" menu. "MusicBrainz Lookup" is in the menu.
- V3: compare the header of a release page and a track page with the same page on musicindex.org. The two pages give the same weight to each button.
- Incorrect: a header button has a blue fill, or a button label does not use title case, for example "Add to playlist".

Agent walk, 2026-11-16: V1 and V2 pass in Light. V3 is open, because the test display has no browser.

## 35. musicindex ADR 0083 The Version Line - 2026-11-18

Task: [musicindex ADR 0083 task 001](tasks/musicindex-adr-0083-task-001-version-line.md).

1. Compile HitIt with `cargo build --release --bin hitit`.
2. Start HitIt with `target/release/hitit`.
3. Open Settings. Make sure that the tab row shows General, Library and Diagnostics.
4. Select Diagnostics. Make sure that the first row shows the version, for example "HitIt 0.1.0 (1b79b5b, 2026-11-18)", with "Copy" at its right (V1).
5. Drag the pointer across the line. Make sure that the text shows as selected (V2).
6. Click "Copy". Paste in a text editor. Make sure that the paste is the full line (V3).
7. Select General and Library. Make sure that these pages do not show the line.
- Incorrect: no line on Diagnostics, a line that is not the first row, a line on General or Library, a line that overlaps "Copy", text that you cannot select, or a paste that is not the line.

Agent check, 2026-11-18: an earlier layout put the line on each tab. V1 to V3 passed there in Dark and Light at 1440 px, and in Dark at 390 px, with a drag selection. A second agent check of the Diagnostics row passed V1, V3 and step 7 in Dark at 1440 px and at 390 px. The [third agent walk of 2026-11-18](reviews/agent-walk-2026-11-18-third.md) passed V1 to V3 and step 7 in Light at 1440 px and at 390 px, with a drag selection.

## 36. ADR 0093 Task 003 The Audio Cache In Library - 2026-11-18

Task: [ADR 0093 task 003](tasks/adr-0093-task-003-audio-cache-in-library.md).

1. Compile HitIt with `cargo build --release --bin hitit`.
2. Start HitIt with `target/release/hitit`.
3. Open Settings and select Library. Scroll to the end. Make sure that the section "Audio cache" comes after "Files". It shows "Cached files (N)", a hint and "Delete All Cached…" (V1).
4. Make sure that the list of cached files is below that row, with "Delete…" on each file (V2).
5. Select Diagnostics. Open the page menu. Make sure that it shows Database, Configuration, Background tools and App session, and no "Cached files" (V3).
6. Select Library. Click "Delete…" on one file. Make sure that a sheet asks "Delete the cached file of ..." with "Delete" at the left and "Cancel" at the right. Click "Cancel". Make sure that the file stays in the list (V4).
7. Click "Delete All Cached…". Make sure that the sheet gives the number of the files. Click "Cancel" (V4).
8. Do steps 3 to 7 in Light and Dark, at the usual width and at 390 px.
- Incorrect: no "Audio cache" section in Library, a file list that is not below its row, "Cached files" in the Diagnostics page menu, or a delete with no confirmation.

Agent check, 2026-11-18: V1 and V3 passed in Dark at 1440 px and at 390 px, with one scratch cache file. The [third agent walk of 2026-11-18](reviews/agent-walk-2026-11-18-third.md) passed V1 to V3 in Light at 1440 px and at 390 px. "Delete" on one scratch cache file at 390 px set the count to 0 and removed the file from the cache folder.

Agent check, 2026-12-11: V4 passed with three scratch cache files, in Dark for one file and in Light for all files, in a window 1120 px wide. Enter on the first focus selected "Cancel" and kept the files. Each confirm button deleted only the files that the sheet named. The sheet at 390 px waits for [ADR 0097 task 011](tasks/adr-0097-task-011-overlay-content-and-window-margins-fit.md), as each other confirmation does.

## 37. ADR 0074 Task 001 The Restore Band Scrolls At 390 px - 2026-11-18

Task: [ADR 0074 task 001](tasks/adr-0074-task-001-the-restore-band-scrolls-at-390-px.md).

1. Compile HitIt with `cargo build --release --bin hitit`.
2. Start HitIt with `target/release/hitit`. Make the window 390 px wide.
3. Open Settings, select Diagnostics and open Database. In the task menu ("Check"), select "Restore". The band shows "Restore database", "Review restore", "Upgrade backup", Cancel and "Copy database report".
4. Scroll the band with the wheel. Make sure that "Copy database report" shows fully (V1).
5. Tab from the first button of the band to "Copy database report". Make sure that the band scrolls to show each focused button with its full ring (V2).
6. Make the window 480 px and 1440 px wide. Make sure that the band and the action column look as before (V3).
7. Do steps 3 to 6 in Light and Dark.
- Incorrect: a button that is cut and does not come into view, or a band that is higher than before at 480 px.

The [agent walk of 2026-11-19](reviews/agent-walk-2026-11-19.md) passed step 3, V1 and V3 in Dark and Light. **V2 fails:** Tab goes to "Upgrade backup" and "Copy database report" below the edge of the band, and the band does not scroll. The walk record gives the preparation that enables the buttons.

A second agent walk on 2026-11-19, after the fix of defect 2, passed V1 and V2 in Dark and Light. At 480 px the band now shows two rows with all five buttons, and it is higher than before. Before the fix, two buttons were hidden at 480 px. The task file records this as an open operator choice for V3.

## 38. ADR 0092 Task 004 The List Comes Before The Tab Bar - 2026-11-18

Task: [ADR 0092 task 004](tasks/adr-0092-task-004-the-list-comes-before-the-tab-bar.md).

1. Compile HitIt with `cargo build --release --bin hitit`.
2. Start HitIt with `target/release/hitit`. Make the window 390 px wide.
3. Open Releases in the Rows view. Tab to "In Library", then push Tab one time. Make sure that the first row of the list shows the focus ring (V1).
4. Push Tab again. Make sure that the focus goes to the status bar items, then to Search, Releases, Show, Inbox and More in the tab bar (V2).
5. From Search, push shift+Tab. Make sure that the focus goes back through the status bar to the list (V3).
6. Make the window 1440 px wide. Make sure that the sidebar is still the first Tab stop of the window (V4).
7. Do steps 3 to 6 in Light and Dark.
- Incorrect: the list does not take the focus after "In Library", or a tab of the tab bar comes before the list.

The [agent walk of 2026-11-19](reviews/agent-walk-2026-11-19.md) passed V1 to V4 in Dark and Light. At 390 px the status bar has no Tab stop, so Tab goes from the list to Search in the tab bar.

## 39. ADR 0097 Task 008 The List Page Title Fits At 390 px - 2026-11-18

Task: [ADR 0097 task 008](tasks/adr-0097-task-008-the-list-page-title-fits-at-390-px.md).

1. Compile HitIt with `cargo build --release --bin hitit`.
2. Start HitIt with `target/release/hitit`. Make the window 390 px wide.
3. Open Releases, Artists, My playlists, Public playlists and the Inbox. Make sure that each title is on one line with no break inside a word (V1).
4. Make sure that the sort, the view buttons and Select go to a second line below the title when they do not fit beside it. Each control shows fully (V2).
5. Make the window 940 px and 1440 px wide. Make sure that the title and the controls are on one line, as before (V3).
6. At 390 px, search for `Searchqueryofonelongwordwithnospace0123456789`. Make sure that the query title is on a line of its own and breaks inside the word, and that the controls are below it. Then search for one short word, for example `jazz`. Make sure that the title and the controls are on one line (V4).
7. Do steps 3 to 6 in Light and Dark.
- Incorrect: a title that is not a query breaks inside a word, a control is cut, or the head is higher at 940 px than before.

The [agent walk of 2026-11-19](reviews/agent-walk-2026-11-19.md) passed V1 to V4 in Dark and Light.

## 40. ADR 0098 Task 001 Each Named Feed Keeps Its Own Title - 2026-11-19

Task: [ADR 0098 task 001](tasks/adr-0098-task-001-each-named-feed-keeps-its-own-title.md). The download needs a network that reaches `cdn.kolomona.com` and `sirlibre.com`.

1. Start HitIt with `target/release/hitit`.
2. Search for `Motive to Kill` and open the release. Download it.
3. After the download, make sure that the release page shows "Label: Sir Libre Records" (V1).
4. Click "Sir Libre Records". Make sure that the page title is "Sir Libre Records" (V2).
- Incorrect: a role row shows a GUID, or a feed page shows the title of a different feed.

The [agent walk of 2026-11-19](reviews/agent-walk-2026-11-19.md) passed V1 and V2 in Dark.

## 41. ADR 0098 Task 002 A Role Row Dot Has The Color Of Its First Role - 2026-11-19

Task: [ADR 0098 task 002](tasks/adr-0098-task-002-a-role-row-dot-has-the-color-of-its-first-role.md).

1. Search for `Ph@fe`. Make sure that the dot of the "Label · Host" row and the dot on the page of "Ph@fe" have the same purple label color (V1).
2. Search for `Thrash Forward` and open the Artists tab. Make sure that a "Feed" row and an "Artist" row keep their colors (V2).
3. Do steps 1 and 2 in Light and Dark.
- Incorrect: one feed shows two dot colors, or a "Feed" row changes its color.

The [agent walk of 2026-11-19](reviews/agent-walk-2026-11-19.md) passed V1 and V2 in Dark and Light.

## 42. ADR 0101 Task 015 "Load More" Shows The Focus Ring - 2026-11-19

Task: [ADR 0101 task 015](tasks/adr-0101-task-015-load-more-shows-the-focus-ring.md).

1. Open Releases in the Tiles view. Tab to "Load more". Make sure that it shows the focus ring, does not look dimmed, and that no load starts (V1).
2. Click the Tiles button, then push Tab. Make sure that the focus goes to Select and that the grid does not move to its end (V2).
3. Tab to "Load more" and push Enter. Make sure that more tiles load and that a new tile takes the focus ring (V3).
4. Do steps 1 to 3 in Light and Dark.
- Incorrect: a focused control shows no ring, or Tab moves the grid to its end.

The [agent walk of 2026-11-19](reviews/agent-walk-2026-11-19.md) passed V1 and V2 in Dark and Light. V3 is open: the walk cannot prove that the tile with the ring is the first new tile, because new tiles can sort between old tiles.

## 43. ADR 0101 Task 016 The Search Error Has A "Details" Fold - 2026-11-19

Task: [ADR 0101 task 016](tasks/adr-0101-task-016-the-search-error-details-fold.md).

1. In Settings, set `musicindex_endpoint` to `http://127.0.0.1:9` and save. Search for `hey`.
2. Make sure that the notice shows "Copy report" and below it the closed fold "Details" with a chevron that points right. The report does not show (V1).
3. Click "Details". Make sure that the report shows below the fold and that the chevron points down. Click "Details" again, and make sure that the report closes (V2).
4. Tab to "Details" and push Enter. Make sure that the fold opens, as in step 3.
5. Do steps 2 to 4 in Light and Dark. Then set `musicindex_endpoint` back to its value before step 1.
- Incorrect: the report shows at the start, or a label says "Show details" or "Hide details".

The [agent walk of 2026-11-19](reviews/agent-walk-2026-11-19.md#section-43-walk---2026-11-19-afternoon) passed V1 and V2 in Dark and Light, and step 4 in Dark.

## 44. ADR 0104 Task 002 The Group "Audio" And The First Start - 2026-11-19

Task: [ADR 0104 task 002](tasks/adr-0104-task-002-the-audio-group-and-the-first-start.md). The task is implemented. These checks wait for a person.

1. Open Settings, Audio. Make sure that the group shows "Speakers of this computer (mpv)", "No sound", the mpv state and "Play test sound" (V1).
2. Click "Play test sound". Make sure that you hear a tone for 2 seconds and that the question "Did you hear the test sound?" then shows (V2).
3. Start HitIt with an empty configuration folder. Make sure that it opens "Set up sound", and that "Continue" opens Music (V3).
4. Do steps 1 and 2 in Light and Dark.
- Incorrect: the group shows a typed value such as `null`, or the tone is silent and HitIt says nothing.

The [agent walk of 2026-11-19](reviews/agent-walk-2026-11-19.md#sections-44-to-46-walk---2026-11-19-evening) passed steps 1, 3 and 4 in Dark and Light. Step 2 needs a person, because the walk has no sound.

Operator check, 2026-11-19: step 2 passes for the tone. The question after the tone goes away, item 1 of the operator requests in the [agent walk of 2026-11-19](reviews/agent-walk-2026-11-19.md#operator-requests---2026-11-19).

## 45. ADR 0105 Tasks 001 And 002 "Go On Air" And "End Show" - 2026-11-19

Tasks: [ADR 0105 task 001](tasks/adr-0105-task-001-go-on-air.md) and [task 002](tasks/adr-0105-task-002-end-show-and-the-last-track.md). Both tasks are implemented. These checks stay open. They need a stream server and a second listening device.

1. Replaced by section 47 on 2026-11-19.
2. Click "Go on air". Make sure that the confirmation names the first track. Confirm, and make sure that the second device plays the show from the start of the first track (V2).
3. Mute the input of the stream. Make sure that the band shows "The stream gets silence" (V3).
4. Click "End show". Make sure that the confirmation lists the parts and the two notes. Confirm, and make sure that the second device stops (V4).
5. Go on air with a cue of one short track. At its end, make sure that the end band counts down. Click "Keep on air" and make sure that the stream stays on. Do it again with no click, and make sure that the show ends after 60 seconds (V5).
6. Do steps 1, 2 and 4 in Light and Dark.
- Incorrect: a part starts before the confirmation, or the band says that listeners hear the show.

The [agent walk of 2026-11-19](reviews/agent-walk-2026-11-19.md#sections-44-to-46-walk---2026-11-19-evening) passed V1 in Dark and Light at 1440 px and in Dark at 390 px. Steps 2 to 5 need a person.

Operator check, 2026-11-19: step 3 passes. Steps 4 and 5 close as replaced, as an operator choice in the [agent walk of 2026-11-19](reviews/agent-walk-2026-11-19.md#operator-requests---2026-11-19). Step 2 stays open.

## 46. ADR 0106 Tasks 001 And 002 The Cue Changes During A Show - 2026-11-19

Tasks: [ADR 0106 task 001](tasks/adr-0106-task-001-move-entries-during-a-show.md) and [task 002](tasks/adr-0106-task-002-a-load-opens-the-show.md). The two tasks are implemented. These checks stay open.

1. Play a cue of four tracks. Drag the fourth row to the third position. Make sure that the track does not stop (V1).
2. Click "Play next" on the fourth row. Make sure that it goes directly after the playing row, and that it plays when the playing track ends (V2).
3. Try to drag a played row and the playing row. Make sure that they do not move (V3).
4. In Music, click "Load into Show cue" on a playlist. Make sure that Show opens with that cue (V4).
5. Clear the cue. Make sure that Show lists the playlists, and that "Load into Show cue" on a row loads it (V5).
6. Do steps 1 and 5 in Light and Dark.
7. Clear the cue. On the on air band, click "Open playlists" on the row Show cue. Make sure that Show shows the playlists of step 5 (V5).
- Incorrect: a move stops or restarts the track, or a played row moves.

The [agent walk of 2026-11-19](reviews/agent-walk-2026-11-19.md#sections-44-to-46-walk---2026-11-19-evening) passed V1 to V5 and step 7 with a null audio output in Light, and V5 in Dark. The sound of a move needs a person.

Operator check, 2026-11-19: step 1 passes with sound.

## 47. ADR 0107 Task 001 The Cards Hold The On Air Status - 2026-11-19

Task: [ADR 0107 task 001](tasks/adr-0107-task-001-the-cards-hold-the-on-air-status.md). Use Mixxx, butt, a stream server, and a second device for V4 and V5.

1. Use `cargo build --bin hitit`, then start `target/debug/hitit`.
2. Open Show. Use Light and Dark at 1440 px and 390 px. The band must show only its button row (V1).
3. With no encoder set up, the Stream card must show Attention. Its inspector must show the cause and Change. The band must say "Stream is not ready" (V2).
4. Open Live Metadata. Its inspector must show the "Show information" switch (V3).
5. Use Mixxx and butt to connect a stream without HitIt. Make sure the Stream card says "Connected outside HitIt". End show must be unavailable (V4).
6. Connect a stream through HitIt. Select "End show" and confirm. The second device must play no audio after this (V5).
7. Disconnect each stream that HitIt connected. Stop Mixxx and butt if you started them for this test.

Look for these errors:

- HitIt disconnects the Mixxx stream.
- The band shows text above the cards.
- The inspector does not show its cause.

Agent walk on Xvfb, 2026-11-20, debug build of 932a98c with the two corrections below. The Library and the cue were empty.

- V1 passed in Dark and Light at 1440 px, and in Dark at 390 px. At 390 px the inspector covers the cards. The panel did this before this task.
- V3 passed. The switch changes the Live Metadata card from Attention to Not ready.
- V2 passed for the card and the inspector. With an empty cue, the band says "Source is not ready". The operator must examine "Stream is not ready" with a ready cue.
- Corrected: "Change" in the Stream inspector opened Music. Now it opens Settings, Diagnostics, Configuration repair.
- Corrected: the Status row of each inspector did not align with the other rows.

Open for the operator: V4, V5, and step 3 with a ready cue.

Operator check, 2026-11-21, debug build: V1, V4 and V5 passed. V4: with the Mixxx stream on, the Stream card showed "Connected outside HitIt", and the band showed "Go on air". V5: after a Connect from the Stream card, "End show" disconnected the stream. The "Stream is not ready" text of step 3 stays open.

The check found these defects. Each one is corrected:

- Connect did not connect, because the configuration had `default_server_name = "default"` and butt has no server with that name. The operator removed the line. Settings has no field for this setting. The list of shows must own it.
- The band showed "Go on air" and "End show" together. Now it shows one of the two.
- After "End show", the Stream card showed "Connected outside HitIt" for a short time, because the watch was late. Now the record stays until the watch shows the stream off.
- The "End show" button was grey. Now it has the destructive style.

## 48. ADR 0108 Task 002 The Popup Has Check Boxes - 2026-11-21

Task: [ADR 0108 task 002](tasks/adr-0108-task-002-the-popup-has-check-boxes.md). The task is implemented. These checks stay open. Use a Library with two or more files. The tags of each file must differ from the stored metadata.

1. Open the popup "Update n files". Make sure that each file and each change has a check box, and that all boxes are checked. Do this in Light and Dark (V1).
2. Clear one change of a file with two changes. Make sure that the box of the file shows Mixed. Select "Write Tags". Make sure that the app writes the other change (V2).
3. After step 2, make sure that the count falls. Open the popup. Make sure that it shows "Skipped (1)", folded (V3).
4. Skip each remaining change. Make sure that the status bar shows "Skipped tag changes (n)". Click it. Make sure that the popup shows the section unfolded. "Write Tags" must stay unavailable until you select a skip (V4).
5. Select a skip and select "Write Tags". Make sure that the file gets the stored value, and that the skip goes (V5).
6. In the popup, press Tab. Make sure that the focus moves to each check box, and that Space changes it (V6).
- Incorrect: a click on the text does not change its box. The file box does not show Mixed. "Write Tags" is available with no selected skip.

The agent did steps 1 to 6 on Xvfb on 2026-11-21 with one downloaded single and `mid3v2`. Each step gave the correct result. The walk found these defects. Each one is corrected:

- The popup stopped the app when it opened. The dialog read the Library app while the Library app was in its update.
- A click on a change line also changed the box of its file.
- Tab did not move to the check boxes.

## 49. ADR 0109 Task 001 "Check All Feeds" Reads RSS Of Changed Feeds - 2026-11-21

Task: [ADR 0109 task 001](tasks/adr-0109-task-001-changed-feeds-get-one-rss-check.md). The task is implemented. The mechanical criteria pass. These visual checks stay open. They use the data of the operator.

1. Select "Check all feeds" when musicindex shows no changed feed. Make sure that the check ends in a shorter time. The timing run of 2026-11-21 took 8.8 s (V1).
2. Change one feed in musicindex. Select "Check all feeds". Make sure that the feed updates. Open the playlist of the feed. Make sure that the RSS differences of that feed show where the differences of the RSS check show (V2).
- Incorrect: the check takes 8.8 s or more when no feed changes. The feed updates, but its differences do not show in the playlist.

The agent cannot do these steps. The data of the operator is not available to the agent.

Correction, 2026-12-22: before that date, the playlist did not show the differences of V2. The runtime tests of the task prove the correction. V2 stays open.

## 50. ADR 0110 Task 002 Reserved Rows On The Show Page - 2026-11-21

Task: [ADR 0110 task 002](tasks/adr-0110-task-002-reserved-rows-on-the-show-page.md). The task is implemented. The mechanical criteria pass. These visual checks are open.

Agent walk on Xvfb, 2026-11-21, with a scratch configuration and no publisher host. Steps 1 and 3 passed. Step 9 passed: the dialog showed "No row stored" and named check 3 (regular file). Step 10 passed with two Dead fixture rows: the Reserved row showed "Kind: Reserved", "Check", no "Replace" and the text of Decision 5. The Created row showed "Kind: Created" and "Replace". The event picker showed "Reserved" and "Created" on the two rows (the kind part of step 8). The agent did not select "Copy" and did not walk steps 2, 4 to 7 and 11 to 13. Steps 4, 7 and 11 to 13 need your relay and a publisher target, so the operator does them.

Use the Show page with the Event section open in the side panel. The steps use the show name `check-show`. Choose a different name if you prefer.

1. Select the Event card. In the inspector, make sure that the button "Add reserved event" shows next to "Logs" and "More" (V1).
2. Select "Add reserved event". Make sure that the dialog has the fields "Show name", "Event ID", "Token file path" and "Label (optional)". The "Show name" field must be empty. The text "Type a show name to see the relay command." must show, and "Copy" must be unavailable (V1).
3. Type `check-show` in "Show name". Make sure that the "Token file path" field shows a path that ends in `/reserved/check-show.token`. Make sure that the relay command shows `tools/relay-event reserve check-show` and the same path (V1).
4. Select "Copy". Paste the text in a terminal prompt. Do not run it. Make sure that it is the same command as in the dialog (V1).
5. Type `.x` in "Show name". Make sure that the dialog gives a hint about the allowed characters, that "Copy" is unavailable, and that the path field is empty (V1).
6. Type `check-show` again. Change the path field to a different path. Type `check-show2` in "Show name". Make sure that the path field keeps the different path (V1).
7. Run the command from step 4 in a terminal, with your own relay. Type the event ID that the command prints in "Event ID". Type its token file path in "Token file path". Select "Add". Make sure that the dialog shows "Added reserved event" with the event ID, and that "Add" is then unavailable (V1, V2).
8. Select "Close". In the inspector, make sure that the line "Kind: Reserved" shows. Open the event picker. Make sure that the line of the new event ends in "Reserved" before the ID, and that the other events show "Created" (V2).
9. Open the dialog again. Enter an event ID and a path that does not exist. Select "Add". Make sure that the dialog shows "No row stored" and names the failed check, and that the event picker has no new row (V1).
10. When the reserved event is Dead, make sure that the inspector shows "Check" and no "Replace" (V2). Make sure that its text tells you to reserve a new event with the relay command, and then to add it. Skip this step when you cannot make the relay report `event_not_found`.
11. Configure a target that carries a different event than the selected one. Select the selected event, then "Attach". Make sure that a dialog "Replace the event on the target?" shows the event ID on the target and the selected event ID. Select "Cancel". Make sure that the target keeps its event (V3).
12. Select "Attach" again, then "Replace event". Make sure that the target now carries the selected event (V3).
13. Select "Attach" on a target that carries no event or the selected event. Make sure that no dialog shows (V3).
- Incorrect: a button or field is missing, or the command and the path differ. Also incorrect: "Copy" copies other text, a Dead reserved row shows "Replace", or Attach changes the target with no question.

## 51. ADR 0111 Task 003 A Show That Mixxx Plays - 2026-11-21

Task: [ADR 0111 task 003](tasks/adr-0111-task-003-a-show-that-mixxx-plays.md). The task is implemented. The mechanical criteria pass. These visual checks are open.

Use a scratch configuration with one `[[broadcast.hosts]]` entry that has `instance_name = "mixxx"` and one `[[broadcast.hosts.show_instances]]` entry with the name `show-1`. Do not start or stop a unit of the private instance. Steps 8 to 11 use a show instance that you made.

1. Open the Show page and select the Live Metadata card. Make sure that the card text and the inspector show one line for each instance, and a mark on the instance that holds Mixxx (V1).
2. Select the button "Make show instance" in the Live Metadata inspector. Make sure that the dialog shows the fields for the instance name and the target name (default `default`), and a list of the Reserved rows (V2).
3. Make an instance that exists. Make sure that the second dialog "Change the instance?" shows and names the instance and the event (V2).
4. Select the Source card. Make sure that the inspector shows the settings "Player: HitIt" and "Show instance". Select "Player: Mixxx" and make sure that the text says that track data starts with the next track in Mixxx (V3).
5. With Mixxx and a selected show instance, select "Go on air". Make sure that the confirmation lists the Mixxx steps: switch the producer, check the event, connect the stream, start the recording (V3).
6. Select the private instance (`mixxx`) in "Show instance". Make sure that red text names ADR 0111 Decision 4 and the name of the private instance in the Source inspector and in the Live Metadata inspector, and that Attach and Detach are not available (V4).
7. Clear the selection or start without a show instance. Make sure that "Go on air" is not available and the text says "Make or select a show instance" (V5).
8. With a show instance selected and Player: HitIt, make sure that the Source inspector gives no drop folder problem and that "Go on air" is available when its other conditions are met. Make sure that the file `TARGET.nowplaying.json` shows in `$XDG_RUNTIME_DIR/musicindex-live-publisher/INSTANCE/nowplaying` after a track starts, with `INSTANCE` and `TARGET` of the selected show instance (V5).
9. Start HitIt with `XDG_RUNTIME_DIR` not set, or with a host that uses `transport = "ssh"`, and select a show instance. Make sure that "Go on air" with Player: HitIt is not available, and that the Source inspector says that the drop folder is local or that `XDG_RUNTIME_DIR` is not set (V5).
10. In the Live Metadata inspector, with a show instance selected, make sure that Start, Stop and Reset of the role units act on the units of that instance. With the private instance selected, make sure that they are unavailable and that the red text names ADR 0111 Decision 4 and the private instance (V4).
11. With no selected show instance, make sure that the role units show the state of the private units, and that Start, Stop and Reset are unavailable with the text "Make or select a show instance" (V5).
- Incorrect: a line or a button is missing, a refused action is available, or the refusal text gives no reason.

Agent walk, 2026-11-21, on Xvfb with a scratch configuration, `XDG_RUNTIME_DIR` not set and no user bus. The agent did not select a control that starts or stops a unit, runs the setup helper or starts a show.

- Step 1: the inspector shows the lines "mixxx: relay sender Unknown, producer Unknown" and "show-1: relay sender Unknown, producer Unknown". With no bus, no instance holds Mixxx, so no mark shows. The mark is open for the operator.
- Step 2: passed. The dialog shows the instance name, the target name `default` and the Reserved row with its endpoint and event ID.
- Step 4: passed. The Source inspector shows "Player: HitIt" and "Show instance". The player list has HitIt and Mixxx. With Mixxx and `show-1`, the text says that the show sends track data only from the next track that starts in Mixxx.
- Step 6: passed. With `mixxx`, the red text names ADR 0111 Decision 4 and `mixxx` in the Source inspector and in the Live Metadata inspector. "Go on air" is not available with the text "mixxx is the private instance".
- Step 7: passed. With no selection, "Go on air" is not available with the text "Make or select a show instance".
- Step 9: with `show-1` selected and `XDG_RUNTIME_DIR` not set, the Show page shows the red text "XDG_RUNTIME_DIR is not set, so the show instance show-1 has no drop folder".
- Step 11: the red text "Start, Stop and Reset act on a show instance. Make or select a show instance." shows. With no bus, the agent cannot see the unit buttons when they are available.

These items are open for the operator: steps 1 (the mark), 3, 5, 8 and 10. The `systemctl` output of ADR 0111 task 002 on a system with a user bus is also open.

## 52. ADR 0119 Task 001 Tag Write Report In The Status Bar And Inbox - 2026-12-02

Task: [ADR 0119 task 001](tasks/adr-0119-task-001-tag-write-report-in-status-bar-and-inbox.md). The operator check is open.

Agent walk on Xvfb, 2026-12-02, with a scratch Library of one file:

- V1: after the write, the sidebar shows no report below "Check all feeds". Correct.
- V2: the status bar shows "7:41:03 PM The app wrote tags to 1 file. The Inbox has the report.". The time is the finish time of the write. Correct.
- V3: Inbox, Updates, shows the summary with the finish time, the line "Wrote 2 frames to Noise." and "Dismiss", in Dark and in Light. The Inbox count is 1. Correct.
- V4: "Dismiss" removes the report and the Inbox count. The checksum of the file does not change. A second write gives a new report. Correct.
- V5: Tab moves the focus to "Dismiss", and Enter operates it. Correct. Space does not operate it. Space also does not operate the older "Update 1 file" button of the Inbox, so the Space fault is not from this task. Open point 1.

Open points:

1. Space does not operate a focused button on the Inbox page. Enter does. No task owns the fix yet.
2. The Inbox summary gives the time in UTC, and the status bar gives the local time. The summary words come from the existing `write_report`.

Operator steps. Use a Library with one or more files that have tags different from the stored metadata, so that "Update n files" shows.

1. In a desktop session, run `cargo build --bin hitit`, then `target/debug/hitit &`.
2. Select "Update n files" and click "Write Tags". Make sure that the sidebar shows no report below "Check all feeds", and that the status bar shows the summary with the time of the write.
3. Open Inbox. Make sure that Updates shows the report with one line for each file.
4. Click "Dismiss". Make sure that the report goes and that the Inbox count falls by one.
5. Close HitIt. No cleanup is necessary.

- Incorrect: the sidebar shows a report, the status bar time is not the time of the write, a file line is missing, or Dismiss changes a file.

## 53. ADR 0120 Tasks 001 And 002 A Required Field Has A Red Mark - 2026-12-03

Tasks: [ADR 0120 task 001](tasks/adr-0120-task-001-required-field-mark.md) and [task 002](tasks/adr-0120-task-002-missing-field-error.md). The operator check is open.

Agent walk on Xvfb, 2026-12-03, with a scratch config and a scratch music folder:

- V1: "Add reserved event" shows "* Required" above "Show name". "Event ID" and "Token file path" have a red asterisk after a space. "Show name" and "Label (optional)" have no asterisk. Correct.
- V2: "Make show instance" shows the legend and an asterisk on both name fields. Correct.
- V3: Database tools, task Backup, shows the legend and two marks. Task Check shows no mark, and its empty field shows no red after Tab. Correct.
- V4: Settings, group Library, shows the legend above the first section and the mark on "Music Index endpoint". Correct.
- V5: the asterisk is red in Dark, Light and High Contrast Light. In High Contrast Light the red is dark. The contrast test gives 4.5:1 or more. Correct.
- V6: a new "Add reserved event" shows no red, and Add is off. Correct.
- V7: Tab out of an empty Event ID gives a red edge and "Add the event ID." below it. Correct.
- V8: one character removes the red at once. Backspace shows it again. Correct.
- V9: the blue focus ring is outside the red edge, and both show. Correct.
- V10: Settings, group Library: a cleared endpoint shows red and "Add the Music Index endpoint.", and Save is off. Correct.

Open points:

1. A screen reader check is open. The accessibility label of a required input ends with ", required", and a missing field adds its error line (ADR 0120 Decision 4 and Decision 6 item 7). GPUI has no required state and no invalid state.

ADR 0120 Decision 3 removes the legend requirement from this recorded walk.
Decision 8 replaces the disabled-submit requirement. Section 58 gives the new press checks.

Operator steps:

1. In a desktop session, run `cargo build --bin hitit`, then `target/debug/hitit &`.
2. Open Show, click the Live Metadata card, then click "Add reserved event". Make sure that Event ID and Token file path have red asterisks.
   A new form must show no red edge. Add must look off. No legend must show.
3. Click in "Event ID", then press Tab. Make sure that the field gets a red edge and that "Add the event ID." shows below it. Press Shift+Tab and type one character. Make sure that the red goes away at once and that the focus ring shows. Press Backspace. Make sure that the red shows again. Click Close.
4. Open Settings, click Library. Make sure that Music Index endpoint has a red asterisk. No legend must show. Clear the endpoint and press Tab. Make sure that the row shows red and that Save is off. Type the endpoint again. Do not click Save if you changed nothing else.
5. Open Settings, Diagnostics, Database. Select the task Backup. Make sure that both path fields have a red asterisk. Select the task Check. Make sure that it shows no asterisk.
6. Close HitIt. No cleanup is necessary.

- Incorrect: an asterisk is not red or has no space before it, an optional field has a mark, a new form shows red, the red stays after a value, the focus ring is not visible on a red field, or Save or Add is on while a required field is empty.


## 54. ADR 0097 Task 009 Item Page Fit - 2026-12-05

Task: [ADR 0097 task 009](tasks/adr-0097-task-009-item-page-headings-and-buttons-fit.md).

This check needs Library entries with long names and a playlist.

1. Use `cargo build --bin hitit` in a terminal.
2. Use `target/debug/hitit` in a terminal in a desktop session.
3. Set the window width to 390 px.
4. Open a feed page, a name level page, a singles group page and a window group page.
5. Make sure each long heading shows the full name. It wraps at spaces and has no ellipsis.
6. Open a playlist page. Make sure "Check RSS" and "Load into Show Cue" show their full text.
7. Set the window width to 940 px, then 1440 px. Make sure the headings and buttons look as before.
8. Repeat steps 3 to 7 in Light and Dark.
9. Close HitIt. Put the window dimensions and theme back if necessary.

Incorrect: a heading ends with an ellipsis, a button text is cut, or a heading is higher at 940 px.


## 55. ADR 0097 Task 011 Overlay Fit Faults - 2026-12-05

Task: [ADR 0097 task 011](tasks/adr-0097-task-011-overlay-content-and-window-margins-fit.md).
The [task 005 report](reviews/adr-0097-task-005-fit-check.md) records 148 known faults.

ADR 0101 task 013 corrects the width, window margin and scroll faults. The 78 text faults remain.
The main session walked part of the task 013 check on Xvfb. The operator visual checks remain open.
The task gives the terminal commands, required Library data, visual criteria and cleanup.
[Task 013](tasks/adr-0101-task-013-sheets-fit-the-window.md) removes 98 corrected marks.
Its V1 to V3 checks remain open.
The [report procedure](reviews/adr-0101-task-013-sheets-fit-the-window.md#operator-visual-check) gives the commands, required data and cleanup.

## 56. ADR 0097 Task 010 Show Page Fit - 2026-12-05

Task: [ADR 0097 task 010](tasks/adr-0097-task-010-show-page-name-and-transport-fit.md).

This check needs a show instance with a long name.

1. Use `cargo build --bin hitit` in a terminal.
2. Use `target/debug/hitit` in a terminal in a desktop session.
3. Set the window width to 390 px. Open Show.
4. Make sure the control "Show instance" ends with an ellipsis and stays in its panel.
5. Open the menu of that control. Make sure it shows the full instance name.
6. Make sure the four transport buttons are fully visible.
7. Set the window width to 940 px, then 1440 px. Make sure the Show page looks as before, except the instance name.
8. Repeat steps 3 to 7 in Light and Dark.

Incorrect: a transport button is cut or hidden, or the control is wider than its panel.

The [agent walk of 2026-12-11](reviews/agent-walk-2026-12-11.md) passed steps 3 to 6 in Dark and Light. It found two other faults on the Show page: at 390 px the open side panel makes the cards unreadable, and the status lines of the cards are cut with no ellipsis.

## 57. Musicindex ADR 0119 Task 001 Curator Rows - 2026-12-05

Task: [One row for each curator](tasks/musicindex-adr-0119-task-001-one-row-for-each-curator.md).

Operator checks V1 and V2 remain open.
The [review](reviews/musicindex-adr-0119-task-001-one-row-for-each-curator.md#operator-visual-check) gives the commands, required node, expected result and cleanup.
Musicindex ADR 0119 R-CURATOR-7 and ADR 0116 Decision 26 replace the former curator groups.
The playlist page Curator row keeps musicindex ADR 0081 R-CURATOR-4.


## 58. ADR 0120 Task 003 No Legend And A Press On The Off Button - 2026-12-05

Task: [ADR 0120 task 003](tasks/adr-0120-task-003-no-legend-and-a-press-on-the-off-button.md).

Operator checks V1 to V4 are open.
The [review](reviews/adr-0120-task-003-no-legend-and-off-button.md#operator-visual-check) gives the commands, expected results, system needs, and cleanup.
ADR 0120 Decision 3 removes the legend check from section 53.
Decision 8 replaces the disabled-submit expectation of tasks 001 and 002 with the off look and a press.
The surviving mark, contrast, blur, change, and accessibility checks of section 53 stay open.

The [agent walk of 2026-12-11](reviews/agent-walk-2026-12-11.md) passed V2 to V4 and the empty registry in Light, and V1 for each form but the Studio live item editor.

## 59. Musicindex ADR 0118 Task 001 Search Examples And Filters - 2026-12-05

Task: [Search examples and filters](tasks/musicindex-adr-0118-task-001-example-queries-playlist-and-role.md).

Operator checks V1 and V2 remain open.
The example `kind:playlist songs` of musicindex-lib `c03b25a` replaces `kind:playlist after:2025-01-01`. V1 checks that a click on it shows playlists.
V1 of [task 002](tasks/musicindex-adr-0118-task-002-playlist-row-words.md) is open. In the results of `kind:playlist upbeats`, the UpBeats row shows the playlist dot and "Playlist". It shows no artist, no track count and no download icon.
Step 11 of the review checks the correction of the playlist page with 1,094 items. The page builds only the entries near the view.
The [review](reviews/musicindex-adr-0118-task-001-example-queries-playlist-and-role.md#operator-visual-check) gives the commands, node requirements, expected results, and cleanup.
The crate owns the examples and notes under musicindex ADR 0118 R-QUERY-21 to R-QUERY-23.

## 60. ADR 0123 Task 001 Packet c Studio Settings - 2026-12-08

The visual checks of packet c are open.
The [task](tasks/adr-0123-task-001-studio-live-items.md#operator-visual-check) gives the commands, the Studio needs, the expected results and the cleanup.
Examine the pairing, the cancel step, the feed refresh, the connection states and the disconnect report in the Inbox.
At 390 px and XL, the shared dialog cuts the left edge of the pairing sheet. ADR 0097 task 011 owns that correction.

## 61. ADR 0123 Task 001 Packet d Part 1 Show Live Items - 2026-12-08

The Show feed menu, the row Live item, the sheet All Live Items and the status confirmations need an operator check (V3).
The [task](tasks/adr-0123-task-001-studio-live-items.md#operator-visual-check-of-packet-d-part-1) gives the commands, the Studio needs, the expected results and the cleanup.
The fit test records 24 faults of the shared dialog and menu. ADR 0097 task 011 owns their corrections.

## 62. ADR 0123 Task 001 Packet d Part 2 Edit Sheet - 2026-12-08

V4 and the Replace check are open.
The [task](tasks/adr-0123-task-001-studio-live-items.md#operator-visual-check-of-packet-d-part-2) gives the commands, the Studio needs, the expected results and the cleanup.

## 63. ADR 0123 Task 001 Packet e Show Status - 2026-12-08

V5 and the Studio start, retry, end and end band checks are open for both show players.
The [task](tasks/adr-0123-task-001-studio-live-items.md#operator-visual-check-of-packet-e) gives the commands, Studio needs, expected results and cleanup.
The shared dialog cuts its left edge at 390 px. ADR 0097 task 011 owns this defect.

## 64. ADR 0124 Task 001 Library And Download Icon - 2026-12-08

Parts 1 and 2 are implemented. The operator checks V1 to V3 remain open.
The [task](tasks/adr-0124-task-001-library-and-download-icon.md#operator-visual-check) gives the commands, network needs, expected results and cleanup.
Examine the icons, the stop and retry actions, and the ring during the download. The ring must not turn.

## 65. ADR 0125 Task 001 View Control And View Menu - 2026-12-09

The task is implemented. Operator visual checks V1 to V4 remain open.
The [task](tasks/adr-0125-task-001-view-control-and-view-menu.md#operator-visual-check) gives the commands, expected results, macOS requirement, and cleanup.
Examine the list page, release section, pinned list bar, and macOS View menu in dark and light.
The [inspection](reviews/2026-12-09-adr-0125-view-control-and-menu.md) records the agent checks.

## 66. A Release Download Takes The Present RSS

[ADR 0116 task 007](tasks/adr-0116-task-007-a-release-download-takes-the-present-rss.md) is implemented. Operator visual check V1 remains open.
The task gives the commands, network needs, expected result, and cleanup.
The check needs a release with older item GUIDs in its MusicIndex copy than in the fetched RSS document.
A live example is not guaranteed. The Library must contain the fetched RSS tracks without a download failure.

## 67. ADR 0116 Task 002 HTTP Error Body - 2026-12-11

The task is implemented. Visual check V1 remains open.
The [task](tasks/adr-0116-task-002-an-http-error-shows-no-page-source.md#operator-visual-check) gives the endpoint, commands, expected result and cleanup.
The Releases error row must show HTTP 503 and "Try again", with no HTML.

## 68. ADR 0116 Task 003 Group Title - 2026-12-11

The task is implemented. Visual check V1 remains open.
The [task](tasks/adr-0116-task-003-a-group-keeps-the-name-of-its-feed.md#operator-visual-check) gives the steps and cleanup.
A window group title must stay the same after a single enters the Library.


## 69. ADR 0063 Task 006 Show Cards And Panel - 2026-12-11

The task is implemented. Visual checks V1 to V3 and open point 1 remain open.
The [task](tasks/adr-0063-task-006-show-cards-readable-beside-the-panel.md#operator-visual-check) gives the commands, fixture needs, expected results and cleanup.
Examine the cards and scroll areas at 390 px in Dark and Light.
Examine the summary ellipsis at 940, 1120 and 1440 px.
Examine the card sequence and transport after the panel closes.

The panel placement below the cards at narrow widths needs operator approval.

## 70. ADR 0107 Task 002 Source Card Cue Count - 2026-12-11

The task is implemented. Visual checks V1 and V2 remain open.
The [task](tasks/adr-0107-task-002-the-source-card-counts-the-cue.md#operator-visual-check) gives the commands, Library requirements, expected results, and cleanup.
With HitIt, the Source card must count the cue and change without navigation after a cue change.
With Mixxx, the Source card must name the Library count.

The Open control lists Library readiness problems.
The list can include tracks that are not in the cue.

## 71. ADR 0126 Task 001 Link State Words - 2026-12-12

The [task](tasks/adr-0126-task-001-the-link-states-use-the-shared-words.md#visual-criteria) gives V1 to V3. HitIt uses the words of musicindex ADR 0143 for the link states.

- V1: Music, Public playlists, in Dark and Light. A row of "Other playlists" with a one-way link shows "(claim)" in the muted text color.
- V2: an artist page with no agreed role, such as DETOX, in Dark and Light. The header shows "Artist · role from the release" next to the hollow dot.
- V3: Music, Artists, scope All. The second group has the heading "Artists · role from the release".

The agent walked V2 and V3 on Xvfb in Dark and Light, and both passed. V1 remains open because no live public playlist has a one-way link.

## 72. ADR 0126 Task 002 One-Side Links And Links That Disagree - 2026-12-12

The task is implemented. Operator visual checks V1 and V2 remain open.
The [task](tasks/adr-0126-task-002-one-side-and-conflict-links.md#operator-visual-check) gives the commands, expected results and cleanup.

- V1: Music, Artists, scope All, in Dark and Light. Each row of the group "Artists · role from the release" shows a hollow dot and "Artist · role from the release", then its counts.
- V2: the page of Sir Libre Records, in Dark and Light. It shows "As label", "Links that disagree on the role" with its note, and "Claims".

The agent inspected V1 and V2 on Xvfb in Dark and Light on 2026-12-12. V1 and V2 were Green.
The agent also inspected the Artists search tab. These results close no operator gate.

## 73. ADR 0127 Grant Command Integration - 2026-12-14

[Task 001](tasks/adr-0127-task-001-grant-commands.md) adds the publisher grant command code without a caller or screen.
The ADR 0127 manual integration check remains open.
It waits for the operator check of task 002. The relay grant routes are deployed. On 2026-12-15 the publisher session passed the grant check of relay ADR 0017 and publisher ADR 0051 on the test station (musicindex-live-publisher `97d733f`).
The orchestrator supplies the publisher and relay commits.

The operator must issue a grant on the test station, list it, then revoke it.
The operator must examine the grant path and the typed command results.
HitIt must not read token text during this check.
Task 002 supplies the panel and the isolated visual procedure.
Task 001 has no visual criterion.

## 74. ADR 0127 DJ Grants Panel - 2026-12-15

[Task 002](tasks/adr-0127-task-002-the-dj-grants-panel.md) is implemented.
Operator checks V1 to V5 remain open.
The task ends with the terminal commands and cleanup for an isolated fixture.

- V1: Only the station line shows "DJ grants…". A Mixxx host has no grant button.
- V2: Each grant shows its label, issue time, end time and Revoke action.
- V3: Revoke asks for confirmation with the required message.
- V4: The issue form has a required label and five end time choices. It selects 4 hours first.
- V5: The panel shows the publisher path after an issue. "Copy path" copies the same path.

The main session walked V1 to V5 on Xvfb on 2026-12-15 with the fixture of the task. V1 to V5 were Green, also the Mixxx host without the button. These results close no operator gate.
The fixture issued and revoked metadata only. It created no token file.
The test station integration check in section 73 remains open.

## 75. ADR 0128 Song Part And Save - 2026-12-15

[Task 002](tasks/adr-0128-task-002-song-part-and-save.md) is implemented.
Operator checks V1 to V3 remain open.

- V1: The field "Song part" with "%" shows below the recipients, with its two lines. It does not show with **Feed payments**.
- V2: The text `101` shows the error line, and the save is not available.
- V3: A save with a payable song in a Mixxx show pays the show recipients their part. This check needs publisher `489a8c2` and a real wallet.

The main session did not walk V1 and V2 on Xvfb, because the sheet needs a paired Studio. These checks need the operator.


## 76. ADR 0130 Node Address - 2026-12-21

[Task 001](tasks/adr-0130-task-001-node-address-and-service-bases.md) is implemented.
Operator checks V1 and V2 remain open.

- V1: Settings, Library, shows "Node address" with "Reset", and the rows "Index override", "Image cache override" and "Relay override" below it.
- V2: Type `https://example.invalid` in "Node address" and click Save. The field shows the cause below it, and the field gets the old value again.

The main session walked V1 and V2 on Xvfb on 2026-12-21. V1 and V2 were Green. These results close no operator gate. The main session walked V1 again on 2026-12-24, after the change of the override rows. V1 was Green.

## 77. ADR 0130 Task 002 Relay Override - 2026-12-21

Operator visual check V1 remains open. In Settings, Library, make sure "Relay override" is the last override row.
Examine the text below the field. The task gives the commands and cleanup.
[Task 002](tasks/adr-0130-task-002-the-relay-base.md#operator-visual-check)

## 78. ADR 0126 Task 003 Search Tab Backstage - 2026-12-21

Operator visual checks V1 and V2 remain open.
Examine the Phafe Studio and Ph@fe badges in Backstage.
[Task 003](tasks/adr-0126-task-003-the-search-tab-backstage.md#operator-visual-check)

## 79. Notices For An Incomplete Download - 2026-12-22

Operator visual checks V1 and V2 remain open. They need a feed that has an item with no GUID.

- V1: Download the release. The status bar and the Inbox show the release title, then "The feed has 1 item with no GUID. The app did not add it."
- V2: Put a track of that feed in a playlist, then check the feeds of the playlist. The row of the feed shows the same sentence.

The main session walked V2 on Xvfb on 2026-12-22 with a local feed. V2 was Green. This result closes no operator gate. The main session did not walk V1, because a download starts from an Index feed.

## 80. Audit Corrections - 2026-12-22

Operator visual checks V1 to V4 remain open.

- V1: A failed step of "End show" shows its cause on its own card. Two failed parts show two "Failed" cards.
- V2: A search result with no feed GUID shows no Library icon and no check box.
- V3: A curator feed whose agreed role is not artist, for example a label, shows that role in Public playlists.
- V4: After the scan of "Update n files", "Skipped tag changes (2)" goes away. The two Strange Love files keep `TLEN` `209484` and `194185` ([ADR 0114 task 001](tasks/adr-0114-task-001-hitit-sends-no-tlen-edit.md)).

## 81. Shared Rows And The Removal Of A Route Frame - 2026-12-22

Operator visual checks V1 and V2 remain open.
The agent walked V1 and V2 on Xvfb on 2026-12-22 with a scratch Library, and the results were correct. The audio files and the stored routes were test data.
To see the payment split, open a track page. Select Inspect Sources in the menu, then Compare ID3. Open the Payments row.

- V1: A Library file has a payment route, and its feed now gives no route ([ADR 0076](adr/0076-playlist-rss-check-for-stale-musicindex-records.md) Decision 9). "Update n files" shows "Payment route (TXXX:Podcast Value Routes): remove (file: …)". After the confirm, the file has no route frame and the next scan does not list the file.
- V2: The payment split of a track page shows the fees after the other recipients, and the bar, the names line and the rows agree.

## 82. ADR 0126 Task 005 Release And Host Field Values - 2026-12-22

Operator visual checks V1 and V2 remain open.
The agent walked V1 in Light and Dark and V2 on Xvfb on 2026-12-22. The results were correct for `release:ku` and `host:w`.
For V1, make sure the Library titles come first in Light and Dark.
Make sure each Music Index title shows its source.
For V2, examine the host rows for counts.
[Task 005](tasks/adr-0126-task-005-release-and-host-values-in-the-field-list.md#operator-visual-check)

## 83. ADR 0126 Task 004 Artist Pages Of A Release - 2026-12-22

Operator visual checks V1 and V2 remain open.
The agent walked V1 and V2 on Xvfb on 2026-12-22, and the results were correct. The agent changed the role of the second feed to `artist` in the scratch database. No release on the node had two agreed artist pages in the scan of that day.
For V1, check the plain credit and the two Artist rows on the release page.
For V2, check the release count of each artist in the Artists list.
[Task 004](tasks/adr-0126-task-004-a-release-belongs-to-each-of-its-artists.md#operator-visual-check)

## 84. ADR 0131 Task 001 Undo Of A Removal - 2026-12-23

Operator visual checks V1 and V2 remain open.
The agent walked V1 and V2 on Xvfb on 2026-12-23 with a scratch Library, and the results were correct.
For V1, examine the message and "Undo" in the status bar at a normal width and at a narrow width.
For V2, make sure the tracks come back at their earlier positions, with the button and with Ctrl+Z.
[Task 001](tasks/adr-0131-task-001-undo-of-a-removal.md#operator-visual-check)

## 85. ADR 0132 Task 001 The Search Field List - 2026-12-23

Operator visual check V1 remains open.
The agent walked it on Xvfb on 2026-12-23 with a scratch Library, and the results were correct.
For V1, examine the one-line rows in Light and in Dark, at a normal width and at a narrow width.
The list opens on typed text only. A click in the field opens no list.
[Task 001](tasks/adr-0132-task-001-the-field-list-opens-on-typed-text.md#operator-visual-check)

## 86. ADR 0124 Task 004 Value Routes With The Keyboard - 2026-12-23

Operator visual checks V1 to V3 remain open.
V1 examines the focus ring of the payment cell and of the recipient rows, in Light and in Dark.
V2 needs a screen reader, for example Orca. The agent cannot do V2.
V3 examines Tab and Escape after a mouse click on "Compare ID3". The agent walk of V3 was correct.
[Task 004](tasks/adr-0124-task-004-value-routes-keyboard-and-names.md#operator-visual-check)

## 87. Musicindex ADR 0162 Credit Role Names - 2026-12-26

Operator visual check V1 remains open.
The agent examined "Credits" on the track page "MoeFactz" on Xvfb on 2026-12-26, in English and in a temporary French build. The names were correct.
The agent did not examine "Contributors", because the scratch app could not download a track in the sandbox.
A credit role of the shared list shows the name of the list, in English also (R-LANG-10 item 4). Thus `vocalist` shows as "Vocalist".
For V1, open a track page and examine "Credits". Then open the release page from the Library and examine "Contributors".
Make sure a role of the list has capital first letters, and a role that is not in the list keeps the text of the feed.
A long role name uses more than one line in "Credits" and does not cover the name of the person. The agent examined "Producteur principal / Productrice principale" there in a temporary French build on 2026-12-26.
The capitals of item 4 are an open operator choice of musicindex ADR 0162.
