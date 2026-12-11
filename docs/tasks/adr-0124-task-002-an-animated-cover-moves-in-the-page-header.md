# ADR 0124 Task 002: An Animated Cover Moves In The Page Header

## Status

Implemented - 2026-12-11. Visual checks V1 to V3 are open. It corrects defect 3 of the [agent walk of 2026-12-11](../reviews/agent-walk-2026-12-11.md) (section 30 V3 of the pending human checks).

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
| Image cache | extend | src/media/image_cache.rs | A still request must reject an animated GIF cache hit. |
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

## Implementation report

The Index detail image loader takes the animation request and the current motion setting.
Its load key contains the URL and the selected animation form.
Index release and track headers request animation. Index rows and podroll rows request still covers.

Library release and track headers resolve their own image on each render.
They use the existing Library thumbnail loader, with animation requested independently of the pointer.
Library rows keep their pointer-controlled animation.
The track inspector no longer stores an image from the initial page selection.

The cache search found a defect in `peek_static`.
Its fallback could return a GIF from the animated cache after the header loaded.
The cache excludes that GIF from still requests.
This required an extension of the existing cache component. No new component was added.
The test loads a two-frame GIF, then requests its still form and checks the first frame.

Three situational architecture guards cover the header requests, row requests, motion setting, different keys and Library image slots.
The existing theme bridge refreshes open windows when the desktop motion setting changes.
The loaders read that setting on each render, so an open page selects the correct form.

Validation on 2026-12-11:

- `cargo fmt --check`: Green.
- `cargo clippy --all-targets -- -D warnings`: Green.
- `cargo test --lib adr_0124_task_002`: Green, one cache regression test.
- `cargo test --lib adr_0101_header_glow_m2_animated_cover_keeps_its_frames_and_delays`: Green, one animated-glow test.
- `cargo test --test architecture_tests --quiet`: Green, 426 guards.
- The base component table check and `git diff --check`: Green.

The STE checker reported dictionary flags for software terms and unchanged prose.
Confirmed defects in the changed prose were corrected.

The agent did not start the app, as the operator requested. Visual checks V1 to V3 stay open.

## Operator visual check

These checks need a desktop session, network access and a scratch Library.

1. Compile the desktop binary with `cargo build --bin hitit`.
2. Prepare the scratch directories in the terminal:

   ```sh
   cover_check_dir="$(mktemp -d "$HOME/hitit-cover-check.XXXXXX")"
   export XDG_CONFIG_HOME="$cover_check_dir/config"
   export XDG_DATA_HOME="$cover_check_dir/data"
   export XDG_CACHE_HOME="$cover_check_dir/cache"
   ```

3. Start HitIt with `target/debug/hitit` from that terminal.
4. Open an Index release with an animated cover, such as "18 Sundays".
5. Move the pointer away from the cover. Make sure that the cover and glow move (V1).
6. Download the release to the scratch Library. Open its Library release page.
7. Make sure that the cover and glow move with the pointer elsewhere (V2).
8. Open a track with an animated cover. Make sure that its cover and glow move.
9. Keep the page open. Enable reduced animation in the desktop settings.
10. Make sure that the cover and glow stop on their first frame (V3).
11. Disable reduced animation. Make sure that the cover and glow move again without navigation.
12. Do the motion-setting changes again on the Index release page and the Library release page.
13. Close HitIt. Set the desktop motion setting to its initial value.
14. Remove the scratch data with `rm -r -- "$cover_check_dir"`. Close the terminal to discard its environment changes.

Incorrect: the header needs pointer input, a still request moves, or navigation is necessary after a motion-setting change.
