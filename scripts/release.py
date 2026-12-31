#!/usr/bin/env python3
"""Build reproducible Skein release archives, bump workspace versions, and generate Homebrew formulae.

    scripts/release.py OUT                       build an archive from HEAD for this computer
    scripts/release.py --twice OUT               build it twice, in two directories, and compare every byte
    scripts/release.py --target T OUT            for a different platform; requires a linker configured in Cargo
    scripts/release.py --revision REV OUT        build from a specific Git revision (default: HEAD)
    scripts/release.py --version [REV]           verify workspace version inheritance and tags, then print X.Y.Z
    scripts/release.py --bump X.Y.Z              update [workspace.package] version in Cargo.toml and Cargo.lock
    scripts/release.py --formula ARCHIVE [--url URL | --github] [--tag TAG]
                                                 print a Homebrew formula for macOS on Apple silicon
    scripts/release.py --write-tap DIR ARCHIVE [--url URL | --github] [--tag TAG]
                                                 write Formula/skein.rb into a Homebrew tap checkout
    scripts/release.py --archive-name VERSION TARGET
                                                 print the release archive name
    scripts/release.py --sha256 FILE              print a file's SHA-256 digest
    scripts/release.py --verify-sums SUMS ARCHIVE DIGEST [--label LABEL]
                                                 verify SHA256SUMS against an archive digest
    scripts/release.py --verify-archive ARCHIVE COMMIT
                                                 verify an archive's checksum, required files, and commit
    scripts/release.py --verify-release FILE TAG ARCHIVE
                                                 verify GitHub release metadata for a tag and archive

Archive builds use committed files from `git archive`. The archive contains `bin` and `share`,
with no directory entries (preserving symlinks like `~/.local/bin`) and nothing from settings,
keys, or threads. Use `scripts/test_archive.py` to test an archive in isolation, and
`scripts/publish.sh` for verified end-to-end release publication.
"""
import argparse, gzip, hashlib, io, json, os, re, subprocess, sys, tarfile, tempfile, tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PROGRAMS = ["skein", "skein-app"]
NAMES = {"apple-darwin": "macos", "unknown-linux-musl": "linux", "unknown-freebsd": "freebsd"}
REPO_URL = "https://github.com/honk-industries/skein"
MANIFESTS = ("Cargo.toml", "app/Cargo.toml", "shared/Cargo.toml")
SEMVER_RE = re.compile(r"^(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)$")
REQUIRED_ARCHIVE_FILES = (
    "bin/skein",
    "bin/skein-app",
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
        texts = sorted(
            (
                f
                for f in folder.rglob("*")
                if f.is_file()
                and re.match(
                    r"(?i)(licen[cs]e|copying|copyright|notice|unlicense)",
                    f.name,
                )
            ),
            key=lambda f: str(f.relative_to(folder)),
        )
        if not texts:
            out.append("\n(it brings no text of its own)\n")
        out += [
            f"\n--- {f.relative_to(folder)}\n{f.read_text(encoding='utf-8', errors='replace').strip()}\n"
            for f in texts
        ]
    return "".join(out)


def validate_version(version):
    """Require a normal Semantic Versioning X.Y.Z string with no leading zeroes."""
    if not isinstance(version, str) or not SEMVER_RE.fullmatch(version):
        sys.exit(f"release: expected normal semantic version X.Y.Z without leading zeroes, not {version!r}")
    return version


def workspace_version(tree):
    """Read the version from `[workspace.package]` and require every crate to inherit it."""
    root_data = tomllib.loads((tree / "Cargo.toml").read_text(encoding="utf-8"))
    ws_version = root_data.get("workspace", {}).get("package", {}).get("version")
    if not isinstance(ws_version, str) or not ws_version:
        sys.exit("release: Cargo.toml must declare [workspace.package] version")
    validate_version(ws_version)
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


def revision_version(revision="HEAD", root=ROOT):
    """Validate workspace version inheritance and version tags on `revision`."""
    commit = run("git", "rev-parse", "--verify", f"{revision}^{{commit}}", cwd=root).strip()
    tags = re.findall(r"(?m)^v\d\S*$", run("git", "tag", "--points-at", commit, cwd=root))
    with tempfile.TemporaryDirectory(prefix="skein-ver-") as room:
        tree = Path(room)
        for rel in MANIFESTS:
            dest = tree / rel
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_text(run("git", "show", f"{commit}:{rel}", cwd=root), encoding="utf-8")
        return version_of(tree, tags)


def require_clean_tree(root=ROOT):
    """Refuse to bump with pending changes or untracked files."""
    status = run("git", "status", "--porcelain", cwd=root).strip()
    if status:
        sys.exit(f"release: working tree is not clean; commit or stash changes first:\n{status}")


class SumsError(Exception):
    """A malformed or conflicting SHA256SUMS entry."""

    def __init__(self, kind, detail):
        super().__init__(detail)
        self.kind = kind
        self.detail = detail


def _parse_sha256sums(text, source_label):
    """Parse SHA256SUMS into `{filename: digest}`, rejecting malformed or conflicting lines."""
    entries = {}
    for lineno, raw in enumerate(text.splitlines(), 1):
        if not raw.strip():
            continue
        match = re.fullmatch(r"([0-9a-f]{64})  (\S+)", raw)
        if not match:
            raise SumsError(
                "malformed",
                f"{source_label} line {lineno} is not a valid SHA-256 entry: {raw!r}",
            )
        digest, name = match.groups()
        if name in entries and entries[name] != digest:
            raise SumsError(
                "conflict",
                f"{source_label} contains conflicting digests for {name}",
            )
        entries[name] = digest
    return entries


def sha256_file(path):
    """Return the lowercase SHA-256 digest of a file."""
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def archive_name(version, target):
    """Return the archive name for a workspace version and Rust target triple."""
    validate_version(version)
    arch, system = target.split("-", 1)
    return (
        f"skein-{version}-{NAMES.get(system, system)}-"
        f"{'arm64' if arch == 'aarch64' else arch}.tar.gz"
    )


def verify_sha256sums(sums_path, archive_name, expected_digest, label=None):
    """Require a checksum file to contain exactly the expected archive digest."""
    label = label or str(sums_path)
    try:
        text = Path(sums_path).read_text(encoding="utf-8")
    except OSError as exc:
        sys.exit(f"release: could not read {label}: {exc}")
    try:
        entries = _parse_sha256sums(text, label)
    except SumsError as exc:
        if exc.kind == "malformed":
            sys.exit(f"release: {label} contains a malformed SHA-256 entry")
        sys.exit(f"release: {label} contains conflicting digests")
    if entries.get(archive_name) != expected_digest:
        sys.exit(f"release: {label} does not match rebuilt archive ({expected_digest})")


def verify_release_metadata(metadata_path, tag, archive_name):
    """Require an existing GitHub release to be published and contain its required assets."""
    try:
        metadata = json.loads(Path(metadata_path).read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        sys.exit(f"release: could not read GitHub release metadata for {tag}: {exc}")
    if not isinstance(metadata, dict):
        sys.exit(f"release: GitHub release metadata for {tag} is not an object")
    if metadata.get("isDraft"):
        sys.exit(
            f"release: existing GitHub release {tag} is still a draft; "
            "delete or finish it before publishing"
        )
    assets = metadata.get("assets", [])
    if not isinstance(assets, list):
        sys.exit(f"release: GitHub release metadata for {tag} has invalid assets")
    names = {asset.get("name") for asset in assets if isinstance(asset, dict)}
    missing = sorted({archive_name, "SHA256SUMS"} - names)
    if missing:
        sys.exit(
            f"release: existing GitHub release {tag} is missing required asset(s): "
            + ", ".join(missing)
        )


def bump(new_version, root=ROOT):
    """Update `[workspace.package]` version in Cargo.toml and refresh Cargo.lock."""
    validate_version(new_version)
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
    print("then: sh scripts/publish.sh [--dry-run] [--upgrade]")


def build(target, revision, root=ROOT):
    """The files of the archive, by their path in it, and the version."""
    commit, when = run("git", "log", "-1", "--format=%H %ct", revision, cwd=root).split()
    with tempfile.TemporaryDirectory(prefix="skein-release-") as room:
        room = Path(room).resolve()
        tree = room / "skein"
        tree.mkdir()
        subprocess.run(["tar", "-x", "-C", tree], input=subprocess.run(["git", "archive", commit], cwd=root, check=True, stdout=subprocess.PIPE).stdout, check=True)
        version = version_of(tree, re.findall(r"(?m)^v\d\S*$", run("git", "tag", "--points-at", commit, cwd=root)))
        cargo = Path(os.environ.get("CARGO_HOME") or Path.home() / ".cargo").resolve()
        # Remove build paths, which are private and would make builds differ.
        places = [(tree, "/skein"), (room, "/build"), (cargo, "/cargo"), (Path.home(), "/home")]
        env = {k: v for k, v in os.environ.items() if not k.startswith(("RUSTFLAGS", "CARGO_ENCODED", "CARGO_BUILD"))}
        env |= {
            "CARGO_ENCODED_RUSTFLAGS": "\x1f".join(f"--remap-path-prefix={a}={b}" for a, b in reversed(places)),
            "CFLAGS": " ".join(f"-ffile-prefix-map={a}={b}" for a, b in reversed(places)),
            "CARGO_TARGET_DIR": str(room / "target"),
            # Strip debuginfo: C dependencies' unremapped source paths would otherwise be embedded.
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

        put("share/man/man1/skein.1", "skein.1")
        manual, mode = files["share/man/man1/skein.1"]
        stated = manual.replace(b"\n.Os\n", f"\n.Os Skein {version}\n".encode(), 1)
        if stated == manual:
            sys.exit("release: skein.1 has no .Os line for the version")
        files["share/man/man1/skein.1"] = (stated, mode)
        put("share/zsh/site-functions/_skein", "_skein")
        put("share/bash-completion/completions/skein", "skein.bash")
        installed = (tree / "docs/installed.md").read_text(encoding="utf-8")
        if "@COMMIT@" not in installed:
            sys.exit("release: docs/installed.md has no @COMMIT@ placeholder")
        files["share/doc/skein/README.md"] = (installed.replace("@COMMIT@", commit).encode("utf-8"), 0o644)
        put("share/doc/skein/LICENSE", "LICENSE")
        files["share/doc/skein/THIRD-PARTY"] = (licences(tree, env, target).encode(), 0o644)
        files["share/doc/skein/COMMIT"] = (f"{commit}\n".encode(), 0o644)
        return files, version, int(when)


def pack(files, top, when):
    """Identical files produce an identical archive."""
    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode="w", format=tarfile.USTAR_FORMAT) as tar:
        # Omit directory entries. On extraction, tar replaces a symbolic link of the same name with
        # a directory.
        for name in sorted(files):
            info = tarfile.TarInfo(f"{top}/{name}")
            data, info.mode = files[name]
            info.mtime, info.size = when, len(data)
            tar.addfile(info, io.BytesIO(data))
    out = io.BytesIO()
    with gzip.GzipFile(fileobj=out, mode="wb", mtime=0, filename="", compresslevel=6) as z:
        z.write(raw.getvalue())
    return out.getvalue()


def make(out, target, twice, revision="HEAD", root=ROOT):
    files, version, when = build(target, revision, root=root)
    if twice:
        other = build(target, revision, root=root)[0]
        if differ := [f for f in files if files[f] != other[f]]:
            sys.exit(f"release: these files differ between two builds: {', '.join(differ)}")
        print("built twice: identical")
    top = archive_name(version, target).removesuffix(".tar.gz")
    data = pack(files, top, when)
    out.mkdir(parents=True, exist_ok=True)
    archive = out / f"{top}.tar.gz"
    archive.write_bytes(data)
    # In the format of shasum -c and sha256sum -c, for all archives in the directory.
    sums = "".join(f"{sha256_file(f)}  {f.name}\n" for f in sorted(out.glob("skein-*.tar.gz")))
    (out / "SHA256SUMS").write_text(sums)
    print(f"{archive}: {len(data):,} bytes\n{sha256_file(archive)}")
    return archive


def archive_sha256(archive):
    digest = sha256_file(archive)
    sums = archive.parent / "SHA256SUMS"
    if sums.exists():
        try:
            entries = _parse_sha256sums(sums.read_text(encoding="utf-8"), str(sums))
        except SumsError as exc:
            sys.exit(f"release: {exc.detail}")
        if entries.get(archive.name) != digest:
            sys.exit(f"release: SHA256SUMS does not match {archive.name} ({digest})")
    return digest


def verify_archive_manifest(archive):
    named = re.fullmatch(r"skein-([\d.]+)-macos-arm64\.tar\.gz", archive.name)
    if not named:
        sys.exit("release: a formula requires an archive for macOS on Apple silicon")
    version = validate_version(named[1])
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


def verify_archive(archive, commit):
    """Require an archive that matches SHA256SUMS, is complete, and was built from `commit`."""
    if not archive.is_file():
        sys.exit(f"release: {archive} does not exist")
    if not (archive.parent / "SHA256SUMS").is_file():
        sys.exit(f"release: {archive.parent} has no SHA256SUMS")
    archive_sha256(archive)
    verify_archive_manifest(archive)
    top = archive.name.removesuffix(".tar.gz")
    with tarfile.open(archive) as tar:
        built = tar.extractfile(f"{top}/share/doc/skein/COMMIT").read().decode().strip()
    if built != commit:
        sys.exit(f"release: {archive.name} was built from {built}, not {commit}")


def formula(archive, url=None, github=False, tag=None):
    """Generate a Homebrew formula that refers to one verified Apple silicon archive by SHA-256."""
    version = verify_archive_manifest(archive)
    if tag and tag.removeprefix("v") != version:
        sys.exit(f"release: tag {tag!r} does not match archive version {version!r}")
    resolved_tag = tag or f"v{version}"
    resolved_url = url or (f"{REPO_URL}/releases/download/{resolved_tag}/{archive.name}" if (github or tag) else archive.as_uri())
    digest = archive_sha256(archive)
    return f"""class Skein < Formula
  desc "Unix agent runtime for software engineering and research"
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
  end
end
"""


def write_tap(tap_dir, archive, url=None, github=False, tag=None):
    """Write `Formula/skein.rb` into a checkout of `honk-industries/homebrew-tap`."""
    content = formula(archive, url=url, github=github, tag=tag)
    formula_path = tap_dir / "Formula" / "skein.rb"
    formula_path.parent.mkdir(parents=True, exist_ok=True)
    formula_path.write_text(content, encoding="utf-8")
    print(f"wrote {formula_path}")
    return formula_path


def check_tap_version(tap_dir, candidate):
    """Refuse to replace a newer tap formula with an older candidate version."""
    formula_path = tap_dir / "Formula" / "skein.rb"
    if not formula_path.is_file():
        return
    match = re.search(r'(?m)^  version "([^"]+)"$', formula_path.read_text(encoding="utf-8"))
    if not match:
        sys.exit(f"release: {formula_path} has no version")
    current = validate_version(match.group(1))
    candidate = validate_version(candidate)
    parts = lambda version: tuple(int(part) for part in version.split("."))
    if parts(candidate) < parts(current):
        sys.exit(f"release: refusing to replace tap version {current} with older {candidate}")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--target", default=None)
    ap.add_argument("--twice", action="store_true")
    ap.add_argument("--revision", default="HEAD", help="Git revision to build (default: HEAD)")
    ap.add_argument("--version", nargs="?", const="HEAD", default=None, metavar="REV", help="verify workspace version inheritance and tags on REV")
    ap.add_argument("--formula", action="store_true")
    ap.add_argument("--write-tap", type=Path, default=None, metavar="DIR", help="write Formula/skein.rb into a tap checkout")
    ap.add_argument("--bump", default=None, metavar="X.Y.Z", help="bump [workspace.package] version in Cargo.toml and Cargo.lock")
    ap.add_argument("--archive-name", nargs=2, metavar=("VERSION", "TARGET"), help="print the release archive name")
    ap.add_argument("--sha256", type=Path, metavar="FILE", help="print a file's SHA-256 digest")
    ap.add_argument("--verify-sums", nargs=3, metavar=("SUMS", "ARCHIVE", "DIGEST"), help="verify SHA256SUMS against an archive digest")
    ap.add_argument("--label", default=None, help="label for --verify-sums diagnostics")
    ap.add_argument("--verify-archive", nargs=2, metavar=("ARCHIVE", "COMMIT"), help="verify an archive's checksum, files, and commit")
    ap.add_argument("--check-tap-version", nargs=2, metavar=("TAP_DIR", "VERSION"), help="refuse to replace a newer tap formula with an older version")
    ap.add_argument("--verify-release", nargs=3, metavar=("FILE", "TAG", "ARCHIVE"), help="verify GitHub release metadata")
    ap.add_argument("--github", action="store_true", help="use the tagged GitHub release URL in the formula")
    ap.add_argument("--tag", default=None, help="expected release tag (e.g. v0.2.0)")
    ap.add_argument("--url", help="the address of the archive, if not the local file")
    ap.add_argument("place", nargs="?", type=Path, default=None)
    a = ap.parse_args()
    if a.version is not None:
        print(revision_version(a.version))
        sys.exit()
    if a.bump is not None:
        bump(a.bump)
        sys.exit()
    if a.archive_name is not None:
        print(archive_name(*a.archive_name))
        sys.exit()
    if a.sha256 is not None:
        print(sha256_file(a.sha256))
        sys.exit()
    if a.verify_sums is not None:
        verify_sha256sums(*a.verify_sums, label=a.label)
        sys.exit()
    if a.verify_archive is not None:
        verify_archive(Path(a.verify_archive[0]).resolve(), a.verify_archive[1])
        sys.exit()
    if a.check_tap_version is not None:
        check_tap_version(Path(a.check_tap_version[0]).resolve(), a.check_tap_version[1])
        sys.exit()
    if a.verify_release is not None:
        verify_release_metadata(*a.verify_release)
        sys.exit()
    if a.place is None:
        ap.error("place is required unless --bump or --version is specified")
    if a.write_tap is not None:
        write_tap(a.write_tap.resolve(), a.place.resolve(), url=a.url, github=a.github, tag=a.tag)
        sys.exit()
    if a.formula:
        print(formula(a.place.resolve(), url=a.url, github=a.github, tag=a.tag), end="")
        sys.exit()
    host = re.search(r"(?m)^host: (.*)$", run("rustc", "-vV"))[1]
    make(a.place.resolve(), a.target or host, a.twice, revision=a.revision)
