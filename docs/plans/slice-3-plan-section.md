Goal:      [2] Plan lists the slices with a state mark and a progress bar. The right panel shows PLAN.md at the slice.
Steps:
- src/local.rs → `Slice` and `parse_slices`: `N. [m] text` lines under `# Slices`, with line numbers.
- src/local.rs → `slice_state`: `[x]` gives done, else the state of the repo that the text names.
- src/detail.rs → Plan rows: mark, number, text, state. Title: progress bar and count.
- src/detail.rs → right panel: PLAN.md from the selected slice, its block highlighted (wrap made a scroll offset wrong).
- tests/local.rs → parse and state test. tests/ui.rs → Plan rows on a temp PLAN.md.
Notes:
- The coordinator writes one slice for each repo, and seldom marks `[x]` (verified in 4 real plans).
- A slice names its repo by base name or full path (verified: API-2062 path, API-2065 name).
Risks:
- A slice that names no repo shows no state.
Done when: `cargo test`, clippy, and live Plan section on API-2065.
Handoff:   `e` and `h` work as before, from any section.
