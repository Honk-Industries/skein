# Chez Scheme reference implementation

This directory is an independent Chez Scheme 10.4.1 implementation of the
Mercury-side contracts in `../DESIGN.md`. It is a reference implementation for
the experiment; it is not a runtime dependency of ATS, Mercury or Rust Skein.
Only Chez Scheme and existing system tools are used. The Scheme runtime does
not shell out to other languages.

## Files

- `util.scm`: UTF-8, string, sorting, saturating arithmetic and small helpers.
- `ipc.scm`: SKIPC1 line protocol, value encoding/decoding, JSON text codec and
  canonical/ordered JSON writers.
- `money.scm`: exact pico-dollar arithmetic (`i128` bounds), decimal parsing,
  ceil rounding, formatting, `BillingOutcome`, `Sum`, and stop thresholds.
- `accounting.scm`: request accounting, deduplication by ID, `not_sent`
  exclusion, cost documents, `Spend` and estimates.
- `journal.scm`: v2 record validation, replay state, `check`/`push` rules,
  `next`, open effects, active ask, turn starts, `last_call_unanswered`, and
  shortening math.
- `context.scm`: context usage accounting and brief/words/warning wording.
- `events.scm`: v2 event interpretation and JSON line serialization.
- `request.scm`: V2 Chat Completions request reconstruction.
- `main.scm`: CLI entry point; `skein-scheme` is the launcher.

## CLI

Run `scheme/skein-scheme`:

```
skein-scheme events <ipc-file|->
skein-scheme replay <ipc-file|->
skein-scheme cost <ipc-file|->
skein-scheme context <ipc-file|-> [limit]
skein-scheme request <ipc-file|-> <record-index>
skein-scheme show <ipc-file|->
```

`request` takes a zero-based record index and requires a model intent at that
index. It writes the exact request body bytes without a trailing newline, so
`shasum -a 256` can compare it with `request_sha256`.

`replay` writes one canonical JSON document with `thread`, `role`, `records`,
`valid`, `tail`, `tail_detail`, `error`, `next`, `pending_tools`,
`open_effects`, `active_ask`, `last_call_unanswered`, `turn_starts` and
`model_intents`. `cost` mirrors the `skein_cost` version 1 document for the one
thread. `context` writes measured/estimated/outputs/rest, percent, warning,
brief, words and `can_be_shortened`.

`show` emits the event stream and a best-effort `state` line derived from IPC
records. Fields that require the thread directory, configuration files or
filesystem metadata (`name`, `new_price`, `new_route`, `context_limit`,
`waiting`, `resume_command`) are empty or null and are not claimed to match
Rust's directory-aware state.

## Tests and comparison

```
sh tests/run.sh
sh compare.sh
```

`tests/run.sh` runs `tests/test.scm` (216 checks) and, when the Rust reference
binary exists, regenerates fixtures with `../tests/make_fixtures.sh`, converts
their journals to SKIPC1 with the Scheme test helper `tests/journal2ipc.scm`,
and compares external `shasum -a 256` of reconstructed request bodies with the
recorded `request_sha256` values.

`compare.sh` runs Rust, Mercury (when built) and Scheme on the differential
fixtures, records event correctness diffs and request SHA results, measures
source lines, aggregate execution time, throughput, peak RSS, startup latency,
implementation timestamps and writes `metrics.md`. Model token counts and
expenditure are recorded as unavailable because the session harness does not
report them.

## Supported scope and limitations

- IPC: full SKIPC1 parser and value encoding, including duplicate-key
  last-wins lookup, strict lowercase hex, UTF-8 validation, number grammar,
  nesting limit 128, torn/corrupt tails and `X`/`Z` stream rules.
- Replay: v2 records and validation for open, terms, say, intents, receipts,
  changes, pages, searches, undone, shortened, not-copied, end, ask, answer
  and withdraw. Unknown fields on record shapes are rejected.
- Events: all v2 event kinds used by the reference implementation, including
  `lost` with the payer-specific `why` wording and `not_sent` exclusions.
- Costs: exact integers only; no floating point for money. Unknown cost is
  never zero; `not_sent` is excluded from requests, turns and sums.
- Context: measured/estimated/outputs/rest math, shortening, percent,
  warning, brief and words wording with exact formatting.
- Request reconstruction: Chat Completions API with `prompt_version: 2`.
  `prompt_version: 1` (historical V1 templates), `responses` and
  `claude_code` APIs fail with an explicit error. User-requested subagent
  result blocks appended to a `Say` turn are not reconstructed and fail with
  an explicit unsupported-feature error instead of emitting an inexact body.
  Reasoning details, tool calls/results, shortening notices, undo notices,
  piped input, image attachments and web address offers are implemented.
- The Scheme runtime reads files and standard input and uses libc
  `localtime_r` through Chez FFI for local dates; no other FFI is used.
