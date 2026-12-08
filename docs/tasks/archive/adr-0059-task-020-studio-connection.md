# ADR 0059 Task 020: The Studio Connection Of A Publisher

Status: Superseded by ADR 0123 - 2026-12-08. The operator stopped the human check at step 13 on 2026-12-08. [ADR 0123](../../adr/0123-hitit-manages-the-live-items-of-a-studio-feed.md) removes the Studio path of the publisher, and its open checks close with no result. Earlier status: Implemented - 2026-12-07. Packet b is commit `13fa6da`, and packet c is commit `643bb08`. The mechanical criteria pass, and the agent walk on Xvfb passed V1 to V6 with stub publishers. The operator check of V1 to V6 and the human check are open. ADR 0122 replaces packet a. The packets use the publisher facts of `musicindex-live-publisher` `f9c9d53`.

## Goal

The operator connects a local publisher to Studio from the Show page. The operator gives the `guid` of the Studio live item to an event. Attach gives that `guid` to the publisher. "End show" and "End show in Studio" end the Studio show. The Live Metadata card shows the Studio state of the publisher target. This app does not connect to Studio, and it keeps no Studio secret.

## Authority

- [ADR 0122](../../adr/archive/0122-the-studio-connection-of-a-publisher.md), Decisions 1 to 7. It owns each rule of this task.
- [ADR 0113](../../adr/0113-broadcast-control-surface.md): §This App Is A Control Surface, §This App Owns The Event Registry, §Attachment Names The Configured Target, §Remote Control Uses SSH and §The Service Watch Reads At The Pace Of Its Viewer.
- [ADR 0105](../../adr/0105-go-on-air-and-end-show.md) Decision 5, with the changes of ADR 0107, ADR 0111 and ADR 0122.
- [AGENTS.md](../../../AGENTS.md): "Typed action state", "Write reports for the operator" and "Visual proof".

## Publisher Facts

The orchestrator relayed these facts from `musicindex-live-publisher` `f9c9d53`, the configuration runbook, section "Studio", on 2026-12-07. Do not read the publisher repository.

### Paths Of An Instance

| Item | Path |
|---|---|
| Configuration | `~/.config/musicindex-live-publisher/INSTANCE/config.toml` |
| State folder | `~/.local/state/musicindex-live-publisher/INSTANCE`. The systemd user unit gives `--state-dir %S/musicindex-live-publisher/%i`. Locally, `%S` is `$XDG_STATE_HOME`, else `~/.local/state`. |
| Status file | `STATE_FOLDER/studio.json` |

The configuration has no key for the state folder. The publisher writes `studio.json` through a temporary file and a rename, so a read at any time is safe. The file does not exist before the first Studio write.

### The Status File

```json
{"version":1,"clock_warning_secs":null,"targets":{"NAME":{"item_guid":"GUID","state":"live","code":null,"message":null,"updated_at":"2026-12-07T20:00:00.000Z"}}}
```

- Each field is always present. `clock_warning_secs`, `code` and `message` can be `null`.
- `updated_at` is UTC in the form `YYYY-MM-DDTHH:MM:SS.mmmZ`.
- `clock_warning_secs` is whole seconds, Studio time minus local time. The publisher gives it above 30 seconds.
- States: `not_paired`, `no_grant`, `starting`, `waiting`, `live`, `failed`, `stopped`, `ending`, `ended`.

### The Codes Of The Status File

| Code | State | Operator action |
|---|---|---|
| `draft_open` | `waiting` | Write or discard the draft of this feed in Studio. The publisher tries again each 30 seconds. |
| `stream_not_live` | `waiting` | Start the stream of this show. The publisher tries again each 30 seconds. |
| `network`, `too_many_attempts` | `failed` | Restart the publisher service. The publisher stopped after 10 minutes of attempts. |
| `clock_wrong` | `stopped` | Correct the clock of the publisher computer, then restart the service. |
| `not_granted`, `grant_ended` | `stopped` | Approve the show again in Studio. |
| `vault_locked` | `stopped` | Unlock the vault in Studio. |
| `live_value_invalid` | `stopped` | Pair again with the correct endpoint. |
| `app_signature_invalid` | `stopped` | Correct the clock of the publisher computer. |
| `app_key_required` | `stopped` | Pair again. |
| `app_not_active` | `stopped` | Turn on the app in Studio. |
| `bad_status` | `stopped` | Read the message of the publisher. |
| `no_grant` | `no_grant` | Approve the show in Studio. The publisher reads the shows each 60 seconds. |
| Other text | `stopped` | Read the message of the publisher. |

