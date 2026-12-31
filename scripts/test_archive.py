#!/usr/bin/env python3
"""Test a built Skein release archive in an isolated temporary home directory.

Usage: scripts/test_archive.py ARCHIVE
Exit status: 0 when all installation, mid-flight upgrade, reinstallation, removal,
symlink-preservation, and formula checks pass; 1 otherwise.
"""
import argparse, hashlib, http.server, json, re, shutil, subprocess, sys, tempfile, threading, time
from pathlib import Path

SCRIPTS_DIR = Path(__file__).resolve().parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

import release  # noqa: E402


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
    """Test install, upgrade during work, reinstall, and removal in isolation."""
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
            "unpacking the archive installs CLI, app, manual, and completions",
            all(req in brought for req in release.REQUIRED_ARCHIVE_FILES),
            brought,
        )
        version = re.match(r"skein-([\d.]+)-", archive.name)[1]
        ok("skein -V prints the version", skein("-V") == (0, f"skein {version}\n", ""), skein("-V"))
        ok(
            "the archive contains no Python helper or script",
            not any(p.suffix == ".py" for p in local.rglob("*")) and not (local / "bin/skein-login").exists(),
        )
        empty_bin = home / "empty-bin"
        empty_bin.mkdir()
        no_python = subprocess.run(
            [local / "bin/skein", "-V"],
            cwd=home,
            env={"HOME": str(home), "PATH": str(empty_bin), "TERM": "xterm"},
            capture_output=True,
            text=True,
        )
        ok(
            "the installed CLI runs without Python on PATH",
            no_python.returncode == 0 and no_python.stdout == f"skein {version}\n",
            no_python.stderr,
        )
        ok("the manual states the version", f".Os Skein {version}\n" in (local / "share/man/man1/skein.1").read_text())
        installed_readme = (local / "share/doc/skein/README.md").read_text()
        archive_commit = (local / "share/doc/skein/COMMIT").read_text().strip()
        relative = [
            target
            for target in re.findall(r"!?\[[^\]]*\]\(([^)]+)\)", installed_readme)
            if not target.startswith(("http://", "https://", "mailto:", "#"))
        ]
        ok("the installed README has no relative links or images", not relative, relative)
        ok(
            "the installed README links are pinned to the archive commit",
            "@COMMIT@" not in installed_readme
            and f"/tree/{archive_commit}" in installed_readme
            and f"/blob/{archive_commit}/" in installed_readme,
            archive_commit,
        )
        ok("printing the version writes no files", not (home / ".config").exists() and not (home / ".local/state").exists())
        code, out, err = skein("ask", "Hello?")
        ok("without settings an error names skein config", code != 0 and "skein config" in err, err)
        code, out, err = skein("config")
        ok("skein config creates the settings", (home / ".config/skein/roles").is_dir(), out + err)
        ok("man finds the manual", "skein" in subprocess.run(["man", "-M", str(local / "share/man"), "-w", "skein"], env=env, capture_output=True, text=True).stdout or not shutil.which("man"))
        third_party = (local / "share/doc/skein/THIRD-PARTY").read_text()
        ok(
            "the archive contains the third-party licenses and nested notices",
            "ring 0.17.14" in third_party
            and "--- src/polyfill/once_cell/LICENSE-MIT" in third_party
            and "--- third_party/fiat/LICENSE" in third_party
            and "fiat-crypto authors" in third_party,
        )
        ok("the programs contain no build paths", not any(w in p.read_bytes() for w in (b"/Users/", b"/home/runner", b"skein-release-") for p in (local / "bin").iterdir()))

        # Files that the user already had before the upgrade.
        (home / ".config/skein/routes").mkdir(parents=True, exist_ok=True)
        (home / ".config/skein/routes/here.json").write_text('{"base_url": "http://127.0.0.1:9/v1", "model": "m", "billing": "local"}')
        (home / ".config/skein/roles/mine.json").write_text('{"model": "here", "files": "none"}')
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

        # Simulate an upgrade during active work by replacing the binaries while a worker runs.
        release_event = threading.Event()
        server, port = _start_hold_server(release_event)
        try:
            (home / ".config/skein/routes/live.json").write_text(
                json.dumps({"base_url": f"http://127.0.0.1:{port}/v1", "model": "m", "billing": "local", "stream": False})
            )
            (home / ".config/skein/roles/active.json").write_text('{"model": "live", "files": "none"}')
            code, out, err = skein("ask", "-d", "-r", "active", "-n", "in-flight", "Finish across upgrade")
            ok("active worker starts before upgrade", code == 0, out + err)
            # Unlink the binaries mid-flight, as `brew upgrade` replaces the cellar links.
            for rel in ("bin/skein", "bin/skein-app"):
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
            rb = release.formula(archive, github=True)
            ok("generated Homebrew formula embeds verified version, tag URL, and SHA-256",
               f'version "{version}"' in rb
               and f'/releases/download/v{version}/{archive.name}' in rb
               and hashlib.sha256(archive.read_bytes()).hexdigest() in rb,
               rb)
    print(f"\n{len(failed)} failed" if failed else "\nall passed")
    return bool(failed)


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("archive", type=Path, help="Path to a built skein-*.tar.gz archive")
    args = ap.parse_args()
    sys.exit(check(args.archive.resolve()))
