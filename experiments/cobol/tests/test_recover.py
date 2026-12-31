#!/usr/bin/env python3
"""Differential tests for COBOL journal torn-tail recovery (src/recover.cob).

Rust journal::recover is the behavioral authority. Each case runs on separate
identical copies of a journal through experiments/cobol/diff (linked against
the real skein crate) and tests/recover_probe.cob, comparing the reported
removed byte count, resulting file bytes, and error classification.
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
PROBE = BUILD / "recover_probe"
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
            str(ROOT / "tests/recover_probe.cob"),
            str(ROOT / "src/recover.cob"),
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


class RecoverTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build()

    def temp_dir(self):
        d = Path(tempfile.mkdtemp(prefix="skein-cobol-recover-"))
        self.addCleanup(lambda: shutil.rmtree(d, ignore_errors=True))
        return d

    def clone(self, src):
        dst = self.temp_dir()
        shutil.copytree(src, dst, dirs_exist_ok=True)
        return dst

    def rust_recover(self, dir_path):
        out = subprocess.run(
            [str(DIFF), "journal-recover", str(dir_path)],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        return json.loads(out)

    def cobol_recover(self, dir_path):
        out = subprocess.run(
            [str(PROBE), str(dir_path)],
            capture_output=True,
            text=True,
            check=True,
        ).stdout.strip()
        if out.startswith("OK "):
            return {"ok": True, "removed": int(out[3:]), "error": None}
        if out.startswith("ERR "):
            return {"ok": False, "removed": 0, "error": out[4:]}
        self.fail(f"unexpected probe output: {out!r}")

    def rust_read(self, dir_path):
        out = subprocess.run(
            [str(DIFF), "journal-read", str(dir_path)],
            capture_output=True,
            text=True,
            check=True,
        ).stdout
        return json.loads(out)

    def assert_clean_read(self, dir_path, count):
        r = self.rust_read(dir_path)
        self.assertTrue(r["ok"], r)
        self.assertEqual(r["tail"], {"kind": "clean"}, r)
        self.assertEqual(len(r["records"]), count, r)
        return r

    def make_basic(self):
        d = self.temp_dir()
        subprocess.run(
            [str(DIFF), "make-basic", str(d)],
            check=True,
            stdout=subprocess.DEVNULL,
        )
        return d

    def test_clean_journal(self):
        d = self.make_basic()
        rdir = self.clone(d)
        cdir = self.clone(d)
        before = (d / "journal.hlog").read_bytes()
        rr = self.rust_recover(rdir)
        cc = self.cobol_recover(cdir)
        self.assertEqual(rr, {"ok": True, "removed": 0, "error": None})
        self.assertEqual(cc, rr)
        self.assertEqual((rdir / "journal.hlog").read_bytes(), before)
        self.assertEqual((cdir / "journal.hlog").read_bytes(), before)
        self.assert_clean_read(rdir, 5)
        self.assert_clean_read(cdir, 5)

    def test_torn_tail_truncation(self):
        d = self.make_basic()
        data = (d / "journal.hlog").read_bytes()
        last_start = data.rfind(b"HJNL2 ")
        self.assertGreater(last_start, 0)
        expected = data[:last_start]
        torn = data[:-5]
        (d / "journal.hlog").write_bytes(torn)
        rdir = self.clone(d)
        cdir = self.clone(d)
        rr = self.rust_recover(rdir)
        cc = self.cobol_recover(cdir)
        self.assertTrue(rr["ok"], rr)
        self.assertEqual(rr["removed"], len(torn) - last_start)
        self.assertEqual(cc, rr)
        self.assertEqual((rdir / "journal.hlog").read_bytes(), expected)
        self.assertEqual((cdir / "journal.hlog").read_bytes(), expected)
        self.assert_clean_read(rdir, 4)
        self.assert_clean_read(cdir, 4)

    def test_torn_tail_partial_header(self):
        d = self.make_basic()
        data = (d / "journal.hlog").read_bytes()
        partial = b"HJNL2 6 10 "
        (d / "journal.hlog").write_bytes(data + partial)
        rdir = self.clone(d)
        cdir = self.clone(d)
        rr = self.rust_recover(rdir)
        cc = self.cobol_recover(cdir)
        self.assertTrue(rr["ok"], rr)
        self.assertEqual(rr["removed"], len(partial))
        self.assertEqual(cc, rr)
        self.assertEqual((rdir / "journal.hlog").read_bytes(), data)
        self.assertEqual((cdir / "journal.hlog").read_bytes(), data)
        self.assert_clean_read(rdir, 5)
        self.assert_clean_read(cdir, 5)

    def test_malformed_partial_header_after_sequence_refused(self):
        d = self.make_basic()
        data = (d / "journal.hlog").read_bytes()
        bad = b"HJNL2 6 not-a-header"
        (d / "journal.hlog").write_bytes(data + bad)
        rdir = self.clone(d)
        cdir = self.clone(d)
        rr = self.rust_recover(rdir)
        cc = self.cobol_recover(cdir)
        self.assertFalse(rr["ok"], rr)
        self.assertFalse(cc["ok"], cc)
        self.assertTrue(rr["error"].startswith("refused_corruption:"), rr)
        self.assertTrue(cc["error"].startswith("refused_corruption:"), cc)
        self.assertEqual((rdir / "journal.hlog").read_bytes(), data + bad)
        self.assertEqual((cdir / "journal.hlog").read_bytes(), data + bad)

    def test_hard_linked_journal_refused(self):
        d = self.make_basic()
        data = (d / "journal.hlog").read_bytes()
        torn = data[:-5]
        (d / "journal.hlog").write_bytes(torn)
        rdir = self.clone(d)
        cdir = self.clone(d)
        for base in (rdir, cdir):
            os.link(base / "journal.hlog", base / "journal-other.hlog")
        rr = self.rust_recover(rdir)
        cc = self.cobol_recover(cdir)
        self.assertFalse(rr["ok"], rr)
        self.assertFalse(cc["ok"], cc)
        self.assertIn("hard links", rr["error"])
        self.assertEqual((rdir / "journal.hlog").read_bytes(), torn)
        self.assertEqual((cdir / "journal.hlog").read_bytes(), torn)
        self.assertEqual((rdir / "journal-other.hlog").read_bytes(), torn)
        self.assertEqual((cdir / "journal-other.hlog").read_bytes(), torn)

    def test_hard_linked_or_symlinked_writer_lock_refused(self):
        for kind in ("hardlink", "symlink"):
            with self.subTest(kind=kind):
                d = self.make_basic()
                before = (d / "journal.hlog").read_bytes()
                rdir = self.clone(d)
                cdir = self.clone(d)
                for base in (rdir, cdir):
                    target = base / "lock-target"
                    target.write_text("lock")
                    lock = base / "writer.lock"
                    if lock.exists() or lock.is_symlink():
                        lock.unlink()
                    if kind == "hardlink":
                        os.link(target, lock)
                    else:
                        os.symlink(target, lock)
                rr = self.rust_recover(rdir)
                cc = self.cobol_recover(cdir)
                self.assertFalse(rr["ok"], rr)
                self.assertFalse(cc["ok"], cc)
                self.assertEqual((rdir / "journal.hlog").read_bytes(), before)
                self.assertEqual((cdir / "journal.hlog").read_bytes(), before)
                self.assertEqual((rdir / "lock-target").read_text(), "lock")
                self.assertEqual((cdir / "lock-target").read_text(), "lock")

    def test_corrupt_tail_refused(self):
        d = self.make_basic()
        data = bytearray((d / "journal.hlog").read_bytes())
        start = data.rfind(b"HJNL2 ")
        self.assertGreaterEqual(start, 0)
        payload = data.index(b"\n", start) + 1
        data[payload] ^= 1
        corrupt = bytes(data)
        (d / "journal.hlog").write_bytes(corrupt)
        tail = self.rust_read(d)
        self.assertEqual(tail["tail"]["kind"], "corrupt", tail)
        rdir = self.clone(d)
        cdir = self.clone(d)
        rr = self.rust_recover(rdir)
        cc = self.cobol_recover(cdir)
        self.assertFalse(rr["ok"], rr)
        self.assertFalse(cc["ok"], cc)
        self.assertEqual(rr["removed"], 0)
        self.assertEqual(cc["removed"], 0)
        self.assertTrue(rr["error"].startswith("refused_corruption:"), rr)
        self.assertTrue(cc["error"].startswith("refused_corruption:"), cc)
        self.assertEqual((rdir / "journal.hlog").read_bytes(), corrupt)
        self.assertEqual((cdir / "journal.hlog").read_bytes(), corrupt)

    def test_missing_journal(self):
        for make in ("empty_dir", "journal_is_dir", "missing_dir"):
            with self.subTest(case=make):
                if make == "empty_dir":
                    d = self.temp_dir()
                elif make == "journal_is_dir":
                    d = self.temp_dir()
                    (d / "journal.hlog").mkdir()
                else:
                    d = self.temp_dir() / "absent"
                rdir = self.clone(d) if d.exists() else d
                cdir = self.clone(d) if d.exists() else d
                rr = self.rust_recover(rdir)
                cc = self.cobol_recover(cdir)
                self.assertFalse(rr["ok"], rr)
                self.assertFalse(cc["ok"], cc)
                self.assertEqual(rr["error"], f"no journal.hlog in {rdir}")
                self.assertEqual(cc["error"], f"no journal.hlog in {cdir}")

    def test_v1_thread_refused(self):
        d = self.make_basic()
        (d / "thread.hlog").write_bytes(b"HLOG1 old\n")
        before = (d / "journal.hlog").read_bytes()
        rr = self.rust_recover(d)
        cc = self.cobol_recover(d)
        expected = "this thread uses an old format that is read-only"
        self.assertEqual(rr, {"ok": False, "removed": 0, "error": expected})
        self.assertEqual(cc, rr)
        self.assertEqual((d / "journal.hlog").read_bytes(), before)

    def test_writer_lock_contention(self):
        d = self.make_basic()
        before = (d / "journal.hlog").read_bytes()
        for kind in ("flock", "lockf"):
            rdir = self.clone(d)
            cdir = self.clone(d)
            with self.subTest(kind=kind), open(rdir / "writer.lock", "a+") as rf, open(
                cdir / "writer.lock", "a+"
            ) as cf:
                if kind == "flock":
                    fcntl.flock(rf.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
                    fcntl.flock(cf.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
                else:
                    fcntl.lockf(rf.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
                    fcntl.lockf(cf.fileno(), fcntl.LOCK_EX | fcntl.LOCK_NB)
                try:
                    rr = self.rust_recover(rdir)
                    cc = self.cobol_recover(cdir)
                finally:
                    if kind == "flock":
                        fcntl.flock(rf.fileno(), fcntl.LOCK_UN)
                        fcntl.flock(cf.fileno(), fcntl.LOCK_UN)
                    else:
                        fcntl.lockf(rf.fileno(), fcntl.LOCK_UN)
                        fcntl.lockf(cf.fileno(), fcntl.LOCK_UN)
            self.assertFalse(rr["ok"], rr)
            self.assertFalse(cc["ok"], cc)
            self.assertIn("writer_locked", rr["error"])
            self.assertIn("writer_locked", cc["error"])
            self.assertEqual(cc["error"], rr["error"])
            self.assertEqual((rdir / "journal.hlog").read_bytes(), before)
            self.assertEqual((cdir / "journal.hlog").read_bytes(), before)
            rr = self.rust_recover(rdir)
            cc = self.cobol_recover(cdir)
            self.assertEqual(rr, {"ok": True, "removed": 0, "error": None})
            self.assertEqual(cc, rr)

    def test_torn_tail_after_blob_record(self):
        d = self.temp_dir()
        subprocess.run(
            [str(DIFF), "make-blob", str(d)],
            check=True,
            stdout=subprocess.DEVNULL,
        )
        spec_dir = self.temp_dir()
        spec = spec_dir / "records.json"
        spec.write_text(
            json.dumps(
                [
                    {
                        "kind": "say",
                        "text": "after blob",
                        "by": "owner",
                        "piped": None,
                        "pictures": [],
                        "note": None,
                        "with": [],
                        "offers": [],
                        "after": None,
                    }
                ]
            )
        )
        subprocess.run(
            [str(DIFF), "make-records", str(d), str(spec)],
            check=True,
            stdout=subprocess.DEVNULL,
        )
        before_clean = self.assert_clean_read(d, 3)
        blob_before = {
            p.name: p.read_bytes() for p in (d / "blobs").iterdir()
        }
        data = (d / "journal.hlog").read_bytes()
        last_start = data.rfind(b"HJNL2 ")
        self.assertGreater(last_start, 0)
        expected = data[:last_start]
        torn = data[:-3]
        (d / "journal.hlog").write_bytes(torn)
        rdir = self.clone(d)
        cdir = self.clone(d)
        rr = self.rust_recover(rdir)
        cc = self.cobol_recover(cdir)
        self.assertTrue(rr["ok"], rr)
        self.assertEqual(rr["removed"], len(torn) - last_start)
        self.assertEqual(cc, rr)
        self.assertEqual((rdir / "journal.hlog").read_bytes(), expected)
        self.assertEqual((cdir / "journal.hlog").read_bytes(), expected)
        r = self.assert_clean_read(rdir, 2)
        self.assert_clean_read(cdir, 2)
        self.assertEqual(r["records"][1]["text"], "x" * 40000)
        self.assertEqual(r["records"][1], before_clean["records"][1])
        blob_after = {
            p.name: p.read_bytes() for p in (cdir / "blobs").iterdir()
        }
        self.assertEqual(blob_after, blob_before)


if __name__ == "__main__":
    unittest.main()
