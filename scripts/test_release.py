#!/usr/bin/env python3
"""Offline regression tests for release publication safety, failure recovery, workspace version
inheritance, and targeted Homebrew upgrades (Python 3 stdlib only)."""
from __future__ import annotations

import hashlib
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SCRIPTS_DIR = Path(__file__).resolve().parent
sys.path.insert(0, str(SCRIPTS_DIR))
import release  # noqa: E402


def write_workspace(root: Path, version: str = "0.2.0", app_override: str | None = None) -> None:
    """Write a minimal Cargo workspace whose members inherit the `[workspace.package]` version."""
    (root / "app").mkdir(parents=True, exist_ok=True)
    (root / "shared").mkdir(parents=True, exist_ok=True)
    (root / "Cargo.toml").write_text(
        f'[package]\nname = "skein"\nversion.workspace = true\n\n'
        f'[workspace]\nmembers = ["app", "shared"]\n\n'
        f'[workspace.package]\nauthors = ["skein"]\nversion = "{version}"\n',
        encoding="utf-8",
    )
    app_ver = f'version = "{app_override}"' if app_override else "version.workspace = true"
    (root / "app/Cargo.toml").write_text(
        f'[package]\nname = "skein-app"\n{app_ver}\n',
        encoding="utf-8",
    )
    (root / "shared/Cargo.toml").write_text(
        '[package]\nname = "skein-shared"\nversion.workspace = true\n',
        encoding="utf-8",
    )


