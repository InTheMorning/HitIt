# ADR 0124 Task 001: One Icon Gives The Library And Download State

Status: Part 1 implemented, part 2 Ready - 2026-12-08. The checks V1 to V3 are open.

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

The crate `musicindex-fetch` (musicindex-lib `7d44025`, `fetch/src/download.rs:79` and `:122`) gives no byte progress
and no stop during a download. HitIt calls it at `src/track_compare.rs:316` and must not copy it. The orchestrator has
the request for a crate change since 2026-12-08.

- Part 1, now: the seven states, the icons, the words, the taps, the stop of a queued job of the item, the retry
  command, the failed track fact and the release ring by track count. A tap on "Downloading" removes each waiting
  job of the item from the queue. The file that downloads now finishes. A track ring has the fraction 0 with the
  square until the file is complete. Do not do M8 in part 1.
- Part 2, with musicindex-lib `fd5b0d3`: move the pin of `musicindex-fetch` to `fd5b0d3add1e82f73c25ce23a614f28475c3721f` after the operator pushes musicindex-lib. At
  `src/track_compare.rs:316`, call `download_enclosure_observed(&enclosure_client(USER_AGENT)?, url, path, &mut
  observe)`. `observe` gets `Progress { received, length }` and gives `ControlFlow::Break(())` to stop. A stop gives
  `DownloadError::Stopped`: the crate removes the temporary file. The view removes the "Downloading" state at the
  tap, and the worker ends the job in the background. `Stopped` is not a failure: it records no failed fact and
  no failure event.
- Part 2, after the crate change: the stop of a running write with the removal of the partial file, the byte
  fraction of a track ring and M8.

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
