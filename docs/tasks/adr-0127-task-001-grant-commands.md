# ADR 0127 Task 001: The Grant Command Calls

## Status

Implemented - 2026-12-14. Mechanical checks are Green. The ADR 0127 manual integration check remains open.

## Goal

HitIt can run the three publisher grant commands on a broadcast host and gets a typed result for each exit code. This task adds no screen. The grant section in Show is a subsequent task, after the operator accepts a design.

## Authority

[ADR 0127](../adr/0127-hitit-calls-the-publisher-grant-commands.md) Decisions 1 to 4 and its Invariants own these rules. The command contract is in musicindex-live-publisher `docs/tasks/grant-task-001-grant-commands.md`, section "The Command Contract" (commits `418d34e` and `abd9502`). This task restates each part of that contract that the code needs. Do not read the publisher repository.

The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports. `/tmp` is a RAM disk: put no file of more than 100 MB there, and delete your temporary files at the end.

## Recorded Facts

Each fact is from HitIt `776b322`, read on 2026-12-14 by the main session and a ChatGPT search.

- `src/broadcast/publisher_targets.rs` owns the `target list`, `target add` and `target remove` calls. `PublisherTargetControl<R: CommandRunner + Clone>` runs each command with `run_publisher_command` (line 240), which uses `Transport::run` and gives `NotReachable` for an SSH host that does not connect.
- `publisher_config_path_arg(transport, instance)` (line 393) gives the `--config` value. `operator_text_arg` (line 429) quotes operator text for SSH. `host_path_arg` (line 445) quotes a path for SSH and keeps a leading `~/` for the remote shell.
- `normalize_required` (line 474) and `command_detail` (line 521) are private now.
- `classify_failure` and `target_commands_unavailable` find an old publisher from the text `unexpected argument target`.
- The tests in that file use `StubRunner` with `CommandOutput::success` and recorded calls.
- `chrono` is a dependency with the `clock` and `serde` features.

## The Command Contract

```text
musicindex-live-publisher grant issue  --config PATH --target NAME --label TEXT --out PATH [--expires DURATION] [--json]
musicindex-live-publisher grant list   --config PATH --target NAME [--json]
musicindex-live-publisher grant revoke --config PATH --target NAME --grant GRANT_ID [--json]
```

- `DURATION` is a whole number with an optional unit `s`, `m`, `h` or `d`. A number with no unit is seconds. The range is 60 to 31,622,400 seconds.
- `grant issue` expands a leading `~/` in `--out` from the home folder of the publisher process. It makes a missing parent folder with mode `0700`.

JSON output on success (stdout):

- issue: `target`, `event_id`, `grant_id`, `label`, `issued_at`, `expires_at` (`null` when the grant has no end time), `token_file`.
- list: `target`, `event_id`, `grants` (each with `grant_id`, `label`, `issued_at`, `expires_at`).
- revoke: `target`, `event_id`, `grant_id`, `revoked`, `end_block_served`.

On an error with `--json`, the output is `{"error": "TEXT"}`, with the key `"relay_error"` when the relay gave a code.

| Exit | Cause |
|---|---|
| 0 | Success. |
| 1 | Each other failure. |
| 3 | The target is not in the configuration. |
| 4 | Issue only: the `--out` path exists, or its parent folder has group or other permission bits. |
| 5 | The token of the target is a grant (`grant_cannot_manage`). |
| 6 | Revoke only: `grant_not_found`. |
| 7 | `event_not_reserved`. |
| 8 | Issue only: `grant_limit_reached`. |
| 9 | Rate limit, `5xx` or network error. The result is not known. |
| 10 | The token or the event is not correct (`401`, `403 invalid_token`, `404 event_not_found`). |

## Change

