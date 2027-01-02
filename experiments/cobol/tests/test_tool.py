#!/usr/bin/env python3
"""Differential tests for the COBOL exec tool schema and result handling.

Rust `View::tool_schema` and `engine::run_exec` are the behavioral authority.
Tests compare the exact schema bytes and tool results produced by
src/tool.cob with the Rust differential harness. All commands are local and
offline.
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
PROBE = BUILD / "tool_probe"
DIFF_DIR = ROOT / "diff"
DIFF = DIFF_DIR / "target/debug/skein-cobol-diff"
ARGS_PREFIX = 'invalid_tool_arguments: expected {"command":"..."}: '
CANCEL_PROBE = BUILD / "tool_cancel_probe"
CANCEL_PROBE_SOURCE = """       IDENTIFICATION DIVISION.
       PROGRAM-ID. TOOL-CANCEL-PROBE.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 VIEW-FILE PIC X(4096).
       01 VIEW-FILELEN PIC S9(9) COMP-5.
       01 ARGS-FILE PIC X(4096).
       01 ARGS-FILELEN PIC S9(9) COMP-5.
       01 VIEW PIC X(4194304).
       01 VIEWLEN PIC S9(9) COMP-5.
       01 VIEWMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 ARGS PIC X(4194304).
       01 ARGLEN PIC S9(9) COMP-5.
       01 ARGSMAX PIC S9(9) COMP-5 VALUE 4194304.
       01 RAN PIC S9(4) COMP-5.
       01 ERRPRESENT PIC S9(4) COMP-5.
       01 ERRMSG PIC X(8192).
       01 ERRMSGLEN PIC S9(9) COMP-5.
       01 CONTENTBUF PIC X(2097152).
       01 CONTENTMAX PIC S9(9) COMP-5 VALUE 2097152.
       01 CONTENTLEN PIC S9(9) COMP-5.
       01 USEDPRESENT PIC S9(4) COMP-5.
       01 USERUS PIC S9(18) COMP-5.
       01 SYSTEMUS PIC S9(18) COMP-5.
       01 PEAKRSS PIC S9(18) COMP-5.
       01 RSSPRESENT PIC S9(4) COMP-5.
       01 DURATION PIC S9(18) COMP-5.
       01 OUTPRESENT PIC S9(4) COMP-5.
       01 OUTPUTBUF PIC X(1048576).
       01 OUTPUTLEN PIC S9(9) COMP-5.
       01 OMITTED-N PIC S9(18) COMP-5.
       01 ENDKIND PIC S9(4) COMP-5.
       01 ENDVAL PIC S9(9) COMP-5.
       01 FAILMSG PIC X(8192).
       01 FAILMSGLEN PIC S9(9) COMP-5.
       01 PIPE-FDS.
          05 PFD PIC S9(9) COMP-5 OCCURS 2.
       01 WAKE-FD PIC S9(9) COMP-5.
       01 PID PIC S9(9) COMP-5.
       01 SIGTERM-N PIC S9(9) COMP-5 VALUE 15.
       01 I PIC S9(9) COMP-5.
       01 RC PIC S9(9) COMP-5.
       PROCEDURE DIVISION.
           ACCEPT VIEW-FILE FROM ENVIRONMENT "TOOL_VIEW"
           ACCEPT ARGS-FILE FROM ENVIRONMENT "TOOL_ARGS"
           PERFORM TRIM-VIEW
           PERFORM TRIM-ARGS
           CALL "sp_read_file" USING VIEW-FILE VIEW-FILELEN VIEW
             VIEWMAX VIEWLEN RETURNING RC
           CALL "sp_read_file" USING ARGS-FILE ARGS-FILELEN ARGS
             ARGSMAX ARGLEN RETURNING RC
           CALL "sp_pipe" USING PIPE-FDS RETURNING RC
           MOVE PFD(2) TO WAKE-FD
           CALL "sp_install_signals" USING WAKE-FD
           CALL "sp_getpid" USING PID
           CALL "sp_kill" USING PID SIGTERM-N
           CALL "TOOL-EXEC" USING ARGS ARGLEN 5000 RAN
             ERRPRESENT ERRMSG ERRMSGLEN CONTENTBUF CONTENTMAX
             CONTENTLEN USEDPRESENT USERUS SYSTEMUS PEAKRSS
             RSSPRESENT DURATION OUTPRESENT OUTPUTBUF OUTPUTLEN
             OMITTED-N ENDKIND ENDVAL FAILMSG FAILMSGLEN
           DISPLAY "RAN " RAN
           DISPLAY "ERRPRESENT " ERRPRESENT
           DISPLAY "ERRMSG " FUNCTION TRIM(ERRMSG)
           DISPLAY "CONTENT " CONTENTBUF(1:CONTENTLEN)
           DISPLAY "USEDPRESENT " USEDPRESENT
           DISPLAY "OUTPRESENT " OUTPRESENT
           DISPLAY "END " ENDKIND " " ENDVAL
           STOP RUN.
       TRIM-VIEW.
           MOVE 0 TO VIEW-FILELEN
           PERFORM VARYING I FROM 4096 BY -1 UNTIL I < 1 OR
              VIEW-FILE(I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE I TO VIEW-FILELEN
           EXIT.
       TRIM-ARGS.
           MOVE 0 TO ARGS-FILELEN
           PERFORM VARYING I FROM 4096 BY -1 UNTIL I < 1 OR
              ARGS-FILE(I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE I TO ARGS-FILELEN
           EXIT.
"""


def build():
    BUILD.mkdir(exist_ok=True)
    subprocess.run(
        [
            "cobc", "-x", "-fixed", "-Wcolumn-overflow", "-o", str(PROBE),
            str(ROOT / "tests/tool_probe.cob"),
            str(ROOT / "src/tool.cob"),
            str(ROOT / "src/sandbox.cob"),
            str(ROOT / "src/json.cob"),
            str(ROOT / "src/osshim.c"),
        ],
        check=True, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
    )
    cancel_source = BUILD / "tool_cancel_probe.cob"
    cancel_source.write_text(CANCEL_PROBE_SOURCE)
    subprocess.run(
        [
            "cobc", "-x", "-fixed", "-Wcolumn-overflow",
            "-o", str(CANCEL_PROBE), str(cancel_source),
            str(ROOT / "src/tool.cob"),
            str(ROOT / "src/sandbox.cob"),
            str(ROOT / "src/json.cob"),
            str(ROOT / "src/osshim.c"),
        ],
        check=True, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
    )
    subprocess.run(
        ["cargo", "build", "--offline"], cwd=DIFF_DIR,
        check=True, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
    )


class ToolTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build()

    def setUp(self):
        self.base = Path(tempfile.mkdtemp(prefix="skein-cobol-tool-")).resolve()
        self.addCleanup(lambda: shutil.rmtree(self.base, ignore_errors=True))
        self.work = self.base / "work"
        self.work.mkdir()
        self.other = self.base / "other"
        self.other.mkdir()
        self.tmp = self.base / "tmp"
        self.tmp.mkdir()
        self.view = self.base / "view.json"
        self.args = self.base / "args.json"

    def write_view(self, read=None, write=None, timeout_seconds=5,
                   max_output_bytes=1024):
        cfg = {
            "read": [str(self.work)] if read is None else [str(p) for p in read],
            "write": [] if write is None else [str(p) for p in write],
            "timeout_seconds": timeout_seconds,
            "max_output_bytes": max_output_bytes,
        }
        self.view.write_text(json.dumps(cfg))
        return cfg

    def write_args(self, raw):
        if not isinstance(raw, str):
            raw = json.dumps(raw)
        self.args.write_text(raw)

    def probe_schema(self, requests=20):
        env = dict(
            os.environ,
            TOOL_MODE="SCHEMA",
            TOOL_VIEW=str(self.view),
            TOOL_REQUESTS=str(requests),
        )
        p = subprocess.run([str(PROBE)], env=env, capture_output=True, text=True)
        self.assertEqual(p.returncode, 0, p.stderr)
        lines = p.stdout.splitlines()
        self.assertTrue(lines, p.stdout)
        if lines[0].startswith("SCHEMA "):
            return {"ok": True, "schema": lines[0][7:]}
        if lines[0].startswith("ERR "):
            return {"ok": False, "error": lines[0][4:]}
        self.fail(f"unexpected tool probe schema output: {p.stdout!r} {p.stderr!r}")

    def rust_schema(self, requests=20):
        p = subprocess.run(
            [str(DIFF), "sandbox-schema", str(self.view), str(requests)],
            capture_output=True, text=True, check=True,
        )
        return p.stdout.strip()

    def exec_env(self, limit_ms=5000):
        return dict(
            os.environ,
            TMPDIR=str(self.tmp),
            TOOL_MODE="EXEC",
            TOOL_VIEW=str(self.view),
            TOOL_ARGS=str(self.args),
            TOOL_LIMIT_MS=str(limit_ms),
        )

    def parse_exec(self, stdout, stderr=""):
        lines = stdout.splitlines()
        if not lines:
            self.fail(f"empty tool probe output: {stderr!r}")
        if lines[0].startswith("OPENERR "):
            return {"ok": False, "error": lines[0][8:]}
        if lines[0] != "OPENOK":
            self.fail(f"unexpected tool probe exec output: {stdout!r} {stderr!r}")
        result = {"ok": True, "error": b"", "content": b"", "output": b"",
                  "failmsg": b"", "used_present": False}
        for line in lines[1:]:
            parts = line.split()
            if not parts:
                continue
            key = parts[0]
            if key in ("ERRMSG", "CONTENT", "OUTPUT", "FAILMSG"):
                length = int(parts[1])
                data = bytes.fromhex(parts[2]) if length > 0 else b""
                self.assertEqual(len(data), length, line)
                name = {"ERRMSG": "error", "CONTENT": "content",
                        "OUTPUT": "output", "FAILMSG": "failmsg"}[key]
                result[name] = data
            elif key == "RAN":
                result["ran"] = int(parts[1]) != 0
            elif key == "ERRPRESENT":
                result["error_present"] = int(parts[1]) != 0
            elif key == "USED":
                result["used_present"] = int(parts[1]) != 0
                result["user_us"] = int(parts[2])
                result["system_us"] = int(parts[3])
                result["peak_rss"] = int(parts[4])
                result["rss_present"] = int(parts[5]) != 0
            elif key == "DURATION":
                result["duration_ms"] = int(parts[1])
            elif key == "OUTPRESENT":
                result["out_present"] = int(parts[1]) != 0
            elif key == "OMITTED":
                result["omitted"] = int(parts[1])
            elif key == "END":
                result["endkind"] = int(parts[1])
                result["endval"] = int(parts[2])
        return result

    def cobol_exec(self, limit_ms=5000, popen=False):
        env = self.exec_env(limit_ms)
        if popen:
            return subprocess.Popen(
                [str(PROBE)], env=env, stdout=subprocess.PIPE,
                stderr=subprocess.PIPE, text=True,
            )
        p = subprocess.run([str(PROBE)], env=env, capture_output=True,
                           text=True, check=True)
        return self.parse_exec(p.stdout, p.stderr)

    def rust_exec(self, limit_ms=5000):
        p = subprocess.run(
            [str(DIFF), "tool-exec", str(self.view), str(self.args),
             str(limit_ms)],
            env=dict(os.environ, TMPDIR=str(self.tmp)),
            capture_output=True, text=True, check=True,
        )
        return json.loads(p.stdout)

    def assert_same_exec(self, limit_ms=5000):
        rust = self.rust_exec(limit_ms)
        cobol = self.cobol_exec(limit_ms)
        self.assertTrue(cobol["ok"], cobol)
        self.assertTrue(rust["ok"], rust)
        self.assertEqual(cobol["ran"], rust["ran"], f"rust={rust} cobol={cobol}")
        self.assertEqual(
            cobol["content"], rust["content"].encode(),
            f"rust={rust} cobol={cobol}",
        )
        self.assertEqual(
            cobol["error_present"], rust["error"] is not None,
            f"rust={rust} cobol={cobol}",
        )
        if rust["error"] is None:
            self.assertEqual(cobol["error"], b"", f"cobol={cobol}")
        else:
            self.assertEqual(
                cobol["error"], rust["error"].encode(),
                f"rust={rust} cobol={cobol}",
            )
        if rust["used"] is None:
            self.assertFalse(cobol["used_present"], f"cobol={cobol}")
        else:
            self.assertTrue(cobol["used_present"], f"cobol={cobol}")
            self.assertIn("user_us", rust["used"], rust)
            self.assertIn("system_us", rust["used"], rust)
            self.assertGreaterEqual(cobol["user_us"], 0)
            self.assertGreaterEqual(cobol["system_us"], 0)
            self.assertEqual(
                cobol["rss_present"], "peak_rss_bytes" in rust["used"],
                f"rust={rust} cobol={cobol}",
            )
            if cobol["rss_present"]:
                self.assertGreaterEqual(cobol["peak_rss"], 0)
        self.assertEqual(
            cobol["out_present"], bool(rust["ran"]),
            f"rust={rust} cobol={cobol}",
        )
        return rust, cobol

    # ---- schema ----

    def assert_schema_matches(self, requests=20):
        rust = self.rust_schema(requests)
        cobol = self.probe_schema(requests)
        self.assertTrue(cobol["ok"], cobol)
        self.assertEqual(cobol["schema"], rust, f"requests={requests}")
        return json.loads(rust)

    def test_schema_read_only_matches_rust(self):
        self.write_view(write=None, max_output_bytes=1024)
        schema = self.assert_schema_matches(20)
        desc = schema["function"]["description"]
        self.assertIn("All files are read-only and network access is disabled.", desc)
        self.assertNotIn("Writable directories:", desc)

    def test_schema_writable_single_and_multiple_matches_rust(self):
        second = self.base / "second"
        second.mkdir()
        self.write_view(write=[self.work], max_output_bytes=16384)
        self.assert_schema_matches(20)
        self.write_view(read=[self.work, second],
                        write=[self.work, second], max_output_bytes=262144)
        schema = self.assert_schema_matches(100)
        desc = schema["function"]["description"]
        self.assertIn(f"Writable directories: {self.work}, {second}.", desc)
        self.assertIn("If output exceeds 262144 bytes", desc)
        self.assertIn("This turn allows 100 model requests", desc)

    def test_schema_output_limit_and_request_variants(self):
        for max_output in (256, 4096, 262144):
            for requests in (1, 20, 4294967295):
                with self.subTest(max_output=max_output, requests=requests):
                    self.write_view(write=[self.work],
                                    max_output_bytes=max_output)
                    self.assert_schema_matches(requests)

    def test_schema_paths_with_spaces_and_escapes(self):
        names = ["with space", 'quote"dir', "back\\slash", "unicodé"]
        paths = []
        for name in names:
            p = self.base / name
            p.mkdir()
            paths.append(p)
        self.write_view(read=paths, write=[paths[0], paths[2]],
                        max_output_bytes=999)
        schema = self.assert_schema_matches(20)
        desc = schema["function"]["description"]
        self.assertIn(str(paths[1]), desc)
        self.assertIn("back\\slash", desc)

    # ---- exec results ----

    def test_exec_success_and_nonzero_exit_matches_rust(self):
        self.write_view(write=[self.work])
        commands = [
            "echo hello; echo err >&2; pwd",
            "exit 7",
            "printf 'a\"b\\\\c\\n'",
            "printf 'caf\\303\\251\\n'",
            "true",
        ]
        for command in commands:
            with self.subTest(command=command):
                self.write_args({"command": command})
                rust, cobol = self.assert_same_exec()
                parsed = json.loads(rust["content"])
                self.assertIsNone(rust["error"])
                self.assertIsInstance(parsed["exit_code"], int)
                self.assertEqual(cobol["endkind"], 0)
                self.assertEqual(cobol["endval"], parsed["exit_code"])
                self.assertEqual(cobol["output"], parsed["output"].encode())

    def test_exec_truncation_matches_rust(self):
        self.write_view(write=[self.work], max_output_bytes=256)
        self.write_args({"command": "head -c 1000 /dev/zero | tr '\\0' x"})
        rust, cobol = self.assert_same_exec()
        parsed = json.loads(rust["content"])
        self.assertEqual(parsed["omitted_bytes"], 744)
        self.assertIn("[744 bytes omitted]", parsed["output"])
        self.assertEqual(cobol["omitted"], 744)
        self.assertEqual(cobol["endkind"], 0)
        self.assertEqual(cobol["endval"], 0)
        self.assertIn(b"[744 bytes omitted]", cobol["output"])

    def test_exec_timeout_matches_rust(self):
        self.write_view(write=[self.work], timeout_seconds=5)
        self.write_args({"command": "sleep 5"})
        rust, cobol = self.assert_same_exec(limit_ms=200)
        self.assertEqual(rust["error"], "timed_out: command exceeded its time limit")
        self.assertEqual(cobol["endkind"], 2)
        self.assertEqual(cobol["endval"], 0)
        self.assertTrue(cobol["used_present"], cobol)
        self.assertFalse(cobol["rss_present"], cobol)
        self.assertEqual(cobol["output"], b"")

    def test_exec_signal_end_matches_rust(self):
        self.write_view(write=[self.work], timeout_seconds=5)
        self.write_args({"command": "kill -TERM $$"})
        rust, cobol = self.assert_same_exec()
        self.assertEqual(rust["error"], "killed_by_signal: ended by signal 15")
        self.assertEqual(cobol["endkind"], 1)
        self.assertEqual(cobol["endval"], 15)
        self.assertNotIn("exit_code", json.loads(rust["content"]))

    def test_exec_invalid_arguments(self):
        self.write_view(write=[self.work])
        exact_cases = [
            "{}",
            '{"command":"true","extra":1}',
            '{"extra":1,"command":"true"}',
            '{"command":1}',
            '{"command":true}',
            '{"command":null}',
            '{"command":["x"]}',
            '{"command":{"a":1}}',
            "[]",
            '"command"',
            "null",
        ]
        for raw in exact_cases:
            with self.subTest(raw=raw):
                self.write_args(raw)
                rust, cobol = self.assert_same_exec()
                self.assertFalse(rust["ran"], rust)
                self.assertTrue(rust["error"].startswith(ARGS_PREFIX), rust)
                self.assertEqual(
                    cobol["content"],
                    json.dumps({"error": rust["error"]},
                               separators=(",", ":")).encode(),
                )
                self.assertEqual(cobol["output"], b"")
                self.assertEqual(cobol["failmsg"], b"")
        prefix_cases = [
            '{"command":"echo a","command":"echo b"}',
            "notjson",
            "{",
            '{"command":"true"} trailing',
        ]
        for raw in prefix_cases:
            with self.subTest(raw=raw):
                self.write_args(raw)
                rust = self.rust_exec()
                cobol = self.cobol_exec()
                self.assertFalse(rust["ran"], rust)
                self.assertFalse(cobol["ran"], cobol)
                self.assertTrue(rust["error"].startswith(ARGS_PREFIX), rust)
                self.assertTrue(cobol["error_present"], cobol)
                error = cobol["error"].decode()
                self.assertTrue(error.startswith(ARGS_PREFIX), error)
                self.assertTrue(rust["error"][len(ARGS_PREFIX):], rust)
                self.assertTrue(error[len(ARGS_PREFIX):], error)
                self.assertEqual(
                    cobol["content"],
                    json.dumps({"error": error}, separators=(",", ":")).encode(),
                )
                self.assertEqual(json.loads(cobol["content"]), {"error": error})
                if "duplicate" in rust["error"]:
                    self.assertIn("duplicate", error)
        self.write_args('{"command":"echo a","command":"echo b"}')
        cobol = self.cobol_exec()
        self.assertIn(b"duplicate", cobol["error"])

    def test_exec_invalid_utf8_and_control_output_matches_rust(self):
        self.write_view(write=[self.work], max_output_bytes=1024)
        command = "printf '\\377\\376A\\000B\\342\\202\\342\\202C\\355\\240\\200D'"
        self.write_args({"command": command})
        rust, cobol = self.assert_same_exec()
        parsed = json.loads(rust["content"])
        self.assertIn("\ufffd\ufffdA\u0000B", parsed["output"])
        self.assertIn("C\ufffd\ufffd\ufffdD", parsed["output"])

    def test_exec_used_resource_usage(self):
        self.write_view(write=[self.work])
        self.write_args({"command": "echo hi"})
        rust, cobol = self.assert_same_exec()
        self.assertTrue(cobol["used_present"], cobol)
        self.assertTrue(cobol["rss_present"], cobol)
        self.assertIn("peak_rss_bytes", rust["used"])
        self.assertGreaterEqual(cobol["user_us"], 0)
        self.assertGreaterEqual(cobol["system_us"], 0)
        self.assertGreaterEqual(cobol["peak_rss"], 0)
        self.assertGreaterEqual(cobol["duration_ms"], 0)

    def test_exec_cancellation_during_command(self):
        self.write_view(write=[self.work], timeout_seconds=5)
        self.write_args({"command": "sleep 5"})
        proc = self.cobol_exec(limit_ms=5000, popen=True)
        time.sleep(0.4)
        proc.send_signal(signal.SIGTERM)
        out, err = proc.communicate(timeout=5)
        self.assertEqual(err, "")
        result = self.parse_exec(out, err)
        self.assertTrue(result["ok"], out)
        self.assertTrue(result["ran"], out)
        self.assertTrue(result["error_present"], out)
        self.assertEqual(result["error"], b"stopped_by_owner: you stopped it")
        self.assertEqual(
            result["content"],
            b'{"error":"stopped_by_owner: you stopped it","output":""}',
        )
        self.assertEqual(result["endkind"], 3)
        self.assertEqual(result["endval"], 1)
        self.assertEqual(result["output"], b"")
        self.assertTrue(result["out_present"], out)
        self.assertTrue(result["used_present"], out)
        self.assertFalse(result["rss_present"], out)

    def test_exec_cancelled_before_spawn_refuses_without_running(self):
        self.write_view(write=[self.work], timeout_seconds=5)
        self.write_args({"command": "printf x > marker.txt"})
        env = dict(
            os.environ,
            TMPDIR=str(self.tmp),
            TOOL_VIEW=str(self.view),
            TOOL_ARGS=str(self.args),
        )
        p = subprocess.run(
            [str(CANCEL_PROBE)], env=env, capture_output=True, text=True,
            timeout=10,
        )
        self.assertEqual(p.returncode, 0, p.stderr)
        lines = dict(
            line.split(" ", 1) if " " in line else (line, "")
            for line in p.stdout.splitlines()
        )
        error = "stopped_by_owner: you stopped it before execution"
        self.assertEqual(int(lines["RAN"]), 0)
        self.assertEqual(int(lines["ERRPRESENT"]), 1)
        self.assertEqual(lines["ERRMSG"], error)
        self.assertEqual(
            lines["CONTENT"],
            json.dumps({"error": error}, separators=(",", ":")),
        )
        self.assertEqual(int(lines["USEDPRESENT"]), 0)
        self.assertEqual(int(lines["OUTPRESENT"]), 0)
        self.assertEqual([int(v) for v in lines["END"].split()], [0, 0])
        self.assertFalse((self.work / "marker.txt").exists())

    def test_exec_kept_protected_files_reports_trouble(self):
        results = {}
        for impl in ("rust", "cobol"):
            base = Path(tempfile.mkdtemp(
                prefix=f"skein-cobol-tool-keep-{impl}-")).resolve()
            self.addCleanup(lambda b=base: shutil.rmtree(b, ignore_errors=True))
            work = base / "work"
            (work / "sub" / ".git").mkdir(parents=True)
            (work / "sub" / ".git" / "config").write_text("x")
            tmp = base / "tmp"
            tmp.mkdir()
            view = base / "view.json"
            view.write_text(json.dumps({
                "read": [str(work)], "write": [str(work)],
                "timeout_seconds": 5, "max_output_bytes": 4096,
            }))
            args = base / "args.json"
            args.write_text(json.dumps({
                "command": 'mv sub "$TMPDIR/moved"; echo code=$?',
            }))
            env = dict(os.environ, TMPDIR=str(tmp))
            if impl == "rust":
                raw = subprocess.run(
                    [str(DIFF), "tool-exec", str(view), str(args), "5000"],
                    env=env, capture_output=True, text=True, check=True,
                ).stdout
                result = json.loads(raw)
                results[impl] = {
                    "content": result["content"],
                    "error": result["error"],
                    "ran": result["ran"],
                }
                kept = Path(result["error"].split("They are in ", 1)[1])
            else:
                env.update(TOOL_MODE="EXEC", TOOL_VIEW=str(view),
                           TOOL_ARGS=str(args), TOOL_LIMIT_MS="5000")
                raw = subprocess.run(
                    [str(PROBE)], env=env, capture_output=True, text=True,
                    check=True,
                ).stdout
                result = self.parse_exec(raw)
                results[impl] = {
                    "content": result["content"].decode(),
                    "error": result["error"].decode(),
                    "ran": result["ran"],
                    "failmsg": result["failmsg"].decode(),
                }
                kept = Path(result["failmsg"].decode().split("They are in ", 1)[1])
            self.assertTrue(kept.is_dir(), kept)
            self.assertTrue((kept / "moved" / ".git" / "config").is_file())
            shutil.rmtree(kept, ignore_errors=True)
        self.assertEqual(results["cobol"]["content"], results["rust"]["content"])
        self.assertEqual(results["cobol"]["ran"], results["rust"]["ran"])
        prefix = "a command moved protected files away. They are in "
        self.assertTrue(results["rust"]["error"].startswith(prefix))
        self.assertTrue(results["cobol"]["error"].startswith(prefix))
        self.assertEqual(results["cobol"]["failmsg"], results["cobol"]["error"])
        self.assertEqual(
            results["cobol"]["content"],
            '{"exit_code":0,"output":"code=0\\n"}',
        )

    def test_exec_open_failure_matches_rust(self):
        self.write_view(read=[self.work], write=[self.other])
        self.write_args({"command": "true"})
        rust = self.rust_exec()
        cobol = self.cobol_exec()
        self.assertFalse(rust["ok"], rust)
        self.assertFalse(cobol["ok"], cobol)
        self.assertEqual(cobol["error"], rust["error"])


if __name__ == "__main__":
    unittest.main()
