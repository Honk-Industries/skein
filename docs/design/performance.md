# Performance review and remaining opportunities

This note records the computational complexity review and measurements taken on
2026-12-30 against commit `7bdec2d`. The review combined static inspection of
complete execution paths with profiling on synthetic homes in temporary
directories. No live model requests were made. Measurements used release builds
on one Apple Silicon MacBook Pro unless stated otherwise, and they compare a
representative baseline with the change.

The review favored small changes that remove repeated work or superlinear
behavior. Changes that added substantial machinery for negligible
application-level benefit were rejected and removed.

## v0.5.0 baseline

On 2026-12-30 at 06:09 EST, a release build of commit `7b71006` (tag `v0.5.0`)
was measured with the repository's advisory script:

```sh
cargo build --offline --release --locked
sh scripts/measure.sh
```

The conditions were an Apple M5 Pro with 48 GiB of memory running macOS 27.3.1
(`arm64`). `scripts/measure.sh` used its default 10-second sample and isolated
temporary home directories; it did not use user threads or credentials. The
whole script took 34.22 seconds of wall-clock time. This is one run, not a
distribution across repeated runs.

| Terminal scenario (10 s) | CPU | Idle wakeups | Memory |
| --- | --- | --- | --- |
| Idle start screen (goose off) | 0.0% | 0 | 1808K |
| Opening screen (Gossamer awake) | 0.0% | 0 | 2240K+ |
| Typing 27 characters | 0.0% | 0 | 1856K |

| CLI scenario | 20-run wall time | Maximum RSS | Peak memory footprint |
| --- | --- | --- | --- |
| `skein -V` | 0.04 s (user 0.01 s, sys 0.01 s) | 2,146,304 B | 1,507,688 B |
| `skein list` | 0.04 s (user 0.01 s, sys 0.01 s) | 2,506,752 B | 1,507,688 B |

The script reports `top` CPU and idle-wakeup counts and `/usr/bin/time -l`
memory figures. It is advisory and was run once; use it as a reference point,
not a statistical comparison.

## Landed changes

| Area | Branch | Change | Measured result |
| --- | --- | --- | --- |
| Model accent rendering | `perf/color-sgr-cache` | Precomputed model accent SGR table and borrowed lookup; `TextStyle::paint` writes escapes without per-span clones. | ANSI256 SGR computation 3272 ns to 9.3 ns per call; 84-span paint 280.3 us to 0.9 us per frame. |
| Search cost accounting | `perf/spend-search-index` | `Spend::of_records` indexes the first receipt per ID once instead of scanning the slice per search intent. | 16k-search home: `skein list` 785 ms to 210 ms; `show -j` 823 ms to 227 ms; `skein-app show` 2080 ms to 745 ms. |
| Statistics naming | `perf/stats-name-map` | Prebuilt path-to-command-name map for longest-working and most-expensive thread selection. | 4k-thread `stats -j` 471 ms to 130 ms. |
| Accounting scans | `perf/parallel-accounting` | Bounded scoped workers read and account journals, then merge in original site order. | 4k-thread `cost -j` 786 ms to 122 ms; `stats -j` 1037 ms to 349 ms. |
| Conversation entry numbering | `perf/app-entry-lookups` | Single-pass output-number index for page construction; structural entry comparison replaces Debug formatting in `changed()`. | 20k entries: `view::all` 500 ms to 21.6 ms; detail lookup 386 ms to 0.06 ms. |
| Cited page line counts | `perf/web-citations` | Cache line counts per cited page within one `web::sources()` call. | 4 MiB page with five citations: 1.06 ms to 0.24 ms. |
| Global search | `perf/app-search-cache` | Per-model lowercased corpus and last match-list cache for `view::references::jump`. | 1000-thread corpus: 391 ms to 188 ms; lowercased bytes 228.5 MB to 2.89 MB. |
| Text layout and paste | `perf/app-layout` | Linear `cut_front` for common text, binary-search table column fitting, and incremental bracketed-paste terminator scanning. | `cut_front` 1M ASCII 3.87 s to 15.3 us; 10 MB paste 3.33 s to 8.67 ms. |

## Remaining opportunities

The following places still perform avoidable work. Each entry names the
current implementation area, the observed or expected cost, and the reason the
review did not change it.

### Terminal application

- **Streaming partial updates** (`app/src/real.rs`, `app/src/model.rs`,
  `app/src/app/render.rs`). Each follower wake clones all events, rebuilds the
  model from history, and formats the accumulated response up to four times.
  Streaming work is quadratic in response length. An incremental model update
  or partial-response layout would remove the repeated history replay, but it
  changes event ordering and scrollback state and needs a focused design.
