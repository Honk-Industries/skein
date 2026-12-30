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
  large-record blobs, exclusive writer lock and durable append.
- Ending and subagent-result derivation (`src/result.cob`): `events::ending`
  and `subagents::result` equivalents.
- Subagent process orchestrator (`src/orchestrator.cob`): concurrent
  `posix_spawn` supervision, process groups, nonblocking stdin/stdout/stderr,
  `poll` plus self-pipe event loop, cancellation, SIGTERM-to-SIGKILL
  escalation, role concurrency caps, wait limits, reaping and result assembly.
- Subagent worker (`src/worker.cob`): reads a subagent job from stdin, calls
  the COBOL provider client in-process, and appends Open, Terms, Say, Intent
  and Receipt records through the COBOL journal writer. An end-to-end test
  launches the COBOL lead with this COBOL worker against a deterministic
  loopback mock provider and verifies the journal with the production Rust
  journal reader.
- Streaming provider client (`src/provider.cob`): HTTP/1.1 chat request
  construction, plain JSON and SSE streaming, Content-Length and chunked
  decoding, usage/cost extraction, tool calls, redirect/proxy refusal and
  provider/model checks. Also exposes a callable `PROVIDER-CALL` entry for the
  COBOL worker while preserving the standalone command.
- Configuration validation (`src/config.cob`): strict `SkeinConfig` and
  `RouteConfig` parsing, unknown-field and duplicate-key rejection, route
  destination/request/effort/subscription/Claude Code checks, view and limit
  bounds, price and stop validation, and canonical JSON output.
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

Partial or not ported: role `settings` assembly, route file loading/selection,
offers/specialists, route readiness (see
[docs/role-resolution-plan.md](docs/role-resolution-plan.md)), MCP/custom
tools, web/search, full thread navigation/CLI, and the full worker-side engine
(tool loop, context rendering, lead-death watching). See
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
provider, provider protocol, configuration validation, role resolution and
inheritance, sandbox confinement/validation/termination, and terminal PTY
behavior. Rust differential tests use `diff/`, a small harness linked against
the real `skein` crate.

## Benchmarks and reports

- [docs/engineering-report.md](docs/engineering-report.md)
- [docs/parity-matrix.md](docs/parity-matrix.md)
- [docs/limitations.md](docs/limitations.md)
- [docs/sha256-benchmark.md](docs/sha256-benchmark.md)
- [docs/orchestrator-benchmark.md](docs/orchestrator-benchmark.md)

Reproduce benchmarks:

```sh
cd experiments/cobol
python3 -B bench/bench_sha256.py
python3 -B bench/bench_orchestrator.py
```
