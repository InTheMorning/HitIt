# User Docs Task 001: README, App Overview And Docs Index

Status: Open - the mechanical criteria passed on 2026-12-06. On 2026-12-07 the orchestrator checked the
structure of V2 at `4ed2537`. The render of V2 in a Markdown viewer is open. V1 waits for a person.

## Goal

A user finds the user documents from one place. The README and the app overview agree with the code at the
start of the task. They describe the present only, in Simplified Technical English.

## Authority

- No ADR owns this task. It corrects document defects.
- The [user documentation review](../reviews/2026-11-18-user-documentation-review.md) owns the findings and the
  proposed corrections.
- Operator choice, 2026-12-06: `docs/architecture/app-overview.md` stays in its folder. A user section at the top of
  `docs/README.md` is the entry point.

## Findings In Scope

- README: N-01, N-02, R-05, R-08, R-09, R-10, R-11 and R-13.
- App overview: N-01, A-03, A-05, A-06, A-07 and A-08.

## Required Changes

1. `docs/README.md`: add a section "For users" before all other sections. It links `README.md`,
   `docs/architecture/app-overview.md`, `docs/runbooks/workflows.md`, `docs/runbooks/broadcast-operations.md`
   and `docs/runbooks/arch-package.md`, with one line for each. Do not change the other sections.
2. `README.md`:
   - Settings (N-01, R-05): give the four tabs General, Audio, Library and Diagnostics. Give the sections and the
     row labels from `SettingsGroup::sections` in `src/view_models/settings.rs`. Give the config key only beside
     its row.
   - Keys (N-02): add `Alt+Left`, `Alt+Right`, the `Menu` key, `Alt+Up` and `Alt+Down`. Read each key from
     `src/app/keyboard.rs` and `src/app/menu.rs`. Do not copy a key from the review without a look at the code.
   - Summary (R-08): add the Show page and the playlists.
   - Install (R-09): add an "Install" section before "Run". Give the Arch package first, with a link to
     `docs/runbooks/arch-package.md`. Then give `cargo install --path .`. Put `cargo run --release` and
     `cargo build` in a developer section.
   - Playback (R-10): examine the Audio tab and the first start of commit `4757669`. Then tell how a user turns
     on playback. If the "Show player" row does this, give the row and not the config edit.
   - Previous name (R-11): add one paragraph about the move of the `v4vmm` data folders at the first start.
   - Docs list (R-13): link the user runbooks. Put the developer links in a separate list.
   - Remove each sentence about the project that does not speak to the user. An example is "The current tool is
     not a generic roadmap project or a future media player shell."
3. `docs/architecture/app-overview.md`:
   - Settings (N-01): give the four tabs, as in the README.
   - History (A-03): remove "is no longer a separate tab", "moved" and the other history. Keep ADR numbers only
     in a final section "For developers".
   - CLI (A-05): remove "Phase 2". Give the command list from `help_text` in `src/cli.rs`.
     Alternatively, give only the common commands and tell the user to run `hitit help`.
   - First Run (A-06): add the `v4vmm` move and the startup screen. Read the labels from
     `src/view_models/startup.rs`.
   - Show (A-07): add a Show section with the cards and the Cuelist. Link
     `docs/runbooks/broadcast-operations.md`.
   - Non-goals (A-08): say that the app controls the stream encoder and does not encode audio.
4. Write each changed sentence in STE. Use the skill at `/home/citizen/.agents/skills/asd-ste100/SKILL.md`.
   Keep UI labels, key names, commands, paths and config keys unchanged.

## Exclusions

- Do not change source code. I-02 to I-04 of the review are not in this task.
- Do not change `docs/runbooks/workflows.md`, `broadcast-operations.md` or `arch-package.md`.
  [User docs task 002](user-docs-task-002-workflows-and-runbooks.md) owns them.
- Do not move or rename a file.
- Do not describe the recovery tools of ADR 0121 that the code does not have yet.

## Base components

| Component | Status | Location | Reason |
|---|---|---|---|
| Project README | extend | README.md | It gets the Install section, the four Settings tabs and the missing keys. |
| Docs index | extend | docs/README.md | It gets the section "For users". |
| App overview | extend | docs/architecture/app-overview.md | It gets the corrections of the review. |
| Markdown link checker | reuse | docs/runbooks/check-markdown-links.py | It checks the changed links. |
| STE checker | reuse | /home/citizen/.agents/skills/asd-ste100/scripts/ste_lint.py | It checks the changed prose. |

## Mechanical Acceptance Criteria

| Case | Required proof |
|---|---|
| UD1-01 | `python3 docs/runbooks/check-markdown-links.py README.md docs/README.md docs/architecture/app-overview.md` exits with 0. |
| UD1-02 | Each Settings tab label and row label in the README and the overview occurs as a string in `src/view_models/settings.rs`. The implementer gives the `grep` command and its output. |
| UD1-03 | Each key in the README key list has a binding in `src/app/keyboard.rs` or `src/app/menu.rs`. The implementer gives the file and line for each new key. |
| UD1-04 | Each CLI command in the overview occurs in `help_text` of `src/cli.rs`. |
| UD1-05 | The STE checker run with `--no-heuristics` on the three files reports no finding in a changed line. A UI label, a technical name and a quoted text are exceptions. The implementer lists each remaining finding with its reason. |
| UD1-06 | `git diff --stat` shows changes only in `README.md`, `docs/README.md` and `docs/architecture/app-overview.md`. |
| UD1-07 | `cargo test --test architecture_tests` passes. |

## Visual Acceptance Criteria

These are for the operator. No test proves them.

- V1: a person who has not used HitIt can install the app and open it with the README only.
- V2: the section "For users" is the first content that a reader sees in `docs/README.md`.

## Checks

```bash
python3 docs/runbooks/check-markdown-links.py README.md docs/README.md docs/architecture/app-overview.md
python3 "$HOME/.agents/skills/asd-ste100/scripts/ste_lint.py" --check --no-heuristics README.md docs/README.md docs/architecture/app-overview.md
cargo test --test architecture_tests
```

## Delegate Rules

- The delegate does not commit. It leaves the change in the working tree and reports it.
- The delegate does not make a decision that the review does not give. It stops and reports.

## Rollback

Revert the three files. This task changes no code and no stored data.