- **Duplicate page construction** (`app/src/app/navigation.rs`,
  `app/src/app/render.rs`, `app/src/view/desk.rs`). Selection sizing, painting,
  key handling, and desk layout can construct the same complete page several
  times per frame or key press. Page construction is linear in entries, so the
  cost is a large constant factor. A revision-keyed page cache would need to
  cover width, selection, marks, search, role edits, and file changes.
- **Thread model lookups** (`app/src/model.rs`, `app/src/skein/world.rs`).
  `Model::build` looks up each agent fact by linear search, and `subagents`,
  `asks_of`, `is_busy`, and desk grouping repeatedly scan all agents. Large
  thread sets therefore pay quadratic model construction and desk layout. A
  name index and precomputed lead/subagent adjacency would make these linear.
- **Evidence and citation analysis** (`app/src/cited.rs`,
  `app/src/view/references.rs`). Evidence is rebuilt for each new `Agent` and
  citation lookup can rescan the current file. Caching by entry revision and
  file stamp could help output-heavy threads, but truncated output, rereads,
  repeated lines, and turn boundaries make the correctness risk high.
- **Editor rendering and draft input** (`app/src/app.rs`,
  `app/src/app/render.rs`). `Input::rows` grapheme-segments the whole draft
  and cleans every grapheme on each render. Large drafts therefore do work
  proportional to the complete input on every key press. Incremental layout
  or a safe-text fast path remains a candidate.
- **Journal reload on navigation** (`app/src/app/navigation.rs`,
  `app/src/skein/world.rs`, `app/src/skein.rs`). Navigation without an active
  follower can start a fresh `skein show -fj` and replay a journal that was
  already loaded. Reusing a follower or an unchanged cached history would avoid
  the replay while still detecting external changes.

### Engine, journal, and accounting

- **Journal replay allocations** (`src/journal.rs`, `src/frame.rs`). Reading
  a thread builds an intermediate `Vec<Frame>`, allocates a `String` for every
  frame hash, and parses stamped records through a reader chain. Replay took
  93 ms for 16.6 MB and 30k records and dominates every single-thread command.
  The work is linear, so removing allocations and intermediate vectors offers a
  moderate constant-factor gain rather than a complexity change.
- **Sequential batch show** (`src/cli/desk.rs`). `show -j --batch` reads and
  prints threads one at a time. A 1000-thread batch took 249 ms on a machine
  where parallel list reads use multiple cores. Preserving output order while
  reading in parallel would help batch views.
- **Repeated record passes per row** (`src/cli/desk.rs`, `src/events.rs`,
  `src/context_usage.rs`, `src/spend.rs`). A desk row separately calls
  `events::ending`, `context_usage::of_thread`, `events::effort_used`,
  `Spend::of_all`, and `Thread::next`, each traversing records. Combining
  compatible passes would reduce per-thread overhead on stores with many
  small threads.
- **Context shortening** (`src/context_usage.rs`, `src/journal.rs`). Every
  tool receipt is parsed as JSON to derive the shortened output length, and
  `journal::newest` repeats the parse. A custom length-only JSON visitor saved
  only 0 to 3 percent because parsing and line counting dominate, so the review
  rejected it. Avoiding the parse entirely would require a different derived
  context representation.
- **File change recording** (`src/changes.rs`). A command records changes by
  listing files before and after, spawning a sandboxed `git ls-files` for each
  folder, spawning `/usr/bin/diff` per changed file, and scanning ignored lists
  with nested membership checks. Many changed files or large ignored sets make
  this expensive. Batching listings and rendering patches without per-file
  processes would reduce work, but the change-recording and undo guarantees are
  sensitive.
- **Subagent stop path** (`src/subagents.rs`). During the grace period before
  terminating a subagent, each 200 ms iteration checks for sign-in renewal by
  reading and verifying the full subagent journal. Reading only the tail or
  caching the check would avoid repeated replay while keeping the stop-time
  guarantee.
- **Subagent prepare and result** (`src/subagents.rs`). Preparing a job can
  read the same subagent journal twice, and result collection reads it again
  while counting search and tool records with repeated scans. Reusing one
  parsed thread per operation would remove duplicate replay.
- **Role and route resolution** (`src/cli/ask.rs`, `src/role.rs`,
  `src/cli/roles.rs`). Model selection resolves role settings and thread
  context per route, and role pages recompute specialist offers and previews
  repeatedly. Large route and role sets therefore pay quadratic configuration
  work. Resolving shared configuration once per display invocation would help.
- **Event replay for endings** (`src/events.rs`). `events::ending` replays all
  records and parses tool outputs through context tracking. It is called when
  subagent results complete and during state refreshes. A state-only replay
  path that skips context accounting could avoid parsing unrelated outputs.
