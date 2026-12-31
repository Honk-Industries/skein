#!/usr/bin/env python3
"""Offline regression tests for release artifact construction (`scripts/release.py`)
and publication safety (`scripts/publish.sh`) via the real shell interface.
"""
from __future__ import annotations

import hashlib
import json
import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

SCRIPTS_DIR = Path(__file__).resolve().parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

import release  # noqa: E402

PUBLISH_SH = SCRIPTS_DIR / "publish.sh"


def write_workspace(root: Path, version: str = "0.2.0", app_override: str | None = None) -> None:
    """Write a minimal Cargo workspace whose members inherit `[workspace.package].version`."""
    (root / "app").mkdir(parents=True, exist_ok=True)
    (root / "shared").mkdir(parents=True, exist_ok=True)
    (root / "Cargo.toml").write_text(
        f'[package]\nname = "skein"\nversion.workspace = true\n\n'
        f'[workspace]\nmembers = ["app", "shared"]\n\n'
        f'[workspace.package]\nauthors = ["skein"]\nversion = "{version}"\n',
        encoding="utf-8",
    )
    app_ver = f'version = "{app_override}"' if app_override else "version.workspace = true"
    (root / "app/Cargo.toml").write_text(f'[package]\nname = "skein-app"\n{app_ver}\n', encoding="utf-8")
    (root / "shared/Cargo.toml").write_text('[package]\nname = "skein-shared"\nversion.workspace = true\n', encoding="utf-8")


def _git(cwd: Path, *args: str) -> str:
    return subprocess.run(
        [
            "git",
            "-c", "user.name=Skein",
            "-c", "user.email=test@example.org",
            "-c", "commit.gpgsign=false",
            "-c", "core.hooksPath=/dev/null",
            *args,
        ],
        cwd=cwd,
        check=True,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    ).stdout


def _write_exec(path: Path, body: str) -> Path:
    path.write_text(body, encoding="utf-8")
    path.chmod(0o755)
    return path


def _make_publish_repo(
    tmp: Path,
    *,
    version: str = "0.2.0",
    check_sh_body: str = "#!/bin/sh\nset -eu\ntest ! -e ignored\n",
    archive_bytes: bytes = b"identical-archive-bytes",
    test_archive_body: str = "#!/usr/bin/env python3\nimport sys\nsys.exit(0)\n",
    move_main_after_build: bool = False,
) -> tuple[Path, Path, Path, str, str]:
    """Create a real local Git repo + bare origin + fast script shims for testing `publish.sh`."""
    origin = tmp / "origin.git"
    _git(tmp, "init", "--bare", "-q", str(origin))

    repo = tmp / "repo"
    repo.mkdir()
    _git(repo, "init", "-q", "-b", "main")
    _git(repo, "remote", "add", "origin", str(origin))
    write_workspace(repo, version=version)
    (repo / ".gitignore").write_text("ignored\n", encoding="utf-8")
    (repo / "ignored").touch()
    (repo / "skein.1").write_text("manual\n", encoding="utf-8")

    scripts = repo / "scripts"
    scripts.mkdir()
    _write_exec(scripts / "publish.sh", PUBLISH_SH.read_text(encoding="utf-8"))
    _write_exec(scripts / "check.sh", check_sh_body)
    _write_exec(scripts / "test_archive.py", test_archive_body)

    digest = hashlib.sha256(archive_bytes).hexdigest()
    archive_name = f"skein-{version}-macos-arm64.tar.gz"
    build_log = tmp / "release_calls.log"
    _write_exec(
        scripts / "release.py",
        f"#!{sys.executable}\n"
        "import hashlib, json, subprocess, sys\n"
        "from pathlib import Path\n"
        f"sys.path.insert(0, {str(SCRIPTS_DIR)!r})\n"
        "import release as real_release\n"
        f"open({str(build_log)!r}, 'a').write(json.dumps(sys.argv[1:]) + '\\n')\n"
        "args = sys.argv[1:]\n"
        f"ver = {version!r}\n"
        f"arch_bytes = {archive_bytes!r}\n"
        f"arch_name = {archive_name!r}\n"
        f"repo_dir = Path({str(repo)!r})\n"
        "if '--version' in args:\n"
        "    print(ver)\n"
        "    sys.exit(0)\n"
        "if '--archive-name' in args:\n"
        "    i = args.index('--archive-name')\n"
        "    print(real_release.archive_name(args[i + 1], args[i + 2]))\n"
        "    sys.exit(0)\n"
        "if '--sha256' in args:\n"
        "    i = args.index('--sha256')\n"
        "    print(real_release.sha256_file(Path(args[i + 1])))\n"
        "    sys.exit(0)\n"
        "if '--verify-sums' in args:\n"
        "    i = args.index('--verify-sums')\n"
        "    label = args[args.index('--label') + 1] if '--label' in args else None\n"
        "    real_release.verify_sha256sums(args[i + 1], args[i + 2], args[i + 3], label=label)\n"
        "    sys.exit(0)\n"
        "if '--verify-archive' in args:\n"
        "    path = Path(args[args.index('--verify-archive') + 1])\n"
        "    if not path.is_file(): sys.exit(f'release: {path} does not exist')\n"
        "    real_release.archive_sha256(path)\n"
        "    sys.exit(0)\n"
        "if '--check-tap-version' in args:\n"
        "    i = args.index('--check-tap-version')\n"
        "    real_release.check_tap_version(Path(args[i + 1]), args[i + 2])\n"
        "    sys.exit(0)\n"
        "if '--verify-release' in args:\n"
        "    i = args.index('--verify-release')\n"
        "    real_release.verify_release_metadata(args[i + 1], args[i + 2], args[i + 3])\n"
        "    sys.exit(0)\n"
        "if '--formula' in args:\n"
        "    print(f'class Skein < Formula\\n  version \"{ver}\"\\nend')\n"
        "    sys.exit(0)\n"
        "if '--write-tap' in args:\n"
        "    tap = Path(args[args.index('--write-tap') + 1])\n"
        "    fp = tap / 'Formula/skein.rb'\n"
        "    fp.parent.mkdir(parents=True, exist_ok=True)\n"
        "    fp.write_text(f'class Skein < Formula\\n  version \"{ver}\"\\nend\\n')\n"
        "    sys.exit(0)\n"
        "out = Path(args[-1])\n"
        "out.mkdir(parents=True, exist_ok=True)\n"
        "(out / arch_name).write_bytes(arch_bytes)\n"
        "sha = hashlib.sha256(arch_bytes).hexdigest()\n"
        "(out / 'SHA256SUMS').write_text(f'{sha}  {arch_name}\\n')\n"
        + (
            "subprocess.run(['git', '-C', str(repo_dir), '-c', 'user.name=S', '-c', 'user.email=s@e', "
            "'-c', 'commit.gpgsign=false', 'commit', '--allow-empty', '-qm', 'moved'], check=True)\n"
            if move_main_after_build else ""
        ),
    )

    _git(repo, "add", ".")
    _git(repo, "commit", "-qm", "initial")
    commit = _git(repo, "rev-parse", "HEAD").strip()
    return repo, origin, build_log, commit, digest


