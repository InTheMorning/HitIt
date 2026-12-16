# ADR 0128 Task 001: The Show Value Command Calls

## Status

Implemented - 2026-12-15. The mechanical checks are Green. This task has no visual criterion.

## Goal

HitIt can run the two publisher show value commands on a broadcast host and
gets a typed result for each exit code. This task adds no screen and no
caller. Task 002 adds the caller.

## Authority

[ADR 0128](../adr/0128-the-show-recipients-get-a-part-of-each-boost.md)
Decisions 4 and 6 and its Invariants own these rules. The command contract is
publisher ADR 0052 R-SHOW-1 and R-SHOW-5 (musicindex-live-publisher `f8053b2`).
This task restates each part of that contract that the code needs. Do not read
the publisher repository.

The `rust-dev` skill applies to each Rust change. Write each comment in
Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and
reports. `/tmp` is a RAM disk: put no file of more than 100 MB there, and
delete your temporary files at the end.

## Recorded Facts

Each fact is from HitIt `fc5786e`, read on 2026-12-15 by the main session and
a ChatGPT search.

- `src/broadcast/publisher_targets.rs` owns the target calls.
  `PublisherTargetControl::run_publisher_command` (line 240) runs a command
  through `Transport::run` and gives `NotReachable` for an SSH host that does
  not connect.
- `publisher_config_path_arg(transport, instance)` (line 393) gives the
  `--config` value. `operator_text_arg` (line 429) quotes operator text for
  SSH. `normalize_required` (line 474) and `command_detail` (line 521) are
  `pub(crate)`.
- `src/broadcast/publisher_grants.rs` (ADR 0127 task 001) is the example of a
  second command module on the same boundary. Copy its form, not its code:
  call the shared helpers.
- `crate::api::PaymentRoute` holds a value route. Read its fields and its
  serde names before you map it.

## The Command Contract

```text
musicindex-live-publisher show-value set   --config CONFIG --remote-percentage N --routes-json JSON [--json]
musicindex-live-publisher show-value clear --config CONFIG [--json]
```

- `N` is a whole number from 0 to 100.
- `JSON` is one JSON array. Each element is one route object with the keys of
  drop file version 3: `recipient_name`, `route_type`, `address`, `split`,
  `fee`, `custom_key` and `custom_value`.
- The written file has a limit of 64 KiB. The publisher refuses a larger
  input with exit 11.
- `clear` deletes the file. A missing file is a success.
- The commands do not read or change CONFIG. They send no relay request and
  restart no service.
- With `--json`, the success output gives the path and the action. On an
  error, the output is a JSON object with the key `error`.

| Exit | Cause |
|---|---|
| 0 | Success. |
| 1 | Each other error, such as an unknown flag. |
| 11 | The input is not correct: the percentage, the routes JSON or the 64 KiB size. |
| 12 | CONFIG does not exist. |
| 13 | The command cannot write, rename or delete the file. |

An old publisher with no `show-value` command exits with 1. Its stderr
contains `unexpected argument show-value`.

## Change

1. Add `src/broadcast/publisher_show_value.rs` and its `pub mod` line in
   `src/broadcast/mod.rs`.
2. In the new module:
   - `ShowValueRoute`: one route with the seven keys of the contract, each
     `Option<String>` except as the drop file needs, with
     `serde::Serialize`. Add `From<&PaymentRoute>` or a mapping function.
   - `RemotePercentage`: a typed whole number that accepts only 0 to 100.
   - `PublisherShowValueControl<R: CommandRunner + Clone>` with `new(runner)`
     and a `Default` for `ProcessCommandRunner`, as
     `PublisherGrantControl`. It runs each command through
     `PublisherTargetControl::run_publisher_command`. Do not copy that
     function.
   - `set_show_value(transport, instance, remote_percentage, routes: &[ShowValueRoute]) -> ShowValueResult<()>`.
   - `clear_show_value(transport, instance) -> ShowValueResult<()>`.
   - Each call adds `--json`. `--config` uses `publisher_config_path_arg`.
     `--routes-json` uses `operator_text_arg` on the serialized array.
   - No call restarts a unit.
   - `PublisherShowValueCommandError`, with these variants:
     - `NotReachable`, `CommandsUnavailable`, `CommandIo { detail }` and
       `InvalidInput { detail }`, as in the grant error.
     - `Other { code: Option<i32>, error: String }` for exit 1 and each code
       that the table does not name.
     - `InputRefused { error }` (11), `ConfigNotFound { error }` (12) and
       `WriteFailed { error }` (13).
   - The error text comes from the JSON error object in stdout, or else in
     stderr. When neither parses, use `command_detail`.
   - `CommandsUnavailable` comes from exit 1 with the text
     `unexpected argument show-value`, in the same way as the grant check.
   - `Display` gives one operator sentence for each variant. Use the words of
     ADR 0128 Decision 6 items 3 and 4. `INSTANCE` is the instance name.
