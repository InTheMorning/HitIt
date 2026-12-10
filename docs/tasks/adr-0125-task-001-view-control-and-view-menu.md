# ADR 0125 Task 001: The View Control And The View Menu

Status: Implemented. Operator visual checks V1 to V4 remain open.

## Goal

Each list with two views shows view as a segmented control with "Rows" then "Tiles", after the sort button. The two
view icon buttons go. On macOS the menu bar gets a View menu with "as Rows", "as Tiles" and "Sort By", and the app
menu item "Preferences..." becomes "Settings…".

## Authority

- [ADR 0125](../adr/0125-view-is-a-segmented-control-and-the-view-menu.md) Decisions 1 to 3. Read it before the first
  edit.
- musicindex ADR 0127 R-LIST-18 (restated in ADR 0125). The text is in
  `/home/citizen/build/musicindex/docs/adr/0127-view-is-a-segmented-control-of-rows-and-tiles.md`. Read only. Do not
  change a file outside this repository.
- The `rust-dev` skill applies to each Rust change. Comments and user text use Simplified Technical English
  (`/home/citizen/.agents/skills/asd-ste100/SKILL.md`).
- The delegate does not commit. It leaves the change in the working tree and reports. The main session reviews the
  diff and commits.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Segmented control | extend | src/ui/composites/segmented_control.rs | Add only what the pinned list bar needs: segments out of the tab sequence. Do not change the look. |
| List view control view model | extend | src/view_models/list_page.rs | `ListViewControlVm` and `ListViewOptionVm` get the segment label. |
| List title row and list bar renderers | extend | src/ui/composites/list_page_head.rs | `view_icons` and `view_icons_scoped` become the view control. |
| App menu | extend | src/app/menu.rs | Add the View menu and its actions. Rename the Settings item. |
| View menu view model | new | src/view_models/view_menu.rs | Searched src/view_models, src/app/menu.rs, src/app/keyboard.rs and ~/build/musicindex-lib: no model of a menu bar menu exists. |

## Work

### Part A: The view control (R-LIST-18)

1. In `src/view_models/list_page.rs`, give each `ListViewOptionVm` a visible label: "Rows" for `ListView::Rows` and
   "Tiles" for `ListView::Tiles`. Keep the accessibility label ("Show releases as tiles"). Keep the sequence of
   `ListPageKey::views` (Rows first). Update the doc comments: they say "view icons" now.
2. In `src/ui/composites/list_page_head.rs`, replace `view_icons` and `view_icons_scoped` with `view_control` and
   `view_control_scoped`. Each one renders a `SegmentedControl` with `filter_style()`, as `scope_control` does in the
   same file. Each segment uses the element id of `control_id(option.id, pinned, scope)`. The selected segment is the
   current view. A click calls the `ListViewHandler`.
3. A `pinned` copy has no tab stop (ADR 0090 Decision 5). Extend `SegmentedControl` with a builder method that puts
   each segment out of the tab sequence (the `Button` primitive has `out_of_tab_sequence()`). Do not change the look
   of the control.
4. Change the three callers: `list_page_head` in the same file, `src/ui/composites/selection_action_bar.rs` (near
   line 459) and `src/ui/composites/release_section_controls.rs` (near line 79). The view control stays after the sort
   button. Rename `ListViewHandler` comments from "view icon" to "view control".
5. If `IconName::RowsView` and `IconName::TilesView` have no user after the change, delete them from
   `src/ui/icons.rs` and any icon asset map that only they use.
6. Update the tests that name the view icons, for example
   `adr_0089_list_page_view_icons_mark_the_current_view_per_page` in `src/view_models/list_page.rs`, and the fit check
   pages in `src/app/fit_check/`. Rename a test whose name says "view_icons".

### Part B: The View menu (ADR 0125 Decision 3)

1. Add `src/view_models/view_menu.rs` with a pure function. Its input is the list controls of the list page that the
   Music frame shows, or `None` for an item page or a page with no list. Its output is a `ViewMenuVm`:
   - "as Rows" and "as Tiles", each with `checked` (current view) and `disabled` (no view control).
   - "Sort By", with one entry for each option of the sort button of that page, in the same sequence, with the same
     label and the check mark of the current entry. It is `disabled` when the page has no sort button.
   - On an item page, all three items are disabled.
