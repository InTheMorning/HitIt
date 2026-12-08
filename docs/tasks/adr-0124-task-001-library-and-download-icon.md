# ADR 0124 Task 001: One Icon Gives The Library And Download State

Status: Part 1 and part 2 implemented. The checks V1 to V3 are open.

## Goal

A track row, a release row and a release page show one icon for the Library and download state, in one column. The
icon has the shape, the color, the tap and the word of musicindex ADR 0126 R-LIBRARY-2. The view model gives the
state, the ring fraction and the count. The view only draws them.

## Authority

- [ADR 0124](../adr/0124-the-design-language-follows-the-shared-rules.md) Decision 6 restates musicindex ADR 0126
  R-LIBRARY-1 to R-LIBRARY-4 for HitIt. Read Decision 6 before the first edit.
- [ADR 0100](../adr/0100-a-removal-moves-the-audio-file-to-the-audio-cache.md): the Library holds the downloaded
  files.
- [ADR 0025](../adr/0025-theme-icon-style-boundary.md): the icons come from `gpui-kit-assets`.
- The `rust-dev` skill applies to each Rust change. Comments and user text use Simplified Technical English
  (`/home/citizen/.agents/skills/asd-ste100/SKILL.md`). The user side obeys
  `/home/citizen/.agents/skills/drunk-user-design/SKILL.md`.

## The States

| State | Icon | Color role | Tap | Word |
|---|---|---|---|---|
| Not in the Library | `circle-plus` | `SecondaryLabel` | Add to Library: starts the download | Not in the Library |
| In the Library | `circle-check` | `Accent` | Opens the "⋯" menu | In the Library |
| Queued | `circle-dashed` | `Accent` | Stops the download | Queued |
| Downloading | Ring drawn by the app, square in the center | `Accent` | Stops the download | Downloading |
| Partly downloaded | The ring at rest, no square, count beside it ("2 of 3") | `Accent` | Opens the "⋯" menu | Partly downloaded |
| Downloaded | `circle-arrow-down`, filled | `Accent` | Opens the "⋯" menu | Downloaded |
| Download failed | `circle-alert` | `WarningLabel` (R-STATUS-1) | Starts the download again | Download failed |

- The word is the tooltip. The accessibility label is the word, then the count when there is one, then the title
  of the item when the row gives one (for example "Downloading, Night Drive").
- HitIt has no Library item without a file. Thus the state function never gives "In the Library" from the real
  facts. Keep the state in the type and in the tests, because R-LIBRARY-2 names it.
- An item in the Library that is downloaded gives "Downloaded" (R-LIBRARY-1).
- A removal that runs gives no icon. The cell keeps its width (as now).
- The ring of "Downloading" does not turn. The ring, the square and each icon use stroke 2 on the 24 px grid
  (R-LIBRARY-4), scaled to the icon size of the row.
- "Downloaded" is filled: a disc in the accent color with the arrow of `circle-arrow-down` in the page color.
  Lucide has no filled form.

## Operator Choices

Relayed by the orchestrator on 2026-12-08 from musicindex ADR 0126. ADR 0124 Decision 6 records them.

- Q1: a tap on "Queued" or "Downloading" stops the download of that item. For a running job, the worker stops the
  write and deletes the partial file (also a temporary file, if the writer uses one). No partial file stays. The
  complete tracks of a release stay in the Library. The other jobs of the queue continue. "Stop queued" of the
  status bar stays as it is.
- Q2: the ring fraction of a release is its complete tracks divided by its tracks. The ring fraction of a track is
  the received bytes divided by the `Content-Length` of the response. With no length, the fraction is 0 until the
  file is complete. The worker sends the byte progress to the queue. Limit the updates (for example one update for
  each 1 % or each 250 ms) so the view does not render too often.
- The retry is a new command. It queues the job of the item again. A success clears the failed fact (ADR 0089
  Decision 5).
- A track row can show "Download failed" only when the queue records a failed track. If the queue records only
  failed release keys, add a failed track set to `DownloadActivity` in the same form as `failed_keys`.

## Choices Of The Main Session

Made on 2026-12-08 after the inspection of part 1. They resolve small points in ADR 0124 Decision 6.

- A tap on Stop stops the job that gives the state of the icon. A track row that shows the phase of a release job
  of its key stops that release job. The complete tracks stay.
- A track in the Library does not show "Download failed". R-LIBRARY-1 gives "Downloaded" first. A release success
  does not remove the track failures of its key.

## Parts

- Part 1 is implemented: the seven states, the icons, the words, the taps, the retry and the failed track fact.
  The release ring uses the complete track count.
- Part 2 is implemented with `musicindex-fetch` at `fd5b0d3add1e82f73c25ce23a614f28475c3721f`.
  Each running job has a stop signal and a byte progress sink.
  A tap removes the downloading state immediately. The worker stops between reads and removes its staging folder.

  A stopped job records no failure and no downloaded track. Complete tracks stay in the Library.
  Each track claims its end once, just before its publish or its failure record. A stop during the end of the
  last track is refused, and the icon keeps its phase. A stop during the end of another track of a release
  keeps that track and stops the job before its next track.
  The track ring uses received bytes divided by response length. With no length, the fraction stays zero.

  Progress updates require a change of 1 % or 250 ms. The worker also sends the last byte progress.
  The M8 guards cover the stop, cleanup, failure facts, byte fraction and update limit.

