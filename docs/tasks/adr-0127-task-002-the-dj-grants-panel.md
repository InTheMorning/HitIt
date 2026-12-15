# ADR 0127 Task 002: The DJ Grants Panel

## Status

Implemented - 2026-12-15. Operator visual checks V1 to V5 and the test station integration check remain open.

## Goal

The station line in Show has the button "DJ grants…". The button opens a panel. In the panel, the operator lists, issues and revokes the grants of the station target. The panel uses the calls of task 001. It shows no token text.

## Authority

[ADR 0127](../adr/0127-hitit-calls-the-publisher-grant-commands.md) Decisions 1 to 5 and its Invariants own these rules. Decision 5 is the operator choice of 2026-12-15. [ADR 0112](../adr/0112-a-station-host-with-a-liquidsoap-producer.md) Decisions 3 and 4 own the station line.

The `rust-dev` skill applies to each Rust change. Write each comment and each visible text in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports. `/tmp` is a RAM disk: put no file of more than 100 MB there, and delete your temporary files at the end. Do not read or change other repositories.

## Recorded Facts

Each fact is from HitIt `1007dd8`, read on 2026-12-15 by the main session and a ChatGPT search.

- `src/broadcast/publisher_grants.rs`: `PublisherGrantControl<R: CommandRunner + Clone>` has `issue_grant(transport, instance, target_name, label, expires: Option<GrantDuration>, out_path)`, `list_grants(transport, instance, target_name)` and `revoke_grant(transport, instance, target_name, grant_id)`. `grant_out_path(instance, label, now)` gives a new `~/` path. `GrantDuration::new(seconds)` checks the range. `PublisherGrantCommandError` has a `Display` text for each exit code. No production code calls this module now.
- `src/broadcast/publisher_targets.rs:278`: `list_targets(transport, instance)` gives `PublisherTargetList`. Each `PublisherTarget` has `name` and `event_id`. The list is read only, so a call on the station instance is permitted (ADR 0111 Decision 4 refuses only changes).
- `src/config.rs:161`: `BroadcastHostConfig` has `instance_name` and `producer`. For `ProducerKind::Liquidsoap`, `instance_name` is the station instance. The configuration has no target name for the station instance.
- `src/view_models/show.rs:1531`: `PublisherSectionDisplay`. Near line 2950, the code sets `make_instance_available` and `stop_confirmation` from `station = facts.show_player.producer == ProducerKind::Liquidsoap`.
- `src/ui/composites/show_detail_panel.rs:740`: `render_publisher_detail` renders each `ShowInstanceLine` as text. The station line has no button now. Buttons in this function use `ShowDetailPanelSlots` handlers, for example `slots.make_instance`.
- `src/app/studio_show.rs:586`: `open_studio_all` keeps a display `Entity` on the page, opens `window.open_dialog`, and renders `studio_all_dialog` (`show_detail_panel.rs:1506`). This is the pattern for a panel that lists rows with an action on each row.
- `src/ui/composites/confirmation_dialog.rs`: `ConfirmationDialogDisplay` with `destructive`, and `ConfirmationDialogForm` with `rows` (`Field`, `Note`, `Choice`, `ReadOnly`, `Error`), `copy_text: Option<ConfirmationDialogCopyText>`, `result` and `keeps_open`. `open_confirmation_dialog` (line 286) opens it. `src/app/show.rs:1509` (`request_publisher_stop`) is an example of a destructive confirmation.
- `src/app/show.rs:2843` to `2960`: `EventTargetCommand` is an `ApplicationCommand` that runs `PublisherTargetControl` off the UI thread. `execute_with_control` takes the control as a parameter, so a test gives a stub runner. `dispatch_event_target_command` (line 2079) dispatches it, and `ShowCommandCompletion` (line 2727) brings the result back.
- `tests/architecture_tests.rs:25488`: the guard `adr_0127_grant_calls_use_only_the_publisher_commands`. Near line 13032: the publisher target command boundary guard. Near line 13090: the Show screen and shell process boundary guard.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Grant command calls | reuse | src/broadcast/publisher_grants.rs | Task 001 made the three calls and the typed errors. |
| Target list call | reuse | src/broadcast/publisher_targets.rs | It gives the station target name and its event. |
| Panel with a list of rows | reuse | src/app/studio_show.rs | `open_studio_all` and `studio_all_dialog` keep a display entity and open a dialog. Follow the same pattern. |
| Confirmation and form dialog | extend | src/ui/composites/confirmation_dialog.rs | Revoke uses it with `destructive: true`. The issue form uses `Field`, `Choice`, `copy_text`, `result` and `keeps_open`. Add a variant or a field only if a need is not met, and record it in the report. |
| Background command and completion | extend | src/app/show.rs | Add grant operations to the `ApplicationCommand` and `ShowCommandCompletion` pattern of `EventTargetCommand`. Do not make a second runner. |
| Station line display | extend | src/view_models/show.rs | Add the button state to `PublisherSectionDisplay` where the code sets `stop_confirmation`. |
| Show panel slots | extend | src/ui/composites/show_detail_panel.rs | Add one slot for "DJ grants…" in the style of `make_instance`. |

