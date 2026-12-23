# ADR 0126 Task 003: The Search Tab Backstage

## Status

Implemented - 2026-12-21. Operator visual checks V1 and V2 remain open.

## Goal

The search tab "Labels" becomes "Backstage". It holds each feed row with an
agreed role that is not `artist`: a known role, or a different agreed word
such as `studio`. A feed with `artist` and a different agreed role is in the
tabs Artists and Backstage. The type label of a feed row lists the other
agreed words too. HitIt takes the set and the label from the crate
`musicindex-publisher`, and keeps no copy of that logic.

## Authority

[ADR 0126](../adr/archive/0126-the-music-shell-pages-lists-and-search.md) Decision 4
and Decision 11.2, with the "Changed by" line of 2026-12-21, own each rule of
this task. They apply musicindex ADR 0158 R-AGREED-1, R-AGREED-2 items 1 to 4
and R-AGREED-3 items 6 and 7
(`~/build/musicindex/docs/adr/0158-an-agreed-rel-word-is-a-role.md`). Read
the two documents before you start.

The `rust-dev` skill applies. Write each comment in Simplified Technical
English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and
reports. An implementer makes no architecture decision. If a rule does not
agree with the code, stop and report.

`/tmp` is a RAM disk: put no file of more than 100 MB there, and delete your
temporary files at the end. Do not start the desktop app. Do not change
`src/assets/tokens.json`, `Cargo.toml` or `Cargo.lock`.

A different agent changes the files of ADR 0130 task 002 at the same time. Do
not change `src/node_services.rs`, `src/config.rs`,
`src/view_models/settings.rs`, `src/app.rs`, `src/app/settings.rs`,
`src/app/show.rs`, `src/cli.rs` or `src/broadcast/`. The build can fail in
those files until that agent ends. If it fails there, wait and build again.
Do not correct those errors.

## Recorded Facts

Each fact is from HitIt `f35c395` with the pin change in the working tree,
read on 2026-12-21 by the main session. Line numbers can move.

- `Cargo.toml` now has the dependency `musicindex-publisher` at musicindex-lib
  `7b5fef9`. Its public API:
  - `musicindex_publisher::kind::is_backstage(&PublisherRow) -> bool`. It
    reads only `PublisherRow.agreed_roles`. `PublisherRow` derives `Default`.
  - `musicindex_publisher::roles::agreed_values_label(&[S]) -> RoleLabel`.
    `RoleLabel { text, role: Option<KnownRole>, dot: RowDot }`. The text lists
    the known roles first, then each other word with a capital first letter.
    `dot` is `RowDot::Role(first known role)`, `RowDot::Neutral` for a label
    with only other words, or `RowDot::Feed` for no word.
- The musicindex-lib commits are not on GitHub yet. Run each Cargo command
  with these environment values, so that Cargo reads the local clone:

  ```bash
  export CARGO_NET_GIT_FETCH_WITH_CLI=true GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=url./home/citizen/build/musicindex-lib.insteadOf GIT_CONFIG_VALUE_0=https://github.com/InTheMorning/musicindex-lib
  ```

- `src/view_models/search_results/tabs.rs`: `SearchResultsTab::Labels`, its
  label "Labels" and its noun "labels". Rename the variant to `Backstage`,
  with the label "Backstage" and the noun "Backstage feeds".
- `src/view_models/search_results/rows.rs`: `artist_tab` (near line 448) gives
  one tab for a row. `SearchRowBadge::Roles { words, first: HeaderRole }` and
  `SearchRowBadge::for_feed` (near line 171) make the type label from the
  HitIt function `type_label` of `src/view_models/role_words.rs`.
- `src/view_models/search_results/mod.rs`: `artist_rows_of(tab)` and the
  counts use `SearchResultsTab::Artists | SearchResultsTab::Labels`.
- `src/view_models/artists_everything.rs`: `FeedLinkClass::from_link_facts`
  (near line 170) uses the HitIt `known_roles`. A word that is not known is
  not a role there. That is now false (R-AGREED-1). `IndexArtistClass` reads
  `FeedLinkClass::OtherRoles`.
- `src/ui/shells/search_result_rows.rs`: `tab_id` gives `"labels"`, and the
  badge dot comes from `EntityKind::from_header_role(*first)` (near line 384).
- `src/view_models/search_results/saved_search.rs:101` maps the tab to a saved
  search kind.

## Base components

