# Limitations and open issues

## Resource limits

GnuCOBOL has no dynamic arrays or garbage-collected strings. The experiment
uses fixed working-storage tables with explicit errors:

- JSON source text: 4 MiB; JSON nodes: 32,768; nesting depth: 256; key pool:
  1 MiB; unescaped string output: 1 MiB.
- Journal raw file: 4 MiB; blob pool: 4 MiB; records: 8,192; effect IDs and
  ask IDs: 256 bytes each.
- Provider profile/body: 4 MiB; HTTP request buffer 4,259,840 bytes with
  explicit bounds errors; subagent content/output buffers: 1 MiB per result.
- Orchestrator jobs: 8 (matching `MAX_SUBAGENTS`), job JSON pool: 4 MiB.
- Configuration arrays: 64 provider pins, 64 efforts, 64 conditional prices
  per price; strings in paths are limited to 4 KiB; schema errors use
  descriptive text without serde's line/column suffix.
- Sandbox views: 32 read directories, 32 write directories, 8 Skein-owned
  paths, 16 credential files; profile 64 KiB; command arguments 128 KiB;
  command text 1 MiB; output limit 256..=262144 bytes.
- History rendering: built message content 3 MiB, output/escape buffers 4 MiB,
  4096 tool calls per model reply, 4 MiB tool-call pool.
- Context usage/shortening: journal record payloads and shortened-output
  serialization buffers 4 MiB, JSON key pool 1 MiB, 1024-byte key names;
  shortening input larger than 1 MiB remains outside history's current caps.
  The extra fixed buffers and lead-loop working storage raise worker RSS to
  roughly 207 MiB.
- Tool execution: arguments 4 MiB, content 2 MiB, error 8 KiB; worker bounds
  tool calls to 1024 per reply and 2 MiB of decoded tool-call data.
- Role policy: 32 view paths per role, 64 route/delegate/allow/subagent list
  entries, 64 paths per intersection, 1 MiB canonical view/system output.
- Worker: role policy paths and names are bounded by the linkage sizes (route
  names over 256 bytes are rejected); fixed working storage makes a direct worker
  process use roughly 208 MiB RSS and a lead-mode worker roughly 335 MiB RSS
  in the benchmarks. Lead-loop delegate
  configuration and prepared jobs share a 4 MiB bound; one temporary
  `delegate-<id>.json` configuration is written per delegate call and removed
  after the orchestrator exits, but a lead killed during delegation can leave
  that file behind.

Most limits return an explicit `resource_limit:` or `string_too_long` error
rather than truncating silently. Orchestrator stdout and stderr diagnostic
captures are intentionally bounded to 64 KiB and 4 KiB for memory safety;
result construction and journal records use explicit limits. The orchestrator
accepts a synthetic job API used by direct tests; the lead model loop instead
calls `DELEGATE-PREPARE-WORKER` to validate calls, divide the shared subagent
request pool, intersect limits and pass remaining wall time, then emits the
prepared jobs into the orchestrator configuration. Each worker still enforces
its own wall limit and the orchestrator applies the maximum job-seconds-plus-ten
wait fallback.

## Journal and result gaps

- `src/journal.cob` validates record envelopes, required fields, types and
  `Thread::check` semantics, and all record kinds are exercised. Some deeply
  nested structures (for example `Change`/`SavedFile`, `PriceConfig`,
  `SearchService`, `Origin`, picture and ask tuple contents) receive basic
  type checks rather than complete nested unknown-key validation.
- `src/journal_write.cob` accepts a caller-supplied JSON object and frames it.
  It does not validate record semantics before writing; callers must provide
  valid records. The worker holds a run-level `writer.lock` for its whole turn
  (journal appends in the same process use the `-2` sentinel and skip
  re-locking), preventing concurrent worker interleaving. The lock uses a POSIX
  `fcntl(F_SETLK)` record lock matching Rust 0.5.2 (not inherited across
  `fork`), with `flock` held alongside on Linux; same-file detection uses
  `(dev, ino)` and the shim tracks one held run lock per process. Continuation
  write access must match the recorded thread (`SUB-02` bypass closed).