## Decisions For The Implementer

- **Station target (agent choice of the main session, 2026-12-15).** The configuration has no station target name. When the panel opens, HitIt calls `target list` on the station instance. If the list has one target, the panel uses it. If the list has more than one target, the panel shows one `Choice` row for each target name, and lists the grants of the selected target. If the list is empty, the panel shows "The station instance has no target." and no other control.
- **Instance.** The `--config` instance and the `grant_out_path` instance are `BroadcastHostConfig::instance_name` of the selected host.
- **Times.** The panel shows each time in local time, in the form `2026-12-15 22:40`. A grant with `expires_at: null` shows "no end time".
- **One command at a time.** While a grant command runs, the panel disables Issue and each Revoke and shows "Working…". The panel reads the list again after each issue and each revoke.

## Work

1. View model, in `src/view_models/show.rs` or a new file `src/view_models/dj_grants.rs`:
   - `PublisherSectionDisplay` gets the state of the button "DJ grants…". The button is available only for a `liquidsoap` host, and is `None` for a Mixxx host.
   - A display type for the panel: the target state (loading, failed with text, empty, one target, a choice of targets), the grant rows (label, issue time text, end time text, Revoke action id), the command state, the last result line, and the issued path after an issue.
   - A display type for the issue form: the label field, the five end time choices with 4 hours selected first, and the mapping of each choice to `Option<GrantDuration>` (4 h = 14,400 s, 8 h = 28,800 s, 24 h = 86,400 s, 7 days = 604,800 s, "No end time" = `None`).
2. Commands, in `src/app/`: one `ApplicationCommand` for the three grant operations and one for the station target list, with `execute_with_control` that takes the control. The issue command calls `grant_out_path` with `Utc::now()` once for each issue.
3. Screen, in `src/ui/composites/`: the panel dialog in the pattern of `studio_all_dialog`, and the button on the station line in `render_publisher_detail`.
4. Revoke: a destructive confirmation. Title: "Revoke grant LABEL?". Message: "The DJ who has this grant can no longer send to the station. HitIt does not delete the token file."
5. Issue: a form dialog with the label field (required) and the five end time choices. After a successful issue, the panel shows a `ReadOnly` row or a `copy_text` with the `token_file` of `IssuedGrant` and the button "Copy path". Use `token_file` exactly as the publisher gave it. Do not use the `~/` path that HitIt sent.
6. A failure shows the `Display` text of `PublisherGrantCommandError` in the result line, marked as a failure.

## Acceptance Criteria

### Mechanical

