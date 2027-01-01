#!/usr/bin/env python3
"""Comparative benchmark: COBOL subagent orchestrator vs Rust subagents::send.

Runs the same worker scenarios through the Rust differential harness
(simulate-batch / simulate-batch-cancel using the release build) and the
native COBOL orchestrator. Measures wall latency and maximum RSS via
/usr/bin/time -l, records raw samples and writes a markdown summary.
"""

import json
import os
import re
import shutil
import signal
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUILD = ROOT / "build"
RESULTS = ROOT / "bench" / "results"
DIFF = ROOT / "diff/target/release/skein-cobol-diff"
ORCH = BUILD / "orchestrator"


def build():
    BUILD.mkdir(exist_ok=True)
    RESULTS.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        [
            "cobc",
            "-x",
            "-fixed",
            "-Wcolumn-overflow",
            "-o",
            str(ORCH),
            str(ROOT / "src/orchestrator.cob"),
            str(ROOT / "src/result.cob"),
            str(ROOT / "src/journal.cob"),
            str(ROOT / "src/json.cob"),
            str(ROOT / "src/osshim.c"),
        ],
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
    )
    subprocess.run(
        ["cargo", "build", "--offline", "--release"],
        cwd=ROOT / "diff",
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
    )


def full_job(lead, name, task, role="look", seconds=60, max_concurrency=None):
    return {
        "lead": str(lead),
        "pid": 1,
        "role": role,
        "lead_role": role,
        "name": name,
        "task": task,
        "given": None,
        "route": None,
        "effort": None,
        "changes": False,
        "web": False,
        "offers": [],
        "search": False,
        "searches": 0,
        "requests": 10,
        "tool_calls": None,
        "max_concurrency": max_concurrency,
        "seconds": seconds,
        "accept_unknown_cost": False,
        "by_user": True,
        "route_explicit": False,
        "synthetic_direct": True,
    }


def parse_time(stderr):
    m = re.search(r"([0-9.]+)\s+real", stderr)
    real = float(m.group(1)) if m else None
    m = re.search(r"(\d+)\s+maximum resident set size", stderr)
    rss = int(m.group(1)) if m else None
    return real, rss


def run_timed(cmd, timeout=30):
    began = time.perf_counter()
    p = subprocess.run(
        ["/usr/bin/time", "-l"] + cmd,
        capture_output=True,
        text=True,
        timeout=timeout,
    )
    wall = time.perf_counter() - began
    real, rss = parse_time(p.stderr)
    return {"wall_s": wall, "time_real_s": real, "max_rss_bytes": rss, "rc": p.returncode, "stdout": p.stdout, "stderr": p.stderr}


def run_cobol_cancel(cfg, delay=0.3):
    # The shell wrapper sends SIGTERM to the orchestrator; /usr/bin/time -l
    # includes the small shell process in its peak RSS measurement.
    script = (
        f'"{ORCH}" "{cfg}" & pid=$!; sleep {delay}; '
        'kill -TERM $pid; wait $pid'
    )
    began = time.perf_counter()
    p = subprocess.run(
        ["/usr/bin/time", "-l", "/bin/sh", "-c", script],
        capture_output=True,
        text=True,
        timeout=30,
    )
    wall = time.perf_counter() - began
    real, rss = parse_time(p.stderr)
    return {"wall_s": wall, "time_real_s": real, "max_rss_bytes": rss, "rc": p.returncode, "stdout": p.stdout, "stderr": p.stderr}


