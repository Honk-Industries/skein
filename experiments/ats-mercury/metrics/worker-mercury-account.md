# Mercury accounting worker metrics

Toolchain: Mercury 22.01.9 (`mmc`) on `aarch64-apple-darwin`, installed `hlc.gc` grade.
No foreign C code and no floating point financial arithmetic.

## Files and line counts

| File | Lines |
| --- | ---: |
| `mercury/money.m` | 370 |
| `mercury/accounting.m` | 408 |
| `mercury/context.m` | 402 |
| `mercury/policy.m` | 605 |
| `mercury/tests/account_test.m` | 1032 |
| **Total** | **2817** |

## Implementation summary

- `money.m`: arbitrary-precision `integer` pico-dollar wrapper bounded by the
  Rust `i128` maximum; exact decimal parsing with trim, leading `+`, exponent
  range `-30..18`, strict/ceiling rounding, zero and overflow handling;
  decimal/display/JSON formatting; `BillingOutcome` and `reported_cost_picos`.
- `accounting.m`: `Call`, `Usage`, `Sum` classification, fields/cells,
  request-ID deduplication with complete-copy preference, and `Spend`
  combination, estimation, stop-line and refusal wording; `local_is_free`
  positive-evidence rule over event sequences.
- `context.m`: context usage accounting, exact warning/brief/words wording,
  comma grouping, integer binary64 emulation for Rust's `round()` formatting,
  saturation and shorten-record arithmetic.
- `policy.m`: protected/secret/hidden name rules, copy and key rules,
  component-wise path containment, canonical path intersection, and
  fail-closed view validation. Not implemented: filesystem canonicalization,
  symlink resolution, directory existence checks, passwd/HOME lookup,
  credential-file existence filtering, platform sandbox profile generation,
  and full Unicode case folding (ASCII case folding matches Rust).

## Compilation from `experiments/ats-mercury/mercury`

Commands:

```sh
for m in money accounting context policy; do
  mmc --make-interface "$m.m" || exit 1
  mmc --make-short-interface "$m.m" || exit 1
done
/usr/bin/time -p mmc --compile-only money.m accounting.m context.m policy.m
/usr/bin/time -p mmc --compile-only tests/account_test.m
```

Results:

- Interface generation: exit 0, no diagnostics.
- Module compile-only: exit 0, no diagnostics; `real 0.48`, `user 0.39`, `sys 0.06`.
- Test module compile-only: exit 0, no diagnostics; `real 0.35`, `user 0.31`, `sys 0.02`.

## Full `mmc --make` test build and run

Because `mmc --make` requires the main module source in the current directory,
the five source files were copied to a temporary build directory and built
there with the same sources:

```sh
BUILD=$(mktemp -d)
cp money.m accounting.m context.m policy.m tests/account_test.m "$BUILD"/
cd "$BUILD"
/usr/bin/time -p mmc --make account_test
/usr/bin/time -p ./account_test
```

Results:

- `mmc --make account_test`: exit 0, no diagnostics; `real 1.10`, `user 0.85`, `sys 0.21`.
- `./account_test`: `account_test: all tests passed`; exit 0; `real 0.12`, `user 0.01`, `sys 0.00`.
- The test program calls `io.set_exit_status(1, !IO)` on any failure. Earlier
  failing runs exited with status 1 (for example, after the first run reported
  `account_test: 131 test(s) failed`, exit code 1).

## Failed attempts during development

- Mercury syntax: `if ... then ... ; ...` chains were rewritten to
  parenthesized `Cond -> Then ; Cond2 -> Then2 ; Else` chains; nested
  if-then-else branches were parenthesized; bool-valued functions in
  conditions were compared with `= yes`.
- Type/mode errors: imported `int`/`bool`/`list` in the correct sections,
  declared helper predicates explicitly, and replaced overlapping function
  clauses with single `if` clauses to keep determinism `det`.
- `string.remove_prefix` in Mercury takes `(Prefix, String, Rest)`, not
  `(String, Prefix, Rest)`. The first implementation used the wrong order and
  caused `+1.50` parsing and all prefix-based policy checks to fail. Fixed in
  `money.m` and `policy.m`.
- `string.remove_suffix` takes `(String, Suffix, Rest)`; verified by test.
- Money test expectation corrected: `0.00000000000000001` is below one
  pico-dollar and is rejected strictly (or rounds to 1 with `ceil_round`), not
  zero. Only all-zero digits parse as zero.
- Money negative-shift overflow check moved into the negative-shift branch so
  that a long fractional string whose kept digits fit in `i128` matches Rust
  (verified with a 41-digit input).
- Policy `validate_read_list` base case initially returned an error for an
  empty remaining list, rejecting every view; corrected to `check_ok` while
  keeping the empty `view.read` rejection in `validate_view`.
- Policy `is_secret` test expectations corrected: `is_secret` applies to one
  path component, as in `src/sandbox/rules.rs`; multi-component cases are
  checked through `is_hidden`.
- Initial test file type/syntax fixes: `lookup_entry` returns the stored
  `maybe(call)` directly, `max_pico` helper added for `pico_usd` values, and
  non-exhaustive if-then-else chains given final `else` branches.
