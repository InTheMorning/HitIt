# Musicindex ADR 0162 Translations Phase Plan

## Status

Active - 2026-12-24. This plan is advisory. It states no rule. Musicindex ADR 0162 (musicindex `6289a45`) owns the rules R-LANG-1 to R-LANG-8. Musicindex `cf9c2d6` adds R-LANG-10, the credit roles, and `3ce9222` gives its French names. Packets 001 to 012 and the credit roles are implemented. They use musicindex-lib `2547789`. Packets 013 and 014 wait for other repositories.

## Goal

HitIt keeps its own labels in Fluent files, with English as the source and the fallback. Fluent is a file format for translated text with named values and plural forms. After the last packet, a French file can ship with no change in a view.

## Non-Goals

- No French text. The French words wait for the glossary of musicindex (R-LANG-6). The section "Quebec French" gives the words that the operator chose.
- No language picker (R-LANG-3 item 4).
- No change of an English word, unless one message replaces joined parts or a plural made by hand.
- No translation of the texts of R-LANG-7. They include feed content, log lines, diagnostics text, query fields and the text of a boost record.
- No translation of the CLI.
- No second language type. The crate `musicindex-language` gives the type `Language`.

## Sources

- The rules: musicindex ADR 0162 at `6289a45`.
- The orchestrator session accepted three more suite rules on 2026-12-24. The website session adds them to ADR 0162:
  1. HitIt translates the sentence. A cause from a program, a server or the service layer stays in English as a named value. A cause that HitIt selects gets its own message.
  2. A Diagnostics screen has translated labels, buttons and instructions. Its report text stays in English.
  3. The CLI stays in English.
- The crates: the orchestrator session sent the choice on 2026-12-24. The choice is `fluent-bundle` 0.16, `unic-langid` 0.9 and `musicindex-language`.
- The counts: a script found the text literals at HitIt `7c2990b`. The script is heuristic, so each count is approximate. It found 2,562 interface literals, and 2,080 of them are different. About 98 locations make a plural by hand.

## Structure

These are session choices of 2026-12-24.

- The files are `src/assets/locales/en/<area>.ftl`, with one file for each area of the sequence table. The binary contains the files, so the packages get no new file.
- A key starts with its area, for example `show-end-button`. The same words with a different function get a different key, because French can need two texts.
- One module, `src/localization.rs`, reads the files, selects the language and gives a text for a key and its values. It has no renderer type, so a view model can call it.
- The app selects the language one time, at startup, from the ordered list of `sys_locale::get_locales()`. It takes the first language that has HitIt files. If there is none, it uses English.
- HitIt gives this same language to each musicindex-lib function. Thus the labels and the shared sentences agree.
- A unit test uses English, whatever the language of the computer is.
- `fluent-bundle` adds no group sign and no decimal sign. The module calls `set_formatter` with `Language::number_formatter()` of `musicindex-language`. HitIt writes no number function of its own. `minimum_fraction_digits` stays `None`, because `Some(0)` gives `2.` in version 0.16.0.
- The module stops the invisible direction marks that `fluent-bundle` puts around a value, because a copied text must not contain them.

## Sequence

The first packets contain the screens that a person uses in each session. The startup, repair and Diagnostics files are last. "Literals" is the approximate count of the area.