Operator choice, 2026-12-07 (publisher ADR 0020 Open Point): on `stream_not_live`, the publisher waits and tries again each 30 seconds with no limit. This app keeps the report "Start the stream of this show" while the publisher tries again.

### The Commands

| Command | Result |
|---|---|
| `musicindex-live-publisher studio connect --config PATH --json` | Exit 0: `{"ok":true,"studio_origin":…,"short_key":…,"live_value_origin":…}`. Exit 1: `{"ok":false,"error":…,"code":…}`. Codes: `usage`, `clipboard_unavailable`, `no_terminal`, `input_failed`, `pairing_text_invalid`, `origin_invalid`, `app_code_invalid`, `app_code_used`, `app_key_in_use`, `clock_wrong`, `app_signature_invalid`, `too_many_attempts`, `network`, `signer_failed`, `studio_connect_failed`. |
| `musicindex-live-publisher target studio --config PATH --target NAME --live-item-guid GUID` | No `--json` and no stdout. One log line on stderr. Exit 0: done. Exit 3: unknown target. Exit 1: other error, for example a blank `guid`, a `guid` that a sibling instance holds, or a value with more than one line. |
| `musicindex-live-publisher target studio --config PATH --target NAME --clear` | The same exit codes. |
| `musicindex-live-publisher studio end --config PATH --state-dir PATH --target NAME --json` | Exit 0: `{"ok":true,"state":"ended"}`. Exit 1: `{"ok":false,"state":STATE_OR_NULL,"code":…,"error":…}`. Codes: `usage`, `target_not_found`, `no_live_item_guid`, `not_paired`, `no_grant`, the codes of the status file, and `studio_end_failed`. |

- Pairing is for each instance, not for each target.
- `studio connect` reads the X11 clipboard. It needs `DISPLAY`. With no display it gives `clipboard_unavailable`. It needs no terminal. This app never gives `--prompt`.
- The service reads the configuration only at start. Restart the service after `target studio`.
- `target add --replace` keeps the live item `guid` of the target. Thus Attach with no `guid` must run `target studio --clear`.
- The publisher accepts as a `guid` any text that is not blank and has one line.
- `studio end` can wait for 10 minutes of attempts and 30 seconds more. A `draft_open` or `stream_not_live` wait has no limit. SIGTERM or SIGINT stops it, and the state stays `waiting` or `ending`.
- `studio end` for a `guid` that is already ended sends nothing and exits with 0.
- Stop the service before `studio end` (ADR 0122 Decision 5).

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Publisher command boundary | extend | src/broadcast/publisher_targets.rs | It gets the state folder path, `target studio` in Attach, and the shared path helpers for the Studio commands. |
| Command transport | reuse | src/broadcast/transport.rs | It runs each command locally or over SSH. |
| Service control | reuse | src/broadcast/control.rs | It stops and restarts the publisher unit. |
| Event registry | extend | src/db.rs | It gets the optional column `live_item_guid` and one update function. |
| Show view model | extend | src/view_models/show.rs | It gets the Studio state, the Studio actions and the End show step. |
| Event reports | extend | src/view_models/show/event_report.rs | It gets the report lines of the Studio actions. |
| Confirmation dialog with a text field | reuse | src/ui/composites/confirmation_dialog.rs | It gives the `guid` field and the confirmations. |
| Show detail panel | extend | src/ui/composites/show_detail_panel.rs | It renders the Studio state and actions in the Live Metadata card. |
| Service watch | extend | src/runtime/broadcast_service_watch.rs | It reads `studio.json` at the pace of its viewer. |
| Show dispatch | extend | src/app/show.rs | It runs the Studio commands off the UI thread. |

## Packets

### b: The Commands, The Registry And The View Model

1. Add the module `src/broadcast/publisher_studio.rs`. It uses `PublisherTargetControl`, `CommandRunner` and `Transport`. Move no code out of `publisher_targets.rs`. Make its path helpers `pub(crate)` when the new module needs them.
2. The state folder: a local instance uses `BaseDirs::state_dir()`, else `~/.local/state`. A remote instance uses the text `~/.local/state/musicindex-live-publisher/INSTANCE`.
3. `read_studio_status(transport, instance)`. A local instance reads the file. A remote instance runs `cat` with the remote path. A missing file gives the typed value "not available". A file that does not parse gives the typed value "not readable", with the detail.
4. The typed state:
   - `StudioState` has one variant for each state of the status file, and `Unknown(String)`.
   - `StudioCode` has one variant for each code of the code table, and `Other(String)`.
   - One target row keeps `item_guid`, the state, the code, the message and `updated_at`.
   - The file keeps `clock_warning_secs`.
