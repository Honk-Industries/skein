#!/usr/bin/env python3
"""Differential tests for COBOL history rendering (src/history.cob).

The Rust implementation (provider::chat::render and journal::turns_for /
tool_answer) is the behavioral authority. Journals are written through the
Rust differential harness (make-records / make-basic); COBOL HISTORY-RENDER
output must match the Rust journal-render output byte for byte.
"""

import copy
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
PROBE = BUILD / "history_probe"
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
            str(ROOT / "tests/history_probe.cob"),
            str(ROOT / "src/history.cob"),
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


def terms():
    return {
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


def say(text, by=None, piped=None, **extra):
    record = {"kind": "say", "text": text}
    if by is not None:
        record["by"] = by
    if piped is not None:
        record["piped"] = piped
    record.update(extra)
    return record


def model_intent(mid, params=None, system=None, sha="abc"):
    return {
        "kind": "intent",
        "id": mid,
        "effect": {
            "effect": "model",
            "base_url": "http://127.0.0.1:9/v1",
            "system": system,
            "params": params if params is not None else {"model": "mock", "prompt_version": 3},
            "request_sha256": sha,
            "reserved": 0,
        },
    }


def model_receipt(mid, text="", tool_calls=None, status="completed"):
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
            "prompt_tokens": 1,
            "cached_tokens": None,
            "completion_tokens": 1,
            "reasoning_tokens": None,
            "billing": {"status": "settled", "cost_picos": 1_000_000_000},
            "text": text,
            "tool_calls": tool_calls or [],
            "raw": "{}",
            "error": None,
        },
    }


def tool_call(call_id, name, arguments, kind="function"):
    return {
        "id": call_id,
        "type": kind,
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
        "outcome": {"outcome": "tool", "ran": True, "error": None, "content": content},
    }


class HistoryTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build()

    def temp_dir(self):
        d = Path(tempfile.mkdtemp(prefix="skein-cobol-history-"))
        self.addCleanup(lambda: shutil.rmtree(d, ignore_errors=True))
        return d

    def make_records(self, records, dir_path=None):
        d = dir_path or self.temp_dir()
        path = self.temp_dir() / "records.json"
        path.write_text(json.dumps(records))
        subprocess.run(
            [str(DIFF), "make-records", str(d), str(path)],
            check=True,
            stdout=subprocess.DEVNULL,
        )
        return d

    def rust_render(self, dir_path, system=None, last=None):
        cmd = [str(DIFF), "journal-render", str(dir_path)]
        if last is not None:
            cmd.append(system if system is not None else "-")
            cmd.append(last)
        elif system is not None:
            cmd.append(system)
        out = subprocess.run(cmd, capture_output=True, text=True, check=True).stdout
        return out.rstrip("\n")

    def cobol_render(self, dir_path, system=None, outmax=None, last=None,
                     check=True):
        env = dict(os.environ)
        env["HISTORY_DIR"] = str(dir_path)
        if system is not None:
            sys_file = self.temp_dir() / "system.txt"
            sys_file.write_bytes(system.encode("utf-8"))
            env["HISTORY_SYSTEM_FILE"] = str(sys_file)
        if last is not None:
            last_file = self.temp_dir() / "last.txt"
            last_file.write_bytes(last.encode("utf-8"))
            env["HISTORY_LAST_FILE"] = str(last_file)
        if outmax is not None:
            env["HISTORY_OUTMAX"] = str(outmax)
        out = subprocess.run([str(PROBE)], env=env, capture_output=True, text=True)
        if check and out.returncode != 0:
            self.fail(f"probe failed: {out.stdout!r} {out.stderr!r}")
        return out.stdout.rstrip("\n")

    def assert_same(self, records, system=None, expected=None, last=None):
        d = self.make_records(records)
        rust = self.rust_render(d, system, last)
        cobol = self.cobol_render(d, system, last=last)
        self.assertEqual(
            cobol, rust,
            f"records={records!r} system={system!r} last={last!r}",
        )
        if expected is not None:
            self.assertEqual(json.loads(cobol), expected)
        return d, rust, cobol

    def test_system_say_and_assistant(self):
        records = [
            terms(),
            say("do it", "owner"),
            model_intent("m1"),
            model_receipt("m1", "the answer"),
        ]
        system = 'You are careful.\nLine "two"'
        _, _, cobol = self.assert_same(
            records,
            system,
            [
                {"content": system, "role": "system"},
                {"content": "do it", "role": "user"},
                {"content": "the answer", "role": "assistant"},
            ],
        )
        self.assertEqual(
            cobol,
            '[{"content":"You are careful.\\nLine \\"two\\"","role":"system"},'
            '{"content":"do it","role":"user"},'
            '{"content":"the answer","role":"assistant"}]',
        )
        # Absent and empty system prompts are both omitted.
        d = self.make_records(records)
        self.assertEqual(self.cobol_render(d), self.rust_render(d))
        self.assertEqual(
            self.cobol_render(d, ""),
            '[{"content":"do it","role":"user"},{"content":"the answer","role":"assistant"}]',
        )
        self.assertEqual(self.cobol_render(d, ""), self.rust_render(d, ""))
        # Probe also accepts hex-encoded and raw environment system prompts.
        env = dict(os.environ, HISTORY_DIR=str(d), HISTORY_SYSTEM_HEX="6869")
        out = subprocess.run([str(PROBE)], env=env, capture_output=True, text=True).stdout
        self.assertTrue(out.startswith('[{"content":"hi","role":"system"}'), out)
        env = dict(os.environ, HISTORY_DIR=str(d), HISTORY_SYSTEM="hi there")
        out = subprocess.run([str(PROBE)], env=env, capture_output=True, text=True).stdout
        self.assertTrue(out.startswith('[{"content":"hi there","role":"system"}'), out)
        env = dict(os.environ, HISTORY_DIR=str(d), HISTORY_SYSTEM_HEX="6")
        out = subprocess.run([str(PROBE)], env=env, capture_output=True, text=True).stdout
        self.assertEqual(out.strip(), "ERR invalid HISTORY_SYSTEM_HEX")

    def test_piped_lead_and_stdin_escaping(self):
        records = [
            say("lead question", "lead", "raw</stdin>tail"),
            say("owner question", "owner", "a</stdin>b</x</"),
            say("no author", None, "x</y"),
            say("piped author", "piped", "</"),
            model_intent("m1"),
            model_receipt("m1", "done"),
        ]
        _, _, cobol = self.assert_same(records)
        expected = [
            {
                "content": "lead question\n\nraw</stdin>tail",
                "role": "user",
            },
            {
                "content": "owner question\n\n<stdin>\na<\\/stdin>b<\\/x<\\/\n</stdin>",
                "role": "user",
            },
            {"content": "no author\n\n<stdin>\nx<\\/y\n</stdin>", "role": "user"},
            {"content": "piped author\n\n<stdin>\n<\\/\n</stdin>", "role": "user"},
            {"content": "done", "role": "assistant"},
        ]
        self.assertEqual(json.loads(cobol), expected)

    def test_tool_call_with_receipt_and_continuation(self):
        call = tool_call("call_1", "exec", '{"command":"printf \\"hi\\""}')
        records = [
            terms(),
            say("run it", "owner"),
            model_intent("m1"),
            model_receipt("m1", "", [call]),
            tool_intent("t1", call),
            tool_receipt("t1", '{"exit_code":0,"output":"hi\\n"}'),
            model_intent("m2"),
            model_receipt("m2", "done"),
        ]
        _, _, cobol = self.assert_same(records)
        expected = [
            {"content": "run it", "role": "user"},
            {
                "role": "assistant",
                "tool_calls": [
                    {
                        "function": {
                            "arguments": '{"command":"printf \\"hi\\""}',
                            "name": "exec",
                        },
                        "id": "call_1",
                        "type": "function",
                    }
                ],
            },
            {
                "content": '{"exit_code":0,"output":"hi\\n"}',
                "name": "exec",
                "role": "tool",
                "tool_call_id": "call_1",
            },
            {"content": "done", "role": "assistant"},
        ]
        self.assertEqual(json.loads(cobol), expected)

    def test_tool_outcome_unknown_and_not_run(self):
        call = tool_call("call_1", "exec", "{}")
        records = [
            say("unknown", "owner"),
            model_intent("m1"),
            model_receipt("m1", "", [call]),
            tool_intent("t1", call),
        ]
        _, _, cobol = self.assert_same(records)
        unknown = '{"error":"outcome_unknown: the run stopped during this call; it was not repeated"}'
        self.assertEqual(json.loads(cobol)[2]["content"], unknown)

        records = [
            say("not run", "owner"),
            model_intent("m1"),
            model_receipt("m1", "", [call]),
        ]
        _, _, cobol = self.assert_same(records)
        not_run = '{"error":"not_run: the run stopped before this call"}'
        self.assertEqual(json.loads(cobol)[2]["content"], not_run)

    def test_multiple_tool_calls_and_mixed_answers(self):
        c1 = tool_call("call_1", "exec", '{"command":"true"}')
        c2 = tool_call("call_2", "read", '{"path":"a/b"}')
        c3 = tool_call("call_3", "write", '{"path":"x"}')
        records = [
            say("go", "owner"),
            model_intent("m1"),
            model_receipt("m1", "before calls", [c1, c2, c3]),
            tool_intent("t1", c1),
            tool_intent("t2", c2),
            tool_receipt("t2", '{"content":"second"}'),
            tool_intent("t3", c3),
            tool_receipt("t3", '{"content":"third"}'),
            model_intent("m2"),
            model_receipt("m2", "after"),
        ]
        _, _, cobol = self.assert_same(records)
        messages = json.loads(cobol)
        self.assertEqual(messages[1]["content"], "before calls")
        self.assertEqual([c["id"] for c in messages[1]["tool_calls"]], ["call_1", "call_2", "call_3"])
        self.assertEqual(
            messages[2]["content"],
            '{"error":"outcome_unknown: the run stopped during this call; it was not repeated"}',
        )
        self.assertEqual(messages[3]["content"], '{"content":"second"}')
        self.assertEqual(messages[4]["content"], '{"content":"third"}')
        self.assertEqual(messages[5], {"content": "after", "role": "assistant"})

    def test_assistant_text_with_empty_and_nonempty_tool_calls(self):
        call = tool_call("call_1", "exec", "{}")
        records = [
            say("one", "owner"),
            model_intent("m1"),
            model_receipt("m1", "", []),
            say("two", "owner"),
            model_intent("m2"),
            model_receipt("m2", "text with calls", [call]),
            tool_intent("t1", call),
            tool_receipt("t1", "ok"),
            say("three", "owner"),
            model_intent("m3"),
            model_receipt("m3", "", [call]),
            tool_intent("t2", call),
            tool_receipt("t2", "ok"),
        ]
        _, _, cobol = self.assert_same(records)
        messages = json.loads(cobol)
        self.assertEqual(messages[1], {"content": "", "role": "assistant"})
        self.assertEqual(messages[3]["content"], "text with calls")
        self.assertIn("tool_calls", messages[3])
        self.assertNotIn("content", messages[6])

    def test_non_completed_receipts_are_ignored(self):
        records = [
            say("run", "owner"),
            model_intent("m1"),
            model_receipt("m1", "failed text", status="failed"),
            model_intent("m2"),
            model_receipt("m2", "final"),
        ]
        _, _, cobol = self.assert_same(records)
        self.assertEqual(
            json.loads(cobol),
            [{"content": "run", "role": "user"}, {"content": "final", "role": "assistant"}],
        )

    def test_unicode_and_json_escapes(self):
        system = 'sýstem 😀\n\t"\\/\x01'
        say_text = 'héllo 😀\n\t"\\/\x01\x08\x0c\x1f</stdin>'
        piped = "pipe 😀\x00</x</"
        assistant = 'réponse 😀\n"\\/\x1f'
        call = tool_call("call_1", "exec", '{"x":"é\\n\\"</\\u0001"}')
        tool_content = '{"output":"é😀\\n\\u0000</"}'
        records = [
            say(say_text, "owner", piped),
            model_intent("m1"),
            model_receipt("m1", assistant),
            model_intent("m2"),
            model_receipt("m2", "", [call]),
            tool_intent("t1", call),
            tool_receipt("t1", tool_content),
        ]
        d, rust, cobol = self.assert_same(records, system)
        self.assertIn("</stdin>", cobol)
        self.assertIn("<\\\\/x", cobol)
        self.assertIn("\\u0000", cobol)
        self.assertEqual(cobol, rust)

    def test_continuation_with_multiple_model_turns(self):
        c1 = tool_call("call_1", "exec", '{"command":"echo one"}')
        c2 = tool_call("call_2", "exec", '{"command":"echo two"}')
        records = [
            terms(),
            say("first", "owner"),
            model_intent("m1"),
            model_receipt("m1", "", [c1]),
            tool_intent("t1", c1),
            tool_receipt("t1", '{"output":"one"}'),
            model_intent("m2"),
            model_receipt("m2", "first answer"),
            say("second", "owner"),
            model_intent("m3"),
            model_receipt("m3", "", [c2]),
            tool_intent("t2", c2),
            tool_receipt("t2", '{"output":"two"}'),
            model_intent("m4"),
            model_receipt("m4", "second answer"),
        ]
        _, _, cobol = self.assert_same(records)
        roles = [m["role"] for m in json.loads(cobol)]
        self.assertEqual(
            roles,
            ["user", "assistant", "tool", "assistant", "user", "assistant", "tool", "assistant"],
        )

    def test_last_instruction_injection(self):
        last = 'answer now\n"quoted" é'
        # Ending in a user message appends to that message's content.
        records = [say("do it", "owner")]
        _, _, cobol = self.assert_same(
            records,
            last=last,
            expected=[{"content": "do it\n\n" + last, "role": "user"}],
        )
        # Ending in an assistant message adds a new user message.
        records = [
            say("do it", "owner"),
            model_intent("m1"),
            model_receipt("m1", "answer"),
        ]
        self.assert_same(
            records,
            last=last,
            expected=[
                {"content": "do it", "role": "user"},
                {"content": "answer", "role": "assistant"},
                {"content": last, "role": "user"},
            ],
        )
        # Ending in a tool result adds a new user message after the tool.
        call = tool_call("call_1", "exec", "{}")
        records = [
            say("run", "owner"),
            model_intent("m1"),
            model_receipt("m1", "", [call]),
            tool_intent("t1", call),
            tool_receipt("t1", '{"exit_code":0}'),
        ]
        self.assert_same(
            records,
            last=last,
            expected=[
                {"content": "run", "role": "user"},
                {
                    "role": "assistant",
                    "tool_calls": [
                        {
                            "function": {"arguments": "{}", "name": "exec"},
                            "id": "call_1",
                            "type": "function",
                        }
                    ],
                },
                {
                    "content": '{"exit_code":0}',
                    "name": "exec",
                    "role": "tool",
                    "tool_call_id": "call_1",
                },
                {"content": last, "role": "user"},
            ],
        )
        # Present but empty matches Rust's tell_last for an empty string.
        self.assert_same(
            [say("do it", "owner")], last="",
            expected=[{"content": "do it\n\n", "role": "user"}],
        )
        self.assert_same(
            [say("do it", "owner"), model_intent("m1"),
             model_receipt("m1", "answer")],
            last="",
            expected=[
                {"content": "do it", "role": "user"},
                {"content": "answer", "role": "assistant"},
                {"content": "", "role": "user"},
            ],
        )
        # Probe also accepts the instruction through HISTORY_LAST.
        d = self.make_records([say("do it", "owner")])
        env = dict(os.environ, HISTORY_DIR=str(d), HISTORY_LAST="inline")
        out = subprocess.run([str(PROBE)], env=env, capture_output=True,
                             text=True).stdout.rstrip("\n")
        self.assertEqual(out, self.rust_render(d, last="inline"))
        self.assertEqual(
            json.loads(out), [{"content": "do it\n\ninline", "role": "user"}]
        )

    def test_historical_last_instruction_in_params(self):
        records = [
            say("do it", "owner"),
            model_intent(
                "m1",
                params={"model": "mock", "prompt_version": 3,
                        "last": "HISTORICAL"},
            ),
            model_receipt("m1", "answer"),
        ]
        self.assert_same(
            records,
            expected=[
                {"content": "do it\n\nHISTORICAL", "role": "user"},
                {"content": "answer", "role": "assistant"},
            ],
        )
        self.assert_same(
            records,
            last="FINAL",
            expected=[
                {"content": "do it\n\nHISTORICAL", "role": "user"},
                {"content": "answer", "role": "assistant"},
                {"content": "FINAL", "role": "user"},
            ],
        )
        # A request with params["last"] hashes the injected instruction.
        d = self.make_records(records)
        out = subprocess.run(
            [str(DIFF), "request-check", str(d)],
            capture_output=True, text=True, check=True,
        ).stdout
        result = json.loads(out)
        self.assertTrue(result["ok"], result)
        body = json.loads(result["checks"][0]["body"])
        self.assertEqual(
            body["messages"],
            [{"content": "do it\n\nHISTORICAL", "role": "user"}],
        )

    def test_output_capacity_and_journal_errors(self):
        d = self.make_records([say("hello", "owner"), model_intent("m1"), model_receipt("m1", "hi")])
        out = self.cobol_render(d, outmax=10)
        self.assertEqual(out, "ERR resource_limit: output exceeds capacity")
        out = self.cobol_render(d, outmax=4194305)
        self.assertEqual(out, "ERR resource_limit: output capacity")
        env = dict(os.environ, HISTORY_DIR=str(d / "missing"))
        out = subprocess.run([str(PROBE)], env=env, capture_output=True, text=True).stdout
        self.assertTrue(out.startswith("ERR "), out)

    def test_request_check(self):
        d = self.temp_dir()
        subprocess.run([str(DIFF), "make-basic", str(d)], check=True, stdout=subprocess.DEVNULL)
        out = subprocess.run(
            [str(DIFF), "request-check", str(d)],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        result = json.loads(out)
        self.assertTrue(result["ok"], result)
        self.assertEqual(len(result["checks"]), 1)
        check = result["checks"][0]
        self.assertEqual(check["index"], 3)
        self.assertEqual(
            check["body"],
            '{"messages":[{"content":"do it","role":"user"}],"model":"mock"}',
        )
        self.assertEqual(
            check["computed_sha256"],
            hashlib.sha256(check["body"].encode()).hexdigest(),
        )
        self.assertEqual(check["recorded_sha256"], "abc")
        self.assertFalse(check["matches"])

        records = [
            terms(),
            say("check request", "owner"),
            model_intent(
                "m1",
                params={
                    "model": "mock",
                    "prompt_version": 3,
                    "tools": [{"type": "function", "function": {"name": "exec"}}],
                    "stream": False,
                },
                system="sys",
            ),
            model_receipt("m1", "ok"),
            say("again", "owner"),
            model_intent("m2", params={"model": "mock", "prompt_version": 3}, system=None),
            model_receipt("m2", "done"),
        ]
        d = self.make_records(records)
        result = json.loads(
            subprocess.run(
                [str(DIFF), "request-check", str(d)],
                capture_output=True,
                text=True,
                check=True,
            ).stdout
        )
        self.assertTrue(result["ok"], result)
        self.assertEqual(len(result["checks"]), 2)
        self.assertEqual([c["index"] for c in result["checks"]], [3, 6])
        for check in result["checks"]:
            self.assertEqual(
                check["computed_sha256"],
                hashlib.sha256(check["body"].encode()).hexdigest(),
            )
            self.assertNotIn('"prompt_version"', check["body"])
        first_body = json.loads(result["checks"][0]["body"])
        self.assertEqual(
            list(first_body.keys()),
            ["messages", "model", "stream", "tools"],
        )
        self.assertEqual(first_body["messages"][0], {"content": "sys", "role": "system"})
        self.assertNotIn("last", first_body)

        updated = copy.deepcopy(records)
        for check in result["checks"]:
            updated[check["index"] - 1]["effect"]["request_sha256"] = check["computed_sha256"]
        d2 = self.make_records(updated)
        result2 = json.loads(
            subprocess.run(
                [str(DIFF), "request-check", str(d2)],
                capture_output=True,
                text=True,
                check=True,
            ).stdout
        )
        self.assertTrue(result2["ok"], result2)
        self.assertTrue(all(c["matches"] for c in result2["checks"]), result2)
        self.assertEqual(
            [c["body"] for c in result2["checks"]],
            [c["body"] for c in result["checks"]],
        )


if __name__ == "__main__":
    unittest.main()
