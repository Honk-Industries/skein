# Metrics

Measurements are taken on the macOS ARM64 host with the toolchains recorded in
`../DESIGN.md`. Figures that a tool or harness does not report are recorded as
`unavailable`, never as zero.

Method:

- Source lines: `wc -l` over runtime `.sats`, `.dats` and `.m` files.
- Dependency footprint: direct libraries linked by the build commands, plus
  the Homebrew toolchain dependencies (`gmp`, `openjdk`).
- Compilation time: wall-clock time around a clean build of each binary and
  test, measured with `/usr/bin/time -p`.
- Startup latency: wall-clock time for a no-op or `--help` invocation, median
  of repeated runs.
- Peak memory: `/usr/bin/time -l` maximum resident set size for replay and
  rendering runs.
- Replay throughput: records and bytes replayed per second over generated
  journals of increasing size.
- Rendering performance: bytes and rows rendered per second for the text
  operations.
- Model tokens, elapsed time and reported expenditure: recorded from the
  session harness when available; otherwise marked unavailable with the reason.
- Scheme comparison: `scheme/metrics.md` records correctness against Rust and
  Mercury, source lines, execution time, peak memory, implementation elapsed
  time and model expenditure (unavailable when the harness does not report it).
