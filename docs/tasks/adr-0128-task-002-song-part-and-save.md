# ADR 0128 Task 002: The Song Part And The Save

## Status

Implemented - 2026-12-15. The visual checks V1 to V3 are open.

## Goal

The section Payments of the live item edit sheet has the field "Song part".
HitIt stores the song part for each show feed. After Studio accepts a save,
HitIt runs `show-value set` or `show-value clear` for each applicable show
instance and reports each failure.

## Authority

[ADR 0128](../adr/0128-the-show-recipients-get-a-part-of-each-boost.md)
Decisions 1, 2, 3, 5 and 6 own these rules.
[ADR 0123](../adr/0123-hitit-manages-the-live-items-of-a-studio-feed.md)
Decisions 7, 10 and 11 own the edit sheet, its defaults and its reports. Use
the words of ADR 0128 without a change.

The `rust-dev` and `drunk-user-design` skills apply. Write each comment in
Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and
reports. An implementer makes no architecture decision. If a rule of ADR 0128
does not fit the code, stop and report. `/tmp` is a RAM disk: put no file of
more than 100 MB there, and delete your temporary files at the end.

## Recorded Facts

Each fact is from HitIt `fc5786e`, read on 2026-12-15 by the main session and
a ChatGPT search. Line numbers can move.

- `src/view_models/show/studio_edit.rs`: `StudioEditVm` holds
  `feed_payments` and `recipients: Vec<LiveRecipient>`. The constants
  `SHOW_PAYMENTS` and `PAYMENT_EXPLANATION` are at the top.
  `StudioEditVm::new` takes the defaults from the latest live item (ADR 0123
  Decision 7). `command(grant_id)` gives the Studio command, or `None` when a
  field is missing or not valid. `recipient_route` maps a `LiveRecipient` to
  `PaymentRoute`.
- `src/app/studio_edit.rs`: `save_studio_edit` builds a `StudioShowRequest`
  with `write: true` and `editor: Some(editor)`, then calls
  `submit_studio_request`. `edit_display` builds the rows of the sheet.
- `src/app/studio_show.rs`: `apply_studio_show_result` gets the Studio result
  of a request. `record_studio_show_report` records a report in the app
  events and the Library status.
- `src/app/show.rs`: `GrantCommand` (near line 3720) is the example of an
  `ApplicationCommand` that runs a publisher command on a worker with
  `execute_with_control`. `selected_broadcast_host` gives the selected host.
- `src/config.rs`: `BroadcastHostConfig` has `transport`, `instance_name`,
  `producer` and `show_instances`. `ShowInstanceConfig` has `name` and
  `target`. A host with `ProducerKind::Liquidsoap` has no show instances.
- `src/broadcast/publisher_targets.rs`: `list_targets(transport, instance)`
  gives each target with its `event_id`.
- `src/db.rs`: the last migration is version 36,
  `broadcast_event_show_feed`. `src/db/show_producer_switch.rs` is an example
  of a small table module.
- Task 001 adds `src/broadcast/publisher_show_value.rs` with
  `PublisherShowValueControl`, `RemotePercentage`, `ShowValueRoute` and
  `PublisherShowValueCommandError`.

## Change

1. View model (`src/view_models/show/studio_edit.rs`):
   - Add the song part text and its error to `StudioEditVm`. Add the label
     "Song part", the line of ADR 0128 Decision 1 item 2 and the result line
     "Show recipients get N %".
   - A text that is not a whole number from 0 to 100 gives an error. The
     error text is "Use a whole number from 0 to 100." While the error
     shows, `command` gives `None`. The submit state is then not available.
   - With **Feed payments**, the field is hidden and its value has no error.
   - `StudioEditVm::new` takes the stored song part of the show feed. When
     no value is stored, it takes 90.
2. Database: migration 37 `show_value_split` with one row for each show feed
   GUID and its song part (0 to 100, a `CHECK`). Add a read function and a
   write function in a new module `src/db/show_value_split.rs`. Add the table
   to the schema check list.
3. Sheet (`src/app/studio_edit.rs` and the sheet rows): one input row for the
   song part below the recipients, with its two lines and its error line.
   Keep the form of the other rows.
4. Save (`src/app/studio_show.rs` or a new file in `src/app/`):
   - After a Studio write of an edit sheet succeeds, store the song part
     when **Payments for this show** is selected.
   - Then start one `ApplicationCommand` on a worker. It reads the targets of
     each show instance of the selected host with `list_targets`. It keeps
     each instance whose target has the event of the live item. It runs
     `set_show_value` (with the routes of the recipients) or
     `clear_show_value` for each kept instance.
   - Skip the command for a Liquidsoap host. Never use the private
     instance (`instance_name`).
   - A refused Studio save starts no command.
   - Record one report for each failed instance with
     `record_studio_show_report`. Use the `Display` text of the error. When
     no instance is kept, record the words of ADR 0128 Decision 6 item 2.
     A success gives no report.
