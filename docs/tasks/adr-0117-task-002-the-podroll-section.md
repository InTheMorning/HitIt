# ADR 0117 Task 002: The Podroll Section

Status: Implemented - operator visual checks open, 2026-11-26.

## Goal

A release page and an artist feed page show the podroll of the feed as one section with the title "Recommended music". The podroll comes from the Stophammer API. A click on a row opens the release page of the recommended feed. The artist feed page header also shows the funding links of its feed.

## Authority

- [ADR 0117](../adr/0117-funding-links-and-the-podroll.md) Decision 5 and Decision 6 own this task. Decision 6 closes Open Points 2 and 3.
- Stophammer ADR 0107 owns the API field. The orchestrator gave it on 2026-11-26.
- The `rust-dev` skill applies to each Rust change. The STE skill at `/home/citizen/.agents/skills/asd-ste100/SKILL.md` applies to each code comment.

## Recorded Facts

A ChatGPT search found these facts at HitIt `986c5b9` on 2026-11-26. The main session examined each item marked "examined".

- The API field: `GET /v1/feeds/{guid}?include=podroll` gives `podroll`, a list in position sequence. Each entry has `position`, `medium`, `remote_feed_guid`, `remote_feed_url`, `remote_feed_title`, `remote_feed_image_url` and `remote_release_artist`. The last three are null when the node does not hold the named feed. A podroll entry is not in `remote_items`.
- Stophammer release 0.23.0 holds the field. On 2026-11-26, that release is not in production.
- The production API ignores an include value that it does not know. `include=source_links,podroll` gives status 200 on 2026-11-26. Examined.
- `api::Feed` (`src/api.rs:269`) derives `Default`. Its field `source_links` is at `:335`. Each test literal of `api::Feed` uses `..Default::default()`.
- `FEED_FULL` (`src/application/request_profiles.rs:83`) is the include of the Index release page read, of the artist feed page read and of the Library feed read by feed GUID. Examined.
- The Index release page: `FetchIndexFeedDetail` is sent at `src/app/search_dispatch.rs:1139`. `IndexFeedDetailState::Loaded` is stored at `:1165`. `ReleasePageFacts` (`src/view_models/release_page.rs:103`) is built at `src/app/search_dispatch.rs:1459`. Its page view model is built at `src/view_models/release_page.rs:1126`. The shell is `src/ui/shells/release_page.rs:80`.
- The Library release page: `LibraryReleaseFacts` (`src/view_models/detail_selection.rs:167`). It reads the Index feed by feed GUID at `src/library/app_impl.rs:2762` and `:2894`, through `src/application/queries/library.rs:708` with `FEED_FULL`.
- The artist feed page: `src/application/queries/feed.rs:312` projects the feed into `PublisherPageFacts` (`src/view_models/publisher_page.rs:115`). The request is at `src/application/queries/feed.rs:269`. `PublisherPageVm` is at `src/view_models/publisher_page.rs:600`. The shell is `src/ui/shells/publisher.rs:68`. The header link out is built at `src/ui/shells/publisher.rs:136`. The facts do not carry `source_links`.
- To open a release by feed GUID: `open_index_feed_detail_from_music` (`src/app/search_dispatch.rs:845`), reached from `OpenIndexFeedDetail` (`src/app.rs:511`).
- `src/ui/composites/release_section_list.rs:177` draws a release row with an image, a title and a second line. `:293` gives its typed open action. It takes `PublisherPageAlbumVm` rows.
- HitIt has no `IngestFeedData` literal. The stophammer-parser bump of commit `84d162a` is not necessary for this task.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| API feed type | extend | `src/api.rs` | `Feed` gets `podroll`, with a new type `PodrollEntry`. |
| Feed include profile | extend | `src/application/request_profiles.rs` | `FEED_FULL` gets `podroll`. |
| Release page facts | extend | `src/view_models/release_page.rs` | The facts and the page view model get the podroll rows. |
| Artist feed page facts | extend | `src/view_models/publisher_page.rs` | The facts get the podroll rows and the funding links. |
| Funding link facts | reuse | `src/views.rs` | `funding_links_from_facts` and `FundingLink` of task 001. |
| Header link out | reuse | `src/view_models/entity_detail.rs` | `funding_link_display` and `IdentityActionDisplayKind::Funding` of task 001. |
| Release row list | extend | `src/ui/composites/release_section_list.rs` | The podroll rows use the same row. Extend the row input. Do not copy the row. |
| Open release by GUID | reuse | `src/app/search_dispatch.rs` | `open_index_feed_detail_from_music` opens the release page. |

## Required Changes

