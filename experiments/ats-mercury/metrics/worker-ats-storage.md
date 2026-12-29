# Worker metrics: ATS storage, framing and journal

Date: 2026-12-29
Worktree: `/Users/sein/Code/honk-industries/skein-sisyphean`, branch `experiment/ats-mercury`

## Source lines

```
15 ats/src/sha256.sats
354 ats/src/sha256.dats
56 ats/src/frame.sats
1002 ats/src/frame.dats
16 ats/src/journal.sats
1423 ats/src/journal.dats
818 ats/tests/storage_test.dats
3684 total
```

No `$UNSAFE` casts or fabricated proofs are used in the owned files.
The only FFI declarations are ordinary libc/system bindings (`fwrite`,
`fflush`, `fileno`, `fsync`, `fcntl`, `ftruncate`, `flock`, `rename`,
`unlink`, `mkdir`, `chmod`, `getpid`, `clock_gettime`, `system`, `exit`) and
prelude/libats declarations.

## Implemented behavior

- `sha256.sats` / `sha256.dats`: pure safe ATS SHA-256 over `stringbuf` ranges
  and over the concatenation of two ranges (used for frame digest prefixes
  without copying payload bytes). Lowercase hex output. Verified with empty,
  `abc`, 56-byte and buffer-backed vectors, plus every frame hash in the v1
  fixture.
- `frame.sats` / `frame.dats`: HJNL2 writer/parser and read-only HLOG1 parser.
  `frame_read_one` mirrors `src/frame.rs` for header UTF-8/control validation,
  token validation, HLOG1 metadata validators, length parsing/overflow,
  trailer/marker checks, torn-vs-corrupt classification and exact detail text
  (`<why> at seq <n>, offset <at>` / `incomplete record at seq <n>, offset <at>`).
  `frame_parse_after` starts at an arbitrary sequence and previous hash.
  `frame_append_file` computes the hash chain, appends header/payload/trailer,
  flushes and synchronises with `fcntl(F_FULLFSYNC)` falling back to `fsync`.
  `frame_repair_torn_tail` refuses corrupt logs, truncates torn logs and
  synchronises. `frame_verify_blob` implements v1 blob resolution (length and
  SHA-256 verification).
- `journal.sats` / `journal.dats`:
  - `journal_stream_dir`: reads `journal.hlog`, resolves BlobRef payloads with
    `blobs/<sha256>` verification, encodes records with `json_parse_bytes`, and
    emits SKIPC1 (`F`, `T`, `Z`). Frame-level corrupt tails emit the intact `F`
    prefix, `T corrupt <offset> <detail-hex>`, then `Z`. Torn tails emit the
    intact prefix, `T torn ...`, then `Z`. Missing/unreadable journal files emit
    `X <detail-hex>` without `Z`. Payload resolution errors (dangling/mismatched
    blob, malformed JSON, invalid `at`) also emit `X` without `Z` and return
    nonzero; this is documented here as the chosen refusal behavior.
  - `journal_append_file`: creates the thread directory if needed, takes the
    `writer.lock` exclusive `flock` (nonblocking), validates existing frames and
    payloads, validates the record JSON is an object, prepends
    `"at":<now_ms>` only when the top-level object has no `at` key, stages and
    publishes blobs at the 32 KiB threshold (`blobs/<sha256>`, fsync, rename,
    directory fsync), appends the HJNL2 frame, syncs the log and directory. No
    synthetic `Open` record is created. A failed blob publication leaves the
    journal unchanged. Lock contention returns an error.
  - `journal_recover_dir`: refuses v1 threads, verifies existing frames and
    payloads, refuses corruption without modifying the file, truncates a torn
    tail, and fsyncs the repaired log. Lock contention returns an error.
  - `frame_check_file`: deterministic summary lines (`layout`, `frame <seq>
    <sha> <payload-len>`, `tail <kind> <offset> <detail>`), with v1 blob
    verification.
- `storage_test.dats`: covers SHA vectors, v1 HLOG1 fixture and blob
  resolution, ATS-generated HJNL2 chain/round-trip/parse_after, every byte
  truncation point of a 3-frame log (clean at boundaries, torn elsewhere with
  exact seq/offset detail), byte-flip/SHA/trailer/length/header corruption cases
  (including missing newline, non-UTF-8 and control headers, length overflow,
  intact trailer contradicting a torn payload, damaged record before unfinished
  trailer, trailer mismatch, SHA mismatch), blob round-trip, dangling and
  mismatched blob refusal, failed blob publication leaving the journal
  unchanged, no-`at` timestamp insertion, lock contention, recovery of torn and
  corrupt logs, and torn/corrupt stream tail emission.

