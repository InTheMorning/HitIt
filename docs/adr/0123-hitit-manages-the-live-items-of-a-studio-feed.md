# ADR 0123: HitIt Manages The Live Items Of A Studio Feed

## Status

Accepted - 2026-12-08. The orchestrator session relayed the operator answers
of 2026-12-08. The operator selected option A of open points 1, 3, 4 and 5. The
orchestrator selected option A of open points 2 and 6, and these two answers
stay open for the operator. The section "Answers Of The Operator" gives each
answer.

Proposed - 2026-12-08. The orchestrator session asked for this record on
2026-12-08, as step 2 of the feed grant brief.

- Bar: crosses repositories. Studio owns the feed grant and its routes, and
  `musicindex-live-publisher` stops its Studio work. An agent can also make the
  opposite choice by mistake: it can keep a live item `guid` with the event, or
  let the publisher make the Studio calls of ADR 0122.
- Supersedes: [ADR 0122](archive/0122-the-studio-connection-of-a-publisher.md),
  the Studio connection of a publisher.
- Changes: [ADR 0113](0113-broadcast-control-surface.md) §This App Owns The
  Event Registry and §Attachment Names The Configured Target, in the place of
  the change of ADR 0122.
- Changes: [ADR 0105](0105-go-on-air-and-end-show.md) Decisions 2, 3 and 5, in
  the place of the change of ADR 0122. Open point 6 gives the count of the
  "Changed by" lines of ADR 0105.
- Changes: [ADR 0118](0118-settings-has-a-tab-row-and-one-save-bar.md)
  Decision 1. Settings gets the tab Studio.
- Uses: Studio ADR 0328 (musicindex-studio `9ac56a9`) for the feed grant, its
  routes, its refusal codes and the fields that an app can set.
- Uses: Studio ADR 0110 for the pairing text, the key pair of an app and the
  client crate `studio-app-client`.
- Changed by: [ADR 0128](0128-the-show-recipients-get-a-part-of-each-boost.md)

Sources:

- The brief `research_notes/Live RSS metadata delivery paths/hitit-feed-grant-brief.md`
  in `~/build/musicindex-research` (research commit `a17927a` and later). It
  records the operator choices of 2026-12-08 and the findings of the check of
  ADR 0059 task 020.

Terms:

- **Feed grant**: the right of one connected app to manage the live items of
  one feed (Studio ADR 0328 item 1). Project term.
- **Live item**: a `podcast:liveItem` of a feed in Studio. Established term of
  the Podcasting 2.0 namespace.
- **Pairing text**: the text that Studio gives when the user adds an app
  (Studio ADR 0110). Project term.
- **Studio key**: the private key of the key pair that HitIt makes for the
  pairing. Project term of this record.
- **Show feed**: the granted feed that an event of the registry uses for its
  live items. Project term of this record.

## Context

The operator stopped the human check of ADR 0059 task 020 on 2026-12-08, at
step 13. The operator said: "this process is much more complicated and requires
much more copy-pasting than just using studio to start/stop the live item
manually". The operator then said: "once paired to a feed in studio, hitit
should be able to create/prepare/start/stop/delete liveitems for that feed".

The operator choices of 2026-12-08, from the brief:

1. HitIt holds the Studio key and makes each Studio call. The publisher does no
   Studio work.
2. A feed grant stays until the user removes it in Studio.
3. HitIt can delete a live item of the feed that is `pending` or `ended`. It
   cannot delete a `live` item.

Studio ADR 0328 is accepted. Under a feed grant, an app can do these
operations on the live items of the feed (items 5, 6 and 9):

- List the live items, and make a `pending` live item.
- Change the fields, the live values and the item value block of a live item.
- Change the status from `pending` to `live`, and from `live` to `ended`.
- Delete a live item that is not `live`.
Studio gives the `guid` of a new live item (item 7). Each granted write
announces with a podping (item 28). Studio refuses a granted write while the
feed has a draft with changes (item 29).

ADR 0122 put each Studio call in the publisher. The check found these five
small defects:

1. The publisher showed "Unlock the vault in Studio" for 423 `vault_locked`.
   The hint was not correct (Studio ADR 0328, section "Finding 1").
2. D2: "Studio live item" on an attached event saves the `guid` only in HitIt,
   and the More menu has no Attach.