1. Add `src/broadcast/publisher_grants.rs` and `pub mod publisher_grants;` in `src/broadcast/mod.rs`.
2. In `src/broadcast/publisher_targets.rs`, make `normalize_required` and `command_detail` `pub(crate)`. Make no other change to that file. If `run_publisher_command` must move to a shared place, stop and report.
3. In the new module:
   - `PublisherGrantControl<R: CommandRunner + Clone>` with `new(runner)` and a `Default` for `ProcessCommandRunner`, as `PublisherTargetControl`. It runs each command through `PublisherTargetControl::run_publisher_command`, or through an equal call of `Transport::run` that gives the same `NotReachable` result.
   - `issue_grant(transport, instance, target_name, label, expires: Option<GrantDuration>, out_path: &str) -> GrantResult<IssuedGrant>`.
   - `list_grants(transport, instance, target_name) -> GrantResult<GrantList>`.
   - `revoke_grant(transport, instance, target_name, grant_id) -> GrantResult<RevokedGrant>`.
   - Each call adds `--json`. `--target`, `--label` and `--grant` use `operator_text_arg`. `--out` uses `host_path_arg`. `--config` uses `publisher_config_path_arg`.
   - No grant call restarts a unit.
   - `GrantDuration`: a typed value in whole seconds that accepts only 60 to 31,622,400. It gives the argument in seconds with no unit, for example `14400`.
   - `grant_out_path(instance: &str, label: &str, now: chrono::DateTime<Utc>) -> String` gives `~/.config/musicindex-live-publisher/INSTANCE/grants/LABEL-SLUG-UTCTIME.token`. `LABEL-SLUG` is the label in lowercase ASCII letters and digits, with one hyphen for each run of other characters, no hyphen at the start or the end, at most 40 characters, and `grant` when nothing stays. `UTCTIME` has the form `20261214T180000Z`.
   - Typed outputs `IssuedGrant`, `GrantList`, `GrantRow` and `RevokedGrant` with `serde::Deserialize` for the JSON keys above. Times are `chrono::DateTime<Utc>`. `expires_at` is `Option`. Do not add a field for a token. Do not derive `Debug` output that holds anything other than these keys.
   - `PublisherGrantCommandError` with one variant for each row of this list:
     - `NotReachable`, `CommandsUnavailable`, `CommandIo { detail }`, `InvalidInput { detail }` and `InvalidOutput { detail }`, as in the target error.
     - `Other { operation, code: Option<i32>, error: String, relay_error: Option<String> }` for exit 1 and each code that the table does not name.
     - `TargetNotFound` (3), `OutPathRefused` (4), `GrantCannotManage` (5), `GrantNotFound` (6), `EventNotReserved` (7), `GrantLimitReached` (8), `ResultUnknown { operation }` (9) and `TokenOrEventNotValid` (10). Each holds the `error` text and the `relay_error` code of the JSON error when they exist.
   - The error text comes from the JSON error object in stdout, or else in stderr. When neither parses, use `command_detail`.
   - An old publisher with no grant commands gives `CommandsUnavailable`. Find it from the text `unexpected argument grant`, in the same way as `target_commands_unavailable`.
   - `Display` for the error gives one operator sentence for each variant, with the meanings of ADR 0127 Decision 4.
4. Unit tests in the new module, with a stub runner as in `publisher_targets.rs`:
   - The arguments of each command for `Transport::Local` and for `Transport::Ssh`, with a label that has a space and a single quote.
   - The issue arguments with and without `--expires`.
   - The JSON parse of each success output, with `expires_at` `null` and with a time.
   - One test for each exit code 1, 3, 4, 5, 6, 7, 8, 9 and 10, with a JSON error that has `relay_error`.
   - `CommandsUnavailable` from `unexpected argument grant`.
   - `GrantDuration` refuses 59 and 31,622,401, and accepts 60 and 31,622,400.
   - `grant_out_path` for `"DJ Sam, Friday"`, for a label with only symbols, and for a label of 100 characters.
5. A guard test in `tests/architecture_tests.rs`, named `adr_0127_grant_calls_use_only_the_publisher_commands`. It reads `src/broadcast/publisher_grants.rs` without its `#[cfg(test)]` module, and fails when the text contains `admin` (any case), `http_client`, `reqwest`, `fs::read`, `read_to_string` or `File::open`. Its failure message is: `ADR 0127 Decisions 1 and 2: grant code calls only the publisher commands and never reads a token file. Remove the relay call or the file read from src/broadcast/publisher_grants.rs.`

