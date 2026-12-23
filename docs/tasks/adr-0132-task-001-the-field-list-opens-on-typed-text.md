# ADR 0132 Task 001: The Field List Opens On Typed Text

Status: Implemented - 2026-12-23. M1 to M11 are Green. V1 remains open for the operator.

- Owner: [ADR 0132](../adr/0132-the-music-shell-pages-lists-and-search.md) Decision 23, which restates musicindex ADR 0118 R-QUERY-7 items 4 and 7 (musicindex commit `77e6a26`).
- Source: operator choice of 2026-12-22, relayed by the orchestrator session.

## Goal

The field list of the toolbar search field opens only when the typed text gives a row. Each row is one line.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Open state and rows of the field list | extend | `src/view_models/search_field_list.rs` | The state and the rows change here |
| Field list view | extend | `src/app/search_field_list.rs` | It sends the events of the input |
| Field list composite | extend | `src/ui/composites/search_field_list.rs` | The row becomes one line |
| Row function of the search crate | reuse | `src/view_models/search_field_list.rs` | The call of `field_list_rows_with` does not change |
| Fit check of the overlays | extend | `src/app/fit_check/overlays.rs` | The case with an empty text has no list now |

## Rules

1. Focus opens no list. A click opens no list, in an empty field and in a field with text.
2. A click in a list that is open keeps it open. The rows follow the new cursor position.
3. A typed change opens the list when the text gives a row or a notice. A closed list stays closed when only the cursor moves.

   A change that gives no row and no notice shows no list. A subsequent click or arrow key must not open the list then. Example: type `art foo`, then click in `art`. No list shows.
4. A field row shows only when the term under the cursor has one or more typed characters of a field name. When `list.edit` is an empty range, leave out each `FieldListRow::Field`. Keep the `Value` rows and the name rows, for example after `kind:` and `artist:`.
5. Rule 4 also applies after a row goes into the text (`Inserted`). After `kind:` goes into the text, its values show. After `kind:album ` goes into the text, no list shows.
6. The names or the capability of the node can arrive after the change. The list then shows them with no second key, if the cursor did not move.
7. The scope conflict notice stays. Its text and the text of a field error can wrap. The row of a failed request (`FieldListRowKind::IndexError`) can also wrap.
8. Each other row is one line. A text that does not fit ends with an ellipsis. The token of a field row, for example `artist:`, and the mark, for example "Library only", stay complete. The reason of an unavailable row, for example "Not available with in:index", also stays complete. The values and the examples become shorter first. The label of a value row, for example a long release title, ends with an ellipsis, and its source mark stays complete.
9. The accessibility label of a row keeps its full text.
10. The click on an example text continues to operate. The example queries of the search page do not change.
11. ADR 0063 permits `truncate()` only on an element with a definite width in a row. Read `docs/troubleshooting/column-text-truncation.md`.

## Method

- Remove the opening of `FieldListEvent::Click`. Correct the comment on `Focus`.
- For rule 3, the view knows if the list showed before a cursor move. Give that fact to the state, for example `CursorMoved { list_shown: bool }`. A cursor move while no list shows closes the state. Keep the decision in the view model.
- Do not change the crate `musicindex-search`.
- Do not hide the rows in the renderer.

## Files To Change

- The four files of the table above.
- `tests/architecture_tests.rs`: the guard `adr_0087_field_list_r87_4_19_list_keeps_focus_and_reads_view_model` forbids `truncate()` in the composite. Permit it only on an element whose chain holds `flex_1()`, `max_w(` or `.w(`, as `adr_0063_column_text_does_not_truncate` does, or on a row item with `min_w_0()`. Keep the other parts of the guard.

Do not change `docs/`, `AGENTS.md` or `src/assets/tokens.json`. Do not commit. Do not run the app.

## Acceptance Criteria

Mechanical. Name each new test `adr_0132_*`:

- M1: a click in an empty field gives no list, with a real mouse event in the view test.
- M2: a click in a field with text gives no list. The text `art` with a closed state is the case.
- M3: typing `art` gives the rows that start with `art`.
- M4: typing `foo ` (with the space) gives no list. A subsequent cursor move into a field name gives no list.
- M5: `kind:` gives each fixed value, and no field row. `artist:` gives its name rows.
- M6: a field error, for example `after:yesterday`, gives its notice.
- M7: after a value row goes into the text, no list shows. After a field row goes into the text, the values show.
- M8: names that arrive after the change show with no second key.
- M9: `in:library in:index` gives the scope conflict notice.
- M10: in a window 360 px wide, each field row and each value row has the height of a row with short text. The token and the mark keep their full width. An error row can be higher.
- M11: the fit check passes.

Delete or change each test that states the old rule, for example `adr_0087_field_list_r87_8_05_list_stays_open_for_the_next_term`. Report the list of deleted tests.

Checks, one Cargo run at a time:

```bash
cargo fmt -- --check
cargo clippy --offline --locked --all-targets -- -D warnings
cargo test --offline --locked search_field_list
cargo test --offline --locked --test architecture_tests
```

Prose and comments use Simplified Technical English: `/home/citizen/.agents/skills/asd-ste100/SKILL.md`.

## Result

- The tests of the old rule are deleted: `adr_0087_field_list_r87_4_01`, `r87_8_01` to `r87_8_05` and `r87_10_01`. Their surviving rules are in the `adr_0132_search_field_list_*` tests.
- The guard `adr_0087_field_list_r87_4_19` permits `truncate()` on a row item with a width constraint.
- The fit check has the case "fixed values" in place of the case of the empty text.

## Agent Walk - 2026-12-23

The main session walked V1 on Xvfb with a scratch Library, in Dark and in Light, at 1440 px and at 480 px. The cases were a click in an empty field and in the text `art`, then the texts `art`, `foo `, `kind:`, `after:yesterday`, `in:library in:index`, `artist:a`, `release:the`, `in:index p` and `r`. Backspace, cut, paste, Tab on a field row and Enter on a value row were also correct.

The walk found one defect, and this task corrects it: the reason "Not available with in:index" was cut at each width. The reason is now directly after the mark and stays complete.

These results close no operator gate.

## Operator Visual Check

1. In a terminal, run `cd ~/build/HitIt && cargo run --bin hitit`.
2. Click in the empty search field. No list shows.
3. V1: Type `r`, then `artist:a`, then `in:index p`, with an empty field before each text. Each row is one line. A long text ends with an ellipsis. The field name, the mark and "Not available with in:index" show in full. A row with two lines or a cut mark is wrong.
4. Type `foo` and a space. No list shows.
5. Make the window as narrow as possible and do step 3 again. The list stays in the window.
6. Change the theme in Settings, and do step 3 again at the two widths.
7. Cleanup: clear the field, and set the theme back to its value before the check.
