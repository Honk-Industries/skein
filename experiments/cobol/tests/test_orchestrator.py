#!/usr/bin/env python3
"""Differential tests for the native COBOL subagent orchestrator.

Rust authority: experiments/cobol/diff simulate-batch and simulate-batch-cancel
call the real skein::subagents::send with the same worker harness (--subagent)
used by the COBOL orchestrator. Concurrency, cancellation, signal escalation,
stderr capture, failure isolation and child reaping are compared.
"""

import json
import os
import shutil
import signal
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUILD = ROOT / "build"
ORCH = BUILD / "orchestrator"
DIFF_DIR = ROOT / "diff"
DIFF = DIFF_DIR / "target/debug/skein-cobol-diff"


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
        ["cargo", "build", "--offline"],
        cwd=DIFF_DIR,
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
    }


class OrchestratorTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build()

    def temp_dir(self):
        d = Path(tempfile.mkdtemp(prefix="skein-cobol-orch-"))
        self.addCleanup(lambda: shutil.rmtree(d, ignore_errors=True))
        return d

    def rust_run(self, jobs, maxc, cancel_ms=None):
        lead = self.temp_dir()
        spec = lead / "jobs.json"
        spec.write_text(json.dumps(jobs))
        cmd = [str(DIFF), "simulate-batch-cancel" if cancel_ms is not None else "simulate-batch", str(lead), str(spec), str(maxc)]
        if cancel_ms is not None:
            cmd.append(str(cancel_ms))
        out = subprocess.run(cmd, capture_output=True, text=True, check=True, timeout=30).stdout
        return json.loads(out), lead

    def cobol_run(self, jobs, maxc, cancel_ms=None, worker=None):
        lead = self.temp_dir()
        cfg = {
            "max_concurrency": maxc,
            "worker": worker or str(DIFF),
            "jobs": [
                full_job(
                    lead,
                    j["name"],
                    j["task"],
                    j.get("role", "look"),
                    j.get("seconds", 60),
                    j.get("max_concurrency"),
                )
                for j in jobs
            ],
        }
        path = lead / "config.json"
        path.write_text(json.dumps(cfg))
        if cancel_ms is None:
            out = subprocess.run(
                [str(ORCH), str(path)], capture_output=True, text=True, timeout=30
            )
            self.assertEqual(out.returncode, 0, out.stderr)
            return json.loads(out.stdout), lead, 0.0
        began = time.monotonic()
        proc = subprocess.Popen(
            [str(ORCH), str(path)], stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True
        )
        time.sleep(cancel_ms / 1000.0)
        proc.send_signal(signal.SIGTERM)
        out, err = proc.communicate(timeout=30)
        self.assertEqual(proc.returncode, 0, err)
        return json.loads(out), lead, time.monotonic() - began

    @staticmethod
    def normalize(result):
        content = json.loads(result["content"])
        for item in content["subagents"]:
            item.pop("duration_ms", None)
        return {
            "error": result["error"],
            "ran": result["ran"],
            "requests": result["requests"],
            "searches": result["searches"],
            "subagents": content["subagents"],
        }

    def assert_no_workers(self, lead):
        ps = subprocess.run(["/bin/ps", "-axo", "pid,command"], capture_output=True, text=True).stdout
        self.assertNotIn(str(lead), ps, f"worker process still running for {lead}")

    def differential(self, jobs, maxc, cancel_ms=None):
        rust, rlead = self.rust_run(jobs, maxc, cancel_ms)
        cobol, clead, elapsed = self.cobol_run(jobs, maxc, cancel_ms)
        self.assertEqual(self.normalize(cobol), self.normalize(rust))
        self.assert_no_workers(clead)
        return rust, cobol, elapsed

    def test_basic_concurrency_and_failure_isolation(self):
        rust, cobol, _ = self.differential(
            [
                {"name": "one", "task": "ANSWER hello"},
                {"name": "two", "task": "ANSWER world"},
                {"name": "three", "task": "STDERR_JSON boom"},
            ],
            2,
        )
        self.assertTrue(cobol["ran"])
        self.assertEqual(cobol["requests"], 2)

    def test_concurrency_limit_and_role_cap(self):
        jobs = [
            {"name": "a1", "task": "MEET 2 alpha", "role": "alpha", "max_concurrency": 1},
            {"name": "a2", "task": "MEET 2 alpha", "role": "alpha", "max_concurrency": 1},
            {"name": "b1", "task": "SLEEP 3000", "role": "beta"},
            {"name": "b2", "task": "SLEEP 3000", "role": "beta"},
        ]
        rust, cobol, _ = self.differential(jobs, 3)
        answers = {s["name"]: s.get("answer") for s in json.loads(cobol["content"])["subagents"]}
        self.assertEqual(answers["a1"], "alone")
        self.assertEqual(answers["a2"], "alone")
        self.assertEqual(answers["b1"], "slept")
        self.assertEqual(answers["b2"], "slept")

    def test_cancellation_stops_hanging_workers(self):
        jobs = [{"name": "one", "task": "HANG"}, {"name": "two", "task": "HANG"}]
        rust, cobol, elapsed = self.differential(jobs, 2, cancel_ms=300)
        self.assertLess(elapsed, 5.0)
        self.assertEqual(cobol["error"], "stopped_by_owner: you stopped it")
        for item in json.loads(cobol["content"])["subagents"]:
            self.assertEqual(item["state"], "stopped")

    def test_sigkill_escalation_for_stubborn_worker(self):
        jobs = [{"name": "one", "task": "STUBBORN"}]
        began = time.monotonic()
        rust, cobol, elapsed = self.differential(jobs, 1, cancel_ms=300)
        self.assertGreater(elapsed, 7.5)
        self.assertLess(elapsed, 12.0)

    def test_nonblocking_stdout_stderr_capture(self):
        # Rust does not drain stderr while the child runs, so this is a COBOL-only
        # regression test for large concurrent output (200 KiB stdout and stderr).
        jobs = [{"name": "flood", "task": "FLOOD"}]
        began = time.monotonic()
        result, lead, _ = self.cobol_run(jobs, 1)
        elapsed = time.monotonic() - began
        self.assertLess(elapsed, 5.0)
        sub = json.loads(result["content"])["subagents"][0]
        self.assertEqual((sub["state"], sub["answer"]), ("finished", "flooded"))
        self.assert_no_workers(lead)

    def test_start_failure_isolation_and_cleanup(self):
        jobs = [
            {"name": "one", "task": "ANSWER x"},
            {"name": "two", "task": "ANSWER y"},
        ]
        result, lead, _ = self.cobol_run(jobs, 2, worker="/nonexistent/worker")
        self.assertFalse(result["ran"])
        self.assertEqual(result["error"], "no_answer: no subagent finished")
        for sub in json.loads(result["content"])["subagents"]:
            self.assertEqual(sub["state"], "not sent")
            self.assertIn("start a subagent: error", sub["why"])
        self.assert_no_workers(lead)


if __name__ == "__main__":
    unittest.main()
