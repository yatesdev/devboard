# Goal
devboard: a card board plus a lazygit-style detail view with 6 sidebar sections, switched by `b`.

# Contracts
- `devboard --json`: new Ticket and Pr fields are additive, `#[serde(default)]`, so old caches and the mod still load.
- Detail sections, in order: 1 Ticket, 2 Plan, 3 Repos, 4 PRs, 5 Activity │ Comments, 6 Links.
- Detail keys: `1`-`6` or Tab section, `j`/`k` item, `J`/`K` scroll, `[`/`]` section tab, Enter item action.
- Global keys: `b` board or detail, `c` coordinator, `s` `v` `o` `e` `r` `q` as before.
- Look: rounded borders, green focus, Nerd Font icons. Reference code: branch `spike/styles`, `src/styles.rs`.

# Slices
1. [x] Card board: style 2 cards with green focus, key bar, `b` and Enter open the detail view.
2. [x] Detail frame and [1] Ticket: sections control the right panel. Priority, type, epic, updated.
3. [x] [2] Plan: slices with ✔ ▶ ○ and a progress bar. Right panel PLAN.md. `e`, `h`.
4. [x] [3] Repos: plan state, herdr agent status, commits ahead, dirty files. Enter opens the session.
5. [x] [4] PRs: CI checks, review decision, +/− lines, open threads. CI dot on the cards.
6. [>] [5] Activity │ Comments: inbox lines and Jira comments as section tabs, `[` and `]`.
7. [ ] [6] Links: parent epic, issue links, sub-tasks. Enter selects the ticket or opens Jira.

# Handoff
- `acli workitem search` refuses `updated`, `parent`, `issuelinks`, `subtasks`. One `workitem view` per opened ticket gives them, with comments.
- Sprint (`customfield_10020`) and story points (`customfield_10016`) IDs are not verified. Not used.
- The PR query adds about 1.1 s to a load (2.9 s, was 1.8 s, measured). Option: fetch checks and threads per PR.
- The user may drop the inbox (Activity tab) later.
