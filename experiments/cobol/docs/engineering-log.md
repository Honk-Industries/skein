# Engineering log and chronology

This log preserves the sequence of verified milestones, measurements, review
findings, reproductions, fixes, failed approaches, and superseded conclusions
for the COBOL experiment. Earlier numbers are kept with their date/commit so
later changes do not erase the record.

## Working rules from owner steering

- **Bounded review rounds:** repeat independent review only for unresolved
  material findings or regressions; avoid perpetual polishing.
- **Evidence-based parity:** mark a guarantee complete only when supported by
  executable tests. Distinguish mock-verified behavior (loopback deterministic
  mocks), differentially verified behavior (compared against the production
  Rust `skein` crate), and live-unverified behavior (for example real TLS,
  credentials, or network endpoints not exercised).
- **Controlled interface changes:** frozen interfaces may change when evidence
  demonstrates a correctness problem, but not merely because another
  implementation looks cleaner.
- **Next focus after context shortening:** integrated lead/worker execution and
  increasingly demanding mock self-hosting workloads. CLI and TUI parity wait.
- Keep one narrowly scoped component per subagent with relevant Rust reference
  tests; preserve the engineering log and parity matrix as the durable handoff.
- Keep existing boundaries: no changes to `main`, no releases, and no paid or
  live application requests.

## Baseline inherited from earlier sessions (`b142bb1`)

State at the start of the multi-turn worker milestone:

- 80 automated tests passing.
- Production source: 24,211 COBOL lines plus 1,552 C shim lines.
- Native SHA-256 benchmark: 131,072 bytes median 5.63 s COBOL vs 0.0048 s
  OpenSSL (~34,000x slower); native SHA-256 retained as a research artifact.
- Orchestrator benchmark: basic 2-job 0.044 s Rust vs 0.053 s COBOL;
  concurrent rendezvous 0.206 s vs 0.225 s; cancel 0.319 s vs 0.335 s; COBOL
  RSS ~66 MiB vs ~3 MiB Rust release harness.
- Prior development-session spend recorded by the local OpenCode session
  database: $2.173135 for the initial COBOL orchestration experiment session
  (`ses_d397705...`) and $0.438728 for the native worker/role session tree
  (`ses_d382ab1...`), total $2.611863 before this milestone. These are model
  API charges from the local session database, not application runtime cost.

Superseded conclusions preserved for context:

- Earlier report text said the COBOL implementation was "smaller in raw lines"
  than the comparable Rust subset. After the multi-turn worker, history, tool,
  and role-policy modules, production COBOL+C is 32,131 lines versus about
  18,400 lines for the comparable Rust subset; the current statement supersedes
  that earlier size comparison.
- Earlier worker documentation described a single-turn worker with no tool
  loop or history rendering; that was true at `b142bb1` and is superseded by
  the multi-turn worker milestone below.

## Multi-turn worker milestone (2026-12-31)

Verified commits:

| Commit | Component |
| --- | --- |
| `e7d7ec4` | Provider Rust-sorted request bodies, dry-run body export, `response_provider` |
| `a4cc80e` | `exec` tool schema and sandboxed result handling |
| `1c7cf30` | Journal-to-chat history rendering and Rust `request-check` |
| `883b661` | Worker role/delegation policy and differential tests |
| `5b610fa` | Multi-turn worker engine (tool loop, limits, accounting, interruption) |
| `f32cfe7` | Acceptance suite (16 tests) |
| `c18ffc9` | Acceptance/benchmark documentation and worker benchmark |

State after `c18ffc9` (superseded by the review-fix state below; preserved for
chronology):

- 138 automated tests passing (`python3 -B -m unittest discover -s tests -p
  'test_*.py' -q`, 52.442 s).
- Production source: 30,579 COBOL lines + 1,552 C lines = 32,131 lines
  (C shims 4.8%).
- Tests/harness: 1,533 COBOL probe lines, 8,130 Python test lines, 940
  benchmark lines (including `bench/sha_baseline.cob`), 1,260 Rust differential
  harness lines; total 11,863 lines.
- Worker benchmark (deterministic loopback mock, 5 repetitions, median):
  direct two-turn worker 0.078 s / 168.1 MiB RSS; lead + one worker 0.089 s /
  168.1 MiB; lead + two workers 0.106 s / 168.2 MiB. Mock cost `$0.000001`
  per request; real paid model cost `$0`.
- Cumulative development-session spend as of `c18ffc9` (snapshot before the
  review-fix work): prior sessions $2.611863 + current session tree
  $1.563800 = $4.175663.

### Independent Mistral 5 Flash review of `b142bb1..c18ffc9`

The review ran in a separate worktree and reproduced findings against the real
Rust crate. Confirmed findings and dispositions:

| # | Finding | Evidence / reproduction | Disposition |
| --- | --- | --- | --- |
| 1 (high) | Acceptance test ran a writable builder concurrently with a reviewer, which production `SUB-02` forbids. | `src/subagents.rs:651-653`; COBOL orchestrator only checked 1..8 jobs. | Fixing test + orchestrator check; docs corrected. |
| 2 (high) | Continuation did not revalidate existing thread role/route/write terms. | Reproduced: `look`/`mock` thread continued as `other` to `/v1/other` and completed. | Fixing worker continuation validation. |
| 3 (high) | Journal writer locked per append, not across a worker run. | Reproduced: two workers interleaved records on one journal. | Fixing run-level lock using new `sp_flock_hold`/`sp_flock_release`. |
| 4 (high) | Request IDs derived from wall-clock milliseconds collided across journals. | Reproduced: two workers both used `m1798709180884`; Rust accounting dedups globally by ID. | Fixing worker operation IDs with pid/thread uniqueness. |
| 5 (high) | Confined spawn inherited parent environment; sandbox spawn return code overwritten before check. | Reproduced env marker leak vs Rust; control-flow check for overwritten `SB-RC`. | Fixed in `0e296d3`: explicit sandbox env only, spawn rc saved/checked, stdin overflow explicit, run-lock shims. Sandbox + journal tests 18 passed. |
| 6 (high) | Malformed/missing/truncated/unidentified provider responses could become `completed`. | Missing choices/message, SSE without `[DONE]`, missing model accepted. | Fixed in `7cc4cea`: requires matching named model, choices/message, SSE `[DONE]`, nonempty answer, valid finish_reason; 21 provider tests passed. |
| 7 (high) | Excess cost precision/zero charges could be recorded as settled zero. | Sub-pico cost truncated; zero cost on paid route classified settled. | Fixed in `7cc4cea`: sub-pico rejected, zero-cost metered/local classification with reasons emitted; provider tests passed. |
| 8 (high) | Cancellation and wall limits did not bound model calls; timeout not capped by remaining wall time. | Reproduced: worker stayed alive 500 ms after SIGTERM; 1 s turn accepted response after 1.573 s. | Fixed in `7cc4cea` (transport cancellation in 50 ms poll slices) and `d7c9c67` (worker timeout capped by remaining wall time; post-receipt wall check appends `End limit` instead of finishing). Acceptance tests assert prompt cancellation and bounded 1 s turn. |
| 9 (high) | `PR-REQ` 1 MiB buffer could overflow with 4 MiB body before send/hash. | Unchecked appends in `provider.cob`. | Fixed in `7cc4cea`: 4,259,840-byte request buffer and explicit bounds checks on every append. |
| 10 (medium) | Shared `SUB-06` budgets, `not_sent` classification, and cached/reasoning tokens incomplete. | Synthetic jobs independent; connection failure mapped `no_reply`; tokens emitted null. | Fixed in `7cc4cea`/`d7c9c67`: `not_sent`/verified_zero with reason, billing reasons, cached/reasoning tokens parsed into receipts; synthetic job per-worker budgets documented as a boundary (shared batch pool not modeled). |
| 11 (medium) | Silent truncation in stdin read and orchestrator diagnostic captures. | 4 MiB+1 stdin accepted; 64 KiB/4 KiB captures. | Fixed/documented: `sp_read_stdin` returns EMSGSIZE (`0e296d3`), worker reports `resource_limit: standard input too large` (`d7c9c67`), tests cover oversized stdin; orchestrator diagnostic captures remain explicitly bounded 64 KiB/4 KiB and are documented as diagnostics, while result content has explicit 1 MiB check. |
| 12 (medium) | Differential harness role-policy/tool-exec helpers mirror production policy rather than calling private `Lead::prepare`. | Harness uses real `role`/`View::run` but reimplements wrapper checks. | Documented as oracle scope limitation in limitations/test docs; not claimed as independent full-policy oracle. |
| 13 (medium/low) | Documentation overclaims: `subagents::result` not invoked by acceptance helpers; "canonical JSON" raw nested fields; parity contradictions; benchmark RSS method; LOC total omitted `sha_baseline.cob`. | Review cited exact lines. | Corrected: authority wording narrowed to `journal::read`/`Thread::check`/`events::ending`/`rebuild_request`; config wording notes raw nested fields; parity contradictions fixed; benchmark adds single-request baseline and states per-process RSS; LOC includes `sha_baseline.cob`. |