3. Unit tests in the new module, with a stub runner as in
   `publisher_grants.rs`:
   - The arguments of each command for `Transport::Local` and for
     `Transport::Ssh`, with a recipient name that has a space and a single
     quote.
   - The routes JSON of two routes, with a `custom_key` and with none.
   - One test for each exit code 1, 11, 12 and 13, with a JSON error.
   - `CommandsUnavailable` from `unexpected argument show-value`.
   - `RemotePercentage` refuses 101 and accepts 0 and 100.
4. A guard test in `tests/architecture_tests.rs`, named
   `adr_0128_show_value_calls_use_only_the_publisher_commands`. It reads
   `src/broadcast/publisher_show_value.rs` without its `#[cfg(test)]` module.
   It fails when the text contains `fs::write`, `fs::rename`,
   `fs::remove_file`, `File::create` or `show-value.json`. Its failure
   message is: `ADR 0128 Decision 4: HitIt writes the show value file only
   with the publisher command. Remove the file write from
   src/broadcast/publisher_show_value.rs.`

No screen, view model or action calls the new module in this task. Mark the
public items `pub` so that the library has no dead code warning.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Publisher command runner | reuse | src/broadcast/publisher_targets.rs | `run_publisher_command` gives the transport and the `NotReachable` result. |
| Argument quotation and helpers | reuse | src/broadcast/publisher_targets.rs | `publisher_config_path_arg`, `operator_text_arg`, `normalize_required` and `command_detail`. |
| Command transport | reuse | src/broadcast/transport.rs | Local and SSH. |
| Command runner trait | reuse | src/broadcast/control.rs | `CommandRunner`, `CommandOutput` and `ProcessCommandRunner`. |
| Value route type | reuse | src/api.rs | `PaymentRoute` is the source of each route. |
| Show value command module | new | src/broadcast/publisher_show_value.rs | Searched src/broadcast and ~/build/musicindex-lib on 2026-12-15: no show value client exists. The grant module calls other commands. |
| Architecture guard | extend | tests/architecture_tests.rs | One new guard test. |

## Mechanical Criteria

All are proved by tests.

- M1. Each command gives the contract arguments, local and over SSH, with
  `--json` (unit tests of Change item 3).
- M2. Each exit code of the table gives its own variant (unit tests).
- M3. The routes JSON has the seven keys of drop file version 3 (unit test).
- M4. `RemotePercentage` holds only 0 to 100 (unit tests).
- M5. The guard of Change item 4 passes.
- M6. `cargo test`, `cargo clippy --all-targets -- -D warnings`,
  `cargo fmt --check` and `cargo build --bin hitit` pass with zero warnings.

## Visual Criteria

None. This task changes no screen.

## Implementation Report

ChatGPT `gpt-6.1-sol` wrote the change. The main session read the diff and ran the checks.

- `src/broadcast/publisher_show_value.rs` calls `show-value set` and `show-value clear` through `PublisherTargetControl::run_publisher_command`. It uses the shared argument helpers and copies no command runner.
- `ShowValueRoute` has the seven keys of drop file version 3, with the types of `PaymentRoute`.
- Each exit code of the contract gives one variant. `for_instance` gives the words of ADR 0128 Decision 6.
- The guard `adr_0128_show_value_calls_use_only_the_publisher_commands` passes.

Checks of the main session on 2026-12-15: `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` passed. The tests were 3,685 unit tests, 428 architecture tests and one CLI test. Ten documentation tests were ignored. `cargo build --bin hitit` passed.

The publisher commands are in musicindex-live-publisher `489a8c2`. The publisher contract test `tests/hitit_show_value_contract.rs` checks the publisher side. No test runs this module against the real publisher.