3. A second "Connect to Studio" after a success shows only a clipboard error,
   and the success is hidden.
4. The rows of the event selector list overlap.
5. The show name field accepts a final dot.

## Decision

### 1. HitIt Holds The Studio Key In A File

1. HitIt makes the key pair of the pairing and keeps the Studio key in the
   file `$XDG_CONFIG_HOME/hitit/studio/studio.key`. The folder has the mode
   `0700`, and the file has the mode `0600`. This follows ADR 0113 §Tokens Are
   Files.
   The key is a secp256k1 key, and each request is a signed Nostr event
   (Studio ADR 0110). The file signer of the client crate makes and reads the
   file (`load_or_create`). HitIt sets and checks the modes.
2. HitIt keeps the Studio address and the app ID in `config.toml`. They are
   not secret.
3. The Studio key is never in the database, a log line, a report, a command
   argument, an environment variable or `Debug` output. The pairing text gets
   the same protection. HitIt discards the pairing text after the pairing.
4. HitIt does not use a key file that a different user can read or write. The
   report gives the path and the command that corrects the mode.
5. HitIt does not keep the grant vault key. The client crate gets the wrapper
   for each write (Studio ADR 0328 item 14). The key stays in memory for one
   request only.
6. Only the Studio module of `src/broadcast/` reads the key file. It gives the
   client crate the key and nothing else.

The operator accepts a risk (Studio ADR 0328 Context). A stolen Studio key can
add, change and delete the live items that are not `live` in each granted feed.
It can also set their item value blocks. The user removes the app in Studio
to stop a stolen key.

### 2. Settings Has The Tab Studio

Settings gets the tab **Studio** after Library. The tabs are General, Audio,
Library, Studio and Diagnostics. The tab Studio holds the pairing and the list
of granted feeds. It is configuration, so it is not in Show (ADR 0069
§Settings Configures Resources; Show Operates Them). The tab has no field of the
Save bar. Each control is an action outside Save (ADR 0118 Decision 5).

1. The first row gives the state of the connection in words:
   - "Not connected to Studio."
   - "Connected to Studio at HOST as APP_NAME."
   - "The Studio key file is not safe. HitIt does not use it."
2. When HitIt is not connected, the main action of the tab is
   **Connect to Studio…**. It opens the pairing sheet of Decision 3.
3. When HitIt is connected, the tab lists each granted feed: the feed title and
   the live value origin, from `GET /app/v1/feeds`. The list has the action
   **Refresh**.
4. With no granted feed, the list says: "HitIt cannot manage a feed yet. In
   Studio, open a feed, select the tab Live Shows, and select Let an App Manage
   Live Shows…" (Studio ADR 0328 item 19).
5. The tab has the destructive button **Disconnect…** (ADR 0101 Decision 5). Its
   confirmation is: "Disconnect HitIt from Studio? HitIt deletes its Studio key.
   Studio keeps the app until you remove it there." After the deletion, the
   report says the same thing again and names the Studio page "Connected apps".

### 3. The Pairing Is One Sheet And One Paste

1. The sheet **Connect to Studio** has these parts, in this order:
   - The steps: "In Studio, open Connected apps and add an app. Copy the
     pairing text."
   - The field **Pairing text**. It hides its text. The user pastes the text
     into it. HitIt does not read the clipboard by itself, and it does not use
     the clipboard and prompt functions of the client crate.
   - The pairing text is the `https` origin of Studio and a code of 8
     characters, for example `https://studio.musicindex.org#pair=K7M2-Q9XD`
     (Studio ADR 0110 item 6). The parser of the client crate checks it. A
     text that does not parse shows its error below the field, with no
     request.
   - The main button **Connect**, and **Cancel**.
2. During the pairing, the button shows **Connecting…**. **Cancel** closes the
   sheet. The blocking request cannot stop. A late success thus still saves
   the key, and the tab then shows the connected state.
3. After a success, the sheet closes. The tab shows the connected state and the
   next step: "Next: in Studio, let HitIt manage the live shows of a feed."
4. A failure stays in the sheet, below the field. It gives the cause and the
   next step in words. The field keeps the pasted text until the sheet closes.
5. When HitIt is connected, the tab shows **Connect Again…** in place of
   **Connect to Studio…**. Its confirmation says: "HitIt makes a new Studio key.
   The old key stops when you remove the old app in Studio."