1. **The API type.** Add `pub struct PodrollEntry` in `src/api.rs` with the seven fields of the API. Each field is an `Option`, with `#[serde(default)]`. Add `pub podroll: Option<Vec<PodrollEntry>>` to `Feed`, with `#[serde(default)]`.
2. **The include.** Add `podroll` at the end of `FEED_FULL`. Change no other profile.
3. **The rows.** Add one pure function in the view model layer, `podroll_rows(entries: &[api::PodrollEntry]) -> Vec<PodrollRowVm>`:
   - Sort by `position`. An entry with no position goes last, in its API sequence.
   - Skip an entry that has no `remote_feed_guid` and no `remote_feed_url`.
   - A feed GUID that is in the list is skipped.
   - The title is `remote_feed_title`. With no title, the title is the host name of `remote_feed_url`, with the host rule of task 001 (`funding_link_host`). With no URL, the title is the feed GUID.
   - The second line is `remote_release_artist`, or no second line.
   - The image is `remote_feed_image_url`.
   - The open target is the feed GUID only when `remote_feed_title` is present. A row of a feed that the node does not hold has no open target and no click.
   - Each `medium` shows. The row does not show the medium.
4. **The release page.** `ReleasePageFacts` gets the podroll rows from the `api::Feed` of the page: the Index read, or the Library read by feed GUID. The page view model gives a section with the title "Recommended music" after each other section, at the end of the page. With no rows, the page has no section.
5. **The artist feed page.** `PublisherPageFacts` gets the podroll rows and the funding links of the feed (`funding_links_from_facts` on the `source_links` of the feed). The page shows the section "Recommended music" at the end of the page, as in item 4. The header shows the funding links as link outs before the musicindex.org link, with the text, the tooltip and the accessibility label of task 001.
6. **The row.** Extend `release_section_list.rs` so that it draws a podroll row with the same row layout. A row with an open target opens the release page with `open_index_feed_detail_from_music` or with the action that leads to it. A row with no open target shows the same text, with no hover and no click.

## Review

Two ChatGPT runs made the change. The main session examined the diff on 2026-11-26.

- The first run, at effort `medium`, stopped after M1 to M4. The second run, at effort `high`, did the rest.
- The main session corrected one defect: the artist feed page header omitted the musicindex.org link when the feed has no Index URL. It now shows the link text for a feed that is not in the Index, as before.
- Operator choice, made by the main session on 2026-11-26: the Library release page shows no podroll (ADR 0117 Decision 6, Open Point 2). Its facts come from the Library database, and this task has no migration.
- Operator choice, made by the main session on 2026-11-26: `tests/architecture_tests.rs` gets `CONTRACT_FIELDS_WITHOUT_A_SCHEMA` for the field `podroll`, and `PodrollEntry` goes in `CONTRACT_TYPES_WITHOUT_A_FIELD_CHECK`. The stored contract is from Stophammer 0.21.0 (ADR 0117 Open Point 3).

## Do Not Change

- No read of the podroll from RSS.
- No change of the release list rows of the artist feed page.
- No new crate dependency. No change of the stophammer-parser pin.
- No database migration. The Library does not store the podroll.
- No new shown word. The section title is "Recommended music" (musicindex ADR 0087 R-WORD-12, musicindex commit `6287492`).
- No `git commit`, `git add`, `git stash` or `git checkout`. The main session reviews the diff and commits.

## Acceptance Criteria

Mechanical. Each criterion needs a test with `adr_0117_task_002` in its name:

- M1: a test of `src/api.rs` proves that a feed JSON with `podroll` deserializes each field, and that a feed JSON with no `podroll` gives `None`.
- M2: a test proves that `FEED_FULL` names `podroll`.
- M3: a test of `podroll_rows` proves the position sequence, the skip of an entry with no GUID and no URL, one row for a repeated GUID, the host name title for an entry with no title, and no open target for an entry with no title.
- M4: a test proves that the release page view model gives a section "Recommended music" with the rows when the feed has a podroll, and no section with an empty podroll.
- M5: a test proves that the artist feed page view model gives the section "Recommended music" and the funding header actions, in the sequence funding links, then musicindex.org.
- M6: `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --lib` and `cargo test --test architecture_tests` pass.

Visual, for the operator, in Dark and Light. These wait for Stophammer 0.23.0 in production:

- V1: a release page with a podroll shows the section "Recommended music" at the end of the page, with one row for each recommended feed.
- V2: a click on a row opens the release page of that feed. A row of a feed that the Index does not hold has no click.
- V3: an artist feed page with a podroll shows the section "Recommended music" at the end of the page, and its header shows its funding links.