5. `connect(transport, instance)`. A `Transport::Ssh` gives the typed error "remote target" and runs no command. A local instance runs `studio connect --config PATH --json`, with no other argument. Parse each exit 0 and exit 1 result into a typed result with the code.
6. `end_show(transport, instance, target)` runs `studio end --config PATH --state-dir PATH --target NAME --json`, and parses each result into a typed result. It does not stop the service. The caller does that first.
7. Attach: `PublisherTargetControl::attach_event` gets the argument `live_item_guid: Option<&str>`. It runs `target add … --replace`, then `target studio --live-item-guid GUID`, or `target studio --clear` when the value is `None`. Then it restarts the service one time. Exit 3 of `target studio` gives the existing "target not found" error.
8. The registry: a migration adds the column `live_item_guid TEXT` with no default value to `broadcast_events`. `BroadcastEventRow` gets `live_item_guid: Option<String>`. Add `update_broadcast_event_live_item_guid(id, Option<&str>)`. It trims the value, stores `NULL` for a blank value, and refuses a value with a line break.
9. The view model:
   - Each publisher target row of the Live Metadata section gets a `StudioStatusDisplay`. It has the typed state, the shared badge, and one report line. The report line gives the action from the code table. A `draft_open` code gives the publisher message with no change.
   - A `clock_warning_secs` that is not `null` gives a clock warning line with the seconds.
   - "Studio state not available" and "Studio state not readable" are typed values with their own report text.
   - The action "Connect to Studio" is available for a local instance. For a remote instance it is not available, with the reason "The publisher reads the clipboard of its own computer". The report gives the full command: `musicindex-live-publisher studio connect --config ~/.config/musicindex-live-publisher/INSTANCE/config.toml`.
   - The action "End show in Studio" is available when the attached event has a live item `guid`. Its confirmation has the line "The show ends in Studio. This live item cannot go live again."
   - The Event section gets the action "Studio live item". It opens a field with the current `guid`.
   - `EndShowSequence` gets the step `EndStudioShow` after the step that stops the publisher service, only when the attached event has a `guid`. The End show confirmation adds the line of item 9, only in that case.
   - After Detach, Replace or a service Stop of a target whose event has a `guid`, the report adds the line "The Studio feed stays live until End show or End show in Studio."
10. Write each report as AGENTS.md "Write reports for the operator" tells: the publisher target, the action, the result and the recorded time.

### c: The Show Page

1. The Event section renders "Studio live item". It opens the confirmation dialog with one text field and the current value. Save writes the registry and gives a report.
2. Attach reads the `guid` of the event and passes it to `attach_event`.
3. The service watch reads `studio.json` of each watched publisher instance at its current pace. A read error gives the typed value of packet b, not a failure of the watch.
4. The Live Metadata card renders the Studio state of each target with the shared badge and report components, then "Connect to Studio" and "End show in Studio" from their typed state.
5. "Connect to Studio" runs off the UI thread. While it runs, the action shows its running state. The result is a report.
6. "End show in Studio" stops the publisher service, then runs `end_show` off the UI thread. The row shows `ending` until the command exits.
7. The End show step `EndStudioShow` starts `end_show` off the UI thread and does not wait for its exit. The sequence ends. The Studio state and the report give the result later.
8. Use only the existing badge, report and button components. Add no new marker, color or badge.
9. When the attached event has a `guid` and the publisher service is already off, "End show" adds `EndStudioShow` with no stop step. When the publisher service is on but this app did not start it, "End show" does not stop it (ADR 0107), and the Studio step does not run. Then the report of "End show" adds the line of packet b item 9 for Detach. Pass this fact to `EndShowSequence` as an argument. Add a view model test for each case.

10. While "End show in Studio" or the step `EndStudioShow` runs, the Studio row shows the action "Cancel End show in Studio". For a local instance, it sends SIGTERM to the `studio end` child and waits for its exit. For an SSH instance, a SIGTERM to the local `ssh` child does not stop the remote command, because SSH allocates no terminal. Thus it first runs `pkill -TERM -f` over SSH with the exact `studio end` argument line of this target, and then stops the local `ssh` child. Extend `CommandRunner` with a cancellable run. Do not make a changed copy of `ProcessCommandRunner`. Then the instance guard is free. The report says that the Studio state stays `waiting` or `ending`, and that the operator can do "End show in Studio" again. Agent choice, 2026-12-07, open for the operator: ADR 0122 Decision 5 does not name a cancel. Without it, a `draft_open` wait with no limit blocks Stop, Detach, Attach and Start of the instance.
11. When the instance guard refuses a step of "Go on air" or "End show", the step completes with the error, and the sequence continues as for a failed command.

