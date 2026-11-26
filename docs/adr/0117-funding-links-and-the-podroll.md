# ADR 0117: Funding Links And The Podroll

## Status

Accepted - 2026-11-26. The operator asked on 2026-11-26 that HitIt supports and shows `podcast:funding` and `podcast:podroll`. The orchestrator gave the design of this record to the HitIt session.

- Bar: crosses repositories. The podroll comes from a Stophammer API field, and the funding label comes from the `source_links` of the Stophammer API.
- Uses: ADR 0080 Decision 10 with no change. Stophammer ADR 0082 for the funding rows of `source_links`. Musicindex ADR 0087 for the shown words "Support link", "Support links" and "Recommended music" of the musicindex glossary. Musicindex ADR 0026 R-TOOLTIP-1 for the tooltip. Musicindex ADR 0100 R-FUND-1 (commit `10b3b8d`) for the host name of a link with no label. The orchestrator gave these owners on 2026-11-26.
- Revised: 2026-11-26. Decision 6 closes the open points of the artist feed page and of the medium, after the orchestrator sent the Stophammer API field.
- Source: musicindex-research commit `002b6d0`, `research_notes/music-feeds/funding-and-podroll.md`, the HitIt rows and "Gaps" item 4.

Terms:

- **`podcast:funding`** is a link to a support page in the Podcasting 2.0 namespace. Its parent is the channel or an item. The attribute `url` is necessary. The node text is a label of 128 characters or fewer. This is an established term.
- **`podcast:podroll`** is a list of other feeds that the publisher of a feed recommends. Its parent is the channel. Each child is a `podcast:remoteItem` with `feedGuid`. This is an established term.
- A **link out** is a header button that opens an address in the system browser. This is a project term (ADR 0101 Decision 5).

## Context

- HitIt reads each funding link from RSS and from the `source_links` of the Stophammer API. The library stores each link in `entity_identity_links`, with the label in `raw_json` (`src/rss/subscribe.rs:871`).
- ADR 0080 Decision 10 writes one resolved funding URL into `WPAY`. The track metadata grid shows the rows "Funding" and "RSS feed funding" as text (`src/metadata.rs:1349` and `:1404`). No control opens a funding link.
- The page view facts drop the label. `IdentityLinkFact` (`src/views.rs:28`) has no label field. Only the metadata reader of `src/feed_service.rs:824` reads the label from `raw_json`.
- The header of a release page and of a track page has links out: Website, Nostr, RSS and "Open on musicindex.org" (`src/ui/composites/identity_action.rs`). A click opens the address with `open::that`.
- `fetch_feed_podroll` (`src/rss/enrich.rs:204`) has no caller. It does not read `medium`.
- Stophammer does not keep the podroll. The orchestrator sent that work to the Stophammer session. HitIt gets other feed facts from the Stophammer API.

## Decision

### 1. The Link Facts Keep The Label

`IdentityLinkFact` gets the field `label`. An Index page takes it from `SourceEntityLink.label`. A Library page takes it from `raw_json` with the reader of `src/feed_service.rs`. The two paths use one function.

### 2. The Funding Links Of A Page

- A release page shows the funding links of its channel.
- A track page shows the funding links of its item with the links of the track. It shows the funding links of its channel with the links of the feed, after the feed website and the feed Nostr key. This follows the split of the website links of the track page. The `WPAY` frame keeps the item-over-channel rule of ADR 0080 Decision 10.
- Operator choice, made by the HitIt session on 2026-11-26: a track page also shows the channel links. The website shows only the item links on a track page (musicindex ADR 0100). The orchestrator permitted this difference on 2026-11-26.
- A link shows only when its URL is an `http` or `https` URL of 2,048 characters or fewer (`web_url_value`, ADR 0080 Decision 8).
- The links keep the sequence of the feed. A URL shows one time.

### 3. Each Funding Link Is A Link Out In The Header

