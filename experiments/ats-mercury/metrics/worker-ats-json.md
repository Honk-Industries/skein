# Worker metrics: ATS JSON module

## Scope

Files owned by this worker:

- `ats/src/json.sats` (existing API preserved; added `json_parse_bytes_chunked`
  and `json_parse_bytes_split` for fragmentation tests)
- `ats/src/json.dats` (new implementation)
- `ats/tests/json_test.dats` (new test program)
- `metrics/worker-ats-json.md` (this file)

No `$UNSAFE` casts, `$UN` references or fabricated proofs are used. The module
uses standard library interfaces in `prelude` and `libats`: `stringbuf`,
`ref`, `arrayref`, `checkast_charNZ`, `checkast_gintBtw`, `fileref`, and
`strptr2string`. It links only `libatslib.a` and the standard C library.

## Implementation notes

- The parser is a byte-at-a-time incremental state machine. `feed_byte` and
  `feed_range` are internal; all cross-feed state lives in the parser state
  record. `json_parse_bytes` feeds one byte at a time, `json_parse_fileref`
  reads one byte at a time with `fileref_getc`, and the chunked/split entry
  points feed ranges while retaining the same state across boundaries.
- Output is written to an internal `stringbuf`. The caller's `out` is appended
  only after a complete value is accepted and EOF is clean; on any failure the
  internal buffer is discarded, `out` is untouched, and `err` receives a
  diagnostic with byte offset and reason.
- UTF-8 is validated both inside and outside strings. Overlong forms,
  surrogates, values above U+10FFFF, invalid lead bytes, bad continuation
  bytes and truncated sequences are rejected. Raw valid non-ASCII UTF-8
  outside a string is rejected as unexpected/trailing input after validating
  the sequence.
- String decoding handles `\"`, `\\`, `\/`, `\b`, `\f`, `\n`, `\r`, `\t`,
  `\uXXXX`, surrogate pairs, lowercase hex output and escaped NUL. Unescaped
  control bytes below 0x20 are rejected; 0x7F is accepted. Lone surrogates and
  malformed pairs are rejected.
- Numbers follow the exact grammar
  `-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?`; raw text is preserved in
  `d<len>:<raw>`. Leading zeros, trailing dots, missing exponent digits,
  leading plus, `NaN`, `Infinity`, and similar forms are rejected.
- Containers emit `a`/`o` at open and `e` at close. Object keys are emitted as
  string tokens in source order; duplicate keys are preserved. Nesting depth
  is limited to 128, with the 129th open rejected.
- `json_hex_string` and `json_hex_buf` emit lowercase hex. `json_hex_buf`
  clamps out-of-range starts and lengths to the buffer bounds.
- `json_parse_fileref` is streaming but reads one byte per `fileref_getc` call
  through a recursive loop. Cost is linear in input bytes with a constant
  per-byte dispatch; there is no whole-file buffer. An ad-hoc 500,000-byte
  leading-whitespace file parsed successfully through `json_parse_fileref`.
- Limitation: parser state uses prelude `ref` and `arrayref` cells. Under
  `-DATS_MEMALLOC_LIBC` those fixed-size non-linear cells are allocated per
  parse call and are not explicitly freed by the parser.

## Source lines

Command (from worktree root):

```
wc -l experiments/ats-mercury/ats/src/json.sats experiments/ats-mercury/ats/src/json.dats experiments/ats-mercury/ats/tests/json_test.dats
```

Result:

```
      34 experiments/ats-mercury/ats/src/json.sats
    1109 experiments/ats-mercury/ats/src/json.dats
     526 experiments/ats-mercury/ats/tests/json_test.dats
    1669 total
```

## Build and test commands

Final build command (from worktree root):

```
/usr/bin/time -p patscc -DATS_MEMALLOC_LIBC -o /private/var/folders/57/h9bvh6jn2c16rmpgfzdw7v940000gn/T/opencode/json_test experiments/ats-mercury/ats/src/json.dats experiments/ats-mercury/ats/tests/json_test.dats -L/opt/homebrew/Cellar/ats2-postiats/0.4.2_1/lib/ats2-postiats-0.4.2/ccomp/atslib/lib -latslib
```

Result:

```
real 0.43
user 0.34
sys 0.08
```

Exit status: `0`. No compiler diagnostics were emitted. The same build was
also verified from `experiments/ats-mercury/ats` using
`src/json.dats tests/json_test.dats` (exit status `0`).

Test run:

```
/usr/bin/time -l /private/var/folders/57/h9bvh6jn2c16rmpgfzdw7v940000gn/T/opencode/json_test
```

Result:

```
json_test: all tests passed
        0.11 real         0.03 user         0.00 sys
             3964928  maximum resident set size
             3490128  peak memory footprint
```

Direct exit status: `0`.

The test suite covers valid scalars, numbers, escapes, Unicode escapes,
surrogate pairs, raw UTF-8, containers, duplicate keys, whitespace, every
split point, every chunk size for valid inputs, byte-at-a-time feeding,
malformed literals/numbers/strings/containers, controls, invalid UTF-8 inside
and outside strings, 128/129 nesting depth, hex helpers, range checks,
unchanged `out` on failure, and `json_parse_fileref` including an unescaped NUL
control byte written with `fileref_putc_int`.

## Failed attempts and corrections

1. Early probes staloaded only `libats/SATS/stringbuf.sats`; linking failed
   with unresolved `stringbuf_*` symbols. Added
   `staload _ = "libats/DATS/stringbuf.dats"`.
2. First record type used `field: type`; ATS parsing failed. Changed to
   `field = type` record syntax.
3. Several functions placed `val` bindings after `in` in a `let`; ATS reported
   `end`/expression parse errors. Moved bindings before `in` and nested `let`
   where needed.
4. Binding integer `if` expressions with `val` led to overload ambiguity on
   later `+`/`<`/`<>` operations (`add_int_double`/`add_int_float` and similar).
   Added `: int` ascriptions around value-producing `if` expressions.
5. `arrayref_get_at_gint`/`set_at_gint` with `g1ofg0(depth - 1)` left an
   unsolved `>= 0` constraint. Replaced with `checkast_gintBtw` runtime-checked
   bounds proofs for the stack index.
6. Linking `json.dats` with the test initially produced an undefined
   `...json.dats__dynloadflag` symbol. Added `#define ATS_DYNLOADFLAG 0` at
   the top of `json.dats`.
7. Test compile reported operator fixity errors for negative literals in
   argument position (`-5`, `-1`). Changed to ATS negative syntax `~5`, `~1`.
8. Test compile rejected `val () = exit(1)` because `exit` does not return
   `void` in the expected pattern. Changed to `val _ = exit(1)`.
9. First test run failed `nested object` because the expected encoding missed
   one closing `e` (`os1:61os1:62aee` instead of `os1:61os1:62aeee`). Corrected
   the expectation; the failing run exited with status `1`, confirming the test
   program exits nonzero on failure. Final run: `json_test: all tests passed`,
   exit status `0`.
10. ATS string literals containing `\000` have length 0, so the test could not
    append a NUL input byte through `stringbuf_insert_strlen` with a literal.
    The unescaped-NUL control case is tested through a temporary file written
    with `fileref_putc_int`.
11. Relative staload `../src/json.sats` from the test directory was not found
    by ATS; changed to `./../src/json.sats`, which resolves relative to the
    test source file.
