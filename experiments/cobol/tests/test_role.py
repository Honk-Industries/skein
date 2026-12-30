#!/usr/bin/env python3
"""Differential tests for role resolution and inheritance (src/role.cob)."""

import json
import os
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BUILD = ROOT / "build"
PROBE = BUILD / "role_probe"
DIFF_DIR = ROOT / "diff"
DIFF = DIFF_DIR / "target/debug/skein-cobol-diff"


def build():
    BUILD.mkdir(exist_ok=True)
    subprocess.run(
        [
            "cobc", "-x", "-fixed", "-Wcolumn-overflow", "-o", str(PROBE),
            str(ROOT / "tests/role_probe.cob"),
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
        self.tmp = Path(tempfile.mkdtemp(prefix="skein-cobol-role-"))
        self.config = self.tmp / "config"
        self.roles = self.config / "roles"
        self.here = self.tmp / "here"
        self.roles.mkdir(parents=True)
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

    def close(self):
        shutil.rmtree(self.tmp, ignore_errors=True)


class RoleTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build()

    def setUp(self):
        self.fx = Fixture()
        self.addCleanup(self.fx.close)

    def probe(self, mode, name="", extra=None):
        env = dict(os.environ)
        env.update({
            "HOME": str(self.fx.tmp),
            "ROLE_MODE": mode,
            "ROLE_CONFIG": str(self.fx.config),
            "ROLE_NAME": name,
            "ROLE_HERE": str(self.fx.here),
        })
        if extra:
            env.update(extra)
        p = subprocess.run([str(PROBE)], env=env, capture_output=True, text=True)
        self.assertEqual(p.returncode, 0, p.stderr)
        lines = p.stdout.splitlines()
        self.assertTrue(lines, p.stdout)
        if lines[0].startswith("OK"):
            if mode == "PROMPT":
                parts = lines[0].split()
                return {"ok": True, "len": int(parts[1]),
                        "bytes": bytes.fromhex(parts[2]) if len(parts) > 2 else b""}
            if len(lines) > 1:
                return {"ok": True, "value": json.loads("\n".join(lines[1:]))}
            return {"ok": True}
        self.assertTrue(lines[0].startswith("ERR "), p.stdout)
        return {"ok": False, "error": lines[0][4:]}

    def rust(self, *args):
        env = dict(os.environ, HOME=str(self.fx.tmp))
        p = subprocess.run([str(DIFF), *args], env=env, capture_output=True, text=True, check=True)
        return json.loads(p.stdout)

    def open_both(self, name):
        c = self.probe("OPEN", name)
        r = self.rust("role-open", str(self.fx.config), name, str(self.fx.here))
        if r["ok"]:
            self.assertTrue(c["ok"], (c, r))
            self.assertEqual(c["value"], r["role"])
        else:
            self.assertFalse(c["ok"], (c, r))
        return c, r

    def list_both(self):
        c = self.probe("LIST")
        r = self.rust("role-list", str(self.fx.config), str(self.fx.here))
        self.assertTrue(c["ok"], c)
        self.assertTrue(r["ok"], r)
        self.assertEqual(c["value"], r["list"])
        return c, r

    def assert_error(self, name, *, exact=False, contains=None, code=None):
        c, r = self.open_both(name)
        self.assertFalse(r["ok"], r)
        self.assertFalse(c["ok"], c)
        if exact:
            self.assertEqual(c["error"], r["error"])
        if contains is not None:
            self.assertIn(contains, r["error"])
            self.assertIn(contains, c["error"])
        if code is not None:
            self.assertTrue(r["error"].startswith(code), r["error"])
            self.assertTrue(c["error"].startswith(code), c["error"])
        return c, r

    # ---- check_name ----
    def test_check_name(self):
        cases = ["look", "a", "a-b", "a1", "-bad", "", "Bad", "a_b", "x" * 41]
        for name in cases:
            with self.subTest(name=name):
                c = self.probe("CHECK", extra={"ROLE_WHAT": "role", "ROLE_NAME": name})
                r = self.rust("check-name", "role", name)
                self.assertEqual(c["ok"], r["ok"])
                if not r["ok"]:
                    self.assertEqual(c["error"], r["error"])

    # ---- built-in prompt bytes ----
    def test_builtin_prompt_table_matches_sources(self):
        for name in ["audit", "debug", "explore", "plan", "research", "review", "talk", "test"]:
            with self.subTest(name=name):
                out = self.probe("PROMPT", name)
                self.assertTrue(out["ok"], out)
                src = (ROOT.parent.parent / "src/prompts/roles" / f"{name}.md").read_bytes()
                self.assertEqual(out["bytes"], src)

    # ---- precedence and discovery ----
    def test_precedence_user_project_builtin(self):
        self.fx.role("look", {"routes": ["local"]})
        self.fx.role("look", md="# Look title\n\nLook body.\n")
        self.fx.role("shared", {"routes": ["local"], "system_prompt": "User shared."})
        self.fx.write(self.fx.tmp / ".git" / "HEAD", "ref: refs/heads/main\n")
        self.fx.write(self.fx.tmp / ".skein/roles/shared.json",
                      json.dumps({"like": "look", "effort": "low"}))
        self.fx.write(self.fx.tmp / ".skein/roles/shared.md", "# Project shared\n\nProject body.\n")
        self.fx.write(self.fx.tmp / ".skein/roles/projonly.json",
                      json.dumps({"like": "look"}))
        self.fx.write(self.fx.tmp / ".skein/roles/look.json",
                      json.dumps({"like": "look"}))
        self.fx.write(self.fx.tmp / ".skein/roles/talk.json",
                      json.dumps({"like": "look"}))
        self.open_both("shared")
        c, r = self.open_both("projonly")
        self.assertEqual(r["role"]["from"], "project")
        self.assertEqual(r["role"]["origin"], "inherits from look, defined in this project")
        self.open_both("audit")
        c, r = self.open_both("look")
        self.assertEqual(r["role"]["from"], "user")
        self.assertIn(str(self.fx.roles / "look.md"), r["role"]["files"])
        c, r = self.open_both("talk")
        self.assertEqual(r["role"]["from"], "skein")
        # nested subdirectory still finds project
        nested = self.fx.here / "a" / "b"
        nested.mkdir(parents=True)
        env = dict(os.environ, HOME=str(self.fx.tmp), ROLE_MODE="OPEN",
                   ROLE_CONFIG=str(self.fx.config), ROLE_NAME="projonly",
                   ROLE_HERE=str(nested))
        p = subprocess.run([str(PROBE)], env=env, capture_output=True, text=True, check=True)
        self.assertEqual(json.loads(p.stdout.split("\n", 1)[1])["from"], "project")
        self.list_both()

    def test_project_boundary_and_missing_builtin(self):
        self.fx.role("look", {"routes": ["local"], "system_prompt": "Look prompt."})
        # no .git: parent project not visible
        parent = self.fx.tmp
        self.fx.write(parent / ".skein/roles/outer.json", json.dumps({"like": "look"}))
        self.assert_error("outer", exact=True)
        # .git at here stops walking above; sibling repo not visible
        (self.fx.here / ".git").mkdir()
        self.assert_error("outer", exact=True)
        # built-ins unavailable without look.json
        (self.fx.roles / "look.json").unlink()
        self.assert_error("audit", exact=True)

    def test_project_look_talk_ignored(self):
        self.fx.role("look", {"routes": ["local"], "system_prompt": "Look prompt."})
        self.fx.write(self.fx.tmp / ".git" / "HEAD", "x")
        self.fx.write(self.fx.tmp / ".skein/roles/look.json",
                      json.dumps({"routes": ["local"], "system_prompt": "Project look."}))
        c, r = self.open_both("look")
        self.assertEqual(r["role"]["from"], "user")
        self.list_both()

    def test_user_json_and_md_files_order(self):
        self.fx.role("look", {"routes": ["local"], "system_prompt": "Base."})
        self.fx.role("foo", {"like": "look", "effort": "high"}, "# Title\n\nBody.")
        c, r = self.open_both("foo")
        self.assertEqual(r["role"]["files"][0], str(self.fx.roles / "foo.json"))
        self.assertEqual(r["role"]["files"][1], str(self.fx.roles / "foo.md"))
        self.assertEqual(r["role"]["own_prompt"], "Body.")
        self.assertEqual(r["role"]["about"], "Title")

    # ---- built-ins and prompts ----
    def test_builtin_prompts_and_talk_blind(self):
        self.fx.role("look", {"routes": ["local"], "system_prompt": "Look prompt.",
                              "view": {"read": ["/tmp"]}})
        for name in ["audit", "debug", "explore", "plan", "research", "review", "talk", "test"]:
            with self.subTest(name=name):
                c, r = self.open_both(name)
                self.assertEqual(r["role"]["from"], "skein")
                self.assertEqual(r["role"]["like"], "look")
                self.assertTrue(r["role"]["about"])
        c, r = self.open_both("explore")
        self.assertEqual(r["role"]["effort"], "low")
        self.assertEqual(r["role"]["limits"]["max_requests"], 10)
        c, r = self.open_both("talk")
        self.assertIsNone(r["role"]["view"])
        self.assertFalse(r["role"]["system_prompt"].startswith("Look prompt."))
        self.assertNotIn("Look prompt.", r["role"]["system_prompt"])

    def test_user_builtin_settings_only_default_prompt(self):
        self.fx.role("look", {"routes": ["local"], "system_prompt": "Base."})
        self.fx.role("audit", {"routes": ["local"]})
        c, r = self.open_both("audit")
        self.assertEqual(r["role"]["from"], "user")
        self.assertEqual(r["role"]["about"], "Finds security vulnerabilities")
        self.assertTrue(r["role"]["own_prompt"].startswith("Audit this code"))
        self.fx.role("talk", {"routes": ["local"], "view": None})
        c, r = self.open_both("talk")
        self.assertEqual(r["role"]["about"], "For conversation")
        self.assertIn("Have a conversation", r["role"]["own_prompt"])
        self.fx.role("talk", {"routes": ["local"]})
        c, r = self.open_both("talk")
        self.assertIsNone(r["role"]["own_prompt"])

    def test_prompt_conflict_and_join(self):
        self.fx.role("look", {"routes": ["local"], "system_prompt": "Base."})
        self.fx.role("bad", {"routes": ["local"], "system_prompt": "Json."},
                     "# T\n\nMd body.")
        self.assert_error("bad", exact=True,
                          contains="the prompt is defined both here and in bad.md; remove one of them")
        self.fx.role("base", {"routes": ["local"], "system_prompt": "Base prompt."})
        self.fx.role("child", {"like": "base", "effort": "low"}, "# Child\n\nChild body.")
        c, r = self.open_both("child")
        self.assertEqual(r["role"]["system_prompt"], "Base prompt.\n\nChild body.")
        self.assertEqual(r["role"]["own_prompt"], "Child body.")

    # ---- inheritance and merge ----
    def test_project_inheritance_forbidden_and_limits(self):
        self.fx.role("look", {"routes": ["local"], "system_prompt": "Look prompt.",
                              "view": {"read": ["/tmp"]},
                              "limits": {"max_requests": 5, "max_tool_calls": 10}})
        self.fx.write(self.fx.tmp / ".git" / "HEAD", "x")
        self.fx.write(self.fx.tmp / ".skein/roles/proj.json",
                      json.dumps({"like": "look", "limits": {"max_requests": 10,
                                                              "max_tool_calls": 3}}))
        c, r = self.open_both("proj")
        self.assertEqual(r["role"]["limits"]["max_requests"], 5)
        self.assertEqual(r["role"]["limits"]["max_tool_calls"], 3)
        self.assertEqual(r["role"]["view"]["read"], ["/tmp"])
        # forbidden key, including explicit null
        for key, val in [("routes", ["x"]), ("web", None), ("stop", None),
                         ("preferred_model", None), ("view", {"read": ["/tmp"]})]:
            with self.subTest(key=key):
                self.fx.write(self.fx.tmp / ".skein/roles/proj.json",
                              json.dumps({"like": "look", key: val}))
                self.assert_error("proj", contains=f'a project role can\'t set "{key}"')
        # view: null allowed
        self.fx.write(self.fx.tmp / ".skein/roles/proj.json",
                      json.dumps({"like": "look", "view": None}))
        c, r = self.open_both("proj")
        self.assertIsNone(r["role"]["view"])

    def test_project_md_only_and_errors(self):
        self.fx.role("look", {"routes": ["local"], "system_prompt": "Look prompt."})
        self.fx.write(self.fx.tmp / ".git" / "HEAD", "x")
        self.fx.write(self.fx.tmp / ".skein/roles/ponly.md", "# P\n\nProject only.")
        c, r = self.open_both("ponly")
        self.assertEqual(r["role"]["like"], "look")
        self.assertEqual(r["role"]["system_prompt"], "Look prompt.\n\nProject only.")
        self.fx.write(self.fx.tmp / ".skein/roles/badlike.json",
                      json.dumps({"like": "missing"}))
        self.assert_error("badlike", exact=True)
        self.fx.write(self.fx.tmp / ".skein/roles/chain.json",
                      json.dumps({"routes": ["local"]}))
        self.fx.write(self.fx.tmp / ".skein/roles/chain2.json",
                      json.dumps({"like": "chain"}))
        self.assert_error("chain2", exact=True)

    def test_standalone_routes_filter_and_merge(self):
        self.fx.role("base", {"routes": ["a", "b"], "preferred_model": "b",
                              "subagents": ["a", "b"],
                              "limits": {"max_requests": 7, "max_tool_calls": 8},
                              "stop": {"warn_usd": "2.00", "stop_usd": "3.00"}})
        self.fx.role("own", {"like": "base", "routes": ["a"],
                             "limits": {"max_tool_calls": 4},
                             "stop": {"warn_usd": "1.50"}})
        c, r = self.open_both("own")
        self.assertEqual(r["role"]["subagents"], ["a"])
        self.assertIsNone(r["role"]["preferred_model"])
        self.assertEqual(r["role"]["limits"]["max_requests"], 7)
        self.assertEqual(r["role"]["limits"]["max_tool_calls"], 4)
        self.assertEqual(r["role"]["stop"], {"warn_usd": "1.50", "stop_usd": "3.00"})
        self.fx.role("removed", {"like": "base", "limits": None, "stop": None})
        c, r = self.open_both("removed")
        self.assertEqual(r["role"]["limits"], {
            "max_requests": 20, "max_tool_calls": 40, "max_wall_seconds": 600,
            "max_subagent_requests": 100, "max_searches": 40,
            "max_subagent_concurrency": 8})
        self.assertEqual(r["role"]["stop"], {"warn_usd": "1.00", "stop_usd": "5.00"})
        self.fx.role("nosettings", None, "# Only\n\nNo routes here.")
        self.assert_error("nosettings", exact=True)
        self.fx.role("noroutes", {"effort": "low"})
        self.assert_error("noroutes", exact=True,
                          contains='specify "routes", or "like" with the name of another role')
        self.fx.role("userlike", {"like": "look"})
        self.assert_error("userlike", exact=True)

    def test_parts_and_can_start_subagents(self):
        self.fx.role("look", {"routes": ["local"], "web": True,
                              "subagents": ["local"],
                              "view": {"read": ["/tmp"], "write": ["/tmp/x"]},
                              "limits": {"max_requests": 2},
                              "stop": {"warn_usd": "1", "stop_usd": "2"}})
        c, r = self.open_both("look")
        self.assertEqual(r["role"]["view"]["write"], ["/tmp/x"])
        self.assertEqual(r["role"]["limits"]["max_requests"], 2)
        self.assertEqual(r["role"]["stop"], {"warn_usd": "1", "stop_usd": "2"})
        self.assertTrue(r["role"]["can_start_subagents"])
        self.fx.role("look", {"routes": ["local"], "web": True})
        c, r = self.open_both("look")
        self.assertTrue(r["role"]["can_start_subagents"])
        self.fx.role("look", {"routes": ["local"]})
        c, r = self.open_both("look")
        self.assertFalse(r["role"]["can_start_subagents"])

    # ---- schema, symlink, size errors ----
    def test_schema_unknown_duplicate_legacy_errors(self):
        self.fx.role("look", {"routes": ["local"]})
        cases = [
            ('{"routes": ["local"], "bogus": 1}', "unknown setting"),
            ('{"routes": ["local"], "limits": {"bogus": 1}}', "unknown setting"),
            ('{"routes": ["local"], "view": {"read": ["/tmp"], "bogus": 1}}', "unknown setting"),
            ('{"routes": ["local"], "stop": {"bogus": "1"}}', "unknown setting"),
            ('{"routes": ["local"], "routes": ["x"]}', "duplicate JSON key"),
            ('{"routes": ["local"], "helpers": null}', "now called"),
            ('{"routes": ["local"], "limits": {"max_helper_requests": 1}}', "now called"),
            ('{"routes": "x"}', "expected a list"),
            ('{"routes": ["local"], "web": "yes"}', "expected a boolean"),
            ('{"routes": ["local"], "limits": {"max_requests": "5"}}', "expected"),
            ('{"routes": ["local"], "view": {}}', "read"),
            ('{"routes": ["local"], "delegation": "bogus"}', "unknown value"),
        ]
        for raw, token in cases:
            with self.subTest(raw=raw):
                self.fx.role("bad", raw)
                self.assert_error("bad", code="invalid_settings_file:", contains=token)

    def test_role_file_symlink_steps_and_size(self):
        self.fx.role("look", {"routes": ["local"]})
        self.fx.write(self.fx.tmp / ".git" / "HEAD", "x")
        target = self.fx.write(self.fx.tmp / "secret.json", json.dumps({"like": "look"}))
        # symlink at .skein
        proj = self.fx.tmp / ".skein"
        (proj / "roles").mkdir(parents=True)
        shutil.rmtree(proj)
        proj.symlink_to(self.fx.tmp / "realdir", target_is_directory=True)
        (self.fx.tmp / "realdir" / "roles").mkdir(parents=True)
        (self.fx.tmp / "realdir" / "roles" / "s.json").symlink_to(target)
        c, r = self.open_both("s")
        self.assertFalse(r["ok"])
        self.assertIn("symbolic link", r["error"])
        self.assertEqual(c["error"], r["error"])
        proj.unlink()
        # symlink at roles
        (self.fx.tmp / ".skein").mkdir()
        (self.fx.tmp / ".skein" / "roles").symlink_to(self.fx.tmp / "realdir" / "roles",
                                                      target_is_directory=True)
        c, r = self.open_both("s")
        self.assertFalse(r["ok"])
        self.assertIn("symbolic link", r["error"])
        self.assertEqual(c["error"], r["error"])
        (self.fx.tmp / ".skein" / "roles").unlink()
        shutil.rmtree(self.fx.tmp / ".skein")
        # symlink at file
        (self.fx.tmp / ".skein" / "roles").mkdir(parents=True)
        (self.fx.tmp / ".skein" / "roles" / "s.json").symlink_to(target)
        c, r = self.open_both("s")
        self.assertFalse(r["ok"])
        self.assertIn("symbolic link", r["error"])
        self.assertEqual(c["error"], r["error"])
        # > 64 KiB user role
        self.fx.role("big", " " * 65537)
        c, r = self.open_both("big")
        self.assertFalse(r["ok"])
        self.assertIn("not a regular file of at most 64 kB", r["error"])
        self.assertEqual(c["error"], r["error"])

    # ---- list/default_role ----
    def test_list_and_default_role_talk(self):
        self.fx.role("look", {"routes": ["local"], "system_prompt": "Look.",
                              "view": {"read": ["."]}})
        self.list_both()
        # look exposes HOME => excluded; talk resolves no view => default talk
        self.fx.role("look", {"routes": ["local"], "system_prompt": "Look.",
                              "view": {"read": [str(self.fx.tmp)]}})
        self.fx.role("talk", {"routes": ["local"], "view": None})
        c, r = self.list_both()
        self.assertEqual(r["list"]["default_role"], "talk")
        # talk with a view keeps look default
        self.fx.role("talk", {"routes": ["local"], "view": {"read": ["/tmp"]}})
        c, r = self.list_both()
        self.assertEqual(r["list"]["default_role"], "look")


if __name__ == "__main__":
    unittest.main()
