# Slice 5: Plan edits

Goal:      `e` edits `PLAN.md` in `$EDITOR` and prompts the coordinator. `h` opens the full plan in Hunk.

Diagram:

```mermaid
flowchart LR
  e[e key] --> copy[copy PLAN.md to temp] --> editor[$EDITOR on copy]
  editor --> cmp{PLAN.md changed meanwhile?}
  cmp -->|yes| keep[keep copy, show path]
  cmp -->|no, copy changed| back[copy back] --> prompt[prompt.sh DIR plan-edited]
  h[h key] --> split[mux-herdr.sh split DIR hunk diff empty-tree]
```

Steps:

- `src/edit.rs` → `edit(dir, editor)`: copy to temp, run editor, compare, copy back. Returns `Unchanged`, `Saved`, or `Conflict(temp)`.
- `src/actions.rs` → `edited_prompt(dir, key)` and `hunk(dir)`: the argv lists for `prompt.sh` and `mux-herdr.sh split`.
- `src/app.rs` → `e`: leave the TUI (`ratatui::restore`), run `edit`, start it again, prompt on `Saved`, result on the status line.
- `src/app.rs` → `h`: run the Hunk split. Both keys need a ticket folder, else an error.
- `src/ui.rs` → footer shows `e edit` and `h hunk` when the ticket has a folder.
- `claude-dev-flow` `skills/dev-flow-coordinate/SKILL.md` → step 5 rule for the second argument `plan-edited`.
- `claude-dev-flow` root `PLAN.md` and `CLAUDE.md` → "the coordinator and the user write `PLAN.md`".
- `claude-dev-flow` `plugin.json` → version 0.4.6.
- `tests/edit.rs` → fixture editors (no change, change, change while open) and the argv of `e` and `h`.

Notes:

- `split` verb (read `mux-herdr.sh`): `split DIR CMD`, needs `$HERDR_PANE_ID`. devboard runs in a herdr pane, so it has it.
- Hunk command: `hunk diff 4b825dc642cb6eb9a060e54bf8d69288fbee4904 --watch -- PLAN.md` (empty tree, verified 2026-12-18).
- Editor: `$VISUAL`, else `$EDITOR`, else `vi`. Run as `sh -c "$EDITOR \"$1\"" sh FILE`, so an editor with flags works.
- Compare the full text, not a hash. `PLAN.md` is small. No hash crate.
- Prompt text: `/dev-flow-coordinate KEY plan-edited`, through `prompt.sh DIR` (contract line in `PLAN.md`).
- Before the go, all `# Repos` lines are `[planned]` (skill step 5, stop 11). The step must not commit or treat the edit as the go.
- After the go, step 12 commits the plan. Then `plan-edited` sends a changed slice or contract to `[working]`/`[review]` repos, as step 13 `contract` does.
- A failed prompt (no coordinator pane): keep the saved file, show the `prompt.sh` error. Do not start a coordinator.

Risks:

- The TUI must give the terminal back fully to the editor. `ratatui::restore` then `ratatui::init` again.
- The user's editor can be a GUI that returns at once (`code` with no `--wait`). Then `edit` sees no change. Out of scope.

Done when: `cargo test` passes, and `e` with `EDITOR` as a script that appends a line prompts the coordinator (dry: argv).

Handoff:   no notifications (slice 6), mod not switched (slice 7).
