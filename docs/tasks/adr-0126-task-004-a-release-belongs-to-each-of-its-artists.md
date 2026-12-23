# ADR 0126 Task 004: A Release Belongs To Each Of Its Artists

## Status

Implemented - 2026-12-22. Operator visual checks V1 and V2 remain open.

## Goal

A release with two or more artist pages belongs to each of these artists. HitIt selects no first artist and no main artist.

## Authority

[ADR 0126](../adr/archive/0126-the-music-shell-pages-lists-and-search.md) Decisions 8, 9.1, 10, 11.5 and 11.6, which apply musicindex ADR 0057 R-ARTIST-2. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports. `/tmp` is a RAM disk: put no file of more than 100 MB there, and delete your temporary files at the end. Before each Cargo command, run `. /tmp/claude-1000/s/475123854851/scratchpad/env.sh` in the same shell, and use `--offline --locked`. Do not change `Cargo.toml` or `Cargo.lock`. Do not run the app.

## Recorded Facts

The main session read these facts on 2026-12-22.

- `select_artist_feed` in `src/view_models/named_feeds.rs` gives the first agreed `artist` feed, else the confirmed primary feed. It also takes a primary feed with `role_agreement` `conflict`, which is a defect: a link that disagrees does not count.
- `ArtistIdentity::resolve` (`src/view_models/artist_identity.rs`) gives one identity from that feed, else the name level.
- Users of the one identity:
  - `src/view_models/library.rs`: `AlbumNode::artist_identity` (near line 6993), `tree_name_feed_matches` (2700), `artists_sections` (5229), `name_level_members_by_key` (5291), `search_lookup` (5333), `other_identity_feed_guids` (5393) and `window_facts` (6758).
  - `src/view_models/singles_group.rs`: `library_singles_grouped` (407), `library_single_artist_feeds` (441), `index_release_identity` (460), `index_single_artist_feed` and `single_page_feed_to_read` (927).
  - `src/view_models/window_groups.rs`: near line 793.
  - `src/view_models/entity_detail.rs`: `name_links` (1051) and `named_feed_rows` (1088). `src/view_models/track_detail.rs`: `name_links` (486).
- A named feed of HitIt has a title and no `itunes:author`. The crate function `musicindex_publisher::release_artist` needs the author, so HitIt cannot use it now. `musicindex_publisher::names::{publisher_names, credit_match}` give the name match.

## Change

1. Replace `select_artist_feed` and `ArtistFeed` with one function `artist_pages(feeds, credit)` in `named_feeds.rs`. It gives a list of artist pages in the sequence of the feeds. Each page has the index of the feed and its kind, `Stated` or `FromRelease`:
   - `Stated`: `role_agreement` is `both`, and the role set contains `artist`.
   - `FromRelease`: the link is confirmed, `role_agreement` is not `both` and not `conflict`, and `credit_match(credit, publisher_names(title, None, None))` gives a match.
   - When the list is empty, the primary feed is `FromRelease` if its link is confirmed and its `role_agreement` is not `both` and not `conflict`.
   - Each feed GUID shows one time.
2. Replace `ArtistIdentity::resolve` with a function that gives each identity of a release: one `Publisher` for each artist page, else one `Name`. Add one function that gives the group identity: `Some` when the release has exactly one identity, else `None`. Do not keep a function that gives the first page.
3. Artists list, name matches, search lookup, and the feeds that page 1 reads: use each identity. An album with two artist pages counts in the row of each artist. A name matches a feed only through an album with exactly one artist page. If not, the credit "A & B" becomes a name of the two feeds.
4. Singles groups and window groups, Library and Music Index: use the group identity. A single with no group identity joins no group and shows as its own row, one time. A single page of such a release has no link to a singles group and reads no feed for one.
5. Release page:
   - One artist page: as now. The credit links to it, with the note for `FromRelease`.
   - No artist page: as now, the name level.
   - Two or more artist pages: the credit is text with no link. `named_feed_rows` gives one row "Artist" for each artist page, first and in the RSS sequence. A row of the kind `FromRelease` has the detail "role from the release". Each row opens the page of its feed.
   - Each other named feed keeps its row.
   - Examine how the header draws the credit when no name link exists. The credit must stay visible.