### 4. An Event Has A Show Feed

1. The event row of the Live Metadata card gets the select menu **Show feed**.
   It lists each granted feed and **None**. The default is **None**.
2. The event registry keeps the feed GUID of the show feed with the event. It
   keeps no live item `guid`. A feed GUID stays the same when the user removes
   the grant and allows HitIt again.
3. When the show feed has no grant now, the row says: "Studio does not let
   HitIt manage FEED now." The report gives the step in Studio.

### 5. The Live Values Of A Live Item Name Its Event

1. The live item of an event is a live item of its show feed with the two
   `podcast:liveValue` addresses of that event (ADR 0113 §The Broadcast
   Sections Live In Show). HitIt finds it in the answer of
   `GET /app/v1/feeds/{grant_id}/live-items`. The operator copies no `guid`.
2. When more than one live item names the event, the current live item is the
   `live` item. With no `live` item, it is the `pending` item with the earliest
   `start`. The `ended` items are earlier shows.
3. HitIt sets the two live values when it makes the live item. When `Replace`
   gives the event a new event ID, HitIt sets the new addresses on each
   `pending` or `live` item with the old addresses. The report names each live
   item that changed.
4. A live value that a person changed in Studio separates the live item from
   the event. The row then shows no live item, and the list of Decision 6 shows
   the item with the words "Not for this event".

### 6. The Live Item Row Is In The Live Metadata Card

The Live Metadata card gets the row **Live item**, after the event row and
before the services. A live item needs an event, and the services need neither.

1. The row shows the feed title, the title of the live item, its status in
   words and its `start` time. With no show feed, the row is absent.
2. The row has one main action for each status:

   | Status of the current live item | Main action | Other actions |
   | --- | --- | --- |
   | No live item | **Prepare Live Item…** | **All Live Items…** |
   | `pending` | **Edit…** | **Start in Studio…**, **Delete…**, **All Live Items…** |
   | `live` | **Edit…** | **End in Studio…**, **All Live Items…** |

3. **Prepare Live Item…** opens the edit sheet of Decision 7. **Save** makes a
   `pending` live item.
4. **Start in Studio…** and **End in Studio…** are the separate controls of the
   two status changes (ADR 0069). Their confirmations use the text of
   Decision 8 and Decision 9.
5. **Delete…** is destructive. Its confirmation is: "Delete the live item
   "TITLE" from FEED? Studio deletes it from the feed. You cannot undo this."
6. **All Live Items…** opens a sheet with each live item of the show feed:
   title, status, `start` and the event of its live values. Each `pending` and
   `ended` row has **Delete…**. Each `pending` and `live` row has **Edit…**.
7. The row and the sheet show the state that the last list read gave, with its
   recorded time. HitIt reads the list when the Show page opens, after each
   write, and when the operator selects **Refresh**.

### 7. The Edit Sheet Sets The Fields Of Studio ADR 0328 Item 6

1. The sheet has these fields: title, description, image address, `start`,
   `end`, stream address and type, content link address and text, and the
   payments of Decision 10. Studio ADR 0328 item 6 gives the list. HitIt sets
   no other field.
2. Title, `start` and stream address are required (ADR 0120). The defaults are:
   - Title: the show name of the event, or empty.
   - `start`: the next full 15 minutes.
   - The other fields: the values of the latest live item of the show feed.
     HitIt thus asks for the stream address one time for each feed.
3. HitIt sets the two live values of the event (Decision 5). The sheet shows
   them and does not let the operator change them.
4. The sheet says: "Studio announces each change to podcast apps." This is
   Studio ADR 0328 item 28.
5. A refusal 422 `live_item_invalid` shows its error line at the field that
   Studio names.

### 8. "Go On Air" Starts The Live Item

1. ADR 0105 Decision 2 row 4 is **Show information**. With a show feed, the
   row is ready when the event is Live and the current live item is `pending`
   or `live`.
   With a show feed and no current live item, the row action is
   **Prepare Live Item…**.
2. The confirmation of "Go on air" adds the line: "Studio announces "TITLE" as
   live to podcast apps."