- `src/recover.cob` implements torn-tail recovery (`JOURNAL-RECOVER`) matching
  Rust `journal::recover`: v1 refusal, exclusive writer lock, full journal read
  before truncation, durable truncate via narrow `sp_truncate_sync`, clean
  no-op, corrupt-tail `refused_corruption:` refusal. Truncation and lock opens
  enforce `O_NOFOLLOW`, regular-file, link-count <=1, and owner-uid checks like
  Rust `own_file`; hard-linked/symlinked journals and locks are refused and
  left unchanged. It inherits `journal.cob` limits (4 MiB log, 8192 records,
  partial nested validation); truncate/lock error wording uses numeric errno
  rather than OS display text. It does not implement fork, export, anchors, or
  v1 migration.
- `src/result.cob` does not populate `sources` for web answers. `searched`
  formatting implements the common query/error shape but not all Unicode
  whitespace and control-character handling of `page::plain`/Rust debug
  formatting.
- State derivation does not model every failure-classification detail used by
  the UI, only the state/why/by_user fields needed by `events::ending` and
  subagent results.

## Orchestration and worker gaps

- The lead-side orchestrator is implemented and differentially tested against
  `skein::subagents::send` using the Rust test worker. The native COBOL worker
  (`src/worker.cob`) is implemented and acceptance-tested for the multi-turn
  mock-provider path: it reads the job from stdin, resolves role/delegation
  policy, renders journal history, builds exact Rust-compatible requests,
  executes sandboxed `exec` tool calls, handles results and failures, continues
  across turns, enforces request/tool/time limits and cancellation, and writes
  Open, Terms, Say, Intent, Receipt and End records through the COBOL journal
  writer. The Rust reader and request reconstruction validate the journals.
- Lead-side change tracking (`src/changes.cob`) records writable delegate
  batches only, with a 512-file/1 MiB-per-file bound. It has no Git `ls-files`,
  ignored/lost reporting, `NotCopied`, crash recovery, folder locks, patch text
  or added/removed counts, or subagent-thread/`exec` change records;
  secret/protected paths are excluded, recorded/merge `doubt` is handled, and
  Git repositories fail closed. See `docs/change-tracking.md`.