6. Track page: one link for each artist page, in the RSS sequence.
7. Correct each comment that gives the rule of one artist feed.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Named feeds | extend | src/view_models/named_feeds.rs | It owns the read of the named feeds. |
| Artist identity | extend | src/view_models/artist_identity.rs | It owns the identity of a release. |
| Library lists | extend | src/view_models/library.rs | The lists take each identity. |
| Singles groups | extend | src/view_models/singles_group.rs | The groups take the group identity. |
| Window groups | extend | src/view_models/window_groups.rs | The groups take the group identity. |
| Release page names | extend | src/view_models/entity_detail.rs | It gives the links and the rows of the named feeds. |
| Track page names | extend | src/view_models/track_detail.rs | It gives the links of the track page. |
| Credit match | reuse | src/view_models/named_feeds.rs | The crate `musicindex-publisher` gives `credit_match` and `publisher_names`. |

## Mechanical Criteria

1. Two agreed `artist` feeds give two `Stated` pages, in the RSS sequence.
2. A stated page and a confirmed feed with no agreed role whose title agrees with the credit give two pages.
3. A primary feed with `conflict` gives no page. Two confirmed feeds with no agreed role and with no title match give only the primary feed.
4. The Artists list shows an album with two artist pages in the count of each artist, and in no name row.
5. The credit "A & B" of an album with two artist pages is not a matched name of a feed.
6. A single with two artist pages joins no singles group and no window group, and the Releases list shows it one time.
7. The release page view model gives no credit link and two "Artist" rows for two artist pages. For one page, the result is the same as before.
8. The track page view model gives one link for each artist page.
9. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass. A test that proves the rule "the first feed" changes to the new rule. Name each changed test in the report.

## Visual Criteria

- V1: A release with two artist pages shows its credit as text and one "Artist" row for each artist.
- V2: The Artists list shows the release in the count of each of the two artists.

## Regression Tests

- `adr_0126_artist_pages_keep_each_stated_feed_in_rss_sequence`
- `adr_0126_artist_pages_include_a_confirmed_credit_match`
- `adr_0126_artist_pages_use_only_the_eligible_primary_feed_as_fallback`
- `adr_0126_artist_pages_exclude_an_agreed_non_artist_role`
- `adr_0126_artist_pages_are_empty_without_named_feeds`
- `adr_0126_artist_identity_groups_one_feed_or_one_name`
- `adr_0126_artist_identity_keeps_each_page_and_gives_no_group`
- `adr_0084_name_level_r17_02_name_identity_uses_the_key`
- `adr_0126_artists_count_the_release_under_each_artist_page`
- `adr_0126_library_single_with_two_artist_pages_stays_one_release_row`
- `adr_0084_index_singles_r26_04_identity_of_index_rows`
- `adr_0084_index_singles_r26_05_a_label_at_rank_2_makes_no_group`
- `adr_0126_index_single_with_two_artist_pages_joins_no_singles_group`
- `adr_0126_index_single_with_two_artist_pages_stays_outside_windows`
- `release_hero_vm_projects_header_display_contract`
- `adr_0126_release_keeps_the_credit_and_lists_each_artist_page`
- `adr_0126_track_name_links_open_the_album_and_each_artist_page`
- `adr_0085_named_feeds_track_name_link_shows_unverified_artist_note`

## Operator Visual Check

Use a Library release with two artist pages. Use a release that is the only Library release for each artist.

1. Close HitIt. Use these commands in a terminal in the desktop session.

   ```bash
   cd ~/build/HitIt
   cargo build --offline --locked --bin hitit
   target/debug/hitit
   ```

2. Open Releases. Select In Library. Open the release.
3. For V1, make sure the credit below the title is plain text. Make sure two Artist rows follow in RSS sequence. Open each row. Make sure it opens the artist page that the row names. A missing row or a credit link fails this check.
4. For V2, open Artists. Select In Library. Make sure each artist row shows one release. A row for the combined credit fails this check.
5. Close HitIt.
