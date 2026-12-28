# The terminal application

`skein` without arguments opens this application. `skein show` also uses it to print a thread as text. Its design is described in [`docs/design/interface.md`](../docs/design/interface.md), and the guarantees it has to keep in [`DESIGN.md`](../DESIGN.md).

| Source | Purpose |
|---|---|
| `src/skein.rs` | The production backend. Runs `skein` as a subprocess, stores unsent drafts, and never opens a thread's files |
| `src/real.rs` | Converts a thread's event stream into the data the pages need |
| `src/event.rs` | Events, actions, and the `World` trait that separates the interface from its backend |
| `src/model.rs` | Derives the current state from events |
| `src/view.rs`, `src/cited.rs`, `src/code.rs` | Render pages for the application and the shell, including citations and source files |
| `src/app.rs`, `src/term.rs`, `src/text.rs` | Input handling, terminal control and text layout |
| `src/goose.rs`, `src/dogs.rs` | Gossamer, Frank and Wayne |
| `pretend/` | A simulated backend with features that Skein doesn't provide yet, such as questions from the model. Built only for tests |

The interface supports more than the engine does: steering, answering questions from the model, and displaying a swarm. These parts are reviewed and tested, but can't be reached with the production backend, and their text says that they are not available yet.

## Tests

`tests/check.py` drives the interface with the simulated backend in a private tmux server. `tests/real.py` runs the real programs end to end with a scripted local model, and also runs every example in `skein.1`. The gate runs both. `tests/measure.py` reads the system's performance counters.

`check.py` can also replay a real conversation: run `skein show -j NAME > one`, then `check.py one`. It fails if any line changes after it was printed.

## Known limitations

- The thread list is a snapshot from when it was opened. Only the open conversation is updated continuously.
- Opening the thread list reads every thread completely into memory, one at a time. This takes 2.6 seconds for 1,000 threads on the development Mac.
- Threads created before 2026-12-24 contain neither their directory nor the time of each step, so these are not shown.
- The interface has not been inspected visually in Terminal.app or on a phone.
