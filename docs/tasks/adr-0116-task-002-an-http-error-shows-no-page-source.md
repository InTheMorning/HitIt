# ADR 0116 Task 002: An HTTP Error Shows No Page Source

## Status

Ready - 2026-12-11. It corrects defect 5 of the [agent walk of 2026-12-11](../reviews/agent-walk-2026-12-11.md).

Operator choice, 2026-12-11: the defect gets a fix task.

## Goal

When MusicIndex sends an error with an HTML body, the page shows the HTTP status and no HTML.

## Authority

[ADR 0116](../adr/0116-the-music-shell-pages-lists-and-search.md) owns the lists and their error rows. `AGENTS.md` §Conventions tells that a MusicIndex response is untrusted input. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports.

## Recorded Facts

Each fact is from HitIt `55472e8`, read on 2026-12-11 by the main session.

- `response_text_with_status` (`src/api.rs`, near line 1789) puts the full body in `HttpStatusError`. `HttpStatusError::fmt` (near line 1833) writes "METHOD failed with HTTP STATUS: BODY".
- Many queries in `src/application/queries/` make their error text from this error. `recent_releases_status_row` (`src/view_models/index_name_list.rs`, near line 474) shows it in the error row of Releases. Thus the defect is not only on Releases.
- `src/application/queries/search.rs` (near line 628) and `src/application/queries/public_playlists.rs` (near line 221) read only the status from the type.
- A `400` reply to a search has a body that tells what is incorrect in the query. This text must stay.

## Change

1. `HttpStatusError::fmt` selects the detail from the body:
   - A JSON body with a text in its error field: give that text. Read the field names of the stored contract in `tests/fixtures/`.
   - A short plain text with no markup, with a maximum of 200 characters: give that text.
   - Each other body: give no body. The text is then "METHOD failed with HTTP 503 Service Unavailable".
2. The type keeps the methods `is_bad_request` and `is_not_found`. Remove the field `body` if no code reads the full text.
3. Examine each place that reads the old text "failed with HTTP", and keep its result.
4. Documents in the same change: the status and the report of this file, and a section in [pending human checks](../pending-human-checks.md) with the visual criterion.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| HTTP status error | extend | src/api.rs | Each MusicIndex request uses it, so one change corrects each page. |
| Error row of the lists | reuse | src/view_models/index_name_list.rs | It shows the detail with no change. |

## Mechanical Criteria

1. A test: HTTP 503 with an HTML body gives the status text and no `<` character.
2. A test: HTTP 400 with a JSON error body gives the text of the error field.
3. A test: a plain text of more than 200 characters does not show.
4. A test: the error row of Releases for criterion 1 holds "HTTP 503" and no HTML.
5. The commit checks of `AGENTS.md` pass.

## Visual Criteria

- V1: with a test endpoint that sends HTTP 503 and an HTML body, open Releases. The error row shows the sentence, the status and "Try again", with no HTML.