## Review Findings Of Packet b

The Astra review of packet b on 2026-12-07 gave six findings. The main session corrected three of them in packet b:

- A failed publisher stop removes the step `EndStudioShow`.
- The Studio row of a target uses the `guid` of the event that the target holds, not of the selected event.
- The remote read of `studio.json` uses `env LC_ALL=C cat`, so a missing file gives the English text on each host.

Packet c item 9 owns the finding that a publisher that is already off prevents the Studio step.

On 2026-12-07 the orchestrator gave the two other findings to the main session. The main session corrected them in one commit after the agent walk:

- Over SSH, each target command puts the target name in single quotes: `target add --name`, `target remove --name`, `target studio --target` and `studio end --target`. The cancel pattern of `studio end` uses the values without the quotes, because the process on the host has those values. A test sends a name with a space, `;`, `$` and `'` through a POSIX shell and gets the same name as one argument.
- On 2026-12-07 the orchestrator also gave the event id and the token path of `target add` to the main session. Over SSH, the event id gets single quotes. A token path that starts with `~/` goes as `~/` and then the remaining part in single quotes. Thus the remote shell expands `~` to the remote home folder. A token path of `~` alone goes with no change. Each other token path gets single quotes in full.
- A test sends an event id and four token paths of `target add` through a POSIX shell. The values have a space, `;`, `$` and `'`, and the shell gives each value as one argument.
- Orchestrator choice, 2026-12-07: a token path of the form `~user` gets single quotes in full. Thus the remote shell does not expand it.
- The guard T20-12 also finds `"studio", "connect"` and `"studio", "end"` as two string arguments. The guard examines only the code before `#[cfg(test)]`, because a test stub that compares arguments runs no command. A guard test covers the two forms.

## Review Findings Of Packet c

Three Astra reviews of packet c on 2026-12-07 gave eleven findings. The corrections are in packet c:

- One guard for each publisher instance covers the Studio commands, Attach, Detach and the service commands.
- A Studio command runs only when the row context matches the host and instance. Watch data does not cancel an event refresh.
- Each Studio report names the action and the target.
- A guard refusal completes the step of "Go on air" or "End show" with the error (item 11).
- "Cancel End show in Studio" stops a `studio end` wait (item 10). The remote `pkill` pattern matches any home folder. The cleanup SSH ends a dead connection after 15 seconds.
- A completion changes only the state of its own command. A newer command of the same target keeps its cancel token.
- The local SIGTERM uses the `kill` program, so the project has no `unsafe` code.

One finding stays open: a child process of the publisher that keeps its output pipes open can block the end of a cancel. The publisher starts no child process, so no incident is possible now. The orchestrator recorded this finding as open with no work on 2026-12-07.

## Findings Of The Agent Walk

The agent walk on Xvfb of 2026-12-07 found one defect in packet c:

- D1: a live item `guid` alone made "End show" available. "End show" replaces "Go on air" (ADR 0107 Decision 1), and the operator gives the `guid` before the show (ADR 0122 Decision 4). Thus a saved `guid` removed "Go on air" from an Idle page. The correction removes the `guid` term from the availability rule. The test `adr_0122_a_live_item_guid_before_the_show_keeps_go_on_air` holds the rule.
- After D1, the Studio step joins "End show" when the target has a `guid`. When no part of the show runs, "End show in Studio" ends the Studio show.

The agent walk also gave two observations. The orchestrator sent the operator choices on 2026-12-07:

- Operator choice, 2026-12-07: a cancel of "End show in Studio" is not a failure. The report uses the normal text color and has no "failed" word: "Cancelled. The Studio state stays waiting or ending. You can do End show in Studio again." A real failure of `studio end` stays an error. The view model gives `StudioCommandOutcome::Cancelled`, and the test `t20_cancelled_end_show_in_studio_is_not_an_error` holds the rule.
- The button order of "End show?" stays as it is. musicindex ADR 0064 R-ACT-8 applies to a destructive button, and the "End show?" confirmation has no destructive button.

## Constraints

