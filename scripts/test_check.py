#!/usr/bin/env python3
"""Offline regression tests for Skein's verification tooling (Python 3 stdlib only).

Covers dependency/SPDX auditing (`check_deps.py`), repository measurements (`measure.py`),
terminal suite orchestration (`app/tests/run.py`), and verification gate orchestration (`check.py`).
"""
from __future__ import annotations

import importlib.util
import json
import os
import signal
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from unittest import mock

SCRIPTS_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPTS_DIR.parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

import check  # noqa: E402
import check_deps  # noqa: E402
import measure  # noqa: E402


def _load_app_run():
    spec = importlib.util.spec_from_file_location("skein_app_tests_run", REPO_ROOT / "app/tests/run.py")
    assert spec and spec.loader
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


app_run = _load_app_run()


def _pid_alive(pid: int) -> bool:
    try:
        os.kill(pid, 0)
        return True
    except ProcessLookupError:
        return False
    except PermissionError:
        return True


def _wait_pid_dead(pid: int, timeout_s: float = 5.0) -> bool:
    deadline = time.monotonic() + timeout_s
    while time.monotonic() < deadline:
        if not _pid_alive(pid):
            return True
        time.sleep(0.05)
    return not _pid_alive(pid)


def _make_metadata(
    *,
    core_deps: list[dict] | None = None,
    app_deps: list[dict] | None = None,
    shared_deps: list[dict] | None = None,
    extra_workspace: list[dict] | None = None,
    external_pkgs: list[dict] | None = None,
) -> dict:
    """Build a minimal cargo metadata v1 payload for dependency-audit tests."""
    reg = "registry+https://github.com/rust-lang/crates.io-index"
    if core_deps is None:
        core_deps = [{"name": "libc", "source": reg}, {"name": "skein-shared", "source": None}]
    if app_deps is None:
        app_deps = [{"name": "libc", "source": reg}, {"name": "skein-shared", "source": None}]
    if shared_deps is None:
        shared_deps = []
    if external_pkgs is None:
        external_pkgs = [
            {"id": "registry+libc#0.2.150", "name": "libc", "version": "0.2.150", "source": reg, "license": "MIT OR Apache-2.0"}
        ]
    ws_pkgs = [
        {"id": "path+skein", "name": "skein", "version": "0.4.0", "source": None, "dependencies": core_deps},
        {"id": "path+skein-app", "name": "skein-app", "version": "0.4.0", "source": None, "dependencies": app_deps},
        {"id": "path+skein-shared", "name": "skein-shared", "version": "0.4.0", "source": None, "dependencies": shared_deps},
    ]
    if extra_workspace:
        ws_pkgs.extend(extra_workspace)
    return {"workspace_members": [p["id"] for p in ws_pkgs], "packages": ws_pkgs + external_pkgs}


def _write_lock(repo: Path, packages: list[tuple[str, str, str | None]]) -> None:
    lines = ["version = 4", ""]
    for name, version, source in packages:
        lines.extend(["[[package]]", f'name = "{name}"', f'version = "{version}"'])
        if source is not None:
            lines.append(f'source = "{source}"')
        lines.append("")
    (repo / "Cargo.lock").write_text("\n".join(lines), encoding="utf-8")