### Review-fix integration (`0e296d3`, `7cc4cea`, `d7c9c67`)

Additional verified fixes:

- `0e296d3` — confined spawns use only explicit sandbox environment; sandbox
  spawn return code saved and checked; `sp_read_stdin` rejects overflow;
  `sp_flock_hold`/`sp_flock_release` and `-2` sentinel added; sandbox and
  journal tests 18 passed.
- `7cc4cea` — provider requires named matching model, choices/message, SSE
  `[DONE]`, nonempty answer, valid `finish_reason`; rejects sub-pico/overflow
  costs; classifies zero-cost metered/local with reasons; emits cached/reasoning
  tokens and `not_sent` on connect/write failure; cancellation-aware HTTP
  transport; explicit request bounds; 21 provider tests passed.
- `d7c9c67` — worker holds run-level writer lock, revalidates continuation
  role/route/terms, uses collision-resistant pid/thread request IDs, caps provider
  timeout and checks wall time after receipts, parses new provider fields,
  reports oversized stdin, and orchestrator enforces `SUB-02` (writable
  subagent must be alone); acceptance tests updated to 30 tests.

Final verified state after `d7c9c67`:

- **165 automated tests passing** (`python3 -B -m unittest discover -s tests -p
  'test_*.py' -q`, 55.058 s), including 30 acceptance tests.
- Production source: 32,180 COBOL lines + 1,687 C lines = 33,867 lines
  (C shims 5.0%).
- Tests/harness: 1,539 COBOL probe lines, 9,643 Python test lines, 962
  benchmark lines, 1,260 Rust differential harness lines; total 13,404 lines.
- Worker benchmark (deterministic loopback mock, 5 repetitions, median,
  process-only RSS): direct one-request worker 0.044 s / 172.6 MiB; direct
  two-request tool loop 0.077 s / 172.8 MiB; lead + one worker 0.087 s /
  172.8 MiB; lead + two read-only workers (four requests) 0.103 s / 172.8 MiB.
  Mock cost `$0.000001` per request; real paid model cost `$0`.
- Cumulative development-session spend snapshot at 2026-12-31T10:02:49Z:
  initial COBOL session $2.173135 + native worker/role session tree $0.438728 +
  multi-turn session tree $1.898029 = **$4.509892**. These are local
  OpenCode-recorded model API charges, not runtime cost of the COBOL program.
- Remaining incomplete parity is explicit in [limitations.md](limitations.md)
  and [parity-matrix.md](parity-matrix.md): synthetic job API/shared budgets,
  bounded orchestrator diagnostic captures, no `answer_now` injection, no busy
  retry, no context shortening, no `SUB-09` lead-death watcher, no lead
  journal-terms intersection, only the `exec` tool, no MCP/custom/web/search,
  no full role settings/offers/route loading, and no terminal/CLI parity.

### Second independent Mistral 5 Flash re-review of `8e3fffe`

The re-review confirmed prior findings #3, #5, #9, #11, #12 resolved; #4 and
#10 resolved for the demonstrated cases; and reported remaining defects:

| # | Finding | Reproduction / evidence | Disposition |
| --- | --- | --- | --- |
| 1 (high) | `SUB-02` bypass via continuation: writable thread continued with `changes:false` re-enabled writes and could run concurrently. | Reviewer ran continuation plus another worker; `escaped.txt` created. | Fixed in `c74dd17`: continuation requires `job.changes` matches recorded write access (`subagent "<name>" is writable/read-only; use a new subagent name to change write access`); tests cover rejection and concurrent bypass closure. |
| 2 (high) | Streaming wall limit: `sp_http_read` reset deadline per read; slow-drip response kept 1 s worker alive 3.135 s; DNS outside deadline. | Reproduced with dribbling loopback server. | Fixed in `8012095`: one absolute per-connection deadline reused by all writes/reads; regression test covers slow-drip. Synchronous DNS remains a documented residual limitation. |
| 3 (high) | Provider still accepted truncated/malformed responses: short Content-Length body accepted; SSE later `stop` overwrote earlier `length`; non-string `finish_reason` ignored. | Reproduced with loopback mocks. | Fixed in `8012095`: short Content-Length fails `the response ended prematurely`; SSE preserves earliest bad finish reason; non-string finish reason rejected; tests added. |
| 4 (high) | Billing malformed/negative cost on local route fell through to `verified_zero`; zero-cost validation omitted cached consistency/free-cache. | `-0.01` local and `prompt=0,cached=5` metered reproduced. | Fixed in `8012095`: invalid cost always unknown with malformed reason; cached>prompt rejected; free-cache-hit verified; tests added. |
| 5 (medium) | Continuation route revalidation omitted `stream` settings. | Changing stream false->true continuation accepted. | Fixed in `c74dd17`: Terms route records Rust-compatible `settings` (`{}` or `{"stream":true}`) and continuation rejects mismatches before Say; SSE mock tests added. |
| 6 (medium) | `only_as` alias rejected; `only_from` comparison case-sensitive. | Valid alias/case reproduced. | Fixed in `8012095`: `only_as` is expected model; OpenRouter date suffix accepted when allowed; `only_from` case-insensitive; tests added. |
| 7 (low) | "Globally unique" request IDs overstated (8 hex thread chars, pid/time reuse). | Code review. | Fixed in `c74dd17`: full 32-char thread hash + pid + wall time + count; wording changed to collision-resistant, not mathematical global uniqueness. |
| 8 (low) | Benchmark samples not asserted; parity CTX row contradicted history row; limitations said finish_reason required though absent accepted. | Code/doc review. | Benchmark now validates rc/requests/states/answers/costs; docs corrected. |

Failed approach recorded: per-read socket timeout was mistaken for a
per-request deadline; the fix stores an absolute deadline at connect time and
checks it on every read/write. A second failed approach was relying on
orchestrator-only `SUB-02` validation while worker continuation re-enabled
recorded writes; both layers now enforce write-access consistency.

### Third independent Mistral 5 Flash review of `0f49039`

The third review confirmed prior fixes for continuation write access,
continuation stream settings, request IDs, and most response/billing/identity
cases, and reported five remaining provider/transport defects plus documentation
scope corrections:

| # | Finding | Reproduction / evidence | Disposition |
| --- | --- | --- | --- |
| 1 (high) | Absolute deadline bypassable: successful reads/writes did not recheck clock; connect/TLS had a separate fresh timeout window. | Loopback flood with timeout 5 ms completed 900 KB in ~0.110 s. | Fixed in `6f5dff8`: one absolute deadline from connect start shared across connect/TLS/I/O; checks before and after each operation; flood regression test added. DNS remains documented limitation. |
| 2 (high) | SSE chunks could overwrite earlier model/provider identity (laundering). | `evil`/`Evil` then `mock`/`Mock` accepted despite `only_from: Mock`. | Fixed in `6f5dff8`: keep-first identity with conflict rejection and type checks in chunks and JSON; test added. |
| 3 (high) | Repeated SSE usage objects could launder invalid cost/token state. | Invalid cost then zero cost accepted as verified_zero. | Fixed in `6f5dff8`: repeated non-null usage objects and non-object/non-null usage values rejected as `ambiguous usage`; `usage:null` treated as absent like Rust; usage state reset before parse; tests added. |
| 4 (high) | Malformed cost `"."` accepted as zero. | Local route returned verified_zero. | Fixed in `6f5dff8`: digit-required parse rejects `.`/empty/`+`, preserves `0`, `0.0`, `.5`, `1.`; test added. |
| 5 (medium) | Malformed `Content-Length` fell back to EOF framing. | `Content-Length: nope` accepted. | Fixed in `6f5dff8` and follow-up: malformed/empty/overflowing Content-Length including internal whitespace fails explicitly (only surrounding OWS trimmed); tests added. |
| 6 (medium) | Benchmark RSS mislabeled as invoked-process only. | macOS `/usr/bin/time -l` includes waited children; lead RSS ~181 MB matches worker. | Docs corrected to state process+waited-children max RSS; orchestrator-only remains ~66 MiB. |
| 7 (low) | Probe LOC scope omitted `tests/osshim_probe.c` (83 lines). | Report said 1,539 probes included it; corrected to 1,539 COBOL + 83 C = 1,622. | Docs corrected; test/harness total now 14,236 after final header test. |
| 8 (low) | Test name still said `globally_unique`; worker-acceptance finish-reason wording unqualified. | Review noted. | Test renamed `test_concurrent_workers_have_distinct_intent_ids`; docs qualify "when present". |

A final focused Mistral check of the `6f5dff8` delta found two last edge cases,
fixed in the follow-up commit: Content-Length internal whitespace was stripped
before validation (now only surrounding OWS is trimmed; internal whitespace is
malformed and tested), and `usage:null` followed by a usage object matches
Rust's treatment of null as absent (documented rather than changed).

Final verified state after `6f5dff8`:

- **177 automated tests passing** (`python3 -B -m unittest discover -s tests -p
  'test_*.py' -q`, 55.497 s), including 34 acceptance tests and 29 provider
  tests.
