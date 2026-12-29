# Skein in ATS2 and Mercury: experimental design

This directory contains an experimental alternative runtime. It does not replace
the Rust implementation and does not modify installed Skein state. The Rust
implementation and its tests remain the behavioural reference.

## Language allocation

ATS2 (Postiats) owns:

- process lifecycle, cancellation, file locks and resource ownership;
- terminal rendering, UTF-8 decoding and display-width layout;
- streaming JSON parsing;
- durable journal framing, hashing, blob storage and recovery;
- filesystem and operating system interfaces.

Mercury owns:

- journal replay, record validation and event interpretation;
- historical request reconstruction;
- agent orchestration and conversation state;
- permission and policy evaluation;
- exact cost and context accounting.

The runtime contains no handwritten Rust, C, C++, Python or JavaScript. ATS
and Mercury are compiled to C by their compilers. Standard system-library
bindings are used through the languages' FFI declarations.

## Independent Chez Scheme reference implementation

`scheme/` contains a separate Chez Scheme reference implementation used for
differential comparison. It consumes the same SKIPC1 IPC stream and implements
journal replay, exact cost accounting, context accounting and historical
request reconstruction with immutable functional Scheme, exact arithmetic and
tail recursion. It is not a dependency of the ATS/Mercury runtime and is not
linked into `skein-ats` or `skein-mercury`. Its measurements and comparison
with Mercury and Rust are recorded in `scheme/metrics.md`.

## Build and toolchains

Target: macOS ARM64 (Apple silicon). FreeBSD compatibility is investigated in
`README.md`; only macOS is verified by the test commands here.

Verified toolchains on 2026-12-28/29:

- ATS/Postiats 0.4.2 (`patscc`, `patsopt`) with Apple clang 21.0.0.
- Mercury 22.01.9 (`mmc`) on `aarch64-apple-darwin`.
- Chez Scheme 10.4.1 (`petite`, `scheme-script`), only for the independent
  `scheme/` reference implementation.

ATS code is compiled with `-DATS_MEMALLOC_LIBC` and linked against the
toolchain's `libatslib.a`. Mercury uses the `hlc.gc` grade produced by the
Homebrew bottle.

## IPC protocol (version 1)

The ATS process reads storage and parses JSON. It sends a line-oriented,
ASCII-only stream to Mercury. Strings are hex-encoded so that arbitrary UTF-8
bytes, control characters and NUL bytes survive the transport. The protocol is
small enough to inspect with a terminal and to parse without a JSON library.

Every line ends with `\n`. The stream starts with the magic line:

```
SKIPC1
```

Messages:

```
F <seq> <at|-> <sha> <value>
T <clean|torn|corrupt> <offset> <detail-hex>
X <detail-hex>
Z
```

- `F`: one intact journal frame. `seq` is decimal, `at` is decimal Unix
  milliseconds or `-` when absent, `sha` is the 64-character lowercase frame
  hash, and `<value>` is the parsed JSON value of the frame payload (after
  blob resolution). `at` is taken from the payload's `at` field when present.
- `T`: the tail state after all intact frames. `offset` is the byte offset
  relative to the start of the journal file. `detail-hex` is hex-encoded UTF-8
  detail text (empty when clean).
- `X`: an error that prevented the operation. `detail-hex` is hex-encoded
  UTF-8 text.
- `Z`: end of stream. It is absent after an `X` error.

Value encoding (one token, no whitespace):

```
n                  null
f                  false
t                  true
d<len>:<text>      JSON number, raw decimal text of <len> bytes
s<len>:<hex>       JSON string, <len> decoded UTF-8 bytes, lowercase hex
a <value>* e       array, terminated by e
o (<s-token><value>)* e   object, keys are string tokens, terminated by e
```

Objects preserve source order and duplicate keys. A Mercury reader uses the
last occurrence of a duplicate key, matching `serde_json`'s map insertion
behaviour. Numbers are never converted to floating point. The ATS parser
validates JSON syntax, UTF-8, escapes, surrogate pairs, control characters,
number grammar and nesting depth (limit 128).

`journal-stream` emits `F` lines for every intact frame, then one `T` line,
then `Z`. A corrupt record ends the intact prefix: frames before it are emitted
and `T corrupt <offset> <detail>` describes the damage, matching `skein show -j`,
which shows the valid prefix and reports a damaged thread. A torn tail is not
corrupt: frames before it are emitted and `T torn ...` describes it. `X` is
reserved for I/O or transport failures that prevent reading the journal at all
(for example, a missing file).

The IPC transport is used by `skein-mercury` to read a journal through
`skein-ats`. `skein-ats journal-stream <thread-dir> <ipc-file>` writes the
stream to a file so Mercury can invoke it with `io.call_system`; when the file
is `-`, ATS writes to standard output.

## ATS module contracts

