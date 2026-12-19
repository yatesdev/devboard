# Goal
A Rust Jira board TUI (`devboard`) that shows my tickets with their dev-flow state, starts coordinator sessions, and has a `--json` text mode.

Design: `claude-dev-flow/docs/superpowers/specs/2026-12-18-devboard-design.md` (branch `worktree-devboard-design` until merged).

# Contracts
<!-- one line each, shared interfaces only. Link to detail. -->
- `devboard --json` prints `Board` with the field names of `jira-incremental/types/index.d.ts`. Extra optional `Ticket` fields: `ticketDir`, `marker`.
- Stages: `In Progress`, `Review: mine`, `Review: reviewer`. `hidden` is always 0.
- Data only through `trait Tracker` (`me`, `search`, `comments`) and `trait CodeHost` (`prs`). One `acli`/`gh` implementation each.
- Config: `${XDG_CONFIG_HOME:-~/.config}/devboard/config.toml` (`[jira]`, `[github]`, `[paths]`). Cache: `${XDG_CACHE_HOME:-~/.cache}/devboard/board.json`.
- dev-flow scripts only from `${XDG_DATA_HOME:-~/.local/share}/claude-dev-flow/bin/` (`mux-herdr.sh`, `prompt.sh`, `coordinate.sh`).
- Ticket folder: `<paths.tickets>/<KEY>/` with `PLAN.md` and `inbox.md`. The board never writes `PLAN.md` content itself.
- Plan edit prompt: `/dev-flow-coordinate KEY plan-edited`, through `prompt.sh <ticket folder>`.
- Actions: `kind` values of `jira-act.py` (`link`, `command`, `commands`, `prompt`, `pick`, `note`). `devboard act KEY [ID] [--repo NAME] [--dry-run]`.

# Slices
<!-- [x] done, [>] current, [ ] open. Add as Na after N, do not renumber. -->
1. [x] Text mode load: `devboard --json` from `acli` and `gh` through the traits, and the cache
2. [x] Board TUI: stage columns, cards, refresh, cache age, ticket view with `Ticket` and `Comments` tabs, `devboard comments KEY`
3. [x] Coordinator state: briefs, ticket folder, `PLAN.md` and `inbox.md` parse, `herdr agent list`, markers, `Plan` tab
4. [>] Actions: `s`, `v`, `c`, `o`, `devboard act`, and `coordinate.sh` in dev-flow `bin/`
5. [ ] Plan edits: `e` and `h`, and the dev-flow `PLAN.md` write rule and `plan-edited` step
6. [ ] Notifications: `● waiting`, new review request, new PR feedback
7. [ ] Mod switch: `register.tsx` in `jira-incremental` runs `devboard --json` and `devboard act`

# Handoff
<!-- open gaps only, max 5 bullets. Rewrite at each slice close. -->
- The design spec is on the claude-dev-flow branch `worktree-devboard-design`, not on `main`.
- Slice 3 left: no action keys (slice 4). `merged` in `# Repos` is read as `pr`, but the coordinator contract does not list it.
- `● waiting` was tested on fixtures only. No coordinator was idle at stop 8 or 11 during the live test.
- Comment render was tested on a fixture and with `devboard comments UI-2245`. The TUI was tested in a narrow pane only.
- Unverified: what `acli` prints for zero results. Empty output is read as `[]`.