class SpdxEvaluationTests(unittest.TestCase):
    def test_spdx_precedence_binds_with_tighter_than_and_tighter_than_or(self):
        ast, err = check_deps.parse_spdx("MIT OR Apache-2.0 WITH LLVM-exception AND ISC")
        self.assertIsNone(err)
        self.assertEqual(
            ast,
            (
                "OR",
                ("TERM", "MIT", None),
                ("AND", ("TERM", "Apache-2.0", "LLVM-exception"), ("TERM", "ISC", None)),
            ),
        )

        grouped, err = check_deps.parse_spdx("(MIT OR Apache-2.0) AND Unicode-3.0")
        self.assertIsNone(err)
        self.assertEqual(
            grouped,
            (
                "AND",
                ("OR", ("TERM", "MIT", None), ("TERM", "Apache-2.0", None)),
                ("TERM", "Unicode-3.0", None),
            ),
        )

        slash, err = check_deps.parse_spdx("MIT/Apache-2.0")
        self.assertIsNone(err)
        self.assertEqual(slash, ("OR", ("TERM", "MIT", None), ("TERM", "Apache-2.0", None)))

        # Per SPDX specification, WITH cannot attach to a parenthesized compound expression.
        bad_with, err = check_deps.parse_spdx("(MIT OR Apache-2.0) WITH LLVM-exception")
        self.assertIsNone(bad_with)
        self.assertIsNotNone(err)

    def test_accepts_permissive_expressions_used_by_skein(self):
        allowed = [
            "MIT",
            "Apache-2.0",
            "Apache-2.0 WITH LLVM-exception",
            "(MIT OR Apache-2.0) AND Unicode-3.0",
            "Apache-2.0 AND ISC",
            "Apache-2.0 OR ISC OR MIT",
            "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT",
            "BSD-2-Clause",
            "BSD-3-Clause",
            "CDLA-Permissive-2.0",
            "ISC",
            "MIT OR Apache-2.0",
            "MIT/Apache-2.0",
            "Unicode-3.0",
            "Unlicense OR MIT",
            "Zlib",
            "BSL-1.0",
            "0BSD",
        ]
        for expr in allowed:
            with self.subTest(expr=expr):
                self.assertEqual(check_deps.evaluate_spdx(expr), ("allowed", None))

    def test_rejects_disallowed_licenses_and_exceptions_as_policy_violations(self):
        # Strict policy: every license term in an expression must be allowlisted, even across OR.
        disallowed = [
            "GPL-3.0",
            "GPL-3.0-only",
            "LGPL-2.1",
            "MPL-2.0",
            "MIT AND GPL-3.0",
            "MIT OR GPL-3.0",
            "MIT/GPL-3.0",
            "(MIT OR Apache-2.0) AND MPL-2.0",
            "MIT+",
            "Apache-2.0 WITH Classpath-exception-2.0",
            "MIT WITH LLVM-exception",
        ]
        for expr in disallowed:
            with self.subTest(expr=expr):
                status, detail = check_deps.evaluate_spdx(expr)
                self.assertEqual(status, "violation", f"expected violation for {expr!r}, got {(status, detail)}")
                self.assertTrue(detail)

    def test_distinguishes_malformed_and_unsupported_expressions(self):
        unsupported = [
            "",
            "   ",
            "(MIT",
            "MIT)",
            "()",
            "MIT OR",
            "OR MIT",
            "MIT AND",
            "MIT Apache-2.0",
            "MIT or Apache-2.0",
            "MIT and Apache-2.0",
            "MIT WITH",
            "MIT WITH Foo WITH Bar",
            "MIT WITH LLVM-exception+",
            "(MIT OR Apache-2.0) WITH LLVM-exception",
            "LicenseRef-Proprietary",
            "MIT OR LicenseRef-Custom",
            "DocumentRef-doc:LicenseRef-custom",
            "MIT & Apache-2.0",
            "+",
        ]
        for expr in unsupported:
            with self.subTest(expr=expr):
                status, detail = check_deps.evaluate_spdx(expr)
                self.assertEqual(status, "unsupported", f"expected unsupported for {expr!r}, got {(status, detail)}")
                self.assertTrue(detail)

        # Known disallowed licenses take precedence over custom references.
        status, detail = check_deps.evaluate_spdx("GPL-3.0 OR LicenseRef-Custom")
        self.assertEqual(status, "violation")
        self.assertIn("GPL-3.0", detail or "")


