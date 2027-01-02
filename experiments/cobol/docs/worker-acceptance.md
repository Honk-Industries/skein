# COBOL lead and worker acceptance milestone

This document records the verified acceptance milestone for the COBOL
experiment: a COBOL lead delegates a multi-turn software engineering task to
COBOL workers against a deterministic mock provider, and the resulting journals
are read and checked by the production Rust Skein implementation.

## Demonstrated behavior

The COBOL lead (`src/orchestrator.cob`) launches COBOL workers
(`src/worker.cob`). Each worker:

1. Resolves its role, delegation policy, effective view, system prompt, and
   limits (`src/role_policy.cob`, `src/role.cob`), and on continuation
   revalidates the recorded role, route (including `stream` settings), write
   access, and terms before appending.
2. Acquires a run-level `writer.lock` for the whole worker turn, so a second
   worker cannot interleave records on the same journal.
3. Opens the role's view in the macOS Seatbelt command sandbox
   (`src/sandbox.cob`) with an explicit scrubbed environment.
4. Renders the conversation history from its journal in production Rust chat
   message order (`src/history.cob`).
5. Builds the exact Rust-compatible chat request body and records a
   `request_sha256` before dispatch (`src/provider.cob`, `src/worker.cob`);
   provider timeouts are capped by the remaining turn wall time, the transport
   uses one absolute per-connection deadline and checks cancellation in short
   polling slices, and responses require complete Content-Length/SSE framing,
   named-model/alias identity, nonempty answers, and a valid finish reason
   when one is present.
6. Executes authorized `exec` tool calls through the sandbox and records tool
   `Intent`/`Receipt` pairs with bounded output, exit/signal/timeout/cancel
   status, and resource usage (`src/tool.cob`).
7. In lead mode, resolves `ROLE-SETTINGS`, offers the `delegate` tool when
   local offers exist, validates calls with `DELEGATE-PREPARE-WORKER`, writes a
   bounded `0600` orchestrator configuration, launches the COBOL orchestrator
   with the prepared worker jobs, consumes `{content,error,ran,requests,
   searches}`, updates the shared subagent request/search counters, enforces
   the eight-round not-sent limit, and continues its own model turn. Non-lead
   workers intersect their canonical view with the lead's recorded journal
   terms and fail closed when no shared readable or writable directory remains.
8. Continues the conversation with the tool result in the next request and
   finishes with a final answer, or stops cleanly on limits, cancellation,
   failure, or `not_sent`.
9. Appends all records through the COBOL journal writer
   (`src/journal_write.cob`) in the production framing and hash chain.

The production Rust `journal::read`, `Thread::check`, `events::ending`, and
`journal::rebuild_request` are the behavioral authority for the acceptance
journals. The differential harness (`diff/`) invokes the real `skein` crate for
journal validation and exact request reconstruction. `result.cob` is
differentially tested against `skein::subagents::result` separately through the
Rust harness `simulate-subagent`. Direct orchestrator tests use a synthetic job
API; the genuine lead-loop tests use `DELEGATE-PREPARE-WORKER`, whose worker
jobs are differentially checked against Rust `Lead::prepare` (the differential
probe covers both `DELEGATE-PREPARE` and `DELEGATE-PREPARE-WORKER`). The
production worker build explicitly rejects `synthetic_direct` as a
non-production field; only the test worker compiled with `SP_TEST_DIRECT=1`
accepts `synthetic_direct: true` for direct orchestrator tests, while delegated
jobs always require a readable lead journal. Single-request or one-second synthetic jobs remain worker unit cases,
not production-eligible job limits. Shared subagent request budgets and remaining-wall-derived deadlines are
modeled for the lead loop; bounded lead-side change tracking/undo gaps (Git, crash recovery, patch/counts, subagent-thread changes),
view timeout/output clamping to the lead role view, stop thresholds, and stale
delegate-config cleanup after a lead crash remain gaps. Lead continuation now
validates recorded role, route, folder, view and journal tail before appending;
delegated jobs require a readable lead journal, post-spawn result failures
(overflow, malformed or empty output, missing content, or missing, negative,
wrong-type, oversized or cumulative-budget-exceeding request/search values)
stop the turn with a fail-closed accounting-unknown `End` instead of allowing
further delegation; valid zero request/search values continue normally, and
force-kill escalation waits for the orchestrator's 40-second renewal window
and kills its shared process group.

## Automated evidence

`tests/test_worker_acceptance.py` contains 94 deterministic, loopback-only
tests:

| Area | Tests |
| --- | --- |
| Multi-turn delegation | `test_multi_turn_delegation_builder_and_reviewer` (writable builder runs alone per `SUB-02`; read-only reviewer runs in a separate batch) |
| Self-hosting mock development | `test_self_hosting_lead_workers_develop_and_compile_cobol` (COBOL builder edits/compiles/runs `hello.cob` with `cobc`; read-only COBOL reviewer verifies source; Rust journals/request-check) |
| Self-development of experiment module | `test_self_hosting_develops_experiment_config_module` (COBOL builder copies experiment `config.cob`/probe, changes diagnostic, compiles/runs `config_probe`; read-only COBOL reviewer verifies; Rust journals/request-check) |
| Dispatch policy | `test_orchestrator_rejects_multiple_jobs_with_writable_subagent` |
| Cancellation | `test_orchestrator_cancellation_stops_worker_and_tool`, `test_direct_worker_cancellation_while_waiting_for_model` |
| Failed tools | `test_failed_tool_invalid_arguments_and_unsupported_continue`, `test_failed_tool_nonzero_exit_and_resource_usage_continue`, `test_failed_tool_timeout_continues`, `test_failed_tool_call_limit_continues` |
| Interrupted workers | `test_interrupted_model_worker_and_continuation`, `test_interrupted_tool_worker_and_continuation` |
| Accounting and responses | `test_accounting_unknown_cost_mixed_and_all_unknown`, `test_accounting_tool_resource_usage_recorded`, `test_model_wall_limit_bounds_provider_timeout`, `test_model_not_sent_closed_port_receipt_and_accounting`, `test_model_receipt_billing_reasons_and_token_details` |
| Role enforcement | `test_role_delegation_policy_and_by_user`, `test_role_route_authorization`, `test_role_view_disjoint_and_nested_intersection`, `test_role_read_only_enforcement_and_write_allowed`, `test_role_limits_intersection_requests_tool_calls_and_wall` |
| Single writer | `test_run_lock_rejects_second_worker_and_preserves_journal` |
| Continuation validation | `test_continuation_rejects_wrong_role_before_say`, `test_continuation_rejects_changed_route_before_say`, `test_continuation_route_stream_setting_revalidated`, `test_continuation_writable_thread_keeps_writes`, `test_continuation_rejects_writable_thread_changes_false`, `test_continuation_write_access_bypass_cannot_escape_sub02`, `test_continuation_read_only_thread_stays_read_only`, `test_continuation_rejects_read_only_thread_changes_true`, `test_continuation_uses_recorded_system_and_folder`, `test_continuation_rejects_recorded_view_no_longer_allowed`, `test_continuation_without_view_keeps_tools_disabled` |
| Limits and IDs | `test_direct_worker_rejects_oversized_stdin`, `test_concurrent_workers_have_distinct_intent_ids` (collision-resistant IDs: pid, wall time, record count, full thread hash) |
| Lead death (`SUB-09`) | `test_lead_death_stops_worker_during_model_response` (asserts `no_reply` + `unknown/http_transport_error`), `test_lead_death_stops_active_tool` (writable view; delayed side effect prevented), `test_lead_death_during_model_response_prevents_tool_call`, `test_lead_death_dead_or_nonparent_pid_fails_before_journal` |
| Busy retry | `test_busy_retry_after_retries_then_finishes`, `test_local_and_metered_busy_not_retried`, `test_busy_retry_header_policy_not_retried`, `test_busy_retry_after_61_clears_again_in_with_error`, `test_busy_retry_limit_clears_again_in_on_fourth_receipt`, `test_worker_cancellation_during_busy_retry` |
| Final-answer instruction | `test_answer_now_injects_final_instruction_on_last_request`, `test_answer_now_tool_refusal_and_request_limit_end`, `test_answer_now_spare_request_with_tool_choice_none`, `test_answer_now_spare_request_tool_calls_again_request_limit`, `test_answer_now_tool_refusal_wall_time_limit_detail`, `test_answer_now_by_wall_time_reserve` |
| Context shortening | `test_automatic_context_shortening_shortens_older_tool_output`, `test_automatic_shortening_threshold_noop`, `test_automatic_shortening_saving_filter_noop`, `test_route_context_fields_validation` |
| Genuine lead model loop | `test_lead_loop_delegates_and_continues`, `test_lead_loop_writable_specialist_intersection`, `test_lead_loop_delegate_not_offered`, `test_lead_loop_delegate_denied_and_malformed_continue`, `test_lead_loop_helper_cannot_delegate`, `test_lead_loop_shared_subagent_budget`, `test_lead_loop_continuation_restart`, `test_lead_loop_continuation_rejects_changed_settings`, `test_lead_loop_cancellation_stops_delegated_batch`, `test_lead_loop_cancellation_drains_large_result`, `test_lead_loop_lead_death_stops_helper`, `test_lead_loop_requires_lead_journal`, `test_lead_loop_spawn_failure_cleans_config`, `test_lead_loop_result_failure_fails_closed`, `test_lead_loop_zero_accounting_result_continues`, `test_lead_loop_cumulative_accounting_overflow_fails_closed`, `test_lead_loop_not_sent_round_limit`, `test_production_worker_rejects_synthetic_direct`, `test_production_worker_rejects_synthetic_direct_lead_mode`, `test_lead_loop_self_hosting_cobol_build_and_review` |
| Change snapshots and undo | `test_lead_loop_changes_record_and_undo`, `test_lead_loop_changes_undo_matches_rust_undo`, `test_lead_loop_changes_undo_refuses_modified_since`, `test_lead_loop_changes_undo_missing_blob_fails`, `test_lead_loop_changes_undo_merges_commands_and_symlink`, `test_lead_loop_changes_undo_turn_by_turn`, `test_lead_loop_changes_exclude_secrets_and_reject_git`, `test_lead_loop_changes_undo_refusal_matches_rust`, `test_lead_loop_changes_crafted_turn_grouping_matches_rust`, `test_lead_loop_changes_crafted_rejects_bad_paths_and_blobs`, `test_lead_loop_changes_overlapping_writable_roots`, `test_lead_loop_changes_git_ancestor_fails_closed`, `test_lead_loop_changes_not_kept_appends_to_tool_error`, `test_lead_loop_changes_crafted_turn_roots_matches_rust`, `test_lead_loop_changes_rejects_malformed_change_records`, `test_lead_loop_changes_not_kept_truncates_utf8_boundary`, `test_lead_loop_changes_crafted_net_zero_then_undone`, `test_lead_loop_changes_crafted_rejects_git_undo_path` |

