# ADR 0085: Artists By Confirmation, And No Publisher Word

## Status

Superseded by ADR 0098 - 2026-11-14. [ADR 0098](0098-the-music-shell-pages-lists-and-search.md) restates each live rule, and its item map gives the new place of each item. Accepted - 2026-10-18. The operator asked for this decision, answered its open questions and accepted it on 2026-10-18.
Implementation partial: ADR 0082 task 003 and ADR 0084 task 008 built Decisions 1 to 7. The operator passed their checks on 2026-10-18. The name level of Decision 2 waits for ADR 0084 packet 017.

- Changes: [ADR 0084](0084-music-column-browser.md), Decision 7.

- Revised: 2026-10-18: the operator passed ADR 0082 packet 002 V3 with Sir Libre Records and found "Publisher of" over a role caption unclear. Decision 3 now gives one section for each relation, with "As <roles>" for a role other than artist, and one "Role not confirmed" section.

Amended 2026-10-18 again: the operator decided the frame title of a feed page. Decision 7 gives it. It reserves "Publisher" for a feed that is definitely not an artist, which is the one exception to Decision 1.
The operator also accepted the read of Decision 6 for a primary named feed with an agreed role without `artist`. Decision 6 now states it.

- Revised: 2026-10-18 a third time: the operator decided that "Unverified artist" needs a confirmed link, as Stophammer ADR 0071 counts `first_named_count`. Decisions 2 and 6 now state it.
  An album can name any feed, so a link that only the album states does not make the feed an artist.

- Changed by: musicindex ADR 0033 R-WORD-3 items 1 and 6, 2026-10-27. Decision 7 gives the type label of that rule. One stated role gives its word. Two or more roles give "Publisher". A side that states `artist` gives "Artist".

- Changed by: musicindex ADR 0033, 2026-10-27. Decision 1 and the Invariants line cite that record for the word rules of a publisher feed. Decision 7 keeps its test for a feed that is definitely not an artist. Its frame title constant is also the label of the Publisher badge (ADR 0033 R-WORD-3 item 3).

The header badge of a feed page follows R-WORD-3. A role that the two sides agree on has a filled dot. An inferred role, or a role that one side gives, has a hollow dot. A feed with no role has a hollow dot, with the word "Publisher" or "Feed" of Decision 7.

- Changed by: musicindex ADR 0037 R-WORD-7, 2026-11-05, by operator decision. Decision 7 lists each stated role and gives no "Publisher" label for two or more roles. [Task 001](../../tasks/adr-0085-task-001-type-label-of-known-roles.md) implements this on 2026-11-14.

- Changed by: [musicindex ADR 0066](../../../../musicindex/docs/archive/adr/0066-a-role-word-that-is-not-known-is-ignored.md), 2026-11-14, by operator decision. A type label and its dot use only the eight known roles of musicindex ADR 0036 R-ROLE-1 item 1. They ignore each other role word, and the compare ignores capital letters (R-ROLE-3).
  A feed with only unknown role words has no role (R-ROLE-4). The one dot has the color and the fill of the first role in the R-ROLE-1 sequence (musicindex ADR 0066 R-WORD-8). Inspect sources shows each role word as RSS text (R-ROLE-5). Task 001 implements this on 2026-11-14.

- Changed by: musicindex ADR 0066 R-ROLE-6 (commit `06f5fde`), 2026-11-14, an advisory decision of the orchestrator. Each interface text that names the roles of a feed uses only the known roles, in the R-ROLE-1 sequence. The "Roles" fact joins them with ", ", and the "As <roles>" heading of Decision 3 joins them with "and". A text that only lists the roles does not show when no known role stays.
  A text that tells what one source states, such as the line of a "Role not confirmed" row, shows an unknown word as RSS text in the form `rel="…"` (R-ROLE-5 items 3 and 4, musicindex commit `b998344`). The `releases give rel="…"` text of "Shares releases with" is RSS text and keeps each word.