| Packet | Area | Files | Literals | State |
|---|---|---|---|---|
| [001](../tasks/musicindex-adr-0162-task-001-the-label-module.md) | The module, the guards and one small file as the example (`src/view_models/inbox.rs`) | `src/localization.rs`, `src/assets/locales/en/`, `tests/architecture_tests.rs` | 13 | Implemented |
| [002](../tasks/musicindex-adr-0162-task-002-the-shell-labels.md) | Shell: sidebar, toolbar, status bar, menus, keys, page titles, events | `src/app.rs`, `src/app/keyboard.rs`, `src/app/menu.rs`, `src/view_models/workspace/`, `src/view_models/app_events.rs`, `src/view_models/download_progress.rs` | 184 | Implemented |
| [003](../tasks/musicindex-adr-0162-task-003-the-library-and-list-labels.md) | Library and lists: rows, selection, removal, groups, artist lists | `src/view_models/library.rs`, `list_page.rs`, `library_removal.rs`, `singles_group.rs`, `selection_action_bar.rs` and the other list files | 350 | Implemented |
| [004](../tasks/musicindex-adr-0162-task-004-the-item-page-labels.md) | Item pages: release, track, artist, publisher, payments | `src/view_models/entity_detail.rs`, `track_detail.rs`, `publisher_page.rs`, `release_page.rs`, `value_routes.rs`, `src/ui/composites/tag_badge.rs` | 283 | Implemented. The packet also gave a type to the message of `ActionStatusMessageDisplay::subscription` |
| [005](../tasks/musicindex-adr-0162-task-005-the-search-labels.md) | Search and saved searches | `src/view_models/search_results/`, `search_field_list.rs`, `src/app/search_dispatch.rs` | 159 | Implemented |
| [006](../tasks/musicindex-adr-0162-task-006-the-player-and-playlist-labels.md) | Player, playlists and Live | `src/view_models/queue_now_playing.rs`, `playlist_rss_check.rs`, `public_playlists.rs`, `live_page.rs`, `src/app/playback_bar.rs` | 194 | Implemented |
| [007](../tasks/musicindex-adr-0162-task-007-the-show-labels.md) | Show cards, cue and event report | `src/view_models/show.rs`, `show/event_report.rs`, `audition.rs`, `src/app/show.rs`, `show_instance.rs`, `src/ui/composites/show_detail_panel.rs` | 577 | Implemented |
| [008](../tasks/musicindex-adr-0162-task-008-the-studio-labels.md) | Studio live items | `src/view_models/show/studio.rs`, `show/studio_edit.rs`, `src/app/studio_*.rs` | 150 | Implemented |
| 009 | [Settings, sound setup, DJ grants, cached files](../tasks/musicindex-adr-0162-task-009-the-settings-labels.md) | `src/view_models/settings.rs`, `cached_files.rs`, `audio_setup.rs`, `src/app/settings.rs`, `src/ui/composites/dj_grants.rs` | 160 | Implemented |
| 010 | [Tags and the metadata grid](../tasks/musicindex-adr-0162-task-010-the-tag-and-metadata-labels.md). See "The Two Uses Of A Metadata Name" | `src/view_models/tag_update.rs`, `track_metadata_grid.rs`, `src/metadata.rs`, `src/track_compare.rs` | 75, and about 66 in `src/metadata.rs` | Implemented |
| 011 | [Startup, repair, Diagnostics and the texts of a download result](../tasks/musicindex-adr-0162-task-011-the-startup-repair-and-diagnostics-labels.md) | `src/view_models/startup.rs`, `startup/`, `maintenance.rs`, `log_view.rs`, `src/app/startup.rs`, `src/app/bootstrap.rs` | 417 | Implemented |
| 012 | The language parameter of each musicindex-lib text function | Each call of a lib text function | Not counted | Implemented. Each call gives `localization::language()`. The compiler finds a call with no language, so the packet has no task file |
| Credit roles | The shown name of each credit role (R-LANG-10) | `src/view_models/role_words.rs`, `entity_detail.rs`, `track_detail.rs`, `playlist_rss_check.rs` | None | Implemented on 2026-12-26. The row ids, the tags and the stored values keep the feed role. HitIt shows no group name. A French reader sees the French names after packet 013. The packet has no task file |
| 013 | The French files and the Quebec French differences | `src/assets/locales/fr/`, `src/assets/locales/fr-CA/` | None | Waits for the musicindex glossary |
| 014 | Dates and times in the language of the labels. See "The Language Of A Date" | `src/view_models/format.rs`, `src/view_models/status_bar.rs`, `src/localization.rs` | None | Waits for the new text of R-LANG-5 |

Packets 002 to 011 run one after the other. They use the same build and the same file list in `src/localization.rs`. Packet 012 came with the revision `4e98f3e` of musicindex-lib.

## Quebec French

Operator choice of 2026-12-24, relayed by the orchestrator session: the suite gets a Quebec French text, `fr-CA`. ADR 0162 R-LANG-2 items 3 to 5, R-LANG-3 item 6 and R-LANG-8 item 4 own the rules.

