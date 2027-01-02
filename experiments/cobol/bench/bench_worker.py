#!/usr/bin/env python3
"""Benchmark the COBOL multi-turn worker against a deterministic loopback mock.

Measures wall time and maximum RSS via /usr/bin/time -l for:
- one COBOL worker running a two-request tool loop directly;
- a COBOL lead orchestrating one COBOL worker through the same tool loop;
- a COBOL lead orchestrating two concurrent COBOL workers.

The mock reports a deterministic $0.000001 per model request so accounting can
be checked alongside timing. No live model or network requests are made.
"""

import json
import os
import re
import shutil
import statistics
import subprocess
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUILD = ROOT / "build"
RESULTS = ROOT / "bench" / "results"
WORKER = BUILD / "worker"
ORCH = BUILD / "orchestrator"
DIFF = ROOT / "diff/target/debug/skein-cobol-diff"

LOCK = threading.Lock()
COUNTS = {}


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def do_POST(self):
        n = int(self.headers.get("Content-Length", "0"))
        body = self.rfile.read(n)
        request = json.loads(body)
        task = next(
            (m.get("content", "") for m in request["messages"] if m.get("role") == "user"),
            "unknown",
        )
        with LOCK:
            index = COUNTS.get(task, 0)
            COUNTS[task] = index + 1
        if index == 0 and not task.startswith("single-"):
            if task.startswith("ro-"):
                command = f"printf 'output-{task}'"
            else:
                command = (
                    f"printf '{task}' > out-{task}.txt && printf 'output-{task}'"
                )
            message = {
                "role": "assistant",
                "content": "",
                "tool_calls": [
                    {
                        "id": f"call_{task}_1",
                        "type": "function",
                        "function": {
                            "name": "exec",
                            "arguments": json.dumps({"command": command}),
                        },
                    }
                ],
            }
        else:
            message = {"role": "assistant", "content": f"done-{task}"}
        reply = json.dumps(
            {
                "model": "mock",
                "provider": "Mock",
                "choices": [{"message": message}],
                "usage": {
                    "prompt_tokens": 5,
                    "completion_tokens": 7,
                    "cost": "0.000001",
                },
            }
        ).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(reply)))
        self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(reply)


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
        [
            "cobc",
            "-x",
            "-fixed",
            "-Wcolumn-overflow",
            "-A",
            "-Wno-deprecated-declarations",
            "-Q",
            "-framework Security -framework CoreFoundation",
            "-o",
            str(WORKER),
            str(ROOT / "src/worker.cob"),
            str(ROOT / "src/provider.cob"),
            str(ROOT / "src/history.cob"),
            str(ROOT / "src/context_usage.cob"),
            str(ROOT / "src/tool.cob"),
            str(ROOT / "src/sandbox.cob"),
            str(ROOT / "src/role_settings.cob"),
            str(ROOT / "src/changes.cob"),
            str(ROOT / "src/lead_policy.cob"),
            str(ROOT / "src/delegate_prepare.cob"),
            str(ROOT / "src/delegate_prompts.c"),
            str(ROOT / "src/result.cob"),
            str(ROOT / "src/role_policy.cob"),
            str(ROOT / "src/role.cob"),
            str(ROOT / "src/config.cob"),
            str(ROOT / "src/role_prompts.c"),
            str(ROOT / "src/journal_write.cob"),
            str(ROOT / "src/journal.cob"),
            str(ROOT / "src/json.cob"),
            str(ROOT / "src/netshim.c"),
            str(ROOT / "src/osshim.c"),
        ],
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
    )
    subprocess.run(
        ["cargo", "build", "--offline"],
        cwd=ROOT / "diff",
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
    )


def parse_time(stderr):
    m = re.search(r"([0-9.]+)\s+real", stderr)
    real = float(m.group(1)) if m else None
    m = re.search(r"(\d+)\s+maximum resident set size", stderr)
    rss = int(m.group(1)) if m else None
    return real, rss


def run_timed(cmd, timeout=30, input_text=None):
    began = time.perf_counter()
    p = subprocess.run(
        ["/usr/bin/time", "-l"] + cmd,
        input=input_text,
        capture_output=True,
        text=True,
        timeout=timeout,
    )
    wall = time.perf_counter() - began
    real, rss = parse_time(p.stderr)
    return {
        "wall_s": wall,
        "time_real_s": real,
        "max_rss_bytes": rss,
        "rc": p.returncode,
        "stdout": p.stdout,
        "stderr": p.stderr,
    }


