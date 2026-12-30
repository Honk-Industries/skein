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
| `src/goose.rs`, `src/dogs.rs` | Gossamer, Frank, and Wayne (idle desk art; zero CPU once settled) |
| `pretend/` | Scripted simulated backend used by `tests/check.py` to test UI edge cases quickly and offline |

The composer supports multiline input (`Shift-Enter`, `Alt-Enter`, `Ctrl-J`, or trailing `\` before `Enter`) and interactive `@` file completion. `Shift-Tab` cycles core workflow roles, with explicit fork confirmation inside an active thread. `Alt-M`, `Alt-E`, and `Alt-R` open `/model`, `/effort`, and `/role` without clearing the draft.

## Tests

- `python3 app/tests/run.py` builds `target/release` and `target/pretend/release` in parallel and runs both `check.py` and `real.py` under `tmux` with live stderr progress and optional `--json` output.
- `python3 app/tests/check.py` drives the pretend build (`--features pretend`) inside an isolated tmux server, covering layout, citations, resize stability, colors, keyboard navigation, `Ctrl-X` thread switching, and background/restore.
- `python3 app/tests/real.py` drives the real `skein` and `skein-app` binaries end-to-end against a local scripted HTTP model, including subagents, forks, undo, clarification (`ask_user`), zsh completions, and every example in `skein.1`.
- `python3 app/tests/measure.py` reads macOS process wakeups and memory usage to verify idle zero-CPU behavior.

To replay a recorded thread through `check.py`, run:

```sh
skein show -j NAME > thread.jsonl
python3 app/tests/check.py thread.jsonl
```

## Known limitations

- The thread list is a snapshot captured when opened. Open and backgrounded threads update their state through event streams without polling.
- Threads recorded before 2026-12-24 lack directory and timestamp metadata, so those columns remain blank.
- Visual layout has been verified in desktop terminal emulators and tmux; Terminal.app and mobile SSH clients have not been visually audited.
