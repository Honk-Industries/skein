#!/usr/bin/env python3
"""Differential tests for context usage and newest-output selection.

The Rust implementations (context_usage::of_thread and journal::newest) are
the behavioral authority. Journals are written through the Rust differential
harness (make-records); COBOL CONTEXT-OF-THREAD and CONTEXT-NEWEST results
must match the Rust context-usage and journal-newest commands.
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
PROBE = BUILD / "context_usage_probe"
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
            str(ROOT / "tests/context_usage_probe.cob"),
            str(ROOT / "src/context_usage.cob"),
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


def terms(system=None, tool_guidance=None):
    record = {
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
    if system is not None:
        record["system"] = system
    if tool_guidance is not None:
        record["tool_guidance"] = tool_guidance
    return record


def say(text, by="owner", piped=None, pictures=None):
    record = {"kind": "say", "text": text, "by": by}
    if piped is not None:
        record["piped"] = piped
    if pictures is not None:
        record["pictures"] = pictures
    return record


def model_intent(mid):
    return {
        "kind": "intent",
        "id": mid,
        "effect": {
            "effect": "model",
            "base_url": "http://127.0.0.1:9/v1",
            "system": None,
            "params": {"model": "mock", "prompt_version": 3},
            "request_sha256": "abc",
            "reserved": 0,
        },
    }


def model_receipt(
    mid,
    text="",
    tool_calls=None,
    status="completed",
    prompt_tokens=5,
    completion_tokens=7,
):
    return {
        "kind": "receipt",
        "id": mid,
        "duration_ms": 1,
        "outcome": {
            "outcome": "model",
            "status": status,
            "http_status": 200,
            "response_provider": None,
            "response_model": None,
            "response_id": None,
            "prompt_tokens": prompt_tokens,
            "cached_tokens": None,
            "completion_tokens": completion_tokens,
            "reasoning_tokens": None,
            "billing": {"status": "settled", "cost_picos": 1},
            "text": text,
            "tool_calls": tool_calls or [],
            "raw": "{}",
            "error": None,
        },
    }


def tool_call(call_id, name="exec", arguments="{}"):
    return {
        "id": call_id,
        "type": "function",
        "function": {"name": name, "arguments": arguments},
    }


def tool_intent(intent_id, call):
    return {
        "kind": "intent",
        "id": intent_id,
        "effect": {
            "effect": "tool",
            "id": call["id"],
            "type": call["type"],
            "function": call["function"],
        },
    }


def tool_receipt(intent_id, content):
    return {
        "kind": "receipt",
        "id": intent_id,
        "duration_ms": 1,
        "outcome": {
            "outcome": "tool",
            "ran": True,
            "error": None,
            "content": content,
        },
    }


def shortened(kept=None):
    record = {"kind": "shortened"}
    if kept is not None:
        record["kept"] = kept
    return record


def undone(files, asked, commands=None):
    return {
        "kind": "undone",
        "files": files,
        "asked": asked,
        "commands": commands or [],
    }


class ContextUsageTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build()

    def temp_dir(self):
        d = Path(tempfile.mkdtemp(prefix="skein-cobol-context-"))
        self.addCleanup(lambda: shutil.rmtree(d, ignore_errors=True))
        return d

    def make_records(self, records):
        d = self.temp_dir()
        path = self.temp_dir() / "records.json"
        path.write_text(json.dumps(records))
        subprocess.run(
            [str(DIFF), "make-records", str(d), str(path)],
            check=True,
            stdout=subprocess.DEVNULL,
        )
        return d

    def rust_usage(self, dir_path):
        out = subprocess.run(
            [str(DIFF), "context-usage", str(dir_path)],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        return json.loads(out)

    def rust_newest(self, dir_path, room):
        out = subprocess.run(
            [str(DIFF), "journal-newest", str(dir_path), str(room)],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        return json.loads(out)

    def cobol_usage(self, dir_path):
        env = dict(os.environ, CTX_MODE="usage", CTX_DIR=str(dir_path))
        out = subprocess.run(
            [str(PROBE)], env=env, capture_output=True, text=True
        )
        if out.returncode != 0:
            self.fail(f"probe failed: {out.stdout!r} {out.stderr!r}")
        line = out.stdout.strip()
        self.assertTrue(line.startswith("OK USAGE "), line)
        parts = line.split()
        measured_present = int(parts[2])
        values = [int(x) for x in parts[3:7]]
        return {
            "ok": True,
            "measured": values[0] if measured_present else None,
            "estimated": values[1],
            "outputs": values[2],
            "rest": values[3],
        }

    def cobol_newest(self, dir_path, room):
        env = dict(
            os.environ,
            CTX_MODE="newest",
            CTX_DIR=str(dir_path),
            CTX_ROOM=str(room),
        )
        out = subprocess.run(
            [str(PROBE)], env=env, capture_output=True, text=True
        )
        if out.returncode != 0:
            self.fail(f"probe failed: {out.stdout!r} {out.stderr!r}")
        line = out.stdout.strip()
        self.assertTrue(line.startswith("OK NEWEST "), line)
        parts = line.split()
        present = int(parts[2])
        after = int(parts[3])
        tokens = int(parts[4])
        return {
            "ok": True,
            "kept": (
                {"after": after, "tokens": tokens} if present else None
            ),
        }

    def assert_usage(self, records, expected=None):
        d = self.make_records(records)
        rust = self.rust_usage(d)
        cobol = self.cobol_usage(d)
        self.assertEqual(cobol, rust, records)
        if expected is not None:
            self.assertEqual(cobol, expected, records)
        return d, rust

    def assert_newest(self, d, room, expected=None):
        rust = self.rust_newest(d, room)
        cobol = self.cobol_newest(d, room)
        self.assertEqual(cobol, rust, f"room={room}")
        if expected is not None:
            self.assertEqual(cobol, expected, f"room={room}")
        return rust

    def test_terms_say_and_model_usage(self):
        records = [
            terms(system="abc", tool_guidance="defg"),
            say("hi é", piped="😀"),
            model_intent("m1"),
            model_receipt(
                "m1",
                "ok",
                tool_calls=[tool_call("c1", arguments="{}")],
                prompt_tokens=10,
                completion_tokens=5,
            ),
        ]
        # Terms 7 bytes -> 2; Say 5 + 4 bytes -> 3; model 2 + 2 -> 1;
        # prompt + completion replaces the estimate with 15.
        self.assert_usage(
            records,
            {
                "ok": True,
                "measured": 15,
                "estimated": 0,
                "outputs": 0,
                "rest": 6,
            },
        )
        # A repeated Terms record only moves the measurement to the
        # estimate; it does not count system text again.
        repeated = records + [terms(system="ignored" * 100)]
        self.assert_usage(
            repeated,
            {
                "ok": True,
                "measured": None,
                "estimated": 15,
                "outputs": 0,
                "rest": 6,
            },
        )
        # A missing or null completion token keeps the length estimate.
        no_completion = [
            say("abcde"),
            model_intent("m1"),
            model_receipt(
                "m1",
                "12345678",
                prompt_tokens=20,
                completion_tokens=None,
            ),
        ]
        # Say 5 bytes -> 2; model text 8 -> 2; estimated resets to
        # ceil(8/4) = 2, rest stays 2 + 2 = 4.
        self.assert_usage(
            no_completion,
            {
                "ok": True,
                "measured": 20,
                "estimated": 2,
                "outputs": 0,
                "rest": 4,
            },
        )
        # Non-completed model receipts are ignored.
        failed = [
            say("x"),
            model_intent("m1"),
            model_receipt(
                "m1",
                "ignored text" * 20,
                status="failed",
                prompt_tokens=999,
                completion_tokens=999,
            ),
        ]
        self.assert_usage(
            failed,
            {
                "ok": True,
                "measured": None,
                "estimated": 1,
                "outputs": 0,
                "rest": 1,
            },
        )

    def test_tool_receipt_and_shortened_usage(self):
        big = json.dumps(
            {
                "output": "a\nb\n" + "x" * 400,
                "omitted_bytes": 17,
                "exit_code": 0,
            },
            separators=(",", ":"),
        )
        records = [
            say("go"),
            model_intent("m1"),
            model_receipt("m1", prompt_tokens=100, completion_tokens=20),
            tool_intent("t1", tool_call("c1")),
            tool_receipt("t1", big),
        ]
        d, usage = self.assert_usage(records)
        self.assertGreater(usage["outputs"], 0)
        self.assertLess(usage["rest"], 1 + (len(big) + 3) // 4)

        # A user-requested Shortened record resets outputs and combines the
        # measured count with the estimate.
        with_short = records + [shortened()]
        d2, usage2 = self.assert_usage(with_short)
        self.assertEqual(usage2["outputs"], 0)
        self.assertIsNone(usage2["measured"])
        self.assertGreater(usage2["estimated"], 0)

        # An automatic Shortened record keeps the listed token count.
        with_kept = records + [shortened({"after": 5, "tokens": 40})]
        all_tokens = usage["measured"] + usage["estimated"]
        gone = max(0, usage["outputs"] - 40)
        expected_estimate = max(
            all_tokens - gone, usage["rest"] + 40
        )
        self.assert_usage(
            with_kept,
            {
                "ok": True,
                "measured": None,
                "estimated": expected_estimate,
                "outputs": 40,
                "rest": usage["rest"],
            },
        )

        # Content whose output is not longer than 300 bytes is not
        # shortened: context_usage then treats the whole content length
        # as saved output tokens, while newest skips it entirely.
        small = json.dumps(
            {"output": "y" * 300, "exit_code": 0}, separators=(",", ":")
        )
        just_over = json.dumps(
            {"output": "y" * 301, "exit_code": 0}, separators=(",", ":")
        )
        for content, expect_shortened in [
            (small, False),
            (just_over, True),
        ]:
            with self.subTest(length=len(content)):
                recs = [
                    say("go"),
                    tool_intent("t1", tool_call("c1")),
                    tool_receipt("t1", content),
                ]
                _, u = self.assert_usage(recs)
                if expect_shortened:
                    self.assertLess(u["outputs"], len(content) // 4)
                    self.assertGreater(u["outputs"], 0)
                else:
                    self.assertEqual(u["outputs"], len(content) // 4)
                d = self.make_records(recs)
                # With only one output there is no older output to omit.
                self.assert_newest(
                    d, 1_000_000, {"ok": True, "kept": None}
                )

    def test_undone_and_pictures_usage(self):
        picture = {
            "name": "a.png",
            "kind": "image/png",
            "data": "AA==",
        }
        records = [
            say("see", pictures=[picture, picture]),
            undone(["a", "bc"], "hi"),
        ]
        # Say 3 bytes -> 1; two pictures -> 4000 each to estimate and
        # outputs. Undone: 130 + 2 + (1+2) + (2+2) = 139 bytes -> 35.
        self.assert_usage(
            records,
            {
                "ok": True,
                "measured": None,
                "estimated": 1 + 4000 + 35,
                "outputs": 4000,
                "rest": 1 + 35,
            },
        )

    def test_newest_room_and_shortened_offsets(self):
        content_a = json.dumps(
            {"output": "alpha\n" + "a" * 400, "exit_code": 0},
            separators=(",", ":"),
        )
        content_b = json.dumps(
            {"output": "beta\n" + "b" * 400, "exit_code": 0},
            separators=(",", ":"),
        )
        records = [
            say("go"),
            model_intent("m1"),
            model_receipt("m1", tool_calls=[tool_call("c1")]),
            tool_intent("t1", tool_call("c1")),
            tool_receipt("t1", content_a),
            model_intent("m2"),
            model_receipt("m2", tool_calls=[tool_call("c2")]),
            tool_intent("t2", tool_call("c2")),
            tool_receipt("t2", content_b),
        ]
        # With the automatic Open record at index 0, content_b is at
        # index 9 and content_a at index 5. The last model receipt is at
        # index 7, so output after it is always kept.
        d, _ = self.assert_usage(records)
        small = self.assert_newest(d, 0)
        self.assertIsNotNone(small["kept"])
        self.assertEqual(small["kept"]["after"], 9)
        n_b = small["kept"]["tokens"]
        self.assertGreater(n_b, 0)
        # A room smaller than the sum of both saves keeps only the newest.
        self.assert_newest(
            d, max(0, n_b - 1), {"ok": True, "kept": small["kept"]}
        )
        # A room that fits every older output leaves nothing to omit.
        self.assert_newest(d, 1_000_000, {"ok": True, "kept": None})
        # Exactly enough room for both also finishes the loop: None.
        self.assert_newest(
            d,
            small["kept"]["tokens"] * 2,
            {"ok": True, "kept": None},
        )

        # A previous automatic Shortened record sets the starting offset,
        # leaving only output after it, so nothing older remains to omit.
        with_kept = records + [shortened({"after": 9, "tokens": n_b})]
        d2 = self.make_records(with_kept)
        self.assert_newest(d2, 0, {"ok": True, "kept": None})
        # A user-requested Shortened record starts at its own index, so
        # older tool receipts are not reconsidered.
        with_user = records + [shortened()]
        d3 = self.make_records(with_user)
        self.assert_newest(d3, 1_000_000, {"ok": True, "kept": None})

        # Only content that can be shortened contributes saves.
        def two_rounds(old_content, new_content):
            return [
                say("go"),
                model_intent("m1"),
                model_receipt("m1", tool_calls=[tool_call("c1")]),
                tool_intent("t1", tool_call("c1")),
                tool_receipt("t1", old_content),
                model_intent("m2"),
                model_receipt("m2", tool_calls=[tool_call("c2")]),
                tool_intent("t2", tool_call("c2")),
                tool_receipt("t2", new_content),
            ]

        old_short = json.dumps(
            {"output": "o" * 301, "exit_code": 0}, separators=(",", ":")
        )
        new_short = json.dumps(
            {"output": "n" * 301, "exit_code": 0}, separators=(",", ":")
        )
        old_exact = json.dumps(
            {"output": "o" * 300, "exit_code": 0}, separators=(",", ":")
        )
        # An older output of 301 bytes is omitted when room is zero.
        d4, _ = self.assert_usage(two_rounds(old_short, new_short))
        kept = self.assert_newest(d4, 0)["kept"]
        self.assertIsNotNone(kept)
        self.assertEqual(kept["after"], 9)
        # An older output of exactly 300 bytes cannot be shortened, so
        # newest does not report an omission.
        d5, _ = self.assert_usage(two_rounds(old_exact, new_short))
        self.assert_newest(d5, 0, {"ok": True, "kept": None})

    def test_error_on_missing_journal(self):
        missing = self.temp_dir() / "missing"
        rust_usage = self.rust_usage(missing)
        rust_newest = self.rust_newest(missing, 100)
        self.assertFalse(rust_usage["ok"])
        self.assertFalse(rust_newest["ok"])
        env = dict(os.environ, CTX_MODE="usage", CTX_DIR=str(missing))
        out = subprocess.run(
            [str(PROBE)], env=env, capture_output=True, text=True
        )
        self.assertTrue(out.stdout.startswith("ERR "), out.stdout)
        env = dict(
            os.environ,
            CTX_MODE="newest",
            CTX_DIR=str(missing),
            CTX_ROOM="100",
        )
        out = subprocess.run(
            [str(PROBE)], env=env, capture_output=True, text=True
        )
        self.assertTrue(out.stdout.startswith("ERR "), out.stdout)


if __name__ == "__main__":
    unittest.main()
