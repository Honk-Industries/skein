#!/usr/bin/env python3
"""Differential tests for the COBOL journal writer.

Records appended by tests/journal_write_probe.cob are verified by the real
Rust journal::read through experiments/cobol/diff, including hash chaining,
timestamps, large blob records, writer locking, and refusal of torn tails.
"""

import fcntl
import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUILD = ROOT / "build"
PROBE = BUILD / "journal_write_probe"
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


class JournalWriteTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build()

    def temp_dir(self):
        d = Path(tempfile.mkdtemp(prefix="skein-cobol-jw-"))
        self.addCleanup(lambda: shutil.rmtree(d, ignore_errors=True))
        return d

    def append(self, dir_path, record):
        payload = BUILD / "payload.json"
        payload.write_text(json.dumps(record))
        env = dict(os.environ)
        env["JOURNAL_DIR"] = str(dir_path)
        env["JOURNAL_PAYLOAD"] = str(payload)
        return subprocess.run(
            [str(PROBE)], env=env, capture_output=True, text=True, check=True
        ).stdout.strip()

    def rust_read(self, dir_path):
        out = subprocess.run(
            [str(DIFF), "journal-read", str(dir_path)],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        return json.loads(out)

    def test_append_chain_and_blob_verified_by_rust(self):
        d = self.temp_dir()
        records = [
            {
                "kind": "open",
                "thread": "0123456789abcdef0123456789abcdef",
                "renderer": 1,
                "unix_ms": 1700000000000,
                "role": "look",
            },
            {
                "kind": "terms",
                "folder": "/tmp/work",
                "reads": ["/tmp/work"],
                "route": {
                    "name": "local",
                    "base_url": "http://127.0.0.1:9/v1",
                    "model": "mock",
                    "billing": "local",
                },
            },
            {"kind": "say", "text": "hello", "by": "lead"},
            {"kind": "say", "text": "x" * 40000, "by": "owner"},
        ]
        for i, record in enumerate(records, 1):
            with self.subTest(i=i):
                out = self.append(d, record)
                self.assertTrue(out.startswith("SHA "), out)
                r = self.rust_read(d)
                self.assertTrue(r["ok"], r)
                self.assertEqual(len(r["records"]), i)
                self.assertEqual(r["tail"], {"kind": "clean"})
        self.assertEqual(len(list((d / "blobs").iterdir())), 1)
        self.assertEqual(r["records"][-1]["text"], "x" * 40000)

    def test_append_to_rust_created_journal(self):
        d = self.temp_dir()
        subprocess.run([str(DIFF), "make-basic", str(d)], check=True, stdout=subprocess.DEVNULL)
        before = self.rust_read(d)
        out = self.append(d, {"kind": "say", "text": "from cobol", "by": "owner"})
        self.assertTrue(out.startswith("SHA "), out)
        after = self.rust_read(d)
        self.assertTrue(after["ok"], after)
        self.assertEqual(len(after["records"]), len(before["records"]) + 1)
        self.assertEqual(after["records"][-1]["text"], "from cobol")

    def test_writer_lock_is_exclusive(self):
        d = self.temp_dir()
        self.append(
            d,
            {
                "kind": "open",
                "thread": "0123456789abcdef0123456789abcdef",
                "renderer": 1,
                "unix_ms": 1,
            },
        )
        lock_path = d / "writer.lock"
        for kind in ("flock", "lockf"):
            with self.subTest(kind=kind), open(lock_path, "a+") as f:
                if kind == "flock":
                    fcntl.flock(f.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
                else:
                    fcntl.lockf(f.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
                try:
                    out = self.append(d, {"kind": "say", "text": "blocked", "by": "owner"})
                    self.assertTrue(out.startswith("ERR writer_locked"), out)
                finally:
                    if kind == "flock":
                        fcntl.flock(f.fileno(), fcntl.LOCK_UN)
                    else:
                        fcntl.lockf(f.fileno(), fcntl.LOCK_UN)
        out = self.append(d, {"kind": "say", "text": "allowed", "by": "owner"})
        self.assertTrue(out.startswith("SHA "), out)

    def test_invalid_json_and_torn_tail_refused(self):
        d = self.temp_dir()
        payload = BUILD / "payload.json"
        payload.write_text("not json")
        env = dict(os.environ, JOURNAL_DIR=str(d), JOURNAL_PAYLOAD=str(payload))
        out = subprocess.run([str(PROBE)], env=env, capture_output=True, text=True).stdout
        self.assertTrue(out.startswith("ERR invalid record JSON"), out)
        self.append(
            d,
            {
                "kind": "open",
                "thread": "0123456789abcdef0123456789abcdef",
                "renderer": 1,
                "unix_ms": 1,
            },
        )
        log = d / "journal.hlog"
        log.write_bytes(log.read_bytes()[:-5])
        out = self.append(d, {"kind": "say", "text": "no", "by": "owner"})
        self.assertTrue(out.startswith("ERR the last record is incomplete"), out)


if __name__ == "__main__":
    unittest.main()
