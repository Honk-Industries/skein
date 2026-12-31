#!/usr/bin/env python3
"""Protocol tests for the COBOL streaming provider client.

Uses loopback HTTP mocks only. Covers HTTP/1.1 request construction, exact
sorted-key request bodies and Rust differential parity, dry-run request body
exposure, response provider reporting, plain JSON and SSE responses,
Content-Length and chunked transfer decoding, usage and cost extraction,
redirect refusal, provider/model validation, busy responses, timeout handling,
proxy-env refusal and Authorization headers.
"""

import hashlib
import json
import os
import socket
import socketserver
import subprocess
import threading
import time
import unittest
from http.server import BaseHTTPRequestHandler
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUILD = ROOT / "build"
PROVIDER = BUILD / "provider"
PROBE = BUILD / "provider_call_probe"
DIFF_DIR = ROOT / "diff"
DIFF = DIFF_DIR / "target/debug/skein-cobol-diff"


def canonical_json(value):
    return json.dumps(value, separators=(",", ":"), sort_keys=True)


def expected_body(profile):
    route = profile["route"]
    stream = bool(route.get("stream", False))
    body = {
        "messages": profile["messages"],
        "model": route["model"],
        "stream": stream,
    }
    if route.get("max_tokens") is not None:
        body["max_tokens"] = route["max_tokens"]
    if route.get("effort") is not None:
        body["reasoning_effort"] = route["effort"]
    if stream:
        body["stream_options"] = {"include_usage": True}
    if "tools" in profile:
        body["tools"] = profile["tools"]
    return canonical_json(body).encode()


def build():
    BUILD.mkdir(exist_ok=True)
    common = [
        "cobc",
        "-x",
        "-fixed",
        "-Wcolumn-overflow",
        "-A",
        "-Wno-deprecated-declarations",
        "-Q",
        "-framework Security -framework CoreFoundation",
    ]
    subprocess.run(
        common
        + [
            "-o",
            str(PROVIDER),
            str(ROOT / "src/provider.cob"),
            str(ROOT / "src/json.cob"),
            str(ROOT / "src/netshim.c"),
            str(ROOT / "src/osshim.c"),
        ],
        check=True,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.PIPE,
    )
    subprocess.run(
        common
        + [
            "-o",
            str(PROBE),
            str(ROOT / "tests/provider_call_probe.cob"),
            str(ROOT / "src/provider.cob"),
            str(ROOT / "src/json.cob"),
            str(ROOT / "src/netshim.c"),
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


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    seen = []

    def log_message(self, *args):
        pass

    def do_POST(self):
        n = int(self.headers.get("Content-Length", "0"))
        body = self.rfile.read(n)
        Handler.seen.append((self.path, dict(self.headers), body))
        mode = Handler.mode
        if mode == "json":
            cost = Handler.cost
            reply = json.dumps(
                {
                    "model": Handler.model,
                    "provider": Handler.provider,
                    "choices": [
                        {"message": {"role": "assistant", "content": Handler.text}}
                    ],
                    "usage": {
                        "prompt_tokens": 5,
                        "completion_tokens": 7,
                        "cost": cost,
                    },
                }
            ).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(reply)))
            self.send_header("Connection", "close")
            self.end_headers()
            self.wfile.write(reply)
        elif mode == "tool":
            reply = json.dumps(
                {
                    "model": "mock",
                    "choices": [
                        {
                            "message": {
                                "role": "assistant",
                                "content": None,
                                "tool_calls": [
                                    {
                                        "id": "c1",
                                        "type": "function",
                                        "function": {"name": "exec", "arguments": "{}"},
                                    }
                                ],
                            }
                        }
                    ],
                    "usage": {"prompt_tokens": 1, "completion_tokens": 1},
                }
            ).encode()
            self.send_response(200)
            self.send_header("Content-Length", str(len(reply)))
            self.send_header("Connection", "close")
            self.end_headers()
            self.wfile.write(reply)
        elif mode in ("sse", "sse_len"):
            chunks = [
                b'data: {"model":"mock","choices":[{"delta":{"content":"hel"}}]}\n\n',
                b'data: {"choices":[{"delta":{"content":"lo"}}]}\n\n',
                b'data: {"choices":[],"usage":{"prompt_tokens":5,"completion_tokens":7,"cost":"0.000001"}}\n\n',
                b"data: [DONE]\n\n",
            ]
            body = b"".join(chunks)
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            if mode == "sse":
                self.send_header("Transfer-Encoding", "chunked")
            else:
                self.send_header("Content-Length", str(len(body)))
            self.send_header("Connection", "close")
            self.end_headers()
            if mode == "sse":
                for c in chunks:
                    self.wfile.write(f"{len(c):x}\r\n".encode() + c + b"\r\n")
                    self.wfile.flush()
                self.wfile.write(b"0\r\n\r\n")
            else:
                self.wfile.write(body)
            self.wfile.flush()
        elif mode == "redirect":
            self.send_response(302)
            self.send_header("Location", "/elsewhere")
            self.send_header("Content-Length", "0")
            self.send_header("Connection", "close")
            self.end_headers()
        elif mode == "busy":
            self.send_response(429)
            self.send_header("Retry-After", "2")
            self.send_header("Content-Length", "0")
            self.send_header("Connection", "close")
            self.end_headers()
        elif mode == "error":
            self.send_response(500)
            self.send_header("Content-Length", "0")
            self.send_header("Connection", "close")
            self.end_headers()
        elif mode == "slow":
            time.sleep(1.0)
            self.send_response(200)
            self.send_header("Content-Length", "2")
            self.end_headers()
            self.wfile.write(b"{}")
        elif mode == "invalid":
            reply = b"not json"
            self.send_response(200)
            self.send_header("Content-Length", str(len(reply)))
            self.send_header("Connection", "close")
            self.end_headers()
            self.wfile.write(reply)

    model = "mock"
    provider = "Mock"
    text = "hello from mock"
    cost = "0.000001"
    mode = "json"


class ProviderTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build()
        socketserver.TCPServer.allow_reuse_address = True
        cls.server = socketserver.TCPServer(("127.0.0.1", 0), Handler)
        cls.port = cls.server.server_address[1]
        cls.thread = threading.Thread(target=cls.server.serve_forever, daemon=True)
        cls.thread.start()

    @classmethod
    def tearDownClass(cls):
        cls.server.shutdown()
        cls.server.server_close()

    def run_provider(self, mode, stream=False, route_extra=None, env=None, **kw):
        Handler.mode = mode
        Handler.seen = []
        Handler.model = kw.get("model", "mock")
        Handler.provider = kw.get("provider", "Mock")
        Handler.text = kw.get("text", "hello from mock")
        Handler.cost = kw.get("cost", "0.000001")
        route = {
            "base_url": f"http://127.0.0.1:{self.port}/v1",
            "model": "mock",
            "billing": "local",
            "stream": stream,
        }
        if route_extra:
            route.update(route_extra)
        profile = {
            "route": route,
            "messages": [{"role": "user", "content": "hi"}],
            "timeout_ms": kw.get("timeout_ms", 3000),
        }
        if "api_key" in kw:
            profile["api_key"] = kw["api_key"]
        path = BUILD / "profile.json"
        path.write_text(json.dumps(profile))
        run_env = dict(os.environ)
        if env:
            run_env.update(env)
        out = subprocess.run(
            [str(PROVIDER), str(path)],
            capture_output=True,
            text=True,
            check=True,
            env=run_env,
            timeout=10,
        ).stdout.strip()
        return json.loads(out)

    def test_plain_json_usage_and_cost(self):
        r = self.run_provider("json")
        self.assertEqual(r["status"], "completed")
        self.assertEqual(r["http_status"], 200)
        self.assertEqual(r["response_model"], "mock")
        self.assertEqual(r["response_provider"], "Mock")
        self.assertEqual(r["text"], "hello from mock")
        self.assertEqual(r["prompt_tokens"], 5)
        self.assertEqual(r["completion_tokens"], 7)
        self.assertEqual(r["billing"], {"status": "settled", "cost_picos": 1000000})
        path, headers, body = Handler.seen[0]
        self.assertEqual(path, "/v1/chat/completions")
        sent = json.loads(body)
        self.assertEqual(sent["model"], "mock")
        self.assertEqual(sent["stream"], False)
        self.assertEqual(sent["messages"][0]["content"], "hi")

    def test_cost_decimal_scaling(self):
        r = self.run_provider("json", cost="0.000000000001")
        self.assertEqual(r["billing"]["cost_picos"], 1)
        r = self.run_provider("json", cost="1.5")
        self.assertEqual(r["billing"]["cost_picos"], 1500000000000)

    def test_streaming_chunked_and_content_length(self):
        for mode in ["sse", "sse_len"]:
            with self.subTest(mode=mode):
                r = self.run_provider(mode, stream=True)
                self.assertEqual(r["status"], "completed")
                self.assertEqual(r["text"], "hello")
                self.assertEqual(r["response_model"], "mock")
                self.assertEqual(r["billing"], {"status": "settled", "cost_picos": 1000000})
                path, headers, body = Handler.seen[0]
                sent = json.loads(body)
                self.assertTrue(sent["stream"])
                self.assertEqual(sent["stream_options"], {"include_usage": True})
                self.assertIn("text/event-stream", headers["Accept"])

    def test_redirect_refused_without_following(self):
        r = self.run_provider("redirect")
        self.assertEqual(r["status"], "no_reply")
        self.assertIn("redirect refused", r["error"])
        self.assertEqual(len(Handler.seen), 1)
        self.assertEqual(Handler.seen[0][0], "/v1/chat/completions")

    def test_model_and_provider_validation(self):
        r = self.run_provider("json", model="other")
        self.assertEqual(r["status"], "no_reply")
        self.assertIn("model mismatch", r["error"])
        r = self.run_provider("json", route_extra={"only_from": "Other"})
        self.assertEqual(r["status"], "no_reply")
        self.assertIn("identity mismatch", r["error"])

    def test_busy_error_timeout_invalid(self):
        r = self.run_provider("busy")
        self.assertEqual((r["status"], r["http_status"], r["again_in"]), ("busy", 429, 2))
        r = self.run_provider("error")
        self.assertEqual((r["status"], r["http_status"]), ("failed", 500))
        r = self.run_provider("invalid")
        self.assertEqual(r["status"], "no_reply")
        began = time.monotonic()
        r = self.run_provider("slow", timeout_ms=200)
        self.assertLess(time.monotonic() - began, 2.0)
        self.assertEqual(r["status"], "no_reply")

    def test_tool_calls_and_authorization_and_proxy_env(self):
        r = self.run_provider("tool", api_key="sk-test")
        self.assertEqual(r["status"], "completed")
        self.assertEqual(r["response_provider"], "")
        self.assertEqual(r["tool_calls"][0]["function"]["name"], "exec")
        _, headers, _ = Handler.seen[0]
        self.assertEqual(headers.get("Authorization"), "Bearer sk-test")
        r = self.run_provider(
            "json",
            env={"HTTP_PROXY": "http://127.0.0.1:9", "HTTPS_PROXY": "http://127.0.0.1:9"},
        )
        self.assertEqual(r["status"], "completed")

    def run_probe(self, profile):
        path = BUILD / "probe_profile.json"
        path.write_text(canonical_json(profile))
        out = subprocess.run(
            [str(PROBE), str(path)],
            capture_output=True,
            check=True,
            timeout=10,
        ).stdout
        data = {}
        for line in out.split(b"\n"):
            if line.endswith(b"\r"):
                line = line[:-1]
            if not line:
                continue
            key, sep, value = line.partition(b" ")
            if not sep:
                self.fail(f"unexpected probe line: {line!r}")
            data[key.decode()] = value
        return data

    def test_exact_request_body_bytes_and_rust_parity(self):
        simple_messages = [{"content": "hi", "role": "user"}]
        rich_messages = [
            {"content": "hello", "role": "user"},
            {
                "role": "assistant",
                "tool_calls": [
                    {
                        "function": {
                            "arguments": '{"command":"true"}',
                            "name": "exec",
                        },
                        "id": "c1",
                        "type": "function",
                    }
                ],
            },
            {
                "content": "ok",
                "name": "exec",
                "role": "tool",
                "tool_call_id": "c1",
            },
        ]
        tools = [
            {
                "function": {
                    "description": "Run a command",
                    "name": "exec",
                    "parameters": {
                        "properties": {"command": {"type": "string"}},
                        "required": ["command"],
                        "type": "object",
                    },
                },
                "type": "function",
            }
        ]
        profiles = [
            {
                "route": {
                    "base_url": f"http://127.0.0.1:{self.port}/v1",
                    "model": "mock",
                    "billing": "local",
                    "stream": False,
                },
                "messages": simple_messages,
                "timeout_ms": 3000,
            },
            {
                "route": {
                    "base_url": f"http://127.0.0.1:{self.port}/v1",
                    "model": "mock",
                    "billing": "local",
                    "stream": True,
                    "max_tokens": 321,
                    "effort": "high",
                },
                "messages": rich_messages,
                "tools": tools,
                "timeout_ms": 3000,
            },
        ]
        for profile in profiles:
            with self.subTest(stream=profile["route"]["stream"]):
                Handler.mode = "sse_len" if profile["route"]["stream"] else "json"
                Handler.seen = []
                Handler.model = "mock"
                Handler.provider = "Mock"
                Handler.text = "hello from mock"
                Handler.cost = "0.000001"
                path = BUILD / "profile.json"
                path.write_text(canonical_json(profile))
                out = subprocess.run(
                    [str(PROVIDER), str(path)],
                    capture_output=True,
                    text=True,
                    check=True,
                    timeout=10,
                ).stdout
                self.assertEqual(json.loads(out)["status"], "completed")
                sent = Handler.seen[0][2]
                expected = expected_body(profile)
                self.assertEqual(sent, expected)
                rust = subprocess.run(
                    [str(DIFF), "chat-request", str(path)],
                    capture_output=True,
                    check=True,
                    timeout=10,
                ).stdout
                self.assertEqual(rust, expected)

    def test_probe_dry_run_returns_body_without_http(self):
        Handler.mode = "json"
        Handler.seen = []
        profile = {
            "route": {
                "base_url": f"http://127.0.0.1:{self.port}/v1",
                "model": "mock",
                "billing": "local",
                "stream": False,
            },
            "messages": [{"content": "hi", "role": "user"}],
            "dry_run": True,
            "timeout_ms": 3000,
        }
        data = self.run_probe(profile)
        reqbody = data["REQBODY"]
        self.assertEqual(int(data["REQLEN"]), len(reqbody))
        self.assertEqual(reqbody, expected_body(profile))
        self.assertEqual(int(data["OUTLEN"]), 0)
        self.assertEqual(data["OUT"], b"")
        self.assertEqual(int(data["ERRLEN"]), 0)
        self.assertEqual(data["ERR"], b"")
        self.assertEqual(Handler.seen, [])

    def test_probe_request_body_and_response_provider(self):
        Handler.mode = "json"
        Handler.seen = []
        Handler.model = "mock"
        Handler.provider = "Mock"
        Handler.text = "hello from mock"
        Handler.cost = "0.000001"
        profile = {
            "route": {
                "base_url": f"http://127.0.0.1:{self.port}/v1",
                "model": "mock",
                "billing": "local",
                "stream": False,
            },
            "messages": [{"content": "hi", "role": "user"}],
            "timeout_ms": 3000,
        }
        data = self.run_probe(profile)
        self.assertEqual(len(Handler.seen), 1)
        mock_body = Handler.seen[0][2]
        reqbody = data["REQBODY"]
        expected = expected_body(profile)
        self.assertEqual(int(data["REQLEN"]), len(reqbody))
        self.assertEqual(reqbody, mock_body)
        self.assertEqual(reqbody, expected)
        self.assertEqual(
            hashlib.sha256(reqbody).hexdigest(),
            hashlib.sha256(mock_body).hexdigest(),
        )
        self.assertEqual(
            hashlib.sha256(reqbody).hexdigest(),
            hashlib.sha256(expected).hexdigest(),
        )
        self.assertGreater(int(data["OUTLEN"]), 0)
        reply = json.loads(data["OUT"])
        self.assertEqual(reply["status"], "completed")
        self.assertEqual(reply["response_provider"], "Mock")
        self.assertEqual(data["ERR"], b"")

    def test_probe_failure_clears_request_body_length(self):
        Handler.mode = "redirect"
        Handler.seen = []
        profile = {
            "route": {
                "base_url": f"http://127.0.0.1:{self.port}/v1",
                "model": "mock",
                "billing": "local",
                "stream": False,
            },
            "messages": [{"content": "hi", "role": "user"}],
            "timeout_ms": 3000,
        }
        data = self.run_probe(profile)
        self.assertEqual(len(Handler.seen), 1)
        self.assertEqual(int(data["REQLEN"]), 0)
        self.assertEqual(data["REQBODY"], b"")
        reply = json.loads(data["OUT"])
        self.assertEqual(reply["status"], "no_reply")
        self.assertIn("redirect refused", reply["error"])

    def test_trailing_slash_path(self):
        Handler.mode = "json"
        Handler.seen = []
        profile = {
            "route": {
                "base_url": f"http://127.0.0.1:{self.port}/v1/",
                "model": "mock",
                "billing": "local",
                "stream": False,
            },
            "messages": [{"role": "user", "content": "hi"}],
        }
        path = BUILD / "profile.json"
        path.write_text(json.dumps(profile))
        subprocess.run([str(PROVIDER), str(path)], check=True, capture_output=True)
        self.assertEqual(Handler.seen[0][0], "/v1/chat/completions")


if __name__ == "__main__":
    unittest.main()
