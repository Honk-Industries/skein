# COBOL lead and worker acceptance milestone

This document records the verified acceptance milestone for the COBOL
experiment: a COBOL lead delegates a multi-turn software engineering task to
COBOL workers against a deterministic mock provider, and the resulting journals
are read and checked by the production Rust Skein implementation.

## Demonstrated behavior

The COBOL lead (`src/orchestrator.cob`) launches COBOL workers
(`src/worker.cob`). Each worker:

1. Resolves its role, delegation policy, effective view, system prompt, and
   limits (`src/role_policy.cob`, `src/role.cob`).
2. Opens the role's view in the macOS Seatbelt command sandbox
   (`src/sandbox.cob`).
3. Renders the conversation history from its journal in production Rust chat
   message order (`src/history.cob`).
4. Builds the exact Rust-compatible chat request body and records a
   `request_sha256` before dispatch (`src/provider.cob`, `src/worker.cob`).
5. Executes authorized `exec` tool calls through the sandbox and records tool
   `Intent`/`Receipt` pairs with bounded output, exit/signal/timeout/cancel
   status, and resource usage (`src/tool.cob`).
6. Continues the conversation with the tool result in the next request and
   finishes with a final answer, or stops cleanly on limits, cancellation, or
   failure.
7. Appends all records through the COBOL journal writer
   (`src/journal_write.cob`) in the production framing and hash chain.

The production Rust `journal::read`, `Thread::check`, `events::ending`,
`subagents::result`, and `journal::rebuild_request` are the behavioral
authority. The differential harness (`diff/`) invokes the real `skein` crate for
journal validation and exact request reconstruction.

## Automated evidence

`tests/test_worker_acceptance.py` contains 16 deterministic, loopback-only
tests:

| Area | Tests |
| --- | --- |
| Multi-turn delegation | `test_multi_turn_delegation_builder_and_reviewer` |
| Cancellation | `test_orchestrator_cancellation_stops_worker_and_tool`, `test_direct_worker_cancellation_while_waiting_for_model` |
| Failed tools | `test_failed_tool_invalid_arguments_and_unsupported_continue`, `test_failed_tool_nonzero_exit_and_resource_usage_continue`, `test_failed_tool_timeout_continues`, `test_failed_tool_call_limit_continues` |
| Interrupted workers | `test_interrupted_model_worker_and_continuation`, `test_interrupted_tool_worker_and_continuation` |
| Accounting | `test_accounting_unknown_cost_mixed_and_all_unknown`, `test_accounting_tool_resource_usage_recorded` |
| Role enforcement | `test_role_delegation_policy_and_by_user`, `test_role_route_authorization`, `test_role_view_disjoint_and_nested_intersection`, `test_role_read_only_enforcement_and_write_allowed`, `test_role_limits_intersection_requests_tool_calls_and_wall` |

`tests/test_cobol_worker.py` adds 10 worker smoke tests for single-turn,
continuation, provider error/busy, missing route, unicode round-trips,
multi-turn tool loops, unsupported tools, no-view enforcement, and request
limits.

The multi-turn delegation test runs two COBOL workers concurrently: a writable
`builder` creates and runs a script, and a read-only `reviewer` reads it. It
checks that every model request body is byte-identical to the Rust
`journal::rebuild_request` output and that every `request_sha256` matches. All
journals are clean, finish normally, and are accepted by production Rust Skein.

## Limits of this milestone

The milestone is a deterministic mock-provider demonstration, not feature
parity. Only the `exec` tool is implemented. The worker does not inject the
Rust `answer_now` final-request instruction, does not retry busy replies, does
not shorten context, does not intersect the lead's recorded journal terms, and
does not watch for lead death (`SUB-09`). See
[limitations.md](limitations.md) and [parity-matrix.md](parity-matrix.md).
