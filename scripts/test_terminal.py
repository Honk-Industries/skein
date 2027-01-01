#!/usr/bin/env python3
"""Real-terminal integration tests for `skein` and `skein-app` (Python 3 stdlib + tmux).

Covers only genuine terminal, signal, PTY, and cross-binary integration boundaries;
application layout, state transitions, editing, consent guards, and citation rules are
verified directly by native Rust unit tests in `app/src/`.

Usage:
    python3 -B -W ignore -m unittest scripts/test_terminal.py
"""
from __future__ import annotations

import atexit
import http.server
import json
import os
import random
import re
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BIN_DIR = Path(os.environ.get("SKEIN_BIN_DIR") or (ROOT / "target/release")).resolve()
SKEIN = str(BIN_DIR / "skein")
SKEIN_APP = str(BIN_DIR / "skein-app")

# Short socket directory required by Unix domain socket path limits on macOS.
_SOCK_DIR = tempfile.mkdtemp(prefix="skt-", dir="/tmp")
_CLEAN_ENV_KEYS = (
    "VISUAL",
    "EDITOR",
    "NO_COLOR",
    "SKEIN_ASCII",
    "COLORTERM",
    "COLORFGBG",
    "SKEIN_THEME",
    "SKEIN_GOOSE",
    "LC_ALL",
    "LC_CTYPE",
)


def _cleanup_sockets() -> None:
    for root, _, names in os.walk(_SOCK_DIR):
        for name in names:
            subprocess.run(
                ["tmux", "-S", os.path.join(root, name), "kill-server"],
                capture_output=True,
            )
    shutil.rmtree(_SOCK_DIR, ignore_errors=True)


atexit.register(_cleanup_sockets)
for _sig in (signal.SIGINT, signal.SIGTERM):
    _prev = signal.getsignal(_sig)

    def _on_signal(signum, frame, prev=_prev):
        _cleanup_sockets()
        if callable(prev):
            prev(signum, frame)
        raise SystemExit(128 + signum)

    signal.signal(_sig, _on_signal)


class MockModel(http.server.BaseHTTPRequestHandler):
    """Local OpenAI-compatible SSE mock server for cross-binary integration tests."""

    replies: list = []
    to: dict = {}
    bodies: list = []
    asked: int = 0
    wrote: float = 0.0
    hold: threading.Event = threading.Event()
    cost: float | None = None

    @classmethod
    def reset(cls) -> None:
        cls.replies = []
        cls.to = {}
        cls.bodies = []
        cls.asked = 0
        cls.wrote = 0.0
        cls.hold.set()
        cls.cost = None

    def do_POST(self) -> None:
        body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        MockModel.bodies.append(body)
        model = body["model"]
        MockModel.asked += 1
        first_user = next(
            (
                m["content"]
                for m in reversed(body["messages"])
                if m["role"] == "user" and isinstance(m["content"], str)
            ),
            "",
        )
        queue = MockModel.to.get(first_user, MockModel.replies)
        say = queue.pop(0) if queue else "ok."
        first = ""
        split = False
        if isinstance(say, tuple):
            first, say = say
            split = True
        if say in ("FAIL", "BUSY"):
            self.send_response(500 if say == "FAIL" else 429)
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        if isinstance(say, dict):
            tool_name = (
                "delegate"
                if "subagents" in say
                else "ask_user"
                if "title" in say
                else "exec"
            )
            call = {
                "index": 0,
                "id": f"c{MockModel.asked}",
                "type": "function",
                "function": {"name": tool_name, "arguments": json.dumps(say)},
            }
            parts = ([{"content": first}] if split else []) + [{"tool_calls": [call]}]
        else:
            # A dictionary is sent as it is, such as a piece of reasoning.
            begin = first if isinstance(first, dict) else {"content": first}
            parts = [begin, {"content": say}] if first else [{"content": say}]
        usage: dict = {"prompt_tokens": 1200, "completion_tokens": 34, "total_tokens": 1234}
        if model == "paid-mock" and MockModel.cost is not None:
            usage["cost"] = MockModel.cost
        try:
            for idx, delta in enumerate(parts):
                if idx:
                    MockModel.hold.wait(30)
                self._piece(model, {"choices": [{"index": 0, "delta": delta}]})
                MockModel.wrote = time.monotonic()
            finish = "tool_calls" if isinstance(say, dict) else "stop"
            self._piece(model, {"choices": [{"index": 0, "delta": {}, "finish_reason": finish}], "usage": usage})
            self.wfile.write(b"data: [DONE]\n\n")
            self.wfile.flush()
        except (BrokenPipeError, ConnectionResetError):
            pass

    def _piece(self, model: str, payload: dict) -> None:
        self.wfile.write(b"data: " + json.dumps({"model": model, **payload}).encode() + b"\n\n")
        self.wfile.flush()

    def log_message(self, *_args) -> None:
        pass


class Home:
    """Isolated temporary HOME and working repository for one test."""

    def __init__(self, url: str) -> None:
        self.dir = os.path.realpath(tempfile.mkdtemp(prefix="skein-term-"))
        self.work = os.path.join(self.dir, "work")
        self.state = os.path.join(self.dir, ".local/state/skein")
        self.conf = os.path.join(self.dir, ".config/skein")
        for sub in ("work/lib", "work/.git", ".config/skein/roles", ".config/skein/routes"):
            os.makedirs(os.path.join(self.dir, sub), exist_ok=True)
        self.write_json(
            "routes/mock.json",
            {"base_url": url, "model": "mock", "billing": "local", "stream": True},
        )
        self.write_json(
            "roles/look.json",
            {"model": "mock", "files": "read", "system_prompt": "Be brief."},
        )
        base_env = {k: v for k, v in os.environ.items() if k not in _CLEAN_ENV_KEYS}
        if base_env.get("TERM") in (None, "", "dumb"):
            base_env["TERM"] = "xterm-256color"
        self.env = {
            **base_env,
            "HOME": self.dir,
            "TMPDIR": self.dir,
            "TMUX_TMPDIR": _SOCK_DIR,
            "LANG": "en_US.UTF-8",
            "COLUMNS": "100",
            "SKEIN_BELL": "0",
            "SKEIN_GOOSE": "0",
        }

    def write_json(self, rel: str, data: dict) -> None:
        with open(os.path.join(self.conf, rel), "w", encoding="utf-8") as fh:
            json.dump(data, fh)

    def run(self, *args: str, cwd: str | None = None, timeout: float = 30.0) -> tuple[int, str, str]:
        proc = subprocess.run(
            [SKEIN, *args],
            env=self.env,
            cwd=cwd or self.work,
            stdin=subprocess.DEVNULL,
            capture_output=True,
            text=True,
            timeout=timeout,
        )
        return proc.returncode, proc.stdout, proc.stderr

    def close(self) -> None:
        shutil.rmtree(self.dir, ignore_errors=True)


