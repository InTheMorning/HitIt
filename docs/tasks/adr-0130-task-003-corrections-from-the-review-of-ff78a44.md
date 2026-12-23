# ADR 0130 Task 003: Corrections From The Review Of ff78a44

## Status

Implemented - 2026-12-21.

## Owner

- [ADR 0130](../adr/0130-the-node-address-gives-the-service-bases.md)
  Decision 3 item 4, for corrections 1 and 2.
- [ADR 0126](../adr/archive/0126-the-music-shell-pages-lists-and-search.md)
  Decisions 4 and 11.2, for corrections 3, 4 and 5.

## Goal

An independent review of commit `ff78a44` found defects. Correct the five
defects below. Add a test for each of corrections 1 to 4.

## Rules For The Delegate

- Do not commit. Leave the change in the working tree and report it.
- Write each comment and each document line in Simplified Technical English.
  The skill is `/home/citizen/.agents/skills/asd-ste100/SKILL.md`.
- Do not change `docs/adr/`, `AGENTS.md` or `src/assets/tokens.json`.
- Do not stage, change or delete `.mcp.json` or a folder `.claude/`.
- `/tmp` is a RAM disk. Put no file of more than 100 MB there. Use `target/`
  for build output. Delete each temporary file that you make.
- Do not read or change other repositories, except the crate sources that
  Cargo has in its registry and git folders.
- If a correction needs an architecture decision, stop and report.

## Corrections

### 1. Studio pairing gives the relay origin

Recorded facts:

- `src/broadcast/studio.rs`: `StudioCommand::Pair` has the field
  `index_base: config::MusicIndexEndpoint` (near line 105). `execute` gives
  it to `pairing_live_value_origin` (near lines 284 to 292).
- `src/view_models/show/studio.rs` `begin_pairing` (near line 274) takes
  `index_base` and makes the command.
- `src/app/studio_settings.rs` `connect_studio` (near line 309) passes
  `self.musicindex_endpoint`.
- The event addresses use `event.endpoint`
  (`src/view_models/show/studio_edit.rs` `event_values`). Create stores the
  relay base in `event.endpoint` (`src/app/show.rs`, the registry takes
  `self.relay_base`).
- Studio refuses a live value address that is not on the paired origin.
- The app has `relay_base: config::ConfigField<String>` (`src/app.rs` near
  line 268).

Change:

- Rename the field and the parameters to `relay_base`, with the type
  `config::ConfigField<String>`. `connect_studio` passes
  `self.relay_base.clone()`.
- `pairing_live_value_origin` gets the relay base. Change its messages to
  name the relay base: "HitIt could not read the relay base.", "The relay
  base is invalid." and "Studio requires an HTTPS relay base."
- Update each test that makes `StudioCommand::Pair`
  (`src/broadcast/studio.rs`, `src/runtime/studio_live_items.rs`).

Test: a unit test in `src/broadcast/studio.rs` with the index base
`https://index.example` and the relay base `https://relay.example`. The
origin that pairing gives is `https://relay.example`. Use
`pairing_live_value_origin`, or a seam at the same level, so that the test
needs no network. Also show that `live_value_uri` of an event with the
endpoint `https://relay.example` has that origin.

### 2. `hitit liveitem latest` uses the endpoint of a stored event

Recorded facts:

- `src/cli.rs` `print_liveitem_latest` (near line 296) uses
  `configured_relay_client`, which gives the relay base when the caller gives
  no `--endpoint`.
- `check_broadcast_event` (near line 400) uses `event.endpoint` of the
  stored event. After a change of the relay base, the two commands ask
  different hosts for one event.

Change: in `print_liveitem_latest`, the order of the base is: the option
`--endpoint`, then `event.endpoint` of a stored broadcast event with this
event id (`db::broadcast_event_by_event_id`), then the relay base. If the
database cannot open, use the relay base.

Test: a CLI test with a stored event whose endpoint is a local test server,
and a config whose relay base is a different address. The command asks the
server of the stored event. Use the test seams that the tests in
`src/cli.rs` already use.

### 3. The publisher rows have their own partial flag

Recorded facts:

- `src/application/queries/search.rs` `fetch_index_feed_page_result_rows`
  (near line 643) sends one `type=publisher` request with no cursor. It
  discards `response.pagination.has_more`.
