# COBOL genuine lead-loop mock self-hosting benchmark

Reproduce: `cd experiments/cobol && python3 -B bench/bench_lead_self_hosting.py`

The benchmark drives a COBOL lead model turn through the genuine lead loop:
the lead resolves role settings, offers the `delegate` tool, runs COBOL
workers through the COBOL orchestrator, consumes their results, and continues
its own model turn. A deterministic loopback mock provider serves the lead,
builder, and reviewer tasks. Tool calls execute inside the COBOL command
sandbox and invoke the real `cobc` compiler and the compiled binary. No live
model or network requests are made.

Each sample asserts the worker exit status, mock request counts, Rust
`journal-read` clean/finished endings, `request-check` hashes and body matches,
lead model billing/status/final text, lead tool receipts, subagent
states/answers/requests/costs, the lead `Changed` record with content blobs,
tool resource usage, the updated `hello.cob` source, and the compiled binary
output. Each
model request reports `$0.000001`; real paid cost is `$0`. Five repetitions
are recorded per scenario. Wall time covers the lead worker process for one
turn; RSS is the macOS `/usr/bin/time -l` maximum resident set size across
the process and its waited-for children.

| Scenario | Requests | Tool calls | Median wall (s) | Median RSS (MiB) | Mock cost |
| --- | ---: | ---: | ---: | ---: | ---: |
| `lead_delegate_builder_compile_run` | 4 | 1 | 0.409 | 334.9 | `$0.000004` |
| `lead_delegate_builder_then_two_reviewers` | 9 | 3 | 0.584 | 334.9 | `$0.000009` |

Raw repeated samples, including tool resource usage and file lists, are in
`bench/results/lead_self_hosting_bench.json`.

## Observations

- The first scenario runs one lead delegate call for a writable builder,
  which edits and compiles `hello.cob` and runs `./hello`, then the lead
  finishes. The second adds a second lead delegate call with two concurrent
  read-only reviewers that verify source and binary output before the lead
  finishes.
- The lead-mode worker's fixed working storage raises max RSS to about
  335 MiB (versus about 208 MiB for a direct worker). The lead process and its
  waited-for worker children are included in the macOS maximum.
- Real `cobc` compilation and binary execution dominate wall time compared
  with shell-only mock loops. Adding the two-reviewer batch costs about
  0.18 s over the builder-only lead turn.
- All mock accounting is deterministic test accounting; real paid model cost
  is zero.