- Changed by: musicindex ADR 0057 R-ARTIST-1, 2026-11-08, by operator decision. Each artist list shows three groups: the stated artists, the inferred artists, and the artist names with no feed.
  These lists are the Artists list in each scope, its tiles and the Artists tab of the search results. Each group has a heading that gives its type.
  The shared rule replaces the rejected alternative "Two sections in the Artists list". The rows show no level word.

In the scope All, each group loads its own pages of 200 rows, and the stated group sends `stated_rel=artist`. The inferred group and the names group show 20 rows and a "Show more" button, as musicindex ADR 0057 R-SITE-15 gives. This replaces the "Load more" row of ADR 0084 packet 016 decision D7 for the Artists list.

One part of R-SITE-15 is not applied. The heading of a capped group gives its count only after each row of the group is loaded.
The tests that name ADR 0057 in `src/view_models/artist_groups.rs` and `src/application/queries/name_lists.rs` check the group sequence and the page of each group. The visual check is open.

Built 2026-10-21: [ADR 0084 packet 017](../../tasks/adr-0084-task-017-name-level-artist-page.md) builds the name level page with the level word "Name only". Its visual check is open.

It supersedes [ADR 0082](../0082-publisher-roles-belong-to-each-album-link.md) Decisions 1, 2, 3 and 6.
ADR 0082 Decisions 4 and 5 stay.
It amends [ADR 0084](0084-music-column-browser.md) Decision 7: the publisher level becomes the feed level, and Decisions 5 and 6 of this ADR replace the "Publisher" link of the release page.

## Context

ADR 0077 keys an artist page on the feed GUID that an album names with `podcast:remoteItem medium="publisher"`. ADR 0082 groups the albums of that feed by `album_names_as` and by the agreement of the `rel` role of each link.

On 2026-10-18 the operator inspected ADR 0082 packet 002 on the HeyCitizen page. The operator found three problems:

- The word "publisher" has more than one meaning. A curator can read it as a record label, a podcast host or a company. The interface must not show it as the name of a feed.
- A small number of feeds state `rel`. On 2026-10-02 the MusicIndex site counted 6 feeds with a stated `rel` ([site ADR 0011](../../../../musicindex/docs/archive/adr/0011-search-site-reads-rel-as-pr-793-gives.md)). Thus almost all pages show "Role not stated", and the role structure is mostly empty.
- A "Publisher of" group with a role caption and a role line on each row states one fact three times.

The operator wants the interface to show artists, confirmed and unverified, until more feeds state `rel`. Labels and other roles appear when feeds state them.

[ADR 0075](../0075-metadata-ownership-and-completeness.md) Decision I stays: the app never derives a role from a count or a name match.

An album can name more than one feed. The orchestrator recorded these facts on 2026-10-18:

- Podcast-namespace PR #793, open on 2026-10-02, puts one `remoteItem` for each party in `<podcast:publisher>`, the primary party first. Example 2 of `../stophammer/docs/publisher-links-guide.md` names an artist feed and a label feed.
- Stophammer ADR 0069 §1a makes each item in `<podcast:publisher>` a publisher link, with `album_names_as` `publisher`.
- The Stophammer parser gives each channel `remoteItem` its document position (`extract_feed_remote_items` in `stophammer-parser/src/engine.rs`). The counter also counts other channel items, so the numbers keep the sequence but can have gaps.
- MusicIndex gives that sequence in `remote_items[].position`, with `source` `podcast_publisher`. Stophammer itself uses the lowest position as the primary party for `publisher_feed_title`.
- A MusicIndex publisher row has no position. v4vmm decodes `remote_items` with `position`, but it does not store the position of a named feed.
- v4vmm selects one named feed with `owned_publisher_feed_guid` in `src/db/publisher_relationships.rs`. It takes the most recent `observed_at`, so with two named feeds the result does not follow the RSS.

## Decision

