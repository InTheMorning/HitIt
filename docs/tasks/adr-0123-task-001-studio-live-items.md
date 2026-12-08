# ADR 0123 Task 001: HitIt Manages The Live Items Of A Studio Feed

Status: Implemented - 2026-12-08, with `studio-app-client` at musicindex-studio
`edbe213`. The visual checks of packets c, d and e are open.

## Goal

HitIt pairs with Studio one time, keeps the Studio key, and manages the live
items of each granted feed. The publisher makes no Studio call. The operator
copies no live item `guid`.

## Authority

- [ADR 0123](../adr/0123-hitit-manages-the-live-items-of-a-studio-feed.md),
  Decisions 1 to 14.
- [ADR 0105](../adr/0105-go-on-air-and-end-show.md) Decisions 2, 3 and 5, as
  ADR 0123 changes them.
- [ADR 0113](../adr/0113-broadcast-control-surface.md) §This App Owns The Event
  Registry, §Attachment Names The Configured Target and §Tokens Are Files.
- [ADR 0118](../adr/0118-settings-has-a-tab-row-and-one-save-bar.md)
  Decisions 1 and 5, as ADR 0123 changes them.
- Studio ADR 0328 for the routes, the fields and the refusal codes. Studio ADR
  0110 for the key and the pairing text.

## Studio Facts

The orchestrator read these facts on 2026-12-08. ADR 0123 §Facts From Studio
gives them. The packet worker confirms each name in the client commit that the
orchestrator sends. The worker does not read another repository. If a name is
different, the worker stops and reports.

- The client is blocking and uses `ureq` 3.5.
- The key is secp256k1. The file signer `load_or_create(path)` makes and reads
  the key file. `Client::pair` sends the public key.
- `PairingText::parse` checks the pairing text, for example
  `https://studio.musicindex.org#pair=K7M2-Q9XD`.
- 401 `app_signature_invalid` covers a removed app, a bad signature, a clock
  difference of more than 60 seconds and a replay.
- HitIt does not use `from_clipboard()` or `prompt()` of `input.rs`.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Studio client crate | reuse | /home/citizen/build/musicindex-studio/crates/app-client | ADR 0123 Decision 12. HitIt adds it as a git dependency at the commit that the orchestrator sends. HitIt makes no copy of its signing, its wrapper logic or its routes. |
| Secret file modes | extend | src/broadcast/tokens.rs | It has the modes `0700` and `0600` of the token files. It gets one function that sets and checks the modes of the Studio key folder and file. |
| Studio boundary | new | src/broadcast/studio.rs | Searched src/broadcast/, src/http_client.rs and src/api.rs: no module calls Studio over HTTPS. `publisher_studio.rs` runs publisher commands and packet a deletes it. The module wraps the client crate and gives typed results. |
| Studio worker | new | src/runtime/studio_live_items.rs | Searched src/runtime/: no actor calls Studio. It follows the pattern of `actor.rs` and `playback_polling.rs`, and runs the blocking requests off the window thread. |
| Configuration | extend | src/config.rs | It gets the Studio address and the app ID. They are not secret. |
| Event registry | extend | src/db.rs | A migration removes `live_item_guid` and adds the feed GUID of the show feed. |
| Live value addresses | reuse | src/broadcast/live_value.rs | `live_value_uri` and `live_item_uri` give the two addresses of an event. |
| Settings view model | extend | src/view_models/settings.rs | `SettingsGroup` gets Studio after Library. |
| Settings screen | extend | src/ui/system_settings.rs | It renders the tab Studio from the view model. |
| Studio view model | extend | src/view_models/show/studio.rs | Packet a removes the ADR 0122 content. The module then holds the typed state of the connection, the show feed, the live item row and the refusal words. |
| Show view model | extend | src/view_models/show.rs | `OnAirSequence`, `OnAirStep`, `EndShowSequence` and `EndShowStep` get the live item steps. Row 4 reads the live item. |
| Event reports | extend | src/view_models/show/event_report.rs | It gets the report lines of the Studio actions. |
| Application events | reuse | src/view_models/app_events.rs | Each Studio report goes to the Inbox as for the other Show reports. |
| Confirmation dialog with fields | extend | src/ui/composites/confirmation_dialog.rs | It gives the pairing sheet, the edit sheet and each confirmation. Part 2 adds repeatable form rows and field errors. |
| Form scrolling | reuse | src/ui/composites/music_column_scroll.rs | The scrollbar keeps the focused field in view. |
| Scroll gutter | reuse | src/ui/composites/page_scroll_content.rs | The gutter keeps controls clear of the scrollbar. |
| Required field | reuse | src/view_models/form_field.rs | The title, `start` and stream address are required (ADR 0120). |
| Payment routes | reuse | src/view_models/value_routes.rs | The Payments section shows the recipients with the existing route display. |
| Share percentages | reuse | Cargo.toml | The crate `musicindex-value` gives the share percentages and the short address (musicindex ADR 0075 R-VALUE-4). |
| Show detail panel | extend | src/ui/composites/show_detail_panel.rs | It renders the row Live item and the Show feed menu in the Live Metadata card. |
| Show dispatch | extend | src/app/show.rs | It sends the Studio actions to the worker and removes the ADR 0122 actions. |