- The COBOL worker is not the full Rust worker engine. It supports `exec` and,
  in lead mode, the `delegate` tool (no MCP, custom, web, search, or clarify
  tools; non-lead workers reject `delegate` as unsupported, matching Rust).
  Non-lead workers intersect canonical view paths with the lead's recorded
  journal terms and fail closed when the lead journal is missing/unreadable or
  no shared readable or writable directory remains. The production worker
  explicitly rejects `synthetic_direct` in both worker and lead-mode jobs; only the test worker compiled with
  `SP_TEST_DIRECT=1` accepts `synthetic_direct: true` for direct orchestrator
  tests. Post-spawn delegate result failures (output overflow, malformed JSON,
  empty output, missing content, or missing, negative, wrong-type, oversized,
  or cumulative-budget-exceeding request/search values) record a tool error and
  stop the turn with a `subagent_accounting_unknown` limit `End`, so later
  delegation cannot exceed shared budgets. Valid zero-valued request/search
  results continue normally. Lead continuation validates recorded role,
  route, folder, view equality and journal tail before appending. The lead loop
  records bounded lead-side change snapshots and undo for writable delegate
  batches (gaps in `docs/change-tracking.md`), does not clamp worker view
  timeout/output bounds to the lead role view, and does not enforce spending
  thresholds. It computes
  context usage and automatically appends `Shortened` records before model
  requests when route `context_tokens`/`shorten_at` thresholds are reached,
  using differential `journal::newest` selection, the `at / 10` output filter,
  and exact V3 shortened-output notices in history. Shortening occurs before
  the post-shortening wall-time recheck and `answer_now` decision, matching
  Rust. It does not emit user-requested shortening (`Shortened { kept: null }`).
  Shortened JSON reserialization replaces and removes only top-level `output`
  and `omitted_bytes` and uses a duplicate-key-tolerant parse where the last
  value wins; detached earlier duplicate entries are not reclaimed, so inputs
  with thousands of duplicate keys can reach the 32,768-node or 1 MiB key-pool
  limit and skip shortening where Rust succeeds. Numeric lexemes are preserved
  verbatim, so non-integer numbers (for example `1e2`) are not normalized to
  `serde_json`'s float formatting.
  History omits pictures before the shortening boundary with the V3 omitted
  images notice, but ignores attached image content after the boundary,
  `Undone`, offers, reasoning items, delegate `for_model` rewriting, and
  `ask_user` crash recovery. It watches its
  lead's death (`SUB-09`) for `pid > 1` after verifying `getppid() == pid` or
  that the recorded pid is an ancestor (so a worker sees its lead through the
  orchestrator; synthetic jobs with `pid <= 1` are deliberately unwatched
  placeholders), and async lead loss interrupts active HTTP and sandboxed
  command execution. It retries bounded busy responses only for
  verified-zero billing (for example OpenRouter 503), honoring
  `X-Should-Retry: false` and strict numeric `Retry-After` (first header wins;
  malformed/date values disable retry; `X-RateLimit-Reset` fallback is not
  implemented). It clears unauthorized `again_in` before recording a receipt
  and adds the over-cap retry error. Pre-spawn cancellation/lead loss is
  refused with `ran:false`. It injects the Rust `answer_now` instruction and
  `params["last"]` on the reserved request, refuses tools after that
  instruction, and supports Rust's spare request with `tool_choice: "none"`
  when a request-driven final step has a spare request; otherwise it records
  the appropriate wall-time or request-limit `End`. Its job JSON extends the
  Rust `SubagentJob` shape with an object `route` plus optional `folder`,
  `system`, `timeout_ms` and `config_dir` fields for direct mock routing. On
  continuation it revalidates recorded role/route (including `stream`
  settings)/write access/terms and keeps the thread's access/system/folder;
  request IDs are collision-resistant using pid, wall time, record count, and
  the full thread hash (not a mathematical global uniqueness guarantee);
  provider timeouts are capped by remaining turn time and cancellation is
  checked in the transport. Busy-retry remaining-time checks derive the route
  timeout from `timeout_ms / 1000` because the synthetic route object has no
  `timeout_seconds` field. Continuation of a thread whose recorded route has
  other settings not modeled by the job schema (`prompt_cache`, `max_tokens`,
  `request`, etc.) is rejected as a route mismatch rather than matched.
- Direct orchestrator tests still use the synthetic job API: request/time
  limits are per worker job, and jobs with one request or one second are unit
  cases even though production requires minimums. The lead model loop instead
  uses `DELEGATE-PREPARE-WORKER` (shared request pool, intersected limits and
  remaining wall time), and `SUB-02` (a writable subagent must be dispatched
  alone) is enforced by both preparation and the orchestrator.
- `SUB-09` worker-side lead-death watching is implemented for `pid > 1`; the
  orchestrator renewal exception check during SIGKILL escalation remains not
  covered by an automated timed test. The sandbox checks lead-loss/cancellation
  immediately before and after spawn, kills/reaps after a lost spawn, and
  polls in 50 ms slices while commands run; a narrow OS-level race remains
  between the final pre-spawn check and `posix_spawn` if the lead exits in that
  window and the command performs an immediate side effect before the
  post-spawn kill.
- The wait-limit fallback path is implemented but not covered by a timed
  differential test; cancellation and SIGKILL escalation are covered.