### 1. The Interface Does Not Name A Feed "Publisher"

musicindex ADR 0033 R-WORD-3 and R-WORD-4 own the words for a publisher feed in all apps. ADR 0033 Context gives the reason: most artists do not know the RSS word "publisher". This decision keeps only the parts that apply to v4vmm:

- The frame title "Publisher" of Decision 7 is the test for a feed that is definitely not an artist. ADR 0033 R-WORD-3 item 3 cites it.
- The Inspect sources view shows each RSS value with its element name, for example `podcast:remoteItem medium="publisher"`. ADR 0033 R-WORD-4 item 2 permits it.
- Code identifiers, database columns, API field names and the CLI JSON output keep the technical term. ADR 0033 R-WORD-4 item 3 permits it.

### 2. Artists Have Three Confirmation Levels

Each feed and each credit name in Artists has one level. The level comes from the link facts of Stophammer 0.7.0 only.

| Level | Rule |
|---|---|
| Artist | One link or more of the feed has `role_agreement` `both`, and its role set contains `artist` |
| Unverified artist | A confirmed link (`two_way_validated` true) makes the feed the primary named feed of one album or more. No link of the feed has `role_agreement` `both` |
| Name only | An artist text that names no feed. This is the name level of ADR 0084 Decision 7 |

- A feed with agreed roles, none of which is `artist`, is not in Artists. Decision 4 shows it.
- A one-side `artist` role does not confirm an artist. The feed stays an unverified artist, and its page shows the stated role with its side.
- A feed that albums name only after their primary named feed, with no agreed role, is not in Artists. The release page shows it (Decision 6).
- A feed that no album names is not in Artists. Its page opens from "Shares releases with" and from search.
- The Artists list shows no level word. Only the artist page shows the level (Decision 3).
- "Unverified" tells that nothing confirms the role. The app uses "artist" as its default word for a named feed, not as a derived fact.

### 3. Each Page Section Names One Relation

The page of a feed has no type. It shows the level of Decision 2 in its header, in words. Its releases go in these sections, in this sequence:

| Section | Releases |
|---|---|
| "Albums and EPs", then "Singles" (ADR 0084 Decision 6) | The release names the feed, and the link has an agreed role set that contains `artist`, or no stated role. This is the discography of the feed |
| "As <roles>", for example "As label" or "As label and producer" | The release names the feed, and the link has an agreed role set with a known role and without `artist`. One section for each different set of known roles |
| "Role not confirmed" | The release names the feed, and the link has `role_agreement` `one_side` or `conflict` |
| "Listed by <feed title> only" | The feed lists the release, and the release does not name the feed (`album_names_as` is null) |

- No section heading names the relation "artist". On an artist page, the heading is the release kind.
- An "As <roles>" heading gives only the known roles, in the sequence of musicindex ADR 0036 R-ROLE-1. It joins the last two words with "and" (musicindex ADR 0066 R-ROLE-6).
  A link with an agreed role set that has no known role has no role (musicindex ADR 0066 R-ROLE-4). Its release goes in "Albums and EPs" or "Singles". The agreement of the two sides compares the words of the feeds, so "label" and "recordLabel" on the two sides gives the agreement `conflict`.
- Each row in "Role not confirmed" tells who stated which role, by feed title. A known word stays a role word. The unknown words of one side show as RSS text in one `rel="…"` (musicindex ADR 0066 R-ROLE-5 items 3 and 4). Examples: "Sir Libre Records: label · the album: rel="recordLabel"" and "The album: label · Sir Libre Records: no role".
- A row in another section shows no role line. Its section already tells the relation.
- A release appears one time. A section with no release is absent.

### 4. Other Roles Appear When A Feed States Them

