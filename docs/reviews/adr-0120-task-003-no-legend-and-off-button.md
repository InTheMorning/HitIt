# ADR 0120 Task 003: Required Fields And The Off Button

Date: 2026-12-05.

Task: [ADR 0120 task 003](../tasks/adr-0120-task-003-no-legend-and-a-press-on-the-off-button.md).

Status: The code is complete. Mechanical verification is Green. The agent visual check is complete. The operator visual gate is open.

## Changes

- The shared Button has an off look that keeps Tab, clicks, keyboard activation, and the focus ring.
- Disabled and busy states prevent activation. The off look adds ", unavailable" to the accessibility label.
- Required field state has `touch` and `first_missing`. The confirmation display has a typed submit state.
- Add reserved event rejects empty required fields before it starts a command. A press touches each field and focuses the first missing input.
- Make show instance also checks its required event selection. Its existing selection row supplies the focus target.
- The event list uses the shared missing-field edge and error line. An empty registry has no selection error.
- Database tools distinguish path errors from other unavailable states. A press focuses an empty path before a relative path.
- Settings Save touches and focuses an empty endpoint. Other unavailable states keep their existing behavior.
- Each legend call and its dead helpers are deleted. The asterisks and one-field forms keep their behavior.
- Each confirmation display builder uses the typed state. Other confirmation actions keep their behavior.

Extended components: Button, required field state, confirmation dialog, Database tools, Settings view model, and Show instance fields.
No new base component was added. The search included `src/ui`, `src/view_models`, and `../musicindex-lib`.

Deleted test: `legend_gives_the_asterisk_range`. ADR 0120 Decision 3 removes the legend that it tested.
The Settings mark test keeps its field assertions. Its two assertions for the deleted legend helper are removed.
No guard prevents the legend from returning, because no incident needs one. Review checks M1 with a text search.
The existing Settings guard now checks the typed off state and disabled availability.

## Files changed

| File | Change |
|---|---|
| `AGENTS.md` | Record task 003 as implemented. |
| `docs/adr/README.md` | Record the code change and open visual gate. |
| `docs/pending-human-checks.md` | Retire the legend requirement and index the surviving checks. |
| `docs/tasks/adr-0120-task-003-no-legend-and-a-press-on-the-off-button.md` | Record the code change and open gate. |
| `docs/reviews/adr-0120-task-003-no-legend-and-off-button.md` | Record changes, verification, and operator steps. |
| `src/app.rs` | Reject an empty endpoint and focus its input. |
| `src/app/settings.rs` | Remove the legend call. |
| `src/app/show.rs` | Validate a press before dispatch and test the reserved-event display. |
| `src/app/show_instance.rs` | Validate names and selection, focus the missing control, and test display states. |
| `src/app/fit_check/overlays.rs` | Update the confirmation fixture to the typed state. |
| `src/presentation/database_tools.rs` | Process the off press and focus the first invalid path. |
| `src/ui/composites/confirmation_dialog.rs` | Render typed submit states and reuse the selection edge and choice-row focus. |
| `src/ui/composites/maintenance_forms.rs` | Remove the legend and render the off state. |
| `src/ui/composites/settings.rs` | Render the off state without disabling activation. |
| `src/ui/primitives/button.rs` | Add the off look, accessibility suffix, and activation tests. |
| `src/ui/primitives/field_label.rs` | Remove the legend renderer. |
| `src/ui/shells/library_removal_confirmation.rs` | Use the typed confirm state. |
| `src/ui/shells/playlist_delete_confirmation.rs` | Use the typed confirm state. |
| `src/ui/shells/playlist_removal_confirmation.rs` | Use the typed confirm state. |
| `src/ui/shells/saved_search_delete_confirmation.rs` | Use the typed confirm state. |
| `src/ui/shells/settings_defaults_confirmation.rs` | Use the typed confirm state. |
| `src/ui/shells/tag_update_confirmation.rs` | Map existing availability to the typed confirm state. |
| `src/view_models/form_field.rs` | Add touch, missing-field sequence, typed submit state, and tests. Remove the legend. |
| `src/view_models/settings.rs` | Supply the endpoint off state and press state. Remove the legend helper. |
| `src/view_models/show.rs` | Supply the selection error words and test their conditions. |
| `src/view_models/startup.rs` | Add the typed off availability for required form values. |
| `src/view_models/startup/database.rs` | Distinguish invalid paths, touch required fields, and test focus sequence. |
| `tests/architecture_tests.rs` | Check the typed off state of the Database tools button. |

## Verification

The full `cargo test` command is Green: 3,514 library tests, 417 architecture tests, and one version test.
The 10 documentation tests remain ignored.
The ADR 0120 tests include all new behavior.
`cargo check`, `cargo fmt -- --check`, and `cargo clippy --all-targets -- -D warnings` are Green.
They include the off button, field state, selection errors, dialog states, Settings, and Database paths.
The button test exercises Tab, Enter, clicks, disabled precedence, and busy precedence.
`cargo build --bin hitit` is Green after the test run. The normal desktop binary is ready.
The STE checker findings were reviewed. Technical names and code terms were retained.

## Agent visual check

