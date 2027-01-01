#!/usr/bin/env python3
"""Benchmark deterministic mock self-hosting workloads in COBOL.

Measures wall time and maximum RSS via /usr/bin/time -l for:
- one writable builder editing, compiling and running a COBOL program;
- a builder followed by a read-only reviewer in a separate batch;
- a builder whose first compilation fails and whose second tool call repairs
  and runs the program;
- a builder followed by two concurrent read-only reviewers.

Every model request goes to a deterministic loopback HTTP mock that reports
$0.000001 per request. Tool calls run inside the COBOL sandbox and invoke the
real cobc compiler and the resulting binary. No live model or network requests
are made.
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
DIFF_DIR = ROOT / "diff"
DIFF = DIFF_DIR / "target/debug/skein-cobol-diff"

MOCK_COST_PER_REQUEST_USD = "0.000001"
REPS = 5

ORCH_SOURCES = [
    "src/orchestrator.cob",
    "src/result.cob",
    "src/journal.cob",
    "src/json.cob",
    "src/osshim.c",
]
WORKER_SOURCES = [
    "src/worker.cob",
    "src/provider.cob",
    "src/history.cob",
    "src/context_usage.cob",
    "src/tool.cob",
    "src/sandbox.cob",
    "src/role_settings.cob",
    "src/changes.cob",
    "src/lead_policy.cob",
    "src/delegate_prepare.cob",
    "src/delegate_prompts.c",
    "src/result.cob",
    "src/role_policy.cob",
    "src/role.cob",
    "src/config.cob",
    "src/role_prompts.c",
    "src/journal_write.cob",
    "src/journal.cob",
    "src/json.cob",
    "src/netshim.c",
    "src/osshim.c",
]

HELLO_OLD = (
    "       IDENTIFICATION DIVISION.\n"
    "       PROGRAM-ID. HELLO.\n"
    "       PROCEDURE DIVISION.\n"
    '           DISPLAY "hello-cobol-old".\n'
    "           STOP RUN.\n"
)
BUILDER_TASK = (
    "Change hello.cob to display hello-cobol-developed, compile it "
    "with cobc, and run the binary"
)
REVIEWER_TASK = (
    "Verify hello.cob contains hello-cobol-developed and report"
)
REVIEWER_A_TASK = (
    "Verify hello.cob contains hello-cobol-developed and report (reviewer A)"
)
REVIEWER_B_TASK = (
    "Verify hello.cob contains hello-cobol-developed and report (reviewer B)"
)
REPAIR_TASK = (
    "Change hello.cob to display hello-cobol-developed; if compilation "
    "fails, fix it, compile with cobc, and run the binary"
)
BUILD_CMD = (
    "sed -i '' 's/hello-cobol-old/hello-cobol-developed/' "
    "hello.cob && cobc -x -fixed -o hello hello.cob && ./hello"
)
REVIEW_CMD = (
    "grep -q 'hello-cobol-developed' hello.cob && "
    "printf 'reviewed-cobol-source'"
)
BROKEN_CMD = (
    "sed -i '' 's/hello-cobol-old/hello-cobol-developed/; "
    "s/PROCEDURE DIVISION/PROCEDURE DIVISON/' hello.cob && "
    "cobc -x -fixed -o hello hello.cob"
)
REPAIR_CMD = (
    "sed -i '' 's/PROCEDURE DIVISON/PROCEDURE DIVISION/' hello.cob && "
    "cobc -x -fixed -o hello hello.cob && ./hello"
)
BUILDER_ANSWER = (
    "builder: hello.cob updated and compiled; ./hello printed "
    "hello-cobol-developed"
)
REPAIR_ANSWER = (
    "builder: hello.cob repaired and compiled; ./hello printed "
    "hello-cobol-developed"
)
REVIEWER_ANSWER = "reviewer: verified hello-cobol-developed in hello.cob"
REVIEWER_A_ANSWER = "reviewer-a: verified hello-cobol-developed in hello.cob"
REVIEWER_B_ANSWER = "reviewer-b: verified hello-cobol-developed in hello.cob"


def build():
    BUILD.mkdir(exist_ok=True)
    RESULTS.mkdir(parents=True, exist_ok=True)

    def run_build(cmd, cwd=None):
        p = subprocess.run(
            cmd, cwd=cwd, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE
        )
        if p.returncode != 0:
            raise RuntimeError(
                f"build failed rc={p.returncode}: {cmd[:2]}: "
                f"{p.stderr.decode('utf-8', 'replace')[:800]}"
            )

    run_build(
        [
            "cobc",
            "-x",
            "-fixed",
            "-Wcolumn-overflow",
            "-o",
            str(ORCH),
        ]
        + [str(ROOT / path) for path in ORCH_SOURCES]
    )
    run_build(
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
        ]
        + [str(ROOT / path) for path in WORKER_SOURCES]
    )
    run_build(["cargo", "build", "--offline"], cwd=DIFF_DIR)


class Script:
    def __init__(self, responses):
        self.responses = list(responses)
        self.count = 0


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    lock = threading.Lock()
    scenario = {}
    seen = []
    errors = []

    @classmethod
    def reset(cls, scripts):
        with cls.lock:
            cls.scenario = {task: Script(specs) for task, specs in scripts.items()}
            cls.seen = []
            cls.errors = []

    @classmethod
    def seen_for(cls, task):
        with cls.lock:
            items = [dict(item) for item in cls.seen if item["task"] == task]
        return sorted(items, key=lambda item: item["turn"])

    @classmethod
    def take_errors(cls):
        with cls.lock:
            return list(cls.errors)

    def log_message(self, *args):
        pass

    def send_json(self, status, obj):
        reply = json.dumps(obj).encode()
        try:
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(reply)))
            self.send_header("Connection", "close")
            self.end_headers()
            self.wfile.write(reply)
        except (BrokenPipeError, ConnectionResetError):
            pass

    def do_POST(self):
        n = int(self.headers.get("Content-Length", "0"))
        body = self.rfile.read(n)
        try:
            request = json.loads(body)
        except Exception:
            request = {}
        task = ""
        messages = request.get("messages", []) if isinstance(request, dict) else []
        if isinstance(messages, list):
            for message in messages:
                if not isinstance(message, dict) or message.get("role") != "user":
                    continue
                content = message.get("content")
                if isinstance(content, str):
                    task = content
                elif isinstance(content, list):
                    parts = [
                        part.get("text", "")
                        for part in content
                        if isinstance(part, dict) and part.get("type") == "text"
                    ]
                    task = "".join(parts)
        with Handler.lock:
            script = Handler.scenario.get(task)
            spec = None
            index = None
            if script is None:
                Handler.errors.append(f"unexpected task {task!r}")
            elif script.count >= len(script.responses):
                index = script.count
                script.count += 1
                Handler.errors.append(f"unexpected request {index} for task {task!r}")
            else:
                index = script.count
                script.count += 1
                spec = script.responses[index]
            Handler.seen.append(
                {
                    "task": task,
                    "turn": index,
                    "text": body.decode("utf-8", "replace"),
                    "request": request,
                }
            )
        if spec is None:
            self.send_json(500, {"error": "unexpected mock request"})
            return
        message = spec["message"]
        reply = {
            "model": "mock",
            "provider": "Mock",
            "choices": [{"message": message}],
            "usage": {
                "prompt_tokens": 5,
                "completion_tokens": 7,
                "cost": MOCK_COST_PER_REQUEST_USD,
            },
        }
        self.send_json(200, reply)


def tool_response(calls):
    tool_calls = []
    for call_id, name, args in calls:
        if not isinstance(args, str):
            args = json.dumps(args, separators=(",", ":"))
        tool_calls.append(
            {
                "id": call_id,
                "type": "function",
                "function": {"name": name, "arguments": args},
            }
        )
    return {
        "message": {
            "role": "assistant",
            "content": "",
            "tool_calls": tool_calls,
        }
    }


def exec_call(call_id, command):
    return (call_id, "exec", json.dumps({"command": command}, separators=(",", ":")))


def final(text):
    return {"message": {"role": "assistant", "content": text}}


def parse_time(stderr):
    m = re.search(r"([0-9.]+)\s+real", stderr)
    real = float(m.group(1)) if m else None
    m = re.search(r"(\d+)\s+maximum resident set size", stderr)
    rss = int(m.group(1)) if m else None
    return real, rss


def run_timed(cmd, timeout=60):
    began = time.perf_counter()
    p = subprocess.run(
        ["/usr/bin/time", "-l"] + cmd,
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


def write_role(config, name, obj):
    roles = config / "roles"
    roles.mkdir(parents=True, exist_ok=True)
    (roles / f"{name}.json").write_text(json.dumps(obj))


def view(read, write=None):
    obj = {
        "read": [str(Path(p).resolve()) for p in read],
        "timeout_seconds": 5,
        "max_output_bytes": 65536,
    }
    if write is not None:
        obj["write"] = [str(Path(p).resolve()) for p in write]
    return obj


def make_lead_journal(lead, work, route):
    canonical = str(Path(work).resolve())
    spec = {
        "dir": str(lead),
        "role": "lead",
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


def make_fixture(port):
    lead = Path(tempfile.mkdtemp(prefix="skein-cobol-selfhost-bench-")).resolve()
    work = (lead / "work").resolve()
    work.mkdir()
    config = (lead / "config").resolve()
    write_role(
        config,
        "lead",
        {
            "routes": ["mock"],
            "auto_delegate": True,
            "delegate_roles": ["builder", "reviewer"],
            "view": view([work], [work]),
        },
    )
    write_role(
        config,
        "builder",
        {"routes": ["mock"], "view": view([work], [work])},
    )
    write_role(
        config,
        "reviewer",
        {"routes": ["mock"], "view": view([work])},
    )
    (work / "hello.cob").write_text(HELLO_OLD)
    route = {
        "name": "mock",
        "base_url": f"http://127.0.0.1:{port}/v1",
        "model": "mock",
        "billing": "local",
        "stream": False,
    }
    make_lead_journal(lead, work, route)
    return lead, work, config, route


def make_job(lead, work, config, route, spec):
    return {
        "lead": str(lead),
        "pid": 1,
        "role": spec["role"],
        "lead_role": "lead",
        "name": spec["name"],
        "task": spec["task"],
        "given": None,
        "route": route,
        "effort": None,
        "changes": spec["changes"],
        "web": False,
        "offers": [],
        "search": False,
        "searches": 0,
        "requests": 10,
        "tool_calls": None,
        "max_concurrency": None,
        "seconds": 60,
        "accept_unknown_cost": False,
        "by_user": False,
        "route_explicit": False,
        "folder": str(work),
        "timeout_ms": 3000,
        "config_dir": str(config),
    }


def rust_read(thread_dir):
    out = subprocess.run(
        [str(DIFF), "journal-read", str(thread_dir)],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    return json.loads(out)


def rust_check(thread_dir):
    out = subprocess.run(
        [str(DIFF), "request-check", str(thread_dir)],
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    return json.loads(out)


def require(cond, message):
    if not cond:
        raise RuntimeError(message)


def mock_cost_for(requests):
    return f"{int(requests) // 1_000_000}.{int(requests) % 1_000_000:06d}"


def cost_to_picos(cost):
    whole, frac = cost.lstrip("$").split(".")
    return int(whole) * 1_000_000_000_000 + int(frac.ljust(6, "0")[:6]) * 1_000_000


SCENARIOS = [
    {
        "label": "single_builder_edit_compile_run",
        "description": (
            "COBOL lead delegates to one writable COBOL builder that edits "
            "hello.cob, compiles it with cobc in the sandbox and runs it "
            "(2 model requests, 1 tool call)."
        ),
        "batches": [
            {
                "name": "builder",
                "max_concurrency": 1,
                "jobs": [
                    {
                        "name": "builder",
                        "role": "builder",
                        "task": BUILDER_TASK,
                        "changes": True,
                    }
                ],
                "scripts": {
                    BUILDER_TASK: [
                        tool_response([exec_call("call_build_1", BUILD_CMD)]),
                        final(BUILDER_ANSWER),
                    ]
                },
                "expected": {
                    "requests": 2,
                    "workers": {
                        "builder": {
                            "role": "builder",
                            "task": BUILDER_TASK,
                            "requests": 2,
                            "tool_exit_codes": [0],
                            "outputs": ["hello-cobol-developed"],
                            "answer": BUILDER_ANSWER,
                        }
                    },
                },
            }
        ],
    },
    {
        "label": "builder_then_reviewer",
        "description": (
            "Writable builder edits, compiles and runs hello.cob (2 requests), "
            "then a separate read-only reviewer verifies the source in a "
            "second batch (2 requests, 1 tool call)."
        ),
        "batches": [
            {
                "name": "builder",
                "max_concurrency": 1,
                "jobs": [
                    {
                        "name": "builder",
                        "role": "builder",
                        "task": BUILDER_TASK,
                        "changes": True,
                    }
                ],
                "scripts": {
                    BUILDER_TASK: [
                        tool_response([exec_call("call_build_1", BUILD_CMD)]),
                        final(BUILDER_ANSWER),
                    ]
                },
                "expected": {
                    "requests": 2,
                    "workers": {
                        "builder": {
                            "role": "builder",
                            "task": BUILDER_TASK,
                            "requests": 2,
                            "tool_exit_codes": [0],
                            "outputs": ["hello-cobol-developed"],
                            "answer": BUILDER_ANSWER,
                        }
                    },
                },
            },
            {
                "name": "reviewer",
                "max_concurrency": 1,
                "jobs": [
                    {
                        "name": "reviewer",
                        "role": "reviewer",
                        "task": REVIEWER_TASK,
                        "changes": False,
                    }
                ],
                "scripts": {
                    REVIEWER_TASK: [
                        tool_response([exec_call("call_review_1", REVIEW_CMD)]),
                        final(REVIEWER_ANSWER),
                    ]
                },
                "expected": {
                    "requests": 2,
                    "workers": {
                        "reviewer": {
                            "role": "reviewer",
                            "task": REVIEWER_TASK,
                            "requests": 2,
                            "tool_exit_codes": [0],
                            "outputs": ["reviewed-cobol-source"],
                            "answer": REVIEWER_ANSWER,
                        }
                    },
                },
            },
        ],
    },
    {
        "label": "builder_failure_and_repair",
        "description": (
            "Writable builder's first compile fails nonzero; its second tool "
            "call repairs the source, compiles and runs it (3 model requests, "
            "2 tool calls)."
        ),
        "batches": [
            {
                "name": "builder",
                "max_concurrency": 1,
                "jobs": [
                    {
                        "name": "builder",
                        "role": "builder",
                        "task": REPAIR_TASK,
                        "changes": True,
                    }
                ],
                "scripts": {
                    REPAIR_TASK: [
                        tool_response([exec_call("call_repair_1", BROKEN_CMD)]),
                        tool_response([exec_call("call_repair_2", REPAIR_CMD)]),
                        final(REPAIR_ANSWER),
                    ]
                },
                "expected": {
                    "requests": 3,
                    "workers": {
                        "builder": {
                            "role": "builder",
                            "task": REPAIR_TASK,
                            "requests": 3,
                            "tool_exit_codes": ["nonzero", 0],
                            "outputs": [None, "hello-cobol-developed"],
                            "answer": REPAIR_ANSWER,
                        }
                    },
                },
            }
        ],
    },
    {
        "label": "builder_then_two_readonly_reviewers",
        "description": (
            "Writable builder edits, compiles and runs hello.cob (2 requests), "
            "then two concurrent read-only reviewers verify the source in one "
            "second batch (4 requests, 2 tool calls)."
        ),
        "batches": [
            {
                "name": "builder",
                "max_concurrency": 1,
                "jobs": [
                    {
                        "name": "builder",
                        "role": "builder",
                        "task": BUILDER_TASK,
                        "changes": True,
                    }
                ],
                "scripts": {
                    BUILDER_TASK: [
                        tool_response([exec_call("call_build_1", BUILD_CMD)]),
                        final(BUILDER_ANSWER),
                    ]
                },
                "expected": {
                    "requests": 2,
                    "workers": {
                        "builder": {
                            "role": "builder",
                            "task": BUILDER_TASK,
                            "requests": 2,
                            "tool_exit_codes": [0],
                            "outputs": ["hello-cobol-developed"],
                            "answer": BUILDER_ANSWER,
                        }
                    },
                },
            },
            {
                "name": "reviewers",
                "max_concurrency": 2,
                "jobs": [
                    {
                        "name": "reviewer_a",
                        "role": "reviewer",
                        "task": REVIEWER_A_TASK,
                        "changes": False,
                    },
                    {
                        "name": "reviewer_b",
                        "role": "reviewer",
                        "task": REVIEWER_B_TASK,
                        "changes": False,
                    },
                ],
                "scripts": {
                    REVIEWER_A_TASK: [
                        tool_response([exec_call("call_review_a_1", REVIEW_CMD)]),
                        final(REVIEWER_A_ANSWER),
                    ],
                    REVIEWER_B_TASK: [
                        tool_response([exec_call("call_review_b_1", REVIEW_CMD)]),
                        final(REVIEWER_B_ANSWER),
                    ],
                },
                "expected": {
                    "requests": 4,
                    "workers": {
                        "reviewer_a": {
                            "role": "reviewer",
                            "task": REVIEWER_A_TASK,
                            "requests": 2,
                            "tool_exit_codes": [0],
                            "outputs": ["reviewed-cobol-source"],
                            "answer": REVIEWER_A_ANSWER,
                        },
                        "reviewer_b": {
                            "role": "reviewer",
                            "task": REVIEWER_B_TASK,
                            "requests": 2,
                            "tool_exit_codes": [0],
                            "outputs": ["reviewed-cobol-source"],
                            "answer": REVIEWER_B_ANSWER,
                        },
                    },
                },
            },
        ],
    },
]


def verify_sample(label, lead, work, batches):
    errors = Handler.take_errors()
    require(not errors, f"{label}: mock errors: {errors}")
    tool_used = []
    tool_exit_codes = []
    for batch in batches:
        for name, expected in batch["expected"]["workers"].items():
            thread_dir = lead / "helpers" / name
            info = rust_read(thread_dir)
            require(info.get("ok"), f"{label}/{name}: journal unreadable: {info}")
            require(
                info.get("tail") == {"kind": "clean"},
                f"{label}/{name}: journal tail {info.get('tail')!r}",
            )
            require(
                info.get("ending")
                == {"state": "finished", "why": None, "by_user": False},
                f"{label}/{name}: ending {info.get('ending')!r}",
            )
            model_receipts = [
                rec["outcome"]
                for rec in info["records"]
                if rec["kind"] == "receipt"
                and rec["outcome"]["outcome"] == "model"
            ]
            tool_receipts = [
                rec["outcome"]
                for rec in info["records"]
                if rec["kind"] == "receipt"
                and rec["outcome"]["outcome"] == "tool"
            ]
            require(
                len(model_receipts) == expected["requests"],
                f"{label}/{name}: journal model receipts "
                f"{len(model_receipts)} != {expected['requests']}",
            )
            require(
                len(tool_receipts) == len(expected["tool_exit_codes"]),
                f"{label}/{name}: journal tool receipts "
                f"{len(tool_receipts)} != {len(expected['tool_exit_codes'])}",
            )
            for receipt in model_receipts:
                require(
                    receipt["billing"]
                    == {"status": "settled", "cost_picos": 1_000_000},
                    f"{label}/{name}: billing {receipt['billing']!r}",
                )
            for receipt, expected_rc, expected_output in zip(
                tool_receipts,
                expected["tool_exit_codes"],
                expected["outputs"],
            ):
                require(receipt["ran"], f"{label}/{name}: tool not run: {receipt}")
                require(
                    receipt["error"] is None,
                    f"{label}/{name}: tool error: {receipt['error']}",
                )
                content = json.loads(receipt["content"])
                actual_rc = content["exit_code"]
                if expected_rc == "nonzero":
                    require(
                        actual_rc != 0,
                        f"{label}/{name}: expected nonzero exit, got {actual_rc}",
                    )
                else:
                    require(
                        actual_rc == expected_rc,
                        f"{label}/{name}: exit_code {actual_rc} != {expected_rc}",
                    )
                if expected_output is not None:
                    require(
                        expected_output in content.get("output", ""),
                        f"{label}/{name}: output {content.get('output')!r} "
                        f"missing {expected_output!r}",
                    )
                used = receipt.get("used")
                require(
                    isinstance(used, dict),
                    f"{label}/{name}: missing tool resource usage",
                )
                for key in ("user_us", "system_us", "peak_rss_bytes"):
                    require(
                        key in used and isinstance(used[key], int) and used[key] >= 0,
                        f"{label}/{name}: bad tool usage {key}: {used}",
                    )
                tool_used.append(
                    {
                        "worker": name,
                        "exit_code": actual_rc,
                        "user_us": used["user_us"],
                        "system_us": used["system_us"],
                        "peak_rss_bytes": used["peak_rss_bytes"],
                    }
                )
                tool_exit_codes.append(actual_rc)

            checked = rust_check(thread_dir)
            require(
                checked.get("ok"),
                f"{label}/{name}: request-check failed: {checked}",
            )
            require(
                len(checked["checks"]) == expected["requests"],
                f"{label}/{name}: request-check count "
                f"{len(checked['checks'])} != {expected['requests']}",
            )
            for entry in checked["checks"]:
                require(
                    entry["matches"]
                    and entry["computed_sha256"] == entry["recorded_sha256"],
                    f"{label}/{name}: request hash mismatch: {entry}",
                )
            seen = Handler.seen_for(expected["task"])
            require(
                len(seen) == expected["requests"],
                f"{label}/{name}: mock saw {len(seen)} requests, "
                f"expected {expected['requests']}",
            )
            require(
                len(checked["checks"]) == len(seen),
                f"{label}/{name}: request-check/mock count mismatch",
            )
            for check, request in zip(checked["checks"], seen):
                require(
                    request["text"] == check["body"],
                    f"{label}/{name}: mock body differs from journal request",
                )

    source = (work / "hello.cob").read_text()
    require(
        "hello-cobol-developed" in source,
        f"{label}: hello.cob was not updated",
    )
    hello_bin = work / "hello"
    require(hello_bin.is_file(), f"{label}: compiled binary hello missing")
    ran = subprocess.run(
        [str(hello_bin)], capture_output=True, text=True, timeout=5
    )
    require(
        ran.returncode == 0 and ran.stdout.strip() == "hello-cobol-developed",
        f"{label}: binary output rc={ran.returncode} "
        f"stdout={ran.stdout!r} stderr={ran.stderr!r}",
    )
    return tool_used, tool_exit_codes


def run_scenario(label, spec, port):
    samples = []
    for _ in range(REPS):
        scripts = {}
        for batch in spec["batches"]:
            scripts.update(batch["scripts"])
        Handler.reset(scripts)
        lead, work, config, route = make_fixture(port)
        try:
            subagents = {}
            batch_walls = {}
            batch_time_real = 0.0
            batch_rss = []
            batch_records = []
            sample_began = time.perf_counter()
            for batch in spec["batches"]:
                jobs = [
                    make_job(lead, work, config, route, job_spec)
                    for job_spec in batch["jobs"]
                ]
                cfg = {
                    "max_concurrency": batch["max_concurrency"],
                    "worker": str(WORKER),
                    "jobs": jobs,
                }
                cfg_file = lead / "config.json"
                cfg_file.write_text(json.dumps(cfg))
                r = run_timed([str(ORCH), str(cfg_file)])
                batch_walls[batch["name"]] = r["wall_s"]
                if r["time_real_s"] is not None:
                    batch_time_real += r["time_real_s"]
                if r["max_rss_bytes"] is not None:
                    batch_rss.append(r["max_rss_bytes"])
                require(
                    r["rc"] == 0,
                    f"{label}/{batch['name']}: orchestrator rc={r['rc']} "
                    f"stderr={r['stderr'][:600]!r}",
                )
                require(
                    r["stdout"].strip() != "",
                    f"{label}/{batch['name']}: empty orchestrator stdout "
                    f"stderr={r['stderr'][:600]!r}",
                )
                try:
                    output = json.loads(r["stdout"])
                except Exception as exc:
                    raise RuntimeError(
                        f"{label}/{batch['name']}: invalid orchestrator stdout "
                        f"{r['stdout'][:300]!r} stderr={r['stderr'][:300]!r}"
                    ) from exc
                require(
                    output.get("ran") is True and output.get("error") is None,
                    f"{label}/{batch['name']}: orchestrator error: {output}",
                )
                require(
                    output.get("requests") == batch["expected"]["requests"],
                    f"{label}/{batch['name']}: orchestrator requests "
                    f"{output.get('requests')} != {batch['expected']['requests']}",
                )
                content = json.loads(output["content"])
                sub_list = content["subagents"]
                by_name = {sub["name"]: sub for sub in sub_list}
                require(
                    set(by_name) == set(batch["expected"]["workers"]),
                    f"{label}/{batch['name']}: subagents {sorted(by_name)} "
                    f"!= {sorted(batch['expected']['workers'])}",
                )
                for name, expected in batch["expected"]["workers"].items():
                    sub = by_name[name]
                    expected_cost = "$" + mock_cost_for(expected["requests"])
                    require(
                        sub["role"] == expected["role"],
                        f"{label}/{name}: role {sub['role']!r}",
                    )
                    require(
                        sub["model"] == "mock",
                        f"{label}/{name}: model {sub['model']!r}",
                    )
                    require(
                        sub["state"] == "finished",
                        f"{label}/{name}: state {sub['state']!r}",
                    )
                    require(
                        sub["answer"] == expected["answer"],
                        f"{label}/{name}: answer {sub['answer']!r}",
                    )
                    require(
                        sub["requests"] == expected["requests"],
                        f"{label}/{name}: requests {sub['requests']}",
                    )
                    require(
                        sub["cost"] == expected_cost,
                        f"{label}/{name}: cost {sub['cost']!r} "
                        f"!= {expected_cost!r}",
                    )
                    subagents[name] = sub
                batch_records.append(
                    {
                        "name": batch["name"],
                        "wall_s": r["wall_s"],
                        "time_real_s": r["time_real_s"],
                        "max_rss_bytes": r["max_rss_bytes"],
                        "requests": output["requests"],
                    }
                )
            wall = time.perf_counter() - sample_began
            tool_used, tool_exit_codes = verify_sample(
                label, lead, work, spec["batches"]
            )
            total_requests = sum(
                batch["expected"]["requests"] for batch in spec["batches"]
            )
            require(
                sum(sub["requests"] for sub in subagents.values()) == total_requests,
                f"{label}: subagent request sum mismatch",
            )
            total_cost = "$" + mock_cost_for(total_requests)
            require(
                sum(cost_to_picos(sub["cost"]) for sub in subagents.values())
                == cost_to_picos(total_cost),
                f"{label}: cost sum mismatch",
            )
            samples.append(
                {
                    "wall_s": wall,
                    "time_real_s": batch_time_real,
                    "max_rss_bytes": max(batch_rss) if batch_rss else None,
                    "rc": 0,
                    "batches": batch_records,
                    "requests": total_requests,
                    "tool_calls": len(tool_exit_codes),
                    "mock_cost_usd": total_cost[1:],
                    "real_paid_cost_usd": "0",
                    "costs": {name: sub["cost"] for name, sub in subagents.items()},
                    "answers": {name: sub["answer"] for name, sub in subagents.items()},
                    "states": {name: sub["state"] for name, sub in subagents.items()},
                    "tool_exit_codes": tool_exit_codes,
                    "tool_used": tool_used,
                    "journal_reads_ok": len(subagents),
                    "request_checks_ok": total_requests,
                    "binary_stdout": "hello-cobol-developed",
                    "files": sorted(p.name for p in work.iterdir()),
                }
            )
        finally:
            shutil.rmtree(lead, ignore_errors=True)
    total_requests = sum(batch["expected"]["requests"] for batch in spec["batches"])
    total_tool_calls = sum(
        len(worker["tool_exit_codes"])
        for batch in spec["batches"]
        for worker in batch["expected"]["workers"].values()
    )
    return {
        "description": spec["description"],
        "repetitions": REPS,
        "requests_per_sample": total_requests,
        "tool_calls_per_sample": total_tool_calls,
        "mock_cost_per_sample_usd": mock_cost_for(total_requests),
        "real_paid_cost_per_sample_usd": "0",
        "samples": samples,
        "median_wall_s": statistics.median(s["wall_s"] for s in samples),
        "median_rss_bytes": statistics.median(
            s["max_rss_bytes"] for s in samples if s["max_rss_bytes"]
        ),
    }


def main():
    build()
    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    results = {}
    try:
        for spec in SCENARIOS:
            results[spec["label"]] = run_scenario(spec["label"], spec, port)
    finally:
        server.shutdown()
        server.server_close()
    out = {
        "note": (
            "Deterministic loopback mock; mock cost is $0.000001 per request; "
            "real network/model cost is $0. Wall time covers the orchestrator "
            "batches of each sample; max RSS is macOS /usr/bin/time -l maximum "
            "resident set size (max across the process and waited-for "
            "children, taking the per-batch maximum for multi-batch samples)."
        ),
        "repetitions": REPS,
        "scenarios": results,
    }
    path = RESULTS / "self_hosting_bench.json"
    path.write_text(json.dumps(out, indent=2) + "\n")
    print(
        f"{'Scenario':<42} {'Req':>4} {'Tool':>4} "
        f"{'Median wall (s)':>15} {'Median RSS (MiB)':>17} {'Mock cost':>12}"
    )
    for label, entry in results.items():
        print(
            f"{label:<42} {entry['requests_per_sample']:>4} "
            f"{entry['tool_calls_per_sample']:>4} "
            f"{entry['median_wall_s']:>15.3f} "
            f"{entry['median_rss_bytes'] / (1024 * 1024):>17.1f} "
            f"{'$' + entry['mock_cost_per_sample_usd']:>12}"
        )
    print(f"wrote {path}")


if __name__ == "__main__":
    main()
