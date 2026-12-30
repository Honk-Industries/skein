#!/usr/bin/env python3
"""Coordinate Skein's mandatory verification suite (Python 3 stdlib only).

Usage: scripts/check.py [--json] [--out PATH] [--verbose] [--keep-going]
Exit status: 0 when every mandatory check passes; 1 on failure or timeout;
128 + signal on SIGINT/SIGTERM.

Progress and failure diagnostics go to stderr. `--json` writes a compact
structured report to stdout; `--out PATH` writes the same report to PATH.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path
from typing import Any

SCRIPTS_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPTS_DIR.parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

import check_deps  # noqa: E402

# Five core invariants required by name so none can silently disappear:
# exact accounting, no unsolicited requests, zero storage I/O when disabled,
# fail-closed settings validation, and SIGKILL recovery at every step.
REQUIRED_CORE_TESTS = (
    "pico_usd_amounts_are_exact_and_conserved",
    "no_request_is_sent_without_user_input",
    "disabled_storage_performs_no_io",
    "invalid_settings_fail_closed",
    "sigkill_at_every_step_is_recoverable",
)

REQUIRED_APP_SUBCHECKS = (
    "app_build_release",
    "app_build_pretend",
    "app_pretend_tests",
    "app_real_tests",
)

_PACKAGE_META = {
    "skein": ("core_tests", "Running core tests"),
    "skein-app": ("app_tests", "Running application tests"),
    "skein-shared": ("shared_tests", "Running shared tests"),
}

_UNITTEST_DRIVER = """
import importlib.util, io, json, sys, unittest
from pathlib import Path
test_path, out_path = Path(sys.argv[1]).resolve(), Path(sys.argv[2])
sys.path.insert(0, str(test_path.parent))
spec = importlib.util.spec_from_file_location(test_path.stem, test_path)
if spec is None or spec.loader is None:
    raise SystemExit(f"could not load {test_path}")
