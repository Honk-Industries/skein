#!/usr/bin/env python3
"""Differential tests for lead-side role settings assembly (ROLE-SETTINGS)."""

import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUILD = ROOT / "build"
PROBE = BUILD / "role_settings_probe"
DIFF_DIR = ROOT / "diff"
DIFF = DIFF_DIR / "target/debug/skein-cobol-diff"


def build():
    BUILD.mkdir(exist_ok=True)
    subprocess.run(
        [
            "cobc", "-x", "-fixed", "-Wcolumn-overflow", "-o", str(PROBE),
            str(ROOT / "tests/role_settings_probe.cob"),
            str(ROOT / "src/role_settings.cob"),
            str(ROOT / "src/role.cob"),
            str(ROOT / "src/config.cob"),
            str(ROOT / "src/json.cob"),
            str(ROOT / "src/osshim.c"),
            str(ROOT / "src/role_prompts.c"),
        ],
        check=True, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
    )
    subprocess.run(
        ["cargo", "build", "--offline"], cwd=DIFF_DIR,
        check=True, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
    )


class Fixture:
    def __init__(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="skein-cobol-settings-"))
        self.config = self.tmp / "config"
        self.roles = self.config / "roles"
        self.routes = self.config / "routes"
        self.here = self.tmp / "here"
        self.roles.mkdir(parents=True)
        self.routes.mkdir(parents=True)
        self.here.mkdir(parents=True)

    def write(self, path, text):
        path = Path(path)
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text)
        return path

    def role(self, name, obj=None, md=None):
        if obj is not None:
            self.write(self.roles / f"{name}.json",
                       obj if isinstance(obj, str) else json.dumps(obj))
        if md is not None:
            self.write(self.roles / f"{name}.md", md)

    def route(self, name, **overrides):
        obj = {
            "base_url": "http://127.0.0.1:9/v1",
            "model": "mock",
            "billing": "local",
        }
        obj.update(overrides)
        self.write(self.routes / f"{name}.json", json.dumps(obj))
        return obj

    def dir(self, rel):
        path = self.here / rel
        path.mkdir(parents=True, exist_ok=True)
        return path

    def close(self):
        shutil.rmtree(self.tmp, ignore_errors=True)


class RoleSettingsTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build()

    def setUp(self):
        self.fx = Fixture()
        self.addCleanup(self.fx.close)

    def run_probe(self, role, route=""):
        env = dict(os.environ)
        env.update({
            "HOME": str(self.fx.tmp),
            "ROLE_SETTINGS_CONFIG": str(self.fx.config),
            "ROLE_SETTINGS_ROLE": role,
            "ROLE_SETTINGS_ROUTE": route,
            "ROLE_SETTINGS_HERE": str(self.fx.here),
        })
        p = subprocess.run([str(PROBE)], env=env, capture_output=True,
                           text=True)
        self.assertEqual(p.returncode, 0, p.stderr)
        lines = p.stdout.splitlines()
        self.assertTrue(lines, p.stdout)
        if lines[0].startswith("OK"):
            value = json.loads("\n".join(lines[1:])) if len(lines) > 1 else {}
            return {"ok": True, "value": value}
        self.assertTrue(lines[0].startswith("ERR "), p.stdout)
        return {"ok": False, "error": lines[0][4:]}

    def run_rust(self, role, route=""):
        env = dict(os.environ, HOME=str(self.fx.tmp))
        p = subprocess.run(
            [str(DIFF), "role-settings", str(self.fx.config), role,
             route, str(self.fx.here)],
            env=env, capture_output=True, text=True,
        )
        self.assertEqual(p.returncode, 0, p.stderr)
        return json.loads(p.stdout)

    def both(self, role, route=""):
        c = self.run_probe(role, route)
        r = self.run_rust(role, route)
        self.assertTrue(r["ok"], r)
        self.assertTrue(c["ok"], c)
        self.assertEqual(c["value"], r["config"],
                         f"role={role} route={route}\ncobol={c['value']}\n"
                         f"rust={r['config']}")
        return c["value"]

    def assert_error(self, role, route="", exact=None, contains=None):
        c = self.run_probe(role, route)
        r = self.run_rust(role, route)
        self.assertFalse(r["ok"], r)
        self.assertFalse(c["ok"], c)
        if exact is not None:
            self.assertEqual(r["error"], exact, r)
            self.assertEqual(c["error"], exact, c)
        if contains is not None:
            self.assertIn(contains, r["error"])
            self.assertIn(contains, c["error"])
        return c, r

    def test_local_role_with_view_limits_stop_and_offers(self):
        work = self.fx.dir("work")
        self.fx.route("local")
        self.fx.route("other")
        self.fx.route("paid", billing="metered")
        self.fx.role("lead", {
            "routes": ["local", "other", "paid"],
            "preferred_model": "other",
            "view": {"read": [".", str(work)], "write": [str(work)]},
            "limits": {"max_requests": 12, "max_tool_calls": 7,
                       "max_wall_seconds": 90, "max_subagent_requests": 9,
                       "max_searches": 4, "max_subagent_concurrency": 3},
            "stop": {"warn_usd": "0.50", "stop_usd": "2.00"},
            "delegation": "balanced",
            "system_prompt": "Lead prompt.",
        })
        out = self.both("lead")
        self.assertEqual(out["route_name"], "other")
        self.assertEqual(out["system_prompt"], "Lead prompt.")
        self.assertEqual(out["view"]["read"], [str(self.fx.here), str(work)])
        self.assertEqual(out["view"]["write"], [str(work)])
        self.assertEqual(out["view_keys"], [])
        self.assertEqual(out["limits"]["max_requests"], 12)
        self.assertIsNone(out["stop"])
        self.assertEqual(out["delegation"], "balanced")
        self.assertEqual(out["route"]["reasoning_effort"], None)
        self.assertEqual([o["route"] for o in out["subagents"]],
                         ["local", "other", "paid"])
        # Unpriced metered route is offered with "metered".
        paid = [o for o in out["subagents"] if o["route"] == "paid"][0]
        self.assertEqual(paid["words"], "mock; metered")

    def test_explicit_route_and_effort_application(self):
        self.fx.route("local", efforts=["low", "high"])
        self.fx.route("fast", efforts=["low", "high"])
        self.fx.role("lead", {
            "routes": ["local", "fast"],
            "effort": "high",
            "view": {"read": ["."]},
            "stop": None,
        })
        out = self.both("lead", "fast")
        self.assertEqual(out["route_name"], "fast")
        self.assertEqual(out["route"]["reasoning_effort"], "high")
        self.assertIsNone(out["stop"])
        self.assertEqual(out["subagents"][0]["words"],
                         "mock; local; effort low/high")

    def test_specialist_offer_and_intersection(self):
        a = self.fx.dir("a")
        a_sub = self.fx.dir("a/sub")
        b = self.fx.dir("b")
        bc = self.fx.dir("b/c")
        self.fx.route("local")
        self.fx.role("lead", {
            "routes": ["local"],
            "delegate_roles": ["builder", "reviewer"],
            "auto_delegate": True,
            "view": {"read": [str(a), str(bc)],
                     "write": [str(a), str(bc)],
                     "timeout_seconds": 90,
                     "max_output_bytes": 5000},
            "limits": {"max_requests": 10, "max_tool_calls": 8,
                       "max_wall_seconds": 100,
                       "max_subagent_concurrency": 4},
        })
        self.fx.role("builder", {
            "routes": ["local"],
            "about": "Builds things.",
            "view": {"read": [str(a_sub), str(b)],
                     "write": [str(a_sub), str(b)],
                     "timeout_seconds": 30,
                     "max_output_bytes": 1000},
            "limits": {"max_requests": 6, "max_tool_calls": 5,
                       "max_wall_seconds": 50,
                       "max_subagent_concurrency": 2},
        })
        self.fx.role("reviewer", {
            "routes": ["local"],
            "system_prompt": "Reviews code. Extra.",
            "view": {"read": [str(a_sub)], "write": []},
        })
        out = self.both("lead")
        self.assertEqual([s["role"] for s in out["specialists"]],
                         ["builder", "reviewer"])
        builder = out["specialists"][0]
        self.assertEqual(builder["routes"], ["local"])
        self.assertEqual(builder["preferred_route"], "local")
        self.assertTrue(builder["can_read"])
        self.assertTrue(builder["can_write"])
        self.assertEqual(builder["max_requests"], 6)
        self.assertEqual(builder["max_tool_calls"], 5)
        self.assertEqual(builder["max_wall_seconds"], 50)
        self.assertEqual(builder["max_concurrency"], 2)
        self.assertIn("Builds things.", builder["summary"])
        self.assertIn("authority: read/write (single-writer)",
                      builder["summary"])
        reviewer = out["specialists"][1]
        self.assertFalse(reviewer["can_write"])
        self.assertIn("authority: read-only", reviewer["summary"])
        self.assertIn("Reviews code.", reviewer["summary"])

    def test_project_role_opt_in_and_denial(self):
        work = self.fx.dir("work")
        self.fx.write(self.fx.tmp / ".git" / "HEAD", "ref: refs/heads/main\n")
        self.fx.route("local")
        self.fx.role("lead", {
            "routes": ["local"],
            "delegate_roles": ["helper"],
            "auto_delegate": True,
            "view": {"read": [str(work)], "write": [str(work)]},
        })
        self.fx.write(self.fx.tmp / ".skein/roles/helper.json", json.dumps({
            "like": "lead",
            "about": "Project helper.",
        }))
        out = self.both("lead")
        self.assertEqual(out["specialists"], [])
        # Explicit project-scoped opt-in enables the project specialist.
        self.fx.role("lead", {
            "routes": ["local"],
            "delegate_roles": ["helper"],
            "auto_delegate": True,
            "allow_project_roles": [f"{self.fx.tmp.resolve()}:helper"],
            "view": {"read": [str(work)], "write": [str(work)]},
        })
        out = self.both("lead")
        self.assertEqual([s["role"] for s in out["specialists"]], ["helper"])
        self.assertTrue(out["specialists"][0]["summary"].startswith("“"))

    def test_denied_delegation_and_malformed_roles(self):
        self.fx.route("local")
        self.fx.role("badpref", {"routes": ["local"],
                                 "preferred_model": "other"})
        self.assert_error(
            "badpref",
            exact='role "badpref": "preferred_model" names "other", '
                  'which is not one of its routes')
        self.fx.role("baddelegate", {"routes": ["local"],
                                     "delegate_roles": ["Bad_Role"]})
        c, r = self.assert_error("baddelegate")
        self.assertIn('role "baddelegate": delegate_roles "Bad_Role"',
                      r["error"])
        self.assertIn('use only lowercase letters, digits and hyphens',
                      r["error"])
        self.fx.role("badallow", {
            "routes": ["local"], "delegate_roles": ["helper"],
            "allow_project_roles": ["relative:helper"]})
        self.assert_error(
            "badallow",
            exact='role "badallow": allow_project_roles entry '
                  '"relative:helper" must begin with an absolute project '
                  'directory path')
        self.fx.role("badallow2", {
            "routes": ["local"], "delegate_roles": ["helper"],
            "allow_project_roles": ["/tmp:other"]})
        self.assert_error(
            "badallow2",
            exact='role "badallow2": "allow_project_roles" contains '
                  '"/tmp:other", whose role "other" is not in '
                  '"delegate_roles"')
        self.fx.role("badsubs", {
            "routes": ["local"], "subagents": ["other"]})
        self.assert_error(
            "badsubs",
            exact='role "badsubs": "subagents" contains "other", '
                  'which is not one of its routes')
        self.fx.role("noroutes", {"routes": [], "view": {"read": ["."]}})
        self.assert_error(
            "noroutes",
            exact='role "noroutes" doesn\'t name any routes')

    def test_route_errors_and_suggestion(self):
        self.fx.route("local")
        self.fx.route("luna")
        self.fx.role("lead", {"routes": ["local", "luna"],
                              "view": {"read": ["."]}})
        self.assert_error(
            "lead", "lune",
            exact='role "lead" doesn\'t allow route "lune"; allowed '
                  'routes: local, luna; did you mean "luna"?')
        self.fx.role("missing", {"routes": ["gone"],
                                 "view": {"read": ["."]}})
        self.assert_error(
            "missing",
            exact='there is no route "gone": no file '
                  '~/config/routes/gone.json')

    def test_view_bounds_and_keys_scan(self):
        self.fx.route("local")
        self.fx.role("badtime", {"routes": ["local"],
                                 "view": {"read": ["."],
                                          "timeout_seconds": 0}})
        self.assert_error(
            "badtime",
            exact='route "local": view.timeout_seconds out of bounds '
                  '(1..=600): 0')
        self.fx.role("badwrite", {
            "routes": ["local"],
            "view": {"read": [str(self.fx.here)],
                     "write": [str(self.fx.tmp / "other")]}})
        self.fx.dir("other")
        self.assert_error(
            "badwrite",
            exact=f'route "local": view.write contains "'
                  f'{self.fx.tmp / "other"}", which is not inside a '
                  f'directory listed in view.read')
        # view_keys scans all route files, including ones not used.
        self.fx.write(self.fx.routes / "extra.json", json.dumps({
            "base_url": "http://127.0.0.1:9/v1", "model": "mock",
            "billing": "local", "credential_file": "/tmp/secret.key"}))
        self.fx.role("lead", {"routes": ["local"], "view": {"read": ["."]}})
        out = self.both("lead")
        self.assertEqual(out["view_keys"], ["/tmp/secret.key"])
        # A malformed route file fails the key scan closed.
        self.fx.write(self.fx.routes / "broken.json", "{bad")
        c = self.run_probe("lead")
        self.assertFalse(c["ok"])
        self.assertIn("can't determine which files contain keys",
                      c["error"])

    def test_unsupported_features_fail_closed(self):
        self.fx.route("local")
        self.fx.role("webby", {"routes": ["local"], "web": True,
                               "view": {"read": ["."]}})
        c, r = self.run_probe("webby"), self.run_rust("webby")
        self.assertFalse(c["ok"])
        self.assertIn("not_ported", c["error"])
        self.assertTrue(r["ok"])
        self.fx.route("priced", billing="metered", price={
            "input_usd": "0.01", "output_usd": "0.02",
            "checked_on": "2026-01-01"})
        self.fx.role("lead", {"routes": ["local", "priced"],
                              "view": {"read": ["."]}})
        c = self.run_probe("lead")
        self.assertFalse(c["ok"])
        self.assertIn("not_ported: price formatting", c["error"])

    def test_review_regressions_keys_and_loopback(self):
        work = self.fx.dir("work")
        self.fx.route("local")
        # Search credential files are scanned when the search directory exists.
        self.fx.write(self.fx.config / "search" / "s.json", json.dumps({
            "credential_file": "/tmp/search.key"}))
        self.fx.write(self.fx.routes / "extra.JSON", json.dumps({
            "base_url": "http://127.0.0.1:9/v1", "model": "mock",
            "billing": "local", "credential_file": "/tmp/upper.key"}))
        self.fx.role("lead", {"routes": ["local"], "view": {"read": ["."]}})
        out = self.both("lead")
        self.assertEqual(out["view_keys"],
                         ["/tmp/upper.key", "/tmp/search.key"])
        # Overlong credential_file fails closed.
        self.fx.write(self.fx.routes / "extra.JSON", json.dumps({
            "base_url": "http://127.0.0.1:9/v1", "model": "mock",
            "billing": "local", "credential_file": "/" + "x" * 5000}))
        c = self.run_probe("lead")
        self.assertFalse(c["ok"])
        self.assertIn("can't determine which files contain keys",
                      c["error"])
        # Uppercase LOCALHOST, explicit port 9 and [::1] are loopback.
        for url in ["http://LOCALHOST:9/v1", "http://127.0.0.1:9/v1",
                    "http://[::1]/v1"]:
            self.fx.write(self.fx.routes / "extra.JSON", json.dumps({
                "base_url": "http://127.0.0.1:9/v1", "model": "mock",
                "billing": "local"}))
            self.fx.route("metered", base_url=url, billing="metered")
            self.fx.role("m", {"routes": ["metered"], "stop": {
                "warn_usd": "1.00", "stop_usd": "2.00"},
                "view": {"read": ["."]}})
            out = self.both("m")
            self.assertIsNone(out["stop"], url)
        # Empty port is not loopback; stop remains for a metered route.
        self.fx.write(self.fx.routes / "extra.json", json.dumps({
            "base_url": "https://127.0.0.1/v1", "model": "mock",
            "billing": "metered", "credential_file": str(self.fx.tmp)}))
        self.fx.route("metered", base_url="https://127.0.0.1:/v1",
                      billing="metered",
                      credential_file=str(self.fx.tmp))
        self.fx.role("m", {"routes": ["metered"], "subagents": [],
                           "stop": {
            "warn_usd": "1.00", "stop_usd": "2.00"},
            "view": {"read": ["."]}})
        out = self.both("m")
        self.assertEqual(out["stop"], {"warn_usd": "1.00",
                                       "stop_usd": "2.00"})

    def test_review_regressions_limits_bounds(self):
        self.fx.route("local")
        cases = [
            ({"max_requests": 0}, "limits.max_requests out of bounds "
             "(1..=200): 0"),
            ({"max_requests": 201}, "limits.max_requests out of bounds "
             "(1..=200): 201"),
            ({"max_tool_calls": 0}, "limits.max_tool_calls out of bounds "
             "(1..=500): 0"),
            ({"max_wall_seconds": 0}, "limits.max_wall_seconds out of "
             "bounds (1..=28800): 0"),
            ({"max_subagent_requests": 501}, "limits.max_subagent_requests "
             "out of bounds (0..=500): 501"),
            ({"max_searches": 501}, "limits.max_searches out of bounds "
             "(0..=500): 501"),
            ({"max_subagent_concurrency": 0},
             "limits.max_subagent_concurrency out of bounds (1..=8): 0"),
            ({"max_subagent_concurrency": 9},
             "limits.max_subagent_concurrency out of bounds (1..=8): 9"),
        ]
        for limits, message in cases:
            with self.subTest(limits=limits):
                self.fx.role("lead", {"routes": ["local"], "limits": limits,
                                      "view": {"read": ["."]}})
                self.assert_error("lead", exact=f'route "local": {message}')

    def test_review_regressions_offer_exclusion_and_buffer_limits(self):
        work = self.fx.dir("work")
        self.fx.route("local")
        self.fx.route("paid", base_url="https://example.com/v1",
                      billing="metered",
                      credential_file=str(self.fx.tmp / "missing.key"))
        self.fx.role("lead", {"routes": ["local", "paid"],
                              "view": {"read": [str(work)]}})
        out = self.both("lead")
        self.assertEqual([o["route"] for o in out["subagents"]], ["local"])
        self.assertEqual(out["excluded_subagent_routes"], [])
        # Overlong specialist prompt fails closed instead of overflowing.
        self.fx.role("lead", {"routes": ["local"],
                              "delegate_roles": ["spec"],
                              "view": {"read": [str(work)]}})
        self.fx.role("spec", {"routes": ["local"],
                              "system_prompt": "x" * 9000,
                              "view": {"read": [str(work)]}})
        c = self.run_probe("lead")
        self.assertFalse(c["ok"])
        self.assertIn("resource_limit: specialist purpose too large",
                      c["error"])

    def test_review_regressions_summary_overflow_fails_closed(self):
        work = self.fx.dir("work")
        names = [f"r{i:02d}-" + "a" * 35 for i in range(15)]
        for name in names:
            self.fx.route(name, model="m" * 512)
        self.fx.role("lead", {
            "routes": names,
            "delegate_roles": ["spec"],
            "auto_delegate": True,
            "view": {"read": [str(work)]},
        })
        self.fx.role("spec", {
            "routes": names,
            "view": {"read": [str(work)]},
        })
        c = self.run_probe("lead")
        self.assertFalse(c["ok"])
        self.assertIn("resource_limit: specialist summary too large",
                      c["error"])


if __name__ == "__main__":
    unittest.main()
