# Feature parity matrix

Status values: **ported** means behavior is implemented in COBOL and covered
by differential or protocol tests; **partial** means a substantial subset is
implemented with named gaps; **not ported** means no COBOL implementation.

## Components

| Component | Status | COBOL source | Tests | Notes |
| --- | --- | --- | --- | --- |
| JSON parser | ported | `src/json.cob` | `tests/test_json.py` | Iterative parser, strict duplicate keys, UTF-8/Unicode, limits. |
| SHA-256 (native) | ported, research only | `src/sha256.cob` | `tests/test_sha256.py`, `bench/bench_sha256.py` | Verified vectors and differential; ~34,000x slower than OpenSSL per byte. |
| Journal framing/reader | ported | `src/journal.cob` | `tests/test_journal.py` | Hash chain via CommonCrypto, torn/corrupt, blobs, `Thread::check`, all record kinds. |
| Journal writer | partial | `src/journal_write.cob` | `tests/test_journal_write.py` | Append, timestamps, blobs, lock, durable write; no schema validation before append, no repair/fork/export. |
| Ending derivation | ported | `src/result.cob` | `tests/test_journal.py`, `tests/test_result.py` | `events::ending` state/why/by_user, including lost/open/ask cases. |
| Subagent result | partial | `src/result.cob` | `tests/test_result.py` | State, why, answer truncation, requests, cost, stderr/JSON fallback, searched queries basic; `sources` not populated. |
| Subagent orchestration (lead) | ported | `src/orchestrator.cob` | `tests/test_orchestrator.py`, `tests/test_cobol_worker.py` | Spawn, process groups, poll/self-pipe I/O, cancellation, SIGKILL escalation, role caps, wait limits, reaping, failure isolation. End-to-end test launches the COBOL worker. |
| Subagent worker engine | partial | `src/worker.cob`, `src/history.cob`, `src/tool.cob`, `src/role_policy.cob` | `tests/test_cobol_worker.py`, `tests/test_worker_acceptance.py` | Multi-turn job loop: role/delegation policy, effective view/limits/system, journal history rendering, exact Rust-compatible request body and `request_sha256`, sandboxed `exec` tool calls, tool result handling and continuation, failed tools, cancellation, interruption/continuation, accounting, and `End` records. Journals are validated by production Rust `journal::read`, `events::ending`, `subagents::result`, and `journal::rebuild_request`. Still no `answer_now` injection, busy retry, context shortening, lead-death watcher (`SUB-09`), lead journal-terms intersection, or non-`exec` tools; the job schema extends `route` to an object and adds `config_dir` for direct mock routing. |
| History rendering | partial | `src/history.cob` | `tests/test_history.py` | Byte-exact Rust chat message rendering for system, `Say` (piped framing), completed model replies, assistant tool calls, and tool results including `not_run`/`outcome_unknown` fallbacks. Ignores pictures/offers, `Shortened`/`Undone`, reasoning `items`, delegate `for_model` rewriting, `params["last"]`, and `ask_user` crash recovery. |
| Tool schema and execution | partial | `src/tool.cob`, `src/sandbox.cob` | `tests/test_tool.py`, `tests/test_worker_acceptance.py` | Byte-exact `exec` schema and sandboxed result content, strict arguments, exit/signal/timeout/cancel, omitted bytes, protected-file notice, duration, and `used` resources. MCP and custom executable tools are not ported. |
| Streaming provider (chat) | partial | `src/provider.cob`, `src/netshim.c` | `tests/test_provider.py` | HTTP/1.1 chat bodies in Rust-sorted compact JSON, dry-run body export for hashing, SSE, chunked, JSON, usage/cost, tool_calls, redirect/proxy refusal, model/provider checks, timeout, busy. No Responses API/Claude Code, retry loop, streaming tool_calls, credential-file loading; TLS compiles but offline tests do not exercise it. |
| Terminal interface | partial (prototype) | `src/terminal.cob`, `src/termshim.c` | `tests/test_terminal.py` | Raw mode, alternate screen, editing, sanitized transcript, restoration. No thread list/navigation, consent UI, drafts, paging, attachments, or model interaction. |
| Configuration validation | ported | `src/config.cob` | `tests/test_config.py` | Strict `SkeinConfig`/`RouteConfig` validation: unknown fields, duplicate keys, route destination/request safety, efforts, subscriptions, Claude Code, view/limits bounds, stop/price validation, canonical JSON. |
| Role and route resolution | partial | `src/config.cob`, `src/role.cob`, `src/role_prompts.c`, `src/role_policy.cob` | `tests/test_config.py`, `tests/test_role.py`, `tests/test_role_policy.py` | Route parsing/validation, role resolution core, and worker-side role policy are ported: user/project/built-in precedence and discovery, symlink-safe project reads, strict role schema, inheritance/merge, prompt heading/join/default prompts, built-in prompt bytes, `Role::parts()`, `can_start_subagents`, origin, list, `default_role`, automatic/specialist delegation enforcement, project-role opt-in, route authorization, canonical view intersection, read-only enforcement, and limit intersection. Not yet ported: `role::settings`/RunConfig assembly, route file loading/selection/suggestions, offers/specialists, route readiness, and credential-key scanning; see `docs/role-resolution-plan.md`. Provider profile input remains a direct route object. |
| Tool execution and sandbox | ported (command sandbox and `exec`) | `src/sandbox.cob`, `src/tool.cob`, `src/osshim.c` | `tests/test_sandbox.py`, `tests/test_tool.py` | View validation/canonicalization, exclusion rules, Seatbelt profile with secret/protected rules, private temp dirs, confined spawn, process-group and Mach-mark termination, timeout/cancellation, head/tail output bounding, protected-file retention, leader resource usage, exact `exec` schema and sandboxed tool results. MCP and custom tools are not ported. |
| Thread persistence/navigation | partial | `src/journal.cob`, `src/journal_write.cob` | journal tests | Read/write records; no thread list/show/fork/delete/undo/search/diff, no anchors, no v1 format. |
| Web and search | not ported | — | — | Address numbering, retrieval, page storage, copied-text checks, search sharing, citations not ported. |
| Claude Code transport | not ported | — | — | No MCP bridge or transport process. |
| CLI/application | partial (experiment probes) | probes in `tests/` | all suites | No `skein` command surface or full terminal application. |