class Pane:
    """One private tmux server running `skein` or an interactive shell."""

    def __init__(
        self,
        home: Home,
        w: int = 100,
        h: int = 34,
        args: str = "",
        shell: bool = False,
        env_prefix: str = "",
        cwd: str | None = None,
    ) -> None:
        self.home = home
        self.sock = f"skt-{os.getpid()}-{random.randrange(10**9)}"
        cmd = "exec bash --norc -i" if shell else f"{env_prefix} {SKEIN} {args}; echo EXIT $?; exec cat"
        subprocess.run(
            [
                "tmux",
                "-L",
                self.sock,
                "-f",
                "/dev/null",
                "new-session",
                "-d",
                "-s",
                "t",
                "-x",
                str(w),
                "-y",
                str(h),
                cmd,
            ],
            env=home.env,
            cwd=cwd or home.work,
            check=True,
        )
        self.tmux("set", "-g", "history-limit", "20000")

    def tmux(self, *args: str) -> str:
        return subprocess.run(
            ["tmux", "-L", self.sock, *args],
            env=self.home.env,
            capture_output=True,
            text=True,
        ).stdout

    def screen(self) -> str:
        return self.tmux("capture-pane", "-p", "-t", "t").rstrip("\n")

    def flat(self) -> str:
        return " ".join(self.screen().split())

    def history(self) -> str:
        return self.tmux("capture-pane", "-p", "-S", "-", "-t", "t").rstrip("\n")

    def until(self, pattern: str, seconds: float = 15.0) -> str | None:
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            s = self.screen()
            if re.search(pattern, s):
                return s
            time.sleep(0.02)
        return None

    def until_flat(self, needle: str, seconds: float = 15.0) -> str | None:
        deadline = time.monotonic() + seconds
        while time.monotonic() < deadline:
            f = self.flat()
            if needle in f:
                return f
            time.sleep(0.02)
        return None

    def type(self, text: str) -> None:
        self.tmux("send-keys", "-t", "t", "-l", "--", text)

    def key(self, *keys: str) -> None:
        for k in keys:
            self.tmux("send-keys", "-t", "t", k)

    def resize(self, w: int, h: int) -> None:
        self.tmux("resize-window", "-t", "t", "-x", str(w), "-y", str(h))

    def tty(self) -> str:
        return self.tmux("display", "-p", "-t", "t", "#{pane_tty}").strip().removeprefix("/dev/")

    def kill_app(self) -> None:
        subprocess.run(["pkill", "-9", "-t", self.tty(), "skein-app"], capture_output=True)

    def close(self) -> None:
        self.tmux("kill-server")


def wait_for(predicate, seconds: float = 15.0) -> bool:
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if predicate():
            return True
        time.sleep(0.02)
    return bool(predicate())