5. Tests:
   - View model: the error for `-1`, `101`, `9.5` and an empty text.
   - View model: no error for `0`, `90` and `100`.
   - View model: the result line, the hidden field with **Feed payments**,
     and the stored default.
   - Database: the migration and the read and write functions.
   - Command, with a stub runner: the kept instances for a host with two show
     instances on two events.
   - Command: no command for a Liquidsoap host.
   - Command: `set` with **Payments for this show**, and `clear` with
     **Feed payments**.
   - Command: one report for each failure.
   - A refused Studio save starts no command.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Show value commands | reuse | src/broadcast/publisher_show_value.rs | Task 001 adds the module. Run this task after task 001. |
| Target list | reuse | src/broadcast/publisher_targets.rs | `list_targets` gives the event of each target. |
| Edit sheet view model | extend | src/view_models/show/studio_edit.rs | The song part field and its error. |
| Edit sheet rows | extend | src/app/studio_edit.rs | One input row. |
| Worker command pattern | reuse | src/app/show.rs | `GrantCommand` and `execute_with_control`. |
| Report path | reuse | src/app/studio_show.rs | `record_studio_show_report`. |
| Database migration list | extend | src/db.rs | Migration 37. |
| Song part table module | new | src/db/show_value_split.rs | Searched src/db and ~/build/musicindex-lib on 2026-12-15: no table holds a value for each show feed. `broadcast_event_show_feed` holds one feed for each event, not for each feed. |

## Mechanical Criteria

All are proved by tests.

- M1. The view model exposes the song part, its error, the result line and
  the default of the show feed (unit tests of Change item 5).
- M2. The view model gives no command while the song part is not valid.
- M3. The database stores one song part for each show feed (unit test).
- M4. The command keeps only the show instances whose target has the event,
  and never the private instance or a Liquidsoap host (unit tests).
- M5. **Payments for this show** runs `set`, and **Feed payments** runs
  `clear` (unit tests).
- M6. A refused Studio save runs no command (unit test).
- M7. Each failure gives one report, and no instance gives the words of
  Decision 6 item 2 (unit tests).
- M8. `cargo test`, `cargo clippy --all-targets -- -D warnings`,
  `cargo fmt --check` and `cargo build --bin hitit` pass with zero warnings.

## Visual Criteria

The operator does these checks. An agent walk on Xvfb comes first.

- V1. The field "Song part" shows below the recipients, with its two lines.
  It does not show with **Feed payments**.
- V2. The text `101` shows the error line, and the save is not available.
- V3. A save with a payable song in a Mixxx show pays the show recipients
  their part. This check needs the publisher commands and a real wallet.

## Implementation Report

ChatGPT `gpt-6.1-sol` wrote the change. The main session read the diff, corrected two defects and ran the checks.

- `src/db/show_value_split.rs` adds migration 37 with the table `show_value_split`. It holds one song part from 0 to 100 for each show feed.
- `src/view_models/show/studio_edit.rs` holds the song part field, its error, its result line and the routes of the show recipients. `FormSubmitState::Invalid` makes the save not available while the error shows.
- `src/ui/composites/confirmation_dialog.rs` has the row `FieldWithUnit`. The sheet uses it for the field and the unit "%".
- `src/app/studio_show_value.rs` reads the song part before the sheet opens. After Studio accepts the save, it stores the song part and runs `show-value set` or `show-value clear` for each applicable instance.
- `src/app/studio_show.rs` starts that save only when `after_studio` finds that each Studio operation succeeded.

Corrections of the main session:

- A failed `target list` also gave the report "No show instance plays this event". That report was possibly false. Now that report shows only when each target list gave an answer.
- A Liquidsoap host gave no report. Now it gives the same report, because the show recipients get no part.
- The command runner starts each command on its own worker. Two fast saves could thus run their publisher commands in the wrong sequence, and an older `set` could come after a newer `clear`. ChatGPT `gpt-6-astra` found this risk in its independent review. Now `ShowValueQueue` runs one save at a time, in the sequence that Studio accepted the saves. A session change does not stop the queue.
- With **Feed payments**, no report shows when no instance plays the event. The operator selected no part for the show recipients, so the report gives no new fact.

Checks of the main session on 2026-12-15: `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` passed. The tests were 3,693 unit tests, 428 architecture tests and one CLI test. Ten documentation tests were ignored. `cargo build --bin hitit` passed.

The fit check of ADR 0097 draws the sheet "Edit Live Item" with the new row at the two widths, and it passed. That check gives no picture.

The main session did not walk V1 and V2 on Xvfb. The sheet needs a paired Studio, and the sandbox has none. The ChatGPT report says that its Xvfb check is Green. The main session did not verify that claim.