## Guarantee coverage (DESIGN.md)

| Guarantee area | Coverage | Evidence and gaps |
| --- | --- | --- |
| `REQ-01..10` | partial | One chat request per invocation; no redirects/proxies; provider/model checks; busy reply carries `again_in`; strict config/route preflight validation is ported. No retry policy, Responses API, or Claude Code transport. |
| `PERM-01..12` | partial | Route destination/subscription/Claude Code preflight checks and role file precedence/inheritance/project-role restrictions are ported; consent, delegation policy, settings assembly, and route readiness are not ported. |
| `COST-01..08` | partial | Cost classification/parsing for provider responses, per-request accounting across multi-turn workers, summed subagent cost, unknown-cost reporting, and tool resource usage; no thresholds, forks, retained records, or reports. |
| `JRN-01..08` | partial | Framed hash chain, durable append, torn/corrupt handling, writer lock, command resource usage capture, multi-turn Intent/Receipt/End journals verified by production Rust `journal::read` and `journal::rebuild_request`; no schema validation on write, recovery tooling, forks, anchors, diff, or full accounting record pipeline. |
| `CTX-01..03` | not ported | No context shortening or history rendering. |
| `DEL-01..04` | not ported | No deletion or retained accounting records. |
| `CMD-01..11` | partial | Command view validation, Seatbelt confinement, protected/secret rules, private temp dirs, process-group/Mach-mark termination, output bounding, and protected-file retention are ported and differentially tested (`tests/test_sandbox.py`). No role-level `CMD-01` enforcement, undo/change recording (`CMD-07..09`), or model/user truncation notification pipeline (`CMD-11`). |
| `TOOL-01..06` | not ported | No MCP or custom tool support. |
| `SUB-01..09` | partial | Lead orchestration, concurrency, cancellation, role caps, result extraction, and a multi-turn COBOL worker (history, `exec` tool loop, role/delegation policy, limits, accounting, interruption/continuation) are ported and tested end-to-end against the Rust journal reader and request reconstruction; still no lead-death worker termination (`SUB-09`), `answer_now` injection, busy retry, context shortening, or web/search subagent rules. |
| `WEB-01..09`, `SRCH-01..06` | not ported | — |
| `WORK-01..05` | partial | `WORK-02` cancellation behavior tested for stalled workers; no detached worker or application work model, no drafts/messages/paging. |
| `CC-01..04` | not ported | — |
