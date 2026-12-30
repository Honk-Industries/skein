# Native COBOL SHA-256 vs OpenSSL

Bounded comparative benchmark of the native COBOL SHA-256 implementation at
commit `1cfa713` (`src/sha256.cob`) against the host OpenSSL CLI on the same
Apple-silicon machine. This is a comparative research experiment only. The
journal integration uses the verified CommonCrypto baseline in `src/osshim.c`.

## Reproduction

```sh
cd experiments/cobol
python3 -B bench/bench_sha256.py
```

The script builds `build/sha_probe` and the read-only baseline
`build/sha_baseline`, uses deterministic inputs, verifies every digest against
both OpenSSL and Python `hashlib`, caps message sizes and repetitions, records
raw samples in `bench/results/sha256_bench.json`, and writes the graph
`bench/results/sha256_bench.svg`.

## Environment

- Machine: arm64 Darwin (Apple silicon)
- COBOL: `cobc (GnuCOBOL) 3.2.0`, fixed format, `cobc -x -fixed -Wcolumn-overflow`
- C compiler: Apple clang 21.0.0
- OpenSSL: `OpenSSL 4.1.1 1 Dec 2026 (Library: OpenSSL 4.1.1 1 Dec 2026)`
- Python: 3.15.3 (hashlib differential check)

## Results

Medians in seconds. `hash_only` subtracts the COBOL read-only baseline from
end-to-end COBOL latency. OpenSSL latency includes its process startup and
file read, so its small-input figures are dominated by fixed overhead.

| Size (bytes) | COBOL end-to-end | COBOL baseline | COBOL hash-only | OpenSSL | COBOL hash-only MB/s | OpenSSL end-to-end MB/s |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 0.008575 | 0.004663 | 0.003912 | 0.004388 | — | — |
| 64 | 0.011053 | 0.004728 | 0.006326 | 0.004418 | 0.010 | 0.014 |
| 1024 | 0.054033 | 0.004982 | 0.049051 | 0.004398 | 0.021 | 0.233 |
| 4096 | 0.186251 | 0.004924 | 0.181327 | 0.004371 | 0.023 | 0.937 |
| 16384 | 0.720121 | 0.005026 | 0.715095 | 0.004505 | 0.023 | 3.637 |
| 65536 | 2.768158 | 0.005066 | 2.763093 | 0.004705 | 0.024 | 13.929 |
| 131072 | 5.631548 | 0.005950 | 5.625598 | 0.004789 | 0.023 | 27.370 |

Slope estimate from 65,536 to 131,072 bytes (separates fixed process/file
overhead from per-byte hashing):

- COBOL: `4.368e-5 s/byte`, about **0.023 MB/s** (~23 KB/s)
- OpenSSL: `1.28e-9 s/byte`, about **780 MB/s**

The COBOL implementation is roughly 34,000 times slower per byte on this
workload. It is still useful as a verified, dependency-free research artifact:
it passes NIST FIPS 180-4 vectors, block-padding boundaries, and OpenSSL
differential checks, and it demonstrates that the COBOL code is not the
orchestration bottleneck when orchestration uses the library digest. The
graph is in `bench/results/sha256_bench.svg`; raw samples are in
`bench/results/sha256_bench.json`.

The bottleneck is the native COBOL bitwise implementation: each 32-bit AND is
computed through eight nibble table lookups with `DIVIDE`/`FUNCTION MOD`
arithmetic, and each compression block performs many such operations. No
attempt was made to optimize beyond the verified implementation because the
orchestration path uses the CommonCrypto library digest.
