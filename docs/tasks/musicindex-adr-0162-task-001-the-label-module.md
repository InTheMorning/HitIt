# Musicindex ADR 0162 Task 001: The Label Module

Status: Implemented - 2026-12-24. Parts 1 and 2 are complete. M1 to M8 are Green.

- Owner: musicindex ADR 0162 R-LANG-1 to R-LANG-4 and R-LANG-8 (musicindex commit `e06ebd4`).
- Plan: [translations phase plan](../plans/musicindex-adr-0162-translations-phase-plan.md), packet 001.

## Goal

One module gives each HitIt label from a Fluent file. The Inbox view model is the example that the next packets follow.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| System language list | reuse | `Cargo.toml` | The crate `sys-locale` 0.3 has `get_locales()`, which gives the ordered list |
| Fluent file reader and plural rules | reuse | `Cargo.toml` | The crates `fluent-bundle` 0.16 and `unic-langid` 0.9 are declared |
| Language of the name order | reuse | `src/view_models/name_order.rs` | It stays without a change. It owns the name order and the dates |
| Label module | new | `src/localization.rs` | Searched `src/` and `../musicindex-lib`: no code reads a Fluent file |
| Guard helpers | reuse | `tests/architecture_tests.rs` | `read_source`, `manifest_path` and the Rust token scan exist |

## Rules

1. `src/localization.rs` has no renderer type. A view model can call it.
2. The English files are `src/assets/locales/en/<area>.ftl`. The binary contains them (`include_str!`). This task makes `shell.ftl` only.
3. A key starts with the name of its file, for example `shell-inbox-tracks-title`.
4. `label(key) -> &'static str` gives a message with no value. The app selects its language one time, so the module can keep each such text for the life of the process. It must not leak memory again for each call.
5. `message(key, values) -> String` gives a message with named values. A value is a count or a text. Use a small type for it, with `From` conversions for `usize`, `&str` and `String`. The type of `fluent-bundle` does not show outside the module.
6. The language is the first language of the system list that has HitIt files. A tag with a region uses its base language, for example `fr-CA` uses `fr`. If no language agrees, the language is English. A tag that is not valid is ignored. Only English has files now.
7. When the selected language has no text for a key, the module gives the English text. A key that is also absent in English is a program defect: the module writes the key to stderr one time and gives the text "Text not available". It never shows the key or an empty text.
8. A unit test uses English, whatever the language of the computer is. Follow the `cfg!(test)` method of `system_locale()` in `src/view_models/name_order.rs`.
9. Call `set_use_isolating(false)`, so that a text contains no invisible direction mark.
10. The `values` counts select the plural form through the Fluent selector (`[one]` and `*[other]`). Do not call `NUMBER` with fraction digits. Do not write a number format function. Put one comment at the place where `set_formatter` goes in part 2.
11. Write no language type of your own that is public. Keep the selected `unic_langid::LanguageIdentifier` private in the module. Part 2 replaces it with `Language` of `musicindex-language`.

## The Inbox

Move each shown literal of `src/view_models/inbox.rs` to `shell.ftl`. One sentence is one message. The words stay the same, with this one exception:

- The accessibility label "Apply updates to 1 feed has changes" is incorrect English. Use "Apply updates to 1 feed" and "Apply updates to 2 feeds".

Do not call `files_text` from `inbox.rs`. Give each Inbox message its own plural form. Do not change `src/view_models/tag_update.rs`.

## Files To Change

- `src/localization.rs`, `src/lib.rs`, `src/assets/locales/en/shell.ftl`, `src/view_models/inbox.rs` and `tests/architecture_tests.rs`.
- `src/ui/shells/library/inbox.rs` only if a type change makes it necessary.

Do not change `docs/`, `AGENTS.md`, `Cargo.toml`, `Cargo.lock` or `src/assets/tokens.json`. Do not commit. Do not run the app.

## Acceptance Criteria

Mechanical. Name each new test `adr_0162_*`:

- M1: a guard in `tests/architecture_tests.rs` compares each language folder with the English folder. Its message has this form: "musicindex ADR 0162 R-LANG-8: `fr` has no text for `shell-inbox-tracks-title`. Add the key to the French file." A test with two sample texts proves that the comparison finds an absent key.
- M2: a guard finds each call of `label(` and `message(` of the module in `src/`. The key is a string literal, and it is in the English files. Its message names the key and the file. It also fails for an English key that no code uses.
- M3: a guard proves that each key starts with the name of its file, and that a key is in one file only.
- M4: with a sample French text that lacks a key, the module gives the English text.
- M5: language selection: `fr-CA` with French files gives French. `de`, then `fr`, gives French. `en-US`, then `fr`, gives English. `C`, an empty list and an invalid tag give English.
- M6: the Inbox messages are correct for the counts 1 and 2, with the full text in the assertion. No text contains U+2068 or U+2069.
- M7: two calls of `label` for one key give the same pointer.
- M8: each file of `src/assets/locales/en/` parses with no error and is in the list of the module.

Do not change an existing assertion about an English text, except for the one accessibility label.

Checks, one Cargo run at a time:

```bash
cargo fmt -- --check
cargo clippy --offline --locked --all-targets -- -D warnings
cargo test --offline --locked --lib adr_0162
cargo test --offline --locked --lib inbox
cargo test --offline --locked --test architecture_tests
```

Prose and comments use Simplified Technical English: `/home/citizen/.agents/skills/asd-ste100/SKILL.md`.

## Part 2: The Number Form And Quebec French

The lib commit is `d4f48c38f9ab300d83f691d20228982f1341a6d2`. Before the run, the main session moves the pin of each musicindex-lib crate to it and adds the crate `musicindex-language` to `Cargo.toml`. A part 2 run changes `src/localization.rs`, `src/view_models/value_routes.rs` and `tests/architecture_tests.rs` only. Part 1 is complete: do part 2 only. The sections "Files To Change" and "The Inbox" are for part 1. The checks are those of "Acceptance Criteria", and in place of the `inbox` run, run `cargo test --offline --locked --lib value_routes`.

- `build_bundle` calls `bundle.set_formatter(Some(language.number_formatter()))`. Write no number function and no adapter. Remove the comment about part 2. Do not set `minimum_fraction_digits`.
- `Language` of `musicindex-language` replaces the private `LanguageIdentifier` selection. Use `unic_langid` only where `fluent-bundle` needs it.
- A function `pub(crate) fn language() -> Language` gives the language that the HitIt labels use. With English files only, it gives `Language::En`, whatever the system language is.
- `BoostRoutes::new` of the lib now has a second argument, the language. In `src/view_models/value_routes.rs`, give it `localization::language()`. Without this change, the crate does not compile. The other lib text functions wait for packet 012.
- A test gives the full text of a message with a count for 0, 1, 2 and 1,000. In English, 1,000 shows as "1,000". With a sample French text, it shows the French separator.

Part 2 also adds the lookup of Quebec French (operator choice of 2026-12-24):

- For the system language `fr-CA`, the module looks in `fr-CA`, then `fr`, then English. This replaces the example of rule 6. For `fr` and each other French region, it looks in `fr`, then English.
- The guard M1 compares `fr` with English. It compares `fr-CA` with `fr`, and it fails when a `fr-CA` key has no `fr` key. An English key that is absent in `fr-CA` is correct.
- A French file set without `fr-CA` files is sufficient for `fr-CA`. The language is then `Language::FrCa`, and each text comes from `fr`.
- Tests with sample texts prove the two rules, and that a key absent in `fr-CA` and `fr` gives the English text.
- `Language::from_tag` gives English for a French tag while the lib has no French text. Thus the module selects `Language::Fr` or `Language::FrCa` directly for the number format of a French file.

## Visual

- V1: the Inbox page shows the same text as before in its three sections. The main session walks this on Xvfb. No operator check is necessary for part 1, because each visible text is the same.

## Agent Walk - 2026-12-24

The main session walked the Inbox on Xvfb with a scratch Library and `LANGUAGE=fr_CA:en`. The Updates section showed "Updates", "1 file has tags that differ from the stored metadata." and "Update 1 file". Each label was in English.

The scratch Library gave no feed update and no Setup item, so the walk did not show them. The tests M6 prove their texts.

The Releases page showed "23 déc." beside English labels. Packet 014 of the plan corrects this.
