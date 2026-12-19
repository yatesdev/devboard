# Slice 3: Coordinator state

Goal:      Cards show the worktree and coordinator marker. The ticket view gets a `Plan` tab with `PLAN.md`.

Diagram:

```mermaid
flowchart LR
  briefs[$BRIEFS/*/*.md] --> local[local.rs]
  plan[tickets/KEY/PLAN.md] --> local
  inbox[tickets/KEY/inbox.md] --> local
  herdr[herdr agent list] --> local
  local -->|worktree, root, ticketDir, marker| board[Board]
  board --> ui[cards, Plan tab]
  board --> json[--json]
```

Steps:

- `src/model.rs` → `Ticket` gets `ticketDir` and `marker`, optional, left out of JSON when `None`.
- `src/local.rs` → `worktree(briefs, key)`: own brief by key in file name, its `Worktree:` line.
- `src/local.rs` → `parse_plan(text)`: `# Repos` lines (state, repo path, last) and `Inbox read: N`.
- `src/local.rs` → `unread(inbox, n)`: lines after N, tab split into (time, repo, type, text).
- `src/local.rs` → `idle_dirs()`: `herdr agent list`, `claude` agents with `agent_status` `idle`, their `cwd`.
- `src/local.rs` → `marker(repos, unread, idle)`: the design table, first rule that applies wins.
- `src/board.rs` → `local(&mut Board, &Config)`: fill `worktree`, `root`, `ticketDir`, `marker`. Call it after each load.
- `src/app.rs` → each 5 s, run `board::local` on the main thread. `Tab` cycles 3 tabs.
- `src/ui.rs` → marker on the card and in the ticket header. `Plan` tab reads `PLAN.md` at draw time.
- `tests/local.rs` → fixture briefs and ticket folders: worktree, plan parse, unread, each marker rule.

Notes:

- Brief (read 2026-12-19): `$BRIEFS/<repo>-<hash>/<slug>.md`, line `Worktree: <path>`. Skip `review-*`, `*.pr.md`, `*.review.md`.
- `BRIEFS` = `${XDG_DATA_HOME:-~/.local/share}/claude-dev-flow/briefs`. Key match in file name with `has_key`.
- `root`: the worktree path before `/.claude/worktrees/`, else the first PR `root` (as `jira-status.py` `local()`).
- `# Repos` line (read in 3 real folders): `- [state] <repo path> | branch | WT | brief | last`. The repo is a full path.
- `inbox.md` (read in 2 real folders): `time<TAB>repo path<TAB>type<TAB>text`, one report on each line.
- `merged` occurs in API-2077 but the skill never writes it. Treat `merged` as `pr`. Show an unknown state as its text.
- Marker order: `● waiting` (idle, no lines or all `planned`), `● question`, `● review`, `working`, `planning`, `pr`.
- Marker text names the repo: `● question (platform-api)`, with the basename of the repo path.
- `herdr agent list` (verified): `.result.agents[]` with `agent`, `agent_status` (`idle`, `working`), `cwd`. Under 10 ms.
- No herdr, or herdr fails: no `● waiting`. The other markers still come from the files.

Risks:

- A `cwd` with a different form (symlink, trailing `/`) misses the match. Compare canonical paths.
- `PLAN.md` read at each draw costs disk reads. It is one small file, read only in the `Plan` tab.

Done when: `cargo test` passes, and the TUI shows `pr` on API-2062 and its `PLAN.md` in the `Plan` tab.

Handoff:   no action keys (slice 4), no plan edits (slice 5), no notifications (slice 6).
