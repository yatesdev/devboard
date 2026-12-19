# Slice 6: Notifications

Goal:      The TUI sends a herdr notification for `● waiting`, a new review request, and new PR feedback.

Diagram:

```mermaid
flowchart LR
  load[board load or 5 s local check] --> snap[notify.rs: snapshot]
  snap --> diff{compare with last snapshot}
  diff -->|events| herdr[mux-herdr.sh notify TITLE BODY]
  diff --> keep[keep snapshot in memory]
```

Steps:

- `src/notify.rs` → `Snapshot` from a `Board`: waiting keys, reviewer keys, feedback count of each PR url.
- `src/notify.rs` → `events(old, new)`: list of (title, body). Only changes, never on the first snapshot.
- `src/notify.rs` → `argv(title, body)`: `mux-herdr.sh notify TITLE BODY`.
- `src/app.rs` → `App.seen: Option<Snapshot>`. After each good network load and each local check, diff and send.
- `src/app.rs` → the cache at start does not seed the snapshot. The first network load does.
- `tests/notify.rs` → two fixture boards give the 3 events. The first snapshot gives none. Unchanged gives none.

Notes:

- `notify` verb (read `mux-herdr.sh`): `herdr notification show TITLE --body BODY --sound request`.
- Events (design, Notifications section):
  - card goes into `● waiting`: `KEY: waiting`, `coordinator waits for you`
  - new key in `Review: reviewer`: `KEY: review request`, the summary
  - feedback (`changes + comments`) of a PR on `In Progress` or `Review: mine` goes up: `KEY: feedback`, `repo#n: +N`
- The coordinator sends `ready` and `question` itself (skill step 13). devboard sends none for them.
- A notify error goes to the status line. It does not stop the board.
- Text mode (`--json`, `act`, `comments`) sends none: only `app::run` calls the notifier.

Risks:

- A board load that fails gives no snapshot. The next good load compares with the last good one, so no event is lost or repeated.

Done when: `cargo test` passes, and the diff of two fixture boards gives exactly the 3 events.

Handoff:   mod not switched (slice 7).
