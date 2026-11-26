# ADR 0117 Task 001: Funding Links In The Header

Status: Implemented - operator visual checks open, 2026-11-26.

## Goal

A release page and a track page show each funding link as a link out in the header. The text is the funding label. A click opens the link in the system browser. The dead podroll reader is deleted.

## Authority

- [ADR 0117](../adr/0117-funding-links-and-the-podroll.md) Decisions 1 to 5 own this task.
- ADR 0080 Decision 10 owns the `WPAY` write. This task does not change it.
- The `rust-dev` skill applies to each Rust change. The STE skill at `/home/citizen/.agents/skills/asd-ste100/SKILL.md` applies to each code comment.

## Recorded Facts

A ChatGPT search found these facts at HitIt `d3d7055` on 2026-11-26. The main session examined each item marked "examined".

- `IdentityLinkFact` (`src/views.rs:28`) has no `label` field. `From<api::SourceEntityLink>` (`src/views.rs:223`) drops `link.label`. Examined.
- `EntityIdentityLinks::from_source_facts` (`src/views.rs:337`) builds `website_url` and `nostr_npub` from the facts. Examined.
- `local_identity::facts_for_owner` (`src/local_identity.rs:18`) maps each stored row to an `IdentityLinkFact` and drops `raw_json`. Examined.
- `source_link_from_local` (`src/feed_service.rs:824`) reads the label from `raw_json` with `serde_json`. Examined.
- `subscribe_service.rs:850` maps local facts back to API links.
- `web_url_value` (`src/metadata.rs:392`) accepts only an `http` or `https` URL. Examined.
- `EntityActionKind` (`src/view_models/entity_detail.rs:42`), `IdentityActionDisplayKind` (`:73`) and `EntityActionVm::identity_display` (`:525`) project an action into a header button. Examined.
- `IdentityLinksVm::actions` (`src/view_models/entity_detail.rs:690`) gives Website and Nostr for a release page. The release page adds RSS at `:901`.
- `TrackDetailVm::identity_actions` (`src/view_models/track_detail.rs:376`) gives the track group. The feed group is at `:540` to `:580`. It returns `None` when the feed has no website and no Nostr key. Examined.
- `IdentityActionKind` and `identity_action_button` (`src/ui/composites/identity_action.rs:20` and `:69`) draw the button. `kind.label()` is a static text. Examined.
- The click handlers are in `src/ui/shells/entity.rs:194`, `src/ui/shells/track.rs:151` and `src/ui/shells/release_page.rs:367`. Each calls `open::that` for a link out. Examined.
- `fetch_feed_podroll` and `PodrollEntry` (`src/rss/enrich.rs:199` to `:230`) have no caller. `src/rss/mod.rs:11` and `:12` export them.

Operator choice, made by the main session on 2026-11-26 after the orchestrator answer: the shared words "Support link" and "Podroll" of musicindex ADR 0087, and the host name for a link with no label (musicindex ADR 0100 R-FUND-1). The first run used "Support". The main session changed the text function.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Link facts | extend | `src/views.rs` | `IdentityLinkFact` gets `label`. `EntityIdentityLinks` gets the funding links. |
| Stored label reader | extend | `src/feed_service.rs` | Move the `raw_json` label reader into one function that `local_identity.rs` and `feed_service.rs` both call. |
| Local fact mapper | extend | `src/local_identity.rs` | It sets `label` from `raw_json`. |
| URL check | reuse | `src/metadata.rs` | `web_url_value` gives the `http` and `https` rule. |
| Entity actions | extend | `src/view_models/entity_detail.rs` | Add the kind `OpenFunding` and the display kind `Funding`. |
| Track page actions | extend | `src/view_models/track_detail.rs` | Add the item funding links and the channel funding links. |
| Identity button | extend | `src/ui/composites/identity_action.rs` | Add the kind `Funding`, with a text and a tooltip from the view model. |
| Header click handlers | extend | `src/ui/shells/entity.rs` | Open a funding link as a Website link. The same change applies in `src/ui/shells/track.rs` and `src/ui/shells/release_page.rs`. |

## Required Changes

