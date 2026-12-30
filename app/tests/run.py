#!/usr/bin/env python3
"""Build and run Skein's terminal application test suites.

Usage: app/tests/run.py [--json] [--verbose] [--keep-going] [--skip-build] [--timeout SEC]
Exit status: 0 when builds and both terminal suites (`check.py`, `real.py`) pass;
1 on failure, timeout, or missing `tmux`; 128 + signal on SIGINT/SIGTERM.
"""
from __future__ import annotations

import argparse
import contextlib
import json
import math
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
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parent.parent.parent
DEFAULT_TIMEOUT_S = 1800.0


def parse_terminal_suite_output(stdout: str, stderr: str, returncode: int) -> tuple[bool, int, list[str]]:
    """Validate output from `app/tests/check.py` or `app/tests/real.py`.

    Requires exit code 0, at least one `ok` check line, zero `FAIL` lines, and an
    exact final `all passed` summary line so empty or truncated runs cannot pass.
    """
    ok_count = len(re.findall(r"(?m)^ok\s+", stdout))
    fail_lines = re.findall(r"(?m)^FAIL\s+.*$", stdout)
    lines = stdout.rstrip().splitlines()
    problems: list[str] = []
    if returncode != 0:
        problems.append(f"exited with status {returncode}")
    if fail_lines:
        problems.append(f"{len(fail_lines)} check(s) failed")
    if ok_count == 0:
        problems.append("no checks reported ok")
    if not lines or lines[-1] != "all passed":
        problems.append("missing final 'all passed' summary")
    return not problems, ok_count, problems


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
    # Always SIGKILL the process group even if the direct child exited on SIGTERM,
    # so grandchildren that ignored SIGTERM and kept pipes open are reaped too.
    _signal_group(proc, signal.SIGKILL)
    try:
        proc.wait(timeout=5.0)
    except subprocess.TimeoutExpired:
        pass


def _escalate_kill(procs: list[subprocess.Popen[str]], grace_s: float = 2.0) -> None:
    time.sleep(grace_s)
    for proc in procs:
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


def _excerpt(stdout: str, stderr: str) -> str:
    lines = [ln for ln in (stdout + "\n" + stderr).splitlines() if not ln.startswith("ok ")]
    text = "\n".join(lines).strip()
    return text[-4000:] if len(text) > 4000 else text