2. In `src/app/menu.rs`:
   - Add the actions `ViewAsRows`, `ViewAsTiles` and one sort action that carries the index of the entry in the
     current sort options. Read the action macros of `gpui-pre` 0.3.1 in `~/.cargo/registry` for an action with data.
   - Change the label "Preferences..." to "Settings…" in `APP_MENU_BINDING_SPECS` and in `app_menus`. The key stays
     `cmd-,`.
   - `app_menus` takes the `ViewMenuVm` and gives two menus: the app menu, then "View". Use `MenuItem::submenu` for
     "Sort By". Show a check mark and a disabled state where the GPUI menu item supports them. If GPUI 0.3.1 has no
     check mark on a menu item, report it and do not add a workaround.
   - On macOS only, call `cx.set_menus` again when the `ViewMenuVm` changes (the page, the view or the sort). Keep the
     last `ViewMenuVm` on `TopApp` and compare, so the app does not set the menus at each render.
3. The handlers of the three actions call the same code as the clicks: `set_list_view` in
   `src/library/music_scopes.rs` for the view, and the sort handler of the same page for a sort entry (find it near
   the `on_sort` closures of `src/library/app_impl.rs`, for example line 6520). Register the handlers on all
   platforms, so the tests can reach them. Only the menu bar is macOS only.

## Acceptance criteria

Mechanical (tests):

1. The list page view model of Releases gives a view control with two options, labels "Rows" then "Tiles", and the
   selected option is the current view.
2. The list page view model of a page with one view (for example `ListPageKey::Results`) gives no view control.
3. `ViewMenuVm` for Releases in Tiles with the sort "Newest" gives "as Tiles" checked, "as Rows" not checked, and
   "Sort By" entries equal to the labels and the selected flag of the sort button options of the same page.
4. `ViewMenuVm` for `None` (an item page) gives three disabled items.
5. `ViewMenuVm` for My playlists gives "Sort By" disabled (it has no sort button) and the view items enabled.
6. The app menu spec has the label "Settings…" with the key `cmd-,`.
7. The existing tests of `src/app/menu.rs` pass with the new menus. The count of key bindings does not change.
8. No code calls `view_icons` or `view_icons_scoped`.

Visual (the main session does these on Xvfb, not the delegate):

1. Releases in dark and in light: the sort button, then the view control "Rows | Tiles" at the right end of the
   title row.
2. A release section of a feed page with the view control.
3. The pinned list bar with the view control.

## Checks

Run each command. Report the output of each failure.

```bash
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt -- --check
cargo test --test architecture_tests
cargo build --bin hitit
```

Run `cargo build --bin hitit` as the last command.

## Exclusions

- No change to the look of `SegmentedControl` (ADR 0125 Decision 2).
- No column heading sort: HitIt rows have no column headings (ADR 0125 Decision 1).
- No change to Linux key bindings.
- No commit.

## Implementation Record

The shared segmented control gives each list its Rows and Tiles segments.
The pinned copy excludes each segment from Tab navigation.

The View menu uses the shown list controls and the existing handlers.
The menu updates on macOS when its view model changes.
GPUI 0.3.1 supports check marks and disabled menu items.
No code uses RowsView or TilesView. These icons are removed.