- `rows.feed_rows_partial` (near line 557) comes from the `type=feed`
  request only.
- `src/view_models/search_results/mod.rs` `has_more_of` (near line 834)
  gives `self.feed_rows_partial` for Artists and Backstage. Thus a
  Backstage count shows no "+" when the publisher response had more pages,
  and it shows "+" when only the feed response had more pages.

Change:

- `fetch_index_feed_page_result_rows` also gives `has_more` of its response.
- Add `publisher_rows_partial: bool` to `IndexSearchResultRows`
  (`src/view_models/search_results/index_detail.rs`) and to the page view
  model. It is `true` when the publisher response gave `has_more`, or when
  the publisher request failed and a different request passed. Use the same
  rule that `feed_rows_partial` uses for a failed feed request.
- `has_more_of(Backstage)` gives `publisher_rows_partial`.
- `has_more_of(Artists)` gives `feed_rows_partial || publisher_rows_partial`,
  because the artist rows come from the feed rows, the track rows and the
  publisher rows.
- Do not change `release_rows_complete` and the Releases tab.
- Do not add a request for a subsequent publisher page.

Tests:

- A query test with a publisher response that gives `has_more: true`: the
  rows have `publisher_rows_partial` true and `feed_rows_partial` false.
- A view model test: with `publisher_rows_partial` true and one Backstage
  row, the count text of Backstage is "1+". With `feed_rows_partial` true
  only, the count text of Backstage has no "+".

### 4. A merged Backstage row does not say "artist page"

Recorded facts:

- `src/view_models/search_results/results.rs` `artist_feed_result_display`
  (near line 394) gives a Library row the label "Open the artist page
  <title>".
- `adopt_missing_thumbnail_href` (near line 75) copies the link class of
  the Index row into the Library row. When the copied class is
  `FeedLinkClass::OtherRoles`, the row is a Backstage row with no role
  `artist`, but its label still says "artist page".

Change: when the row takes the class `OtherRoles` from the merged row, set
`a11y_label` to `format!("Open the feed page {}", self.label)`. A row that
takes the class `Artist` keeps its label.

Test: a merged Library row and Index row of one feed GUID with the agreed
role `studio`. The accessibility label of the row view model starts with
"Open the feed page" and ends with the badge word "Studio".

### 5. Delete the dead arm of `SearchRowBadge::for_feed`

`src/view_models/search_results/rows.rs` `for_feed` (near line 161) has the
arm `Some(FeedLinkClass::UnverifiedArtist) => Self::Artist`. Its only caller,
`artist_row_vm`, gives no badge to an inferred row before it calls
`for_feed`. Confirm that no other caller exists. Then delete the arm. The
last arm becomes `_ => Self::Feed`. No new test.

## Base components

| Component | Status | Location | Reason |
| --- | --- | --- | --- |
| Studio pairing command | extend | `src/broadcast/studio.rs` | The command takes the relay base in place of the index base. |
| Live value address | reuse | `src/broadcast/live_value.rs` | `live_value_uri` gives the address that the origin comes from. |
| Stored broadcast events | reuse | `src/db.rs` | `broadcast_event_by_event_id` gives `event.endpoint`. |
| Index search rows | extend | `src/view_models/search_results/index_detail.rs` | Add one partial flag for the publisher rows. |
| Search row merge | extend | `src/view_models/search_results/results.rs` | The merge also corrects the accessibility label. |

## Acceptance criteria

Mechanical:

1. The test of correction 1 passes: pairing gives the relay origin when the
   index host and the relay host differ.
2. The test of correction 2 passes: `liveitem latest` asks the endpoint of
   the stored event.
3. The tests of correction 3 pass at the query layer and at the view model.
4. The test of correction 4 passes at the row view model.
5. `grep -n "UnverifiedArtist" src/view_models/search_results/rows.rs` gives
   only the line of `artist_row_vm`.
6. The gate is Green: `cargo build --locked`, `cargo test --locked`,
   `cargo clippy --locked --all-targets -- -D warnings` and
   `cargo fmt -- --check`.

Visual: none.

## Report

Give the changed files, the name of each new test and the output of the four
gate commands. Say if a correction needed a change that this file does not
describe.
