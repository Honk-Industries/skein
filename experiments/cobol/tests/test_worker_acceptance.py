#!/usr/bin/env python3
"""Acceptance tests for COBOL leads and workers doing delegated engineering work.

The COBOL lead (src/orchestrator.cob) starts COBOL workers (src/worker.cob)
against a deterministic loopback HTTP mock provider. The workers execute
authorized sandboxed commands, render tool results into subsequent requests,
write journals, enforce role policy and limits, handle cancellation and
interruption, and account for requests and costs.

Production Rust Skein is the authority for journals, event endings, subagent
results and request hashes through experiments/cobol/diff journal-read and
request-check. No test sends a real network request.

Relevant DESIGN.md guarantees:
  REQ-01, REQ-10 (one request per model step; no automatic repetition)
  PERM-05, PERM-06 (delegation authorization and route restriction)
  COST-01, COST-02, COST-04, COST-05 (billing classification and limits)
  JRN-01, JRN-02, JRN-04, JRN-07 (intent before action, unknown outcomes,
    preserved records, resource usage)
  CMD-01, CMD-03, CMD-10 (view confinement, writable directories, cleanup)
  TOOL-05, TOOL-06 (timeout/cancellation, intent and receipt pairing)
  SUB-01, SUB-02, SUB-05, SUB-07, SUB-09 (delegated authority, read-only
    workers, final-answer return, route limits, worker termination)
"""

import hashlib
import json
import os
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import threading
import time
import unittest
import uuid
from decimal import Decimal
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUILD = ROOT / "build"
ORCH = BUILD / "orchestrator"
WORKER = BUILD / "worker"
WORKER_PROD = BUILD / "worker_prod"
CHANGES_PROBE = BUILD / "changes_probe"
JOURNAL_WRITE_PROBE = BUILD / "journal_write_probe"
DIFF_DIR = ROOT / "diff"
DIFF = DIFF_DIR / "target/debug/skein-cobol-diff"
ARGS_PREFIX = 'invalid_tool_arguments: expected {"command":"..."}: '
UNSUPPORTED = 'unsupported_tool_requested: there is no tool "missing_tool"'
LIMIT_ONE = (
    "tool_call_limit_exceeded: command not run; this role allows at most "
    "1 command per turn (max_tool_calls)"
)
OUTCOME_UNKNOWN = (
    '{"error":"outcome_unknown: the run stopped during this call; '
    'it was not repeated"}'
)
ANSWER_NOW = (
    "[from Skein, not from the user: this turn has reached its request or "
    "time limit; no further tool calls will run. Provide your final answer "
    "now based on the evidence gathered, and state what remains unverified "
    "or incomplete.]"
)
TOOL_REFUSED_ANSWER_NOW = (
    "not_run: turn has reached its final answer step; "
    "no further tool calls are allowed"
)

# Test wrapper: starts the COBOL worker as its own child, passing its own PID
# as the job's lead pid, then sleeps until the test kills it.
PARENT_WRAPPER = r"""
import json, os, subprocess, sys, time
worker, job_path, ready_path, out_path, err_path = sys.argv[1:6]
with open(job_path) as f:
    job = json.load(f)
job["pid"] = os.getpid()
payload = json.dumps(job).encode()
out = open(out_path, "wb")
err = open(err_path, "wb")
p = subprocess.Popen(
    [worker], stdin=subprocess.PIPE, stdout=out, stderr=err
)
p.stdin.write(payload)
p.stdin.close()
with open(ready_path, "w") as f:
    f.write(str(p.pid))
    f.flush()
time.sleep(120)
"""


def build():
    BUILD.mkdir(exist_ok=True)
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
    # loopback mock. SP_TEST_DIRECT enables the synthetic_direct test job
    # flag. The production build (build.sh) defines neither.
    worker_sources = [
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
    ]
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
        ]
        + worker_sources,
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
            str(WORKER_PROD),
        ]
        + worker_sources,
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
            "-o",
            str(CHANGES_PROBE),
            str(ROOT / "tests/changes_probe.cob"),
            str(ROOT / "src/changes.cob"),
            str(ROOT / "src/sandbox.cob"),
            str(ROOT / "src/journal_write.cob"),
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
            "-o",
            str(JOURNAL_WRITE_PROBE),
            str(ROOT / "tests/journal_write_probe.cob"),
            str(ROOT / "src/journal_write.cob"),
            str(ROOT / "src/journal.cob"),
            str(ROOT / "src/json.cob"),
            str(ROOT / "src/osshim.c"),
        ],
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
    )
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

    def send_sse(self, message, usage):
        chunks = [
            "data: "
            + json.dumps(
                {
                    "model": "mock",
                    "provider": "Mock",
                    "choices": [
                        {
                            "delta": {
                                "content": message.get("content", "")
                            }
                        }
                    ],
                }
            )
            + "\n\n",
            "data: "
            + json.dumps({"choices": [], "usage": usage})
            + "\n\n",
            "data: [DONE]\n\n",
        ]
        reply = "".join(chunks).encode()
        try:
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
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
        delay = spec.get("delay")
        if delay:
            time.sleep(delay)
        status = spec.get("status", 200)
        if status != 200:
            headers = dict(spec.get("headers", {}))
            if spec.get("retry_after") is not None:
                headers["Retry-After"] = str(spec["retry_after"])
            try:
                self.send_response(status)
                for key, value in headers.items():
                    self.send_header(key, value)
                self.send_header("Content-Length", "0")
                self.send_header("Connection", "close")
                self.end_headers()
            except (BrokenPipeError, ConnectionResetError):
                pass
            return
        message = spec["message"]
        if callable(message):
            message = message(request, body)
        usage = {"prompt_tokens": 5, "completion_tokens": 7}
        if spec.get("cached") is not None:
            usage["prompt_tokens_details"] = {
                "cached_tokens": spec["cached"]
            }
        if spec.get("reasoning") is not None:
            usage["completion_tokens_details"] = {
                "reasoning_tokens": spec["reasoning"]
            }
        if "cost" not in spec:
            usage["cost"] = "0.000001"
        elif spec["cost"] is not None:
            usage["cost"] = spec["cost"]
        if isinstance(request, dict) and request.get("stream") is True:
            self.send_sse(message, usage)
        else:
            self.send_json(
                200,
                {
                    "model": "mock",
                    "provider": "Mock",
                    "choices": [{"message": message}],
                    "usage": usage,
                },
            )


def final(text, cost="0.000001", **extra):
    spec = {"message": {"role": "assistant", "content": text}, "cost": cost}
    spec.update(extra)
    return spec


def busy(retry_after=1, status=429, **extra):
    spec = {"status": status, "retry_after": retry_after, "message": None}
    spec.update(extra)
    return spec


def exec_call(call_id, command):
    return (
        call_id,
        "exec",
        json.dumps({"command": command}, separators=(",", ":")),
    )


def tool_response(calls, cost="0.000001", **extra):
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
    route_explicit=False,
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
        "route_explicit": route_explicit,
        "synthetic_direct": True,
        "folder": str(folder or lead),
        "timeout_ms": timeout_ms,
        "config_dir": str(config_dir) if config_dir is not None else None,
    }


