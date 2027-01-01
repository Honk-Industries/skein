# COBOL multi-turn worker benchmark

Reproduce: `cd experiments/cobol && python3 -B bench/bench_worker.py`

The benchmark starts a deterministic loopback HTTP mock that returns one `exec`
tool call followed by a final answer (the single-request scenario answers
immediately). Each model request reports a fixed `$0.000001` cost. The mock,
the COBOL lead orchestrator, the COBOL worker, the COBOL provider client, the
history renderer, the command sandbox, the role policy, and the COBOL journal
writer all run locally. No live model or network requests are made.

Wall time is measured around the process; RSS is the macOS `/usr/bin/time -l`
maximum resident set size. On macOS that figure reflects the maximum across the
invoked process and its waited-for children, so lead scenarios show the
worker-sized peak (about 207 MiB) rather than the orchestrator-only footprint
(about 66 MiB in the orchestrator benchmark). Each scenario runs five
repetitions and records the median.

| Scenario | Requests | Median wall (s) | Median RSS (MiB) | Mock cost |
| --- | ---: | ---: | ---: | ---: |
| `worker_direct_single_request` | 1 | 0.046 | 207.2 | `$0.000001` |
| `worker_direct_multi_turn` | 2 | 0.081 | 207.5 | `$0.000001` per request |
| `lead_one_worker_multi_turn` | 2 | 0.093 | 207.5 | `$0.000002` |
| `lead_two_workers_multi_turn` | 4 | 0.107 | 207.5 | `$0.000002` per worker (`$0.000004` total) |

Raw repeated samples, including tool resource usage and output file lists, are
in `bench/results/worker_bench.json`.

## Observations

- The worker's fixed working-storage buffers dominate RSS (about 207 MiB per
  worker process). The JSON parser, provider profile/body buffers, history
  output, context-shortening buffers, tool result content, sandbox output, and
  role-policy buffers are all fixed-size GnuCOBOL tables. This is the largest
  resource cost of the experiment and is expected for the current design.
- Adding the second model request and one sandboxed tool call to a direct
  worker costs about 35 ms over the one-request baseline (0.046 s to 0.081 s);
  a COBOL lead adds about 12 ms for orchestration. Two read-only workers
  complete in roughly the time of one.
- The script asserts each sample's exit code, expected request count, states,
  answers, and mock costs before including it in the medians.
- Tool resource usage is recorded from the sandbox (`used` with `user_us`,
  `system_us`, and `peak_rss_bytes` on normal exit) and is visible through the
  production Rust journal reader.
- The two-worker scenario uses read-only workers because production `SUB-02`
  requires a writable subagent to be dispatched alone; the writable path is
  covered by the direct and single-worker scenarios.
- The mock cost is deterministic test accounting only. The experiment makes no
  paid model requests, so real cost is zero.