1. **The label.** Add `pub label: Option<String>` to `IdentityLinkFact`. `From<api::SourceEntityLink>` copies the trimmed label, and an empty label gives `None`. `facts_for_owner` gets the label from `raw_json` with the shared reader. The local-to-API mapping at `src/subscribe_service.rs:850` keeps the label.
2. **The funding links.** Add `pub funding: Vec<FundingLink>` to `EntityIdentityLinks`, with `FundingLink { url: String, label: Option<String> }`. `from_source_facts` takes each fact with `link_type == "funding"` in the sequence of the facts. The URL goes through `web_url_value`. A fact with no valid URL is skipped. A URL that is in the list is skipped.
3. **The text.** One pure function in the view model layer gives the text of the button, the tooltip and the accessibility label of a `FundingLink`:
   - Text: the label. With no label, the text is the host name of the URL (musicindex ADR 0100 R-FUND-1). A text of more than 32 characters (Unicode scalar values) is cut to 31 characters and ends with "…".
   - Tooltip: "Support link: ", the full label, " - ", and the host name of the URL, for example "Support link: Support the band - fountain.fm". No label gives "Support link: fountain.fm". The host name is the part after `://` and before the first `/`, `?` or `#`, without user information and without the port.
   - Accessibility label: "Open support link: " and the same label and host name.
4. **The release page.** `IdentityLinksVm::actions` adds one `OpenFunding` action for each funding link, after Nostr. RSS stays after them.
5. **The track page.** The track group adds the funding links of the track identity after its Nostr action and before the musicindex.org action. The feed group adds the funding links of the feed after its Nostr action, and the group shows when the feed has a funding link but no website and no Nostr key.
6. **The button.** `IdentityActionKind::Funding` has no icon. Its text and its tooltip come from the view model, through `IdentityActionDisplay` and `IdentityActionButtonDisplay`. The tooltip shows at once, as the musicindex.org tooltip does. Each shell opens the URL with `open::that`, as for Website.
7. **The podroll reader.** Delete `fetch_feed_podroll`, `PodrollEntry`, the helper `podroll_entries` and their exports in `src/rss/mod.rs`. Delete each import that becomes unused.

## Do Not Change

- No change of `WPAY`, `funding_url_from_links` or the track metadata grid (ADR 0117 Decision 4).
- No change of the Website, Nostr, RSS and musicindex.org actions, other than the position of the new actions.
- No new crate dependency.
- No database migration. The label stays in `raw_json`.
- No `git commit`, `git add`, `git stash` or `git checkout`. The main session reviews the diff and commits.

## Acceptance Criteria

Mechanical:

- M1: a test of `views.rs` proves that an API link with a label gives an `IdentityLinkFact` with that label, and that a blank label gives `None`.
- M2: a test proves that a stored row with `{"label":"Tip jar"}` in `raw_json` gives the label "Tip jar" through `facts_for_owner`.
- M3: a test of `EntityIdentityLinks::from_source_facts` proves the sequence, the skip of a `ftp:` URL, and one entry for a repeated URL.
- M4: a test of the text function proves a short label, a label of 40 characters (31 characters and "…"), no label (the host name), and a URL with a port and a path ("fountain.fm").
- M5: a test proves that the release page actions are Website, Nostr, the funding links, then RSS.
- M6: a test proves that a track page gives the item funding link in the track group and the channel funding link in the feed group, and that a feed with only a funding link gives a feed group.
- M7: `grep -rn "fetch_feed_podroll\|PodrollEntry" src tests` gives no line.
- M8: `cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test --lib`, `cargo test --test architecture_tests` and `cargo build --bin hitit` pass.

Visual, for the operator, in Dark and Light:

- V1: a release page with a funding link shows the button after the website and before RSS. The tooltip shows the label and the host at once.
- V2: a click opens the support page in the browser.
- V3: a track page shows the item link with the track links and the channel link with the feed links.

Agent walk on Xvfb, Dark, 2026-11-26, with the Index feed Pixel Palace (`d1dca4bb-1966-59d7-9aff-c1eda9f31fb7`). The orchestrator gave this feed. It has one channel funding link with the label "Support the Show".

- V1, the sequence: passed. The release page header shows Website, "Support the Show", RSS and "Open on musicindex.org".
- V1, the tooltip: open. On this Xvfb display, no button shows a hover color or a tooltip, and the musicindex.org tooltip also does not show.
- V2: open. The sandbox cannot open a browser.
- V3, the feed links: passed. The track page "Jorfest 2026" shows the group "Pixel Palace" with "Pixel Palace website" and "Support the Show".
- V3, the item links: open. The orchestrator found no music feed with an item funding link.
- Light: open.

Operator check, 2026-11-26, with Pixel Palace:

- V1, the tooltip: passed. The tooltip of "Support the Show" is "Support link: Support the Show - www.paypal.com".
- V2: passed. A click opens the PayPal page in the browser.
- Light: passed for V1 and V2.
- V3, the item links: open. No music feed with an item funding link is known.