No screen, view model or action calls the new module in this task. Mark the public items `pub` so that the library has no dead-code warning. Task 002 adds the caller.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Publisher command runner | reuse | src/broadcast/publisher_targets.rs | `run_publisher_command` gives the transport and the `NotReachable` result. |
| Argument quotation | reuse | src/broadcast/publisher_targets.rs | `operator_text_arg`, `host_path_arg` and `publisher_config_path_arg`. |
| Input and output helpers | extend | src/broadcast/publisher_targets.rs | `normalize_required` and `command_detail` become `pub(crate)`. |
| Command transport | reuse | src/broadcast/transport.rs | Local and SSH. |
| Command runner trait | reuse | src/broadcast/control.rs | `CommandRunner`, `CommandOutput` and `ProcessCommandRunner`. |
| Grant command module | new | src/broadcast/publisher_grants.rs | Searched src/broadcast and ~/build/musicindex-lib on 2026-12-14: no grant client exists, and the publisher command boundary has only target calls. |
| Architecture guard | extend | tests/architecture_tests.rs | One new guard test. |

## Mechanical Criteria

All are proved by tests.

- M1. Each command gives the contract arguments, local and over SSH, with `--json` (unit tests of Change item 4).
- M2. Each exit code of the table gives its own variant (unit tests).
- M3. The three success outputs parse, and `expires_at` can be `null` (unit tests).
- M4. `GrantDuration` holds only 60 to 31,622,400 seconds (unit tests).
- M5. `grant_out_path` gives the path form of ADR 0127 Decision 2 (unit tests).
- M6. The guard of Change item 5 passes.
- M7. `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` and `cargo build --bin hitit` pass with zero warnings.

## Visual Criteria

None. This task changes no screen.

## Implementation Report

The new `publisher_grants` module calls the three publisher grant commands through the existing transport.
It uses the shared argument helpers and preserves the host reachability result.
Only `normalize_required` and `command_detail` changed visibility in `publisher_targets.rs`.

The module supplies typed success results, errors, a checked `GrantDuration` and the grant output path.
Each error preserves the publisher error text and relay code when supplied.
No caller, screen or unit restart was added.

The unit tests check local and SSH arguments, optional expiry, JSON times, exit codes and publishers without grant commands.
They also check `GrantDuration` limits, label paths, invalid input, transport failures and invalid output.
The architecture guard checks the production module for prohibited calls and token file reads.

Mechanical checks are Green:

- `cargo test`: 3,667 unit tests, 427 architecture tests and one CLI version test passed. Ten documentation tests were ignored.
- The 17 grant unit tests and the ADR 0127 architecture guard passed.
- `cargo check`.
- `cargo clippy --all-targets -- -D warnings`.
- `cargo fmt --check`.
- `cargo build --bin hitit`, after the full test suite.

The checks reported no warnings.

Contract check, from the orchestrator session on 2026-12-15: musicindex-live-publisher `e1c5cbc` (`tests/hitit_grant_contract.rs`) runs the real publisher with a stubbed relay and the local arguments of this module. The JSON keys and types, the error form and exits 1 and 3 to 10 agree with this module. An old publisher gives `unexpected argument grant` on stderr. The SSH transport was not part of that check.

The ADR 0127 manual integration check remains open in section 73 of [pending human checks](../pending-human-checks.md).
It waits only for task 002 (the caller and the panel). The relay grant routes are deployed. On 2026-12-15 the publisher session passed the grant check of relay ADR 0017 and publisher ADR 0051 on the test station (musicindex-live-publisher `97d733f`).
This task has no visual criterion.

Agent choice of the main session: the run had a copy of the command runner of `PublisherTargetControl`, with its own binary name. The main session replaced the copy with a call of `PublisherTargetControl::run_publisher_command`. It also limited the sentence "The grant can still be valid" of exit 9 to `grant revoke`, and gave the exit code of `Other` as a number. The main session ran the checks again after these changes.

## Operator visual check

None. This task changes no screen.