- This app reads no clipboard for the pairing. It passes no pairing text in an argument, an environment variable or a pipe. It never gives `--prompt`.
- This app writes nothing to Studio, and keeps no Studio key, pairing text, grant or grant vault key.
- No test runs a real publisher, and no test sends a request to Studio or a relay.
- The broadcast chain operates when this app is closed (ADR 0113).

## Mechanical Acceptance Criteria

| Case | Packet | Required proof |
|---|---|---|
| T20-01 | b | A unit test parses the status file example of this task. Another test maps each state of the status file to one `StudioState`, and an unknown state to `Unknown`. |
| T20-02 | b | A unit test maps each code of the code table to one `StudioCode`, and an unknown code to `Other`. |
| T20-03 | b | A stub runner test: `connect` on a local instance runs `studio connect --config PATH --json` with no other argument, and parses a success, `app_code_used` and `clipboard_unavailable`. |
| T20-04 | b | A stub runner test: `connect` on an SSH transport gives the "remote target" error and runs no command. |
| T20-05 | b | A stub runner test: `attach_event` with a `guid` runs `target add`, `target studio --live-item-guid GUID` and one restart, in this order. With `None`, it runs `target studio --clear`. |
| T20-06 | b | A stub runner test: `end_show` runs `studio end` with `--state-dir` and `--json` for a local and an SSH instance, and parses a success, `no_live_item_guid` and `draft_open`. |
| T20-07 | b | A stub runner test: `read_studio_status` over SSH runs `cat` with the remote path. A missing file gives "not available". |
| T20-08 | b | A database test: the migration adds `live_item_guid`, an old row reads as `None`, and the update stores, clears and refuses a line break. |
| T20-09 | b | A view model test: "Connect to Studio" is available for a local instance and not available for a remote instance, with the reason and the full command. |
| T20-10 | b | A view model test: `EndShowSequence` has `EndStudioShow` after the publisher stop only when the event has a `guid`. The confirmation has the Studio line only in that case. |
| T20-11 | b | A view model test: `draft_open` gives the publisher message with no change, and a clock warning gives its line. |
| T20-12 | b | An architecture guard in `tests/architecture_tests.rs`: no file of `src/` outside `src/broadcast/` names `studio connect` or `studio end`, and no file of `src/` gives `--prompt` to the publisher or reads a clipboard in a Studio path. The failure message names ADR 0122 Decision 1. |
| T20-13 | c | A test of `src/app/show.rs`: the Attach command gives the stored `guid` of the event to `attach_event`. |
| T20-14 | c | A test: the End show sequence with a `guid` starts `EndStudioShow` and ends without a wait for its result. |
| T20-15 | b, c | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` and `cargo build --bin hitit` pass. |

## Visual Acceptance Criteria

These are for the operator. No test proves them.

- V1: the Live Metadata card shows the Studio state of a publisher target with the shared badge, and the report has the target, the action, the result and the time.
- V2: a stopped or waiting state, for example `draft_open` or `not_granted`, shows the action that the operator must do.
- V3: a clock difference above 30 seconds shows the clock warning line.
- V4: "Connect to Studio" works on a local target. On a remote target it is not available, and the reason and the full command show.
- V5: "Studio live item" in the Event section saves a `guid`. The End show confirmation then has the Studio line.
- V6: while "End show in Studio" waits on `draft_open`, "Cancel End show in Studio" stops the wait. The report says that the state stays `waiting` or `ending`, and "End show in Studio" is available again.

Human check: the operator pairs a local publisher with a real Studio, gives an event a live item `guid`, attaches it and runs a show. The Studio state changes to `live`. "End show" then changes it to `ended`.

## Operator Steps For The Human Check

The main session wrote these steps from the code at `f7ec20a` on 2026-12-07. The start state is: `hitit-git` at `f7ec20a` and `musicindex-live-publisher` `8e70035` are installed, and `~/.config/musicindex-live-publisher` does not exist. Studio is `https://studio.musicindex.org`.

Values that the operator supplies:

- A show name, for example `studio-check`. Use only letters, digits, `-` and `_`.
- A reserved relay event: its event ID and its token file. The relay command of step 3 makes them.
- An instance name, for example `studio-check`, and a target name. The dialog gives `default`.
- The `guid` of the Studio live item. Studio gives it in step 9.

Open values: the code of HitIt does not show these facts. The orchestrator confirms them before the operator starts.

