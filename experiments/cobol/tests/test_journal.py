#!/usr/bin/env python3
"""Differential tests for the native COBOL journal reader (src/journal.cob).

The Rust implementation (journal::read, frame::parse_after, Thread::check,
durability::verify_blob_readonly) is the behavioral authority. Each case is
run through experiments/cobol/diff (a Rust harness linked against the real
skein crate) and tests/journal_probe.cob. Framing, SHA-256 integrity, blob
resolution, record validation, and torn-tail reporting are compared.
"""

import hashlib
import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUILD = ROOT / "build"
PROBE = BUILD / "journal_probe"
RESULT_PROBE = BUILD / "result_probe"
DIFF_DIR = ROOT / "diff"
DIFF = DIFF_DIR / "target/debug/skein-cobol-diff"
GENESIS = "0" * 64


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
        [
            "cobc",
            "-x",
            "-fixed",
            "-Wcolumn-overflow",
            "-o",
            str(RESULT_PROBE),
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
        ["cargo", "build", "--offline"],
        cwd=DIFF_DIR,
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
    )


def make_frame(payload, seq, prev):
    if isinstance(payload, dict):
        payload = json.dumps(payload)
    if isinstance(payload, str):
        payload = payload.encode()
    sha = hashlib.sha256(
        b"HJNL2|" + str(seq).encode() + b"|" + prev.encode() + b"|" + payload
    ).hexdigest()
    header = f"HJNL2 {seq} {len(payload)} {prev} {sha}\n".encode()
    return header + payload + b"\nEND " + sha.encode() + b"\n", sha


def make_log(records):
    out = b""
    prev = GENESIS
    for i, payload in enumerate(records, 1):
        frame, prev = make_frame(payload, i, prev)
        out += frame
    return out


def open_record(role=None):
    r = {
        "at": 1700000000000,
        "kind": "open",
        "thread": "0123456789abcdef0123456789abcdef",
        "renderer": 1,
        "unix_ms": 1700000000000,
        "version": "0.4.1",
    }
    if role:
        r["role"] = role
    return json.dumps(r)


def terms_record(**extra):
    r = {
        "at": 1700000000001,
        "kind": "terms",
        "folder": "/tmp/work",
        "reads": ["/tmp/work"],
        "route": {
            "name": "local",
            "base_url": "http://127.0.0.1:9/v1",
            "model": "mock",
            "billing": "local",
        },
    }
    r.update(extra)
    return r


class JournalTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build()

    def rust_read(self, dir_path):
        out = subprocess.run(
            [str(DIFF), "journal-read", str(dir_path)],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        return json.loads(out)

    def cobol_read(self, dir_path):
        out = subprocess.run(
            [str(PROBE), str(dir_path)],
            capture_output=True,
            text=True,
            check=True,
        ).stdout.splitlines()
        if out and out[0].startswith("ERR "):
            return {"ok": False, "error": out[0][4:]}
        result = {"ok": True, "records": []}
        for line in out:
            if line.startswith("OK COUNT "):
                result["count"] = int(line.split()[2])
            elif line.startswith("TAIL "):
                parts = line.split(" ", 4)
                result["tail"] = {
                    "code": int(parts[1]),
                    "offset": int(parts[2]),
                    "detail": parts[3] if len(parts) > 3 else "",
                }
            elif line.startswith("REC "):
                result["records"].append(
                    {"index": int(line.split()[1]), "kind": int(line.split()[2])}
                )
        return result

    def compare(self, dir_path):
        r = self.rust_read(dir_path)
        c = self.cobol_read(dir_path)
        self.assertEqual(c["ok"], r["ok"], f"rust={r} cobol={c}")
        if r["ok"]:
            self.assertEqual(c["count"], len(r["records"]), f"rust={r} cobol={c}")
            kind = r["tail"]["kind"]
            expected_code = {"clean": 0, "torn": 1, "corrupt": 2}[kind]
            self.assertEqual(c["tail"]["code"], expected_code, f"rust={r} cobol={c}")
            if kind != "clean":
                self.assertEqual(c["tail"]["offset"], r["tail"]["offset"], f"rust={r} cobol={c}")
            env = dict(os.environ)
            env["RESULT_MODE"] = "ending"
            env["RESULT_DIR"] = str(dir_path)
            out = subprocess.run(
                [str(RESULT_PROBE)], env=env, capture_output=True, text=True, check=True
            ).stdout.splitlines()
            if out and out[0].startswith("ERR "):
                self.fail(f"ending error: {out[0]}")
            ending = {}
            for line in out:
                if line.startswith("STATE "):
                    ending["state"] = line[6:].strip()
                elif line.startswith("WHY "):
                    parts = line.split(" ", 2)
                    n = int(parts[1])
                    ending["why"] = parts[2] if n > 0 and len(parts) > 2 else None
                elif line.startswith("BYUSER "):
                    ending["by_user"] = int(line.split()[1]) != 0
            self.assertEqual(ending["state"], r["ending"]["state"], f"rust={r} cobol={ending}")
            self.assertEqual(ending.get("why"), r["ending"]["why"], f"rust={r} cobol={ending}")
            self.assertEqual(ending["by_user"], r["ending"]["by_user"], f"rust={r} cobol={ending}")
        return r, c

    def temp_dir(self):
        d = tempfile.mkdtemp(prefix="skein-cobol-journal-")
        self.addCleanup(lambda: shutil.rmtree(d, ignore_errors=True))
        return Path(d)

    def write_log(self, d, data):
        d.mkdir(parents=True, exist_ok=True)
        (d / "journal.hlog").write_bytes(data)
        return d

    def test_rust_generated_journals(self):
        cases = ["make-basic", "make-blob", "make-tool"]
        for case in cases:
            with self.subTest(case=case):
                d = self.temp_dir()
                subprocess.run(
                    [str(DIFF), case, str(d)],
                    check=True,
                    stdout=subprocess.DEVNULL,
                )
                self.compare(d)

    def test_rust_generated_all_record_kinds(self):
        records = [
            terms_record(
                system="Be brief.",
                writes=["/tmp/work"],
                web=False,
                delegation="balanced",
                delegation_pinned=True,
                mcp=["demo"],
                tools=["local"],
                origin={"from": "skein", "like": "look"},
                view_notice="notice",
                route={
                    "name": "paid",
                    "base_url": "http://127.0.0.1:9/v1",
                    "model": "mock",
                    "billing": "metered",
                    "providers": ["Mock"],
                    "effort": "high",
                    "effort_pinned": True,
                    "tier": "fast",
                    "key_file": "/tmp/key",
                    "only_from": "Mock",
                    "only_as": "mock",
                    "settings": {"temperature": 0},
                },
            ),
            {
                "kind": "say",
                "text": "hello",
                "by": "owner",
                "piped": "stdin",
                "pictures": [{"name": "a.png", "kind": "image/png", "data": "AA=="}],
                "note": "n1",
                "with": ["w"],
                "offers": ["https://a.example/"],
                "after": 1,
            },
            {
                "kind": "intent",
                "id": "m1",
                "effect": {
                    "effect": "model",
                    "api": "chat",
                    "base_url": "http://127.0.0.1:9/v1",
                    "billing": "local",
                    "system": "Be brief.",
                    "params": {"model": "mock"},
                    "request_sha256": "abc",
                    "price": {
                        "input_usd": "1",
                        "output_usd": "2",
                        "checked_on": "2026-01-01",
                    },
                    "reserved": "0",
                },
            },
            {
                "kind": "receipt",
                "id": "m1",
                "duration_ms": 5,
                "outcome": {
                    "outcome": "model",
                    "status": "completed",
                    "http_status": 200,
                    "response_provider": "Mock",
                    "response_model": "mock",
                    "response_effort": "high",
                    "response_tier": "fast",
                    "response_id": "r1",
                    "prompt_tokens": 1,
                    "cached_tokens": 0,
                    "cache_write_tokens": 0,
                    "completion_tokens": 2,
                    "reasoning_tokens": 0,
                    "billing": {"status": "settled", "cost_picos": 1000000000},
                    "text": "answer",
                    "tool_calls": [],
                    "items": [],
                    "request_id": "req",
                    "again_in": 1,
                    "raw": "{}",
                    "error": None,
                },
            },
            {
                "kind": "intent",
                "id": "t1",
                "effect": {
                    "effect": "tool",
                    "id": "call1",
                    "type": "function",
                    "function": {"name": "exec", "arguments": "{}"},
                },
            },
            {
                "kind": "receipt",
                "id": "t1",
                "duration_ms": 3,
                "outcome": {
                    "outcome": "tool",
                    "ran": True,
                    "error": None,
                    "content": "{}",
                    "used": {"user_us": 1, "system_us": 2, "peak_rss_bytes": 3},
                },
            },
            {
                "kind": "intent",
                "id": "s1",
                "effect": {
                    "effect": "search",
                    "by": "parallel",
                    "url": "http://127.0.0.1:9/search",
                    "body": {},
                    "price_usd": "0.01",
                },
            },
            {
                "kind": "receipt",
                "id": "s1",
                "duration_ms": 4,
                "outcome": {"outcome": "search", "sent": True, "http_status": 200},
            },
            {
                "kind": "intent",
                "id": "r1",
                "effect": {"effect": "renewal", "url": "http://127.0.0.1:9/token"},
            },
            {
                "kind": "receipt",
                "id": "r1",
                "duration_ms": 6,
                "outcome": {"outcome": "renewal", "sent": True},
            },
            {"kind": "not_copied", "files": 1, "bytes": 2},
            {
                "kind": "changed",
                "id": "t1",
                "files": [
                    {
                        "path": "a.txt",
                        "before": None,
                        "after": {"blob": "a" * 64, "len": 1, "mode": 420},
                        "added": 1,
                        "removed": 0,
                        "patch": "+a",
                    }
                ],
                "doubt": None,
                "ignored": [],
                "lost": [],
            },
            {
                "kind": "page",
                "id": "p1",
                "number": 1,
                "way": ["https://a.example/"],
                "read_at": 1700000000002,
                "shared": True,
                "sha256": "a" * 64,
                "bytes": 10,
                "hidden": 0,
                "dated": "2026-01-01",
                "title": "T",
                "text": "page",
                "links": [],
            },
            {
                "kind": "search",
                "id": "s1",
                "number": 2,
                "by": "parallel",
                "queries": ["q"],
                "goal": None,
                "asked_at": 1700000000003,
                "shared": False,
                "pages": 1,
                "text": "results",
                "links": [],
            },
            {"kind": "shortened", "kept": {"after": 1, "tokens": 10}},
            {"kind": "undone", "files": ["a.txt"], "asked": "hi", "commands": ["t1"]},
            {
                "kind": "ask",
                "id": "q1",
                "ask_kind": "choice",
                "title": "Which?",
                "facts": [["a", "b"]],
                "choices": [["one", "first"], ["two", "second"]],
                "waits": "answer",
                "tool_intent_id": "t1",
            },
            {"kind": "answer", "id": "q1", "choice": 0, "text": "one", "granted": None},
            {
                "kind": "ask",
                "id": "q2",
                "ask_kind": "permission",
                "title": "Allow?",
                "choices": [["yes", "allow"]],
                "waits": "choice",
            },
            {"kind": "withdraw", "id": "q2", "why": "stopped"},
            {"kind": "end", "why": "stopped", "detail": "stopped_by_owner: done"},
        ]
        d = self.temp_dir()
        spec = self.temp_dir() / "records.json"
        spec.write_text(json.dumps(records))
        subprocess.run(
            [str(DIFF), "make-records", str(d), str(spec)],
            check=True,
            stdout=subprocess.DEVNULL,
        )
        r, c = self.compare(d)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["ending"]["state"], "stopped")
        self.assertTrue(r["ending"]["by_user"], r)

    def test_torn_and_corrupt_framing(self):
        d = self.temp_dir()
        log = make_log([open_record(), terms_record(), json.dumps({"kind": "say", "text": "hi"})])
        # truncate at selected offsets in the final record
        last = log.rfind(b"HJNL2 3 ")
        for end in sorted({last + 1, last + 4, last + 8, last + 16, len(log) - 3, len(log) - 1}):
            with self.subTest(end=end):
                t = self.temp_dir()
                self.write_log(t, log[:end])
                self.compare(t)
        # corrupt each byte of an interior record
        second = log.find(b"HJNL2 2 ")
        third = log.find(b"HJNL2 3 ")
        for at in [second, second + 1, second + 7, second + 20, second + 60, third - 1]:
            with self.subTest(at=at):
                bad = bytearray(log)
                bad[at] ^= 1
                t = self.temp_dir()
                self.write_log(t, bytes(bad))
                self.compare(t)

    def test_handcrafted_valid_and_invalid_records(self):
        valid = make_log([open_record(), terms_record()])
        cases = {
            "valid": valid,
            "empty_file": b"",
            "missing_open": make_log([terms_record()]),
            "second_open": make_log([open_record(), open_record()]),
            "bad_thread_id": make_log([open_record().replace("0123456789abcdef", "0123456789ABCDEF")]),
            "bad_renderer": make_log([open_record().replace('"renderer": 1', '"renderer": 2')]),
            "unknown_kind": make_log([open_record(), json.dumps({"kind": "nope"})]),
            "unknown_field": make_log([open_record(), json.dumps({"kind": "say", "text": "x", "extra": 1})]),
            "duplicate_key": make_log([open_record(), '{"kind":"say","text":"a","text":"b"}']),
            "bad_at": make_log([open_record().replace('"at": 1700000000000', '"at": "x"')]),
            "duplicate_effect": make_log([
                open_record(),
                json.dumps({"kind": "intent", "id": "a", "effect": {"effect": "renewal", "url": "u"}}),
                json.dumps({"kind": "intent", "id": "a", "effect": {"effect": "renewal", "url": "u"}}),
            ]),
            "orphan_receipt": make_log([
                open_record(),
                json.dumps({"kind": "receipt", "id": "a", "duration_ms": 0, "outcome": {"outcome": "renewal", "sent": True}}),
            ]),
            "wrong_receipt_type": make_log([
                open_record(),
                json.dumps({"kind": "intent", "id": "a", "effect": {"effect": "renewal", "url": "u"}}),
                json.dumps({"kind": "receipt", "id": "a", "duration_ms": 0, "outcome": {"outcome": "renewal", "sent": True}}),
                json.dumps({"kind": "receipt", "id": "a", "duration_ms": 0, "outcome": {"outcome": "renewal", "sent": True}}),
            ]),
            "second_answer_without_ask": make_log([
                open_record(),
                json.dumps({"kind": "answer", "id": "q", "text": "x"}),
            ]),
            "permission_without_choices": make_log([
                open_record(),
                json.dumps({"kind": "ask", "id": "q", "ask_kind": "permission", "title": "t", "waits": "w"}),
            ]),
            "bad_choice": make_log([
                open_record(),
                json.dumps({"kind": "ask", "id": "q", "ask_kind": "choice", "title": "t", "choices": [["a", "b"]], "waits": "w"}),
                json.dumps({"kind": "answer", "id": "q", "choice": 5, "text": "a"}),
            ]),
        }
        for name, data in cases.items():
            with self.subTest(case=name):
                d = self.temp_dir()
                self.write_log(d, data)
                self.compare(d)

    def test_blob_verification(self):
        d = self.temp_dir()
        subprocess.run([str(DIFF), "make-blob", str(d)], check=True, stdout=subprocess.DEVNULL)
        self.compare(d)
        blobs = list((d / "blobs").iterdir())
        self.assertEqual(len(blobs), 1)
        blob = blobs[0]
        original = blob.read_bytes()
        # digest mismatch
        bad = self.temp_dir()
        shutil.copytree(d, bad, dirs_exist_ok=True)
        (bad / "blobs" / blob.name).write_bytes(original[:-1] + b"y")
        self.compare(bad)
        # length mismatch (shorter and longer)
        short = self.temp_dir()
        shutil.copytree(d, short, dirs_exist_ok=True)
        (short / "blobs" / blob.name).write_bytes(original[:-1])
        self.compare(short)
        long = self.temp_dir()
        shutil.copytree(d, long, dirs_exist_ok=True)
        (long / "blobs" / blob.name).write_bytes(original + b"x")
        self.compare(long)
        # missing blob
        missing = self.temp_dir()
        shutil.copytree(d, missing, dirs_exist_ok=True)
        (missing / "blobs" / blob.name).unlink()
        self.compare(missing)


if __name__ == "__main__":
    unittest.main()
