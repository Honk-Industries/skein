# Final experiment metrics

Date: 2026-12-29 (macOS ARM64, Apple silicon)
Base reference: Rust Skein 0.3.1 at worktree commit `27b3eeb` (the experiment
worktree was created from committed main `9403125` and fast-forwarded to the
latest committed main before final verification; active uncommitted work in
another checkout was not used as a reference).

## Source lines and dependency footprint

`wc -l` on the final tree:

- ATS runtime (`.dats`/`.sats`): 5,358 lines
- Mercury runtime (`.m`): 8,687 lines
- Chez Scheme runtime (`.scm`): 5,521 lines
- ATS/Mercury/Scheme tests and test tooling: 5,272 lines
- Total experimental source/tests/tooling: about 24,838 lines

Dependency footprint:

- ATS: ATS/Postiats 0.4.2, Homebrew `ats2-postiats` (`gmp`), Apple clang
  21.0.0, toolchain `libatslib.a` and ordinary libc/system bindings.
- Mercury: Mercury 22.01.9, Homebrew `mercury` (`openjdk`), standard
  `hlc.gc` runtime. No foreign C code.
- Scheme: Chez Scheme 10.4.1 (`petite`, `scheme-script`). No external Scheme
  libraries.
- No Rust, C, C++, Python or JavaScript source was added to the experimental
  runtime. Compiler-generated C is produced by ATS and Mercury.
- Scheme is not a dependency of the ATS/Mercury binaries.

## Compilation time and diagnostics

Measured with `/usr/bin/time -p`:

- ATS `build/skein-ats` clean build (`make -B build/skein-ats`): real 1.40 s,
  user 1.10 s, sys 0.24 s.
- Mercury `skein_mercury` fresh isolated build: real 2.86 s, user 2.29 s,
  sys 0.42 s.
- Worker measurements: ATS text 0.35 s, JSON 0.43 s, storage 1.12 s, process
  0.30 s; Mercury accounting 1.10 s; Mercury replay isolated build 2.05 s.
- Scheme tests and comparison are interpreted by Chez; see
  `../scheme/metrics.md`.

Compiler diagnostics retained as part of the record:

- One ATS generated-C warning in `proc.dats` for the standard `execvp` binding
  (`void **` passed where `char *const *` is expected). The process tests pass;
  the warning is documented rather than hidden.
- ATS implementation attempts included parser/type failures for linear
  `stringbuf` ownership, dependent `argv` indexing, reserved identifier `op`,
  missing `end` tokens and the missing `atslib_libats_libc_memcpy` macro
  (fixed by including `libats/libc/CATS/string.cats`). Details are in the
  per-worker metric files.
- Mercury implementation warnings are redundant `import_module` declarations
  in `request.m`; they do not affect compilation or tests.
- Scheme worker recorded no failed test checks in the final run; its earlier
  Mercury comparison failures exposed and fixed the missing `lost.why` wording
  and partial-replay behavior in Mercury.

## Startup latency, peak memory, throughput

Final measurements on this host:

- ATS `skein-ats --help` startup: under 10 ms (time output rounded to 0.00 s;
  average < 10 ms over repeated runs).
- ATS `journal-stream` peak RSS: 3,145,728 bytes (~3.0 MiB) for a one-record
  fixture.
- Mercury `skein_mercury events` peak RSS: 9,322,496 bytes (~8.9 MiB).
- Scheme reference (`scheme/metrics.md`): startup 184 ms average, peak RSS
  81,231,872 bytes (~77.5 MiB), all-thread replay real 2.990 s (27.42
  records/s).
- Rust reference (`scheme/metrics.md`): startup 4 ms average, peak RSS
  9,076,736 bytes, all-thread replay real 0.070 s (1,171.43 records/s).
- Mercury all-thread replay (`scheme/metrics.md`): real 0.070 s (1,171.43
  records/s), peak RSS 12,386,304 bytes.
- Rendering: ATS `text-render wrap 40` over a 5,000-character mixed CJK/ASCII
  input completed below the 10 ms timer resolution; the text test suite runs
  197 assertions in about 0.09 s.

## Model tokens, elapsed time and reported expenditure

- Model token counts: **unavailable** — the session harness does not expose
  token counts.
- Reported model expenditure: **unavailable** — the harness does not report
  billing or expenditure.
- Elapsed implementation wall time: approximately 70 minutes across the
  parallel workers, from worktree creation (2026-12-28 23:47 local) through
  final documentation and verification (2026-12-29 00:57 local). The Scheme
  worker recorded its own implementation start at 2026-12-29T05:10:27Z and
  measurement at 05:53Z.

No unknown figure is recorded as zero.

## Differential and unit verification evidence

Final commands and results:

```
cd experiments/ats-mercury && make tests
  text tests: 197 passed, 0 failed
  json_test: all tests passed
  storage_test: 65 passed, 0 failed
  all proc tests passed
  differential: 39 passed, 0 failed

cd experiments/ats-mercury/scheme && sh tests/run.sh
  216 checks, 0 failed
  request SHA checks: 11 checked, 0 failed

cd experiments/ats-mercury/scheme && sh compare.sh
  Scheme events: 16 passed, 0 failed
  Mercury events: 16 passed, 0 failed
  Scheme request SHA: 11 checked, 0 failed
```

The 39 differential checks include 16 event-stream comparisons, 11 request
reconstruction SHA comparisons, 4 exact cost documents, 3 context checks,
malformed JSON rejection on both sides, torn-tail recovery and corrupt-log
refusal.

## Independent adversarial review fixes

An independent review found and the final tree fixes:

- Chat reply reconstruction now binds each completed reply to the model intent
  immediately before its receipt, not the previous reply turn.
- DeepSeek/llama thought items use the `reasoning_content` item type.
- Duplicate JSON object keys serialize last-wins, matching `obj_lookup` and
  `serde_json::Value`.
- ATS `journal-stream` emits the intact frame prefix plus `T corrupt ... Z` for
  malformed payloads and dangling blobs, instead of an `X` stream.
- `money.parse_decimal_str` rejects empty mantissas (`"+"`, `"e5"`, `"E-5"`)
  instead of returning zero.
- `run-command` is documented as shell-command semantics (`SHELL_COMMAND`),
  not direct argv execution.
- Event fallback payer uses the last recorded `terms` payer when a model
  intent omits `billing`.

## Known discrepancies and limitations

See `../README.md` and `../DESIGN.md`. The material limitations are: no full
Mercury state event, no Responses/Claude Code/V1 request bodies, no subagent
result blocks embedded in user turns, UTC day labels in cost reports, unknown
record fields ignored by Mercury, missing macOS Seatbelt sandbox port,
byte-at-a-time JSON file reading and un-freed parser ref cells in ATS, macOS
`libproc` descendant counting, and no verified FreeBSD run.
