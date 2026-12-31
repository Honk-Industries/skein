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
import struct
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
    if route.get("tool_choice") is not None:
        body["tool_choice"] = route["tool_choice"]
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
        "-Wno-deprecated-declarations -DSP_TEST_CONNECT",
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


class ThreadedServer(socketserver.ThreadingTCPServer):
    allow_reuse_address = True
    daemon_threads = True


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    seen = []

    def log_message(self, *args):
        pass

    def do_POST(self):
        if Handler.mode == "partial_write":
            try:
                self.connection.setsockopt(
                    socket.SOL_SOCKET,
                    socket.SO_LINGER,
                    struct.pack("ii", 1, 0),
                )
            except OSError:
                pass
            try:
                self.rfile.read(1024)
            except OSError:
                pass
            self.close_connection = True
            self.connection.close()
            return
        n = int(self.headers.get("Content-Length", "0"))
        body = self.rfile.read(n)
        Handler.seen.append((self.path, dict(self.headers), body))
        mode = Handler.mode
        if mode == "json":
            obj = {}
            if Handler.model is not None:
                obj["model"] = Handler.model
            if Handler.provider is not None:
                obj["provider"] = Handler.provider
            if Handler.choices_kind == "normal":
                choice = {
                    "message": {
                        "role": "assistant",
                        "content": Handler.text,
                    }
                }
                if Handler.finish_reason is not None:
                    choice["finish_reason"] = Handler.finish_reason
                obj["choices"] = [choice]
            elif Handler.choices_kind == "empty":
                obj["choices"] = []
            elif Handler.choices_kind == "no_message":
                obj["choices"] = [{}]
            if Handler.usage_present:
                usage = {}
                if Handler.prompt_tokens is not None:
                    usage["prompt_tokens"] = Handler.prompt_tokens
                if Handler.completion_tokens is not None:
                    usage["completion_tokens"] = Handler.completion_tokens
                if Handler.cost is not None:
                    usage["cost"] = Handler.cost
                if Handler.cached is not None:
                    usage["prompt_tokens_details"] = {
                        "cached_tokens": Handler.cached
                    }
                if Handler.reasoning is not None:
                    usage["completion_tokens_details"] = {
                        "reasoning_tokens": Handler.reasoning
                    }
                obj["usage"] = usage
            reply = json.dumps(obj).encode()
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
        elif mode in ("sse", "sse_len", "sse_no_done",
                      "sse_missing_delta", "sse_truncated"):
            if mode == "sse_missing_delta":
                chunks = [
                    b'data: {"model":"mock","choices":[{"finish_reason":"stop"}]}\n\n',
                    b"data: [DONE]\n\n",
                ]
            elif mode == "sse_truncated":
                chunks = [
                    b'data: {"model":"mock","choices":[{"delta":{"content":"hi"},"finish_reason":"length"}]}\n\n',
                    b"data: [DONE]\n\n",
                ]
            else:
                chunks = [
                    b'data: {"model":"mock","choices":[{"delta":{"content":"hel"}}]}\n\n',
                    b'data: {"choices":[{"delta":{"content":"lo"}}]}\n\n',
                    b'data: {"choices":[],"usage":{"prompt_tokens":5,"completion_tokens":7,"cost":"0.000001"}}\n\n',
                    b"data: [DONE]\n\n",
                ]
                if mode == "sse_no_done":
                    chunks = chunks[:-1]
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
            self.send_response(Handler.busy_status)
            if Handler.busy_retry_after is not None:
                self.send_header("Retry-After", str(Handler.busy_retry_after))
            items = (
                Handler.busy_headers.items()
                if isinstance(Handler.busy_headers, dict)
                else Handler.busy_headers
            )
            for key, value in items:
                self.send_header(key, value)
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
        elif mode == "short_body":
            reply = json.dumps(
                {
                    "model": "mock",
                    "provider": "Mock",
                    "choices": [
                        {
                            "message": {
                                "role": "assistant",
                                "content": "hello from mock",
                            }
                        }
                    ],
                    "usage": {"prompt_tokens": 5, "completion_tokens": 7, "cost": "0.000001"},
                }
            ).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(reply) + 8))
            self.send_header("Connection", "close")
            self.end_headers()
            self.wfile.write(reply)
            self.wfile.flush()
        elif mode == "flood":
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Connection", "close")
            self.end_headers()
            chunk = b"x" * 65536
            stop = time.monotonic() + 3.0
            try:
                while time.monotonic() < stop:
                    self.wfile.write(chunk)
                    self.wfile.flush()
                    time.sleep(0.005)
            except (BrokenPipeError, ConnectionResetError, OSError):
                pass
        elif mode == "bad_content_length":
            reply = json.dumps(
                {
                    "model": "mock",
                    "provider": "Mock",
                    "choices": [
                        {
                            "message": {
                                "role": "assistant",
                                "content": "hello from mock",
                            }
                        }
                    ],
                    "usage": {"prompt_tokens": 5, "completion_tokens": 7},
                }
            ).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", "nope")
            self.send_header("Connection", "close")
            self.end_headers()
            self.wfile.write(reply)
            self.wfile.flush()
        elif mode == "internal_space_content_length":
            reply = json.dumps(
                {
                    "model": "mock",
                    "provider": "Mock",
                    "choices": [
                        {
                            "message": {
                                "role": "assistant",
                                "content": "hello from mock",
                            }
                        }
                    ],
                    "usage": {"prompt_tokens": 5, "completion_tokens": 7},
                }
            ).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            n = str(len(reply))
            self.send_header("Content-Length", f"{n[:1]} {n[1:]}")
            self.send_header("Connection", "close")
            self.end_headers()
            self.wfile.write(reply)
            self.wfile.flush()
        elif mode == "slow_drip":
            reply = json.dumps(
                {
                    "model": "mock",
                    "provider": "Mock",
                    "choices": [
                        {
                            "message": {
                                "role": "assistant",
                                "content": "hello from mock",
                            }
                        }
                    ],
                    "usage": {"prompt_tokens": 5, "completion_tokens": 7, "cost": "0.000001"},
                }
            ).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(reply)))
            self.send_header("Connection", "close")
            self.end_headers()
            self.wfile.flush()
            try:
                for byte in reply:
                    self.wfile.write(bytes([byte]))
                    self.wfile.flush()
                    time.sleep(0.05)
            except (BrokenPipeError, ConnectionResetError, OSError):
                pass
        elif mode in ("sse_finish_override", "sse_numeric_finish",
                      "sse_null_finish", "sse_model_conflict",
                      "sse_provider_conflict", "sse_bad_model_type",
                      "sse_bad_provider_type", "sse_usage_ambiguous",
                      "sse_usage_malformed_then_valid"):
            if mode == "sse_finish_override":
                chunks = [
                    b'data: {"model":"mock","choices":[{"delta":{"content":"hi"},"finish_reason":"length"}]}\n\n',
                    b'data: {"choices":[{"delta":{},"finish_reason":"stop"}]}\n\n',
                    b"data: [DONE]\n\n",
                ]
            elif mode == "sse_numeric_finish":
                chunks = [
                    b'data: {"model":"mock","choices":[{"delta":{"content":"hi"},"finish_reason":7}]}\n\n',
                    b"data: [DONE]\n\n",
                ]
            elif mode == "sse_model_conflict":
                chunks = [
                    b'data: {"model":"evil","provider":"Evil","choices":[{"delta":{"content":"hi"}}]}\n\n',
                    b'data: {"model":"mock","provider":"Mock","choices":[{"delta":{"content":"!"}}]}\n\n',
                    b"data: [DONE]\n\n",
                ]
            elif mode == "sse_provider_conflict":
                chunks = [
                    b'data: {"model":"mock","provider":"Evil","choices":[{"delta":{"content":"hi"}}]}\n\n',
                    b'data: {"model":"mock","provider":"Mock","choices":[{"delta":{"content":"!"}}]}\n\n',
                    b"data: [DONE]\n\n",
                ]
            elif mode == "sse_bad_model_type":
                chunks = [
                    b'data: {"model":7,"choices":[{"delta":{"content":"hi"}}]}\n\n',
                    b"data: [DONE]\n\n",
                ]
            elif mode == "sse_bad_provider_type":
                chunks = [
                    b'data: {"provider":[],"choices":[{"delta":{"content":"hi"}}]}\n\n',
                    b"data: [DONE]\n\n",
                ]
            elif mode == "sse_usage_ambiguous":
                chunks = [
                    b'data: {"choices":[],"usage":{"prompt_tokens":5,"completion_tokens":7,"cost":"-0.01"}}\n\n',
                    b'data: {"choices":[],"usage":{"prompt_tokens":5,"completion_tokens":7,"cost":"0.00"}}\n\n',
                    b"data: [DONE]\n\n",
                ]
            elif mode == "sse_usage_malformed_then_valid":
                chunks = [
                    b'data: {"choices":[],"usage":{"prompt_tokens":"bad","completion_tokens":7,"cost":"0.000001"}}\n\n',
                    b'data: {"choices":[],"usage":{"prompt_tokens":5,"completion_tokens":7,"cost":"0.00"}}\n\n',
                    b"data: [DONE]\n\n",
                ]
            else:
                chunks = [
                    b'data: {"model":"mock","choices":[{"delta":{"content":"hi"},"finish_reason":null}]}\n\n',
                    b"data: [DONE]\n\n",
                ]
            body = b"".join(chunks)
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Connection", "close")
            self.end_headers()
            self.wfile.write(body)
            self.wfile.flush()

    model = "mock"
    provider = "Mock"
    text = "hello from mock"
    cost = "0.000001"
    mode = "json"
    choices_kind = "normal"
    finish_reason = None
    cached = None
    reasoning = None
    prompt_tokens = 5
    completion_tokens = 7
    usage_present = True
    busy_status = 429
    busy_retry_after = "2"
    busy_headers = {}


class ProviderTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build()
        cls.server = ThreadedServer(("127.0.0.1", 0), Handler)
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
        Handler.choices_kind = kw.get("choices_kind", "normal")
        Handler.finish_reason = kw.get("finish_reason")
        Handler.cached = kw.get("cached")
        Handler.reasoning = kw.get("reasoning")
        Handler.prompt_tokens = kw.get("prompt_tokens", 5)
        Handler.completion_tokens = kw.get("completion_tokens", 7)
        Handler.usage_present = kw.get("usage_present", True)
        Handler.busy_status = kw.get("busy_status", 429)
        Handler.busy_retry_after = kw.get("busy_retry_after", "2")
        Handler.busy_headers = kw.get("busy_headers", {})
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
        r = self.run_provider("json", cost=".5")
        self.assertEqual(r["billing"]["cost_picos"], 500000000000)
        r = self.run_provider("json", cost="1.")
        self.assertEqual(r["billing"]["cost_picos"], 1000000000000)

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
        self.assertEqual(r["status"], "failed")
        self.assertEqual(r["http_status"], 302)
        self.assertEqual(
            r["billing"],
            {"status": "unknown", "reason": "http_error_302"},
        )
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
        r = self.run_provider("json", model="alias",
                              route_extra={"only_as": "alias"})
        self.assertEqual(r["status"], "completed")
        r = self.run_provider("json", model="mock",
                              route_extra={"only_as": "alias"})
        self.assertEqual(r["status"], "no_reply")
        self.assertIn("model mismatch", r["error"])
        for host in ("openrouter.ai", "api.openrouter.ai"):
            with self.subTest(host=host):
                r = self.run_provider(
                    "json",
                    model="mock-20261231",
                    route_extra={"base_url": f"http://{host}:{self.port}/v1"},
                    env={"SP_TEST_LOOPBACK_HOST": host},
                )
                self.assertEqual(r["status"], "completed")
                r = self.run_provider(
                    "json",
                    model="alias-20261231",
                    route_extra={
                        "base_url": f"http://{host}:{self.port}/v1",
                        "only_as": "alias",
                    },
                    env={"SP_TEST_LOOPBACK_HOST": host},
                )
                self.assertEqual(r["status"], "no_reply")
                self.assertIn("model mismatch", r["error"])
        r = self.run_provider("json", model="mock-20261231")
        self.assertEqual(r["status"], "no_reply")
        self.assertIn("model mismatch", r["error"])
        r = self.run_provider("json", route_extra={"only_from": "mock"})
        self.assertEqual(r["status"], "completed")
        r = self.run_provider("json", provider=None,
                              route_extra={"only_from": "Mock"})
        self.assertEqual(r["status"], "no_reply")
        self.assertIn("identity mismatch", r["error"])

    def test_busy_error_timeout_invalid(self):
        r = self.run_provider("busy")
        self.assertEqual((r["status"], r["http_status"], r["again_in"]), ("busy", 429, 2))
        self.assertEqual(
            r["billing"],
            {"status": "unknown", "reason": "http_error_429"},
        )
        r = self.run_provider("error")
        self.assertEqual((r["status"], r["http_status"]), ("failed", 500))
        self.assertEqual(
            r["billing"],
            {"status": "unknown", "reason": "http_error_500"},
        )
        r = self.run_provider("invalid")
        self.assertEqual(r["status"], "no_reply")
        began = time.monotonic()
        r = self.run_provider("slow", timeout_ms=200)
        self.assertLess(time.monotonic() - began, 2.0)
        self.assertEqual(r["status"], "no_reply")
        self.assertEqual(
            r["billing"],
            {"status": "unknown", "reason": "http_transport_error"},
        )
        self.assertIn("response read failed", r["error"])

    def test_busy_billing_refused_cost_by_route_and_status(self):
        for billing in ("local", "metered"):
            for status in (429, 503):
                with self.subTest(billing=billing, status=status):
                    r = self.run_provider(
                        "busy",
                        busy_status=status,
                        busy_retry_after="2",
                        route_extra={"billing": billing},
                    )
                    self.assertEqual(r["status"], "busy")
                    self.assertEqual(r["http_status"], status)
                    self.assertEqual(r["again_in"], 2)
                    self.assertEqual(
                        r["billing"],
                        {"status": "unknown", "reason": f"http_error_{status}"},
                    )
        env = {"SP_TEST_LOOPBACK_HOST": "openrouter.ai"}
        route_extra = {
            "base_url": f"http://openrouter.ai:{self.port}/v1",
            "billing": "metered",
        }
        r = self.run_provider(
            "busy",
            busy_status=503,
            busy_retry_after="2",
            route_extra=route_extra,
            env=env,
        )
        self.assertEqual(
            r["billing"],
            {
                "status": "verified_zero",
                "reason": "openrouter_charges_no_refusal: HTTP 503",
            },
        )
        r = self.run_provider(
            "busy",
            busy_status=429,
            busy_retry_after="2",
            route_extra=route_extra,
            env=env,
        )
        self.assertEqual(
            r["billing"],
            {"status": "unknown", "reason": "http_error_429"},
        )

    def test_http_error_billing_matches_refused_cost(self):
        cases = [
            ("local", 400, "unknown", "http_error_400"),
            ("local", 500, "unknown", "http_error_500"),
            ("metered", 404, "unknown", "http_error_404"),
            ("metered", 429, "unknown", "http_error_429"),
            ("metered", 503, "unknown", "http_error_503"),
        ]
        for billing, status, expected, reason in cases:
            with self.subTest(billing=billing, status=status):
                r = self.run_provider(
                    "busy",
                    busy_status=status,
                    busy_retry_after=None,
                    route_extra={"billing": billing},
                )
                self.assertEqual(r["http_status"], status)
                self.assertEqual(
                    r["billing"],
                    {"status": expected, "reason": reason},
                )
        env = {"SP_TEST_LOOPBACK_HOST": "openrouter.ai"}
        route_extra = {
            "base_url": f"http://openrouter.ai:{self.port}/v1",
            "billing": "metered",
        }
        for status in (400, 404, 408, 429, 500, 503):
            with self.subTest(route="openrouter", status=status):
                r = self.run_provider(
                    "busy",
                    busy_status=status,
                    busy_retry_after=None,
                    route_extra=route_extra,
                    env=env,
                )
                if status == 503 or (
                    400 <= status < 500 and status not in (408, 429)
                ):
                    expected = {
                        "status": "verified_zero",
                        "reason": (
                            "openrouter_charges_no_refusal: "
                            f"HTTP {status}"
                        ),
                    }
                else:
                    expected = {
                        "status": "unknown",
                        "reason": f"http_error_{status}",
                    }
                self.assertEqual(r["billing"], expected)

    def test_repeated_retry_after_uses_first_header(self):
        r = self.run_provider(
            "busy",
            busy_retry_after=None,
            busy_headers=[
                ("Retry-After", "garbage"),
                ("Retry-After", "1"),
            ],
        )
        self.assertEqual(r["status"], "busy")
        self.assertNotIn("again_in", r)
        r = self.run_provider(
            "busy",
            busy_retry_after=None,
            busy_headers=[
                ("Retry-After", "61"),
                ("Retry-After", "1"),
            ],
        )
        self.assertEqual(r["status"], "busy")
        self.assertEqual(r["again_in"], 61)
        r = self.run_provider(
            "busy",
            busy_retry_after=None,
            busy_headers=[
                ("Retry-After", "1"),
                ("Retry-After", "garbage"),
            ],
        )
        self.assertEqual(r["status"], "busy")
        self.assertEqual(r["again_in"], 1)
        r = self.run_provider(
            "busy",
            busy_retry_after="2",
            busy_headers=[
                ("X-Should-Retry", "true"),
                ("X-Should-Retry", "false"),
            ],
        )
        self.assertEqual(r["status"], "busy")
        self.assertNotIn("again_in", r)

    def test_busy_retry_header_policy(self):
        for retry_after, expected in (
            ("1", 1),
            ("2", 2),
            ("61", 61),
            ("1.2", 2),
            ("0.2", 1),
            ("0", 1),
            (None, 0),
        ):
            with self.subTest(retry_after=retry_after):
                r = self.run_provider(
                    "busy", busy_retry_after=retry_after
                )
                self.assertEqual(r["status"], "busy")
                self.assertEqual(r["again_in"], expected)
        for kwargs in (
            {"busy_headers": {"X-Should-Retry": "false"}},
            {"busy_headers": {"x-should-retry": "FALSE"}},
            {"busy_headers": {"X-Should-Retry": " false "}},
            {"busy_retry_after": "soon"},
            {"busy_retry_after": "-1"},
            {"busy_retry_after": "Wed, 21 Oct 2015 07:28:00 GMT"},
            {"busy_retry_after": ""},
            {"busy_retry_after": "1e2"},
            {"busy_retry_after": "."},
        ):
            with self.subTest(kwargs=kwargs):
                r = self.run_provider("busy", **kwargs)
                self.assertEqual(r["status"], "busy")
                self.assertNotIn("again_in", r)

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

    def run_probe(self, profile, env=None):
        path = BUILD / "probe_profile.json"
        path.write_text(canonical_json(profile))
        run_env = dict(os.environ)
        if env:
            run_env.update(env)
        out = subprocess.run(
            [str(PROBE), str(path)],
            capture_output=True,
            check=True,
            timeout=10,
            env=run_env,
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
            {
                "route": {
                    "base_url": f"http://127.0.0.1:{self.port}/v1",
                    "model": "mock",
                    "billing": "local",
                    "stream": True,
                    "tool_choice": "none",
                },
                "messages": rich_messages,
                "tools": tools,
                "timeout_ms": 3000,
            },
        ]
        for index, profile in enumerate(profiles):
            with self.subTest(index=index, stream=profile["route"]["stream"]):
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
        self.assertEqual(reply["status"], "failed")
        self.assertEqual(reply["http_status"], 302)
        self.assertEqual(
            reply["billing"],
            {"status": "unknown", "reason": "http_error_302"},
        )
        self.assertIn("redirect refused", reply["error"])

    def test_missing_model_and_malformed_choices(self):
        r = self.run_provider("json", model=None)
        self.assertEqual(r["status"], "no_reply")
        self.assertIn("provider model mismatch", r["error"])
        for kind in ("missing", "empty", "no_message"):
            with self.subTest(kind=kind):
                r = self.run_provider("json", choices_kind=kind)
                self.assertEqual(r["status"], "no_reply")
                self.assertIn("missing assistant message", r["error"])

    def test_sse_requires_done_and_choice_delta(self):
        r = self.run_provider("sse_no_done", stream=True)
        self.assertEqual(r["status"], "no_reply")
        self.assertIn("the response ended prematurely", r["error"])
        r = self.run_provider("sse_missing_delta", stream=True)
        self.assertEqual(r["status"], "no_reply")
        self.assertIn("missing assistant message", r["error"])

    def test_sse_finish_reason_preservation_and_type(self):
        r = self.run_provider("sse_finish_override", stream=True)
        self.assertEqual(r["status"], "failed")
        self.assertEqual(r["error"], "the response was truncated: length")
        r = self.run_provider("sse_numeric_finish", stream=True)
        self.assertNotEqual(r["status"], "completed")
        self.assertIn("finish_reason", r["error"])
        r = self.run_provider("json", finish_reason=7)
        self.assertNotEqual(r["status"], "completed")
        self.assertIn("finish_reason", r["error"])
        r = self.run_provider("sse_null_finish", stream=True)
        self.assertEqual(r["status"], "completed")

    def test_short_content_length_rejected(self):
        r = self.run_provider("short_body")
        self.assertEqual(r["status"], "no_reply")
        self.assertIn("the response ended prematurely", r["error"])

    def test_streaming_read_uses_absolute_deadline(self):
        began = time.monotonic()
        r = self.run_provider("slow_drip", timeout_ms=300)
        elapsed = time.monotonic() - began
        self.assertEqual(r["status"], "no_reply")
        self.assertIn("response read failed", r["error"])
        self.assertEqual(
            r["billing"],
            {"status": "unknown", "reason": "http_transport_error"},
        )
        self.assertGreaterEqual(elapsed, 0.2)
        self.assertLess(elapsed, 1.5)

    def test_flooding_response_hits_absolute_deadline(self):
        began = time.monotonic()
        r = self.run_provider("flood", timeout_ms=40)
        elapsed = time.monotonic() - began
        self.assertEqual(r["status"], "no_reply")
        self.assertIn("response read failed", r["error"])
        self.assertGreaterEqual(elapsed, 0.02)
        self.assertLess(elapsed, 0.25)

    def test_sse_chunks_cannot_change_model_or_provider(self):
        r = self.run_provider(
            "sse_model_conflict",
            stream=True,
            route_extra={"only_from": "Mock"},
        )
        self.assertEqual(r["status"], "no_reply")
        self.assertIn("conflicting response model", r["error"])
        r = self.run_provider(
            "sse_provider_conflict",
            stream=True,
            route_extra={"only_from": "Mock"},
        )
        self.assertEqual(r["status"], "no_reply")
        self.assertIn("conflicting response provider", r["error"])
        for mode, what in (
            ("sse_bad_model_type", "model"),
            ("sse_bad_provider_type", "provider"),
        ):
            with self.subTest(mode=mode):
                r = self.run_provider(mode, stream=True)
                self.assertEqual(r["status"], "no_reply")
                self.assertIn(f"invalid reply: {what} is not text", r["error"])

    def test_sse_repeated_usage_is_ambiguous(self):
        for mode in ("sse_usage_ambiguous", "sse_usage_malformed_then_valid"):
            with self.subTest(mode=mode):
                r = self.run_provider(mode, stream=True)
                self.assertEqual(r["status"], "no_reply")
                self.assertIn("ambiguous usage", r["error"])

    def test_malformed_cost_dot_is_unknown(self):
        for cost in (".", "+", ""):
            with self.subTest(cost=cost):
                r = self.run_provider("json", cost=cost)
                self.assertEqual(
                    r["billing"],
                    {
                        "status": "unknown",
                        "reason": "malformed_or_negative_usage_cost",
                    },
                )

    def test_malformed_content_length_rejected(self):
        for mode in ("bad_content_length", "internal_space_content_length"):
            with self.subTest(mode=mode):
                r = self.run_provider(mode)
                self.assertEqual(r["status"], "no_reply")
                self.assertIn("malformed Content-Length", r["error"])

    def test_empty_answer_and_truncated_finish_reason(self):
        r = self.run_provider("json", text="  \n\t ")
        self.assertEqual(r["status"], "failed")
        self.assertEqual(r["error"], "the response was empty")
        r = self.run_provider("json", finish_reason="length")
        self.assertEqual(r["status"], "failed")
        self.assertEqual(r["error"], "the response was truncated: length")
        r = self.run_provider("json", finish_reason="stop")
        self.assertEqual(r["status"], "completed")
        r = self.run_provider("sse_truncated", stream=True)
        self.assertEqual(r["status"], "failed")
        self.assertEqual(r["error"], "the response was truncated: length")

    def test_billing_reasons_for_cost_and_zero_cost(self):
        local_zero = self.run_provider("json", cost="0.00")
        self.assertEqual(
            local_zero["billing"],
            {"status": "verified_zero", "reason": "local_route_zero_cost"},
        )
        local_no_cost = self.run_provider("json", cost=None)
        self.assertEqual(
            local_no_cost["billing"],
            {"status": "verified_zero", "reason": "local_route"},
        )
        local_bad_cost = self.run_provider("json", cost="-0.01")
        self.assertEqual(
            local_bad_cost["billing"],
            {
                "status": "unknown",
                "reason": "malformed_or_negative_usage_cost",
            },
        )
        sub_no_cost = self.run_provider(
            "json", cost=None, route_extra={"billing": "subscription"}
        )
        self.assertEqual(sub_no_cost["billing"]["status"], "not_metered")
        self.assertEqual(sub_no_cost["billing"]["reason"], "subscription_route")
        sub_zero = self.run_provider(
            "json", cost="0.00", route_extra={"billing": "subscription"}
        )
        self.assertEqual(sub_zero["billing"]["status"], "not_metered")
        metered_no_cost = self.run_provider(
            "json", cost=None, route_extra={"billing": "metered"}
        )
        self.assertEqual(
            metered_no_cost["billing"],
            {"status": "unknown", "reason": "missing_usage_cost"},
        )
        metered_bad = self.run_provider(
            "json", cost="-0.01", route_extra={"billing": "metered"}
        )
        self.assertEqual(
            metered_bad["billing"],
            {
                "status": "unknown",
                "reason": "malformed_or_negative_usage_cost",
            },
        )
        metered_zero_tokens = self.run_provider(
            "json",
            cost="0.00",
            prompt_tokens=0,
            completion_tokens=0,
            route_extra={"billing": "metered"},
        )
        self.assertEqual(
            metered_zero_tokens["billing"],
            {"status": "verified_zero", "reason": "zero_tokens_zero_cost"},
        )
        metered_zero_reasoning = self.run_provider(
            "json",
            cost="0.00",
            prompt_tokens=0,
            completion_tokens=0,
            reasoning=1,
            route_extra={"billing": "metered"},
        )
        self.assertEqual(
            metered_zero_reasoning["billing"]["status"], "unknown"
        )
        self.assertEqual(
            metered_zero_reasoning["billing"]["reason"],
            "zero_cost_on_paid_route_with_nonzero_tokens",
        )
        metered_nonzero = self.run_provider(
            "json", cost="0.00", route_extra={"billing": "metered"}
        )
        self.assertEqual(
            metered_nonzero["billing"],
            {
                "status": "unknown",
                "reason": "zero_cost_on_paid_route_with_nonzero_tokens",
            },
        )
        metered_missing_tokens = self.run_provider(
            "json",
            cost="0.00",
            prompt_tokens=None,
            route_extra={"billing": "metered"},
        )
        self.assertEqual(
            metered_missing_tokens["billing"],
            {
                "status": "unknown",
                "reason": "unverified_zero_token_counts",
            },
        )
        metered_cached_gt_prompt = self.run_provider(
            "json",
            cost="0.00",
            prompt_tokens=0,
            completion_tokens=0,
            cached=5,
            route_extra={"billing": "metered"},
        )
        self.assertEqual(
            metered_cached_gt_prompt["billing"],
            {
                "status": "unknown",
                "reason": "unverified_zero_token_counts",
            },
        )
        metered_cache_hit = self.run_provider(
            "json",
            cost="0.00",
            prompt_tokens=5,
            completion_tokens=0,
            cached=5,
            route_extra={"billing": "metered"},
        )
        self.assertEqual(
            metered_cache_hit["billing"],
            {
                "status": "verified_zero",
                "reason": "verified_100pct_free_cache_hit",
            },
        )
        metered_bad_cached = self.run_provider(
            "json",
            cost="0.00",
            prompt_tokens=5,
            completion_tokens=0,
            cached="bad",
            route_extra={"billing": "metered"},
        )
        self.assertEqual(
            metered_bad_cached["billing"],
            {
                "status": "unknown",
                "reason": "unverified_zero_token_counts",
            },
        )

    def test_sub_pico_and_overflow_costs_are_unknown(self):
        for cost in (
            "0.0000000000001",
            "0.00000000000001",
            "-0.01",
            "not-a-number",
            "999999999999999999999999999999999999999",
        ):
            with self.subTest(cost=cost):
                r = self.run_provider(
                    "json", cost=cost, route_extra={"billing": "metered"}
                )
                self.assertEqual(
                    r["billing"],
                    {
                        "status": "unknown",
                        "reason": "malformed_or_negative_usage_cost",
                    },
                )
        r = self.run_provider(
            "json",
            cost="0.0000000000000",
            route_extra={"billing": "metered"},
        )
        self.assertEqual(
            r["billing"],
            {
                "status": "unknown",
                "reason": "zero_cost_on_paid_route_with_nonzero_tokens",
            },
        )

    def test_cached_and_reasoning_tokens_emitted(self):
        r = self.run_provider("json", cached=3, reasoning=2)
        self.assertEqual(r["cached_tokens"], 3)
        self.assertEqual(r["reasoning_tokens"], 2)
        r = self.run_provider("json")
        self.assertNotIn("cached_tokens", r)
        self.assertNotIn("reasoning_tokens", r)

    def test_connection_failure_is_not_sent_verified_zero(self):
        sock = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        sock.bind(("127.0.0.1", 0))
        closed_port = sock.getsockname()[1]
        sock.close()
        r = self.run_provider(
            "json",
            route_extra={"base_url": f"http://127.0.0.1:{closed_port}/v1"},
        )
        self.assertEqual(r["status"], "not_sent")
        self.assertIsNone(r["http_status"])
        self.assertEqual(
            r["billing"], {"status": "verified_zero", "reason": "not_sent"}
        )
        self.assertIn("connection failed", r["error"])

    def test_partial_write_is_no_reply_unknown_billing(self):
        content = "x" * 3_000_000
        profile = {
            "route": {
                "base_url": f"http://127.0.0.1:{self.port}/v1",
                "model": "mock",
                "billing": "local",
                "stream": False,
            },
            "messages": [{"role": "user", "content": content}],
            "timeout_ms": 3000,
        }
        Handler.mode = "partial_write"
        path = BUILD / "profile.json"
        path.write_text(json.dumps(profile))
        out = subprocess.run(
            [str(PROVIDER), str(path)],
            capture_output=True,
            text=True,
            check=True,
            timeout=15,
        ).stdout.strip()
        r = json.loads(out)
        self.assertEqual(r["status"], "no_reply")
        self.assertIsNone(r["http_status"])
        self.assertEqual(
            r["billing"],
            {"status": "unknown", "reason": "http_transport_error"},
        )
        self.assertIn("request write failed", r["error"])

    def test_large_body_dry_run_and_request(self):
        content = "x" * 1_100_000
        profile = {
            "route": {
                "base_url": f"http://127.0.0.1:{self.port}/v1",
                "model": "mock",
                "billing": "local",
                "stream": False,
            },
            "messages": [{"role": "user", "content": content}],
            "dry_run": True,
            "timeout_ms": 3000,
        }
        data = self.run_probe(profile)
        self.assertEqual(int(data["ERRLEN"]), 0)
        self.assertEqual(len(data["REQBODY"]), len(expected_body(profile)))
        self.assertGreater(len(data["REQBODY"]), 1048576)
        profile["dry_run"] = False
        Handler.mode = "json"
        Handler.seen = []
        Handler.model = "mock"
        Handler.provider = "Mock"
        Handler.text = "hello from mock"
        Handler.cost = "0.000001"
        Handler.choices_kind = "normal"
        Handler.finish_reason = None
        Handler.cached = None
        Handler.reasoning = None
        Handler.prompt_tokens = 5
        Handler.completion_tokens = 7
        Handler.usage_present = True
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
        self.assertEqual(Handler.seen[0][2], expected_body(profile))

    def test_probe_request_too_large_is_explicit_error(self):
        profile = {
            "route": {
                "base_url": f"http://127.0.0.1:{self.port}/v1",
                "model": "mock",
                "billing": "local",
                "stream": False,
            },
            "messages": [{"role": "user", "content": "hi"}],
            "dry_run": True,
            "timeout_ms": 3000,
        }
        data = self.run_probe(profile, env={"PROBE_REQMAX": "10"})
        self.assertEqual(int(data["REQLEN"]), 0)
        self.assertEqual(data["REQBODY"], b"")
        reply = json.loads(data["OUT"])
        self.assertEqual(reply["status"], "no_reply")
        self.assertIn("resource_limit: request too large", reply["error"])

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