3. ADR 0105 Decision 3 gets one step. After the stream connects, HitIt changes
   the status of the current live item to `live`. Then HitIt plays the selected
   cue entry. A `live` item stays `live`.
4. When this step fails, HitIt still plays the music. The row Show information
   shows the error and **Try again**. Open point 4 gives the alternative.

Reason: podcast apps open the stream after the announcement. The stream must
thus be connected before the status change.

### 9. "End Show" Ends The Live Item

1. ADR 0105 Decision 5 gets one step. After the Live Metadata services stop,
   HitIt changes the status of the current live item to `ended`. Studio sets
   the end time (Studio ADR 0328 item 10).
2. The confirmation adds the line: ""TITLE" ends in Studio. It cannot go live
   again." The line of ADR 0105 Decision 5 item 3 about the show information
   then says: "Podcast apps get the end of the show from the feed."
3. The end band of ADR 0105 Decision 6 does the same step when it ends the show
   with no confirmation.
4. Detach, Replace and a service Stop do not change the status of the live
   item.
5. When HitIt is closed, the live item stays `live`. The operator ends it in
   HitIt or in Studio. This follows ADR 0113 §This App Is A Control Surface.

### 10. The Payments Of A Live Item

1. The edit sheet has the section **Payments** with two choices:
   - **Feed payments**: HitIt sets no item value block, and the value block of
     the channel applies (Studio ADR 0328 item 9). This is the default for the
     first live item of a feed.
   - **Payments for this show**: a list of recipients with name, address and
     split.
2. A recipient is a Lightning `lnaddress` or `node` only (ADR 0099). The
   crate `musicindex-value` gives the share percentages and the short address
   (musicindex ADR 0075 R-VALUE-4).
3. The defaults come from the latest live item of the show feed, as for the
   other fields (Decision 7).
4. The sheet says who gets the payments: "Listeners pay these recipients while
   the show is live."

### 11. Each Studio Result Is A Report For The Operator

1. Each report names the feed, the live item, the action, the result and the
   recorded time (AGENTS.md "Write reports for the operator").
2. Each refusal code of Studio ADR 0328 gets its own words and next step:

   | Code | Words in HitIt |
   | --- | --- |
   | 404 `no_grant` | Studio does not let HitIt manage FEED now. In Studio, open the feed, select Live Shows and allow HitIt again. |
   | 409 `draft_open` | FEED has a draft in Studio. Write or discard the draft in Studio, then select Try again. |
   | 409 `item_live` | "TITLE" is live. End it before you delete it. |
   | 409 `too_many_pending` | FEED has 20 live items that wait. Delete one, then select Try again. |
   | 409 `grant_key_stale` | The client crate tries again one time. A second refusal: Studio changed the access of HitIt. Select Try again. |
   | 422 `live_item_invalid` | The field that Studio names shows the error (Decision 7). |
   | 423 `grant_vault_incomplete` | Open the vault in Studio one time. Studio then completes the access of HitIt. |
   | 401 `app_signature_invalid` | Studio did not accept the HitIt key. Studio removed the app, or the clock of this computer differs from Studio by more than 60 seconds. Correct the clock and select Try again. If that fails, connect again. |
   | No answer | HitIt could not reach Studio at HOST. The live item did not change. |

3. A code that this table does not name shows the code and the Studio message
   after the words "Studio refused the change."

### 12. The Studio Calls Use The Client Crate

1. HitIt uses the crate `studio-app-client` for each Studio request. HitIt
   makes no copy of its signing, its wrapper logic or its routes.
2. The client crate is blocking and uses `ureq`. The Studio requests thus
   run on a worker of the runtime of ADR 0040, never on the thread of the
   window. A screen starts no request.
3. The client crate makes its own `ureq` client. The AGENTS.md rule for
   `src/http_client.rs` covers the clients that HitIt makes. It does not
   require a copy of the client crate.
4. The view models get typed results: a live item list, a write result, or a
   refusal with its code. A view model never gets a transport error (AGENTS.md
   "Errors").

### 13. The Publisher Studio Path Is Removed

At the acceptance, the build task deletes these parts:

- The action "Connect to Studio" of a publisher target, and the command
  `studio connect`.
- The dialog "Studio live item", the stored live item `guid` of an event, and
  the command `target studio` at Attach.
- The action "End show in Studio" of the Live Metadata card, and the command
  `studio end`.