The delegate (ChatGPT Sol) used Xvfb `:77`, Openbox, and isolated config, data, and cache folders.
The delegate inspected screenshots of HitIt in `/tmp/hitit003-visual` on 2026-12-05.

- Dark: Add opened without red edges or a legend. A press showed each missing-field error and focused Event ID.
- Dark: Make with an empty registry showed no selection error. A press focused the empty instance name.
- Dark: Make with two reserved events showed the list edge and selection error after a press.
- The first event row had focus. Space selected it, removed the error, and restored the usual Make button.
- Dark: Settings Save focused the empty endpoint. Its red edge and error line stayed in view.
- Dark: Backup showed each missing-path error and focused Existing database path.
- Light: a relative source and an absolute destination kept Backup off. A press focused the source without red.

The rejected submissions started no setup helper, backup, or settings save.
The fixture used local service stubs and the loopback endpoint `http://127.0.0.1:9`.
The delegate closed HitIt and removed its fixture and Xvfb processes.
The operator visual gate stays open.

## Main session check

The main session read the diff and found two defects.

- The delegate added a guard test for the legend. No incident earned that test. The main session removed it.
- The off button dimmed its focus ring, because the opacity of the hit target included the ring. The main session changed `src/ui/primitives/button.rs`. After the change, the off look fades the fill, the text, the icon and the border with `OFF_LOOK_OPACITY`. The ring keeps its full color. Only `disabled` sets the opacity of the hit target.

After this change, the main session ran the full gate again. `cargo test` passed with 3,514 library tests, 417 architecture tests and one version test. `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings` and `cargo build --bin hitit` are Green.

The main session walked V1 to V4 on Xvfb `:79` in Dark, with the startup recovery fixture.

- V1: Settings, Library, Database tools, Add reserved event and Make show instance show no legend. The red asterisks show.
- V2: Add looks off. A press shows red on Event ID and Token file path and puts the focus in Event ID.
- V3: with two reserved events, a press shows the red edge around the list, "Select a reserved event." and the focus on the first row. Space selects the event, the error goes away and Make is on.
- V4: in Settings, Library, a cleared endpoint makes Save look off. Tab reaches Save with a full ring. Enter puts the focus in the endpoint and saves nothing. In Database tools, Backup looks off. A press shows red on both paths and puts the focus in the first path.

The main session did not walk Light. The delegate walk covers one Light case. The operator check step 17 covers Light.

## Operator visual check

Required system: a Linux desktop with Python 3 and the debug binary. No radio host or audio hardware is needed.
The fixture replaces external service commands with local stubs. Do not start a show or run the setup helper.

1. Make an isolated fixture from the repository root:

   ```bash
   cargo build --bin hitit
   HITIT_REQUIRED_FIXTURE=$(python3 docs/runbooks/startup-recovery-fixture.py setup)
   python3 docs/runbooks/startup-recovery-fixture.py run "$HITIT_REQUIRED_FIXTURE"
   ```

2. Open Show, then Add reserved event. Keep Event ID and Token file path empty.
3. Use Tab to focus Add. Press Enter. Each missing field must show red edges and error lines.
4. Make sure that the focus is in Event ID. No legend must show. The red asterisks must stay.
5. Close the dialog. Open Make show instance. With an empty registry, Make must show no selection error.
6. Close HitIt. Add two inert reserved events to the fixture database:

   ```bash
   python3 - "$HITIT_REQUIRED_FIXTURE" <<'PY'
   import pathlib
   import sqlite3
   import sys
   import time

   root = pathlib.Path(sys.argv[1])
   with sqlite3.connect(root / "data/library.sqlite") as connection:
       for index in (1, 2):
           connection.execute(
               "INSERT INTO broadcast_events "
               "(event_id, label, endpoint, token_path, created_at, kind) "
               "VALUES (?, ?, ?, ?, ?, ?)",
               (f"required-check-{index}", f"Required check {index}",
                "http://127.0.0.1:9", str(root / "unused-token"),
                int(time.time()), "reserved"),
           )
   PY
   python3 docs/runbooks/startup-recovery-fixture.py run "$HITIT_REQUIRED_FIXTURE"
   ```

7. Open Make show instance. Type each name. Keep each event unselected. Press Make.
8. Examine the red edge around the event list and "Select a reserved event." below it.
9. Make sure that the first selection has focus. Press Space. Its selection must remove the error.
10. Close the dialog before a second press on Make. The setup helper must not start during this check.
11. Open Settings, Diagnostics, Database tools, then Backup. Remove each path. Press Back up database.
12. Each path must show red. The focus must move to Existing database path. No backup must start.
13. Type a relative source path and an absolute destination path. Press Back up database.
14. The source must have focus without a red edge. No backup must start.
15. Open Settings, Library. Remove the Music Index endpoint value. Press Save.
16. The endpoint must show red and get focus. No settings must be saved.
17. Do the form checks again in Light and Dark. A missing focus ring, error line, or asterisk is incorrect.
18. Close HitIt. Remove the isolated fixture:

   ```bash
   python3 docs/runbooks/startup-recovery-fixture.py cleanup "$HITIT_REQUIRED_FIXTURE"
   unset HITIT_REQUIRED_FIXTURE
   ```
