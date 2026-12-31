# The terminal application (`skein-app`)

Running `skein` with no arguments launches `skein-app`. `skein show` also reuses the application's renderer to print threads to the shell.

The application never opens thread journals directly and never touches provider credentials. It invokes `skein`, consumes its versioned JSON event stream, and renders pages from those events. See [`docs/design/interface.md`](../docs/design/interface.md) for the UI design and [`DESIGN.md`](../DESIGN.md) for the normative guarantees.

## Layout

| Path | Responsibility |
|---|---|
| `src/skein.rs`, `src/skein/world.rs` | Production backend: spawns `skein`, parses versioned JSON streams, and persists unsent drafts and UI state |
| `src/real.rs` | Translates engine events into display models and pages |
| `src/event.rs` | Events, user actions, and the `World` trait separating UI logic from the backend |
| `src/model.rs` | Derived thread, subagent, cost, and clarification state |
| `src/view/`, `src/cited.rs`, `src/code.rs` | Page rendering for conversations, roles, costs, diffs, source citations, and web citations |
| `src/app.rs`, `src/app/` | Key handling, menus, navigation, multi-thread switching (`Ctrl-X`), background/restore, and terminal rendering |
| `src/text.rs`, `src/term.rs`, `src/edit.rs` | Width-aware layout, ANSI/color handling, raw terminal control, and `$VISUAL`/`$EDITOR` integration |
| `src/goose.rs`, `src/dogs.rs` | Gossamer, Frank, and Wayne (optional idle desk art, shown with `--pets`; zero CPU once settled) |

The composer supports multiline input (`Shift-Enter`, `Alt-Enter`, `Ctrl-J`, or trailing `\` before `Enter`) and interactive `@` file completion. `Shift-Tab` cycles core workflow roles for new threads and switches an existing thread between read and edit access. `Alt-M`, `Alt-E`, and `Alt-R` open `/model`, `/effort`, and `/role` without clearing the draft.

## Tests

- `cargo test --offline --locked -p skein-app` runs native Rust unit and headless `App` tests covering layout, citations, editing, paging, draft preservation, consent/stale-state guards, role/MCP editors, hostile output sanitization, and idle art settling.
- `python3 -B -W ignore -m unittest scripts/test_terminal.py` drives the real `skein` and `skein-app` binaries through `tmux` for genuine PTY, signal, scrollback, upgrade, and cross-binary integration boundaries, plus every example in `skein.1`.
- `sh scripts/measure.sh` reads macOS CPU usage, idle wakeups, memory footprint, and CLI startup latency of the real release binaries using standard system tools.

## Known limitations

- The thread list is a snapshot captured when opened. Open and backgrounded threads update their state through event streams without polling.
- Threads recorded before 2026-12-24 lack directory and timestamp metadata, so those columns remain blank.
- Visual layout has been verified in desktop terminal emulators and tmux; Terminal.app and mobile SSH clients have not been visually audited.
