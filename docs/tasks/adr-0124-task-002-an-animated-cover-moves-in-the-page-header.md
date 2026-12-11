# ADR 0124 Task 002: An Animated Cover Moves In The Page Header

## Status

Ready - 2026-12-11. It corrects defect 3 of the [agent walk of 2026-12-11](../reviews/agent-walk-2026-12-11.md) (section 30 V3 of the pending human checks).

Operator choice, 2026-12-11: the cover moves in the page header. With reduced motion, it stays on its first frame.

## Goal

The header cover of an item page moves together with its glow when the cover is animated.

## Authority

[ADR 0124](../adr/0124-the-design-language-follows-the-shared-rules.md) Decision 4 owns the header art and the glow, with musicindex ADR 0028 R-ART-6. The `rust-dev` skill applies to each Rust change. Write each comment in Simplified Technical English (`~/.agents/skills/asd-ste100/SKILL.md`).

An implementer does not commit. It leaves the change in the working tree and reports.

## Recorded Facts

Each fact is from HitIt `55472e8`, read on 2026-12-11 by the main session.

- `index_remote_detail_hero_image` (`src/app/search_dispatch.rs`, near line 1860) reads `peek_static` and passes `false` to `FetchThumbnail::new`. Thus each image from it is still.
- The same function gives the covers of the rows and the podroll rows (near line 1510). Other callers are in `src/app/publisher_dispatch.rs`, `src/app/name_level_dispatch.rs` and `src/app.rs`.
- `remote_detail_thumbnails` has the URL as its key. It holds no fact about animation.
- `thumbnail_for_url` (`src/library/app_impl.rs`, near line 2704) takes the parameter `animated`, examines `Environment::allows_motion()` and has the key (URL, animated).
- The Library detail page builds its covers near line 6970 of `src/library/app_impl.rs`. It asks for the animated image only for the cover below the pointer. Thus a Library release page can have the same defect. No walk examined it.

## Change

1. `index_remote_detail_hero_image` gets the parameter `animated`. It uses the method of `thumbnail_for_url`: the motion setting, `peek` or `peek_static`, and a key of (URL, animated).
2. The header cover of each Index item page asks for the animated image. The rows and the podroll rows ask for the still image.
3. The Library release page and the Library track page ask for the animated image for their header cover, with no pointer on it. The rows keep their present behavior.
4. A change of the motion setting while a page is open changes the cover in place.
5. Documents in the same change: the status and the report of this file, and section 30 V3 of [pending human checks](../pending-human-checks.md).

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Index detail image | extend | src/app/search_dispatch.rs | It gets the parameter `animated`. |
| Library thumbnail | reuse | src/library/app_impl.rs | `thumbnail_for_url` has the motion check and the key. |
| Image cache | reuse | src/media/image_cache.rs | `peek` and `peek_static` give the two forms. |
| Thumbnail fetch | reuse | src/application/queries/images.rs | `FetchThumbnail` takes the form as a parameter. |

## Mechanical Criteria

1. A test: with motion permitted, the header cover of an Index release page requests the animated form, and its rows request the still form.
2. A test: with reduced motion, the header cover requests the still form.
3. A test: with motion permitted, the header cover of a Library release page requests the animated form with no pointer on it.
4. A test: the still form and the animated form of one URL have different keys.
5. The commit checks of `AGENTS.md` pass.

## Visual Criteria

- V1: open an Index release page with an animated cover, for example "18 Sundays". The cover and the glow move.
- V2: download that release and open its Library page. The cover and the glow move with no pointer on the cover.
- V3: turn on reduced animation in the desktop settings. The cover and the glow stay still.