## Verification commands and results

```
$ cd experiments/ats-mercury
$ rm -f build/storage_test
$ /usr/bin/time -p make build/storage_test
patscc -DATS_MEMALLOC_LIBC -IATS ats/src -o build/storage_test \
  ats/src/sha256.dats ats/src/frame.dats ats/src/journal.dats \
  ats/src/json.dats ats/tests/storage_test.dats \
  -L/opt/homebrew/Cellar/ats2-postiats/0.4.2_1/lib/ats2-postiats-0.4.2/ccomp/atslib/lib \
  -latslib
real 1.12
user 0.92
sys 0.18
$ ls -lh build/storage_test
-rwxr-xr-x  762K build/storage_test
$ ./build/storage_test
blobs is not a directory
writer_locked: another process is using this thread
refused_corruption: SHA-256 mismatch at seq 1, offset 0
storage_test: 65 passed, 0 failed
exit=0
```

The three stderr lines above are expected diagnostics from the negative tests
(failed blob publication, lock contention, corrupt recovery). All 65 assertions
pass and the test exits 0.

The same test was also compiled directly with the task's `patscc` invocation
without `-IATS ats/src`; it built and passed. The v1 fixture was additionally
checked with `frame_check_file(..., "v1", stdout_ref)` (12 frames, clean tail,
both v1 blobs verified), and `journal_stream_dir` was smoke-tested on synthetic
fixtures for clean, torn-tail and corrupt-frame threads.

## Failed attempts and diagnostics encountered

- ATS syntax/type learning iterations during implementation (all resolved):
  record typedefs use `=` not `:`; nullary constructor patterns require `()`;
  recursive functions must be `fun` (not `fn`); `List0(T)` is needed instead of
  `list(T)`; `ulint` literals need explicit conversion because `int` is signed;
  `g0uint2int_ulint_int` has no C macro in this ATS installation, so conversions
  go through `ulint -> uint -> int`; the 32-bit mask constant must be built as
  `(1 << 32) - 1` rather than `ulint(0xffffffff)` (which sign-extended);
  `stringbuf_get_at` returns `0..255` for in-range bytes (verified with `0xFF`)
  and `-1` only out of range; `prefix`, `mod`, `val` and `ref` are reserved
  identifiers; a linear `stringbuf` cannot be captured by a nested function;
  `val` declarations are not allowed after `in` in an expression body;
  `case` inside a `while {}` block needs `val () = case ...`; overloaded string
  `=`/`!=` is ambiguous with string literals, so explicit
  `eq_string_string`/`neq_string_string` calls are used.
- `test_file_islnk` is declared in the prelude but has no implementation in
  this installation's `prelude/CATS/filebas.cats`; file checks therefore use
  `test_file_isreg` (regular-file check) rather than a no-follow symlink check.
  This is a known limitation compared with `plain_file`/`own_file` in
  `src/durability.rs`.
- First storage test run: `58 passed, 5 failed`. Root cause was a stray
  `if ~(overflow1) && ~(overflow2)` branch in the HJNL2 `end > raw.len` path
  that always returned `length overflow`; removed. One test expectation was
  also wrong: truncating the final 5 bytes of a 2-frame log removes the last
  frame on recovery, so the test now appends a partial third header and expects
  recovery to restore the original 2-frame length. Subsequent runs: 61/2, 62/1,
  63/0, then 65/0 after adding torn/corrupt stream-tail checks.
- Earlier `storage_test.dats` helper edits briefly left the test file truncated
  to 238 lines; the file was rewritten in full and re-verified (65 passed).

## Dependencies and footprint

- No new dependencies, no handwritten C/Rust/Python/JavaScript in the runtime.
- Uses ATS prelude/libats `stringbuf`, `ref`, `arrayref` (through libats) and
  ordinary libc bindings; links only `libatslib.a` as required.
- Linear `FILEref` values are closed on all paths; lock files are closed to
  release `flock`. Integer file descriptors are used only transiently for
  `flock`/`fcntl`/`fsync`/`ftruncate`/`fileno` on open `FILEref`s rather than
  ATS `Fildes` views, which are awkward to consume safely in this ATS release.
