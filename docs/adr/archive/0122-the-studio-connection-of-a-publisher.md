# ADR 0122: The Studio Connection Of A Publisher

## Status

Superseded by ADR 0123 - 2026-12-08. [ADR 0123](../0123-hitit-manages-the-live-items-of-a-studio-feed.md) moves each Studio call from the publisher to HitIt. Its line in ADR 0113 and ADR 0105 replaces the line of this record.

Accepted - 2026-12-07. The orchestrator relayed the operator choice of 2026-12-07: the operator accepts the
recommendation of each of the seven decisions. The orchestrator sent the publisher interface of publisher ADR
0020 on 2026-12-07, with the request to start [ADR 0059 task 020](../../tasks/archive/adr-0059-task-020-studio-connection.md).

- Bar: crosses repositories. `musicindex-live-publisher` owns the Studio client, and Studio owns the grant. An
  agent can also make the opposite choice by mistake: it can read the clipboard in this app, or end the Studio
  show at each Detach.
- Uses: [ADR 0113](../0113-broadcast-control-surface.md), §This App Is A Control Surface, §Observation Has Two
  Layers, §Attachment Names The Configured Target and §Remote Control Uses SSH First. This record does not
  change those rules.
- Uses: publisher ADR 0020 for the commands, the key file, the state directory and the status file. This record
  cites that interface and does not restate its detail.
- Uses: Studio ADR 0110 for the interface between Studio and an app.

## Context

This record takes the place of packet a of ADR 0059 task 020. That packet planned an amendment of ADR 0059. ADR
0113 replaced ADR 0059 on 2026-11-21, and publisher ADR 0020 replaced the interface of publisher ADR 0018.

On 2026-11-01 the operator said that `musicindex-live-publisher` is the only app that connects to Studio. This
app manages the publisher.

Publisher ADR 0020 gives these facts, as the orchestrator sent them on 2026-12-07:

- `studio connect --config PATH [--prompt] [--json]` pairs the publisher. It reads the pairing text from the
  clipboard of its own computer, or from a prompt with no echo. The key is `<config folder>/studio/studio.key`.
- `target studio --config PATH --target NAME --live-item-guid GUID` gives the target a Studio live item.
  `--clear` removes it.
- The service finds the grant, then sets the Socket.IO value, the `musicindex` value and the status `live`.
- `studio end --config PATH --state-dir PATH --target NAME [--json]` ends the Studio show. It exits with 0 only
  after the state is `ended`. A stop of the service does not end the show. If nothing runs `studio end`, the feed
  stays live.
- If `studio end` runs while a start request is in flight, that request can arrive after `ended`. Thus the
  service stops first, and `studio end` runs after it.
- After `studio end`, a restart with the same `guid` does not go live again. A new `guid` starts the writes again.
- The status file `<state_dir>/studio.json` gives a state for each target: `not_paired`, `no_grant`, `starting`,
  `waiting`, `live`, `failed`, `stopped`, `ending` or `ended`. It also gives `code`, `message`, `updated_at` and
  `clock_warning_secs`. A draft gives the code `draft_open` and the message "Write or discard the draft of this
  feed in Studio".

## Decision

Each decision is accepted as the recommendation that it gives. The alternatives stay in the text as the record
of the rejected choices.

### 1. This App Keeps No Studio Secret

This app does not connect to Studio. It keeps no Studio key, no pairing text, no grant and no grant vault key. It
reads no clipboard for the pairing, and it passes no pairing text in an argument, an environment variable or a
pipe.

Recommendation: accept.

### 2. Connect To Studio Runs The Pairing Command Of A Local Target

The action "Connect to Studio" of a local publisher target runs `studio connect --config PATH --json`. The
publisher reads the clipboard of the operator's computer. This app reads the JSON result and shows it.

Recommendation: accept.

### 3. A Remote Target Has No Connect Action

The clipboard of a remote computer is not the clipboard of the operator. For a remote target, "Connect to Studio"
is not available. Its typed state gives the reason, and the report gives the full command for that computer.

Recommendation: accept.

### 4. The Operator Gives The Live Item Guid At Attach

The operator pastes the `guid` of the Studio live item into the Event row before Attach. The event registry
keeps the `guid` with the event, so a second Attach uses it again. Attach runs `target studio --live-item-guid
GUID` after the publisher `target add --replace` command. An empty `guid` runs `target studio --clear`. A remote
target uses the SSH transport of ADR 0113 for this command.

Alternative: the operator gives the `guid` at each Attach, and the registry keeps nothing. This is simpler, but a
Replace or a second Attach needs the `guid` again.

Recommendation: keep the `guid` with the event.

### 5. "End Show" Ends The Studio Show

"End show" of [ADR 0105](../0105-go-on-air-and-end-show.md) Decision 5 has a confirmation, and it stops the
Live Metadata services. When the publisher target has a live item `guid`, "End show" runs `studio end --json`
for the target after the publisher service stops. The confirmation adds the line "The show ends in Studio. This
live item cannot go live again." The row shows `ending` until the command exits.

The Live Metadata card also gets the separate action "End show in Studio", with the same confirmation line. It
stops the publisher service, and then runs `studio end --json`. The separate controls of ADR 0069 stay.

Detach, Replace and a service Stop do not run `studio end`. After one of those actions, a report says that the
Studio feed stays live until "End show" or "End show in Studio".

Alternative A: only the separate action, and "End show" does not run `studio end`. The feed then stays live after
"End show" when the operator does not do the second action.

Alternative B: Detach runs `studio end` automatically. A Detach to correct a target during a show then ends the
show, and the same `guid` cannot go live again.

Recommendation: "End show" runs `studio end`, and the separate action stays.

### 6. The Studio State Comes From The Status File

This app reads `studio.json` from the state directory of the publisher instance. A remote target reads the file
over SSH. The typed state has one value for each state of publisher ADR 0020 and one value for an unknown state.
A `clock_warning_secs` value gives a clock warning. The code `draft_open` shows the message of the publisher
without a change. A missing or unreadable file gives the typed state "Studio state not available".

Recommendation: accept.

### 7. Each Studio State Is A Report For The Operator

Each report names the publisher target, the action, the result and the recorded time (AGENTS.md "Write reports
for the operator"). The Studio state shows in the Live Metadata card, with the shared badge and report
components.

Recommendation: accept.

## Consequences

- ADR 0059 task 020 packets b and c are written from these decisions.
- ADR 0113 has a "Changed by" line for Decisions 4 and 5, because they change Attach.
- ADR 0105 has a "Changed by" line for Decision 5, because it adds a step to "End show". That is its third
  "Changed by" line.
- The event registry gets one optional field, the live item `guid`.