- Worker stdout is drained into a bounded buffer but not reported in results,
  matching the Rust subagent path that sends stdout to `/dev/null`.
- History rendering now handles final and historical `params["last"]`
  (`tell_last`); it still ignores pictures/offers, `Shortened`/`Undone`,
  reasoning `items`/`reasoning_content`, delegate `for_model` rewriting, and
  `ask_user` crash-recovery fallback. The worker emits no such records in the
  mock environment.

## Provider gaps

- Only the OpenAI-compatible chat completions API is implemented. The
  Responses API, Claude Code transport, provider catalogs, model discovery,
  price lookup, and credential-file/keychain loading are not ported.
- TLS uses macOS SecureTransport and compiles, but the offline test suite only
  exercises plain HTTP loopback mocks. Certificate validation and real HTTPS
  endpoints were not exercised without network approval.
- The provider itself does not retry; HTTP 429/503 returns a `busy` reply with
  billing classified like Rust `openrouter::refused_cost` (local/metered
  `unknown`/`http_error_*`; OpenRouter 503 `verified_zero`) and `again_in`
  parsed from strict numeric `Retry-After` unless `X-Should-Retry: false`
  forbids it. The worker performs bounded cancellation-aware retries only for
  verified-zero replies.
- Streaming tool call deltas are not accumulated; non-streaming tool calls are
  passed through as JSON. Responses require complete Content-Length/SSE
  framing, matching named model (or `only_as`, with OpenRouter `-YYYYMMDD`
  suffixes when no alias), case-insensitive `only_from`, choices/message, SSE
  `[DONE]`, and nonempty answer; when a finish reason is present it must be
  `stop` or `tool_calls` (an absent reason is accepted, matching Rust), and an
  earlier failure reason is not overwritten by a later chunk.
  Cancellation-aware waits poll every 50 ms and all reads/writes share one
  absolute per-connection deadline; synchronous DNS resolution remains outside
  the request deadline.
- Cost parsing handles plain decimal numbers and decimal strings without
  scientific notation; sub-pico nonzero precision, overflow, malformed, and
  negative costs are classified unknown with a malformed-cost reason even on
  local routes rather than treated as verified zero. Zero costs are classified
  as verified-zero/unknown according to billing mode, token counts, and cached
  token consistency (including free-cache-hit), with reasons emitted. Cached
  and reasoning token counts are emitted and recorded.
- Connect failures before any bytes are sent are recorded as `not_sent` with
  verified-zero billing (`reason: not_sent`) and excluded from request counts.
  Write failures/short writes after a nonzero prefix and read/timeout/lead-loss
  failures after sending are recorded as `no_reply` with
  `unknown/http_transport_error` billing, so they remain counted as possibly
  chargeable. All non-2xx statuses follow Rust `refused_cost` billing rules.
  Missing billing on local routes defaults to `unknown/missing_usage_cost`, not
  verified zero.
- The HTTP reader reads until EOF rather than stopping at Content-Length or
  chunk terminator, so a keep-alive server that ignores `Connection: close`
  would wait for the timeout.

## Configuration and role gaps

- `src/config.cob` parses and validates a complete `SkeinConfig` or
  `RouteConfig` JSON document and emits canonicalized JSON (constructed field
  order; nested `price`/`request` values preserve raw input slices). It covers
  unknown fields, duplicate keys, route destination and request safety, effort
  validation, subscription and Claude Code constraints, view/limits bounds,
  stop thresholds, and price amounts/dates.
- Role resolution core is ported (`src/role.cob`): user/project/built-in
  precedence and project discovery, symlink-safe project role reads, strict
  role file parsing (unknown/duplicate/legacy rejection, 64 KiB limit),
  one-level inheritance and merge, prompt heading/join/default-prompt rules,
  built-in prompt bytes (`src/role_prompts.c`), `Role::parts()`,
  `can_start_subagents`, origin, role listing, and `default_role`.
