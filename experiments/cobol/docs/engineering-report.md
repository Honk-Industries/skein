# Engineering report: COBOL as an alternative implementation language for Skein

Chronology, superseded conclusions, review findings, reproductions, fixes,
failed approaches, and cumulative development-session cost are recorded in
[engineering-log.md](engineering-log.md).

## Scope and result

The experiment started with the hardest component, concurrent subagent
process orchestration, and then ported the next hardest components that were
practical: JSON, journal integrity and persistence, ending/result derivation,
streaming provider protocol handling, strict configuration validation, macOS
Seatbelt command sandboxing, role resolution and inheritance, lead-side role
settings and delegation policy, worker-side delegation policy, history
rendering, sandboxed tool execution, a multi-turn COBOL worker engine with a
genuine lead model loop, bounded lead-side change snapshots and undo, and a
raw-mode terminal prototype.

The implementation is in fixed-format GnuCOBOL 3.2.0 with small POSIX/system
shims in C, integrated against the current production Rust `skein` crate
(version 0.5.2). It passes 306 automated tests, including differential tests
against the real Rust crate for journal reading/writing/recovery, ending
derivation, subagent results, orchestration concurrency/cancellation/escalation,
command sandbox confinement/validation/termination, configuration validation,
role resolution/inheritance, lead role settings, delegate schema/preparation,
worker role policy, history rendering, context usage and output shortening,
tool schema and results, exact request body reconstruction and
`request_sha256` checks, and a protocol test suite for the streaming provider. Independent Mistral 5 Flash reviews found material defects;
the findings, reproductions, fixes, and remaining limitations are recorded in
[engineering-log.md](engineering-log.md).

The acceptance milestone demonstrates a COBOL lead delegating a multi-turn
software engineering task to COBOL workers against a deterministic loopback
mock provider. Workers execute authorized `exec` tools, handle tool results and
failures, continue the conversation with Rust-identical history, enforce
role/delegation policy and limits, handle cancellation, lead death, busy
retry, interruption and final-answer instruction injection, account for
requests and cost, and write journals accepted by production Rust
`journal::read`, `Thread::check`, `events::ending`, and
`journal::rebuild_request`. A genuine lead model loop resolves
`ROLE-SETTINGS`, offers and runs the `delegate` tool, launches COBOL workers
through the COBOL orchestrator using `DELEGATE-PREPARE-WORKER` jobs, consumes
their results, enforces recorded lead-term view intersection and the
eight-round not-sent limit, and continues its own model turn. `result.cob` is
separately differentially tested against `skein::subagents::result` through
the Rust harness `simulate-subagent`. Direct orchestrator tests use a
synthetic job API; cases with one request or one second are worker unit tests,
not production-eligible job limits (production requires at least two requests
and twenty seconds). It is not a complete port of Skein.

## Size and interoperability

Production source lines (excluding tests, benchmarks, harness, and build
artifacts):

| File | Lines | Role |
| --- | ---: | --- |
| `src/json.cob` | 1,402 | Reusable JSON DOM parser/accessors (strict and last-duplicate-wins modes) |
| `src/sha256.cob` | 509 | Native SHA-256 research implementation |
| `src/journal.cob` | 2,864 | Framing, integrity, blobs, record validation, state reader |
| `src/journal_write.cob` | 376 | Hash-chained append, blobs, run-level writer lock |
| `src/recover.cob` | 210 | Torn-tail recovery with lock, verification and durable truncate |
| `src/result.cob` | 2,044 | Ending and subagent result derivation |
| `src/orchestrator.cob` | 1,299 | Subprocess orchestration, cancellation, dispatch rules |
| `src/worker.cob` | 7,656 | Multi-turn worker and lead model loop: policy, history, context shortening, tool loop, delegation, lifecycle, locks, journal records |
| `src/history.cob` | 1,501 | Journal-to-chat message history rendering, `Shortened` output and omitted-images notices, `tell_last` |
| `src/context_usage.cob` | 1,579 | `Context` accounting, `journal::newest`, V3 shortened-output construction |
| `src/tool.cob` | 1,187 | `exec` tool schema, sandboxed result construction, pre-spawn refusal |
| `src/role_policy.cob` | 2,276 | Worker delegation, route, view and limit policy |
| `src/role_settings.cob` | 4,876 | Lead role settings assembly, offers, specialist summaries and validation |
| `src/lead_policy.cob` | 796 | `delegate` tool schema construction |
| `src/delegate_prepare.cob` | 3,497 | Delegate argument validation, specialist policy and job preparation |
| `src/provider.cob` | 2,850 | HTTP/1.1 chat and SSE/chunked protocol, strict validation, bounds, refused billing |
| `src/config.cob` | 4,579 | Strict config/route parsing, validation, canonicalized JSON |
| `src/role.cob` | 4,265 | Role precedence, discovery, parsing, inheritance and listing |
| `src/sandbox.cob` | 3,727 | Seatbelt profiles, view validation, confined command runner, lead-loss watch, hidden-path check |
| `src/changes.cob` | 2,680 | Bounded change snapshots, content blobs, `Changed`/`Undone` records and undo |
| `src/terminal.cob` | 259 | Raw-mode terminal prototype |
| **COBOL production total** | **50,432** | |
| `src/osshim.c` | 1,571 | POSIX syscall/spawn/poll/signal/file/role/sandbox/POSIX-record-lock/lead-watch/own-file/truncate/change-metadata/CommonCrypto shim |
| `src/netshim.c` | 303 | TCP and SecureTransport TLS shim with deadline/cancellation/lead-loss polling |
| `src/termshim.c` | 99 | Termios raw-mode and key-read shim |
| `src/role_prompts.c` | 172 | Byte-exact built-in role prompt table |
| `src/delegate_prompts.c` | 29 | Delegate tool prompt/description constant fragments |
| **C shim total** | **2,174** | 4.1% of production source lines |
| **Production total** | **52,606** | COBOL + C shim |

