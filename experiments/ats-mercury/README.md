# Project Sisyphean: Skein in ATS2 and Mercury

Experimental alternative implementation of parts of Skein in ATS2 (Postiats),
Mercury, and Chez Scheme. This is not a production migration and does not
replace the installed Rust Skein.

The branch is `experiment/ats-mercury`, worktree
`~/Code/honk-industries/skein-sisyphean`. The reference Rust binary for the
differential tests is built from this worktree's committed base, not from a
moving active checkout.

See `DESIGN.md` for the language allocation, SKIPC1 IPC protocol, module
contracts and preserved guarantees.

## What is here

- `ats/src/`: ATS2 SHA-256, journal framing/storage/recovery, streaming JSON
  parser, UTF-8 terminal text layout, process lifecycle/cancellation/locks, and
  the `skein-ats` CLI.
- `mercury/`: Mercury IPC decoder, typed journal records, replay/validation,
  v2 event interpretation, exact pico-dollar accounting, context accounting,
  policy checks, historical chat request reconstruction, and the
  `skein-mercury` CLI.
- `scheme/`: independent Chez Scheme reference implementation for differential
  comparison. It is not a dependency of the ATS/Mercury runtime.
- `tests/`: fixture generators, synthetic adversarial journals, and the
  differential test driver.
- `metrics/`: worker and final measurements, diagnostics, and limitations.

## Build

From `experiments/ats-mercury`:

```sh
make all
make tests
```

ATS uses the Homebrew `patscc` and links the toolchain's `libatslib.a`.
Mercury builds with `mmc --make skein_mercury`. Chez Scheme 10.4.1
(`scheme-script`) runs the reference implementation and its tests.

Toolchains used on macOS ARM64 (2026-12-29):

- ATS/Postiats 0.4.2 (`patscc`, `patsopt`) with Apple clang 21.0.0
- Mercury 22.01.9 (`mmc`)
- Chez Scheme 10.4.1 (`petite`, `scheme-script`)

Homebrew dependencies: `ats2-postiats` pulls `gmp`; `mercury` pulls `openjdk`.
The experimental runtime adds no Rust, C, C++, Python or JavaScript source.
Compiler-generated C and ordinary libc bindings are used.

## Verification snapshot

All of these were run on the final tree before publication:

```
make tests
  text tests: 197 passed, 0 failed
  json_test: all tests passed
  storage_test: 65 passed, 0 failed
  all proc tests passed
  differential: 39 passed, 0 failed

cd mercury && mmc --make skein_mercury
  built skein_mercury

cd scheme && sh tests/run.sh
  216 checks, 0 failed
  request SHA checks: 11 checked, 0 failed

cd scheme && sh compare.sh
  Scheme events: 16 passed, 0 failed
  Mercury events: 16 passed, 0 failed
  Scheme request SHA: 11 checked, 0 failed
```

The differential suite compares Rust `skein show -j`, `skein cost -j` and
recorded `request_sha256` values with the ATS + Mercury pipeline on the same
journals. It covers clean, torn-tail and corrupt-frame logs, not_sent replies,
missing receipts, settled/unknown/not-metered costs, ask/answer state, tool
changes, invalid state transitions, malformed JSON inside a validly hashed
frame, recovery, cost totals, context measured/estimated values and chat
request reconstruction.

## What works (and what does not)

Works and is tested:

- ATS journal framing, SHA-256 hash chain, blobs, torn-tail repair, durable
  append and lock refusal; JSON parsing with arbitrary byte fragmentation;
  Unicode sanitisation, width, padding, truncation and wrapping; process-group
  timeout/cancellation without retries.
- Mercury replay/validation, event streams for supported v2 records, exact
  integer cost accounting, context accounting, policy path/name checks, and
  Chat Completions request reconstruction byte-for-byte for the Rust fixtures
  (including tool turns, tool guidance, system prompt and reasoning fields).
- Scheme independent reference agrees with Rust on all 16 event cases and all
  11 request SHA checks.

Explicitly unsupported or limited (failures are explicit, not placeholders):

- No complete `state` event implementation in Mercury (`show` prints events
  and a replay summary; Scheme emits a best-effort state line).
- No Responses API, Claude Code transport, V1 prompt templates, or
  user-requested subagent result blocks in request reconstruction; these return
  explicit errors.
- Mercury ignores unknown additional record fields; Rust rejects unknown
  fields in several `deny_unknown_fields` structs. Mercury record pico parsing
  does not enforce the `i128` bound in every path, though `money.m` does.
- Day labels in cost reports use UTC date arithmetic; Rust uses local time.
  Fixtures use times where both dates agree.
- No macOS Seatbelt sandbox implementation; policy checks are pure and
  fail-closed for already-canonical paths, but filesystem canonicalization,
  existence checks and command sandboxing are not ported.
- `skein-mercury stats` and `policy` CLI subcommands are not implemented;
  policy and spend/stop modules are exercised by Mercury unit tests.
- ATS `json` parser state uses prelude ref cells not explicitly freed under
  `-DATS_MEMALLOC_LIBC`; `json_parse_fileref` reads byte-at-a-time.
- ATS descendant counting uses macOS `libproc`; FreeBSD is not verified.
- One generated-C warning remains for the standard `execvp` argv binding
  (`void **` versus `char *const *`).
- `skein-ats run-command -- SHELL_COMMAND` passes the command text to
  `/bin/sh -c`; it is shell command semantics, not direct argv execution.
- Model token counts and reported model expenditure are unavailable because the
  session harness does not report them; no figures are invented.

## FreeBSD compatibility

Only macOS ARM64 is verified. ATS2 and Mercury are packaged for FreeBSD and
both emit portable C. The journal uses `fsync` and `fcntl`/`flock`; macOS uses
`F_FULLFSYNC` with an `fsync` fallback, FreeBSD uses `fsync`. Process groups,
`setsid`, `killpg` and `waitpid` are POSIX. macOS Seatbelt has no direct
FreeBSD equivalent; a port would need Capsicum, jail or `procctl` policy and
must fail closed until that exists. The IPC protocol is ASCII lines and has no
platform dependency.

## A brief, dry field guide

Three implementations now walk the same journal, which is either reassuring
or a sign that nobody trusted the first two.

- **Rust** is the reference. It is fast, small, and already does the job. It
  does not need a committee.
- **ATS2** is where memory ownership is a proof obligation. The compiler is
  helpful in the way a tax auditor is helpful: it notices everything, and you
  eventually thank it. Linear `stringbuf` values are consumed exactly once,
  except when the author forgets, in which case the error message is longer
  than the function.
- **Mercury** makes state transitions declare their modes and determinism.
  This is excellent discipline. It also means “I will just add a quick flag”
  becomes a small theorem.
- **Chez Scheme** is the independent referee, implemented in immutable
  functional style with exact integers. It is slower, larger, and occasionally
  right when the other two are wrong, which is the point of a referee.

The IPC protocol is deliberately plain ASCII lines. It is not a framework, it
does not have a version negotiation dance, and it can be inspected with
`head`. If it ever needs a plugin system, that is a different project.

## Why this is not going into mainline Skein

Skein is intentionally one small Rust binary with minimal dependencies and no
async runtime. ATS + Mercury + IPC adds toolchains, generated C, an extra
process boundary and a second place for every behavior change. The experiment
is useful as an evaluation and as a source of adversarial fixtures and
differential checks. It is not a better production architecture.

Recommended disposition: keep this work in `experiments/ats-mercury/`, retain
the fixtures and documentation, and do not merge the runtime into mainline
Skein.