- Production source: 32,587 COBOL lines + 1,723 C lines = 34,310 lines
  (C shims 5.0%).
- Tests/harness: 1,539 COBOL probe lines + 83 C shim probe lines, 10,363
  Python test lines, 991 benchmark lines, 1,260 Rust differential harness
  lines; total 14,236 lines.
- Worker benchmark (deterministic loopback mock, 5 repetitions, median,
  macOS `/usr/bin/time -l` max RSS across process and waited-for children,
  assertions on rc/requests/states/answers/costs): direct one-request worker
  0.048 s / 172.7 MiB; direct two-request tool loop 0.087 s / 172.9 MiB; lead
  + one worker 0.089 s / 172.9 MiB; lead + two read-only workers (four
  requests) 0.106 s / 172.9 MiB. Mock cost `$0.000001` per request; real paid
  model cost `$0`.
- Cumulative development-session spend snapshot at 2026-12-31T10:32:48Z:
  initial COBOL session $2.173135 + native worker/role session tree $0.438728 +
  multi-turn session tree $2.678348 = **$5.290211**. These are local
  OpenCode-recorded model API charges, not runtime cost of the COBOL program.
- This verified milestone was committed and pushed to `origin/experiment/cobol`
  at `394f49f` (with all review fixes, docs, log, and benchmark results
  included). `main` was not modified and no release was published.

## Worker lifecycle milestone (2026-12-31, `5a5917e`)

Implemented in `5a5917e` on top of the pushed milestone:

- `SUB-09` lead-death watcher via kqueue for job `pid > 1` (synthetic
  `pid <= 1` placeholder deliberately unwatched): dead lead fails before journal
  creation; lead exit during a turn appends `End stopped` with detail
  `its lead is no longer running`.
- Bounded busy retry for verified-zero 429/503 replies using `Retry-After` or
  `[2,5,15]` defaults, capped at 60 s, bounded by remaining wall time and
  request limits, with cancellation/lead-loss checks during interruptible
  sleeps.
- Final-answer instruction injection (`answer_now` / `params["last"]`) with
  Rust-identical `tell_last` history rendering (final and historical last),
  tool refusal after the instruction, and counted limit `End` records.
- Tests added for lead death, busy retry/cancellation, answer-now injection
  and refusal, wall-time reserve, and history `tell_last`; acceptance suite is
  now 42 tests, total suite 187 tests.

State after `5a5917e`:

- **187 automated tests passing** (`python3 -B -m unittest discover -s tests -p
  'test_*.py' -q`, 62.974 s).
- Production source: 33,096 COBOL lines + 1,723 C lines = 34,819 lines
  (C shims 4.9%).
- Tests/harness: 1,581 COBOL probe lines + 83 C shim probe lines, 11,174
  Python test lines, 991 benchmark lines, 1,263 Rust differential harness
  lines; total 15,092 lines.
- Worker benchmark (five repetitions, median, macOS `/usr/bin/time -l` max RSS
  across process and waited-for children): direct one-request 0.047 s / 174.6
  MiB; direct two-request tool loop 0.085 s / 174.8 MiB; lead + one worker
  0.089 s / 174.8 MiB; lead + two read-only workers 0.108 s / 174.8 MiB. Mock
  cost `$0.000001` per request; real paid cost `$0`.
- Cumulative development-session spend snapshot at 2026-12-31T10:54:21Z:
  initial $2.173135 + native worker/role $0.438728 + multi-turn/lifecycle
  $2.996727 = **$5.608590**.
- Remaining limitations at the `5a5917e` snapshot (superseded by the
  lifecycle-fix review below): busy-retry route timeout derived from
  `timeout_ms/1000`; `pid <= 1` unwatched synthetic placeholder; answer-now
  refusal stopped immediately rather than allowing one extra spare instruction;
  non-retryable busy stopped without `End`; context shortening, lead-terms
  intersection, shared batch budgets, non-`exec` tools, and other documented
  gaps remained.

### Lifecycle independent review and fixes (`af7f2e9`)

Mistral 5 Flash reviewed `5a5917e`/`b26dadc` and found material issues, all
fixed in `af7f2e9`:

| Finding | Reproduction / issue | Fix |
| --- | --- | --- |
| Local/metered 429/503 retried as verified-zero | Unsafe retry could repeat chargeable request; test codified local retry. | Busy billing mirrors Rust `refused_cost` (local/metered unknown `http_error_*`; OpenRouter 503 verified_zero); worker retries only verified-zero. Test builds map openrouter.ai to loopback via test-only `SP_TEST_CONNECT`. |
| `X-Should-Retry: false`/malformed `Retry-After` fail open | Two requests/retry with garbage header. | Header parsed; false and malformed/date/negative disable retry (no `again_in`). |
| Non-retryable busy receipt retained live `again_in` | `Retry-After:61` and fourth busy recorded live `again_in`, wrong event meaning. | Retry authorization moved before receipt; unauthorized `again_in` cleared; >60 adds requested-retry error text. |
| Lead watcher did not verify identity | Any live PID watched; stale/reused PID unsafe; test used sibling. | Worker requires `getppid() == job.pid` for `pid>1`; tests use real parent wrapper. |
| Lead death did not interrupt active model/tool | Worker waited full timeout or allowed tool side effects. | Added async `sp_lead_watch_start`/`sp_lead_lost`; netshim aborts in-flight HTTP (error 9001); sandbox kills active command; tests cover both. |
| `answer_now` refusal recorded false wall-time limit / skipped spare request | With 3 requests and ample time, Rust allows a spare request with `tool_choice:none`. | Tracks request/time trigger; supports spare request with `tool_choice:"none"` and `last`, accurate limit details; tests cover spare success/refusal. |
| Engineering log contradiction | Earlier 394f49f residual list looked current. | Labeled historical snapshot before lifecycle milestone. |

State after `af7f2e9`:

- **196 automated tests passing** (`python3 -B -m unittest discover -s tests -p
  'test_*.py' -q`, 71.358 s), including 49 acceptance tests and 31 provider
  tests.
- Production source: 33,403 COBOL lines + 1,784 C lines = 35,187 lines
  (C shims 5.1%).
- Tests/harness: 1,581 COBOL probe lines + 83 C shim probe lines, 12,017
  Python test lines, 991 benchmark lines, 1,266 Rust differential harness
  lines; total 15,938 lines.
- Worker benchmark (five repetitions, median, macOS `/usr/bin/time -l` max RSS
  across process and waited-for children): direct one-request 0.048 s / 174.6
  MiB; direct two-request tool loop 0.089 s / 174.8 MiB; lead + one worker
  0.090 s / 174.8 MiB; lead + two read-only workers 0.109 s / 174.9 MiB. Mock
  cost `$0.000001` per request; real paid cost `$0`.
- Cumulative development-session spend snapshot at 2026-12-31T11:24:46Z:
  initial $2.173135 + native worker/role $0.438728 + multi-turn/lifecycle
  $3.439337 = **$6.051200**.
- Residual limitations: `X-RateLimit-Reset` fallback not implemented; busy
  retry timeout term uses `timeout_ms/1000`; `pid <= 1` synthetic placeholder
  unwatched; synchronous DNS outside deadline; sandbox polls in 50 ms slices;
  context shortening, lead-terms intersection, shared batch budgets,
  non-`exec` tools, and other documented gaps remain.

### Lifecycle verification review and final fixes (`27622ba`)

A further Mistral 5 Flash verification of `af7f2e9` found accounting and
sandbox-race gaps, fixed in `27622ba`:

| Finding | Issue / reproduction | Fix |
| --- | --- | --- |
| Partial HTTP writes classified `not_sent`/verified-zero | Server read 1024 bytes of 3 MB request then reset; provider returned `not_sent` verified-zero. | Connect failure before any bytes remains `not_sent`/verified-zero; write/short-write failures with `PR-WRITTEN > 0` and post-send read/timeout/lead-loss failures return `no_reply` with `unknown/http_transport_error`. |
| Interrupted sent local request accounted verified-zero | Active lead-death test recorded `no_reply` with default `verified_zero/local_route`. | Provider emits explicit unknown billing; worker missing-billing default for local is now `unknown/missing_usage_cost`. Test asserts unknown billing. |
| Sandbox spawn race; side-effect test ineffective | Lead check far before spawn; test lacked `changes:true` so write was denied by read-only view. | Checks immediately before/after spawn; post-spawn loss kills/reaps child; cancelled `endval` distinguishes spawned vs not; test uses writable view with delayed side effect and asserts marker absent. |
| Pre-spawn lead loss journaled `ran:true` | Early cancelled sandbox returns had no child but tool reported ran true. | Tool checks cancel/lead-loss before `SANDBOX-RUN`; sandbox cancelled `endval=0` becomes `ran:false`; tests added. |
| Repeated `Retry-After` fields failed open | `garbage` then `1` or `61` then `1` accepted last value. | First `Retry-After` header wins; repeated tests added. |
| Docs inaccurate on write-failure `not_sent` | Limitations generalized not_sent to write failures. | Limitations/parity updated to distinguish connect-only `not_sent` vs post-send `no_reply`/unknown. |
| Redirects bypassed refused-cost billing/HTTP status | 302 returned no_reply with no billing/http status. | Redirects now emit failed/HTTP 302 + `unknown/http_error_302` billing; provider tests updated. |
| Pre-spawn lead-loss/sandbox `endval=0` coverage | Acceptance test killed lead during model response; tool self-signal exited before `SANDBOX-RUN`. | Sandbox probe test covers cancelled-before-spawn `endval=0`; acceptance test renamed to its actual model-response path; residual tool-race mapping noted as inspected, not deterministically injected. |