Test and harness code is reported separately:

| Area | Lines |
| --- | ---: |
| `tests/*.cob` probes | 2,094 |
| `tests/osshim_probe.c` | 136 |
| `tests/test_*.py` | 21,434 |
| `bench/*.py` + `bench/sha_baseline.cob` | 3,079 |
| `diff/src/main.rs` differential harness | 1,639 |
| **Test/harness total** | **28,382** |

The C code contains no orchestration, JSON, protocol, journal, result,
sandbox-rule, history, tool, role-policy, worker-loop, or terminal state logic.
It only exposes system interfaces that GnuCOBOL cannot invoke safely:
descriptors, `posix_spawn` (including Mach port stripping for confined
children), `poll`, `waitpid`/`wait4`, `kill`, signal handlers/self-pipe,
kqueue, file locking/durable append, realpath/directory enumeration/tree
removal, Mach sandbox process marks, CommonCrypto digest, TCP/SecureTransport,
and termios. The orchestration loop, sandbox profile and rule generation, view
validation, limits, timers, state transitions, parsing, validation, history
rendering, tool schema/result construction, role policy, cost arithmetic, and
result construction are COBOL.

For comparison, the Rust files covering the same general areas (`subagents`,
`journal`, `frame`, `events`, `interrupt`, `wake`, `money`, `durability`,
`config`, `role`, `terms`, `run`, `provider/*`, `engine`, `tools`) total about
18,400 lines. The COBOL implementation is larger in raw lines and still covers
fewer features, relying on fixed buffers.

## Which parts were easier in COBOL?

- Explicit record/table layouts and fixed-point decimal arithmetic:
  `PIC 9(30) COMP-3` made pico-dollar cost accumulation and formatting
  straightforward, and COBOL's native `PIC Z` editing helped with numbers.
- The orchestration state machine: fixed job tables, explicit `EVALUATE`
  transitions, and a single-threaded `poll` loop mapped naturally onto COBOL's
  procedural style. There was no borrow checker, async runtime, or lifetime
  annotation to fight.
- Process/file records and line-oriented parsing: fixed-format records and
  `STRING`/reference modification were convenient for headers, frames, and
  simple key/value state.
- The terminal control loop: ANSI escape output and a small input state
  machine were concise and readable.
- No dependency management: the only runtime dependency is `libcob`; the
  implementation builds with one compiler command per binary.

## Which parts were harder?

- Dynamic data structures and strings. Rust's `Vec`, `String`, `HashMap`, and
  `serde_json::Value` have no direct COBOL equivalent. The JSON parser uses a
  fixed node table, an explicit container stack, and fixed source/key/output
  buffers. Every collection needs a documented resource limit and manual
  bounds checking. This was the largest source of code and defects.
- String and buffer handling. COBOL reference modification is expressive but
  error-prone when lengths are computed manually; several early bugs came
  from off-by-one literal lengths and `STRING` destinations, and GnuCOBOL
  silently truncates source lines past column 72 unless a warning flag is
  used.
- Compiler/runtime surprises. In GnuCOBOL 3.2, `ELSE IF` chains with a single
  `END-IF` mis-scope in ways that silently skip or swallow later statements;
  bare `EXIT` inside a paragraph is not an early return (`EXIT PARAGRAPH` is
  needed); `PERFORM ... VARYING ... FROM expr + 1` is rejected; `PERFORM n
  TIMES` with a variable count needs care; passing a main program's
  `LINKAGE SECTION` item to `ACCEPT FROM COMMAND-LINE` crashed; and a `MOVE
  SPACES` into a 1 MiB linkage output from a 64 KiB caller overflowed memory.
  These were found and fixed, but they make review and maintenance harder.
