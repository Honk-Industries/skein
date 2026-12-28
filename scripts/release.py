#!/usr/bin/env python3
"""Create an archive for distribution, its checksum, and a Homebrew formula (Python 3 stdlib only).

    scripts/release.py OUT                       build the last commit for this computer
    scripts/release.py --twice OUT               build it twice, in two directories, and compare every byte
    scripts/release.py --target T OUT            for a different platform; requires a linker configured in Cargo
    scripts/release.py --check ARCHIVE           test install, active-work upgrade, reinstall, and removal in isolation
    scripts/release.py --formula ARCHIVE [--url URL | --github] [--tag TAG]
                                                 print a Homebrew formula for macOS on Apple silicon
    scripts/release.py --write-tap DIR ARCHIVE [--url URL | --github] [--tag TAG]
                                                 write Formula/skein.rb into a Homebrew tap checkout
    scripts/release.py --bump X.Y.Z              update [workspace.package] version in Cargo.toml and Cargo.lock
    scripts/release.py --publish [--dry-run] [--verify-cmd CMD | --verified EVIDENCE] [--upgrade] [--notes TEXT]
                                                 verify, build reproducibly, tag, publish GitHub release, and update tap

Archive builds use only committed files in a temporary directory. `--publish` requires verification before
publishing, without mandating `scripts/check.py`: pass `--verify-cmd CMD` to run a chosen verification command,
`--verified EVIDENCE` to reuse valid verification evidence or an alternative procedure, or omit both to run
`mandoc -T lint skein.1` and `scripts/check.py` by default. `--publish` verifies existing tags and GitHub release
assets/checksums before reusing them on resume, updates the private `honk-industries/homebrew-tap` repository, and
uses targeted tap-only Homebrew updates when `--upgrade` is set. The archive contains `bin` and `share`, and
nothing from settings, keys or threads.
"""
import argparse, gzip, hashlib, http.server, io, json, os, re, shutil, subprocess, sys, tarfile, tempfile, threading, time, tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PROGRAMS = ["skein", "skein-app"]
NAMES = {"apple-darwin": "macos", "unknown-linux-musl": "linux", "unknown-freebsd": "freebsd"}
REPO_URL = "https://github.com/honk-industries/skein"
DEFAULT_TAP_REPO = "honk-industries/homebrew-tap"
DEFAULT_TAP_NAME = "honk-industries/tap"
DEFAULT_FORMULA_REF = "honk-industries/tap/skein"
MANIFESTS = ("Cargo.toml", "app/Cargo.toml", "shared/Cargo.toml")
REQUIRED_ARCHIVE_FILES = (
    "bin/skein",
    "bin/skein-app",
    "bin/skein-login",
    "share/man/man1/skein.1",
    "share/zsh/site-functions/_skein",
    "share/bash-completion/completions/skein",
    "share/doc/skein/README.md",
    "share/doc/skein/LICENSE",
    "share/doc/skein/THIRD-PARTY",
    "share/doc/skein/COMMIT",
)


def run(*cmd, cwd=ROOT, **more):
    return subprocess.run(cmd, cwd=cwd, check=True, stdout=subprocess.PIPE, text=True, **more).stdout


