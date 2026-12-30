#!/usr/bin/env python3
"""End-to-end tests for a COBOL lead launching a COBOL subagent worker.

The lead is experiments/cobol/src/orchestrator.cob, the worker is
experiments/cobol/src/worker.cob, and the provider is the COBOL provider client
calling a deterministic loopback HTTP mock. The worker writes its journal with
the COBOL journal writer. The resulting journal is read and checked by the
production Rust implementation through experiments/cobol/diff.
"""

import json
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

    def log_message(self, *args):
        pass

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
            self.send_response(429)
            self.send_header("Retry-After", "2")
            self.send_header("Content-Length", "0")
            self.send_header("Connection", "close")
            self.end_headers()
            return
        reply = json.dumps(
            {
                "model": Handler.model,
                "provider": Handler.provider,
                "choices": [
                    {"message": {"role": "assistant", "content": Handler.text}}
                ],
                "usage": {
                    "prompt_tokens": 5,
                    "completion_tokens": 7,
                    "cost": Handler.cost,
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


def job(lead, name, task, route, role="look", folder=None):
    return {
        "lead": str(lead),
        "pid": 1,
        "role": role,
        "lead_role": role,
        "name": name,
        "task": task,
        "given": None,
        "route": route,
        "effort": None,
        "changes": False,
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
        "folder": str(folder or lead),
        "timeout_ms": 3000,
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

    def temp_dir(self):
        d = Path(tempfile.mkdtemp(prefix="skein-cobol-worker-"))
        self.addCleanup(lambda: shutil.rmtree(d, ignore_errors=True))
        return d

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
        route = self.route()
        result = self.run_lead(
            lead,
            [job(lead, "one", "explain the experiment", route)],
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
        route = self.route()
        result = self.run_lead(
            lead,
            [
                job(lead, "alpha", "task alpha", route),
                job(lead, "beta", "task beta", route),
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
        for name in ("alpha", "beta"):
            r = self.rust_read(lead / "helpers" / name)
            self.assertTrue(r["ok"], r)
            self.assertEqual(r["tail"], {"kind": "clean"})
            self.assertEqual(r["ending"]["state"], "finished")
            self.assertEqual(len(r["records"]), 5)

    def test_continuation_appends_without_second_open(self):
        lead = self.temp_dir()
        route = self.route()
        self.run_lead(lead, [job(lead, "one", "first", route)])
        Handler.text = "second answer"
        result = self.run_lead(lead, [job(lead, "one", "second", route)])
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

    def test_provider_error_and_busy_become_failed_receipts(self):
        for mode in ("error", "busy"):
            with self.subTest(mode=mode):
                Handler.mode = mode
                lead = self.temp_dir()
                route = self.route()
                result = self.run_lead(lead, [job(lead, "one", "task", route)])
                sub = json.loads(result["content"])["subagents"][0]
                # A busy reply has again_in and is not an ending event, so Rust
                # reports the thread as stopped without an answer; HTTP 500 is
                # a failed ending.
                expected_state = "failed" if mode == "error" else "stopped"
                self.assertEqual(sub["state"], expected_state, sub)
                self.assertEqual(sub["requests"], 1, sub)
                r = self.rust_read(lead / "helpers" / "one")
                self.assertTrue(r["ok"], r)
                self.assertEqual(r["tail"], {"kind": "clean"})
                self.assertEqual(r["ending"]["state"], expected_state)
                receipt = r["records"][4]["outcome"]
                self.assertEqual(receipt["status"], "failed")
                self.assertEqual(receipt["http_status"], 500 if mode == "error" else 429)
                if mode == "busy":
                    self.assertEqual(receipt["again_in"], 2)
                    self.assertIsNone(receipt["error"])
                else:
                    self.assertIsInstance(receipt["error"], str)

    def test_worker_rejects_missing_route_with_json_error(self):
        lead = self.temp_dir()
        bad = job(lead, "one", "task", None)
        result = self.run_lead(lead, [bad])
        self.assertFalse(result["ran"], result)
        self.assertEqual(result["error"], "no_answer: no subagent finished")
        sub = json.loads(result["content"])["subagents"][0]
        self.assertEqual(sub["state"], "not sent", sub)
        self.assertIn("route", sub["why"])
        self.assertFalse((lead / "helpers" / "one" / "journal.hlog").exists())

    def test_task_escaping_and_unicode_round_trip(self):
        lead = self.temp_dir()
        route = self.route()
        task = 'quote " and backslash \\ and newline\nand unicode \u00e9'
        self.run_lead(lead, [job(lead, "one", task, route)])
        sent = json.loads(Handler.seen[0][2])
        self.assertEqual(sent["messages"][0]["content"], task)
        r = self.rust_read(lead / "helpers" / "one")
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["records"][2]["text"], task)
        self.assertEqual(r["ending"]["state"], "finished")


if __name__ == "__main__":
    unittest.main()