- Bitwise cryptography. GnuCOBOL lacks intrinsic bitwise AND/XOR, so native
  SHA-256 uses a nibble lookup table and fixed-point division/modulo. It is
  correct but roughly 34,000 times slower per byte than OpenSSL on the same
  machine (see `docs/sha256-benchmark.md`).
- Process and I/O primitives. Safe `fork`/`exec` cannot be implemented in
  GnuCOBOL application code because the runtime is not async-signal-safe after
  `fork`; `posix_spawn`, `poll`, signal handlers, and TLS had to live in a C
  shim. This is the same boundary Rust uses (`libc`/`posix_spawn`), but in
  Rust it is hidden behind the standard library and `libc` crate.
- No threads/closures/iterators. The Rust implementation uses threads for
  detached workers, watchers, and cancellable network calls. The COBOL
  experiment is single-threaded and event-driven (`poll` + self-pipe), which
  is sufficient for the orchestrator and provider but required redesigning
  the Rust control flow rather than translating it line by line.

## Parser complexity and engineering effort

The JSON parser (`src/json.cob`, 1,351 lines) is an iterative parser with an
explicit container stack, a fixed node table, a separate decoded-key pool, and
strict validation: duplicate object keys, UTF-8 sequences, control characters,
Unicode escapes and surrogate pairs, number grammar, trailing data, depth/node/
string/key limits. It exposes a small DOM API reused by journal, result,
orchestrator, provider, and config-like inputs. It took several iterations to
fix UTF-8 continuation checks, `ELSE IF` scoping, and key-pool offsets. Its
test suite has 11 tests covering valid values, malformed input, duplicate
keys, invalid UTF-8, escapes, and limits, and was committed independently
before later components.

Native SHA-256 (509 lines) was similarly isolated and verified independently
against NIST FIPS 180-4 vectors, padding boundaries, and OpenSSL/hashlib before
integration. The journal path deliberately uses the verified CommonCrypto
digest instead; the native implementation remains a comparative research
artifact.

## Inherent complexity versus Rust

Most of the difficulty was inherent to Skein's requirements, not Rust:

- The journal hash chain, framing/torn-tail rules, blob verification, record
  consistency checks, and ending semantics are intrinsically detailed.
- Subagent orchestration has subtle cancellation rules: don't launch queued
  jobs after cancellation, SIGTERM then 8-second SIGKILL escalation, renewing
  sign-in exception, role/batch concurrency caps, wait limits, failure
  isolation, and result derivation from journal plus stderr fallback.
- Provider protocol handling requires strict redirect/proxy refusal, SSE and
  chunked decoding, model/provider identity validation, usage/cost
  classification, and timeouts.
- Command sandboxing requires fail-closed view validation, canonical path
  checks, a large Seatbelt profile with ordered deny/allow rules, secret and
  protected-name patterns, private temporary directories, stripped Mach
  ports, process-group plus Mach-mark termination, and head/tail output
  retention. The profile generation and process loop are COBOL; only the
  Mach/Seatbelt system calls and directory/process enumeration live in C.
- Strict configuration validation mirrors serde's deny-unknown-fields and
  cross-field checks: route destination/request safety, effort and
  subscription constraints, Claude Code rules, price amounts/dates, stop
  thresholds, view and limit bounds. The COBOL version needs explicit
  type/field dispatch and fixed-size tables for every option; it produced the
  largest single source file in the experiment (~4,500 lines) for a
  configuration schema that Rust expresses in a few hundred lines of derives
  and helper functions. Output field order is canonical for constructed
  fields, but nested `price` and `request` values are preserved as raw input
  slices rather than re-serialized into a byte-canonical form.
- Multi-turn worker integration was mostly explicit state-machine plumbing:
  the history renderer, tool schema/result construction, role policy, provider
  body export, and worker loop each needed their own fixed buffers and JSON
  field dispatch. Exact request reconstruction was achievable because the
  provider now emits sorted compact JSON matching serde_json's BTreeMap order
  and a dry-run mode returns the body before the Intent is recorded. The
  differential harness verified every request hash against Rust
  `journal::rebuild_request`.

Rust reduced the cost of expressing these rules through enums, `Result`,
iterators, owned strings, and crates (`serde_json`, `ureq`, `sha2`, `libc`),
and it made safety boundaries and error propagation more uniform. COBOL made
the state machines explicit and the data layouts visible, but increased the
amount of bounds bookkeeping, manual serialization, and test scaffolding.

## Measurements