- O1: the folder of `tools/relay-event`. HitIt gives the command `tools/relay-event reserve SHOW_NAME TOKEN_PATH` and expects the operator to run it from that folder.
- O2: the setup helper `setup-mixxx-musicindex` is installed. "Make show instance" runs it.
- O3: the place in Studio that shows the `guid` of a live item.
- O4: the stream that Studio examines before the state changes to `live`. The publisher reports `stream_not_live` until that stream runs.

Steps:

1. Start HitIt from a terminal of the desktop session. `studio connect` reads the X11 clipboard. Make sure that `DISPLAY` has a value. Click Show in the sidebar. The page shows the three cards Source, Live Metadata and Stream.
2. Click the Live Metadata card. The inspector at the right shows the Event row. Click "Add reserved event". The dialog "Add reserved event" opens with the fields Show name, Event ID, Token file path and Label (optional).
3. Type the show name. The dialog shows the relay command with a token path in the HitIt token folder. Click Copy, and run the command in the folder of O1. Type the event ID from the command output in Event ID, and keep the token file path. Click Add. The event list shows the event with the kind Reserved.
4. Click the Source card. Make sure that the inspector shows "Player: Mixxx". Click the Live Metadata card, then click "Make show instance". Type the instance name, keep the target name `default`, and select the reserved event. Click Make. The dialog shows "Instance NAME is made and selected. Close the dialog." Click Close.
5. The Studio row of the target shows "Studio state not available". The publisher writes no status file before its first Studio write.
6. In Studio, open Settings > Connected apps > Connect an App, and click Make Pairing Text. Copy the pairing text.
7. V4 local: in the Studio row of the target, click "Connect to Studio". The button shows "Connecting to Studio…". Then the report shows the time, the target, "Connect to Studio" and "connected to" with the Studio address. If the report shows `clipboard_unavailable`, `DISPLAY` has no value. Do step 6 again, then this step.
8. V4 remote: this check needs an SSH host in the HitIt configuration. If you have none, the agent walk covers this part.
9. In Studio, write the feed of the show and add a pending live item. In the review sheet, set the check box that gives the grant to the connected app of step 7. Write the change. Get the `guid` of the live item (O3).
10. V5, part 1: in the Event row, select the reserved event, then click "Studio live item". The dialog "Studio live item" opens with the field "Studio live item guid". Paste the `guid` and click Save. The status bar shows "App saved the Studio live item of event EVENT_ID". "Go on air" stays on the page.
11. Click Attach. HitIt runs `target add`, then `target studio` with the `guid`, then a restart of the publisher service. The Event row reports the result.
12. V1 and V2: wait for the first Studio write of the publisher, which can take 30 seconds. The Studio row shows the Studio state with the badge. The report has the time, the target and the state.
    - When the state is `waiting` with `stream_not_live`, the report says "Start the stream of this show".
    - When the state is `no_grant`, the report says to approve the show in Studio. The publisher reads the shows each 60 seconds.
13. V3: the clock warning line shows only when the publisher clock and the Studio clock differ by more than 30 seconds. Do not change the clock. The agent walk covers V3.
14. Make the Stream card ready, as the runbook `docs/runbooks/broadcast-operations.md` section "Stream" tells. Start Mixxx. "Go on air" is available when the band shows no cause.
15. Click "Go on air", read the confirmation and confirm. When the stream of O4 runs, the Studio row changes to `live` within 30 seconds. This is the first result of the human check.
16. V6: in Studio, open a draft of the feed of the show. In HitIt, click "End show in Studio" and confirm "End show in Studio?". The row shows "Cancel End show in Studio" and the badge "Ending".
    - Click "Cancel End show in Studio". The report says "Cancelled. The Studio state stays waiting or ending. You can do End show in Studio again." in the normal text color, and "End show in Studio" is available again.
    - Discard the draft in Studio.
17. V5, part 2: click "End show". The confirmation "End show?" has the line "The show ends in Studio. This live item cannot go live again." Confirm. HitIt stops the publisher service and runs `studio end`.
18. The Studio row changes to `ended`. This is the second result of the human check. In Studio, the live item shows that it ended.

Send the result of each step with the step number. A screenshot of steps 7, 12, 15, 16 and 18 is sufficient for the record.

## Delegate Rules

- The delegate does not commit. It leaves the change in the working tree and reports it.
- The delegate does not make an architecture decision. It stops and reports.
- The delegate writes comments and reports in Simplified Technical English. Use the skill at `/home/citizen/.agents/skills/asd-ste100/SKILL.md`.
- The delegate does not read or change another repository.

## Rollback

Revert the commits of the packets. The registry column stays and is ignored by an older build.