def run_app_suites(
    repo_root: Path,
    *,
    skip_build: bool = False,
    verbose: bool = False,
    keep_going: bool = False,
    timeout_s: float = DEFAULT_TIMEOUT_S,
) -> tuple[dict[str, Any], int]:
    """Build release and pretend binaries in parallel, then run both terminal suites."""
    if not math.isfinite(timeout_s) or timeout_s <= 0:
        raise ValueError(f"timeout must be a finite positive number, got {timeout_s!r}")

    # `active_lock` is acquired only on ThreadPoolExecutor worker threads (never on
    # the main thread outside `handle_signal`), avoiding signal-handler self-deadlock.
    print_lock, active_lock = threading.Lock(), threading.Lock()
    active_procs: set[subprocess.Popen[str]] = set()
    interrupted_sig: list[int] = []
    t0 = time.monotonic()
    results: list[dict[str, Any]] = []

    def log(msg: str) -> None:
        with print_lock:
            print(msg, file=sys.stderr, flush=True)

    def handle_signal(signum: int, _frame: Any) -> None:
        if not interrupted_sig:
            interrupted_sig.append(signum)
        # Non-blocking acquire avoids deadlocking if SIGTERM arrives while SIGINT's
        # handler already holds active_lock on the main thread.
        if not active_lock.acquire(blocking=False):
            return
        try:
            procs = list(active_procs)
        finally:
            active_lock.release()
        for proc in procs:
            _signal_group(proc, signal.SIGTERM)
        if procs:
            threading.Thread(target=_escalate_kill, args=(procs, 2.0), daemon=True).start()

    in_main = threading.current_thread() is threading.main_thread()
    prev_int, prev_term = signal.getsignal(signal.SIGINT), signal.getsignal(signal.SIGTERM)
    if in_main:
        signal.signal(signal.SIGINT, handle_signal)
        signal.signal(signal.SIGTERM, handle_signal)

    def run_step(
        name: str,
        label: str,
        cmd: list[str],
        env: dict[str, str],
        *,
        suite: bool = False,
        repeat: list[str] | None = None,
    ) -> dict[str, Any]:
        rep = repeat or cmd
        if interrupted_sig:
            return {"name": name, "label": label, "status": "interrupted", "duration_s": 0.0, "command": rep}
        log(f"{label} ...")
        step_t0 = time.monotonic()
        try:
            proc = subprocess.Popen(
                cmd,
                cwd=repo_root,
                env=env,
                stdout=subprocess.PIPE,
                stderr=subprocess.PIPE,
                text=True,
                start_new_session=True,
            )
        except OSError as exc:
            elapsed = round(time.monotonic() - step_t0, 2)
            log(f"{label} ... FAILED ({elapsed:.1f}s)")
            log(f"    {exc}")
            return {"name": name, "label": label, "status": "failed", "duration_s": elapsed, "command": rep, "detail": str(exc)}

        with active_lock:
            active_procs.add(proc)
        timed_out = False
        try:
            # Close the window where a signal arrived between Popen() and registration.
            if interrupted_sig:
                terminate_group(proc)
                stdout, stderr = _drain_after_kill(proc)
            else:
                try:
                    stdout, stderr = proc.communicate(timeout=timeout_s)
                except subprocess.TimeoutExpired:
                    timed_out = True
                    terminate_group(proc)
                    stdout, stderr = _drain_after_kill(proc)
        finally:
            with active_lock:
                active_procs.discard(proc)

        elapsed = round(time.monotonic() - step_t0, 2)
        if interrupted_sig:
            log(f"{label} ... INTERRUPTED ({elapsed:.1f}s)")
            return {"name": name, "label": label, "status": "interrupted", "duration_s": elapsed, "command": rep}
        if timed_out:
            log(f"{label} ... TIMED OUT ({timeout_s}s)")
            return {"name": name, "label": label, "status": "timed_out", "duration_s": elapsed, "command": rep, "detail": f"timed out after {timeout_s}s"}
        printed = False
        if verbose and (stdout or stderr):
            log((stdout + stderr).rstrip())
            printed = True
        if suite:
            passed, count, problems = parse_terminal_suite_output(stdout, stderr, proc.returncode)
            if passed:
                log(f"{label} ... ok ({count}, {elapsed:.1f}s)")
                return {"name": name, "label": label, "status": "passed", "count": count, "duration_s": elapsed, "command": rep}
            detail = "; ".join(problems)
        elif proc.returncode == 0:
            log(f"{label} ... ok ({elapsed:.1f}s)")
            return {"name": name, "label": label, "status": "passed", "duration_s": elapsed, "command": rep}
        else:
            count, detail = None, f"exited with status {proc.returncode}"
        out = _excerpt(stdout, stderr)
        log(f"{label} ... FAILED ({elapsed:.1f}s)")
        if out and not printed:
            log(out)
        log(f"Repeat with:\n    {shlex.join(rep)}")
        entry: dict[str, Any] = {"name": name, "label": label, "status": "failed", "duration_s": elapsed, "command": rep, "detail": detail}
        if suite:
            entry["count"] = count
        return entry

    try:
        if not shutil.which("tmux"):
            msg = "tmux is required for terminal application tests"
            log(f"Checking terminal test prerequisites ... FAILED ({msg})")
            results.append({"name": "app_tmux", "label": "Checking terminal test prerequisites", "status": "failed", "duration_s": 0.0, "command": ["tmux", "-V"], "detail": msg})
            return {"ok": False, "interrupted": False, "duration_s": round(time.monotonic() - t0, 2), "checks": results}, 1

        # Always build into this working tree, whatever CARGO_TARGET_DIR the environment names.
        base_env = {**os.environ, "CARGO_TARGET_DIR": str(repo_root / "target")}
        pretend_env = {**base_env, "CARGO_TARGET_DIR": str(repo_root / "target/pretend")}

        # Reuse the parent gate's isolated TMPDIR when present so nested terminal paths
        # stay short enough not to wrap inside fixed-width tmux test panes.
        parent_tmp = os.environ.get("SKEIN_GATE_TMPDIR")
        tmp_ctx = (
            contextlib.nullcontext(parent_tmp)
            if parent_tmp and Path(parent_tmp).is_dir()
            else tempfile.TemporaryDirectory(prefix="ska-", ignore_cleanup_errors=True)
        )
        with tmp_ctx as room:
            suite_env = {**base_env, "TMPDIR": room}
            build_ok = {"app_build_release": True, "app_build_pretend": True}
            if not skip_build:
                jobs = [
                    ("app_build_release", "Building release binaries", ["cargo", "build", "--offline", "--release", "--locked"], base_env, None),
                    ("app_build_pretend", "Building simulated engine", ["cargo", "build", "--offline", "--release", "--locked", "-p", "skein-app", "--features", "pretend"], pretend_env,
                     ["cargo", "build", "--offline", "--release", "--locked", "-p", "skein-app", "--features", "pretend", "--target-dir", "target/pretend"]),
                ]
                with ThreadPoolExecutor(max_workers=2) as pool:
                    done = [f.result() for f in [pool.submit(run_step, n, lbl, cmd, env, repeat=rep) for n, lbl, cmd, env, rep in jobs]]
                results.extend(done)
                for res in done:
                    build_ok[res["name"]] = res["status"] == "passed"

            # Run the two terminal suites sequentially: each suite already parallelizes
            # internally (4 threads in check.py, 3 subprocesses in real.py), so running
            # both at once saturates tmux/CPU, slows wall-clock time, and causes timing flakes.
            suites = [
                ("app_pretend_tests", "Testing simulated engine", "app/tests/check.py", build_ok["app_build_pretend"]),
                ("app_real_tests", "Testing real engine", "app/tests/real.py", build_ok["app_build_release"]),
            ]
            if interrupted_sig:
                results.extend({"name": n, "label": lbl, "status": "interrupted", "duration_s": 0.0, "command": ["python3", s]} for n, lbl, s, _ in suites)
            elif not all(build_ok.values()) and not keep_going:
                results.extend({"name": n, "label": lbl, "status": "skipped", "duration_s": 0.0, "command": ["python3", s], "detail": "build failed"} for n, lbl, s, _ in suites)
            else:
                failed_prior = False
                for n, lbl, s, built in suites:
                    if interrupted_sig:
                        results.append({"name": n, "label": lbl, "status": "interrupted", "duration_s": 0.0, "command": ["python3", s]})
                    elif not built:
                        results.append({"name": n, "label": lbl, "status": "skipped", "duration_s": 0.0, "command": ["python3", s], "detail": "required build failed"})
                    elif failed_prior and not keep_going:
                        results.append({"name": n, "label": lbl, "status": "skipped", "duration_s": 0.0, "command": ["python3", s], "detail": "previous suite failed"})
                    else:
                        # Run on a single worker thread so active_lock stays off the main thread.
                        with ThreadPoolExecutor(max_workers=1) as pool:
                            res = pool.submit(run_step, n, lbl, [sys.executable, "-B", str(repo_root / s)], suite_env, suite=True, repeat=["python3", s]).result()
                        results.append(res)
                        if res["status"] != "passed":
                            failed_prior = True
    finally:
        if in_main:
            signal.signal(signal.SIGINT, prev_int)
            signal.signal(signal.SIGTERM, prev_term)

    interrupted = bool(interrupted_sig)
    ok = not interrupted and bool(results) and all(r["status"] == "passed" for r in results)
    report = {"ok": ok, "interrupted": interrupted, "duration_s": round(time.monotonic() - t0, 2), "checks": results}
    return report, (128 + interrupted_sig[0] if interrupted else (0 if ok else 1))


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Build and run terminal application test suites.")
    ap.add_argument("--json", action="store_true", help="Write structured JSON report to stdout.")
    ap.add_argument("--verbose", action="store_true", help="Print full subprocess output to stderr.")
    ap.add_argument("--keep-going", action="store_true", help="Run any suite whose build succeeded.")
    ap.add_argument("--skip-build", action="store_true", help="Reuse existing release and pretend builds.")
    ap.add_argument("--timeout", type=float, default=DEFAULT_TIMEOUT_S, help="Per-step timeout in seconds.")
    ap.add_argument("--repo", type=Path, default=REPO_ROOT, help=argparse.SUPPRESS)
    args = ap.parse_args(argv)
    if not math.isfinite(args.timeout) or args.timeout <= 0:
        ap.error("--timeout must be a finite positive number")

    report, exit_code = run_app_suites(
        args.repo.resolve(),
        skip_build=args.skip_build,
        verbose=args.verbose,
        keep_going=args.keep_going,
        timeout_s=args.timeout,
    )
    if args.json:
        print(json.dumps(report, indent=2))
    return exit_code


if __name__ == "__main__":
    raise SystemExit(main())