- An "As <roles>" section of Decision 3 shows only when a feed states a known role other than `artist`.
- The header lists the agreed roles, as ADR 0082 Decision 4 gives.
- "Shares releases with" stays as ADR 0082 Decision 5 gives. Each row shows the feed title, its roles and the count of shared releases, with no source text. The count holds releases of each kind, so the words are "release" and "releases" (musicindex ADR 0023 R-SCOPE-1 item 2 and R-WORD-9 item 5, 2026-11-08).
- A Labels destination is a subsequent decision. The operator makes it when many feeds have a label role.
  MusicIndex 0.7.0 gives no count of those feeds. A request to Stophammer is a candidate, and this ADR does not make it.

### 5. The Release Page Names Its Artist, And A Role Row Only For Another Role

- The artist name on a release page opens the artist page of the artist feed of Decision 6, as ADR 0084 Decision 7 gives.
- The release page has no "Publisher" row.
- When the agreed role set of the link does not contain `artist`, the release page shows one role row with the source text.
  An example is "Label: Sir Libre Records". The row opens the page of that feed.

### 6. An Album Can Name More Than One Feed

The named feeds of an album keep the sequence of the RSS: the `position` of each item with `source` `podcast_publisher`. The first one is the primary named feed.

- The artist feed of the album is the first named feed with an agreed role set that contains `artist`. Else it is the primary named feed with a confirmed link. The release page then says that the artist is unverified.
- Sometimes no named feed has an agreed `artist` role, and the primary named feed has an agreed role set without `artist`. Then the album has no artist feed. The artist name opens the name level, and the primary named feed shows as a role row.
- Each other named feed with a stated role shows as a role row of Decision 5, for example "Label: Sir Libre Records".
- Each other named feed with no stated role shows as an "Also named" row with its feed title. The row opens the page of that feed.
- Sometimes no named feed has an agreed `artist` role, and the link of the primary named feed is not confirmed. Then the album has no artist feed. The artist name opens the name level. The primary named feed shows as an "Also named" row.
- An observation time never selects a named feed.

### 7. The Frame Title Of A Feed Page Names Its Relation

The frame title of a feed page is the type label of musicindex ADR 0033 R-WORD-3. The title and the header badge show the same word (ADR 0033 R-WORD-3 item 6). A known role counts when a side states it (musicindex ADR 0066 R-ROLE-3). This decision keeps these v4vmm facts:

| Page | Frame title |
|---|---|
| A side states one or more roles | The label of musicindex ADR 0037 R-WORD-7. When the level is Artist or Unverified artist (Decision 2) and no side states `artist`, "Artist" comes first |
| No side states a role, and the level is Artist or Unverified artist | "Artist" |
| No role, no side states `artist`, and each named link has a known rank that is not 1 | "Publisher" |
| Each other page | "Feed" |

- "Definitely not an artist" is the test of this decision: no side states `artist`, and each named link has a known rank that is not 1. ADR 0033 R-WORD-3 item 4 cites it.
- An unknown rank never gives "Publisher". Before the page facts load, the title is "Feed".
- The dot has the color of the first role in the label. It is filled when the two sides give that role (musicindex ADR 0066 R-WORD-8).
- The header, the sections and the rows keep Decision 1.

## Invariants

- The word rules of musicindex ADR 0033 R-WORD-3 and R-WORD-4 hold. The frame title of Decision 7 is the one v4vmm exception.
- A level comes from `role_agreement`, `role`, `album_names_as`, `two_way_validated` and the rank of the named feed only. A count, a name match or a credit text never selects it.
- Each level shows in words. Color is never the only difference.
- A release appears one time on one page.
- A stated role that one side gives stays visible, with its side.
- The named feeds of an album keep their RSS sequence.

## Non-Goals

- No Labels destination.
- No new MusicIndex request.
- No storage change apart from the position of each named feed. That change uses the migration registry of ADR 0016.
- No change to the name level of ADR 0084 Decision 7, apart from its level word.

## Consequences

