# Slice 4: Actions

Goal:      `s`, `v`, `c`, `o` keys and `devboard act` start or focus dev-flow sessions from a ticket.

Diagram:

```mermaid
flowchart LR
  key[TUI key or devboard act] --> actions[actions.rs]
  actions -->|s, no pane| coord[bin/coordinate.sh] --> ws[mux-herdr.sh workspace DIR]
  actions -->|s or c, pane exists| focus[mux-herdr.sh agent DIR]
  actions -->|v| review[mux-herdr.sh workspace ROOT: pr-review]
  actions -->|o| open[open / xdg-open]
```

Steps:

- `src/model.rs` → `Action` kinds `command`, `commands`, `prompt`, `focus`, `note`, with the `types/index.d.ts` fields.
- `src/actions.rs` → `actions(ticket)`: the menu for each stage, as `jira-act.py` `actions()`, with coordinate in place of start.
- `src/actions.rs` → `plan(action, ticket, cfg)`: the shell argv lists. `run()` runs them and stops on the first error.
- `src/local.rs` → `parse_agents`: all Claude panes with status, so `s` can focus a coordinator that exists.
- `src/board.rs` → `local()` also sets `actions`, because they depend on the worktree and ticket folder.
- `src/main.rs` → `devboard act KEY` lists, `devboard act KEY ID [--dry-run]` runs or prints.
- `src/app.rs` → keys `s`, `v`, `c`, `o` on the board and in the ticket view. Result or error on the status line.
- `src/ui.rs` → the footer shows only the keys that the selected ticket has.
- `claude-dev-flow` `scripts/install-hunk.sh` → copy `coordinate.sh` to `bin/`. Increase the plugin `version`.
- `tests/actions.rs` → port the `jira-act.py --selftest` cases, and the dry-run argv of each key.

Notes:

- Mod (read `register.tsx`): `command`/`commands` run as slash commands in the mod's session. Other kinds run `act KEY ID`.
- `s` own ticket (`In Progress`, `Review: mine`): `command` `dev-flow:dev-flow-coordinate`, args `KEY`. Label "Start coordinator" or "Resume coordinator".
- `s` in devboard: a Claude pane with cwd = ticket folder exists → focus it. Else `coordinate.sh KEY <tickets>` → `DIR=`, then the workspace.
- Workspace command: `claude --name KEY '/dev-flow:dev-flow-coordinate KEY'` in `DIR`, label `KEY` (as `jira-act.py` `commands()`).
- `coordinate.sh` (read): `KEY [ROOT]`, makes the tickets git repo and the folder, prints `DIR=` and `CREATED=`. Needs only `git`.
- `v` reviewer: one `command` for each open PR with a local clone, `review-all` (`commands`) when more than one, `note` when not cloned.
- `feedback` (`Review: mine` with a worktree): `prompt` `/dev-flow-feedback` to the worktree, as today. No worktree: `note`.
- `c`: `focus` with `dir` = ticket folder → `mux-herdr.sh agent DIR`. Only when the ticket folder exists.
- `bin` = `${XDG_DATA_HOME:-~/.local/share}/claude-dev-flow/bin`. A missing script: error "run /dev-flow-start once".
- No `pick` kind: the coordinator picks the repos, so `s` needs no repo. No `--repo` flag.

Risks:

- `bin/coordinate.sh` exists only after a dev-flow run with the new `install-hunk.sh`. Until then `s` gives the error above.
- `install-hunk.sh` has uncommitted user changes in the main checkout. The worktree change is one word, so a merge conflict is small.

Done when: `cargo test` passes, and `devboard act API-2062 coordinator --dry-run` prints the herdr focus command.

Handoff:   no `e` and `h` plan edits (slice 5), no notifications (slice 6), mod not switched (slice 7).
