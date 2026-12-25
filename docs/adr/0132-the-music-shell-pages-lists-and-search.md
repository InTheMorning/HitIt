# ADR 0132: The Music Shell, Its Pages, Its Lists And Its Search

## Status

Accepted - 2026-12-23.

- Accepted: 2026-12-23. This ADR restates each live rule of ADR 0126 with the same decision numbers. It applies the three changes that ADR 0126 recorded, and the field list rule of musicindex ADR 0118 R-QUERY-7 items 4 and 7. The operator made that choice on 2026-12-22, and the orchestrator session sent it on 2026-12-23.
- Bar: crosses repositories. musicindex owns the rule of the field list and the words of the link states, and musicindex.org, Studio and Rainbrook use the same rules. An agent can also make the opposite choice by mistake: HitIt opened the field list on a click.
- Supersedes: [ADR 0126](archive/0126-the-music-shell-pages-lists-and-search.md), the Music shell, its pages, its lists and its search.
- Restates: [ADR 0091](0091-search-parser-moves-to-the-shared-crate.md). The parser, the Index plan and the kind rule of Decisions 21 to 25 are in the `musicindex-search` crate. ADR 0091 stays current.
- Restates: musicindex ADR 0097 R-WORD-15 (musicindex commit `4d19352`) in Decision 11.7.
- Restates: musicindex ADR 0102 (musicindex commit `0bcdda9`) in Decision 11.1 and in the verification list. Its word rules are a convention, with no word guard.
- Restates: musicindex ADR 0080 R-LIST-2 and R-LIST-3 (musicindex commits `7c8e5aa`, `ea2cd55`, `799c35d` and `c523fa6`) in Decision 5.
- Uses: musicindex ADR 0098 R-LIST-15 items 1 to 6 (musicindex commit `34c57c9`) in Decisions 4, 5 and 13. Item 6 replaces the R-LIST-9 row "Playlists that a person curates" for a list that the user edits.
- Restates: [ADR 0119](0119-the-tag-write-report-goes-to-the-status-bar-and-the-inbox.md) in Decision 2. The Inbox also holds the report of the last tag write until the operator dismisses it.
- Restates: musicindex ADR 0119 R-CURATOR-7 (musicindex commit `9dd3214`) in Decision 26. Public playlists gives one row for each curator feed, then "Other playlists".
- Restates: musicindex ADR 0118 R-QUERY-21 to R-QUERY-23 (musicindex-lib commit `c6ef74a`) in Decisions 3, 22, 23 and 25.
- Restates: musicindex ADR 0143 R-LINKSTATE-1 and R-LINKSTATE-2 (musicindex commits `1c10054` and `e074914`) in Decisions 11.2, 11.3, 11.6, 11.8 and 26. Decision 26 also restates musicindex ADR 0081 R-CURATOR-5 item 3.
- Restates: musicindex ADR 0132 items 83, 84 and 89, with ADR 0143 R-LINKSTATE-3 in Decisions 11.2, 11.3, 11.6, 11.7 and 11.8. The orchestrator session sent this choice on 2026-12-12, after its review of HitIt commit `f4a35e0`. A link with a role from one side only is state 2, "role from the release". A link whose two sides give different roles has no state of ADR 0143 and does not count. A row of the artist group "Artists · role from the release" shows a hollow dot and the level words.
- Restates: musicindex ADR 0158 R-AGREED-1, R-AGREED-2 items 1 to 4 and R-AGREED-3 items 6 and 7 in Decision 4 and Decision 11.2. The orchestrator session sent this change on 2026-12-21. The type tab "Labels" is now "Backstage". It holds each feed with an agreed role that is not `artist`, also a word that is not a known role. A feed with `artist` and another agreed role is in the two tabs. The crate `musicindex-publisher` (musicindex-lib `7b5fef9`) gives the set and the type label. Decision 11.3 and the page headers keep the known roles only until a subsequent task applies R-AGREED-2 item 6 (open point 1 of [ADR 0126 task 003](../tasks/adr-0126-task-003-the-search-tab-backstage.md)).
- Restates: musicindex ADR 0057 R-ARTIST-2 and musicindex ADR 0112 R-QUERY-19 and R-QUERY-20 in Decisions 8, 9.1, 10, 11.5, 11.6 and 23. The orchestrator session sent these changes after its audit of 2026-12-22. A release belongs to each of its artist pages, and no page is the main artist ([task 004](../tasks/adr-0126-task-004-a-release-belongs-to-each-of-its-artists.md)). The field list shows Music Index values after `release:` and `host:` ([task 005](../tasks/adr-0126-task-005-release-and-host-values-in-the-field-list.md)). HitIt choices, open for the operator: a single with two or more artist pages joins no singles group, and task 004 gives the read of a feed with no agreed role.
- Restates: musicindex ADR 0118 R-QUERY-7 items 4 and 7 (musicindex commit `77e6a26`) in Decision 23. The field list opens on typed text only, and each row is one line.
- Restates: musicindex ADR 0169 R-SINGLES-1 (musicindex commit `8571af7`) in Decision 9.1. The rule did not change. The crate `musicindex-search` now holds it, and HitIt has no copy (R-SINGLES-2).

## Context

musicindex ADR 0080 owns the shell, the back control, sort, view and the toolbar of the three apps. musicindex ADR 0028 owns the sections and the header actions of an item page. This ADR cites them, and does not state their rules again. It states only what those records leave to HitIt (R-LIST-1 item 6), and the Music rules of HitIt.

ADR 0098 held these rules from 2026-11-14 to 2026-11-25. ADR 0116 held them from 2026-11-25 to 2026-12-12, and ADR 0126 from 2026-12-12 to 2026-12-23. ADR 0126 had three "Changed by" lines, the limit of the governance rules. The field list rule of musicindex ADR 0118 is a fourth change, so this ADR replaces ADR 0126.