- The read of the publisher status file `studio.json`.
- The Studio code of `src/broadcast/publisher_studio.rs`, the Studio view model
  of `src/view_models/show/studio.rs`, and the guards of ADR 0059 task 020 that
  enforce ADR 0122.

A schema migration removes the column `live_item_guid` of the event registry.
The migration registry of ADR 0016 owns it.

### 14. The Five Small Defects Of The Check

| Defect | Result |
| --- | --- |
| 1. "Unlock the vault in Studio" for 423 `vault_locked` | Removed. HitIt has no publisher status file, and Studio ADR 0328 item 14 never gives `vault_locked` to an app. Decision 11 gives the words of each code. |
| 2. D2, "Studio live item" on an attached event | Removed. The dialog and the stored `guid` go away (Decision 13). |
| 3. A second "Connect to Studio" hides the success | Removed. HitIt reads no clipboard. The tab shows the connected state, and **Connect Again…** has a confirmation (Decision 3). |
| 4. The rows of the event selector list overlap | Stays. It is a fault of the event list, not of Studio. ADR 0097 task 011 owns the overlay fit faults. |
| 5. The show name field accepts a final dot | Stays. `show_name_is_valid` in `src/view_models/show.rs` owns the rule (ADR 0110 Decision 3). |

## Invariants

- The Studio key is a file with the mode `0600`. It is never in the database,
  a log line, a command argument or `Debug` output.
- The event registry keeps no live item `guid`. The live values of a live item
  name its event.
- The publisher makes no Studio call, and HitIt runs no Studio command of the
  publisher.
- HitIt sets only the fields of Studio ADR 0328 item 6.

## Answers Of The Operator

The orchestrator session relayed these answers on 2026-12-08. The decisions
above use option A of each point.

1. Where HitIt keeps the Studio key: A, a file with the mode `0600`. Operator
   choice.
2. The place of the pairing and the granted feeds: A, the tab Studio in
   Settings. Choice of the orchestrator, open for the operator.
3. How an event finds its live item: A, the live values of the live item name
   the event. Operator choice.
4. A failed Studio step at "Go on air": A, the music plays, and the row shows
   **Try again**. Operator choice.
5. The default payments: A, the values of the latest live item of the feed,
   and **Feed payments** for the first live item. Operator choice.
6. The "Changed by" lines of ADR 0105: A, the line of this record replaces the
   line of ADR 0122. Choice of the orchestrator, open for the operator.

## Open Points For The Operator

Each point gives the options, the good and bad points and the recommendation
of the proposal. The section "Answers Of The Operator" gives the answer.

### 1. Where HitIt Keeps The Studio Key

- A. A file with the mode `0600` (Decision 1). Good: the same rule as the relay
  tokens, no new dependency, and it operates with no desktop session. Bad: each
  process of the same user can read the file.
- B. The Secret Service of the desktop, through a keyring crate. Good: the
  desktop can lock the key with the login password. Bad: a computer with no
  Secret Service cannot connect, and the packages of ADR 0103 need a new
  run-time library.

Recommendation: A.

### 2. The Place Of The Pairing And The Granted Feeds

- A. The tab Studio in Settings (Decision 2). Good: configuration is in
  Settings, and the Show page stays for the show. Bad: ADR 0118 gets a fifth
  tab, the last group that its limit permits, and the operator goes to Settings one time.
- B. A row in the Live Metadata card of Show. Good: all Studio parts are on one
  page. Bad: the card gets a control that the operator uses one time, and the
  Show page gets longer.

Recommendation: A.

### 3. How An Event Finds Its Live Item

- A. The live values of the live item name the event (Decision 5). Good: Studio
  holds the only state, and a loss of the HitIt database loses no live item.
  Bad: a person who changes the live
  value in Studio separates the item from the event.
- B. HitIt keeps the `guid` that Studio gives at the make step. Good: a direct
  link. Bad: a stored copy of Studio state, the class of defect 2, and a
  live item that a person made in Studio has no link.

Recommendation: A.

### 4. A Failed Studio Step At "Go On Air"

- A. HitIt plays the music, and the row Show information shows the error and
  **Try again** (Decision 8). Good: a Studio fault, for example a draft, does
  not stop the radio show. Bad: an exception to ADR 0105 Decision 3, where a
  failed step stops the sequence.
