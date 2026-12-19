# Slice 1: Text mode load

Goal:      `devboard --json` prints the `Board` JSON from `acli` and `gh` through the traits, and writes the cache.

Diagram:

```mermaid
flowchart LR
  cfg[config.toml] --> main
  main -->|Tracker| acli[AcliTracker: acli]
  main -->|CodeHost| gh[GhCodeHost: gh api graphql]
  acli --> board[board.rs: stages, ADF, PR roots]
  gh --> board
  board --> out[stdout JSON]
  board --> cache[board.json cache]
```

Steps:

- `Cargo.toml` → crate `devboard`, deps `serde` (derive), `serde_json`, `toml`. No other crate.
- `src/config.rs` → read `config.toml`, expand `~`, fail with a one-line error when missing.
- `src/model.rs` → `Board`, `Ticket`, `Pr`, `Action` with the field names of `types/index.d.ts`.
- `src/source.rs` → `trait Tracker` (`me`, `search`), `trait CodeHost` (`prs`), plain `Issue`, `GhPr`, `Me`.
- `src/acli.rs` → `AcliTracker`: parse `auth status` `Email:`/`Site:`, run the search, map fields.
- `src/gh.rs` → `GhCodeHost`: one aliased query, 6 keys a chunk, title/branch key match, feedback count.
- `src/adf.rs` → port `adf_md` and `markdown` (collapse 3+ newlines, trim).
- `src/board.rs` → stage rule, skip `CLOSED` PRs, PR `root` from `paths.repos`, `jira` link action only.
- `src/main.rs` → `--json` (load, write cache, print), `--json --cached` (exit 3 with no cache), exit 1 on error.
- `tests/port.rs` → port the `--selftest` cases for key match, feedback, ADF, stage, and the PR row.

Notes:

- Source `jira-status.py` (jira-incremental): JQL, `match_prs` regex `(?<![A-Z0-9])KEY(?!\d)` with case ignored, `feedback` rules.
- Rust `regex` has no look-around. Do the match by hand: find the key with case ignored, check the char before and after.
- GraphQL fields (from `github_prs`): `title headRefName number url state repository {name}`, `reviews(last: 50)`, `comments(last: 50)` with `author {__typename login}`.
- Search query: `org:<org> is:pr K1 OR K2 ...`, alias `c<i>`, `type: ISSUE, first: 100`, plus `viewer {login}`.
- `acli` search fields: `key,summary,status,assignee,description`. `--fields key` alone gives `null` rows (checked 2026-12-18).
- `acli` field paths (from `jira-status.py`): `fields.status.name`, `fields.assignee.emailAddress`, `fields.assignee.displayName`, `fields.description`.
- Stage: `Review and Test` + assignee email = me gives `Review: mine`, else `Review: reviewer`. `In Progress` stays. `hidden` is 0.
- Ticket `worktree` and `root` are `null` in this slice (slice 3 fills them). `repos` lists the git dirs in `paths.repos`.
- Ticket `url`: `https://<site>/browse/<KEY>`. PR `state` in lower case.
- Unverified: `acli` prints `[]` or nothing for zero results. Treat empty stdout as `[]`, as `jira-status.py` does.

Risks:

- The hand-made key match differs from the Python regex. The ported self-test cases catch it.
- `gh` or `acli` not logged in. The error must name the tool and the fix in one line.

Done when: `cargo test` passes, and `cargo run -- --json | jq '.tickets | length'` prints a number with exit 0.

Handoff:   no TUI (slice 2), no briefs or markers (slice 3), actions only `jira` (slice 4), no comments (slice 2).
