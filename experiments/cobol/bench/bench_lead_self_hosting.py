#!/usr/bin/env python3
"""Benchmark genuine COBOL lead-loop mock self-hosting workloads.

Measures wall time and maximum RSS via /usr/bin/time -l for:
- a COBOL lead model turn that delegates one writable builder to edit,
  compile, and run a COBOL program, then finishes;
- a COBOL lead model turn that delegates a writable builder, then two
  concurrent read-only reviewers, then finishes.

Every model request goes to a deterministic loopback HTTP mock that reports
$0.000001 per request. Tool calls run inside the COBOL sandbox and invoke the
real cobc compiler and the resulting binary. No live model or network requests
are made.
"""

import json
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

REPS = 5
MOCK_COST_PER_REQUEST_USD = "0.000001"
ANSWER_NOW = (
    "[from Skein, not from the user: this turn has reached its request or "
    "time limit; no further tool calls will run. Provide your final answer "
    "now based on the evidence gathered, and state what remains unverified "
    "or incomplete.]"
)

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
LEAD_TASK = "Lead self-hosting build and review task"
BUILDER_TASK = "Update hello.cob, compile it, and run the binary"
REVIEW_A_TASK = "Review hello.cob source for the expected text"
REVIEW_B_TASK = "Run hello and verify the expected output"
BUILD_CMD = (
    "sed -i '' 's/hello-cobol-old/hello-cobol-developed/' "
    "hello.cob && cobc -x -fixed -o hello hello.cob && ./hello"
)
REVIEW_A_CMD = (
    "grep -q 'hello-cobol-developed' hello.cob && "
    "printf 'review-a-source-ok'"
)
REVIEW_B_CMD = (
    "./hello | grep -q 'hello-cobol-developed' && "
    "printf 'review-b-binary-ok'"
)
BUILDER_ANSWER = (
    "builder: hello.cob updated and ./hello printed hello-cobol-developed"
)
REVIEW_A_ANSWER = "review-a: source verified"
REVIEW_B_ANSWER = "review-b: binary verified"
LEAD_FINAL = (
    "lead: builder compiled hello and both reviewers confirmed "
    "hello-cobol-developed"
)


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
        ["cobc", "-x", "-fixed", "-Wcolumn-overflow", "-o", str(ORCH)]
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
            cls.scenario = {
                task: Script(specs) for task, specs in scripts.items()
            }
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
        messages = (
            request.get("messages", []) if isinstance(request, dict) else []
        )
        if isinstance(messages, list):
            for message in messages:
                if not isinstance(message, dict):
                    continue
                if message.get("role") != "user":
                    continue
                content = message.get("content")
                if isinstance(content, str):
                    if content.endswith("\n\n" + ANSWER_NOW):
                        content = content[: -(len(ANSWER_NOW) + 2)]
                    if content == ANSWER_NOW:
                        continue
                    task = content
        with Handler.lock:
            script = Handler.scenario.get(task)
            spec = None
            index = None
            if script is None:
                Handler.errors.append(f"unexpected task {task!r}")
            elif script.count >= len(script.responses):
                index = script.count
                script.count += 1
                Handler.errors.append(
                    f"unexpected request {index} for task {task!r}"
                )
            else:
                index = script.count
                script.count += 1
                spec = script.responses[index]
            Handler.seen.append(
                {
                    "task": task,
                    "turn": index,
                    "raw": body,
                    "text": body.decode("utf-8", "replace"),
                    "request": request,
                }
            )
        if spec is None:
            self.send_json(500, {"error": "unexpected mock request"})
            return
        message = spec["message"]
        usage = {"prompt_tokens": 5, "completion_tokens": 7}
        if "cost" not in spec:
            usage["cost"] = MOCK_COST_PER_REQUEST_USD
        elif spec["cost"] is not None:
            usage["cost"] = spec["cost"]
        self.send_json(
            200,
            {
                "model": "mock",
                "provider": "Mock",
                "choices": [{"message": message}],
                "usage": usage,
            },
        )


def final(text, cost=MOCK_COST_PER_REQUEST_USD):
    return {
        "message": {"role": "assistant", "content": text},
        "cost": cost,
    }


