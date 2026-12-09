# ADR 0125: View Is A Segmented Control, And The Menu Bar Has A View Menu

## Status

Accepted - 2026-12-09. The orchestrator session relayed the build request of musicindex ADR 0127 (musicindex commit
`b86fbf6`) and design B item D-4 on 2026-12-09. The operator selected design B on 2026-12-09.

- Bar: crosses repositories. musicindex ADR 0127 binds musicindex.org, Studio and HitIt. An agent can also make the
  opposite choice by mistake: it can keep the two view icons, or add sort to the view control.
- Changes: [ADR 0124](0124-the-design-language-follows-the-shared-rules.md) Decision 11, the row of musicindex ADR
  0069 (now ADR 0080). R-LIST-18 replaces R-LIST-1 items 3 and 4 for HitIt.
- Uses: musicindex ADR 0127 R-LIST-18 and R-LIST-19, musicindex ADR 0051 R-SEG-1 and R-SELECT-1, musicindex ADR 0053
  R-LIST-10 and R-LIST-11, and musicindex ADR 0054 R-LIST-13 and R-LIST-14.
- Source: `research_notes/ui-design/design-b/README.md` in `../musicindex-research`, item D-4, at commit `c86e325`.
- Orchestrator choice, 2026-12-09: design B item D-4, the View menu. The operator did not see a desktop board. The
  operator can change it (see "Open Points").

## Terms

- The **view control** is the control that selects Rows or Tiles for one list. It is a musicindex term (musicindex
  ADR 0127).
- The **menu bar** is the row of menus at the top of the macOS screen. It is an established term (Apple HIG). GPUI
  gives HitIt a menu bar only on macOS. Linux has no menu bar.

## Context

- HitIt showed view as two icon buttons, Rows and Tiles, after the sort button (`src/ui/composites/list_page_head.rs`).
  musicindex ADR 0127 R-LIST-18 replaces them with a segmented control with the words "Rows" and "Tiles".
- musicindex ADR 0127 R-LIST-19 sorts a list in Rows when the user clicks a column heading. The rows of HitIt have no
  column headings. A search of `src/ui/` on 2026-12-09 found group headings (artist, singles, window, playlist group),
  but no heading of a column.
- No current HitIt ADR owns the menu bar. The archived ADR 0067 gave the app menu and its keys in
  `src/app/menu.rs`. The app menu has "Preferences...", the Services menu, Hide, Show All and Quit.
- The HitIt segmented control has no tray, each segment has its own width, and each segment is one Tab stop. This
  differs from musicindex ADR 0051 R-SEG-1 items 1, 4 and 7. The scope control and the Settings tab row use the same
  control.

## Decision

### 1. HitIt Adopts R-LIST-18 And R-LIST-19

HitIt adopts musicindex ADR 0127 R-LIST-18 and R-LIST-19, at musicindex commit `b86fbf6`. musicindex owns their
text. In ADR 0124 Decision 11, R-LIST-18 replaces R-LIST-1 items 3 and 4.

- Each list with two views has the view control after the sort button, at the right end of the title row. This
  applies to these rows:
  - the title row of a list page
  - the list bar and its pinned copy
  - the controls of a release section of an item page
- The view control uses the shared composite `SegmentedControl`. The view model gives the segments "Rows" then
  "Tiles" (the sequence of `ListPageKey::views`).
- R-LIST-19 has no part of HitIt to change, because the rows have no column headings. A subsequent list with column
  headings obeys R-LIST-19 from its first commit.

### 2. The View Control Keeps The Current Segmented Control Of HitIt

The view control uses `SegmentedControl` as it is. It does not get its own copy with a tray, equal widths or arrow
keys. All segmented controls of HitIt then have one form. The difference from R-SEG-1 items 1, 4 and 7 stays a known
difference of all segmented controls. One subsequent packet changes `SegmentedControl` for all of them.

### 3. The Menu Bar Has A View Menu

On macOS, the menu bar has these menus:

1. The app menu. It has "Settings…" with ⌘, in place of "Preferences...". The other items do not change.
2. The View menu, after the app menu. It has "as Rows", "as Tiles", a separator and the submenu "Sort By".

- "as Rows" and "as Tiles" set the view of the list that the Music frame shows. The current view has a check mark.
- "Sort By" has the sort entries of that list, in the sequence and with the words of its sort button (musicindex ADR
  0054 R-LIST-13). The current entry has a check mark. A choice has the same result as the choice in the sort button.
- When the shown page has no view control, "as Rows" and "as Tiles" are disabled. When it has no sort button, "Sort
  By" is disabled. An item page can have more than one list, so the three items are disabled on an item page.
- A view model gives the items, the check marks and the disabled state. `src/app/menu.rs` only converts it to GPUI
  menus.
- Linux has no menu bar. The keys of the app menu stay on Linux (⌘, is Ctrl+, there).

## How This Decision Is Checked

Mechanical, by tests:

- The list page view model gives a view control with two segments, "Rows" then "Tiles", and the selected segment is
  the current view (R-LIST-18 items 1 and 3).
- A list page with one view gives no view control (R-LIST-18 item 6).
- The View menu view model gives "as Rows", "as Tiles" and "Sort By", with the check marks and the disabled state of
  Decision 3. The entries of "Sort By" are the entries of the sort button of the same page.
- The app menu has "Settings…" with the key `cmd-,`.

Visual, by a person, in dark and light:

1. A list page with the sort button and the view control at the right end of the title row.
2. A release section of an item page with the view control.
3. The View menu on macOS. The agent cannot run this check on Linux, so it stays open until a person runs HitIt on
   macOS.

## Consequences

- The icons `RowsView` and `TilesView` have no user in the list controls. They are deleted if no other code uses
  them.
- ADR 0124 has the line "Changed by: ADR 0125".
- The packet of Decision 2 makes all segmented controls agree with R-SEG-1. It is not in this ADR.

## Open Points

- Decision 3 came from the orchestrator (design B item D-4). The operator did not see a desktop board. The operator
  can change or remove the View menu.
- Decision 2 is an agent choice. The operator can ask for the R-SEG-1 form in the view control first.