class DependencyAuditTests(unittest.TestCase):
    def test_real_repository_passes_dependency_audit(self):
        result = check_deps.audit_dependencies(REPO_ROOT)
        self.assertTrue(result["ok"], result)
        self.assertTrue(result["license_verification_complete"])
        self.assertIn("skein", result["direct_dependencies"])
        self.assertIn("skein-app", result["direct_dependencies"])
        self.assertIn("skein-shared", result["direct_dependencies"])
        self.assertEqual(result["direct_dependencies"]["skein-shared"], [])
        self.assertGreater(result["active_host_external_count"], 0)
        self.assertEqual(result["license_verified_count"], result["cargo_lock_external_count"])

    def test_rejects_unallowlisted_direct_dep_in_shared_and_non_registry_deps(self):
        reg = "registry+https://github.com/rust-lang/crates.io-index"
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            _write_lock(repo, [("skein", "0.4.0", None), ("libc", "0.2.150", reg)])

            meta_shared = _make_metadata(shared_deps=[{"name": "libc", "source": reg}])
            with (
                mock.patch.object(check_deps, "host_triple", return_value="aarch64-apple-darwin"),
                mock.patch.object(check_deps, "load_cargo_metadata", return_value=(meta_shared, None)),
            ):
                res = check_deps.audit_dependencies(repo)
            self.assertFalse(res["ok"])
            self.assertTrue(any("skein-shared: direct dependency not allowlisted: libc" in v for v in res["violations"]))

            meta_git = _make_metadata(core_deps=[{"name": "libc", "source": "git+https://example.invalid/libc.git"}])
            with (
                mock.patch.object(check_deps, "host_triple", return_value="aarch64-apple-darwin"),
                mock.patch.object(check_deps, "load_cargo_metadata", return_value=(meta_git, None)),
            ):
                res = check_deps.audit_dependencies(repo)
            self.assertFalse(res["ok"])
            self.assertTrue(any("non-crates.io direct dependency rejected: libc" in v for v in res["violations"]))

    def test_rejects_banned_crate_in_lockfile_even_if_inactive_on_host(self):
        reg = "registry+https://github.com/rust-lang/crates.io-index"
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            _write_lock(repo, [("libc", "0.2.150", reg), ("tokio", "1.40.0", reg)])
            meta = _make_metadata()
            with (
                mock.patch.object(check_deps, "host_triple", return_value="aarch64-apple-darwin"),
                mock.patch.object(check_deps, "load_cargo_metadata", return_value=(meta, None)),
                mock.patch.object(check_deps, "_registry_src_roots", return_value=[]),
            ):
                res = check_deps.audit_dependencies(repo)
            self.assertFalse(res["ok"])
            self.assertTrue(any("banned crates present in Cargo.lock: tokio" in v for v in res["violations"]))

    def test_distinguishes_unavailable_license_evidence_from_success_and_violations(self):
        reg = "registry+https://github.com/rust-lang/crates.io-index"
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            _write_lock(repo, [("libc", "0.2.150", reg), ("windows-sys", "0.52.0", reg)])
            host_meta = _make_metadata()

            def fake_meta(_root, *, filter_platform=None, no_deps=False):
                return (host_meta, None) if filter_platform else (None, "offline cache incomplete")

            with (
                mock.patch.object(check_deps, "host_triple", return_value="aarch64-apple-darwin"),
                mock.patch.object(check_deps, "load_cargo_metadata", side_effect=fake_meta),
                mock.patch.object(check_deps, "_registry_src_roots", return_value=[]),
            ):
                res = check_deps.audit_dependencies(repo)
            self.assertFalse(res["ok"])
            self.assertFalse(res["license_verification_complete"])
            self.assertEqual(res["violations"], [])
            self.assertEqual(res["unsupported_licenses"], [])
            self.assertEqual(len(res["unavailable_evidence"]), 1)
            self.assertEqual(res["unavailable_evidence"][0]["crate"], "windows-sys 0.52.0")

    def test_local_registry_manifest_parses_with_tomllib_and_flags_workspace_inheritance(self):
        reg = "registry+https://github.com/rust-lang/crates.io-index"
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            repo = root / "repo"
            repo.mkdir()
            cache = root / "cache/index"
            crate_dir = cache / "win-helper-0.1.0"
            crate_dir.mkdir(parents=True)
            (crate_dir / "Cargo.toml").write_text(
                '[package]\nname = "win-helper"\nversion = "0.1.0"\nlicense.workspace = true\n',
                encoding="utf-8",
            )
            _write_lock(repo, [("libc", "0.2.150", reg), ("win-helper", "0.1.0", reg)])
            host_meta = _make_metadata()

            def fake_meta(_root, *, filter_platform=None, no_deps=False):
                return (host_meta, None) if filter_platform else (None, "offline cache incomplete")

            with (
                mock.patch.object(check_deps, "host_triple", return_value="aarch64-apple-darwin"),
                mock.patch.object(check_deps, "load_cargo_metadata", side_effect=fake_meta),
                mock.patch.object(check_deps, "_registry_src_roots", return_value=[cache]),
            ):
                res = check_deps.audit_dependencies(repo)
            self.assertFalse(res["ok"])
            self.assertFalse(res["license_verification_complete"])
            self.assertEqual(len(res["unavailable_evidence"]), 1)
            self.assertIn("workspace", res["unavailable_evidence"][0]["reason"])

            # Empty license string with license-file must report unsupported license-file consistently.
            (crate_dir / "Cargo.toml").write_text(
                '[package]\nname = "win-helper"\nversion = "0.1.0"\nlicense = ""\nlicense-file = "LICENSE"\n',
                encoding="utf-8",
            )
            lic, unsupported_reason, unavailable_reason = check_deps.read_manifest_license(crate_dir / "Cargo.toml")
            self.assertIsNone(lic)
            self.assertIn("license-file", unsupported_reason or "")
            self.assertIsNone(unavailable_reason)

    def test_rejects_patch_crates_io_git_path_non_crates_registry_and_malformed_lock(self):
        reg = check_deps.CRATES_IO_REGISTRY
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            # 1. [patch.crates-io] git override on active crate keeps [dependencies] source as crates.io
            #    while Cargo.lock and resolved package record git+...
            _write_lock(repo, [("libc", "0.2.150", "git+https://example.invalid/libc.git")])
            meta_git_patch = _make_metadata(
                external_pkgs=[{
                    "id": "git+libc#0.2.150",
                    "name": "libc",
                    "version": "0.2.150",
                    "source": "git+https://example.invalid/libc.git",
                    "license": "MIT",
                }]
            )
            with (
                mock.patch.object(check_deps, "host_triple", return_value="aarch64-apple-darwin"),
                mock.patch.object(check_deps, "load_cargo_metadata", return_value=(meta_git_patch, None)),
            ):
                res = check_deps.audit_dependencies(repo)
            self.assertFalse(res["ok"])
            self.assertTrue(any("non-crates.io" in v for v in res["violations"]), res["violations"])

            # 2. [patch.crates-io] path override on a non-host crate leaves a sourceless package in Cargo.lock.
            _write_lock(repo, [("libc", "0.2.150", reg), ("windows-sys", "0.52.0", None)])
            meta_normal = _make_metadata()
            with (
                mock.patch.object(check_deps, "host_triple", return_value="aarch64-apple-darwin"),
                mock.patch.object(check_deps, "load_cargo_metadata", return_value=(meta_normal, None)),
            ):
                res = check_deps.audit_dependencies(repo)
            self.assertFalse(res["ok"])
            self.assertTrue(any("non-workspace path package rejected in Cargo.lock: windows-sys" in v for v in res["violations"]), res["violations"])

            # 3. Alternate registry URL (not crates.io) is rejected.
            _write_lock(repo, [("libc", "0.2.150", "registry+https://evil.invalid/index")])
            meta_alt_reg = _make_metadata(
                core_deps=[{"name": "libc", "source": "registry+https://evil.invalid/index"}],
                external_pkgs=[{
                    "id": "alt+libc#0.2.150",
                    "name": "libc",
                    "version": "0.2.150",
                    "source": "registry+https://evil.invalid/index",
                    "license": "MIT",
                }],
            )
            with (
                mock.patch.object(check_deps, "host_triple", return_value="aarch64-apple-darwin"),
                mock.patch.object(check_deps, "load_cargo_metadata", return_value=(meta_alt_reg, None)),
            ):
                res = check_deps.audit_dependencies(repo)
            self.assertFalse(res["ok"])
            self.assertTrue(any("non-crates.io" in v for v in res["violations"]), res["violations"])

            # 4. Malformed Cargo.lock package entry missing version produces a violation instead of silent skip.
            (repo / "Cargo.lock").write_text('version = 4\n\n[[package]]\nname = "broken"\n', encoding="utf-8")
            pkgs, errs = check_deps.load_lock_packages(repo / "Cargo.lock")
            self.assertEqual(pkgs, [])
            self.assertTrue(any("missing valid name/version" in e for e in errs))