def main():
    build()
    scenarios = {
        "basic_2_answer": {
            "jobs": [
                {"name": "one", "task": "ANSWER hello"},
                {"name": "two", "task": "ANSWER world"},
            ],
            "maxc": 2,
            "reps": 7,
        },
        "meet_2_concurrent": {
            "jobs": [
                {"name": "one", "task": "MEET 2"},
                {"name": "two", "task": "MEET 2"},
            ],
            "maxc": 2,
            "reps": 5,
        },
        "cancel_2_hang": {
            "jobs": [
                {"name": "one", "task": "HANG"},
                {"name": "two", "task": "HANG"},
            ],
            "maxc": 2,
            "reps": 3,
            "cancel": True,
        },
        "flood_200k": {
            "jobs": [{"name": "flood", "task": "FLOOD"}],
            "maxc": 1,
            "reps": 5,
            "cobol_only": True,
        },
    }
    results = {}
    for label, spec in scenarios.items():
        entry = {"rust": [], "cobol": []}
        for rep in range(spec["reps"]):
            for impl in (["cobol"] if spec.get("cobol_only") else ["rust", "cobol"]):
                lead = Path(tempfile.mkdtemp(prefix="skein-cobol-bench-"))
                try:
                    if impl == "rust":
                        spec_file = lead / "jobs.json"
                        spec_file.write_text(json.dumps(spec["jobs"]))
                        cmd = [
                            str(DIFF),
                            "simulate-batch-cancel" if spec.get("cancel") else "simulate-batch",
                            str(lead),
                            str(spec_file),
                            str(spec["maxc"]),
                        ]
                        if spec.get("cancel"):
                            cmd.append("300")
                        r = run_timed(cmd)
                    else:
                        cfg = {
                            "max_concurrency": spec["maxc"],
                            "worker": str(DIFF),
                            "jobs": [
                                full_job(
                                    lead,
                                    j["name"],
                                    j["task"],
                                    j.get("role", "look"),
                                    j.get("seconds", 60),
                                    j.get("max_concurrency"),
                                )
                                for j in spec["jobs"]
                            ],
                        }
                        cfg_file = lead / "config.json"
                        cfg_file.write_text(json.dumps(cfg))
                        if spec.get("cancel"):
                            r = run_cobol_cancel(cfg_file)
                        else:
                            r = run_timed([str(ORCH), str(cfg_file)])
                    # Keep only measurements in the raw record.
                    results.setdefault(label, entry)[impl].append(
                        {
                            "wall_s": r["wall_s"],
                            "time_real_s": r["time_real_s"],
                            "max_rss_bytes": r["max_rss_bytes"],
                            "rc": r["rc"],
                        }
                    )
                finally:
                    shutil.rmtree(lead, ignore_errors=True)
        for impl in ("rust", "cobol"):
            samples = entry[impl]
            if samples:
                entry[f"{impl}_median_wall_s"] = statistics.median(
                    s["wall_s"] for s in samples
                )
                entry[f"{impl}_median_rss_bytes"] = statistics.median(
                    s["max_rss_bytes"] for s in samples if s["max_rss_bytes"]
                )
    results["environment"] = {
        "machine": os.uname().machine + " " + os.uname().sysname,
        "cobc": subprocess.run(
            ["cobc", "--version"], capture_output=True, text=True
        ).stdout.splitlines()[0],
        "rust": subprocess.run(
            ["cargo", "--version"], capture_output=True, text=True
        ).stdout.strip(),
        "note": "Rust is the release build of experiments/cobol/diff; COBOL is "
        "cobc -x -fixed -Wcolumn-overflow. cancel_2_hang COBOL uses a /bin/sh "
        "wrapper to deliver SIGTERM; flood_200k is COBOL-only because the Rust "
        "subagent path reads stderr after exit and would block on 200 KiB.",
    }
    (RESULTS / "orchestrator_bench.json").write_text(
        json.dumps(results, indent=2) + "\n"
    )
    write_markdown(results)
    print(json.dumps({k: v for k, v in results.items() if k != "environment"}, indent=2))


def write_markdown(results):
    lines = [
        "# COBOL vs Rust subprocess orchestration benchmark",
        "",
        "Reproduce: `cd experiments/cobol && python3 -B bench/bench_orchestrator.py`",
        "",
        "Rust measurements use the release build of the differential harness calling "
        "the real `skein::subagents::send`. COBOL measurements use "
        "`build/orchestrator` built from `src/orchestrator.cob` and its modules. "
        "Latency is wall time around the process; RSS is macOS "
        "`/usr/bin/time -l` maximum resident set size.",
        "",
        "| Scenario | Rust median (s) | COBOL median (s) | Rust RSS (MiB) | COBOL RSS (MiB) |",
        "| --- | ---: | ---: | ---: | ---: |",
    ]
    for label, data in results.items():
        if label == "environment":
            continue
        rw = data.get("rust_median_wall_s")
        cw = data.get("cobol_median_wall_s")
        rr = data.get("rust_median_rss_bytes")
        cr = data.get("cobol_median_rss_bytes")
        fmt = lambda v: "—" if v is None else f"{v:.3f}"
        mib = lambda v: "—" if not v else f"{v / 1048576:.1f}"
        lines.append(
            f"| {label} | {fmt(rw)} | {fmt(cw)} | {mib(rr)} | {mib(cr)} |"
        )
    lines += [
        "",
        "Raw repeated samples: `bench/results/orchestrator_bench.json`.",
        "",
        "The COBOL binary is smaller and has no runtime dependency beyond "
        "libcob, but its fixed 4 MiB working-storage buffers and the JSON/result "
        "modules make its RSS substantially higher than the release Rust "
        "harness for these tiny scenarios. The COBOL orchestration latency is "
        "in the same order of magnitude for process spawn and cancellation; "
        "the Rust implementation remains the production authority.",
    ]
    (ROOT / "docs" / "orchestrator-benchmark.md").write_text("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
