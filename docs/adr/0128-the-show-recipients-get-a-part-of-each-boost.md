# ADR 0128: The Show Recipients Get A Part Of Each Boost

## Status

Accepted - 2026-12-15. The orchestrator session sent the publisher handoff on
2026-12-15, with the operator choices of 2026-12-15. The publisher session
agreed to the command contract of Decision 4 on 2026-12-15 (publisher ADR 0052
R-SHOW-5, musicindex-live-publisher `f8053b2`). The open points stay open for
the operator.

- Bar: crosses repositories. The publisher owns the show value file and its
  commands, and HitIt calls the commands. An agent can also make the opposite
  choice by mistake: it can write the file into the publisher configuration
  folder with no publisher command.
- Changes: [ADR 0123](0123-hitit-manages-the-live-items-of-a-studio-feed.md)
  Decision 10. The section Payments gets the field "Song part" and the
  publisher calls.
- Uses: publisher ADR 0052 R-SHOW-1, R-SHOW-2, R-SHOW-4 and R-SHOW-5
  (musicindex-live-publisher `fd2570a` and `f8053b2`). The operator accepted
  ADR 0052 on 2026-12-15. The publisher commands are in
  musicindex-live-publisher `489a8c2`, with the contract test
  `tests/hitit_show_value_contract.rs`.
- Uses: musicindex ADR 0114 R-AMOUNT-3 and R-AMOUNT-4 for the value time
  split.
- Uses: [ADR 0113](0113-broadcast-control-surface.md) §The Publisher Owns Its
  Configuration and §Remote Control Uses SSH, and
  [ADR 0111](0111-show-instances-and-the-producer-switch.md) Decisions 2 and 6.

Terms:

- **Show value file**: the file `show-value.json` of publisher ADR 0052
  R-SHOW-1, in the folder of the publisher instance. Project term.
- **Song part**: the `remotePercentage` of a value time split, from 0 to 100.
  The Podcasting 2.0 namespace owns `remotePercentage`. "Song part" is a term
  of this record.
- **Show recipients**: the recipients of "Payments for this show" (ADR 0123
  Decision 10).

## Context

A DJ plays the songs of other artists in a show. Publisher ADR 0052 lets the
Mixxx producer pay a part of each boost of a song to the show recipients. The
producer reads the show value file at each write of the drop file.

The operator choices of 2026-12-15, from the handoff:

1. The DJ recipients are the show recipients of HitIt.
2. HitIt stores and shows the part of the song as `remotePercentage` of a
   value time split. Example: with song 90 %, the show fees come off first,
   the song gets 90 % of the rest, and the show recipients get 10 % of the
   rest.
3. A song with no V4V payment gives the dead block. The DJ gets nothing for
   that song.

The publisher instance of a Mixxx show can be on a remote radio host. The
HitIt SSH transport sends a program and its arguments only. It sends no
standard input and builds no shell line.

## Decision

### 1. The Section Payments Has The Field "Song Part"

1. When the operator selects **Payments for this show**, the section shows
   the field **Song part** below the recipients. The field takes a whole
   number from 0 to 100, with the unit "%".
2. The line below the field says: "Each boost pays the show fees first. The
   song gets this part of the rest. The recipients above get the remainder."
3. A second line gives the result: "Show recipients get N %". N is 100 minus
   the song part.
4. A value that is not a whole number from 0 to 100 shows an error line.
   The line says "Use a whole number from 0 to 100." The save is not
   available until the operator corrects it.
5. **Feed payments** hides the field.

### 2. HitIt Stores The Song Part For Each Show Feed

HitIt stores one song part for each show feed in its database. The edit sheet
of the next live item of the feed shows the stored value, as the other
defaults of ADR 0123 Decision 7. A feed with no stored value shows 90.

Agent choice: the default 90 comes from the example of the operator. The
operator can change it (open point 1).

### 3. The Show Instances Of A Live Item