## Packets

Do the packets in this order. Each packet ends with the gate and one commit by
the main session.

### a: Remove The Publisher Studio Path

ADR 0123 Decision 13.

1. Delete `src/broadcast/publisher_studio.rs` and its tests.
2. Remove "Connect to Studio", "End show in Studio", the dialog "Studio live
   item", the read of `studio.json`, the step `EndStudioShow`, and the cancel
   of `studio end`.
3. `PublisherTargetControl::attach_event` runs no `target studio`. Remove the
   `live_item_guid` argument.
4. Remove the ADR 0122 content of `src/view_models/show/studio.rs`. Keep the
   module only when packet b uses it in the same series. Else delete it.
5. Delete the guards T20-01 to T20-14 and each test that enforces ADR 0122.
   Keep the guards of ADR 0113 for the quoted SSH arguments
   (`adr_0113_*`). They do not depend on Studio.
6. Do not write the migration in this packet. Packet d writes one migration
   for the two column changes.

### b: The Key, The Pairing And The Studio Boundary

ADR 0123 Decisions 1, 3, 11 and 12.

1. `src/broadcast/studio.rs` wraps the client crate. It gives typed results:
   `Paired`, `FeedList`, `LiveItemList`, `WriteResult` and
   `StudioRefusal { code, message }`. A transport failure is the typed value
   "no answer".
2. The key path is `$XDG_CONFIG_HOME/hitit/studio/studio.key`. Before each
   use, the function of `tokens.rs` checks that the folder is `0700` and the
   file is `0600`. A wider mode gives the typed state "key file not safe",
   with the path and the `chmod` command, and no request.
3. The key type has a `Debug` output with no key byte. The pairing text type
   has the same `Debug` output.
4. `src/runtime/studio_live_items.rs` runs each request. A screen starts no
   request.
5. The refusal words of ADR 0123 Decision 11 are in
   `src/view_models/show/studio.rs`, one function from code to words.

### c: The Tab Studio

ADR 0123 Decisions 2 and 3.

1. `SettingsGroup` gets Studio after Library. The tab has no field of the Save
   bar.
2. The view model gives the three connection states, the feed list with its
   recorded time, and the actions **Connect to Studio…**, **Connect Again…**,
   **Refresh** and **Disconnect…**, with typed availability.
3. The pairing sheet uses the confirmation dialog with one hidden field. A text
   that `PairingText::parse` refuses shows its error with no request. Cancel
   closes the sheet, and a late success still saves the key.
4. **Disconnect…** deletes the key file after its confirmation. The report
   names the Studio page "Connected apps".

### d: The Show Feed, The Live Item Row And The Edit Sheet

ADR 0123 Decisions 4 to 7 and 10.

1. The migration of the registry: remove `live_item_guid`, and add
   `show_feed_guid TEXT` with no default value. Update "Schema version" in
   AGENTS.md "Stored Facts That Agents Need".
