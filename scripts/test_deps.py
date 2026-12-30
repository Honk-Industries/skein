#!/usr/bin/env python3
"""Offline regression tests for workspace dependency and SPDX license policy (`scripts/check_deps.py`)."""
from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SCRIPTS_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPTS_DIR.parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

import check_deps  # noqa: E402


def _make_metadata(
    *,
    core_deps: list[dict] | None = None,
    app_deps: list[dict] | None = None,
    shared_deps: list[dict] | None = None,
    extra_workspace: list[dict] | None = None,
    external_pkgs: list[dict] | None = None,
) -> dict:
    """Build a minimal cargo metadata v1 payload for dependency-audit tests."""
    reg = check_deps.CRATES_IO_REGISTRY
    if core_deps is None:
        core_deps = [{"name": "libc", "source": reg}, {"name": "skein-shared", "source": None}]
    if app_deps is None:
        app_deps = [{"name": "libc", "source": reg}, {"name": "skein-shared", "source": None}]
    if shared_deps is None:
        shared_deps = []
    if external_pkgs is None:
        external_pkgs = [
            {
                "id": "registry+libc#0.2.150",
                "name": "libc",
                "version": "0.2.150",
                "source": reg,
                "license": "MIT OR Apache-2.0",
            }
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

    def test_rejects_unallowlisted_direct_dep_in_shared_and_non_crates_deps(self):
        reg = check_deps.CRATES_IO_REGISTRY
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
        reg = check_deps.CRATES_IO_REGISTRY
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
        reg = check_deps.CRATES_IO_REGISTRY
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
        reg = check_deps.CRATES_IO_REGISTRY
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
            self.assertTrue(
                any("non-workspace path package rejected in Cargo.lock: windows-sys" in v for v in res["violations"]),
                res["violations"],
            )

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


if __name__ == "__main__":
    unittest.main()