def make_lead_journal(lead, work, route):
    canonical = str(Path(work).resolve())
    spec = {
        "dir": str(lead),
        "role": "look",
        "folder": canonical,
        "reads": [canonical],
        "writes": [canonical],
        "route_name": route["name"],
        "base_url": route["base_url"],
        "model": route["model"],
        "billing": route["billing"],
        "say": "benchmark",
    }
    path = lead / "lead-spec.json"
    path.write_text(json.dumps(spec))
    p = subprocess.run(
        [str(DIFF), "make-lead", str(path)],
        env=dict(os.environ, HOME=str(lead)),
        capture_output=True, text=True,
    )
    if p.returncode != 0 or not json.loads(p.stdout).get("ok"):
        raise RuntimeError(f"make-lead failed: {p.stdout} {p.stderr}")


def make_fixture(port, tasks):
    lead = Path(tempfile.mkdtemp(prefix="skein-cobol-bench-worker-"))
    work = lead / "work"
    work.mkdir()
    roles = lead / "config" / "roles"
    roles.mkdir(parents=True)
    (roles / "look.json").write_text(
        json.dumps(
            {
                "routes": ["mock"],
                "view": {
                    "read": [str(work)],
                    "write": [str(work)],
                    "timeout_seconds": 5,
                    "max_output_bytes": 65536,
                },
            }
        )
    )
    route = {
        "name": "mock",
        "base_url": f"http://127.0.0.1:{port}/v1",
        "model": "mock",
        "billing": "local",
        "stream": False,
    }
    jobs = [
        {
            "lead": str(lead),
            "pid": 1,
            "role": "look",
            "lead_role": "look",
            "name": task,
            "task": task,
            "given": None,
            "route": route,
            "effort": None,
            "changes": not task.startswith("ro-"),
            "web": False,
            "offers": [],
            "search": False,
            "searches": 0,
            "requests": 10,
            "tool_calls": None,
            "max_concurrency": None,
            "seconds": 60,
            "accept_unknown_cost": False,
            "by_user": True,
            "route_explicit": False,
            "folder": str(work),
            "timeout_ms": 3000,
            "config_dir": str(lead / "config"),
        }
        for task in tasks
    ]
    make_lead_journal(lead, work, route)
    return lead, work, jobs