class CargoAndWorkspaceTests(unittest.TestCase):
    def test_workspace_discovery_includes_members_excluded_by_default_members(self):
        members, err = check.discover_workspace_members(REPO_ROOT)
        self.assertIsNone(err)
        self.assertEqual(members, ["skein", "skein-app", "skein-shared"])

        meta_with_extra = _make_metadata(
            extra_workspace=[{"id": "path+skein-extra", "name": "skein-extra", "version": "0.4.0", "source": None, "dependencies": []}]
        )
        with mock.patch.object(check_deps, "load_cargo_metadata", return_value=(meta_with_extra, None)):
            members, err = check.discover_workspace_members(REPO_ROOT)
        self.assertIsNone(err)
        self.assertEqual(members, ["skein", "skein-app", "skein-shared", "skein-extra"])

    def test_cargo_parser_accepts_complete_run_including_doctest_names_with_spaces(self):
        stderr = (
            "     Running unittests src/lib.rs (target/debug/deps/skein)\n"
            "     Running tests/accounting_and_recovery.rs (target/debug/deps/acc)\n"
            "   Doc-tests skein\n"
        )
        stdout = (
            "running 1 test\n"
            "test unit_ok ... ok\n"
            "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s\n\n"
            "running 5 tests\n"
            "test pico_usd_amounts_are_exact_and_conserved ... ok\n"
            "test no_request_is_sent_without_user_input ... ok\n"
            "test disabled_storage_performs_no_io ... ok\n"
            "test invalid_settings_fail_closed ... ok\n"
            "test sigkill_at_every_step_is_recoverable ... ok\n"
            "test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s\n\n"
            "running 1 test\n"
            "test src/lib.rs - example (line 10) ... ok\n"
            "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s\n"
        )
        parsed = check.parse_cargo_test_output(stdout, stderr, 0, required_tests=check.REQUIRED_CORE_TESTS)
        self.assertTrue(parsed["ok"], parsed)
        self.assertEqual(parsed["passed"], 7)
        self.assertEqual(parsed["test_binaries"], 3)

    def test_cargo_parser_rejects_empty_ignored_filtered_missing_required_crashed_and_nonzero(self):
        base_stderr = "     Running unittests src/lib.rs (target/debug/deps/skein)\n"
        good_stdout = (
            "running 1 test\n"
            "test alpha ... ok\n"
            "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n"
        )

        # Empty suite.
        empty = check.parse_cargo_test_output(
            "running 0 tests\ntest result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n",
            base_stderr,
            0,
        )
        self.assertFalse(empty["ok"])
        self.assertTrue(any("no test passed" in v for v in empty["violations"]))

        # Ignored test (including `#[ignore = "reason"]` formatting).
        ignored = check.parse_cargo_test_output(
            "test a ... ok\ntest b ... ignored, needs network\ntest result: ok. 1 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out\n",
            base_stderr,
            0,
        )
        self.assertFalse(ignored["ok"])
        self.assertTrue(any("ignored" in v for v in ignored["violations"]))
        self.assertEqual(ignored["not_ok"], ["b"])

        # Filtered test.
        filtered = check.parse_cargo_test_output(
            "test a ... ok\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out\n",
            base_stderr,
            0,
        )
        self.assertFalse(filtered["ok"])
        self.assertTrue(any("filtered" in v for v in filtered["violations"]))

        # Crashed binary (two started, one reported result).
        crashed = check.parse_cargo_test_output(good_stdout, base_stderr + "     Running tests/other.rs (bin)\n", 0)
        self.assertFalse(crashed["ok"])
        self.assertTrue(any("2 test binaries started but 1 reported a result" in v for v in crashed["violations"]))

        # Plausible success output with non-zero exit status.
        nonzero = check.parse_cargo_test_output(good_stdout, base_stderr, 101)
        self.assertFalse(nonzero["ok"])
        self.assertTrue(any("exited with status 101" in v for v in nonzero["violations"]))

        # Missing required test and duplicate required test.
        missing_req = check.parse_cargo_test_output(good_stdout, base_stderr, 0, required_tests=("must_exist",))
        self.assertFalse(missing_req["ok"])
        self.assertTrue(any("must_exist" in v for v in missing_req["violations"]))

        dup_stdout = "test alpha ... ok\ntest alpha ... ok\ntest result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\n"
        dup_req = check.parse_cargo_test_output(dup_stdout, base_stderr, 0, required_tests=("alpha",))
        self.assertFalse(dup_req["ok"])
        self.assertTrue(any("passed 2 time(s)" in v for v in dup_req["violations"]))

        # Failure excerpt extraction.
        fail_stdout = (
            "test broken ... FAILED\n\n"
            "failures:\n\n"
            "---- broken stdout ----\n"
            "assertion failed: expected 1, got 2\n\n"
            "failures:\n"
            "    broken\n\n"
            "test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out\n"
        )
        failed = check.parse_cargo_test_output(fail_stdout, base_stderr, 101)
        self.assertFalse(failed["ok"])
        self.assertEqual(failed["not_ok"], ["broken"])
        self.assertIn("assertion failed: expected 1, got 2", failed["excerpt"])