HitIt writes the show value file for some Mixxx show instances (ADR 0111
Decision 2) of the selected broadcast host. The configured target of each of
these instances carries the event of the live item. HitIt reads the targets with `target list`. The Attached
state uses the same command (ADR 0113 §Attachment Names The Configured Target).

HitIt does not write the file for the private instance or for a Liquidsoap
station instance. Only the Mixxx producer reads it (publisher ADR 0052
R-SHOW-2 and R-SHOW-4).

### 4. Only The Publisher Command Writes The File

HitIt writes and deletes the show value file only with a publisher command,
through the target command boundary of `src/broadcast/publisher_targets.rs`
(ADR 0113 §The Publisher Owns Its Configuration). HitIt does not write a file
in the folder of a publisher instance.

The commands of publisher ADR 0052 R-SHOW-5:

- `show-value set --config CONFIG --remote-percentage N --routes-json JSON --json`
- `show-value clear --config CONFIG --json`. A missing file is a success.

The commands send no relay request and restart no service. HitIt thus
restarts no unit after a command.

`JSON` is one argument with the routes of the show recipients. Each route has
the fields of drop file version 3: `recipient_name`, `route_type`, `address`, `split`,
`fee`, `custom_key` and `custom_value`.

### 5. The Order Of A Save

1. HitIt saves the live item in Studio first (ADR 0123).
2. After Studio accepts the save, HitIt stores the song part (Decision 2).
3. HitIt then runs the publisher command for each show instance of
   Decision 3:
   - **Payments for this show**: `show-value set`.
   - **Feed payments**: `show-value clear`.
4. A refused Studio save runs no publisher command.

### 6. Each Result Is A Report For The Operator

1. When a publisher command fails, the Studio save stays. The report names the
   instance, the action and the result, with the recorded time (ADR 0123
   Decision 11).
2. When no show instance carries the event, the report says: "No show
   instance plays this event. The show recipients get no part of a boost."
3. A publisher with no show value command gives the words: "The publisher of
   INSTANCE cannot pay show recipients. Update the publisher."
4. HitIt reads the exit code first, then the JSON output. Each exit code of
   R-SHOW-5 has one typed result, as in ADR 0127 Decision 4:

   | Exit | Result | Words in HitIt |
   |---|---|---|
   | 0 | Success | No report for a success. |
   | 1, with stderr that contains `unexpected argument` and `show-value` | Old publisher | The words of item 3. |
   | 1 | Other failure | "The publisher of INSTANCE could not change the show payments." and the `error` text. |
   | 11 | Input not valid | "The publisher of INSTANCE refused the show payments." and the `error` text. |
   | 12 | Configuration not found | "INSTANCE has no publisher configuration. Make the show instance again." |
   | 13 | File not written | "The publisher of INSTANCE could not write the show payments file." and the `error` text. |

## Invariants

- No HitIt code writes, renames or deletes a file in the folder of a
  publisher instance.
- HitIt runs the show value commands only after Studio accepts the save.
- HitIt runs no show value command on the private instance or on a station
  instance.

## Verification

Mechanical:

- The view model of the edit sheet exposes the song part, its error and the
  result line (unit test).
- The view model refuses a value that is not from 0 to 100 (unit test).
- The database stores one song part for each show feed, and the edit sheet
  takes it as the default (unit test).
- The arguments of each command, local and over SSH, with a fake command
  runner (unit test).
- One test for each exit code of Decision 6 item 4.
- The selection of the show instances of Decision 3 (unit test).
- A save with **Feed payments** runs `show-value clear` (unit test).
- A refused Studio save runs no publisher command (unit test).

Visual, by the operator:

- The field, its lines and its error in the edit sheet.
- A boost to a payable song in a Mixxx show pays the show recipients their
  part. This check needs the publisher task 001 and a real wallet.

## Open Points

1. Owner: the operator. The default song part is 90 (Decision 2).
2. Owner: the operator. The show value file stays after "End show". The next
   show of the same instance can pay the same recipients until a save changes
   the file. A step of "End show" can run `show-value clear`.