`tests/test_self_hosting_workloads.py` adds 5 deterministic mock self-hosting
workloads:

- `test_self_hosting_multi_file_cobol_builder_and_reviewer`: writable builder
  creates and compiles two COBOL files and runs the binary; read-only reviewer
  checks source and behavior.
- `test_self_hosting_failed_compile_then_repair`: failed `cobc` compile is
  observed as a failed tool receipt, then repaired and run successfully.
- `test_self_hosting_concurrent_read_only_reviewers`: builder compiles a COBOL
  program, then two read-only reviewers verify source and binary concurrently.
- `test_self_hosting_role_tool_call_limit_and_accounting`: `max_tool_calls`
  refusal during self-hosting preserves accounting and journal history.
- `test_self_hosting_role_request_limit_after_cobol_work`: `max_requests`
  ending after real COBOL compile/run preserves accounting and request history.

`tests/test_cobol_worker.py` adds 10 worker smoke tests for single-turn,
continuation, provider error/busy, missing route, unicode round-trips,
multi-turn tool loops, unsupported tools, no-view enforcement, and request
limits.

The multi-turn delegation test runs a writable `builder` worker alone (creates
and runs a script), then runs a read-only `reviewer` worker in a separate
batch that reads the produced file. It checks that every model request body is
byte-identical to the Rust `journal::rebuild_request` output and that every
`request_sha256` matches. All journals are clean, finish normally, and are
accepted by production Rust Skein.

## Limits of this milestone

The milestone is a deterministic mock-provider demonstration, not feature
parity. Local `exec` and lead-mode `delegate` tools are implemented; MCP,
custom, web, search, and clarify tools are not. The lead model loop intersects
worker views with the lead's recorded journal terms, shares subagent request
counts, passes remaining wall time to `DELEGATE-PREPARE-WORKER`, and enforces
the eight-round not-sent limit; it does not record lead-side change snapshots
for writable subagents, clamp worker view timeout/output bounds to the lead
role view, enforce spending thresholds, or clean stale delegate configuration
files after a lead crash. User-requested shortening is not implemented.
Lead-death watching (`SUB-09`), bounded busy retry, final-answer instruction
injection/refusal, and automatic context shortening are implemented and covered
by the acceptance tests. See [limitations.md](limitations.md) and
[parity-matrix.md](parity-matrix.md).