- Each funding link is one link out in its group of the page header, after the website and the Nostr key and before RSS.
- The text of the button is the label. A label of more than 32 characters is cut, and ends with "…". A link with no label has the host name of its URL as text, as musicindex ADR 0100 R-FUND-1 does on the website.
- The tooltip gives "Support link: ", the full label, " - " and the host name of the URL, for example "Support link: Support the band - fountain.fm". With no label, the tooltip is "Support link: fountain.fm". The accessibility label is "Open support link: " and the same label and host name.
- A click opens the URL in the system browser, as a Website link does.
- Operator choice, made by the HitIt session on 2026-11-26: the funding links go in the header, because the header holds each other link out of the page. A section for funding links adds a second area for links out.

### 4. The Track Metadata Grid Does Not Change

The rows "Funding" and "RSS feed funding" stay text. They show the value of the `WPAY` frame (ADR 0080 Decision 10), and the grid compares tag values. The header link of Decision 3 opens the link.

### 5. The Podroll Comes From The Index

- HitIt gets the podroll of a feed from the Stophammer API, as it gets `source_links`. HitIt does not read the podroll from RSS.
- `fetch_feed_podroll` and `PodrollEntry` are deleted now. No entry point reaches them.
- When the API field exists, a release page and an artist feed page show the podroll as one section. Decision 6 gives its title. Each row names one recommended feed and opens its page. A subsequent task of this record gives the section, when the orchestrator sends the API field.

### 6. The Podroll Rows

- The title of the section is "Recommended music". It is the shown word of `podcast:podroll` in the musicindex glossary since musicindex commit `6287492` (musicindex ADR 0087 R-WORD-12). Studio ADR 0268 item 13 owns the word, and the website uses the same word (musicindex ADR 0100 R-FUND-2).
- Stophammer ADR 0107 owns the API field: `include=podroll` on `/v1/feeds/{guid}` gives `podroll`. HitIt adds `podroll` to the feed include of the release page and of the artist feed page.
- The rows keep the position sequence. A feed GUID shows one time.
- A row shows the title of the recommended feed, its release artist and its image. With no title, the row shows the host name of the feed URL.
- A click on a row opens the release page of that feed. The click exists only when the node holds the feed, because only then the API gives its title.
- HitIt shows an entry of each `medium`, and the row does not show the medium. Operator choice, made by the HitIt session on 2026-11-26: the publisher of the feed selected each entry, and a medium marker needs a shared word first.
- The artist feed page header shows the channel funding links of Decision 3, before the musicindex.org link.
- Operator choice, made by the HitIt session on 2026-11-26: a Library release page shows no podroll. Its page facts come from the Library database, and the Library does not keep the podroll. The Index release page of the same feed shows the podroll.

## Open Points

1. No musicindex ADR owns the look of a funding link or of a podroll in an app. A shared ADR for the three apps is open. Until it exists, Decisions 3, 5 and 6 are HitIt choices. A new shown word needs a glossary row in musicindex first (musicindex ADR 0087 R-WORD-13).
2. The podroll on a Library release page. It needs a stored podroll or an Index read on each page view.
3. The stored API contract of `tests/architecture_tests.rs` is from Stophammer 0.21.0. The field `podroll` and the type `PodrollEntry` are exceptions in that test until the contract of 0.23.0 replaces it.

## Non-Goals

- No funding editor. HitIt is not a feed editor.
- No funding link in a list row.
- No change of the `WPAY` write.

## Consequences

- A user opens the support page of a release or a song from its header.
- The link facts have one more field, so each test that builds an `IdentityLinkFact` sets the label.
- A long label does not change the fit of the header, because the text of the button has a limit of 32 characters (ADR 0097).

## Verification

Mechanical:

- An Index feed with a funding label gives a release page link out with that label.
- A Library feed gives the same label from `raw_json`.
- A track page gives the item links in the track links and the channel links in the feed links.
- A URL that is not `http` or `https` gives no link out. A repeated URL gives one link out.
- A label of more than 32 characters gives the cut text. No label gives the host name.
- No code in `src` names `fetch_feed_podroll`.

Visual, for the operator, in Dark and Light:

- A release page with a funding link shows the button after Website and before RSS. The tooltip shows the label and the host.
- A click opens the support page in the browser.
- A track page shows the item link with the track links and the channel link with the feed links.