- Worker-side role policy is ported (`src/role_policy.cob`): delegation
  enablement/allow-list checks, project-role opt-in, route authorization,
  canonical view intersection, read-only enforcement, system prompt selection,
  and limit intersection, with differential tests against a Rust harness that
  uses the real `skein::role` API. The harness mirrors the `run_subagent`
  policy checks because production preparation (`Lead::prepare`) is private;
  it is not an independent full-policy oracle. The tool-exec differential
  helper similarly mirrors `engine::run_exec` around the real `View::run`.
- Lead-side settings assembly (`src/role_settings.cob`) is ported for local
  and metered routes with local views: role validation, route selection and
  suggestions, local/metered offers and readiness (missing-key and
  unverifiable-offline cases), specialist offers/summaries/intersections,
  view-key scanning, stop/view validation, and canonical RunConfig JSON
  differentially tested against Rust `role::settings`. It fails closed with
  `not_ported:` for web/search, clarify, MCP, custom tools, subscription or
  Claude Code routes, and priced-route offer text; credential-file validation
  for local/metered routes is not ported (such routes are excluded from offers
  rather than assumed ready). Route parse diagnostics retain semantic wording
  rather than serde line/column text.
- Still not ported: subscription/Claude Code and priced-route offer readiness,
  credential-file validation, bounded change-tracking gaps, view timeout/output
  clamping to the lead role view, stop-threshold enforcement, and UI/editing
  helpers. See `docs/role-resolution-plan.md`.
  Lead mode loads route files by name from `config_dir`; non-lead synthetic
  jobs still accept a direct route object, and worker role policy uses supplied
  `route_name`/`billing` rather than loading route files, deriving project
  opt-in root from the specialist role file path. Duplicate-key diagnostics
  omit the key name and line/column; other schema diagnostics use semantic
  wording without serde line/column/value details. Configuration schema
  diagnostics differ from Rust's serde wording and omit line/column numbers;
  validation diagnostics match for the tested cases.
- Price conditional days/hours are type-checked but not value-normalized or
  displayed; price and request objects are emitted as validated raw JSON.

## Sandbox gaps

- The command sandbox implements view validation, Seatbelt confinement with an
  explicit scrubbed environment (confined children do not inherit parent
  environment variables), protected/secret rules, private temporary
  directories, stripped Mach ports, process-group and Mach-mark termination,
  timeout/cancellation, output head/tail bounding, protected-file retention,
  and resource usage. Spawn failure return codes are checked before reaping.
- Resource usage is the leader's `wait4` usage. Rust also adds usage from
  detached processes found through the Mach mark; COBOL reports only the
  leader and therefore undercounts detached CPU time. Peak RSS is marked
  unavailable on timeout/cancellation, matching Rust's unavailable figure,
  but the detached-process accounting path is not ported.
- Sandbox availability is checked by verifying `/usr/bin/sandbox-exec` exists
  and by failing closed when it cannot start a command; the startup probe is
  not cached separately.
- The full Rust protected-file and secret-name rules are ported for the
  sandbox profile and protected-file retention scan, including copy-mark and
  editor-prefix patterns. MCP/custom-tool sandbox profiles and `View::open`
  `resolved`/`held`/`pages` modes are not ported.

## Terminal and application gaps

- The terminal is a prototype loop, not the Skein application. It does not
  list threads, navigate pages, edit drafts, show consent, or talk to the
  engine.
- Sanitization strips C0 controls and CSI escape sequences from input, but the
  full `shared::text` sanitizer and paging/scrollback model are not ported.

## Not ported

Online subagent offers, MCP/custom tools, web retrieval, search, thread
navigation/CLI commands, deletion, fork, undo, user-requested shortening, and
Claude Code transport are not ported. Lead role settings, local offers, lead
delegation policy, and the genuine lead model loop are implemented with the
fail-closed gaps listed above. See `docs/parity-matrix.md`.
