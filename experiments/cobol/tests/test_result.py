#!/usr/bin/env python3
"""Differential tests for events::ending and subagents::result in COBOL.

The Rust authority is exercised through experiments/cobol/diff:
  * simulate-subagent calls the real skein::subagents::send with a worker
    implemented by the same harness (--subagent mode) that writes real
    journals through skein::journal.
  * journal-read exposes journal::read and events::ending.
The COBOL side is tests/result_probe.cob linked with src/result.cob.
"""

import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUILD = ROOT / "build"
PROBE = BUILD / "result_probe"
JPROBE = BUILD / "journal_probe"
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
            str(PROBE),
            str(ROOT / "tests/result_probe.cob"),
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
            "-o",
            str(JPROBE),
            str(ROOT / "tests/journal_probe.cob"),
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


class ResultTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build()

    def temp_dir(self):
        d = Path(tempfile.mkdtemp(prefix="skein-cobol-result-"))
        self.addCleanup(lambda: shutil.rmtree(d, ignore_errors=True))
        return d

    def simulate(self, lead, task, name="one", role="look"):
        out = subprocess.run(
            [str(DIFF), "simulate-subagent", str(lead), name, role, task],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        return json.loads(out)

    def cobol_result(self, dir_path, before, name, role, said, is_stderr, expected):
        env = dict(os.environ)
        env["RESULT_MODE"] = "result"
        env["RESULT_DIR"] = str(dir_path)
        env["RESULT_BEFORE"] = str(before)
        env["RESULT_NAME"] = name
        env["RESULT_ROLE"] = role
        env["RESULT_SAID"] = said
        env["RESULT_ISSTDERR"] = str(is_stderr)
        env["RESULT_DURATION"] = str(expected.get("duration_ms", 0))
        env["RESULT_DURPRESENT"] = "1" if "duration_ms" in expected else "0"
        out = subprocess.run(
            [str(PROBE)], env=env, capture_output=True, text=True, check=True
        ).stdout.strip()
        self.assertTrue(out.startswith("RESULT "), out)
        return json.loads(out.split(" ", 2)[2])

    def check_scenario(self, task, name="one", role="look"):
        lead = self.temp_dir()
        info = self.simulate(lead, task, name, role)
        expected = json.loads(info["content"])["subagents"][0]
        dir_path = lead / "helpers" / name
        said = ""
        side = lead / "helpers" / f"{name}.stderr"
        if side.exists():
            said = side.read_text()
        got = self.cobol_result(dir_path, 0, name, role, said, 1, expected)
        self.assertEqual(got, expected, f"task={task}")
        return lead, expected

    def test_answer_and_cost_variants(self):
        for task in [
            "ANSWER hello",
            "ANSWER_FREE free",
            "PLAN plan",
            "UNKNOWN unk",
            "FAILED",
            "STOPPED",
            "NOTSENT",
            "OPEN",
            "TOOL",
        ]:
            with self.subTest(task=task):
                self.check_scenario(task)

    def test_long_answer_truncation(self):
        lead, expected = self.check_scenario("LONG")
        self.assertIn("omitted_bytes", expected)
        self.assertEqual(expected["omitted_bytes"], 40000 - 24576)
        self.assertEqual(len(expected["answer"].encode()), 24576)

    def test_stderr_and_no_journal_fallbacks(self):
        for task in [
            "NOJOURNAL",
            "STDERR_JSON boom",
            "STDERR_TEXT hello world",
        ]:
            with self.subTest(task=task):
                self.check_scenario(task)

    def test_continuation_uses_new_records_only(self):
        lead = self.temp_dir()
        self.simulate(lead, "ANSWER first")
        before = len(
            json.loads(
                subprocess.run(
                    [str(DIFF), "journal-read", str(lead / "helpers/one")],
                    capture_output=True,
                    text=True,
                    check=True,
                ).stdout
            )["records"]
        )
        info = self.simulate(lead, "CONTINUE second")
        expected = json.loads(info["content"])["subagents"][0]
        self.assertEqual(expected["answer"], "second")
        got = self.cobol_result(
            lead / "helpers/one", before, "one", "look", "", 1, expected
        )
        self.assertEqual(got, expected)


if __name__ == "__main__":
    unittest.main()
