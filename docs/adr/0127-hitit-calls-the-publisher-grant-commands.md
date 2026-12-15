# ADR 0127: HitIt Calls The Publisher Grant Commands

## Status

Accepted - 2026-12-14.

- Accepted: 2026-12-14. The orchestrator session sent the grant request on 2026-12-14 and agreed with this plan on 2026-12-14. Publisher ADR 0051 is Accepted (2026-12-14). Relay ADR 0017 is Accepted (musicindex-live-relay commit `8ee469a`).
- Bar: crosses repositories. The publisher owns the commands, the relay owns the grants, and HitIt calls the commands. An agent can also make the opposite choice by mistake: the relay has an admin credential that can make a grant with no publisher command.
- Uses: publisher ADR 0051 R-GRANT-4 and R-GRANT-5, and the command contract of the publisher task `docs/tasks/grant-task-001-grant-commands.md` (musicindex-live-publisher commits `418d34e` and `abd9502`).
- Uses: [ADR 0113](0113-broadcast-control-surface.md) §Tokens Are Files, §The Publisher Owns Its Configuration and §Remote Control Uses SSH, and [ADR 0112](0112-a-station-host-with-a-liquidsoap-producer.md) §5.

## Context

A grant is a second relay token for one reserved event. The station operator gives a grant to a DJ. Thus the DJ does not get the primary token of the station event. The station operator can revoke the grant at the end of the set, or when the station does not trust the DJ.

The publisher gives three commands: `grant issue`, `grant list` and `grant revoke`. Each command reads the target from the publisher configuration and uses the token file of that target. Only the primary token of an event can manage grants.

HitIt runs the publisher commands on the selected broadcast host, on this computer or over SSH. HitIt already calls `target list`, `target add` and `target remove` in `src/broadcast/publisher_targets.rs`.

## Decision

### 1. Only The Publisher Command Makes A Grant

HitIt makes, lists and revokes grants only with the publisher commands of publisher ADR 0051 R-GRANT-4. HitIt does not send a grant request to the relay. HitIt does not use the relay admin credential for a grant.

### 2. HitIt Never Touches The Token Text

- HitIt does not read, show, log or copy the text of a grant token.
- HitIt gives each `grant issue` a new `--out` path. The publisher refuses a path that exists (exit 4). HitIt does not try the same path again.
- The path is `~/.config/musicindex-live-publisher/INSTANCE/grants/LABEL-SLUG-UTCTIME.token`. `INSTANCE` is the publisher instance of the target. `LABEL-SLUG` is the grant label in lowercase ASCII letters, digits and hyphens. `UTCTIME` is the UTC time of the request, to the second, in the form `20261214T180000Z`.
- The publisher makes a missing `grants` folder with mode `0700`, and expands a leading `~/` from the home folder of the publisher process (publisher commit `abd9502`). HitIt does not make the folder.
- The grant token file stays on the publisher host. HitIt shows its path. The operator copies the file to the DJ by a private path (publisher ADR 0051 R-GRANT-5). This is the rule of ADR 0113 §Tokens Are Files: HitIt does not copy a token file to a different host.
- After a revoke, HitIt does not delete the grant token file.

### 3. The Commands Run Through The Target Command Boundary

The grant commands extend the target command boundary in `src/broadcast/publisher_targets.rs`. They use its transport, its `--config` path and its argument quotation. Each call adds `--json`.

A grant command does not restart a publisher unit, because it does not change the publisher configuration (R-GRANT-4 item 7).

### 4. Each Exit Code Has One Typed Result

HitIt reads the exit code first, then the JSON output. Each exit code of the publisher contract has one typed result:

| Exit | Result | What HitIt does |
|---|---|---|
| 0 | Success | Reads the JSON output. |
| 1 | Other failure | Shows the `error` text, and the `relay_error` code when it exists. |
| 3 | Target not found | Tells the operator that the target is not in the publisher configuration. |
| 4 | Out path refused (issue only) | Tells the operator that the path exists, or that its folder is missing or not private. The relay got no request. |
| 5 | Grant cannot manage | Tells the operator that the token of this target is a grant, and that only the primary token can manage grants. |
| 6 | Grant not found (revoke only) | Tells the operator that the grant does not exist or ended, and reads the grant list again. |
| 7 | Event not reserved | Tells the operator that only a reserved event has grants. |
| 8 | Grant limit reached (issue only) | Tells the operator that the event has the maximum number of grants. |
| 9 | Result not known | Reads the grant list again. After a revoke, it tells the operator that the grant can still be valid. |
| 10 | Token or event not valid | Tells the operator that the token or the event of the target is not correct. |

A publisher that has no grant commands gives the same unavailable result as a publisher with no target commands.

### 5. The Station Line Holds The Grants

The operator chose this design on 2026-12-15.

- The station line in Show (ADR 0112 §4) gets the button "DJ grants…". The button opens a panel for the grants of the station target. A show instance line has no grant button, although the publisher lets each target with a reserved event have grants.
- The panel lists each grant with its label, its issue time and its end time, or "no end time". Each row has "Revoke". "Revoke" asks for a confirmation first.
- The panel has "Issue grant…". The form asks for a label and an end time. The end time choices are 4 hours, 8 hours, 24 hours, 7 days and "No end time". The form selects 4 hours first, so a grant that the operator forgets ends after one set.
- After an issue, the panel shows the full path of the grant token file on the radio host, and a "Copy path" button. The path is the `token_file` of the JSON output, which the publisher gives as an absolute path. It is not the `~/` path that HitIt sent. The panel does not show the token text.

## Invariants

- No HitIt code sends a grant request to the relay, or names the relay admin credential.
- No HitIt code reads a grant token file.
- Each `grant issue` gets a path that HitIt did not give before.

## Verification

Mechanical, unit tests with a fake command runner:

- The arguments of each command, local and over SSH.
- The JSON output of each command.
- One test for each exit code of Decision 4.
- A guard test: no grant code names the relay admin credential or reads a grant token file.

Manual, after task 002: issue a grant on the test station, list it, and revoke it. The relay grant routes are deployed, and the publisher session passed its grant check on the test station on 2026-12-15 (musicindex-live-publisher `97d733f`).

## Open Points

- Owner: the operator. A grant button on a show instance line. Decision 5 gives grants to the station target only. The publisher also lets a show instance on a reserved event have grants (publisher commit `abd9502`). If the operator wants that later, a change of Decision 5 adds it.