- M1. The view model gives the "DJ grants…" button state for a `liquidsoap` host and no button for a Mixxx host. Unit test.
- M2. The issue form view model selects 4 hours first, and each of the five choices maps to the correct `Option<GrantDuration>`. Unit test.
- M3. A grant row with `expires_at: None` gives "no end time". A row with a time gives local time text. Unit test.
- M4. After an issue, the panel display holds the `token_file` of the `IssuedGrant`, and not the `~/` path. Unit test with a stub runner whose JSON has an absolute `token_file`.
- M5. The station target state: one target, several targets, empty list and a failed list each give the correct display. Unit test with a stub runner.
- M6. The grant commands use `execute_with_control` with a stub runner: issue, list and revoke each give the correct completion, and an exit code 6 gives the failure text. Unit tests.
- M7. While a command runs, the display disables Issue and each Revoke. Unit test.
- M8. The ADR 0127 guard and each other architecture guard pass. If a boundary guard refuses the new code, report it. Do not change a guard.
- M9. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` and `cargo build --bin hitit` pass with zero warnings.

### Visual

The main session walks these on Xvfb with a stub or a test station. The operator confirms them later.

- V1. The station line shows "DJ grants…". A Mixxx host shows no such button.
- V2. The panel lists the grants with label, issue time and end time, and each row has Revoke.
- V3. Revoke asks first, with the words of Work item 4.
- V4. The issue form shows the label field and the five end time choices, with 4 hours selected.
- V5. After an issue, the panel shows the full path and "Copy path", and the clipboard gets that path.

## Report

List each changed file, each criterion with its result, each agent choice, and each guard that refused code. Separate what you ran from what you did not run.

## Implementation Record - 2026-12-15

The station line opens a grant panel through the shared confirmation dialog.
The panel keeps its display entity while background commands update the mounted dialog.
Each issue and revoke success starts a new grant list command.
Exits 6 and 9 also start a new list command. The panel keeps their failure text after that read.

The shared form has one new field, `hide_confirm`.
An empty or failed target list has only Close. Existing forms keep their confirm button.
The issue form uses the same dialog and returns to the grant list after success.

### Boundary Guard Result

`top_level_gpui_modules_are_classified_as_screen_or_shared_ui` rejected the new `src/app/dj_grants.rs` file.
The adapter lives in the classified Show owner, `src/app/show.rs`.
The architecture guard was not changed.

### Agent Choices

- The panel retains the host selected when it opens. A subsequent host selection cannot redirect its commands.
- Multiple targets select the first target initially. Each target has a Choice row.
- The issue form replaces the list in the open dialog. Close dismisses the form and the panel.
- A process-local set reserves each issue path before the publisher call. HitIt refuses a path it used before it executes a new command.
- The fixture gives fixed grant metadata and simulates the command interval. It creates no token file and calls no installed service tool.
- The shared form supplies the button styles, field errors, scrolling, clipboard action and destructive confirmation.

### Changed Files

| File | Change |
|---|---|
| `AGENTS.md` | Task status and open operator checks. |
| `docs/architecture/source-map.md` | Grant owner files. |
| `docs/pending-human-checks.md` | Open visual checks V1 to V5. |
| `docs/plans/broadcast-chain-delivery-order.md` | Panel implementation and open gates. |
| `docs/tasks/adr-0127-task-002-the-dj-grants-panel.md` | Implementation record and operator procedure. |
| `docs/runbooks/dj-grants-fixture.py` | Isolated publisher metadata and service stubs. |
| `src/app/show.rs` | Grant commands, panel wiring, stub tests and existing form compatibility. |
| `src/app/show_instance.rs` | Existing form compatibility. |
| `src/app/studio_edit.rs` | Existing form compatibility. |
| `src/app/studio_settings.rs` | Existing form compatibility. |
| `src/ui/composites/confirmation_dialog.rs` | Optional confirm button and regression test. |
| `src/ui/composites/dj_grants.rs` | Grant panel, issue form and revoke confirmation. |
| `src/ui/composites/mod.rs` | Grant composite module. |
| `src/ui/composites/show_detail_panel.rs` | Station line button and handler slot. |
| `src/ui/shells/show.rs` | Grant handler slot. |
| `src/view_models/dj_grants.rs` | Target state, grant rows, command state and issue choices. |
| `src/view_models/mod.rs` | Grant view model module. |
| `src/view_models/show.rs` | Typed station button state and host tests. |

### Verification

Verification completed at 2026-12-15 22:38:37 UTC.

`cargo test` passed 3,674 unit tests, 427 architecture tests and one version test.
Ten documentation examples remain ignored by the existing suite.
The desktop binary was rebuilt after the tests.

| Command | Result |
|---|---|
| `cargo check` | Green |
| `cargo fmt --check` | Green |
| `cargo clippy --all-targets -- -D warnings` | Green |
| `cargo test` | Green |
| `cargo build --bin hitit` | Green |


The earlier test command stopped before completion. The complete suite passed after the adapter moved to its classified owner.


| Criterion | Result |
|---|---|
| M1 | Green. The host test checks the station button and no button for Mixxx. |
| M2 | Green. The issue form test checks the default and all five durations. |
| M3 | Green. The row test checks local time and "no end time". |
| M4 | Green. The issue command stub returns an absolute path. The display keeps the same path. |
| M5 | Green. Station target stubs cover one target, multiple targets, an empty list and a failed list. |
| M6 | Green. Grant command stubs cover issue, list, revoke and exit 6. |
| M7 | Green. The row test checks Issue and Revoke availability during a command. |
| M8 | Green. All 427 architecture guards pass. No architecture guard was changed. |
| M9 | Green. Check, format, strict clippy, tests and the desktop binary rebuild passed without warnings. |
| V1 | Agent inspection: Green for Liquidsoap and Mixxx. Operator confirmation remains open. |
| V2 | Agent inspection: Green for grant labels, local times, end times and Revoke. Operator confirmation remains open. |
| V3 | Agent inspection: Green for the required destructive confirmation. Operator confirmation remains open. |
| V4 | Agent inspection: Green for five choices and the 4-hour default. Operator confirmation remains open. |
| V5 | Agent inspection: Green for the full path and clipboard contents. Operator confirmation remains open. |

The ChatGPT delegate inspected screenshots on display `:77` with Openbox on 2026-12-15.
The agent inspected the station button, list, revoke confirmation, required-field error, issue choices and issued path.
The agent issued and revoked a fixture grant. The list updated without navigation.
`xclip -selection clipboard -o` returned `/srv/radio/grants/fixture-dj.token` after Copy path.

The agent also inspected a 132-character publisher path. It wrapped across five lines and copied without changes.

The agent also inspected a Mixxx host. It showed no grant button.

The test station integration check was not executed. It remains open in section 73 of the pending checks.
It needs the station primary token.
Section 73 records the publisher session check as passed on 2026-12-15, at musicindex-live-publisher `97d733f`.
The agent did not configure a radio host or change a private unit.

The shared STE checker examined the affected prose. Technical names and literal interface text were retained.

### Review Of The Main Session

The main session read the diff and ran `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (3,674 unit tests and 427 architecture tests) and `cargo build --bin hitit`. All were Green with zero warnings.

