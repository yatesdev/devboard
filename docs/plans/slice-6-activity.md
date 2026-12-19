Goal:      [5] Activity tab lists the inbox lines, newest first, unread marked. Comments is the second tab.
Steps:
- src/local.rs → `InboxLine` and `parse_inbox`: time, repo, type, text of each tab-separated line.
- src/detail.rs → Activity rows: type icon, age, repo, text, unread in bold. Right panel: the full line.
- tests/ui.rs → Activity rows, unread mark, `]` switches to Comments.
Notes:
- inbox.md: 4 tab-separated fields, read count from `Inbox read: N` in PLAN.md (verified, API-2062).
Risks:
- None new. The tabs and `[`/`]` exist since slice 2.
Done when: `cargo test`, clippy, live Activity on API-2062.
Handoff:   Reading a line in devboard does not change `Inbox read:`. The coordinator owns it.