2. The event row gets the select menu **Show feed**.
3. `current_live_item(items, event)` gives the item whose two live values are
   the addresses of the event: the `live` item, else the `pending` item with
   the earliest `start`. An item with other live values is "Not for this
   event".
4. The row Live item gives the actions of the table of ADR 0123 Decision 6 for
   each status, with typed availability.
5. The edit sheet sets only the fields of Studio ADR 0328 item 6. The defaults
   come from the latest live item of the show feed. The title default is the
   show name of the event. The `start` default is the next full 15 minutes.
6. The section Payments has **Feed payments** and **Payments for this show**.
   It accepts only `lnaddress` and `node` recipients (ADR 0099).
7. `Replace` of an event sets the new live values on each `pending` and `live`
   item of the old event, and the report names each item.

### e: "Go On Air" And "End Show"

ADR 0123 Decisions 8 and 9.

1. Row 4 of the checklist reads the current live item.
2. `OnAirSequence` gets the step that sets the status `live`, after the stream
   connects and before the music. A refusal of that step does not stop the
   sequence. The row shows the error and **Try again**.
3. `EndShowSequence` gets the step that sets the status `ended`, after the
   services stop. The end band runs the same step.
4. The two confirmations get the lines of ADR 0123 Decisions 8 and 9.

## Constraints

- HitIt reads no clipboard. The pairing text and the Studio key are never in
  the database, a log line, a report, a command argument, an environment
  variable or `Debug` output.
- No test sends a request to Studio or to a relay. The tests use a stub of the
  boundary of packet b.
- HitIt sets no field outside Studio ADR 0328 item 6.
- The broadcast chain operates when this app is closed (ADR 0113).

## Mechanical Acceptance Criteria

| Case | Packet | Required proof |
|---|---|---|
| T1-01 | a | An architecture guard: no file of `src/` names `studio connect`, `target studio` or `studio end`. The failure message names ADR 0123 Decision 13 and tells the author to use `src/broadcast/studio.rs`. |
| T1-02 | b | A unit test: a key folder with a mode other than `0700`, or a key file with a mode other than `0600`, gives "key file not safe" and makes no request. |
| T1-03 | b | A unit test: the `Debug` output of the key type and of the pairing text type has no byte of the secret. |
| T1-04 | b | A unit test: each code of the table of ADR 0123 Decision 11 gives its words, and an unknown code gives "Studio refused the change." with the code and the message. |
| T1-05 | c | A view model test: the tab Studio gives the three connection states, the empty feed list text and the feed rows. |
| T1-06 | c | A view model test: a pairing text that does not parse gives the error below the field and starts no request. |
| T1-07 | d | A database test: the migration removes `live_item_guid`, keeps each event row, and stores and clears `show_feed_guid`. |
| T1-08 | d | A unit test of `current_live_item`: `live` first, then the earliest `pending`, and an item with other live values is not current. |
| T1-09 | d | A view model test: the row Live item gives the actions of ADR 0123 Decision 6 for no item, `pending` and `live`. |
| T1-10 | d | A view model test: the edit sheet defaults come from the latest live item of the feed, and **Feed payments** is the default for the first item. |
| T1-11 | d | A stub test: `Replace` sets the new live values on the `pending` and `live` items of the old event, and not on an `ended` item. |
| T1-12 | e | A view model test: the `live` step is after the stream step and before the music step. A refusal of it does not stop the sequence. |
| T1-13 | e | A view model test: the `ended` step is after the service steps in "End show" and in the end band. |
| T1-14 | a to e | `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo test --test architecture_tests` and `cargo build --bin hitit` pass. |

## Visual Acceptance Criteria

These are for the operator, after the agent walk on Xvfb. No test proves them.

- V1: the tab Studio shows each connection state, the feed list and the empty
  list text, at the two widths of ADR 0097.
- V2: the pairing sheet hides the text, shows a parse error below the field,
  and shows **Connecting…** during the request.
- V3: the row Live item shows each status with its actions, and the sheet All
  Live Items lists the items of the feed with "Not for this event" where it
  applies.
