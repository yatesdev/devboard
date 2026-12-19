Goal:      The card board replaces the plain board. `b` and Enter open the detail view.
Steps:
- src/ui.rs → theme helpers, card board, key bar, restyled ticket view from spike `styles.rs`.
- src/ui.rs → remove the old `card`, `board`, `status`, `marker`.
- src/app.rs → `b` opens or closes the detail view of the selected ticket.
- tests/ui.rs → board test checks the card titles, the badges, and the key bar.
Notes:
- Spike branch `spike/styles` commit 3e3209f has the reference code (verified, live in herdr).
Risks:
- Nerd Font glyphs render as boxes without the font. The user has it (user statement).
Done when: `cargo test` and `cargo clippy` pass, and the board renders live in herdr.
Handoff:   The detail view keeps the 3 old tabs until slice 2.
