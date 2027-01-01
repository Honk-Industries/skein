# COBOL mock self-hosting benchmark

Reproduce: `cd experiments/cobol && python3 -B bench/bench_self_hosting.py`

The benchmark drives the COBOL lead, COBOL workers, and a deterministic
loopback mock provider through four mock self-hosting workloads. Tool calls
execute inside the COBOL command sandbox and invoke the real `cobc` compiler
and compiled binary. No live model or network requests are made.

Each sample asserts exit codes, request counts, states, answers, mock costs,
Rust `journal-read` clean/finished endings, `request-check` hashes, and tool
resource usage before recording timing. Each model request reports
`$0.000001`; real paid cost is `$0`. Five repetitions are recorded per
scenario. Wall time covers the orchestrator batches. RSS is the macOS
`/usr/bin/time -l` maximum resident set size (the per-batch maximum for
multi-batch samples).

| Scenario | Requests | Tool calls | Median wall (s) | Median RSS (MiB) | Mock cost |
| --- | ---: | ---: | ---: | ---: | ---: |
| `single_builder_edit_compile_run` | 2 | 1 | 0.175 | 207.7 | `$0.000002` |
| `builder_then_reviewer` | 4 | 2 | 0.271 | 207.7 | `$0.000004` |
| `builder_failure_and_repair` | 3 | 2 | 0.226 | 207.8 | `$0.000003` |
| `builder_then_two_readonly_reviewers` | 6 | 3 | 0.285 | 207.7 | `$0.000006` |

Raw repeated samples, including tool resource usage and file lists, are in
`bench/results/self_hosting_bench.json`.

## Observations

- Sandboxed `cobc` compilation and execution dominate wall time compared with
  the plain mock tool-loop benchmark (about 0.17 s for one builder
  edit/compile/run versus 0.10 s for a shell-only two-turn worker loop).
- Worker fixed working-storage buffers dominate max RSS at about 207 MiB.
  Inside the sandbox, the builder's compile-and-run tool peaks around 40 MiB,
  the reviewer's `grep` around 2.5 MiB, and the failing first compile around
  3.6 MiB.
- Adding a read-only reviewer batch costs about 0.10 s; adding a second
  concurrent read-only reviewer adds about 0.02 s over the single-reviewer
  scenario.
- Failure and repair costs one extra model request and one extra tool call
  (about 0.23 s total) and recovers to the same compiled output.
- All mock accounting is deterministic test accounting; real paid model cost
  is zero.
