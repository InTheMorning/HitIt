# ADR 0097 Task 004 Fit Check

## Result

Implemented - 2026-12-05. The test accepts six known Show faults. Task 010 owns their fixes.
The layout and tokens have no change.

The operator selected the task 003 method of 2026-12-04 on 2026-12-05. Keep the faults in the test until task 010 fixes them.

The primary session permits `tempfile` for the two file cases.
The loaded configuration editor reads a temporary configuration through the existing correction command.
The restore confirmation uses `DatabaseAction::ReviewRestore` with temporary configuration and database files.
The test installs no database. Each temporary folder stays until its draw finishes, then is removed.

## Implementation

The harness draws 34 surface states at each width:

- Each of the four Settings groups.
- Each of the four Diagnostics pages in Instructions and Report.
- Each of the five database tasks in Instructions and Report.
- Show with a long show name, an open Source panel, and a long log line.
- Each of the three recovery pages in Instructions and Report.
- The session drain page.
- The loaded configuration editor in Instructions and Report.
- The validated restore confirmation in Instructions and Report.

The earlier configuration and restore cases remain. The four file cases complete the required coverage.
Each draw requires one or more fit probes. Each fault names its surface, view, and width.
The fixtures set long paths, endpoint text, status text, and report text.

The test extends these components:

| Component | Change |
| --- | --- |
| Fit harness | Adds `settings_and_recovery.rs`. Reuses `init`, `top_app`, `draw_and_read`, and `WIDTHS`. Shares the known-fault check with `item_pages.rs`. |
| Fit probe | Marks descendants during prepaint. Suppresses horizontal cuts and overflow only in the marked area. |
| Log frame | Marks its scroll content in a test binary. The production binary has no mark. |
| Startup screen | Adds a test adapter. Reuses `begin` to make the existing editors without a worker. |
| Database tools | Adds a test adapter for the three input values. It runs no database operation. |

No new production component was added.
The file cases reuse `CorrectionVm::begin` and `DatabaseVm::begin` with their existing commands.
The component search examined `src/app/fit_check`, `src/ui/primitives/fit_probe.rs`, and the existing presentation editors.
It also examined the browser fit checks in `~/build/musicindex-lib/fit`. Those checks do not use GPUI.

## Tests Added

- `adr_0097_horizontal_scroll_allows_horizontal_cuts_and_overflow`
- `adr_0097_horizontal_scroll_keeps_overlap_and_other_faults`
- `adr_0097_settings_show_and_recovery_fit_at_the_two_widths`

The probe tests also check vertical cuts, word breaks, and an unmarked sibling.
The shared known-fault check serves the item pages and these surfaces.
The test requires one occurrence of each known fault. A new, missing, or duplicate fault fails the test.

## Text Without A Label Or Button Probe

[Task 006](../tasks/adr-0097-task-006-each-text-and-control-records-a-probe.md) owns the remaining probe coverage.
These text paths use raw text, input widgets, or `SelectableText`:

| Owner | Text without these probes |
| --- | --- |
| `src/ui/composites/settings.rs` | Page, group, and section headings. Paths, status messages, Save help, and endpoint input text. The version line uses `SelectableText`. |
| `src/ui/composites/settings_row.rs` | Row hints. |
| `src/ui/primitives/field_label.rs` | Field labels, required marks, the required legend, and missing-field error lines. |
| `src/ui/composites/maintenance_page.rs` | Maintenance page headings. |
| `src/ui/composites/maintenance_forms.rs` | Configuration explanation, help, and report messages. Database task help, scope, limits, and restore confirmation. Session explanation, generation, title, and waiting text. Database inputs and the configuration textarea use input widgets. |
| `src/ui/composites/startup_report.rs` | Startup heading, summary, and feedback. Background tool labels, help, and feedback. |
| `src/ui/composites/log_frame.rs` | Log text uses `SelectableText`. The footer status uses raw text. |
| `src/ui/shells/show.rs` | Show heading, status message, empty-state title, empty-state subtitle, and playback status. Now-playing title, artist, and track length also use raw text. |
| `src/ui/composites/show_detail_panel.rs` | Panel heading, item headings, item values, and selected-instance summary. |
| `src/ui/composites/show_log_pane.rs` | Source name uses `SelectableText`. Line count and header status use raw text. |