- V4: the edit sheet shows the required marks, the two live values as fixed
  text and the Payments section.
- V5: the confirmations of "Go on air" and "End show" have the Studio lines.

Human check: the operator pairs HitIt with Studio on the server, with the user
vault locked. The operator prepares a live item, goes on air, ends the show and
deletes the live item. Studio shows each change.

## Delegate Rules

- The delegate does not commit. It leaves the change in the working tree and
  reports it. The main session reads the diff, runs the checks and commits.
- The delegate does not make an architecture decision. It stops and reports.
- The delegate writes comments and reports in Simplified Technical English. Use
  the skill at `/home/citizen/.agents/skills/asd-ste100/SKILL.md`.
- The delegate does not read or change another repository.

## Rollback

Revert the commits of the packets. A build before packet d ignores the column
`show_feed_guid`. A build of the ADR 0122 code needs the column
`live_item_guid`, so a rollback past packet d also needs a database backup.

## Packet c Results

Packet c extends the Settings screen in `src/app/settings.rs` and
`src/ui/composites/settings.rs`. It uses the Studio view model, the worker and
the confirmation dialog. It adds no new base component.
`src/presentation/studio_settings.rs` sends the typed worker results to the
window. The tab row uses a compact segment of the shared segmented control,
because five tabs must fit at 390 px.

T1-05 and T1-06 pass. A test checks each pairing refusal message. A test checks
the words and the recorded time of the disconnect report in the Inbox. The fit
checks include the tab Studio with a long feed title, and the five tab labels at
390 px and XL.

The pairing sheet has one field. ADR 0120 Decision 2 gives no required mark to
a form with one field. The field keeps the required check and its error line.

Known visual defect: at 390 px and XL, the shared confirmation dialog clips the
left edge of the pairing sheet.
[ADR 0097 task 011](adr-0097-task-011-overlay-content-and-window-margins-fit.md)
owns the correction of the shared dialog.

### Operator visual check

These checks remain open. Use a desktop session, a Studio account and a disposable Studio feed.
Use a Studio host with a working network connection.
The cancellation check needs a slow connection or a delayed Studio answer.

1. Compile the usual binary and create an isolated fixture:

   ```sh
   cargo build --bin hitit
   studio_fixture=$(python3 docs/runbooks/startup-recovery-fixture.py setup)
   python3 docs/runbooks/startup-recovery-fixture.py run "$studio_fixture"
   ```

2. Open Settings, then Studio. Examine the five tabs, connection words and Connect to Studio… button.
   Examine Light and Dark at the usual and narrow widths, then at XL.
   Incorrect: text that is cut, actions that are hidden, tabs that overlap, or a Studio field in the Save scope.
3. Open Connect to Studio. Send an empty field, then invalid text.
   Examine the red field edge, error below the field, and hidden pasted text.
   Incorrect: an empty submit starts a request, invalid text disappears, or the screen shows the pairing code.
4. In Settings Library, set the Music Index endpoint to `https://api.musicindex.org` and save.
   Go to Studio. In Studio, open Connected apps and add a disposable app.
   Paste its pairing text into HitIt. Select Connect.
   Examine Connecting…, unavailable actions, the connected words and the empty-feed instructions.
5. Let HitIt manage the disposable feed in Studio. Select Refresh in HitIt.
   Examine the feed title, live value origin and recorded read time.
   Incorrect: the feed list changes only after leaving Settings.
6. Select Connect Again…. Examine its warning, then cancel it.
   Open it again and confirm. Use a new pairing text.
   During a slow answer, select Cancel. Examine that a late success updates the tab.
7. Select Disconnect…. Examine its destructive style and confirmation. Cancel, then select Disconnect… again and confirm.
   Examine the report in Settings, the status bar and Inbox. Examine its Connected apps instruction.

   Incorrect: the key remains, the app disappears from Studio automatically, or the Inbox has no report.