- A feed that albums name with no confirmed link is not in Artists. On 2026-10-02 the site counted 15 such publisher feeds, for example 9 RSS Blue feeds such as TJ Wong.
- Almost all artist pages say "Unverified artist" until more feeds state `rel`. The Artists list shows no level, so the list does not repeat the word.
- A feed such as HeyCitizen shows as "Artist", with its five agreed roles in the header.
- A label feed such as Sir Libre Records is not in Artists. Its releases reach it through the role row of Decision 5.
- ADR 0082 packet 002 keeps its decode, its storage, its header roles and "Shares albums with". Its groups, subgroups and row role text are replaced. Its visual checks V1, V2 and V4 retired on 2026-10-18. V3 stays.
- ADR 0082 packet 003 is rewritten for Decision 5 before it starts.
- ADR 0084 packet 008 builds Decisions 2 to 4.
- v4vmm stores the position of each named feed, from `remote_items`. The schema version goes from 18 to 19. `owned_publisher_feed_guid` uses the artist feed of Decision 6 in place of the most recent `observed_at`.
- Until PR #793 is merged, the namespace allows one item in `<podcast:publisher>`. Albums with two named feeds are thus rare today.

## Alternatives Considered

- A page type from roles and from name matches, as the MusicIndex site does (site ADRs 0007 and 0010). Rejected: a name match derives a role (ADR 0075 Decision I), and a feed with five roles gets one layout.
- Keep the word "publisher", with "<roles> of" headings for each relation. The orchestrator proposed it on 2026-10-18. Rejected by the operator: the word has more than one meaning, and the role headings are mostly empty while a small number of feeds state `rel`.
- The heading "<Role> releases", for example "Label releases", or "<Role> of". Rejected by the operator on 2026-10-18 in favor of "As <roles>", which reads well with each role word.
- Two sections for unconfirmed roles, "Role stated by one side" and "Roles differ". Rejected by the operator on 2026-10-18: each row already tells who stated what.
- A level word on each Artists list row. Rejected by the operator on 2026-10-18: the word repeats on almost all rows.
- Two sections in the Artists list, "Artists" and "Unverified artists". Rejected by the operator on 2026-10-18, in favor of the level on the artist page only.
- The source text "albums give" on "Shares albums with" rows, as the MusicIndex site writes. Rejected by the operator on 2026-10-18: the row shows the roles only.
- Each named feed with no stated role as an "Unverified artist". Rejected by the operator on 2026-10-18: a label that an album names second would then show as an artist.
  Example 3 of the guide, two artists with no `rel`, thus shows one artist in Artists. The second shows on the release page as "Also named".

## Verification

Mechanical, phrased at the owning layer:

- The guard `adr_0085_feed_page_guard_no_interface_text_names_a_feed_publisher` finds no interface string in `src/view_models`, `src/ui`, `src/app` or the views that names a feed "publisher" (ADR 0033 R-WORD-5). The frame title constant of Decision 7 is the exception.
- The feed page view model gives the frame title of Decision 7 for each row of its table. A feed with an unknown rank gets "Feed", not "Publisher".
- The artists view model gives the level of Decision 2 for each `role_agreement` and `album_names_as` combination. Its list rows expose no level text.
- The artist page view model gives the sections of Decision 3 in their sequence, with each release one time. A test uses the Sir Libre Records facts of 2026-10-18: 3 agreed `label` links, 3 conflicts of `label` and `recordLabel`, and 1 listed release.
- The release page view model gives a role row only when the agreed role set does not contain `artist`.

Visual, for the operator:

- HeyCitizen shows "Artist" and its five roles. DETOX shows "Unverified artist". No screen shows the word "publisher", apart from the frame title of Decision 7.
- The frame title of the Sir Libre Records page is "Label".
- Sir Libre Records shows "As label", "Role not confirmed" and "Listed by Sir Libre Records only". Its release shows the "Label:" row.
- The release view model gives the named feeds in their position sequence, and selects the artist feed by the rule of Decision 6.
- A test with two named feeds and a newer observation of the second feed still selects the first feed.