def licences(tree, env, target):
    """The license texts of all linked dependencies, which have to be distributed."""
    data = json.loads(run("cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target, cwd=tree, env=env))
    used = set(re.findall(r"^(\S+) v(\S+)", run("cargo", "tree", "--locked", "--workspace", "--target", target, "-e", "normal", "--prefix", "none", cwd=tree, env=env), re.M))
    out = ["Skein contains these packages. Each is used under one of the licences it names.\n"]
    for p in sorted(data["packages"], key=lambda p: (p["name"], p["version"])):
        if (p["name"], p["version"]) not in used or not p["source"]:
            continue
        out.append(f"\n{'=' * 78}\n{p['name']} {p['version']}: {p['license'] or 'see below'}\n{p['repository'] or ''}\n")
        folder = Path(p["manifest_path"]).parent
        texts = sorted(f for f in folder.iterdir() if f.is_file() and re.match(r"(?i)(licen[cs]e|copying|copyright|notice|unlicense)", f.name))
        if not texts:
            out.append("\n(it brings no text of its own)\n")
        out += [f"\n--- {f.name}\n{f.read_text(encoding='utf-8', errors='replace').strip()}\n" for f in texts]
    return "".join(out)


def workspace_version(tree):
    """Read the single authoritative version from `[workspace.package]` and require all workspace crates to inherit it."""
    root_data = tomllib.loads((tree / "Cargo.toml").read_text(encoding="utf-8"))
    ws_version = root_data.get("workspace", {}).get("package", {}).get("version")
    if not isinstance(ws_version, str) or not ws_version:
        sys.exit("release: Cargo.toml must declare [workspace.package] version")
    for rel in MANIFESTS:
        data = tomllib.loads((tree / rel).read_text(encoding="utf-8"))
        pkg_version = data.get("package", {}).get("version")
        if pkg_version != {"workspace": True}:
            sys.exit(f"release: {rel} must inherit version.workspace = true instead of declaring {pkg_version!r}")
    return ws_version


def version_of(tree, tags):
    """The workspace version, if every version tag of the commit agrees with `[workspace.package]`."""
    ws_version = workspace_version(tree)
    mismatched = [t for t in tags if t.removeprefix("v") != ws_version]
    if mismatched:
        sys.exit(f"release: tag(s) {', '.join(mismatched)} differ from workspace version {ws_version}")
    return ws_version


def require_clean_tree(root=ROOT):
    """Refuse to bump or publish if tracked files have uncommitted edits."""
    status = run("git", "status", "--porcelain", cwd=root).strip()
    if status:
        sys.exit(f"release: working tree is not clean; commit or stash changes first:\n{status}")


def _parse_sha256sums(text, source_label):
    """Parse a SHA256SUMS file strictly into `{filename: digest}`, rejecting malformed or conflicting lines."""
    entries = {}
    for lineno, raw in enumerate(text.splitlines(), 1):
        if not raw.strip():
            continue
        match = re.fullmatch(r"([0-9a-f]{64})  (\S+)", raw)
        if not match:
            sys.exit(f"release: {source_label} line {lineno} is not a valid SHA-256 entry: {raw!r}")
        digest, name = match.groups()
        if name in entries and entries[name] != digest:
            sys.exit(f"release: {source_label} contains conflicting digests for {name}")
        entries[name] = digest
    return entries


def _tap_ref_from_repo(tap_repo):
    """Derive Homebrew tap name and formula reference from `<owner>/homebrew-<name>`."""
    match = re.fullmatch(r"([^/\s]+)/homebrew-([^/\s]+)", tap_repo)
    if not match:
        sys.exit(f"release: tap repository {tap_repo!r} must have the form <owner>/homebrew-<name>")
    owner, short = match.groups()
    tap_name = f"{owner}/{short}"
    return tap_name, f"{tap_name}/skein"


def bump(new_version, root=ROOT):
    """Update `[workspace.package]` version in Cargo.toml and refresh Cargo.lock."""
    if not re.fullmatch(r"\d+\.\d+\.\d+", new_version):
        sys.exit(f"release: expected semantic version X.Y.Z, not {new_version!r}")
    require_clean_tree(root=root)
    current = workspace_version(root)
    if new_version == current:
        sys.exit(f"release: workspace version is already {current}")
    cargo_toml = root / "Cargo.toml"
    lines = cargo_toml.read_text(encoding="utf-8").splitlines(keepends=True)
    section = None
    replaced = 0
    out_lines = []
    for line in lines:
        stripped = line.strip()
        if stripped.startswith("[") and not stripped.startswith("[["):
            section = stripped
        elif section == "[workspace.package]" and re.match(r'^version\s*=\s*"[^"]*"', stripped):
            line = re.sub(r'^(version\s*=\s*")[^"]*(")', rf"\g<1>{new_version}\g<2>", line, count=1)
            replaced += 1
        out_lines.append(line)
    if replaced != 1:
        sys.exit("release: could not update version inside [workspace.package] in Cargo.toml")
    cargo_toml.write_text("".join(out_lines), encoding="utf-8")
    subprocess.run(["cargo", "check", "--offline", "--workspace"], cwd=root, check=True)
    print(f"bumped [workspace.package] version and Cargo.lock from {current} to {new_version}")
    print(f"next: git add Cargo.toml Cargo.lock && git commit -m 'release: bump version to {new_version}'")
    print("then: python3 scripts/release.py --publish [--dry-run] [--upgrade]")


def build(target):
    """The files of the archive, by their path in it, and the version."""
    commit, when = run("git", "log", "-1", "--format=%H %ct").split()
    with tempfile.TemporaryDirectory(prefix="skein-release-") as room:
        room = Path(room).resolve()
        tree = room / "skein"
        tree.mkdir()
        subprocess.run(["tar", "-x", "-C", tree], input=subprocess.run(["git", "archive", commit], cwd=ROOT, check=True, stdout=subprocess.PIPE).stdout, check=True)
        version = version_of(tree, re.findall(r"(?m)^v\d\S*$", run("git", "tag", "--points-at", commit)))
        cargo = Path(os.environ.get("CARGO_HOME") or Path.home() / ".cargo").resolve()
        # Remove build paths, which are private and would make builds differ.
        places = [(tree, "/skein"), (room, "/build"), (cargo, "/cargo"), (Path.home(), "/home")]
        env = {k: v for k, v in os.environ.items() if not k.startswith(("RUSTFLAGS", "CARGO_ENCODED", "CARGO_BUILD"))}
        env |= {
            "CARGO_ENCODED_RUSTFLAGS": "\x1f".join(f"--remap-path-prefix={a}={b}" for a, b in reversed(places)),
            "CFLAGS": " ".join(f"-ffile-prefix-map={a}={b}" for a, b in reversed(places)),
            "CARGO_TARGET_DIR": str(room / "target"),
            # Strip debuginfo so C dependencies' unremapped source paths are not embedded in the binary.
            "CARGO_PROFILE_RELEASE_STRIP": "debuginfo",
            "SOURCE_DATE_EPOCH": when,
            "ZERO_AR_DATE": "1",
        }
        subprocess.run(["cargo", "build", "--release", "--locked", "--target", target], cwd=tree, env=env, check=True)
        files = {f"bin/{p}": ((room / "target" / target / "release" / p).read_bytes(), 0o755) for p in PROGRAMS}
        for name, (data, _) in files.items():
            if str(Path.home()).encode() in data or str(room).encode() in data:
                sys.exit(f"release: {name} contains the path of its build directory")

        def put(place, file, mode=0o644):
            files[place] = ((tree / file).read_bytes(), mode)

        put("bin/skein-login", "chatgpt-login/skein-login", 0o755)
        put("share/man/man1/skein.1", "skein.1")
        manual, mode = files["share/man/man1/skein.1"]
        stated = manual.replace(b"\n.Os\n", f"\n.Os Skein {version}\n".encode(), 1)
        if stated == manual:
            sys.exit("release: skein.1 has no .Os line for the version")
        files["share/man/man1/skein.1"] = (stated, mode)
        put("share/zsh/site-functions/_skein", "_skein")
        put("share/bash-completion/completions/skein", "skein.bash")
        put("share/doc/skein/README.md", "README.md")
        put("share/doc/skein/LICENSE", "LICENSE")
        files["share/doc/skein/THIRD-PARTY"] = (licences(tree, env, target).encode(), 0o644)
        files["share/doc/skein/COMMIT"] = (f"{commit}\n".encode(), 0o644)
        return files, version, int(when)


def pack(files, top, when):
    """Identical files produce an identical archive."""
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w", format=tarfile.USTAR_FORMAT) as tar:
        # Omit directory entries: tar would replace a symbolic link of the same name with a directory.
        for name in sorted(files):
            info = tarfile.TarInfo(f"{top}/{name}")
            data, info.mode = files[name]
            info.mtime, info.size = when, len(data)
            tar.addfile(info, io.BytesIO(data))
    out = io.BytesIO()
    with gzip.GzipFile(fileobj=out, mode="wb", mtime=0, filename="") as z:
        z.write(raw.getvalue())
    return out.getvalue()


def make(out, target, twice):
    files, version, when = build(target)
    if twice:
        other = build(target)[0]
        if differ := [f for f in files if files[f] != other[f]]:
            sys.exit(f"release: these files differ between two builds: {', '.join(differ)}")
        print("built twice: identical")
    arch, system = target.split("-", 1)
    top = f"skein-{version}-{NAMES.get(system, system)}-{'arm64' if arch == 'aarch64' else arch}"
    data = pack(files, top, when)
    out.mkdir(parents=True, exist_ok=True)
    archive = out / f"{top}.tar.gz"
    archive.write_bytes(data)
    # In the format of shasum -c and sha256sum -c, for all archives in the directory.
    sums = "".join(f"{hashlib.sha256(f.read_bytes()).hexdigest()}  {f.name}\n" for f in sorted(out.glob("skein-*.tar.gz")))
    (out / "SHA256SUMS").write_text(sums)
    print(f"{archive}: {len(data):,} bytes\n{hashlib.sha256(data).hexdigest()}")
    return archive


def archive_sha256(archive):
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    sums = archive.parent / "SHA256SUMS"
    if sums.exists():
        entries = _parse_sha256sums(sums.read_text(encoding="utf-8"), str(sums))
        if entries.get(archive.name) != digest:
            sys.exit(f"release: SHA256SUMS does not match {archive.name} ({digest})")
    return digest


def verify_archive_manifest(archive):
    named = re.fullmatch(r"skein-([\d.]+)-macos-arm64\.tar\.gz", archive.name)
    if not named:
        sys.exit("release: a formula requires an archive for macOS on Apple silicon")
    version = named[1]
    top = archive.name.removesuffix(".tar.gz")
    with tarfile.open(archive) as tar:
        members = set(tar.getnames())
        missing = [rel for rel in REQUIRED_ARCHIVE_FILES if f"{top}/{rel}" not in members]
        if missing:
            sys.exit(f"release: archive is missing required files: {', '.join(missing)}")
        manual = tar.extractfile(f"{top}/share/man/man1/skein.1").read().decode()
    if f".Os Skein {version}\n" not in manual:
        sys.exit("release: the manual in the archive states a different version")
    return version


def formula(archive, url=None, github=False, tag=None):
    """Generate a Homebrew formula referring to one verified Apple Silicon archive by SHA-256."""
    version = verify_archive_manifest(archive)
    if tag and tag.removeprefix("v") != version:
        sys.exit(f"release: tag {tag!r} does not match archive version {version!r}")
    resolved_tag = tag or f"v{version}"
    resolved_url = url or (f"{REPO_URL}/releases/download/{resolved_tag}/{archive.name}" if (github or tag) else archive.as_uri())
    digest = archive_sha256(archive)
    return f"""class Skein < Formula
  desc "Ask a language model about a directory"
  homepage "{REPO_URL}"
  url "{resolved_url}"
  version "{version}"
  sha256 "{digest}"
  license "Apache-2.0"

  depends_on arch: :arm64
  depends_on :macos

  def install
    bin.install Dir["bin/*"]
    man1.install "share/man/man1/skein.1"
    zsh_completion.install "share/zsh/site-functions/_skein"
    bash_completion.install "share/bash-completion/completions/skein"
    doc.install Dir["share/doc/skein/*"]
  end

  def caveats
    <<~EOS
      After an upgrade, close any open Skein windows and run skein again.
      Settings and threads live in ~/.config/skein and ~/.local/state/skein and are preserved across upgrades and removal.
    EOS
  end

  test do
    assert_equal "skein #{{version}}\\n", shell_output("#{{bin}}/skein -V")
    assert_match "skein_tools", shell_output("#{{bin}}/skein tools -j")
    assert_match "Sign in to ChatGPT", shell_output("#{{bin}}/skein-login --help")
  end
end
"""


def write_tap(tap_dir, archive, url=None, github=False, tag=None):
    """Write Formula/skein.rb into a Homebrew tap checkout (`honk-industries/homebrew-tap`)."""
    content = formula(archive, url=url, github=github, tag=tag)
    formula_path = tap_dir / "Formula" / "skein.rb"
    formula_path.parent.mkdir(parents=True, exist_ok=True)
    formula_path.write_text(content, encoding="utf-8")
    print(f"wrote {formula_path}")
    return formula_path


def _remote_tag_commit(tag, root=ROOT):
    """Return the commit OID referenced by remote `origin` tag `tag` (peeling annotated tags), or `None`."""
    out = run("git", "ls-remote", "--tags", "origin", f"refs/tags/{tag}", f"refs/tags/{tag}^{{}}", cwd=root)
    refs = {}
    for line in out.splitlines():
        parts = line.split()
        if len(parts) == 2:
            refs[parts[1]] = parts[0]
    return refs.get(f"refs/tags/{tag}^{{}}") or refs.get(f"refs/tags/{tag}")


def ensure_tag(tag, commit, version, root=ROOT):
    """Ensure local and remote tag `tag` both exist and point strictly to `commit`; fail closed on mismatch."""
    local_probe = subprocess.run(["git", "rev-parse", "-q", "--verify", f"refs/tags/{tag}"], cwd=root, capture_output=True, text=True)
    if local_probe.returncode == 0:
        local_commit = run("git", "rev-list", "-n", "1", tag, cwd=root).strip()
        if local_commit != commit:
            sys.exit(f"release: local tag {tag} points to {local_commit[:7]}, not HEAD {commit[:7]}; bump version first")
    remote_commit = _remote_tag_commit(tag, root=root)
    if remote_commit is not None and remote_commit != commit:
        sys.exit(f"release: remote tag {tag} points to {remote_commit[:7]}, not HEAD {commit[:7]}; bump version first")
    if local_probe.returncode != 0:
        if remote_commit is not None:
            # Reuse the exact remote tag object on resume instead of minting a new annotated tag.
            subprocess.run(["git", "fetch", "origin", f"refs/tags/{tag}:refs/tags/{tag}"], cwd=root, check=True)
        else:
            subprocess.run(["git", "tag", "-a", tag, "-m", f"Skein {version}"], cwd=root, check=True)
    if remote_commit is None:
        subprocess.run(["git", "push", "origin", f"refs/tags/{tag}"], cwd=root, check=True)


def verify_existing_release(tag, archive, expected_sha, room, root=ROOT, meta=None):
    """Verify an existing GitHub release is published, complete, and byte-identical before reusing it on resume."""
    if meta is None:
        meta = json.loads(run("gh", "release", "view", tag, "--json", "isDraft,assets", cwd=root))
    if meta.get("isDraft"):
        sys.exit(f"release: existing GitHub release {tag} is still a draft; delete or finish it before publishing")
    asset_names = {a.get("name") for a in meta.get("assets", []) if isinstance(a, dict)}
    required = {archive.name, "SHA256SUMS"}
    missing = sorted(required - asset_names)
    if missing:
        sys.exit(f"release: existing GitHub release {tag} is missing required asset(s): {', '.join(missing)}")
    verify_dir = room / "verify-release"
    verify_dir.mkdir(parents=True, exist_ok=True)
    subprocess.run(
        ["gh", "release", "download", tag, "--pattern", archive.name, "--pattern", "SHA256SUMS", "--dir", str(verify_dir)],
        cwd=root,
        check=True,
    )
    downloaded_sums = (verify_dir / "SHA256SUMS").read_text(encoding="utf-8")
    entries = _parse_sha256sums(downloaded_sums, f"GitHub release {tag} SHA256SUMS")
    if entries.get(archive.name) != expected_sha:
        sys.exit(f"release: existing GitHub release {tag} SHA256SUMS does not match rebuilt archive ({expected_sha})")
    downloaded_sha = hashlib.sha256((verify_dir / archive.name).read_bytes()).hexdigest()
    if downloaded_sha != expected_sha:
        sys.exit(f"release: existing GitHub release {tag} archive SHA-256 ({downloaded_sha}) does not match rebuilt archive ({expected_sha})")
    print(f"verified existing GitHub release {tag} assets and SHA-256 ({expected_sha}); reusing for resume")


def ensure_release(tag, version, archive, out_dir, notes, room, root=ROOT):
    """Publish GitHub release `tag`, or verify and reuse it when resuming an interrupted publication."""
    expected_sha = archive_sha256(archive)
    probe = subprocess.run(["gh", "release", "view", tag, "--json", "isDraft,assets"], cwd=root, capture_output=True, text=True)
    if probe.returncode == 0:
        verify_existing_release(tag, archive, expected_sha, room, root=root, meta=json.loads(probe.stdout))
        return
    detail = (probe.stderr or probe.stdout).strip()
    if "release not found" not in detail.lower() and "404" not in detail:
        sys.exit(f"release: could not inspect GitHub release {tag}: {detail or f'gh exited {probe.returncode}'}")
    release_notes = notes or f"Skein {version} (Apple silicon macOS archive and SHA256SUMS)."
    subprocess.run(
        ["gh", "release", "create", tag, str(archive), str(out_dir / "SHA256SUMS"), "--title", f"Skein {version}", "--notes", release_notes],
        cwd=root,
        check=True,
    )


def upgrade_homebrew(version, tap_name=DEFAULT_TAP_NAME, formula_ref=DEFAULT_FORMULA_REF):
    """Refresh only the private tap checkout and install/upgrade/reinstall and test Skein without global `brew update`."""
    brew_env = {**os.environ, "HOMEBREW_NO_AUTO_UPDATE": "1"}
    tap_repo_dir = Path(run("brew", "--repository", tap_name, env=brew_env).strip())
    if tap_repo_dir.is_dir():
        subprocess.run(["git", "-C", str(tap_repo_dir), "pull", "--ff-only"], env=brew_env, check=True)
    else:
        subprocess.run(["brew", "tap", tap_name], env=brew_env, check=True)
    installed = subprocess.run(["brew", "list", "--versions", formula_ref], env=brew_env, capture_output=True, text=True)
    if installed.returncode != 0 or not installed.stdout.strip():
        subprocess.run(["brew", "install", formula_ref], env=brew_env, check=True)
    elif f" {version}" in f" {installed.stdout.strip()} ":
        subprocess.run(["brew", "reinstall", formula_ref], env=brew_env, check=True)
    else:
        subprocess.run(["brew", "upgrade", formula_ref], env=brew_env, check=True)
    subprocess.run(["brew", "test", formula_ref], env=brew_env, check=True)


def run_release_verification(verify_cmd, verified, root=ROOT):
    """Run or record release verification without requiring `scripts/check.py`."""
    if verify_cmd is not None and verified is not None:
        sys.exit("release: pass at most one of --verify-cmd or --verified")
    if verify_cmd is not None:
        cmd = verify_cmd.strip()
        if not cmd:
            sys.exit("release: --verify-cmd must not be empty")
        subprocess.run(["/bin/sh", "-c", cmd], cwd=root, check=True)
        return
    if verified is not None:
        evidence = verified.strip()
        if not evidence:
            sys.exit("release: --verified must describe the verification evidence or procedure")
        print(f"using verified release evidence: {evidence}")
        return
    check_script = root / "scripts/check.py"
    if not check_script.is_file():
        sys.exit("release: scripts/check.py not found; pass --verify-cmd CMD or --verified EVIDENCE")
    if shutil.which("mandoc"):
        subprocess.run(["mandoc", "-T", "lint", "skein.1"], cwd=root, check=True)
    subprocess.run([sys.executable, str(check_script)], cwd=root, check=True)


def publish(dry_run, verify_cmd, verified, upgrade, tap_repo, notes, root=ROOT):
    """Verify release, build reproducible arm64 archive, tag, publish/resume GitHub release, and update private tap."""
    tap_name, formula_ref = _tap_ref_from_repo(tap_repo)
    require_clean_tree(root=root)
    branch = run("git", "rev-parse", "--abbrev-ref", "HEAD", cwd=root).strip()
    if branch != "main":
        sys.exit(f"release: --publish must run from branch 'main', not {branch!r}")
    host = re.search(r"(?m)^host: (.*)$", run("rustc", "-vV", cwd=root))[1]
    if host != "aarch64-apple-darwin":
        sys.exit(f"release: Homebrew publication requires Apple silicon macOS, not {host}")

    commit = run("git", "rev-parse", "HEAD", cwd=root).strip()
    existing_tags = re.findall(r"(?m)^v\d\S*$", run("git", "tag", "--points-at", commit, cwd=root))
    version = version_of(root, existing_tags)
    tag = f"v{version}"

    run_release_verification(verify_cmd, verified, root=root)

    with tempfile.TemporaryDirectory(prefix="skein-publish-") as room:
        room = Path(room).resolve()
        out_dir = room / "out"
        archive = make(out_dir, host, twice=True)
        if check(archive):
            sys.exit("release: isolated archive check failed; nothing was published")
        rb = formula(archive, github=True, tag=tag)
        if dry_run:
            print(f"\n--- dry-run: would tag {tag}, publish release, and update {tap_repo} ---\n")
            print(rb, end="")
            return

        # Verify tap privacy before mutating remote branch, tags, or GitHub releases.
        tap_meta = json.loads(run("gh", "repo", "view", tap_repo, "--json", "isPrivate", cwd=root))
        if not tap_meta.get("isPrivate"):
            sys.exit(f"release: refusing to update non-private tap repository {tap_repo}")

        subprocess.run(["git", "push", "origin", "main"], cwd=root, check=True)
        ensure_tag(tag, commit, version, root=root)
        ensure_release(tag, version, archive, out_dir, notes, room, root=root)

        tap_dir = room / "tap"
        subprocess.run(["gh", "repo", "clone", tap_repo, str(tap_dir)], cwd=room, check=True)
        write_tap(tap_dir, archive, github=True, tag=tag)
        subprocess.run(["git", "-C", str(tap_dir), "add", "Formula/skein.rb"], check=True)
        diff = subprocess.run(["git", "-C", str(tap_dir), "diff", "--cached", "--quiet"]).returncode
        if diff == 0:
            print(f"tap {tap_repo} already at {version}")
        else:
            subprocess.run(["git", "-C", str(tap_dir), "commit", "-m", f"skein {version}"], check=True)
            subprocess.run(["git", "-C", str(tap_dir), "push", "origin", "main"], check=True)

        if upgrade:
            upgrade_homebrew(version, tap_name=tap_name, formula_ref=formula_ref)
        print(f"published {tag} and updated {tap_repo}")


def _start_hold_server(release_event):
    """Local mock model server that holds one response until `release_event` is set."""

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_POST(self):
            length = int(self.headers.get("Content-Length", "0"))
            _ = self.rfile.read(length)
            release_event.wait(15)
            body = json.dumps({
                "id": "r-upgrade",
                "model": "m",
                "choices": [{"index": 0, "message": {"role": "assistant", "content": "Finished across upgrade."}, "finish_reason": "stop"}],
                "usage": {"prompt_tokens": 10, "completion_tokens": 5},
            }).encode()
            self.send_response(200)
            self.send_header("Content-Type", "application/json")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, *_args):
            pass

    server = http.server.HTTPServer(("127.0.0.1", 0), Handler)
    port = server.server_address[1]
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    return server, port


def check(archive):
    """Test install, active-work upgrade, reinstall, and removal without touching the host or repository."""
    failed = []

    def ok(what, is_so, why=""):
        print(f"{'ok   ' if is_so else 'FAIL '} {what}")
        if not is_so:
            failed.append(what)
            print(f"      {why}")

    sums = archive.parent / "SHA256SUMS"
    if sums.exists():
        ok("the checksum file matches the archive", f"{hashlib.sha256(archive.read_bytes()).hexdigest()}  {archive.name}\n" in sums.read_text())
    with tempfile.TemporaryDirectory(prefix="skein-installed-") as home:
        home = Path(home).resolve()
        local = home / ".local"
        local.mkdir()
        env = {"HOME": str(home), "PATH": "/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin", "TERM": "xterm"}

        def skein(*args):
            r = subprocess.run([local / "bin/skein", *args], cwd=home, env=env, stdin=subprocess.DEVNULL, capture_output=True, text=True)
            return r.returncode, r.stdout, r.stderr

        def install():
            subprocess.run(["tar", "-xzf", archive, "--strip-components", "1", "-C", local], check=True)

        install()
        brought = sorted(str(p.relative_to(local)) for p in local.rglob("*") if p.is_file())
        ok(
            "unpacking the archive installs CLI, app, login helper, manual, and completions",
            all(req in brought for req in REQUIRED_ARCHIVE_FILES),
            brought,
        )
        version = re.match(r"skein-([\d.]+)-", archive.name)[1]
        ok("skein -V prints the version", skein("-V") == (0, f"skein {version}\n", ""), skein("-V"))
        ok("the manual states the version", f".Os Skein {version}\n" in (local / "share/man/man1/skein.1").read_text())
        ok("printing the version writes no files", not (home / ".config").exists() and not (home / ".local/state").exists())
        code, out, err = skein("ask", "Hello?")
        ok("without settings an error names skein config", code != 0 and "skein config" in err, err)
        code, out, err = skein("config")
        ok("skein config creates the settings", (home / ".config/skein/roles").is_dir(), out + err)
        ok("man finds the manual", "skein" in subprocess.run(["man", "-M", str(local / "share/man"), "-w", "skein"], env=env, capture_output=True, text=True).stdout or not shutil.which("man"))
        ok("the archive contains the third-party licenses", "ring" in (local / "share/doc/skein/THIRD-PARTY").read_text())
        ok("the programs contain no build paths", not any(w in p.read_bytes() for w in (b"/Users/", b"/home/runner", b"skein-release-") for p in (local / "bin").iterdir()))

        # Existing files of the user.
        (home / ".config/skein/routes").mkdir(parents=True, exist_ok=True)
        (home / ".config/skein/routes/here.json").write_text('{"base_url": "http://127.0.0.1:9/v1", "model": "m", "billing": "local"}')
        (home / ".config/skein/roles/mine.json").write_text('{"routes": ["here"]}')
        skein("ask", "-r", "mine", "-n", "old", "Is anybody there?")

        def user_files():
            return {
                str(p.relative_to(home)): p.read_bytes()
                for d in (".config/skein", ".local/state/skein")
                for p in (home / d).rglob("*")
                if p.is_file()
            }

        before = user_files()
        ok("a question is recorded even if the request fails", any("threads/mine/old" in f for f in before), list(before))

        # Simulate upgrade during active work: unlink & reinstall binaries while a worker is running.
        release_event = threading.Event()
        server, port = _start_hold_server(release_event)
        try:
            (home / ".config/skein/routes/live.json").write_text(
                json.dumps({"base_url": f"http://127.0.0.1:{port}/v1", "model": "m", "billing": "local", "stream": False})
            )
            (home / ".config/skein/roles/active.json").write_text('{"routes": ["live"], "view": null}')
            code, out, err = skein("ask", "-d", "-r", "active", "-n", "in-flight", "Finish across upgrade")
            ok("active worker starts before upgrade", code == 0, out + err)
            # Unlink binaries just like `brew upgrade` replaces the cellar symlink/binaries mid-flight.
            for rel in ("bin/skein", "bin/skein-app", "bin/skein-login"):
                (local / rel).unlink()
            install()
            release_event.set()
            deadline = time.time() + 10
            finished_answer = ""
            while time.time() < deadline:
                _, list_out, _ = skein("list", "-j")
                if list_out.strip():
                    rows = json.loads(list_out).get("threads", [])
                    match = next((r for r in rows if r.get("name") == "in-flight"), None)
                    if match and match.get("state") == "finished":
                        finished_answer = match.get("answer") or ""
                        break
                time.sleep(0.05)
            ok("active worker completes cleanly after binaries are replaced mid-flight", finished_answer == "Finished across upgrade.", finished_answer)
        finally:
            release_event.set()
            server.shutdown()

        # Verify reinstall and removal preserve user data identically.
        snapshot = user_files()
        install()
        ok("reinstalling does not change the user's files", user_files() == snapshot)
        ok("existing threads are kept", "old" in skein("list")[1] and "in-flight" in skein("list")[1], skein("list"))
        for f in brought:
            (local / f).unlink()
        ok("uninstalling keeps the user's files", user_files() == snapshot)

        # Many users keep their programs in a different directory, behind a symbolic link.
        real = home / "programs"
        (local / "bin").rmdir()
        real.mkdir()
        (real / "other").touch()
        (local / "bin").symlink_to(real)
        subprocess.run(["tar", "-xzf", archive, "--strip-components", "1", "-C", local], stderr=subprocess.DEVNULL)
        ok("a symbolic link to a directory is kept", (local / "bin").is_symlink() and (local / "bin/other").exists())

        # Formula generation verifies SHA-256 and version consistency.
        if re.fullmatch(r"skein-([\d.]+)-macos-arm64\.tar\.gz", archive.name):
            rb = formula(archive, github=True)
            ok("generated Homebrew formula embeds verified version, tag URL, and SHA-256",
               f'version "{version}"' in rb
               and f'/releases/download/v{version}/{archive.name}' in rb
               and hashlib.sha256(archive.read_bytes()).hexdigest() in rb,
               rb)
    print(f"\n{len(failed)} failed" if failed else "\nall passed")
    return bool(failed)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--target", default=None)
    ap.add_argument("--twice", action="store_true")
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--formula", action="store_true")
    ap.add_argument("--write-tap", type=Path, default=None, metavar="DIR", help="write Formula/skein.rb into a tap checkout")
    ap.add_argument("--bump", default=None, metavar="X.Y.Z", help="bump [workspace.package] version in Cargo.toml and Cargo.lock")
    ap.add_argument("--publish", action="store_true", help="verify, build reproducibly, tag, publish GitHub release, and update Homebrew tap")
    ap.add_argument("--dry-run", action="store_true", help="with --publish: run verification, build, and archive checks without tagging or pushing")
    ap.add_argument("--verify-cmd", default=None, metavar="CMD", help="with --publish: shell command to run for release verification instead of scripts/check.py")
    ap.add_argument("--verified", default=None, metavar="EVIDENCE", help="with --publish: record valid reused verification evidence or an alternative release procedure")
    ap.add_argument("--upgrade", action="store_true", help="with --publish: run targeted tap refresh, brew upgrade, and brew test locally")
    ap.add_argument("--tap-repo", default=DEFAULT_TAP_REPO, help=f"Homebrew tap repository (default: {DEFAULT_TAP_REPO})")
    ap.add_argument("--notes", default=None, help="GitHub release notes for --publish")
    ap.add_argument("--github", action="store_true", help="use the tagged GitHub release URL in the formula")
    ap.add_argument("--tag", default=None, help="expected release tag (e.g. v0.2.0)")
    ap.add_argument("--url", help="the address of the archive, if not the local file")
    ap.add_argument("place", nargs="?", type=Path, default=None)
    a = ap.parse_args()
    if a.bump is not None:
        bump(a.bump)
        sys.exit()
    if a.publish:
        publish(a.dry_run, a.verify_cmd, a.verified, a.upgrade, a.tap_repo, a.notes)
        sys.exit()
    if a.place is None:
        ap.error("place is required unless --bump or --publish is specified")
    if a.check:
        sys.exit(check(a.place.resolve()))
    if a.write_tap is not None:
        write_tap(a.write_tap.resolve(), a.place.resolve(), url=a.url, github=a.github, tag=a.tag)
        sys.exit()
    if a.formula:
        print(formula(a.place.resolve(), url=a.url, github=a.github, tag=a.tag), end="")
        sys.exit()
    host = re.search(r"(?m)^host: (.*)$", run("rustc", "-vV"))[1]
    make(a.place.resolve(), a.target or host, a.twice)