def tool_response(calls, cost=MOCK_COST_PER_REQUEST_USD):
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
        },
        "cost": cost,
    }


def exec_call(call_id, command):
    return (
        call_id,
        "exec",
        json.dumps({"command": command}, separators=(",", ":")),
    )


def delegate_call(call_id, subagents):
    return (
        call_id,
        "delegate",
        json.dumps({"subagents": subagents}, separators=(",", ":")),
    )


def parse_time(stderr):
    m = re.search(r"([0-9.]+)\s+real", stderr)
    real = float(m.group(1)) if m else None
    m = re.search(r"(\d+)\s+maximum resident set size", stderr)
    rss = int(m.group(1)) if m else None
    return real, rss


def run_timed(cmd, timeout=60, input_text=None):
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


def write_role(config, name, obj):
    roles = config / "roles"
    roles.mkdir(parents=True, exist_ok=True)
    (roles / f"{name}.json").write_text(json.dumps(obj))


def view(read, write=None):
    obj = {
        "read": [str(Path(p).resolve()) for p in read],
        "timeout_seconds": 10,
        "max_output_bytes": 65536,
    }
    if write is not None:
        obj["write"] = [str(Path(p).resolve()) for p in write]
    return obj


def make_fixture(port):
    lead = Path(
        tempfile.mkdtemp(prefix="skein-cobol-lead-selfhost-")
    ).resolve()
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
            "limits": {
                "max_requests": 8,
                "max_tool_calls": 6,
                "max_wall_seconds": 60,
                "max_subagent_requests": 8,
            },
        },
    )
    write_role(
        config,
        "builder",
        {
            "routes": ["mock"],
            "view": view([work], [work]),
            "limits": {
                "max_requests": 5,
                "max_tool_calls": 4,
                "max_wall_seconds": 30,
            },
        },
    )
    write_role(
        config,
        "reviewer",
        {
            "routes": ["mock"],
            "view": view([work], []),
            "limits": {
                "max_requests": 5,
                "max_tool_calls": 4,
                "max_wall_seconds": 30,
            },
        },
    )
    routes = config / "routes"
    routes.mkdir(parents=True, exist_ok=True)
    (routes / "mock.json").write_text(
        json.dumps(
            {
                "base_url": f"http://127.0.0.1:{port}/v1",
                "model": "mock",
                "billing": "local",
            }
        )
    )
    (work / "hello.cob").write_text(HELLO_OLD)
    return lead, work, config


