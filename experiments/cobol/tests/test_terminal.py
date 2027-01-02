#!/usr/bin/env python3
"""PTY tests for the COBOL terminal prototype: raw mode, restoration,
sanitized input/transcript rendering and alternate-screen cleanup."""

import fcntl
import os
import pty
import select
import struct
import subprocess
import termios
import time
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BIN = ROOT / "build" / "terminal"


def build():
    (ROOT / "build").mkdir(exist_ok=True)
    subprocess.run(
        [
            "cobc", "-x", "-fixed", "-Wcolumn-overflow", "-o", str(BIN),
            str(ROOT / "src/terminal.cob"), str(ROOT / "src/termshim.c"),
        ],
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
    )


class TerminalTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build()

    def run_pty(self, writes):
        master, slave = pty.openpty()
        fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 24, 80, 0, 0))
        before = termios.tcgetattr(slave)
        proc = subprocess.Popen(
            [str(BIN)], stdin=slave, stdout=slave, stderr=slave, close_fds=True
        )
        out = b""
        try:
            for delay, data in writes:
                time.sleep(delay)
                os.write(master, data)
                end = time.time() + 0.3
                while time.time() < end:
                    r, _, _ = select.select([master], [], [], 0.05)
                    if r:
                        try:
                            out += os.read(master, 8192)
                        except OSError:
                            break
            proc.wait(timeout=3)
            end = time.time() + 0.5
            while time.time() < end:
                r, _, _ = select.select([master], [], [], 0.05)
                if not r:
                    break
                try:
                    chunk = os.read(master, 8192)
                    if not chunk:
                        break
                    out += chunk
                except OSError:
                    break
        finally:
            if proc.poll() is None:
                proc.kill()
            after = termios.tcgetattr(slave)
            os.close(master)
            os.close(slave)
        return proc.returncode, out, before, after

    def test_raw_mode_input_escape_sanitization_and_restore(self):
        rc, out, before, after = self.run_pty(
            [
                (0.15, b"hello\r"),
                (0.15, b"\x1b[31mworld\r"),
                (0.15, b"\x03"),
            ]
        )
        self.assertEqual(rc, 0)
        self.assertIn(b"\x1b[?1049h", out)
        self.assertIn(b"\x1b[?1049l", out)
        self.assertIn(b"Skein COBOL terminal prototype", out)
        self.assertIn(b"skein-cobol> hello", out)
        self.assertIn(b"skein-cobol> world", out)
        self.assertNotIn(b"[31m", out)
        self.assertTrue(before[3] & termios.ICANON)
        self.assertTrue(after[3] & termios.ICANON)
        self.assertTrue(before[3] & termios.ECHO)
        self.assertTrue(after[3] & termios.ECHO)

    def test_ctrl_d_and_clear(self):
        rc, out, _, _ = self.run_pty(
            [(0.15, b"one\r"), (0.15, b"/clear\r"), (0.15, b"\x04")]
        )
        self.assertEqual(rc, 0)
        self.assertIn(b"\x1b[?1049l", out)


if __name__ == "__main__":
    unittest.main()