def _make_fake_bin(
    tmp: Path,
    *,
    host: str = "aarch64-apple-darwin",
    include_mandoc: bool = True,
    gh_script: str | None = None,
    brew_script: str | None = None,
) -> Path:
    """Create a directory of CLI shims (`rustc`, `mandoc`, `gh`, `brew`) for PATH."""
    fake_bin = tmp / "fake-bin"
    fake_bin.mkdir(exist_ok=True)
    _write_exec(fake_bin / "rustc", f"#!/bin/sh\necho 'host: {host}'\n")
    if include_mandoc:
        _write_exec(fake_bin / "mandoc", "#!/bin/sh\nexit 0\n")
    if gh_script is not None:
        _write_exec(fake_bin / "gh", gh_script)
    if brew_script is not None:
        _write_exec(fake_bin / "brew", brew_script)
    return fake_bin


class ReleaseArtifactTests(unittest.TestCase):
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

    def test_bump_rejects_versions_outside_normal_semantic_versioning(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            write_workspace(root, version="0.2.0")
            with (
                mock.patch.object(release, "require_clean_tree"),
                mock.patch.object(release.subprocess, "run") as mock_sub,
            ):
                for bad in ("0.2.1-rc.1", "0.2.1+build.1", "00.2.1", "0.02.1", "0.2.01", "v0.2.1"):
                    with self.subTest(version=bad):
                        with self.assertRaisesRegex(SystemExit, "normal semantic version"):
                            release.bump(bad, root=root)
                mock_sub.assert_not_called()

    def test_archive_name_and_checksum_verification_are_authoritative(self):
        self.assertEqual(
            release.archive_name("0.5.0", "aarch64-apple-darwin"),
            "skein-0.5.0-macos-arm64.tar.gz",
        )
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            archive = root / "skein-0.5.0-macos-arm64.tar.gz"
            archive.write_bytes(b"archive")
            digest = release.sha256_file(archive)
            sums = root / "SHA256SUMS"
            sums.write_text(f"{digest}  {archive.name}\n")
            release.verify_sha256sums(sums, archive.name, digest)
            release.verify_sha256sums(sums, archive.name, digest, label="GitHub release v0.5.0 SHA256SUMS")

            sums.write_text("not-a-line\n")
            with self.assertRaisesRegex(SystemExit, "malformed SHA-256 entry"):
                release.verify_sha256sums(sums, archive.name, digest)
            sums.write_text(f"{'0' * 64}  {archive.name}\n{digest}  {archive.name}\n")
            with self.assertRaisesRegex(SystemExit, "conflicting digests"):
                release.verify_sha256sums(sums, archive.name, digest)
            sums.write_text(f"{digest}  {archive.name}\n")
            with self.assertRaisesRegex(SystemExit, "does not match rebuilt archive"):
                release.verify_sha256sums(sums, archive.name, "0" * 64)

    def test_tap_version_check_refuses_downgrade(self):
        with tempfile.TemporaryDirectory() as tmp:
            tap = Path(tmp)
            formula = tap / "Formula" / "skein.rb"
            formula.parent.mkdir()
            formula.write_text('class Skein < Formula\n  version "0.5.0"\nend\n')
            release.check_tap_version(tap, "0.5.0")
            release.check_tap_version(tap, "0.6.0")
            with self.assertRaisesRegex(SystemExit, "older 0.4.9"):
                release.check_tap_version(tap, "0.4.9")

    def test_stored_archive_must_be_intact_complete_and_built_from_the_commit(self):
        with tempfile.TemporaryDirectory() as tmp:
            top = "skein-0.5.0-macos-arm64"
            files = {name: (b"x", 0o644) for name in release.REQUIRED_ARCHIVE_FILES}
            files["share/man/man1/skein.1"] = (b".Os Skein 0.5.0\n", 0o644)
            files["share/doc/skein/COMMIT"] = (b"a" * 40 + b"\n", 0o644)
            archive = Path(tmp) / f"{top}.tar.gz"
            sums = Path(tmp) / "SHA256SUMS"

            def store(contents):
                archive.write_bytes(release.pack(contents, top, 0))
                sums.write_text(f"{release.sha256_file(archive)}  {archive.name}\n")

            store(files)
            release.verify_archive(archive, "a" * 40)
            with self.assertRaisesRegex(SystemExit, "was built from"):
                release.verify_archive(archive, "b" * 40)
            sums.write_text(f"{'0' * 64}  {archive.name}\n")
            with self.assertRaisesRegex(SystemExit, "SHA256SUMS does not match"):
                release.verify_archive(archive, "a" * 40)
            sums.unlink()
            with self.assertRaisesRegex(SystemExit, "has no SHA256SUMS"):
                release.verify_archive(archive, "a" * 40)
            store({name: data for name, data in files.items() if name != "bin/skein-app"})
            with self.assertRaisesRegex(SystemExit, "missing required files"):
                release.verify_archive(archive, "a" * 40)

    def test_release_metadata_rejects_draft_missing_assets_and_invalid_json(self):
        archive = "skein-0.5.0-macos-arm64.tar.gz"
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "release.json"
            path.write_text(json.dumps({"isDraft": True, "assets": []}))
            with self.assertRaisesRegex(SystemExit, "still a draft"):
                release.verify_release_metadata(path, "v0.5.0", archive)
            path.write_text(json.dumps({"isDraft": False, "assets": [{"name": archive}]}))
            with self.assertRaisesRegex(SystemExit, "missing required asset"):
                release.verify_release_metadata(path, "v0.5.0", archive)
            path.write_text(json.dumps({"isDraft": False, "assets": [{"name": archive}, {"name": "SHA256SUMS"}]}))
            release.verify_release_metadata(path, "v0.5.0", archive)
            path.write_text("{not json")
            with self.assertRaisesRegex(SystemExit, "could not read GitHub release metadata"):
                release.verify_release_metadata(path, "v0.5.0", archive)


class PublishShellTests(unittest.TestCase):
    def test_publish_sh_rejects_verification_overrides(self):
        for option in ("--verified", "--verify-cmd"):
            with self.subTest(option=option):
                r = subprocess.run(
                    ["sh", str(PUBLISH_SH), "--dry-run", option, "true"],
                    capture_output=True,
                    text=True,
                )
                self.assertEqual(r.returncode, 2, r)
                self.assertIn("unrecognized argument", r.stderr)
                self.assertIn(option, r.stderr)

    def test_publish_sh_requires_release_notes_before_verification_and_builds(self):
        for case, args in (("missing", []), ("empty", ["--notes", ""])):
            with self.subTest(notes=case), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                checked = root / "checked"
                repo, origin, build_log, _commit, _sha = _make_publish_repo(
                    root, check_sh_body=f"#!/bin/sh\ntouch '{checked}'\n"
                )
                fake_bin = _make_fake_bin(root, gh_script="#!/bin/sh\nexit 99\n")
                env = {**os.environ, "PATH": f"{fake_bin}:{os.environ['PATH']}"}
                r = subprocess.run(["sh", str(repo / "scripts/publish.sh"), *args], cwd=repo, env=env, capture_output=True, text=True)
                self.assertEqual(r.returncode, 2, r.stderr + r.stdout)
                self.assertIn("publication requires --notes", r.stderr)
                self.assertFalse(checked.exists(), "check.sh ran before the notes were rejected")
                self.assertFalse(build_log.exists(), "release.py ran before the notes were rejected")
                self.assertEqual(_git(origin, "branch", "--list").strip(), "")

    def test_publish_sh_dry_run_does_not_require_release_notes(self):
        for case, args in (("missing", []), ("empty", ["--notes", ""])):
            with self.subTest(notes=case), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                repo, _origin, build_log, _commit, _sha = _make_publish_repo(root)
                fake_bin = _make_fake_bin(root)
                env = {**os.environ, "PATH": f"{fake_bin}:{os.environ['PATH']}"}
                r = subprocess.run(["sh", str(repo / "scripts/publish.sh"), *args, "--dry-run"], cwd=repo, env=env, capture_output=True, text=True)
                self.assertEqual(r.returncode, 0, r.stderr + r.stdout)
                self.assertIn("dry-run: would tag v0.2.0", r.stdout)
                self.assertIn("--twice", build_log.read_text())

    def test_publish_sh_requires_mandoc(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            repo, _origin, build_log, _commit, _sha = _make_publish_repo(root)
            fake_bin = _make_fake_bin(root, include_mandoc=False)
            # Build a minimal PATH with symlinks to needed tools except mandoc.
            clean_bin = root / "clean-bin"
            clean_bin.mkdir()
            for tool in ("sh", "dirname", "git", "python3", "sed", "awk", "mktemp", "rm", "mkdir", "grep", "cat"):
                found = subprocess.run(["which", tool], capture_output=True, text=True).stdout.strip()
                if found:
                    (clean_bin / tool).symlink_to(found)
            env = {"PATH": f"{fake_bin}:{clean_bin}", "HOME": os.environ["HOME"]}
            r = subprocess.run(["sh", str(repo / "scripts/publish.sh"), "--dry-run"], cwd=repo, env=env, capture_output=True, text=True)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn("mandoc is required", r.stderr)
            self.assertFalse(build_log.exists())

    def test_publish_sh_dry_run_verifies_isolated_commit_and_stops_when_check_fails(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            repo, _origin, build_log, commit, _sha = _make_publish_repo(root)
            fake_bin = _make_fake_bin(root)
            env = {**os.environ, "PATH": f"{fake_bin}:{os.environ['PATH']}"}

            # Passing dry-run verifies isolated clone without ignored file and prints formula.
            r = subprocess.run(["sh", str(repo / "scripts/publish.sh"), "--dry-run"], cwd=repo, env=env, capture_output=True, text=True)
            self.assertEqual(r.returncode, 0, r.stderr + r.stdout)
            self.assertIn(f"verifying {commit}: sh scripts/check.sh", r.stdout)
            self.assertIn("dry-run: would tag v0.2.0", r.stdout)
            self.assertIn("class Skein < Formula", r.stdout)
            # Confirm release.py --twice was invoked with the exact commit revision.
            calls = [json.loads(line) for line in build_log.read_text().splitlines()]
            self.assertTrue(any("--twice" in c and "--revision" in c and commit in c for c in calls), calls)

        # Failing check.sh prevents release.py --twice from running at all.
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            repo, _origin, build_log, _commit, _sha = _make_publish_repo(root, check_sh_body="#!/bin/sh\nexit 1\n")
            fake_bin = _make_fake_bin(root)
            env = {**os.environ, "PATH": f"{fake_bin}:{os.environ['PATH']}"}
            r = subprocess.run(["sh", str(repo / "scripts/publish.sh"), "--dry-run"], cwd=repo, env=env, capture_output=True, text=True)
            self.assertNotEqual(r.returncode, 0)
            calls = [json.loads(line) for line in build_log.read_text().splitlines()] if build_log.exists() else []
            self.assertFalse(any("--twice" in c for c in calls), calls)

    def test_publish_sh_stops_if_main_moves_after_building(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            repo, origin, _build_log, _commit, _sha = _make_publish_repo(root, move_main_after_build=True)
            fake_bin = _make_fake_bin(root)
            env = {**os.environ, "PATH": f"{fake_bin}:{os.environ['PATH']}"}
            r = subprocess.run(["sh", str(repo / "scripts/publish.sh"), "--notes", "Test release."], cwd=repo, env=env, capture_output=True, text=True)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn("main changed during verification", r.stderr)
            self.assertEqual(_git(origin, "branch", "--list").strip(), "")

    def test_publish_sh_refuses_private_tap_before_mutating_remote(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            repo, origin, _build_log, _commit, _sha = _make_publish_repo(root)
            gh_script = (
                "#!/bin/sh\n"
                'if [ "$1" = "repo" ] && [ "$2" = "view" ]; then echo true; exit 0; fi\n'
                'echo "unexpected gh call: $*" >&2; exit 99\n'
            )
            fake_bin = _make_fake_bin(root, gh_script=gh_script)
            env = {**os.environ, "PATH": f"{fake_bin}:{os.environ['PATH']}"}
            r = subprocess.run(["sh", str(repo / "scripts/publish.sh"), "--notes", "Test release."], cwd=repo, env=env, capture_output=True, text=True)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn("refusing to update private tap", r.stderr)
            # Nothing pushed or tagged on origin.
            self.assertEqual(_git(origin, "show-ref").strip(), "") if subprocess.run(["git", "-C", str(origin), "show-ref"], capture_output=True).returncode == 0 else None

    def test_publish_sh_tag_safety_and_resume_reuse(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            repo, origin, _build_log, commit, sha = _make_publish_repo(root)
            tap_origin = root / "tap-origin.git"
            _git(root, "init", "--bare", "-q", "-b", "main", str(tap_origin))
            tap_seed = root / "tap-seed"
            _git(root, "clone", "-q", str(tap_origin), str(tap_seed))
            (tap_seed / "README").write_text("tap\n")
            _git(tap_seed, "checkout", "-q", "-b", "main")
            _git(tap_seed, "add", "README")
            _git(tap_seed, "commit", "-qm", "init tap")
            _git(tap_seed, "push", "-q", "origin", "main")

            # Push commit and an annotated remote tag pointing to commit, then delete local tag
            # to verify resume fetches the exact remote tag object instead of minting a new one.
            _git(repo, "push", "-q", "origin", f"{commit}:refs/heads/main")
            _git(repo, "tag", "-a", "v0.2.0", "-m", "Original tag", commit)
            orig_tag_obj = _git(repo, "rev-parse", "refs/tags/v0.2.0").strip()
            _git(repo, "push", "-q", "origin", "refs/tags/v0.2.0")
            _git(repo, "tag", "-d", "v0.2.0")

            gh_script = (
                f"#!{sys.executable}\n"
                "import json, subprocess, sys\n"
                "from pathlib import Path\n"
                "args = sys.argv[1:]\n"
                "if args[:2] == ['repo', 'view']:\n"
                "    print('false'); sys.exit(0)\n"
                "if args[:2] == ['repo', 'clone']:\n"
                f"    subprocess.run(['git', 'clone', '-q', {str(tap_origin)!r}, args[3]], check=True); sys.exit(0)\n"
                "if args[:2] == ['release', 'view']:\n"
                "    print(json.dumps({'isDraft': False, 'assets': [{'name': 'skein-0.2.0-macos-arm64.tar.gz'}, {'name': 'SHA256SUMS'}]})); sys.exit(0)\n"
                "if args[:2] == ['release', 'download']:\n"
                "    dest = Path(args[args.index('--dir') + 1])\n"
                "    (dest / 'skein-0.2.0-macos-arm64.tar.gz').write_bytes(b'identical-archive-bytes')\n"
                f"    (dest / 'SHA256SUMS').write_text({f'{sha}  skein-0.2.0-macos-arm64.tar.gz\n'!r})\n"
                "    sys.exit(0)\n"
                "sys.exit(f'unexpected gh: {args}')\n"
            )
            fake_bin = _make_fake_bin(root, gh_script=gh_script)
            env = {**os.environ, "PATH": f"{fake_bin}:{os.environ['PATH']}"}
            r = subprocess.run(["sh", str(repo / "scripts/publish.sh"), "--notes", "Test release."], cwd=repo, env=env, capture_output=True, text=True)
            self.assertEqual(r.returncode, 0, r.stderr + r.stdout)
            self.assertEqual(_git(repo, "rev-parse", "refs/tags/v0.2.0").strip(), orig_tag_obj)
            self.assertIn("reusing for resume", r.stdout)

            # Move HEAD ahead while local and remote tags still point at the earlier commit:
            # 1) local tag mismatch fails closed.
            _git(repo, "commit", "--allow-empty", "-qm", "second")
            r_local_bad = subprocess.run(["sh", str(repo / "scripts/publish.sh"), "--notes", "Test release."], cwd=repo, env=env, capture_output=True, text=True)
            self.assertNotEqual(r_local_bad.returncode, 0)
            self.assertIn("local tag v0.2.0 points to", r_local_bad.stderr)

            # 2) delete local tag so only remote tag remains -> remote tag mismatch fails closed.
            _git(repo, "tag", "-d", "v0.2.0")
            r_remote_bad = subprocess.run(["sh", str(repo / "scripts/publish.sh"), "--notes", "Test release."], cwd=repo, env=env, capture_output=True, text=True)
            self.assertNotEqual(r_remote_bad.returncode, 0)
            self.assertIn("remote tag v0.2.0 points to", r_remote_bad.stderr)

    def test_publish_sh_rejects_draft_missing_tampered_conflicting_and_unexpected_gh_errors(self):
        cases = [
            ("draft release", "draft", "still a draft"),
            ("missing SHA256SUMS", "missing_sums", "missing required asset"),
            ("tampered archive", "tampered", "does not match rebuilt archive"),
            ("conflicting SHA256SUMS (mismatch first)", "conflicting_sums", "conflicting digests"),
            ("malformed SHA256SUMS", "malformed_sums", "malformed SHA-256 entry"),
            ("unexpected gh 401", "http_401", "could not inspect GitHub release"),
        ]
        for label, mode, expected_err in cases:
            with self.subTest(case=label):
                with tempfile.TemporaryDirectory() as tmp:
                    root = Path(tmp)
                    repo, _origin, _build_log, _commit, sha = _make_publish_repo(root)
                    gh_log = root / "gh.log"
                    gh_script = (
                        f"#!{sys.executable}\n"
                        "import json, sys\n"
                        "from pathlib import Path\n"
                        "args = sys.argv[1:]\n"
                        f"open({str(gh_log)!r}, 'a').write(json.dumps(args) + '\\n')\n"
                        f"mode = {mode!r}\n"
                        f"sha = {sha!r}\n"
                        "if args[:2] == ['repo', 'view']:\n"
                        "    print('false'); sys.exit(0)\n"
                        "if args[:2] == ['repo', 'clone']:\n"
                        "    Path(args[3]).mkdir(parents=True, exist_ok=True); sys.exit(0)\n"
                        "if args[:2] == ['release', 'view']:\n"
                        "    if mode == 'http_401':\n"
                        "        print('HTTP 401: Bad credentials', file=sys.stderr); sys.exit(1)\n"
                        "    if mode == 'draft':\n"
                        "        print(json.dumps({'isDraft': True, 'assets': [{'name': 'skein-0.2.0-macos-arm64.tar.gz'}, {'name': 'SHA256SUMS'}]})); sys.exit(0)\n"
                        "    if mode == 'missing_sums':\n"
                        "        print(json.dumps({'isDraft': False, 'assets': [{'name': 'skein-0.2.0-macos-arm64.tar.gz'}]})); sys.exit(0)\n"
                        "    print(json.dumps({'isDraft': False, 'assets': [{'name': 'skein-0.2.0-macos-arm64.tar.gz'}, {'name': 'SHA256SUMS'}]})); sys.exit(0)\n"
                        "if args[:2] == ['release', 'download']:\n"
                        "    dest = Path(args[args.index('--dir') + 1])\n"
                        "    if mode == 'tampered':\n"
                        "        (dest / 'skein-0.2.0-macos-arm64.tar.gz').write_bytes(b'tampered')\n"
                        "        (dest / 'SHA256SUMS').write_text(f'{sha}  skein-0.2.0-macos-arm64.tar.gz\\n')\n"
                        "    elif mode == 'conflicting_sums':\n"
                        "        (dest / 'skein-0.2.0-macos-arm64.tar.gz').write_bytes(b'identical-archive-bytes')\n"
                        "        (dest / 'SHA256SUMS').write_text(('0' * 64) + '  skein-0.2.0-macos-arm64.tar.gz\\n' + f'{sha}  skein-0.2.0-macos-arm64.tar.gz\\n')\n"
                        "    elif mode == 'malformed_sums':\n"
                        "        (dest / 'skein-0.2.0-macos-arm64.tar.gz').write_bytes(b'identical-archive-bytes')\n"
                        "        (dest / 'SHA256SUMS').write_text('not-a-valid-line\\n')\n"
                        "    sys.exit(0)\n"
                        "sys.exit(f'unexpected gh: {args}')\n"
                    )
                    fake_bin = _make_fake_bin(root, gh_script=gh_script)
                    env = {**os.environ, "PATH": f"{fake_bin}:{os.environ['PATH']}"}
                    r = subprocess.run(["sh", str(repo / "scripts/publish.sh"), "--notes", "Test release."], cwd=repo, env=env, capture_output=True, text=True)
                    self.assertNotEqual(r.returncode, 0, r.stdout)
                    self.assertIn(expected_err, r.stderr)
                    calls = [json.loads(line) for line in gh_log.read_text().splitlines()]
                    self.assertFalse(any(c[:2] == ["release", "create"] for c in calls), calls)

    def test_publish_sh_builds_and_publishes_in_separate_runs(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            repo, origin, build_log, commit, sha = _make_publish_repo(root)
            tap_origin = root / "tap-origin.git"
            _git(root, "init", "--bare", "-q", "-b", "main", str(tap_origin))
            calls = root / "gh.log"
            gh_script = (
                f"#!{sys.executable}\n"
                "import json, os, subprocess, sys\n"
                "args = sys.argv[1:]\n"
                f"open({str(calls)!r}, 'a').write(json.dumps([args[:3], os.environ.get('GH_TOKEN')]) + '\\n')\n"
                "if args[:2] == ['repo', 'view']: print('false'); sys.exit(0)\n"
                "if args[:2] == ['release', 'view']: print('release not found', file=sys.stderr); sys.exit(1)\n"
                "if args[:2] == ['release', 'create']: sys.exit(0)\n"
                "if args[:2] == ['repo', 'clone']:\n"
                f"    subprocess.run(['git', 'clone', '-q', {str(tap_origin)!r}, args[3]], check=True)\n"
                "    subprocess.run(['git', '-C', args[3], 'checkout', '-q', '-B', 'main'], check=True); sys.exit(0)\n"
                "sys.exit(f'unexpected gh: {args}')\n"
            )
            fake_bin = _make_fake_bin(root, gh_script=gh_script)
            env = {**os.environ, "PATH": f"{fake_bin}:{os.environ['PATH']}", "GH_TOKEN": "repository", "SKEIN_TAP_TOKEN": "tap"}
            out = root / "release"

            def publish(*args):
                return subprocess.run(["sh", str(repo / "scripts/publish.sh"), *args], cwd=repo, env=env, capture_output=True, text=True)

            missing = publish("--publish", str(out), "--notes", "Test release.")
            self.assertNotEqual(missing.returncode, 0)
            self.assertIn("does not exist", missing.stderr)

            built = publish("--build", str(out))
            self.assertEqual(built.returncode, 0, built.stderr + built.stdout)
            self.assertFalse(calls.exists(), "--build must not contact GitHub")
            self.assertEqual(_git(origin, "for-each-ref").strip(), "")

            # Another commit follows on main. Publishing the older commit must not move main.
            _git(repo, "commit", "--allow-empty", "-qm", "later")
            later = _git(repo, "rev-parse", "HEAD").strip()
            _git(repo, "push", "-q", "origin", "main")
            _git(repo, "checkout", "-q", "-B", "main", commit)
            build_log.unlink()
            done = publish("--publish", str(out), "--notes", "Test release.")
            self.assertEqual(done.returncode, 0, done.stderr + done.stdout)
            self.assertNotIn("--twice", build_log.read_text(), "--publish must not build again")
            self.assertEqual(_git(origin, "rev-parse", "refs/heads/main").strip(), later)
            self.assertEqual(_git(origin, "rev-parse", "v0.2.0^{commit}").strip(), commit)
            tokens = {tuple(args[:2]): token for args, token in map(json.loads, calls.read_text().splitlines())}
            self.assertEqual(tokens[("repo", "clone")], "tap")
            self.assertEqual(tokens[("repo", "view")], "tap")
            self.assertEqual(tokens[("release", "create")], "repository")

    def test_publish_sh_requires_the_published_commit_on_main(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            repo, origin, _build_log, commit, _sha = _make_publish_repo(root)
            fake_bin = _make_fake_bin(
                root,
                gh_script="#!/bin/sh\nif [ \"$1\" = \"repo\" ] && [ \"$2\" = \"view\" ]; then echo false; exit 0; fi\necho unexpected >&2; exit 99\n",
            )
            env = {**os.environ, "PATH": f"{fake_bin}:{os.environ['PATH']}"}
            out = root / "release"
            built = subprocess.run(["sh", str(repo / "scripts/publish.sh"), "--build", str(out)], cwd=repo, env=env, capture_output=True, text=True)
            self.assertEqual(built.returncode, 0, built.stderr + built.stdout)
            _git(repo, "checkout", "-q", "--orphan", "other")
            _git(repo, "commit", "--allow-empty", "-qm", "other")
            _git(repo, "push", "-q", "origin", "other:refs/heads/main")
            _git(repo, "checkout", "-q", "-B", "main", commit)
            r = subprocess.run(["sh", str(repo / "scripts/publish.sh"), "--publish", str(out), "--notes", "Test."], cwd=repo, env=env, capture_output=True, text=True)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn("is not on origin/main", r.stderr)

    def test_publish_sh_refuses_older_tap_version_before_mutating_remote(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            repo, origin, _build_log, commit, _sha = _make_publish_repo(root)
            tap_origin = root / "tap-origin.git"
            _git(root, "init", "--bare", "-q", "-b", "main", str(tap_origin))
            tap_seed = root / "tap-seed"
            _git(root, "clone", "-q", str(tap_origin), str(tap_seed))
            (tap_seed / "Formula").mkdir()
            (tap_seed / "Formula" / "skein.rb").write_text('class Skein < Formula\n  version "0.3.0"\nend\n')
            _git(tap_seed, "checkout", "-q", "-b", "main")
            _git(tap_seed, "add", ".")
            _git(tap_seed, "commit", "-qm", "newer tap")
            _git(tap_seed, "push", "-q", "origin", "main")
            _git(repo, "push", "-q", "origin", f"{commit}:refs/heads/main")
            gh_script = (
                f"#!{sys.executable}\n"
                "import subprocess, sys\n"
                "args = sys.argv[1:]\n"
                "if args[:2] == ['repo', 'view']: print('false'); sys.exit(0)\n"
                "if args[:2] == ['repo', 'clone']:\n"
                f"    subprocess.run(['git', 'clone', '-q', {str(tap_origin)!r}, args[3]], check=True); sys.exit(0)\n"
                "sys.exit(f'unexpected gh: {args}')\n"
            )
            fake_bin = _make_fake_bin(root, gh_script=gh_script)
            env = {**os.environ, "PATH": f"{fake_bin}:{os.environ['PATH']}"}
            out = root / "release"
            built = subprocess.run(["sh", str(repo / "scripts/publish.sh"), "--build", str(out)], cwd=repo, env=env, capture_output=True, text=True)
            self.assertEqual(built.returncode, 0, built.stderr + built.stdout)
            r = subprocess.run(["sh", str(repo / "scripts/publish.sh"), "--publish", str(out), "--notes", "Test."], cwd=repo, env=env, capture_output=True, text=True)
            self.assertNotEqual(r.returncode, 0)
            self.assertIn("older 0.2.0", r.stderr)
            refs = _git(origin, "show-ref")
            self.assertIn("refs/heads/main", refs)
            self.assertNotIn("refs/tags/v0.2.0", refs)

    def test_publish_sh_rejects_conflicting_modes(self):
        for args in (["--dry-run", "--build", "x"], ["--build", "x", "--publish", "y"], ["--build", "x", "--upgrade"]):
            with self.subTest(args=args):
                r = subprocess.run(["sh", str(PUBLISH_SH), *args], capture_output=True, text=True)
                self.assertEqual(r.returncode, 2, r.stderr)

    def test_publish_sh_targeted_homebrew_upgrade_avoids_global_brew_update(self):
        for installed_ver, expected_action in (("0.1.9", "upgrade"), ("0.2.0", "reinstall")):
            with self.subTest(installed=installed_ver):
                with tempfile.TemporaryDirectory() as tmp:
                    root = Path(tmp)
                    repo, _origin, _build_log, _commit, _sha = _make_publish_repo(root)
                    tap_origin = root / "tap-origin.git"
                    _git(root, "init", "--bare", "-q", "-b", "main", str(tap_origin))
                    local_tap = root / "local-tap"
                    _git(root, "clone", "-q", str(tap_origin), str(local_tap))
                    _git(local_tap, "checkout", "-q", "-b", "main")
                    (local_tap / "README").write_text("tap\n")
                    _git(local_tap, "add", "README")
                    _git(local_tap, "commit", "-qm", "init tap")
                    _git(local_tap, "push", "-q", "origin", "main")

                    brew_log = root / "brew.log"
                    gh_script = (
                        f"#!{sys.executable}\n"
                        "import subprocess, sys\n"
                        "args = sys.argv[1:]\n"
                        "if args[:2] == ['repo', 'view']: print('false'); sys.exit(0)\n"
                        "if args[:2] == ['release', 'view']: print('release not found', file=sys.stderr); sys.exit(1)\n"
                        "if args[:2] == ['release', 'create']: sys.exit(0)\n"
                        "if args[:2] == ['repo', 'clone']:\n"
                        f"    subprocess.run(['git', 'clone', '-q', {str(tap_origin)!r}, args[3]], check=True); sys.exit(0)\n"
                        "sys.exit(f'unexpected gh: {args}')\n"
                    )
                    brew_script = (
                        f"#!{sys.executable}\n"
                        "import json, os, sys\n"
                        "args = sys.argv[1:]\n"
                        f"open({str(brew_log)!r}, 'a').write(json.dumps([args, os.environ.get('HOMEBREW_NO_AUTO_UPDATE')]) + '\\n')\n"
                        "if args[:1] == ['--repository']:\n"
                        f"    print({str(local_tap)!r}); sys.exit(0)\n"
                        "if args[:2] == ['list', '--versions']:\n"
                        f"    print('skein {installed_ver}'); sys.exit(0)\n"
                        "sys.exit(0)\n"
                    )
                    fake_bin = _make_fake_bin(root, gh_script=gh_script, brew_script=brew_script)
                    env = {**os.environ, "PATH": f"{fake_bin}:{os.environ['PATH']}"}
                    r = subprocess.run(["sh", str(repo / "scripts/publish.sh"), "--notes", "Test release.", "--upgrade"], cwd=repo, env=env, capture_output=True, text=True)
                    self.assertEqual(r.returncode, 0, r.stderr + r.stdout)
                    calls = [json.loads(line) for line in brew_log.read_text().splitlines()]
                    cmds = [c[0] for c in calls]
                    self.assertTrue(all(flag == "1" for _, flag in calls), calls)
                    self.assertNotIn(["update"], cmds)
                    self.assertIn([expected_action, "honk-industries/tap/skein"], cmds)
                    self.assertIn(["test", "honk-industries/tap/skein"], cmds)


if __name__ == "__main__":
    unittest.main()
