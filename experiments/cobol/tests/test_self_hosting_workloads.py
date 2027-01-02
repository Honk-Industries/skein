#!/usr/bin/env python3
"""Increasingly demanding mock self-hosting workloads for COBOL Skein.

The COBOL lead (src/orchestrator.cob) delegates to COBOL workers
(src/worker.cob) against a deterministic loopback mock provider. The workers
compile and run real GnuCOBOL programs through the macOS Seatbelt command
sandbox, observe tool receipts, enforce role limits, and write journals that
production Rust Skein reads and checks through experiments/cobol/diff.

No test sends a real network request. All fixtures use unique temporary
directories, loopback ports chosen by the kernel, and cleanup on teardown.
"""

import json
import os
import shutil
import subprocess
import tempfile
import threading
import unittest
from decimal import Decimal
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUILD = ROOT / "build"
ORCH = BUILD / "orchestrator"
WORKER = BUILD / "worker"
DIFF_DIR = ROOT / "diff"
DIFF = DIFF_DIR / "target/debug/skein-cobol-diff"
ANSWER_NOW = (
    "[from Skein, not from the user: this turn has reached its request or "
    "time limit; no further tool calls will run. Provide your final answer "
    "now based on the evidence gathered, and state what remains unverified "
    "or incomplete.]"
)
LIMIT_TWO = (
    "tool_call_limit_exceeded: command not run; this role allows at most "
    "2 commands per turn (max_tool_calls)"
)
REQUEST_TWO = (
    "request_limit_exceeded: the role allows 2 requests for one turn "
    "(max_requests in its file)"
)
TOOL_REFUSED_ANSWER_NOW = (
    "not_run: turn has reached its final answer step; "
    "no further tool calls are allowed"
)

GREET_LIB = (
    "       IDENTIFICATION DIVISION.\n"
    "       PROGRAM-ID. GREETLIB.\n"
    "       DATA DIVISION.\n"
    "       WORKING-STORAGE SECTION.\n"
    "       01 WS-COUNT PIC 9 VALUE 0.\n"
    "       LINKAGE SECTION.\n"
    "       01 LS-NAME PIC X(16).\n"
    "       01 LS-OUTPUT PIC X(64).\n"
    "       PROCEDURE DIVISION USING LS-NAME LS-OUTPUT.\n"
    "           ADD 1 TO WS-COUNT\n"
    "           MOVE SPACES TO LS-OUTPUT\n"
    '           STRING "hello " FUNCTION TRIM(LS-NAME)\n'
    '               " #" FUNCTION TRIM(WS-COUNT)\n'
    "             DELIMITED BY SIZE INTO LS-OUTPUT\n"
    "           END-STRING\n"
    "           GOBACK.\n"
    "       END PROGRAM GREETLIB.\n"
)

GREET_MAIN = (
    "       IDENTIFICATION DIVISION.\n"
    "       PROGRAM-ID. GREETMAIN.\n"
    "       DATA DIVISION.\n"
    "       WORKING-STORAGE SECTION.\n"
    '       01 WS-NAME PIC X(16) VALUE "cobol".\n'
    "       01 WS-OUTPUT PIC X(64) VALUE SPACES.\n"
    "       PROCEDURE DIVISION.\n"
    '           CALL "GREETLIB" USING WS-NAME WS-OUTPUT\n'
    "           DISPLAY FUNCTION TRIM(WS-OUTPUT)\n"
    '           MOVE "world" TO WS-NAME\n'
    '           CALL "GREETLIB" USING WS-NAME WS-OUTPUT\n'
    "           DISPLAY FUNCTION TRIM(WS-OUTPUT)\n"
    "           STOP RUN.\n"
    "       END PROGRAM GREETMAIN.\n"
)

REPAIR_BROKEN = (
    "       IDENTIFICATION DIVISION.\n"
    "       PROGRAM-ID. REPAIR.\n"
    "       DATA DIVISION.\n"
    "       WORKING-STORAGE SECTION.\n"
    "       01 WS-COUNT PIC 99 VALUE 0.\n"
    "       PROCEDURE DIVISION.\n"
    "           MOVE 42 TO\n"
    '           DISPLAY "repaired-" WS-COUNT\n'
    "           STOP RUN.\n"
    "       END PROGRAM REPAIR.\n"
)

SUM_PROG = (
    "       IDENTIFICATION DIVISION.\n"
    "       PROGRAM-ID. SUMPROG.\n"
    "       DATA DIVISION.\n"
    "       WORKING-STORAGE SECTION.\n"
    "       01 WS-SUM PIC 99 VALUE 0.\n"
    "       PROCEDURE DIVISION.\n"
    "           ADD 17 TO WS-SUM\n"
    "           ADD 25 TO WS-SUM\n"
    '           DISPLAY "sum=" WS-SUM\n'
    "           STOP RUN.\n"
    "       END PROGRAM SUMPROG.\n"
)

POLICY_PROG = (
    "       IDENTIFICATION DIVISION.\n"
    "       PROGRAM-ID. POLICY.\n"
    "       PROCEDURE DIVISION.\n"
    '           DISPLAY "policy-ok"\n'
    "           STOP RUN.\n"
    "       END PROGRAM POLICY.\n"
)

