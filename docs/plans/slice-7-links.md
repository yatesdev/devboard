Goal:      [6] Links shows related tickets with kind icons. Enter selects a board ticket, else opens Jira.
Steps:
- src/detail.rs → link rows: kind icon, key, summary, a mark when the ticket is on the board.
- src/detail.rs → right panel: summary, status, what Enter does. Ticket facts: blocked-by badge.
- src/app.rs → Enter on a link: select the board ticket and open its Ticket section, else a Jira link.
- tests/ui.rs → Enter on a board link and on an outside link.
Notes:
- Link kinds come from `parse_extra` (verified on API-2065: parent, is blocked by, relates to).
- Done-like status names (Done, Closed, Resolved): unverified for this Jira site. Used only for the badge.
Risks:
- A blocked-by ticket with another done status still counts as a blocker.
Done when: `cargo test`, clippy, live Links on API-2065: Enter on API-2062 selects it.
Handoff:   None.