class TerminalIntegrationTests(unittest.TestCase):
    server: http.server.ThreadingHTTPServer
    url: str

    @classmethod
    def setUpClass(cls) -> None:
        if not shutil.which("tmux"):
            raise RuntimeError("tmux is required for terminal integration tests")
        if not os.path.exists(SKEIN) or not os.path.exists(SKEIN_APP):
            raise RuntimeError(f"built binaries missing under {BIN_DIR}")
        cls.server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), MockModel)
        threading.Thread(
            target=cls.server.serve_forever, kwargs={"poll_interval": 0.01}, daemon=True
        ).start()
        cls.url = f"http://127.0.0.1:{cls.server.server_port}/v1"

    @classmethod
    def tearDownClass(cls) -> None:
        cls.server.shutdown()
        cls.server.server_close()

    def setUp(self) -> None:
        MockModel.reset()
        self.home = Home(self.url)
        self.addCleanup(self.home.close)

    def open_pane(self, **kwargs) -> Pane:
        pane = Pane(self.home, **kwargs)
        self.addCleanup(pane.close)
        return pane

    def test_manual_examples_and_settings_documentation(self) -> None:
        """Every setting is documented in skein.1 and every shell example runs cleanly."""
        page = (ROOT / "skein.1").read_text(encoding="utf-8")
        code = "".join(
            (ROOT / "src" / f).read_text(encoding="utf-8") for f in ("config.rs", "price.rs")
        )
        fields = [
            f
            for n in (
                "StopConfig",
                "RouteConfig",
                "PriceConfig",
                "ConditionalPrice",
            )
            for f in re.findall(
                r"(?m)^    pub (\w+):",
                re.search(rf"pub struct {n} \{{.*?\n\}}", code, re.S)[0],
            )
        ]
        told = page.split(".Sh SETTINGS")[1].split("\n.Sh ")[0]
        missing = [
            f
            for f in fields
            if not re.search(rf"\b{f}\b", told) and f not in ("resolved", "keys", "held")
        ]
        fields.extend(
            [
                "model",
                "files",
                "also_read",
                "subagents",
                "prompts",
                "web",
                "search",
                "clarify",
                "mcp",
                "tools",
                "tool_guidance",
                "system_prompt",
                "effort",
                "delegation",
                "limits",
                "requests",
                "commands",
                "seconds",
                "command_seconds",
                "output_bytes",
                "subagent_requests",
                "searches",
                "concurrency",
                "stop",
            ]
        )
        self.assertGreater(len(fields), 25)
        self.assertEqual(missing, [], f"undocumented settings: {missing}")

        lines = [
            line.replace(r"\(dq", '"').replace(r"\-", "-")
            for line in re.findall(r"(?m)^\.Dl \$ (.*)$", page)
        ]
        self.assertGreaterEqual(len(lines), 10)
        os.rmdir(os.path.join(self.home.work, ".git"))
        self.home.write_json(
            "roles/edit.json",
            {"model": "mock", "files": "edit"},
        )
        env = {
            **self.home.env,
            "PATH": f"{BIN_DIR}:/usr/bin:/bin",
            "EDITOR": "sh -c 'echo More. >> \"$0\"'",
        }

        def sh(cmd: str) -> subprocess.CompletedProcess[str]:
            return subprocess.run(
                ["/bin/sh", "-c", cmd],
                env=env,
                cwd=self.home.work,
                stdin=subprocess.DEVNULL,
                capture_output=True,
                text=True,
                timeout=60,
            )

        self.assertEqual(
            sh(
                "echo 'timeout = 30' > a.conf; git init -q; git add .; "
                "git -c user.name=x -c user.email=x@example.invalid commit -qm x; "
                "echo 'timeout = 3' > a.conf; printf '\\211PNG' > window.png"
            ).returncode,
            0,
        )
        sends = lambda line: " ask " in f" {line}" or " reply " in line or " retry " in line
        for line in lines:
            cut = " ask -d " in line
            edits = " -r edit " in line and sends(line)
            if cut:
                MockModel.replies[:] = [("Half ", "of it.")]
                MockModel.hold.clear()
            elif edits:
                MockModel.replies[:] = [{"command": "echo x > lib/stage"}, "Renamed."]
                MockModel.hold.set()
            elif " audit " in line and sends(line):
                MockModel.replies[:] = [
                    {"subagents": [{"name": "lib", "task": "Look at lib."}]},
                    "Nothing there.",
                    "All is well.",
                ]
                MockModel.hold.set()
            else:
                MockModel.replies[:] = ["A timeout is set at `a.conf:1`."]
                if " stop " not in line:
                    MockModel.hold.set()
            asked, before = MockModel.asked, MockModel.wrote
            # Do not send a paid request during the example run; exercise the same command
            # against the local mock route instead.
            run_line = line.replace("-m deepseek-v4-1-flash-1214", "-m mock")
            res = sh(run_line)
            self.assertEqual(res.returncode, 0, f"$ {line}\n{res.stdout}\n{res.stderr}")
            if cut or " -d " in line:
                self.assertTrue(
                    wait_for(
                        lambda: (MockModel.wrote != before if cut else MockModel.asked > asked)
                    ),
                    f"detached example did not start: {line}",
                )
            more = 2 if (" audit " in line and sends(line)) else int(edits)
            self.assertEqual(MockModel.asked, asked + int(sends(line)) + more, line)
            if "git diff" in line:
                self.assertIn("+timeout = 3", json.dumps(MockModel.bodies[-1]["messages"]))
        for fname in ("answer.md", "review.md"):
            self.assertEqual(
                Path(self.home.work, fname).read_text(encoding="utf-8"),
                "A timeout is set at `a.conf:1`.\n",
            )

    def test_tty_raw_mode_signals_and_suspend_restore(self) -> None:
        """Ctrl-D, SIGTERM, and SIGHUP restore canonical TTY mode; Ctrl-Z/fg suspends and redraws."""
        p = self.open_pane(w=90, h=24, shell=True)
        self.assertIsNotNone(p.until(r"\$|#"))

        def signal_app(tty: str, sig: int) -> None:
            out = subprocess.run(
                ["ps", "-t", tty, "-o", "pid=,comm="], capture_output=True, text=True
            ).stdout
            for line in out.splitlines():
                parts = line.split(None, 1)
                if len(parts) == 2 and "skein-app" in parts[1]:
                    os.kill(int(parts[0]), sig)

        tty = p.tty()
        for label, stop in (
            ("Ctrl-D", lambda: p.key("C-d")),
            ("SIGTERM", lambda: signal_app(tty, signal.SIGTERM)),
            ("SIGHUP", lambda: signal_app(tty, signal.SIGHUP)),
        ):
            p.type(SKEIN_APP)
            p.key("Enter")
            self.assertIsNotNone(p.until(r"What shall we do\?"), f"{label}: app did not start")
            stop()
            self.assertTrue(
                wait_for(
                    lambda: "skein-app"
                    not in subprocess.run(
                        ["ps", "-t", tty, "-o", "comm="], capture_output=True, text=True
                    ).stdout
                ),
                f"{label}: skein-app did not exit",
            )
            p.type("clear; echo SANE; stty -a | tr ' ' '\\n' | grep -x icanon")
            p.key("Enter")
            self.assertIsNotNone(p.until(r"(?m)^icanon$"), f"{label}: icanon not restored\n{p.screen()}")

        p.type(SKEIN_APP)
        p.key("Enter")
        self.assertIsNotNone(p.until(r"What shall we do\?"))
        p.key("C-z")
        self.assertIsNotNone(p.until("Stopped"), f"Ctrl-Z did not suspend\n{p.screen()}")
        p.type("fg")
        p.key("Enter")
        self.assertIsNotNone(p.until(r"(?m)^%"), f"fg did not redraw input line\n{p.screen()}")
        p.key("C-d")

    def test_scrollback_anchoring_viewport_clear_and_resize_reflow(self) -> None:
        """Startup clears viewport keeping shell scrollback, anchors hints, and resizes cleanly."""
        p = self.open_pane(w=100, h=24, shell=True)
        self.assertIsNotNone(p.until(r"\$|#"))
        p.type("seq 1 15")
        p.key("Enter")
        self.assertIsNotNone(p.until(r"(?m)^15$"))
        p.type(SKEIN)
        p.key("Enter")
        self.assertIsNotNone(p.until(r"What shall we do\?"))
        rows = [i for i, l in enumerate(p.screen().split("\n")) if l.strip()]
        self.assertEqual(rows[0], 0, p.screen())
        self.assertEqual(rows[-1], 23, p.screen())
        self.assertNotIn("\n15\n", "\n" + p.screen() + "\n")
        self.assertIn("15", p.history())

        # Resize during live streaming keeps every word once in scrollback and leaves no DSR replies on /quit.
        words = [f"w{n:03}" for n in range(120)]
        text = "\n\n".join(" ".join(words[i : i + 20]) for i in range(0, 120, 20)) + "\n\n"
        half = text.index("w060")
        MockModel.hold.clear()
        MockModel.replies[:] = [(text[:half], text[half:])]
        p.type("Count.")
        p.key("Enter")
        self.assertIsNotNone(p.until("w059"), p.screen())
        p.resize(60, 24)
        self.assertIsNotNone(p.until("w059"))
        MockModel.hold.set()
        self.assertIsNotNone(p.until(r"● "), p.screen())
        joined = p.tmux("capture-pane", "-p", "-J", "-S", "-", "-t", "t")
        wrong = [w for w in words if joined.count(w) != 1]
        self.assertEqual(wrong, [], f"words duplicated or lost on resize: {wrong}")

        p.type("/quit")
        p.key("Enter")
        self.assertIsNotNone(p.until(r"\$|#"), p.screen())
        self.assertNotIn("Say something to", p.screen())
        self.assertNotIn(";1R", p.screen())

    # DESIGN.md WORK-03 COST-08 CMD-11 PERM-09 PERM-10
    def test_live_end_to_end_session_tools_editor_diff_undo_subagents_clarify_and_mcp(self) -> None:
        """One reusable real-PTY session verifying engine + app integration end to end."""
        Path(self.home.work, "lib/a.rs").write_text(
            "".join(f"fn step_{n}() {{}}\n" for n in range(1, 21)), encoding="utf-8"
        )
        self.home.write_json(
            "routes/paid.json",
            {"base_url": self.url, "model": "paid-mock", "billing": "metered", "stream": True},
        )
        self.home.write_json(
            "roles/look.json",
            {
                "model": "mock",
                "files": "read",
                "subagents": ["mock", "paid"],
                "system_prompt": "Be brief.",
            },
        )
        self.home.write_json(
            "roles/edit.json",
            {"model": "mock", "files": "edit"},
        )
        editor = os.path.join(self.home.dir, "editor")
        given_file = os.path.join(self.home.dir, "given")
        Path(editor).write_text(
            f'#!/bin/sh\necho "$@" > {given_file}\n'
            'case $1 in (*.md) echo "and why" >> "$1";; esac\n',
            encoding="utf-8",
        )
        os.chmod(editor, 0o700)

        p = self.open_pane(w=105, h=36, env_prefix=f"EDITOR={editor}")
        self.assertIsNotNone(p.until(r"What shall we do\?"))

        # 1. Live streaming + command exec + citation open + $EDITOR suspension/resume.
        MockModel.hold.clear()
        MockModel.replies[:] = [
            {"command": "nl -ba lib/a.rs"},
            ("Step 5 is at `lib/a.rs:5`. ", "All clear."),
        ]
        p.type("Where is step five?")
        p.key("Enter")
        self.assertIsNotNone(p.until(r"lib/a\.rs:5"), p.screen())
        late = time.monotonic() - MockModel.wrote
        self.assertLess(late, 1.0, f"partial response latency too high: {late:.3f}s")
        MockModel.hold.set()
        self.assertIsNotNone(p.until(r"All clear\."), p.screen())
        # The input placeholder is visible while the response is still streaming. Wait for the
        # turn summary so the answer entry and its references are complete before opening the
        # turn view.
        self.assertIsNotNone(p.until(r"● [^\n]*· \$0"), p.screen())
        self.assertIsNotNone(p.until(r"Say something to"))

        p.key("Right")
        self.assertIsNotNone(p.until_flat("Enter opens lib/a.rs at 5"), p.screen())
        p.key("Enter")
        self.assertIsNotNone(p.until(r"(?m)^› +5 .*step_5"), p.screen())
        p.key("C-g")
        self.assertTrue(wait_for(lambda: os.path.exists(given_file)), p.screen())
        self.assertEqual(
            Path(given_file).read_text(encoding="utf-8").split(),
            ["+5", os.path.join(self.home.work, "lib/a.rs")],
        )
        os.remove(given_file)
        p.key("Left", "Left")
        self.assertIsNotNone(p.until(r"Say something to"))

        # Draft edited in $EDITOR returns unsent and cleans up its temp file.
        p.type("Tell me ")
        p.key("C-g")
        self.assertTrue(wait_for(lambda: os.path.exists(given_file)), p.screen())
        self.assertIsNotNone(p.until("and why"), p.screen())
        temp_path = Path(given_file).read_text(encoding="utf-8").split()[0]
        self.assertTrue(temp_path.endswith(".md") and not os.path.exists(temp_path))
        p.key("C-u")

        # 2. Writable role: edit file, inspect /diff, undo and verify file restored.
        p.type("/new")
        p.key("Enter")
        self.assertIsNotNone(p.until(r"What shall we do\?"))
        p.type("/role edit")
        p.key("Enter")
        self.assertIsNotNone(p.until_flat("role edit"), p.screen())
        MockModel.replies[:] = [
            {"command": "perl -pi -e 's/step_9/stage_9/' lib/a.rs; echo hi > new.txt"},
            "Renamed.",
        ]
        p.type("Rename nine")
        p.key("Enter")
        self.assertIsNotNone(p.until(r"Renamed\."), p.screen())
        self.assertIn("stage_9", Path(self.home.work, "lib/a.rs").read_text(encoding="utf-8"))
        p.type("/diff")
        p.key("Enter")
        self.assertIsNotNone(p.until(r"\+fn stage_9"), p.screen())
        p.key("Left")
        self.assertIsNotNone(p.until(r"Say something to rename-nine"), p.screen())
        p.type("/undo")
        self.assertIsNotNone(p.until_flat("Enter shows what undo would revert"), p.screen())
        p.key("Enter")
        self.assertIsNotNone(p.until(r"Undo this change"), p.screen())
        p.key("Enter")
        self.assertIsNotNone(p.until_flat("are as they were"), p.screen())
        self.assertIn("step_9", Path(self.home.work, "lib/a.rs").read_text(encoding="utf-8"))
        self.assertFalse(os.path.exists(os.path.join(self.home.work, "new.txt")))

        # 3. Subagents with live status, single-subagent /stop, and exact /cost attribution.
        MockModel.hold.clear()
        MockModel.cost = 0.25
        MockModel.to = {
            "Check alpha.": [("Alpha ", "done.")],
            "Check beta.": [("Beta ", "never.")],
        }
        MockModel.replies[:] = [
            {
                "subagents": [
                    {"name": "alpha", "task": "Check alpha.", "model": "paid"},
                    {"name": "beta", "task": "Check beta.", "model": "mock"},
                ]
            },
            "Synthesized alpha.",
        ]
        p.type("/new")
        p.key("Enter")
        self.assertIsNotNone(p.until(r"What shall we do\?"))
        p.type("/role look")
        p.key("Enter")
        p.type("Run two subagents")
        p.key("Enter")
        self.assertIsNotNone(p.until(r"alpha +writing +paid-mock"), p.screen())
        self.assertIsNotNone(p.until(r"beta +writing +mock"), p.screen())
        p.type("/stop beta")
        self.assertIsNotNone(p.until_flat("stops"), p.screen())
        p.key("Enter")
        self.assertIsNotNone(p.until(r"beta +stopped"), p.screen())
        MockModel.hold.set()
        self.assertIsNotNone(p.until(r"Synthesized alpha\."), p.screen())
        p.type("/cost")
        p.key("Enter")
        self.assertIsNotNone(p.until(r"\$0\.25"), p.screen())
        p.key("Left")
        MockModel.to.clear()
        MockModel.cost = None

        # 4. Persistent interactive `ask_user` clarification resumes turn end-to-end.
        self.assertEqual(self.home.run("role", "-s", "clarify=on", "look")[0], 0)
        MockModel.replies[:] = [
            {
                "title": "Which format?",
                "facts": [{"label": "Target", "value": "summary"}],
                "choices": [
                    {"label": "Markdown", "description": "Use tables"},
                    {"label": "Plain", "description": "Plain text"},
                ],
            },
            "Chosen Markdown.",
        ]
        p.type("/new Clarify now")
        p.key("Enter")
        self.assertIsNotNone(p.until(r"Which format\?"), p.screen())
        self.assertIsNotNone(p.until("Plain text"), p.screen())
        p.type("1")
        self.assertIsNotNone(p.until_flat("Enter answers 1"), p.screen())
        p.key("Enter")
        self.assertIsNotNone(p.until(r"Chosen Markdown\."), p.screen())
        self.assertIsNotNone(p.until(r"Say something to clarify-now"), p.screen())
        self.assertEqual(self.home.run("role", "-s", "clarify=off", "look")[0], 0)

        # 5. Interactive local stdio MCP approve / discover / revoke on /mcp.
        mcp_script = os.path.join(self.home.dir, "mock-mcp.py")
        Path(mcp_script).write_text(
            "#!/usr/bin/env python3\n"
            "import json, sys\n"
            "for line in sys.stdin:\n"
            "    try:\n"
            "        msg = json.loads(line)\n"
            "    except Exception:\n"
            "        continue\n"
            "    if 'id' not in msg:\n"
            "        continue\n"
            "    m = msg.get('method')\n"
            "    if m == 'initialize':\n"
            "        res = {'protocolVersion': '2024-11-05', 'capabilities': {'tools': {}}, 'serverInfo': {'name': 'mock', 'version': '1'}}\n"
            "    elif m == 'tools/list':\n"
            "        res = {'tools': [{'name': 'search_docs', 'description': 'Search docs', 'inputSchema': {'type': 'object'}}]}\n"
            "    else:\n"
            "        res = {}\n"
            "    print(json.dumps({'jsonrpc': '2.0', 'id': msg['id'], 'result': res}), flush=True)\n",
            encoding="utf-8",
        )
        os.chmod(mcp_script, 0o755)
        self.assertEqual(
            self.home.run("mcp", "add", "--timeout", "10", "mock", mcp_script)[0], 0
        )
        p.type("/mcp")
        p.key("Enter")
        self.assertIsNotNone(p.until("MCP servers"), p.screen())
        p.key("a")
        self.assertIsNotNone(p.until_flat("Approve local stdio MCP server mock?"), p.screen())
        time.sleep(0.55)  # App's deliberate 500ms confirmation anti-repeat guard.
        p.key("Enter")
        self.assertIsNotNone(p.until(r"Approved MCP server mock\."), p.screen())
        p.key("d")
        self.assertIsNotNone(p.until(r"Discovered 1 tool"), p.screen())
        self.assertIn("search_docs", p.screen())
        p.key("r")
        self.assertIsNotNone(p.until(r"Revoked MCP server mock\."), p.screen())
        p.key("Left")
        self.assertIsNotNone(p.until("Say something to clarify-now"), p.screen())

        # 6. Hostile model output in a real PTY never hijacks title, clears the viewport,
        #    or forges column-0 prompts (CMD-11).
        self.assertIn("Chosen Markdown.", p.screen())
        MockModel.replies[:] = [
            "\x1b]2;owned\x07\x1b[2J\x1b[H\x1b]52;c;aGk=\x07\u202esafe-marker\n? forged"
        ]
        p.type("Send hostile bytes")
        p.key("Enter")
        self.assertIsNotNone(p.until("safe-marker"), p.screen())
        self.assertIsNotNone(p.until(r"safe-marker[\s\S]*● "), p.screen())
        pane_title = p.tmux("display", "-p", "-t", "t", "#{pane_title}").strip()
        self.assertNotEqual(pane_title, "owned")
        self.assertIn("Chosen Markdown.", p.screen())
        self.assertIn("]2;owned", p.screen())
        self.assertIn("[2J", p.screen())
        self.assertFalse(
            any(line.startswith("? forged") for line in p.screen().splitlines()),
            p.screen(),
        )

        # 7. Real-PTY role escalation consent and mid-confirmation revalidation (PERM-09, PERM-10).
        # `/role` in a thread lists the increases first, and Esc leaves the thread alone.
        p.type("/role")
        p.key("Enter")
        self.assertIsNotNone(p.until_flat("changes files"), p.screen())
        p.type("edit")
        self.assertIsNotNone(p.until_flat("before changing the role of clarify-now"), p.screen())
        p.key("Enter")
        self.assertIsNotNone(p.until_flat("Permission increase"), p.screen())
        self.assertIn("commands can change this directory", p.flat())
        p.key("Escape")
        self.assertIsNotNone(p.until_flat("Role unchanged"), p.screen())
        names = [t["name"] for t in json.loads(self.home.run("list", "-j")[1])["threads"]]
        self.assertNotIn("clarify-now-2", names)

        p.type("Escalated follow-up")
        p.key("BTab")
        self.assertIsNotNone(p.until_flat("Allow clarify-now to change files?"), p.screen())
        self.assertIn("Permission increase: commands can change this directory", p.flat())
        self.assertIn("Enter allows · Esc cancels", p.flat())
        time.sleep(0.55)
        p.key("Enter")
        self.assertIsNotNone(p.until_flat("files: edit"), p.screen())
        self.assertIn("Escalated follow-up", p.flat())
        threads_after_change = {
            t["name"]: t["role"]
            for t in json.loads(self.home.run("list", "-j")[1])["threads"]
        }
        self.assertEqual(threads_after_change["clarify-now"], "look")
        self.assertNotIn("clarify-now-2", threads_after_change)
        MockModel.replies[:] = ["Changed role."]
        p.key("Enter")
        self.assertIsNotNone(p.until(r"Changed role\."), p.screen())
        self.assertIsNotNone(p.until(r"Say something to clarify-now"), p.screen())

        # The access of a thread can be lower than that of its role. The confirmation compares the
        # new role with the thread, and the thread stays open after the change.
        self.assertEqual(self.home.run("set", "clarify-now", "files=none")[0], 0)
        Path(self.home.dir, ".config/skein/roles/scan.json").write_text(
            '{"model": "mock", "files": "read"}', encoding="utf-8"
        )
        p.type("/role")
        p.key("Enter")
        self.assertIsNotNone(p.until_flat("changes files"), p.screen())
        p.type("scan")
        self.assertIsNotNone(p.until_flat("before changing the role of clarify-now"), p.screen())
        p.key("Enter")
        self.assertIsNotNone(
            p.until_flat("Permission increase: commands can read this directory"), p.screen()
        )
        time.sleep(0.55)
        p.key("Enter")
        self.assertIsNotNone(p.until_flat("Changed to role scan in place"), p.screen())
        self.assertIsNotNone(p.until(r"Say something to clarify-now"), p.screen())

        # 8. Real filesystem draft-storage error keeps draft intact (WORK-03), and Ctrl-X
        #    background/restore persists draft across full restart.
        drafts_dir = os.path.join(self.home.dir, ".local", "state", "skein", "drafts")
        os.makedirs(drafts_dir, exist_ok=True)
        os.chmod(drafts_dir, 0o500)
        try:
            p.type("Unsaved draft stays")
            self.assertIsNotNone(p.until("Unsaved draft stays"), p.screen())
            self.assertIsNotNone(
                p.until(r"Permission denied|Failed to save your draft"),
                p.screen(),
            )
            self.assertIn("Unsaved draft stays", p.screen())
        finally:
            os.chmod(drafts_dir, 0o700)
        p.key("C-u")
        p.type("Saved across restart")
        self.assertIsNotNone(p.until("Saved across restart"))
        p.key("C-x")
        self.assertIsNotNone(p.until("Backgrounded|Ctrl-X restore"), p.screen())
        p.key("C-d")
        self.assertIsNotNone(p.until("EXIT 0"), p.screen())

        p2 = self.open_pane(w=120, h=30)
        self.assertIsNotNone(p2.until("Ctrl-X restore"), p2.screen())
        p2.key("C-x")
        self.assertIsNotNone(p2.until("Saved across restart"), p2.screen())

    def test_pets_are_hidden_by_default_and_shown_on_request(self) -> None:
        """`--pets` shows the pets for one run, and `/pets` remembers the choice."""
        feathers = "\u2580|\u2584"
        self.home.env.pop("SKEIN_GOOSE", None)
        preference_file = os.path.join(self.home.conf, "pets")

        def start(args: str = "") -> Pane:
            p = self.open_pane(w=110, h=30, args=args)
            self.assertIsNotNone(p.until(r"What shall we do\?"), p.screen())
            return p

        p = start()
        # The hint comes from the setting that also decides whether anything is drawn.
        p.type("/honk")
        self.assertIsNotNone(p.until_flat("The pets are hidden"), p.screen())
        self.assertNotRegex(p.screen(), feathers)
        p.key("C-u")
        p.close()

        p = start("--pets")
        self.assertIsNotNone(p.until(feathers), p.screen())
        p.close()
        self.assertFalse(os.path.exists(preference_file), "--pets must not store a preference")

        p = start()
        p.type("/pets")
        p.key("Enter")
        self.assertIsNotNone(p.until(feathers), p.screen())
        self.assertTrue(os.path.exists(preference_file))
        p.close()
        p = start()
        self.assertIsNotNone(p.until(feathers), p.screen())
        p.close()

        code, _, stderr = self.home.run("--pets", "list")
        self.assertEqual(code, 2)
        self.assertIn("--pets can't be combined with a command", stderr)

    def test_show_rejects_a_thread_in_an_unsupported_format(self) -> None:
        # DESIGN.md JRN-09
        folder = Path(self.home.dir, ".local/state/skein/threads/look/old")
        folder.mkdir(parents=True)
        (folder / "thread.hlog").write_text("HLOG1 1 a user_message - - 0\n")
        for option in [(), ("-f",)]:
            status, shown, error = self.home.run("show", *option, "old")
            self.assertEqual((status, shown), (2, ""), error)
            self.assertIn("another version of Skein wrote this thread in an unsupported format", error)
        self.assertEqual([path.name for path in folder.iterdir()], ["thread.hlog"])

    def test_dates_follow_the_system_on_a_terminal_and_are_fixed_in_a_pipe(self) -> None:
        """`list` and `cost` use the system format only on a terminal. JSON never uses it."""
        MockModel.replies[:] = ["Done."]
        self.assertEqual(self.home.run("ask", "-n", "dated", "Anything")[0], 0)
        iso = r"\d{4}-\d\d-\d\d"
        _, listed, _ = self.home.run("list")
        self.assertRegex(listed, rf"dated .* {iso} \d\d:\d\d ")
        self.assertRegex(self.home.run("cost")[1], rf"(?m)^{iso}  ")
        self.assertRegex(self.home.run("cost", "-j")[1], rf'"day":"{iso}"')

        # The locale of the C library does not matter, only the system settings.
        if sys.platform != "darwin":
            return
        wanted = subprocess.run(
            ["osascript", "-l", "JavaScript", "-e",
             "ObjC.import('Foundation'); $.NSDateFormatter.localizedStringFromDateDateStyleTimeStyle($.NSDate.date, 1, 0).js"],
            capture_output=True, text=True, check=True,
        ).stdout.strip()
        p = self.open_pane(w=110, h=30, args="cost")
        self.assertIsNotNone(p.until("EXIT 0"), p.screen())
        self.assertIn(wanted, p.screen())

    def test_reasoning_is_collapsed_and_opens_live_and_later(self) -> None:
        """Reasoning is one line. Its page grows while the model works and remains available."""
        MockModel.hold.clear()
        MockModel.replies[:] = [({"reasoning_content": "Counting the zebras."}, "Seven zebras.")]
        p = self.open_pane(w=100, h=30)
        self.assertIsNotNone(p.until(r"What shall we do\?"), p.screen())
        p.type("How many?")
        p.key("Enter")
        self.assertIsNotNone(p.until(r"reasoning · /1"), p.screen())
        self.assertNotIn("Counting", p.screen())
        p.type("/1")
        p.key("Enter")
        self.assertIsNotNone(p.until("Counting the zebras"), p.screen())
        self.assertIn("still being received", p.flat())
        MockModel.hold.set()
        self.assertIsNotNone(p.until("from the model *$|from the model *\n"), p.screen())
        self.assertIn("Counting the zebras", p.screen())
        p.key("Escape")
        self.assertIsNotNone(p.until(r"Seven zebras\."), p.screen())
        self.assertIsNotNone(p.until(r"● "), p.screen())
        lines = p.history()
        self.assertEqual(lines.count("reasoning · /1"), 1, lines)
        self.assertLess(lines.index("reasoning · /1"), lines.index("Seven zebras."))
        self.assertNotIn("interrupted", lines)
        p.close()

        # The line precedes an answer that is printed as it arrives.
        MockModel.hold.clear()
        MockModel.replies[:] = [({"reasoning_content": "Hm.", "content": "First part.\n\n"}, "Second part.")]
        p = self.open_pane(w=100, h=30)
        self.assertIsNotNone(p.until(r"What shall we do\?"), p.screen())
        p.type("And now?")
        p.key("Enter")
        self.assertIsNotNone(p.until("First part"), p.screen())
        MockModel.hold.set()
        self.assertIsNotNone(p.until("Second part"), p.screen())
        self.assertIsNotNone(p.until(r"● "), p.screen())
        lines = p.history()
        order = [lines.index(x) for x in ("reasoning · /1", "First part.", "Second part.")]
        self.assertEqual(order, sorted(order), lines)
        self.assertEqual([lines.count(x) for x in ("reasoning · /1", "First part.")], [1, 1], lines)
        self.assertNotIn("interrupted", lines)

        # Encrypted data becomes known only with the complete answer and does not divide it.
        MockModel.hold.clear()
        hidden = {"type": "reasoning.encrypted", "data": "opaque", "index": 0}
        begin = {"reasoning_details": [hidden], "content": "Third part.\n\n"}
        MockModel.replies[:] = [(begin, "Fourth part.")]
        p.type("And then?")
        p.key("Enter")
        self.assertIsNotNone(p.until("Third part"), p.screen())
        MockModel.hold.set()
        self.assertIsNotNone(p.until("not readable"), p.screen())
        lines = p.history()
        order = [lines.index(x) for x in ("Third part.", "Fourth part.", "reasoning not readable")]
        self.assertEqual(order, sorted(order), lines)

        # Reasoning received before a stop is kept, so its number remains valid.
        MockModel.hold.clear()
        MockModel.replies[:] = [({"reasoning_content": "Hm.", "content": "Fifth part.\n\n"}, "Never.")]
        p.type("Go on.")
        p.key("Enter")
        self.assertIsNotNone(p.until("Fifth part"), p.screen())
        p.type("/stop")
        p.key("Enter")
        self.assertIsNotNone(p.until("You stopped it"), p.screen())
        MockModel.hold.set()
        MockModel.replies[:] = [{"command": "seq 1 5"}, "Counted."]
        p.type("Count.")
        p.key("Enter")
        self.assertIsNotNone(p.until("Counted"), p.screen())
        self.assertIn("/3", p.screen())
        p.type("/2")
        p.key("Enter")
        self.assertIsNotNone(p.until(r"reasoning · from the model *\n\s*Hm\."), p.screen())

    # DESIGN.md WORK-01
    def test_detached_work_survives_quit_window_close_sigkill_and_binary_upgrade(self) -> None:
        """Detached workers survive Ctrl-D, window close, SIGKILL, and Homebrew-style upgrades."""
        def row(name: str) -> dict:
            data = json.loads(self.home.run("list", "-aj")[1])["threads"]
            return next(r for r in data if r["name"] == name)

        for idx, how in enumerate(("Ctrl-D", "window close", "SIGKILL")):
            MockModel.hold.clear()
            MockModel.replies[:] = [("Part ", f"done {idx}.")]
            asked_before = MockModel.asked
            p = self.open_pane(w=100, h=30)
            self.assertIsNotNone(p.until(r"What shall we do\?"))
            p.type(f"/new Question {idx}")
            p.key("Enter")
            self.assertIsNotNone(p.until("Part"), p.screen())
            name = json.loads(self.home.run("list", "-j")[1])["threads"][-1]["name"]
            if how == "Ctrl-D":
                p.key("C-d")
                self.assertIsNotNone(p.until("continues without you"), p.screen())
            elif how == "SIGKILL":
                p.kill_app()
            p.close()
            self.assertTrue(
                wait_for(
                    lambda: not subprocess.run(
                        ["pgrep", "-f", f"skein show -fj {name}"], capture_output=True
                    ).stdout
                ),
                f"{how}: follower process survived",
            )
            self.assertEqual(row(name)["state"], "working", how)
            MockModel.hold.set()
            self.assertTrue(wait_for(lambda: row(name)["state"] == "finished"), how)
            self.assertEqual(row(name)["answer"], f"Part done {idx}.")
            self.assertEqual(MockModel.asked, asked_before + 1)

        # Homebrew-style Cellar upgrade while app window and detached worker are active.
        MockModel.replies[:] = ["The egg."]
        self.assertEqual(self.home.run("ask", "-n", "earlier", "What came first?")[0], 0)
        prefix = tempfile.mkdtemp(prefix="skein-prefix-", dir=self.home.dir)

        def install(ver: int) -> None:
            cellar = os.path.join(prefix, "Cellar/skein", str(ver))
            os.makedirs(cellar)
            for prog in ("skein", "skein-app"):
                shutil.copy(os.path.join(BIN_DIR, prog), cellar)
                link = os.path.join(prefix, prog)
                os.symlink(os.path.join(cellar, prog), link + ".new")
                os.replace(link + ".new", link)

        install(1)
        up = self.open_pane(w=110, h=30, shell=True)
        self.assertIsNotNone(up.until(r"\$|#"))
        up.type(f"{prefix}/skein")
        up.key("Enter")
        self.assertIsNotNone(up.until("continues with earlier"), up.screen())
        MockModel.hold.clear()
        MockModel.replies[:] = [("Mid ", "upgrade done.")]
        subprocess.run(
            [os.path.join(prefix, "Cellar/skein/1/skein"), "ask", "-d", "-n", "busy", "Work."],
            env=self.home.env,
            cwd=self.home.work,
            stdin=subprocess.DEVNULL,
            capture_output=True,
            check=True,
        )
        self.assertTrue(wait_for(lambda: row("busy")["state"] == "working"))
        install(2)
        shutil.rmtree(os.path.join(prefix, "Cellar/skein/1"))
        up.type("And next?")
        up.key("Enter")
        self.assertIsNotNone(up.until_flat("no longer exists"), up.screen())
        self.assertIn("% And next?", up.screen())
        MockModel.hold.set()
        self.assertTrue(wait_for(lambda: "upgrade done." in self.home.run("show", "busy")[1]))

    # DESIGN.md DEL-04 PERM-11
    def test_interactive_cli_tty_prompts_and_zsh_completions(self) -> None:
        """Interactive TTY prompts (config, delete-records, login parallel) and zsh _skein."""
        # 1. `skein stats --delete-records` requires interactive confirmation (DEL-04).
        MockModel.replies[:] = ["Here."]
        code, _, err = self.home.run("ask", "-n", "five", "Where is five?")
        self.assertEqual(code, 0, err)
        self.assertEqual(self.home.run("rm", "five")[0], 0)
        kept = lambda: json.loads(self.home.run("stats", "-j")[1])["periods"][-1]["usage"]["requests"]
        self.assertEqual(kept(), 1)

        p = self.open_pane(w=100, h=24, shell=True)
        self.assertIsNotNone(p.until(r"\$|#"))
        for ans, left in (("n", 1), ("y", 0)):
            p.type(f"clear; {SKEIN} stats --delete-records")
            p.key("Enter")
            self.assertIsNotNone(p.until_flat("usage records of all deleted threads?"), p.screen())
            p.type(ans)
            p.key("Enter")
            self.assertTrue(wait_for(lambda: kept() == left), p.screen())

        # 2. `skein config` interactive subscription confirmation (PERM-11).
        shutil.rmtree(self.home.conf)
        fake_bin = os.path.join(self.home.dir, "fakebin")
        os.makedirs(fake_bin)
        Path(fake_bin, "claude").write_text("", encoding="utf-8")
        p.type(f"clear; PATH={fake_bin}:$PATH {SKEIN} config")
        p.key("Enter")
        self.assertIsNotNone(p.until("Is extra usage off"), p.screen())
        p.type("n")
        p.key("Enter")
        sonnet = Path(self.home.conf, "routes/sonnet.json")
        self.assertTrue(wait_for(sonnet.exists), p.screen())
        self.assertIn("YYYY-MM-DD", sonnet.read_text(encoding="utf-8"))
        p.type(f"clear; PATH={fake_bin}:$PATH {SKEIN} config")
        p.key("Enter")
        self.assertIsNotNone(p.until("Is extra usage off"), p.screen())
        p.type("y")
        p.key("Enter")
        today = time.strftime("%Y-%m-%d")
        self.assertTrue(
            wait_for(lambda: today in sonnet.read_text(encoding="utf-8")), p.screen()
        )

        # 3. `skein login parallel` guided prompt creates 0600 parallel.key.
        p.type(f"clear; {SKEIN} login parallel")
        p.key("Enter")
        self.assertIsNotNone(p.until(r"Endpoint \[1\]:"), p.screen())
        p.key("Enter")
        self.assertIsNotNone(p.until(r"Mode \[1\]:"), p.screen())
        p.key("Enter")
        self.assertIsNotNone(p.until(r"Price per search"), p.screen())
        p.key("Enter")
        self.assertIsNotNone(p.until("Parallel API key:"), p.screen())
        p.type("sk-parallel-test-key-0123456789")
        p.key("Enter")
        self.assertIsNotNone(p.until(r"Run one test query now\?"), p.screen())
        p.type("n")
        p.key("Enter")
        search_cfg = Path(self.home.conf, "search/parallel.json")
        self.assertTrue(wait_for(search_cfg.exists), p.screen())
        cred = json.loads(search_cfg.read_text(encoding="utf-8"))["credential_file"]
        self.assertEqual(os.stat(cred).st_mode & 0o777, 0o600)

        # 4. Zsh `_skein` completion smoke test when zsh is installed.
        if shutil.which("zsh"):
            self.home.write_json(
                "routes/mock.json",
                {"base_url": self.url, "model": "mock", "billing": "local", "stream": True},
            )
            self.home.write_json(
                "roles/look.json",
                {"model": "mock", "files": "read"},
            )
            MockModel.replies[:] = ["Done."]
            self.assertEqual(self.home.run("ask", "-n", "alpha-thread", "Hello")[0], 0)
            z = self.open_pane(w=100, h=20, shell=True)
            self.assertIsNotNone(z.until(r"\$|#"))
            z.type(f"PATH={BIN_DIR}:$PATH PS1='Z> ' exec zsh -f -i")
            z.key("Enter")
            self.assertIsNotNone(z.until(r"(?m)^Z>"), z.screen())
            z.type(
                f"fpath=({ROOT} $fpath); autoload -Uz compinit; "
                f"compinit -u -d {self.home.dir}/zcompdump; clear"
            )
            z.key("Enter")
            self.assertIsNotNone(z.until(r"(?m)^Z>$"), z.screen())
            for typed, whole in (
                ("skein ref", "refresh"),
                ("skein show alpha-t", "alpha-thread"),
                ("skein role rev", "review"),
            ):
                z.type(typed)
                z.key("Tab")
                expected = typed.rsplit(" ", 1)[0] + " " + whole
                self.assertIsNotNone(z.until(re.escape(expected)), z.screen())
                z.key("C-c")


if __name__ == "__main__":
    unittest.main()