The [inspection](../reviews/2026-12-09-adr-0125-view-control-and-menu.md) records the checks and screenshots.
The operator checks remain open in [section 65](../pending-human-checks.md#65-adr-0125-task-001-view-control-and-view-menu---2026-12-09).

## Operator Findings

### V1, 2026-12-09: The Back Mark Looked Like The Focus Ring

Report: On Releases, the operator clicked the row "Startup fixture" and came back with Back.
The row showed a blue frame. A Tab to the list then showed no change.

Cause: The frame was the mark of the row that Back left open, not the focus ring.
A click does not set the keyboard focus condition (`src/ui/focus_ring.rs`).

The mark used a 2 px border in the accent color and a 3 px leading bar.
The focus ring is a 2 px border in the focus color.
In the dark theme, the two colors are the same value, `#2d7bff`.
Thus the list stop added only the "···" menu cell.
ADR 0125 did not cause this defect.

Owner: musicindex ADR 0080 §R-NAV-2 item 2 (musicindex `ee0f69b`). The focus ring is musicindex ADR 0073 R-FOCUS-2.

Operator choice 2026-12-09: The mark of a row or a tile is only the 3 px leading bar (`Size::RowMarkBar`) in the
accent color. It has no border color and no fill. A marked row with keyboard focus shows the bar and the full ring.

Correction:

- `row_outline` in `src/ui/composites/list_row.rs` has no mark condition. `row_border_is_focus` gives the only border
  color, the focus ring.
- `row_mark_bar` in the same file draws the bar. `ListRow` and `SelectableTile` use it.
- A row with the R-SELECT-1 selected look keeps that look and also shows the bar. No HitIt list shows a page adjacent to
  the list, so no HitIt row is the selected item of an open page.

Mechanical checks:

- `r_nav_2_marked_row_shows_only_the_bar_until_the_keyboard_focus` proves that a marked row without focus has no
  focus border, and that the bar shows with and without focus.
- `r_nav_2_marked_tile_shows_the_leading_bar` proves that only a marked tile has the bar.

Agent visual check on Xvfb, 2026-12-09: the shots before the correction are in `target/focus-click/shots/`. The shots
after the correction are in `target/focus-click/shots-after/`, in dark and light, for rows and tiles. In each pair, the
mark is only the bar, and the Tab stop on the list adds the full ring.

Open visual point: the bar of a tile is square. At the focus stop, it extends outside the rounded top-left corner of the
tile ring by approximately 2 px. The operator check of the mark stays in V1.

## Operator Visual Check

Use the retained scratch fixture. It holds 41 releases with one track each and an artist feed with a release section.
The fixture uses no operator Library files. Its MusicIndex endpoint refuses connections.
A macOS desktop and a macOS executable are necessary for V4.

1. From this repository, set the fixture path:

   ```bash
   TASK_FIXTURE="$PWD/target/adr0125-visual/tmp/hitit-startup-4ng11p7_"
   ```

2. Open the scratch app on your desktop:

   ```bash
   env -u WAYLAND_DISPLAY python3 -B docs/runbooks/startup-recovery-fixture.py run "$TASK_FIXTURE"
   ```

3. V1: Open Releases. Select In Library. Select Rows, then Tiles.

   Examine the sort button and the view control in dark and light.
   Use Settings to change the theme.

   Incorrect: missing labels, clipped labels, incorrect selection, or a control before the sort button.

4. V2: Open Artists. Open the artist feed.
   Examine the release section in dark and light.

   Select Tiles, then Rows. The section must update without navigation.

   Incorrect: shared selection with a different section, clipped controls, or missing labels.

5. V3: Open Releases. Select In Library and A to Z.
   Open the singles group. Scroll until the list bar stays at the top.
   Examine Rows and Tiles in dark and light.

   Use Tab through the page. The pinned segments must add no Tab stops.

   Incorrect: missing segments, incorrect selection, or duplicate Tab stops.

6. V4: On macOS, open a list with two views.
   Examine View, as Rows, as Tiles, and Sort By.

   Select each view and a different sort. The list and its controls must agree.
   Open My playlists. Sort By must be disabled.

   Open an item page. All three choices must be disabled.

   Examine Settings… in the app menu. Press Command+comma to open Settings.

   Incorrect: stale check marks, incorrect sort labels, enabled item-page choices, or a shortcut that does not open Settings.

7. Close the scratch app. Keep the fixture until all checks pass.
   After all checks pass, remove the fixture with this command:

   ```bash
   python3 -B docs/runbooks/startup-recovery-fixture.py cleanup "$TASK_FIXTURE"
   ```

V4 can use an isolated macOS Library with two views and sortable rows.
Make no Library edits during that check. Close the app after the check.