LIMITED_PROG = (
    "       IDENTIFICATION DIVISION.\n"
    "       PROGRAM-ID. LIMITED.\n"
    "       PROCEDURE DIVISION.\n"
    '           DISPLAY "limited-ok"\n'
    "           STOP RUN.\n"
    "       END PROGRAM LIMITED.\n"
)


def heredoc(name, content):
    return f"cat > {name} <<'COBOL_EOF'\n{content}COBOL_EOF\n"


def build():
    BUILD.mkdir(exist_ok=True)
    if not ORCH.exists():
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
    # SP_TEST_CONNECT is test-only: it maps SP_TEST_LOOPBACK_HOST to the
    # loopback mock. Keep the test build consistent with test_cobol_worker.py
    # and test_worker_acceptance.py; normal mock routes use 127.0.0.1 directly.
    if not WORKER.exists():
        subprocess.run(
            [
                "cobc",
                "-x",
                "-fixed",
                "-Wcolumn-overflow",
                "-DSP_TEST_DIRECT=1",
                "-A",
                "-Wno-deprecated-declarations -DSP_TEST_CONNECT",
                "-Q",
                "-framework Security -framework CoreFoundation",
                "-o",
                str(WORKER),
                str(ROOT / "src/worker.cob"),
                str(ROOT / "src/provider.cob"),
                str(ROOT / "src/history.cob"),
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
    if not DIFF.exists():
        subprocess.run(
            ["cargo", "build", "--offline"],
            cwd=DIFF_DIR,
            check=True,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.PIPE,
        )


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
        messages = request.get("messages", []) if isinstance(request, dict) else []
        if isinstance(messages, list):
            for message in messages:
                if not isinstance(message, dict) or message.get("role") != "user":
                    continue
                content = message.get("content")
                if isinstance(content, str):
                    if content.endswith("\n\n" + ANSWER_NOW):
                        content = content[: -(len(ANSWER_NOW) + 2)]
                    if content == ANSWER_NOW:
                        continue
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
                Handler.errors.append(
                    f"unexpected request {index} for task {task!r}"
                )
            else:
                index = script.count
                script.count += 1
                spec = script.responses[index]
            Handler.seen.append(
                {
                    "path": self.path,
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
        on_request = spec.get("on_request")
        if on_request is not None:
            on_request(request, body)
        wait = spec.get("wait")
        if wait is not None and not wait.wait(10.0):
            with Handler.lock:
                Handler.errors.append(f"mock wait timed out for task {task!r}")
            self.send_json(500, {"error": "mock wait timeout"})
            return
        message = spec["message"]
        if callable(message):
            message = message(request, body)
        usage = {"prompt_tokens": 5, "completion_tokens": 7}
        if "cost" not in spec:
            usage["cost"] = "0.000001"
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


def final(text, cost="0.000001"):
    return {"message": {"role": "assistant", "content": text}, "cost": cost}


def exec_call(call_id, command):
    return (
        call_id,
        "exec",
        json.dumps({"command": command}, separators=(",", ":")),
    )


def tool_response(calls, cost="0.000001", **extra):
    tool_calls = []
    for call_id, name, args in calls:
        tool_calls.append(
            {
                "id": call_id,
                "type": "function",
                "function": {"name": name, "arguments": args},
            }
        )
    spec = {
        "message": {
            "role": "assistant",
            "content": "",
            "tool_calls": tool_calls,
        },
        "cost": cost,
    }
    spec.update(extra)
    return spec


def job(
    lead,
    name,
    task,
    route,
    role="look",
    lead_role=None,
    folder=None,
    config_dir=None,
    changes=False,
    requests=10,
    tool_calls=None,
    by_user=True,
    seconds=60,
    timeout_ms=3000,
    max_concurrency=None,
    pid=1,
):
    return {
        "lead": str(lead),
        "pid": pid,
        "role": role,
        "lead_role": role if lead_role is None else lead_role,
        "name": name,
        "task": task,
        "given": None,
        "route": route,
        "effort": None,
        "changes": changes,
        "web": False,
        "offers": [],
        "search": False,
        "searches": 0,
        "requests": requests,
        "tool_calls": tool_calls,
        "max_concurrency": max_concurrency,
        "seconds": seconds,
        "accept_unknown_cost": False,
        "by_user": by_user,
        "route_explicit": False,
        "synthetic_direct": True,
        "folder": str(folder or lead),
        "timeout_ms": timeout_ms,
        "config_dir": str(config_dir) if config_dir is not None else None,
    }


class CobolSelfHostingWorkloadTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build()
        cls.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        cls.port = cls.server.server_address[1]
        cls.thread = threading.Thread(
            target=cls.server.serve_forever, daemon=True
        )
        cls.thread.start()

    @classmethod
    def tearDownClass(cls):
        cls.server.shutdown()
        cls.server.server_close()

    def setUp(self):
        Handler.reset({})

    def tearDown(self):
        self.assertEqual(Handler.take_errors(), [])

    # ---- fixture helpers ----

    def new_lead(self, subdirs=("work",)):
        base = Path(
            tempfile.mkdtemp(prefix="skein-cobol-selfhost-")
        ).resolve()
        self.addCleanup(lambda: shutil.rmtree(base, ignore_errors=True))
        dirs = {}
        for rel in subdirs:
            path = (base / rel).resolve()
            path.mkdir(parents=True, exist_ok=True)
            dirs[rel] = path
        return base, dirs

    def write_role(self, config, name, obj):
        roles = config / "roles"
        roles.mkdir(parents=True, exist_ok=True)
        (roles / f"{name}.json").write_text(json.dumps(obj))

    def route(self, billing="local", name="mock", stream=False):
        return {
            "name": name,
            "base_url": f"http://127.0.0.1:{self.port}/v1",
            "model": "mock",
            "billing": billing,
            "stream": stream,
        }

    def view(self, read, write=None, timeout_seconds=5, max_output_bytes=65536):
        obj = {
            "read": [str(Path(p).resolve()) for p in read],
            "timeout_seconds": timeout_seconds,
            "max_output_bytes": max_output_bytes,
        }
        if write is not None:
            obj["write"] = [str(Path(p).resolve()) for p in write]
        return obj

    def rust_read(self, dir_path):
        out = subprocess.run(
            [str(DIFF), "journal-read", str(dir_path)],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        return json.loads(out)

    def rust_check(self, dir_path):
        out = subprocess.run(
            [str(DIFF), "request-check", str(dir_path)],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        return json.loads(out)

    def run_lead(self, lead, jobs, maxc=1, timeout=30):
        cfg = {"max_concurrency": maxc, "worker": str(WORKER), "jobs": jobs}
        path = lead / "config.json"
        path.write_text(json.dumps(cfg))
        out = subprocess.run(
            [str(ORCH), str(path)],
            capture_output=True,
            text=True,
            timeout=timeout,
        )
        self.assertEqual(out.returncode, 0, out.stderr)
        return json.loads(out.stdout)

    def subagent(self, result, name):
        content = json.loads(result["content"])
        for sub in content["subagents"]:
            if sub["name"] == name:
                return sub
        self.fail(f"missing subagent {name}: {content}")

    def assert_request_checks(self, thread_dir, expected_count=None):
        checked = self.rust_check(thread_dir)
        self.assertTrue(checked["ok"], checked)
        if expected_count is not None:
            self.assertEqual(len(checked["checks"]), expected_count, checked)
        for entry in checked["checks"]:
            self.assertTrue(entry["matches"], entry)
            self.assertEqual(
                entry["computed_sha256"], entry["recorded_sha256"], entry
            )
        return checked

    def assert_bodies_match(self, thread_dir, tasks):
        checked = self.assert_request_checks(thread_dir)
        seen = []
        for task in tasks:
            seen.extend(Handler.seen_for(task))
        self.assertEqual(len(checked["checks"]), len(seen))
        for check, request in zip(checked["checks"], seen):
            self.assertEqual(request["text"], check["body"])
        return checked

    def tool_receipts(self, journal):
        return [
            record["outcome"]
            for record in journal["records"]
            if record["kind"] == "receipt"
            and record["outcome"]["outcome"] == "tool"
        ]

    def model_receipts(self, journal):
        return [
            record["outcome"]
            for record in journal["records"]
            if record["kind"] == "receipt"
            and record["outcome"]["outcome"] == "model"
        ]

    def assert_clean_finished(self, journal):
        self.assertTrue(journal["ok"], journal)
        self.assertEqual(journal["tail"], {"kind": "clean"})
        self.assertEqual(
            journal["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )

    def assert_tool_ok(self, receipt, expected_output=None):
        self.assertTrue(receipt["ran"], receipt)
        self.assertIsNone(receipt["error"], receipt)
        content = json.loads(receipt["content"])
        self.assertEqual(content["exit_code"], 0, content)
        if expected_output is not None:
            self.assertEqual(content["output"], expected_output, content)
        used = receipt["used"]
        for key in ("user_us", "system_us", "peak_rss_bytes"):
            self.assertIn(key, used)
            self.assertIsInstance(used[key], int)
            self.assertGreaterEqual(used[key], 0)
        return content

    # ---- 1. multi-file COBOL feature implementation ----

    def test_self_hosting_multi_file_cobol_builder_and_reviewer(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "auto_delegate": True,
                "delegate_roles": ["builder", "reviewer"],
                "view": self.view([work], [work]),
            },
        )
        self.write_role(
            config,
            "builder",
            {"routes": ["mock"], "view": self.view([work], [work])},
        )
        self.write_role(
            config,
            "reviewer",
            {"routes": ["mock"], "view": self.view([work], [])},
        )
        builder_task = (
            "Implement greetlib.cob and greetmain.cob, compile them with "
            "cobc -x -fixed, and run the binary"
        )
        reviewer_task = (
            "Review greetlib.cob and greetmain.cob and run ./greetapp to "
            "verify its behavior"
        )
        write_cmd = heredoc("greetlib.cob", GREET_LIB) + heredoc(
            "greetmain.cob", GREET_MAIN
        )
        build_cmd = (
            "cobc -x -fixed -o greetapp greetmain.cob greetlib.cob && "
            "./greetapp"
        )
        review_cmd = (
            "grep -q 'PROGRAM-ID. GREETLIB' greetlib.cob && "
            "grep -q 'CALL \"GREETLIB\"' greetmain.cob && "
            "./greetapp && printf 'review-source-ok\\n'"
        )
        expected_builder_out = "hello cobol #1\nhello world #2\n"
        expected_reviewer_out = (
            "hello cobol #1\nhello world #2\nreview-source-ok\n"
        )
        Handler.reset(
            {
                builder_task: [
                    tool_response(
                        [exec_call("call_write_sources", write_cmd)],
                        cost="0.000001",
                    ),
                    tool_response(
                        [exec_call("call_build_greet", build_cmd)],
                        cost="0.000002",
                    ),
                    final(
                        "builder: wrote greetlib.cob and greetmain.cob; "
                        "./greetapp printed hello cobol #1 and hello world #2",
                        cost="0.000003",
                    ),
                ],
                reviewer_task: [
                    tool_response(
                        [exec_call("call_review_greet", review_cmd)],
                        cost="0.000004",
                    ),
                    final(
                        "reviewer: verified greetlib.cob, greetmain.cob, and "
                        "greetapp output",
                        cost="0.000005",
                    ),
                ],
            }
        )
        route = self.route()
        builder_job = job(
            lead,
            "builder",
            builder_task,
            route,
            role="builder",
            lead_role="lead",
            config_dir=config,
            changes=True,
            by_user=False,
        )
        reviewer_job = job(
            lead,
            "reviewer",
            reviewer_task,
            route,
            role="reviewer",
            lead_role="lead",
            config_dir=config,
            changes=False,
            by_user=False,
        )
        # SUB-02: the writable builder runs alone.
        builder_result = self.run_lead(lead, [builder_job], maxc=1)
        self.assertTrue(builder_result["ran"], builder_result)
        self.assertIsNone(builder_result["error"], builder_result)
        self.assertEqual(builder_result["requests"], 3, builder_result)
        builder = self.subagent(builder_result, "builder")
        self.assertEqual(builder["state"], "finished", builder)
        self.assertEqual(
            builder["answer"],
            "builder: wrote greetlib.cob and greetmain.cob; ./greetapp "
            "printed hello cobol #1 and hello world #2",
            builder,
        )
        self.assertEqual(builder["role"], "builder", builder)
        self.assertEqual(builder["model"], "mock", builder)
        self.assertEqual(builder["requests"], 3, builder)
        self.assertEqual(builder["cost"], "$0.000006", builder)

        reviewer_result = self.run_lead(lead, [reviewer_job], maxc=1)
        self.assertTrue(reviewer_result["ran"], reviewer_result)
        self.assertIsNone(reviewer_result["error"], reviewer_result)
        self.assertEqual(reviewer_result["requests"], 2, reviewer_result)
        reviewer = self.subagent(reviewer_result, "reviewer")
        self.assertEqual(reviewer["state"], "finished", reviewer)
        self.assertEqual(
            reviewer["answer"],
            "reviewer: verified greetlib.cob, greetmain.cob, and greetapp "
            "output",
            reviewer,
        )
        self.assertEqual(reviewer["role"], "reviewer", reviewer)
        self.assertEqual(reviewer["requests"], 2, reviewer)
        self.assertEqual(reviewer["cost"], "$0.000009", reviewer)
        total_cost = Decimal(builder["cost"][1:]) + Decimal(
            reviewer["cost"][1:]
        )
        self.assertEqual(total_cost, Decimal("0.000015"))

        lib_path = work / "greetlib.cob"
        main_path = work / "greetmain.cob"
        binary = work / "greetapp"
        self.assertTrue(lib_path.is_file())
        self.assertTrue(main_path.is_file())
        self.assertTrue(binary.is_file())
        self.assertIn("PROGRAM-ID. GREETLIB.", lib_path.read_text())
        self.assertIn('CALL "GREETLIB"', main_path.read_text())
        host_run = subprocess.run(
            [str(binary)], capture_output=True, text=True, check=True
        )
        self.assertEqual(host_run.stdout, expected_builder_out)

        for name, task, expected_kinds, expected_outputs in [
            (
                "builder",
                builder_task,
                [
                    "open",
                    "terms",
                    "say",
                    "intent",
                    "receipt",
                    "intent",
                    "receipt",
                    "intent",
                    "receipt",
                    "intent",
                    "receipt",
                    "intent",
                    "receipt",
                ],
                ["", expected_builder_out],
            ),
            (
                "reviewer",
                reviewer_task,
                [
                    "open",
                    "terms",
                    "say",
                    "intent",
                    "receipt",
                    "intent",
                    "receipt",
                    "intent",
                    "receipt",
                ],
                [expected_reviewer_out],
            ),
        ]:
            with self.subTest(worker=name):
                thread_dir = lead / "helpers" / name
                journal = self.rust_read(thread_dir)
                self.assert_clean_finished(journal)
                self.assertEqual(
                    [record["kind"] for record in journal["records"]],
                    expected_kinds,
                )
                terms = journal["records"][1]
                self.assertEqual(terms["reads"], [str(work)])
                if name == "builder":
                    self.assertEqual(terms["writes"], [str(work)])
                else:
                    self.assertNotIn("writes", terms)
                receipts = self.tool_receipts(journal)
                self.assertEqual(len(receipts), len(expected_outputs))
                for receipt, expected in zip(receipts, expected_outputs):
                    self.assert_tool_ok(receipt, expected)
                checked = self.assert_bodies_match(thread_dir, [task])
                self.assertEqual(
                    len(checked["checks"]), 3 if name == "builder" else 2
                )
                requests = Handler.seen_for(task)
                if name == "builder":
                    self.assertEqual(
                        [m["role"] for m in requests[1]["request"]["messages"]],
                        ["user", "assistant", "tool"],
                    )
                    self.assertEqual(
                        requests[1]["request"]["messages"][2]["content"],
                        receipts[0]["content"],
                    )
                    self.assertEqual(
                        [m["role"] for m in requests[2]["request"]["messages"]],
                        [
                            "user",
                            "assistant",
                            "tool",
                            "assistant",
                            "tool",
                        ],
                    )
                    self.assertEqual(
                        [
                            m["content"]
                            for m in requests[2]["request"]["messages"]
                            if m["role"] == "tool"
                        ],
                        [receipts[0]["content"], receipts[1]["content"]],
                    )
                else:
                    self.assertEqual(
                        [m["role"] for m in requests[1]["request"]["messages"]],
                        ["user", "assistant", "tool"],
                    )
                    self.assertEqual(
                        requests[1]["request"]["messages"][2]["content"],
                        receipts[0]["content"],
                    )

    # ---- 2. failure-and-repair self-hosting workload ----

    def test_self_hosting_failed_compile_then_repair(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "builder",
            {"routes": ["mock"], "view": self.view([work], [work])},
        )
        task = (
            "Create repair.cob, compile it, observe any compiler error, fix "
            "the source, then compile and run the repaired program"
        )
        broken_cmd = heredoc("repair.cob", REPAIR_BROKEN) + (
            "cobc -x -fixed -o repair repair.cob"
        )
        fix_cmd = (
            "sed -i '' 's/MOVE 42 TO$/MOVE 42 TO WS-COUNT/' repair.cob && "
            "cobc -x -fixed -o repair repair.cob && ./repair"
        )
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_broken_compile", broken_cmd)],
                        cost="0.000001",
                    ),
                    tool_response(
                        [exec_call("call_fixed_compile", fix_cmd)],
                        cost="0.000002",
                    ),
                    final(
                        "builder: repaired the compile error and ./repair "
                        "printed repaired-42",
                        cost="0.000003",
                    ),
                ]
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "builder",
                    task,
                    self.route(),
                    role="builder",
                    lead_role="builder",
                    config_dir=config,
                    changes=True,
                )
            ],
        )
        self.assertTrue(result["ran"], result)
        self.assertIsNone(result["error"], result)
        self.assertEqual(result["requests"], 3, result)
        sub = self.subagent(result, "builder")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(
            sub["answer"],
            "builder: repaired the compile error and ./repair printed "
            "repaired-42",
            sub,
        )
        self.assertEqual(sub["requests"], 3, sub)
        self.assertEqual(sub["cost"], "$0.000006", sub)

        source = work / "repair.cob"
        binary = work / "repair"
        self.assertTrue(source.is_file())
        self.assertIn("MOVE 42 TO WS-COUNT", source.read_text())
        self.assertNotIn("MOVE 42 TO\n", source.read_text())
        self.assertTrue(binary.is_file())
        host_run = subprocess.run(
            [str(binary)], capture_output=True, text=True, check=True
        )
        self.assertEqual(host_run.stdout, "repaired-42\n")

        thread_dir = lead / "helpers" / "builder"
        journal = self.rust_read(thread_dir)
        self.assert_clean_finished(journal)
        self.assertEqual(
            [record["kind"] for record in journal["records"]],
            [
                "open",
                "terms",
                "say",
                "intent",
                "receipt",
                "intent",
                "receipt",
                "intent",
                "receipt",
                "intent",
                "receipt",
                "intent",
                "receipt",
            ],
        )
        receipts = self.tool_receipts(journal)
        self.assertEqual(len(receipts), 2)
        failed = receipts[0]
        self.assertTrue(failed["ran"], failed)
        self.assertIsNone(failed["error"], failed)
        failed_content = json.loads(failed["content"])
        self.assertNotEqual(failed_content["exit_code"], 0, failed_content)
        self.assertIn("syntax error", failed_content["output"])
        self.assertIn("repair.cob", failed_content["output"])
        for key in ("user_us", "system_us", "peak_rss_bytes"):
            self.assertIn(key, failed["used"])
        repaired = receipts[1]
        self.assert_tool_ok(repaired, "repaired-42\n")

        checked = self.assert_bodies_match(thread_dir, [task])
        self.assertEqual(len(checked["checks"]), 3)
        requests = Handler.seen_for(task)
        self.assertEqual(len(requests), 3)
        second_messages = requests[1]["request"]["messages"]
        self.assertEqual(
            [m["role"] for m in second_messages],
            ["user", "assistant", "tool"],
        )
        self.assertEqual(
            second_messages[1]["tool_calls"][0]["id"], "call_broken_compile"
        )
        self.assertEqual(
            second_messages[2]["content"], failed["content"]
        )
        third_messages = requests[2]["request"]["messages"]
        self.assertEqual(
            [m["role"] for m in third_messages],
            ["user", "assistant", "tool", "assistant", "tool"],
        )
        self.assertEqual(
            [
                m["tool_calls"][0]["id"]
                for m in third_messages
                if m["role"] == "assistant"
            ],
            ["call_broken_compile", "call_fixed_compile"],
        )
        self.assertEqual(
            [m["content"] for m in third_messages if m["role"] == "tool"],
            [failed["content"], repaired["content"]],
        )
        model_receipts = self.model_receipts(journal)
        self.assertEqual(
            [r["billing"] for r in model_receipts],
            [
                {"status": "settled", "cost_picos": 1000000},
                {"status": "settled", "cost_picos": 2000000},
                {"status": "settled", "cost_picos": 3000000},
            ],
        )

    # ---- 3. concurrent read-only verification workload ----

    def test_self_hosting_concurrent_read_only_reviewers(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "auto_delegate": True,
                "delegate_roles": ["builder", "reviewer"],
                "view": self.view([work], [work]),
            },
        )
        self.write_role(
            config,
            "builder",
            {"routes": ["mock"], "view": self.view([work], [work])},
        )
        self.write_role(
            config,
            "reviewer",
            {"routes": ["mock"], "view": self.view([work], [])},
        )
        builder_task = (
            "Implement sum.cob, compile it with cobc -x -fixed, and run it"
        )
        source_task = (
            "Verify sum.cob adds 17 and 25 and displays sum="
        )
        binary_task = "Run ./sumapp and verify its output is sum=42"
        build_cmd = heredoc("sum.cob", SUM_PROG) + (
            "cobc -x -fixed -o sumapp sum.cob && ./sumapp"
        )
        source_cmd = (
            "grep -q 'ADD 17 TO WS-SUM' sum.cob && "
            "grep -q 'ADD 25 TO WS-SUM' sum.cob && "
            "grep -q 'DISPLAY \"sum=\" WS-SUM' sum.cob && "
            "printf 'source-ok\\n'"
        )
        binary_cmd = "./sumapp"
        Handler.reset(
            {
                builder_task: [
                    tool_response(
                        [exec_call("call_build_sum", build_cmd)],
                        cost="0.000001",
                    ),
                    final(
                        "builder: sum.cob compiled and ./sumapp printed sum=42",
                        cost="0.000002",
                    ),
                ],
                source_task: [
                    tool_response(
                        [exec_call("call_review_source", source_cmd)],
                        cost="0.000003",
                    ),
                    final(
                        "reviewer_source: sum.cob adds 17 and 25 and "
                        "displays sum=",
                        cost="0.000004",
                    ),
                ],
                binary_task: [
                    tool_response(
                        [exec_call("call_review_binary", binary_cmd)],
                        cost="0.000005",
                    ),
                    final(
                        "reviewer_binary: ./sumapp printed sum=42",
                        cost="0.000006",
                    ),
                ],
            }
        )
        # Prove both read-only reviewers are in flight at the same time.
        arrived = {"count": 0}
        arrived_lock = threading.Lock()
        both_ready = threading.Event()
        self.addCleanup(both_ready.set)

        def mark_arrival(_request, _body):
            with arrived_lock:
                arrived["count"] += 1
                if arrived["count"] >= 2:
                    both_ready.set()

        for spec in (
            Handler.scenario[source_task].responses[0],
            Handler.scenario[binary_task].responses[0],
        ):
            spec["on_request"] = mark_arrival
            spec["wait"] = both_ready

        route = self.route()
        builder_result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "builder",
                    builder_task,
                    route,
                    role="builder",
                    lead_role="lead",
                    config_dir=config,
                    changes=True,
                    by_user=False,
                )
            ],
            maxc=1,
        )
        self.assertTrue(builder_result["ran"], builder_result)
        self.assertIsNone(builder_result["error"], builder_result)
        builder = self.subagent(builder_result, "builder")
        self.assertEqual(builder["state"], "finished", builder)
        self.assertEqual(builder["requests"], 2, builder)
        self.assertEqual(builder["cost"], "$0.000003", builder)
        self.assertEqual((work / "sumapp").is_file(), True)
        host_run = subprocess.run(
            [str(work / "sumapp")], capture_output=True, text=True, check=True
        )
        self.assertEqual(host_run.stdout, "sum=42\n")

        before_files = {
            path.name: path.read_bytes()
            for path in work.iterdir()
            if path.is_file()
        }
        source_job = job(
            lead,
            "reviewer_source",
            source_task,
            route,
            role="reviewer",
            lead_role="lead",
            config_dir=config,
            changes=False,
            by_user=False,
        )
        binary_job = job(
            lead,
            "reviewer_binary",
            binary_task,
            route,
            role="reviewer",
            lead_role="lead",
            config_dir=config,
            changes=False,
            by_user=False,
        )
        reviewer_result = self.run_lead(
            lead, [source_job, binary_job], maxc=2
        )
        self.assertTrue(reviewer_result["ran"], reviewer_result)
        self.assertIsNone(reviewer_result["error"], reviewer_result)
        self.assertTrue(both_ready.is_set(), "reviewers did not overlap")
        self.assertEqual(arrived["count"], 2)
        self.assertEqual(reviewer_result["requests"], 4, reviewer_result)
        source_sub = self.subagent(reviewer_result, "reviewer_source")
        binary_sub = self.subagent(reviewer_result, "reviewer_binary")
        self.assertEqual(source_sub["state"], "finished", source_sub)
        self.assertEqual(binary_sub["state"], "finished", binary_sub)
        self.assertEqual(
            source_sub["answer"],
            "reviewer_source: sum.cob adds 17 and 25 and displays sum=",
            source_sub,
        )
        self.assertEqual(
            binary_sub["answer"],
            "reviewer_binary: ./sumapp printed sum=42",
            binary_sub,
        )
        self.assertEqual(source_sub["requests"], 2, source_sub)
        self.assertEqual(binary_sub["requests"], 2, binary_sub)
        self.assertEqual(source_sub["cost"], "$0.000007", source_sub)
        self.assertEqual(binary_sub["cost"], "$0.000011", binary_sub)
        self.assertEqual(
            Decimal(source_sub["cost"][1:]) + Decimal(binary_sub["cost"][1:]),
            Decimal("0.000018"),
        )

        after_files = {
            path.name: path.read_bytes()
            for path in work.iterdir()
            if path.is_file()
        }
        self.assertEqual(after_files, before_files)

        all_intent_ids = []
        for name, task, expected_output in [
            ("reviewer_source", source_task, "source-ok\n"),
            ("reviewer_binary", binary_task, "sum=42\n"),
        ]:
            with self.subTest(worker=name):
                thread_dir = lead / "helpers" / name
                journal = self.rust_read(thread_dir)
                self.assert_clean_finished(journal)
                self.assertEqual(
                    [record["kind"] for record in journal["records"]],
                    [
                        "open",
                        "terms",
                        "say",
                        "intent",
                        "receipt",
                        "intent",
                        "receipt",
                        "intent",
                        "receipt",
                    ],
                )
                terms = journal["records"][1]
                self.assertEqual(terms["reads"], [str(work)])
                self.assertNotIn("writes", terms)
                receipts = self.tool_receipts(journal)
                self.assertEqual(len(receipts), 1)
                self.assert_tool_ok(receipts[0], expected_output)
                ids = [
                    record["id"]
                    for record in journal["records"]
                    if record["kind"] == "intent"
                ]
                self.assertEqual(len(ids), 3, ids)
                all_intent_ids.extend(ids)
                checked = self.assert_bodies_match(thread_dir, [task])
                self.assertEqual(len(checked["checks"]), 2)
                requests = Handler.seen_for(task)
                self.assertEqual(len(requests), 2)
                self.assertEqual(
                    [m["role"] for m in requests[1]["request"]["messages"]],
                    ["user", "assistant", "tool"],
                )
                self.assertEqual(
                    requests[1]["request"]["messages"][2]["content"],
                    receipts[0]["content"],
                )
        self.assertEqual(
            len(all_intent_ids), len(set(all_intent_ids)), all_intent_ids
        )
        self.assertEqual(len(all_intent_ids), 6)

        builder_journal = self.rust_read(lead / "helpers" / "builder")
        self.assert_clean_finished(builder_journal)
        builder_receipts = self.tool_receipts(builder_journal)
        self.assertEqual(len(builder_receipts), 1)
        self.assert_tool_ok(builder_receipts[0], "sum=42\n")
        self.assert_bodies_match(
            lead / "helpers" / "builder", [builder_task]
        )

    # ---- 4. self-hosting with role/policy limits ----

    def test_self_hosting_role_tool_call_limit_and_accounting(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "builder",
            {
                "routes": ["mock"],
                "view": self.view([work], [work]),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 2,
                    "max_wall_seconds": 60,
                },
            },
        )
        task = (
            "Implement policy.cob, compile and run it, then write a marker "
            "file"
        )
        write_cmd = heredoc("policy.cob", POLICY_PROG)
        build_cmd = "cobc -x -fixed -o policy policy.cob && ./policy"
        forbidden_cmd = "printf 'must-not-exist' > forbidden.txt"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [
                            exec_call("call_policy_write", write_cmd),
                            exec_call("call_policy_build", build_cmd),
                            exec_call("call_policy_forbidden", forbidden_cmd),
                        ],
                        cost="0.000001",
                    ),
                    final(
                        "builder: policy.cob compiled and ./policy printed "
                        "policy-ok; the third command was refused by "
                        "max_tool_calls",
                        cost="0.000002",
                    ),
                ]
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "builder",
                    task,
                    self.route(),
                    role="builder",
                    lead_role="builder",
                    config_dir=config,
                    changes=True,
                )
            ],
        )
        self.assertTrue(result["ran"], result)
        self.assertIsNone(result["error"], result)
        self.assertEqual(result["requests"], 2, result)
        sub = self.subagent(result, "builder")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(
            sub["answer"],
            "builder: policy.cob compiled and ./policy printed policy-ok; "
            "the third command was refused by max_tool_calls",
            sub,
        )
        self.assertEqual(sub["requests"], 2, sub)
        self.assertEqual(sub["cost"], "$0.000003", sub)

        self.assertTrue((work / "policy.cob").is_file())
        self.assertTrue((work / "policy").is_file())
        self.assertFalse((work / "forbidden.txt").exists())
        host_run = subprocess.run(
            [str(work / "policy")], capture_output=True, text=True, check=True
        )
        self.assertEqual(host_run.stdout, "policy-ok\n")

        thread_dir = lead / "helpers" / "builder"
        journal = self.rust_read(thread_dir)
        self.assert_clean_finished(journal)
        self.assertEqual(
            [record["kind"] for record in journal["records"]],
            [
                "open",
                "terms",
                "say",
                "intent",
                "receipt",
                "intent",
                "receipt",
                "intent",
                "receipt",
                "intent",
                "receipt",
                "intent",
                "receipt",
            ],
        )
        terms = journal["records"][1]
        self.assertEqual(terms["reads"], [str(work)])
        self.assertEqual(terms["writes"], [str(work)])
        receipts = self.tool_receipts(journal)
        self.assertEqual(len(receipts), 3)
        self.assert_tool_ok(receipts[0], "")
        self.assert_tool_ok(receipts[1], "policy-ok\n")
        refused = receipts[2]
        self.assertFalse(refused["ran"], refused)
        self.assertEqual(refused["error"], LIMIT_TWO)
        self.assertEqual(
            json.loads(refused["content"]), {"error": LIMIT_TWO}
        )
        self.assertNotIn("used", refused)
        self.assertEqual(
            [r["billing"] for r in self.model_receipts(journal)],
            [
                {"status": "settled", "cost_picos": 1000000},
                {"status": "settled", "cost_picos": 2000000},
            ],
        )

        checked = self.assert_bodies_match(thread_dir, [task])
        self.assertEqual(len(checked["checks"]), 2)
        requests = Handler.seen_for(task)
        self.assertEqual(len(requests), 2)
        messages = requests[1]["request"]["messages"]
        self.assertEqual(
            [m["role"] for m in messages],
            ["user", "assistant", "tool", "tool", "tool"],
        )
        self.assertEqual(
            [c["id"] for c in messages[1]["tool_calls"]],
            [
                "call_policy_write",
                "call_policy_build",
                "call_policy_forbidden",
            ],
        )
        self.assertEqual(
            [m["content"] for m in messages if m["role"] == "tool"],
            [receipt["content"] for receipt in receipts],
        )
        self.assertEqual(
            json.loads(messages[4]["content"]), {"error": LIMIT_TWO}
        )

    def test_self_hosting_role_request_limit_after_cobol_work(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "builder",
            {
                "routes": ["mock"],
                "view": self.view([work], [work]),
                "limits": {
                    "max_requests": 2,
                    "max_tool_calls": 5,
                    "max_wall_seconds": 60,
                },
            },
        )
        task = (
            "Implement limited.cob, compile and run it within the role's "
            "request limit"
        )
        run_cmd = heredoc("limited.cob", LIMITED_PROG) + (
            "cobc -x -fixed -o limited limited.cob && ./limited"
        )
        forbidden_cmd = "printf 'must-not-exist' > forbidden.txt"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_limited_run", run_cmd)],
                        cost="0.000001",
                    ),
                    tool_response(
                        [exec_call("call_limited_forbidden", forbidden_cmd)],
                        cost="0.000002",
                    ),
                ]
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "builder",
                    task,
                    self.route(),
                    role="builder",
                    lead_role="builder",
                    config_dir=config,
                    changes=True,
                )
            ],
        )
        self.assertTrue(result["ran"], result)
        sub = self.subagent(result, "builder")
        self.assertEqual(sub["state"], "stopped", sub)
        self.assertEqual(
            sub["why"],
            "the role allows 2 requests for one turn "
            "(max_requests in its file)",
            sub,
        )
        self.assertEqual(sub["requests"], 2, sub)
        self.assertEqual(sub["cost"], "$0.000003", sub)
        self.assertEqual(len(Handler.seen_for(task)), 2)

        self.assertTrue((work / "limited.cob").is_file())
        self.assertTrue((work / "limited").is_file())
        self.assertFalse((work / "forbidden.txt").exists())
        host_run = subprocess.run(
            [str(work / "limited")],
            capture_output=True,
            text=True,
            check=True,
        )
        self.assertEqual(host_run.stdout, "limited-ok\n")

        thread_dir = lead / "helpers" / "builder"
        journal = self.rust_read(thread_dir)
        self.assertTrue(journal["ok"], journal)
        self.assertEqual(journal["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in journal["records"]],
            [
                "open",
                "terms",
                "say",
                "intent",
                "receipt",
                "intent",
                "receipt",
                "intent",
                "receipt",
                "intent",
                "receipt",
                "end",
            ],
        )
        self.assertEqual(journal["ending"]["state"], "stopped")
        self.assertFalse(journal["ending"]["by_user"])
        self.assertEqual(journal["ending"]["why"], sub["why"])
        end = journal["records"][-1]
        self.assertEqual(end["kind"], "end")
        self.assertEqual(end["why"], "limit")
        self.assertEqual(end["detail"], REQUEST_TWO)
        receipts = self.tool_receipts(journal)
        self.assertEqual(len(receipts), 2)
        self.assert_tool_ok(receipts[0], "limited-ok\n")
        refused = receipts[1]
        self.assertFalse(refused["ran"], refused)
        self.assertEqual(refused["error"], TOOL_REFUSED_ANSWER_NOW)
        self.assertEqual(
            json.loads(refused["content"]),
            {"error": TOOL_REFUSED_ANSWER_NOW},
        )
        self.assertNotIn("used", refused)
        model_receipts = self.model_receipts(journal)
        self.assertEqual(len(model_receipts), 2)
        self.assertEqual(
            [r["billing"] for r in model_receipts],
            [
                {"status": "settled", "cost_picos": 1000000},
                {"status": "settled", "cost_picos": 2000000},
            ],
        )
        checked = self.assert_bodies_match(thread_dir, [task])
        self.assertEqual(len(checked["checks"]), 2)
        requests = Handler.seen_for(task)
        self.assertEqual(len(requests), 2)
        messages = requests[1]["request"]["messages"]
        self.assertEqual(
            [m["role"] for m in messages],
            ["user", "assistant", "tool", "user"],
        )
        self.assertEqual(
            messages[1]["tool_calls"][0]["id"], "call_limited_run"
        )
        self.assertEqual(messages[2]["content"], receipts[0]["content"])
        self.assertEqual(
            messages[-1], {"content": ANSWER_NOW, "role": "user"}
        )


if __name__ == "__main__":
    unittest.main()