State after redirect fix and coverage follow-up (`f28faab` + follow-up):

- **202 automated tests passing** (`python3 -B -m unittest discover -s tests -p
  'test_*.py' -q`, 73.462 s), including 50 acceptance tests, 34 provider tests,
  15 tool tests, and 15 sandbox tests.
- Production source: 33,502 COBOL lines + 1,784 C lines = 35,286 lines
  (C shims 5.1%).
- Tests/harness: 1,595 COBOL probe lines + 83 C shim probe lines, 12,429
  Python test lines, 991 benchmark lines, 1,266 Rust differential harness
  lines; total 16,364 lines.
- Worker benchmark (five repetitions, median, macOS `/usr/bin/time -l` max RSS
  across process and waited-for children): direct one-request 0.048 s / 174.6
  MiB; direct two-request tool loop 0.089 s / 174.9 MiB; lead + one worker
  0.090 s / 174.8 MiB; lead + two read-only workers 0.108 s / 174.8 MiB. Mock
  cost `$0.000001` per request; real paid cost `$0`.
- Cumulative development-session spend snapshot at 2026-12-31T11:52:35Z:
  initial $2.173135 + native worker/role $0.438728 + multi-turn/lifecycle
  $4.036196 = **$6.648059**.
- Residual limitations: narrow OS-level race between final pre-spawn check and
  `posix_spawn` (post-spawn kill/reap mitigates but immediate side effect could
  race); sandbox cancelled-before-spawn `endval=0` covered by `sandbox_probe`,
  while the narrow sandbox-to-tool `endval=0` race mapping is verified by code
  inspection rather than deterministic injection; provider parse/validation
  missing billing defaults to unknown `missing_usage_cost` rather than Rust's
  specific reason; `X-RateLimit-Reset` fallback absent; busy timeout term from
  `timeout_ms/1000`; `pid <= 1` synthetic placeholder; DNS outside deadline;
  context shortening, lead-terms intersection, shared budgets, non-`exec`
  tools, and other documented gaps.

## Self-hosting mock verification milestone (2026-12-31, `534a064`)

- Fixed the sandbox `SDKROOT`/`DEVELOPER_DIR` environment lengths (51/35 bytes,
  previously 55/38 so `sp_is_dir` never matched). Sandboxed commands can now
  compile and run GnuCOBOL programs with `cobc`; differential environment test
  includes `SDKROOT`.
- Added `test_self_hosting_lead_workers_develop_and_compile_cobol`: a COBOL
  lead delegates to a writable COBOL builder that edits `hello.cob`, compiles
  it with `cobc`, and runs the binary (`hello-cobol-developed`), then a
  read-only COBOL reviewer verifies the source in a separate batch. Both
  journals are Rust-readable/clean/finished, and all model request bodies match
  Rust `request-check`.
- Redirect responses now follow Rust refused-cost billing/HTTP status
  (`failed`, HTTP 302, `unknown/http_error_302`).
- Sandbox probe covers cancelled-before-spawn `endval=0`; acceptance
  cancellation test accepts either pre-spawn refusal (`ran:false`) or active
  cancellation (`ran:true`) depending on signal timing.
- Mistral 5 Flash review of the self-hosting delta found the test did not
  assert sandboxed tool success and the benchmark narrative retained superseded
  numbers; the test now asserts both tool receipts (`ran:true`, no error,
  `exit_code:0`, expected sandboxed output) and the benchmark narrative uses
  the current medians.

State after `534a064`:

- **203 automated tests passing** (`python3 -B -m unittest discover -s tests -p
  'test_*.py' -q`, 79.596 s), including 51 acceptance tests.
- Production source: 33,502 COBOL lines + 1,784 C lines = 35,286 lines
  (C shims 5.1%).
- Tests/harness: 1,595 COBOL probe lines + 83 C shim probe lines, 12,580
  Python test lines, 991 benchmark lines, 1,266 Rust differential harness
  lines; total 16,515 lines.
- Worker benchmark (five repetitions, median): direct one-request 0.049 s /
  174.7 MiB; direct two-request tool loop 0.091 s / 174.9 MiB; lead + one
  worker 0.091 s / 174.9 MiB; lead + two read-only workers 0.110 s / 174.9
  MiB. Mock cost `$0.000001` per request; real paid cost `$0`.
- Cumulative development-session spend snapshot at 2026-12-31T11:57:13Z:
  initial $2.173135 + native worker/role $0.438728 + multi-turn/lifecycle
  $4.096890 = **$6.708753**.
- Demonstrated in the mock environment: COBOL lead + COBOL workers can edit,
  compile, and verify a COBOL program (self-development workflow). This is a
  deterministic mock-provider demonstration, not a claim that the COBOL
  implementation has full Skein feature parity.
- Self-hosting milestone with review assertion fixes was pushed to
  `origin/experiment/cobol` at `e16660b`; `main` untouched, no release.

## Journal recovery milestone (2026-12-31, `4fa6a0d`)

- Added `src/recover.cob` (`JOURNAL-RECOVER`): v1 refusal, missing/non-regular
  journal check, exclusive nonblocking `writer.lock` with run-lock sentinel
  handling, `JOURNAL-READ`, torn-tail truncation via narrow
  `sp_truncate_sync` OS shim (`ftruncate` + `F_FULLFSYNC`/`fsync`), corrupt-tail
  `refused_corruption:` error, clean no-op.
- Fixed a pre-existing `journal.cob` bug where blob hash verification
  overwrote the frame SHA (`JR-SHA`), breaking reads after a blob record.
- Added Rust `journal-recover` differential command, `recover_probe`, and
  `tests/test_recover.py` (8 tests: clean, torn tail, partial header, corrupt
  tail, missing/dir journal, v1 file, writer lock contention, torn after blob).
- Recovery tests compare removed byte counts and resulting file bytes
  byte-for-byte with Rust `journal::recover`.

State after `4fa6a0d`:

- **211 automated tests passing** (`python3 -B -m unittest discover -s tests -p
  'test_*.py' -q`, 83.283 s).
- Production source: 33,729 COBOL lines + 1,820 C lines = 35,549 lines
  (C shims 5.1%).
- Tests/harness: 1,632 COBOL probe lines + 83 C shim probe lines, 12,908
  Python test lines, 991 benchmark lines, 1,274 Rust differential harness
  lines; total 16,888 lines.
- Worker benchmark (five repetitions, median): direct one-request 0.050 s /
  174.7 MiB; direct two-request tool loop 0.093 s / 174.9 MiB; lead + one
  worker 0.092 s / 174.9 MiB; lead + two read-only workers 0.110 s / 174.9
  MiB. Mock cost `$0.000001` per request; real paid cost `$0`.
- Cumulative development-session spend snapshot at 2026-12-31T12:11:31Z:
  initial $2.173135 + native worker/role $0.438728 + multi-turn/lifecycle/
  recovery $4.380746 = **$6.992609**.
- Residual recovery limitations: inherited 4 MiB log / 8192 record limits;
  truncate/flock errors use numeric errno wording rather than OS display text;
  corrupt detail wording matches for tested SHA-256 mismatch but not all
  corruption classes.

### Recovery independent review and fixes (`4f36e43` + follow-up)

Mistral 5 Flash reviewed the recovery delta and found two high issues, fixed in
the follow-up commit:

| Finding | Reproduction | Fix |
| --- | --- | --- |
| Malformed partial header misclassified as torn and deleted | `JR-VALIDATE-TORN-HEADER` used `JR-I` while `JR-SEQ-TO-STRING` overwrote it; `HJNL2 6 not-a-header` truncated as torn (`OK 20`) while Rust refused corrupt. Also `JR-PARSE-DIGITS` used `JR-I/JR-J` but torn/full tokens set `JR-I2/JR-J2`. | Separate `JR-VI` validation loop and consistent token digit registers; malformed header now `refused_corruption`, file unchanged; regression test added. |
| Recovery/truncate/lock lacked Rust `own_file` identity checks | Hard-linked `journal.hlog` was truncated by COBOL while Rust refused; hard-linked/symlinked `writer.lock` accepted by COBOL. | Added `open_own_file` (`O_NOFOLLOW`, regular file, `nlink <= 1`, owner euid) used by `sp_truncate_sync`, `sp_flock_exclusive`, and `sp_flock_hold`; tests cover hard-linked journal and hard/symlinked lock refusal with files unchanged. |

State after recovery review fixes:

- **214 automated tests passing** (`python3 -B -m unittest discover -s tests -p
  'test_*.py' -q`, 80.302 s), including 11 recovery tests.
- Production source: 33,730 COBOL lines + 1,846 C lines = 35,576 lines
  (C shims 5.2%).
- Tests/harness: 1,632 COBOL probe lines + 83 C shim probe lines, 12,969
  Python test lines, 991 benchmark lines, 1,274 Rust differential harness
  lines; total 16,949 lines.
- Cumulative development-session spend snapshot at 2026-12-31T12:22:15Z:
  initial $2.173135 + native worker/role $0.438728 + multi-turn/lifecycle/
  recovery $4.655091 = **$7.266954**.
- Residual limitations: recovery inherits 4 MiB log/8192 record limits and
  partial nested validation; truncate/flock errors use numeric errno wording;
  corrupt detail wording matches tested SHA-256 mismatch not every corruption
  class; no fork/export/anchors/v1 migration.

## Self-development of experiment module in mock environment

Added `test_self_hosting_develops_experiment_config_module`: a COBOL lead
delegates to a writable COBOL builder that copies the experiment's actual
`src/config.cob`, `src/json.cob`, `src/osshim.c`, and `tests/config_probe.cob`
into a scratch work directory, changes the invalid-JSON diagnostic to
`invalid config schema: local JSON`, compiles `config_probe` with `cobc`, and
runs it against invalid JSON; a read-only COBOL reviewer verifies the changed
source and probe output in a separate batch. Both journals are Rust-readable,
finished, and all request bodies match `request-check`. This demonstrates
COBOL Skein orchestrating a real change and probe verification of its own
experiment source in the deterministic mock environment.

State after this milestone:

- **215 automated tests passing** (`python3 -B -m unittest discover -s tests -p
  'test_*.py' -q`, 82.585 s), including 52 acceptance tests.
- Production source: 33,730 COBOL lines + 1,846 C lines = 35,576 lines
  (C shims 5.2%).
- Tests/harness: 1,632 COBOL probe lines + 83 C shim probe lines, 13,115
  Python test lines, 991 benchmark lines, 1,274 Rust differential harness
  lines; total 17,095 lines.
- Worker benchmark (five repetitions, median): direct one-request 0.045 s /
  174.7 MiB; direct two-request tool loop 0.080 s / 174.9 MiB; lead + one
  worker 0.095 s / 174.9 MiB; lead + two read-only workers 0.107 s / 174.9
  MiB. Mock cost `$0.000001` per request; real paid cost `$0`.
- Cumulative development-session spend snapshot at 2026-12-31T12:25:16Z:
  initial $2.173135 + native worker/role $0.438728 + multi-turn/lifecycle/
  recovery/self-development $4.691818 = **$7.303681**.
- Note: running the benchmark concurrently with the full suite shares the
  build directory and can race compilation; run benchmarks separately.
- Historical residual list as of `394f49f`, before the worker lifecycle
  milestone above (superseded for `answer_now`, busy retry, and `SUB-09`; the
  other items remain documented gaps): synchronous DNS outside the HTTP
  deadline, synthetic job API/shared budgets, bounded diagnostic captures,
  context shortening, lead-terms intersection, only `exec`, no
  MCP/custom/web/search, no full role settings/offers/route loading, and no
  terminal/CLI parity.

Failed approaches / lessons recorded during this milestone:

- Using per-append `writer.lock` acquisition was insufficient for a worker
  turn; concurrent workers could interleave. The fix is a run-level held lock
  with a `-2` sentinel so journal appends in the same process skip re-locking.
- Deriving operation IDs from wall-clock milliseconds was unique in serial
  tests but collided across concurrent workers; process identity and thread
  context must participate.
- Relying on `journal::read` acceptance alone does not prove authorization on
  continuation; the worker must compare recorded role/route/terms before
  appending.
- Treating missing/empty provider fields as defaults made truncated responses
  look like valid final answers; validation must fail closed.
- A differential harness that reimplements a policy is a regression check, not
  an independent oracle; the log and limitations state this boundary.
- The first benchmark had no single-request baseline and only measured the
  invoked process's RSS; the benchmark was extended with a single-request
  scenario and the methodology is stated explicitly.
- The first provider fix attempt/state still had worker-side cancellation
  expectations that waited for a delayed mock answer and recorded a completed
  receipt before `End/stopped`; after cancellation-aware transport landed, that
  test failed as expected and is being corrected to assert prompt cancellation
  rather than codifying the old discrepancy.
- Provider bounds checks alone cannot be reached through the CLI profile limit
  in ordinary use, so an explicit probe exercises the final-body-copy overflow
  path; the bounds remain enforced as defense in depth.

## Upstream Rust 0.5.2 merge and POSIX writer lock

`origin/main` advanced to Rust Skein 0.5.2 (production binaries rebuilt as
`skein 0.5.2`). The merge brought a writer-lock change: Rust now uses a POSIX
`fcntl(F_SETLK)` record lock through `durability::hold_path`, and on Linux also
holds `flock` alongside it. COBOL still used `flock` only, which is independent
on Linux and did not match Rust's fork non-inheritance guarantee. Updated the
C shim and callers:

- `sp_flock_hold` and `sp_flock_exclusive` now acquire a whole-file POSIX
  record lock (`F_WRLCK` via `F_SETLK`), mapping `EAGAIN`/`EACCES` to the
  existing `35` contention sentinel, and also hold `flock` on Linux. Same-file
  run-lock detection compares `(dev, ino)` instead of path bytes.
- Lock error prefix changed from `flock error:` to Rust's `lock error:`; the
  existing numeric-errno wording limitation remains.
- Tests cover both `flock` and POSIX `lockf` contention, cross-process Rust and
  COBOL recovery lock refusal, and a forked child not retaining the parent's
  lock after release.

## Context usage and automatic shortening (`8cc5bf9` + review fixes)

Added `src/context_usage.cob` (`CONTEXT-OF-THREAD`, `CONTEXT-NEWEST`,
`CONTEXT-SHORTENED`), `Shortened` record application in `src/history.cob`,
route `context_tokens`/`shorten_at` validation and automatic `Shortened`
emission in `src/worker.cob`, Rust `context-usage` and `journal-newest`
differential commands, probes, differential tests, and acceptance tests.

Mistral 5 Flash reviewed the increment and reported findings; fixes:

| Finding | Reproduction | Fix |
| --- | --- | --- |
| Nested `output`/`omitted_bytes` replaced or removed at every object depth | Nested `output:"KEEP"` replaced and nested `omitted_bytes` deleted while Rust changes only top-level fields | Serializer applies replacement/removal only at root depth (`CT-SS-DEPTH = 1`); regression test asserts nested fields preserved. |
| Duplicate keys rejected by strict JSON parser while `serde_json` keeps last value | `{"metric":1,"metric":2,...}` stayed unshortened in COBOL while Rust shortened with `metric:2` | Added `JSON-PARSE-LAST` mode that detaches earlier duplicate entries so last value wins; used for tool-content shortening; test covers top-level and nested duplicate keys. Raw numeric lexemes (for example `1e2`) remain verbatim and are documented as a limitation; the supported `exec` content schema uses integer-only fields. |
| Shortening ran after wall-limit/`answer_now` decisions | Shortening could cross the deadline and still send a request without the final-answer instruction | `WK-MODEL-REQUEST` now shortens, rechecks wall time, then computes `answer_now`, matching Rust `engine.rs` order. |
| Pictures counted in context accounting but no omitted-images notice | User-requested shortening with `a.png` rendered only text in COBOL while Rust added the V3 notice | `HS-SAY-OMITTED-IMAGES` appends the exact V3 omitted-images notice with `the user`/`Skein` actor and comma-separated names before the boundary; tests cover both wordings. Attached image content after the boundary remains documented as not rendered. |
| Threshold-noop test never reached the `at / 10` saving filter | One tool result makes Rust `newest()` return `None` on exhaustion, so the filter was untested | Added `test_automatic_shortening_saving_filter_noop`: two tool outputs, pre-request snapshot asserted to have context above threshold and `newest` kept with savings below `at / 10`, no `Shortened` record, and request-check matches. |

Follow-up Mistral re-review verified the fixes above and found two remaining
issues, both fixed in `55e82d8`/follow-up:

- Medium: Unicode-escaped object keys failed in `JSON-PARSE-LAST` because
  `P-UNESCAPE` reused the global parser position `J-POS` for `P-HEX4`; added
  `P-U-HEX4` using `J-U-IN` and added escaped-key strict and last-wins tests.
- Low: the first saving-filter test's long task was reset by the model receipt
  and never reached the threshold; the test now snapshots the journal before
  the final request and asserts `context-usage` and `journal-newest` values
  that force the filter. Detached duplicate-key nodes remain unreclaimed and
  are documented as a resource-limit limitation.

## Demanding mock self-hosting workloads and benchmark (`7806b20`, `896cc15`)

Added `tests/test_self_hosting_workloads.py` (5 tests) and
`bench/bench_self_hosting.py`:

- Multi-file COBOL builder creates, compiles, and runs two COBOL files; a
  read-only reviewer checks source and binary behavior.
- Failed `cobc` compile is observed as a failed tool receipt, repaired, and
  compiled/run successfully.
- Builder compiles a COBOL program, then two read-only reviewers verify source
  and binary concurrently with a barrier proving overlap.
- Role `max_tool_calls` and `max_requests` limits are enforced during real
  COBOL compile/run self-hosting work with settled accounting and Rust
  request-check.
- Self-hosting benchmark (5 repetitions, median): single builder
  0.240 s / 179.1 MiB (2 requests, `$0.000002`); builder then reviewer
  0.363 s / 179.1 MiB (4 requests, `$0.000004`); failure-and-repair
  0.312 s / 179.2 MiB (3 requests, `$0.000003`); builder then two concurrent
  read-only reviewers 0.376 s / 179.1 MiB (6 requests, `$0.000006`).

State after this milestone:

- **236 automated tests passing** (`python3 -B -m unittest discover -s tests
  -p 'test_*.py' -q`), including 56 worker acceptance tests and 5 self-hosting
  workload tests.
- Production source: 35,745 COBOL lines + 1,899 C lines = 37,644 lines
  (C shims 5.0%).
- Tests/harness: 1,683 COBOL probe lines + 121 C shim probe lines, 15,945
  Python test lines, 2,036 benchmark lines, 1,303 Rust differential harness
  lines; total 21,088 lines.
- Worker benchmark (five repetitions, median): direct one-request 0.055 s /
  178.7 MiB; direct two-request tool loop 0.103 s / 178.9 MiB; lead + one
  worker 0.121 s / 178.9 MiB; lead + two read-only workers 0.130 s / 178.9
  MiB. Mock cost `$0.000001` per request; real paid cost `$0`.
- Residual limitations: raw numeric lexeme serialization in shortened tool
  content; no user-requested shortening (`kept: null`); no attached image
  content rendering after the shortening boundary; no lead journal-terms
  intersection or shared batch budgets; upstream Rust 0.5.2 `still_running`
  incomplete-termination reporting is not ported; inherited 4 MiB/8192-record
  journal limits and fixed worker buffers (~179 MiB RSS).
- Cumulative development-session spend snapshot at 2026-12-31T13:09:20Z:
  initial $2.173135 + native worker/role $0.438728 + multi-turn/lifecycle/
  recovery/context/self-hosting $5.662628 = **$8.274491**.

## Lead role settings milestone (2027-01-01)

Added `src/role_settings.cob` (`ROLE-SETTINGS`) implementing lead-side
`role::settings` assembly on top of `ROLE-OPEN`, `CONFIG-ROUTE-PARSE-EFFORT`
and `CONFIG-STOP-VALIDATE`:

- Role validation: preferred route membership, `delegate_roles` names,
  project-scoped `allow_project_roles` entries, explicit `subagents` route
  membership, route selection with suggestions, and route/stop/view validation.
- Route loading through `CONFIG-ROUTE-PARSE-EFFORT` (role effort applied only
  when listed), local/metered offers with readiness checks, view key scanning,
  canonical view intersection, and specialist offers with summaries, route
  briefs, access descriptions, and limit intersection.
- Added `ROLE-LAST-OPTION-PRESENCE` so settings can preserve whether stop and
  limits were explicitly configured. Differential Rust `role-settings` command
  and differential tests compare the projected settings JSON (including
  `config_dir`; `search` is always null for supported roles).

Fail-closed gaps recorded in this milestone: web/search subagents, clarify,
MCP/custom tools, subscription/Claude Code routes, priced-route offer text, and
credential-file validation (local/metered routes with credential files are
excluded from offers rather than guessed ready). Route-file parse diagnostics
retain the existing semantic-wording limitation.

### Independent Mistral 5 Flash review and fixes

Mistral 5 Flash reviewed `4751ca0` and found material defects, fixed before
push with regression tests (`tests/test_role_settings.py` now 11 tests):

| Finding | Fix |
| --- | --- |
| Search credential scan overwrote existence flag with return code | Separate existence variable; scan runs only when `sp_file_exists` returns 0 and exists=1. |
| Uppercase `.JSON` extensions and uppercase host/suggestion lowercase conversion broken (`MOVE numeric TO char`) | Use `FUNCTION CHAR` after ordinal arithmetic; digit bounds corrected to `FUNCTION ORD` 49..58. |
| Credential string extraction errors ignored | Key scan fails closed on JSON string errors/overlong keys. |
| Default paid-route exclusion used `CONTINUE` as a loop skip | Explicit skip flag so excluded routes are not offered. |
| Limits bounds unvalidated | All six `limits.*` ranges validated with Rust wording before specialist narrowing. |
| Loopback parser diverged on port 9, empty port, `[::1]`, uppercase `LOCALHOST`, and long URLs | Bounded authority parsing with nonempty digit ports, `[::1]` bracket index, uppercase conversion, and 4 KiB buffers. |
| Suggestion candidate table written before capacity check | Capacity check before table access; overflow fails with `resource_limit`. |
| Specialist purpose/effort/route output buffer overflows | Explicit `resource_limit` failures or widened bounded buffers; route JSON copied directly with output bounds. |
| Route-file diagnostics initialized with numeric zero and readiness lengths wrong | `SPACES` initialization and trimmed note lengths. |
| Documentation claimed full settings parity and contradicted README/limitations | Docs narrowed to projected settings and explicit fail-closed gaps. |
| Specialist summary/brief appends truncated silently on overflow; search existence-check errors skipped scanning | Brief/summary appends fail with `resource_limit`; search scan fails closed on any `sp_file_exists` error; regression test added. |



## Lead delegate policy milestone (2027-01-01)

Added `src/lead_policy.cob` (`DELEGATE-SCHEMA`) and
`src/delegate_prepare.cob` (`DELEGATE-PREPARE`) with `src/delegate_prompts.c`
constant prompt fragments:

- `DELEGATE-SCHEMA` reproduces `subagents::tool_schema` byte-for-byte for the
  supported local-view configuration, including offers, specialist role
  descriptions, model/role enums, writable `changes`, required fields, and
  delegation-style guidance.
- `DELEGATE-PREPARE` validates `delegate` arguments, enforces count/name/task
  rules, writable-alone and read-only rules, role delegation policy,
  project-role opt-in, route authorization/intersection, limit/time/request
  budgets, continuation role/route/write-access checks, `give` quoting
  (user/stdin/subagent with tag escaping), and emits normalized jobs matching
  Rust `Lead::prepare`.
- Added Rust differential commands `delegate-schema`, `delegate-prepare`,
  `make-lead`, and `make-subagent`, plus `tests/delegate_probe.cob`,
  `tests/delegate_prepare_probe.cob`, and 11 differential tests in
  `tests/test_delegate.py` (schema plus positive/negative preparation,
  malformed calls, specialist policy, continuation, give, budgets, and time).
- Fail-closed gaps: online web/search subagents, search service comparison,
  and full serde wording for malformed-argument type errors.

## Genuine lead model loop milestone (2027-01-01)

Extended `src/worker.cob` with a lead mode and connected the lead model loop to
the existing COBOL orchestrator and worker engine:

- Lead jobs resolve `ROLE-SETTINGS` (with route files loaded by name from
  `config_dir`), build the combined `exec`/`delegate` tool schema, and use the
  normal history, provider, journal, sandbox and limit machinery.
- The `delegate` tool is offered only when `DELEGATE-SCHEMA` produces a tool
  definition. Calls are validated by `DELEGATE-PREPARE-WORKER`; validation
  failures become `not_sent: ...` tool receipts with `{"error":...}` content
  and the lead continues. Prepared jobs are written to a bounded `0600`
  orchestrator configuration, the COBOL orchestrator runs as a child with
  cancellation and timeout handling, and its `{content,error,ran,requests,
  searches}` result becomes the lead's tool receipt. The lead updates shared
  subagent request/search counters and continues its own model turn.
- Repeated failed delegations enforce Rust's eight-round
  `subagent_not_sent_limit_exceeded` limit with an `End` record. Non-lead
  workers reject `delegate` as unsupported, matching Rust's cleared subagent
  capabilities.
- Non-lead workers intersect their canonical view paths with the lead's
  recorded journal terms (`intersect_canonical_paths` order and coverage,
  including deduplication) and fail closed when no shared readable or writable
  directory remains. Synthetic direct-worker jobs with no lead journal skip the
  intersection.
- Lead-death watching now recognizes the lead as an ancestor when the
  orchestrator is the worker's immediate parent, using a narrow
  `sp_pid_is_ancestor` system shim (`sysctl` process parent lookup on macOS).
- The orchestrator configuration path length and job/wrapper bounds are checked
  explicitly, temporary configurations are removed after the orchestrator
  exits, and malformed/missing-route/schema cases remain fail-closed.