class UnittestRunnerTests(unittest.TestCase):
    def _run_suite_code(self, code: str) -> dict:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            test_file = root / "test_sample.py"
            test_file.write_text(code, encoding="utf-8")
            return check.run_unittest_suite(
                test_file,
                repo_root=root,
                room=root,
                timeout_s=10,
                current_proc=[None],
                interrupted_sig=[],
            )

    def test_accepts_passing_unittest_suite_and_rejects_empty_failed_skipped_expected_failure_and_early_exit(self):
        # Verify dataclass works too (requires module registration in sys.modules).
        ok_res = self._run_suite_code(
            "from dataclasses import dataclass\nimport unittest\n"
            "@dataclass\nclass Item:\n    x: int\n"
            "class T(unittest.TestCase):\n    def test_one(self): self.assertEqual(Item(1).x, 1)\n"
        )
        self.assertEqual(ok_res["status"], "passed")
        self.assertEqual(ok_res["count"], 1)

        empty_res = self._run_suite_code("import unittest\n")
        self.assertEqual(empty_res["status"], "failed")
        self.assertIn("no tests ran", empty_res["detail"])

        skip_res = self._run_suite_code(
            "import unittest\nclass T(unittest.TestCase):\n    @unittest.skip('later')\n    def test_one(self): pass\n"
        )
        self.assertEqual(skip_res["status"], "failed")
        self.assertIn("skipped", skip_res["detail"])

        xfail_res = self._run_suite_code(
            "import unittest\nclass T(unittest.TestCase):\n    @unittest.expectedFailure\n    def test_one(self): self.fail('hidden')\n"
        )
        self.assertEqual(xfail_res["status"], "failed")
        self.assertIn("expected failure", xfail_res["detail"])

        fail_res = self._run_suite_code(
            "import unittest\nclass T(unittest.TestCase):\n    def test_one(self): self.fail('boom')\n"
        )
        self.assertEqual(fail_res["status"], "failed")
        self.assertIn("boom", fail_res["excerpt"])

        # A module that prints fake unittest OK text and calls os._exit(0) must still fail closed.
        fake_res = self._run_suite_code(
            "import os, sys\nprint('Ran 5 tests in 0.001s\\n\\nOK', file=sys.stderr)\nos._exit(0)\n"
        )
        self.assertEqual(fake_res["status"], "failed")
        self.assertIn("without structured results", fake_res["detail"])


