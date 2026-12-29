# Tests

- `make_fixtures.sh OUT RUST_SKEIN` runs the Rust reference binary against
  local mock servers and a dead local port to produce real journal v2 threads:
  `not_sent`, `success` (one completed local reply with usage), and `tool`
  (a model tool call, sandboxed command, and final reply).
- `make_synthetic.sh OUT` builds synthetic journal v2 threads directly from
  JSON payloads: settled/unknown/not-metered costs, missing receipt, not_sent,
  tool changes, ask/answer, invalid state transitions, a torn tail and a
  corrupt frame.
- `make_log.sh` is the shell SHA-256 frame helper used only by the test
  fixture generators. It is not part of the experimental runtime.
- `differential.sh` compares Rust `skein show -j` events with
  `skein-ats journal-stream` plus `skein-mercury events`.

The runtime itself contains no handwritten Rust, C, C++, Python or JavaScript.
