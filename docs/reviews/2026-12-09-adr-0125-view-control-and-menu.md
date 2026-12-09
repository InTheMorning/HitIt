# ADR 0125 Task 001 Inspection

Date: 2026-12-09.
Result: Implemented. Operator visual checks V1 to V4 remain open.

## Implementation

The list page, list bar, and release section use the shared segmented control.
The view model gives the labels Rows and Tiles and the selected view.
The pinned copy excludes each segment from Tab navigation.

The View menu copies the list controls and calls the existing view and sort handlers.
The menu updates on macOS only when its view model changes.
GPUI 0.3.1 supports check marks and disabled menu items.
Settings… keeps the shortcut `cmd-,`. Linux has no more shortcuts.

Extended components:

- `SegmentedControl`: excludes its segments from Tab navigation when requested.
- `ListViewOptionVm`: gives the segment label.
- List page, list bar, and release section renderers: compose the shared control.
- App menu: converts the View menu model and dispatches its actions.

New component: `src/view_models/view_menu.rs`.
The component search found no existing menu bar model in HitIt or `../musicindex-lib`.
The two view icons have no callers and are removed.
The icon geometry test uses the Settings icon.

## Mechanical Checks

The check logs are in `target/adr0125-*.log`.
| Command | Result | Log time (UTC) |
| --- | --- | --- |
| `cargo build` | Green | 2026-12-09 12:32:26 |
| `cargo test -- --test-threads=4` | Green: 3,608 unit tests, 420 architecture tests, and one version test | 2026-12-09 12:49:18 |
| `cargo clippy --all-targets -- -D warnings` | Green | 2026-12-09 12:46:06 |
| `cargo check` | Green | 2026-12-09 12:42:35 |
| `cargo fmt -- --check` | Green | 2026-12-09 12:44:21 |
| `cargo test --test architecture_tests` | Green: 420 tests | 2026-12-09 12:44:00 |
| `cargo build --bin hitit` | Green: desktop executable | 2026-12-09 12:50:45 |

Ten documentation tests retain their existing ignored status.
The component reuse check and the ADR link check are Green.
No code uses `view_icons`, `view_icons_scoped`, `RowsView`, or `TilesView`.

Initial compile corrections:

```text
error[E0432]: unresolved import `crate::view_models::workspace::WorkspaceScreenMount`
error[E0599]: no method named `selected` found for struct `Button`
```

The initial Clippy check also reported four `semicolon_if_nothing_returned` errors.
They were in the sort handlers and the menu test. Each statement ends with a semicolon.

The imports are corrected. The subsequent `cargo build` is Green.
The architecture guard initially expected the replaced Preferences label:

```text
src/app/menu.rs: missing standard app-menu contract `MenuItem::action("Preferences...", OpenPreferences)`
```

The guard names ADR 0125 and requires Settings….
The first full test command ended with exit code 143 before all tests completed.
The test command was restarted with four test threads.

The initial task prose has STE findings. It remains unchanged.
The shared STE checker reports Green for the new prose.
This task did not edit an ADR file. No commit was made.

## Agent Visual Inspection

The agent used Xvfb display `:77` with Openbox at 1440 by 900 pixels.
The scratch configuration, database, music, and cache are in this repository.
The MusicIndex endpoint was `http://127.0.0.1:9`.
The app displayed the Library rows when the endpoint refused connections.
The scratch database holds 41 releases with one track each and their artist relationship.
The operator Library was not used.

Screenshots are in `target/adr0125-visual/`:

| Screenshot | File time (UTC) | Observation |
| --- | --- | --- |
| `releases-dark-tiles.png` | 2026-12-09 12:35:05 | Sort precedes Rows and Tiles. Tiles is selected. |
| `releases-dark-scrolled.png` | 2026-12-09 12:34:57 | Rows stays selected after scrolling. |
| `releases-light-rows.png` | 2026-12-09 12:39:27 | Rows is selected. Labels and controls fit. |
| `releases-light-tiles.png` | 2026-12-09 12:36:57 | Tiles is selected. The list changes to tiles. |
| `section-dark.png` | 2026-12-09 12:35:28 | The artist name page has the section view control after sort. |
| `feed-light.png` | 2026-12-09 12:38:16 | The artist feed page has the section view control after sort. |
| `pinned-dark.png` | 2026-12-09 12:36:18 | The pinned list bar shows Rows and Tiles after sort. |
| `pinned-light.png` | 2026-12-09 12:42:08 | The light pinned list bar shows Rows selected. |
| `pinned-light-tiles.png` | 2026-12-09 12:43:13 | A pinned Tiles click updates the list and selection. |

The agent inspected each listed screenshot. No control clipping was found.
The menu inspection used Apple HIG, [The menu bar](https://developer.apple.com/design/human-interface-guidelines/the-menu-bar).
The macOS menu cannot be inspected on this Linux host.
The agent inspection does not close the operator gates.

## Main Session Visual Inspection

The main session ran the app on Xvfb with the live MusicIndex endpoint and a scratch configuration.
It did not use the operator Library. Screenshots are in `target/shots/adr-0125/`:

| Screenshot | Observation |
| --- | --- |
| `dark-2-open.png` | Releases, dark: "Newest", then "Rows", "Tiles" and "Select". Rows is selected. |
| `dark-3-tiles.png` | Releases, dark: a click on Tiles selects Tiles and shows the tiles. |
| `dark-6-feed.png` | Jimmy V, dark: the release section has "A to Z", then "Rows" and "Tiles". |
| `dark-7-feed-scroll.png` | Jimmy V, dark: the pinned section heading has the same controls. |
| `light-2-releases.png` | Releases, light: the same row. Rows is selected. |
| `light-3-tiles.png` | Releases, light: Tiles is selected. |
| `light-6-feed.png` | Jimmy V, light: the release section has the view control after the sort button. |

The two segments have different widths and no tray. This is the known difference of ADR 0125 Decision 2.

## Operator Visual Check

1. Follow V1 to V4 in the [task](../tasks/adr-0125-task-001-view-control-and-view-menu.md#operator-visual-check).
2. Record the results in [section 65](../pending-human-checks.md#65-adr-0125-task-001-view-control-and-view-menu---2026-12-09).
3. Keep each gate open until a person completes its check.
