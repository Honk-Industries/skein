# Worker Mercury core metrics

Date: 2026-12-29
Worktree: `/Users/sein/Code/honk-industries/skein-sisyphean`, branch `experiment/ats-mercury`
Toolchain: Mercury 22.01.9 (`mmc`) on `aarch64-apple-darwin`, `hlc.gc` grade from Homebrew.

## Implemented

- `experiments/ats-mercury/mercury/ipc.m`
  - SKIPC1 line parser: magic `SKIPC1`, `F <seq> <at|-> <sha> <value>`, `T <clean|torn|corrupt> <offset> <detail-hex>`, `X <detail-hex>`, `Z`.
  - Typed `json` value (`jnull`, `jbool`, `jnum(raw)`, `jstr(decoded UTF-8)`, `jarr`, ordered `jobj` with duplicate keys).
  - Validates decimal fields, 64-character lowercase frame hashes, lowercase hex strings, UTF-8 in decoded hex strings, JSON number grammar and stream ordering.
  - Typed `ipc_error` constructors for malformed magic, lines, messages, frames, tails, hex, values, decimals and missing/extra messages.
  - Object lookup returns the last duplicate key, matching `serde_json` insertion behavior.
  - Small JSON text parser and compact JSON writer in Mercury for tool arguments, tool output and event lines.
- `experiments/ats-mercury/mercury/records.m`
  - Typed records for `Open`, `Terms`, `Say`, `Intent`, `Receipt`, `NotCopied`, `Changed`, `Page`, `Search`, `Undone`, `Shortened`, `End`, `Ask`, `Answer`, `Withdraw`.
  - Nested types for `Terms`/`Route`/`SearchService`, `ModelRequest`, `ModelReply`, `ReplyStatus`, `BillingOutcome` (settled pico integer/string, verified_zero reason, not_metered, unknown reason + optional reported picos), `ToolCall`/`ToolCallFunction`, `ToolResult`, `Used`, `Origin`/`Spend`, `Change`/`SavedFile`, `Picture`, `Newest`, `PriceConfig`.
  - Unknown record kinds and malformed required fields return typed `record_error`; unknown additional fields are ignored.
  - Pico-dollar fields use Mercury `integer`.
  - Helpers for route provider/brief, search recipient, picture bytes, used CPU ms, USD decimal parsing matching `money.rs` rounding/exponent rules.
- `experiments/ats-mercury/mercury/replay.m`
  - Validates and replays records like `Thread::check`/`push_checked`: first record `Open`, renderer 1, empty or 32 lowercase hex thread id, no second open, duplicate effect ids rejected, receipt requires matching open intent with fitting outcome and not already done, ask id/title/duplicate/active/permission-choices rules, answer/withdraw id and choice/text rules.
  - Tracks records/shas/times, effects, seen asks, active open ask, role/id, terms, open effects, `is_open`, `has_effect`, `has_ask`, `awaits_reply`, `last_call_unanswered`, `next` (`Wait`, `WaitAnswer`, `CallModel`, `RunTools` pending calls with terms reach equality), `turn_starts`, `current_turn_counts`.
  - Replay over frame records with seq/at/sha and tail state; torn tail succeeds, corrupt tail and X stream errors return typed `replay_bad`.
- `experiments/ats-mercury/mercury/events.m`
  - Event builder matching `src/events.rs` for `Began`, `Terms`, `Model`, `Said`, `Request`, `Reply`, `Tool`, `ToolEnd`, `Search`, `NotCopied`, `Changed`, `Undone`, `Shortened`, `Lost`, `Failed` (including `not_sent` id/fields), `Stopped`, `Finished`, `Busy`, `Ask`, `Answered`, `Withdrawn`, and `renewed`.
  - `rest()` behavior for open effects and open asks; unknown vs zero vs not_metered vs settled cost; `not_sent` excluded from reply/cost/turn counts; context measured/estimated updates including `shortened` accounting; reply problem wording, error code/plain/stopped parsing, deviations/effort_used, tool output parsing, subagent results/cited parsing, search price parsing.
  - Output JSON lines use the Mercury JSON writer; field order follows Rust struct/enum serialization for typed events and sorted key order for `PictureBrief` JSON values.
- `experiments/ats-mercury/mercury/skein_mercury.m`
  - `skein-mercury replay <ipc-file|->`
  - `skein-mercury events <ipc-file|->`
  - `skein-mercury show --ipc <ipc-file|->` (also accepts `show <ipc-file|->`)
  - Reads stdin for `-`; exits nonzero with stderr diagnostic on malformed stream, record, replay state or corrupt/error tail.
- `experiments/ats-mercury/mercury/tests/replay_test.m`
  - Pure Mercury test program building SKIPC1 streams and checking valid records, missing receipt -> lost/unknown cost, not_sent exclusion, duplicate intent, receipt without intent, wrong outcome type, ask/answer permission rules, torn/corrupt tail, corrupt stream, malformed hex/fields, next/RunTools, reach change, open ask, costs (zero/not_metered/settled), duplicate key lookup, tool/search/renewal, changed/other records.

## Commands and results

Line counts (`wc -l` in `experiments/ats-mercury/mercury`):

