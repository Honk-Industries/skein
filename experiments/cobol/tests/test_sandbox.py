#!/usr/bin/env python3
"""Differential tests for the COBOL macOS Seatbelt sandbox (src/sandbox.cob).

Rust `skein::sandbox::View` is the behavioral authority. Tests compare view
validation, command output, exit/signal/timeout outcomes, head/tail output
truncation, confinement (filesystem, network, secrets, protected names),
resource usage reporting, protected-file retention, and cancellation. All
commands are local and offline.
"""

import errno
import fcntl
import json
import os
import re
import shutil
import signal
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUILD = ROOT / "build"
PROBE = BUILD / "sandbox_probe"
SHIM_PROBE = BUILD / "osshim_probe"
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
            str(ROOT / "tests/sandbox_probe.cob"),
            str(ROOT / "src/sandbox.cob"),
            str(ROOT / "src/json.cob"),
            str(ROOT / "src/osshim.c"),
        ],
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
    )
    subprocess.run(
        [
            "cc",
            "-O2",
            "-o",
            str(SHIM_PROBE),
            str(ROOT / "tests/osshim_probe.c"),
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


class SandboxTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build()

    def setUp(self):
        self.base = Path(tempfile.mkdtemp(prefix="skein-cobol-sbx-")).resolve()
        self.addCleanup(lambda: shutil.rmtree(self.base, ignore_errors=True))
        self.work = self.base / "work"
        self.work.mkdir()
        self.other = self.base / "other"
        self.other.mkdir()
        self.tmp = self.base / "tmp"
        self.tmp.mkdir()
        self.cfg = self.base / "view.json"
        self.cmd = self.base / "cmd.txt"

    def write_cfg(self, **overrides):
        cfg = {
            "read": [str(self.work)],
            "write": [str(self.work)],
            "timeout_seconds": 5,
            "max_output_bytes": 1024,
        }
        cfg.update(overrides)
        self.cfg.write_text(json.dumps(cfg))
        return cfg

    def write_cmd(self, text):
        self.cmd.write_text(text)

    def rust_open(self, cred=None):
        args = [str(DIFF), "sandbox-open", str(self.cfg)]
        if cred:
            args.append(str(cred))
        out = subprocess.run(args, capture_output=True, text=True, check=True).stdout
        return json.loads(out)

    def cobol_open(self, cred=None):
        env = dict(os.environ, SANDBOX_CFG=str(self.cfg))
        if cred:
            env["SANDBOX_CRED"] = str(cred)
        out = subprocess.run([str(PROBE)], env=env, capture_output=True, text=True)
        lines = out.stdout.splitlines()
        if lines and lines[0] == "OPENOK":
            return {"ok": True}
        if lines and lines[0].startswith("OPENERR "):
            return {"ok": False, "error": lines[0][8:]}
        self.fail(f"unexpected sandbox probe output: {out.stdout!r} {out.stderr!r}")

    def rust_run(self, limit_ms=5000, cred=None, tmp=None, extra_env=None):
        args = [str(DIFF), "sandbox-run", str(self.cfg), str(self.cmd), str(limit_ms)]
        if cred:
            args.append(str(cred))
        env = dict(os.environ, TMPDIR=str(tmp or self.tmp))
        if extra_env:
            env.update(extra_env)
        out = subprocess.run(args, env=env, capture_output=True, text=True, check=True).stdout
        return json.loads(out)

    def cobol_run(self, limit_ms=5000, cred=None, tmp=None, popen=False, extra_env=None):
        env = dict(
            os.environ,
            TMPDIR=str(tmp or self.tmp),
            SANDBOX_CFG=str(self.cfg),
            SANDBOX_CMD=str(self.cmd),
            SANDBOX_LIMIT_MS=str(limit_ms),
        )
        if cred:
            env["SANDBOX_CRED"] = str(cred)
        if extra_env:
            env.update(extra_env)
        if popen:
            return subprocess.Popen(
                [str(PROBE)], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True
            )
        out = subprocess.run([str(PROBE)], env=env, capture_output=True, text=True, check=True)
        return self.parse_cobol_run(out.stdout)

    def parse_cobol_run(self, stdout):
        lines = stdout.splitlines()
        if not lines or lines[0] != "OPENOK":
            self.fail(f"open failed in run probe: {stdout!r}")
        result = {
            "ok": True,
            "end": None,
            "output_hex": "",
            "omitted": 0,
            "left": None,
            "kept": None,
            "used": None,
        }
        for line in lines[1:]:
            if line.startswith("END "):
                parts = line.split()
                kind, val = int(parts[1]), int(parts[2])
                if kind == 0:
                    result["end"] = {"kind": "exited", "code": val}
                elif kind == 1:
                    result["end"] = {"kind": "signalled", "signal": val}
                elif kind == 2:
                    result["end"] = {"kind": "timed_out"}
                elif kind == 3:
                    result["end"] = {"kind": "cancelled"}
                else:
                    self.fail(f"unknown end kind: {line}")
            elif line.startswith("OUT"):
                result["output_hex"] = line[4:] if len(line) > 4 else ""
            elif line.startswith("OMITTED "):
                result["omitted"] = int(line.split()[1])
            elif line.startswith("ERR "):
                result["ok"] = False
                result["error"] = line[4:]
            elif line.startswith("LEFT "):
                result["left"] = line[5:]
            elif line.startswith("KEPT "):
                result["kept"] = line[5:]
            elif line.startswith("USED "):
                parts = line.split()
                result["used"] = {
                    "present": int(parts[1]) != 0,
                    "user_us": int(parts[2]),
                    "system_us": int(parts[3]),
                    "peak_rss_bytes": int(parts[4]),
                    "rss_present": int(parts[5]) != 0,
                }
        return result

    def normalize(self, data, base=None):
        base = base or self.base
        if isinstance(data, str):
            data = data.encode()
        data = data.replace(str(base).encode(), b"<BASE>")
        data = data.replace(str(self.base).encode(), b"<BASE>")
        return re.sub(rb"/skein-[0-9a-f]{32}", b"/skein-<TMP>", data)

    def assert_same_run(self, limit_ms=5000):
        rust = self.rust_run(limit_ms)
        cobol = self.cobol_run(limit_ms)
        if not rust["ok"]:
            self.assertFalse(cobol["ok"], f"rust error {rust['error']} cobol {cobol}")
            self.assertTrue(cobol.get("error", "").startswith(rust["error"].split(":")[0]))
            return rust, cobol
        self.assertTrue(cobol["ok"], f"cobol error {cobol.get('error')} rust {rust}")
        self.assertEqual(cobol["end"], rust["end"], f"rust={rust} cobol={cobol}")
        self.assertEqual(
            self.normalize(bytes.fromhex(cobol["output_hex"])),
            self.normalize(bytes.fromhex(rust["output_hex"])),
            f"rust={rust} cobol={cobol}",
        )
        self.assertEqual(cobol["omitted"], rust["omitted"], f"rust={rust} cobol={cobol}")
        self.assertEqual(cobol["left"], rust["left"], f"rust={rust} cobol={cobol}")
        self.assertEqual(bool(cobol["kept"]), rust["kept"] is not None, f"rust={rust} cobol={cobol}")
        if rust["used"] is not None:
            self.assertIsNotNone(cobol["used"])
            self.assertTrue(cobol["used"]["present"])
            self.assertGreaterEqual(cobol["used"]["user_us"], 0)
            self.assertGreaterEqual(cobol["used"]["system_us"], 0)
        return rust, cobol

    def test_open_validation_matches_rust(self):
        cases = [
            ("ok", {"read": [str(self.work)], "write": [str(self.work)]}),
            ("ok_defaults", {"read": [str(self.work)]}),
            ("relative", {"read": ["relative"]}),
            ("empty", {"read": []}),
            ("write_outside", {"read": [str(self.work)], "write": [str(self.other)]}),
            ("timeout_low", {"read": [str(self.work)], "timeout_seconds": 0}),
            ("timeout_high", {"read": [str(self.work)], "timeout_seconds": 601}),
            ("output_low", {"read": [str(self.work)], "max_output_bytes": 255}),
            ("output_high", {"read": [str(self.work)], "max_output_bytes": 262145}),
            ("home", {"read": [str(Path.home())]}),
            ("skein_config", {"read": [str(Path.home() / ".config/skein")]}),
            ("skein_state", {"read": [str(Path.home() / ".local/state/skein")]}),
        ]
        for name, cfg in cases:
            with self.subTest(case=name):
                self.cfg.write_text(json.dumps(cfg))
                rust = self.rust_open()
                cobol = self.cobol_open()
                self.assertEqual(cobol["ok"], rust["ok"], f"rust={rust} cobol={cobol}")
                if not rust["ok"]:
                    self.assertEqual(cobol["error"], rust["error"], f"rust={rust} cobol={cobol}")
        for name, cfg in [
            ("unknown", {"read": [str(self.work)], "bogus": 1}),
            ("missing_read", {}),
            ("bad_type", {"read": "not-an-array"}),
        ]:
            with self.subTest(case=name):
                self.cfg.write_text(json.dumps(cfg))
                rust = self.rust_open()
                cobol = self.cobol_open()
                self.assertFalse(rust["ok"], rust)
                self.assertFalse(cobol["ok"], cobol)
        self.cfg.write_text(json.dumps({"read": [str(self.work)]}))
        self.assertFalse(self.rust_open(str(self.base / "missing-key"))["ok"])
        self.assertFalse(self.cobol_open(str(self.base / "missing-key"))["ok"])
        key = self.base / "key"
        key.write_text("secret")
        self.cfg.write_text(json.dumps({"read": [str(self.work)], "write": [str(self.work)]}))
        self.assertTrue(self.rust_open(key)["ok"])
        self.assertTrue(self.cobol_open(key)["ok"])
        # A credential file inside the writable directory is rejected.
        self.cfg.write_text(json.dumps({"read": [str(self.work)], "write": [str(self.work)]}))
        inner = self.work / "key"
        inner.write_text("secret")
        self.assertFalse(self.rust_open(inner)["ok"])
        self.assertFalse(self.cobol_open(inner)["ok"])

    def test_basic_run_matches_rust(self):
        self.write_cfg()
        commands = [
            "echo hello; echo err >&2; pwd",
            "exit 7",
            "kill -TERM $$",
            "printf '%s\\n' \"$LC_ALL\" \"$TERM\" \"$PAGER\" \"$GIT_PAGER\" \"$GIT_OPTIONAL_LOCKS\" \"$HOME\" \"$TMPDIR\"",
            "command -v sh; echo code=$?",
        ]
        for command in commands:
            with self.subTest(command=command):
                self.write_cmd(command)
                self.assert_same_run()

    def test_output_truncation_matches_rust(self):
        self.write_cfg(max_output_bytes=256)
        self.write_cmd("head -c 1000 /dev/zero | tr '\\0' x")
        rust, cobol = self.assert_same_run()
        self.assertEqual(rust["omitted"], 744)
        self.assertIn(b"[744 bytes omitted]", bytes.fromhex(cobol["output_hex"]))

    def test_confinement_matches_rust(self):
        self.write_cfg()
        (self.work / ".git").mkdir()
        (self.work / ".git" / "config").write_text("old")
        (self.work / ".env").write_text("secret")
        (self.other / "file").write_text("outside")
        commands = [
            f"cat {self.other}/file; echo code=$?",
            f"echo x > {self.other}/outside; echo code=$?",
            "echo new > .git/config; echo code=$?",
            "cat .env; echo code=$?",
            "echo x > .env; echo code=$?",
            "echo allowed > inside.txt; cat inside.txt",
            "nc -z -G 1 127.0.0.1 1; echo code=$?",
        ]
        for command in commands:
            with self.subTest(command=command):
                # Restore files the command may change.
                (self.work / ".git").mkdir(exist_ok=True)
                (self.work / ".git" / "config").write_text("old")
                (self.work / ".env").write_text("secret")
                if (self.work / "inside.txt").exists():
                    (self.work / "inside.txt").unlink()
                self.write_cmd(command)
                self.assert_same_run()
        self.assertFalse((self.other / "outside").exists())

    def test_secret_and_protected_names_match_rust(self):
        self.write_cfg()
        names = [
            ".env",
            ".env.local",
            ".envoy",
            "id_rsa",
            "id_rsa.pub",
            ".aws/credentials",
            ".ssh/config",
            ".cargo/credentials",
            "server.pem",
            "server.key",
            "notes.txt",
            ".git",
            "HEAD",
            ".claude/settings.json",
        ]
        for name in names:
            with self.subTest(name=name):
                path = self.work / name
                path.parent.mkdir(parents=True, exist_ok=True)
                if not path.exists():
                    path.write_text("data")
                self.write_cmd(f"cat {name} >/dev/null 2>&1; echo read=$?; echo x >> {name} 2>/dev/null; echo write=$?")
                self.assert_same_run()

    def test_timeout_matches_rust(self):
        self.write_cfg(timeout_seconds=5)
        self.write_cmd("sleep 5")
        rust, cobol = self.assert_same_run(limit_ms=200)
        self.assertEqual(rust["end"], {"kind": "timed_out"})
        self.assertEqual(cobol["end"], {"kind": "timed_out"})
        self.assertFalse(cobol["used"]["rss_present"], cobol["used"])

    def test_cancelled_before_spawn_reports_endval_zero(self):
        self.write_cfg()
        self.write_cmd("printf x > marker.txt")
        env = dict(
            os.environ,
            TMPDIR=str(self.tmp),
            SANDBOX_CFG=str(self.cfg),
            SANDBOX_CMD=str(self.cmd),
            SANDBOX_LIMIT_MS="5000",
            SANDBOX_CANCEL_BEFORE="1",
        )
        out = subprocess.run(
            [str(PROBE)], env=env, capture_output=True, text=True, check=True
        ).stdout
        lines = out.splitlines()
        self.assertIn("OPENOK", lines[0])
        end = next(line for line in lines if line.startswith("END "))
        self.assertEqual(end.split(), ["END", "+00003", "+0000000000"])
        self.assertFalse((self.work / "marker.txt").exists())

    def test_cancellation(self):
        self.write_cfg(timeout_seconds=5)
        self.write_cmd("sleep 5")
        proc = self.cobol_run(limit_ms=5000, popen=True)
        time.sleep(0.4)
        proc.send_signal(signal.SIGINT)
        out, err = proc.communicate(timeout=5)
        result = self.parse_cobol_run(out)
        self.assertTrue(result["ok"], out)
        self.assertEqual(result["end"], {"kind": "cancelled"}, out)
        self.assertEqual(result["output_hex"], "", out)
        self.assertEqual(err, "")

    def test_temp_cleanup_and_environment(self):
        self.write_cfg()
        self.write_cmd("echo x > \"$TMPDIR/file\"; cat \"$TMPDIR/file\"; echo $HOME; echo $TMPDIR; echo \"$SDKROOT\"")
        self.assert_same_run()
        self.assertEqual(list(self.tmp.iterdir()), [], "private temporary directories were not removed")

    def test_protected_file_retention_matches_rust(self):
        for impl in ("rust", "cobol"):
            with self.subTest(impl=impl):
                base = Path(tempfile.mkdtemp(prefix="skein-cobol-keep-")).resolve()
                self.addCleanup(lambda b=base: shutil.rmtree(b, ignore_errors=True))
                work = base / "work"
                (work / "sub" / ".git").mkdir(parents=True)
                (work / "sub" / ".git" / "config").write_text("x")
                tmp = base / "tmp"
                tmp.mkdir()
                cfg = base / "view.json"
                cfg.write_text(json.dumps({"read": [str(work)], "write": [str(work)], "timeout_seconds": 5, "max_output_bytes": 4096}))
                cmd = base / "cmd.txt"
                cmd.write_text('mv sub "$TMPDIR/moved"; echo code=$?')
                if impl == "rust":
                    env = dict(os.environ, TMPDIR=str(tmp))
                    raw = subprocess.run(
                        [str(DIFF), "sandbox-run", str(cfg), str(cmd), "5000"],
                        env=env, capture_output=True, text=True, check=True,
                    ).stdout
                    result = json.loads(raw)
                    kept = result["kept"]
                    self.assertIsNotNone(kept, result)
                else:
                    env = dict(
                        os.environ, TMPDIR=str(tmp), SANDBOX_CFG=str(cfg),
                        SANDBOX_CMD=str(cmd), SANDBOX_LIMIT_MS="5000",
                    )
                    out = subprocess.run([str(PROBE)], env=env, capture_output=True, text=True, check=True).stdout
                    result = self.parse_cobol_run(out)
                    kept = result["kept"]
                    self.assertIsNotNone(kept, result)
                kept_path = Path(kept)
                self.assertTrue(kept_path.is_dir(), kept)
                self.assertTrue((kept_path / "moved" / ".git" / "config").is_file(), kept)
                # Only the kept directory remains; the sentinel directory was removed.
                self.assertEqual([p.name for p in tmp.iterdir()], [kept_path.name])
                shutil.rmtree(kept_path, ignore_errors=True)

    def test_multiple_read_and_write_dirs(self):
        second = self.base / "second"
        second.mkdir()
        self.write_cfg(read=[str(self.work), str(second)], write=[str(self.work), str(second)])
        self.write_cmd(f"echo a > {self.work}/a; echo b > {second}/b; cat {self.work}/a {second}/b")
        self.assert_same_run()
        self.assertEqual((second / "b").read_text().strip(), "b")

    def test_confined_environment_does_not_inherit_parent(self):
        self.write_cfg()
        self.write_cmd('printf \'%s\' "${SKEIN_TEST_SECRET_MARKER:-}"')
        extra = {"SKEIN_TEST_SECRET_MARKER": "secret"}
        rust = self.rust_run(extra_env=extra)
        cobol = self.cobol_run(extra_env=extra)
        self.assertTrue(rust["ok"], rust)
        self.assertTrue(cobol["ok"], cobol)
        self.assertEqual(bytes.fromhex(rust["output_hex"]), b"", rust)
        self.assertEqual(bytes.fromhex(cobol["output_hex"]), b"", cobol)
        self.assertEqual(cobol["output_hex"], rust["output_hex"])

    def test_read_stdin_rejects_truncation(self):
        cases = [
            (b"abc", 3, f"RC 0 LEN 3 DATA 616263\n"),
            (b"abcd", 3, f"RC {errno.EMSGSIZE} LEN 3 DATA 616263\n"),
            (b"", 3, "RC 0 LEN 0 DATA \n"),
            (b"abcd", 0, f"RC {errno.EMSGSIZE} LEN 0 DATA \n"),
            (b"abc", 10, "RC 0 LEN 3 DATA 616263\n"),
        ]
        for data, limit, expected in cases:
            with self.subTest(data=data, limit=limit):
                out = subprocess.run(
                    [str(SHIM_PROBE), "read-stdin", str(limit)],
                    input=data,
                    capture_output=True,
                    check=True,
                )
                self.assertEqual(out.stdout.decode(), expected)

    def test_run_lock_registry_and_sentinel(self):
        path_a = self.base / "run.lock"
        path_b = self.base / "run.lock.other"
        out = subprocess.run(
            [str(SHIM_PROBE), "flock-sequence", str(path_a), str(path_b)],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        lines = out.splitlines()
        self.assertEqual(len(lines), 6, out)
        hold = lines[0].split()
        self.assertEqual(hold[0], "HOLD")
        held_fd = int(hold[1])
        self.assertGreaterEqual(held_fd, 0, out)
        self.assertEqual(hold[2], "0", out)
        self.assertEqual(lines[1], "SAME -2 0", out)
        other = lines[2].split()
        self.assertEqual(other[0], "OTHER")
        other_fd = int(other[1])
        self.assertGreaterEqual(other_fd, 0, out)
        self.assertNotEqual(other_fd, held_fd, out)
        self.assertEqual(other[2], "0", out)
        self.assertEqual(lines[3], "OTHERRELEASE -1", out)
        self.assertEqual(lines[4], "RELEASE -1", out)
        after = lines[5].split()
        self.assertEqual(after[0], "AFTER")
        self.assertGreaterEqual(int(after[1]), 0, out)
        self.assertEqual(after[2], "0", out)

    def test_run_lock_hold_reports_contention(self):
        lock_path = self.base / "run.lock"
        for kind in ("flock", "lockf"):
            with self.subTest(kind=kind), open(lock_path, "a+") as f:
                if kind == "flock":
                    fcntl.flock(f.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
                else:
                    fcntl.lockf(f.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
                try:
                    out = subprocess.run(
                        [str(SHIM_PROBE), "flock-hold", str(lock_path)],
                        capture_output=True,
                        text=True,
                        check=True,
                    ).stdout
                finally:
                    if kind == "flock":
                        fcntl.flock(f.fileno(), fcntl.LOCK_UN)
                    else:
                        fcntl.lockf(f.fileno(), fcntl.LOCK_UN)
            self.assertEqual(out, "HOLD -1 35\n")

    def test_run_lock_is_not_inherited_by_forked_child(self):
        lock_path = self.base / "fork.lock"
        out = subprocess.run(
            [str(SHIM_PROBE), "fork-lock", str(lock_path)],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        line = out.strip().split()
        self.assertEqual(len(line), 3, out)
        self.assertEqual(line[0], "AFTER", out)
        self.assertGreaterEqual(int(line[1]), 0, out)
        self.assertEqual(line[2], "0", out)


    def test_write_file_new_is_exclusive_and_no_follow(self):
        new_path = self.base / "new.txt"
        out = subprocess.run(
            [str(SHIM_PROBE), "write-new", str(new_path), "data"],
            capture_output=True, text=True, check=True,
        ).stdout
        self.assertEqual(out.strip(), "WRITE 0")
        self.assertEqual(new_path.read_text(), "data")
        self.assertEqual(new_path.stat().st_mode & 0o777, 0o600)
        existing = self.base / "existing.txt"
        existing.write_text("old")
        out = subprocess.run(
            [str(SHIM_PROBE), "write-new", str(existing), "new"],
            capture_output=True, text=True, check=True,
        ).stdout
        self.assertEqual(out.strip(), f"WRITE {errno.EEXIST}")
        self.assertEqual(existing.read_text(), "old")
        target = self.base / "target.txt"
        target.write_text("old")
        link = self.base / "link.txt"
        link.symlink_to(target)
        out = subprocess.run(
            [str(SHIM_PROBE), "write-new", str(link), "new"],
            capture_output=True, text=True, check=True,
        ).stdout
        self.assertNotEqual(out.strip(), "WRITE 0")
        self.assertEqual(target.read_text(), "old")

if __name__ == "__main__":
    unittest.main()