Added 10 genuine lead-loop acceptance tests in
`tests/test_worker_acceptance.py` (66 worker acceptance tests total):
delegation and continuation with Rust journal/request verification; writable
specialist view intersection; delegate not offered; denied and malformed
delegations continuing; helper escalation refusal; shared subagent request
budget; lead continuation across process restart; cancellation during a
delegated batch; lead death stopping the helper; and the eight-round not-sent
limit.

State after this milestone:

- **287 automated tests passing** (`python3 -B -m unittest discover -s tests
  -p 'test_*.py' -q`): 12 role-settings, 19 delegate differential, 75 worker
  acceptance, 17 sandbox, 5 self-hosting, and the earlier suites.
- Production source: 47,495 COBOL lines + 1,974 C lines = 49,469 lines
  (C shims 4.0%). New COBOL modules are `role_settings.cob` (4,876),
  `delegate_prepare.cob` (3,497), and `lead_policy.cob` (796);
  `delegate_prompts.c` is 29 C lines.
- Tests/harness: 2,056 COBOL probe lines + 136 C shim probe lines, 19,203
  Python test lines, 2,089 benchmark lines, 1,601 Rust differential harness
  lines; total 25,085 lines.
- Worker benchmark (five repetitions, median, mock provider): direct
  one-request 0.047 s / 207.2 MiB; direct two-request tool loop 0.083 s /
  207.5 MiB; lead + one worker 0.094 s / 207.5 MiB; lead + two read-only
  workers 0.107 s / 207.5 MiB. Mock cost `$0.000001` per request; real paid
  cost `$0`.
- Mock self-hosting benchmark (five repetitions, median): single builder
  0.175 s / 207.7 MiB (2 requests, `$0.000002`); builder then reviewer
  0.271 s / 207.7 MiB (4 requests, `$0.000004`); failure-and-repair 0.226 s /
  207.8 MiB (3 requests, `$0.000003`); builder then two concurrent read-only
  reviewers 0.285 s / 207.7 MiB (6 requests, `$0.000006`).
- Residual limitations: no lead-side change snapshots for writable subagents,
  no worker view timeout/output clamp to the lead role view, no spending
  thresholds, no stale delegate-config cleanup after a lead crash, online
  web/search and other unsupported tool surfaces still fail closed, and the
  earlier shortening/journal/provider/sandbox limitations remain. See
  `docs/limitations.md`.
- Cumulative development-session spend snapshot at 2027-01-01T12:18:03Z:
  previous $8.274491 + lead-loop milestone and review rounds $3.286120 =
  **$11.560611** (includes the current session and its Mistral 5 Flash review
  subagents; local mock provider requests cost $0).


### Independent Mistral 5 Flash review and fixes

Mistral 5 Flash reviewed `11e3753` and `0406f40` and found 13 material
defects or documentation gaps. All were fixed with regression tests:

| Finding | Fix |
| --- | --- |
| Fields after `give` were skipped because the nested give index overwrote the object-field count | Separate object-field count and give-index variables; differential tests place permission-bearing fields after `give` for both `DELEGATE-PREPARE` and `DELEGATE-PREPARE-WORKER`. |
| More than eight subagents were truncated to eight instead of rejected | Reject counts outside 1..=8 before parsing any assignment; test 9 assignments in both preparation paths. |
| Delegate schema copies could overflow the 2048-byte literal buffer | Enlarge the literal buffer to 16384 with explicit length checks and fail-closed propagation; test long specialist summary and offer text against Rust schema output. |
| Quoted `give` wrapper could overflow the 1 MiB output buffer | Check `tmp + 2*tag + attr + 7 <= 1048576` before emitting the wrapper; test a near-1 MiB user quote fails closed. |
| Missing/unreadable lead journals skipped view intersection | Require a readable lead journal and terms for delegated workers; only explicit `synthetic_direct` test jobs bypass the requirement; test missing journal fails before journal append. |
| Lead restart skipped continuation validation | Run `WK-LOAD-CONTINUATION`/`WK-APPLY-CONTINUATION` in lead mode with exact recorded role, route, view equality and corrupt-tail checks; tests cover role, route, view and torn-tail changes before `Say`. |
| Lead force-kill could strand workers and lose shared accounting | Let the orchestrator run its full 40-second renewal escalation window (45-second lead SIGKILL threshold), keep workers in the orchestrator process group so group SIGKILL terminates them, and preserve normal cancellation results; test cancellation accounts for the helper request. |
| Cancellation drained only 8 KiB and could corrupt the result | Drain stdout/stderr until EOF after exit, remove premature single read, and track output overflow explicitly; test cancellation with a 20 KiB helper result. |
| Delegate config used truncating write and leaked on early errors | Add exclusive `O_EXCL|O_NOFOLLOW` `sp_write_file_new`, centralize fd/config cleanup on every path, test exclusive/no-follow shim behavior and spawn-failure config cleanup. |
| Specialist explicit-route intersection ignored the lead's full route list | Load the lead role's full routes when `route_explicit` is set and intersect against them; differential test explicit metered route. |
| Multiple `give` blocks appended the separator to the wrong buffer | Append the separator directly to the assembled `given` with bounds checks; differential test two blocks and exact blank-line separator. |
| `"role": null` cleared the required `name` and `task` flags | Clear only the role flag; differential test null role. |
| Documentation overstated runtime worker-job differential coverage | Extend the preparation probe to call `DELEGATE-PREPARE-WORKER` and differentially compare its jobs with Rust across single, multi, specialist, writable, and quoted cases. |


### Re-review and final fixes

Mistral 5 Flash re-reviewed `023c4f6`; 11 findings were resolved and two
material findings remained, both fixed:

| Finding | Fix |
| --- | --- |
| Post-spawn result overflow/malformed output bypassed shared request/search accounting and malformed output counted as not-sent | Validate requests/searches accounting fields, mark overflow/malformed/missing-content/empty output as `WK-LEAD-ACCOUNTING-FAIL`, record the tool error with `ran:true`, and stop the turn with a `subagent_accounting_unknown` limit `End` so no later delegation can exceed shared budgets; tests cover overflow and malformed output with no follow-up model request. |
| Production worker accepted the `synthetic_direct` authorization bypass | Guard the job field and bypass with `>>IF SP_TEST_DIRECT = 1`; production `build.sh` does not define it, test builds define `SP_TEST_DIRECT=1`, benchmarks create real lead journals via Rust `make-lead`, and a test compiles a production worker and verifies explicit rejection of `synthetic_direct` with a valid lead journal present. |


### Final re-review fixes

A second re-review found one counter-overflow defect, incomplete failure-path
tests, and the production handling of `synthetic_direct`; all were fixed:

| Finding | Fix |
| --- | --- |
| Large result `requests`/`searches` values could overflow shared `S9(9)` counters | Validate type, sign, `S9(9)` capacity and remaining configured budget before adding; treat violations as accounting-unknown and add tests for 2^32, `S9(9)` maximum, negative, wrong-type, missing, cumulative overflow and valid zero values. |
| Failure-path tests omitted empty output, missing content, missing/oversized fields and cumulative overflow | Expanded `test_lead_loop_result_failure_fails_closed` with independent cases for every path and added zero-accounting and cumulative-overflow continuation tests; all assert the accounting-unknown `End` and no follow-up model request. |
| Production worker ignored rather than rejected `synthetic_direct` | Production parser now explicitly rejects `synthetic_direct` with the error "field `synthetic_direct`: not allowed"; production-worker test creates a valid lead journal and verifies rejection. |


### Final low-severity fix

A third re-review found that lead-mode jobs exited before the production
`synthetic_direct` rejection. The rejection now runs before the `lead_mode`
branch for every production job, and a lead-mode production-worker test with a
valid lead journal verifies the exact rejection. This mechanical move was
verified with the full suite (287 tests) and does not change accounting or
permission behavior.


## Genuine lead-loop self-hosting demo and benchmark (2027-01-01)

Added a genuine lead-model-loop self-hosting acceptance test in
`tests/test_worker_acceptance.py` and `bench/bench_lead_self_hosting.py` with
`docs/lead-self-hosting-benchmark.md`:

- The test drives the COBOL lead model loop through real `delegate` tool calls:
  one writable builder edits `hello.cob`, compiles it with real `cobc`, and
  runs `./hello`; a second delegate call runs two concurrent read-only
  reviewers that verify source and binary output; the lead consumes both
  results and finishes. Both lead and helper journals pass Rust
  `journal-read` and `request-check`, and the compiled binary prints
  `hello-cobol-developed`.
- The benchmark runs two scenarios for five repetitions with the deterministic
  loopback mock and verifies mock request counts, Rust journal/request checks,
  lead tool receipts, subagent states/costs/requests, tool resource usage,
  updated source, and binary output. Median results: lead delegates one
  writable builder 0.454 s / 316.1 MiB (4 requests, `$0.000004`); lead
  delegates a builder then two concurrent read-only reviewers 0.560 s /
  316.1 MiB (9 requests, `$0.000009`). Lead-mode worker RSS is about 316 MiB
  because of fixed lead-loop/delegate working storage.
