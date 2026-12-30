# Limitations and open issues

## Resource limits

GnuCOBOL has no dynamic arrays or garbage-collected strings. The experiment
uses fixed working-storage tables with explicit errors:

- JSON source text: 4 MiB; JSON nodes: 32,768; nesting depth: 256; key pool:
  1 MiB; unescaped string output: 1 MiB.
- Journal raw file: 4 MiB; blob pool: 4 MiB; records: 8,192; effect IDs and
  ask IDs: 256 bytes each.
- Provider response: 4 MiB; subagent content/output buffers: 1 MiB per result.
- Orchestrator jobs: 8 (matching `MAX_SUBAGENTS`), job JSON pool: 4 MiB.
- Configuration arrays: 64 provider pins, 64 efforts, 64 conditional prices
  per price; strings in paths are limited to 4 KiB; schema errors use
  descriptive text without serde's line/column suffix.
- Sandbox views: 32 read directories, 32 write directories, 8 Skein-owned
  paths, 16 credential files; profile 64 KiB; command arguments 128 KiB;
  command text 1 MiB; output limit 256..=262144 bytes.

Exceeding these limits returns an explicit `resource_limit:` or
`string_too_long` error rather than truncating silently.

## Journal and result gaps

- `src/journal.cob` validates record envelopes, required fields, types and
  `Thread::check` semantics, and all record kinds are exercised. Some deeply
  nested structures (for example `Change`/`SavedFile`, `PriceConfig`,
  `SearchService`, `Origin`, picture and ask tuple contents) receive basic
  type checks rather than complete nested unknown-key validation.
- `src/journal_write.cob` accepts a caller-supplied JSON object and frames it.
  It does not validate record semantics before writing; callers must provide
  valid records. It does not implement recovery, fork, export, anchors, or v1
  migration.
- `src/result.cob` does not populate `sources` for web answers. `searched`
  formatting implements the common query/error shape but not all Unicode
  whitespace and control-character handling of `page::plain`/Rust debug
  formatting.
- State derivation does not model every failure-classification detail used by
  the UI, only the state/why/by_user fields needed by `events::ending` and
  subagent results.

## Orchestration gaps

- The lead-side orchestrator is implemented and differentially tested against
  `skein::subagents::send` using the Rust test worker. A native COBOL worker
  (`src/worker.cob`) is implemented for the end-to-end acceptance path: it
  reads the job from stdin, calls the COBOL provider client in-process, and
  writes Open, Terms, Say, Intent and Receipt records through the COBOL
  journal writer. The Rust reader validates the resulting journal.
- The COBOL worker is a single-turn chat engine, not the full Rust worker
  engine. It does not render prior conversation history, run a tool loop,
  apply role/delegation policy, shorten context, or watch its lead's death
  (`SUB-09`). Its job JSON extends the Rust `SubagentJob` shape with an object
  `route` plus optional `folder`, `system` and `timeout_ms` fields for direct
  routing to the mock provider.
- `SUB-09` worker-side lead-death watching is not implemented in COBOL. The
  orchestrator does implement the renewal exception check during SIGKILL
  escalation, but that path is not covered by an automated test.
- The wait-limit fallback path is implemented but not covered by a timed
  differential test; cancellation and SIGKILL escalation are covered.
- Worker stdout is drained into a bounded buffer but not reported in results,
  matching the Rust subagent path that sends stdout to `/dev/null`.

## Provider gaps

- Only the OpenAI-compatible chat completions API is implemented. The
  Responses API, Claude Code transport, provider catalogs, model discovery,
  price lookup, and credential-file/keychain loading are not ported.
- TLS uses macOS SecureTransport and compiles, but the offline test suite only
  exercises plain HTTP loopback mocks. Certificate validation and real HTTPS
  endpoints were not exercised without network approval.
- Retry policy is not implemented inside the provider. HTTP 429/503 returns a
  `busy` reply with `again_in` parsed from `Retry-After`, leaving retry
  decisions to a caller.
- Streaming tool call deltas are not accumulated; non-streaming tool calls are
  passed through as JSON.
- Cost parsing handles plain decimal numbers and decimal strings without
  scientific notation; malformed or negative costs are rejected as unknown
  rather than treated as zero.
- The HTTP reader reads until EOF rather than stopping at Content-Length or
  chunk terminator, so a keep-alive server that ignores `Connection: close`
  would wait for the timeout.

## Configuration and role gaps

- `src/config.cob` parses and validates a complete `SkeinConfig` or
  `RouteConfig` JSON document and emits canonical JSON. It covers unknown
  fields, duplicate keys, route destination and request safety, effort
  validation, subscription and Claude Code constraints, view/limits bounds,
  stop thresholds, and price amounts/dates.
- Role resolution core is ported (`src/role.cob`): user/project/built-in
  precedence and project discovery, symlink-safe project role reads, strict
  role file parsing (unknown/duplicate/legacy rejection, 64 KiB limit),
  one-level inheritance and merge, prompt heading/join/default-prompt rules,
  built-in prompt bytes (`src/role_prompts.c`), `Role::parts()`,
  `can_start_subagents`, origin, role listing, and `default_role`.
- Still not ported: `role::settings`/RunConfig assembly, route file loading
  and selection/suggestions, subagent offers/specialists, route readiness and
  credential-key scanning, and UI/editing helpers. See
  `docs/role-resolution-plan.md`. Duplicate-key diagnostics omit the key name
  and line/column; other schema diagnostics use semantic wording without
  serde line/column/value details. Configuration schema diagnostics differ
  from Rust's serde wording and omit line/column numbers; validation
  diagnostics match for the tested cases.
- Price conditional days/hours are type-checked but not value-normalized or
  displayed; price and request objects are emitted as validated raw JSON.

## Sandbox gaps

- The command sandbox implements view validation, Seatbelt confinement,
  protected/secret rules, private temporary directories, stripped Mach ports,
  process-group and Mach-mark termination, timeout/cancellation, output
  head/tail bounding, protected-file retention, and resource usage.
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

Role/route file resolution and inheritance, MCP/custom tools, web retrieval,
search, thread navigation/CLI commands, deletion, fork, undo, and Claude Code
transport are not ported. See `docs/parity-matrix.md`.
