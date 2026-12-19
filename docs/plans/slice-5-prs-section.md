Goal:      [4] PRs shows CI, review decision, size, and open threads. Cards get a CI mark. Enter opens the PR.
Steps:
- src/model.rs → `PrInfo` (draft, review, size, ci, checks, threads, reviewers), `Check`, `Thread`.
- src/source.rs, src/model.rs → GhPr and Pr hold `info: PrInfo` (Pr flattens it in JSON).
- src/gh.rs → query and parse the new fields.
- src/board.rs → copy `info` to Pr.
- src/ui.rs → `ci_span`, `review_span`. Card PR spans get the CI mark.
- src/detail.rs → PR rows and right panel: checks, size bar, reviewers, open threads.
- src/app.rs → Enter on a PR row opens its URL.
- tests → gh parse of the new fields, PR rows in the UI.
Notes:
- Verified on PR 1952: reviewDecision, additions, deletions, changedFiles, isDraft, statusCheckRollup state and contexts.
- Verified on PR 1938: reviewThreads isResolved, path, line, first comment author login and body.
- `line` null for an outdated thread: unverified. The parse accepts null.
Risks:
- Measured: a load takes 2.9 s, was 1.8 s. It runs in the background.
- A larger GraphQL query can be slower. Check the live board load time.
Done when: `cargo test`, clippy, live `--json` with ci and review, live PRs section.
Handoff:   Threads show only the first comment.