def make_lead_job(lead, work, config, task):
    return {
        "lead_mode": True,
        "lead": str(lead),
        "task": task,
        "role": "lead",
        "config_dir": str(config),
        "here": str(work),
        "route_name": "mock",
        "worker": str(WORKER),
        "orchestrator": str(ORCH),
        "pid": 1,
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


SCENARIOS = [
    {
        "label": "lead_delegate_builder_compile_run",
        "description": (
            "COBOL lead model loop delegates one writable COBOL builder that "
            "edits hello.cob, compiles it with cobc and runs it, then the lead "
            "consumes the result and answers (4 requests, 1 tool call)."
        ),
        "scripts": {
            LEAD_TASK: [
                tool_response(
                    [
                        delegate_call(
                            "call_build",
                            [
                                {
                                    "name": "builder",
                                    "task": BUILDER_TASK,
                                    "role": "builder",
                                    "model": "mock",
                                    "changes": True,
                                }
                            ],
                        )
                    ]
                ),
                final(LEAD_FINAL),
            ],
            BUILDER_TASK: [
                tool_response([exec_call("call_build_1", BUILD_CMD)]),
                final(BUILDER_ANSWER),
            ],
        },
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
        "lead_requests": 2,
        "total_requests": 4,
        "tool_calls": 1,
        "lead_tools": 1,
    },
    {
        "label": "lead_delegate_builder_then_two_reviewers",
        "description": (
            "COBOL lead model loop delegates one writable builder, then two "
            "concurrent read-only reviewers, consumes both batches and answers "
            "(9 requests, 3 tool calls)."
        ),
        "scripts": {
            LEAD_TASK: [
                tool_response(
                    [
                        delegate_call(
                            "call_build",
                            [
                                {
                                    "name": "builder",
                                    "task": BUILDER_TASK,
                                    "role": "builder",
                                    "model": "mock",
                                    "changes": True,
                                }
                            ],
                        )
                    ]
                ),
                tool_response(
                    [
                        delegate_call(
                            "call_review",
                            [
                                {
                                    "name": "review-a",
                                    "task": REVIEW_A_TASK,
                                    "role": "reviewer",
                                    "model": "mock",
                                },
                                {
                                    "name": "review-b",
                                    "task": REVIEW_B_TASK,
                                    "role": "reviewer",
                                    "model": "mock",
                                },
                            ],
                        )
                    ]
                ),
                final(LEAD_FINAL),
            ],
            BUILDER_TASK: [
                tool_response([exec_call("call_build_1", BUILD_CMD)]),
                final(BUILDER_ANSWER),
            ],
            REVIEW_A_TASK: [
                tool_response(
                    [exec_call("call_review_a_1", REVIEW_A_CMD)]
                ),
                final(REVIEW_A_ANSWER),
            ],
            REVIEW_B_TASK: [
                tool_response(
                    [exec_call("call_review_b_1", REVIEW_B_CMD)]
                ),
                final(REVIEW_B_ANSWER),
            ],
        },
        "workers": {
            "builder": {
                "role": "builder",
                "task": BUILDER_TASK,
                "requests": 2,
                "tool_exit_codes": [0],
                "outputs": ["hello-cobol-developed"],
                "answer": BUILDER_ANSWER,
            },
            "review-a": {
                "role": "reviewer",
                "task": REVIEW_A_TASK,
                "requests": 2,
                "tool_exit_codes": [0],
                "outputs": ["review-a-source-ok"],
                "answer": REVIEW_A_ANSWER,
            },
            "review-b": {
                "role": "reviewer",
                "task": REVIEW_B_TASK,
                "requests": 2,
                "tool_exit_codes": [0],
                "outputs": ["review-b-binary-ok"],
                "answer": REVIEW_B_ANSWER,
            },
        },
        "lead_requests": 3,
        "total_requests": 9,
        "tool_calls": 3,
        "lead_tools": 2,
    },
]


def verify_sample(label, lead, work, spec):
    errors = Handler.take_errors()
    require(not errors, f"{label}: mock errors: {errors}")
    lead_info = rust_read(lead)
    require(lead_info.get("ok"), f"{label}: lead journal unreadable")
    require(
        lead_info.get("tail") == {"kind": "clean"},
        f"{label}: lead journal tail {lead_info.get('tail')!r}",
    )
    require(
        lead_info.get("ending")
        == {"state": "finished", "why": None, "by_user": False},
        f"{label}: lead ending {lead_info.get('ending')!r}",
    )
    lead_checked = rust_check(lead)
    require(lead_checked.get("ok"), f"{label}: lead request-check failed")
    require(
        len(lead_checked["checks"]) == spec["lead_requests"],
        f"{label}: lead request-check count "
        f"{len(lead_checked['checks'])} != {spec['lead_requests']}",
    )
    lead_seen = Handler.seen_for(LEAD_TASK)
    require(
        len(lead_seen) == spec["lead_requests"],
        f"{label}: lead mock saw {len(lead_seen)} requests",
    )
    for check, request in zip(lead_checked["checks"], lead_seen):
        require(
            check["matches"]
            and check["computed_sha256"] == check["recorded_sha256"],
            f"{label}: lead request hash mismatch: {check}",
        )
        require(
            request["text"] == check["body"],
            f"{label}: lead mock body differs from journal request",
        )
    lead_models = [
        rec["outcome"]
        for rec in lead_info["records"]
        if rec["kind"] == "receipt"
        and rec["outcome"]["outcome"] == "model"
    ]
    require(
        len(lead_models) == spec["lead_requests"],
        f"{label}: lead model receipts {len(lead_models)} != "
        f"{spec['lead_requests']}",
    )
    for receipt in lead_models:
        require(
            receipt["billing"]
            == {"status": "settled", "cost_picos": 1_000_000},
            f"{label}: lead billing {receipt['billing']!r}",
        )
        require(
            receipt["status"] == "completed",
            f"{label}: lead model status {receipt['status']!r}",
        )
    require(
        lead_models[-1]["text"] == LEAD_FINAL,
        f"{label}: lead final text {lead_models[-1]['text']!r}",
    )
    lead_tools = [
        rec["outcome"]
        for rec in lead_info["records"]
        if rec["kind"] == "receipt"
        and rec["outcome"]["outcome"] == "tool"
    ]
    require(
        len(lead_tools) == spec["lead_tools"],
        f"{label}: lead tool receipts {len(lead_tools)} != "
        f"{spec['lead_tools']}",
    )
    seen_subagents = {}
    for tool in lead_tools:
        require(tool["ran"], f"{label}: lead tool not run: {tool}")
        require(tool["error"] is None, f"{label}: lead tool error: {tool}")
        content = json.loads(tool["content"])
        require(
            isinstance(content.get("subagents"), list),
            f"{label}: bad lead tool content: {content}",
        )
        for sub in content["subagents"]:
            seen_subagents[sub["name"]] = sub
    require(
        set(seen_subagents) == set(spec["workers"]),
        f"{label}: lead subagents {sorted(seen_subagents)} != "
        f"{sorted(spec['workers'])}",
    )
    for name, expected in spec["workers"].items():
        sub = seen_subagents[name]
        expected_cost = "$" + mock_cost_for(expected["requests"])
        require(
            sub["role"] == expected["role"]
            and sub["model"] == "mock"
            and sub["state"] == "finished"
            and sub["answer"] == expected["answer"]
            and sub["requests"] == expected["requests"]
            and sub["cost"] == expected_cost,
            f"{label}/{name}: lead subagent result mismatch: {sub}",
        )
    changed = [
        rec for rec in lead_info["records"] if rec["kind"] == "changed"
    ]
    require(
        len(changed) == 1,
        f"{label}: expected one Changed record, got {len(changed)}",
    )
    changed_names = {
        Path(f["path"]).name for f in changed[0]["files"]
    }
    require(
        {"hello.cob", "hello"} <= changed_names,
        f"{label}: Changed files {changed_names}",
    )
    for f in changed[0]["files"]:
        require(
            f["after"] is not None and f["after"].get("blob"),
            f"{label}: missing Changed after blob: {f}",
        )
    tool_used = []
    tool_exit_codes = []
    for name, expected in spec["workers"].items():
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
            f"{label}/{name}: model receipts {len(model_receipts)} != "
            f"{expected['requests']}",
        )
        require(
            len(tool_receipts) == len(expected["tool_exit_codes"]),
            f"{label}/{name}: tool receipts mismatch",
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
            require(receipt["ran"], f"{label}/{name}: tool not run")
            require(
                receipt["error"] is None,
                f"{label}/{name}: tool error: {receipt['error']}",
            )
            content = json.loads(receipt["content"])
            actual_rc = content["exit_code"]
            require(
                actual_rc == expected_rc,
                f"{label}/{name}: exit_code {actual_rc} != {expected_rc}",
            )
            require(
                expected_output in content.get("output", ""),
                f"{label}/{name}: output {content.get('output')!r} missing "
                f"{expected_output!r}",
            )
            used = receipt.get("used")
            require(
                isinstance(used, dict),
                f"{label}/{name}: missing tool resource usage",
            )
            for key in ("user_us", "system_us", "peak_rss_bytes"):
                require(
                    key in used and isinstance(used[key], int)
                    and used[key] >= 0,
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
        require(checked.get("ok"), f"{label}/{name}: request-check failed")
        require(
            len(checked["checks"]) == expected["requests"],
            f"{label}/{name}: request-check count mismatch",
        )
        seen = Handler.seen_for(expected["task"])
        require(
            len(seen) == expected["requests"],
            f"{label}/{name}: mock saw {len(seen)} requests",
        )
        for check, request in zip(checked["checks"], seen):
            require(
                check["matches"]
                and check["computed_sha256"] == check["recorded_sha256"],
                f"{label}/{name}: request hash mismatch: {check}",
            )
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
    return lead_tools, tool_used, tool_exit_codes


def run_scenario(label, spec, port):
    samples = []
    for _ in range(REPS):
        Handler.reset(spec["scripts"])
        lead, work, config = make_fixture(port)
        try:
            job = make_lead_job(lead, work, config, LEAD_TASK)
            r = run_timed([str(WORKER)], input_text=json.dumps(job))
            require(
                r["rc"] == 0,
                f"{label}: worker rc={r['rc']} stderr={r['stderr'][:800]!r}",
            )
            require(
                '{"error"' not in r["stderr"],
                f"{label}: worker error stderr={r['stderr'][:800]!r}",
            )
            try:
                output = json.loads(r["stdout"])
            except Exception as exc:
                raise RuntimeError(
                    f"{label}: invalid worker stdout {r['stdout'][:300]!r}"
                ) from exc
            require(output == {"ok": True}, f"{label}: output {output}")
            lead_tools, tool_used, tool_exit_codes = verify_sample(
                label, lead, work, spec
            )
            require(
                not list(lead.glob("delegate-*.json")),
                f"{label}: delegate config file left behind",
            )
            total_requests = spec["total_requests"]
            require(
                sum(
                    len(Handler.seen_for(task))
                    for task in (
                        LEAD_TASK,
                        *(worker["task"]
                          for worker in spec["workers"].values()),
                    )
                )
                == total_requests,
                f"{label}: total mock requests mismatch",
            )
            total_cost = "$" + mock_cost_for(total_requests)
            samples.append(
                {
                    "wall_s": r["wall_s"],
                    "time_real_s": r["time_real_s"],
                    "max_rss_bytes": r["max_rss_bytes"],
                    "rc": 0,
                    "requests": total_requests,
                    "tool_calls": spec["tool_calls"],
                    "mock_cost_usd": total_cost[1:],
                    "real_paid_cost_usd": "0",
                    "lead_tool_receipts": len(lead_tools),
                    "tool_exit_codes": tool_exit_codes,
                    "tool_used": tool_used,
                    "journal_reads_ok": 1 + len(spec["workers"]),
                    "request_checks_ok": total_requests,
                    "binary_stdout": "hello-cobol-developed",
                    "files": sorted(p.name for p in work.iterdir()),
                }
            )
        finally:
            shutil.rmtree(lead, ignore_errors=True)
    total_requests = spec["total_requests"]
    return {
        "description": spec["description"],
        "repetitions": REPS,
        "requests_per_sample": total_requests,
        "tool_calls_per_sample": spec["tool_calls"],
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
    thread = threading.Thread(
        target=server.serve_forever, daemon=True
    )
    thread.start()
    results = {}
    try:
        for spec in SCENARIOS:
            results[spec["label"]] = run_scenario(
                spec["label"], spec, port
            )
    finally:
        server.shutdown()
        server.server_close()
    out = {
        "note": (
            "Deterministic loopback mock; mock cost is $0.000001 per request; "
            "real network/model cost is $0. Wall time covers the lead worker "
            "process for one turn; max RSS is macOS /usr/bin/time -l maximum "
            "resident set size across the process and its waited-for children."
        ),
        "repetitions": REPS,
        "scenarios": results,
    }
    path = RESULTS / "lead_self_hosting_bench.json"
    path.write_text(json.dumps(out, indent=2) + "\n")
    print(
        f"{'Scenario':<48} {'Req':>4} {'Tool':>4} "
        f"{'Median wall (s)':>15} {'Median RSS (MiB)':>17} {'Mock cost':>12}"
    )
    for label, entry in results.items():
        print(
            f"{label:<48} {entry['requests_per_sample']:>4} "
            f"{entry['tool_calls_per_sample']:>4} "
            f"{entry['median_wall_s']:>15.3f} "
            f"{entry['median_rss_bytes'] / (1024 * 1024):>17.1f} "
            f"{'$' + entry['mock_cost_per_sample_usd']:>12}"
        )
    print(f"wrote {path}")


if __name__ == "__main__":
    main()