8. After disconnecting, create an empty file with an unsafe mode:

   ```sh
   mkdir -p "$studio_fixture/config/hitit/studio"
   chmod 0700 "$studio_fixture/config/hitit/studio"
   touch "$studio_fixture/config/hitit/studio/studio.key"
   chmod 0644 "$studio_fixture/config/hitit/studio/studio.key"
   ```

   Select Library, then Studio. Examine the unsafe-key words, file path and chmod command.
   Incorrect: HitIt uses the file or hides its correction command. Disconnect again to remove the empty file.
9. Close HitIt. Remove each disposable app in Studio Connected apps. Remove the disposable feed grant.
   Remove the isolated fixture:

   ```sh
   python3 docs/runbooks/startup-recovery-fixture.py cleanup "$studio_fixture"
   unset studio_fixture
   ```

## Packet d Part 1 Results

Migration 36 removes `live_item_guid` and adds `show_feed_guid` with no
default value. Each event row stays. The Show feed menu stores or clears the
feed GUID.

The row Live item and the sheet All Live Items show the last list read and its
recorded time. Start, End and Delete use the shared confirmation dialog. Each
list read and each write goes to the Studio worker. Each result is a report in
the Inbox. A write report stays after the next list read. **Prepare Live Item…**
and **Edit…** have their typed availability. Part 2 connects them to the edit
sheet.