- `ats/src/sha256.sats`, `sha256.dats`: pure SHA-256 over bytes; lowercase hex.
- `ats/src/frame.sats`, `frame.dats`: frame parsing, hash-chain verification,
  append and torn-tail repair for `HJNL2` and read-only `HLOG1` layouts.
- `ats/src/json.sats`, `json.dats`: streaming JSON parser and IPC value writer.
- `ats/src/text.sats`, `text.dats`: terminal sanitisation, UTF-8 codepoint
  iteration, display width, padding, truncation and line wrapping.
- `ats/src/journal.sats`, `journal.dats`: journal read/stream/write/recover,
  blobs, writer lock, atomic publication and fsync.
- `ats/src/proc.sats`, `proc.dats`: process groups, spawn/exec, timeout,
  cancellation and no-retry reporting.
- `ats/src/main.dats`: `skein-ats` command line.

ATS ownership rules:

- file descriptors, locks and child-process handles are linear values consumed
  by close/release/wait operations;
- array bounds and lengths use dependent `size`/`nat` indices where the
  compiler can verify them;
- no `$UNSAFE` casts and no fabricated proofs are used to bypass linear or
  dependent checking. Standard-library safe interfaces and ordinary system
  bindings are allowed.

## Mercury module contracts

- `mercury/ipc.m`: decode `SKIPC1` lines and the value encoding.
- `mercury/records.m`: typed journal records, billing outcomes and reply data.
- `mercury/replay.m`: validate and replay records into thread state; derive
  `next`, open effects, turn boundaries and `last_call_unanswered`.
- `mercury/events.m`: convert replay transitions into `v: 2` events matching
  the Rust event interpretation for supported records.
- `mercury/money.m`: exact pico-dollar arithmetic with `integer`, decimal
  parsing/formatting, rounding rules and overflow limits matching Rust's i128.
- `mercury/accounting.m`: cost classification, sums, spend estimates,
  threshold checks and request deduplication by ID.
- `mercury/context.m`: context usage accounting and warning wording.
- `mercury/policy.m`: view/path containment, protected/secret names, subagent
  permission intersection and explicit-consent checks.
- `mercury/request.m`: historical conversation reconstruction and chat request
  rebuilding for supported API forms.
- `mercury/main.m`: `skein-mercury` command line.

Mercury modes and determinism:

- pure functions (`func`, `pred ... is det/semidet`) are used for money,
  accounting, context and policy evaluation;
- state transitions that can fail return a typed error and are not promised
  `det` unless every branch is handled;
- no purity, mode or determinism promise is made for I/O or process
  interaction. The declarations state the actual mode and determinism.

## CLI surface

`skein-ats`:

```
skein-ats json-check <file|->
skein-ats journal-stream <thread-dir> <ipc-file|->
skein-ats journal-append <thread-dir> <record-json-file>
skein-ats journal-recover <thread-dir>
skein-ats frame-check <file> [v1|v2]
skein-ats text-render <operation> [arguments]
skein-ats run-command [--timeout-ms N] [--cancel-file PATH] -- SHELL_COMMAND
```

`skein-mercury`:

```
skein-mercury replay <ipc-file|->
skein-mercury events <ipc-file|->
skein-mercury show [--ipc] <ipc-file|->
skein-mercury cost <ipc-file>...
skein-mercury context <ipc-file|->
skein-mercury request <ipc-file|-> <record-index>
skein-mercury request --intent <ipc-file|-> <n>
```

Commands that read a thread directory invoke `skein-ats journal-stream` and
consume the documented IPC stream. No command modifies a thread except the
explicit `journal-append` and `journal-recover` operations in `skein-ats`.

## Preserved guarantees

- A journal record is written and synchronised before its external action; a
  receipt is written afterwards. A missing receipt is reported as unknown and
  is never retried automatically.
- Costs are classified as settled, verified zero, not metered or unknown.
  Unknown is never zero. Financial arithmetic uses integer pico-dollars only.
- `not_sent` replies are excluded from requests, costs and conversation turns.
- Historical requests are rebuilt from records, including omissions and tool
  results, for the supported API forms.
- Permissions and policy checks fail closed for canonical paths and the
  documented pure rules; filesystem canonicalization and existence checks are
  not ported. Project roles and subagents can only reduce authority.
- Cancellation terminates the process group and reports the outcome without
  repeating a request.

## Verification

- Differential tests run the Rust binary and the experimental binaries on the
  same fixtures and adversarial inputs.
- ATS and Mercury unit tests cover malformed JSON, every byte-boundary split,
  Unicode edge cases, interrupted writes, missing receipts, arithmetic
  boundaries and invalid state transitions.
- Metrics are recorded under `metrics/`: source lines, dependency footprint,
  compiler diagnostics and failed attempts, compilation time, startup latency,
  peak memory, replay throughput, rendering performance and model usage
  (unavailable figures are recorded as unavailable, not zero).
