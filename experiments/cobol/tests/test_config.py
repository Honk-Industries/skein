#!/usr/bin/env python3
"""Differential tests for strict configuration validation (src/config.cob).

Rust `skein::config::SkeinConfig::parse_strict_json` is the behavioral
authority. Cases cover route, view, limits, stop, authority, price, request
safety checks, subscription/Claude Code constraints, and unknown/duplicate
fields.
"""

import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUILD = ROOT / "build"
PROBE = BUILD / "config_probe"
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
            str(ROOT / "tests/config_probe.cob"),
            str(ROOT / "src/config.cob"),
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


def local_route(**overrides):
    r = {"base_url": "http://127.0.0.1:9/v1", "model": "mock", "billing": "local"}
    r.update(overrides)
    return r


def config(route=None, **extra):
    c = {"route": route or local_route()}
    c.update(extra)
    return c


class ConfigTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build()
        cls.tmp = Path(tempfile.mkdtemp(prefix="skein-cobol-config-"))
        cls.cfg = cls.tmp / "config.json"

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.tmp, ignore_errors=True)

    def rust_parse(self, raw, mode="CONFIG"):
        self.cfg.write_text(raw)
        out = subprocess.run(
            [str(DIFF), "config-parse", str(self.cfg)],
            capture_output=True, text=True, check=True,
        ).stdout
        return json.loads(out)

    def cobol_parse(self, raw, mode="CONFIG"):
        self.cfg.write_text(raw)
        env = dict(os.environ, CONFIG_FILE=str(self.cfg), CONFIG_MODE=mode)
        out = subprocess.run(
            [str(PROBE)], env=env, capture_output=True, text=True, check=True
        ).stdout.splitlines()
        if out and out[0] == "OK":
            return {"ok": True, "config": json.loads("\n".join(out[1:]))}
        if out and out[0].startswith("ERR "):
            return {"ok": False, "error": out[0][4:]}
        self.fail(f"unexpected probe output: {out!r}")

    def compare_valid(self, raw, mode="CONFIG"):
        rust_raw = raw if mode == "CONFIG" else json.dumps({"route": json.loads(raw)})
        rust = self.rust_parse(rust_raw, "CONFIG")
        cobol = self.cobol_parse(raw, mode)
        self.assertTrue(rust["ok"], rust)
        self.assertTrue(cobol["ok"], cobol)
        expected = rust["config"] if mode == "CONFIG" else rust["config"]["route"]
        self.assertEqual(cobol["config"], expected, f"rust={rust} cobol={cobol}")

    def compare_invalid(self, raw, expected_error=None, mode="CONFIG"):
        rust = self.rust_parse(raw, mode)
        cobol = self.cobol_parse(raw, mode)
        self.assertFalse(rust["ok"], rust)
        self.assertFalse(cobol["ok"], cobol)
        if expected_error is not None:
            self.assertEqual(rust["error"], expected_error, rust)
            self.assertEqual(cobol["error"], expected_error, cobol)

    def test_minimal_and_rich_valid_configs(self):
        self.compare_valid(json.dumps(config()))
        rich = config(
            route={
                "base_url": "https://example.test/v1",
                "model": "maker/model",
                "billing": "metered",
                "expected_response_model": "maker/model",
                "provider_only": ["Maker"],
                "expected_response_provider": "Maker",
                "credential_file": "/tmp/key",
                "reasoning_effort": "high",
                "efforts": ["low", "high"],
                "service_tier": "flex",
                "max_tokens": 1234,
                "stream": True,
                "disable_provider_cache": True,
                "prompt_cache": True,
                "request": {"temperature": 0.2, "metadata": {"a": 1}},
                "timeout_seconds": 45,
                "context_tokens": 128000,
                "shorten_at": 100000,
                "good_for": "testing",
                "price": {
                    "input_usd": "1.25",
                    "cached_input_usd": "0.25",
                    "cache_write_usd": "1.5",
                    "output_usd": "10",
                    "request_usd": "0.01",
                    "conditional": [
                        {
                            "above_tokens": 200000,
                            "days": ["saturday", "sunday"],
                            "hours": [["00:00", "06:00"]],
                            "input_usd": "0.5",
                        }
                    ],
                    "also": "note",
                    "checked_on": "2026-12-30",
                },
            },
            system_prompt="Answer briefly.",
            authority={"allow_dispatch": False},
            view={"read": ["/tmp", "/var/tmp"], "write": ["/tmp"], "timeout_seconds": 30, "max_output_bytes": 4096},
            limits={"max_requests": 5, "max_tool_calls": 6, "max_wall_seconds": 7, "max_subagent_requests": 8, "max_searches": 9, "max_subagent_concurrency": 2},
            stop={"warn_usd": "1.00", "stop_usd": "5.00"},
        )
        self.compare_valid(json.dumps(rich))
        self.compare_valid(json.dumps(local_route()), mode="ROUTE")

    def test_route_validation_errors(self):
        cases = [
            (config(route=local_route(base_url="")), None),
            (config(route=local_route(base_url="ftp://x")), None),
            (config(route=local_route(model="")), "route.model must be non-empty"),
            (config(route=local_route(billing="free")), None),
            (config(route=local_route(timeout_seconds=0)), "route.timeout_seconds out of bounds (1..=600): 0"),
            (config(route=local_route(timeout_seconds=601)), "route.timeout_seconds out of bounds (1..=600): 601"),
            (config(route=local_route(credential_file="relative")), "route.credential_file must be an absolute path"),
            (config(route=local_route(provider_only=[""])), "a pinned provider or model name must not be blank"),
            (config(route=local_route(base_url="http://127.0.0.1:9/a b")), "route.base_url can contain only a host, a port and a simple path"),
            (config(route=local_route(base_url="http://127.0.0.1:9/../x")), "route.base_url can contain only a host, a port and a simple path"),
            (config(route=local_route(request={"model": "x"})), "route.request.model is set by Skein or has its own setting"),
            (config(route=local_route(request={"tools": []})), "route.request.tools could cause the provider to do more than answer"),
            (config(route=local_route(request={"route": "x"})), "route.request.route could change what is sent or which model answers"),
            (config(route=local_route(request={"provider": "x"})), "route.request.provider must be an object"),
            (config(route=local_route(request={"provider": {"only": ["x"]}})), "route.request.provider.only is set by Skein, from route.provider_only"),
            (config(route=local_route(request={"api_key": "abc"})), None),
            (config(route=local_route(request={"x": "sk-secret"})), None),
            (config(route=local_route(reasoning_effort="high")), "route.reasoning_effort requires route.efforts, the efforts supported by the model"),
            (config(route=local_route(reasoning_effort="high", efforts=["low"])), 'route.reasoning_effort "high" is not listed in route.efforts'),
            (config(route=local_route(efforts=["High"])), 'route.reasoning_effort and route.efforts must be simple words such as "low"'),
            (config(route=local_route(service_tier="flex")), "service_tier requires a metered OpenRouter route with route.provider_only"),
            (config(route=local_route(prompt_cache=True)), "prompt_cache requires an OpenRouter route with route.provider_only"),
            (config(route={"base_url": "https://example.test/v1", "model": "m", "billing": "metered", "credential_file": "/tmp/key", "reasoning_effort": "high", "efforts": ["low"]}), 'route.reasoning_effort "high" is not listed in route.efforts'),
            (config(route={"base_url": "http://127.0.0.1:9/v1", "model": "m", "billing": "metered", "credential_file": "/tmp/key", "service_tier": "bogus", "provider_only": ["p"]}), 'route.service_tier must be default, flex or priority, not "bogus"'),
            (config(route={"base_url": "https://openrouter.ai/api/v1", "model": "m", "billing": "metered", "credential_file": "/tmp/key"}), "an OpenRouter route needs route.provider_only and route.expected_response_provider, or it could be served by anyone"),
            (config(route={"base_url": "https://example.test/v1", "model": "m", "billing": "metered"}), "a metered route requires route.credential_file"),
            (config(route={"base_url": "http://127.0.0.1:9/v1", "model": "m", "billing": "metered", "credits_blocked_on": "2026-01-01"}), "credits_blocked_on applies only to subscription routes"),
        ]
        for cfg, expected in cases:
            with self.subTest(cfg=cfg):
                self.compare_invalid(json.dumps(cfg), expected)

    def test_subscription_and_claude_code_validation(self):
        base = {"base_url": "https://api.openai.com/v1", "model": "gpt-5", "billing": "subscription", "stream": True, "credential_file": "/tmp/key", "credits_blocked_on": "2026-01-01"}
        self.compare_valid(json.dumps(config(route=base)))
        cases = [
            (config(route={**base, "base_url": "https://example.test/v1"}), "a subscription route must use https://api.openai.com/v1"),
            (config(route={**base, "credential_file": None}), "a subscription route requires route.credential_file"),
            (config(route={**base, "credits_blocked_on": None}), "you haven't confirmed yet that this subscription can't incur additional charges; run skein config"),
            (config(route={**base, "stream": False}), "a subscription route requires route.stream: true"),
            (config(route={**base, "max_tokens": 10}), "route.max_tokens does not apply to a subscription route"),
            (config(route={**base, "service_tier": "flex"}), "route.service_tier does not apply to a subscription route"),
        ]
        claude_base = {"base_url": "https://api.anthropic.com", "model": "claude-sonnet-5-6", "billing": "subscription", "claude_code": "/usr/local/bin/claude", "credits_blocked_on": "2026-01-01", "efforts": ["low", "high"]}
        self.compare_valid(json.dumps(config(route=claude_base)))
        cases += [
            (config(route={**claude_base, "billing": "metered"}), 'a route through claude_code requires billing "subscription" and base_url "https://api.anthropic.com"'),
            (config(route={**claude_base, "claude_code": "relative"}), "route.claude_code must be an absolute path"),
            (config(route={**claude_base, "model": "gpt-5"}), "a route through claude_code requires the full name of a model, such as claude-opus-5-6"),
            (config(route={**claude_base, "credits_blocked_on": "bad"}), "you haven't confirmed yet that extra usage is turned off; run skein config"),
            (config(route={**claude_base, "efforts": ["low", "bogus"]}), 'route.efforts: Claude Code supports low, medium, high, xhigh, max, not "bogus"'),
            (config(route={**claude_base, "credential_file": "/tmp/key"}), "route.credential_file does not apply to a route through claude_code"),
        ]
        for cfg, expected in cases:
            with self.subTest(expected=expected, cfg=cfg):
                self.compare_invalid(json.dumps(cfg), expected)

    def test_view_limits_stop_price_and_config_validation(self):
        cases = [
            (config(view={"read": []}), "view.read must contain at least one absolute path"),
            (config(view={"read": ["relative"]}), "view.read must contain at least one absolute path"),
            (config(view={"read": ["/tmp"], "write": ["/var"]}), 'view.write contains "/var", which is not inside a directory listed in view.read'),
            (config(view={"read": ["/tmp"], "timeout_seconds": 0}), "view.timeout_seconds out of bounds (1..=600): 0"),
            (config(view={"read": ["/tmp"], "max_output_bytes": 10}), "view.max_output_bytes out of bounds (256..=262144): 10"),
            (config(limits={"max_requests": 0}), "limits.max_requests out of bounds (1..=200): 0"),
            (config(limits={"max_tool_calls": 501}), "limits.max_tool_calls out of bounds (1..=500): 501"),
            (config(limits={"max_wall_seconds": 0}), "limits.max_wall_seconds out of bounds (1..=28800): 0"),
            (config(limits={"max_subagent_requests": 501}), "limits.max_subagent_requests out of bounds (0..=500): 501"),
            (config(limits={"max_searches": 501}), "limits.max_searches out of bounds (0..=500): 501"),
            (config(limits={"max_subagent_concurrency": 9}), "limits.max_subagent_concurrency out of bounds (1..=8): 9"),
            (config(route=local_route(context_tokens=0)), "route.context_tokens must be positive"),
            (config(route=local_route(context_tokens=1000, shorten_at=999)), "route.shorten_at must be at least 1000 and at most route.context_tokens"),
            (config(route=local_route(context_tokens=1000, shorten_at=1001)), "route.shorten_at must be at least 1000 and at most route.context_tokens"),
            (config(route=local_route(price={"input_usd": "1", "output_usd": "1", "checked_on": "2026-01-01"})), "route.price requires a metered route"),
            (config(route={"base_url": "https://example.test/v1", "model": "m", "billing": "metered", "credential_file": "/tmp/key", "price": {"input_usd": "-1", "output_usd": "1", "checked_on": "2026-01-01"}}), None),
            (config(route={"base_url": "https://example.test/v1", "model": "m", "billing": "metered", "credential_file": "/tmp/key", "price": {"input_usd": "1", "output_usd": "1", "checked_on": "bad"}}), "route.price.checked_on must be a date (YYYY-MM-DD)"),
            (config(stop={"warn_usd": "5", "stop_usd": "1"}), "stop.stop_usd must be positive and at least as high as stop.warn_usd"),
            (config(stop={"warn_usd": "1", "stop_usd": "5"}), "stop applies only to metered routes; use limits instead"),
            (config(route={"base_url": "https://example.test/v1", "model": "m", "billing": "metered", "credential_file": "/tmp/key"}, stop={"warn_usd": "5", "stop_usd": "1"}), "stop.stop_usd must be positive and at least as high as stop.warn_usd"),
            (config(route={"base_url": "https://example.test/v1", "model": "m", "billing": "metered", "credential_file": "/tmp/key"}, stop={"warn_usd": "1", "stop_usd": "0"}), "stop.stop_usd must be positive and at least as high as stop.warn_usd"),
        ]
        for cfg, expected in cases:
            with self.subTest(expected=expected, cfg=cfg):
                self.compare_invalid(json.dumps(cfg), expected)
        self.compare_valid(json.dumps(config(route={"base_url": "http://127.0.0.1:9/v1", "model": "m", "billing": "metered"})))
        self.compare_valid(json.dumps(config(route={"base_url": "https://example.test/v1", "model": "m", "billing": "metered", "credential_file": "/tmp/key"}, stop={"warn_usd": "1", "stop_usd": "5"})))

    def test_schema_errors(self):
        for raw in [
            "not json",
            json.dumps({}),
            json.dumps({"route": local_route(), "bogus": 1}),
            json.dumps({"route": {**local_route(), "bogus": 1}}),
            json.dumps({"route": local_route(), "limits": {"max_requests": "5"}}),
            json.dumps({"route": local_route(), "limits": {"bogus": 5}}),
            json.dumps({"route": local_route(), "view": {"read": ["/tmp"], "bogus": 1}}),
            json.dumps({"route": local_route(), "authority": {"allow_dispatch": "yes"}}),
            json.dumps({"route": local_route(), "stop": {"bogus": "1"}}),
            json.dumps({"route": {**local_route(), "billing": 5}}),
            json.dumps({"route": local_route(), "limits": {"max_helper_requests": 5}}),
            '{"route":{"base_url":"http://127.0.0.1:9/v1","base_url":"http://127.0.0.1:9/v1","model":"m","billing":"local"}}',
        ]:
            with self.subTest(raw=raw):
                self.compare_invalid(raw)


if __name__ == "__main__":
    unittest.main()