T1-07, T1-08 and T1-09 pass. The agent did an Xvfb walk with a stub of Studio.
The overlay fit test records 24 faults of the shared dialog and menu at 390 px
and with a long feed name.
[ADR 0097 task 011](adr-0097-task-011-overlay-content-and-window-margins-fit.md#studio-controls-of-adr-0123---2026-12-08)
owns these corrections.

### Operator Visual Check Of Packet d Part 1

These checks are open. Use a desktop session, a Studio account, and a disposable feed with two pending live items.
The feed must let HitIt manage its live items. Use an existing disposable relay event and its token file. No radio host is needed.

The edit sheet is not available in this part. Make the test items in Studio.

1. Compile the desktop binary and create an isolated fixture:

   ```sh
   cargo build --bin hitit
   studio_fixture=$(python3 docs/runbooks/startup-recovery-fixture.py setup)
   python3 docs/runbooks/startup-recovery-fixture.py run "$studio_fixture"
   ```

2. In Settings Library, set the Music Index endpoint to `https://api.musicindex.org` and save.
   In Settings Studio, connect HitIt to Studio. Allow HitIt to manage the disposable feed in Studio, then select Refresh.
3. Open Show, then Live Metadata. Add the existing relay event as a reserved event.
   Select the disposable feed in Show feed. Close and open HitIt with the same fixture.

   Open Show again. Examine the stored feed selection, the Live item row, and the recorded list time.
   Incorrect: a feed change needs navigation, None selects a feed, or an event GUID changes during feed selection.
4. In Studio, give the two pending items the two live values of the disposable event.
   Use the socket.io and musicindex addresses from the event report.
   Select Refresh in HitIt. Examine the item with the earliest start, its title, status and start time.
   Open All Live Items. Examine the two items and their event labels.

   Change one address in Studio, then select Refresh in HitIt.
   Incorrect: the changed item stays current, or its list row does not say "Not for this event".
5. On the remaining pending item, select Start in Studio. Examine the announcement text, then cancel.
   Confirm Start in Studio. Examine Live, the new list time, and the report in Inbox.

   Go to Show, then Live Metadata. Select End in Studio. Examine the end text. Select End in Studio in the confirmation.

   Open All Live Items. Examine Ended and Delete. Cancel one deletion. Open Delete again and select Delete in the confirmation.

   In Inbox, examine the write reports and the list read reports. Select Dismiss reports.

   Incorrect: Cancel changes Studio, an ended item becomes current, or a completed write leaves the mounted list unchanged.
6. Remove the feed grant in Studio. In Settings Studio, select Refresh. Go to Show.
   Examine the refusal on the row and the report with the steps in Studio.

   Allow HitIt to manage the feed again. Refresh Settings Studio, then go to Show.
   Select None. Examine that the Live item row disappears.
7. Examine the menu, row, sheet and confirmations at 390 px and 940 px, in Light, Dark and XL.
   Incorrect: text overlaps, an action disappears, or a status needs color to show its meaning.
8. In HitIt, forget the reserved event. Close HitIt. Remove the disposable live items, feed grant and connected app in Studio.
   Remove the isolated fixture:

   ```sh
   python3 docs/runbooks/startup-recovery-fixture.py cleanup "$studio_fixture"
   unset studio_fixture
   ```


## Packet d Part 2 Results

The edit sheet extends the shared confirmation form with repeated rows and
field error lines. **Prepare Live Item…** uses the defaults of ADR 0123
Decision 7 and sets the two event addresses through the Studio worker. **Edit…**
sends Keep, Clear or Set for each field. **Feed payments** clears the item value
block. The type of each recipient sets the Lightning check, not the `method`
of the block. If an address write fails, the sheet keeps the ID of the created
item, and a retry changes that item.

`Replace` reads the list again and changes only the `pending` and `live` items
with the two old addresses. Each result goes to the Inbox with its recorded
time. T1-10 and T1-11 pass. The agent did an Xvfb walk with a stub of Studio.

### Operator Visual Check Of Packet d Part 2

Use a desktop session, a Studio account, and a disposable feed that grants HitIt access.
Use a disposable relay event and its token file. No radio host is needed.
Replace also needs a disposable created event that the relay reports as Dead.

1. Compile HitIt and open an isolated fixture:

   ```sh
   cargo build --bin hitit
   studio_fixture=$(python3 docs/runbooks/startup-recovery-fixture.py setup)
   python3 docs/runbooks/startup-recovery-fixture.py run "$studio_fixture"
   ```

2. Connect Studio in Settings. Set the Music Index endpoint to `https://api.musicindex.org` in Settings Library.
   In Show, add the disposable reserved event. Select the disposable feed in Show feed.
3. Select Prepare Live Item. Examine the title, next quarter-hour, required marks, fixed event addresses, and Feed payments.

   Remove the title and stream address. Press Save. Each missing field must show its error. HitIt must focus the first missing field.
4. Fill the required fields. Select Payments for this show. Add two recipients with different splits.
   Use a Lightning address and a node address with 66 hexadecimal characters.
   Examine the percentages and short addresses. Remove one recipient, then add it again.
5. Select Save. Examine the pending item and its report in Inbox. Open Edit from the row and from All Live Items.

   Remove the description and image. Select Feed payments. Select Save.
   Examine Studio for the removed fields and item value block.
6. Open Edit. Type a date and time in the local form in Start date and Start time.
   Press Tab after each field. Examine the date, time, time zone, and unchanged show length.

   Type an invalid date or time. Save must show a field error and send nothing.
   Correct the field. Type an End time before Start. Save must show the end time error and send nothing.

   Correct End date and End time. Use Day before, 15 min earlier, 15 min later, and Next day.
   Examine the local start time. Each start change must move the end by the same number of minutes.

   Select No end time, then Add end time. The end must be one hour after the start.
   Use 15 min shorter until 15 minutes remain. The button must then be disabled.

   Use 15 min longer. Select Save. Examine the times in Studio.

   Open Edit. Select Payments for this show.
   Type `abc` in a recipient address. HitIt must send nothing and show an error below that address.
   Correct the address before Save. HitIt must derive the type without a type field.
7. For the disposable Dead created event, use its two addresses from before Replace.
   In Studio, prepare pending, live, and ended items with those addresses.
   Include one item with a different event address. Select Replace in HitIt.
   Examine Studio and Inbox. Only matching pending and live items must show the two new addresses.
8. Do the sheet checks again at 390 px and 1440 px, in each theme.
   Incorrect: hidden Save or Cancel, unreadable errors, editable event addresses, or recipient controls that cannot be reached.
9. Remove the disposable items in Studio. Keep the new relay event unattached so its idle period expires.
   Close HitIt and clean the fixture:

   ```sh
   python3 docs/runbooks/startup-recovery-fixture.py cleanup "$studio_fixture"
   unset studio_fixture
   ```

## Packet e Results

Packet e extends the Show sequences, the Studio view model, the worker dispatch and the shared Show detail panel.
It adds no new base component. Each status result uses the existing Inbox report path.

The Studio start follows the stream connection. A refusal lets the music sequence continue and gives a retry for the same item.
The Studio end follows the service steps in each player path and the end band.
The Show information row reads the current item. Each confirmation names its title.

T1-12, T1-13, readiness and confirmation tests pass. The five mechanical checks are Green.
The agent inspected the confirmations, refusal, retry and Inbox on Xvfb with a Studio stub.
At 390 px, the shared dialog cuts its left edge. ADR 0097 task 011 owns this defect. The operator checks remain open.

## Fixes After The Operator Check

Start and End have local date and time fields, step buttons, and the time zone.
Invalid fields block Save. A start change keeps the show length.

gpui-component 0.6.1 has a calendar date picker and no time control. The sheet uses text fields, because the
calendar is not a HitIt primitive and the shared dialog clips popovers at 390 px (ADR 0097 task 011).
HitIt derives each recipient type from its address and shows invalid addresses at the field.
The value method follows the namespace example (`value-recipient.md`) and Studio ADR 0207 item 46.

A mixture uses `lnaddress`. A block with only node recipients uses `keysend`.
After a refused status change, Show information says "Not sent". Its readiness gate stays the same.
The operator visual checks remain open.

### Operator Visual Check Of Packet e

Use a desktop session, a disposable Studio feed grant, a disposable relay event, and a test stream encoder.
Use a show instance that can stop without damage. The Mixxx check needs Mixxx and its configured encoder.

The HitIt player check needs mpv and a working sound output.
The encoder needs a reachable test stream server.
Use the isolated fixture for each check. Do not select a private instance.

1. Make the desktop binary:

   ```sh
   cargo build --bin hitit
   ```

2. Make an isolated fixture:

   ```sh
   studio_fixture=$(python3 docs/runbooks/startup-recovery-fixture.py setup)
   ```

3. Open the fixture:

   ```sh
   python3 docs/runbooks/startup-recovery-fixture.py run "$studio_fixture"
   ```

4. In Settings Library, set Music Index endpoint to `https://api.musicindex.org` and save.
5. In Settings Audio, select Speakers of this computer (mpv) as the Show player.
6. Make a playlist with a downloaded track through the [playlist workflow](../runbooks/workflows.md#make-and-order-a-playlist).
7. In Show, select Load into Show cue for that playlist.
8. Configure the disposable Studio grant, relay event, show instance and test encoder through Settings and Show.
9. Select the show feed with no current live item. Examine Show information and Prepare Live Item….
   Incorrect: the row says Ready or its action does not open the edit sheet.
10. Prepare a pending live item for the event. Examine the row after the event becomes Live.
   Incorrect: the row stays Not ready or needs navigation to update.
11. Open Go on air. Examine the Studio announcement with the live item title, then cancel.
12. Open a draft of the feed in Studio. Select Go on air in HitIt and confirm.
   Incorrect: the Studio refusal stops the music, hides Try again, or gives no Inbox report.
13. Discard the draft in Studio. Select Try again in Show information.
   Incorrect: a different item starts, the music starts again, or the refusal stays after success.
14. Open End show. Examine the item title, permanent end warning and feed announcement, then select End show.
    Incorrect: the item stays live after success, or a Studio refusal leaves HitIt waiting for the end.
15. Prepare a different item. Let the last cue track finish during a test show without answering the end band.
    Incorrect: the item stays live after the countdown or the Inbox has no status result.
16. Do the start and end checks again with the Mixxx show player.
17. Examine the confirmations and Show information at 1440 px and 390 px, in Light and Dark.
    Incorrect: text is cut, controls overlap, or an action is hidden.
18. End each disposable live item in Studio if a test left it live.
19. Stop each test stream and show service that the test started.
20. Remove the disposable Studio app, feed grant and test items in Studio.
21. Close HitIt.
22. Remove the isolated fixture:

    ```sh
    python3 docs/runbooks/startup-recovery-fixture.py cleanup "$studio_fixture"
    unset studio_fixture
    ```
