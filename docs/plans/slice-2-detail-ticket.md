Goal:      Detail view: 6 sidebar sections control the right panel. [1] Ticket shows Jira facts.
Diagram:
```mermaid
flowchart LR
  K[keys 1-6 tab j/k J/K] --> A[App section item scroll]
  A --> S[detail::rows sidebar]
  A --> M[detail::main right panel]
  J[acli search fields] --> T[Ticket priority type updated parent]
  T --> S
```
Steps:
- src/model.rs → `Link`, Ticket `priority` `issue_type` `updated` `parent`, derive Default.
- src/source.rs, src/acli.rs → search `--fields` adds priority, issuetype, updated, parent. Parse them.
- src/board.rs → copy the new Issue fields to Ticket.
- src/detail.rs → sections, sidebar rows, right panel, draw. Comments move to [5] tab 2.
- src/app.rs → `section`, `item`, `sub` replace `tab`. Keys 1-6, Tab, j/k, J/K, `[`/`]`.
- src/ui.rs → remove the 3-tab ticket view. `iso_age` for Jira times.
- tests → `..Default::default()` in literals. ui test for sections, port test for new fields.
Notes:
- Live result: search refuses updated and parent. They come from `workitem view`, with comments.
- Field shapes verified on `acli jira workitem view API-2065 --json`: priority.name, issuetype.name, parent.fields.
- The search output has the same shape (unverified until the live `--json` check).
Risks:
- A wide sidebar leaves little room for the right panel on a narrow pane.
Done when: `cargo test`, clippy, and live `devboard --json` shows priority and parent.
Handoff:   Sections 2-6 show only data that exists now. Slices 3-7 fill them.