def main():
    build()
    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    scenarios = {
        "worker_direct_single_request": {
            "tasks": ["single-direct"],
            "lead": False,
            "reps": 5,
        },
        "worker_direct_multi_turn": {"tasks": ["direct"], "lead": False, "reps": 5},
        "lead_one_worker_multi_turn": {"tasks": ["solo"], "lead": True, "reps": 5},
        "lead_two_workers_multi_turn": {
            "tasks": ["ro-alpha", "ro-beta"],
            "lead": True,
            "maxc": 2,
            "reps": 5,
        },
    }
    results = {}
    try:
        for label, spec in scenarios.items():
            samples = []
            for _ in range(spec["reps"]):
                with LOCK:
                    COUNTS.clear()
                lead, work, jobs = make_fixture(port, spec["tasks"])
                try:
                    if spec["lead"]:
                        cfg = {
                            "max_concurrency": spec.get("maxc", 1),
                            "worker": str(WORKER),
                            "jobs": jobs,
                        }
                        cfg_file = lead / "config.json"
                        cfg_file.write_text(json.dumps(cfg))
                        r = run_timed([str(ORCH), str(cfg_file)])
                        if not r["stdout"].strip():
                            raise RuntimeError(
                                f"{label}: orchestrator failed rc={r['rc']} "
                                f"stderr={r['stderr'][:600]!r}"
                            )
                        try:
                            output = json.loads(r["stdout"])
                        except Exception as exc:
                            raise RuntimeError(
                                f"{label}: invalid orchestrator stdout "
                                f"rc={r['rc']} stdout={r['stdout'][:300]!r} "
                                f"stderr={r['stderr'][:300]!r}"
                            ) from exc
                        content = json.loads(output["content"])
                        subagents = content["subagents"]
                        requests = output["requests"]
                        costs = [s["cost"] for s in subagents]
                        answers = [s.get("answer") for s in subagents]
                        states = [s["state"] for s in subagents]
                    else:
                        r = run_timed([str(WORKER)], input_text=json.dumps(jobs[0]))
                        journal = subprocess.run(
                            [str(DIFF), "journal-read", str(lead / "helpers" / spec["tasks"][0])],
                            capture_output=True,
                            text=True,
                            check=True,
                        ).stdout
                        info = json.loads(journal)
                        requests = sum(
                            1
                            for rec in info["records"]
                            if rec["kind"] == "intent"
                            and rec["effect"]["effect"] == "model"
                        )
                        receipts = [
                            rec["outcome"]
                            for rec in info["records"]
                            if rec["kind"] == "receipt"
                            and rec["outcome"]["outcome"] == "model"
                        ]
                        costs = [
                            "${}.{:06d}".format(
                                b["billing"]["cost_picos"] // 1_000_000_000_000,
                                (b["billing"]["cost_picos"] % 1_000_000_000_000)
                                // 1_000_000,
                            )
                            for b in receipts
                        ]
                        answers = [receipts[-1]["text"]]
                        states = [info["ending"]["state"]]
                        if r["rc"] != 0 or r["stdout"].strip() != '{"ok":true}':
                            raise RuntimeError(
                                f"{label}: worker failed rc={r['rc']} "
                                f"stdout={r['stdout'][:200]!r} "
                                f"stderr={r['stderr'][:200]!r}"
                            )
                    if r["rc"] != 0:
                        raise RuntimeError(f"{label}: command failed rc={r['rc']}")
                    single = spec["tasks"] == ["single-direct"]
                    expected_requests = len(spec["tasks"]) if single else 2 * len(spec["tasks"])
                    if spec["lead"]:
                        expected_costs = ["$0.000002"] * len(spec["tasks"])
                    else:
                        expected_costs = (
                            ["$0.000001"] if single else ["$0.000001", "$0.000001"]
                        )
                    expected_answers = [f"done-{t}" for t in spec["tasks"]]
                    if (
                        requests != expected_requests
                        or states != ["finished"] * len(spec["tasks"])
                        or answers != expected_answers
                        or costs != expected_costs
                    ):
                        raise RuntimeError(
                            f"{label}: unexpected result requests={requests} "
                            f"states={states} answers={answers} costs={costs} "
                            f"expected requests={expected_requests} "
                            f"costs={expected_costs} answers={expected_answers}"
                        )
                    tool_used = []
                    for task in spec["tasks"]:
                        journal = subprocess.run(
                            [str(DIFF), "journal-read", str(lead / "helpers" / task)],
                            capture_output=True,
                            text=True,
                            check=True,
                        ).stdout
                        info = json.loads(journal)
                        for rec in info["records"]:
                            if (
                                rec["kind"] == "receipt"
                                and rec["outcome"]["outcome"] == "tool"
                                and rec["outcome"].get("used")
                            ):
                                tool_used.append(rec["outcome"]["used"])
                    samples.append(
                        {
                            "wall_s": r["wall_s"],
                            "time_real_s": r["time_real_s"],
                            "max_rss_bytes": r["max_rss_bytes"],
                            "rc": r["rc"],
                            "requests": requests,
                            "costs": costs,
                            "answers": answers,
                            "states": states,
                            "tool_used": tool_used,
                            "files": sorted(p.name for p in work.iterdir()),
                        }
                    )
                finally:
                    shutil.rmtree(lead, ignore_errors=True)
            results[label] = {
                "samples": samples,
                "median_wall_s": statistics.median(s["wall_s"] for s in samples),
                "median_rss_bytes": statistics.median(
                    s["max_rss_bytes"] for s in samples if s["max_rss_bytes"]
                ),
            }
    finally:
        server.shutdown()
        server.server_close()
    out = {
        "note": "Deterministic loopback mock; mock cost is $0.000001 per request; real network/model cost is $0.",
        "scenarios": results,
    }
    path = RESULTS / "worker_bench.json"
    path.write_text(json.dumps(out, indent=2) + "\n")
    for label, entry in results.items():
        s = entry["samples"][0]
        print(
            f"{label}: median wall {entry['median_wall_s']:.3f}s, "
            f"median RSS {entry['median_rss_bytes'] / (1024 * 1024):.1f} MiB, "
            f"requests {s['requests']}, costs {s['costs']}, states {s['states']}"
        )
    print(f"wrote {path}")


if __name__ == "__main__":
    main()
