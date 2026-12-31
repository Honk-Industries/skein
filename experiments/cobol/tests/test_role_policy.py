#!/usr/bin/env python3
"""Differential tests for worker-side role and delegation policy.

The Rust `role-policy` differential command implements the same effective
policy from the real `skein::role` API and is the authority for every case.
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
PROBE = BUILD / "role_policy_probe"
DIFF_DIR = ROOT / "diff"
DIFF = DIFF_DIR / "target/debug/skein-cobol-diff"


def build():
    BUILD.mkdir(exist_ok=True)
    subprocess.run(
        [
            "cobc", "-x", "-fixed", "-Wcolumn-overflow", "-o", str(PROBE),
            str(ROOT / "tests/role_policy_probe.cob"),
            str(ROOT / "src/role_policy.cob"),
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
        self.tmp = Path(tempfile.mkdtemp(prefix="skein-cobol-policy-"))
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

    def dir(self, rel):
        path = self.here / rel
        path.mkdir(parents=True, exist_ok=True)
        return path

    def close(self):
        shutil.rmtree(self.tmp, ignore_errors=True)


def real(path):
    return os.path.realpath(str(path))


class RolePolicyTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        build()

    def setUp(self):
        self.fx = Fixture()
        self.addCleanup(self.fx.close)

    def spec(self, **overrides):
        s = {
            "config": str(self.fx.config),
            "here": str(self.fx.here),
            "role": "",
            "lead_role": "",
            "route_name": "local",
            "billing": "local",
            "by_user": False,
            "route_explicit": False,
            "changes": False,
            "requests": 5,
            "tool_calls": None,
            "seconds": 60,
            "system": None,
        }
        s.update(overrides)
        return s

    def run_probe(self, spec):
        path = self.fx.tmp / "spec.json"
        path.write_text(json.dumps(spec))
        env = dict(os.environ, HOME=str(self.fx.tmp),
                   ROLE_POLICY_SPEC=str(path))
        p = subprocess.run([str(PROBE), str(path)], env=env,
                           capture_output=True, text=True)
        self.assertEqual(p.returncode, 0, p.stderr)
        return json.loads(p.stdout)

    def run_rust(self, spec):
        path = self.fx.tmp / "spec.json"
        path.write_text(json.dumps(spec))
        env = dict(os.environ, HOME=str(self.fx.tmp))
        p = subprocess.run([str(DIFF), "role-policy", str(path)], env=env,
                           capture_output=True, text=True)
        self.assertEqual(p.returncode, 0, p.stderr)
        return json.loads(p.stdout)

    def both(self, **overrides):
        spec = self.spec(**overrides)
        cobol = self.run_probe(spec)
        rust = self.run_rust(spec)
        self.assertEqual(cobol, rust, f"spec={spec}\ncobol={cobol}\nrust={rust}")
        return cobol, rust

    def assert_error(self, expected=None, **overrides):
        cobol, rust = self.both(**overrides)
        self.assertFalse(cobol["ok"], cobol)
        self.assertIsNone(cobol["view"])
        self.assertIsNone(cobol["system"])
        self.assertEqual(cobol["limits"], {
            "max_requests": 0, "max_tool_calls": 0, "max_wall_seconds": 0})
        if expected is not None:
            self.assertEqual(cobol["error"], expected, cobol)
        return cobol, rust

    # ---- same role and view canonicalization ----
    def test_same_role_read_only_changes_and_dot(self):
        work = self.fx.dir("work")
        other = self.fx.dir("other")
        self.fx.role("solo", {
            "routes": ["local"],
            "view": {
                "read": [".", str(other)],
                "write": [str(work)],
                "timeout_seconds": 45,
                "max_output_bytes": 4096,
            },
            "system_prompt": "Solo prompt.",
        })
        out, _ = self.both(role="solo", lead_role="", requests=5,
                           tool_calls=None, seconds=50)
        self.assertTrue(out["ok"], out)
        self.assertEqual(out["view"], {
            "read": [real(self.fx.here), real(other)],
            "write": [],
            "timeout_seconds": 45,
            "max_output_bytes": 4096,
        })
        self.assertEqual(out["system"], "Solo prompt.")
        self.assertEqual(out["limits"], {
            "max_requests": 5, "max_tool_calls": 40,
            "max_wall_seconds": 50})

        out, _ = self.both(role="solo", lead_role="solo", changes=True)
        self.assertTrue(out["ok"], out)
        self.assertEqual(out["view"]["write"], [real(work)])
        self.assertEqual(out["view"]["read"],
                         [real(self.fx.here), real(other)])

        # Explicit null view and omitted view behave the same.
        self.fx.role("noview", {"routes": ["local"], "view": None})
        out, _ = self.both(role="noview", lead_role="noview")
        self.assertTrue(out["ok"], out)
        self.assertIsNone(out["view"])
        self.assert_error(
            "view.write is empty: changes require at least one writable directory",
            role="noview", lead_role="noview", changes=True)

        self.fx.role("dotwrite", {
            "routes": ["local"],
            "view": {"read": ["."], "write": ["."]},
        })
        out, _ = self.both(role="dotwrite", lead_role="dotwrite",
                           changes=True)
        self.assertTrue(out["ok"], out)
        self.assertEqual(out["view"]["read"], [real(self.fx.here)])
        self.assertEqual(out["view"]["write"], [real(self.fx.here)])

        self.fx.role("readonly", {
            "routes": ["local"],
            "view": {"read": ["."], "write": []},
        })
        self.assert_error(
            "view.write is empty: changes require at least one writable directory",
            role="readonly", lead_role="readonly", changes=True)

    # ---- specialist intersection ----
    def test_specialist_nested_intersection(self):
        a = self.fx.dir("a")
        a_sub = self.fx.dir("a/sub")
        b = self.fx.dir("b")
        bc = self.fx.dir("b/c")
        self.fx.role("lead", {
            "routes": ["local"],
            "auto_delegate": True,
            "delegate_roles": ["spec"],
            "view": {
                "read": [str(a), str(bc)],
                "write": [str(a), str(bc)],
                "timeout_seconds": 90,
                "max_output_bytes": 5000,
            },
        })
        self.fx.role("spec", {
            "routes": ["local"],
            "view": {
                "read": [str(a_sub), str(b)],
                "write": [str(a_sub), str(b)],
                "timeout_seconds": 30,
                "max_output_bytes": 1000,
            },
        })
        out, _ = self.both(role="spec", lead_role="lead", changes=True)
        self.assertTrue(out["ok"], out)
        self.assertEqual(out["view"], {
            "read": [real(bc), real(a_sub)],
            "write": [real(bc), real(a_sub)],
            "timeout_seconds": 30,
            "max_output_bytes": 1000,
        })
        out, _ = self.both(role="spec", lead_role="lead", changes=False)
        self.assertTrue(out["ok"], out)
        self.assertEqual(out["view"]["write"], [])

        # Specialist nested inside a parent read path is retained.
        foo = self.fx.dir("foo")
        foobar = self.fx.dir("foo/bar")
        self.fx.role("lead2", {
            "routes": ["local"], "auto_delegate": True,
            "delegate_roles": ["spec2"],
            "view": {"read": [str(foo)], "write": [str(foo)]},
        })
        self.fx.role("spec2", {
            "routes": ["local"],
            "view": {"read": [str(foobar)], "write": [str(foobar)]},
        })
        out, _ = self.both(role="spec2", lead_role="lead2", changes=True)
        self.assertTrue(out["ok"], out)
        self.assertEqual(out["view"]["read"], [real(foobar)])
        self.assertEqual(out["view"]["write"], [real(foobar)])

        # Component-prefix mismatch does not intersect.
        self.fx.role("lead3", {
            "routes": ["local"], "auto_delegate": True,
            "delegate_roles": ["spec3"],
            "view": {"read": [str(foo)], "write": [str(foo)]},
        })
        self.fx.role("spec3", {
            "routes": ["local"],
            "view": {"read": [str(self.fx.dir("foobar"))],
                     "write": [str(self.fx.dir("foobar"))]},
        })
        self.assert_error(
            "specialist role shares no readable directories with the lead",
            role="spec3", lead_role="lead3")

        # Disjoint writes with intersecting reads.
        self.fx.role("lead4", {
            "routes": ["local"], "auto_delegate": True,
            "delegate_roles": ["spec4", "spec5"],
            "view": {"read": [str(a), str(bc)], "write": [str(bc)]},
        })
        self.fx.role("spec4", {
            "routes": ["local"],
            "view": {"read": [str(a)], "write": [str(a)]},
        })
        self.assert_error(
            "specialist role shares no writable directories with the lead",
            role="spec4", lead_role="lead4", changes=True)
        out, _ = self.both(role="spec4", lead_role="lead4", changes=False)
        self.assertTrue(out["ok"], out)
        self.assertEqual(out["view"]["write"], [])

        # Read-only specialist rejects changes.
        self.fx.role("spec5", {
            "routes": ["local"],
            "view": {"read": [str(a)], "write": []},
        })
        self.assert_error(
            "specialist role shares no writable directories with the lead",
            role="spec5", lead_role="lead4", changes=True)

        # Lead with no view cannot share reads.
        self.fx.role("lead6", {
            "routes": ["local"], "auto_delegate": True,
            "delegate_roles": ["spec6"], "view": None,
        })
        self.fx.role("spec6", {
            "routes": ["local"],
            "view": {"read": [str(a)], "write": [str(a)]},
        })
        self.assert_error(
            "specialist role shares no readable directories with the lead",
            role="spec6", lead_role="lead6")

    # ---- delegation policy ----
    def test_delegation_auto_delegate_and_by_user(self):
        root = self.fx.dir("root")
        self.fx.role("lead", {
            "routes": ["local"],
            "auto_delegate": False,
            "delegate_roles": ["spec"],
            "view": {"read": [str(root)], "write": [str(root)]},
        })
        self.fx.role("spec", {
            "routes": ["local"],
            "view": {"read": [str(root)], "write": []},
        })
        self.assert_error(
            "role_selection_disabled: automatic specialist role selection is disabled for this role",
            role="spec", lead_role="lead")
        out, _ = self.both(role="spec", lead_role="lead", by_user=True)
        self.assertTrue(out["ok"], out)

        self.fx.role("lead2", {
            "routes": ["local"],
            "auto_delegate": True,
            "delegate_roles": [],
            "view": {"read": [str(root)], "write": [str(root)]},
        })
        self.assert_error(
            'role_not_allowed: role "spec" is not allowed for delegation by role "lead2"',
            role="spec", lead_role="lead2")
        out, _ = self.both(role="spec", lead_role="lead2", by_user=True)
        self.assertTrue(out["ok"], out)

    # ---- project role opt-in ----
    def test_project_role_opt_in(self):
        repo = self.fx.tmp / "repo"
        (repo / ".git").mkdir(parents=True)
        (repo / ".skein/roles").mkdir(parents=True)
        (repo / "sub").mkdir(parents=True)
        self.fx.write(repo / ".skein/roles/proj.json",
                      json.dumps({"like": "look"}))
        self.fx.role("look", {
            "routes": ["local"],
            "view": {"read": [str(repo)], "write": [str(repo / "sub")]},
        })
        self.fx.role("lead", {
            "routes": ["local"],
            "auto_delegate": True,
            "delegate_roles": ["proj"],
            "allow_project_roles": [],
            "view": {"read": [str(repo)], "write": [str(repo / "sub")]},
        })
        here = repo / "sub"
        self.assert_error(
            'project_role_not_opted_in: project role "proj" requires explicit user opt-in in allow_project_roles',
            role="proj", lead_role="lead", here=str(here))
        self.assert_error(
            'project_role_not_opted_in: project role "proj" requires explicit user opt-in in allow_project_roles',
            role="proj", lead_role="lead", here=str(here), by_user=True)

        # Entry uses the non-canonical path; both sides canonicalize it.
        self.fx.role("lead", {
            "routes": ["local"],
            "auto_delegate": True,
            "delegate_roles": ["proj"],
            "allow_project_roles": [f"{repo}:proj"],
            "view": {"read": [str(repo)], "write": [str(repo / "sub")]},
        })
        out, _ = self.both(role="proj", lead_role="lead", here=str(here))
        self.assertTrue(out["ok"], out)
        self.assertEqual(out["view"]["read"], [real(repo)])
        self.assertEqual(out["view"]["write"], [])

        # Opting in to the same role name in another repository is not enough.
        other = self.fx.tmp / "other"
        other.mkdir()
        self.fx.role("lead", {
            "routes": ["local"],
            "auto_delegate": True,
            "delegate_roles": ["proj"],
            "allow_project_roles": [f"{other}:proj"],
            "view": {"read": [str(repo)], "write": [str(repo / "sub")]},
        })
        self.assert_error(
            'project_role_not_opted_in: project role "proj" requires explicit user opt-in in allow_project_roles',
            role="proj", lead_role="lead", here=str(here))

    # ---- route authorization ----
    def test_route_authorization(self):
        root = self.fx.dir("root")
        self.fx.role("lead", {
            "routes": ["local", "paid"],
            "auto_delegate": True,
            "delegate_roles": ["spec"],
            "view": {"read": [str(root)], "write": []},
        })
        self.fx.role("spec", {
            "routes": ["local"],
            "view": {"read": [str(root)], "write": []},
        })
        self.assert_error(
            'route "paid" is not authorized by role "spec"',
            role="spec", lead_role="lead", route_name="paid",
            route_explicit=True)

        self.fx.role("spec", {
            "routes": ["local", "paid"],
            "view": {"read": [str(root)], "write": []},
        })
        self.fx.role("lead", {
            "routes": ["local"],
            "auto_delegate": True,
            "delegate_roles": ["spec"],
            "view": {"read": [str(root)], "write": []},
        })
        self.assert_error(
            'route "paid" is not authorized by lead role "lead"',
            role="spec", lead_role="lead", route_name="paid",
            route_explicit=True)

        # Explicit lead subagents list controls implicit route selection.
        self.fx.role("lead", {
            "routes": ["local", "paid"],
            "auto_delegate": True,
            "delegate_roles": ["spec"],
            "subagents": ["local"],
            "view": {"read": [str(root)], "write": []},
        })
        self.fx.role("spec", {
            "routes": ["local", "paid"],
            "view": {"read": [str(root)], "write": []},
        })
        out, _ = self.both(role="spec", lead_role="lead",
                           route_name="local")
        self.assertTrue(out["ok"], out)
        self.assert_error(
            'route "paid" is not authorized for subagents by lead role "lead"',
            role="spec", lead_role="lead", route_name="paid",
            billing="metered")
        out, _ = self.both(role="spec", lead_role="lead",
                           route_name="paid", route_explicit=True)
        self.assertTrue(out["ok"], out)

        # Null subagents allows local billing or the lead's default route.
        self.fx.role("lead", {
            "routes": ["local", "paid"],
            "auto_delegate": True,
            "delegate_roles": ["spec"],
            "view": {"read": [str(root)], "write": []},
        })
        self.assert_error(
            'route "paid" is not authorized for subagents by lead role "lead"',
            role="spec", lead_role="lead", route_name="paid",
            billing="metered")
        out, _ = self.both(role="spec", lead_role="lead",
                           route_name="paid", billing="local")
        self.assertTrue(out["ok"], out)
        out, _ = self.both(role="spec", lead_role="lead",
                           route_name="local", billing="metered")
        self.assertTrue(out["ok"], out)

        self.fx.role("lead", {
            "routes": ["local", "paid"],
            "preferred_model": "paid",
            "auto_delegate": True,
            "delegate_roles": ["spec"],
            "view": {"read": [str(root)], "write": []},
        })
        out, _ = self.both(role="spec", lead_role="lead",
                           route_name="paid", billing="metered")
        self.assertTrue(out["ok"], out)

    # ---- limits ----
    def test_limits_intersection(self):
        root = self.fx.dir("root")
        self.fx.role("lead", {
            "routes": ["local"],
            "auto_delegate": True,
            "delegate_roles": ["spec"],
            "view": {"read": [str(root)], "write": []},
            "limits": {
                "max_requests": 10,
                "max_tool_calls": 25,
                "max_wall_seconds": 200,
            },
        })
        self.fx.role("spec", {
            "routes": ["local"],
            "view": {"read": [str(root)], "write": []},
            "limits": {
                "max_requests": 15,
                "max_tool_calls": 30,
                "max_wall_seconds": 300,
            },
        })
        out, _ = self.both(role="spec", lead_role="lead", requests=12,
                           tool_calls=20, seconds=150)
        self.assertTrue(out["ok"], out)
        self.assertEqual(out["limits"], {
            "max_requests": 10, "max_tool_calls": 20,
            "max_wall_seconds": 150})
        out, _ = self.both(role="spec", lead_role="lead", requests=5,
                           tool_calls=None, seconds=400)
        self.assertTrue(out["ok"], out)
        self.assertEqual(out["limits"], {
            "max_requests": 5, "max_tool_calls": 25,
            "max_wall_seconds": 200})

        # Missing role limits use RunLimitsConfig defaults.
        self.fx.role("plain", {
            "routes": ["local"],
            "view": {"read": [str(root)], "write": []},
        })
        out, _ = self.both(role="plain", lead_role="plain", requests=100,
                           tool_calls=None, seconds=10000)
        self.assertTrue(out["ok"], out)
        self.assertEqual(out["limits"], {
            "max_requests": 20, "max_tool_calls": 40,
            "max_wall_seconds": 600})
        out, _ = self.both(role="plain", lead_role="plain", requests=100,
                           tool_calls=7, seconds=10000)
        self.assertTrue(out["ok"], out)
        self.assertEqual(out["limits"]["max_tool_calls"], 7)

    # ---- system prompt ----
    def test_system_prompt_sources(self):
        root = self.fx.dir("root")
        self.fx.role("prompted", {
            "routes": ["local"],
            "view": {"read": [str(root)], "write": []},
            "system_prompt": "Role prompt.",
        })
        out, _ = self.both(role="prompted", lead_role="prompted")
        self.assertTrue(out["ok"], out)
        self.assertEqual(out["system"], "Role prompt.")
        out, _ = self.both(role="prompted", lead_role="prompted",
                           system="Job prompt.")
        self.assertEqual(out["system"], "Job prompt.")
        out, _ = self.both(role="prompted", lead_role="prompted", system="")
        self.assertEqual(out["system"], "")

        self.fx.role("noprompt", {
            "routes": ["local"],
            "view": {"read": [str(root)], "write": []},
        })
        out, _ = self.both(role="noprompt", lead_role="noprompt")
        self.assertTrue(out["ok"], out)
        self.assertIsNone(out["system"])

        self.fx.role("mdprompt", {
            "routes": ["local"],
            "view": {"read": [str(root)], "write": []},
        }, md="# Heading\n\nBody prompt.\n")
        out, _ = self.both(role="mdprompt", lead_role="mdprompt")
        self.assertTrue(out["ok"], out)
        self.assertEqual(out["system"], "Body prompt.")

    # ---- view validation ----
    def test_view_validation(self):
        root = self.fx.dir("root")
        outside = self.fx.dir("outside")
        afile = self.fx.write(self.fx.tmp / "afile", "x")
        missing = self.fx.tmp / "missing-dir"
        base = {"routes": ["local"]}

        def role_view(view):
            obj = dict(base)
            obj["view"] = view
            self.fx.role("v", obj)

        role_view({"read": []})
        self.assert_error("view.read must contain at least one absolute path",
                          role="v", lead_role="v")

        role_view({"read": ["relative/path"]})
        self.assert_error("view.read must contain at least one absolute path",
                          role="v", lead_role="v")

        role_view({"read": [str(missing)]})
        self.assert_error(
            f'view directory "{missing}": No such file or directory (os error 2)',
            role="v", lead_role="v")

        role_view({"read": [str(afile)]})
        self.assert_error(f'view directory "{afile}" is not a directory',
                          role="v", lead_role="v")

        role_view({"read": [str(root)], "write": [str(outside)]})
        self.assert_error(
            f'view.write contains "{outside}", which is not inside a directory listed in view.read',
            role="v", lead_role="v")

        role_view({"read": [str(root)], "write": ["relative/write"]})
        self.assert_error(
            'view.write contains "relative/write", which is not inside a directory listed in view.read',
            role="v", lead_role="v")

        role_view({"read": [str(root)], "write": [str(missing)]})
        self.assert_error(
            f'view directory "{missing}": No such file or directory (os error 2)',
            role="v", lead_role="v")

        role_view({"read": [str(root)], "timeout_seconds": 0})
        self.assert_error(
            "view.timeout_seconds out of bounds (1..=600): 0",
            role="v", lead_role="v")
        role_view({"read": [str(root)], "timeout_seconds": 601})
        self.assert_error(
            "view.timeout_seconds out of bounds (1..=600): 601",
            role="v", lead_role="v")
        role_view({"read": [str(root)], "max_output_bytes": 255})
        self.assert_error(
            "view.max_output_bytes out of bounds (256..=262144): 255",
            role="v", lead_role="v")
        role_view({"read": [str(root)], "max_output_bytes": 262145})
        self.assert_error(
            "view.max_output_bytes out of bounds (256..=262144): 262145",
            role="v", lead_role="v")

        # Valid boundary values.
        role_view({"read": [str(root)], "timeout_seconds": 600,
                   "max_output_bytes": 262144})
        out, _ = self.both(role="v", lead_role="v")
        self.assertTrue(out["ok"], out)
        self.assertEqual(out["view"]["timeout_seconds"], 600)
        self.assertEqual(out["view"]["max_output_bytes"], 262144)

    def test_role_open_errors_match(self):
        self.fx.role("present", {
            "routes": ["local"],
            "view": {"read": [str(self.fx.here)], "write": []},
        })
        cobol, rust = self.both(role="missing", lead_role="")
        self.assertFalse(cobol["ok"])
        self.assertEqual(cobol, rust)
        cobol, rust = self.both(role="present", lead_role="missing")
        self.assertFalse(cobol["ok"])
        self.assertEqual(cobol, rust)


if __name__ == "__main__":
    unittest.main()
