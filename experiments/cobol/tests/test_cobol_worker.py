#!/usr/bin/env python3
"""End-to-end tests for a COBOL lead launching a COBOL subagent worker.

The lead is experiments/cobol/src/orchestrator.cob, the worker is
experiments/cobol/src/worker.cob, and the provider is the COBOL provider client
calling a deterministic loopback HTTP mock. The worker writes its journal with
the COBOL journal writer. The resulting journal is read and checked by the
production Rust implementation through experiments/cobol/diff.
"""

import json
import os
import shutil
import subprocess
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUILD = ROOT / "build"
ORCH = BUILD / "orchestrator"
WORKER = BUILD / "worker"
DIFF_DIR = ROOT / "diff"
DIFF = DIFF_DIR / "target/debug/skein-cobol-diff"


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    seen = []
    text = "answer from deterministic mock"
    model = "mock"
    provider = "Mock"
    cost = "0.000001"
    mode = "json"
    busy_status = 429
    tool_command = "true"
    tool_name = "exec"
    tool_args = None
    costs = None
    second_messages = None
    second_inspected = False

    def log_message(self, *args):
        pass

    def send_reply(self, message, cost):
        reply = json.dumps(
            {
                "model": Handler.model,
                "provider": Handler.provider,
                "choices": [{"message": message}],
                "usage": {
                    "prompt_tokens": 5,
                    "completion_tokens": 7,
                    "cost": cost,
                },
            }
        ).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(reply)))
        self.send_header("Connection", "close")
        self.end_headers()
        self.wfile.write(reply)

    def do_POST(self):
        n = int(self.headers.get("Content-Length", "0"))
        body = self.rfile.read(n)
        Handler.seen.append((self.path, dict(self.headers), body))
        if Handler.mode == "error":
            self.send_response(500)
            self.send_header("Content-Length", "0")
            self.send_header("Connection", "close")
            self.end_headers()
            return
        if Handler.mode == "busy":
            self.send_response(Handler.busy_status)
            self.send_header("Retry-After", "2")
            self.send_header("Content-Length", "0")
            self.send_header("Connection", "close")
            self.end_headers()
            return
        if Handler.mode == "tool_then_answer":
            request = json.loads(body)
            if len(Handler.seen) == 1:
                args = (
                    Handler.tool_args
                    if Handler.tool_args is not None
                    else json.dumps({"command": Handler.tool_command})
                )
                message = {
                    "role": "assistant",
                    "content": "",
                    "tool_calls": [
                        {
                            "id": "call_1",
                            "type": "function",
                            "function": {
                                "name": Handler.tool_name,
                                "arguments": args,
                            },
                        }
                    ],
                }
                cost = Handler.costs[0] if Handler.costs else Handler.cost
            else:
                messages = request["messages"]
                Handler.second_messages = messages
                Handler.second_inspected = any(
                    m.get("role") == "assistant" and m.get("tool_calls")
                    for m in messages
                ) and any(
                    m.get("role") == "tool" and m.get("content")
                    for m in messages
                )
                message = {"role": "assistant", "content": Handler.text}
                cost = Handler.costs[1] if Handler.costs else Handler.cost
            self.send_reply(message, cost)
            return
        self.send_reply(
            {"role": "assistant", "content": Handler.text}, Handler.cost
        )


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
    # loopback mock. The production build (build.sh) does not define it.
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
    subprocess.run(
        ["cargo", "build", "--offline"],
        cwd=DIFF_DIR,
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
    )


def job(
    lead, name, task, route, role="look", folder=None, config_dir=None,
    changes=False, requests=10, seconds=60, pid=1,
):
    return {
        "lead": str(lead),
        "pid": pid,
        "role": role,
        "lead_role": role,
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
        "tool_calls": None,
        "max_concurrency": None,
        "seconds": seconds,
        "accept_unknown_cost": False,
        "by_user": True,
        "route_explicit": False,
        "synthetic_direct": True,
        "folder": str(folder or lead),
        "timeout_ms": 3000,
        "config_dir": str(config_dir) if config_dir is not None else None,
    }


class CobolWorkerTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build()
        cls.server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        cls.port = cls.server.server_address[1]
        cls.thread = threading.Thread(target=cls.server.serve_forever, daemon=True)
        cls.thread.start()

    @classmethod
    def tearDownClass(cls):
        cls.server.shutdown()
        cls.server.server_close()

    def setUp(self):
        Handler.seen = []
        Handler.text = "answer from deterministic mock"
        Handler.model = "mock"
        Handler.provider = "Mock"
        Handler.cost = "0.000001"
        Handler.mode = "json"
        Handler.busy_status = 429
        Handler.tool_command = "true"
        Handler.tool_name = "exec"
        Handler.tool_args = None
        Handler.costs = None
        Handler.second_messages = None
        Handler.second_inspected = False

    def temp_dir(self):
        d = Path(tempfile.mkdtemp(prefix="skein-cobol-worker-"))
        self.addCleanup(lambda: shutil.rmtree(d, ignore_errors=True))
        return d

    def role_config(self, lead):
        work = lead / "work"
        work.mkdir(parents=True, exist_ok=True)
        config = lead / "config"
        roles = config / "roles"
        roles.mkdir(parents=True, exist_ok=True)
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
        return config, work

    def route(self, stream=False):
        return {
            "name": "mock",
            "base_url": f"http://127.0.0.1:{self.port}/v1",
            "model": "mock",
            "billing": "local",
            "stream": stream,
        }

    def rust_read(self, dir_path):
        out = subprocess.run(
            [str(DIFF), "journal-read", str(dir_path)],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        return json.loads(out)

    def run_lead(self, lead, jobs, maxc=1):
        cfg = {
            "max_concurrency": maxc,
            "worker": str(WORKER),
            "jobs": jobs,
        }
        path = lead / "config.json"
        path.write_text(json.dumps(cfg))
        out = subprocess.run(
            [str(ORCH), str(path)],
            capture_output=True,
            text=True,
            timeout=30,
        )
        self.assertEqual(out.returncode, 0, out.stderr)
        return json.loads(out.stdout)

    def test_cobol_lead_and_worker_produce_rust_readable_journal(self):
        lead = self.temp_dir()
        config, _ = self.role_config(lead)
        route = self.route()
        result = self.run_lead(
            lead,
            [job(lead, "one", "explain the experiment", route,
                 config_dir=config)],
        )
        self.assertTrue(result["ran"], result)
        self.assertIsNone(result["error"], result)
        self.assertEqual(result["requests"], 1, result)
        content = json.loads(result["content"])
        sub = content["subagents"][0]
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], Handler.text, sub)
        self.assertEqual(sub["role"], "look", sub)
        self.assertEqual(sub["model"], "mock", sub)
        self.assertEqual(sub["requests"], 1, sub)
        self.assertEqual(sub["cost"], "$0.000001", sub)

        # The production Rust journal reader and Thread::check accept the COBOL
        # worker's journal, and events::ending derives a finished subagent.
        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r["records"]],
            ["open", "terms", "say", "intent", "receipt"],
        )
        self.assertEqual(r["ending"], {"state": "finished", "why": None, "by_user": False})
        self.assertEqual(r["records"][0]["role"], "look")
        self.assertEqual(r["records"][0]["renderer"], 1)
        self.assertEqual(len(r["records"][0]["thread"]), 32)
        self.assertEqual(r["records"][1]["route"]["model"], "mock")
        self.assertEqual(r["records"][2]["text"], "explain the experiment")
        self.assertEqual(r["records"][2]["by"], "lead")
        receipt = r["records"][4]
        self.assertEqual(receipt["outcome"]["status"], "completed")
        self.assertEqual(receipt["outcome"]["text"], Handler.text)
        self.assertEqual(receipt["outcome"]["billing"], {"status": "settled", "cost_picos": 1000000})

        # The COBOL provider client sent one deterministic chat request to the mock.
        self.assertEqual(len(Handler.seen), 1)
        path, _, body = Handler.seen[0]
        self.assertEqual(path, "/v1/chat/completions")
        sent = json.loads(body)
        self.assertEqual(sent["model"], "mock")
        self.assertEqual(sent["messages"][0]["content"], "explain the experiment")

    def test_two_cobol_workers_concurrently_against_mock(self):
        lead = self.temp_dir()
        config, _ = self.role_config(lead)
        route = self.route()
        result = self.run_lead(
            lead,
            [
                job(lead, "alpha", "task alpha", route,
                    config_dir=config),
                job(lead, "beta", "task beta", route,
                    config_dir=config),
            ],
            maxc=2,
        )
        self.assertTrue(result["ran"], result)
        content = json.loads(result["content"])
        self.assertEqual(len(content["subagents"]), 2)
        for sub in content["subagents"]:
            self.assertEqual(sub["state"], "finished", sub)
            self.assertEqual(sub["answer"], Handler.text, sub)
        self.assertEqual(len(Handler.seen), 2)
        intent_ids = []
        for name in ("alpha", "beta"):
            r = self.rust_read(lead / "helpers" / name)
            self.assertTrue(r["ok"], r)
            self.assertEqual(r["tail"], {"kind": "clean"})
            self.assertEqual(r["ending"]["state"], "finished")
            self.assertEqual(len(r["records"]), 5)
            ids = [
                record["id"]
                for record in r["records"]
                if record["kind"] == "intent"
            ]
            self.assertEqual(len(ids), 1, ids)
            intent_ids.extend(ids)
        self.assertEqual(len(intent_ids), len(set(intent_ids)), intent_ids)
        self.assertNotEqual(intent_ids[0], intent_ids[1])

    def test_continuation_appends_without_second_open(self):
        lead = self.temp_dir()
        config, _ = self.role_config(lead)
        route = self.route()
        self.run_lead(
            lead, [job(lead, "one", "first", route, config_dir=config)]
        )
        Handler.text = "second answer"
        result = self.run_lead(
            lead, [job(lead, "one", "second", route, config_dir=config)]
        )
        sub = json.loads(result["content"])["subagents"][0]
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "second answer", sub)
        r = self.rust_read(lead / "helpers" / "one")
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r["records"]],
            ["open", "terms", "say", "intent", "receipt", "say", "intent", "receipt"],
        )
        ids = [record["id"] for record in r["records"] if record["kind"] == "intent"]
        self.assertEqual(len(ids), len(set(ids)))
        thread_id = r["records"][0]["thread"]
        self.assertEqual(len(thread_id), 32)
        for intent_id in ids:
            self.assertLessEqual(len(intent_id), 64, intent_id)
            self.assertIn(thread_id, intent_id)

    def test_provider_error_and_busy_become_failed_receipts(self):
        for mode, status in (
            ("error", 500),
            ("busy", 429),
            ("busy", 503),
        ):
            with self.subTest(mode=mode, status=status):
                Handler.mode = mode
                Handler.busy_status = status
                Handler.seen = []
                lead = self.temp_dir()
                config, _ = self.role_config(lead)
                route = self.route()
                result = self.run_lead(
                    lead,
                    [job(lead, "one", "task", route,
                         config_dir=config, seconds=2)],
                )
                sub = json.loads(result["content"])["subagents"][0]
                # Local/metered busy replies are not verified-zero, so the
                # worker clears again_in before the receipt and the thread
                # ends failed rather than retrying.
                self.assertEqual(sub["state"], "failed", sub)
                self.assertEqual(sub["requests"], 1, sub)
                self.assertEqual(len(Handler.seen), 1)
                r = self.rust_read(lead / "helpers" / "one")
                self.assertTrue(r["ok"], r)
                self.assertEqual(r["tail"], {"kind": "clean"})
                self.assertEqual(r["ending"]["state"], "failed")
                receipt = r["records"][4]["outcome"]
                self.assertEqual(receipt["status"], "failed")
                self.assertEqual(receipt["http_status"], status)
                self.assertEqual(
                    receipt["billing"],
                    {"status": "unknown", "reason": f"http_error_{status}"},
                )
                if mode == "busy":
                    self.assertNotIn("again_in", receipt)
                    self.assertIsNone(receipt["error"])
                else:
                    self.assertIsInstance(receipt["error"], str)

    def test_worker_rejects_missing_route_with_json_error(self):
        lead = self.temp_dir()
        config, _ = self.role_config(lead)
        bad = job(lead, "one", "task", None, config_dir=config)
        result = self.run_lead(lead, [bad])
        self.assertFalse(result["ran"], result)
        self.assertEqual(result["error"], "no_answer: no subagent finished")
        sub = json.loads(result["content"])["subagents"][0]
        self.assertEqual(sub["state"], "not sent", sub)
        self.assertIn("route", sub["why"])
        self.assertFalse((lead / "helpers" / "one" / "journal.hlog").exists())

    def test_task_escaping_and_unicode_round_trip(self):
        lead = self.temp_dir()
        config, _ = self.role_config(lead)
        route = self.route()
        task = 'quote " and backslash \\ and newline\nand unicode \u00e9'
        self.run_lead(
            lead, [job(lead, "one", task, route, config_dir=config)]
        )
        sent = json.loads(Handler.seen[0][2])
        self.assertEqual(sent["messages"][0]["content"], task)
        r = self.rust_read(lead / "helpers" / "one")
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["records"][2]["text"], task)
        self.assertEqual(r["ending"]["state"], "finished")


    def test_multi_turn_tool_loop_writes_file_and_continues(self):
        lead = self.temp_dir()
        config, work = self.role_config(lead)
        route = self.route()
        Handler.mode = "tool_then_answer"
        Handler.tool_command = (
            "printf 'made' > made.txt && printf 'tool-output'"
        )
        Handler.text = "final answer after tool"
        Handler.costs = ["0.000001", "0.000002"]
        result = self.run_lead(
            lead,
            [job(lead, "one", "use the tool", route,
                 config_dir=config, changes=True)],
        )
        self.assertTrue(result["ran"], result)
        self.assertIsNone(result["error"], result)
        self.assertEqual(result["requests"], 2, result)
        content = json.loads(result["content"])
        sub = content["subagents"][0]
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "final answer after tool", sub)
        self.assertEqual(sub["requests"], 2, sub)
        self.assertEqual(sub["cost"], "$0.000003", sub)
        self.assertEqual((work / "made.txt").read_text(), "made")

        self.assertTrue(Handler.second_inspected)
        messages = Handler.second_messages
        assistants = [
            m for m in messages if m.get("role") == "assistant"
        ]
        self.assertEqual(len(assistants), 1, messages)
        calls = assistants[0]["tool_calls"]
        self.assertEqual(len(calls), 1, messages)
        self.assertEqual(calls[0]["id"], "call_1")
        self.assertEqual(calls[0]["function"]["name"], "exec")
        tool_msgs = [m for m in messages if m.get("role") == "tool"]
        self.assertEqual(len(tool_msgs), 1, messages)
        self.assertEqual(tool_msgs[0]["tool_call_id"], "call_1")
        self.assertEqual(tool_msgs[0]["name"], "exec")
        tool_content = json.loads(tool_msgs[0]["content"])
        self.assertEqual(tool_content["exit_code"], 0)
        self.assertEqual(tool_content["output"], "tool-output")
        self.assertNotIn("error", tool_content)

        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r["records"]],
            [
                "open", "terms", "say",
                "intent", "receipt",
                "intent", "receipt",
                "intent", "receipt",
            ],
        )
        self.assertEqual(
            r["ending"],
            {"state": "finished", "why": None, "by_user": False},
        )
        terms = r["records"][1]
        self.assertEqual(terms["reads"], [os.path.realpath(str(work))])
        self.assertEqual(terms["writes"], [os.path.realpath(str(work))])
        model_receipt = r["records"][4]["outcome"]
        self.assertEqual(model_receipt["status"], "completed")
        self.assertEqual(len(model_receipt["tool_calls"]), 1)
        tool_intent = r["records"][5]
        self.assertEqual(tool_intent["effect"]["effect"], "tool")
        self.assertEqual(tool_intent["effect"]["function"]["name"], "exec")
        tool_receipt = r["records"][6]["outcome"]
        self.assertTrue(tool_receipt["ran"], tool_receipt)
        self.assertIsNone(tool_receipt["error"], tool_receipt)
        self.assertEqual(
            json.loads(tool_receipt["content"])["output"], "tool-output"
        )
        self.assertIn("used", tool_receipt)
        final_receipt = r["records"][8]["outcome"]
        self.assertEqual(final_receipt["status"], "completed")
        self.assertEqual(final_receipt["text"], "final answer after tool")

        check = subprocess.run(
            [str(DIFF), "request-check", str(thread_dir)],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        checked = json.loads(check)
        self.assertTrue(checked["ok"], checked)
        self.assertEqual(len(checked["checks"]), 2)
        for entry in checked["checks"]:
            self.assertTrue(entry["matches"], entry)

    def test_failed_tool_receipt_and_worker_continues(self):
        lead = self.temp_dir()
        config, _ = self.role_config(lead)
        route = self.route()
        Handler.mode = "tool_then_answer"
        Handler.tool_name = "missing_tool"
        Handler.tool_args = "{}"
        Handler.text = "recovered answer"
        Handler.costs = ["0.000001", "0.000002"]
        result = self.run_lead(
            lead,
            [job(lead, "one", "call a missing tool", route,
                 config_dir=config)],
        )
        self.assertTrue(result["ran"], result)
        self.assertIsNone(result["error"], result)
        self.assertEqual(result["requests"], 2, result)
        content = json.loads(result["content"])
        sub = content["subagents"][0]
        self.assertEqual(sub["state"], "finished", sub)
        self.assertEqual(sub["answer"], "recovered answer", sub)
        self.assertEqual(sub["requests"], 2, sub)
        self.assertEqual(sub["cost"], "$0.000003", sub)
        self.assertTrue(Handler.second_inspected)

        thread_dir = lead / "helpers" / "one"
        r = self.rust_read(thread_dir)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r["records"]],
            [
                "open", "terms", "say",
                "intent", "receipt",
                "intent", "receipt",
                "intent", "receipt",
            ],
        )
        self.assertEqual(r["ending"]["state"], "finished")
        tool_receipt = r["records"][6]
        self.assertEqual(tool_receipt["duration_ms"], 0)
        outcome = tool_receipt["outcome"]
        self.assertFalse(outcome["ran"], outcome)
        expected = (
            'unsupported_tool_requested: there is no tool "missing_tool"'
        )
        self.assertEqual(outcome["error"], expected)
        self.assertEqual(json.loads(outcome["content"]), {"error": expected})
        self.assertNotIn("used", outcome)
        final_receipt = r["records"][8]["outcome"]
        self.assertEqual(final_receipt["status"], "completed")
        self.assertEqual(final_receipt["text"], "recovered answer")

        tool_msgs = [
            m for m in Handler.second_messages if m.get("role") == "tool"
        ]
        self.assertEqual(len(tool_msgs), 1, Handler.second_messages)
        self.assertEqual(
            json.loads(tool_msgs[0]["content"]), {"error": expected}
        )

        check = subprocess.run(
            [str(DIFF), "request-check", str(thread_dir)],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        checked = json.loads(check)
        self.assertTrue(checked["ok"], checked)
        for entry in checked["checks"]:
            self.assertTrue(entry["matches"], entry)

    def test_no_view_forces_one_request_and_rejects_tool_calls(self):
        lead = self.temp_dir()
        config, _ = self.role_config(lead)
        (config / "roles" / "noview.json").write_text(
            json.dumps({"routes": ["mock"]})
        )
        route = self.route()
        Handler.mode = "tool_then_answer"
        Handler.tool_command = "true"
        Handler.text = "should not be reached"
        Handler.costs = ["0.000001", "0.000002"]
        result = self.run_lead(
            lead,
            [job(lead, "one", "try a tool", route, role="noview",
                 config_dir=config)],
        )
        self.assertEqual(len(Handler.seen), 1)
        content = json.loads(result["content"])
        sub = content["subagents"][0]
        self.assertEqual(sub["state"], "failed", sub)
        self.assertEqual(sub["requests"], 1, sub)

        r = self.rust_read(lead / "helpers" / "one")
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r["records"]],
            ["open", "terms", "say", "intent", "receipt"],
        )
        terms = r["records"][1]
        self.assertEqual(terms["reads"], [])
        self.assertNotIn("writes", terms)
        receipt = r["records"][4]["outcome"]
        self.assertEqual(receipt["status"], "failed")
        self.assertEqual(
            receipt["error"],
            "the model requested a tool that is not available",
        )
        self.assertEqual(len(receipt["tool_calls"]), 1)

    def test_request_limit_appends_end_record(self):
        lead = self.temp_dir()
        config, _ = self.role_config(lead)
        route = self.route()
        Handler.mode = "tool_then_answer"
        Handler.tool_command = "true"
        Handler.text = "should not be reached"
        Handler.costs = ["0.000001", "0.000002"]
        result = self.run_lead(
            lead,
            [job(lead, "one", "use one tool", route,
                 config_dir=config, requests=1)],
        )
        self.assertTrue(result["ran"], result)
        self.assertEqual(len(Handler.seen), 1)

        r = self.rust_read(lead / "helpers" / "one")
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(
            [record["kind"] for record in r["records"]],
            [
                "open", "terms", "say",
                "intent", "receipt",
                "intent", "receipt",
                "end",
            ],
        )
        end = r["records"][7]
        self.assertEqual(end["why"], "limit")
        self.assertEqual(
            end["detail"],
            "request_limit_exceeded: the role allows 1 request "
            "for one turn (max_requests in its file)",
        )


if __name__ == "__main__":
    unittest.main()