The horizontal-scroll mark does not add probes to these text paths.
No other horizontal scroll area was found on these surfaces.

## Fault Messages

```text
Show, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px "Show instance: Supercalifragilisticexpialidociousness40" overflows its area: 347 px wide from x = 85, and the window, panel or scroll area shows x = 71 to 390.
Let the content shrink or wrap at this width, or give the area more width (ADR 0097 Decision 4).

Show, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px "queue-transport-previous" overflows its area: 44 px wide from x = -65, and the window, panel or scroll area shows x = 0 to 70.
Let the content shrink or wrap at this width, or give the area more width (ADR 0097 Decision 4).

Show, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px "queue-transport-stop" overflows its area: 44 px wide from x = 91, and the window, panel or scroll area shows x = 0 to 70.
Let the content shrink or wrap at this width, or give the area more width (ADR 0097 Decision 4).

Show, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts "queue-transport-next": it spans x = 39 to 83 and y = 607 to 651, and the area shows x = 0 to 70 in a window 760 px high.
Move the control into the area: let the row wrap, let the control shrink, or give the area more width (ADR 0097 Decision 4).

Show, 390 px:
musicindex ADR 0065 R-FIT-3: at 390 px an edge cuts "queue-transport-playpause": it spans x = -13 to 31 and y = 607 to 651, and the area shows x = 0 to 70 in a window 760 px high.
Move the control into the area: let the row wrap, let the control shrink, or give the area more width (ADR 0097 Decision 4).

Show, 940 px:
musicindex ADR 0065 R-FIT-3: at 940 px "Show instance: Supercalifragilisticexpialidociousness40" overflows its area: 347 px wide from x = 635, and the window, panel or scroll area shows x = 621 to 940.
Let the content shrink or wrap at this width, or give the area more width (ADR 0097 Decision 4).
```

## Verification

The times below are the recorded UTC modification times of the command logs.

| Command | Log updated at UTC | Result |
| --- | --- | --- |
| `cargo test --lib ui::primitives::fit_probe` | 2026-12-05 19:20:47 | Green: 7 tests. |
| `cargo test --lib app::fit_check` | 2026-12-05 19:20:44 | Green: 7 tests. |
| `cargo test --test architecture_tests` | 2026-12-05 19:21:09 | Green: 416 tests. |
| `cargo test` | 2026-12-05 19:32:15 | Green: 3,503 library tests, 416 architecture tests, and 1 documentation test. Ten documentation tests are ignored. |
| `cargo fmt -- --check` | 2026-12-05 19:32:15 | Green. |
| `cargo clippy --all-targets -- -D warnings` | 2026-12-05 19:27:42 | Green. |
| `cargo build --bin hitit` | 2026-12-05 19:32:27 | Green. The desktop binary was rebuilt after the tests. |

The six earlier fit tests remain Green. The item-page test uses the shared known-fault check.
The report text passes the configured STE checks.

The task and plan retain dictionary findings in unchanged prose.
The task also retains the required labels "Operator choice" and "Main session answer", which the dictionary flags.
The task component guard and the diff whitespace check are Green.

No commit was made. No Xvfb display was used.

## Files Changed

- `src/app/fit_check/mod.rs`
- `src/app/fit_check/item_pages.rs`
- `src/app/fit_check/settings_and_recovery.rs`
- `src/app/startup.rs`
- `src/presentation/database_tools.rs`
- `src/ui/composites/log_frame.rs`
- `src/ui/primitives/fit_probe.rs`
- `docs/tasks/archive/adr-0097-task-004-settings-show-and-recovery-fit.md`
- `docs/plans/adr-0097-fit-check-phase-plan.md`
- `docs/reviews/adr-0097-task-004-fit-check.md`

This file list includes the earlier task 004 work and these changes.
No file was moved. No folder was added.

## Operator Visual Check

None. Task 004 defines a mechanical check.
Task 010 owns the remaining Show layout faults.