## Base Components

| Component | Status | Location | Reason |
|---|---|---|---|
| Icon names | extend | `src/ui/icons.rs` | Add the names of the five circle icons. Keep `InProgress` for the busy button (`src/ui/primitives/button.rs:362`). |
| Release state view model | extend | `src/view_models/release_download_state.rs` | It holds `ReleaseDownloadState` and `ReleaseDownloadStateVm`. Extend it to the seven states with the fraction and the tap. Do not make a second state type. |
| Release state composite | extend | `src/ui/composites/release_download_state.rs` | The one composite that draws the state. Track rows also use it after this task. |
| Track slot view model | extend | `src/view_models/release_page.rs` | `DownloadSlotVm` gives the track state. It maps to the shared state. |
| Track row | extend | `src/ui/composites/track_row.rs` | `download_cell` draws the state with the shared composite. |
| Download activity | extend | `src/view_models/download_progress.rs` | `DownloadActivity` gives the phase and the failed keys. |
| Download queue | extend | `src/library/download_queue.rs` | `stop_queued` stops the waiting jobs. The stop of one job and the retry go here. |
| Ring drawing | new | `src/ui/composites/release_download_state.rs` | Searched. GPUI 0.3.1 (`gpui-pre`) has `PathBuilder::stroke` and `PathBuilder::arc_to` for the ring. Searched `src/ui` for `canvas` and `PathBuilder` (`src/ui/focus_ring.rs` draws no ring), `src/ui/primitives/progress_bar.rs` (a bar, not a ring), and the musicindex-lib crates of `Cargo.toml` (search, value, tags, fetch, convert and build-info have no UI code). No ring exists. |

## Mechanical Criteria

Each criterion is proved by a test with the prefix `adr_0124_`:

1. M1. The state function gives the icon, the color role, the tap and the word for each of the seven states.
2. M2. An item in the Library that is downloaded gives "Downloaded".
3. M3. A track slot and a release row give the same icon, color, tap and word for the same state.
4. M4. "Downloading" gives a ring fraction between 0 and 1. "Partly downloaded" gives the count text and no square.
5. M5. No state turns. `release_download_state.rs` and `track_row.rs` use no `CloudDownload`, `CloudCheck`,
   `Queued` or `InProgress` icon.
6. M6. The tap of each state calls its handler: add, stop, start again or open the menu. A test of the `LibraryApp`
   handler shows that a stop removes the job of the item from the queue, and a start again queues it.
7. M8. A test of the download worker or the queue shows that a stop of a running job deletes its partial file and
   records no track as downloaded. A test shows that the byte fraction is received / length, and 0 with no length.
8. M7. The gate passes: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`,
   `cargo test --test architecture_tests`, `cargo build --bin hitit`.

Update each test that asserts an old icon or an old word. Delete a test only when its rule is gone.

## Visual Criteria

For the operator. The main session walks them on Xvfb first.

1. V1. A list with an item in each state shows the icons of the table, in one column, at 390 px and at 1440 px, in
   Dark and Light.
2. V2. A tap on a downloading icon stops the download. A tap on a failed icon starts it again.
3. V3. The ring changes with the progress and does not turn.

## Rules

- Do not commit. Leave the change in the working tree and report it. The main session reviews and commits.
- Do not make an architecture decision. Stop and report a conflict with ADR 0124.
- The screen starts no request. Each download goes through the download queue.

## Agent check

Recorded: 2026-12-08 21:10:58 UTC.

The agent inspected the track ring and its stop on Xvfb with a local HTTP fixture.
The window used Dark at 1120 px on a 1440 × 900 display.
Two captures showed a larger arc with the same start. A tap restored the add icon.
The report counted one stopped job and zero downloaded tracks. The Inbox count did not increase.

The scratch database kept the two track flags at zero. The staging folder was empty.
The operator checks V1 to V3 remain open.

## Operator visual check

The checks V1 to V3 remain open. Use a desktop session with access to MusicIndex and the enclosure hosts.
A slow enclosure host makes the changing ring and the stop easier to examine.

1. Use `cargo build --bin hitit`.
2. Use `export HITIT_VISUAL_ROOT=$(mktemp -d /tmp/hitit-library-visual.XXXXXX)`.
3. Use `mkdir -p "$HITIT_VISUAL_ROOT"/{config,data,cache,music}`.
4. Use `XDG_CONFIG_HOME="$HITIT_VISUAL_ROOT/config" XDG_DATA_HOME="$HITIT_VISUAL_ROOT/data" XDG_CACHE_HOME="$HITIT_VISUAL_ROOT/cache" target/debug/hitit`.
5. Select the scratch music folder during setup. Search for a release with three or more tracks.
6. Start one track download. Examine the ring as its byte fraction changes. The ring must not turn (V3).
7. Select its square before the download ends. The view must immediately remove the downloading state (V2).
8. Wait for the worker to stop. No partial file or failure report must stay.
9. Download a release. Stop after one track finishes. Its complete tracks must stay in the Library.
10. Examine the icons at 390 px and 1440 px in Dark and Light (V1).
11. Temporarily disconnect the network. Start a download and wait for its failure icon.
12. Connect the network again. Select the failure icon. The download must start again (V2).
13. Close HitIt. Connect the network again if necessary.
14. Use `rm -rf -- "$HITIT_VISUAL_ROOT"` to remove this scratch Library.
