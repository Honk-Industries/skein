#!/usr/bin/env python3
"""Reproducible benchmark: native COBOL SHA-256 vs OpenSSL.

Builds the native COBOL SHA-256 probe from commit 1cfa713 (src/sha256.cob)
and a no-hash COBOL baseline probe, then measures end-to-end process
latency for deterministic inputs. Every digest is checked against OpenSSL
and Python hashlib. Raw samples and an SVG graph are written under
bench/results/.

Compiler: cobc 3.2.0 (GnuCOBOL), fixed format, Apple clang 21.0.0.
The generated C is compiled by cobc's default driver settings. No source
changes were made to src/sha256.cob after commit 1cfa713.
"""

import hashlib
import json
import os
import shutil
import statistics
import subprocess
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUILD = ROOT / "build"
BENCH = ROOT / "bench"
RESULTS = BENCH / "results"
SHA_PROBE = BUILD / "sha_probe"
BASE_PROBE = BUILD / "sha_baseline"

SIZES = [0, 64, 1024, 4096, 16384, 65536, 131072]
REPS = {0: 7, 64: 7, 1024: 7, 4096: 5, 16384: 5, 65536: 3, 131072: 2}
TIMEOUT_S = 60


def build():
    BUILD.mkdir(exist_ok=True)
    RESULTS.mkdir(parents=True, exist_ok=True)
    for out, sources in [
        (SHA_PROBE, ["tests/sha_probe.cob", "src/sha256.cob", "src/osshim.c"]),
        (BASE_PROBE, ["bench/sha_baseline.cob", "src/osshim.c"]),
    ]:
        subprocess.run(
            ["cobc", "-x", "-fixed", "-Wcolumn-overflow", "-o", str(out)]
            + [str(ROOT / s) for s in sources],
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
        )


def deterministic(size):
    # Fixed byte pattern, independent of RNG and platform.
    return bytes((i * 131 + 17) % 256 for i in range(size))


def timed(cmd, timeout=TIMEOUT_S):
    began = time.perf_counter()
    out = subprocess.run(cmd, capture_output=True, text=True, timeout=timeout)
    elapsed = time.perf_counter() - began
    return elapsed, out