class ReleaseSafetyTests(unittest.TestCase):
    def test_workspace_version_inheritance_enforces_single_source_of_truth(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_workspace(root, version="0.3.1")
            self.assertEqual(release.version_of(root, ["v0.3.1"]), "0.3.1")
            with self.assertRaises(SystemExit) as ctx:
                release.version_of(root, ["v0.3.0"])
            self.assertIn("differ from workspace version", str(ctx.exception))

            write_workspace(root, version="0.3.1", app_override="0.3.1")
            with self.assertRaises(SystemExit) as ctx:
                release.workspace_version(root)
            self.assertIn("version.workspace = true", str(ctx.exception))

            write_workspace(root, version="01.2.3")
            with self.assertRaises(SystemExit) as ctx:
                release.workspace_version(root)
            self.assertIn("is not a normal semantic version X.Y.Z", str(ctx.exception))

    def test_bump_rejects_versions_outside_normal_semantic_versioning(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_workspace(root, version="0.2.0")
            for version in ("01.2.3", "0.02.3", "0.2.03", "1.2", "v1.2.3", "1.2.3-alpha", "1.2.3+build"):
                with self.subTest(version=version), self.assertRaises(SystemExit) as ctx:
                    release.bump(version, root=root)
                self.assertIn("expected normal semantic version X.Y.Z", str(ctx.exception))
            self.assertEqual(release.workspace_version(root), "0.2.0")

    def test_bump_updates_only_workspace_package_version_and_rejects_noop(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_workspace(root, version="0.2.0")
            with (
                mock.patch.object(release, "require_clean_tree"),
                mock.patch.object(release.subprocess, "run") as mock_sub,
            ):
                release.bump("0.2.1", root=root)
                self.assertEqual(release.workspace_version(root), "0.2.1")
                mock_sub.assert_called_once_with(["cargo", "check", "--offline", "--workspace"], cwd=root, check=True)

                with self.assertRaises(SystemExit) as ctx:
                    release.bump("0.2.1", root=root)
                self.assertIn("already 0.2.1", str(ctx.exception))

    def test_dry_run_rejects_verification_overrides(self):
        # Use a private copy so a regression cannot start a real release.
        with tempfile.TemporaryDirectory() as tmp:
            script = Path(tmp) / "release.py"
            script.write_bytes(Path(release.__file__).read_bytes())
            for option in ["--verified", "--verify-cmd"]:
                cmd = [sys.executable, str(script), "--publish", "--dry-run", option, "true"]
                result = subprocess.run(cmd, cwd=tmp, capture_output=True, text=True)
                self.assertEqual(result.returncode, 2, result)
                self.assertIn("unrecognized arguments", result.stderr)
                self.assertIn(option, result.stderr)

    def test_verification_requires_mandoc(self):
        with (
            mock.patch.object(release.shutil, "which", return_value=None),
            mock.patch.object(release.subprocess, "run") as run,
            self.assertRaisesRegex(SystemExit, "mandoc is required"),
        ):
            release.run_release_verification("a" * 40)
        run.assert_not_called()

    def test_verification_checks_the_selected_commit_in_isolation(self):
        # Use a local repository and a tiny gate emitting valid structured JSON.
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            (root / "scripts").mkdir()
            gate = root / "scripts/check.py"
            passing_checks = [{"name": n, "status": "passed"} for n in release.REQUIRED_RELEASE_CHECKS]
            gate.write_text(
                "import json\nfrom pathlib import Path\n"
                "assert not Path('ignored').exists()\n"
                f"print(json.dumps({{'ok': True, 'interrupted': False, 'checks': {passing_checks!r}}}))\n",
                encoding="utf-8",
            )
            (root / ".gitignore").write_text("ignored\n")
            (root / "ignored").touch()
            (root / "skein.1").write_text("manual\n")

            def git(*args):
                return release.run("git", "-c", "user.name=Skein", "-c", "user.email=test@example.org",
                                   "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", *args, cwd=root)

            git("init", "-q", "-b", "main")
            git("add", ".")
            git("commit", "-qm", "initial")
            commit = release.release_commit(root)
            checks = []
            real_verify = release._run_verification_cmd

            def observe(cmd, cwd):
                self.assertNotEqual(cwd, root)
                self.assertEqual(release.release_commit(cwd), commit)
                checks.append(cmd)
                return real_verify(cmd, cwd)

            with (mock.patch.object(release.shutil, "which", return_value="mandoc"),
                  mock.patch.object(release, "_run_verification_cmd", side_effect=observe)):
                release.run_release_verification(commit, root)
                self.assertEqual(checks, [[sys.executable, "-B", "scripts/check.py", "--json"]])
                git("commit", "--allow-empty", "-qm", "moved")
                with self.assertRaisesRegex(SystemExit, "main changed"):
                    release.run_release_verification(commit, root)
                self.assertEqual(len(checks), 1)

    def test_release_verification_rejects_incomplete_skipped_interrupted_or_malformed_reports(self):
        complete = [{"name": n, "status": "passed"} for n in release.REQUIRED_RELEASE_CHECKS]
        # Baseline valid report passes.
        release._validate_verification_report(json.dumps({"ok": True, "interrupted": False, "checks": complete}))

        # Reject invalid JSON, ok=False, interrupted=True, missing mandatory check, duplicates, or non-passed check.
        bad_payloads = [
            ("invalid json", "not json", "invalid JSON"),
            ("ok false", json.dumps({"ok": False, "interrupted": False, "checks": complete}), "did not pass cleanly"),
            ("interrupted true", json.dumps({"ok": True, "interrupted": True, "checks": complete}), "did not pass cleanly"),
            ("missing mandatory check", json.dumps({"ok": True, "interrupted": False, "checks": [c for c in complete if c["name"] != "shared_tests"]}), "omitted mandatory check"),
            ("duplicate check", json.dumps({"ok": True, "interrupted": False, "checks": complete + [{"name": "fmt", "status": "passed"}]}), "duplicate check entry"),
            ("skipped check", json.dumps({"ok": True, "interrupted": False, "checks": [{"name": c["name"], "status": "skipped" if c["name"] == "manual" else "passed"} for c in complete]}), "did not pass"),
            ("failed extra check", json.dumps({"ok": True, "interrupted": False, "checks": complete + [{"name": "crate_tests_extra", "status": "failed"}]}), "did not pass"),
        ]
        for label, raw, pattern in bad_payloads:
            with self.subTest(case=label):
                with self.assertRaisesRegex(SystemExit, pattern):
                    release._validate_verification_report(raw)

    def test_failed_checks_prevent_builds_and_publication(self):
        for dry_run in (True, False):
            with (
                mock.patch.object(release, "release_commit", return_value="a" * 40),
                mock.patch.object(release, "run", side_effect=["host: aarch64-apple-darwin", ""]),
                mock.patch.object(release, "version_of", return_value="0.2.0"),
                mock.patch.object(release, "run_release_verification",
                                  side_effect=subprocess.CalledProcessError(1, "scripts/check.py")) as verify,
                mock.patch.object(release, "make") as make,
                mock.patch.object(release.subprocess, "run") as run,
                self.assertRaises(subprocess.CalledProcessError),
            ):
                release.publish(dry_run, False, release.DEFAULT_TAP_REPO, None)
            verify.assert_called_once_with("a" * 40, root=release.ROOT)
            make.assert_not_called()
            run.assert_not_called()

    def test_publication_stops_if_main_moves_after_building(self):
        commit = "a" * 40
        with (
            mock.patch.object(release, "release_commit", side_effect=[commit, "b" * 40]),
            mock.patch.object(release, "run", side_effect=["host: aarch64-apple-darwin", ""]),
            mock.patch.object(release, "version_of", return_value="0.2.0"),
            mock.patch.object(release, "run_release_verification"),
            mock.patch.object(release, "make") as make,
            mock.patch.object(release, "check", return_value=False),
            mock.patch.object(release, "formula"),
            mock.patch.object(release.subprocess, "run") as run,
            self.assertRaisesRegex(SystemExit, "main changed"),
        ):
            release.publish(False, False, release.DEFAULT_TAP_REPO, None)
        self.assertEqual(make.call_args.kwargs, {"twice": True, "revision": commit})
        run.assert_not_called()

    def test_ensure_tag_verifies_existing_local_and_remote_tags(self):
        head = "a" * 40
        other = "b" * 40

        # Existing local + remote tag matching HEAD succeeds without recreating or pushing.
        with (
            mock.patch.object(release.subprocess, "run") as mock_sub,
            mock.patch.object(release, "run") as mock_run,
        ):
            mock_sub.return_value = subprocess.CompletedProcess([], 0, "", "")
            mock_run.side_effect = [
                f"{head}\n",
                f"{other}\trefs/tags/v0.2.0\n{head}\trefs/tags/v0.2.0^{{}}\n",
            ]
            release.ensure_tag("v0.2.0", head, "0.2.0")
            self.assertEqual(mock_sub.call_count, 1)

        # A missing local tag with a matching remote tag fetches that tag, and mints nothing.
        with (
            mock.patch.object(release.subprocess, "run") as mock_sub,
            mock.patch.object(release, "run", return_value=f"{head}\trefs/tags/v0.2.0^{{}}\n"),
        ):
            mock_sub.side_effect = [
                subprocess.CompletedProcess([], 1, "", ""),
                subprocess.CompletedProcess([], 0, "", ""),
            ]
            release.ensure_tag("v0.2.0", head, "0.2.0")
            self.assertEqual(
                mock_sub.call_args_list[1].args[0],
                ["git", "fetch", "origin", "refs/tags/v0.2.0:refs/tags/v0.2.0"],
            )

        # Local tag pointing at another commit fails closed.
        with (
            mock.patch.object(release.subprocess, "run") as mock_sub,
            mock.patch.object(release, "run", return_value=f"{other}\n"),
        ):
            mock_sub.return_value = subprocess.CompletedProcess([], 0, "", "")
            with self.assertRaises(SystemExit) as ctx:
                release.ensure_tag("v0.2.0", head, "0.2.0")
            self.assertIn("local tag v0.2.0 points to", str(ctx.exception))

        # Remote tag pointing at another commit fails closed.
        with (
            mock.patch.object(release.subprocess, "run") as mock_sub,
            mock.patch.object(release, "run", return_value=f"{other}\trefs/tags/v0.2.0^{{}}\n"),
        ):
            mock_sub.return_value = subprocess.CompletedProcess([], 1, "", "")
            with self.assertRaises(SystemExit) as ctx:
                release.ensure_tag("v0.2.0", head, "0.2.0")
            self.assertIn("remote tag v0.2.0 points to", str(ctx.exception))

    def test_verify_existing_release_reuses_matching_and_rejects_mismatched_assets(self):
        with tempfile.TemporaryDirectory() as tmp:
            room = Path(tmp)
            archive = room / "skein-0.2.0-macos-arm64.tar.gz"
            archive.write_bytes(b"identical-archive-bytes")
            sha = hashlib.sha256(archive.read_bytes()).hexdigest()

            def fake_download(cmd, **_kwargs):
                dest = Path(cmd[cmd.index("--dir") + 1])
                (dest / archive.name).write_bytes(b"identical-archive-bytes")
                (dest / "SHA256SUMS").write_text(f"{sha}  {archive.name}\n", encoding="utf-8")
                return subprocess.CompletedProcess(cmd, 0)

            good_meta = {
                "isDraft": False,
                "assets": [{"name": archive.name}, {"name": "SHA256SUMS"}],
            }
            with mock.patch.object(release.subprocess, "run", side_effect=fake_download):
                release.verify_existing_release("v0.2.0", archive, sha, room, meta=good_meta)

            # Draft release is rejected.
            draft_meta = {"isDraft": True, "assets": [{"name": archive.name}, {"name": "SHA256SUMS"}]}
            with self.assertRaises(SystemExit) as ctx:
                release.verify_existing_release("v0.2.0", archive, sha, room, meta=draft_meta)
            self.assertIn("still a draft", str(ctx.exception))

            # Missing SHA256SUMS asset is rejected.
            partial_meta = {"isDraft": False, "assets": [{"name": archive.name}]}
            with self.assertRaises(SystemExit) as ctx:
                release.verify_existing_release("v0.2.0", archive, sha, room, meta=partial_meta)
            self.assertIn("missing required asset", str(ctx.exception))

            # Tampered archive bytes fail checksum verification.
            def bad_download(cmd, **_kwargs):
                dest = Path(cmd[cmd.index("--dir") + 1])
                (dest / archive.name).write_bytes(b"tampered-archive-bytes")
                (dest / "SHA256SUMS").write_text(f"{sha}  {archive.name}\n", encoding="utf-8")
                return subprocess.CompletedProcess(cmd, 0)

            with mock.patch.object(release.subprocess, "run", side_effect=bad_download):
                with self.assertRaises(SystemExit) as ctx:
                    release.verify_existing_release("v0.2.0", archive, sha, room, meta=good_meta)
                self.assertIn("does not match rebuilt archive", str(ctx.exception))

            # Conflicting SHA256SUMS lines are rejected.
            def bad_sums_download(cmd, **_kwargs):
                dest = Path(cmd[cmd.index("--dir") + 1])
                (dest / archive.name).write_bytes(b"identical-archive-bytes")
                other_sha = "0" * 64
                (dest / "SHA256SUMS").write_text(
                    f"{sha}  {archive.name}\n{other_sha}  {archive.name}\n",
                    encoding="utf-8",
                )
                return subprocess.CompletedProcess(cmd, 0)

            with mock.patch.object(release.subprocess, "run", side_effect=bad_sums_download):
                with self.assertRaises(SystemExit) as ctx:
                    release.verify_existing_release("v0.2.0", archive, sha, room, meta=good_meta)
                self.assertIn("conflicting digests", str(ctx.exception))

    def test_ensure_release_fails_closed_on_unexpected_gh_errors(self):
        with tempfile.TemporaryDirectory() as tmp:
            room = Path(tmp)
            archive = room / "skein-0.2.0-macos-arm64.tar.gz"
            archive.write_bytes(b"archive")
            with mock.patch.object(
                release.subprocess,
                "run",
                return_value=subprocess.CompletedProcess([], 1, "", "HTTP 401: Bad credentials"),
            ) as mock_sub:
                with self.assertRaises(SystemExit) as ctx:
                    release.ensure_release("v0.2.0", "0.2.0", archive, room, None, room)
                self.assertIn("could not inspect GitHub release", str(ctx.exception))
                self.assertEqual(mock_sub.call_count, 1)

    def test_publish_refuses_non_private_tap_before_mutating_remote(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_workspace(root, version="0.2.0")
            archive = root / "skein-0.2.0-macos-arm64.tar.gz"
            archive.write_bytes(b"archive")
            mutating_calls = []

            def fake_run(*cmd, **_kwargs):
                if cmd[:3] == ("git", "rev-parse", "--abbrev-ref"):
                    return "main\n"
                if cmd[:2] == ("rustc", "-vV"):
                    return "host: aarch64-apple-darwin\n"
                if cmd[:3] == ("git", "rev-parse", "HEAD"):
                    return ("a" * 40) + "\n"
                if cmd[:3] == ("git", "tag", "--points-at"):
                    return ""
                if cmd[:3] == ("gh", "repo", "view"):
                    return json.dumps({"isPrivate": False})
                raise AssertionError(f"unexpected run call: {cmd}")

            def fake_sub(cmd, **_kwargs):
                if cmd[:2] == ["git", "push"] or cmd[:2] == ["git", "tag"] or cmd[:3] == ["gh", "release", "create"]:
                    mutating_calls.append(cmd)
                return subprocess.CompletedProcess(cmd, 0, "", "")

            with (
                mock.patch.object(release, "require_clean_tree"),
                mock.patch.object(release, "run", side_effect=fake_run),
                mock.patch.object(release, "run_release_verification"),
                mock.patch.object(release, "make", return_value=archive),
                mock.patch.object(release, "check", return_value=False),
                mock.patch.object(release, "formula", return_value="class Skein < Formula\nend\n"),
                mock.patch.object(release.subprocess, "run", side_effect=fake_sub),
            ):
                with self.assertRaises(SystemExit) as ctx:
                    release.publish(False, False, release.DEFAULT_TAP_REPO, None, root=root)
                self.assertIn("refusing to update non-private tap", str(ctx.exception))
                self.assertEqual(mutating_calls, [])

    def test_targeted_homebrew_upgrade_avoids_global_brew_update(self):
        with tempfile.TemporaryDirectory() as tmp:
            tap_dir = Path(tmp) / "homebrew-tap"
            tap_dir.mkdir()
            calls = []

            def fake_sub(cmd, **kwargs):
                calls.append((cmd, kwargs.get("env", {}).get("HOMEBREW_NO_AUTO_UPDATE")))
                if cmd[:3] == ["brew", "list", "--versions"]:
                    return subprocess.CompletedProcess(cmd, 0, "skein 0.1.9\n", "")
                return subprocess.CompletedProcess(cmd, 0, "", "")

            with (
                mock.patch.object(release, "run", return_value=f"{tap_dir}\n"),
                mock.patch.object(release.subprocess, "run", side_effect=fake_sub),
            ):
                release.upgrade_homebrew("0.2.0")

            cmds = [c[0] for c in calls]
            self.assertNotIn(["brew", "update"], cmds)
            self.assertIn(["git", "-C", str(tap_dir), "pull", "--ff-only"], cmds)
            self.assertIn(["brew", "upgrade", release.DEFAULT_FORMULA_REF], cmds)
            self.assertIn(["brew", "test", release.DEFAULT_FORMULA_REF], cmds)
            self.assertTrue(all(flag == "1" for _, flag in calls))

            # Same installed version uses targeted reinstall without global update.
            calls.clear()

            def fake_same(cmd, **kwargs):
                calls.append((cmd, kwargs.get("env", {}).get("HOMEBREW_NO_AUTO_UPDATE")))
                if cmd[:3] == ["brew", "list", "--versions"]:
                    return subprocess.CompletedProcess(cmd, 0, "skein 0.2.0\n", "")
                return subprocess.CompletedProcess(cmd, 0, "", "")

            with (
                mock.patch.object(release, "run", return_value=f"{tap_dir}\n"),
                mock.patch.object(release.subprocess, "run", side_effect=fake_same),
            ):
                release.upgrade_homebrew("0.2.0")

            cmds = [c[0] for c in calls]
            self.assertIn(["brew", "reinstall", release.DEFAULT_FORMULA_REF], cmds)
            self.assertNotIn(["brew", "update"], cmds)


if __name__ == "__main__":
    unittest.main()
