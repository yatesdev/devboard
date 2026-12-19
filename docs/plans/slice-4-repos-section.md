Goal:      [3] Repos shows each repo session: plan state, herdr agent, commits ahead, changed files. Enter opens it.
Steps:
- src/local.rs → RepoLine gets `branch` and `wt`. `Git` and `git_state(wt)`: ahead, dirty, log, diff stat.
- src/detail.rs → `repos(t)`: plan repo lines, else the brief worktree. Rows and right panel.
- src/app.rs → `panes`, `git` cache, `git_due`. Enter on a repo row focuses its Claude pane.
- src/app.rs run loop → refresh `git` for the open ticket on open and each local tick.
- tests/local.rs → git_state on a temp repo. tests/ui.rs → Repos rows and Enter.
Notes:
- Merge-base: `git rev-parse --git-path devflow-mb` file, else `origin/HEAD` (as `hunk.sh`, verified on API-2065).
- 3 git calls take 56 ms on API-2065 (measured), so they run only for the open ticket.
- herdr agent_status values seen live: done, idle, working.
- `mux-herdr.sh agent WT` focuses the Claude pane with cwd WT (read in the script).
Risks:
- git runs on the UI thread. A slow repo delays keys by its git time.
Done when: `cargo test`, clippy, and live Repos section on API-2065.
Handoff:   No git data on the board cards.
