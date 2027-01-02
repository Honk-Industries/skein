# Skein COBOL experiment

This directory contains an isolated experimental implementation of Skein's
hardest components in fixed-format GnuCOBOL. It does not modify the production
Rust implementation. The experiment branch is `experiment/cobol`.

## Status

Implemented and tested:

- Native COBOL JSON parser (`src/json.cob`) with an iterative container stack,
  strict duplicate-key rejection, UTF-8 validation, Unicode escapes, explicit
  resource limits, and accessors used by all later modules.
- Native COBOL SHA-256 (`src/sha256.cob`) for comparative research, verified
  against NIST FIPS 180-4 vectors, padding boundaries, and OpenSSL/hashlib.
  Journal integration uses the verified CommonCrypto baseline instead.
- Journal reader (`src/journal.cob`): framing, hash chain, torn/corrupt tail
  classification, blobs, record decoding and `Thread::check` semantics.
- Journal writer (`src/journal_write.cob`): timestamped hash-chained appends,
  large-record blobs, POSIX record writer lock compatible with Rust Skein 0.5.2
  (with `flock` alongside on Linux) and durable append.
- Journal recovery (`src/recover.cob`): torn-tail recovery with exclusive
  writer lock, full verification before truncation, durable truncate, corrupt
  tail refusal, and differential tests against Rust `journal::recover`.
- Ending and subagent-result derivation (`src/result.cob`): `events::ending`
  and `subagents::result` equivalents.
- Subagent process orchestrator (`src/orchestrator.cob`): concurrent
  `posix_spawn` supervision, process groups, nonblocking stdin/stdout/stderr,
  `poll` plus self-pipe event loop, cancellation, SIGTERM-to-SIGKILL
  escalation, role concurrency caps, wait limits, reaping and result assembly.
- Lead-side change tracking and undo (`src/changes.cob`): bounded snapshots of
  writable delegate batches, content-addressed blobs, Rust-compatible `Changed`
  and `Undone` records, and preflight-checked restore/delete undo with
  turn-by-turn grouping; secret/protected paths are excluded and Git
  repositories fail closed.
- Subagent worker engine and lead model loop (`src/worker.cob`): reads a
  subagent or lead job from stdin, resolves role/delegation policy, renders
  journal history, calls the COBOL provider client in-process with an exact
  Rust-compatible request body and `request_sha256`, executes authorized
  `exec` tool calls through the sandbox, and in lead mode offers and runs the
  `delegate` tool by validating calls with `DELEGATE-PREPARE-WORKER`, spawning
  the COBOL orchestrator with prepared worker jobs, consuming their results
  and continuing the lead's own model turn. Non-lead workers intersect their
  view with the lead's recorded journal terms. Workers handle tool results and
  failures, continue across turns, enforce request/tool/time limits, shared
  subagent request budgets, cancellation and the eight-round not-sent limit,
  watch their lead's process (`SUB-09`), retry bounded busy replies, inject
  the final-answer instruction and `params["last"]` on the reserved request,
  refuse tools after that instruction, and append Open, Terms, Say, Intent,
  Receipt and End records through the COBOL journal writer. Acceptance tests
  run both direct workers and genuine lead-model-loop delegation against a
  deterministic loopback mock provider and verify both journals with the
  production Rust journal reader, ending derivation, and request
  reconstruction. A genuine lead-loop self-hosting test and benchmark drive
  the lead through real `delegate` tool calls to build, compile, and review a
  COBOL program with real `cobc` execution.
- History rendering (`src/history.cob`): renders journal records into the exact
  Rust Chat Completions message history, including assistant tool calls,
  tool results, `not_run`/`outcome_unknown` fallbacks, piped input framing,
  `Shortened` record application to older tool output, and `tell_last`
  final/historical `params["last"]` instruction injection.
- Context usage and automatic shortening (`src/context_usage.cob`,
  `src/worker.cob`): differential `Context` accounting (`of_thread`),
  `journal::newest` output selection, V3 shortened-output notice, `Shortened`
  journal records before model requests, and route `context_tokens`/
  `shorten_at` validation and threshold enforcement.
- Tool execution (`src/tool.cob`): byte-exact Rust `exec` tool schema and
  sandboxed tool result construction with strict argument validation, output
  truncation reporting, exit/signal/timeout/cancel outcomes, protected-file
  notices, duration, and resource usage.
- Worker role/delegation policy (`src/role_policy.cob`): resolves the worker
  and lead roles, enforces automatic/specialist delegation, project-role
  opt-in, route authorization, canonical view intersection, read-only
  enforcement, system prompt selection, and limit intersection.
