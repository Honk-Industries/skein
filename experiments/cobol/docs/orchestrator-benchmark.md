# COBOL vs Rust subprocess orchestration benchmark

Reproduce: `cd experiments/cobol && python3 -B bench/bench_orchestrator.py`

Rust measurements use the release build of the differential harness calling the real `skein::subagents::send`. COBOL measurements use `build/orchestrator` built from `src/orchestrator.cob` and its modules. Latency is wall time around the process; RSS is macOS `/usr/bin/time -l` maximum resident set size.

| Scenario | Rust median (s) | COBOL median (s) | Rust RSS (MiB) | COBOL RSS (MiB) |
| --- | ---: | ---: | ---: | ---: |
| basic_2_answer | 0.044 | 0.053 | 3.0 | 65.9 |
| meet_2_concurrent | 0.206 | 0.225 | 3.0 | 65.9 |
| cancel_2_hang | 0.319 | 0.335 | 2.9 | 65.9 |
| flood_200k | — | 0.037 | — | 65.8 |

Raw repeated samples: `bench/results/orchestrator_bench.json`.

The COBOL binary is smaller and has no runtime dependency beyond libcob, but its fixed 4 MiB working-storage buffers and the JSON/result modules make its RSS substantially higher than the release Rust harness for these tiny scenarios. The COBOL orchestration latency is in the same order of magnitude for process spawn and cancellation; the Rust implementation remains the production authority.