- Each decision, section and invariant keeps its number. A citation of "ADR 0126 Decision 5", "ADR 0116 Decision 5" or "ADR 0098 Decision 5" finds its rule in Decision 5 of this ADR. The [item map](#item-map) gives the items that changed.
- ADR 0098 replaced the ADRs 0084, 0085, 0086, 0087, 0089 and 0090. Its item map stays in the archived ADR 0098, and resolves a citation of those six ADRs.
- A code comment, a test name or a task file that cites ADR 0126, ADR 0116 or ADR 0098 stays as it is.
- musicindex ADR 0143 gives each link of a person or a page one of four states: Confirmed, Role from the release, Claim and Name. Decision 11.2 gives the level of each state in HitIt.
- The known roles are the nine roles of musicindex ADR 0081 R-CURATOR-1. When the node lists `playlist_links`, the pages and the lists also show the playlist links of musicindex ADR 0081 R-CURATOR-3 to R-CURATOR-6.

The app has the name HitIt (ADR 0096).

## Decision

### 1. One Sidebar Holds Each Destination

The shell is a stack of musicindex ADR 0080 R-SHELL-1: a list is a page at full width, and an item opens over it.

The sidebar is one list with no group labels. The toolbar has no section tabs.

| Destination | Page |
| --- | --- |
| Search | The saved searches (Decision 3) |
| Releases | The releases, and the start page of the app |
| Artists | The artists and labels |
| My playlists | The playlists of the curator, in the sequence that the curator sets |
| Public playlists | The public playlists of the Index (musicL feeds) |
| Live | What is live now on the Index |

A line follows these destinations. Below the line are Show, Inbox and Settings.

- Show stays a screen mount (ADR 0060). Settings keeps its pages.
- The feed state and "Check All Feeds" stay at the bottom of the sidebar until the status bar of [ADR 0124](0124-the-design-language-follows-the-shared-rules.md) Decision 7 takes them.
- "Copy to My Playlists…" is in the item menu of a public playlist.
- Discover, Tracks and Needs attention are not destinations. Releases with the sort Newest takes the "New releases" view of Discover. The Search page takes the saved searches. A track stays reachable from a release page, a playlist and the Tracks tab of the results. The Inbox takes the tracks of Needs attention (Decision 2).

In a narrow window, the tab bar of R-SHELL-1 item 7 has Search, Releases, Show, Inbox and More. More opens a menu with each other destination.

ADR 0060 records the result of this decision for its own invariants.

### 2. The Inbox Holds What Needs A Decision

The Inbox holds the tracks that a show cannot use as they are, the updates and the setup that a show needs. The sidebar shows its count, in words for the accessibility label, so the count does not rely on color alone. An empty Inbox shows an empty state of musicindex ADR 0026 R-EMPTY-1.

The Inbox lists each track that a show cannot use as it is. The tracks of the show playlist come first.

### 3. The Search Page Lists The Saved Searches

One search field stays in the toolbar on each page (R-TOOLBAR-1). Search stays a toolbar command, never a section (ADR 0060). A click on the Search destination opens the Search page and puts the focus in that field.

- The page lists each saved search, with its name and the count of its new results. The query is the subtitle when it differs from the name. "New Saved Search" makes one.
- The count of the new results of a saved search needs stored state. Its packet adds a migration through the ADR 0016 registry.
- The subtitle of a saved search with no name of its own names what its query reads: "Library and Index", "Library" or "Index". A query with a scope conflict reads nothing, so its subtitle is "No results".
- The page shows the example queries of musicindex ADR 0118 R-QUERY-21, in the order of the crate `musicindex-search`. It shows only the examples whose plan sends a request with the plan options of the node (Decision 25). A click on an example runs it. The page has no "How to Search" and no steps. The list shows open when no search is saved. With a saved search, the disclosure "Example searches" shows it.
- A saved search opens over the list, with the same results as the results page. "Edit Query", or a click on its query, puts the saved query in the toolbar search field and gives that field the focus (R-TOOLBAR-1 item 2). The results change while the curator types. The title row shows "Editing: " and the name of the saved search, with "Save Query" and "Cancel".
- "Save Query" or Enter keeps the change. "Cancel" or Escape restores the stored query. Leaving the page, or a new search, ends the edit with no save.
- The item menu of a saved search has Edit Query, Rename…, Duplicate and Delete Saved Search….
- "Duplicate" makes a new row with the same query. Its name is the name of the original followed by " copy". A later copy takes " copy 2" and so on. The copy opens in edit mode with its query in the toolbar field.
- "Rename…" refuses a name that another saved search holds, and nothing changes. A blank name becomes the query text, or its first free form.

A saved search keeps its text:

- A saved search stores the query text. Each run parses the text again, and runs its fields against the Library and the Index.
- A saved search is keyed by its name. Its row id stays the primary key and the navigation key. Migration 23 drops the unique index of the query that migration 21 added. Migration 23 gives each saved search a required name, unique without case. A name that another saved search holds is taken, and the new name gets " 2", " 3" and so on.
- Two saved searches may hold one query. The save action does not save a second copy of a query that a saved search holds. A query edit that gives the text of another saved search is accepted.
- The name of a saved search follows the query only when the name equals the old query text, without case. A name that the operator gave does not change.

The results page has two rows below its title:

1. "All | In Library" is part of the query. A click writes `in:library` or removes it, so this control shows no counts.
2. The type tabs are All, Releases, Tracks, Artists and Backstage. They select a group of one run and do not change the query, so each tab shows its count.
   - Backstage holds each feed row with an agreed role that is not `artist`: a known role or another agreed word (musicindex ADR 0158 R-AGREED-3 items 6 and 7). `musicindex_publisher::kind::is_backstage` decides it. HitIt has no copy of this test.
   - A feed row with `artist` and another agreed role is in Artists and in Backstage. The tab All shows it one time, in the group Artists.

A selection goes into the query text in three conditions:

- It must stay with a saved search.
- It needs a new run or the Index.
- A field gives the same selection.

In each other condition, it can be a view of one run.

### 4. Each List Page Has Its Defaults

R-LIST-1 gives the form of sort and view. musicindex ADR 0053 R-LIST-9 gives the sorts of each kind of list, and its [phase plan](../plans/musicindex-adr-0053-list-controls-phase-plan.md) applies them here. This table gives the defaults (R-LIST-1 item 6, R-LIST-10 item 3). Each page keeps its own sort, view and scope.

| Page | Sort at the start | View at the start | Scope |
| --- | --- | --- | --- |
| Releases | Newest | Rows | All |
| Artists | A to Z | Rows | All |
| My playlists | Curator Order, with no sort menu (Decision 5) | Rows | None |
| Public playlists | Newest | Tiles | None |
| The results | Relevance when the query has a word, else Newest | Rows | In the query (Decision 3) |
| A saved search | Newest | Rows | In the query (Decision 3) |

The scope of Releases and Artists is the segmented control "All | In Library", below the title at the left. All is the default. No control shows Index items only.

- All holds the Index items and the Library items. Each Library item keeps its state.
- In Library holds what is downloaded, downloading or failed.
- A release that the curator removed shows only in All.
- In Library shows a count. All shows no count, because the Index gives no total. [Open request 13](../plans/hitit-open-requests.md) asks for a total.
- With the sort Newest, Releases groups the singles of one artist by the window of Decision 9. With the sort A to Z, it uses the group of Decision 8.

### 5. The Curator Sets The Order Of My Playlists

My playlists shows the playlists only in the Curator Order, the sequence that the curator sets. The page has no sort menu and no "Reverse" (musicindex ADR 0098 R-LIST-15 items 2 and 3). The operator decided this on 2026-11-25, because a sort can remove the sequence that the curator made.

1. **The sequence is stored.** The table `playlists` has the column `position`. The migration of schema 24 fills it from the name sequence of 2026-11-08, so no playlist moves. The migration registry of ADR 0016 owns the change.
2. **A new playlist goes last.** It gets the next free position.
3. **The curator drags a row to move it.** In the Rows view, the curator drags a playlist row to a new position. The drag starts only from the drag handle at the left side of the row (musicindex ADR 0080 R-LIST-2). The part that starts a drag shows the open hand, and the drag shows the closed hand (R-LIST-3). The app writes the new positions in one transaction. The row menu also has "Move up" and "Move down", so the keyboard can move a playlist.
4. **The Tiles view shows the same sequence.** The view icons Rows and Tiles stay (R-LIST-15 item 4). A tile has no drag, no "Move up" and no "Move down". The curator moves a playlist in the Rows view.
5. **The "Add to playlist" menus follow the Curator Order.** The curator puts the playlists that they use most at the top.

- Operator choice (HitIt session, 2026-11-25): a tile does not move, item 4. Reason: the drag handle and the drop marks of R-LIST-2 are parts of a row. A move in a grid of tiles needs its own design for the drop position and for the keys of musicindex ADR 0078 R-GRIDKEY-1.

### 6. One Page For Each Item, And The Library Is A State

Each release, track, artist and playlist has one page, whatever its origin. The origin selects the data source of the page, not its route or its layout.

| Item | Page identity |
|---|---|
| Release | Its feed GUID |
| Track | Its item GUID and its feed GUID |
| Artist | Decision 10 |
| Playlist | Its local id |

A page shows its Library state with a word, for example "In Library", "3 of 7 tracks" or "Not downloaded". Its actions follow that state ([ADR 0124](0124-the-design-language-follows-the-shared-rules.md) Decision 5).

A click on a Library row and a click on an Index row open the same page. A list is a page, and an item opens over it. The words "list column" and "detail column" in an earlier record mean the list page and the item page.

### 7. A Release Has A Kind

The curator sees "Release" for a feed of music, in place of "Album" and "Feed". Many releases are singles. Internal names do not change ([ADR 0060](0060-workflow-surface-structure.md) Vocabulary).

Each release shows its kind: Album, EP or Single. Labels that name a release use its kind, for example "Download single".

The kind comes from the value that the feed states, when it names album, EP or single. Without a stated value, a release with one track is a single, and any other release is an album. EP shows only when the feed states it.

### 8. Singles Of One Artist Show As A Group

In the Releases list with the sort A to Z, two or more singles of one artist in the current scope show as one group row. The row shows the artist, the count and the Library state, for example "Haleen · 7 singles · 5 in Library".

- The row opens in place to show each single. Its checkbox selects each single of the group.
- The group page lists the singles, newest first. Its main action is "Download n singles" when some are not in the Library, else "Add to playlist".
- A single page links to its group, for example "All 7 singles".
- On a feed page, "Albums and EPs" come before "Singles" (Decision 11.3).

The group key is the artist identity of Decision 10. Two artists with the same name never share a group.

A single with two or more artist pages (Decision 11.6) joins no group. It shows as its own row, so the Releases list shows it one time. The page of each of its artists lists it.

A name that matches exactly one artist feed has no group of its own. Its singles join the group of that feed, and the group page shows them under "Matched by name", marked as inferred, as the feed page does (Decision 10). A name that matches two or more feeds keeps its own group.

### 9. Releases With The Sort Newest Groups Singles By A Window

#### 9.1 A Window Group Holds The Singles Of One Artist In One Window

musicindex ADR 0169 R-SINGLES-1 owns the group rule of this section, and `musicindex_search::window_groups` applies it. HitIt owns the group key, the window length and Decisions 9.2 to 9.7.

A window group is a set of singles with one `SinglesGroupKey`. The singles of the group have their release date in one window. The release date of a MusicIndex single is its `newest_item_at`. The release date of a Library single is the latest `pub_date` of its tracks, as in the Decision 8 groups. The window length is the setting of Decision 9.7, 14 days by default.

The app makes the groups of one key from newest to oldest:

1. The newest single that is in no group starts a group. Its release date is the anchor of the group.
2. The group takes each single of the key whose release date is at most one window length before the anchor.
3. The app repeats step 1 until each single of the key is in a group.

Example: jSmovie has singles on Oct 20, Oct 15, Oct 8 and Oct 1. With a window of 14 days, group 1 holds Oct 20, Oct 15 and Oct 8. The single of Oct 1 starts group 2.

- A group with one single is not a group. It shows as the single, with the "Single" kind.
- Albums and EPs never join a group. They do not start, stop or break a window.
- A single with no release date joins no group.
- A single with two or more artist pages joins no group (Decision 8).
- An artist thus shows at most one group tile for each window. An album of the same artist can show near it.

#### 9.2 A Group Tile Takes The Place Of Its Newest Single

The group tile shows at the position of its anchor single. The other singles of the group show no tile of their own.

#### 9.3 The Group Tile Shows The Count, The State And The Window

The group tile is a collection. Its art is the art of the anchor single in the logo frame of Decision 17.

- **Title.** The artist name of the key.
- **Second line.** The date span of the window, from the oldest single to the anchor, for example "Oct 8 to Oct 20".
- **Kind badge.** "n Singles", for example "9 Singles", in place of "Single".
- **State word.** "New" when one or more singles of the group are not in the Library. Then a count follows, for example "5 in library". When the Library holds each single, the state word is "In library".

The Rows view shows the same groups with the same facts in each row.

#### 9.4 The Group Opens A Window Group Page

A click on a group tile opens a window group page. That page is one page of Decision 6, and it goes into the navigation stack of Decision 12.

- The page lists the singles of the window, newest first.
- Its main action is "Download n singles" when the Library does not hold each single. Else its main action is "Add to playlist".
- It links to the Decision 8 group page of the key, for example "All 23 singles".

In selection mode, the checkbox of a group tile selects each single of the window (Decision 13).

#### 9.5 The Pager Loads Until Each Window Closes, Up To A Cap

A window is closed when the app has a row whose release date is older than the start of the window. The recency order then shows that no other single of the window exists. The recency order of [ADR 0062](0062-music-content-surface.md) stays.

After a page arrives, the app loads one more page while a window of a loaded group is open. It loads at most 5 extra pages, 100 feeds, for one page request. At most 4 feed detail reads of a page run at the same time. The pager keeps its loading state during the extra loads, and the tiles show when the loads stop.

When the cap stops the loads, each open group shows a "+" after its count, for example "13+ Singles". Its count grows in place when the next page arrives, and the "+" goes when its window closes. A single tile becomes a group tile in place when a later page adds a single to its window. The mounted view updates in place.

#### 9.6 Saved Searches Group By The Same Window

A saved search (Decision 3) makes window groups with the same key and window. The app makes the windows from the release date of Decision 9.1, not from the relevance order.

A relevance order never closes a window. A saved search thus groups only its loaded rows. It loads no extra page for a window. Each group of a saved search that a later page can change shows the "+" of Decision 9.5.

The group tile takes the position of its anchor single in the relevance order. The relevance order of each other tile does not change.

#### 9.7 The Window Length Is A Setting

Settings has a value for the window length in days. The value is 1 to 60. The default is 14. No value turns the grouping off.

- The value is in `config.toml` with `#[serde(default)]`, so an older `config.toml` keeps loading.
- A change of the value makes the groups again in the mounted view. The curator does not move away and back.
- The Settings row uses the shared guarded editor of [ADR 0069](0069-grouped-settings-and-selective-presets.md) task 002.
- **Configuration exception.** ADR 0066 holds back each configuration-format change until its task 004 passes. The operator made one exception on 2026-10-23: this setting adds one key with `#[serde(default)]`. The exception releases no other key, preset or format change.

### 10. One Artist Page With Two Levels

An artist page has one layout and one of two identities. The page says which identity it has.

- **Feed level.** The page of a feed that albums name, keyed by its feed GUID ([ADR 0077](0077-publisher-feed-artist-binding.md) Decision 1). It shows the feed title, its confirmation level and the releases of Decisions 11.2 to 11.4.
- **Name level.** A labeled grouping of the releases that name an artist text and name no publisher feed, for example "Releases that name Ledbetter". Its level word is "Name only". The page says that a name is not an identity. A name level page never merges with a feed page. The "Matched by name" rule below lists such releases on a feed page, marked as inferred.
  The key of a name is its sort key, as Stophammer ADR 0070 gives it: white space collapsed and lowercase. Two names that differ only in case or white space are one name.
- **Matched by name.** A name can match exactly one artist feed. Then the feed page also lists the releases of that name, in a section "Matched by name". The section says that the relationship is inferred from the name.
  A name matches a feed when its key is the key of the feed title. It also matches when its key is the key of an artist text that a release of that feed states. That name then has no name level page and no row of its own. When two or more feeds match a name, the name keeps its name level page.

The artist name on a release page opens the feed level when the release has exactly one artist page (Decision 11.6). With no artist page, it opens the name level. With two or more artist pages, the artist name is text with no link, and one row for each artist page opens that page. Decisions 11.5 and 11.6 give the role rows and the "Also named" rows of the other named feeds.

### 11. Artists By Confirmation, And The Words Of A Feed Role

#### 11.1 The Words Of A Feed Role Are A Convention

musicindex ADR 0102 R-WORD-3, R-WORD-4 and R-WORD-7 own the words of a feed role in all apps. The words are a convention, and no app has a test for a word (R-WORD-4 item 8). This decision keeps only the parts that apply to HitIt:

- The frame title "Publisher" of Decision 11.7 is the test for a feed that is definitely not an artist. ADR 0102 R-WORD-3 item 3 cites it. Its frame title constant is also the label of the Publisher badge.
- The Inspect sources view shows each RSS value with its element name, for example `podcast:remoteItem medium="publisher"`. ADR 0102 R-WORD-4 item 6 permits it.

#### 11.2 Artists Have Three Confirmation Levels

Each feed and each credit name in Artists has one level. The level comes from the link facts of Stophammer 0.7.0 only.

| Level | Rule |
|---|---|
| Artist | One link or more of the feed has `role_agreement` `both`, and its role set contains `artist` |
| Artist · role from the release | A confirmed link (`two_way_validated` true) makes the feed the primary named feed of one album or more. No link of the feed has `role_agreement` `both` |
| Name only | An artist text that names no feed. This is the name level of Decision 10 |

- A feed with agreed roles, none of which is `artist`, is not in Artists. An agreed word that is not a known role, for example `studio`, is a role (musicindex ADR 0158 R-AGREED-1). Decision 11.4 shows it.
- A one-side `artist` role does not confirm an artist. The feed stays at the level "Artist · role from the release", and its page shows the stated role with its side.
- A feed that albums name only after their primary named feed, with no agreed role, is not in Artists. The release page shows it (Decision 11.6).
- A feed that no album names is not in Artists. Its page opens from "Shares releases with" and from search.
- A row of the group "Artists · role from the release" shows the level, as Decision 11.8 gives. The rows of the other groups show no level word. The artist page shows the level in its header (Decision 11.3).
- The level words follow musicindex ADR 0143 R-LINKSTATE-2 item 2: the role word first, then the state when it is not Confirmed. "Role from the release" tells that the two feeds name each other and that the role comes only from the release. The app uses "artist" as its default word for a named feed, not as a derived fact.
- The level "Artist · role from the release" is state 2 of musicindex ADR 0143 R-LINKSTATE-1. The level "Name only" is state 4.

#### 11.3 Each Page Section Names One Relation

The page of a feed has no type. It shows the level of Decision 11.2 in its header, in words. Its releases go in these sections, in this sequence:

| Section | Releases |
|---|---|
| "Albums and EPs", then "Singles" (Decision 8) | The release names the feed, and the link has an agreed role set that contains `artist`, or no stated role. This is the discography of the feed |
| "As <roles>", for example "As label" or "As label and producer" | The release names the feed, and the link has an agreed role set with a known role and without `artist`. One section for each different set of known roles |
| "Role from the release" | The release names the feed, and the link has `role_agreement` `one_side`. A role that only one side gives is not a role (musicindex ADR 0132 item 83). This is the state "Role from the release" of musicindex ADR 0143 R-LINKSTATE-1 |
| "Links that disagree on the role" | The release names the feed, and the two sides give different role sets: `role_agreement` `conflict`, or a value that the app does not know. The link does not count (musicindex ADR 0132 item 84). It has no state of musicindex ADR 0143 |
| "Claims" | The feed lists the release, and the release does not name the feed (`album_names_as` is null). This is the state Claim of musicindex ADR 0143 R-LINKSTATE-1: only one feed names the other |

- No section heading names the relation "artist". On an artist page, the heading is the release kind.
- An "As <roles>" heading gives only the known roles, in the sequence of musicindex ADR 0097 R-ROLE-1. It joins the last two words with "and" (musicindex ADR 0097 R-ROLE-6).
  A link with an agreed role set that has no known role has no role (musicindex ADR 0097 R-ROLE-4). Its release goes in "Albums and EPs" or "Singles". The agreement of the two sides compares the words of the feeds, so "label" and "recordLabel" on the two sides gives the agreement `conflict`.
- Each row in "Role from the release" and in "Links that disagree on the role" tells who stated which role, by feed title. A known word stays a role word. The unknown words of one side show as RSS text in one `rel="…"` (musicindex ADR 0097 R-ROLE-5 items 3 and 4). Examples: "Sir Libre Records: label · the album: rel="recordLabel"" and "The album: label · Sir Libre Records: no role".
- The section "Links that disagree on the role" has the note "The two feeds give different roles. These links do not count."
- A row in another section shows no role line. Its section already tells the relation.
- A playlist link uses the same two sections. A playlist link with `role_agreement` `one_side` stays in "Playlists" (musicindex ADR 0081 R-CURATOR-3). A playlist link with `conflict` goes in "Links that disagree on the role".
- A release appears one time. A section with no release is absent.

#### 11.4 Other Roles Appear When A Feed States Them

- An "As <roles>" section of Decision 11.3 shows only when a feed states a known role other than `artist`.
- The header lists the agreed roles, as ADR 0082 Decision 4 gives.
- "Shares releases with" stays as ADR 0082 Decision 5 gives. Each row shows the feed title, its roles and the count of shared releases, with no source text. The count holds releases of each kind, so the words are "release" and "releases" (musicindex ADR 0085 R-SCOPE-1 item 2 and R-WORD-9 item 5). The `releases give rel="…"` text of "Shares releases with" is RSS text and keeps each word.
- A Labels destination is a subsequent decision. The operator makes it when many feeds have a label role.

#### 11.5 The Release Page Names Its Artist, And A Role Row Only For Another Role

- The artist name on a release page opens a page as Decision 10 gives. The credit text of the release does not change.
- A release with two or more artist pages shows one "Artist" row for each artist page, in the sequence of the RSS.
- The release page has no "Publisher" row.
- When the agreed role set of the link does not contain `artist`, the release page shows one role row with the source text.
  An example is "Label: Sir Libre Records". The row opens the page of that feed.

#### 11.6 An Album Can Name More Than One Feed

The named feeds of an album keep the sequence of the RSS: the `position` of each item with `source` `podcast_publisher`. The first one is the primary named feed.

- An **artist page** of the album is a named feed of one of these two kinds:
  - Stated: the link has an agreed role set that contains `artist`.
  - From the release: the link is confirmed, no side disagrees, and it has no agreed role. The title of the feed agrees with the credit of the album (musicindex ADR 0156 items 79 to 84). The page then gives the note "Artist · role from the release".
- The album belongs to each of its artist pages, in the sequence of the RSS. No artist page is the first or the main artist (musicindex ADR 0057 R-ARTIST-2). Each artist list shows the album under each of these artists.
- HitIt does not hold the `itunes:author` of a named feed. Thus, when no named feed gives an artist page, the primary named feed is the artist page if its link is confirmed, no side disagrees, and it has no agreed role.
- Else the album has no artist page. The artist name opens the name level.
- Each other named feed with a stated role shows as a role row of Decision 11.5, for example "Label: Sir Libre Records".
- Each other named feed with no stated role shows as an "Also named" row with its feed title. The row opens the page of that feed.
- A named feed with `role_agreement` `one_side` shows as a row with the label "Role from the release". A named feed with `role_agreement` `conflict` shows as a row with the label "Disagrees on the role". Its detail line ends with "the link does not count" (musicindex ADR 0132 item 84). Each of the two rows tells who stated which role, as Decision 11.3 gives.
- An observation time never selects a named feed. A caller that needs one artist feed uses it only when the album has exactly one artist page.

#### 11.7 The Frame Title Of A Feed Page Names Its Relation

The frame title of a feed page is the type label of musicindex ADR 0102 R-WORD-3. The title and the header badge show the same word (ADR 0102 R-WORD-3 item 6). A known role counts when a side states it (musicindex ADR 0097 R-ROLE-3).

| Page | Frame title |
|---|---|
| A side states one or more roles | The label of musicindex ADR 0102 R-WORD-7. When the level is "Artist" or "Artist · role from the release" (Decision 11.2) and no side states `artist`, "Artist" comes first |
| No side states a role, and the level is "Artist" or "Artist · role from the release" | "Artist" |
| No role, no side states `artist`, and each named link has a known rank that is not 1 | "Publisher" |
| Each other page | "Feed" |

- "Definitely not an artist" is the test of this decision: no side states `artist`, and each named link has a known rank that is not 1. ADR 0102 R-WORD-3 item 4 cites it. The rows "Publisher" and "Feed" follow musicindex ADR 0102 R-WORD-3 items 4 and 5.
- An unknown rank never gives "Publisher". Before the page facts load, the title is "Feed".
- The R-WORD-7 label lists each stated role. Two or more roles do not give the one-word label "Publisher" of a feed with no role.
- The screen word of the role `hosting` is "Publisher", for example "Label · Publisher" (musicindex ADR 0097 R-WORD-15 item 1). The "Roles" fact and the "As <roles>" heading use the same word. A text that tells what one source states keeps the RSS word `hosting`.
- A type label and its dot use only the known roles of musicindex ADR 0097 R-ROLE-1 items 1 and 2. They ignore each other role word, and the compare ignores capital letters (musicindex ADR 0097 R-ROLE-3). A feed with only unknown role words has no role (R-ROLE-4).
- The badge has one dot. The dot has the color of the first role in the label, in the R-ROLE-1 sequence. It is filled when the two sides give that role (musicindex ADR 0097 R-WORD-8). A feed with no role has a hollow dot, with the word "Publisher" or "Feed" of this decision.
- Each interface text that names the roles of a feed uses only the known roles, in the R-ROLE-1 sequence. The "Roles" fact joins them with ", ", and the "As <roles>" heading of Decision 11.3 joins them with "and". A text that only lists the roles does not show when no known role stays (musicindex ADR 0097 R-ROLE-6).
- A text that tells what one source states, such as the line of a "Role from the release" row, shows an unknown word as RSS text in the form `rel="…"` (R-ROLE-5 items 3 and 4). Inspect sources shows each role word as RSS text (R-ROLE-5).
- The header, the sections and the rows keep Decision 11.1.

#### 11.8 Each Artist List Has Three Groups

musicindex ADR 0057 R-ARTIST-1 gives each artist list three groups: the stated artists, the inferred artists, and the artist names with no feed. These lists are the Artists list in each scope, its tiles and the Artists tab of the search results. Each group has a heading that gives its type: "Stated artists", "Artists · role from the release" and "Artist names with no feed" (musicindex ADR 0057 R-SITE-15 item 3 and ADR 0143 R-LINKSTATE-2).

- A row of the group "Artists · role from the release" shows a hollow dot and the type "Artist · role from the release", then its counts (musicindex ADR 0132 item 89 and ADR 0143 R-LINKSTATE-3). An example is "○ Artist · role from the release · Not in Library · 1 album". Its accessible label also gives "role from the release".
- A row of the other groups shows no level word.

In the scope All, each group loads its own pages of 200 rows, and the stated group sends `stated_rel=artist`. The inferred group and the names group show 20 rows and a "Show more" button, as musicindex ADR 0057 R-SITE-15 gives.

One part of R-SITE-15 is not applied. The heading of a capped group gives its count only after each row of the group is loaded.

### 12. One Navigation Stack

The Music content area has one navigation stack. Each page change goes into it: a sidebar click, a row, a link and a search. musicindex ADR 0080 R-NAV-2 gives Back and Forward.

- A page shows the back icons and its title (R-TOOLBAR-1). No page shows a breadcrumb.
- Back and Forward show a page at the scroll position that it had in that history entry. A new open of a page, by a sidebar click, a row, a link or a search, shows the page at the top.
- No screen keeps a second navigation stack. This completes [ADR 0046](0046-workspace-frame-architecture.md) Invariant 2 for Music.

### 13. Selection Is One Shared Behavior In One List Bar

Each list of releases and tracks has the same selection model. It has two modes.

- **Normal mode.** No row shows a checkbox, and no row keeps space for one. A plain click opens the page of the row.
- **Selection mode.** "Select" starts it. Each row shows its checkbox. A plain click changes the selection of the row, and opens no page.
- Ctrl+click adds a row, Shift+click adds a range, Ctrl+A selects the list, and Space changes the row with keyboard focus. Each of them also starts selection mode.
- "Done" and Escape end selection mode and clear the selection.
- The bar shows the count, "Select all" while a row is not selected, the actions for the whole selection and "Clear". An example is "Download 7 tracks". With no selected row, it shows "Select items" and "Select all". A singles group page and a window group page say "singles" in the bar.
- "Select" and "Done" give the keyboard focus to the rows, so Ctrl+A and Space act on them.
- The keyboard focus shows in both modes.

No step needs a drag or a scroll wheel. The selection and the availability of each bar action are view-model state.

The controls of the selection are in one list bar:

1. A list of selectable rows on a page has one list bar, directly above its rows.
2. In normal mode, the left end has "Select". The right end has the sort menu, the rows icon and the tiles icon (musicindex ADR 0054 R-LIST-13). A list with one fixed sequence has the toggle "Reverse" there (R-LIST-14). My playlists has no sort control and no "Reverse" (Decision 5). A control that the list does not have is absent.
3. In selection mode, the left end has "Done", the count, "Select all", the actions for the selection and "Clear". The right end does not change, so a curator can sort while selecting. Selection is by item, so a new order keeps it.
4. The bar has the selection background in selection mode, and each row shows its checkbox. These two facts show the mode change.
5. The bar stays in view while the rows scroll.
6. In a narrow window, the bar wraps. The two ends stay on separate lines, so a destructive action does not move next to the sort menu.
7. A destructive action keeps its role (musicindex ADR 0042 R-ACT-4) and its confirmation.
8. The page has no selection band and no selection bar at its bottom.

Each page moves to the list bar in a packet of the [ADR 0090 phase plan](../plans/adr-0090-list-bar-phase-plan.md). Until its packet, a page keeps its earlier position: "Select" in the title row of the list page, and the action bar at the bottom of the list.

A list page has its title row above its rows. A later packet decides if that row is the list bar, and checks musicindex ADR 0080 R-LIST-1 item 4 first. A change to that rule needs a record in `../musicindex`.

### 14. One Download Queue

Each download goes through one queue, from the list bar or from a page.

- At most three downloads run at the same time. Two downloads of one release never run at the same time.
- A Library release and the Index copy of that release have the same queue key.
- The queue starts the jobs in their order. A job of a busy release waits, and the jobs after it can start.
- One failure does not stop the queue. A removal of a release waits until no download of that release is queued or running.
- One progress item shows the batch on each page, for example "Downloading 3 of 9". It names the item and the failure count. A finished batch shows its recorded finish time until the operator dismisses it.

These host rules apply to the RSS request of a download only. They do not apply to the MusicIndex reads or the enclosure downloads. ADR 0058 leaves this host policy unowned, and this decision owns it.

- The queue sends one RSS request at a time to each host. The minimum interval between two RSS requests to one host is 2 seconds.
- Each download has 3 tries. After HTTP 429 with a `Retry-After` value of 60 seconds or less, the queue waits for that value. After HTTP 429 with no `Retry-After` value, the queue waits 60 seconds.
- After HTTP 429 with a `Retry-After` value of more than 60 seconds, the queue stops the host for the batch. Each queued download of that host fails with a text that names the host and the requested wait. The downloads of other hosts continue.
- A waiting download keeps its slot. "Stop queued" removes each waiting download.

### 15. A Row Keeps One Main Action

- Each list row shows its type dot and type word (musicindex ADR 0038 R-DOT-4). A numbered track row on a release page does not, because its section heading gives the type.
- The library icon and the time each have one column, so they align in a list.
- The library icon is muted. A warning or a danger keeps its status color.
- The main action of an album or a track in the Library is Play.
- Adding to a playlist is in the item menu only.

### 16. Each Track Row Keeps A Place For Audition

Each track row and each release page keep a position for an audition control. The audition player of [ADR 0068](0068-show-cue-and-audition-isolation.md) fills it. Until then, no control shows in that position: a control that cannot act is absent.

Open point: [ADR 0068](0068-show-cue-and-audition-isolation.md) Answer 1, B, Accepted on 2026-11-11, puts the Audition part in the now-playing panel (Decision 18). Thus the row position can be not necessary. The operator decides this point before the ADR 0068 packets start, and until then this rule stays.

### 17. The Logo Frames A Collection

As on `../musicindex/search.html`, the MusicIndex logo shape frames the art of a collection. A collection is a singles group, an artist page or a playlist.

- The frame holds a mosaic of up to four covers. Two or three covers repeat to fill four cells, as `search.html` does.
- With no cover, the frame shows the entity color.
- A collection with one cover shows that cover as a square. A release always shows its cover as a square.
- An artist feed can give its own image in its RSS channel. That image replaces the mosaic and shows as a square, as one cover does. The mosaic is the fallback for each collection that gives no image. A playlist and the name level give no image.
- When the given image does not load, the frame shows the mosaic, or the entity color.

The logo shape is a named token. The technique is a packet's choice, for example a mosaic image that the image cache composes and masks off the UI thread. The view model carries no renderer type.

### 18. The Now-Playing Panel Is On The Right

The right side holds the panel of R-SHELL-1 item 5, only while something plays or a show is live. With neither, the panel is absent.

- The panel holds the current track, the transport, a seek control and Up Next. The transport and Up Next move there from the Show page.
- Play stays on the current page and opens the panel. It does not move to the Show page.
- The curator can expand and collapse the panel.

ADR 0068 decides the audio route of Play. Its [revision of 2026-11-11](0068-show-cue-and-audition-isolation.md#revision-for-the-adr-0089-shell---2026-11-11) gives the panel a Show part and an Audition part.

### 19. Inspect Sources Is A Sheet

"Inspect Sources" opens as a sheet (R-SHELL-1 item 6). ADR 0101 Decision 8 keeps its content. The app has no general inspector.

### 20. Shared Rules That Stay

- musicindex ADR 0068 R-SCALE-1 item 2 stays: HitIt uses the macOS values.
- The letter bar is one tab stop. Left, Right, Home and End move a cursor in it, and Enter or Space runs the letter. A move sends no request. This follows the WAI-ARIA toolbar pattern.
- One page shows at a time, so a frame draws no border and no focus outline. The focused control or row shows the focus (musicindex ADR 0026 R-FOCUS-1). When a list with rows gets the keyboard focus, a row shows it.

### 21. One Query Text With Words, Phrases And Fields

The toolbar search field shows a field list, reads fields in the query text and shows results while the curator types.

musicindex ADR 0049 R-QUERY-1 owns the grammar of this decision and the field table of Decision 22 (ADR 0091 Decision 2). These two decisions restate them for HitIt. A change to the syntax needs a record in `../musicindex`, not in this repository.

The query text holds terms. The terms of one query all apply together.

- A **word** matches as a plain search, for example `haleen`.
- A **phrase** is text in double quotes, for example `"night drive"`. It matches as one string.
- A **field** is a field name, a colon and a value, for example `artist:jsmovie` or `release:"aged friends"`. Decision 22 lists the fields.
- A `-` before a word, a phrase or a field excludes the matches, for example `-title:remix`.
- A field name has no case. `Artist:` is the same as `artist:`.
- A text with a colon whose name is not a field stays one word. Thus `Re:Union` searches for "Re:Union".
- A field with a value that is not correct, for example `after:yesterday`, applies nothing. The field list shows the error of that field (Decision 23).

One parser reads the text. ADR 0091 puts it in the `musicindex-search` crate, with the Index plan and the kind rule of Decision 7. The parser gives a typed query: the words, the phrases, the fields and each error. The Library search and the Index search read the typed query, never the text.

### 22. The Fields

| Field | Values | Library | Index |
|---|---|---|---|
| `artist:` | text | The track artist or the album artist | Stophammer filter (Decision 25) |
| `title:` | text | The track title or the release title | Stophammer filter |
| `release:` | text | The release title | Stophammer filter |
| `kind:` | `album`, `ep`, `single`, `playlist`, with commas for more than one | The release kind of Decision 7. `playlist` matches no Library track | Stophammer filter. It sends the kind requests of musicindex ADR 0049 R-QUERY-6 (Known Differences 2), and `medium` for `playlist` (musicindex ADR 0118 R-QUERY-22) |
| `role:` | `artist`, `label`, `curator` | None | The Stophammer filter `role` on publisher rows only (musicindex ADR 0118 R-QUERY-23). Only with the node capability `search_role_filter` |
| `in:` | `library`, `index` | Sets the scope | Sets the scope |
| `after:`, `before:` | a date, `2026-10-01`, or a month, `2026-10` | The release date of Decision 9.1, and the `pub_date` of a track | Stophammer filter. A feed row uses its newest item date (Known Differences 3) |
| `duration:` | `>5m`, `<3:30`, `3m..5m` | The duration of a track | Stophammer filter for track rows only (Known Differences 4) |
| `is:` | `downloaded`, `partial`, `ready`, `removed` | The Library state of Decision 6, the show readiness of ADR 0059, and the "Removed from feed" mark of ADR 0076 | None |
| `playlist:` | a playlist name | The tracks of that playlist | None |
| `has:` | `split`, `image` | A value block with payment routes, or an image of its own | None |

- `title:` matches the track title and the release title. `release:` matches the release title only.
- The Library search has one query builder for each field. It gives at most 50 tracks.
- `after:` and `before:` include their date. A month includes each day of the month.
- `duration:` applies to tracks. A release row shows when one or more of its tracks match.
- `is:`, `playlist:` and `has:` apply to the Library only. A query with one of them shows no Index rows. The field list marks these fields "Library only".
- `in:index` shows no Library rows. A query with `in:index` and a Library-only field shows no rows, and the field list shows the conflict.
- An excluded `kind:`, `after:`, `before:` or `duration:` has no Index filter. The Index part shows the note of Decision 25.

### 23. The Field List

The field list opens under the search field when the typed text gives a row: the start of a field name, a value after `name:`, or a field error. A field row gives one field, its values and one example, for example `kind:  album, ep, single  ·  kind:single`.

- The focus or a click does not open the list, in an empty field or in a field with text. An empty field shows no list. A click in a field with an open list keeps the list open, and the rows follow the new cursor position.
- A term with no letters shows no field rows, for example after a space, or after a row goes into the text. The list keeps the value rows and the name rows after `name:`, for example after `kind:` with no typed value.
- Each row is one line, and a text that does not fit ends with an ellipsis. The field name, the mark and the reason of an unavailable row stay complete, for example "Not available with in:index". The accessibility label holds the full text. The message of a field error or of a failed request can wrap. The conflict of `in:index` with a Library-only field can also wrap (HitIt rule).
- The example queries stay on the search page (musicindex ADR 0118 R-QUERY-21 item 2).
- While the curator types a field name, the list shows the fields that start with that text.
- After a field name and its colon, the list shows the values of the field:
  - `artist:` shows the matching artist names of the Library and of `GET /v1/artist-names?from=`. The field list sends one such request after each pause.
  - `release:` shows the matching release titles of the Library and of `GET /v1/feeds/by-name?from=`, one row for each title. The request is the same as the `artist:` request, with a different route (musicindex ADR 0112 R-QUERY-19).
  - `host:` shows the matching hosts of `GET /v1/hosts` when the node lists the capability `host_list`. Without it, `host:` shows no value rows. No row shows a count (musicindex ADR 0112 R-QUERY-20).
  - `playlist:` shows the matching playlist names.
  - `kind:`, `in:`, `is:`, `has:` and `role:` show their fixed values.
- The list shows the `role:` row only when the node lists the capability `search_role_filter` (musicindex ADR 0118 R-QUERY-7 item 6).
- The keyboard focus stays in the search field. Up and Down move the selected row. Tab and Enter put the selected row into the text. Escape closes the list. A click on a row puts it into the text.
- A click that is not on the field or the list closes the list, and the field keeps the keyboard focus.
- Enter with no selected row runs the search.
- The list shows the error of a field, for example "after: needs a date, for example 2026-10-01".
- The view model gives each row, its text, its accessibility label and its typed action state. The renderer only composes.
- A shared composite under `src/ui/composites` draws the list. It does not use the popover primitive, because that primitive takes the focus.

### 24. Results Show While The Curator Types

After the curator stops typing for a pause, the search runs against the Library and the Index. Enter runs it at once. A named token holds the pause, 300 ms at first.

- Each run has a generation. The app drops a result of an older generation.
- A text with no word, phrase or correct field runs nothing. A term with `-` counts, so `-remix` runs. The Library part lists each row except the excluded rows, and the Index part sends no request (Decision 25). `-!!!`, `-artist:` and `in:library` alone run nothing.
- The mounted search page updates in place. A run does not add a new page to the navigation stack. Enter, or a click on a result, keeps the page in the stack (Decision 12).
- Each run sends at most three Index requests.
- A live run retains no failed action of ADR 0066. Enter retains it.

### 25. The Index Receives Filters, Never Syntax

HitIt sends the words and the phrases in `q`, and each Index field as its own parameter. Stophammer never parses the field syntax (musicindex ADR 0049 R-QUERY-1 item 4). [Open request 10](../plans/hitit-open-requests.md#10-search-accepts-words-phrases-and-field-filters) asked for these parameters. Stophammer deployed them in release 0.15.0.

- `q` holds the words and the phrases with no `-`. A query with fields and no word sends no `q`.
- `artist:`, `title:` and `release:` give the parameters `artist`, `title` and `release`. Two values of one field join with a space, so each value applies.
- A word or a phrase with `-` gives `not_q`. `-artist:`, `-title:` and `-release:` give `not_artist`, `not_title` and `not_release`. Each value is one exclusion.
- `kind:` gives the parameters of musicindex ADR 0049 R-QUERY-6, which the crate `musicindex-search` builds. `single` gives `kind=unknown` and `tracks=1`. `album` gives `kind=unknown` and `min_tracks=2`. Two `kind:` terms keep the kinds that both have. No shared kind sends no Index request. `ep` sends no Index request, because a count never gives EP.
- `after:` gives `after`, and `before:` gives `before`. Each value is `YYYY-MM-DD`. A day gives that day in both. A month gives its first day in `after:`, and its last day in `before:`.
- `duration:` gives `min_duration` and `max_duration`, in integer seconds. Each limit is included, as `duration:` is.
- Each entity type takes only some filters. A publisher row has no release, kind, date or duration, so `type=publisher` gets no request when the query has one of them. A feed row has no duration, so `type=feed` gets no request for a duration. Stophammer gives `400` for a filter that a type does not take. HitIt sends no such filter. Each type gets its own request, so the run still sends at most three requests.
- A query with exclusions and no positive term sends no request. Stophammer gives `400` with the code `missing_positive_term` for that request. The page shows the note "Music Index needs a word or a field to search for. The Library rows show." The note title has no period at its end: "MusicIndex needs a word or a field to search for".
- The plan options of the crate come from `GET /v1/node/capabilities`. `search_medium` sets `search_medium`, and `search_role_filter` sets `search_role_filter`. `send_exclusions_only` stays off. Until the read answers, each option is off.
- `kind:playlist` gives the feed request with `medium=musicL` (musicindex ADR 0118 R-QUERY-22). With no `search_medium`, it sends no request and the crate gives the note. With `search_medium`, each other feed request has `medium=music,musicL`.
- `role:` gives `role`, and `-role:` gives `not_role`, on the publisher request only (musicindex ADR 0118 R-QUERY-23). With no `search_role_filter`, a query with `role:` sends no request, and the crate gives the note.
- A request with more than 10 exclusions sends nothing. The crate gives the note "Music Index takes up to 10 exclusions".
- An excluded `kind:`, `after:`, `before:` or `duration:` has no parameter. The Index part shows the note "Music Index cannot exclude kind: yet. The Library rows show." The crate `musicindex-search` gives the first sentence. The contract has no `not_` form for these fields.
- The note of the Index part is above the rows, outside their scroll container, so a long list does not hide it and each row keeps its index.

The page never shows Index rows that a filter did not reduce.

These rules of sort apply to the results:

- Results in the scope All have no reverse icon.
- Each selected sort makes one `GET /v1/node/capabilities`, with no cache.
- Each sort can change the rows two times. The page first sorts its rows, and the Index rows then replace them.

### 26. Public Playlists Gives Each Curator One Row

musicindex ADR 0119 R-CURATOR-7 gives the layout of the list. HitIt applies R-CURATOR-8 and R-CURATOR-9 of that ADR with the changes in items 5 to 7. Each rule here is situational. It holds while musicindex ADR 0119 is current.

1. **The curator rows come first.** When the node lists `playlist_links`, the list has one curator row for each row of `GET /v1/feeds/playlist-publishers`. A curator row opens the publisher page of its feed. The list does not show a playlist that has a confirmed link.
2. **"Other playlists" comes after the curator rows.** The heading "Other playlists" comes after the last curator row. Below it are the playlists with no confirmed link. A playlist with a one-way link has the note "(claim)" (musicindex ADR 0081 R-CURATOR-5 item 3 and ADR 0143 R-LINKSTATE-2). Its accessible label ends with ", claim". The curator rows have no heading.
3. **A curator row gives the role, the count and the date.** A row in the Rows view shows the image of the feed, its title and the dot of its first role. Its second line gives the role label, the count of its confirmed playlists and the date of its newest playlist, for example "Curator · 4 playlists · 3 Dec 2026". The count is `two_way_playlist_link_count`, and the date is `newest_playlist_at`. A row with a null date shows no date. A tile shows the image, the title and the dot. The roles come from the `agreed_roles` of the route row and from the `confirmed_publisher` role of each loaded playlist that names the feed with `role_agreement` `both` (musicindex ADR 0081 R-CURATOR-3 items 2 and 5). With no role, the row shows "Feed" with a hollow dot.
4. **The sort and the view do not change.** Newest stays the default sort, and A to Z is the other sort. Tiles stay the default view (Decision 4). With Newest, the curator rows keep the sequence of `playlist-publishers`. With A to Z, they follow the titles of the feeds.
5. **Reverse applies to each part.** The Reverse toggle reverses the curator rows and the rows of "Other playlists". The curator rows stay first. With Newest, a curator row with a null date stays last.
6. **The list waits for `playlist-publishers`.** The list reads each page of `playlist-publishers` before it shows a playlist row. While the read runs, the list shows its loading row. If the read fails, the list shows the error row, and "Try again" reads `playlist-publishers` again.
7. **A curator row has no menu.** The publisher page gives the actions of the feed.
8. **Without `playlist_links`, nothing changes.** When the node does not list `playlist_links`, the list has no curator rows and no heading. It shows each playlist in the sort of the page.

## Known Differences From The Library

Each difference comes from the Index, not from the parser. The values were read on 2026-11-06 with read-only GET calls.

2. **`kind:`.** `kind:ep` sends no Index request, because a count never gives EP (R-QUERY-6). The Library gives `single` to one track, `album` to each other release and no `ep`. Open request 14, part 2, was declined, and its answer gives the filters that an app sends.
3. **`after:` and `before:` on a feed.** The Index compares the newest item date of the feed. The Library compares the release date (Decision 9.1). A track row uses its `pub_date` in both.
4. **`duration:`.** The Index filters track rows only. A query with `duration:` shows no feed rows from the Index. The Library shows a release when one of its tracks matches.
6. **Artist rows.** A query with no word gives artist rows only for the name of its `artist:` term. A query with no word and no `artist:` term gives no artist row.
7. **The first page.** The Index part reads the first page of each type, 20 rows. The Library reads at most 50 tracks.

Differences 1 and 5 closed on 2026-11-07, and the numbers stay so that a citation finds its difference.

## Open Points

- Owner: stophammer. The API puts a link with `role_agreement` `conflict` in `unconfirmed_release_artists` and in its count. Thus a feed page counts the link, and a feed whose links all have `conflict` is in the group "Artists · role from the release". musicindex ADR 0132 item 84 says that such a link does not count. The orchestrator chose on 2026-12-12 that the API removes these links, because a list row has no publisher rows to count from. HitIt reads the API fields and adds no filter of its own. When the stophammer change comes, the agent examines the Artists group and the page of Sir Libre Records again.
- A one-time action "A to Z" or "Newest" for My playlists (musicindex ADR 0098 R-LIST-15 item 5). The action writes a new Curator Order after a confirmation that states that the current order is lost. HitIt does not give it now. The operator decides if HitIt gives it.
- The folders and the subfolders of My playlists (musicindex ADR 0098 Open Point 3). HitIt designs them first. If a feed holds the folders, or Studio shows them, the design goes to the orchestrator before the code.
- A Library row of the search has no agreed roles, because the Library does not store them and `in:library` sends no Index request. Thus a Library feed with the roles `artist` and `label` shows only in Artists (Decision 4). The operator decides between two options: store the agreed roles in the Library, which changes the database schema, or send an Index request for the roles under `in:library`. HitIt does neither now (review of commit `ff78a44`, finding 2, 2026-12-21).

The research request of ADR 0089 leaves these open, and this ADR does not decide them:

- the verbs "Download" or "Get" and "Drop"
- upcoming items in Live
- the other actions of a public playlist
- `in:index` on the results page, which only typed text can reach
- the main row action, shown on each row or only on hover and focus

## Invariants

- No view model exposes the text "Select an item".
- Each destination opens on content or an empty state.
- The now-playing panel renders only while something plays or a show is live.
- Each list page has its own sort, view and scope state.
- The view model gives the list bar its controls, labels and availability. The renderer decides none of them.
- Each control of the list bar keeps its accessibility label and its keyboard reach. "Select" and "Done" give the keyboard focus to the rows (Decision 13).
- A key that moves the focus to a button in a Music column scrolls the column to show that button, with its focus ring. A wheel scroll does not move back to the focused button. A guard in `src/ui/composites/music_column_scroll.rs` holds this.
- A menu trigger and a link pill of a page header take a tab stop, and Enter or Space opens a menu. The menu of a list row stays out of the Tab sequence. A guard in `src/ui/primitives/button.rs` holds this.
- A single is in at most one window group.
- Each single of a window group has the same `SinglesGroupKey`.
- No two singles of one window group are more than one window length apart.
- Albums and EPs are never in a window group.
- Releases with the sort A to Z keeps the Decision 8 groups, with no window.
- The word rules of musicindex ADR 0102 R-WORD-3 and R-WORD-4 hold.
- A level comes from `role_agreement`, `role`, `album_names_as`, `two_way_validated` and the rank of the named feed only. A count, a name match or a credit text never selects it.
- Each level shows in words. Color is never the only difference.
- A release appears one time on one page.
- A stated role that one side gives stays visible, with its side.
- The named feeds of an album keep their RSS sequence.
- The start of a fixed value, such as `has:spl`, is an incomplete value and not an error.
- One parser reads the query text. No other code reads field syntax.
- A Library value goes into SQL only as a bound parameter, with its `LIKE` characters escaped.
- A Library text term matches at the start of a word, as the Index does. "hey" finds "HeyCitizen" and not "They".
- No Index request carries field syntax in `q`.
- Index rows of an entity type show only when Stophammer applies each Index field of the query to that type.
- No Index request holds a filter that its entity type does not accept.
- A result of an older run never replaces the result of a newer run.

## Non-Goals

- The folders and the subfolders of My playlists. The operator set them as a goal on 2026-11-25. A separate decision gives them.
- The audition player and the cue of ADR 0068.
- A Labels destination.
- A new MusicIndex request for the artist levels.
- A grouped query from Stophammer, and a group of albums or EPs.
- A change to the recency order of ADR 0062.
- A change to the sort, view or reverse rules of musicindex ADR 0043.
- Colored chips for the fields in the text. The text stays plain.
- Search operators `OR`, parentheses and fuzzy matches.
- Fields for genre, BPM and key. The Library stores them only as file tags.

## Consequences

- One record owns the Music shell, the item pages, the lists, the selection and the search of HitIt. It has no "Changed by" line.
- The rationale, the operator answers and the rejected alternatives stay in ADR 0126, ADR 0116, ADR 0098 and the six ADRs that ADR 0098 replaced, out of the reading path.
- A guard name or a code comment that cites ADR 0126, ADR 0116, ADR 0098 or one of those six ADRs stays as it is. The decision numbers and the item maps resolve it.
- The curator cannot sort My playlists. A playlist moves only by a drag, "Move up", "Move down" or Alt+Up and Alt+Down in the Rows view.
- A change to a rule here changes this ADR, with a "Changed by" line. A subsequent consolidation follows the same rule when this ADR reaches the limit.

## Verification

Mechanical criteria, each at the layer that owns it:

- The sidebar view model exposes the destinations of Decision 1 in that sequence, and Releases is the default.
- The tab bar view model exposes Decision 1 in a narrow window, and More gives each other destination.
- No view model exposes "Select an item". A situational guard blocks it.
- The list page view model of each page gives the defaults of Decision 4.
- The Public playlists view model gives one curator row for each publisher row, then "Other playlists" with only the playlists that have no confirmed link. Without `playlist_links`, it gives each playlist and no heading (Decision 26).
- The list page view model of My playlists gives no sort menu, no letter bar and no Reverse toggle, and gives the view icons Rows and Tiles. A stored reversed state does not change the sequence (Decision 5).
- The My playlists view model gives the rows and the tiles in the Curator Order. A row in the Rows view has the drag, "Move up" and "Move down". A tile has none of them (Decision 5).
- The scope model puts a downloaded, downloading or failed release in In Library, and a removed release only in All.
- A click on the results scope writes or removes `in:library`, and a type tab does not change the query.
- The panel view model is absent while nothing plays and no show is live.
- The navigation model gives R-NAV-2 items 2 to 4, has one stack for the Music content area, and no view model exposes a breadcrumb. A guard blocks a second navigation stack in a Music screen.
- The Inbox view model lists each track that a show cannot use, with the tracks of the show playlist first.
- A release opened from a Library row and from an Index row builds the same page view model, keyed by its feed GUID.
- The kind of a release follows Decision 7.
- The Releases list view model gives window groups with the sort Newest, and Decision 8 groups with the sort A to Z. It gives one Decision 8 group row for two or more singles of one artist identity, and no group for one single.
- The artist page view model gives the feed level only for a feed GUID, and labels the name level.
- The selection model supports add, range, all and clear, and gives the bar actions with typed availability. The view model exposes the controls of each mode of the list bar, and a test holds them. A guard holds that the first page of the list bar has no frame header action.
- The view model makes the windows by the chain of Decision 9.1. Singles on Oct 20, Oct 15, Oct 8 and Oct 1 with a window of 14 days give one group of three and one single.
- The view model never puts an album or an EP in a window group, and never puts a single with no release date in a group.
- The view model puts a group row at the position of its anchor single, in Releases and in a saved search.
- The group row exposes the artist name, the date span, the count, the state word and the Library count of Decision 9.3.
- The pager view model requests one more page while a window is open, and stops after 5 extra pages. After the cap, the group row exposes the open state, and the count changes when the next page arrives.
- The query of a Releases page runs at most 4 feed detail reads at the same time. It keeps the row order of the list response.
- A Library single takes the latest `pub_date` of its tracks as its release date.
- A saved search view model loads no extra page for a window, and an open group exposes the open state.
- The window group page view model lists the singles newest first. It gives the main action of Decision 9.4 and the link to the Decision 8 group.
- A config with no window value loads with 14 days. The Settings editor accepts 1 to 60, and rejects 0 and 61. A change of the value makes the groups again in the mounted page view model.
- The feed page view model gives the frame title of Decision 11.7 for each row of its table. A feed with an unknown rank gets "Feed", not "Publisher".
- The artists view model gives the level of Decision 11.2 for each `role_agreement` and `album_names_as` combination. Its list rows expose no level text.
- The artist page view model gives the sections of Decision 11.3 in their sequence, with each release one time. A test uses the Sir Libre Records facts of 2026-10-18: 3 agreed `label` links, 3 conflicts of `label` and `recordLabel`, and 1 listed release.
- The release page view model gives a role row only when the agreed role set does not contain `artist`.
- The release view model gives the named feeds in their position sequence, and the artist pages by the rule of Decision 11.6. A test with two agreed `artist` feeds gives the two pages, in the RSS sequence.
- The tests that name ADR 0057 in `src/view_models/artist_groups.rs` and `src/application/queries/name_lists.rs` check the group sequence and the page of each group of Decision 11.8.
- The parser gives the words, the phrases, the fields, the exclusions and the errors of a query text. `artist:jsmovie kind:single after:2026-10-01 -title:remix "night drive"` gives five terms.
- The parser keeps `Re:Union` as one word, and gives an error for `after:yesterday`.
- The Library query builder binds each value as a parameter and escapes `%`, `_` and `\`.
- A Library query with each field of Decision 22 gives the expected tracks from a recorded database.
- A query with a Library-only field gives no Index request.
- A query with an excluded `kind:`, `after:`, `before:` or `duration:` gives no Index request and the note of Decision 25.
- Each field of a query reaches its parameter, and a request holds no filter that its entity type does not accept. Tests in `src/application/queries/search.rs` and `src/view_models/search_results/search_run.rs` hold this.
- No Index request holds a field name in `q`.
- The field list view model gives no row for an empty text or after a space, the matching fields for `ar`, and the values for `kind:`.
- A click opens no field list, in an empty field or in a field with text.
- The field list view model moves the selection with Up and Down, and Tab puts the selected row into the text.
- A result of an older generation does not change the search page view model.
- A saved search with field text gives the same typed query after a restart.

Visual criteria, for the operator, in Light and Dark, at normal and narrow width. [Pending human checks](../pending-human-checks.md) holds each open check.

- The app starts on Releases, and an item opens over its list.
- Back returns to the list at the same scroll position, with the row marked.
- The sidebar and the tab bar reach each destination.
- The Search page, the results page and a saved search show their rows in the sequence of Decision 3.
- The panel opens on Play, and the page does not change.
- Inspect Sources opens as a sheet.
- The singles group, the two artist levels and the logo frame.
- Releases with the sort Newest in Tiles and in Rows, with an artist that has many singles, such as jSmovie: the group tile, its logo frame, title, date span, "n Singles" badge and state word, the "+" of an open group and its change when the next page loads, and the loading state while the pager loads extra pages.
- The window group page and the link to the full group.
- The Settings row of the window length, and the change of Releases after a change of the value.
- HeyCitizen shows "Artist" and its five roles. DETOX shows "Artist · role from the release".
- The frame title of the Sir Libre Records page is "Label". Sir Libre Records shows "As label", "Links that disagree on the role" and "Claims". Its release shows the "Label:" row.
- The field list opens under the field when the typed text gives a row. Each row is one line at a normal and at a narrow width. The focus stays in the field while the curator moves through the list with the keys.
- The values of `artist:` and `playlist:` show and update while the curator types.
- The results change in place while the curator types, with no flash of old results.
- The error text of a field that is not correct, and the note of Decision 25 for an excluded field that the Index cannot apply.
- The list bar is directly above the rows, and the page has no band above its title. Select, act and Done need almost no mouse travel. The mode change is clear. The bar stays in view during a scroll. A narrow window wraps the bar with its two ends on separate lines.

## Item Map

Each decision, section and invariant of [ADR 0126](archive/0126-the-music-shell-pages-lists-and-search.md) has the same number and name here. Only these items change:

| Item of ADR 0126 | Change in this ADR |
| --- | --- |
| Status, the "Changed by" lines | The "Restates" lines of the Status, and the Context |
| Decision 23, the first paragraph and the rule for the focus and the click | The list opens on typed text only. Each row is one line |
| Verification, the rows of the field list | The new rule |
| Item map of ADR 0116 | Not restated. It stays in ADR 0126 |