- The lookup sequence is `fr-CA`, `fr`, then English. Each other French region uses `fr`.
- HitIt keeps the region of the system language. It gives musicindex-lib the full tag `fr-CA`, also for dates and numbers.
- The `fr-CA` files hold only the messages that differ from `fr`.
- The guard fails when a `fr-CA` message has no `fr` message. It does not ask for each English key in `fr-CA`.
- The words are in the French column of the musicindex glossary, `docs/glossary.md`. The mark `[fr-CA: WORD]` gives a Quebec word.

Packet 001 implements the lookup and the guard. Packet 013 makes the files of the two languages.

## The Two Uses Of A Metadata Name

In `src/metadata.rs`, a field name such as "Title" is a key and a shown label at the same time. At least eight functions compare the English name. `src/metadata_service.rs` and `src/view_models/track_metadata_grid.rs` compare it also. If a packet translates the name at its source, these comparisons fail.

Thus the English name stays the key. Packet 010 translates it only where a view model shows it. `TrackMetadataGridVm::field_label` already does this for one name: the key "Value Routes" shows "Payments".

Shown, and thus translated in the view model:

- About 47 field names, for example "Title", "Release date" and "Contributors".
- The 8 group headings of the constant `ID3V24_FRAME_GROUPS` and its neighbors, and "Other metadata".
- The summaries, for example the count of contributors, the count of tracks, "Untitled", "Embedded transcript" and "Yes". Each summary becomes one message with values. If a function also compares or writes a summary, the packet stops and reports it.

Internal, and never translated:

- The names of tag frames, for example `TXXX:…`, `COMM:…`, `USLT:…` and `SYLT:…`.
- The role and instrument names that the code compares, for example "lead artist" and "bass guitar".
- The relation names of MusicBrainz, for example "official homepage".
- Each value that HitIt writes to a tag file or to the database.

## The Language Of A Date

The orchestrator session sent a new rule on 2026-12-24, and the website session adds it to R-LANG-5. A client formats a date and a number in the language of its labels, which is the tag that it gives to musicindex-lib. Thus a system in German with no German file shows English labels and English dates.

- At this time, `format.rs` and `status_bar.rs` use `system_locale()`. Packet 014 gives them the tag of the labels.
- The tag keeps the region of the system when the languages agree. Thus `en-GB` keeps the British date form. For German with no German file, the tag is `en-US`, the fallback that HitIt has now.
- The name order stays with the language of the reader (musicindex ADR 0053 R-LIST-12). `system_locale()` stays for it.
- The check line of ADR 0124 says that the date uses the language of the system. Packet 014 changes that line in the same commit.

## Checks

Mechanical, in packet 001:

1. A guard compares each language file with the English file (R-LANG-8). Its message names the rule, the language, the key and the correction. A test with two small sample files proves that it finds an absent key, because no French file exists now.
2. A test proves that each key in the code is in the English files.
3. A test proves that a missing key in a different language gives the English text (R-LANG-2).
4. A test proves the language selection for `fr-CA`, for a list whose first language has no file, for `C` and for an empty list (R-LANG-3).
5. A test proves the forms for the counts 0, 1, 2 and 1,000, and that a text has no direction mark.

Mechanical, in each area packet:

1. The existing view model tests pass with the same English text. A changed English text is in the task file with its reason.
2. The count script finds no interface literal in the files of the packet, other than the exceptions that the task file names.

Manual, by the main session: the diff has no sentence of joined parts and no plural by hand (R-LANG-4).

Visual, by an agent on Xvfb and then by the operator: the screens of the packet show the same text as before. For packet 013, a person who reads French examines the text and its fit.

## Open Points

1. The service layer has about 2,010 literals. Some screens can show one of them as a full sentence, not as a cause. Each area packet lists these texts, and the main session decides each one. These files have such sentences: `src/library/saved_searches.rs` (005), `src/library/downloads.rs`, `src/library/download_queue.rs` and `src/runtime/playlist_rss_check.rs` (006), `src/runtime/studio_live_items.rs` (008), and `src/runtime/tag_update.rs` (010).
2. Fluent files and `src/assets/tokens.json` are in the same folder. `tokens.json` stays a copy of musicindex-assets, and no packet changes it.
3. The RSS check stores the result sentence of each feed in `rss_check_feed_results.message`. The sentence stays in English, and the page shows it as a cause. A translated sentence needs a stored type for each result, which is a schema change. The operator can ask for it after packet 013.