- Native SHA-256 vs OpenSSL: at 131,072 bytes, COBOL end-to-end median 5.63 s
  versus OpenSSL 0.0048 s; slope throughput about 0.023 MB/s versus about
  780 MB/s (roughly 34,000x slower). COBOL read-only baseline was about 5 ms;
  the difference is hashing. See `docs/sha256-benchmark.md` and
  `bench/results/sha256_bench.json`/`.svg`.
- Orchestrator vs Rust release harness (tiny scenarios, same worker):
  basic 2-job run 0.044 s Rust vs 0.053 s COBOL; concurrent rendezvous 0.206 s
  vs 0.225 s; cancellation of two hanging workers 0.319 s vs 0.335 s. COBOL
  max RSS was about 66 MiB versus about 3 MiB for the Rust release harness
  because of fixed multi-megabyte working-storage buffers. COBOL handled a
  200 KiB stdout+stderr flood in 0.037 s; the Rust subagent path reads stderr
  after exit and is not suitable for that comparison. See
  `docs/orchestrator-benchmark.md`.
- Multi-turn worker against a deterministic loopback mock (five repetitions,
  median, macOS `/usr/bin/time -l` max RSS across the process and waited-for
  children): direct COBOL worker one request 0.045 s and 207.4 MiB; direct
  two-request tool loop 0.083 s and 207.6 MiB; COBOL lead plus one COBOL
  worker 0.094 s and 207.6 MiB; COBOL lead plus two concurrent read-only COBOL
  workers (four requests) 0.106 s and 207.6 MiB. The fixed
  multi-megabyte buffers in the worker (JSON, provider, history,
  context-shortening, tool, sandbox, role policy, journal) dominate memory.
  Mock accounting was `$0.000001` per request (`$0.000002` per two-turn
  worker, `$0.000004` for two workers); real paid model cost was zero because
  all tests and benchmarks use loopback mocks. Tool resource usage (`user_us`,
  `system_us`, `peak_rss_bytes`) is recorded from the sandbox and read back
  through the production Rust journal reader. See
  `docs/worker-benchmark.md`.
- Mock self-hosting against the same loopback mock (five repetitions, median,
  real `cobc` compile/run inside the sandbox): single builder edit/compile/run
  0.283 s and 207.8 MiB (2 requests, `$0.000002`); builder then read-only
  reviewer 0.393 s and 207.8 MiB (4 requests, `$0.000004`); builder
  failure-and-repair 0.344 s and 207.9 MiB (3 requests, `$0.000003`); builder
  then two concurrent read-only reviewers 0.417 s and 207.8 MiB (6 requests,
  `$0.000006`). Each sample asserts Rust `journal-read` clean/finished endings
  and `request-check` bodies before recording timing. See
  `docs/self-hosting-benchmark.md`.
- Genuine lead-loop mock self-hosting (five repetitions, median, real `cobc`
  compile/run inside the sandbox): lead delegates one writable builder then
  answers 0.409 s and 334.9 MiB (4 requests, `$0.000004`); lead delegates a
  builder then two concurrent read-only reviewers 0.584 s and 334.9 MiB
  (9 requests, `$0.000009`). Each sample verifies lead and helper journals,
  request hashes, lead tool receipts, and the compiled binary output. See
  `docs/lead-self-hosting-benchmark.md`.

## Could COBOL realistically replace Rust for this application?

No, not for production Skein in its current form.

COBOL proved capable of implementing the hard orchestration and protocol
state machines, and its fixed-point arithmetic and explicit records are a
good fit for accounting and log processing. However, a production replacement
would require:

- A safe, bounded string/collection library or much larger generated storage
  discipline to avoid overflow and truncation defects.
- A substantially larger C interop surface for networking, TLS, sandboxing,
  process spawning, file locking, terminal control, and likely credential
  handling; at that point much of the security boundary lives in C.
- Reimplementation of full role/route settings and offers, MCP/custom tools,
  web/search, lead-side change snapshots and thresholds, thread navigation, and
  the full terminal application, with corresponding security review.
- Performance work for cryptography and JSON/protocol hot paths, or continued
  reliance on C libraries for those pieces.
- Tooling and team familiarity: GnuCOBOL's diagnostics and fixed-format
  quirks make large changes slower and more fragile than Rust's compiler and
  test ecosystem.

A realistic use of COBOL here is as an experimental or specialized component
(for example, a journal auditor or fixed-record accounting tool) behind a
narrow interface, not as the language of the whole runtime. The experiment
did demonstrate that the language and the engineer were not immediately the
limiting factor for the orchestration core: the implementation reached
differential parity on the tested orchestration, cancellation, journal and
result semantics, and the next limits were fixed-buffer management,
interoperability breadth, and the cost of reimplementing the remaining
security-sensitive application surface.
