# User Docs Task 002: Workflows And Runbooks

Status: Ready. Start it after the commit of [user docs task 001](user-docs-task-001-readme-overview-and-index.md).
Task 001 writes the Settings and playback text. This task refers to that text.

## Goal

The workflow and runbook documents give numbered steps for each user task. Each step names the control and tells
what the screen shows after it. Developer text moves out of the user sections. The changed text is in Simplified
Technical English.

## Authority

- No ADR owns this task. It corrects document defects.
- The [user documentation review](../reviews/2026-11-18-user-documentation-review.md) owns the findings and the
  proposed corrections.

## Findings In Scope

- `docs/runbooks/workflows.md`: W-05, W-07 and W-10.
- `docs/runbooks/broadcast-operations.md`: B-02 to B-10.
- `docs/runbooks/arch-package.md`: P-01 to P-03.

## Required Changes

1. `docs/runbooks/workflows.md`:
   - Compare and MusicBrainz (W-05): write numbered steps with the controls "Inspect Sources", "Compare ID3",
     "Apply tags (n)", "Discard staged" and "MusicBrainz Lookup". Read each label in the code first.
   - Playback (W-07): move the developer text about `PlaybackSession`, the mpv IPC socket and `Drop` to the end,
     under the heading "For developers". Keep only the user setup in the user section. Link the Audio tab text
     of task 001.
   - New procedures (W-10): add one procedure for each of these tasks:
     - Make a playlist and put its tracks in sequence.
     - Save a search.
     - Use the Inbox, Live and Public playlists.
     - Back up and restore the database.
2. `docs/runbooks/broadcast-operations.md`:
   - B-02 to B-08 and B-10: apply the proposed correction of each finding. Give the path to each control, for
     example Show, Live Metadata, "Attach".
   - B-09: move "References" and "Verify The Event Recovery Interface" under the heading "For developers" at the
     end.
3. `docs/runbooks/arch-package.md`:
   - P-01: add the sections "Start", "Update" and "Remove".
   - P-02: tell how to turn on playback. Use the same text as the README of task 001.
   - P-03: move "Package Options" and "Package Checks" under the heading "For package maintainers" at the end.
4. Write each changed sentence in STE. Use the skill at `/home/citizen/.agents/skills/asd-ste100/SKILL.md`.
   Keep UI labels, key names, commands, paths and config keys unchanged.

## Exclusions

- Do not change source code.
- W-08 is not in this task. It needs a walk on the Show page first.
- Do not change `README.md`, `docs/README.md` or `docs/architecture/app-overview.md`.
- Do not move or rename a file. You can move a section in a file.
- Do not write a step for a control that the code does not have.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Workflow runbook | extend | docs/runbooks/workflows.md | It gets the steps and the new procedures. |
| Broadcast runbook | extend | docs/runbooks/broadcast-operations.md | It gets the steps and the control paths. |
| Arch package runbook | extend | docs/runbooks/arch-package.md | It gets Start, Update and Remove. |
| Markdown link checker | reuse | docs/runbooks/check-markdown-links.py | It checks the changed links. |
| STE checker | reuse | /home/citizen/.agents/skills/asd-ste100/scripts/ste_lint.py | It checks the changed prose. |

## Mechanical Acceptance Criteria

| Case | Required proof |
|---|---|
| UD2-01 | `python3 docs/runbooks/check-markdown-links.py docs/runbooks/workflows.md docs/runbooks/broadcast-operations.md docs/runbooks/arch-package.md` exits with 0. |
| UD2-02 | Each quoted control label in a new or changed step occurs as a string in `src/`. The implementer gives the file and line for each label. |
| UD2-03 | Each CLI command in a new or changed step occurs in `help_text` of `src/cli.rs`. |
| UD2-04 | Each config key in a new or changed step occurs in `src/config.rs` or in a module of `src/config/`. |
| UD2-05 | The STE checker run with `--no-heuristics` on the three files reports no finding in a changed line. A UI label, a technical name and a quoted text are exceptions. The implementer lists each remaining finding with its reason. |
| UD2-06 | `git diff --stat` shows changes only in the three runbooks. |
| UD2-07 | `cargo test --test architecture_tests` passes. |

## Visual Acceptance Criteria

These are for the operator. No test proves them.

- V1: the operator does one new procedure of W-10 in the app. Each step gives the screen result that the document
  tells.
- V2: the operator does "Create An Event" in the broadcast runbook. The control path of each step is correct.

## Checks

```bash
python3 docs/runbooks/check-markdown-links.py docs/runbooks/workflows.md docs/runbooks/broadcast-operations.md docs/runbooks/arch-package.md
python3 "$HOME/.agents/skills/asd-ste100/scripts/ste_lint.py" --check --no-heuristics docs/runbooks/workflows.md docs/runbooks/broadcast-operations.md docs/runbooks/arch-package.md
cargo test --test architecture_tests
```

## Delegate Rules

- The delegate does not commit. It leaves the change in the working tree and reports it.
- The delegate does not make a decision that the review does not give. It stops and reports.

## Rollback

Revert the three files. This task changes no code and no stored data.