```
    915 ipc.m
   1755 records.m
    636 replay.m
   1528 events.m
    297 skein_mercury.m
    921 tests/replay_test.m
   6052 total
```

Fresh isolated build of the five owned modules in a temporary directory (to avoid disturbing other workers' build artifacts in the shared `Mercury/` directory):

```
/usr/bin/time -p mmc --make skein_mercury
```

Result: exit 0, `real 2.05`, `user 1.51`, `sys 0.26` (final isolated build; an earlier isolated build was `real 2.86`).

Worktree incremental build:

```
cd /Users/sein/Code/honk-industries/skein-sisyphean/experiments/ats-mercury/mercury
/usr/bin/time -p mmc --make skein_mercury
```

Result: exit 0, `real 1.72`, `user 0.87`, `sys 0.13` (before final no-op check).
Final no-op check: `mmc --make skein_mercury` -> `** Nothing to be done for 'skein_mercury'.`, exit 0.

Test build and run in an isolated copy of the owned modules plus `tests/replay_test.m`:

```
/usr/bin/time -p mmc --make replay_test
./replay_test
```

Result: exit 0, `replay_test finished`, test exit 0, build `real 2.91`, `user 1.84`, `sys 0.30`.

CLI smoke checks:

```
./skein_mercury replay valid.ipc
./skein_mercury events valid.ipc
cat valid.ipc | ./skein_mercury replay -
./skein_mercury show --ipc valid.ipc
echo bad | ./skein_mercury replay -
./skein_mercury nope
```

Results: valid replay/show/events exit 0 with deterministic JSON lines; stdin `-` works; bad stream exits 1 with `line 1: bad magic: bad`; unknown command exits 1 with usage text. A UTF-8/emoji stream and a tool argument with `\u00e9` and surrogate pair `\ud83d\ude00` also replayed with preserved UTF-8 output.

## Failed attempts / corrections during implementation

- Mercury 22.01.9 rejected character literals for operator punctuation (`':'`, `','`, `'/'`, `'\\'`, `'='`, `'.'`, `'+'`, `'-'`) in expressions; replaced with numeric code comparisons or `char.det_from_int`.
- Mercury functions are not ordered Prolog clauses: overlapping clauses (for example `jobj(Fields)` plus `_`, or `[S]` plus `[S|Rest]`) inferred `multi`/`nondet`; rewrote as single-clause `if-then-else` chains.
- `parse_len_colon` initially read length digits in reverse (`23` became `32`); fixed to build the decimal string in source order.
- `Effect` and `Outcome` are nested objects under the record fields `effect` and `outcome` (verified against Rust test fixtures); initially parsed flattened fields and corrected.
- `serde` treats missing `Option<T>` fields as `None`; relaxed optional-field readers to allow missing as well as `null`.
- `config_host` reversed the host after trimming trailing dots; fixed by reversing back after trimming.
- Mercury strings are UTF-8; `string.from_char_list` re-encodes codepoints, so byte-wise hex decoding and `\u` handling initially produced mojibake; added strict UTF-8 byte decoding in `ipc.m` and store decoded hex as Unicode codepoints.
- `reverse_indexed` initially returned chronological order while `next_scan` expected reverse order, causing `next` to stop at `Say`; fixed to return reverse chronological order.
- Test helper name `contains` collided with `list.contains`; renamed to `has_sub`.
- Test module compilation from `tests/` with the shared build directory needed an isolated copy for verification because `mmc --make` looks for `.mih` files under the current build directory.

## Unsupported fields and limitations

- No `state` event and no `partial` streaming events are produced. `state` requires thread name, working state and listing/tail context not present in the IPC stream; `partial` is live-stream data, not journal records. `events` emits record-derived events plus `rest()` events only.
- `EventBuilder.brief` mode is not exposed; events always use full mode (tool output and image briefs as in normal `skein show -j`).
- `events.m` supports all fields derivable from the supported records; it does not invent unavailable config/subagent/web values. `Terms` brief/plan wording, search recipient, route provider, tool `open`/`search`/`delegate` argument extraction and `ToolEnd` subagent result parsing are implemented from recorded data. Where an operation cannot be represented by the available records, the CLI fails rather than fabricating a value.
- `parse_usd_decimal` follows `money.rs` decimal/exponent/rounding rules but uses arbitrary-precision `integer` and does not reject values that would overflow Rust `i128`; `parse_pico_json` accepts arbitrary non-negative integer text, including values above `u64::MAX` that Rust's JSON number path would reject before string fallback.
- `context_usage` shortened-output length uses the Mercury JSON writer for re-serialization; key order is preserved rather than sorted, which does not change the serialized length, but exotic JSON number normalization by `serde_json::Number` could differ in rare cases.
- `records.m` deliberately ignores unknown additional object fields as requested, even though the Rust `Record` type uses `deny_unknown_fields`.
- Replay exposes the state listed in the task; helpers such as `has_taken`, `has_said`, `has_note`, `shows_pictures`, `open_command`, `open_call`, `last_time`, `before_message`, `end_of_last_turn`, `undone_after`, `newest` and `turns_for` are not implemented in this worker's scope.
- `records.m` reports malformed fields with typed `record_field(kind, detail)` errors; detail is often kind-level rather than the exact serde path.