The main session walked V1 to V5 on Xvfb with the fixture, and the Mixxx host. All were Green. The clipboard had `/srv/radio/grants/fixture-dj.token` after Copy path.

Agent choice of the main session: after a revoke, the result line named the grant ID, for example "fixture-1797…". The main session changed it to the grant label. It also added the doc comment of `PublisherSectionDisplay::dj_grants`.

Open, agent choice: the issue form replaces the list in the panel, and Close also closes the panel. The operator can ask for a Back button later.

## Operator visual check

Use a Linux desktop session with Python 3 and `xclip` installed.
The fixture needs no radio hardware, publisher installation or token file.

1. Build the desktop binary from the repository root.

   ```bash
   cargo build --bin hitit
   ```

2. Make a scratch fixture.

   ```bash
   grants_fixture=$(mktemp -d /tmp/hitit-dj-grants.XXXXXXXX)
   python3 docs/runbooks/dj-grants-fixture.py setup "$grants_fixture"
   ```

3. Open the fixture app in the desktop session.

   ```bash
   python3 docs/runbooks/dj-grants-fixture.py run "$grants_fixture"
   ```

4. Select Show. Open Live Metadata. Examine the station line, then select "DJ grants…".
   The station line must show the button. The panel must show Fixture DJ, its local issue time and "no end time".

5. Select Revoke. Examine the title and message against Work item 4. Select Cancel.
   Revoke must show a confirmation first. Cancel must keep Fixture DJ in the list.

6. Select "Issue grant…". Examine the required Label field and all five end time choices.
   The form must select 4 hours first. An empty submit must show "Enter a label." with a red field edge.

7. Enter a label. Select Issue grant. Examine the result and the new row.
   The panel must show the full `/srv/radio/grants/fixture-dj.token` path and Copy path.
   Select Copy path. Execute this command in a different terminal.

   ```bash
   xclip -selection clipboard -o
   ```

   The clipboard must contain the same path. Token text or a `~/` path is incorrect.
   Revoke the new grant. Its row must be absent after the list read.
   During a command, Issue and Revoke must be unavailable, and the panel must show "Working…".

8. Close HitIt. Make and open a Mixxx fixture.

   ```bash
   mixxx_fixture=$(mktemp -d /tmp/hitit-dj-mixxx.XXXXXXXX)
   python3 docs/runbooks/dj-grants-fixture.py setup "$mixxx_fixture" --producer mixxx
   python3 docs/runbooks/dj-grants-fixture.py run "$mixxx_fixture"
   ```

   Select Show. Open Live Metadata. A grant button on this host is incorrect.

9. Close HitIt. Remove the two fixture folders.

   ```bash
   rm -rf -- "$grants_fixture" "$mixxx_fixture"
   ```

10. Complete the test station integration check after the isolated visual checks.
    Use an existing test station with the publisher grant commands and its primary token installed.
    Execute `target/debug/hitit` from a terminal without the fixture environment.

    Select the test station. Open Show, Live Metadata, then DJ grants.
    Issue a temporary grant, examine its returned path, list it and revoke it.
    Make sure that the list no longer shows the new grant. Remove its token file on the publisher host after the revoke.

    Do not remove the station primary token. Record the result in section 73 of the pending checks.