mod = importlib.util.module_from_spec(spec)
sys.modules[spec.name] = mod
spec.loader.exec_module(mod)
buf = io.StringIO()
res = unittest.TextTestRunner(stream=buf, verbosity=1).run(unittest.defaultTestLoader.loadTestsFromModule(mod))
out_path.write_text(json.dumps({
    "tests_run": res.testsRun,
    "failures": [[str(t), tb] for t, tb in res.failures],
    "errors": [[str(t), tb] for t, tb in res.errors],
    "skipped": [[str(t), r] for t, r in res.skipped],
    "expected_failures": [[str(t), tb] for t, tb in res.expectedFailures],
    "unexpected_successes": [str(t) for t in res.unexpectedSuccesses],
    "was_successful": res.wasSuccessful(),
    "output": buf.getvalue(),
}), encoding="utf-8")
passed = res.wasSuccessful() and res.testsRun > 0 and not res.skipped and not res.expectedFailures
raise SystemExit(0 if passed else 1)
""".strip()


def _signal_group(proc: subprocess.Popen[str], signum: int) -> None:
    try:
        os.killpg(proc.pid, signum)
    except ProcessLookupError:
        return
    except OSError:
        if signum == signal.SIGKILL:
            proc.kill()
        else:
            proc.terminate()


def terminate_group(proc: subprocess.Popen[str], grace_s: float = 2.0) -> None:
    """Terminate a child process group with SIGTERM, then SIGKILL any surviving members."""
    _signal_group(proc, signal.SIGTERM)
    try:
        proc.wait(timeout=grace_s)
    except subprocess.TimeoutExpired:
        pass
    # Always send SIGKILL to the process group even if the direct child already exited,
    # because a grandchild in the same group may have ignored SIGTERM and kept pipes open.
    _signal_group(proc, signal.SIGKILL)
    try:
        proc.wait(timeout=5.0)
    except subprocess.TimeoutExpired:
        pass


def _escalate_kill(proc: subprocess.Popen[str], grace_s: float) -> None:
    time.sleep(grace_s)
    _signal_group(proc, signal.SIGKILL)


def _drain_after_kill(proc: subprocess.Popen[str]) -> tuple[str, str]:
    try:
        stdout, stderr = proc.communicate(timeout=5.0)
        return stdout or "", stderr or ""
    except subprocess.TimeoutExpired:
        for stream in (proc.stdout, proc.stderr):
            if stream is not None:
                try:
                    stream.close()
                except OSError:
                    pass
        return "", ""


def parse_cargo_test_output(
    stdout: str,
    stderr: str,
    returncode: int,
    *,
    required_tests: tuple[str, ...] = (),
) -> dict[str, Any]:
    """Parse stable `cargo test` output and verify completeness.

    Stable Rust libtest has no JSON format without nightly `-Z unstable-options`.
    Assumptions: Cargo prints one `Running ...` or `Doc-tests ...` line to stderr
    per test binary, each completed binary prints one `test result: ...` summary to
    stdout, and each test prints `test <name> ... <ok|FAILED|ignored[, reason]>`.
    Fails closed on non-zero exit, missing/crashed binaries, empty runs,
    ignored/filtered tests, or missing/duplicate required tests.
    """
    violations: list[str] = []
    if returncode != 0:
        violations.append(f"cargo test exited with status {returncode}")

    summaries = re.findall(
        r"(?m)^test result: (\w+)\. (\d+) passed; (\d+) failed; (\d+) ignored; \d+ measured; (\d+) filtered out",
        stdout,
    )
    totals = [tuple(int(n) for n in m[1:]) for m in summaries]
    bad_statuses = sorted({m[0] for m in summaries if m[0] != "ok"})
    passed, failed, ignored, filtered = (sum(c) for c in zip(*totals)) if totals else (0, 0, 0, 0)
    started = len(re.findall(r"(?m)^\s+(?:Running|Doc-tests) ", stderr))

    if started == 0:
        violations.append("no test binaries were started")
    elif started != len(totals):
        violations.append(f"{started} test binaries started but {len(totals)} reported a result")
    if bad_statuses:
        violations.append(f"test binary reported non-ok status: {', '.join(bad_statuses)}")
    if passed == 0:
        violations.append("no test passed")
    if failed:
        violations.append(f"{failed} test(s) failed")
    if ignored:
        violations.append(f"{ignored} test(s) ignored; all tests must run")
    if filtered:
        violations.append(f"{filtered} test(s) filtered out; all tests must run")

    # Non-greedy name match captures doc-test names containing spaces as well.
    results = re.findall(r"(?m)^test (.+?)(?: - should panic)? \.\.\. (ok|FAILED|ignored(?:, .*)?)$", stdout)
    ok_names = [name for name, st in results if st == "ok"]
    not_ok = sorted(name for name, st in results if st != "ok")
    for req in required_tests:
        if (seen := ok_names.count(req)) != 1:
            violations.append(f"required test {req!r} passed {seen} time(s); expected 1")

    excerpt = ""
    if violations:
        blocks = re.findall(r"(?ms)^failures:\n.*?(?=^test result: |\Z)", stdout)
        text = "\n".join(b.strip() for b in blocks).strip() if blocks else (stderr + "\n" + stdout).strip()
        excerpt = text[-4000:]
    return {
        "ok": not violations, "test_binaries": len(totals), "passed": passed,
        "failed": failed, "ignored": ignored, "filtered": filtered,
        "not_ok": not_ok, "violations": violations, "excerpt": excerpt,
    }


def discover_workspace_members(repo_root: Path) -> tuple[list[str], str | None]:
    """Return every Cargo workspace member, including crates excluded by default-members."""
    meta, err = check_deps.load_cargo_metadata(repo_root, no_deps=True)
    if meta is None:
        return [], err or "cargo metadata unavailable"
    ws_ids = set(meta.get("workspace_members", []))
    names = [
        p["name"]
        for p in meta["packages"]
        if isinstance(p, dict) and p.get("id") in ws_ids and isinstance(p.get("name"), str)
    ]
    if not names:
        return [], "cargo metadata returned no workspace members"
    order = {"skein": 0, "skein-app": 1, "skein-shared": 2}
    return sorted(set(names), key=lambda n: (order.get(n, 99), n)), None


def run_process(
    cmd: list[str],
    *,
    cwd: Path,
    env: dict[str, str] | None = None,
    timeout_s: float,
    current_proc: list[tuple[subprocess.Popen[str], float] | None],
    interrupted_sig: list[int],
    grace_s: float = 2.0,
    inherit_stderr: bool = False,
) -> tuple[int | None, str, str, bool]:
    """Run one child command in its own process group with timeout and interrupt cleanup.

    `current_proc` is a single-element slot updated on the main thread without a lock
    so signal handlers can inspect it safely without self-deadlocking.
    """
    if interrupted_sig:
        return None, "", "", False
    try:
        proc = subprocess.Popen(
            cmd,
            cwd=cwd,
            env=env,
            stdout=subprocess.PIPE,
            stderr=None if inherit_stderr else subprocess.PIPE,
            text=True,
            start_new_session=True,
        )
    except OSError as exc:
        return 127, "", str(exc), False

    current_proc[0] = (proc, grace_s)
    timed_out = False
    try:
        # Close the window where a signal arrived between Popen() and publishing current_proc.
        if interrupted_sig:
            terminate_group(proc, grace_s=grace_s)
            stdout, stderr = _drain_after_kill(proc)
            return proc.returncode, stdout, stderr, False
        try:
            stdout, stderr = proc.communicate(timeout=timeout_s)
        except subprocess.TimeoutExpired:
            timed_out = True
            terminate_group(proc, grace_s=grace_s)
            stdout, stderr = _drain_after_kill(proc)
    finally:
        current_proc[0] = None
    return proc.returncode, stdout or "", stderr or "", timed_out


def run_unittest_suite(
    test_path: Path,
    *,
    repo_root: Path,
    room: Path,
    env: dict[str, str] | None = None,
    timeout_s: float,
    current_proc: list[tuple[subprocess.Popen[str], float] | None],
    interrupted_sig: list[int],
) -> dict[str, Any]:
    """Execute a Python unittest module in a subprocess and read its structured JSON result."""
    result_file = room / f"unittest-{test_path.stem}-{time.monotonic_ns()}.json"
    cmd = [sys.executable, "-B", "-W", "ignore", "-c", _UNITTEST_DRIVER, str(test_path), str(result_file)]
    rc, stdout, stderr, timed_out = run_process(
        cmd,
        cwd=repo_root,
        env=env,
        timeout_s=timeout_s,
        current_proc=current_proc,
        interrupted_sig=interrupted_sig,
    )
    if interrupted_sig:
        return {"status": "interrupted", "count": 0, "detail": "interrupted", "excerpt": ""}
    if timed_out:
        return {"status": "timed_out", "count": 0, "detail": f"timed out after {timeout_s}s", "excerpt": ""}
    if not result_file.is_file():
        return {
            "status": "failed",
            "count": 0,
            "detail": f"test runner exited {rc} without structured results",
            "excerpt": (stderr + "\n" + stdout).strip()[-4000:],
        }
    try:
        payload = json.loads(result_file.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        return {
            "status": "failed",
            "count": 0,
            "detail": f"invalid unittest JSON: {exc}",
            "excerpt": (stderr + "\n" + stdout).strip()[-4000:],
        }

    tests_run = int(payload.get("tests_run", 0))
    failures = payload.get("failures", [])
    errors = payload.get("errors", [])
    skipped = payload.get("skipped", [])
    expected_failures = payload.get("expected_failures", [])
    unexpected = payload.get("unexpected_successes", [])
    problems = [p for p in (
        f"exited with status {rc}" if rc != 0 else "",
        "no tests ran" if tests_run <= 0 else "",
        f"{len(failures)} test failure(s)" if failures else "",
        f"{len(errors)} test error(s)" if errors else "",
        f"{len(skipped)} test(s) skipped; all tests must run" if skipped else "",
        f"{len(expected_failures)} expected failure(s); all tests must pass" if expected_failures else "",
        f"{len(unexpected)} unexpected success(es)" if unexpected else "",
    ) if p]
    if not payload.get("was_successful") and not problems:
        problems.append("unittest reported unsuccessful run")
    if not problems:
        return {"status": "passed", "count": tests_run, "detail": "", "excerpt": ""}
    parts = [tb.strip() for _, tb in failures + errors + expected_failures]
    if skipped:
        parts.append("Skipped:\n" + "\n".join(f"  {t}: {r}" for t, r in skipped))
    excerpt = ("\n\n".join(parts) or payload.get("output", "") or stderr).strip()[-4000:]
    return {"status": "failed", "count": tests_run, "detail": "; ".join(problems), "excerpt": excerpt}


def _suggest_cargo_repeat(stderr: str, default_cmd: list[str]) -> list[str]:
    match = re.search(r"error: test failed, to rerun pass `([^`]+)`", stderr)
    return ["cargo", "test", "--offline", "--locked", *shlex.split(match.group(1))] if match else default_cmd


def _validate_app_report(app_report: Any, rc: int | None) -> tuple[list[dict[str, Any]], str | None]:
    """Validate structured output from `app/tests/run.py`."""
    if not isinstance(app_report, dict):
        return [], f"app/tests/run.py exited {rc} without a valid JSON report"
    raw_checks = app_report.get("checks")
    if not isinstance(raw_checks, list) or not raw_checks:
        return [], f"app/tests/run.py exited {rc} with empty checks list"
    valid_checks: list[dict[str, Any]] = []
    for item in raw_checks:
        if not isinstance(item, dict) or not isinstance(item.get("name"), str) or not isinstance(item.get("status"), str):
            return [], f"app/tests/run.py returned malformed check entry: {item!r}"
        valid_checks.append(item)
    subchecks_passed = all(c["status"] == "passed" for c in valid_checks)
    if subchecks_passed:
        if rc != 0 or app_report.get("ok") is not True or app_report.get("interrupted"):
            return valid_checks, f"app/tests/run.py exited {rc} (ok={app_report.get('ok')}, interrupted={app_report.get('interrupted')})"
        names = {c["name"] for c in valid_checks}
        missing = [n for n in REQUIRED_APP_SUBCHECKS if n not in names]
        if missing:
            return valid_checks, f"app/tests/run.py omitted required check(s): {', '.join(missing)}"
    return valid_checks, None


def run_gate(repo_root: Path, *, verbose: bool = False, keep_going: bool = False) -> tuple[dict[str, Any], int]:
    """Run all mandatory verification stages and return `(report, exit_code)`."""
    current_proc: list[tuple[subprocess.Popen[str], float] | None] = [None]
    interrupted_sig: list[int] = []

    def handle_signal(signum: int, _frame: Any) -> None:
        if not interrupted_sig:
            interrupted_sig.append(signum)
        active = current_proc[0]
        if active is not None:
            proc, grace_s = active
            _signal_group(proc, signal.SIGTERM)
            threading.Thread(target=_escalate_kill, args=(proc, grace_s), daemon=True).start()

    in_main = threading.current_thread() is threading.main_thread()
    prev_int, prev_term = signal.getsignal(signal.SIGINT), signal.getsignal(signal.SIGTERM)
    if in_main:
        signal.signal(signal.SIGINT, handle_signal)
        signal.signal(signal.SIGTERM, handle_signal)

    t0 = time.monotonic()
    checks: list[dict[str, Any]] = []
    host = check_deps.host_triple()

    def stop_now() -> bool:
        return bool(interrupted_sig) or (not keep_going and any(c["status"] != "passed" for c in checks))

    def record(
        name: str,
        label: str,
        status: str,
        elapsed: float,
        cmd: list[str],
        *,
        count: int | None = None,
        detail: str = "",
        excerpt: str = "",
        suffix: str = "",
        extra: dict[str, Any] | None = None,
        already_printed_output: bool = False,
    ) -> None:
        tag = {"passed": "ok", "failed": "FAILED", "timed_out": "TIMED OUT", "interrupted": "INTERRUPTED"}[status]
        if suffix:
            note = f" ({suffix}, {elapsed:.1f}s)"
        elif status == "passed" and count is not None:
            note = f" ({count}, {elapsed:.1f}s)"
        else:
            note = f" ({elapsed:.1f}s)"
        print(f"{tag}{note}", file=sys.stderr, flush=True)
        entry: dict[str, Any] = {"name": name, "label": label, "status": status, "duration_s": elapsed, "command": cmd}
        if count is not None:
            entry["count"] = count
        if detail:
            entry["detail"] = detail
        if extra:
            entry.update(extra)
        checks.append(entry)
        if status in ("failed", "timed_out"):
            if detail:
                print(f"    {detail}", file=sys.stderr)
            if excerpt and not already_printed_output:
                print(f"\n{excerpt}", file=sys.stderr)
            print(f"\nRepeat with:\n    {shlex.join(cmd)}\n", file=sys.stderr, flush=True)

    try:
        # Short prefix keeps nested terminal-test paths from wrapping inside fixed-width tmux panes.
        with tempfile.TemporaryDirectory(prefix="skg-", ignore_cleanup_errors=True) as room_str:
            room = Path(room_str)
            child_env = {**os.environ, "TMPDIR": room_str, "SKEIN_GATE_TMPDIR": room_str}

            def run_simple(name: str, label: str, cmd: list[str], timeout_s: float) -> None:
                if stop_now():
                    return
                print(f"{label} ... ", end="", file=sys.stderr, flush=True)
                step_t0 = time.monotonic()
                rc, stdout, stderr, timed_out = run_process(
                    cmd, cwd=repo_root, env=child_env, timeout_s=timeout_s,
                    current_proc=current_proc, interrupted_sig=interrupted_sig,
                )
                elapsed = round(time.monotonic() - step_t0, 2)
                if interrupted_sig:
                    record(name, label, "interrupted", elapsed, cmd)
                elif timed_out:
                    record(name, label, "timed_out", elapsed, cmd, detail=f"timed out after {timeout_s}s")
                else:
                    printed = False
                    if verbose and (stdout or stderr):
                        print(f"\n{(stdout + stderr).rstrip()}", file=sys.stderr, flush=True)
                        printed = True
                    if rc == 0:
                        record(name, label, "passed", elapsed, cmd)
                    else:
                        record(
                            name, label, "failed", elapsed, cmd,
                            detail=f"exited with status {rc}",
                            excerpt=(stdout + "\n" + stderr).strip()[-4000:],
                            already_printed_output=printed,
                        )

            # 1. Fast static checks.
            run_simple("fmt", "Checking formatting", ["cargo", "fmt", "--all", "--check"], 120)
            run_simple(
                "clippy",
                "Checking compiler warnings",
                ["cargo", "clippy", "--offline", "--locked", "--workspace", "--all-targets", "--all-features", "--", "-D", "warnings"],
                600,
            )

            # 2. Dependencies and SPDX licenses (delegated to scripts/check_deps.py).
            if not stop_now():
                label, rep = "Checking dependencies and licenses", ["python3", "scripts/check_deps.py"]
                print(f"{label} ... ", end="", file=sys.stderr, flush=True)
                step_t0 = time.monotonic()
                rc, stdout, stderr, timed_out = run_process(
                    [sys.executable, "-B", str(repo_root / "scripts/check_deps.py"), "--json"],
                    cwd=repo_root, env=child_env, timeout_s=180,
                    current_proc=current_proc, interrupted_sig=interrupted_sig,
                )
                elapsed = round(time.monotonic() - step_t0, 2)
                if interrupted_sig:
                    record("deps", label, "interrupted", elapsed, rep)
                elif timed_out:
                    record("deps", label, "timed_out", elapsed, rep, detail="timed out after 180s")
                else:
                    try:
                        dep = json.loads(stdout)
                    except json.JSONDecodeError:
                        dep = None
                    if rc == 0 and isinstance(dep, dict) and dep.get("ok") is True and dep.get("license_verification_complete") is True:
                        n = dep.get("cargo_lock_external_count", 0)
                        record("deps", label, "passed", elapsed, rep, count=n, suffix=f"{n} locked crates")
                    else:
                        lines: list[str] = []
                        if isinstance(dep, dict):
                            lines += [f"policy violation: {v}" for v in dep.get("violations", [])]
                            lines += [f"unsupported license: {u.get('crate')}: {u.get('reason')}" for u in dep.get("unsupported_licenses", [])]
                            lines += [f"unavailable license evidence: {e.get('crate')}: {e.get('reason')}" for e in dep.get("unavailable_evidence", [])]
                        record(
                            "deps", label, "failed", elapsed, rep,
                            detail="dependency or license audit failed",
                            excerpt="\n".join(lines) or (stderr + "\n" + stdout).strip()[-4000:],
                        )

            # 3. Manual page lint (fail closed when mandoc is missing).
            if not stop_now():
                if not shutil.which("mandoc"):
                    print("Checking manual pages ... ", end="", file=sys.stderr, flush=True)
                    record("manual", "Checking manual pages", "failed", 0.0, ["mandoc", "-T", "lint", "skein.1"], detail="mandoc is required to lint skein.1")
                else:
                    run_simple("manual", "Checking manual pages", ["mandoc", "-T", "lint", "skein.1"], 60)

            # 4. Rust tests across every workspace member (including shared/).
            if not stop_now():
                members, meta_err = discover_workspace_members(repo_root)
                if meta_err:
                    print("Discovering workspace members ... ", end="", file=sys.stderr, flush=True)
                    record(
                        "workspace_discovery", "Discovering workspace members", "failed", 0.0,
                        ["cargo", "metadata", "--offline", "--locked", "--no-deps", "--format-version", "1"],
                        detail=meta_err,
                    )
                for pkg in members:
                    if stop_now():
                        break
                    name, label = _PACKAGE_META.get(pkg, (f"crate_tests_{pkg}", f"Running {pkg} tests"))
                    cmd = ["cargo", "test", "--offline", "--locked", "--no-fail-fast", "-p", pkg]
                    print(f"{label} ... ", end="", file=sys.stderr, flush=True)
                    step_t0 = time.monotonic()
                    rc, stdout, stderr, timed_out = run_process(
                        cmd, cwd=repo_root, env=child_env, timeout_s=1800,
                        current_proc=current_proc, interrupted_sig=interrupted_sig,
                    )
                    elapsed = round(time.monotonic() - step_t0, 2)
                    if interrupted_sig:
                        record(name, label, "interrupted", elapsed, cmd)
                        break
                    if timed_out:
                        record(name, label, "timed_out", elapsed, cmd, detail="timed out after 1800s")
                        continue
                    printed = False
                    if verbose and (stdout or stderr):
                        print(f"\n{(stdout + stderr).rstrip()}", file=sys.stderr, flush=True)
                        printed = True
                    parsed = parse_cargo_test_output(
                        stdout, stderr, rc if rc is not None else 1,
                        required_tests=REQUIRED_CORE_TESTS if pkg == "skein" else (),
                    )
                    if parsed["ok"]:
                        record(name, label, "passed", elapsed, cmd, count=parsed["passed"], extra={"test_binaries": parsed["test_binaries"]})
                    else:
                        record(
                            name, label, "failed", elapsed, _suggest_cargo_repeat(stderr, cmd),
                            count=parsed["passed"],
                            detail="; ".join(parsed["violations"]),
                            excerpt=parsed["excerpt"],
                            extra={"failed_tests": parsed["not_ok"]},
                            already_printed_output=printed,
                        )

            # 5. Python unittest suites (structured TestResult, no regex output parsing).
            for name, label, rel, timeout_s in (
                ("login_tests", "Running sign-in tests", "chatgpt-login/test_login.py", 300),
                ("release_tests", "Running release tests", "scripts/test_release.py", 120),
                ("check_tests", "Running verification tests", "scripts/test_check.py", 120),
            ):
                if stop_now():
                    break
                rep = ["python3", rel]
                print(f"{label} ... ", end="", file=sys.stderr, flush=True)
                step_t0 = time.monotonic()
                res = run_unittest_suite(
                    repo_root / rel, repo_root=repo_root, room=room, env=child_env,
                    timeout_s=timeout_s, current_proc=current_proc, interrupted_sig=interrupted_sig,
                )
                elapsed = round(time.monotonic() - step_t0, 2)
                record(
                    name, label, res["status"], elapsed, rep,
                    count=res["count"] if res["status"] in ("passed", "failed") else None,
                    detail=res["detail"], excerpt=res["excerpt"],
                )

            # 6. Terminal application builds and suites (delegated to app/tests/run.py).
            # Use a 5s escalation window so run.py's 2s child-group escalation finishes first.
            if not stop_now():
                app_cmd = [sys.executable, "-B", str(repo_root / "app/tests/run.py"), "--json"]
                if verbose:
                    app_cmd.append("--verbose")
                if keep_going:
                    app_cmd.append("--keep-going")
                step_t0 = time.monotonic()
                rc, stdout, _stderr, timed_out = run_process(
                    app_cmd, cwd=repo_root, env=child_env, timeout_s=3600,
                    current_proc=current_proc, interrupted_sig=interrupted_sig,
                    grace_s=5.0, inherit_stderr=True,
                )
                elapsed = round(time.monotonic() - step_t0, 2)
                rep = ["python3", "app/tests/run.py"]
                if interrupted_sig:
                    checks.append({"name": "app_suites", "label": "Running terminal application suites", "status": "interrupted", "duration_s": elapsed, "command": rep})
                elif timed_out:
                    print("Running terminal application suites ... ", end="", file=sys.stderr, flush=True)
                    record("app_suites", "Running terminal application suites", "timed_out", elapsed, rep, detail="timed out after 3600s")
                else:
                    try:
                        app_report = json.loads(stdout)
                    except json.JSONDecodeError:
                        app_report = None
                    subchecks, app_err = _validate_app_report(app_report, rc)
                    checks.extend(subchecks)
                    if app_err:
                        print("Running terminal application suites ... ", end="", file=sys.stderr, flush=True)
                        record("app_suites", "Running terminal application suites", "failed", elapsed, rep, detail=app_err)
    finally:
        if in_main:
            signal.signal(signal.SIGINT, prev_int)
            signal.signal(signal.SIGTERM, prev_term)

    total_s = round(time.monotonic() - t0, 2)
    interrupted = bool(interrupted_sig)
    failed_count = sum(1 for c in checks if c["status"] != "passed")
    ok = not interrupted and bool(checks) and failed_count == 0
    report = {"ok": ok, "interrupted": interrupted, "host": host, "duration_s": total_s, "checks": checks}

    if interrupted:
        print(f"\nVerification interrupted after {total_s:.1f} seconds.", file=sys.stderr, flush=True)
        return report, 128 + interrupted_sig[0]
    if ok:
        print(f"\nAll checks passed in {total_s:.1f} seconds.", file=sys.stderr, flush=True)
        return report, 0
    print(f"\n{failed_count} {'check' if failed_count == 1 else 'checks'} failed in {total_s:.1f} seconds.", file=sys.stderr, flush=True)
    return report, 1


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Run Skein's mandatory verification suite.")
    ap.add_argument("--json", action="store_true", help="Write structured JSON report to stdout.")
    ap.add_argument("--out", type=Path, default=None, help="Write structured JSON report to PATH.")
    ap.add_argument("--verbose", action="store_true", help="Print subprocess output to stderr.")
    ap.add_argument("--keep-going", action="store_true", help="Continue running remaining checks after a failure.")
    ap.add_argument("--repo", type=Path, default=REPO_ROOT, help=argparse.SUPPRESS)
    args = ap.parse_args(argv)

    report, exit_code = run_gate(args.repo.resolve(), verbose=args.verbose, keep_going=args.keep_going)
    text = json.dumps(report, indent=2) + "\n"
    if args.out is not None:
        args.out.parent.mkdir(parents=True, exist_ok=True)
        args.out.write_text(text, encoding="utf-8")
    if args.json:
        sys.stdout.write(text)
        sys.stdout.flush()
    return exit_code


if __name__ == "__main__":
    raise SystemExit(main())