- B. The sequence stops, as for each other step. Good: one rule. Bad: a draft
  in Studio stops the music until the operator writes the draft.

Recommendation: A.

### 5. The Default Payments Of A Live Item

- A. The values of the latest live item of the feed, and **Feed payments** for
  the first one (Decision 10). Good: no new source, and the operator types the
  recipients one time. Bad: the first show of a feed has no item value block.
- B. The value block of the channel, read through MusicIndex. Good: a full
  first value. Bad: a second source, and MusicIndex can be older than Studio.
- C. **Feed payments** only, and no recipient list. Good: less to build. Bad:
  Studio ADR 0328 item 9 permits an item value block, and HitIt then does not
  use it.

Recommendation: A.

### 6. The "Changed By" Lines Of ADR 0105

ADR 0105 has three "Changed by" lines, and one is from ADR 0122.

- A. At the acceptance, the line of this record replaces the line of ADR 0122,
  and the count stays three. Good: the ADR 0122 change goes away with ADR 0122.
  Bad: the change of this record is larger than the change of ADR 0122.
- B. A new record restates ADR 0105 with its three changes, and ADR 0105 goes
  to the archive. Good: one current record for "Go on air" and "End show".
  Bad: a larger change before the build task.

Recommendation: A.

## Facts From Studio

The orchestrator read these facts in musicindex-studio on 2026-12-08:

- `studio-app-client` is blocking and uses `ureq` 3.5. The app makes the key
  pair (`MemorySigner::generate`, or the file signer `load_or_create`).
  `Client::pair` sends the public key.
- `PairingText::parse` refuses an origin that is not `https`.
- Studio gives 401 `app_signature_invalid` for a removed app, a bad signature,
  a clock difference of more than 60 seconds and a replay. The client cannot
  tell these causes apart by the code.
- The client crate has no feed grant operation yet. The code of this record
  waits for the commit of the stable client API, which the orchestrator sends.

## Consequences

- The operator pastes one pairing text one time. Each show then needs no copy
  of a `guid` or a command.
- The acceptance commit archives ADR 0122 and ADR 0059 task 020. The open
  checks of task 020 close with no result. ADR 0113, ADR 0105 and ADR 0118 get
  the "Changed by" lines of this record.
- The code of ADR 0122 and its guards stay until the build task removes them
  (Decision 13). Their comments and failure messages then cite an archived
  record.
- `Cargo.toml` gets the git dependency `studio-app-client`.
- The publisher record that replaces publisher ADR 0020 removes the Studio code
  of the publisher. HitIt no longer needs it.

## Checks

Mechanical. The build task adds these tests:

- The Studio key file has the mode `0600`, and HitIt refuses a file with a
  wider mode. The `Debug` output of the key type gives no key byte.
- The view model of the tab Studio gives the three connection states and the
  feed list.
- The live item of an event is the item with its live values, `live` first,
  then the earliest `pending` (Decision 5).
- The view model of the row Live item gives the actions of the table of
  Decision 6 for each status.
- "Go on air" sets the status `live` after the stream connects and before the
  music. A refusal does not stop the music (Decision 8).
- "End show" and the end band set the status `ended` after the services stop
  (Decision 9).
- Each code of Decision 11 gives its words.
- `Replace` sets the new live values on the `pending` and `live` items of the
  old event.
- A guard finds no `studio connect`, `target studio` or `studio end` in
  `src/`, and no column `live_item_guid` after the migration.

Visual, by the agent on Xvfb and then by the operator, at the two widths of
ADR 0097: the tab Studio, the pairing sheet, the row Live item in each status,
the edit sheet and the sheet All Live Items.

Human, by the operator, with the user vault locked: HitIt pairs with Studio on
the server and prepares a live item. Then the operator goes on air, ends the
show and deletes the live item.

## Alternatives Considered

- **The publisher keeps the Studio calls (ADR 0122).** Not chosen by the
  operator on 2026-12-08 (choice 1).
- **HitIt reads the pairing text from the clipboard.** Not chosen: the paste
  into a field is one key press, and the operator sees what HitIt receives.
- **HitIt changes `start` to the time of "Go on air".** Not chosen: a second
  write gives a second announcement, and `start` is the time that the listeners
  saw before the show.