- **288 automated tests passing** (`python3 -B -m unittest discover -s tests
  -p 'test_*.py' -q`): 12 role-settings, 19 delegate differential, 76 worker
  acceptance, 17 sandbox, 5 self-hosting, and the earlier suites.
- Production source remains 47,495 COBOL lines + 1,974 C lines = 49,469 lines
  (C shims 4.0%). Tests/harness: 2,056 COBOL probe lines + 136 C shim probe
  lines, 19,418 Python test lines, 3,000 benchmark lines, 1,601 Rust
  differential harness lines; total 26,211 lines.


## Lead-side change snapshots and undo (2027-01-01)

Added `src/changes.cob` (`CHANGES-SNAPSHOT`, `CHANGES-RECORD`, `CHANGES-UNDO`),
narrow file metadata/restore helpers in `src/osshim.c`, a sandbox hidden-path
check (`SANDBOX-PATH-HIDDEN`), worker lead-loop integration, a Rust differential
`changes-undo` command, and `tests/changes_probe.cob`:

- Lead delegate batches with any writable job snapshot the lead's canonical
  writable directories before launch and record a Rust-compatible `Changed`
  record after the result, before the tool receipt. Regular files and symlinks
  are stored as verified content-addressed blobs under `<lead>/blobs/<sha256>`
  with exact `SavedFile` fields; paths are sorted; secret/protected paths are
  excluded through the existing sandbox rules; Git repositories fail closed.
- Undo groups `Changed` records by `Say` turns, pops turns on `Undone`, merges
  multiple commands in one turn (first before, last after), verifies all current
  files and stored blobs before modifying anything, deletes added files,
  restores modified/deleted files with temp-file rename and symlink support, and
  appends `Undone` with sorted paths, opening words and command IDs. Repeated
  undo works turn by turn.
- Seven acceptance tests cover record/undo round trips, differential parity
  with Rust `changes::undo`, modified-since refusal, missing-blob refusal,
  multiple commands/symlink restore, turn-by-turn undo, and secret exclusion
  plus Git fail-closed behavior. Bounded gaps (Git, `NotCopied`, crash recovery,
  folder locks, patch/counts, subagent-thread and `exec` change records) are
  recorded in `docs/change-tracking.md` and `docs/limitations.md`.
- **295 automated tests passing** (`python3 -B -m unittest discover -s tests
  -p 'test_*.py' -q`): 12 role-settings, 19 delegate differential, 83 worker
  acceptance, 17 sandbox, 5 self-hosting, and the earlier suites.
- Production source: 49,485 COBOL lines + 2,125 C lines = 51,610 lines
  (C shims 4.1%). Tests/harness: 2,096 COBOL probe lines + 136 C shim probe
  lines, 19,890 Python test lines, 3,015 benchmark lines, 1,639 Rust
  differential harness lines; total 26,776 lines.
- Benchmarks after linking change tracking: direct worker 0.045 s / 207.4 MiB
  (one request) and 0.083 s / 207.6 MiB (two requests); lead + one worker
  0.094 s / 207.6 MiB; lead + two workers 0.106 s / 207.6 MiB; genuine
  lead-loop self-hosting builder-only 0.409 s / 334.9 MiB (4 requests,
  `$0.000004`); builder then two reviewers 0.584 s / 334.9 MiB (9 requests,
  `$0.000009`).


## Change-tracking review fixes (2027-01-01)

An independent review of the lead-side change tracking and genuine lead-loop
self-hosting commits found material gaps. The fixes add:

- Contextual hidden-path checks matching Rust: `.cargo/credentials*` pairs and
  SSH-key parent directories without the `.pub` leaf exemption.
- Undo path validation (absolute, normalized, inside recorded writable roots,
  non-hidden), a final file check before removal, safe parent-symlink refusal,
  intermediate-edit doubt during multi-command merge, Rust-style turn grouping
  (`note`/answered/`Undone`/`for_lead`, empty records skipped), and strict
  `Changed` field and lowercase-hex blob validation.
- Writable-root normalization and deduplication, `.git` ancestor detection,
  and fail-closed root listing errors.
- File and parent-directory synchronization before journal records, appended
  `changes_not_kept` diagnostics even when the tool already has an error, and
  `O_NONBLOCK` file hashing against FIFO replacement.
- Lead self-hosting benchmark assertions for lead model billing/status/final
  text, subagents, and the lead `Changed` record with content blobs; corrected
  RSS prose; and differential undo coverage for symlink restoration and refusal
  parity.


## Change-tracking review follow-up and regression tests (2027-01-01)

Follow-up review work added:

- `Changed.doubt` parsing and preflight ordering matching Rust: recorded doubt
  refuses undo only while files still need restoring.
- Exact `.cargo/credentials*` copy-name handling using the shared copy-mark
  rules, and fail-closed `lstat` errors in the `.git` ancestor check.
- Correct `for_lead` and merge-doubt diagnostics, and negative saved-file
  length/mode rejection.
- Regression tests for crafted-journal turn grouping (`note` while unanswered,
  `note` after an answer, empty `Changed`, merge doubt, recorded doubt,
  `for_lead`), invalid paths/blob identifiers, overlapping writable roots,
  `.git` ancestors, and `changes_not_kept` appended to an existing tool error.
- **301 automated tests passing** (`python3 -B -m unittest discover -s tests
  -p 'test_*.py' -q`): 89 worker acceptance tests and the earlier suites.
- Production source: 50,202 COBOL lines + 2,174 C lines = 52,376 lines
  (C shims 4.2%). Tests/harness: 2,094 COBOL probe lines + 136 C shim probe
  lines, 20,589 Python test lines, 3,079 benchmark lines, 1,639 Rust
  differential harness lines; total 27,537 lines.


## Change-tracking re-review fixes (2027-01-01)

A second independent review of `7960faf..00c490f` found remaining defects;
all were fixed with regression coverage:

- Fixed the five-byte `ecdsa` SSH key name length, the sixteen-byte
  `credentials.toml` length, and made `SANDBOX-PATH-HIDDEN` use the secret
  rules rather than protected directory names so the `.cargo` adjacent rule is
  reached. Tests now cover `id_ecdsa.pub` parents and confirm `.cargo` keeps
  non-secret files while excluding credential files.
- Post-`Undone` `Changed` records without a new `Say` now start at the record
  after `Undone` instead of reloading earlier turns; target ranges and asked
  text use separate markers.
- Net-zero merged changes (`before == after` and restorable) are removed and
  empty turns are skipped in favor of earlier turns or a no-changes error.
- Recorded doubt, including an empty string, is parsed per selected turn and
  used in diagnostics; doubt from earlier turns no longer blocks clean turns.
- Writable roots are accumulated from the `Terms` records in effect for the
  selected turn, so later permission changes do not break undo.
- `changes_not_kept` truncates a long existing tool error at a UTF-8 character
  boundary before appending.
- Tests now compare normalized undo messages, error reasons, malformed
  `Changed` schema cases, and turn-scoped roots; the refusal parity test checks
  the modified-since reason and file name.
- **304 automated tests passing** (`python3 -B -m unittest discover -s tests
  -p 'test_*.py' -q`): 92 worker acceptance tests and the earlier suites.
- Production source: 50,372 COBOL lines + 2,174 C lines = 52,546 lines
  (C shims 4.1%). Tests/harness: 2,094 COBOL probe lines + 136 C shim probe
  lines, 21,249 Python test lines, 3,079 benchmark lines, 1,639 Rust
  differential harness lines; total 28,197 lines.


## Third change-tracking review fixes (2027-01-01)

A third independent review of `00c490f..cb832e0` found four remaining
issues; all were fixed with regression coverage:

- Turn scanning now merges and retains changes as each `Changed` record is
  read, so net-empty turns are removed before `Undone` popping and no longer
  cause earlier turns to be undone twice.
- Undo path validation independently rejects `.git` components (and `.git`
  suffixes) in addition to secret/hidden paths.
- UTF-8 boundary truncation uses the one-based GnuCOBOL `ORD` range
  129..192; tests cover both `0xE9` and the `0x7FF` (`DF BF`) boundary.
- Empty recorded doubt preserves its empty diagnostic instead of substituting
  the merge-conflict message; tests assert complete diagnostics for empty,
  recorded, merge-doubt, modified-since, and `for_lead` refusals.
- **306 automated tests passing** (`python3 -B -m unittest discover -s tests
  -p 'test_*.py' -q`): 94 worker acceptance tests and the earlier suites.
- Production source: 50,432 COBOL lines + 2,174 C lines = 52,606 lines
  (C shims 4.1%). Tests/harness: 2,094 COBOL probe lines + 136 C shim probe
  lines, 21,434 Python test lines, 3,079 benchmark lines, 1,639 Rust
  differential harness lines; total 28,382 lines.
- Independent Mistral 5 Flash re-review of `cb832e0..d062372` found no material
  defects.
- Cumulative development-session spend snapshot at 2027-01-02T01:37:11Z:
  previous $11.560611 + lead-side change tracking and review rounds $2.327258 =
  **$13.887869** (includes the current session and its Mistral 5 Flash review
  subagents; local mock provider requests cost $0).