- Streaming provider client (`src/provider.cob`): HTTP/1.1 chat request
  construction in Rust-sorted compact JSON, dry-run body export for request
  hashing, plain JSON and SSE streaming, Content-Length and chunked decoding,
  usage/cost extraction, tool calls, redirect/proxy refusal and provider/model
  checks. Also exposes a callable `PROVIDER-CALL` entry for the COBOL worker
  while preserving the standalone command.
- Configuration validation (`src/config.cob`): strict `SkeinConfig` and
  `RouteConfig` parsing, unknown-field and duplicate-key rejection, route
  destination/request/effort/subscription/Claude Code checks, view and limit
  bounds, price and stop validation, and canonicalized JSON output (nested
  `price`/`request` objects preserve raw input slices).
- Lead role settings (`src/role_settings.cob`): `ROLE-SETTINGS` assembly of
  local/metered route selection, view keys and validation, limits, stop,
  offers, specialist summaries/intersections, and fail-closed unsupported
  features, differentially tested against Rust `role::settings`.
- Lead delegate policy (`src/lead_policy.cob`, `src/delegate_prepare.cob`,
  `src/delegate_prompts.c`): byte-exact `delegate` tool schema for supported
  local-view roles and `DELEGATE-PREPARE` validation, specialist policy,
  route/limit/time intersections, continuation checks and `give` quoting,
  differentially tested against Rust `subagents::tool_schema` and
  `Lead::prepare`.
- Role resolution core (`src/role.cob`, `src/role_prompts.c`): user, project,
  and built-in precedence and project discovery, symlink-safe project role
  reads, strict role file parsing, one-level inheritance and merge, prompt
  heading/join/default-prompt rules, built-in prompt bytes, `Role::parts()`,
  `can_start_subagents`, origin, role listing, and `default_role`.
- Command sandbox (`src/sandbox.cob`): macOS Seatbelt profile generation,
  view validation and canonicalization, secret and protected-name rules,
  private temporary directories, confined spawn with stripped Mach ports,
  process-group and Mach-mark termination, timeout/cancellation, head/tail
  output bounding, and operating-system resource usage reporting.
- Raw-mode terminal prototype (`src/terminal.cob`): alternate screen, key
  input, input editing, transcript rendering, sanitization and terminal
  restoration.

Partial or not ported: online subagent offers, MCP/custom tools, web/search,
full thread navigation/CLI, user-requested shortening
(`Shortened { kept: null }`), and full feature parity. Lead-side role settings
for local/metered routes, offers, specialist summaries, view-key scanning and
stop/view/limit validation are implemented; credential-file validation and
priced-route offer text remain explicit fail-closed gaps (see
[docs/role-resolution-plan.md](docs/role-resolution-plan.md)). Lead-side change
snapshots for writable subagents, view timeout/output clamping to the lead role
view, stop-threshold enforcement, and stale delegate-config cleanup after a
lead crash remain gaps. See
[docs/parity-matrix.md](docs/parity-matrix.md) and
[docs/limitations.md](docs/limitations.md).

## Build

Requires macOS on Apple silicon, GnuCOBOL 3.2.0 (`cobc`), Clang, Cargo/Rust,
and OpenSSL for the SHA comparison benchmark.

```sh
cd experiments/cobol
sh build.sh
```

The provider build links the macOS Security and CoreFoundation frameworks for
SecureTransport. The differential harness builds offline with Cargo.

## Tests

All tests use loopback mocks or the local differential harness and make no
paid model requests.

```sh
cd experiments/cobol
python3 -B -m unittest discover -s tests -p 'test_*.py' -v
```

The suite covers the JSON parser, native SHA-256, journal reader/writer,
ending/result derivation, orchestrator concurrency/cancellation/escalation,
COBOL lead plus COBOL worker end-to-end journal production against a mock
provider, history rendering, tool schema and execution, role policy and
delegation, multi-turn worker acceptance (cancellation, failed tools,
interrupted workers, accounting, role enforcement), provider protocol,
configuration validation, role resolution and inheritance, sandbox
confinement/validation/termination, and terminal PTY behavior. Rust
differential tests use `diff/`, a small harness linked against the real
`skein` crate.

## Benchmarks and reports

- [docs/engineering-report.md](docs/engineering-report.md)
- [docs/engineering-log.md](docs/engineering-log.md)
- [docs/parity-matrix.md](docs/parity-matrix.md)
- [docs/limitations.md](docs/limitations.md)
- [docs/worker-acceptance.md](docs/worker-acceptance.md)
- [docs/worker-benchmark.md](docs/worker-benchmark.md)
- [docs/sha256-benchmark.md](docs/sha256-benchmark.md)
- [docs/orchestrator-benchmark.md](docs/orchestrator-benchmark.md)

Reproduce benchmarks:

```sh
cd experiments/cobol
python3 -B bench/bench_sha256.py
python3 -B bench/bench_orchestrator.py
python3 -B bench/bench_worker.py
python3 -B bench/bench_lead_self_hosting.py
```
