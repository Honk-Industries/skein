#!/usr/bin/env python3
"""Regression tests for the native COBOL JSON parser (src/json.cob).

The parser is exercised through tests/json_probe.cob, which parses a file and
reports one path (or the root) using the public JSON-* entry points. Expected
results are checked against Python's json module and explicit malformed-input
cases. No external JSON implementation is used by the COBOL parser.
"""

import json
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUILD = ROOT / "build"
PROBE = BUILD / "json_probe"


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
            str(ROOT / "tests/json_probe.cob"),
            str(ROOT / "src/json.cob"),
            str(ROOT / "src/osshim.c"),
        ],
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
    )


class JsonParserTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build_probe()

    @staticmethod
    def canon(out):
        return re.sub(r"[+-]\d{10,}", lambda m: str(int(m.group(0))), out)

    def run_probe(self, text, query=None):
        if isinstance(text, str):
            data = text.encode("utf-8")
        else:
            data = text
        with tempfile.NamedTemporaryFile(delete=False) as f:
            f.write(data)
            path = f.name
        try:
            env = dict(os.environ)
            env["JSON_QUERY"] = query or ""
            out = subprocess.run(
                [str(PROBE), path],
                env=env,
                capture_output=True,
                text=True,
                check=True,
            ).stdout.strip()
        finally:
            os.unlink(path)
        return self.canon(out)

    def string_result(self, text, query=None):
        out = self.run_probe(text, query)
        self.assertTrue(out.startswith("STRING "), out)
        parts = out.split(" ", 2)
        length = int(parts[1])
        raw = bytes.fromhex(parts[2]) if len(parts) > 2 and parts[2] else b""
        self.assertEqual(len(raw), length, out)
        return raw

    def test_scalars(self):
        self.assertEqual(self.run_probe("null"), "NULL")
        self.assertEqual(self.run_probe("true"), "TRUE")
        self.assertEqual(self.run_probe("false"), "FALSE")
        self.assertEqual(self.run_probe("0"), "NUMBER 1 0")
        self.assertEqual(self.run_probe("-0"), "NUMBER 1 0")
        self.assertEqual(self.run_probe("123"), "NUMBER 1 123")
        self.assertEqual(self.run_probe("-456"), "NUMBER 1 -456")
        self.assertEqual(
            self.run_probe("9223372036854775807"),
            "NUMBER 1 9223372036854775807",
        )
        self.assertEqual(self.run_probe("9223372036854775808"), "NUMBER 0 0")
        self.assertEqual(self.run_probe("1.5"), "NUMBER 0 0")
        self.assertEqual(self.run_probe("1e3"), "NUMBER 0 0")
        self.assertEqual(self.run_probe("1.0"), "NUMBER 0 0")

    def test_strings_and_escapes(self):
        cases = {
            '""': b"",
            '"abc"': b"abc",
            '"a\\"b\\\\c\\/d"': b'a"b\\c/d',
            '"\\b\\f\\n\\r\\t"': b"\b\f\n\r\t",
            '"\\u0041"': b"A",
            '"\\u00e9"': "é".encode(),
            '"\\u20ac"': "€".encode(),
            '"\\ud83d\\ude00"': "😀".encode(),
            '"é😀"': "é😀".encode(),
        }
        for text, expected in cases.items():
            with self.subTest(text=text):
                self.assertEqual(self.string_result(text), expected)

    def test_nested_and_paths(self):
        doc = {
            "a": [1, {"b": ["x", "y"]}, True, None],
            "z": {"k": "v"},
        }
        text = json.dumps(doc, ensure_ascii=False)
        self.assertEqual(self.run_probe(text), "OBJECT 2")
        self.assertEqual(self.run_probe(text, "a"), "ARRAY 4")
        self.assertEqual(self.run_probe(text, "a.2"), "OBJECT 1")
        self.assertEqual(self.run_probe(text, "a.2.b"), "ARRAY 2")
        self.assertEqual(self.string_result(text, "a.2.b.2"), b"y")
        self.assertEqual(self.run_probe(text, "a.3"), "TRUE")
        self.assertEqual(self.run_probe(text, "a.4"), "NULL")
        self.assertEqual(self.string_result(text, "z.k"), b"v")

    def test_object_and_array_counts(self):
        self.assertEqual(self.run_probe("{}"), "OBJECT 0")
        self.assertEqual(self.run_probe("[]"), "ARRAY 0")
        self.assertEqual(self.run_probe('{"a":1,"b":2,"c":3}'), "OBJECT 3")
        self.assertEqual(self.run_probe('{"\\u0061":1}'), "OBJECT 1")
        self.assertEqual(self.run_probe("[1,2,3,4,5]"), "ARRAY 5")

    def test_malformed_inputs(self):
        cases = [
            ("", "empty"),
            ("   ", "empty"),
            ("{", "unterminated_object"),
            ('{"a":}', "syntax"),
            ('{"a" 1}', "expected_colon"),
            ('{"a":1,}', "expected_key"),
            ("[1,]", "syntax"),
            ('{"a":1} trailing', "trailing"),
            ('"unterminated', "unterminated_string"),
            ('"bad\\x"', "invalid_escape"),
            ('"bad\\u12"', "invalid_escape"),
            ('"\\ud800"', "invalid_escape"),
            ('"\\ud800\\u0041"', "invalid_escape"),
            ('"\\udc00"', "invalid_escape"),
            ('"raw\ncontrol"', "control_char"),
            ("01", "trailing"),
            ("+1", "syntax"),
            (".5", "syntax"),
            ("1.", "invalid_number"),
            ("1e", "invalid_number"),
            ("truex", "trailing"),
            ("[1 2]", "expected_comma_or_end"),
            ('{"a":1 "b":2}', "expected_comma_or_end"),
        ]
        for text, code in cases:
            with self.subTest(text=text):
                out = self.run_probe(text)
                self.assertTrue(out.startswith("ERR "), out)
                self.assertEqual(out.split()[1], code, out)

    def test_duplicate_keys_rejected(self):
        for text in [
            '{"a":1,"a":2}',
            '{"a":1,"\\u0061":2}',
            '{"x":{"a":1,"a":2}}',
            '[{"a":1,"a":2}]',
        ]:
            with self.subTest(text=text):
                out = self.run_probe(text)
                self.assertTrue(out.startswith("ERR duplicate_key"), out)

    def test_invalid_utf8_rejected(self):
        for data in [
            b'{"a":"\xff"}',
            b'{"a":"\xc0\x80"}',
            b'{"a":"\xed\xa0\x80"}',
            b'{"a":"\xf4\x90\x80\x80"}',
            b'{"a":"\xe2\x28\xa1"}',
        ]:
            with self.subTest(data=data):
                out = self.run_probe(data)
                self.assertTrue(out.startswith("ERR invalid_utf8"), out)

    def test_depth_limit(self):
        ok = "[" * 256 + "]" * 256
        self.assertEqual(self.run_probe(ok), "ARRAY 1")
        bad = "[" * 257 + "]" * 257
        self.assertTrue(self.run_probe(bad).startswith("ERR depth_limit"))

    def test_string_too_long(self):
        text = '"' + ("a" * (1048576 + 1)) + '"'
        out = self.run_probe(text)
        self.assertTrue(out.startswith("ERR string_too_long"), out)

    def test_source_resource_limit(self):
        data = b" " * (4194304 + 1) + b"null"
        out = self.run_probe(data)
        self.assertEqual(out, "ERR resource_limit 0")

    def test_differential_valid_corpus(self):
        corpus = [
            {"a": [1, 2, {"b": None}], "c": {"d": [True, False]}},
            [{"k": "v"}, [], {}, [""], 0, -1],
            {"unicode": "é😀€", "escaped": 'q"\\\n\t'},
        ]
        for doc in corpus:
            text = json.dumps(doc, ensure_ascii=False)
            with self.subTest(doc=doc):
                self.assertEqual(self.run_probe(text), "OBJECT 2" if isinstance(doc, dict) else "ARRAY 6")


if __name__ == "__main__":
    unittest.main()