class CobolWorkerAcceptanceTests(unittest.TestCase):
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
        base = Path(tempfile.mkdtemp(prefix="skein-cobol-accept-")).resolve()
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

    def run_lead(self, lead, jobs, maxc=1, timeout=30, env=None):
        cfg = {"max_concurrency": maxc, "worker": str(WORKER), "jobs": jobs}
        path = lead / "config.json"
        path.write_text(json.dumps(cfg))
        run_env = dict(os.environ)
        if env:
            run_env.update(env)
        out = subprocess.run(
            [str(ORCH), str(path)],
            capture_output=True,
            text=True,
            timeout=timeout,
            env=run_env,
        )
        self.assertEqual(out.returncode, 0, out.stderr)
        return json.loads(out.stdout)

    def start_lead(self, lead, jobs, maxc=1, env=None):
        cfg = {"max_concurrency": maxc, "worker": str(WORKER), "jobs": jobs}
        path = lead / "config.json"
        path.write_text(json.dumps(cfg))
        run_env = dict(os.environ)
        if env:
            run_env.update(env)
        proc = subprocess.Popen(
            [str(ORCH), str(path)],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            env=run_env,
        )

        def cleanup():
            if proc.poll() is None:
                proc.kill()
            try:
                proc.communicate(timeout=5)
            except Exception:
                for stream in (proc.stdout, proc.stderr):
                    if stream is not None:
                        stream.close()

        self.addCleanup(cleanup)
        return proc

    def start_worker(self, job_obj, env=None):
        run_env = dict(os.environ)
        if env:
            run_env.update(env)
        proc = subprocess.Popen(
            [str(WORKER)],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
            env=run_env,
        )
        proc.stdin.write(json.dumps(job_obj))
        proc.stdin.close()

        def cleanup():
            if proc.poll() is None:
                proc.kill()
            try:
                proc.communicate(timeout=5)
            except Exception:
                for stream in (proc.stdout, proc.stderr):
                    if stream is not None:
                        stream.close()

        self.addCleanup(cleanup)
        return proc

    def run_worker(self, job_obj, env=None):
        run_env = dict(os.environ)
        if env:
            run_env.update(env)
        return subprocess.run(
            [str(WORKER)],
            input=json.dumps(job_obj),
            capture_output=True,
            text=True,
            timeout=15,
            env=run_env,
        )

    def start_worker_with_parent(self, lead, job_obj):
        job_path = lead / "job.json"
        job_path.write_text(json.dumps(job_obj))
        ready = lead / "worker.pid"
        out_path = lead / "worker.out"
        err_path = lead / "worker.err"
        proc = subprocess.Popen(
            [
                "python3",
                "-c",
                PARENT_WRAPPER,
                str(WORKER),
                str(job_path),
                str(ready),
                str(out_path),
                str(err_path),
            ],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )

        def cleanup():
            if proc.poll() is None:
                proc.kill()
            try:
                proc.wait(timeout=5)
            except Exception:
                pass
            if ready.exists():
                try:
                    pid = int(ready.read_text().strip())
                    os.kill(pid, signal.SIGKILL)
                except (ValueError, ProcessLookupError, PermissionError):
                    pass

        self.addCleanup(cleanup)
        deadline = time.monotonic() + 5.0
        while time.monotonic() < deadline:
            if ready.exists() and ready.read_text().strip():
                break
            if proc.poll() is not None:
                break
            time.sleep(0.02)
        self.assertTrue(ready.exists(), "parent wrapper did not signal ready")
        worker_pid = int(ready.read_text().strip())
        return proc, worker_pid, out_path, err_path

    def wait_pid_gone(self, pid, timeout=2.0):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            try:
                os.kill(pid, 0)
            except ProcessLookupError:
                return
            time.sleep(0.02)
        self.fail(f"process {pid} still running")

    def wait_for_journal(self, dir_path, predicate, timeout=5.0):
        deadline = time.monotonic() + timeout
        last = None
        while time.monotonic() < deadline:
            try:
                last = self.rust_read(dir_path)
            except subprocess.CalledProcessError as exc:
                last = {"ok": False, "error": exc.stdout}
            if last.get("ok") and last.get("tail") == {"kind": "clean"}:
                if predicate(last):
                    return last
            time.sleep(0.02)
        self.fail(f"journal condition not met in {dir_path}: {last}")

    def has_intent(self, result, effect_kind):
        return any(
            record.get("kind") == "intent"
            and record.get("effect", {}).get("effect") == effect_kind
            for record in result.get("records", [])
        )

    def ps_text(self):
        return subprocess.run(
            ["/bin/ps", "-axo", "pid,command"],
            capture_output=True,
            text=True,
        ).stdout

    def wait_for_process(self, patterns, present=True, timeout=4.0):
        deadline = time.monotonic() + timeout
        lines = []
        while time.monotonic() < deadline:
            ps = self.ps_text()
            found = [p for p in patterns if p in ps]
            lines = [
                line for line in ps.splitlines()
                if any(p in line for p in found)
            ]
            if present and len(found) == len(patterns):
                return
            if not present and not found:
                return
            time.sleep(0.05)
        self.fail(
            f"process patterns present={present} not satisfied: {patterns}; "
            f"found={found}; lines={lines[:8]}"
        )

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

    def snapshot_render(self, records, system=None, last=None):
        tmp = Path(tempfile.mkdtemp(prefix="skein-cobol-snapshot-"))
        self.addCleanup(lambda: shutil.rmtree(tmp, ignore_errors=True))
        journal_dir = tmp / "journal"
        journal_dir.mkdir()
        recs = [r for r in records if r.get("kind") != "open"]
        path = tmp / "records.json"
        path.write_text(json.dumps(recs))
        subprocess.run(
            [str(DIFF), "make-records", str(journal_dir), str(path)],
            check=True,
            stdout=subprocess.DEVNULL,
        )
        cmd = [str(DIFF), "journal-render", str(journal_dir)]
        if last is not None:
            cmd.append(system if system is not None else "-")
            cmd.append(last)
        elif system is not None:
            cmd.append(system)
        out = subprocess.run(
            cmd, capture_output=True, text=True, check=True
        ).stdout
        return json.loads(out)

    # ---- 1. multi-turn software engineering delegation ----

    def test_multi_turn_delegation_builder_and_reviewer(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        lead_view = self.view([work], [work])
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "auto_delegate": True,
                "delegate_roles": ["builder", "reviewer"],
                "view": lead_view,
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
            "Implement greet.sh that prints hello and run it to verify"
        )
        reviewer_task = (
            "Review greet.sh produced by the builder and report its contents"
        )
        build_cmd = (
            "printf '%s\\n' '#!/bin/sh' 'echo hello' > greet.sh && "
            "chmod +x greet.sh"
        )
        builder_ready = threading.Event()
        self.addCleanup(builder_ready.set)
        Handler.reset(
            {
                builder_task: [
                    tool_response(
                        [exec_call("call_build_1", build_cmd)],
                        cost="0.000001",
                    ),
                    tool_response(
                        [exec_call("call_build_2", "./greet.sh")],
                        cost="0.000002",
                        on_request=lambda request, body: builder_ready.set(),
                    ),
                    final(
                        "builder: created greet.sh and ./greet.sh "
                        "printed hello",
                        cost="0.000003",
                    ),
                ],
                reviewer_task: [
                    tool_response(
                        [exec_call("call_rev_1", "cat greet.sh")],
                        cost="0.000004",
                        wait=builder_ready,
                    ),
                    final(
                        "reviewer: greet.sh is executable and prints hello",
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
        # SUB-02: the writable builder must be dispatched alone.
        builder_result = self.run_lead(lead, [builder_job], maxc=1)
        self.assertTrue(builder_result["ran"], builder_result)
        self.assertIsNone(builder_result["error"], builder_result)
        self.assertEqual(builder_result["requests"], 3, builder_result)
        reviewer_result = self.run_lead(lead, [reviewer_job], maxc=1)
        self.assertTrue(reviewer_result["ran"], reviewer_result)
        self.assertIsNone(reviewer_result["error"], reviewer_result)
        self.assertEqual(reviewer_result["requests"], 2, reviewer_result)
        builder = self.subagent(builder_result, "builder")
        reviewer = self.subagent(reviewer_result, "reviewer")
        self.assertEqual(builder["state"], "finished", builder)
        self.assertEqual(
            builder["answer"],
            "builder: created greet.sh and ./greet.sh printed hello",
            builder,
        )
        self.assertEqual(builder["role"], "builder", builder)
        self.assertEqual(builder["model"], "mock", builder)
        self.assertEqual(builder["requests"], 3, builder)
        self.assertEqual(builder["cost"], "$0.000006", builder)
        self.assertEqual(reviewer["state"], "finished", reviewer)
        self.assertEqual(
            reviewer["answer"],
            "reviewer: greet.sh is executable and prints hello",
            reviewer,
        )
        self.assertEqual(reviewer["role"], "reviewer", reviewer)
        self.assertEqual(reviewer["requests"], 2, reviewer)
        self.assertEqual(reviewer["cost"], "$0.000009", reviewer)
        total_cost = Decimal(builder["cost"][1:]) + Decimal(
            reviewer["cost"][1:]
        )
        self.assertEqual(total_cost, Decimal("0.000015"))
        self.assertEqual(
            builder_result["requests"] + reviewer_result["requests"], 5
        )

        script = work / "greet.sh"
        self.assertTrue(script.is_file())
        self.assertEqual(script.read_text(), "#!/bin/sh\necho hello\n")
        self.assertTrue(script.stat().st_mode & 0o111)
        ran = subprocess.run(
            [str(script)], capture_output=True, text=True, check=True
        )
        self.assertEqual(ran.stdout, "hello\n")

        for name, expected_kinds, expected_reads, expected_writes in [
            (
                "builder",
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
                [str(work)],
                [str(work)],
            ),
            (
                "reviewer",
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
                [str(work)],
                None,
            ),
        ]:
            with self.subTest(worker=name):
                thread_dir = lead / "helpers" / name
                r = self.rust_read(thread_dir)
                self.assertTrue(r["ok"], r)
                self.assertEqual(r["tail"], {"kind": "clean"})
                self.assertEqual(
                    [record["kind"] for record in r["records"]],
                    expected_kinds,
                )
                self.assertEqual(
                    r["ending"],
                    {"state": "finished", "why": None, "by_user": False},
                )
                terms = r["records"][1]
                self.assertEqual(terms["reads"], expected_reads)
                if expected_writes is None:
                    self.assertNotIn("writes", terms)
                else:
                    self.assertEqual(terms["writes"], expected_writes)
                tool_receipts = [
                    record
                    for record in r["records"]
                    if record["kind"] == "receipt"
                    and record["outcome"]["outcome"] == "tool"
                ]
                model_receipts = [
                    record
                    for record in r["records"]
                    if record["kind"] == "receipt"
                    and record["outcome"]["outcome"] == "model"
                ]
                for receipt in tool_receipts:
                    outcome = receipt["outcome"]
                    self.assertTrue(outcome["ran"], outcome)
                    self.assertIsNone(outcome["error"], outcome)
                    content = json.loads(outcome["content"])
                    self.assertEqual(content["exit_code"], 0, content)
                    used = outcome["used"]
                    for key in ("user_us", "system_us", "peak_rss_bytes"):
                        self.assertIn(key, used)
                        self.assertIsInstance(used[key], int)
                        self.assertGreaterEqual(used[key], 0)
                self.assertEqual(
                    [
                        receipt["outcome"]["billing"]
                        for receipt in model_receipts
                    ],
                    [
                        {"status": "settled", "cost_picos": 1000000}
                        if name == "builder"
                        else {"status": "settled", "cost_picos": 4000000},
                        {"status": "settled", "cost_picos": 2000000}
                        if name == "builder"
                        else {"status": "settled", "cost_picos": 5000000},
                    ]
                    + (
                        [{"status": "settled", "cost_picos": 3000000}]
                        if name == "builder"
                        else []
                    ),
                )
                checks = self.assert_bodies_match(
                    thread_dir,
                    [builder_task] if name == "builder" else [reviewer_task],
                )
                if name == "builder":
                    requests = Handler.seen_for(builder_task)
                    self.assertEqual(len(requests), 3)
                    self.assertEqual(len(checks["checks"]), 3)
                    self.assertEqual(
                        json.loads(tool_receipts[0]["outcome"]["content"]),
                        {"exit_code": 0, "output": ""},
                    )
                    self.assertEqual(
                        json.loads(tool_receipts[1]["outcome"]["content"]),
                        {"exit_code": 0, "output": "hello\n"},
                    )
                    second = requests[1]["request"]["messages"]
                    self.assertEqual(
                        [m["role"] for m in second],
                        ["user", "assistant", "tool"],
                    )
                    self.assertEqual(
                        second[1]["tool_calls"][0]["id"], "call_build_1"
                    )
                    self.assertEqual(
                        second[2]["content"],
                        tool_receipts[0]["outcome"]["content"],
                    )
                    third = requests[2]["request"]["messages"]
                    self.assertEqual(
                        [m["role"] for m in third],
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
                            m["tool_calls"][0]["id"]
                            for m in third
                            if m["role"] == "assistant"
                        ],
                        ["call_build_1", "call_build_2"],
                    )
                    self.assertEqual(
                        [m["content"] for m in third if m["role"] == "tool"],
                        [
                            tool_receipts[0]["outcome"]["content"],
                            tool_receipts[1]["outcome"]["content"],
                        ],
                    )
                else:
                    requests = Handler.seen_for(reviewer_task)
                    self.assertEqual(len(requests), 2)
                    self.assertEqual(
                        json.loads(tool_receipts[0]["outcome"]["content"]),
                        {"exit_code": 0, "output": "#!/bin/sh\necho hello\n"},
                    )
                    second = requests[1]["request"]["messages"]
                    self.assertEqual(
                        [m["role"] for m in second],
                        ["user", "assistant", "tool"],
                    )
                    self.assertEqual(
                        second[1]["tool_calls"][0]["id"], "call_rev_1"
                    )
                    self.assertEqual(
                        second[2]["content"],
                        tool_receipts[0]["outcome"]["content"],
                    )

    # ---- 2. cancellation ----

    def test_orchestrator_cancellation_stops_worker_and_tool(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        marker = "skeinacc-" + uuid.uuid4().hex
        command = f"sleep 5.25 # {marker}"
        task = "cancel a long running tool command"
        arrived = threading.Event()
        self.addCleanup(arrived.set)
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_sleep", command)],
                        cost="0.000001",
                        on_request=lambda request, body: arrived.set(),
                    )
                ]
            }
        )
        route = self.route()
        proc = self.start_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                )
            ],
            maxc=1,
        )
        self.assertTrue(arrived.wait(5.0), "mock did not receive request")
        thread_dir = lead / "helpers" / "one"
        self.wait_for_journal(
            thread_dir,
            lambda r: self.has_intent(r, "tool"),
            timeout=5.0,
        )
        began = time.monotonic()
        proc.send_signal(signal.SIGTERM)
        out, err = proc.communicate(timeout=5)
        elapsed = time.monotonic() - began
        self.assertLess(elapsed, 5.0)
        self.assertEqual(proc.returncode, 0, err)
        result = json.loads(out)
        self.assertEqual(
            result["error"], "stopped_by_owner: you stopped it", result
        )
        self.assertTrue(result["ran"], result)
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "stopped", sub)
        self.assertEqual(sub["why"], "the user stopped it", sub)
        self.assertEqual(sub["requests"], 1, sub)
        self.assertEqual(sub["cost"], "$0.000001", sub)

        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r["records"]],
            [
                "open",
                "terms",
                "say",
                "intent",
                "receipt",
                "intent",
                "receipt",
                "end",
            ],
        )
        self.assertEqual(
            r["ending"],
            {"state": "stopped", "why": "you stopped it", "by_user": True},
        )
        tool_receipt = r["records"][6]["outcome"]
        if tool_receipt["ran"]:
            self.assertEqual(
                tool_receipt["error"], "stopped_by_owner: you stopped it"
            )
            self.assertEqual(
                json.loads(tool_receipt["content"]),
                {
                    "error": "stopped_by_owner: you stopped it",
                    "output": "",
                },
            )
            self.assertIn("used", tool_receipt)
            self.assertNotIn("peak_rss_bytes", tool_receipt["used"])
        else:
            self.assertEqual(
                tool_receipt["error"],
                "stopped_by_owner: you stopped it before execution",
            )
            self.assertEqual(
                json.loads(tool_receipt["content"]),
                {
                    "error": (
                        "stopped_by_owner: you stopped it before execution"
                    ),
                },
            )
            self.assertNotIn("used", tool_receipt)
        end = r["records"][7]
        self.assertEqual(end["why"], "stopped")
        self.assertEqual(end["detail"], "stopped_by_owner: you stopped it")
        self.assert_request_checks(thread_dir, 1)
        self.wait_for_process(
            [str(WORKER), marker, "sleep 5.25"],
            present=False,
            timeout=4.0,
        )

    def test_direct_worker_cancellation_while_waiting_for_model(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "direct worker cancel while model waits"
        arrived = threading.Event()
        release = threading.Event()
        self.addCleanup(arrived.set)
        self.addCleanup(release.set)
        Handler.reset(
            {
                task: [
                    final(
                        "answer after delayed model",
                        cost="0.000001",
                        on_request=lambda request, body: arrived.set(),
                        wait=release,
                    )
                ]
            }
        )
        job_obj = job(
            lead,
            "one",
            task,
            self.route(),
            role="look",
            lead_role="look",
            config_dir=config,
            changes=False,
            timeout_ms=5000,
        )
        proc = self.start_worker(job_obj)
        self.assertTrue(arrived.wait(5.0), "mock did not receive request")
        thread_dir = lead / "helpers" / "one"
        self.wait_for_journal(
            thread_dir,
            lambda r: self.has_intent(r, "model"),
            timeout=5.0,
        )
        began = time.monotonic()
        proc.send_signal(signal.SIGTERM)
        try:
            out, err = proc.communicate(timeout=3)
        finally:
            release.set()
        elapsed = time.monotonic() - began
        self.assertLess(elapsed, 2.0, "worker did not cancel promptly")
        self.assertEqual(proc.returncode, 0, err)
        self.assertEqual(json.loads(out), {"ok": True})
        self.assertEqual(err, "")

        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r["records"]],
            ["open", "terms", "say", "intent", "receipt", "end"],
        )
        outcome = r["records"][4]["outcome"]
        self.assertNotEqual(outcome["status"], "completed", outcome)
        self.assertEqual(outcome["text"], "")
        self.assertEqual(
            outcome["error"], "stopped_by_owner: you stopped it"
        )
        self.assertEqual(r["records"][5]["why"], "stopped")
        self.assertEqual(
            r["records"][5]["detail"], "stopped_by_owner: you stopped it"
        )
        self.assertEqual(
            r["ending"],
            {"state": "stopped", "why": "you stopped it", "by_user": True},
        )
        self.assert_request_checks(thread_dir, 1)
        self.assertEqual(len(Handler.seen_for(task)), 1)

    # ---- 3. failed tools ----

    def test_failed_tool_invalid_arguments_and_unsupported_continue(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "invalid arguments and unsupported tools"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [
                            ("call_type", "exec", '{"command":123}'),
                            (
                                "call_extra",
                                "exec",
                                '{"command":"true","extra":1}',
                            ),
                            ("call_malformed", "exec", "not json"),
                            ("call_missing", "missing_tool", "{}"),
                        ],
                        cost="0.000001",
                    ),
                    final(
                        "recovered after invalid tools", cost="0.000002"
                    ),
                ]
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    self.route(),
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        self.assertTrue(result["ran"], result)
        self.assertIsNone(result["error"], result)
        self.assertEqual(result["requests"], 2, result)
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "recovered after invalid tools")
        self.assertEqual(sub["requests"], 2, sub)
        self.assertEqual(sub["cost"], "$0.000003", sub)

        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            r["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )
        tool_receipts = [
            record
            for record in r["records"]
            if record["kind"] == "receipt"
            and record["outcome"]["outcome"] == "tool"
        ]
        self.assertEqual(len(tool_receipts), 4)
        expected_prefixes = [
            ARGS_PREFIX,
            ARGS_PREFIX,
            ARGS_PREFIX,
            "unsupported_tool_requested: ",
        ]
        for receipt, prefix in zip(tool_receipts, expected_prefixes):
            self.assertEqual(receipt["duration_ms"], 0)
            outcome = receipt["outcome"]
            self.assertFalse(outcome["ran"], outcome)
            self.assertTrue(outcome["error"].startswith(prefix), outcome)
            self.assertEqual(
                json.loads(outcome["content"]),
                {"error": outcome["error"]},
            )
            self.assertNotIn("used", outcome)
        self.assertIn(
            "invalid type: expected a string",
            tool_receipts[0]["outcome"]["error"],
        )
        self.assertIn(
            "unknown field `extra`", tool_receipts[1]["outcome"]["error"]
        )
        self.assertIn(
            "invalid JSON", tool_receipts[2]["outcome"]["error"]
        )
        self.assertEqual(tool_receipts[3]["outcome"]["error"], UNSUPPORTED)
        self.assertEqual(
            r["records"][-1]["outcome"]["text"],
            "recovered after invalid tools",
        )

        requests = Handler.seen_for(task)
        self.assertEqual(len(requests), 2)
        messages = requests[1]["request"]["messages"]
        self.assertEqual(
            [m["role"] for m in messages],
            ["user", "assistant", "tool", "tool", "tool", "tool"],
        )
        self.assertEqual(
            [c["id"] for c in messages[1]["tool_calls"]],
            ["call_type", "call_extra", "call_malformed", "call_missing"],
        )
        self.assertEqual(
            [m["content"] for m in messages if m["role"] == "tool"],
            [receipt["outcome"]["content"] for receipt in tool_receipts],
        )
        self.assert_bodies_match(thread_dir, [task])

    def test_failed_tool_nonzero_exit_and_resource_usage_continue(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "nonzero exit command"
        command = "printf 'bad output'; printf 'err line\\n' >&2; exit 7"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_fail", command)],
                        cost="0.000001",
                    ),
                    final(
                        "recovered after nonzero exit", cost="0.000002"
                    ),
                ]
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    self.route(),
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "recovered after nonzero exit")
        self.assertEqual(sub["requests"], 2, sub)
        self.assertEqual(sub["cost"], "$0.000003", sub)

        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(r["ending"]["state"], "finished")
        tool_receipt = next(
            record
            for record in r["records"]
            if record["kind"] == "receipt"
            and record["outcome"]["outcome"] == "tool"
        )
        outcome = tool_receipt["outcome"]
        self.assertTrue(outcome["ran"], outcome)
        self.assertIsNone(outcome["error"], outcome)
        content = json.loads(outcome["content"])
        self.assertEqual(content["exit_code"], 7)
        self.assertIn("bad output", content["output"])
        self.assertIn("err line", content["output"])
        used = outcome["used"]
        for key in ("user_us", "system_us", "peak_rss_bytes"):
            self.assertIn(key, used)
            self.assertIsInstance(used[key], int)
            self.assertGreaterEqual(used[key], 0)
        requests = Handler.seen_for(task)
        messages = requests[1]["request"]["messages"]
        tool_msg = [m for m in messages if m["role"] == "tool"][0]
        self.assertEqual(tool_msg["content"], outcome["content"])
        self.assert_bodies_match(thread_dir, [task])

    def test_failed_tool_timeout_continues(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view(
                    [work], [work], timeout_seconds=1, max_output_bytes=4096
                ),
            },
        )
        task = "command timeout continues"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_timeout", "sleep 3")],
                        cost="0.000001",
                    ),
                    final(
                        "recovered after timeout", cost="0.000002"
                    ),
                ]
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    self.route(),
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "recovered after timeout")
        self.assertEqual(sub["requests"], 2, sub)
        self.assertEqual(sub["cost"], "$0.000003", sub)

        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(r["ending"]["state"], "finished")
        tool_receipt = next(
            record
            for record in r["records"]
            if record["kind"] == "receipt"
            and record["outcome"]["outcome"] == "tool"
        )
        outcome = tool_receipt["outcome"]
        self.assertTrue(outcome["ran"], outcome)
        self.assertEqual(
            outcome["error"], "timed_out: command exceeded its time limit"
        )
        content = json.loads(outcome["content"])
        self.assertEqual(
            content,
            {
                "error": "timed_out: command exceeded its time limit",
                "output": "",
            },
        )
        self.assertIn("used", outcome)
        self.assertIn("user_us", outcome["used"])
        self.assertIn("system_us", outcome["used"])
        self.assertNotIn("peak_rss_bytes", outcome["used"])
        requests = Handler.seen_for(task)
        tool_msg = [
            m for m in requests[1]["request"]["messages"]
            if m["role"] == "tool"
        ][0]
        self.assertEqual(tool_msg["content"], outcome["content"])
        self.assert_bodies_match(thread_dir, [task])

    def test_failed_tool_call_limit_continues(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "limited",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
                "limits": {
                    "max_requests": 10,
                    "max_tool_calls": 1,
                    "max_wall_seconds": 60,
                },
            },
        )
        task = "tool call limit continues"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [
                            exec_call("call_one", "printf one"),
                            exec_call("call_two", "printf two"),
                        ],
                        cost="0.000001",
                    ),
                    final(
                        "recovered after tool limit", cost="0.000002"
                    ),
                ]
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    self.route(),
                    role="limited",
                    lead_role="limited",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "recovered after tool limit")
        self.assertEqual(sub["requests"], 2, sub)
        self.assertEqual(sub["cost"], "$0.000003", sub)

        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(r["ending"]["state"], "finished")
        tool_receipts = [
            record
            for record in r["records"]
            if record["kind"] == "receipt"
            and record["outcome"]["outcome"] == "tool"
        ]
        self.assertEqual(len(tool_receipts), 2)
        first = tool_receipts[0]["outcome"]
        second = tool_receipts[1]["outcome"]
        self.assertTrue(first["ran"], first)
        self.assertIsNone(first["error"], first)
        self.assertEqual(
            json.loads(first["content"]),
            {"exit_code": 0, "output": "one"},
        )
        self.assertFalse(second["ran"], second)
        self.assertEqual(second["error"], LIMIT_ONE)
        self.assertEqual(
            json.loads(second["content"]), {"error": LIMIT_ONE}
        )
        self.assertNotIn("used", second)
        requests = Handler.seen_for(task)
        tool_msgs = [
            m for m in requests[1]["request"]["messages"]
            if m["role"] == "tool"
        ]
        self.assertEqual(
            [m["content"] for m in tool_msgs],
            [first["content"], second["content"]],
        )
        self.assert_bodies_match(thread_dir, [task])

    # ---- 4. interrupted workers ----

    def test_interrupted_model_worker_and_continuation(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        route = self.route()
        task1 = "interrupt during model request"
        task2 = "continue after model interruption"
        arrived = threading.Event()
        release = threading.Event()
        self.addCleanup(arrived.set)
        self.addCleanup(release.set)
        Handler.reset(
            {
                task1: [
                    final(
                        "never delivered",
                        cost="0.000001",
                        on_request=lambda request, body: arrived.set(),
                        wait=release,
                    )
                ]
            }
        )
        job_obj = job(
            lead,
            "one",
            task1,
            route,
            role="look",
            lead_role="look",
            config_dir=config,
            changes=False,
            timeout_ms=5000,
        )
        proc = self.start_worker(job_obj)
        self.assertTrue(arrived.wait(5.0), "mock did not receive request")
        thread_dir = lead / "helpers" / "one"
        before = self.wait_for_journal(
            thread_dir,
            lambda r: self.has_intent(r, "model"),
            timeout=5.0,
        )
        self.assertEqual(
            [record["kind"] for record in before["records"]],
            ["open", "terms", "say", "intent"],
        )
        proc.kill()
        proc.communicate(timeout=5)
        release.set()

        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r["records"]],
            ["open", "terms", "say", "intent"],
        )
        self.assertEqual(
            r["ending"],
            {
                "state": "stopped",
                "why": "request interrupted; delivery and outcome unknown",
                "by_user": False,
            },
        )
        checked = self.assert_bodies_match(thread_dir, [task1])
        self.assertEqual(len(checked["checks"]), 1)
        self.assertEqual(Handler.take_errors(), [])

        Handler.reset(
            {task2: [final("continued after model interruption", cost="0.000002")]}
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task2,
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "continued after model interruption")
        self.assertEqual(sub["requests"], 1, sub)
        self.assertEqual(sub["cost"], "$0.000002", sub)

        r2 = self.rust_read(thread_dir)
        self.assertTrue(r2["ok"], r2)
        self.assertEqual(r2["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r2["records"]],
            [
                "open",
                "terms",
                "say",
                "intent",
                "say",
                "intent",
                "receipt",
            ],
        )
        self.assertEqual(
            sum(1 for rec in r2["records"] if rec["kind"] == "open"), 1
        )
        self.assertEqual(
            sum(1 for rec in r2["records"] if rec["kind"] == "terms"), 1
        )
        self.assertEqual(
            r2["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )
        self.assertEqual(
            r2["records"][-1]["outcome"]["text"],
            "continued after model interruption",
        )
        checked = self.assert_request_checks(thread_dir, 2)
        requests = Handler.seen_for(task2)
        self.assertEqual(len(requests), 1)
        self.assertEqual(requests[0]["text"], checked["checks"][1]["body"])
        self.assertEqual(
            [
                (m["role"], m["content"])
                for m in requests[0]["request"]["messages"]
            ],
            [("user", task1), ("user", task2)],
        )

    def test_interrupted_tool_worker_and_continuation(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        route = self.route()
        task1 = "interrupt during tool execution"
        task2 = "continue after tool interruption"
        marker = "skeinacc-" + uuid.uuid4().hex
        command = f"sleep 1.5 # {marker}"
        Handler.reset(
            {
                task1: [
                    tool_response(
                        [exec_call("call_slow", command)],
                        cost="0.000001",
                    )
                ]
            }
        )
        job_obj = job(
            lead,
            "one",
            task1,
            route,
            role="look",
            lead_role="look",
            config_dir=config,
            changes=False,
            timeout_ms=5000,
        )
        proc = self.start_worker(job_obj)
        thread_dir = lead / "helpers" / "one"
        before = self.wait_for_journal(
            thread_dir,
            lambda r: self.has_intent(r, "tool"),
            timeout=5.0,
        )
        self.assertEqual(
            [record["kind"] for record in before["records"]],
            ["open", "terms", "say", "intent", "receipt", "intent"],
        )
        self.wait_for_process([marker], present=True, timeout=3.0)
        proc.kill()
        proc.communicate(timeout=5)
        self.wait_for_process(
            [marker, "sleep 1.5"], present=False, timeout=4.0
        )

        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r["records"]],
            ["open", "terms", "say", "intent", "receipt", "intent"],
        )
        self.assertEqual(
            r["ending"],
            {
                "state": "stopped",
                "why": "command interrupted; execution and outcome unknown",
                "by_user": False,
            },
        )
        checked = self.assert_bodies_match(thread_dir, [task1])
        self.assertEqual(len(checked["checks"]), 1)
        self.assertEqual(Handler.take_errors(), [])

        Handler.reset(
            {task2: [final("continued after tool interruption", cost="0.000002")]}
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task2,
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "continued after tool interruption")
        self.assertEqual(sub["requests"], 1, sub)
        self.assertEqual(sub["cost"], "$0.000002", sub)

        r2 = self.rust_read(thread_dir)
        self.assertTrue(r2["ok"], r2)
        self.assertEqual(r2["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r2["records"]],
            [
                "open",
                "terms",
                "say",
                "intent",
                "receipt",
                "intent",
                "say",
                "intent",
                "receipt",
            ],
        )
        self.assertEqual(
            sum(1 for rec in r2["records"] if rec["kind"] == "open"), 1
        )
        self.assertEqual(
            sum(1 for rec in r2["records"] if rec["kind"] == "terms"), 1
        )
        self.assertEqual(
            r2["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )
        checked = self.assert_request_checks(thread_dir, 2)
        requests = Handler.seen_for(task2)
        self.assertEqual(len(requests), 1)
        self.assertEqual(requests[0]["text"], checked["checks"][1]["body"])
        messages = requests[0]["request"]["messages"]
        self.assertEqual(
            [m["role"] for m in messages],
            ["user", "assistant", "tool", "user"],
        )
        self.assertEqual(messages[1]["tool_calls"][0]["id"], "call_slow")
        self.assertEqual(messages[2]["content"], OUTCOME_UNKNOWN)
        self.assertEqual(messages[3]["content"], task2)
        self.assertEqual(
            r2["records"][-1]["outcome"]["text"],
            "continued after tool interruption",
        )

    # ---- 5. accounting ----

    def test_accounting_unknown_cost_mixed_and_all_unknown(self):
        for name, cost, expected_cost, expected_requests in [
            ("mixed", None, "$0.000001 and 1 at unknown cost", 2),
            ("allunknown", "not-a-number", "unknown cost", 1),
        ]:
            with self.subTest(case=name):
                lead, dirs = self.new_lead(("work",))
                work = dirs["work"]
                config = lead / "config"
                self.write_role(
                    config,
                    "look",
                    {
                        "routes": ["mock"],
                        "view": self.view([work], [work], timeout_seconds=5),
                    },
                )
                route = self.route(billing="metered")
                if name == "mixed":
                    task = "accounting mixed unknown cost"
                    script = [
                        tool_response(
                            [exec_call("call_cost", "true")],
                            cost="0.000001",
                        ),
                        final("done mixed", cost=None),
                    ]
                else:
                    task = "accounting all unknown cost"
                    script = [final("done unknown", cost="not-a-number")]
                Handler.reset({task: script})
                result = self.run_lead(
                    lead,
                    [
                        job(
                            lead,
                            "one",
                            task,
                            route,
                            role="look",
                            lead_role="look",
                            config_dir=config,
                            changes=False,
                        )
                    ],
                )
                self.assertTrue(result["ran"], result)
                self.assertIsNone(result["error"], result)
                self.assertEqual(
                    result["requests"], expected_requests, result
                )
                sub = self.subagent(result, "one")
                self.assertEqual(sub["state"], "finished", sub)
                self.assertEqual(sub["requests"], expected_requests, sub)
                self.assertEqual(sub["cost"], expected_cost, sub)

                thread_dir = lead / "helpers" / "one"
                r = self.rust_read(thread_dir)
                self.assertTrue(r["ok"], r)
                self.assertEqual(r["tail"], {"kind": "clean"})
                self.assertEqual(
                    r["ending"],
                    {"state": "finished", "why": None, "by_user": False},
                )
                model_receipts = [
                    record
                    for record in r["records"]
                    if record["kind"] == "receipt"
                    and record["outcome"]["outcome"] == "model"
                ]
                billing = [
                    receipt["outcome"]["billing"]
                    for receipt in model_receipts
                ]
                if name == "mixed":
                    self.assertEqual(
                        billing[0],
                        {"status": "settled", "cost_picos": 1000000},
                    )
                    self.assertEqual(billing[1]["status"], "unknown")
                else:
                    self.assertEqual(billing[0]["status"], "unknown")
                self.assert_bodies_match(thread_dir, [task])
                self.assertEqual(Handler.take_errors(), [])

    def test_accounting_tool_resource_usage_recorded(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "tool resource usage"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_usage", "printf usage")],
                        cost="0.000001",
                    ),
                    final("done usage", cost="0.000002"),
                ]
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    self.route(),
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        self.assertEqual(self.subagent(result, "one")["cost"], "$0.000003")
        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        receipt = next(
            record
            for record in r["records"]
            if record["kind"] == "receipt"
            and record["outcome"]["outcome"] == "tool"
        )
        outcome = receipt["outcome"]
        self.assertTrue(outcome["ran"], outcome)
        self.assertIsNone(outcome["error"], outcome)
        used = outcome["used"]
        self.assertEqual(
            set(used), {"peak_rss_bytes", "system_us", "user_us"}
        )
        for value in used.values():
            self.assertIsInstance(value, int)
            self.assertGreaterEqual(value, 0)
        self.assert_bodies_match(thread_dir, [task])

    # ---- 6. role enforcement ----

    def test_role_delegation_policy_and_by_user(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        lead_view = self.view([work], [work])
        self.write_role(
            config,
            "leaddisabled",
            {
                "routes": ["mock"],
                "auto_delegate": False,
                "delegate_roles": ["spec"],
                "view": lead_view,
            },
        )
        self.write_role(
            config,
            "leadnotallowed",
            {
                "routes": ["mock"],
                "auto_delegate": True,
                "delegate_roles": [],
                "view": lead_view,
            },
        )
        self.write_role(
            config,
            "spec",
            {"routes": ["mock"], "view": self.view([work], [])},
        )
        route = self.route()
        Handler.reset({})

        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    "auto delegation disabled",
                    route,
                    role="spec",
                    lead_role="leaddisabled",
                    config_dir=config,
                    by_user=False,
                )
            ],
        )
        self.assertFalse(result["ran"], result)
        self.assertEqual(result["error"], "no_answer: no subagent finished")
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "not sent", sub)
        self.assertEqual(
            sub["why"],
            "role_selection_disabled: automatic specialist role "
            "selection is disabled for this role",
            sub,
        )
        self.assertFalse(
            (lead / "helpers" / "one" / "journal.hlog").exists()
        )

        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "two",
                    "auto delegation not allowed",
                    route,
                    role="spec",
                    lead_role="leadnotallowed",
                    config_dir=config,
                    by_user=False,
                )
            ],
        )
        sub = self.subagent(result, "two")
        self.assertEqual(sub["state"], "not sent", sub)
        self.assertEqual(
            sub["why"],
            'role_not_allowed: role "spec" is not allowed for delegation '
            'by role "leadnotallowed"',
            sub,
        )
        self.assertFalse(
            (lead / "helpers" / "two" / "journal.hlog").exists()
        )

        Handler.reset(
            {
                "by user allowed": [
                    final("user delegated answer", cost="0.000001")
                ]
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "three",
                    "by user allowed",
                    route,
                    role="spec",
                    lead_role="leaddisabled",
                    config_dir=config,
                    by_user=True,
                )
            ],
        )
        sub = self.subagent(result, "three")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "user delegated answer", sub)
        self.assertEqual(sub["requests"], 1, sub)
        self.assertEqual(sub["cost"], "$0.000001", sub)
        r = self.rust_read(lead / "helpers" / "three")
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(r["ending"]["state"], "finished")

    def test_role_route_authorization(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "leadall",
            {
                "routes": ["mock"],
                "auto_delegate": True,
                "delegate_roles": ["specnoroute", "specroute"],
                "view": self.view([work], [work]),
            },
        )
        self.write_role(
            config,
            "specnoroute",
            {"routes": ["other"], "view": self.view([work], [])},
        )
        self.write_role(
            config,
            "specroute",
            {"routes": ["mock"], "view": self.view([work], [])},
        )
        self.write_role(
            config,
            "leadnoroute",
            {
                "routes": ["other"],
                "auto_delegate": True,
                "delegate_roles": ["specroute"],
                "view": self.view([work], [work]),
            },
        )
        route = self.route()
        Handler.reset({})

        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    "route denied by role",
                    route,
                    role="specnoroute",
                    lead_role="leadall",
                    config_dir=config,
                    by_user=True,
                )
            ],
        )
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "not sent", sub)
        self.assertEqual(
            sub["why"],
            'route "mock" is not authorized by role "specnoroute"',
            sub,
        )
        self.assertFalse(
            (lead / "helpers" / "one" / "journal.hlog").exists()
        )

        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "two",
                    "route denied by lead",
                    route,
                    role="specroute",
                    lead_role="leadnoroute",
                    config_dir=config,
                    by_user=True,
                )
            ],
        )
        sub = self.subagent(result, "two")
        self.assertEqual(sub["state"], "not sent", sub)
        self.assertEqual(
            sub["why"],
            'route "mock" is not authorized by lead role "leadnoroute"',
            sub,
        )
        self.assertFalse(
            (lead / "helpers" / "two" / "journal.hlog").exists()
        )

    def test_role_view_disjoint_and_nested_intersection(self):
        lead, dirs = self.new_lead(("work1", "work2", "work1/sub"))
        work1 = dirs["work1"]
        work2 = dirs["work2"]
        subdir = dirs["work1/sub"]
        config = lead / "config"
        self.write_role(
            config,
            "leaddisjoint",
            {
                "routes": ["mock"],
                "auto_delegate": True,
                "delegate_roles": ["specdisjoint"],
                "view": self.view([work1], [work1]),
            },
        )
        self.write_role(
            config,
            "specdisjoint",
            {"routes": ["mock"], "view": self.view([work2], [work2])},
        )
        self.write_role(
            config,
            "leadnested",
            {
                "routes": ["mock"],
                "auto_delegate": True,
                "delegate_roles": ["specnested"],
                "view": self.view([work1], [work1]),
            },
        )
        self.write_role(
            config,
            "specnested",
            {"routes": ["mock"], "view": self.view([subdir], [subdir])},
        )
        route = self.route()
        Handler.reset({})

        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    "disjoint views",
                    route,
                    role="specdisjoint",
                    lead_role="leaddisjoint",
                    config_dir=config,
                    by_user=False,
                )
            ],
        )
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "not sent", sub)
        self.assertEqual(
            sub["why"],
            "specialist role shares no readable directories with the lead",
            sub,
        )
        self.assertFalse(
            (lead / "helpers" / "one" / "journal.hlog").exists()
        )

        task = "nested views"
        Handler.reset(
            {task: [final("nested answer", cost="0.000001")]}
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "two",
                    task,
                    route,
                    role="specnested",
                    lead_role="leadnested",
                    config_dir=config,
                    changes=True,
                    by_user=False,
                )
            ],
        )
        sub = self.subagent(result, "two")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "nested answer", sub)
        thread_dir = lead / "helpers" / "two"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(r["ending"]["state"], "finished")
        terms = r["records"][1]
        self.assertEqual(terms["reads"], [str(subdir)])
        self.assertEqual(terms["writes"], [str(subdir)])
        self.assert_bodies_match(thread_dir, [task])

    def test_role_read_only_enforcement_and_write_allowed(self):
        command = "printf x > out.txt"
        for name, changes, task, expected in [
            ("readonly", False, "write denied read-only", None),
            ("write", True, "write allowed changes", "x"),
        ]:
            with self.subTest(case=name):
                lead, dirs = self.new_lead(("work",))
                work = dirs["work"]
                config = lead / "config"
                self.write_role(
                    config,
                    "look",
                    {
                        "routes": ["mock"],
                        "view": self.view(
                            [work], [work], timeout_seconds=5,
                            max_output_bytes=4096,
                        ),
                    },
                )
                Handler.reset(
                    {
                        task: [
                            tool_response(
                                [exec_call("call_write", command)],
                                cost="0.000001",
                            ),
                            final(
                                f"continued after {name}", cost="0.000002"
                            ),
                        ]
                    }
                )
                result = self.run_lead(
                    lead,
                    [
                        job(
                            lead,
                            "one",
                            task,
                            self.route(),
                            role="look",
                            lead_role="look",
                            config_dir=config,
                            changes=changes,
                        )
                    ],
                )
                sub = self.subagent(result, "one")
                self.assertEqual(sub["state"], "finished", sub)
                self.assertEqual(sub["answer"], f"continued after {name}")
                self.assertEqual(sub["requests"], 2, sub)
                self.assertEqual(sub["cost"], "$0.000003", sub)
                out = work / "out.txt"
                thread_dir = lead / "helpers" / "one"
                r = self.rust_read(thread_dir)
                self.assertTrue(r["ok"], r)
                self.assertEqual(r["tail"], {"kind": "clean"})
                self.assertEqual(r["ending"]["state"], "finished")
                terms = r["records"][1]
                self.assertEqual(terms["reads"], [str(work)])
                tool_receipt = next(
                    record
                    for record in r["records"]
                    if record["kind"] == "receipt"
                    and record["outcome"]["outcome"] == "tool"
                )
                outcome = tool_receipt["outcome"]
                self.assertTrue(outcome["ran"], outcome)
                content = json.loads(outcome["content"])
                if expected is None:
                    self.assertNotIn("writes", terms)
                    self.assertFalse(out.exists())
                    self.assertIsNone(outcome["error"], outcome)
                    self.assertNotEqual(content["exit_code"], 0, content)
                else:
                    self.assertEqual(terms["writes"], [str(work)])
                    self.assertTrue(out.is_file())
                    self.assertEqual(out.read_text(), expected)
                    self.assertIsNone(outcome["error"], outcome)
                    self.assertEqual(content["exit_code"], 0, content)
                self.assert_bodies_match(thread_dir, [task])
                self.assertEqual(Handler.take_errors(), [])

    def test_role_limits_intersection_requests_tool_calls_and_wall(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        base_view = self.view([work], [work], timeout_seconds=5)
        self.write_role(
            config,
            "limitedreq",
            {
                "routes": ["mock"],
                "view": base_view,
                "limits": {
                    "max_requests": 10,
                    "max_tool_calls": 40,
                    "max_wall_seconds": 60,
                },
            },
        )
        self.write_role(
            config,
            "limitedtools",
            {
                "routes": ["mock"],
                "view": base_view,
                "limits": {
                    "max_requests": 20,
                    "max_tool_calls": 10,
                    "max_wall_seconds": 60,
                },
            },
        )
        self.write_role(
            config,
            "limitedwall",
            {
                "routes": ["mock"],
                "view": base_view,
                "limits": {
                    "max_requests": 20,
                    "max_tool_calls": 40,
                    "max_wall_seconds": 1,
                },
            },
        )
        route = self.route()

        task = "request limit intersection"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_r1", "true")], cost="0.000001"
                    ),
                    tool_response(
                        [exec_call("call_r2", "true")], cost="0.000002"
                    ),
                ]
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    route,
                    role="limitedreq",
                    lead_role="limitedreq",
                    config_dir=config,
                    requests=2,
                    changes=False,
                )
            ],
        )
        self.assertEqual(len(Handler.seen_for(task)), 2)
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "stopped", sub)
        self.assertEqual(
            sub["why"],
            "the role allows 2 requests for one turn "
            "(max_requests in its file)",
            sub,
        )
        self.assertEqual(sub["requests"], 2, sub)
        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(r["ending"]["state"], "stopped")
        self.assertEqual(r["ending"]["by_user"], False)
        self.assertEqual(r["ending"]["why"], sub["why"])
        end = r["records"][-1]
        self.assertEqual(end["kind"], "end")
        self.assertEqual(end["why"], "limit")
        self.assertEqual(
            end["detail"],
            "request_limit_exceeded: the role allows 2 requests for one "
            "turn (max_requests in its file)",
        )
        self.assert_bodies_match(thread_dir, [task])

        task = "tool limit intersection"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [
                            exec_call("call_t1", "printf one"),
                            exec_call("call_t2", "printf two"),
                        ],
                        cost="0.000001",
                    ),
                    final("after job tool limit", cost="0.000002"),
                ]
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "two",
                    task,
                    route,
                    role="limitedtools",
                    lead_role="limitedtools",
                    config_dir=config,
                    tool_calls=1,
                    changes=False,
                )
            ],
        )
        sub = self.subagent(result, "two")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "after job tool limit")
        thread_dir = lead / "helpers" / "two"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        tool_receipts = [
            record
            for record in r["records"]
            if record["kind"] == "receipt"
            and record["outcome"]["outcome"] == "tool"
        ]
        self.assertTrue(tool_receipts[0]["outcome"]["ran"])
        self.assertFalse(tool_receipts[1]["outcome"]["ran"])
        self.assertEqual(
            tool_receipts[1]["outcome"]["error"], LIMIT_ONE
        )
        self.assert_bodies_match(thread_dir, [task])

        task = "wall limit intersection"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_wall", "true")],
                        cost="0.000001",
                        delay=1.3,
                    )
                ]
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "three",
                    task,
                    route,
                    role="limitedwall",
                    lead_role="limitedwall",
                    config_dir=config,
                    seconds=60,
                    changes=False,
                )
            ],
        )
        self.assertEqual(len(Handler.seen_for(task)), 1)
        sub = self.subagent(result, "three")
        self.assertEqual(sub["state"], "stopped", sub)
        self.assertEqual(
            sub["why"],
            "exceeded the turn wall-time limit (max_wall_seconds)",
            sub,
        )
        self.assertEqual(sub["requests"], 1, sub)
        thread_dir = lead / "helpers" / "three"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r["records"]],
            ["open", "terms", "say", "intent", "receipt", "end"],
        )
        self.assertEqual(r["ending"]["state"], "stopped")
        self.assertEqual(r["ending"]["why"], sub["why"])
        end = r["records"][-1]
        self.assertEqual(end["why"], "limit")
        self.assertEqual(
            end["detail"],
            "wall_time_exceeded: exceeded the turn wall-time limit "
            "(max_wall_seconds)",
        )
        self.assert_bodies_match(thread_dir, [task])

    # ---- 7. run lock, continuation revalidation, limits, new fields ----

    def test_run_lock_rejects_second_worker_and_preserves_journal(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "lock held while waiting for model"
        arrived = threading.Event()
        release = threading.Event()
        self.addCleanup(arrived.set)
        self.addCleanup(release.set)
        Handler.reset(
            {
                task: [
                    final(
                        "answer after lock release",
                        cost="0.000001",
                        on_request=lambda request, body: arrived.set(),
                        wait=release,
                    )
                ]
            }
        )
        route = self.route()
        job_a = job(
            lead,
            "one",
            task,
            route,
            role="look",
            lead_role="look",
            config_dir=config,
            changes=False,
            timeout_ms=5000,
        )
        proc_a = self.start_worker(job_a)
        self.assertTrue(arrived.wait(5.0), "mock did not receive request")
        thread_dir = lead / "helpers" / "one"
        before = self.wait_for_journal(
            thread_dir,
            lambda r: self.has_intent(r, "model"),
            timeout=5.0,
        )
        before_count = len(before["records"])

        job_b = job(
            lead,
            "one",
            "second worker must be locked out",
            route,
            role="look",
            lead_role="look",
            config_dir=config,
            changes=False,
        )
        blocked = self.run_worker(job_b)
        self.assertEqual(blocked.returncode, 1, blocked.stderr)
        self.assertEqual(blocked.stdout, "")
        self.assertEqual(
            json.loads(blocked.stderr)["error"],
            "writer_locked: another process is using this thread",
        )
        self.assertEqual(Handler.seen_for(job_b["task"]), [])
        during = self.rust_read(thread_dir)
        self.assertTrue(during["ok"], during)
        self.assertEqual(during["tail"], {"kind": "clean"})
        self.assertEqual(len(during["records"]), before_count)
        self.assertEqual(during["records"], before["records"])

        release.set()
        out, err = proc_a.communicate(timeout=5)
        self.assertEqual(proc_a.returncode, 0, err)
        self.assertEqual(json.loads(out), {"ok": True})
        self.assertEqual(err, "")
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r["records"]],
            ["open", "terms", "say", "intent", "receipt"],
        )
        self.assertEqual(
            r["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )
        self.assertEqual(
            r["records"][4]["outcome"]["text"], "answer after lock release"
        )
        self.assertEqual(
            [rec["text"] for rec in r["records"] if rec["kind"] == "say"],
            [task],
        )
        self.assert_request_checks(thread_dir, 1)
        self.assertEqual(len(Handler.seen_for(task)), 1)

    def test_continuation_rejects_wrong_role_before_say(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        for role in ("look", "other"):
            self.write_role(
                config,
                role,
                {
                    "routes": ["mock"],
                    "view": self.view([work], [work], timeout_seconds=5),
                },
            )
        route = self.route()
        Handler.reset({"first task": [final("first answer")]})
        self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    "first task",
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                )
            ],
        )
        thread_dir = lead / "helpers" / "one"
        before = self.rust_read(thread_dir)
        Handler.reset({})
        bad = job(
            lead,
            "one",
            "second task",
            route,
            role="other",
            lead_role="other",
            config_dir=config,
        )
        proc = self.run_worker(bad)
        self.assertEqual(proc.returncode, 1, proc.stderr)
        self.assertEqual(
            json.loads(proc.stderr)["error"],
            'this thread uses role "look"',
        )
        self.assertEqual(Handler.seen, [])
        after = self.rust_read(thread_dir)
        self.assertTrue(after["ok"], after)
        self.assertEqual(after["tail"], {"kind": "clean"})
        self.assertEqual(after["records"], before["records"])

    def test_continuation_rejects_changed_route_before_say(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock", "other"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        route = self.route()
        Handler.reset({"first task": [final("first answer")]})
        self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    "first task",
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                )
            ],
        )
        thread_dir = lead / "helpers" / "one"
        before = self.rust_read(thread_dir)
        variants = []
        changed = self.route()
        changed["base_url"] = (
            f"http://127.0.0.1:{self.port}/v2"
        )
        variants.append(("base_url", changed, "mock"))
        changed = self.route()
        changed["name"] = "other"
        variants.append(("name", changed, "other"))
        changed = self.route()
        changed["model"] = "other-model"
        variants.append(("model", changed, "mock"))
        changed = self.route(billing="metered")
        variants.append(("billing", changed, "mock"))
        changed = self.route()
        changed["effort"] = "high"
        variants.append(("effort", changed, "mock"))
        for field, bad_route, shown_name in variants:
            with self.subTest(field=field):
                Handler.reset({})
                bad = job(
                    lead,
                    "one",
                    "second task",
                    bad_route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                )
                proc = self.run_worker(bad)
                self.assertEqual(proc.returncode, 1, proc.stderr)
                self.assertEqual(
                    json.loads(proc.stderr)["error"],
                    f'route "{shown_name}" does not match the '
                    "recorded route; nothing was sent",
                )
                self.assertEqual(Handler.seen, [])
                after = self.rust_read(thread_dir)
                self.assertTrue(after["ok"], after)
                self.assertEqual(after["tail"], {"kind": "clean"})
                self.assertEqual(after["records"], before["records"])

    def test_continuation_route_stream_setting_revalidated(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        route_false = self.route(stream=False)
        Handler.reset({"stream false first": [final("false first answer")]})
        self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    "stream false first",
                    route_false,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        thread_false = lead / "helpers" / "one"
        before = self.rust_read(thread_false)
        self.assertEqual(
            before["records"][1]["route"].get("settings"), {}
        )
        Handler.reset({})
        proc = self.run_worker(
            job(
                lead,
                "one",
                "stream true rejected",
                self.route(stream=True),
                role="look",
                lead_role="look",
                config_dir=config,
                changes=False,
            )
        )
        self.assertEqual(proc.returncode, 1, proc.stderr)
        self.assertEqual(
            json.loads(proc.stderr)["error"],
            'route "mock" does not match the recorded route; '
            "nothing was sent",
        )
        self.assertEqual(Handler.seen, [])
        after = self.rust_read(thread_false)
        self.assertTrue(after["ok"], after)
        self.assertEqual(after["tail"], {"kind": "clean"})
        self.assertEqual(after["records"], before["records"])

        route_true = self.route(stream=True)
        Handler.reset({"stream true first": [final("true first answer")]})
        self.run_lead(
            lead,
            [
                job(
                    lead,
                    "streamy",
                    "stream true first",
                    route_true,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        thread_true = lead / "helpers" / "streamy"
        first_true = self.rust_read(thread_true)
        self.assertEqual(
            first_true["records"][1]["route"].get("settings"),
            {"stream": True},
        )
        Handler.reset({"stream true second": [final("true second answer")]})
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "streamy",
                    "stream true second",
                    route_true,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        sub = self.subagent(result, "streamy")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "true second answer", sub)
        self.assertEqual(sub["requests"], 1, sub)
        self.assertEqual(len(Handler.seen_for("stream true second")), 1)
        r = self.rust_read(thread_true)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            sum(1 for rec in r["records"] if rec["kind"] == "terms"), 1
        )
        self.assert_request_checks(thread_true, 2)

    def test_continuation_writable_thread_keeps_writes(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        route = self.route()
        Handler.reset({"first writable": [final("first writable answer")]})
        self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    "first writable",
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=True,
                )
            ],
        )
        first = self.rust_read(lead / "helpers" / "one")
        self.assertEqual(first["records"][1]["writes"], [str(work)])

        task = "second writable"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_second", "printf second > second.txt")],
                        cost="0.000001",
                    ),
                    final("second writable answer", cost="0.000002"),
                ]
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=True,
                )
            ],
        )
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "second writable answer", sub)
        self.assertEqual(sub["requests"], 2, sub)
        self.assertEqual(sub["cost"], "$0.000003", sub)
        self.assertEqual((work / "second.txt").read_text(), "second")
        r = self.rust_read(lead / "helpers" / "one")
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            sum(1 for rec in r["records"] if rec["kind"] == "terms"), 1
        )
        terms = next(rec for rec in r["records"] if rec["kind"] == "terms")
        self.assertEqual(terms["writes"], [str(work)])
        tool_receipt = next(
            rec
            for rec in r["records"]
            if rec["kind"] == "receipt"
            and rec["outcome"]["outcome"] == "tool"
        )
        self.assertTrue(tool_receipt["outcome"]["ran"], tool_receipt)
        self.assertEqual(
            json.loads(tool_receipt["outcome"]["content"]),
            {"exit_code": 0, "output": ""},
        )
        self.assertEqual(
            r["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )

    def test_continuation_rejects_writable_thread_changes_false(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        route = self.route()
        Handler.reset({"first writable": [final("first writable answer")]})
        self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    "first writable",
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=True,
                )
            ],
        )
        thread_dir = lead / "helpers" / "one"
        before = self.rust_read(thread_dir)
        Handler.reset({})
        proc = self.run_worker(
            job(
                lead,
                "one",
                "rejected writable continuation",
                route,
                role="look",
                lead_role="look",
                config_dir=config,
                changes=False,
            )
        )
        self.assertEqual(proc.returncode, 1, proc.stderr)
        self.assertEqual(
            json.loads(proc.stderr)["error"],
            'subagent "one" is writable; use a new subagent name '
            "to change write access",
        )
        self.assertEqual(Handler.seen, [])
        after = self.rust_read(thread_dir)
        self.assertTrue(after["ok"], after)
        self.assertEqual(after["tail"], {"kind": "clean"})
        self.assertEqual(after["records"], before["records"])

    def test_continuation_write_access_bypass_cannot_escape_sub02(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        route = self.route()
        Handler.reset({"first writable": [final("first writable answer")]})
        self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    "first writable",
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=True,
                )
            ],
        )
        thread_dir = lead / "helpers" / "one"
        before = self.rust_read(thread_dir)
        Handler.reset(
            {
                "attempt escape": [
                    tool_response(
                        [
                            exec_call(
                                "call_escape",
                                "printf escaped > escaped.txt",
                            )
                        ],
                        cost="0.000001",
                    ),
                    final("should not be reached", cost="0.000002"),
                ],
                "readonly peer": [final("peer answer", cost="0.000001")],
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    "attempt escape",
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                ),
                job(
                    lead,
                    "two",
                    "readonly peer",
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                ),
            ],
            maxc=2,
        )
        rejected = self.subagent(result, "one")
        self.assertEqual(rejected["state"], "not sent", rejected)
        self.assertEqual(
            rejected["why"],
            'subagent "one" is writable; use a new subagent name '
            "to change write access",
        )
        peer = self.subagent(result, "two")
        self.assertEqual(peer["state"], "finished", peer)
        self.assertFalse((work / "escaped.txt").exists())
        self.assertEqual(Handler.seen_for("attempt escape"), [])
        self.assertEqual(Handler.take_errors(), [])
        after = self.rust_read(thread_dir)
        self.assertTrue(after["ok"], after)
        self.assertEqual(after["tail"], {"kind": "clean"})
        self.assertEqual(after["records"], before["records"])

    def test_continuation_read_only_thread_stays_read_only(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        route = self.route()
        Handler.reset({"first readonly": [final("first readonly answer")]})
        self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    "first readonly",
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        first = self.rust_read(lead / "helpers" / "one")
        self.assertNotIn("writes", first["records"][1])

        task = "second readonly"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_ro", "printf x > out.txt")],
                        cost="0.000001",
                    ),
                    final("second readonly answer", cost="0.000002"),
                ]
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "second readonly answer", sub)
        self.assertEqual(sub["requests"], 2, sub)
        self.assertFalse((work / "out.txt").exists())
        r = self.rust_read(lead / "helpers" / "one")
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            sum(1 for rec in r["records"] if rec["kind"] == "terms"), 1
        )
        terms = next(rec for rec in r["records"] if rec["kind"] == "terms")
        self.assertNotIn("writes", terms)
        tool_receipt = next(
            rec
            for rec in r["records"]
            if rec["kind"] == "receipt"
            and rec["outcome"]["outcome"] == "tool"
        )
        self.assertTrue(tool_receipt["outcome"]["ran"], tool_receipt)
        content = json.loads(tool_receipt["outcome"]["content"])
        self.assertNotEqual(content["exit_code"], 0, content)
        self.assertEqual(
            r["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )

    def test_continuation_rejects_read_only_thread_changes_true(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        route = self.route()
        Handler.reset({"first readonly": [final("first readonly answer")]})
        self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    "first readonly",
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        thread_dir = lead / "helpers" / "one"
        before = self.rust_read(thread_dir)
        Handler.reset({})
        proc = self.run_worker(
            job(
                lead,
                "one",
                "rejected read-only continuation",
                route,
                role="look",
                lead_role="look",
                config_dir=config,
                changes=True,
            )
        )
        self.assertEqual(proc.returncode, 1, proc.stderr)
        self.assertEqual(
            json.loads(proc.stderr)["error"],
            'subagent "one" is read-only; use a new subagent name '
            "to change write access",
        )
        self.assertEqual(Handler.seen, [])
        after = self.rust_read(thread_dir)
        self.assertTrue(after["ok"], after)
        self.assertEqual(after["tail"], {"kind": "clean"})
        self.assertEqual(after["records"], before["records"])

    def test_continuation_uses_recorded_system_and_folder(self):
        lead, dirs = self.new_lead(("work", "other"))
        work = dirs["work"]
        other = dirs["other"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "system_prompt": "recorded system prompt",
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        route = self.route()
        Handler.reset({"system first": [final("first system answer")]})
        self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    "system first",
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        thread_dir = lead / "helpers" / "one"
        first = self.rust_read(thread_dir)
        self.assertEqual(
            first["records"][1]["system"], "recorded system prompt"
        )
        recorded_folder = first["records"][1]["folder"]

        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "system_prompt": "changed system prompt",
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "system second"
        Handler.reset({task: [final("second system answer")]})
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    route,
                    role="look",
                    lead_role="look",
                    folder=other,
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "finished", sub)
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            sum(1 for rec in r["records"] if rec["kind"] == "terms"), 1
        )
        terms = next(rec for rec in r["records"] if rec["kind"] == "terms")
        self.assertEqual(terms["system"], "recorded system prompt")
        self.assertEqual(terms["folder"], recorded_folder)
        last_intent = [
            rec for rec in r["records"] if rec["kind"] == "intent"
        ][-1]
        self.assertEqual(
            last_intent["effect"]["system"], "recorded system prompt"
        )
        request = Handler.seen_for(task)[0]["request"]
        self.assertEqual(
            request["messages"][0]["role"], "system"
        )
        self.assertEqual(
            request["messages"][0]["content"], "recorded system prompt"
        )

    def test_continuation_rejects_recorded_view_no_longer_allowed(self):
        lead, dirs = self.new_lead(("work1", "work2", "work1/sub"))
        work1 = dirs["work1"]
        work2 = dirs["work2"]
        subdir = dirs["work1/sub"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work1], [work1], timeout_seconds=5),
            },
        )
        route = self.route()
        Handler.reset(
            {
                "read thread first": [final("read first")],
                "write thread first": [final("write first")],
            }
        )
        self.run_lead(
            lead,
            [
                job(
                    lead,
                    "readone",
                    "read thread first",
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        self.run_lead(
            lead,
            [
                job(
                    lead,
                    "writeone",
                    "write thread first",
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=True,
                )
            ],
        )
        read_dir = lead / "helpers" / "readone"
        write_dir = lead / "helpers" / "writeone"
        before_read = self.rust_read(read_dir)
        before_write = self.rust_read(write_dir)

        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work2], [work2], timeout_seconds=5),
            },
        )
        Handler.reset({})
        proc = self.run_worker(
            job(
                lead,
                "readone",
                "read second",
                route,
                role="look",
                lead_role="look",
                config_dir=config,
                changes=False,
            )
        )
        self.assertEqual(proc.returncode, 1, proc.stderr)
        self.assertEqual(
            json.loads(proc.stderr)["error"],
            "recorded view is not allowed by role policy",
        )
        self.assertEqual(Handler.seen, [])
        after_read = self.rust_read(read_dir)
        self.assertEqual(after_read["records"], before_read["records"])

        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work1], [subdir], timeout_seconds=5),
            },
        )
        Handler.reset({})
        proc = self.run_worker(
            job(
                lead,
                "writeone",
                "write second",
                route,
                role="look",
                lead_role="look",
                config_dir=config,
                changes=True,
            )
        )
        self.assertEqual(proc.returncode, 1, proc.stderr)
        self.assertEqual(
            json.loads(proc.stderr)["error"],
            "recorded view is not allowed by role policy",
        )
        self.assertEqual(Handler.seen, [])
        after_write = self.rust_read(write_dir)
        self.assertEqual(after_write["records"], before_write["records"])

    def test_continuation_without_view_keeps_tools_disabled(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(config, "noview", {"routes": ["mock"]})
        route = self.route()
        Handler.reset({"no view first": [final("first no view")]})
        self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    "no view first",
                    route,
                    role="noview",
                    lead_role="noview",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        first = self.rust_read(lead / "helpers" / "one")
        self.assertEqual(first["records"][1]["reads"], [])

        self.write_role(
            config,
            "noview",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "no view second"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_nv", "true")], cost="0.000001"
                    ),
                    final("should not be reached", cost="0.000002"),
                ]
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    route,
                    role="noview",
                    lead_role="noview",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "failed", sub)
        self.assertEqual(sub["requests"], 1, sub)
        self.assertEqual(len(Handler.seen_for(task)), 1)
        r = self.rust_read(lead / "helpers" / "one")
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            sum(1 for rec in r["records"] if rec["kind"] == "terms"), 1
        )
        terms = next(rec for rec in r["records"] if rec["kind"] == "terms")
        self.assertEqual(terms["reads"], [])
        self.assertNotIn("writes", terms)
        self.assertFalse(self.has_intent(r, "tool"))
        receipts = [
            rec["outcome"]
            for rec in r["records"]
            if rec["kind"] == "receipt"
            and rec["outcome"]["outcome"] == "model"
        ]
        self.assertEqual(
            receipts[-1]["error"],
            "the model requested a tool that is not available",
        )

    def test_model_wall_limit_bounds_provider_timeout(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "wall limit bounds delayed model"
        Handler.reset(
            {
                task: [
                    final("late answer", cost="0.000001", delay=1.5)
                ]
            }
        )
        began = time.monotonic()
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    self.route(),
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                    seconds=1,
                    timeout_ms=10000,
                )
            ],
            timeout=10,
        )
        elapsed = time.monotonic() - began
        self.assertLess(elapsed, 2.5, f"wall limit took {elapsed:.2f}s")
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "stopped", sub)
        self.assertEqual(
            sub["why"],
            "exceeded the turn wall-time limit (max_wall_seconds)",
            sub,
        )
        self.assertEqual(sub["requests"], 1, sub)
        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r["records"]],
            ["open", "terms", "say", "intent", "receipt", "end"],
        )
        outcome = r["records"][4]["outcome"]
        self.assertNotEqual(outcome["status"], "completed", outcome)
        self.assertNotEqual(outcome["text"], "late answer")
        end = r["records"][5]
        self.assertEqual(end["why"], "limit")
        self.assertEqual(
            end["detail"],
            "wall_time_exceeded: exceeded the turn wall-time limit "
            "(max_wall_seconds)",
        )
        self.assertEqual(
            r["ending"]["state"], "stopped"
        )
        self.assertEqual(r["ending"]["why"], sub["why"])

    def test_model_not_sent_closed_port_receipt_and_accounting(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        sock = socket.socket()
        sock.bind(("127.0.0.1", 0))
        closed_port = sock.getsockname()[1]
        sock.close()
        route = self.route()
        route["base_url"] = f"http://127.0.0.1:{closed_port}/v1"
        Handler.reset({})
        task = "closed loopback port"
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        self.assertEqual(result["requests"], 0, result)
        sub = self.subagent(result, "one")
        self.assertEqual(sub["requests"], 0, sub)
        self.assertEqual(sub["cost"], "$0", sub)
        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r["records"]],
            ["open", "terms", "say", "intent", "receipt"],
        )
        outcome = r["records"][4]["outcome"]
        self.assertEqual(outcome["status"], "not_sent", outcome)
        self.assertEqual(
            outcome["billing"],
            {"status": "verified_zero", "reason": "not_sent"},
        )
        self.assertEqual(outcome["text"], "")
        self.assertIsNone(outcome["http_status"])
        self.assertEqual(outcome["tool_calls"], [])
        self.assertTrue(
            outcome["error"].startswith("connection failed: error "),
            outcome,
        )
        self.assertEqual(sub["state"], r["ending"]["state"], sub)
        self.assertEqual(sub["why"], r["ending"]["why"], sub)
        self.assertEqual(Handler.seen, [])

    def test_model_receipt_billing_reasons_and_token_details(self):
        cases = [
            (
                "tokens",
                "local",
                final(
                    "token answer",
                    cost="0.000001",
                    cached=3,
                    reasoning=2,
                ),
                {"status": "settled", "cost_picos": 1000000},
                3,
                2,
            ),
            (
                "localzero",
                "local",
                final("local free", cost=None),
                {"status": "verified_zero", "reason": "local_route"},
                None,
                None,
            ),
            (
                "unknown",
                "metered",
                final("unknown cost", cost=None),
                {"status": "unknown", "reason": "missing_usage_cost"},
                None,
                None,
            ),
            (
                "subscription",
                "subscription",
                final("plan answer", cost=None),
                {"status": "not_metered"},
                None,
                None,
            ),
        ]
        for name, billing, spec, expected_billing, cached, reasoning in cases:
            with self.subTest(case=name):
                lead, dirs = self.new_lead(("work",))
                work = dirs["work"]
                config = lead / "config"
                self.write_role(
                    config,
                    "look",
                    {
                        "routes": ["mock"],
                        "view": self.view(
                            [work], [work], timeout_seconds=5
                        ),
                    },
                )
                task = f"billing case {name}"
                Handler.reset({task: [spec]})
                result = self.run_lead(
                    lead,
                    [
                        job(
                            lead,
                            "one",
                            task,
                            self.route(billing=billing),
                            role="look",
                            lead_role="look",
                            config_dir=config,
                            changes=False,
                        )
                    ],
                )
                sub = self.subagent(result, "one")
                self.assertEqual(sub["state"], "finished", sub)
                r = self.rust_read(lead / "helpers" / "one")
                self.assertTrue(r["ok"], r)
                self.assertEqual(r["tail"], {"kind": "clean"})
                outcome = next(
                    rec["outcome"]
                    for rec in r["records"]
                    if rec["kind"] == "receipt"
                    and rec["outcome"]["outcome"] == "model"
                )
                self.assertEqual(outcome["billing"], expected_billing)
                self.assertEqual(outcome["cached_tokens"], cached)
                self.assertEqual(outcome["reasoning_tokens"], reasoning)
                self.assertEqual(outcome["prompt_tokens"], 5)
                self.assertEqual(outcome["completion_tokens"], 7)

    def test_direct_worker_rejects_oversized_stdin(self):
        lead, dirs = self.new_lead(("work",))
        job_obj = job(
            lead,
            "one",
            "oversized",
            self.route(),
            config_dir=lead / "config",
        )
        base = json.dumps(job_obj).encode()
        self.assertLess(len(base), 4194304)
        data = base + b" " * (4194304 - len(base)) + b" "
        self.assertEqual(len(data), 4194305)
        proc = subprocess.run(
            [str(WORKER)],
            input=data,
            capture_output=True,
            timeout=10,
        )
        self.assertEqual(proc.returncode, 1, proc.stderr)
        self.assertEqual(
            json.loads(proc.stderr.decode()),
            {"error": "resource_limit: standard input too large"},
        )
        self.assertFalse(
            (lead / "helpers" / "one" / "journal.hlog").exists()
        )

    def test_concurrent_workers_have_distinct_intent_ids(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [], timeout_seconds=5),
            },
        )
        tasks = ["unique ids alpha", "unique ids beta"]
        Handler.reset(
            {
                tasks[0]: [
                    tool_response(
                        [exec_call("call_a", "true")], cost="0.000001"
                    ),
                    final("alpha done", cost="0.000002"),
                ],
                tasks[1]: [
                    tool_response(
                        [exec_call("call_b", "true")], cost="0.000001"
                    ),
                    final("beta done", cost="0.000002"),
                ],
            }
        )
        route = self.route()
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "alpha",
                    tasks[0],
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                ),
                job(
                    lead,
                    "beta",
                    tasks[1],
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                ),
            ],
            maxc=2,
        )
        self.assertEqual(result["requests"], 4, result)
        all_ids = []
        by_journal = {}
        for name in ("alpha", "beta"):
            r = self.rust_read(lead / "helpers" / name)
            self.assertTrue(r["ok"], r)
            self.assertEqual(r["tail"], {"kind": "clean"})
            thread_id = r["records"][0]["thread"]
            self.assertEqual(len(thread_id), 32)
            ids = [
                rec["id"]
                for rec in r["records"]
                if rec["kind"] == "intent"
            ]
            for intent_id in ids:
                self.assertLessEqual(len(intent_id), 64, intent_id)
                self.assertIn(thread_id, intent_id)
            by_journal[name] = set(ids)
            self.assertEqual(len(ids), 3, ids)
            all_ids.extend(ids)
        self.assertEqual(len(all_ids), len(set(all_ids)), all_ids)
        self.assertTrue(by_journal["alpha"].isdisjoint(by_journal["beta"]))
        self.assertNotEqual(
            next(
                rec["id"]
                for rec in self.rust_read(lead / "helpers" / "alpha")[
                    "records"
                ]
                if rec["kind"] == "intent"
                and rec["effect"]["effect"] == "model"
            ),
            next(
                rec["id"]
                for rec in self.rust_read(lead / "helpers" / "beta")[
                    "records"
                ]
                if rec["kind"] == "intent"
                and rec["effect"]["effect"] == "model"
            ),
        )

    # ---- 8. worker lifecycle: lead death, busy retry, answer_now ----

    def test_lead_death_stops_worker_during_model_response(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "lead dies during delayed model response"
        arrived = threading.Event()
        self.addCleanup(arrived.set)
        Handler.reset(
            {
                task: [
                    final(
                        "late answer from dead lead",
                        cost="0.000001",
                        delay=5.0,
                        on_request=lambda request, body: arrived.set(),
                    )
                ]
            }
        )
        job_obj = job(
            lead,
            "one",
            task,
            self.route(),
            role="look",
            lead_role="look",
            config_dir=config,
            timeout_ms=10000,
        )
        wrapper, worker_pid, out_path, err_path = (
            self.start_worker_with_parent(lead, job_obj)
        )
        self.assertTrue(arrived.wait(5.0), "mock did not receive request")
        thread_dir = lead / "helpers" / "one"
        self.wait_for_journal(
            thread_dir,
            lambda r: self.has_intent(r, "model"),
            timeout=5.0,
        )
        began = time.monotonic()
        wrapper.kill()
        wrapper.wait(timeout=5)
        self.wait_pid_gone(worker_pid, timeout=2.0)
        elapsed = time.monotonic() - began
        self.assertLess(elapsed, 2.0, "worker did not stop promptly")
        self.assertEqual(json.loads(out_path.read_text()), {"ok": True})
        self.assertEqual(err_path.read_text(), "")
        self.assertEqual(len(Handler.seen_for(task)), 1)

        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r["records"]],
            ["open", "terms", "say", "intent", "receipt", "end"],
        )
        outcome = r["records"][4]["outcome"]
        self.assertEqual(outcome["status"], "no_reply", outcome)
        self.assertEqual(outcome["text"], "")
        self.assertEqual(
            outcome["billing"],
            {"status": "unknown", "reason": "http_transport_error"},
        )
        self.assertEqual(
            outcome["error"], "its lead is no longer running"
        )
        self.assertEqual(
            r["ending"],
            {
                "state": "stopped",
                "why": "its lead is no longer running",
                "by_user": False,
            },
        )
        end = r["records"][-1]
        self.assertEqual(end["why"], "stopped")
        self.assertEqual(end["detail"], "its lead is no longer running")
        self.assert_request_checks(thread_dir, 1)

    def test_lead_death_during_model_response_prevents_tool_call(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "lead dies before tool call"
        marker = "skeinlead-early-" + uuid.uuid4().hex
        command = f"printf x > marker.txt # {marker}"
        release = threading.Event()
        self.addCleanup(release.set)
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_tool", command)],
                        cost="0.000001",
                        wait=release,
                    )
                ]
            }
        )
        job_obj = job(
            lead,
            "one",
            task,
            self.route(),
            role="look",
            lead_role="look",
            config_dir=config,
            changes=True,
            timeout_ms=5000,
        )
        wrapper, worker_pid, out_path, err_path = (
            self.start_worker_with_parent(lead, job_obj)
        )
        deadline = time.monotonic() + 5.0
        while time.monotonic() < deadline:
            if Handler.seen_for(task):
                break
            time.sleep(0.02)
        self.assertTrue(Handler.seen_for(task), "mock did not receive request")
        wrapper.kill()
        wrapper.wait(timeout=5)
        self.wait_pid_gone(worker_pid, timeout=2.0)
        release.set()
        self.assertFalse((work / "marker.txt").exists())
        self.assertFalse(
            any(marker in line for line in self.ps_text().splitlines())
        )
        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r["records"]],
            ["open", "terms", "say", "intent", "receipt", "end"],
        )
        outcome = r["records"][4]["outcome"]
        self.assertEqual(outcome["status"], "no_reply", outcome)
        self.assertEqual(
            outcome["billing"],
            {"status": "unknown", "reason": "http_transport_error"},
        )
        self.assertEqual(
            outcome["error"], "its lead is no longer running"
        )
        self.assertEqual(
            r["ending"],
            {
                "state": "stopped",
                "why": "its lead is no longer running",
                "by_user": False,
            },
        )

    def test_lead_death_stops_active_tool(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "lead dies during tool execution"
        marker = "skeinlead-tool-" + uuid.uuid4().hex
        command = f"sleep 1.07; printf x > marker.txt # {marker}"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_tool", command)],
                        cost="0.000001",
                    )
                ]
            }
        )
        job_obj = job(
            lead,
            "one",
            task,
            self.route(),
            role="look",
            lead_role="look",
            config_dir=config,
            changes=True,
            timeout_ms=5000,
        )
        wrapper, worker_pid, out_path, err_path = (
            self.start_worker_with_parent(lead, job_obj)
        )
        thread_dir = lead / "helpers" / "one"
        self.wait_for_journal(
            thread_dir,
            lambda r: self.has_intent(r, "tool"),
            timeout=5.0,
        )
        self.wait_for_process([marker], present=True, timeout=3.0)
        observed = time.monotonic()
        began = time.monotonic()
        wrapper.kill()
        wrapper.wait(timeout=5)
        self.wait_pid_gone(worker_pid, timeout=2.0)
        elapsed = time.monotonic() - began
        self.assertLess(elapsed, 2.0, "worker did not stop promptly")
        self.wait_for_process(
            [marker, "sleep 1.07"], present=False, timeout=2.0
        )
        remaining = 1.2 - (time.monotonic() - observed)
        if remaining > 0:
            time.sleep(remaining)
        self.assertFalse((work / "marker.txt").exists())
        self.assertEqual(json.loads(out_path.read_text()), {"ok": True})
        self.assertEqual(err_path.read_text(), "")

        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r["records"]],
            [
                "open",
                "terms",
                "say",
                "intent",
                "receipt",
                "intent",
                "receipt",
                "end",
            ],
        )
        tool_receipt = r["records"][6]["outcome"]
        self.assertTrue(tool_receipt["ran"], tool_receipt)
        self.assertEqual(
            tool_receipt["error"], "stopped_by_owner: you stopped it"
        )
        self.assertEqual(
            r["ending"],
            {
                "state": "stopped",
                "why": "its lead is no longer running",
                "by_user": False,
            },
        )
        end = r["records"][-1]
        self.assertEqual(end["why"], "stopped")
        self.assertEqual(end["detail"], "its lead is no longer running")
        self.assert_request_checks(thread_dir, 1)

    def test_lead_death_dead_or_nonparent_pid_fails_before_journal(self):
        dead = subprocess.Popen(["sh", "-c", "exit 0"])
        dead.wait(timeout=5)
        marker = "skeinlead-other-" + uuid.uuid4().hex
        other = subprocess.Popen(
            ["sh", "-c", f"sleep 10 # {marker}"],
            start_new_session=True,
        )

        def stop_other():
            try:
                os.killpg(other.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
            other.wait(timeout=5)

        self.addCleanup(stop_other)
        for label, pid in (("dead", dead.pid), ("nonparent", other.pid)):
            with self.subTest(case=label):
                lead, dirs = self.new_lead(("work",))
                work = dirs["work"]
                config = lead / "config"
                self.write_role(
                    config,
                    "look",
                    {
                        "routes": ["mock"],
                        "view": self.view([work], [work], timeout_seconds=5),
                    },
                )
                Handler.reset({})
                result = self.run_lead(
                    lead,
                    [
                        job(
                            lead,
                            "one",
                            "must not run without its lead parent",
                            self.route(),
                            role="look",
                            lead_role="look",
                            config_dir=config,
                            pid=pid,
                        )
                    ],
                )
                self.assertFalse(result["ran"], result)
                sub = self.subagent(result, "one")
                self.assertEqual(sub["state"], "not sent", sub)
                self.assertIn(
                    "the lead of this subagent is no longer running",
                    sub["why"],
                )
                self.assertFalse(
                    (lead / "helpers" / "one" / "journal.hlog").exists()
                )
                self.assertEqual(Handler.seen, [])

    def test_busy_retry_after_retries_then_finishes(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "busy retry then answer"
        route = self.route()
        route["base_url"] = f"http://openrouter.ai:{self.port}/v1"
        Handler.reset(
            {
                task: [
                    busy(status=503, retry_after=1),
                    final("answer after retry", cost="0.000001"),
                ]
            }
        )
        began = time.monotonic()
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    requests=5,
                    seconds=60,
                )
            ],
            env={"SP_TEST_LOOPBACK_HOST": "openrouter.ai"},
        )
        elapsed = time.monotonic() - began
        self.assertGreaterEqual(elapsed, 0.8)
        self.assertLess(elapsed, 5.0)
        self.assertTrue(result["ran"], result)
        self.assertIsNone(result["error"], result)
        self.assertEqual(result["requests"], 2, result)
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "answer after retry", sub)
        self.assertEqual(sub["requests"], 2, sub)
        self.assertEqual(sub["cost"], "$0.000001", sub)

        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r["records"]],
            [
                "open",
                "terms",
                "say",
                "intent",
                "receipt",
                "intent",
                "receipt",
            ],
        )
        self.assertEqual(
            r["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )
        model_receipts = [
            record["outcome"]
            for record in r["records"]
            if record["kind"] == "receipt"
            and record["outcome"]["outcome"] == "model"
        ]
        self.assertEqual(len(model_receipts), 2)
        first, second = model_receipts
        self.assertEqual(first["status"], "failed")
        self.assertEqual(first["http_status"], 503)
        self.assertEqual(first["again_in"], 1)
        self.assertEqual(
            first["billing"],
            {
                "status": "verified_zero",
                "reason": "openrouter_charges_no_refusal: HTTP 503",
            },
        )
        self.assertIsNone(first["error"])
        self.assertEqual(second["status"], "completed")
        self.assertEqual(second["text"], "answer after retry")
        self.assert_bodies_match(thread_dir, [task])

    def test_local_and_metered_busy_not_retried(self):
        for billing in ("local", "metered"):
            for status in (429, 503):
                with self.subTest(billing=billing, status=status):
                    lead, dirs = self.new_lead(("work",))
                    work = dirs["work"]
                    config = lead / "config"
                    self.write_role(
                        config,
                        "look",
                        {
                            "routes": ["mock"],
                            "view": self.view(
                                [work], [work], timeout_seconds=5
                            ),
                        },
                    )
                    task = f"busy {billing} {status}"
                    Handler.reset(
                        {
                            task: [
                                busy(status=status, retry_after=1),
                            ]
                        }
                    )
                    result = self.run_lead(
                        lead,
                        [
                            job(
                                lead,
                                "one",
                                task,
                                self.route(billing=billing),
                                role="look",
                                lead_role="look",
                                config_dir=config,
                                requests=5,
                                seconds=60,
                            )
                        ],
                    )
                    sub = self.subagent(result, "one")
                    self.assertEqual(sub["state"], "failed", sub)
                    self.assertEqual(sub["requests"], 1, sub)
                    self.assertEqual(len(Handler.seen_for(task)), 1)
                    thread_dir = lead / "helpers" / "one"
                    r = self.rust_read(thread_dir)
                    self.assertTrue(r["ok"], r)
                    self.assertEqual(r["tail"], {"kind": "clean"})
                    self.assertEqual(r["ending"]["state"], "failed")
                    receipt = r["records"][4]["outcome"]
                    self.assertEqual(receipt["status"], "failed")
                    self.assertEqual(receipt["http_status"], status)
                    self.assertEqual(
                        receipt["billing"],
                        {
                            "status": "unknown",
                            "reason": f"http_error_{status}",
                        },
                    )
                    self.assertNotIn("again_in", receipt)
                    self.assertIsNone(receipt["error"])

    def test_busy_retry_header_policy_not_retried(self):
        cases = [
            {"retry_after": "soon"},
            {"retry_after": "Wed, 21 Oct 2015 07:28:00 GMT"},
            {
                "retry_after": 1,
                "headers": {"X-Should-Retry": "false"},
            },
            {
                "retry_after": 1,
                "headers": {"x-should-retry": "FALSE"},
            },
        ]
        for spec in cases:
            with self.subTest(spec=spec):
                lead, dirs = self.new_lead(("work",))
                work = dirs["work"]
                config = lead / "config"
                self.write_role(
                    config,
                    "look",
                    {
                        "routes": ["mock"],
                        "view": self.view(
                            [work], [work], timeout_seconds=5
                        ),
                    },
                )
                task = "busy header policy"
                route = self.route()
                route["base_url"] = (
                    f"http://openrouter.ai:{self.port}/v1"
                )
                Handler.reset(
                    {
                        task: [
                            busy(status=503, **spec),
                        ]
                    }
                )
                result = self.run_lead(
                    lead,
                    [
                        job(
                            lead,
                            "one",
                            task,
                            route,
                            role="look",
                            lead_role="look",
                            config_dir=config,
                            requests=5,
                            seconds=60,
                        )
                    ],
                    env={"SP_TEST_LOOPBACK_HOST": "openrouter.ai"},
                )
                sub = self.subagent(result, "one")
                self.assertEqual(sub["state"], "failed", sub)
                self.assertEqual(sub["requests"], 1, sub)
                self.assertEqual(len(Handler.seen_for(task)), 1)
                thread_dir = lead / "helpers" / "one"
                r = self.rust_read(thread_dir)
                self.assertTrue(r["ok"], r)
                self.assertEqual(r["tail"], {"kind": "clean"})
                self.assertEqual(r["ending"]["state"], "failed")
                receipt = r["records"][4]["outcome"]
                self.assertEqual(receipt["status"], "failed")
                self.assertEqual(receipt["http_status"], 503)
                self.assertEqual(
                    receipt["billing"],
                    {
                        "status": "verified_zero",
                        "reason": (
                            "openrouter_charges_no_refusal: HTTP 503"
                        ),
                    },
                )
                self.assertNotIn("again_in", receipt)
                self.assertIsNone(receipt["error"])

    def test_busy_retry_after_61_clears_again_in_with_error(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "busy retry after sixty one"
        route = self.route()
        route["base_url"] = f"http://openrouter.ai:{self.port}/v1"
        Handler.reset(
            {task: [busy(status=503, retry_after=61)]}
        )
        began = time.monotonic()
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    requests=5,
                    seconds=120,
                )
            ],
            env={"SP_TEST_LOOPBACK_HOST": "openrouter.ai"},
        )
        self.assertLess(time.monotonic() - began, 2.0)
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "failed", sub)
        self.assertEqual(sub["requests"], 1, sub)
        self.assertEqual(len(Handler.seen_for(task)), 1)
        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(r["ending"]["state"], "failed")
        receipt = r["records"][4]["outcome"]
        self.assertEqual(receipt["status"], "failed")
        self.assertEqual(receipt["http_status"], 503)
        self.assertEqual(
            receipt["billing"],
            {
                "status": "verified_zero",
                "reason": "openrouter_charges_no_refusal: HTTP 503",
            },
        )
        self.assertNotIn("again_in", receipt)
        self.assertEqual(
            receipt["error"],
            "the provider requested a retry after 61 seconds",
        )

    def test_busy_retry_limit_clears_again_in_on_fourth_receipt(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "four busy replies"
        route = self.route()
        route["base_url"] = f"http://openrouter.ai:{self.port}/v1"
        Handler.reset(
            {
                task: [
                    busy(status=503, retry_after=1),
                    busy(status=503, retry_after=1),
                    busy(status=503, retry_after=1),
                    busy(status=503, retry_after=1),
                ]
            }
        )
        began = time.monotonic()
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    requests=10,
                    seconds=60,
                )
            ],
            env={"SP_TEST_LOOPBACK_HOST": "openrouter.ai"},
        )
        elapsed = time.monotonic() - began
        self.assertGreaterEqual(elapsed, 2.5)
        self.assertLess(elapsed, 10.0)
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "failed", sub)
        self.assertEqual(sub["requests"], 4, sub)
        self.assertEqual(len(Handler.seen_for(task)), 4)
        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(r["ending"]["state"], "failed")
        receipts = [
            record["outcome"]
            for record in r["records"]
            if record["kind"] == "receipt"
            and record["outcome"]["outcome"] == "model"
        ]
        self.assertEqual(len(receipts), 4)
        for receipt in receipts[:3]:
            self.assertEqual(receipt["status"], "failed")
            self.assertEqual(receipt["http_status"], 503)
            self.assertEqual(receipt["again_in"], 1)
            self.assertEqual(
                receipt["billing"],
                {
                    "status": "verified_zero",
                    "reason": (
                        "openrouter_charges_no_refusal: HTTP 503"
                    ),
                },
            )
            self.assertIsNone(receipt["error"])
        final = receipts[3]
        self.assertEqual(final["status"], "failed")
        self.assertEqual(final["http_status"], 503)
        self.assertNotIn("again_in", final)
        self.assertEqual(
            final["billing"],
            {
                "status": "verified_zero",
                "reason": "openrouter_charges_no_refusal: HTTP 503",
            },
        )
        self.assertIsNone(final["error"])
        self.assert_bodies_match(thread_dir, [task])

    def test_worker_cancellation_during_busy_retry(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "cancel during busy retry"
        route = self.route()
        route["base_url"] = f"http://openrouter.ai:{self.port}/v1"
        Handler.reset({task: [busy(status=503, retry_after=5)]})
        job_obj = job(
            lead,
            "one",
            task,
            route,
            role="look",
            lead_role="look",
            config_dir=config,
            timeout_ms=3000,
            seconds=60,
        )
        proc = self.start_worker(
            job_obj, env={"SP_TEST_LOOPBACK_HOST": "openrouter.ai"}
        )
        thread_dir = lead / "helpers" / "one"
        self.wait_for_journal(
            thread_dir,
            lambda r: any(
                rec["kind"] == "receipt"
                and rec["outcome"]["outcome"] == "model"
                and rec["outcome"]["status"] == "failed"
                and rec["outcome"].get("again_in") == 5
                for rec in r["records"]
            ),
            timeout=5.0,
        )
        began = time.monotonic()
        proc.send_signal(signal.SIGTERM)
        out, err = proc.communicate(timeout=3)
        elapsed = time.monotonic() - began
        self.assertLess(elapsed, 2.0, "worker did not cancel promptly")
        self.assertEqual(proc.returncode, 0, err)
        self.assertEqual(json.loads(out), {"ok": True})
        self.assertEqual(err, "")
        self.assertEqual(len(Handler.seen_for(task)), 1)

        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r["records"]],
            ["open", "terms", "say", "intent", "receipt", "end"],
        )
        self.assertEqual(r["ending"]["state"], "stopped")
        self.assertTrue(r["ending"]["by_user"])
        end = r["records"][-1]
        self.assertEqual(end["why"], "stopped")
        self.assertEqual(end["detail"], "stopped_by_owner: you stopped it")
        self.assert_request_checks(thread_dir, 1)

    def test_answer_now_injects_final_instruction_on_last_request(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "use a tool then answer with limit"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_1", "true")], cost="0.000001"
                    ),
                    final("final answer now", cost="0.000002"),
                ]
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    self.route(),
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    requests=2,
                )
            ],
        )
        self.assertTrue(result["ran"], result)
        self.assertIsNone(result["error"], result)
        self.assertEqual(result["requests"], 2, result)
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "final answer now", sub)
        self.assertEqual(sub["requests"], 2, sub)
        self.assertEqual(sub["cost"], "$0.000003", sub)

        requests = Handler.seen_for(task)
        self.assertEqual(len(requests), 2)
        first_msgs = requests[0]["request"]["messages"]
        self.assertEqual(first_msgs, [{"content": task, "role": "user"}])
        self.assertNotIn(ANSWER_NOW, json.dumps(first_msgs))
        second_msgs = requests[1]["request"]["messages"]
        self.assertEqual(
            [m["role"] for m in second_msgs],
            ["user", "assistant", "tool", "user"],
        )
        self.assertEqual(
            second_msgs[-1], {"content": ANSWER_NOW, "role": "user"}
        )

        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r["records"]],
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
        self.assertEqual(
            r["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )
        model_intents = [
            record
            for record in r["records"]
            if record["kind"] == "intent"
            and record["effect"]["effect"] == "model"
        ]
        self.assertEqual(len(model_intents), 2)
        self.assertNotIn("last", model_intents[0]["effect"]["params"])
        params = model_intents[1]["effect"]["params"]
        self.assertEqual(params["last"], ANSWER_NOW)
        self.assertEqual(
            list(params.keys()),
            ["last", "model", "prompt_version", "stream", "tools"],
        )
        self.assert_bodies_match(thread_dir, [task])

        second_intent_index = next(
            index
            for index, record in enumerate(r["records"])
            if record["kind"] == "intent"
            and record["effect"]["effect"] == "model"
            and record["effect"]["params"].get("last") == ANSWER_NOW
        )
        rendered = self.snapshot_render(
            r["records"][:second_intent_index], last=ANSWER_NOW
        )
        self.assertEqual(rendered, second_msgs)

    def test_answer_now_tool_refusal_and_request_limit_end(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "answer now tool refusal"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_1", "true")], cost="0.000001"
                    ),
                    tool_response(
                        [exec_call("call_2", "printf bad > refused.txt")],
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
                    "one",
                    task,
                    self.route(),
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=True,
                    requests=2,
                )
            ],
        )
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "stopped", sub)
        self.assertEqual(sub["requests"], 2, sub)
        self.assertFalse((work / "refused.txt").exists())
        self.assertEqual(len(Handler.seen_for(task)), 2)

        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        tool_receipts = [
            record
            for record in r["records"]
            if record["kind"] == "receipt"
            and record["outcome"]["outcome"] == "tool"
        ]
        self.assertEqual(len(tool_receipts), 2)
        self.assertTrue(tool_receipts[0]["outcome"]["ran"])
        refused = tool_receipts[1]
        self.assertEqual(refused["duration_ms"], 0)
        outcome = refused["outcome"]
        self.assertFalse(outcome["ran"])
        self.assertEqual(outcome["error"], TOOL_REFUSED_ANSWER_NOW)
        self.assertEqual(
            json.loads(outcome["content"]),
            {"error": TOOL_REFUSED_ANSWER_NOW},
        )
        self.assertNotIn("used", outcome)
        end = r["records"][-1]
        self.assertEqual(end["kind"], "end")
        self.assertEqual(end["why"], "limit")
        self.assertEqual(
            end["detail"],
            "request_limit_exceeded: the role allows 2 requests for one "
            "turn (max_requests in its file)",
        )
        self.assertEqual(r["ending"]["state"], "stopped")
        self.assert_bodies_match(thread_dir, [task])

    def test_answer_now_spare_request_with_tool_choice_none(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "answer now spare request"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_1", "true")], cost="0.000001"
                    ),
                    tool_response(
                        [exec_call(
                            "call_2",
                            "printf bad > refused.txt",
                        )],
                        cost="0.000002",
                    ),
                    final("final after spare", cost="0.000003"),
                ]
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    self.route(),
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=True,
                    requests=3,
                    seconds=60,
                )
            ],
        )
        self.assertTrue(result["ran"], result)
        self.assertIsNone(result["error"], result)
        self.assertEqual(result["requests"], 3, result)
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "final after spare", sub)
        self.assertEqual(sub["requests"], 3, sub)
        self.assertEqual(sub["cost"], "$0.000006", sub)
        self.assertFalse((work / "refused.txt").exists())
        requests = Handler.seen_for(task)
        self.assertEqual(len(requests), 3)
        self.assertIsNone(requests[1]["request"].get("tool_choice"))
        self.assertEqual(
            requests[2]["request"].get("tool_choice"), "none"
        )
        self.assertIn(
            ANSWER_NOW, json.dumps(requests[2]["request"]["messages"])
        )

        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            r["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )
        model_intents = [
            record
            for record in r["records"]
            if record["kind"] == "intent"
            and record["effect"]["effect"] == "model"
        ]
        self.assertEqual(len(model_intents), 3)
        self.assertNotIn("last", model_intents[0]["effect"]["params"])
        self.assertNotIn(
            "tool_choice", model_intents[1]["effect"]["params"]
        )
        self.assertEqual(
            model_intents[1]["effect"]["params"]["last"], ANSWER_NOW
        )
        params = model_intents[2]["effect"]["params"]
        self.assertEqual(params["last"], ANSWER_NOW)
        self.assertEqual(params["tool_choice"], "none")
        self.assertEqual(
            list(params.keys()),
            [
                "last",
                "model",
                "prompt_version",
                "stream",
                "tool_choice",
                "tools",
            ],
        )
        tool_receipts = [
            record
            for record in r["records"]
            if record["kind"] == "receipt"
            and record["outcome"]["outcome"] == "tool"
        ]
        self.assertEqual(len(tool_receipts), 2)
        self.assertTrue(tool_receipts[0]["outcome"]["ran"])
        self.assertFalse(tool_receipts[1]["outcome"]["ran"])
        self.assertEqual(
            tool_receipts[1]["outcome"]["error"], TOOL_REFUSED_ANSWER_NOW
        )
        self.assertEqual(
            json.loads(tool_receipts[1]["outcome"]["content"]),
            {"error": TOOL_REFUSED_ANSWER_NOW},
        )
        self.assert_bodies_match(thread_dir, [task])

    def test_answer_now_spare_request_tool_calls_again_request_limit(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "answer now spare ignored"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_1", "true")], cost="0.000001"
                    ),
                    tool_response(
                        [exec_call("call_2", "true")], cost="0.000002"
                    ),
                    tool_response(
                        [exec_call("call_3", "true")], cost="0.000003"
                    ),
                ]
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    self.route(),
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    requests=3,
                    seconds=60,
                )
            ],
        )
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "stopped", sub)
        self.assertEqual(sub["requests"], 3, sub)
        requests = Handler.seen_for(task)
        self.assertEqual(len(requests), 3)
        self.assertEqual(
            requests[2]["request"].get("tool_choice"), "none"
        )
        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        tool_receipts = [
            record
            for record in r["records"]
            if record["kind"] == "receipt"
            and record["outcome"]["outcome"] == "tool"
        ]
        self.assertEqual(len(tool_receipts), 3)
        self.assertTrue(tool_receipts[0]["outcome"]["ran"])
        for receipt in tool_receipts[1:]:
            self.assertFalse(receipt["outcome"]["ran"])
            self.assertEqual(
                receipt["outcome"]["error"], TOOL_REFUSED_ANSWER_NOW
            )
        end = r["records"][-1]
        self.assertEqual(end["kind"], "end")
        self.assertEqual(end["why"], "limit")
        self.assertEqual(
            end["detail"],
            "request_limit_exceeded: the role allows 3 requests for one "
            "turn (max_requests in its file)",
        )
        self.assertEqual(r["ending"]["state"], "stopped")
        self.assert_bodies_match(thread_dir, [task])

    def test_answer_now_tool_refusal_wall_time_limit_detail(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "answer now wall time detail"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_1", "true")],
                        cost="0.000001",
                        delay=4.8,
                    ),
                    tool_response(
                        [exec_call("call_2", "true")], cost="0.000002"
                    ),
                    tool_response(
                        [exec_call("call_3", "true")], cost="0.000003"
                    ),
                ]
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    self.route(),
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    requests=20,
                    seconds=6,
                    timeout_ms=6000,
                )
            ],
            timeout=20,
        )
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "stopped", sub)
        self.assertEqual(sub["requests"], 3, sub)
        requests = Handler.seen_for(task)
        self.assertEqual(len(requests), 3)
        self.assertEqual(
            requests[2]["request"].get("tool_choice"), "none"
        )
        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        tool_receipts = [
            record
            for record in r["records"]
            if record["kind"] == "receipt"
            and record["outcome"]["outcome"] == "tool"
        ]
        self.assertEqual(len(tool_receipts), 3)
        self.assertFalse(tool_receipts[0]["outcome"]["ran"])
        self.assertEqual(
            tool_receipts[0]["outcome"]["error"],
            "not_run: remaining turn time is reserved for the final answer",
        )
        for receipt in tool_receipts[1:]:
            self.assertFalse(receipt["outcome"]["ran"])
            self.assertEqual(
                receipt["outcome"]["error"], TOOL_REFUSED_ANSWER_NOW
            )
        end = r["records"][-1]
        self.assertEqual(end["kind"], "end")
        self.assertEqual(end["why"], "limit")
        self.assertEqual(
            end["detail"],
            "wall_time_exceeded: insufficient time remaining in the 6 "
            "seconds turn limit (max_wall_seconds) to obtain a final answer",
        )
        self.assertEqual(r["ending"]["state"], "stopped")
        self.assert_bodies_match(thread_dir, [task])

    def test_answer_now_by_wall_time_reserve(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "answer now by wall time reserve"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_1", "true")],
                        cost="0.000001",
                        delay=4.0,
                    ),
                    final("answer in reserve", cost="0.000002"),
                ]
            }
        )
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    self.route(),
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    requests=20,
                    seconds=5,
                    timeout_ms=5000,
                )
            ],
            timeout=15,
        )
        self.assertTrue(result["ran"], result)
        self.assertIsNone(result["error"], result)
        self.assertEqual(result["requests"], 2, result)
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "answer in reserve", sub)
        requests = Handler.seen_for(task)
        self.assertEqual(len(requests), 2)
        second_msgs = requests[1]["request"]["messages"]
        self.assertEqual(
            second_msgs[-1], {"content": ANSWER_NOW, "role": "user"}
        )
        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            r["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )
        model_intents = [
            record
            for record in r["records"]
            if record["kind"] == "intent"
            and record["effect"]["effect"] == "model"
        ]
        self.assertNotIn("last", model_intents[0]["effect"]["params"])
        self.assertEqual(
            model_intents[1]["effect"]["params"]["last"], ANSWER_NOW
        )
        self.assert_bodies_match(thread_dir, [task])

    def test_self_hosting_lead_workers_develop_and_compile_cobol(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        lead_view = self.view([work], [work])
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "auto_delegate": True,
                "delegate_roles": ["builder", "reviewer"],
                "view": lead_view,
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
        source = work / "hello.cob"
        source.write_text(
            "       IDENTIFICATION DIVISION.\n"
            "       PROGRAM-ID. HELLO.\n"
            "       PROCEDURE DIVISION.\n"
            '           DISPLAY "hello-cobol-old".\n'
            "           STOP RUN.\n"
        )
        builder_task = (
            "Change hello.cob to display hello-cobol-developed, compile it "
            "with cobc, and run the binary"
        )
        reviewer_task = (
            "Verify hello.cob contains hello-cobol-developed and report"
        )
        build_cmd = (
            "sed -i '' 's/hello-cobol-old/hello-cobol-developed/' "
            "hello.cob && cobc -x -fixed -o hello hello.cob && ./hello"
        )
        review_cmd = (
            "grep -q 'hello-cobol-developed' hello.cob && "
            "printf 'reviewed-cobol-source'"
        )
        builder_ready = threading.Event()
        self.addCleanup(builder_ready.set)
        Handler.reset(
            {
                builder_task: [
                    tool_response(
                        [exec_call("call_self_1", build_cmd)],
                        cost="0.000001",
                    ),
                    final(
                        "builder: hello.cob updated and compiled; ./hello "
                        "printed hello-cobol-developed",
                        cost="0.000002",
                    ),
                ],
                reviewer_task: [
                    tool_response(
                        [exec_call("call_self_2", review_cmd)],
                        cost="0.000003",
                        wait=builder_ready,
                    ),
                    final(
                        "reviewer: verified hello-cobol-developed in hello.cob",
                        cost="0.000004",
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
        builder_result = self.run_lead(lead, [builder_job], maxc=1)
        self.assertTrue(builder_result["ran"], builder_result)
        self.assertIsNone(builder_result["error"], builder_result)
        builder = self.subagent(builder_result, "builder")
        self.assertEqual(builder["state"], "finished", builder)
        self.assertEqual(builder["requests"], 2, builder)
        self.assertEqual(builder["cost"], "$0.000003", builder)
        self.assertIn(
            "hello-cobol-developed", source.read_text()
        )
        hello_bin = work / "hello"
        self.assertTrue(hello_bin.is_file())
        ran = subprocess.run(
            [str(hello_bin)], capture_output=True, text=True, check=True
        )
        self.assertEqual(ran.stdout.strip(), "hello-cobol-developed")
        builder_ready.set()
        reviewer_result = self.run_lead(lead, [reviewer_job], maxc=1)
        self.assertTrue(reviewer_result["ran"], reviewer_result)
        self.assertIsNone(reviewer_result["error"], reviewer_result)
        reviewer = self.subagent(reviewer_result, "reviewer")
        self.assertEqual(reviewer["state"], "finished", reviewer)
        self.assertEqual(reviewer["requests"], 2, reviewer)
        self.assertEqual(reviewer["cost"], "$0.000007", reviewer)
        expected_outputs = {
            "builder": "hello-cobol-developed",
            "reviewer": "reviewed-cobol-source",
        }
        for name, task in (
            ("builder", builder_task),
            ("reviewer", reviewer_task),
        ):
            thread_dir = lead / "helpers" / name
            r = self.rust_read(thread_dir)
            self.assertTrue(r["ok"], r)
            self.assertEqual(r["tail"], {"kind": "clean"})
            self.assertEqual(
                r["ending"],
                {"state": "finished", "why": None, "by_user": False},
            )
            tool_receipts = [
                record["outcome"]
                for record in r["records"]
                if record["kind"] == "receipt"
                and record["outcome"]["outcome"] == "tool"
            ]
            self.assertEqual(len(tool_receipts), 1, r["records"])
            receipt = tool_receipts[0]
            self.assertTrue(receipt["ran"], receipt)
            self.assertIsNone(receipt["error"], receipt)
            content = json.loads(receipt["content"])
            self.assertEqual(content["exit_code"], 0, content)
            self.assertIn(expected_outputs[name], content["output"])
            self.assert_bodies_match(thread_dir, [task])

    def test_self_hosting_develops_experiment_config_module(self):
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
                "view": self.view([work, ROOT], [work]),
            },
        )
        self.write_role(
            config,
            "builder",
            {"routes": ["mock"], "view": self.view([work, ROOT], [work])},
        )
        self.write_role(
            config,
            "reviewer",
            {"routes": ["mock"], "view": self.view([work, ROOT], [])},
        )
        builder_task = (
            "Copy the experiment config module and probe, change the invalid "
            "JSON message to local JSON, compile and run the probe"
        )
        reviewer_task = (
            "Verify the self-hosted config change and report the source line"
        )
        build_cmd = (
            f"cp {ROOT}/src/config.cob {ROOT}/src/json.cob "
            f"{ROOT}/src/osshim.c {ROOT}/tests/config_probe.cob . && "
            "perl -pi -e 's/invalid config schema: invalid JSON/"
            "invalid config schema: local JSON/' config.cob && "
            "cobc -x -fixed -Wcolumn-overflow -o config_probe "
            "config_probe.cob config.cob json.cob osshim.c && "
            "printf '{bad' > bad.json && CONFIG_FILE=bad.json "
            "./config_probe"
        )
        review_cmd = (
            "grep -q 'local JSON' config.cob && "
            "grep -q 'local JSON' <(CONFIG_FILE=bad.json "
            "./config_probe 2>&1) && printf 'reviewed-local-config'"
        )
        builder_ready = threading.Event()
        self.addCleanup(builder_ready.set)
        Handler.reset(
            {
                builder_task: [
                    tool_response(
                        [exec_call("call_selfcfg_1", build_cmd)],
                        cost="0.000001",
                    ),
                    final(
                        "builder: config module changed and probe reported "
                        "local JSON",
                        cost="0.000002",
                    ),
                ],
                reviewer_task: [
                    tool_response(
                        [exec_call("call_selfcfg_2", review_cmd)],
                        cost="0.000003",
                        wait=builder_ready,
                    ),
                    final(
                        "reviewer: verified self-hosted config message",
                        cost="0.000004",
                    ),
                ],
            }
        )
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
        builder_ready.set()
        reviewer_result = self.run_lead(
            lead,
            [
                job(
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
            ],
            maxc=1,
        )
        self.assertTrue(reviewer_result["ran"], reviewer_result)
        self.assertIsNone(reviewer_result["error"], reviewer_result)
        expected_outputs = {
            "builder": "local JSON",
            "reviewer": "reviewed-local-config",
        }
        for name, task in (
            ("builder", builder_task),
            ("reviewer", reviewer_task),
        ):
            thread_dir = lead / "helpers" / name
            r = self.rust_read(thread_dir)
            self.assertTrue(r["ok"], r)
            self.assertEqual(r["tail"], {"kind": "clean"})
            self.assertEqual(
                r["ending"],
                {"state": "finished", "why": None, "by_user": False},
            )
            receipts = [
                record["outcome"]
                for record in r["records"]
                if record["kind"] == "receipt"
                and record["outcome"]["outcome"] == "tool"
            ]
            self.assertEqual(len(receipts), 1, r["records"])
            receipt = receipts[0]
            self.assertTrue(receipt["ran"], receipt)
            self.assertIsNone(receipt["error"], receipt)
            content = json.loads(receipt["content"])
            self.assertEqual(content["exit_code"], 0, content)
            self.assertIn(expected_outputs[name], content["output"])
            self.assert_bodies_match(thread_dir, [task])
        self.assertIn("local JSON", (work / "config.cob").read_text())

    def test_orchestrator_rejects_multiple_jobs_with_writable_subagent(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        Handler.reset({})
        route = self.route()
        jobs = [
            job(
                lead,
                "one",
                "writable one",
                route,
                role="look",
                lead_role="look",
                config_dir=config,
                changes=True,
            ),
            job(
                lead,
                "two",
                "readonly two",
                route,
                role="look",
                lead_role="look",
                config_dir=config,
                changes=False,
            ),
        ]
        cfg = {"max_concurrency": 2, "worker": str(WORKER), "jobs": jobs}
        path = lead / "config.json"
        path.write_text(json.dumps(cfg))
        out = subprocess.run(
            [str(ORCH), str(path)],
            capture_output=True,
            text=True,
            timeout=10,
        )
        self.assertEqual(out.returncode, 1, out.stderr)
        self.assertIn(
            'a writable subagent ("changes": true) must be dispatched alone',
            out.stdout,
        )
        self.assertEqual(Handler.seen, [])
        self.assertNotIn(str(lead), self.ps_text())
        for name in ("one", "two"):
            self.assertFalse(
                (lead / "helpers" / name / "journal.hlog").exists()
            )

    # ---- 7. context shortening ----

    def test_automatic_context_shortening_shortens_older_tool_output(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "automatic context shortening"
        cmd_a = "printf 'a%04999d' 0"
        cmd_b = "printf 'b%04999d' 0"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_a", cmd_a)], cost="0.000001"
                    ),
                    tool_response(
                        [exec_call("call_b", cmd_b)], cost="0.000002"
                    ),
                    final("shortened answer", cost="0.000003"),
                ]
            }
        )
        route = self.route()
        route["context_tokens"] = 4000
        route["shorten_at"] = 1000
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        self.assertTrue(result["ran"], result)
        self.assertIsNone(result["error"], result)
        self.assertEqual(result["requests"], 3, result)
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "shortened answer", sub)
        self.assertEqual(sub["requests"], 3, sub)
        self.assertEqual(sub["cost"], "$0.000006", sub)

        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            r["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )
        records = r["records"]
        kinds = [record["kind"] for record in records]
        self.assertEqual(kinds.count("shortened"), 1, kinds)
        shortened_index = kinds.index("shortened")
        model_intents = [
            i
            for i, record in enumerate(records)
            if record["kind"] == "intent"
            and record["effect"]["effect"] == "model"
        ]
        self.assertEqual(len(model_intents), 3, kinds)
        self.assertLess(shortened_index, model_intents[2])
        shortened = records[shortened_index]
        self.assertEqual(
            sorted(shortened["kept"]), ["after", "tokens"], shortened
        )
        self.assertGreater(shortened["kept"]["tokens"], 0)
        # context_tokens and shorten_at are job route extensions, not
        # recorded Terms route settings.
        terms = next(rec for rec in records if rec["kind"] == "terms")
        self.assertNotIn("context_tokens", terms["route"])
        self.assertNotIn("shorten_at", terms["route"])

        tool_receipts = [
            record["outcome"]["content"]
            for record in records
            if record["kind"] == "receipt"
            and record["outcome"]["outcome"] == "tool"
        ]
        self.assertEqual(len(tool_receipts), 2)
        output_a = json.loads(tool_receipts[0])["output"]
        lines = output_a.count("\n") + (
            0 if output_a.endswith("\n") else 1
        )
        notice = (
            f"[from Skein: {lines} lines, "
            f"{len(output_a.encode('utf-8'))} bytes "
            "omitted by Skein to free context. "
            "Re-read any needed lines.]"
        )
        expected_a = json.dumps(
            {"exit_code": 0, "output": notice}, separators=(",", ":")
        )
        checked = self.assert_bodies_match(thread_dir, [task])
        self.assertEqual(len(checked["checks"]), 3)
        requests = Handler.seen_for(task)
        self.assertEqual(len(requests), 3)
        messages = requests[2]["request"]["messages"]
        tool_messages = [m for m in messages if m["role"] == "tool"]
        self.assertEqual(len(tool_messages), 2)
        self.assertEqual(tool_messages[0]["content"], expected_a)
        self.assertIn("omitted by Skein", tool_messages[0]["content"])
        self.assertNotIn("omitted_bytes", tool_messages[0]["content"])
        self.assertEqual(tool_messages[1]["content"], tool_receipts[1])
        # The final history rendering matches the Rust renderer.
        rendered = self.snapshot_render(records)
        self.assertEqual(rendered[:-1], messages)
        self.assertEqual(
            rendered[-1],
            {"content": "shortened answer", "role": "assistant"},
        )

    def test_automatic_shortening_threshold_noop(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "shortening below threshold"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_small", "printf small")],
                        cost="0.000001",
                    ),
                    final("small answer", cost="0.000002"),
                ]
            }
        )
        route = self.route()
        route["context_tokens"] = 4000
        route["shorten_at"] = 1000
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        self.assertTrue(result["ran"], result)
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "small answer", sub)
        self.assertEqual(sub["requests"], 2, sub)
        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        kinds = [record["kind"] for record in r["records"]]
        self.assertNotIn("shortened", kinds)
        self.assertEqual(r["ending"]["state"], "finished")
        receipt = next(
            record["outcome"]["content"]
            for record in r["records"]
            if record["kind"] == "receipt"
            and record["outcome"]["outcome"] == "tool"
        )
        self.assert_bodies_match(thread_dir, [task])
        requests = Handler.seen_for(task)
        messages = requests[1]["request"]["messages"]
        tool = [m for m in messages if m["role"] == "tool"][0]
        self.assertEqual(tool["content"], receipt)

    def test_automatic_shortening_saving_filter_noop(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=5),
            },
        )
        task = "saving filter"
        cmd_a = "printf 'a%0300d' 0"
        cmd_b = "printf 'b%03999d' 0"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [exec_call("call_a", cmd_a)], cost="0.000001"
                    ),
                    tool_response(
                        [exec_call("call_b", cmd_b)], cost="0.000002"
                    ),
                    final("filtered answer", cost="0.000003"),
                ]
            }
        )
        route = self.route()
        route["context_tokens"] = 4000
        route["shorten_at"] = 1000
        result = self.run_lead(
            lead,
            [
                job(
                    lead,
                    "one",
                    task,
                    route,
                    role="look",
                    lead_role="look",
                    config_dir=config,
                    changes=False,
                )
            ],
        )
        self.assertTrue(result["ran"], result)
        self.assertIsNone(result["error"], result)
        sub = self.subagent(result, "one")
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "filtered answer", sub)
        self.assertEqual(sub["requests"], 3, sub)
        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        kinds = [record["kind"] for record in r["records"]]
        self.assertNotIn("shortened", kinds)
        # Snapshot the journal as it stood before the final request.
        tool_idxs = [
            i
            for i, record in enumerate(r["records"])
            if record["kind"] == "receipt"
            and record["outcome"]["outcome"] == "tool"
        ]
        self.assertEqual(len(tool_idxs), 2)
        pre_records = [
            record
            for record in r["records"][: tool_idxs[1] + 1]
            if record.get("kind") != "open"
        ]
        tmp = Path(tempfile.mkdtemp(prefix="skein-cobol-filter-"))
        self.addCleanup(lambda: shutil.rmtree(tmp, ignore_errors=True))
        pre_dir = tmp / "journal"
        pre_dir.mkdir()
        records_path = tmp / "records.json"
        records_path.write_text(json.dumps(pre_records))
        subprocess.run(
            [str(DIFF), "make-records", str(pre_dir), str(records_path)],
            check=True,
            stdout=subprocess.DEVNULL,
        )
        usage = json.loads(
            subprocess.run(
                [str(DIFF), "context-usage", str(pre_dir)],
                capture_output=True,
                text=True,
                check=True,
            ).stdout
        )
        self.assertTrue(usage["ok"], usage)
        self.assertGreaterEqual(
            (usage["measured"] or 0) + usage["estimated"], 1000
        )
        newest = json.loads(
            subprocess.run(
                [str(DIFF), "journal-newest", str(pre_dir), "250"],
                capture_output=True,
                text=True,
                check=True,
            ).stdout
        )
        self.assertTrue(newest["ok"], newest)
        self.assertIsNotNone(newest["kept"], newest)
        self.assertLess(
            usage["outputs"] - newest["kept"]["tokens"], 100, (usage, newest)
        )
        checked = self.assert_bodies_match(thread_dir, [task])
        self.assertEqual(len(checked["checks"]), 3)
        requests = Handler.seen_for(task)
        messages = requests[2]["request"]["messages"]
        tool_messages = [m for m in messages if m["role"] == "tool"]
        self.assertEqual(len(tool_messages), 2)
        receipts = [
            record["outcome"]["content"]
            for record in r["records"]
            if record["kind"] == "receipt"
            and record["outcome"]["outcome"] == "tool"
        ]
        self.assertEqual([m["content"] for m in tool_messages], receipts)

    def test_route_context_fields_validation(self):
        lead, _dirs = self.new_lead(("work",))
        cases = [
            (
                {"context_tokens": 0},
                "route.context_tokens must be positive",
            ),
            (
                {"context_tokens": 1000, "shorten_at": 999},
                "route.shorten_at must be at least 1000 and at most "
                "route.context_tokens",
            ),
            (
                {"context_tokens": 1000, "shorten_at": 1001},
                "route.shorten_at must be at least 1000 and at most "
                "route.context_tokens",
            ),
        ]
        for extra, expected in cases:
            with self.subTest(extra=extra):
                route = self.route()
                route.update(extra)
                out = self.run_worker(
                    job(
                        lead,
                        "one",
                        "invalid route",
                        route,
                        role="look",
                        lead_role="look",
                        config_dir=lead / "config",
                    )
                )
                self.assertEqual(out.returncode, 1, out)
                error = json.loads(out.stderr.strip())["error"]
                self.assertEqual(error, expected)
        self.assertEqual(Handler.seen, [])



    # ---- 9. genuine COBOL lead model loop ----

    def write_config_route(self, config, name="mock", **overrides):
        routes = config / "routes"
        routes.mkdir(parents=True, exist_ok=True)
        obj = {
            "base_url": f"http://127.0.0.1:{self.port}/v1",
            "model": "mock",
            "billing": "local",
        }
        obj.update(overrides)
        (routes / f"{name}.json").write_text(json.dumps(obj))

    def lead_job(self, lead, work, config, task, role="lead",
                 route_name="mock"):
        return {
            "lead_mode": True,
            "lead": str(lead),
            "task": task,
            "role": role,
            "config_dir": str(config),
            "here": str(work),
            "route_name": route_name,
            "worker": str(WORKER),
            "orchestrator": str(ORCH),
            "pid": 1,
        }

    def make_lead_journal(self, lead, work, role="look"):
        route = self.route()
        canonical = str(Path(work).resolve())
        spec = {
            "dir": str(lead),
            "role": role,
            "folder": canonical,
            "reads": [canonical],
            "writes": [canonical],
            "route_name": route["name"],
            "base_url": route["base_url"],
            "model": route["model"],
            "billing": route["billing"],
            "say": "lead task",
        }
        path = lead / "lead-spec.json"
        path.write_text(json.dumps(spec))
        out = subprocess.run(
            [str(DIFF), "make-lead", str(path)],
            env=dict(os.environ, HOME=str(lead)),
            capture_output=True,
            text=True,
        )
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertTrue(json.loads(out.stdout)["ok"], out.stdout)

    def test_lead_loop_delegates_and_continues(self):
        lead, dirs = self.new_lead(("work", "other"))
        work = dirs["work"]
        other = dirs["other"]
        config = lead / "config"
        self.write_config_route(config)
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "auto_delegate": True,
                "delegate_roles": ["helper"],
                "view": self.view(
                    [work], [work], timeout_seconds=10
                ),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 4,
                    "max_wall_seconds": 30,
                    "max_subagent_requests": 5,
                },
            },
        )
        self.write_role(
            config,
            "helper",
            {
                "routes": ["mock"],
                "view": self.view(
                    [work, other], [work, other], timeout_seconds=10
                ),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 4,
                    "max_wall_seconds": 30,
                },
            },
        )
        lead_task = "lead delegates one read-only helper"
        helper_task = "inspect the workspace"
        Handler.reset(
            {
                lead_task: [
                    tool_response(
                        [
                            (
                                "call_delegate",
                                "delegate",
                                json.dumps(
                                    {
                                        "subagents": [
                                            {
                                                "name": "helper",
                                                "task": helper_task,
                                                "model": "mock",
                                                "role": "helper",
                                            }
                                        ]
                                    }
                                ),
                            )
                        ],
                        cost="0.000002",
                    ),
                    final(
                        "lead consumed the helper answer",
                        cost="0.000003",
                    ),
                ],
                helper_task: [
                    final(
                        "helper inspected the workspace",
                        cost="0.000001",
                    )
                ],
            }
        )
        out = self.run_worker(
            self.lead_job(lead, work, config, lead_task)
        )
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(json.loads(out.stdout), {"ok": True})
        self.assertEqual(out.stderr, "")
        r = self.rust_read(lead)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            r["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )
        self.assertEqual(
            [rec["kind"] for rec in r["records"]],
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
        tools = [
            rec["outcome"]
            for rec in r["records"]
            if rec["kind"] == "receipt"
            and rec["outcome"]["outcome"] == "tool"
        ]
        self.assertEqual(len(tools), 1)
        tool = tools[0]
        self.assertTrue(tool["ran"], tool)
        self.assertIsNone(tool["error"], tool)
        content = json.loads(tool["content"])
        self.assertEqual(len(content["subagents"]), 1)
        sub = content["subagents"][0]
        self.assertEqual(sub["name"], "helper")
        self.assertEqual(sub["state"], "finished")
        self.assertEqual(sub["answer"], "helper inspected the workspace")
        self.assertEqual(sub["role"], "helper")
        self.assertEqual(sub["model"], "mock")
        self.assertEqual(sub["requests"], 1)
        self.assertEqual(sub["cost"], "$0.000001")
        self.assertGreaterEqual(sub["duration_ms"], 0)
        lead_requests = Handler.seen_for(lead_task)
        self.assertEqual(len(lead_requests), 2)
        tool_messages = [
            m
            for m in lead_requests[1]["request"]["messages"]
            if m["role"] == "tool"
        ]
        self.assertEqual(len(tool_messages), 1)
        self.assertEqual(tool_messages[0]["content"], tool["content"])
        helper_dir = lead / "helpers" / "helper"
        h = self.rust_read(helper_dir)
        self.assertTrue(h["ok"], h)
        self.assertEqual(
            h["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )
        hterms = next(
            rec for rec in h["records"] if rec["kind"] == "terms"
        )
        self.assertEqual(hterms["reads"], [str(work)])
        self.assertNotIn("writes", hterms)
        hsay = next(rec for rec in h["records"] if rec["kind"] == "say")
        self.assertEqual(hsay["by"], "lead")
        self.assert_request_checks(lead, 2)
        self.assert_request_checks(helper_dir, 1)
        self.assertEqual(list(lead.glob("delegate-*.json")), [])

    def test_lead_loop_writable_specialist_intersection(self):
        lead, dirs = self.new_lead(("work", "other"))
        work = dirs["work"]
        other = dirs["other"]
        config = lead / "config"
        self.write_config_route(config)
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "auto_delegate": True,
                "delegate_roles": ["helper"],
                "view": self.view(
                    [work], [work], timeout_seconds=10
                ),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 4,
                    "max_wall_seconds": 30,
                    "max_subagent_requests": 5,
                },
            },
        )
        self.write_role(
            config,
            "helper",
            {
                "routes": ["mock"],
                "view": self.view(
                    [work, other], [work, other], timeout_seconds=10
                ),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 4,
                    "max_wall_seconds": 30,
                },
            },
        )
        lead_task = "lead delegates a writable helper"
        helper_task = "write out.txt in the workspace"
        Handler.reset(
            {
                lead_task: [
                    tool_response(
                        [
                            (
                                "call_delegate",
                                "delegate",
                                json.dumps(
                                    {
                                        "subagents": [
                                            {
                                                "name": "helper",
                                                "task": helper_task,
                                                "model": "mock",
                                                "role": "helper",
                                                "changes": True,
                                            }
                                        ]
                                    }
                                ),
                            )
                        ],
                        cost="0.000001",
                    ),
                    final("lead saw the write", cost="0.000002"),
                ],
                helper_task: [
                    tool_response(
                        [exec_call("call_write", "printf x > out.txt")],
                        cost="0.000001",
                    ),
                    final("helper wrote out.txt", cost="0.000002"),
                ],
            }
        )
        out = self.run_worker(
            self.lead_job(lead, work, config, lead_task)
        )
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(json.loads(out.stdout), {"ok": True})
        self.assertEqual(out.stderr, "")
        self.assertEqual((work / "out.txt").read_text(), "x")
        helper_dir = lead / "helpers" / "helper"
        h = self.rust_read(helper_dir)
        self.assertTrue(h["ok"], h)
        self.assertEqual(
            h["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )
        hterms = next(
            rec for rec in h["records"] if rec["kind"] == "terms"
        )
        self.assertEqual(hterms["reads"], [str(work)])
        self.assertEqual(hterms["writes"], [str(work)])
        htools = [
            rec["outcome"]
            for rec in h["records"]
            if rec["kind"] == "receipt"
            and rec["outcome"]["outcome"] == "tool"
        ]
        self.assertEqual(len(htools), 1)
        self.assertTrue(htools[0]["ran"], htools[0])
        self.assertEqual(
            json.loads(htools[0]["content"]),
            {"exit_code": 0, "output": ""},
        )
        r = self.rust_read(lead)
        self.assertTrue(r["ok"], r)
        tool = next(
            rec["outcome"]
            for rec in r["records"]
            if rec["kind"] == "receipt"
            and rec["outcome"]["outcome"] == "tool"
        )
        content = json.loads(tool["content"])
        sub = content["subagents"][0]
        self.assertEqual(sub["state"], "finished")
        self.assertEqual(sub["requests"], 2)
        self.assertEqual(sub["cost"], "$0.000003")
        self.assert_request_checks(lead, 2)
        self.assert_request_checks(helper_dir, 2)

    def test_lead_loop_delegate_not_offered(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_config_route(config)
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "subagents": [],
                "delegate_roles": [],
                "view": self.view(
                    [work], [work], timeout_seconds=10
                ),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 4,
                    "max_wall_seconds": 30,
                },
            },
        )
        task = "lead has no subagent routes"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [
                            (
                                "call_delegate",
                                "delegate",
                                json.dumps(
                                    {
                                        "subagents": [
                                            {
                                                "name": "helper",
                                                "task": "do work",
                                                "model": "mock",
                                            }
                                        ]
                                    }
                                ),
                            )
                        ],
                        cost="0.000001",
                    ),
                    final("lead answered alone", cost="0.000001"),
                ]
            }
        )
        out = self.run_worker(self.lead_job(lead, work, config, task))
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(json.loads(out.stdout), {"ok": True})
        first = Handler.seen_for(task)[0]["request"]
        names = [
            tool["function"]["name"]
            for tool in first.get("tools", [])
        ]
        self.assertEqual(names, ["exec"])
        r = self.rust_read(lead)
        self.assertTrue(r["ok"], r)
        tool = next(
            rec["outcome"]
            for rec in r["records"]
            if rec["kind"] == "receipt"
            and rec["outcome"]["outcome"] == "tool"
        )
        self.assertFalse(tool["ran"], tool)
        self.assertEqual(
            tool["error"],
            'unsupported_tool_requested: there is no tool "delegate"',
        )
        self.assertEqual(
            json.loads(tool["content"]), {"error": tool["error"]}
        )
        self.assertFalse((lead / "helpers" / "helper").exists())
        self.assert_request_checks(lead, 2)

    def test_lead_loop_delegate_denied_and_malformed_continue(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_config_route(config)
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "auto_delegate": True,
                "delegate_roles": ["helper"],
                "view": self.view(
                    [work], [work], timeout_seconds=10
                ),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 4,
                    "max_wall_seconds": 30,
                    "max_subagent_requests": 5,
                },
            },
        )
        self.write_role(
            config,
            "helper",
            {
                "routes": ["mock"],
                "view": self.view([work], [], timeout_seconds=10),
            },
        )
        task = "lead sends denied and malformed delegations"
        denied = {
            "subagents": [
                {
                    "name": "x",
                    "task": "do work",
                    "model": "mock",
                    "role": "other",
                }
            ]
        }
        Handler.reset(
            {
                task: [
                    tool_response(
                        [
                            (
                                "call_denied",
                                "delegate",
                                json.dumps(denied),
                            )
                        ],
                        cost="0.000001",
                    ),
                    tool_response(
                        [
                            (
                                "call_malformed",
                                "delegate",
                                "not json",
                            )
                        ],
                        cost="0.000001",
                    ),
                    final("lead continued after refusals",
                          cost="0.000001"),
                ]
            }
        )
        out = self.run_worker(self.lead_job(lead, work, config, task))
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(json.loads(out.stdout), {"ok": True})
        r = self.rust_read(lead)
        self.assertTrue(r["ok"], r)
        self.assertEqual(
            r["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )
        tools = [
            rec["outcome"]
            for rec in r["records"]
            if rec["kind"] == "receipt"
            and rec["outcome"]["outcome"] == "tool"
        ]
        self.assertEqual(len(tools), 2)
        self.assertFalse(tools[0]["ran"], tools[0])
        self.assertEqual(
            tools[0]["error"],
            'not_sent: role_not_allowed: role "other" is not allowed '
            "for delegation; allowed specialist roles: helper",
        )
        self.assertEqual(
            json.loads(tools[0]["content"]),
            {"error": tools[0]["error"]},
        )
        self.assertFalse(tools[1]["ran"], tools[1])
        self.assertTrue(
            tools[1]["error"].startswith(
                "not_sent: invalid_tool_arguments:"
            ),
            tools[1],
        )
        self.assertEqual(
            json.loads(tools[1]["content"]),
            {"error": tools[1]["error"]},
        )
        self.assertFalse((lead / "helpers" / "x").exists())
        self.assert_request_checks(lead, 3)

    def test_lead_loop_helper_cannot_delegate(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_config_route(config)
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "auto_delegate": True,
                "delegate_roles": ["helper"],
                "view": self.view(
                    [work], [work], timeout_seconds=10
                ),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 4,
                    "max_wall_seconds": 30,
                    "max_subagent_requests": 5,
                },
            },
        )
        self.write_role(
            config,
            "helper",
            {
                "routes": ["mock"],
                "delegate_roles": ["helper"],
                "view": self.view([work], [], timeout_seconds=10),
            },
        )
        lead_task = "lead delegates to a helper"
        helper_task = "helper tries to delegate"
        Handler.reset(
            {
                lead_task: [
                    tool_response(
                        [
                            (
                                "call_delegate",
                                "delegate",
                                json.dumps(
                                    {
                                        "subagents": [
                                            {
                                                "name": "helper",
                                                "task": helper_task,
                                                "model": "mock",
                                                "role": "helper",
                                            }
                                        ]
                                    }
                                ),
                            )
                        ],
                        cost="0.000001",
                    ),
                    final("lead finished", cost="0.000001"),
                ],
                helper_task: [
                    tool_response(
                        [
                            (
                                "call_nested",
                                "delegate",
                                json.dumps(
                                    {
                                        "subagents": [
                                            {
                                                "name": "nested",
                                                "task": "too deep",
                                                "model": "mock",
                                            }
                                        ]
                                    }
                                ),
                            )
                        ],
                        cost="0.000001",
                    ),
                    final("helper stayed within its role",
                          cost="0.000001"),
                ],
            }
        )
        out = self.run_worker(
            self.lead_job(lead, work, config, lead_task)
        )
        self.assertEqual(out.returncode, 0, out.stderr)
        helper_dir = lead / "helpers" / "helper"
        h = self.rust_read(helper_dir)
        self.assertTrue(h["ok"], h)
        self.assertEqual(
            h["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )
        tool = next(
            rec["outcome"]
            for rec in h["records"]
            if rec["kind"] == "receipt"
            and rec["outcome"]["outcome"] == "tool"
        )
        self.assertFalse(tool["ran"], tool)
        self.assertEqual(
            tool["error"],
            'unsupported_tool_requested: there is no tool "delegate"',
        )
        self.assertFalse((helper_dir / "helpers").exists())
        r = self.rust_read(lead)
        self.assertTrue(r["ok"], r)
        self.assert_request_checks(lead, 2)
        self.assert_request_checks(helper_dir, 2)

    def test_lead_loop_shared_subagent_budget(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_config_route(config)
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "auto_delegate": True,
                "delegate_roles": ["helper"],
                "view": self.view(
                    [work], [work], timeout_seconds=10
                ),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 4,
                    "max_wall_seconds": 30,
                    "max_subagent_requests": 2,
                },
            },
        )
        self.write_role(
            config,
            "helper",
            {
                "routes": ["mock"],
                "view": self.view([work], [], timeout_seconds=10),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 4,
                    "max_wall_seconds": 30,
                },
            },
        )
        task = "lead delegates twice under a shared budget"
        first_task = "first helper task"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [
                            (
                                "call_one",
                                "delegate",
                                json.dumps(
                                    {
                                        "subagents": [
                                            {
                                                "name": "one",
                                                "task": first_task,
                                                "model": "mock",
                                                "role": "helper",
                                            }
                                        ]
                                    }
                                ),
                            )
                        ],
                        cost="0.000001",
                    ),
                    tool_response(
                        [
                            (
                                "call_two",
                                "delegate",
                                json.dumps(
                                    {
                                        "subagents": [
                                            {
                                                "name": "two",
                                                "task": "second task",
                                                "model": "mock",
                                                "role": "helper",
                                            }
                                        ]
                                    }
                                ),
                            )
                        ],
                        cost="0.000001",
                    ),
                    final("lead finished under budget",
                          cost="0.000001"),
                ],
                first_task: [
                    final("first helper done", cost="0.000001")
                ],
            }
        )
        out = self.run_worker(self.lead_job(lead, work, config, task))
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(json.loads(out.stdout), {"ok": True})
        r = self.rust_read(lead)
        self.assertTrue(r["ok"], r)
        tools = [
            rec["outcome"]
            for rec in r["records"]
            if rec["kind"] == "receipt"
            and rec["outcome"]["outcome"] == "tool"
        ]
        self.assertEqual(len(tools), 2)
        self.assertTrue(tools[0]["ran"], tools[0])
        first = json.loads(tools[0]["content"])["subagents"][0]
        self.assertEqual(first["name"], "one")
        self.assertEqual(first["state"], "finished")
        self.assertEqual(first["requests"], 1)
        self.assertEqual(first["cost"], "$0.000001")
        self.assertFalse(tools[1]["ran"], tools[1])
        self.assertEqual(
            tools[1]["error"],
            "not_sent: subagent request limit reached (2 requests per "
            "turn, max_subagent_requests); continue without subagents",
        )
        self.assertEqual(
            json.loads(tools[1]["content"]),
            {"error": tools[1]["error"]},
        )
        self.assertFalse((lead / "helpers" / "two").exists())
        self.assert_request_checks(lead, 3)
        self.assert_request_checks(lead / "helpers" / "one", 1)

    def test_lead_loop_continuation_restart(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_config_route(config)
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "view": self.view(
                    [work], [work], timeout_seconds=10
                ),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 4,
                    "max_wall_seconds": 30,
                },
            },
        )
        first_task = "first lead turn"
        second_task = "second lead turn after restart"
        Handler.reset(
            {
                first_task: [final("first lead answer", cost="0.000001")],
                second_task: [final("second lead answer",
                                    cost="0.000001")],
            }
        )
        out = self.run_worker(
            self.lead_job(lead, work, config, first_task)
        )
        self.assertEqual(out.returncode, 0, out.stderr)
        out = self.run_worker(
            self.lead_job(lead, work, config, second_task)
        )
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(json.loads(out.stdout), {"ok": True})
        r = self.rust_read(lead)
        self.assertTrue(r["ok"], r)
        self.assertEqual(
            [rec["kind"] for rec in r["records"]],
            [
                "open",
                "terms",
                "say",
                "intent",
                "receipt",
                "say",
                "intent",
                "receipt",
            ],
        )
        self.assertEqual(
            r["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )
        second = Handler.seen_for(second_task)
        self.assertEqual(len(second), 1)
        user_texts = [
            m["content"]
            for m in second[0]["request"]["messages"]
            if m["role"] == "user"
        ]
        self.assertEqual(user_texts, [first_task, second_task])
        self.assert_request_checks(lead, 2)

    def test_lead_loop_cancellation_stops_delegated_batch(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_config_route(config)
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "auto_delegate": True,
                "delegate_roles": ["helper"],
                "view": self.view(
                    [work], [work], timeout_seconds=10
                ),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 4,
                    "max_wall_seconds": 30,
                    "max_subagent_requests": 5,
                },
            },
        )
        self.write_role(
            config,
            "helper",
            {
                "routes": ["mock"],
                "view": self.view([work], [], timeout_seconds=10),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 4,
                    "max_wall_seconds": 30,
                },
            },
        )
        lead_task = "lead cancels delegated batch"
        helper_task = "slow helper request"
        arrived = threading.Event()
        release = threading.Event()
        self.addCleanup(arrived.set)
        self.addCleanup(release.set)
        Handler.reset(
            {
                lead_task: [
                    tool_response(
                        [
                            (
                                "call_delegate",
                                "delegate",
                                json.dumps(
                                    {
                                        "subagents": [
                                            {
                                                "name": "helper",
                                                "task": helper_task,
                                                "model": "mock",
                                                "role": "helper",
                                            }
                                        ]
                                    }
                                ),
                            )
                        ],
                        cost="0.000001",
                    )
                ],
                helper_task: [
                    final(
                        "late helper answer",
                        cost="0.000001",
                        wait=release,
                        on_request=lambda request, body: arrived.set(),
                    )
                ],
            }
        )
        proc = self.start_worker(
            self.lead_job(lead, work, config, lead_task)
        )
        self.assertTrue(
            arrived.wait(5.0), "mock did not receive helper request"
        )
        helper_dir = lead / "helpers" / "helper"
        self.wait_for_journal(
            helper_dir,
            lambda r: self.has_intent(r, "model"),
            timeout=5.0,
        )
        began = time.monotonic()
        proc.send_signal(signal.SIGTERM)
        try:
            out, err = proc.communicate(timeout=10)
        finally:
            release.set()
        elapsed = time.monotonic() - began
        self.assertLess(elapsed, 8.0, "lead did not cancel promptly")
        self.assertEqual(proc.returncode, 0, err)
        self.assertEqual(json.loads(out), {"ok": True})
        self.assertEqual(err, "")
        r = self.rust_read(lead)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            r["ending"],
            {
                "state": "stopped",
                "why": "you stopped it",
                "by_user": True,
            },
        )
        tool = next(
            rec["outcome"]
            for rec in r["records"]
            if rec["kind"] == "receipt"
            and rec["outcome"]["outcome"] == "tool"
        )
        self.assertEqual(
            tool["error"], "stopped_by_owner: you stopped it"
        )
        content = json.loads(tool["content"])
        sub = content["subagents"][0]
        self.assertEqual(sub["state"], "stopped")
        self.assertEqual(sub["why"], "the user stopped it")
        self.assertEqual(sub["requests"], 1)
        h = self.rust_read(helper_dir)
        self.assertTrue(h["ok"], h)
        self.assertEqual(h["tail"], {"kind": "clean"})
        self.assertEqual(
            h["ending"],
            {
                "state": "stopped",
                "why": "you stopped it",
                "by_user": True,
            },
        )
        self.assert_request_checks(lead, 1)

    def test_lead_loop_lead_death_stops_helper(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_config_route(config)
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "auto_delegate": True,
                "delegate_roles": ["helper"],
                "view": self.view(
                    [work], [work], timeout_seconds=10
                ),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 4,
                    "max_wall_seconds": 30,
                    "max_subagent_requests": 5,
                },
            },
        )
        self.write_role(
            config,
            "helper",
            {
                "routes": ["mock"],
                "view": self.view([work], [], timeout_seconds=10),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 4,
                    "max_wall_seconds": 30,
                },
            },
        )
        lead_task = "lead dies while helper waits"
        helper_task = "helper request waits for dead lead"
        arrived = threading.Event()
        release = threading.Event()
        self.addCleanup(arrived.set)
        self.addCleanup(release.set)
        Handler.reset(
            {
                lead_task: [
                    tool_response(
                        [
                            (
                                "call_delegate",
                                "delegate",
                                json.dumps(
                                    {
                                        "subagents": [
                                            {
                                                "name": "helper",
                                                "task": helper_task,
                                                "model": "mock",
                                                "role": "helper",
                                            }
                                        ]
                                    }
                                ),
                            )
                        ],
                        cost="0.000001",
                    )
                ],
                helper_task: [
                    final(
                        "late helper answer",
                        cost="0.000001",
                        wait=release,
                        on_request=lambda request, body: arrived.set(),
                    )
                ],
            }
        )
        proc = self.start_worker(
            self.lead_job(lead, work, config, lead_task)
        )
        self.assertTrue(
            arrived.wait(5.0), "mock did not receive helper request"
        )
        helper_dir = lead / "helpers" / "helper"
        self.wait_for_journal(
            helper_dir,
            lambda r: self.has_intent(r, "model"),
            timeout=5.0,
        )
        proc.kill()
        proc.communicate(timeout=5)
        try:
            h = self.wait_for_journal(
                helper_dir,
                lambda r: any(
                    rec.get("kind") == "end" for rec in r["records"]
                ),
                timeout=8.0,
            )
        finally:
            release.set()
        self.assertEqual(h["tail"], {"kind": "clean"})
        self.assertEqual(
            h["ending"],
            {
                "state": "stopped",
                "why": "its lead is no longer running",
                "by_user": False,
            },
        )
        outcome = next(
            rec["outcome"]
            for rec in h["records"]
            if rec["kind"] == "receipt"
            and rec["outcome"]["outcome"] == "model"
        )
        self.assertEqual(
            outcome["error"], "its lead is no longer running"
        )
        self.assertFalse((helper_dir / "helpers").exists())


    def test_lead_loop_not_sent_round_limit(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_config_route(config)
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "auto_delegate": True,
                "delegate_roles": ["helper"],
                "view": self.view(
                    [work], [work], timeout_seconds=10
                ),
                "limits": {
                    "max_requests": 20,
                    "max_tool_calls": 20,
                    "max_wall_seconds": 60,
                    "max_subagent_requests": 5,
                },
            },
        )
        self.write_role(
            config,
            "helper",
            {
                "routes": ["mock"],
                "view": self.view([work], [], timeout_seconds=10),
            },
        )
        task = "lead keeps sending denied delegations"
        denied = json.dumps(
            {
                "subagents": [
                    {
                        "name": "x",
                        "task": "do work",
                        "model": "mock",
                        "role": "other",
                    }
                ]
            }
        )
        Handler.reset(
            {
                task: [
                    tool_response(
                        [("call_" + str(i), "delegate", denied)],
                        cost="0.000001",
                    )
                    for i in range(8)
                ]
            }
        )
        out = self.run_worker(self.lead_job(lead, work, config, task))
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(json.loads(out.stdout), {"ok": True})
        r = self.rust_read(lead)
        self.assertTrue(r["ok"], r)
        end = r["records"][-1]
        self.assertEqual(end["kind"], "end")
        self.assertEqual(end["why"], "limit")
        self.assertEqual(
            end["detail"],
            "subagent_not_sent_limit_exceeded: 8 failed subagent "
            "delegations in one turn (MAX_LOCAL_REJECTIONS)",
        )
        self.assertEqual(r["ending"]["state"], "stopped")
        self.assertEqual(
            r["ending"]["why"],
            "8 failed subagent delegations in one turn "
            "(MAX_LOCAL_REJECTIONS)",
        )
        self.assertEqual(len(Handler.seen_for(task)), 8)
        self.assert_request_checks(lead, 8)


    def test_lead_loop_requires_lead_journal(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_config_route(config)
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=10),
            },
        )
        task = "missing lead journal must fail closed"
        job_obj = job(
            lead,
            "one",
            task,
            self.route(),
            role="look",
            lead_role="look",
            config_dir=config,
            by_user=False,
        )
        job_obj.pop("synthetic_direct", None)
        Handler.reset({task: [final("should not run")]})
        out = self.run_worker(job_obj)
        self.assertEqual(out.returncode, 1, out)
        self.assertIn(
            "the lead has no recorded permissions",
            json.loads(out.stderr.strip())["error"],
        )
        self.assertEqual(Handler.seen, [])
        self.assertFalse(
            (lead / "helpers" / "one" / "journal.hlog").exists()
        )

    def test_lead_loop_continuation_rejects_changed_settings(self):
        cases = ("role", "route", "view", "corrupt")
        for case in cases:
            with self.subTest(case=case):
                lead, dirs = self.new_lead(("work", "other"))
                work = dirs["work"]
                other = dirs["other"]
                config = lead / "config"
                self.write_config_route(config)
                self.write_role(
                    config,
                    "lead",
                    {
                        "routes": ["mock"],
                        "view": self.view(
                            [work], [work], timeout_seconds=10
                        ),
                        "limits": {
                            "max_requests": 5,
                            "max_tool_calls": 4,
                            "max_wall_seconds": 30,
                        },
                    },
                )
                self.write_role(
                    config,
                    "other",
                    {
                        "routes": ["mock"],
                        "view": self.view(
                            [work], [work], timeout_seconds=10
                        ),
                    },
                )
                task = "first turn"
                Handler.reset(
                    {task: [final("first answer", cost="0.000001")]}
                )
                out = self.run_worker(
                    self.lead_job(lead, work, config, task)
                )
                self.assertEqual(out.returncode, 0, out.stderr)
                if case == "role":
                    out = self.run_worker(
                        self.lead_job(
                            lead, work, config, "second turn",
                            role="other",
                        )
                    )
                    expected = 'this thread uses role "lead"'
                elif case == "route":
                    self.write_config_route(config, model="changed")
                    out = self.run_worker(
                        self.lead_job(lead, work, config, "second turn")
                    )
                    expected = 'route "mock" does not match the recorded'
                elif case == "view":
                    self.write_role(
                        config,
                        "lead",
                        {
                            "routes": ["mock"],
                            "view": self.view(
                                [work, other], [work, other],
                                timeout_seconds=10,
                            ),
                            "limits": {
                                "max_requests": 5,
                                "max_tool_calls": 4,
                                "max_wall_seconds": 30,
                            },
                        },
                    )
                    out = self.run_worker(
                        self.lead_job(lead, work, config, "second turn")
                    )
                    expected = (
                        "the recorded view does not match the role policy"
                    )
                else:
                    with open(lead / "journal.hlog", "ab") as f:
                        f.write(b"garbage")
                    out = self.run_worker(
                        self.lead_job(lead, work, config, "second turn")
                    )
                    expected = "incomplete or corrupt"
                self.assertEqual(out.returncode, 1, out)
                error = json.loads(out.stderr.strip())["error"]
                self.assertIn(expected, error)
                r = self.rust_read(lead)
                self.assertEqual(
                    sum(1 for rec in r["records"]
                        if rec["kind"] == "say"),
                    1,
                    r,
                )
                self.assert_request_checks(lead, 1)

    def test_lead_loop_cancellation_drains_large_result(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_config_route(config)
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "view": self.view(
                    [work], [work], timeout_seconds=10
                ),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 4,
                    "max_wall_seconds": 30,
                    "max_subagent_requests": 5,
                },
            },
        )
        answer = "A" * 20000
        ready = lead / "orchestrator-ready"
        script = lead / "fake-orchestrator.py"
        script.write_text(
            f"#!{sys.executable}\n"
            "import json, os, signal, sys, time\n"
            "signal.signal(signal.SIGTERM, signal.SIG_IGN)\n"
            "open(os.path.join(os.path.dirname(sys.argv[1]),\n"
            "                 'orchestrator-ready'), 'w').close()\n"
            "time.sleep(0.5)\n"
            "content = json.dumps({'subagents': [{\n"
            "    'name': 'helper', 'state': 'finished',\n"
            f"    'answer': {answer!r}, 'role': 'lead', 'model': 'mock',\n"
            "    'requests': 1, 'cost': '$0.000001', 'duration_ms': 1}]})\n"
            "print(json.dumps({'content': content, 'error': None,\n"
            "                  'ran': True, 'requests': 1, 'searches': 0}))\n"
        )
        script.chmod(0o755)
        task = "cancel while large result is produced"
        arrived = threading.Event()
        self.addCleanup(arrived.set)
        Handler.reset(
            {
                task: [
                    tool_response(
                        [
                            (
                                "call_delegate",
                                "delegate",
                                json.dumps(
                                    {
                                        "subagents": [
                                            {
                                                "name": "helper",
                                                "task": "produce result",
                                                "model": "mock",
                                            }
                                        ]
                                    }
                                ),
                            )
                        ],
                        cost="0.000001",
                        on_request=lambda request, body: arrived.set(),
                    )
                ]
            }
        )
        job_obj = self.lead_job(lead, work, config, task)
        job_obj["orchestrator"] = str(script)
        proc = self.start_worker(job_obj)
        self.assertTrue(arrived.wait(5.0), "lead request not seen")
        deadline = time.monotonic() + 5.0
        while not ready.exists() and time.monotonic() < deadline:
            time.sleep(0.01)
        self.assertTrue(ready.exists(), "fake orchestrator did not start")
        proc.send_signal(signal.SIGTERM)
        out, err = proc.communicate(timeout=10)
        self.assertEqual(proc.returncode, 0, err)
        self.assertEqual(json.loads(out), {"ok": True})
        r = self.rust_read(lead)
        self.assertTrue(r["ok"], r)
        tool = next(
            rec["outcome"]
            for rec in r["records"]
            if rec["kind"] == "receipt"
            and rec["outcome"]["outcome"] == "tool"
        )
        self.assertTrue(tool["ran"], tool)
        self.assertIsNone(tool["error"], tool)
        sub = json.loads(tool["content"])["subagents"][0]
        self.assertEqual(sub["answer"], answer)
        self.assertEqual(
            r["ending"],
            {
                "state": "stopped",
                "why": "you stopped it",
                "by_user": True,
            },
        )
        self.assert_request_checks(lead, 1)

    def test_lead_loop_spawn_failure_cleans_config(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_config_route(config)
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "view": self.view(
                    [work], [work], timeout_seconds=10
                ),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 4,
                    "max_wall_seconds": 30,
                    "max_subagent_requests": 5,
                },
            },
        )
        task = "orchestrator spawn failure"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [
                            (
                                "call_delegate",
                                "delegate",
                                json.dumps(
                                    {
                                        "subagents": [
                                            {
                                                "name": "helper",
                                                "task": "work",
                                                "model": "mock",
                                            }
                                        ]
                                    }
                                ),
                            )
                        ],
                        cost="0.000001",
                    ),
                    final("lead continued after spawn failure",
                          cost="0.000001"),
                ]
            }
        )
        job_obj = self.lead_job(lead, work, config, task)
        job_obj["orchestrator"] = "/nonexistent/skein-orchestrator"
        out = self.run_worker(job_obj)
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(json.loads(out.stdout), {"ok": True})
        self.assertEqual(list(lead.glob("delegate-*.json")), [])
        r = self.rust_read(lead)
        self.assertTrue(r["ok"], r)
        tool = next(
            rec["outcome"]
            for rec in r["records"]
            if rec["kind"] == "receipt"
            and rec["outcome"]["outcome"] == "tool"
        )
        self.assertFalse(tool["ran"], tool)
        self.assertEqual(tool["error"],
                         "not_sent: cannot start orchestrator")
        self.assert_request_checks(lead, 2)


    def test_production_worker_rejects_synthetic_direct(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_config_route(config)
        self.write_role(
            config,
            "look",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=10),
            },
        )
        self.make_lead_journal(lead, work)
        task = "production worker rejects synthetic_direct"
        job_obj = job(
            lead,
            "one",
            task,
            self.route(),
            role="look",
            lead_role="look",
            config_dir=config,
            by_user=False,
        )
        job_obj["synthetic_direct"] = True
        Handler.reset({task: [final("should not run")]})
        out = subprocess.run(
            [str(WORKER_PROD)],
            input=json.dumps(job_obj),
            capture_output=True,
            text=True,
            timeout=15,
        )
        self.assertEqual(out.returncode, 1, out)
        self.assertEqual(
            json.loads(out.stderr.strip())["error"],
            "field `synthetic_direct`: not allowed",
        )
        self.assertEqual(Handler.seen, [])
        self.assertFalse(
            (lead / "helpers" / "one" / "journal.hlog").exists()
        )

    def test_production_worker_rejects_synthetic_direct_lead_mode(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_config_route(config)
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=10),
            },
        )
        self.make_lead_journal(lead, work, role="lead")
        task = "production lead rejects synthetic_direct"
        job_obj = self.lead_job(lead, work, config, task, role="lead")
        job_obj["synthetic_direct"] = True
        Handler.reset({task: [final("should not run")]})
        out = subprocess.run(
            [str(WORKER_PROD)],
            input=json.dumps(job_obj),
            capture_output=True,
            text=True,
            timeout=15,
        )
        self.assertEqual(out.returncode, 1, out)
        self.assertEqual(
            json.loads(out.stderr.strip())["error"],
            "field `synthetic_direct`: not allowed",
        )
        self.assertEqual(Handler.seen, [])

    def test_lead_loop_result_failure_fails_closed(self):
        content_ok = json.dumps({"subagents": []})
        no_error = {"error": None, "ran": False, "requests": 0,
                    "searches": 0}
        cases = {
            "overflow": (
                "x" * 1100000,
                "resource_limit: subagent result too large", True,
            ),
            "malformed": (
                "not json",
                "invalid_subagent_result: the orchestrator output "
                "could not be read", True,
            ),
            "empty": ("", "no_answer: no subagent finished", False),
            "missing_content": (
                json.dumps({"error": None, "ran": True,
                            "requests": 1, "searches": 0}),
                "invalid_subagent_result: the orchestrator output "
                "could not be read", True,
            ),
            "missing_requests": (
                json.dumps({"content": content_ok, "error": None,
                            "ran": False, "searches": 0}),
                None, False,
            ),
            "missing_searches": (
                json.dumps({"content": content_ok, "error": None,
                            "ran": False, "requests": 0}),
                None, False,
            ),
            "wrong_type_requests": (
                json.dumps({"content": content_ok, "error": None,
                            "ran": False, "requests": "1",
                            "searches": 0}),
                None, False,
            ),
            "wrong_type_searches": (
                json.dumps({"content": content_ok, "error": None,
                            "ran": False, "requests": 0,
                            "searches": "0"}),
                None, False,
            ),
            "negative_requests": (
                json.dumps({"content": content_ok, "error": None,
                            "ran": False, "requests": -1,
                            "searches": 0}),
                None, False,
            ),
            "huge_requests": (
                json.dumps({"content": content_ok, "error": None,
                            "ran": False, "requests": 4294967296,
                            "searches": 0}),
                None, False,
            ),
            "near_capacity_requests": (
                json.dumps({"content": content_ok, "error": None,
                            "ran": False, "requests": 2147483647,
                            "searches": 0}),
                None, False,
            ),
            "oversized_searches": (
                json.dumps({"content": content_ok, "error": None,
                            "ran": False, "requests": 0,
                            "searches": 2147483647}),
                None, False,
            ),
        }
        for case, (output, expected_error, expected_ran) in cases.items():
            with self.subTest(case=case):
                lead, dirs = self.new_lead(("work",))
                work = dirs["work"]
                config = lead / "config"
                self.write_config_route(config)
                self.write_role(
                    config,
                    "lead",
                    {
                        "routes": ["mock"],
                        "view": self.view(
                            [work], [work], timeout_seconds=10
                        ),
                        "limits": {
                            "max_requests": 5,
                            "max_tool_calls": 4,
                            "max_wall_seconds": 30,
                            "max_subagent_requests": 5,
                        },
                    },
                )
                script = lead / f"fake-{case}.py"
                script.write_text(
                    f"#!{sys.executable}\n"
                    "import sys\n"
                    f"sys.stdout.write({output!r})\n"
                )
                script.chmod(0o755)
                task = f"post-spawn result failure {case}"
                Handler.reset(
                    {
                        task: [
                            tool_response(
                                [
                                    (
                                        "call_delegate",
                                        "delegate",
                                        json.dumps(
                                            {
                                                "subagents": [
                                                    {
                                                        "name": "helper",
                                                        "task": "work",
                                                        "model": "mock",
                                                    }
                                                ]
                                            }
                                        ),
                                    )
                                ],
                                cost="0.000001",
                            )
                        ]
                    }
                )
                job_obj = self.lead_job(lead, work, config, task)
                job_obj["orchestrator"] = str(script)
                out = self.run_worker(job_obj)
                self.assertEqual(out.returncode, 0, out.stderr)
                self.assertEqual(json.loads(out.stdout), {"ok": True})
                r = self.rust_read(lead)
                self.assertTrue(r["ok"], r)
                tool = next(
                    rec["outcome"]
                    for rec in r["records"]
                    if rec["kind"] == "receipt"
                    and rec["outcome"]["outcome"] == "tool"
                )
                self.assertEqual(tool["ran"], expected_ran, tool)
                self.assertEqual(tool["error"], expected_error, tool)
                expected_content = (
                    {"error": expected_error}
                    if case in ("overflow", "malformed",
                                "missing_content")
                    else {"subagents": []}
                )
                self.assertEqual(
                    json.loads(tool["content"]), expected_content
                )
                end = r["records"][-1]
                self.assertEqual(end["kind"], "end")
                self.assertEqual(end["why"], "limit")
                self.assertEqual(
                    end["detail"],
                    "subagent_accounting_unknown: the subagent result "
                    "could not be accounted; no further delegation is "
                    "allowed",
                )
                self.assertEqual(
                    r["ending"]["why"],
                    "the subagent result could not be accounted; no "
                    "further delegation is allowed",
                )
                self.assertEqual(len(Handler.seen_for(task)), 1)
                self.assert_request_checks(lead, 1)

    def test_lead_loop_zero_accounting_result_continues(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_config_route(config)
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=10),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 4,
                    "max_wall_seconds": 30,
                    "max_subagent_requests": 5,
                },
            },
        )
        script = lead / "fake-zero.py"
        content = json.dumps({"subagents": []})
        output = json.dumps({
            "content": content,
            "error": "no_answer: no subagent finished",
            "ran": False,
            "requests": 0,
            "searches": 0,
        })
        script.write_text(
            f"#!{sys.executable}\n"
            "import sys\n"
            f"sys.stdout.write({output!r})\n"
        )
        script.chmod(0o755)
        task = "zero accounting result continues"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [
                            (
                                "call_delegate",
                                "delegate",
                                json.dumps(
                                    {
                                        "subagents": [
                                            {
                                                "name": "helper",
                                                "task": "work",
                                                "model": "mock",
                                            }
                                        ]
                                    }
                                ),
                            )
                        ],
                        cost="0.000001",
                    ),
                    final("lead continued after zero accounting",
                          cost="0.000001"),
                ]
            }
        )
        job_obj = self.lead_job(lead, work, config, task)
        job_obj["orchestrator"] = str(script)
        out = self.run_worker(job_obj)
        self.assertEqual(out.returncode, 0, out.stderr)
        r = self.rust_read(lead)
        self.assertTrue(r["ok"], r)
        self.assertEqual(
            r["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )
        tool = next(
            rec["outcome"]
            for rec in r["records"]
            if rec["kind"] == "receipt"
            and rec["outcome"]["outcome"] == "tool"
        )
        self.assertFalse(tool["ran"], tool)
        self.assertEqual(tool["error"],
                         "no_answer: no subagent finished")
        self.assertEqual(json.loads(tool["content"]), {"subagents": []})
        self.assertEqual(len(Handler.seen_for(task)), 2)
        self.assert_request_checks(lead, 2)

    def test_lead_loop_cumulative_accounting_overflow_fails_closed(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_config_route(config)
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=10),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 4,
                    "max_wall_seconds": 30,
                    "max_subagent_requests": 4,
                },
            },
        )
        script = lead / "fake-cumulative.py"
        content = json.dumps({"subagents": []})
        script.write_text(
            f"#!{sys.executable}\n"
            "import json, os, sys\n"
            "lead = os.path.dirname(sys.argv[1])\n"
            "path = os.path.join(lead, 'orch-count')\n"
            "try:\n"
            "    n = int(open(path).read())\n"
            "except Exception:\n"
            "    n = 0\n"
            "n += 1\n"
            "open(path, 'w').write(str(n))\n"
            "reqs = 2 if n == 1 else 3\n"
            f"content = {content!r}\n"
            "sys.stdout.write(json.dumps({\n"
            "    'content': content, 'error': None, 'ran': True,\n"
            "    'requests': reqs, 'searches': 0}))\n"
        )
        script.chmod(0o755)
        task = "cumulative accounting overflow"
        delegate_call = tool_response(
            [
                (
                    "call_delegate",
                    "delegate",
                    json.dumps(
                        {
                            "subagents": [
                                {
                                    "name": "helper",
                                    "task": "work",
                                    "model": "mock",
                                }
                            ]
                        }
                    ),
                )
            ],
            cost="0.000001",
        )
        Handler.reset(
            {
                task: [
                    delegate_call,
                    delegate_call,
                ]
            }
        )
        job_obj = self.lead_job(lead, work, config, task)
        job_obj["orchestrator"] = str(script)
        out = self.run_worker(job_obj)
        self.assertEqual(out.returncode, 0, out.stderr)
        r = self.rust_read(lead)
        self.assertTrue(r["ok"], r)
        tools = [
            rec["outcome"]
            for rec in r["records"]
            if rec["kind"] == "receipt"
            and rec["outcome"]["outcome"] == "tool"
        ]
        self.assertEqual(len(tools), 2)
        self.assertIsNone(tools[0]["error"], tools[0])
        self.assertIsNone(tools[1]["error"], tools[1])
        end = r["records"][-1]
        self.assertEqual(end["kind"], "end")
        self.assertEqual(end["why"], "limit")
        self.assertEqual(
            end["detail"],
            "subagent_accounting_unknown: the subagent result "
            "could not be accounted; no further delegation is allowed",
        )
        self.assertEqual(len(Handler.seen_for(task)), 2)
        self.assert_request_checks(lead, 2)


    def test_lead_loop_self_hosting_cobol_build_and_review(self):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        config = lead / "config"
        self.write_config_route(config)
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "auto_delegate": True,
                "delegate_roles": ["builder", "reviewer"],
                "view": self.view([work], [work], timeout_seconds=10),
                "limits": {
                    "max_requests": 8,
                    "max_tool_calls": 6,
                    "max_wall_seconds": 60,
                    "max_subagent_requests": 8,
                },
            },
        )
        self.write_role(
            config,
            "builder",
            {
                "routes": ["mock"],
                "view": self.view([work], [work], timeout_seconds=10),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 4,
                    "max_wall_seconds": 30,
                },
            },
        )
        self.write_role(
            config,
            "reviewer",
            {
                "routes": ["mock"],
                "view": self.view([work], [], timeout_seconds=10),
                "limits": {
                    "max_requests": 5,
                    "max_tool_calls": 4,
                    "max_wall_seconds": 30,
                },
            },
        )
        source = work / "hello.cob"
        source.write_text(
            "       IDENTIFICATION DIVISION.\n"
            "       PROGRAM-ID. HELLO.\n"
            "       PROCEDURE DIVISION.\n"
            '           DISPLAY "hello-cobol-old".\n'
            "           STOP RUN.\n"
        )
        lead_task = "lead self-hosting build and review task"
        builder_task = "update hello.cob compile and run it"
        review_a_task = "review source and binary output"
        review_b_task = "verify built program prints expected text"
        build_cmd = (
            "sed -i '' 's/hello-cobol-old/hello-cobol-developed/' "
            "hello.cob && cobc -x -fixed -o hello hello.cob && ./hello"
        )
        review_a_cmd = (
            "grep -q 'hello-cobol-developed' hello.cob && "
            "printf 'review-a-source-ok'"
        )
        review_b_cmd = (
            "./hello | grep -q 'hello-cobol-developed' && "
            "printf 'review-b-binary-ok'"
        )
        Handler.reset(
            {
                lead_task: [
                    tool_response(
                        [
                            (
                                "call_build",
                                "delegate",
                                json.dumps(
                                    {
                                        "subagents": [
                                            {
                                                "name": "builder",
                                                "task": builder_task,
                                                "role": "builder",
                                                "model": "mock",
                                                "changes": True,
                                            }
                                        ]
                                    }
                                ),
                            )
                        ],
                        cost="0.000001",
                    ),
                    tool_response(
                        [
                            (
                                "call_review",
                                "delegate",
                                json.dumps(
                                    {
                                        "subagents": [
                                            {
                                                "name": "review-a",
                                                "task": review_a_task,
                                                "role": "reviewer",
                                                "model": "mock",
                                            },
                                            {
                                                "name": "review-b",
                                                "task": review_b_task,
                                                "role": "reviewer",
                                                "model": "mock",
                                            },
                                        ]
                                    }
                                ),
                            )
                        ],
                        cost="0.000002",
                    ),
                    final(
                        "lead: builder compiled hello and both reviewers "
                        "confirmed hello-cobol-developed",
                        cost="0.000003",
                    ),
                ],
                builder_task: [
                    tool_response(
                        [exec_call("call_self_build", build_cmd)],
                        cost="0.000001",
                    ),
                    final(
                        "builder: hello.cob updated and ./hello printed "
                        "hello-cobol-developed",
                        cost="0.000002",
                    ),
                ],
                review_a_task: [
                    tool_response(
                        [exec_call("call_self_review_a", review_a_cmd)],
                        cost="0.000001",
                    ),
                    final("review-a: source verified", cost="0.000001"),
                ],
                review_b_task: [
                    tool_response(
                        [exec_call("call_self_review_b", review_b_cmd)],
                        cost="0.000001",
                    ),
                    final("review-b: binary verified", cost="0.000001"),
                ],
            }
        )
        out = self.run_worker(
            self.lead_job(lead, work, config, lead_task)
        )
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(json.loads(out.stdout), {"ok": True})
        self.assertEqual(out.stderr, "")
        self.assertIn("hello-cobol-developed", source.read_text())
        hello_bin = work / "hello"
        self.assertTrue(hello_bin.is_file())
        ran = subprocess.run(
            [str(hello_bin)], capture_output=True, text=True, check=True
        )
        self.assertEqual(ran.stdout.strip(), "hello-cobol-developed")
        r = self.rust_read(lead)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            r["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )
        tools = [
            rec["outcome"]
            for rec in r["records"]
            if rec["kind"] == "receipt"
            and rec["outcome"]["outcome"] == "tool"
        ]
        self.assertEqual(len(tools), 2)
        first = json.loads(tools[0]["content"])["subagents"]
        self.assertEqual(len(first), 1)
        self.assertEqual(first[0]["name"], "builder")
        self.assertEqual(first[0]["state"], "finished")
        self.assertEqual(first[0]["requests"], 2)
        self.assertEqual(first[0]["cost"], "$0.000003")
        second = json.loads(tools[1]["content"])["subagents"]
        self.assertEqual(len(second), 2)
        self.assertEqual({s["name"] for s in second},
                         {"review-a", "review-b"})
        for sub in second:
            self.assertEqual(sub["state"], "finished")
            self.assertEqual(sub["requests"], 2)
            self.assertEqual(sub["cost"], "$0.000002")
        changed = [
            rec for rec in r["records"] if rec["kind"] == "changed"
        ]
        self.assertEqual(len(changed), 1, r["records"])
        changed_names = {
            Path(f["path"]).name for f in changed[0]["files"]
        }
        self.assertEqual(changed_names, {"hello.cob", "hello"})
        tool_ids = [
            rec["id"] for rec in r["records"]
            if rec["kind"] == "intent"
            and rec["effect"]["effect"] == "tool"
        ]
        self.assertEqual(changed[0]["id"], tool_ids[0])
        self.assert_request_checks(lead, 3)
        for name, task in (
            ("builder", builder_task),
            ("review-a", review_a_task),
            ("review-b", review_b_task),
        ):
            thread_dir = lead / "helpers" / name
            h = self.rust_read(thread_dir)
            self.assertTrue(h["ok"], h)
            self.assertEqual(
                h["ending"],
                {"state": "finished", "why": None, "by_user": False},
            )
            self.assert_request_checks(thread_dir, 2)
            self.assertEqual(len(Handler.seen_for(task)), 2)
        self.assertEqual(list(lead.glob("delegate-*.json")), [])


    def make_changes_fixture(self, files, extra_roles=None,
                             write_rels=None):
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        for name in files:
            (work / name).parent.mkdir(parents=True, exist_ok=True)
        write_roots = (
            [work / rel for rel in write_rels]
            if write_rels is not None
            else [work]
        )
        config = lead / "config"
        self.write_config_route(config)
        self.write_role(
            config,
            "lead",
            {
                "routes": ["mock"],
                "auto_delegate": True,
                "delegate_roles": ["builder", "builder2"],
                "view": self.view([work], write_roots, timeout_seconds=10),
                "limits": {
                    "max_requests": 8,
                    "max_tool_calls": 6,
                    "max_wall_seconds": 60,
                    "max_subagent_requests": 8,
                },
            },
        )
        for role in ("builder", "builder2"):
            self.write_role(
                config,
                role,
                {
                    "routes": ["mock"],
                    "view": self.view([work], write_roots,
                                      timeout_seconds=10),
                    "limits": {
                        "max_requests": 5,
                        "max_tool_calls": 4,
                        "max_wall_seconds": 30,
                    },
                },
            )
        for name, content in files.items():
            path = work / name
            path.parent.mkdir(parents=True, exist_ok=True)
            if isinstance(content, tuple) and content[0] == "symlink":
                path.symlink_to(content[1])
            else:
                path.write_text(content)
        return lead, work, config

    def delegate_script(self, lead_task, helpers):
        scripts = {}
        calls = []
        for index, (name, role, task, command) in enumerate(helpers, 1):
            calls.append(
                tool_response(
                    [
                        (
                            f"call_{index}",
                            "delegate",
                            json.dumps(
                                {
                                    "subagents": [
                                        {
                                            "name": name,
                                            "task": task,
                                            "role": role,
                                            "model": "mock",
                                            "changes": True,
                                        }
                                    ]
                                }
                            ),
                        )
                    ],
                    cost="0.000001",
                )
            )
            scripts[task] = [
                tool_response(
                    [exec_call(f"exec_{index}", command)],
                    cost="0.000001",
                ),
                final(f"{name} done", cost="0.000001"),
            ]
        scripts[lead_task] = calls + [
            final("lead done", cost="0.000001")
        ]
        return scripts

    def run_changes_probe(self, lead):
        out = subprocess.run(
            [str(CHANGES_PROBE), str(lead)],
            capture_output=True,
            text=True,
            timeout=15,
        )
        self.assertEqual(out.returncode, 0, out.stderr)
        lines = out.stdout.splitlines()
        self.assertTrue(lines, out.stdout)
        if lines[0].startswith("ERR "):
            return {"ok": False, "error": lines[0][4:]}
        self.assertEqual(lines[0], "OK", out.stdout)
        return {"ok": True, "messages": lines[1:]}

    def change_terms_record(self, work, writes=None):
        return {
            "kind": "terms",
            "folder": str(work),
            "reads": [str(work)],
            "writes": writes if writes is not None else [str(work)],
            "route": {
                "name": "mock",
                "base_url": "http://127.0.0.1:9/v1",
                "model": "mock",
                "billing": "local",
            },
        }

    def change_saved(self, content, mode):
        return {
            "blob": hashlib.sha256(content).hexdigest(),
            "len": len(content),
            "mode": mode,
        }

    def change_entry(self, path, before, after):
        return {
            "path": str(path),
            "before": before,
            "after": after,
            "added": 0,
            "removed": 0,
            "patch": "",
        }

    def change_blob(self, lead, content):
        blobs = lead / "blobs"
        blobs.mkdir(exist_ok=True)
        blob = blobs / hashlib.sha256(content).hexdigest()
        blob.write_bytes(content)
        blob.chmod(0o600)

    def write_crafted_journal(self, lead, records):
        path = lead / "crafted-records.json"
        path.write_text(json.dumps(records))
        subprocess.run(
            [str(DIFF), "make-records", str(lead), str(path)],
            check=True,
            stdout=subprocess.DEVNULL,
        )

    def normalize_undo_messages(self, messages):
        normalized = []
        for message in messages:
            if message.startswith("already in previous state: "):
                action = "already in previous state"
                path = message[len("already in previous state: "):]
            elif ": " in message:
                action, path = message.split(": ", 1)
            else:
                action, path = message.split(" ", 1)
            normalized.append((action, Path(path).name))
        return normalized

    def undo_with_both(self, build):
        results = {}
        for name in ("cobol", "rust"):
            lead, dirs = self.new_lead(("work",))
            work = dirs["work"]
            build(lead, work)
            if name == "cobol":
                undo = self.run_changes_probe(lead)
            else:
                out = subprocess.run(
                    [str(DIFF), "changes-undo", str(lead)],
                    capture_output=True,
                    text=True,
                    check=True,
                ).stdout
                undo = json.loads(out)
            journal = self.rust_read(lead)
            undone = []
            for rec in journal["records"]:
                if rec["kind"] != "undone":
                    continue
                undone.append(
                    {
                        "asked": rec["asked"],
                        "commands": rec["commands"],
                        "files": sorted(
                            str(Path(p).relative_to(work))
                            for p in rec["files"]
                        ),
                    }
                )
            files = {}
            for path in sorted(work.iterdir()):
                if path.is_symlink():
                    files[path.name] = ("link", str(path.readlink()))
                elif path.is_file():
                    files[path.name] = ("file", path.read_text())
            results[name] = {
                "ok": undo["ok"],
                "error": undo.get("error", ""),
                "messages": self.normalize_undo_messages(
                    undo.get("messages", [])
                ),
                "undone": undone,
                "files": files,
            }
        return results

    def test_lead_loop_changes_crafted_turn_grouping_matches_rust(self):
        old = b"old\n"
        new = b"new\n"
        other = b"other\n"
        changed = b"changed\n"

        def note_unanswered(lead, work):
            a = work / "a.txt"
            a.write_bytes(new)
            mode = a.stat().st_mode
            self.change_blob(lead, old)
            self.write_crafted_journal(
                lead,
                [
                    self.change_terms_record(work),
                    {"kind": "say", "text": "original task"},
                    {"kind": "say", "text": "steer", "note": "n1"},
                    {
                        "kind": "changed",
                        "id": "c1",
                        "files": [
                            self.change_entry(
                                a,
                                self.change_saved(old, mode),
                                self.change_saved(new, mode),
                            )
                        ],
                    },
                ],
            )

        def note_answered(lead, work):
            a = work / "a.txt"
            a.write_bytes(new)
            mode = a.stat().st_mode
            b = work / "b.txt"
            b.write_bytes(changed)
            mode_b = b.stat().st_mode
            for content in (old, new, other, changed):
                self.change_blob(lead, content)
            self.write_crafted_journal(
                lead,
                [
                    self.change_terms_record(work),
                    {"kind": "say", "text": "first"},
                    {
                        "kind": "changed",
                        "id": "c1",
                        "files": [
                            self.change_entry(
                                a,
                                self.change_saved(old, mode),
                                self.change_saved(new, mode),
                            )
                        ],
                    },
                    {
                        "kind": "intent",
                        "id": "m1",
                        "effect": {
                            "effect": "model",
                            "base_url": "http://127.0.0.1:9/v1",
                            "system": None,
                            "params": {"model": "mock"},
                            "request_sha256": "abc",
                            "reserved": 0,
                        },
                    },
                    {
                        "kind": "receipt",
                        "id": "m1",
                        "duration_ms": 1,
                        "outcome": {
                            "outcome": "model",
                            "status": "completed",
                            "http_status": 200,
                            "response_provider": None,
                            "response_model": None,
                            "response_id": None,
                            "prompt_tokens": 1,
                            "cached_tokens": None,
                            "completion_tokens": 1,
                            "reasoning_tokens": None,
                            "billing": {
                                "status": "settled",
                                "cost_picos": 1000000000,
                            },
                            "text": "done",
                            "tool_calls": [],
                            "raw": "{}",
                            "error": None,
                        },
                    },
                    {"kind": "say", "text": "steer", "note": "n1"},
                    {
                        "kind": "changed",
                        "id": "c2",
                        "files": [
                            self.change_entry(
                                b,
                                self.change_saved(other, mode_b),
                                self.change_saved(changed, mode_b),
                            )
                        ],
                    },
                ],
            )

        def empty_changed(lead, work):
            a = work / "a.txt"
            a.write_bytes(new)
            mode = a.stat().st_mode
            self.change_blob(lead, old)
            self.write_crafted_journal(
                lead,
                [
                    self.change_terms_record(work),
                    {"kind": "say", "text": "do it"},
                    {"kind": "changed", "id": "c0", "files": []},
                    {
                        "kind": "changed",
                        "id": "c1",
                        "files": [
                            self.change_entry(
                                a,
                                self.change_saved(old, mode),
                                self.change_saved(new, mode),
                            )
                        ],
                    },
                ],
            )

        def merge_doubt(lead, work):
            a = work / "a.txt"
            a.write_bytes(changed)
            mode = a.stat().st_mode
            for content in (old, new, other, changed):
                self.change_blob(lead, content)
            self.write_crafted_journal(
                lead,
                [
                    self.change_terms_record(work),
                    {"kind": "say", "text": "do it"},
                    {
                        "kind": "changed",
                        "id": "c1",
                        "files": [
                            self.change_entry(
                                a,
                                self.change_saved(old, mode),
                                self.change_saved(new, mode),
                            )
                        ],
                    },
                    {
                        "kind": "changed",
                        "id": "c2",
                        "files": [
                            self.change_entry(
                                a,
                                self.change_saved(other, mode),
                                self.change_saved(changed, mode),
                            )
                        ],
                    },
                ],
            )

        def for_lead(lead, work):
            a = work / "a.txt"
            a.write_bytes(new)
            mode = a.stat().st_mode
            self.change_blob(lead, old)
            self.write_crafted_journal(
                lead,
                [
                    self.change_terms_record(work),
                    {"kind": "say", "text": "lead task", "by": "lead"},
                    {
                        "kind": "changed",
                        "id": "c1",
                        "files": [
                            self.change_entry(
                                a,
                                self.change_saved(old, mode),
                                self.change_saved(new, mode),
                            )
                        ],
                    },
                ],
            )

        def recorded_doubt(lead, work):
            a = work / "a.txt"
            a.write_bytes(new)
            mode = a.stat().st_mode
            self.change_blob(lead, old)
            self.write_crafted_journal(
                lead,
                [
                    self.change_terms_record(work),
                    {"kind": "say", "text": "do it"},
                    {
                        "kind": "changed",
                        "id": "c1",
                        "doubt": "changes may be incomplete",
                        "files": [
                            self.change_entry(
                                a,
                                self.change_saved(old, mode),
                                self.change_saved(new, mode),
                            )
                        ],
                    },
                ],
            )

        def post_undone_changed(lead, work):
            a = work / "a.txt"
            a.write_bytes(new)
            mode = a.stat().st_mode
            b = work / "b.txt"
            b.write_bytes(changed)
            mode_b = b.stat().st_mode
            for content in (old, new, other, changed):
                self.change_blob(lead, content)
            self.write_crafted_journal(
                lead,
                [
                    self.change_terms_record(work),
                    {"kind": "say", "text": "first"},
                    {
                        "kind": "changed",
                        "id": "c1",
                        "files": [
                            self.change_entry(
                                a,
                                self.change_saved(old, mode),
                                self.change_saved(new, mode),
                            )
                        ],
                    },
                    {
                        "kind": "undone",
                        "files": [str(a)],
                        "asked": "first",
                        "commands": ["c1"],
                    },
                    {
                        "kind": "changed",
                        "id": "c2",
                        "files": [
                            self.change_entry(
                                b,
                                self.change_saved(other, mode_b),
                                self.change_saved(changed, mode_b),
                            )
                        ],
                    },
                ],
            )

        def net_zero_merge(lead, work):
            a = work / "a.txt"
            a.write_bytes(new)
            mode = a.stat().st_mode
            b = work / "b.txt"
            b.write_bytes(other)
            mode_b = b.stat().st_mode
            for content in (old, new, other, changed):
                self.change_blob(lead, content)
            self.write_crafted_journal(
                lead,
                [
                    self.change_terms_record(work),
                    {"kind": "say", "text": "first"},
                    {
                        "kind": "changed",
                        "id": "c1",
                        "files": [
                            self.change_entry(
                                a,
                                self.change_saved(old, mode),
                                self.change_saved(new, mode),
                            )
                        ],
                    },
                    {"kind": "say", "text": "second"},
                    {
                        "kind": "changed",
                        "id": "c2",
                        "files": [
                            self.change_entry(
                                b,
                                self.change_saved(other, mode_b),
                                self.change_saved(changed, mode_b),
                            )
                        ],
                    },
                    {
                        "kind": "changed",
                        "id": "c3",
                        "files": [
                            self.change_entry(
                                b,
                                self.change_saved(changed, mode_b),
                                self.change_saved(other, mode_b),
                            )
                        ],
                    },
                ],
            )

        def empty_doubt(lead, work):
            a = work / "a.txt"
            a.write_bytes(new)
            mode = a.stat().st_mode
            self.change_blob(lead, old)
            self.write_crafted_journal(
                lead,
                [
                    self.change_terms_record(work),
                    {"kind": "say", "text": "do it"},
                    {
                        "kind": "changed",
                        "id": "c1",
                        "doubt": "",
                        "files": [
                            self.change_entry(
                                a,
                                self.change_saved(old, mode),
                                self.change_saved(new, mode),
                            )
                        ],
                    },
                ],
            )

        def doubt_scoped(lead, work):
            a = work / "a.txt"
            a.write_bytes(new)
            mode = a.stat().st_mode
            b = work / "b.txt"
            b.write_bytes(changed)
            mode_b = b.stat().st_mode
            for content in (old, new, other, changed):
                self.change_blob(lead, content)
            self.write_crafted_journal(
                lead,
                [
                    self.change_terms_record(work),
                    {"kind": "say", "text": "first"},
                    {
                        "kind": "changed",
                        "id": "c1",
                        "doubt": "earlier doubt",
                        "files": [
                            self.change_entry(
                                a,
                                self.change_saved(old, mode),
                                self.change_saved(new, mode),
                            )
                        ],
                    },
                    {"kind": "say", "text": "second"},
                    {
                        "kind": "changed",
                        "id": "c2",
                        "files": [
                            self.change_entry(
                                b,
                                self.change_saved(other, mode_b),
                                self.change_saved(changed, mode_b),
                            )
                        ],
                    },
                ],
            )

        for case, build in (
            ("note-unanswered", note_unanswered),
            ("note-answered", note_answered),
            ("empty-changed", empty_changed),
            ("merge-doubt", merge_doubt),
            ("recorded-doubt", recorded_doubt),
            ("post-undone-changed", post_undone_changed),
            ("net-zero-merge", net_zero_merge),
            ("empty-doubt", empty_doubt),
            ("doubt-scoped", doubt_scoped),
            ("for-lead", for_lead),
        ):
            with self.subTest(case=case):
                results = self.undo_with_both(build)
                self.assertEqual(
                    results["cobol"]["ok"], results["rust"]["ok"],
                    results,
                )
                self.assertEqual(
                    results["cobol"]["undone"], results["rust"]["undone"],
                    results,
                )
                self.assertEqual(
                    results["cobol"]["files"], results["rust"]["files"],
                    results,
                )
                self.assertEqual(
                    results["cobol"]["messages"],
                    results["rust"]["messages"],
                    results,
                )
                if case == "note-unanswered":
                    self.assertEqual(
                        results["cobol"]["undone"][0]["asked"],
                        "original task",
                    )
                elif case == "note-answered":
                    self.assertEqual(
                        results["cobol"]["undone"][0]["asked"], "steer"
                    )
                elif case == "empty-changed":
                    self.assertEqual(
                        results["cobol"]["undone"][0]["commands"],
                        ["c0", "c1"],
                    )
                elif case == "merge-doubt":
                    self.assertFalse(results["cobol"]["ok"])
                    self.assertEqual(
                        results["cobol"]["error"],
                        "undo is not possible: a file was modified "
                        "between two commands that changed it",
                    )
                    self.assertEqual(
                        results["rust"]["error"],
                        "nothing was undone: a.txt was also modified "
                        "by something else in the meantime",
                    )
                    self.assertEqual(
                        results["cobol"]["files"]["a.txt"][1], "changed\n"
                    )
                elif case == "recorded-doubt":
                    self.assertFalse(results["cobol"]["ok"])
                    self.assertEqual(
                        results["cobol"]["error"],
                        "undo is not possible: changes may be incomplete",
                    )
                    self.assertEqual(
                        results["rust"]["error"],
                        "nothing was undone: changes may be incomplete",
                    )
                    self.assertEqual(
                        results["cobol"]["files"]["a.txt"][1], "new\n"
                    )
                elif case == "post-undone-changed":
                    self.assertEqual(
                        results["cobol"]["undone"][-1]["asked"], ""
                    )
                    self.assertEqual(
                        results["cobol"]["undone"][-1]["commands"], ["c2"]
                    )
                    self.assertEqual(
                        results["cobol"]["undone"][-1]["files"], ["b.txt"]
                    )
                    self.assertEqual(
                        results["cobol"]["files"]["a.txt"][1], "new\n"
                    )
                elif case == "net-zero-merge":
                    self.assertEqual(
                        results["cobol"]["undone"][0]["asked"], "first"
                    )
                    self.assertEqual(
                        results["cobol"]["undone"][0]["commands"], ["c1"]
                    )
                    self.assertEqual(
                        results["cobol"]["undone"][0]["files"], ["a.txt"]
                    )
                    self.assertEqual(
                        results["cobol"]["files"]["b.txt"][1], "other\n"
                    )
                elif case == "empty-doubt":
                    self.assertFalse(results["cobol"]["ok"])
                    self.assertEqual(
                        results["cobol"]["error"], "undo is not possible:"
                    )
                    self.assertEqual(
                        results["rust"]["error"], "nothing was undone: "
                    )
                    self.assertEqual(
                        results["cobol"]["files"]["a.txt"][1], "new\n"
                    )
                elif case == "doubt-scoped":
                    self.assertTrue(results["cobol"]["ok"])
                    self.assertEqual(
                        results["cobol"]["undone"][0]["asked"], "second"
                    )
                    self.assertEqual(
                        results["cobol"]["files"]["a.txt"][1], "new\n"
                    )
                    self.assertEqual(
                        results["cobol"]["files"]["b.txt"][1], "other\n"
                    )
                elif case == "for-lead":
                    self.assertFalse(results["cobol"]["ok"])
                    self.assertEqual(
                        results["cobol"]["error"], results["rust"]["error"]
                    )
                    self.assertIn(
                        "only be undone in the lead's thread",
                        results["cobol"]["error"],
                    )
                else:
                    self.assertEqual(results["cobol"]["error"], "")
                    self.assertEqual(results["rust"]["error"], "")

    def test_lead_loop_changes_crafted_rejects_bad_paths_and_blobs(self):
        old = b"old\n"
        new = b"new\n"

        def outside_root(lead, work):
            a = work / "a.txt"
            a.write_bytes(new)
            mode = a.stat().st_mode
            self.change_blob(lead, old)
            self.write_crafted_journal(
                lead,
                [
                    self.change_terms_record(work),
                    {"kind": "say", "text": "do it"},
                    {
                        "kind": "changed",
                        "id": "c1",
                        "files": [
                            self.change_entry(
                                "/etc/passwd",
                                self.change_saved(old, mode),
                                self.change_saved(new, mode),
                            )
                        ],
                    },
                ],
            )

        def dotdot_path(lead, work):
            a = work / "a.txt"
            a.write_bytes(new)
            mode = a.stat().st_mode
            self.change_blob(lead, old)
            sneaky = work / "sub" / ".." / "a.txt"
            self.write_crafted_journal(
                lead,
                [
                    self.change_terms_record(work),
                    {"kind": "say", "text": "do it"},
                    {
                        "kind": "changed",
                        "id": "c1",
                        "files": [
                            self.change_entry(
                                sneaky,
                                self.change_saved(old, mode),
                                self.change_saved(new, mode),
                            )
                        ],
                    },
                ],
            )

        def bad_blob(lead, work):
            a = work / "a.txt"
            a.write_bytes(new)
            mode = a.stat().st_mode
            before = self.change_saved(old, mode)
            before["blob"] = "../" + "a" * 61
            self.write_crafted_journal(
                lead,
                [
                    self.change_terms_record(work),
                    {"kind": "say", "text": "do it"},
                    {
                        "kind": "changed",
                        "id": "c1",
                        "files": [
                            self.change_entry(
                                a,
                                before,
                                self.change_saved(new, mode),
                            )
                        ],
                    },
                ],
            )

        def non_hex_blob(lead, work):
            a = work / "a.txt"
            a.write_bytes(new)
            mode = a.stat().st_mode
            before = self.change_saved(old, mode)
            before["blob"] = "g" * 64
            self.write_crafted_journal(
                lead,
                [
                    self.change_terms_record(work),
                    {"kind": "say", "text": "do it"},
                    {
                        "kind": "changed",
                        "id": "c1",
                        "files": [
                            self.change_entry(
                                a,
                                before,
                                self.change_saved(new, mode),
                            )
                        ],
                    },
                ],
            )

        for case, build in (
            ("outside-root", outside_root),
            ("dotdot-path", dotdot_path),
            ("bad-blob", bad_blob),
            ("non-hex-blob", non_hex_blob),
        ):
            with self.subTest(case=case):
                results = self.undo_with_both(build)
                self.assertFalse(results["cobol"]["ok"], results)
                self.assertFalse(results["rust"]["ok"], results)
                self.assertEqual(results["cobol"]["undone"], [], results)
                self.assertEqual(results["rust"]["undone"], [], results)
                self.assertEqual(
                    results["cobol"]["files"], results["rust"]["files"],
                    results,
                )
                self.assertTrue(results["cobol"]["error"], results)
                self.assertTrue(results["rust"]["error"], results)
                if case in ("bad-blob", "non-hex-blob"):
                    self.assertIn("blob", results["cobol"]["error"])
                    self.assertIn("blob", results["rust"]["error"])
                elif case == "outside-root":
                    self.assertIn(
                        "outside recorded writable roots",
                        results["cobol"]["error"],
                    )
                elif case == "dotdot-path":
                    self.assertIn(
                        "invalid change path", results["cobol"]["error"]
                    )

        # A hidden path is refused even if a crafted journal names it.
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        secret = work / ".env"
        secret.write_bytes(new)
        mode = secret.stat().st_mode
        self.change_blob(lead, old)
        self.write_crafted_journal(
            lead,
            [
                self.change_terms_record(work),
                {"kind": "say", "text": "do it"},
                {
                    "kind": "changed",
                    "id": "c1",
                    "files": [
                        self.change_entry(
                            secret,
                            self.change_saved(old, mode),
                            self.change_saved(new, mode),
                        )
                    ],
                },
            ],
        )
        undo = self.run_changes_probe(lead)
        self.assertFalse(undo["ok"], undo)
        self.assertIn("invalid change path", undo["error"])
        self.assertEqual(secret.read_bytes(), new)
        self.assertFalse(
            any(
                rec["kind"] == "undone"
                for rec in self.rust_read(lead)["records"]
            )
        )

    def test_lead_loop_changes_crafted_rejects_git_undo_path(self):
        old = b"old\n"
        new = b"new\n"
        lead, dirs = self.new_lead(("work",))
        work = dirs["work"]
        hook = work / ".git" / "hooks" / "pre-commit"
        hook.parent.mkdir(parents=True)
        hook.write_bytes(new)
        mode = hook.stat().st_mode
        self.change_blob(lead, old)
        self.write_crafted_journal(
            lead,
            [
                self.change_terms_record(work),
                {"kind": "say", "text": "do it"},
                {
                    "kind": "changed",
                    "id": "c1",
                    "files": [
                        self.change_entry(
                            hook,
                            self.change_saved(old, mode),
                            self.change_saved(new, mode),
                        )
                    ],
                },
            ],
        )
        undo = self.run_changes_probe(lead)
        self.assertFalse(undo["ok"], undo)
        self.assertIn("invalid change path", undo["error"])
        self.assertEqual(hook.read_bytes(), new)
        self.assertFalse(
            any(
                rec["kind"] == "undone"
                for rec in self.rust_read(lead)["records"]
            )
        )

    def test_lead_loop_changes_crafted_turn_roots_matches_rust(self):
        old = b"old\n"
        new = b"new\n"
        other = b"other\n"
        changed = b"changed\n"

        def snapshot_files(work):
            files = {}
            for path in sorted(work.rglob("*")):
                if path.is_symlink():
                    files[str(path.relative_to(work))] = (
                        "link", str(path.readlink())
                    )
                elif path.is_file():
                    files[str(path.relative_to(work))] = (
                        "file", path.read_text()
                    )
            return files

        def run_undos(build, count):
            results = {}
            for name in ("cobol", "rust"):
                lead, dirs = self.new_lead(("work",))
                work = dirs["work"]
                build(lead, work)
                undos = []
                for _ in range(count):
                    if name == "cobol":
                        undo = self.run_changes_probe(lead)
                    else:
                        out = subprocess.run(
                            [str(DIFF), "changes-undo", str(lead)],
                            capture_output=True,
                            text=True,
                            check=True,
                        ).stdout
                        undo = json.loads(out)
                    undos.append(undo)
                journal = self.rust_read(lead)
                undone = []
                for rec in journal["records"]:
                    if rec["kind"] != "undone":
                        continue
                    undone.append(
                        {
                            "asked": rec["asked"],
                            "commands": rec["commands"],
                            "files": sorted(
                                str(Path(p).relative_to(work))
                                for p in rec["files"]
                            ),
                        }
                    )
                results[name] = {
                    "ok": [undo["ok"] for undo in undos],
                    "errors": [undo.get("error", "") for undo in undos],
                    "messages": [
                        self.normalize_undo_messages(
                            undo.get("messages", [])
                        )
                        for undo in undos
                    ],
                    "undone": undone,
                    "files": snapshot_files(work),
                }
            return results

        def roots_cleared_later(lead, work):
            one = work / "one"
            one.mkdir()
            a = one / "a.txt"
            a.write_bytes(new)
            mode = a.stat().st_mode
            self.change_blob(lead, old)
            self.write_crafted_journal(
                lead,
                [
                    self.change_terms_record(work, writes=[str(one)]),
                    {"kind": "say", "text": "first"},
                    {
                        "kind": "changed",
                        "id": "c1",
                        "files": [
                            self.change_entry(
                                a,
                                self.change_saved(old, mode),
                                self.change_saved(new, mode),
                            )
                        ],
                    },
                    self.change_terms_record(work, writes=[]),
                ],
            )

        def roots_change_turns(lead, work):
            one = work / "one"
            two = work / "two"
            one.mkdir()
            two.mkdir()
            a = one / "a.txt"
            a.write_bytes(new)
            mode_a = a.stat().st_mode
            b = two / "b.txt"
            b.write_bytes(changed)
            mode_b = b.stat().st_mode
            for content in (old, new, other, changed):
                self.change_blob(lead, content)
            self.write_crafted_journal(
                lead,
                [
                    self.change_terms_record(work, writes=[str(one)]),
                    {"kind": "say", "text": "first"},
                    {
                        "kind": "changed",
                        "id": "c1",
                        "files": [
                            self.change_entry(
                                a,
                                self.change_saved(old, mode_a),
                                self.change_saved(new, mode_a),
                            )
                        ],
                    },
                    self.change_terms_record(work, writes=[str(two)]),
                    {"kind": "say", "text": "second"},
                    {
                        "kind": "changed",
                        "id": "c2",
                        "files": [
                            self.change_entry(
                                b,
                                self.change_saved(other, mode_b),
                                self.change_saved(changed, mode_b),
                            )
                        ],
                    },
                ],
            )

        with self.subTest(case="roots-cleared-later"):
            results = run_undos(roots_cleared_later, 1)
            self.assertEqual(results["cobol"]["ok"], [True], results)
            self.assertEqual(results["rust"]["ok"], [True], results)
            self.assertEqual(
                results["cobol"]["undone"], results["rust"]["undone"],
                results,
            )
            self.assertEqual(
                results["cobol"]["files"], results["rust"]["files"],
                results,
            )
            self.assertEqual(
                results["cobol"]["messages"],
                results["rust"]["messages"],
                results,
            )
            self.assertEqual(
                results["cobol"]["files"]["one/a.txt"][1], "old\n"
            )

        with self.subTest(case="roots-change-turns"):
            results = run_undos(roots_change_turns, 2)
            self.assertEqual(results["cobol"]["ok"], [True, True], results)
            self.assertEqual(results["rust"]["ok"], [True, True], results)
            self.assertEqual(
                results["cobol"]["undone"], results["rust"]["undone"],
                results,
            )
            self.assertEqual(
                results["cobol"]["files"], results["rust"]["files"],
                results,
            )
            self.assertEqual(
                results["cobol"]["messages"],
                results["rust"]["messages"],
                results,
            )
            self.assertEqual(
                results["cobol"]["files"]["one/a.txt"][1], "old\n"
            )
            self.assertEqual(
                results["cobol"]["files"]["two/b.txt"][1], "other\n"
            )

    def test_lead_loop_changes_rejects_malformed_change_records(self):
        old = b"old\n"
        new = b"new\n"

        def malformed_cases(a, mode):
            before = self.change_saved(old, mode)
            after = self.change_saved(new, mode)
            base = {
                "path": str(a),
                "before": before,
                "after": after,
                "added": 0,
                "removed": 0,
                "patch": "",
            }
            cases = {}
            for name in ("before", "after"):
                item = dict(base)
                del item[name]
                cases[f"missing-{name}"] = item
            cases["before-string"] = dict(base, before="not a file")
            cases["added-string"] = dict(base, added="0")
            cases["removed-string"] = dict(base, removed="0")
            cases["patch-number"] = dict(base, patch=0)
            return cases

        for case in (
            "missing-before",
            "missing-after",
            "before-string",
            "added-string",
            "removed-string",
            "patch-number",
        ):
            with self.subTest(case=case):
                lead, dirs = self.new_lead(("work",))
                work = dirs["work"]
                a = work / "a.txt"
                a.write_bytes(new)
                mode = a.stat().st_mode
                self.write_crafted_journal(
                    lead,
                    [
                        self.change_terms_record(work),
                        {"kind": "say", "text": "do it"},
                    ],
                )
                payload = {
                    "kind": "changed",
                    "id": "c1",
                    "files": [malformed_cases(a, mode)[case]],
                }
                payload_path = lead / "malformed.json"
                payload_path.write_text(json.dumps(payload))
                out = subprocess.run(
                    [str(JOURNAL_WRITE_PROBE)],
                    capture_output=True,
                    text=True,
                    env=dict(
                        os.environ,
                        JOURNAL_DIR=str(lead),
                        JOURNAL_PAYLOAD=str(payload_path),
                    ),
                )
                self.assertEqual(out.returncode, 0, out.stderr)
                self.assertTrue(
                    out.stdout.startswith("SHA "), out.stdout
                )
                undo = self.run_changes_probe(lead)
                self.assertFalse(undo["ok"], undo)
                self.assertIn("invalid", undo["error"])
                self.assertEqual(a.read_bytes(), new)
                again = self.run_changes_probe(lead)
                self.assertFalse(again["ok"], again)
                self.assertEqual(again["error"], undo["error"])

        with self.subTest(case="files-non-object"):
            lead, dirs = self.new_lead(("work",))
            work = dirs["work"]
            a = work / "a.txt"
            a.write_bytes(new)
            self.write_crafted_journal(
                lead,
                [
                    self.change_terms_record(work),
                    {"kind": "say", "text": "do it"},
                ],
            )
            payload = {"kind": "changed", "id": "c1", "files": [1]}
            payload_path = lead / "malformed.json"
            payload_path.write_text(json.dumps(payload))
            out = subprocess.run(
                [str(JOURNAL_WRITE_PROBE)],
                capture_output=True,
                text=True,
                env=dict(
                    os.environ,
                    JOURNAL_DIR=str(lead),
                    JOURNAL_PAYLOAD=str(payload_path),
                ),
            )
            self.assertEqual(out.returncode, 0, out.stderr)
            self.assertTrue(out.stdout.startswith("SHA "), out.stdout)
            undo = self.run_changes_probe(lead)
            self.assertFalse(undo["ok"], undo)
            self.assertIn("invalid", undo["error"])
            self.assertEqual(a.read_bytes(), new)

    def test_lead_loop_changes_not_kept_truncates_utf8_boundary(self):
        for codepoint in (0xE9, 0x7FF):
            with self.subTest(codepoint=codepoint):
                lead, work, config = self.make_changes_fixture(
                    {"a.txt": "old\n"}
                )
                task = f"lead changes long utf8 error {codepoint}"
                Handler.reset(
                    {
                        task: [
                            tool_response(
                                [
                                    (
                                        "call_delegate",
                                        "delegate",
                                        json.dumps(
                                            {
                                                "subagents": [
                                                    {
                                                        "name": "builder",
                                                        "task": "change files",
                                                        "role": "builder",
                                                        "model": "mock",
                                                        "changes": True,
                                                    }
                                                ]
                                            }
                                        ),
                                    )
                                ],
                                cost="0.000001",
                            ),
                            final("lead after error", cost="0.000001"),
                        ]
                    }
                )
                script = lead / "fake-utf8.py"
                script.write_text(
                    f"#!{sys.executable}\n"
                    "import json, sys\n"
                    "from pathlib import Path\n"
                    f"Path({str(work / '.git')!r}).mkdir()\n"
                    "error = 'a' * 7399 + "
                    f"chr({codepoint}) + 'b' * 100\n"
                    "payload = {'content': json.dumps({'subagents': []}), "
                    "'error': error, 'ran': False, 'requests': 0, "
                    "'searches': 0}\n"
                    "sys.stdout.write("
                    "json.dumps(payload, ensure_ascii=False))\n"
                )
                script.chmod(0o755)
                job = self.lead_job(lead, work, config, task)
                job["orchestrator"] = str(script)
                out = self.run_worker(job)
                self.assertEqual(out.returncode, 0, out.stderr)
                records = self.rust_read(lead)["records"]
                tool = next(
                    rec["outcome"] for rec in records
                    if rec["kind"] == "receipt"
                    and rec["outcome"]["outcome"] == "tool"
                )
                expected = (
                    "a" * 7399
                    + "; changes_not_kept: not_ported: "
                    "git repository change tracking"
                )
                self.assertEqual(tool["error"], expected, tool)
                self.assertFalse(tool["ran"], tool)

    def test_lead_loop_changes_crafted_net_zero_then_undone(self):
        old = b"old\n"
        new = b"new\n"
        other = b"other\n"
        changed = b"changed\n"

        def build(lead, work):
            a = work / "a.txt"
            a.write_bytes(new)
            mode_a = a.stat().st_mode
            b = work / "b.txt"
            b.write_bytes(other)
            mode_b = b.stat().st_mode
            for content in (old, new, other, changed):
                self.change_blob(lead, content)
            self.write_crafted_journal(
                lead,
                [
                    self.change_terms_record(work),
                    {"kind": "say", "text": "first"},
                    {
                        "kind": "changed",
                        "id": "c1",
                        "files": [
                            self.change_entry(
                                a,
                                self.change_saved(old, mode_a),
                                self.change_saved(new, mode_a),
                            )
                        ],
                    },
                    {"kind": "say", "text": "second"},
                    {
                        "kind": "changed",
                        "id": "c2",
                        "files": [
                            self.change_entry(
                                b,
                                self.change_saved(other, mode_b),
                                self.change_saved(changed, mode_b),
                            )
                        ],
                    },
                    {
                        "kind": "changed",
                        "id": "c3",
                        "files": [
                            self.change_entry(
                                b,
                                self.change_saved(changed, mode_b),
                                self.change_saved(other, mode_b),
                            )
                        ],
                    },
                ],
            )

        results = {}
        for name in ("cobol", "rust"):
            lead, dirs = self.new_lead(("work",))
            work = dirs["work"]
            build(lead, work)
            undos = []
            for _ in range(2):
                if name == "cobol":
                    undo = self.run_changes_probe(lead)
                else:
                    out = subprocess.run(
                        [str(DIFF), "changes-undo", str(lead)],
                        capture_output=True,
                        text=True,
                        check=True,
                    ).stdout
                    undo = json.loads(out)
                undos.append(undo)
            journal = self.rust_read(lead)
            undone = []
            for rec in journal["records"]:
                if rec["kind"] != "undone":
                    continue
                undone.append(
                    {
                        "asked": rec["asked"],
                        "commands": rec["commands"],
                        "files": sorted(
                            str(Path(p).relative_to(work))
                            for p in rec["files"]
                        ),
                    }
                )
            results[name] = {
                "ok": [undo["ok"] for undo in undos],
                "errors": [undo.get("error", "") for undo in undos],
                "undone": undone,
                "files": {
                    path.name: path.read_text()
                    for path in sorted(work.iterdir())
                    if path.is_file() and not path.is_symlink()
                },
            }
        self.assertEqual(results["cobol"]["ok"], [True, False], results)
        self.assertEqual(results["rust"]["ok"], [True, False], results)
        self.assertEqual(
            results["cobol"]["undone"], results["rust"]["undone"], results
        )
        self.assertEqual(
            results["cobol"]["files"], results["rust"]["files"], results
        )
        self.assertEqual(results["cobol"]["files"]["a.txt"], "old\n")
        self.assertEqual(results["cobol"]["files"]["b.txt"], "other\n")
        self.assertEqual(
            results["cobol"]["errors"][1],
            "there are no changes left to undo in this thread",
        )
        self.assertEqual(
            results["rust"]["errors"][1],
            "there are no changes left to undo in this thread",
        )

    def test_lead_loop_changes_overlapping_writable_roots(self):
        lead, work, config = self.make_changes_fixture(
            {"a.txt": "old-a\n", "sub/keep.txt": "keep\n"},
            write_rels=("", "sub"),
        )
        task = "lead changes overlapping roots"
        Handler.reset(
            self.delegate_script(
                task,
                [("builder", "builder", "change a",
                  "printf 'new-a\\n' > a.txt")],
            )
        )
        out = self.run_worker(self.lead_job(lead, work, config, task))
        self.assertEqual(out.returncode, 0, out.stderr)
        changed = [
            rec for rec in self.rust_read(lead)["records"]
            if rec["kind"] == "changed"
        ]
        self.assertEqual(len(changed), 1)
        self.assertEqual(
            [Path(f["path"]).relative_to(work).as_posix()
             for f in changed[0]["files"]],
            ["a.txt"],
        )
        undo = self.run_changes_probe(lead)
        self.assertTrue(undo["ok"], undo)
        self.assertEqual((work / "a.txt").read_text(), "old-a\n")
        self.assertEqual((work / "sub/keep.txt").read_text(), "keep\n")

    def test_lead_loop_changes_git_ancestor_fails_closed(self):
        lead, work, config = self.make_changes_fixture(
            {"sub/a.txt": "old\n"},
            write_rels=("sub",),
        )
        (work / ".git").mkdir()
        task = "lead changes git ancestor"
        Handler.reset(
            self.delegate_script(
                task,
                [("builder", "builder", "change a",
                  "printf 'new\\n' > sub/a.txt")],
            )
        )
        out = self.run_worker(self.lead_job(lead, work, config, task))
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(Handler.seen_for("change a"), [])
        records = self.rust_read(lead)["records"]
        tool = next(
            rec["outcome"] for rec in records
            if rec["kind"] == "receipt"
            and rec["outcome"]["outcome"] == "tool"
        )
        self.assertFalse(tool["ran"], tool)
        self.assertIn(
            "not_run: not_ported: git repository change tracking",
            tool["error"],
        )
        self.assertFalse(any(rec["kind"] == "changed" for rec in records))

    def test_lead_loop_changes_not_kept_appends_to_tool_error(self):
        lead, work, config = self.make_changes_fixture({"a.txt": "old\n"})
        task = "lead changes not kept"
        Handler.reset(
            {
                task: [
                    tool_response(
                        [
                            (
                                "call_delegate",
                                "delegate",
                                json.dumps(
                                    {
                                        "subagents": [
                                            {
                                                "name": "builder",
                                                "task": "change files",
                                                "role": "builder",
                                                "model": "mock",
                                                "changes": True,
                                            }
                                        ]
                                    }
                                ),
                            )
                        ],
                        cost="0.000001",
                    )
                ]
            }
        )
        script = lead / "fake-orchestrator.py"
        script.write_text(
            f"#!{sys.executable}\n"
            "from pathlib import Path\n"
            f"Path({str(work / '.git')!r}).mkdir()\n"
        )
        script.chmod(0o755)
        job = self.lead_job(lead, work, config, task)
        job["orchestrator"] = str(script)
        out = self.run_worker(job)
        self.assertEqual(out.returncode, 0, out.stderr)
        records = self.rust_read(lead)["records"]
        tool = next(
            rec["outcome"] for rec in records
            if rec["kind"] == "receipt"
            and rec["outcome"]["outcome"] == "tool"
        )
        self.assertFalse(tool["ran"], tool)
        self.assertIn("no_answer: no subagent finished", tool["error"])
        self.assertIn(
            "; changes_not_kept: not_ported: git repository change tracking",
            tool["error"],
        )

    def test_lead_loop_changes_record_and_undo(self):
        lead, work, config = self.make_changes_fixture(
            {"a.txt": "old-a\n", "c.txt": "old-c\n"}
        )
        task = "lead changes record and undo"
        command = (
            "printf 'new-a\\n' > a.txt && printf 'new-b\\n' > b.txt && "
            "rm c.txt"
        )
        Handler.reset(
            self.delegate_script(
                task,
                [("builder", "builder", "change files task", command)],
            )
        )
        out = self.run_worker(self.lead_job(lead, work, config, task))
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(json.loads(out.stdout), {"ok": True})
        self.assertEqual((work / "a.txt").read_text(), "new-a\n")
        self.assertEqual((work / "b.txt").read_text(), "new-b\n")
        self.assertFalse((work / "c.txt").exists())
        r = self.rust_read(lead)
        self.assertTrue(r["ok"], r)
        changed = [
            rec for rec in r["records"] if rec["kind"] == "changed"
        ]
        self.assertEqual(len(changed), 1, r["records"])
        files = {Path(f["path"]).name: f for f in changed[0]["files"]}
        self.assertEqual(set(files), {"a.txt", "b.txt", "c.txt"})
        self.assertEqual(files["a.txt"]["before"]["blob"] is not None, True)
        self.assertEqual(files["a.txt"]["after"]["blob"] is not None, True)
        self.assertIsNone(files["b.txt"]["before"])
        self.assertIsNotNone(files["b.txt"]["after"])
        self.assertIsNotNone(files["c.txt"]["before"])
        self.assertIsNone(files["c.txt"]["after"])
        tool_ids = [
            rec["id"] for rec in r["records"]
            if rec["kind"] == "intent"
            and rec["effect"]["effect"] == "tool"
        ]
        self.assertEqual(changed[0]["id"], tool_ids[0])
        undo = self.run_changes_probe(lead)
        self.assertTrue(undo["ok"], undo)
        self.assertIn("removed: " + str(work / "b.txt"),
                      "\n".join(undo["messages"]))
        self.assertIn("restored: " + str(work / "a.txt"),
                      "\n".join(undo["messages"]))
        self.assertIn("restored: " + str(work / "c.txt"),
                      "\n".join(undo["messages"]))
        self.assertEqual((work / "a.txt").read_text(), "old-a\n")
        self.assertFalse((work / "b.txt").exists())
        self.assertEqual((work / "c.txt").read_text(), "old-c\n")
        r2 = self.rust_read(lead)
        self.assertTrue(r2["ok"], r2)
        undone = [rec for rec in r2["records"] if rec["kind"] == "undone"]
        self.assertEqual(len(undone), 1, r2["records"])
        self.assertEqual(undone[0]["asked"], task)
        self.assertEqual(undone[0]["commands"], tool_ids)
        self.assertEqual(
            {Path(p).name for p in undone[0]["files"]},
            {"a.txt", "b.txt", "c.txt"},
        )
        again = self.run_changes_probe(lead)
        self.assertFalse(again["ok"], again)
        self.assertEqual(
            again["error"],
            "there are no changes left to undo in this thread",
        )

    def test_lead_loop_changes_undo_matches_rust_undo(self):
        results = {}
        for name in ("cobol", "rust"):
            lead, work, config = self.make_changes_fixture(
                {
                    "a.txt": "old-a\n",
                    "c.txt": "old-c\n",
                    "link": ("symlink", "a.txt"),
                }
            )
            task = "lead changes differential undo"
            command = (
                "printf 'new-a\\n' > a.txt && printf 'new-b\\n' > b.txt && "
                "rm c.txt && rm link && printf 'regular\\n' > link"
            )
            Handler.reset(
                self.delegate_script(
                    task,
                    [("builder", "builder", "change files task", command)],
                )
            )
            out = self.run_worker(
                self.lead_job(lead, work, config, task)
            )
            self.assertEqual(out.returncode, 0, out.stderr)
            if name == "cobol":
                undo = self.run_changes_probe(lead)
                self.assertTrue(undo["ok"], undo)
            else:
                result = subprocess.run(
                    [str(DIFF), "changes-undo", str(lead)],
                    capture_output=True, text=True, check=True,
                ).stdout
                undo = json.loads(result)
                self.assertTrue(undo["ok"], undo)
            state = {
                "files": sorted(p.name for p in work.iterdir()),
                "a": (work / "a.txt").read_text(),
                "c": (work / "c.txt").read_text(),
                "link_is_symlink": (work / "link").is_symlink(),
                "link_target": str((work / "link").readlink())
                if (work / "link").is_symlink()
                else (work / "link").read_text(),
            }
            journal = self.rust_read(lead)
            self.assertTrue(journal["ok"], journal)
            undone = [
                rec for rec in journal["records"]
                if rec["kind"] == "undone"
            ]
            self.assertEqual(len(undone), 1, journal["records"])
            state["asked"] = undone[0]["asked"]
            state["commands"] = len(undone[0]["commands"])
            state["file_names"] = sorted(
                Path(p).name for p in undone[0]["files"]
            )
            state["messages"] = self.normalize_undo_messages(
                undo.get("messages", [])
            )
            results[name] = state
        self.assertEqual(results["cobol"], results["rust"])

    def test_lead_loop_changes_undo_refuses_modified_since(self):
        lead, work, config = self.make_changes_fixture(
            {"a.txt": "old\n"}
        )
        task = "lead changes modified since"
        Handler.reset(
            self.delegate_script(
                task,
                [("builder", "builder", "change a", "printf 'new\\n' > a.txt")],
            )
        )
        out = self.run_worker(self.lead_job(lead, work, config, task))
        self.assertEqual(out.returncode, 0, out.stderr)
        (work / "a.txt").write_text("manual\n")
        undo = self.run_changes_probe(lead)
        self.assertFalse(undo["ok"], undo)
        self.assertIn("modified since", undo["error"])
        self.assertEqual((work / "a.txt").read_text(), "manual\n")
        r = self.rust_read(lead)
        self.assertFalse(any(rec["kind"] == "undone" for rec in r["records"]))

    def test_lead_loop_changes_undo_missing_blob_fails(self):
        lead, work, config = self.make_changes_fixture(
            {"a.txt": "old\n"}
        )
        task = "lead changes missing blob"
        Handler.reset(
            self.delegate_script(
                task,
                [("builder", "builder", "change a", "printf 'new\\n' > a.txt")],
            )
        )
        out = self.run_worker(self.lead_job(lead, work, config, task))
        self.assertEqual(out.returncode, 0, out.stderr)
        r = self.rust_read(lead)
        changed = [
            rec for rec in r["records"] if rec["kind"] == "changed"
        ][0]
        blob = next(
            f["before"]["blob"]
            for f in changed["files"]
            if Path(f["path"]).name == "a.txt"
        )
        (lead / "blobs" / blob).unlink()
        undo = self.run_changes_probe(lead)
        self.assertFalse(undo["ok"], undo)
        self.assertIn("cannot read existing content blob", undo["error"])
        self.assertEqual((work / "a.txt").read_text(), "new\n")
        r2 = self.rust_read(lead)
        self.assertFalse(any(rec["kind"] == "undone" for rec in r2["records"]))

    def test_lead_loop_changes_undo_merges_commands_and_symlink(self):
        lead, work, config = self.make_changes_fixture(
            {"a.txt": "old-a\n", "link": ("symlink", "a.txt")}
        )
        task = "lead changes merge and symlink"
        scripts = self.delegate_script(
            task,
            [
                (
                    "builder",
                    "builder",
                    "replace symlink",
                    "rm link && printf 'regular\\n' > link",
                ),
                (
                    "builder2",
                    "builder2",
                    "change a",
                    "printf 'new-a\\n' > a.txt",
                ),
            ],
        )
        Handler.reset(scripts)
        out = self.run_worker(self.lead_job(lead, work, config, task))
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertTrue((work / "link").is_file())
        self.assertFalse((work / "link").is_symlink())
        r = self.rust_read(lead)
        changed = [
            rec for rec in r["records"] if rec["kind"] == "changed"
        ]
        self.assertEqual(len(changed), 2, r["records"])
        undo = self.run_changes_probe(lead)
        self.assertTrue(undo["ok"], undo)
        self.assertTrue((work / "link").is_symlink())
        self.assertEqual((work / "link").readlink(), Path("a.txt"))
        self.assertEqual((work / "a.txt").read_text(), "old-a\n")
        r2 = self.rust_read(lead)
        undone = [
            rec for rec in r2["records"] if rec["kind"] == "undone"
        ]
        self.assertEqual(len(undone), 1, r2["records"])
        self.assertEqual(len(undone[0]["commands"]), 2)
        self.assertEqual(
            {Path(p).name for p in undone[0]["files"]},
            {"a.txt", "link"},
        )

    def test_lead_loop_changes_undo_turn_by_turn(self):
        lead, work, config = self.make_changes_fixture(
            {"a.txt": "old-a\n", "b.txt": "old-b\n"}
        )
        first = "lead changes first turn"
        second = "lead changes second turn"
        Handler.reset(
            self.delegate_script(
                first,
                [("builder", "builder", "change a", "printf 'new-a\\n' > a.txt")],
            )
        )
        out = self.run_worker(self.lead_job(lead, work, config, first))
        self.assertEqual(out.returncode, 0, out.stderr)
        Handler.reset(
            self.delegate_script(
                second,
                [("builder2", "builder2", "change b", "printf 'new-b\\n' > b.txt")],
            )
        )
        out = self.run_worker(self.lead_job(lead, work, config, second))
        self.assertEqual(out.returncode, 0, out.stderr)
        undo1 = self.run_changes_probe(lead)
        self.assertTrue(undo1["ok"], undo1)
        self.assertEqual((work / "a.txt").read_text(), "new-a\n")
        self.assertEqual((work / "b.txt").read_text(), "old-b\n")
        undo2 = self.run_changes_probe(lead)
        self.assertTrue(undo2["ok"], undo2)
        self.assertEqual((work / "a.txt").read_text(), "old-a\n")
        self.assertEqual((work / "b.txt").read_text(), "old-b\n")
        undo3 = self.run_changes_probe(lead)
        self.assertFalse(undo3["ok"], undo3)


    def test_lead_loop_changes_exclude_secrets_and_reject_git(self):
        lead, work, config = self.make_changes_fixture(
            {"a.txt": "old\n"}
        )
        (work / ".env").write_text("verysecret\n")
        (work / ".cargo").mkdir()
        (work / ".cargo" / "credentials.toml").write_text("cargosecret\n")
        (work / ".cargo" / "keep.txt").write_text("cargokeep\n")
        (work / ".cargo" / "credentials_helper").write_text("helperkeep\n")
        (work / "id_rsa.pub").mkdir()
        (work / "id_rsa.pub" / "note.txt").write_text("keysecret\n")
        (work / "id_ecdsa.pub").mkdir()
        (work / "id_ecdsa.pub" / "note.txt").write_text("ecdsasecret\n")
        task = "lead changes secret exclusion"
        Handler.reset(
            self.delegate_script(
                task,
                [("builder", "builder", "change a", "printf 'new\\n' > a.txt")],
            )
        )
        out = self.run_worker(self.lead_job(lead, work, config, task))
        self.assertEqual(out.returncode, 0, out.stderr)
        r = self.rust_read(lead)
        changed = [
            rec for rec in r["records"] if rec["kind"] == "changed"
        ][0]
        self.assertEqual(
            {Path(f["path"]).name for f in changed["files"]},
            {"a.txt"},
        )
        blob_texts = []
        for blob in (lead / "blobs").iterdir():
            text = blob.read_text()
            blob_texts.append(text)
            self.assertNotIn("verysecret", text)
            self.assertNotIn("cargosecret", text)
            self.assertNotIn("keysecret", text)
            self.assertNotIn("ecdsasecret", text)
        self.assertIn("cargokeep\n", blob_texts)
        self.assertIn("helperkeep\n", blob_texts)
        undo = self.run_changes_probe(lead)
        self.assertTrue(undo["ok"], undo)
        self.assertEqual((work / "a.txt").read_text(), "old\n")

        lead2, work2, config2 = self.make_changes_fixture(
            {"a.txt": "old\n"}
        )
        (work2 / ".git").mkdir()
        task2 = "lead changes git rejection"
        Handler.reset(
            {
                task2: [
                    tool_response(
                        [
                            (
                                "call_git",
                                "delegate",
                                json.dumps(
                                    {
                                        "subagents": [
                                            {
                                                "name": "builder",
                                                "task": "git task",
                                                "role": "builder",
                                                "model": "mock",
                                                "changes": True,
                                            }
                                        ]
                                    }
                                ),
                            )
                        ],
                        cost="0.000001",
                    ),
                    final("lead after git refusal", cost="0.000001"),
                ]
            }
        )
        out = self.run_worker(
            self.lead_job(lead2, work2, config2, task2)
        )
        self.assertEqual(out.returncode, 0, out.stderr)
        self.assertEqual(Handler.seen_for("git task"), [])
        r2 = self.rust_read(lead2)
        self.assertTrue(r2["ok"], r2)
        tool = next(
            rec["outcome"]
            for rec in r2["records"]
            if rec["kind"] == "receipt"
            and rec["outcome"]["outcome"] == "tool"
        )
        self.assertFalse(tool["ran"], tool)
        self.assertIn(
            "not_run: not_ported: git repository change tracking",
            tool["error"],
        )
        self.assertFalse(any(rec["kind"] == "changed" for rec in r2["records"]))


    def test_lead_loop_changes_undo_refusal_matches_rust(self):
        results = {}
        for name in ("cobol", "rust"):
            lead, work, config = self.make_changes_fixture(
                {"a.txt": "old\\n"}
            )
            task = "lead changes differential refusal"
            Handler.reset(
                self.delegate_script(
                    task,
                    [("builder", "builder", "change a",
                      "printf 'new\\n' > a.txt")],
                )
            )
            out = self.run_worker(
                self.lead_job(lead, work, config, task)
            )
            self.assertEqual(out.returncode, 0, out.stderr)
            (work / "a.txt").write_text("manual\n")
            if name == "cobol":
                undo = self.run_changes_probe(lead)
            else:
                result = subprocess.run(
                    [str(DIFF), "changes-undo", str(lead)],
                    capture_output=True, text=True, check=True,
                ).stdout
                undo = json.loads(result)
            self.assertFalse(undo["ok"], undo)
            if name == "cobol":
                self.assertEqual(
                    undo["error"],
                    "undo is not possible, because these files have been "
                    f"modified since: {work / 'a.txt'}",
                )
            else:
                self.assertEqual(
                    undo["error"],
                    "nothing was undone: a.txt has been modified since",
                )
            journal = self.rust_read(lead)
            self.assertFalse(
                any(rec["kind"] == "undone" for rec in journal["records"])
            )
            results[name] = {
                "a": (work / "a.txt").read_text(),
                "undone": False,
            }
        self.assertEqual(results["cobol"], results["rust"])

if __name__ == "__main__":
    unittest.main()