- **SSE and partial updates** (`src/follow.rs`). Live stream processing parses
  each delta line as a full `serde_json::Value` and allocates new partial
  buffers on updates. Typed parsing and buffer reuse would reduce streaming
  CPU, but the security checks for withheld keys and streamed text need care.

### Web, search, and text

- **Page passage scoring** (`src/page.rs`). `passages` tokenizes and hashes
  every word of a page into per-part maps, including lowercased allocations,
  then scores only the requested words. Computing wanted words first and
  counting only their occurrences would reduce allocation and hashing on large
  pages while preserving excerpt ordering.
- **HTML and plain text conversion** (`src/page.rs`). Conversion copies and
  filters whole pages several times and allocates strings for attributes and
  styles. Borrowing clean input and combining filtering with trimming would
  reduce constant factors without changing extraction semantics.
- **Search result formatting** (`src/search/mod.rs`). `short` sanitizes and
  splits the complete untrusted response before truncating it to a few hundred
  characters, and result formatting cleans excerpts more than once. Early-stop
  sanitization would bound the work for oversized service responses.
- **Picture encoding** (`src/picture.rs`). Base64 encoding and data-URL
  creation allocate and loop over every byte. Table-driven encoding with a
  preallocated buffer is a modest constant-factor improvement.
- **Copied-text checking** (`src/words.rs`). `private` loads the system word
  list on every call and scans hidden text for each task word and each
  four-word sequence. The work is superlinear in task length and hidden text
  size. A cached dictionary, reordered exact checks, and simple set-based
  sequence and number checks are straightforward; the rejected attempt added a
  custom Aho-Corasick matcher and multiple caches that were disproportionate
  for the small per-delegation benefit. A smaller linear change remains worth
  considering.
- **Shared text truncation** (`shared/src/text.rs`). `single_line` and
  `truncate_width` process the full input before applying their output caps.
  The rejected change added fast paths and early stops with differential tests,
  but the application normally passes small strings, and the risk to shared
  sanitization outweighed the measured application benefit. These functions
  process the complete input even when the result is capped; a smaller change
  is only worth revisiting if callers pass very large untrusted strings.

## Rejected candidates

The review removed these branches after measuring them:

- **Journal tool-answer indexing.** Indexing every tool answer in a response
  removes a quadratic scan for responses with hundreds of tool calls, but the
  index and fallback logic added several hundred lines for a case that did not
  appear in realistic CLI measurements. The search-cost change remained.
- **Copied-text matcher rewrite.** The Aho-Corasick matcher and caches reduced
  a 10 MB synthetic case by about 10 times but added substantial machinery for
  a one-time per-delegation cost.
- **Shared text early-stop.** The change saved microseconds on realistic small
  inputs and was justified only by synthetic 1 MiB to 100 MiB strings.
- **Length-only JSON shortening.** A custom serde visitor preserved exact
  lengths but saved only 0 to 3 percent because parsing and line counting
  dominated; even removing all shortening JSON work was capped at roughly 20
  to 25 percent of the measured application paths.

## Measurement limitations

Synthetic homes used minimal one-turn threads or repeated text, so absolute
timings do not predict every real store. Measurements were wall-clock medians
on one host, not deterministic operation counts. The application tests cover
behavioral equivalence; no live model requests, energy measurements, or
dollar-cost comparisons were performed.

## Follow-up changes

After this review, several remaining items were addressed without changing guarantees:

- The application's subagent and ask lookups use a parent index built when agents open, so they no longer scan every agent for each thread.
- Ignored-file filtering compares each path with the ignored directories that are its ancestors instead of every ignored folder.
- The system word list is loaded once per process; copied word sequences use a set of four-word windows; number checks try exact set membership before the substring fallback; duplicate findings use a set.
- Stopping a subagent replays its journal only when the journal file changes, and checks the last record without cloning it.
- A desk row derives terms once, finds its opening, first message and last answer in one pass, and computes the ending and provider effort in one pass.
- Pending tool calls and tool answers are matched in one pass over the records after a response, in `Thread::next` and `turns_for`.

Private history checking (`src/words.rs`) still has superlinear checks for task words inside private text and private long words inside task words: O(T(H+L)) in the worst case for T task words, H hidden bytes, and L long private words, plus a substring fallback for numbers. The exact WEB-06 copied-text rules must not change; the check runs once per web or search delegation, not per model step, and the review rejected an Aho-Corasick matcher as disproportionate. Keep this justification if the workload grows, or replace the substring checks with a linear multi-pattern matcher.

Batch JSON output (`skein show -j --batch`) remains sequential. The review measured 249 ms for 1000 threads; benchmark on a representative store before adding parallel workers.
