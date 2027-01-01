#!/usr/bin/env python3
"""Differential tests for the lead-side delegate tool schema."""

import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUILD = ROOT / "build"
PROBE = BUILD / "delegate_probe"
DIFF_DIR = ROOT / "diff"
DIFF = DIFF_DIR / "target/debug/skein-cobol-diff"


def build():
    BUILD.mkdir(exist_ok=True)
    subprocess.run(
        [
            "cobc", "-x", "-fixed", "-Wcolumn-overflow", "-o", str(PROBE),
            str(ROOT / "tests/delegate_probe.cob"),
            str(ROOT / "src/lead_policy.cob"),
            str(ROOT / "src/role_settings.cob"),
            str(ROOT / "src/role.cob"),
            str(ROOT / "src/config.cob"),
            str(ROOT / "src/json.cob"),
            str(ROOT / "src/osshim.c"),
            str(ROOT / "src/role_prompts.c"),
            str(ROOT / "src/delegate_prompts.c"),
        ],
        check=True, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE,
    )
    subprocess.run(
        [
            "cobc", "-x", "-fixed", "-Wcolumn-overflow", "-o",
            str(BUILD / "delegate_prepare_probe"),
            str(ROOT / "tests/delegate_prepare_probe.cob"),
            str(ROOT / "src/delegate_prepare.cob"),
            str(ROOT / "src/role_settings.cob"),
            str(ROOT / "src/result.cob"),
            str(ROOT / "src/journal.cob"),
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
        self.tmp = Path(tempfile.mkdtemp(prefix="skein-cobol-delegate-"))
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

    def role(self, name, obj):
        self.write(self.roles / f"{name}.json", json.dumps(obj))

    def route(self, name, **overrides):
        obj = {
            "base_url": "http://127.0.0.1:9/v1",
            "model": "mock",
            "billing": "local",
        }
        obj.update(overrides)
        self.write(self.routes / f"{name}.json", json.dumps(obj))

    def dir(self, rel):
        path = self.here / rel
        path.mkdir(parents=True, exist_ok=True)
        return path

    def close(self):
        shutil.rmtree(self.tmp, ignore_errors=True)


class DelegateSchemaTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build()

    def setUp(self):
        self.fx = Fixture()
        self.addCleanup(self.fx.close)

    def both(self, role, route=""):
        env = dict(os.environ)
        env.update({
            "HOME": str(self.fx.tmp),
            "DELEGATE_CONFIG": str(self.fx.config),
            "DELEGATE_ROLE": role,
            "DELEGATE_ROUTE": route,
            "DELEGATE_HERE": str(self.fx.here),
        })
        p = subprocess.run([str(PROBE)], env=env, capture_output=True,
                           text=True)
        self.assertEqual(p.returncode, 0, p.stderr)
        lines = p.stdout.splitlines()
        self.assertTrue(lines, p.stdout)
        self.assertTrue(lines[0].startswith("OK"), p.stdout)
        cobol = json.loads("\n".join(lines[1:])) if len(lines) > 1 else None
        r = subprocess.run(
            [str(DIFF), "delegate-schema", str(self.fx.config), role,
             route, str(self.fx.here)],
            env=dict(os.environ, HOME=str(self.fx.tmp)),
            capture_output=True, text=True,
        )
        self.assertEqual(r.returncode, 0, r.stderr)
        rust = json.loads(r.stdout)
        self.assertTrue(rust["ok"], rust)
        self.assertEqual(cobol, rust["schema"],
                         f"role={role}\ncobol={cobol}\nrust={rust['schema']}")
        return cobol

    def test_single_offer_no_specialists(self):
        work = self.fx.dir("work")
        self.fx.route("local")
        self.fx.role("lead", {
            "routes": ["local"],
            "view": {"read": [str(work)]},
        })
        schema = self.both("lead")
        self.assertIsNotNone(schema)
        self.assertEqual(schema["type"], "function")
        self.assertEqual(schema["function"]["name"], "delegate")
        item = schema["function"]["parameters"]["properties"]["subagents"][
            "items"]
        self.assertEqual(item["required"], ["name", "task"])
        self.assertNotIn("model", item["required"])
        self.assertNotIn("role", item["properties"])
        self.assertNotIn("changes", item["properties"])

    def test_multiple_offers_effort_and_delegation_style(self):
        work = self.fx.dir("work")
        self.fx.route("local", good_for="fast local")
        self.fx.route("other", efforts=["low", "high"])
        self.fx.role("lead", {
            "routes": ["local", "other"],
            "delegation": "manual",
            "view": {"read": [str(work)]},
        })
        schema = self.both("lead")
        item = schema["function"]["parameters"]["properties"]["subagents"][
            "items"]
        self.assertEqual(item["required"], ["name", "task", "model"])
        desc = schema["function"]["description"]
        self.assertIn("Delegation style: manual.", desc)
        model_desc = item["properties"]["model"]["description"]
        self.assertIn("local: mock; fast local; local", model_desc)
        self.assertIn("other: mock; local; effort low/high", model_desc)
        self.assertEqual(item["properties"]["model"]["enum"],
                         ["local", "other"])

    def test_specialists_writable_and_readonly(self):
        work = self.fx.dir("work")
        self.fx.route("local")
        self.fx.role("lead", {
            "routes": ["local"],
            "delegate_roles": ["builder", "reviewer"],
            "auto_delegate": True,
            "view": {"read": [str(work)], "write": [str(work)]},
        })
        self.fx.role("builder", {
            "routes": ["local"],
            "about": "Builds.",
            "view": {"read": [str(work)], "write": [str(work)]},
        })
        self.fx.role("reviewer", {
            "routes": ["local"],
            "about": "Reviews.",
            "view": {"read": [str(work)]},
        })
        schema = self.both("lead")
        item = schema["function"]["parameters"]["properties"]["subagents"][
            "items"]
        self.assertIn("role", item["properties"])
        self.assertEqual(item["properties"]["role"]["enum"],
                         ["builder", "reviewer"])
        self.assertIn("changes", item["properties"])
        # Model stays optional when specialists exist.
        self.assertEqual(item["required"], ["name", "task"])

    def test_no_subagent_offers_returns_null(self):
        work = self.fx.dir("work")
        self.fx.route("local")
        self.fx.role("lead", {
            "routes": ["local"],
            "subagents": [],
            "view": {"read": [str(work)]},
        })
        self.assertIsNone(self.both("lead"))

    def test_read_only_role_has_no_changes_property(self):
        work = self.fx.dir("work")
        self.fx.route("local")
        self.fx.role("lead", {
            "routes": ["local"],
            "view": {"read": [str(work)]},
        })
        schema = self.both("lead")
        item = schema["function"]["parameters"]["properties"]["subagents"][
            "items"]
        self.assertNotIn("changes", item["properties"])

    def make_lead(self, role, folder, reads, writes, route="local",
                  say="Do the task.", piped=None):
        lead = Path(tempfile.mkdtemp(dir=self.fx.tmp,
                                      prefix=f"lead-{role}-"))
        spec = {
            "dir": str(lead), "role": role, "folder": str(folder),
            "reads": [str(Path(x).resolve()) for x in reads],
            "writes": [str(Path(x).resolve()) for x in writes],
            "route_name": route, "base_url": "http://127.0.0.1:9/v1",
            "model": "mock", "billing": "local", "say": say,
        }
        if piped is not None:
            spec["piped"] = piped
        path = self.fx.tmp / "lead-spec.json"
        path.write_text(json.dumps(spec))
        p = subprocess.run([str(DIFF), "make-lead", str(path)],
                           env=dict(os.environ, HOME=str(self.fx.tmp)),
                           capture_output=True, text=True)
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertTrue(json.loads(p.stdout)["ok"], p.stdout)
        return lead

    def make_subagent(self, lead, name, role, folder, reads, writes,
                      route="local", task="sub task", answer="done"):
        d = lead / "helpers" / name
        d.mkdir(parents=True, exist_ok=True)
        spec = {
            "dir": str(d), "role": role, "folder": str(folder),
            "reads": [str(Path(x).resolve()) for x in reads],
            "writes": [str(Path(x).resolve()) for x in writes],
            "route_name": route, "base_url": "http://127.0.0.1:9/v1",
            "model": "mock", "billing": "local", "task": task,
            "answer": answer,
        }
        path = self.fx.tmp / "sub-spec.json"
        path.write_text(json.dumps(spec))
        p = subprocess.run([str(DIFF), "make-subagent", str(path)],
                           env=dict(os.environ, HOME=str(self.fx.tmp)),
                           capture_output=True, text=True)
        self.assertEqual(p.returncode, 0, p.stderr)
        self.assertTrue(json.loads(p.stdout)["ok"], p.stdout)
        return d

    def prepare_both(self, role, lead, arguments, route="",
                     requests=10, searches=10, left_ms=60000,
                     accept=False, by_user=False):
        spec = {
            "config": str(self.fx.config), "role": role, "route": route,
            "here": str(self.fx.here), "lead": str(lead),
            "requests": requests, "searches": searches,
            "left_ms": left_ms, "accept_unknown_cost": accept,
            "by_user": by_user, "arguments": arguments,
        }
        path = self.fx.tmp / "prepare-spec.json"
        path.write_text(json.dumps(spec))
        env = dict(os.environ, HOME=str(self.fx.tmp))
        c = subprocess.run(
            [str(BUILD / "delegate_prepare_probe"), str(path)],
            env=env, capture_output=True, text=True)
        self.assertEqual(c.returncode, 0, c.stderr)
        lines = c.stdout.splitlines()
        self.assertTrue(lines, c.stdout)
        if lines[0].startswith("OK"):
            cobol = {"ok": True,
                     "jobs": json.loads("\n".join(lines[1:])) if len(lines) > 1 else []}
        else:
            self.assertTrue(lines[0].startswith("ERR "), c.stdout)
            cobol = {"ok": False, "error": lines[0][4:]}
        r = subprocess.run(
            [str(DIFF), "delegate-prepare", str(path)],
            env=env, capture_output=True, text=True)
        self.assertEqual(r.returncode, 0, r.stderr)
        rust = json.loads(r.stdout)
        return cobol, rust

    def both_prepare(self, role, lead, arguments, **kw):
        c, r = self.prepare_both(role, lead, arguments, **kw)
        self.assertTrue(r["ok"], r)
        self.assertTrue(c["ok"], c)
        self.assertEqual(c["jobs"], r["jobs"],
                         f"cobol={c['jobs']}\nrust={r['jobs']}")
        return c["jobs"]

    def assert_prepare_error(self, role, lead, arguments, exact=None,
                             contains=None, **kw):
        c, r = self.prepare_both(role, lead, arguments, **kw)
        self.assertFalse(r["ok"], r)
        self.assertFalse(c["ok"], c)
        if exact is not None:
            self.assertEqual(r["error"], exact, r)
            self.assertEqual(c["error"], exact, c)
        if contains is not None:
            self.assertIn(contains, r["error"])
            self.assertIn(contains, c["error"])
        return c, r

    def test_prepare_single_job_and_model_choice(self):
        work = self.fx.dir("work")
        self.fx.route("local")
        self.fx.route("other")
        self.fx.role("lead", {
            "routes": ["local", "other"],
            "view": {"read": [str(work)]},
        })
        lead = self.make_lead("lead", work, [work], [])
        args = json.dumps({"subagents": [{
            "name": "one", "task": "Read the file", "model": "local"}]})
        jobs = self.both_prepare("lead", lead, args, requests=10)
        self.assertEqual(len(jobs), 1)
        self.assertEqual(jobs[0]["role"], "lead")
        self.assertEqual(jobs[0]["route"], "local")
        self.assertEqual(jobs[0]["requests"], 10)
        self.assertEqual(jobs[0]["seconds"], 60)
        self.assertEqual(jobs[0]["max_concurrency"], 8)
        self.assertIsNone(jobs[0]["tool_calls"])
        # Multiple jobs share the request pool equally.
        args = json.dumps({"subagents": [
            {"name": "a", "task": "A", "model": "local"},
            {"name": "b", "task": "B", "model": "other"}]})
        jobs = self.both_prepare("lead", lead, args, requests=9)
        self.assertEqual([j["requests"] for j in jobs], [4, 4])
        # Lead route used when model omitted and allowed.
        args = json.dumps({"subagents": [{"name": "c", "task": "C"}]})
        jobs = self.both_prepare("lead", lead, args)
        self.assertEqual(jobs[0]["route"], "local")
        # Unknown model is denied.
        args = json.dumps({"subagents": [{
            "name": "d", "task": "D", "model": "missing"}]})
        self.assert_prepare_error(
            "lead", lead, args,
            exact='route "missing" is not available for subagents; '
                  'available routes: local, other')

    def test_prepare_writable_and_read_only_rules(self):
        work = self.fx.dir("work")
        self.fx.route("local")
        self.fx.role("lead", {
            "routes": ["local"],
            "view": {"read": [str(work)], "write": [str(work)]},
        })
        lead = self.make_lead("lead", work, [work], [work])
        args = json.dumps({"subagents": [{
            "name": "w", "task": "Change it", "changes": True}]})
        jobs = self.both_prepare("lead", lead, args)
        self.assertTrue(jobs[0]["changes"])
        args = json.dumps({"subagents": [
            {"name": "a", "task": "A", "changes": True},
            {"name": "b", "task": "B"}]})
        self.assert_prepare_error(
            "lead", lead, args,
            exact='a writable subagent ("changes": true) must be '
                  'dispatched alone')
        self.fx.role("ro", {"routes": ["local"],
                            "view": {"read": [str(work)]}})
        ro_lead = self.fx.tmp / "lead-ro"
        ro_lead.mkdir()
        # Make a lead journal with read-only terms but role ro.
        lead2 = self.make_lead("ro", work, [work], [])
        args = json.dumps({"subagents": [{
            "name": "w", "task": "Change it", "changes": True}]})
        self.assert_prepare_error(
            "ro", lead2, args,
            exact="this role is read-only, so subagents cannot modify files")

    def test_prepare_specialist_policy_and_intersection(self):
        work = self.fx.dir("work")
        self.fx.route("local")
        self.fx.role("lead", {
            "routes": ["local"],
            "delegate_roles": ["builder", "reviewer"],
            "auto_delegate": True,
            "view": {"read": [str(work)], "write": [str(work)]},
            "limits": {"max_requests": 8, "max_tool_calls": 6,
                       "max_wall_seconds": 90,
                       "max_subagent_concurrency": 3},
        })
        self.fx.role("builder", {
            "routes": ["local"],
            "view": {"read": [str(work)], "write": [str(work)]},
            "limits": {"max_requests": 5, "max_tool_calls": 4,
                       "max_wall_seconds": 70,
                       "max_subagent_concurrency": 2},
        })
        self.fx.role("reviewer", {
            "routes": ["local"],
            "view": {"read": [str(work)]},
        })
        lead = self.make_lead("lead", work, [work], [work])
        args = json.dumps({"subagents": [{
            "name": "build", "task": "Build", "role": "builder",
            "changes": True}]})
        jobs = self.both_prepare("lead", lead, args, requests=10)
        self.assertEqual(jobs[0]["role"], "builder")
        self.assertEqual(jobs[0]["lead_role"], "lead")
        self.assertEqual(jobs[0]["route"], "local")
        self.assertEqual(jobs[0]["requests"], 5)
        self.assertEqual(jobs[0]["tool_calls"], 4)
        self.assertEqual(jobs[0]["seconds"], 60)
        self.assertEqual(jobs[0]["max_concurrency"], 2)
        args = json.dumps({"subagents": [{
            "name": "rev", "task": "Review", "role": "reviewer",
            "changes": True}]})
        self.assert_prepare_error(
            "lead", lead, args,
            exact='specialist role "reviewer" is read-only and cannot '
                  'modify files')
        args = json.dumps({"subagents": [{
            "name": "x", "task": "X", "role": "other"}]})
        self.assert_prepare_error(
            "lead", lead, args,
            exact='role_not_allowed: role "other" is not allowed for '
                  'delegation; allowed specialist roles: '
                  'builder, reviewer')
        self.fx.role("lead", {
            "routes": ["local"], "delegate_roles": ["builder"],
            "auto_delegate": False,
            "view": {"read": [str(work)], "write": [str(work)]}})
        lead2 = self.make_lead("lead", work, [work], [work])
        args = json.dumps({"subagents": [{
            "name": "x", "task": "X", "role": "builder"}]})
        self.assert_prepare_error(
            "lead", lead2, args,
            exact="role_selection_disabled: automatic specialist role "
                  "selection is disabled for this role")

    def test_prepare_malformed_and_negative_calls(self):
        work = self.fx.dir("work")
        self.fx.route("local")
        self.fx.role("lead", {"routes": ["local"],
                              "view": {"read": [str(work)]}})
        lead = self.make_lead("lead", work, [work], [])
        cases = [
            ("not json", "invalid_tool_arguments:"),
            ("{}", "invalid_tool_arguments: missing field `subagents`"),
            ('{"subagents": [], "x": 1}',
             "invalid_tool_arguments: unknown field `x`"),
            ('{"subagents": []}',
             "specify between 1 and 8 subagents"),
            ('{"subagents": [{"name":"a","task":"t","bogus":1}]}',
             "invalid_tool_arguments: unknown field `bogus`"),
            ('{"subagents": [{"name":"user","task":"t"}]}',
             'subagent name "user" is reserved for the user\'s message'),
            ('{"subagents": [{"name":"Bad","task":"t"}]}',
             'name "Bad": use only lowercase letters, digits and hyphens'),
            ('{"subagents": [{"name":"a","task":"   "}]}',
             'subagent "a" has an empty task'),
            ('{"subagents": [{"name":"a","task":"t"},'
             '{"name":"a","task":"u"}]}',
             'duplicate subagent name "a"'),
        ]
        for arguments, expected in cases:
            with self.subTest(arguments=arguments):
                c, r = self.prepare_both("lead", lead, arguments)
                self.assertFalse(c["ok"], c)
                self.assertFalse(r["ok"], r)
                self.assertIn(expected, r["error"])
                self.assertIn(expected, c["error"])

    def test_prepare_give_and_continuation(self):
        work = self.fx.dir("work")
        self.fx.route("local")
        self.fx.role("lead", {
            "routes": ["local"],
            "delegate_roles": ["builder"],
            "view": {"read": [str(work)], "write": [str(work)]},
        })
        self.fx.role("builder", {
            "routes": ["local"],
            "view": {"read": [str(work)], "write": [str(work)]},
        })
        lead = self.make_lead("lead", work, [work], [work],
                              say="Build it", piped="input text")
        args = json.dumps({"subagents": [{
            "name": "a", "task": "Use it", "give": ["user"]}]})
        jobs = self.both_prepare("lead", lead, args)
        self.assertIn("<user>\nBuild it\n</user>", jobs[0]["given"])
        self.assertIn("<stdin>\ninput text\n</stdin>", jobs[0]["given"])
        # Existing subagent continuation keeps role/route and rejects changes.
        self.make_subagent(lead, "done", "lead", work, [work], [],
                           task="old", answer="finished answer")
        args = json.dumps({"subagents": [{
            "name": "a2", "task": "Continue", "give": ["done"]}]})
        jobs = self.both_prepare("lead", lead, args)
        self.assertIn('<subagent name="done">\nfinished answer\n</subagent>',
                      jobs[0]["given"])
        args = json.dumps({"subagents": [{
            "name": "done", "task": "Again", "changes": True}]})
        self.assert_prepare_error(
            "lead", lead, args,
            exact='subagent "done" is read-only; use a new subagent name '
                  'to change write access')
        args = json.dumps({"subagents": [{
            "name": "done", "task": "Again", "model": "local"}]})
        jobs = self.both_prepare("lead", lead, args)
        self.assertIsNone(jobs[0]["route"])

    def test_prepare_budget_and_time_limits(self):
        work = self.fx.dir("work")
        self.fx.route("local")
        self.fx.role("lead", {"routes": ["local"],
                              "view": {"read": [str(work)]}})
        lead = self.make_lead("lead", work, [work], [])
        args = json.dumps({"subagents": [{"name": "a", "task": "A"}]})
        self.assert_prepare_error(
            "lead", lead, args, requests=1,
            exact="subagent request limit reached (100 requests per turn, "
                  "max_subagent_requests); continue without subagents")
        self.assert_prepare_error(
            "lead", lead, args, left_ms=19999,
            exact="insufficient time remaining in this turn to start "
                  "subagents; continue without them")
        self.fx.role("low", {"routes": ["local"],
                             "limits": {"max_requests": 1},
                             "view": {"read": [str(work)]}})
        lead2 = self.make_lead("low", work, [work], [])
        self.assert_prepare_error(
            "low", lead2, args,
            exact="this role allows 1 request per turn (max_requests), "
                  "but a subagent requires at least 2")


if __name__ == "__main__":
    unittest.main()
