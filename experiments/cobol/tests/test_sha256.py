#!/usr/bin/env python3
"""Verification of the native COBOL SHA-256 implementation.

Published vectors: NIST FIPS PUB 180-4, Secure Hash Standard, and the NIST
Computer Security Resource Center "Example Values of Cryptographic Hash
Functions" (empty message, "abc", 448-bit and 896-bit messages).

Differential checks: Python hashlib (OpenSSL-backed) and the OpenSSL command
line tool. Block-padding boundaries (55/56/57/63/64/65/119/120/127/128/129)
are exercised explicitly.
"""

import hashlib
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUILD = ROOT / "build"
PROBE = BUILD / "sha_probe"

PUBLISHED = {
    b"": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
    b"abc": "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
    b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq":
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
    b"abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmno"
    b"ijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu":
        "cf5b16a778af8380036ce59e7b0492370b249b11e8f07a51afac45037afee9d1",
    b"The quick brown fox jumps over the lazy dog":
        "d7a8fbb307d7809469ca9abcb0082e4f8d5651e46d3cdb762d02d0bf37c9e592",
}


def build_probe():
    BUILD.mkdir(exist_ok=True)
    subprocess.run(
        [
            "cobc",
            "-x",
            "-fixed",
            "-Wcolumn-overflow",
            "-o",
            str(PROBE),
            str(ROOT / "tests/sha_probe.cob"),
            str(ROOT / "src/sha256.cob"),
            str(ROOT / "src/osshim.c"),
        ],
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
    )


class Sha256Tests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build_probe()

    def digest(self, data):
        with tempfile.NamedTemporaryFile(delete=False) as f:
            f.write(data)
            path = f.name
        try:
            out = subprocess.run(
                [str(PROBE), path],
                capture_output=True,
                text=True,
                check=True,
                timeout=60,
            ).stdout.strip()
        finally:
            os.unlink(path)
        self.assertEqual(len(out), 64, out)
        return out

    def test_published_vectors(self):
        for data, expected in PUBLISHED.items():
            with self.subTest(data=data[:24]):
                self.assertEqual(self.digest(data), expected)

    def test_block_padding_boundaries(self):
        for n in [1, 55, 56, 57, 63, 64, 65, 119, 120, 127, 128, 129, 255, 256, 1024]:
            data = bytes((i * 7 + 3) % 256 for i in range(n))
            with self.subTest(n=n):
                self.assertEqual(self.digest(data), hashlib.sha256(data).hexdigest())

    def test_differential_openssl(self):
        if not shutil.which("openssl"):
            self.skipTest("openssl not available")
        data = bytes(range(256)) * 3
        with tempfile.NamedTemporaryFile(delete=False) as f:
            f.write(data)
            path = f.name
        try:
            out = subprocess.run(
                ["openssl", "dgst", "-sha256", path],
                capture_output=True,
                text=True,
                check=True,
            ).stdout
            expected = out.strip().split()[-1]
        finally:
            os.unlink(path)
        self.assertEqual(self.digest(data), expected)


if __name__ == "__main__":
    unittest.main()