def openssl_digest(path):
    out = subprocess.run(
        ["openssl", "dgst", "-sha256", str(path)],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    return out.strip().split()[-1]


def main():
    build()
    rows = []
    for size in SIZES:
        data = deterministic(size)
        path = Path(BENCH) / f".input-{size}.bin"
        path.write_bytes(data)
        expected = hashlib.sha256(data).hexdigest()
        openssl_expected = openssl_digest(path)
        if openssl_expected != expected:
            raise SystemExit(f"OpenSSL/hashlib mismatch at {size}")
        samples = {"cobol_sha": [], "cobol_baseline": [], "openssl": []}
        # Warm up once, then record repeated samples.
        timed([str(SHA_PROBE), str(path)])
        for _ in range(REPS[size]):
            t, out = timed([str(SHA_PROBE), str(path)])
            digest = out.stdout.strip()
            if digest != expected:
                raise SystemExit(
                    f"COBOL digest mismatch at {size}: {digest} != {expected}"
                )
            samples["cobol_sha"].append(t)
        for _ in range(REPS[size]):
            t, _ = timed([str(BASE_PROBE), str(path)])
            samples["cobol_baseline"].append(t)
        for _ in range(REPS[size]):
            t, out = timed(["openssl", "dgst", "-sha256", str(path)])
            digest = out.stdout.strip().split()[-1]
            if digest != expected:
                raise SystemExit(f"OpenSSL digest mismatch at {size}")
            samples["openssl"].append(t)
        path.unlink()
        med = {k: statistics.median(v) for k, v in samples.items()}
        cobol_hash_only = max(0.0, med["cobol_sha"] - med["cobol_baseline"])
        rows.append(
            {
                "size": size,
                "digest": expected,
                "reps": REPS[size],
                "samples_s": samples,
                "median_s": med,
                "cobol_hash_only_s": cobol_hash_only,
                "cobol_end_to_end_MBps": (size / med["cobol_sha"] / 1e6)
                if med["cobol_sha"] > 0
                else None,
                "cobol_hash_only_MBps": (size / cobol_hash_only / 1e6)
                if cobol_hash_only > 0
                else None,
                "openssl_MBps": (size / med["openssl"] / 1e6)
                if med["openssl"] > 0
                else None,
            }
        )
        print(
            f"size={size:7d}  cobol_e2e={med['cobol_sha']:.6f}s  "
            f"baseline={med['cobol_baseline']:.6f}s  "
            f"hash_only={cobol_hash_only:.6f}s  "
            f"openssl={med['openssl']:.6f}s"
        )

    # Slope estimate from the two largest sizes separates per-byte work from
    # fixed process startup / file I/O overhead.
    a = next(r for r in rows if r["size"] == 65536)
    b = next(r for r in rows if r["size"] == 131072)
    delta = b["size"] - a["size"]
    cobol_slope = (b["median_s"]["cobol_sha"] - a["median_s"]["cobol_sha"]) / delta
    openssl_slope = (b["median_s"]["openssl"] - a["median_s"]["openssl"]) / delta
    summary = {
        "machine": {
            "platform": os.uname().machine + " " + os.uname().sysname,
            "cobc": subprocess.run(
                ["cobc", "--version"], capture_output=True, text=True
            ).stdout.splitlines()[0],
            "openssl": subprocess.run(
                ["openssl", "version"], capture_output=True, text=True
            ).stdout.strip(),
            "clang": subprocess.run(
                ["clang", "--version"], capture_output=True, text=True
            ).stdout.splitlines()[0],
            "python": subprocess.run(
                ["python3", "--version"], capture_output=True, text=True
            ).stdout.strip(),
            "build": "cobc -x -fixed -Wcolumn-overflow -o build/sha_probe "
            "tests/sha_probe.cob src/sha256.cob src/osshim.c",
        },
        "sizes": SIZES,
        "reps": REPS,
        "timeout_s": TIMEOUT_S,
        "rows": rows,
        "slope_65536_to_131072_s_per_byte": {
            "cobol": cobol_slope,
            "openssl": openssl_slope,
            "cobol_MBps": 1e6 / cobol_slope if cobol_slope > 0 else None,
            "openssl_MBps": 1e6 / openssl_slope if openssl_slope > 0 else None,
        },
    }
    (RESULTS / "sha256_bench.json").write_text(json.dumps(summary, indent=2) + "\n")
    write_svg(rows, summary)
    print("wrote", RESULTS / "sha256_bench.json")
    print("wrote", RESULTS / "sha256_bench.svg")


def write_svg(rows, summary):
    # Pure-stdlib SVG graph, log-log latency vs message size.
    W, H = 760, 460
    L, R, T, B = 80, 30, 30, 60
    pw, ph = W - L - R, H - T - B
    xs = [r["size"] for r in rows]
    ys = []
    for r in rows:
        ys += [
            r["median_s"]["cobol_sha"],
            r["median_s"]["cobol_baseline"],
            r["median_s"]["openssl"],
        ]
    ys = [max(v, 1e-6) for v in ys]
    import math

    def lx(v):
        return L + (math.log10(v + 1) - math.log10(1)) / (
            math.log10(max(xs) + 1) - math.log10(1)
        ) * pw

    def ly(v):
        lo, hi = math.log10(min(ys)), math.log10(max(ys))
        return T + ph - (math.log10(v) - lo) / (hi - lo) * ph

    series = [
        ("COBOL SHA-256 end-to-end", "cobol_sha", "#c0392b"),
        ("COBOL baseline (read only)", "cobol_baseline", "#7f8c8d"),
        ("OpenSSL dgst -sha256", "openssl", "#2471a3"),
    ]
    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" '
        f'viewBox="0 0 {W} {H}">',
        '<rect width="100%" height="100%" fill="white"/>',
        f'<text x="{L}" y="20" font-family="sans-serif" font-size="14">'
        "SHA-256 latency vs message size (log-log, medians; same machine)</text>",
    ]
    for i in range(5):
        frac = i / 4
        y = T + ph * (1 - frac)
        parts.append(
            f'<line x1="{L}" y1="{y:.1f}" x2="{L+pw}" y2="{y:.1f}" '
            'stroke="#eeeeee"/>'
        )
    for label, key, color in series:
        pts = " ".join(
            f"{lx(r['size']):.1f},{ly(max(r['median_s'][key],1e-6)):.1f}"
            for r in rows
        )
        parts.append(
            f'<polyline fill="none" stroke="{color}" stroke-width="2" points="{pts}"/>'
        )
        for r in rows:
            parts.append(
                f'<circle cx="{lx(r["size"]):.1f}" '
                f'cy="{ly(max(r["median_s"][key],1e-6)):.1f}" r="3" fill="{color}"/>'
            )
    for i, r in enumerate(rows):
        x = lx(r["size"])
        parts.append(
            f'<text x="{x:.1f}" y="{T+ph+20}" text-anchor="middle" '
            f'font-family="sans-serif" font-size="10">{r["size"]}</text>'
        )
    parts.append(
        f'<text x="{L+pw/2}" y="{H-15}" text-anchor="middle" '
        'font-family="sans-serif" font-size="11">message size (bytes)</text>'
    )
    parts.append(
        f'<text x="18" y="{T+ph/2}" text-anchor="middle" '
        'transform="rotate(-90 18 ' + str(T + ph / 2) + ')" '
        'font-family="sans-serif" font-size="11">median latency (s)</text>'
    )
    for i, (label, key, color) in enumerate(series):
        parts.append(
            f'<rect x="{L+10}" y="{T+10+i*18}" width="10" height="10" fill="{color}"/>'
        )
        parts.append(
            f'<text x="{L+26}" y="{T+19+i*18}" font-family="sans-serif" '
            f'font-size="11">{label}</text>'
        )
    parts.append("</svg>")
    (RESULTS / "sha256_bench.svg").write_text("\n".join(parts) + "\n")


if __name__ == "__main__":
    main()