class ProcessCleanupAndJsonIntegrityTests(unittest.TestCase):
    def test_run_process_timeout_kills_child_and_sigterm_ignoring_grandchild(self):
        with tempfile.TemporaryDirectory() as tmp:
            pid_file = Path(tmp) / "grandchild.pid"
            # Grandchild ignores SIGTERM while parent exits immediately on SIGTERM,
            # exercising group SIGKILL escalation after the direct child is already gone.
            grandchild_code = "import signal, time; signal.signal(signal.SIGTERM, signal.SIG_IGN); time.sleep(60)"
            script = (
                "import subprocess, sys, time; "
                f"p = subprocess.Popen([sys.executable, '-c', {grandchild_code!r}]); "
                f"open({str(pid_file)!r}, 'w').write(str(p.pid)); "
                "time.sleep(60)"
            )
            rc, _out, _err, timed_out = check.run_process(
                [sys.executable, "-c", script],
                cwd=Path(tmp),
                timeout_s=0.4,
                current_proc=[None],
                interrupted_sig=[],
                grace_s=0.2,
            )
            self.assertTrue(timed_out)
            self.assertIsNotNone(rc)
            self.assertTrue(pid_file.is_file(), "child did not launch grandchild before timeout")
            grandchild_pid = int(pid_file.read_text().strip())
            self.assertTrue(_wait_pid_dead(grandchild_pid), f"grandchild {grandchild_pid} survived timeout")

    def test_terminal_runner_timeout_cleans_up_grandchild_and_reports_valid_json(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            tests_dir = repo / "app/tests"
            tests_dir.mkdir(parents=True)
            pid_file = repo / "grandchild.pid"
            # check.py hangs after spawning a grandchild; real.py finishes cleanly.
            (tests_dir / "check.py").write_text(
                "import subprocess, sys, time\n"
                "p = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)'])\n"
                f"open({str(pid_file)!r}, 'w').write(str(p.pid))\n"
                "time.sleep(60)\n",
                encoding="utf-8",
            )
            (tests_dir / "real.py").write_text("print('ok    sample')\nprint('\\nall passed')\n", encoding="utf-8")

            proc = subprocess.run(
                [sys.executable, "-B", str(REPO_ROOT / "app/tests/run.py"), "--skip-build", "--keep-going", "--json", "--timeout", "0.5", "--repo", str(repo)],
                capture_output=True,
                text=True,
                timeout=15,
            )
            self.assertEqual(proc.returncode, 1, proc.stderr)
            report = json.loads(proc.stdout)
            self.assertFalse(report["ok"])
            statuses = {c["name"]: c["status"] for c in report["checks"]}
            self.assertEqual(statuses["app_pretend_tests"], "timed_out")
            self.assertEqual(statuses["app_real_tests"], "passed")
            self.assertTrue(pid_file.is_file())
            grandchild_pid = int(pid_file.read_text().strip())
            self.assertTrue(_wait_pid_dead(grandchild_pid), f"terminal runner grandchild {grandchild_pid} survived timeout")

    def test_check_interrupt_kills_child_group_cleans_tmpdir_and_writes_partial_json(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            repo = root / "repo"
            repo.mkdir()
            fake_bin = root / "bin"
            fake_bin.mkdir()
            pid_file = root / "child_grandchild.pid"
            tmpdir_file = root / "child_tmpdir.txt"
            out_json = root / "report.json"

            # Fake cargo child spawns a sleeping grandchild and records TMPDIR for cleanup checks.
            fake_cargo = fake_bin / "cargo"
            fake_cargo.write_text(
                f"#!{sys.executable}\n"
                "import os, subprocess, sys, time\n"
                "p = subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)'])\n"
                f"open({str(pid_file)!r}, 'w').write(str(p.pid))\n"
                f"open({str(tmpdir_file)!r}, 'w').write(os.environ.get('TMPDIR', ''))\n"
                "time.sleep(60)\n",
                encoding="utf-8",
            )
            fake_cargo.chmod(0o755)

            env = {**os.environ, "PATH": f"{fake_bin}:{os.environ.get('PATH', '')}"}
            proc = subprocess.Popen(
                [sys.executable, "-B", str(REPO_ROOT / "scripts/check.py"), "--json", "--out", str(out_json), "--repo", str(repo)],
                env=env,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
            )
            deadline = time.monotonic() + 5.0
            while not (pid_file.is_file() and tmpdir_file.is_file()) and time.monotonic() < deadline:
                time.sleep(0.05)
            self.assertTrue(pid_file.is_file(), "fake cargo did not start")

            proc.send_signal(signal.SIGINT)
            stdout, stderr = proc.communicate(timeout=10)

            self.assertEqual(proc.returncode, 128 + signal.SIGINT, stderr)
            grandchild_pid = int(pid_file.read_text().strip())
            self.assertTrue(_wait_pid_dead(grandchild_pid), f"grandchild {grandchild_pid} survived SIGINT")

            child_tmpdir = Path(tmpdir_file.read_text().strip())
            self.assertFalse(child_tmpdir.exists(), f"temporary directory {child_tmpdir} was not cleaned up")

            # stdout must be pure valid JSON despite progress/interruption lines on stderr.
            report = json.loads(stdout)
            self.assertFalse(report["ok"])
            self.assertTrue(report["interrupted"])
            self.assertEqual(json.loads(out_json.read_text(encoding="utf-8")), report)
            self.assertIn("INTERRUPTED", stderr)
            self.assertIn("Verification interrupted", stderr)

    def test_json_output_integrity_and_keep_going_during_progress_reporting(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            repo = root / "repo"
            repo.mkdir()
            (repo / "scripts").mkdir()
            fake_bin = root / "bin"
            fake_bin.mkdir()
            out_json = root / "out.json"

            # Fake cargo: `fmt` fails, `clippy` passes; verifies fail-fast vs --keep-going and pure JSON stdout.
            fake_cargo = fake_bin / "cargo"
            fake_cargo.write_text(
                f"#!{sys.executable}\n"
                "import sys\n"
                "if len(sys.argv) > 1 and sys.argv[1] == 'fmt':\n"
                "    print('Diff in src/lib.rs', file=sys.stderr)\n"
                "    sys.exit(1)\n"
                "sys.exit(0)\n",
                encoding="utf-8",
            )
            fake_cargo.chmod(0o755)
            env = {**os.environ, "PATH": f"{fake_bin}:{os.environ.get('PATH', '')}"}

            # Default fail-fast stops after fmt fails.
            proc = subprocess.run(
                [sys.executable, "-B", str(REPO_ROOT / "scripts/check.py"), "--json", "--out", str(out_json), "--repo", str(repo)],
                env=env,
                capture_output=True,
                text=True,
                timeout=15,
            )
            self.assertEqual(proc.returncode, 1)
            report = json.loads(proc.stdout)
            self.assertEqual(json.loads(out_json.read_text(encoding="utf-8")), report)
            self.assertFalse(report["ok"])
            self.assertEqual([c["name"] for c in report["checks"]], ["fmt"])
            self.assertIn("Checking formatting ... FAILED", proc.stderr)
            self.assertIn("Repeat with:", proc.stderr)

            # With --keep-going, clippy still runs after fmt fails, and stdout stays pure JSON.
            proc_kg = subprocess.run(
                [sys.executable, "-B", str(REPO_ROOT / "scripts/check.py"), "--json", "--keep-going", "--repo", str(repo)],
                env=env,
                capture_output=True,
                text=True,
                timeout=15,
            )
            self.assertEqual(proc_kg.returncode, 1)
            report_kg = json.loads(proc_kg.stdout)
            names_kg = [c["name"] for c in report_kg["checks"]]
            self.assertEqual(names_kg[:2], ["fmt", "clippy"])
            self.assertEqual(report_kg["checks"][0]["status"], "failed")
            self.assertEqual(report_kg["checks"][1]["status"], "passed")


class TerminalRunnerTests(unittest.TestCase):
    def test_parse_terminal_suite_output_accepts_clean_run(self):
        ok, count, problems = app_run.parse_terminal_suite_output("ok    first\nok    second\n\nall passed\n", "", 0)
        self.assertTrue(ok, problems)
        self.assertEqual(count, 2)
        self.assertEqual(problems, [])

    def test_parse_terminal_suite_output_rejects_empty_failed_truncated_and_nonzero(self):
        cases = [
            ("empty run", "\nall passed\n", 0, "no checks reported ok"),
            ("nonzero with ok output", "ok    first\n\nall passed\n", 1, "exited with status 1"),
            ("truncated output", "ok    first\n", 0, "missing final 'all passed' summary"),
            ("fail line with zero exit", "ok    first\nFAIL  second\n\nall passed\n", 0, "1 check(s) failed"),
            ("not all passed suffix", "ok    first\n\nnot all passed\n", 0, "missing final 'all passed' summary"),
        ]
        for label, stdout, rc, expected in cases:
            with self.subTest(case=label):
                ok, _count, problems = app_run.parse_terminal_suite_output(stdout, "", rc)
                self.assertFalse(ok)
                self.assertTrue(any(expected in p for p in problems), problems)

    def test_missing_tmux_and_invalid_timeout_fail_closed(self):
        with mock.patch.object(app_run.shutil, "which", return_value=None):
            report, code = app_run.run_app_suites(REPO_ROOT)
        self.assertEqual(code, 1)
        self.assertFalse(report["ok"])
        self.assertEqual(report["checks"][0]["name"], "app_tmux")

        for bad in (float("nan"), float("inf"), 0.0, -5.0):
            with self.subTest(timeout=bad):
                with self.assertRaises(ValueError):
                    app_run.run_app_suites(REPO_ROOT, timeout_s=bad)

    def test_validate_app_report_rejects_truncated_and_malformed_reports(self):
        truncated = {"ok": True, "interrupted": False, "checks": [{"name": "app_build_release", "status": "passed"}]}
        _checks, err = check._validate_app_report(truncated, 0)
        self.assertIsNotNone(err)
        self.assertIn("omitted required check", err or "")

        malformed = {"ok": True, "interrupted": False, "checks": ["not-a-dict"]}
        _checks, err = check._validate_app_report(malformed, 0)
        self.assertIsNotNone(err)
        self.assertIn("malformed check entry", err or "")

    def test_unwrap_soft_wrapped_reconstructs_long_tmpdir_paths_and_preserves_newlines(self):
        # Load unwrap_soft_wrapped via AST/exec of the standalone function or source to avoid
        # triggering app/tests/check.py's module-level tmux temp dir creation.
        src = (REPO_ROOT / "app/tests/real.py").read_text(encoding="utf-8")
        start = src.index("def unwrap_soft_wrapped(text):")
        end = src.index("\n\nclass Window(", start)
        ns: dict = {"re": __import__("re")}
        exec(src[start:end], ns)
        unwrap = ns["unwrap_soft_wrapped"]

        long_dir = "/private/var/folders/aa/example000000000000000000000000/T/long-tmpdir-regression-fixture-0123456789-abcdefghijklmnopqrstuvwxyz"
        screen = (
            f"  % Why no {long_dir}/         01:43\n"
            f"    work/out.\n"
            f"    png and {long_dir}/\n"
            f"    work/at\\\n"
            f"    7.31 PM.png\n"
            f"\n"
            f"    command: {long_dir}/\n"
            f"    mock-mcp.py\n"
            f"    args: (none)\n"
            f"    env_allow: (none)\n"
            f"    timeout: 10 s\n"
            f"    Enter approves · Esc cancels\n"
        )
        reconstructed = unwrap(screen)
        self.assertIn(f"{long_dir}/work/out.png and {long_dir}/work/at\\7.31 PM.png", reconstructed)
        self.assertIn(f"command: {long_dir}/mock-mcp.py\n", reconstructed)
        self.assertIn("\n    args: (none)\n    env_allow: (none)\n    timeout: 10 s\n    Enter approves · Esc cancels", reconstructed)

        # Wrapping at whitespace right after a complete path preserves the separating space.
        word_boundary = (
            f"  % Why no {long_dir}/work/out.png         01:43\n"
            f"    and {long_dir}/work/other.png\n"
        )
        self.assertIn(f"{long_dir}/work/out.png and {long_dir}/work/other.png", unwrap(word_boundary))


class MeasurementTests(unittest.TestCase):
    def test_measure_reports_sources_missing_binaries_and_unavailable_deps_honestly(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            (repo / "src").mkdir()
            (repo / "app/src").mkdir(parents=True)
            (repo / "shared/src").mkdir(parents=True)
            (repo / "src/lib.rs").write_text("// comment\nfn main() {}\n\n", encoding="utf-8")
            (repo / "app/src/main.rs").write_text("fn main() {}\n", encoding="utf-8")
            (repo / "shared/src/lib.rs").write_text("pub fn x() {}\n", encoding="utf-8")
            fake_deps = {
                "host": "aarch64-apple-darwin",
                "direct_dependencies": {"skein": ["libc"], "skein-app": [], "skein-shared": []},
                "active_host_external_count": 1,
                "cargo_lock_external_count": 1,
                "violations": [],
            }
            with mock.patch.object(measure.check_deps, "audit_dependencies", return_value=fake_deps):
                data = measure.collect_measurements(repo)
            self.assertEqual(data["sources"]["core"]["physical_lines"], 3)
            self.assertEqual(data["sources"]["core"]["code_lines"], 1)
            self.assertEqual(data["sources"]["shared"]["physical_lines"], 1)
            self.assertEqual(data["total_rust_physical_lines"], 5)
            self.assertIsNone(data["release_binary_bytes"]["skein"])
            self.assertIsNone(data["release_binary_bytes"]["skein-app"])

            failed_deps = check_deps._fail_result(None, "could not determine rustc host triple")
            with mock.patch.object(measure.check_deps, "audit_dependencies", return_value=failed_deps):
                bad_data = measure.collect_measurements(repo)
            self.assertIsNone(bad_data["dependencies"]["direct"])
            self.assertIsNone(bad_data["dependencies"]["active_host_external_crates"])
            self.assertIsNone(bad_data["dependencies"]["cargo_lock_external_crates"])
            self.assertIn("rustc host triple", bad_data["dependencies"]["error"])


if __name__ == "__main__":
    unittest.main()
