# Worker metrics: ATS text module

## Scope

Files owned by this worker:

- `ats/src/text.sats` (API unchanged)
- `ats/src/text.dats` (new implementation)
- `ats/tests/text_test.dats` (new test program)
- `metrics/worker-ats-text.md` (this file)

No `$UNSAFE` casts, `$UN` references or fabricated proofs are used. The module
uses the standard library interfaces in `prelude` and `libats` (`stringbuf`,
`strptr`, `checkast_charNZ`, string/char/integer primitives) and links only
`libatslib.a`.

## Implementation notes

- `text_decode_at` performs strict UTF-8 decoding: overlong forms, surrogates,
  values above U+10FFFF, truncated sequences and unexpected continuation bytes
  return `-1` and consume one byte. Offsets outside the string return `-1` with
  length `0`.
- `text_sanitize` matches `shared/src/text.rs`: newline and tab are retained;
  C0/C1 controls, U+061C, U+2028, U+2029, U+200E, U+200F, U+202A..U+202E and
  U+2066..U+2069 become U+FFFD. Invalid UTF-8 bytes also become U+FFFD.
- `text_single_line` sanitises, splits on the Unicode `White_Space` property
  used by Rust's `split_whitespace`, joins words with one space, and keeps the
  first 2000 scalar values. U+2028/U+2029 are sanitised to U+FFFD before the
  whitespace split, matching the Rust pipeline.
- `text_char_width` matches the ranges in `shared/src/text.rs` (controls and
  combining/zero-width ranges are 0 cells; CJK/fullwidth/emoji ranges are 2
  cells; all other scalars are 1 cell). Invalid scalar values return 0.
- `text_display_width` sums scalar widths. An invalid UTF-8 byte is counted as
  one replacement cell (the terminal rendering of U+FFFD).
- `text_pad_right` and `text_pad_left` pad to a display-cell width. Widths less
  than or equal to the current width return the text unchanged.
- `text_truncate_width` returns the text unchanged when it fits, returns empty
  for `max <= 0`, otherwise reserves one cell for `…` and copies scalar values
  while they fit, including zero-width scalars at the boundary.
- `text_wrap` is a greedy codepoint wrap to display cells. Existing `\n`
  starts a new line and is preserved; consecutive newlines remain blank lines.
  Zero-width scalars never trigger a break, and a wide scalar wider than the
  requested width is placed on an empty line rather than split. `width <= 0`
  returns the text unchanged. Invalid UTF-8 bytes are emitted as U+FFFD.
- `text_strip_ansi` removes ESC CSI sequences (`ESC [`, parameter bytes
  0x30..0x3F, intermediate bytes 0x20..0x2F, final byte 0x40..0x7E) and ESC OSC
  sequences (`ESC ]` up to BEL or ST `ESC \`). Unterminated OSC drops the
  remainder of the input; malformed CSI drops the consumed ESC/parameter prefix
  and leaves following bytes to sanitisation. All remaining text is sanitised
  with the `text_sanitize` rule.
- ATS strings are NUL-terminated C strings, so embedded NUL bytes are not
  representable by the `string` type used in the declared API.

## Source lines

Command (from worktree root):

```
wc -l experiments/ats-mercury/ats/src/text.sats experiments/ats-mercury/ats/src/text.dats experiments/ats-mercury/ats/tests/text_test.dats
```

Result:

```
      27 experiments/ats-mercury/ats/src/text.sats
     529 experiments/ats-mercury/ats/src/text.dats
     274 experiments/ats-mercury/ats/tests/text_test.dats
     830 total
```

## Build and test commands

Final build command (from `experiments/ats-mercury/ats`):

```
/usr/bin/time -p patscc -cleanaft -DATS_MEMALLOC_LIBC -IATS src -o /private/var/folders/57/h9bvh6jn2c16rmpgfzdw7v940000gn/T/opencode/ats-text/text_test tests/text_test.dats src/text.dats -L/opt/homebrew/Cellar/ats2-postiats/0.4.2_1/lib/ats2-postiats-0.4.2/ccomp/atslib/lib -latslib
```

Result:

```
real 0.35
user 0.27
sys 0.08
```

No compiler diagnostics were emitted. The same build was also verified from
the worktree root with
`-IATS experiments/ats-mercury/ats/src` and the corresponding file paths
(compile time: real 0.32, user 0.26, sys 0.07).

Test run:

```
/usr/bin/time -p /private/var/folders/57/h9bvh6jn2c16rmpgfzdw7v940000gn/T/opencode/ats-text/text_test
```

Result:

```
text tests: 197 passed, 0 failed
real 0.09
user 0.00
sys 0.00
```

Exit status: `0`.

Peak memory from `/usr/bin/time -l` on the test binary:

```
maximum resident set size: 2162688 bytes (about 2.06 MiB)
peak memory footprint: 1769808 bytes
```

Rendering throughput (bytes or rows per second) is unavailable: the test
program measures correctness, not per-operation throughput.

The test suite covers UTF-8 scalar and invalid-sequence boundaries, combining
marks, zero-width space, CJK wide characters, emoji, controls, bidi controls,
Unicode whitespace, ANSI CSI/OSC sequences (including malformed and
unterminated forms), padding, truncation boundaries, wrapping with width 0 and
width 1, and 300- to 5000-character inputs.

## Failed attempts and corrections

1. Initial `staload "text.sats"` in `src/text.dats` was not found when
   compiling from the `ats` directory without an include path. Changed to
   `staload "./text.sats"` (resolved relative to the source file); the test
   program uses `staload "text.sats"` with `-IATS src`.
2. Used `==` for equality. ATS resolved it as an unknown symbol; changed to
   `=` for integer, boolean and string equality.
3. A first linked stub failed with an undefined
   `.../src/text.dats__dynloadflag` symbol. Added `#define ATS_DYNLOADFLAG 0`
   at the top of `text.dats`, matching standard ATS library modules.
4. Binding the result of an integer `if` expression with `val` caused
   overload ambiguity on later `+`/`<`/`=` operations (candidates such as
   `add_int_double` and `add_int_float`). Added the typed helper
   `text_choose_int` and restructured the single-line, wrap and ANSI loops so
   arithmetic operands come from typed parameters or function results.
5. The first test run reported `195 passed, 1 failed` because the expected
   value for wrapping `你好世界` at width 3 was wrong; width 3 fits one wide
   character per line. Corrected the expectation; the failing run exited with
   status `1`, confirming nonzero exit on failure. Final run: `197 passed,
   0 failed`, exit status `0`.
6. Early scratch probes checked stringbuf namespacing (`$SBF.`) and safe
   dependent indexing through `g1ofg0_int` with nested bounds checks before
   writing the module; those probes were not part of the final source.