| Component | Status | Location | Reason |
| --- | --- | --- | --- |
| Backstage set | reuse | `~/build/musicindex-lib/publisher/src/kind.rs` | `is_backstage` decides the tab. |
| Agreed role label and dot | reuse | `~/build/musicindex-lib/publisher/src/roles.rs` | `agreed_values_label` gives the text and the dot. |
| Feed link class | extend | `src/view_models/artists_everything.rs` | `OtherRoles` must also hold a feed with only other agreed words. |
| Search tab model | extend | `src/view_models/search_results/tabs.rs` | Rename the tab. |
| Row badge dot | extend | `src/ui/shells/search_result_rows.rs` | Add the neutral dot. |

## Steps

1. `FeedLinkClass::from_link_facts`: a feed whose agreed words hold no
   `artist` and are not empty is `OtherRoles`, also when no word is a known
   role. Let `OtherRoles` carry the `RoleLabel` of `agreed_values_label`, or
   the data that the badge needs. Do not write a second copy of the word
   split or of the label text.
2. Replace `artist_tab` with a membership test. A row is in Backstage when
   `is_backstage` is true for its agreed roles. A row is in Artists when it is
   not `OtherRoles`. A name row is in Artists only. The tab All shows a row
   one time: in Artists when it is in Artists, else in Backstage. The row id
   parse for Backstage is the parse for Artists.
   The `ArtistResultDisplay` must keep the agreed roles of a feed row, or a
   flag from `is_backstage`, so that the test can run.
3. Rename `Labels` to `Backstage` in each file. The shell element id is
   `"backstage"`.
4. The badge of an `OtherRoles` row uses the `RoleLabel` text. Its dot is the
   color of the first known role. With no known role, the dot is the neutral
   color: the muted text color of the theme, from a named token that exists.
   Add no new color and no raw literal (musicindex ADR 0158 R-AGREED-2 item 3).
5. Correct the tests that name `Labels`, and add the tests below.

## Acceptance criteria

Mechanical:

1. A view model test: a feed row with `agreed_roles: ["studio"]` is in the
   tab Backstage and not in Artists. Its badge text is "Studio" with the
   neutral dot.
2. A test: a row with `agreed_roles: ["artist", "label"]` is in Artists and in
   Backstage. The tab All has it one time. The counts of the two tabs each
   count it.
3. A test: `agreed_roles: ["host", "label", "studio"]` gives the badge text
   "Label · Host · Studio" with the dot of `label`. Each value is one role, and
   a role can hold a space (Stophammer ADR 0126 item 14). A test:
   `agreed_roles: ["record label", "zine"]` gives "Record label · Zine" with the
   neutral dot.
4. A test: `SearchResultsTab::ALL` gives the labels All, Releases, Tracks,
   Artists and Backstage, in this sequence.
5. A search of `src/` finds no `SearchResultsTab::Labels` and no `"Labels"`
   tab label.
6. The gate is Green: `cargo build`, `cargo test`,
   `cargo clippy --all-targets -- -D warnings` and `cargo fmt -- --check`,
   each with the environment values above.

Visual (operator, open until a person checks):

- V1. Search for "Phafe". The tab row shows "Backstage", and Backstage lists
  Phafe Studio with the word "Studio" and a filled gray dot.
- V2. Search for "Ph@fe". The row shows "Label · Host · Studio".

## Open Points

1. Decision 11.3 (the "As <roles>" sections) and the header of a feed page
   still show only the known roles. musicindex ADR 0158 R-AGREED-2 item 6
   wants the other words there too. A subsequent task applies it. The
   orchestrator decides when.

## Report

Give the changed files, the form of `OtherRoles` that you selected, and the
output of the four gate commands.

## Operator Visual Check

The check needs a desktop session and access to MusicIndex search.

1. Set the Cargo environment values from Recorded Facts.
2. Use these commands in the repository directory.

   ```bash
   cargo build --locked --bin hitit &&
   hitit_backstage_check=$(mktemp -d) &&
     XDG_CONFIG_HOME="$hitit_backstage_check/config" \
     XDG_DATA_HOME="$hitit_backstage_check/data" \
     XDG_CACHE_HOME="$hitit_backstage_check/cache" target/debug/hitit
   ```

3. Search for "Phafe" in the toolbar. Make sure the tab label is "Backstage".
4. Open Backstage. For V1, make sure Phafe Studio shows "Studio" with a filled gray dot.
5. Search for "Ph@fe" in the toolbar. Open Backstage.
6. For V2, make sure the Ph@fe row shows "Label · Host · Studio".
7. Close HitIt. Remove the directory for this check.

   ```bash
   rm -r -- "$hitit_backstage_check"
   ```
