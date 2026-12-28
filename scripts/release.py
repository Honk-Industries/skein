#!/usr/bin/env python3
"""Create an archive for distribution, and its checksum (Python 3 standard library only).

    scripts/release.py OUT              build the last commit for this computer
    scripts/release.py --twice OUT      build it twice, in two directories, and compare every byte
    scripts/release.py --target T OUT   for a different platform; requires a linker configured in Cargo
    scripts/release.py --check ARCHIVE  test installing, using and uninstalling it in a temporary home directory
    scripts/release.py --formula ARCHIVE [--url URL]
                                        print a Homebrew formula that installs this archive (macOS on Apple silicon)

This builds only committed files, in a temporary directory, and publishes nothing. The archive contains `bin`
and `share`, so it is installed by unpacking it in ~/.local. It contains nothing that is stored in the
directories for settings, keys or threads.
"""
import argparse, gzip, hashlib, io, json, os, re, shutil, subprocess, sys, tarfile, tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PROGRAMS = ["skein", "skein-app"]
NAMES = {"apple-darwin": "macos", "unknown-linux-musl": "linux", "unknown-freebsd": "freebsd"}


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


def version_of(tree, tags):
    """The version, if everything that states it agrees. `tags`: the version tags of the commit."""
    found = {f: re.search(r'(?m)^version = "(.*)"', (tree / f).read_text())[1] for f in ("Cargo.toml", "app/Cargo.toml", "shared/Cargo.toml")}
    found |= {f"tag {t}": t.removeprefix("v") for t in tags}
    if len(set(found.values())) != 1:
        sys.exit("release: the versions differ: " + ", ".join(f"{k}: {v}" for k, v in found.items()))
    return found["Cargo.toml"]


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


def formula(archive, url):
    """A formula refers to one archive by its checksum, so it can't install anything else."""
    named = re.fullmatch(r"skein-([\d.]+)-macos-arm64\.tar\.gz", archive.name)
    if not named:
        sys.exit("release: a formula requires an archive for macOS on Apple silicon")
    with tarfile.open(archive) as tar:
        top = archive.name.removesuffix(".tar.gz")
        manual = tar.extractfile(f"{top}/share/man/man1/skein.1").read().decode()
    if f".Os Skein {named[1]}\n" not in manual:
        sys.exit("release: the manual in the archive states a different version")
    return f"""class Skein < Formula
  desc "Ask a language model about a directory"
  homepage "https://github.com/Honk-Industries/skein"
  url "{url or archive.as_uri()}"
  version "{named[1]}"
  sha256 "{hashlib.sha256(archive.read_bytes()).hexdigest()}"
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
    "After an upgrade, close any open Skein windows and run skein again."
  end

  test do
    assert_equal "skein #{{version}}\\n", shell_output("#{{bin}}/skein -V")
  end
end
"""


def check(archive):
    """Test the installation without using the repository."""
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
        env = {"HOME": str(home), "PATH": "/usr/bin:/bin:/usr/sbin:/sbin", "TERM": "xterm"}

        def skein(*args):
            r = subprocess.run([local / "bin/skein", *args], cwd=home, env=env, stdin=subprocess.DEVNULL, capture_output=True, text=True)
            return r.returncode, r.stdout, r.stderr

        def install():
            subprocess.run(["tar", "-xzf", archive, "--strip-components", "1", "-C", local], check=True)

        install()
        brought = sorted(str(p.relative_to(local)) for p in local.rglob("*") if p.is_file())
        ok("unpacking the archive installs the programs and the manual", (local / "bin/skein").exists() and "share/man/man1/skein.1" in brought, brought)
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
        install()
        ok("reinstalling does not change the user's files", user_files() == before)
        ok("existing threads are kept", "old" in skein("list")[1], skein("list"))
        for f in brought:
            (local / f).unlink()
        ok("uninstalling keeps the user's files", user_files() == before)
        # Many users keep their programs in a different directory, behind a symbolic link.
        real = home / "programs"
        (local / "bin").rmdir()
        real.mkdir()
        (real / "other").touch()
        (local / "bin").symlink_to(real)
        subprocess.run(["tar", "-xzf", archive, "--strip-components", "1", "-C", local], stderr=subprocess.DEVNULL)
        ok("a symbolic link to a directory is kept", (local / "bin").is_symlink() and (local / "bin/other").exists())
    print(f"\n{len(failed)} failed" if failed else "\nall passed")
    return bool(failed)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--target", default=None)
    ap.add_argument("--twice", action="store_true")
    ap.add_argument("--check", action="store_true")
    ap.add_argument("--formula", action="store_true")
    ap.add_argument("--url", help="the address of the archive, if not the local file")
    ap.add_argument("place", type=Path)
    a = ap.parse_args()
    if a.check:
        sys.exit(check(a.place.resolve()))
    if a.formula:
        print(formula(a.place.resolve(), a.url), end="")
        sys.exit()
    host = re.search(r"(?m)^host: (.*)$", run("rustc", "-vV"))[1]
    make(a.place.resolve(), a.target or host, a.twice)
