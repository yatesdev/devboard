# Slice 2: Board TUI

Goal:      `devboard` opens a TUI with stage columns, cards, refresh, and a ticket view with `Ticket` and `Comments` tabs.

Diagram:

```mermaid
flowchart LR
  main -->|no args| app[app.rs: state and keys]
  main -->|comments KEY| json[stdout JSON]
  app -->|thread + channel| load[board::load / Tracker::comments]
  cache[board.json] --> app
  load --> app
  app --> ui[ui.rs: board, ticket view]
```

Steps:

- `Cargo.toml` → add `ratatui = "0.30"` (its default features include the `crossterm` backend).
- `src/source.rs` → `Comment { author, created, body }`, and `Tracker::comments(&self, key)`.
- `src/acli.rs` → `comments()`: run `acli jira workitem view KEY --fields comment --json`, parse it.
- `src/main.rs` → no args starts the TUI. `devboard comments KEY` prints `[{author, created, body}]`, body as Markdown.
- `src/app.rs` → state: board, column, row, view, tab, scroll, comments map, status, load time.
- `src/app.rs` → loads on a thread with a channel: cache first, then a load at start, each 5 min, and on `r`.
- `src/app.rs` → keys: `h/l/←/→` column, `j/k/↑/↓` row or scroll, `Enter`, `Tab`, `r`, `q`/`Esc`.
- `src/ui.rs` → board: one column for each stage, cards (key, summary, `repo#n ✎N`), status line (age, error).
- `src/ui.rs` → ticket view: tab bar `Ticket` and `Comments N`, light Markdown styles, scroll.
- `tests/ui.rs` → render a fixture `Board` with `TestBackend`, and parse a fixture comment JSON.

Notes:

- `acli ... view KEY --fields comment --json` fields: `fields.comment.comments[]` with `author.displayName`, `created`, `body` (ADF). Checked on UI-2245, 0.48 s.
- `created` format: `2026-12-18T10:04:39.447-0500`. Show the first 16 chars with `T` as a space. No date crate.
- Do not use `acli jira workitem comment list`. Its body is plain text that loses links, and it has no date.
- Comments load when the `Comments` tab opens. They stay in the map until `r`. A load error goes to the status line.
- Cache age: file mtime of `board.json` at start, then the time of each good load. `SystemTime` only.
- Markdown styles: `#` lines bold, `- ` and `1. ` lines kept, fenced code dim, `**x**` bold. No Markdown crate.
- `✎N` is `changes + comments` of a PR. Show it only when N > 0.
- Unverified: `ratatui::init()` and `ratatui::restore()` exist in 0.30, and `ratatui::crossterm` re-exports crossterm. Check with `cargo doc` first.
- Cards are clipped to the column width. No wrap in cards.

Risks:

- A panic leaves the terminal in raw mode. `ratatui::init` sets a panic hook (unverified, see Notes).
- The TUI blocks during `acli`. The thread and channel prevent it; test with `r` during a load.

Done when: `cargo test` passes, and `devboard` in a herdr pane shows the 3 columns and opens a ticket's comments.

Handoff:   no `Plan` tab and no markers (slice 3), no actions keys (slice 4), no notifications (slice 6).
