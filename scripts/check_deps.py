#!/usr/bin/env python3
"""Audit workspace direct dependencies, banned crates, and SPDX licenses.

Usage: scripts/check_deps.py
Exit status: 0 when every dependency and SPDX license check passes with complete
offline evidence; 1 on any policy violation, unsupported SPDX expression, or
unavailable offline metadata.

SPDX policy: every license term in a crate's SPDX expression must appear in
ALLOWED_SPDX_TOKENS, including alternatives joined by OR. Dual-licensed copyleft
options (such as `MIT OR GPL-3.0`) therefore fail as policy violations until
reviewed explicitly. Syntax errors, `license-file` declarations, and custom
`LicenseRef-`/`DocumentRef-` identifiers are reported separately as unsupported.
"""
from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
import tomllib
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parent.parent
CRATES_IO_REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"

# Explicit direct-dependency allowlists per workspace member. Adding a
# dependency requires owner approval (AGENTS.md) and an update here.
ALLOWED_DIRECT_DEPS: dict[str, frozenset[str]] = {
    "skein": frozenset({"html5gum", "libc", "ring", "serde", "serde_json", "sha2", "ureq"}),
    "skein-app": frozenset({"libc", "serde_json", "unicode-segmentation", "unicode-width"}),
    "skein-shared": frozenset(),
}
ALLOWED_WORKSPACE_DEPS: dict[str, frozenset[str]] = {
    "skein": frozenset({"skein-shared"}),
    "skein-app": frozenset({"skein-shared"}),
    "skein-shared": frozenset(),
}
BANNED_CRATES = frozenset({
    "tokio", "tokio-util", "async-std", "smol", "rusqlite", "libsqlite3-sys",
    "clap", "reqwest", "hyper", "actix", "actix-web", "axum", "tonic", "warp",
    "rocket", "sqlx",
})
ALLOWED_SPDX_TOKENS = frozenset({
    "MIT", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "ISC",
    "BSD-2-Clause", "BSD-3-Clause", "Unicode-3.0", "CDLA-Permissive-2.0",
    "Unlicense", "Zlib", "BSL-1.0", "0BSD",
})

_SPDX_TOKEN_RE = re.compile(r"\s+|([()/])|([A-Za-z0-9.+:-]+)|(\S)")
_SPDX_ID_RE = re.compile(r"^(?:DocumentRef-[A-Za-z0-9.-]+:)?[A-Za-z0-9.-]+\+?$")


def host_triple() -> str | None:
    """Return the rustc host triple, or None when rustc cannot be queried."""
    try:
        out = subprocess.check_output(["rustc", "-vV"], text=True, timeout=10.0)
    except (OSError, subprocess.SubprocessError):
        return None
    for line in out.splitlines():
        if line.startswith("host: "):
            return line.split("host: ", 1)[1].strip()
    return None


def load_cargo_metadata(
    repo_root: Path,
    *,
    filter_platform: str | None = None,
) -> tuple[dict[str, Any] | None, str | None]:
    """Run `cargo metadata --offline --locked` and return `(data, error)`."""
    cmd = [
        "cargo", "metadata", "--offline", "--locked", "--format-version", "1",
        "--manifest-path", str(repo_root / "Cargo.toml"),
    ]
    if filter_platform:
        cmd.extend(["--filter-platform", filter_platform])
    try:
        proc = subprocess.run(cmd, capture_output=True, text=True, check=False, timeout=120.0)
    except (OSError, subprocess.SubprocessError) as exc:
        return None, f"cargo metadata failed: {exc}"
    if proc.returncode != 0:
        return None, f"cargo metadata exited {proc.returncode}: {(proc.stderr or proc.stdout).strip()[:500]}"
    try:
        data = json.loads(proc.stdout)
    except json.JSONDecodeError as exc:
        return None, f"cargo metadata returned invalid JSON: {exc}"
    if not isinstance(data, dict) or not isinstance(data.get("packages"), list):
        return None, "cargo metadata missing packages array"
    return data, None


def load_lock_packages(cargo_lock: Path) -> tuple[list[tuple[str, str, str]], list[str]]:
    """Parse Cargo.lock via tomllib and return `(packages, malformed_errors)`."""
    data = tomllib.loads(cargo_lock.read_text(encoding="utf-8"))
    packages = data.get("package")
    if not isinstance(packages, list):
        raise ValueError("Cargo.lock missing [[package]] array")
    result: list[tuple[str, str, str]] = []
    errors: list[str] = []
    for idx, pkg in enumerate(packages):
        if not isinstance(pkg, dict):
            errors.append(f"Cargo.lock package[{idx}] is not a table")
            continue
        name, version, source = pkg.get("name"), pkg.get("version"), pkg.get("source")
        if not isinstance(name, str) or not name or not isinstance(version, str) or not version:
            errors.append(f"Cargo.lock package[{idx}] missing valid name/version: {pkg!r}")
            continue
        if source is not None and not isinstance(source, str):
            errors.append(f"Cargo.lock package {name} {version} has non-string source: {source!r}")
            continue
        result.append((name, version, source or ""))
    return result, errors


def parse_spdx_terms(expr: str) -> tuple[list[tuple[str, str | None]] | None, str | None]:
    """Validate SPDX grammar (WITH > AND > OR, plus Cargo's legacy `/`) and return license terms.

    Returns `(terms, error)` where each term is `(license_id, exception_id_or_none)`.
    Rejects malformed syntax, unbalanced parentheses, lowercase operators, and
    `WITH` attached to compound expressions such as `(MIT OR Apache-2.0) WITH ...`.
    """
    if not isinstance(expr, str) or not expr.strip():
        return None, "empty SPDX expression"

    tokens: list[tuple[str, str]] = []
    for match in _SPDX_TOKEN_RE.finditer(expr.strip()):
        punct, word, bad = match.groups()
        if punct:
            tokens.append(({"(": "LPAREN", ")": "RPAREN", "/": "SLASH"}[punct], punct))
        elif word:
            if word in ("AND", "OR", "WITH"):
                tokens.append((word, word))
            elif _SPDX_ID_RE.fullmatch(word) and word != "+":
                tokens.append(("ID", word))
            else:
                return None, f"invalid SPDX token {word!r}"
        elif bad:
            return None, f"unexpected character {bad!r} in SPDX expression"
    if not tokens:
        return None, "empty SPDX expression"

    pos = 0
    terms: list[tuple[str, str | None]] = []

    def peek() -> tuple[str, str] | None:
        return tokens[pos] if pos < len(tokens) else None

    def advance() -> tuple[str, str]:
        nonlocal pos
        tok = tokens[pos]
        pos += 1
        return tok

    def parse_or() -> str | None:
        if err := parse_and():
            return err
        while (tok := peek()) is not None and tok[0] in ("OR", "SLASH"):
            advance()
            if err := parse_and():
                return err
        return None

    def parse_and() -> str | None:
        if err := parse_atom():
            return err
        while (tok := peek()) is not None and tok[0] == "AND":
            advance()
            if err := parse_atom():
                return err
        return None

    def parse_atom() -> str | None:
        tok = peek()
        if tok is None:
            return "unexpected end of SPDX expression"
        if tok[0] == "LPAREN":
            advance()
            if err := parse_or():
                return err
            closing = peek()
            if closing is None or closing[0] != "RPAREN":
                return "unclosed '(' in SPDX expression"
            advance()
            return None
        if tok[0] != "ID":
            return f"unexpected token {tok[1]!r} in SPDX expression"
        base = advance()[1]
        if (nxt := peek()) is not None and nxt[0] == "WITH":
            advance()
            exc_tok = peek()
            if exc_tok is None or exc_tok[0] != "ID":
                return "expected exception identifier after WITH"
            exc = advance()[1]
            if exc.endswith("+"):
                return f"invalid '+' suffix on SPDX exception {exc!r}"
            terms.append((base, exc))
        else:
            terms.append((base, None))
        return None

    if err := parse_or():
        return None, err
    if pos != len(tokens):
        return None, f"unexpected trailing token {tokens[pos][1]!r} in SPDX expression"
    return terms, None


def evaluate_spdx(expr: str) -> tuple[str, str | None]:
    """Validate and check an SPDX expression against ALLOWED_SPDX_TOKENS.

    Returns `(status, detail)` where status is `"allowed"`, `"violation"`, or
    `"unsupported"`. Policy violations take precedence over custom references so
    a disallowed license is never masked by an accompanying `LicenseRef-`.
    """
    terms, err = parse_spdx_terms(expr)
    if err or not terms:
        return "unsupported", err or "invalid SPDX expression"

    disallowed: list[str] = []
    custom_refs: list[str] = []
    for base, exc in terms:
        term = f"{base} WITH {exc}" if exc else base
        if base.startswith(("LicenseRef-", "DocumentRef-")) or (
            exc is not None and exc.startswith(("LicenseRef-", "DocumentRef-"))
        ):
            custom_refs.append(term)
        elif term not in ALLOWED_SPDX_TOKENS:
            disallowed.append(term)
    if disallowed:
        return "violation", f"disallowed license(s): {', '.join(disallowed)}"
    if custom_refs:
        return "unsupported", f"custom license reference requires review: {', '.join(custom_refs)}"
    return "allowed", None


def audit_dependencies(repo_root: Path) -> dict[str, Any]:
    """Audit direct dependencies, banned crates, lockfile sources, and SPDX licenses."""
    violations: list[str] = []
    unsupported_licenses: list[dict[str, str]] = []
    unavailable_evidence: list[dict[str, str]] = []
    direct_by_member: dict[str, list[str]] = {}

    host = host_triple()
    if not host:
        return {
            "ok": False, "direct_dependencies": {},
            "active_host_external_count": 0, "cargo_lock_external_count": 0,
            "violations": ["could not determine rustc host triple"],
            "unsupported_licenses": [], "unavailable_evidence": [],
        }

    host_meta, host_err = load_cargo_metadata(repo_root, filter_platform=host)
    if host_meta is None:
        return {
            "ok": False, "direct_dependencies": {},
            "active_host_external_count": 0, "cargo_lock_external_count": 0,
            "violations": [host_err or "cargo metadata unavailable"],
            "unsupported_licenses": [], "unavailable_evidence": [],
        }

    # Unfiltered metadata is the single authoritative license source for all lockfile crates.
    # If non-host crates are missing from the local offline cache, fail closed below.
    all_meta, all_err = load_cargo_metadata(repo_root, filter_platform=None)

    ws_ids = set(host_meta.get("workspace_members", []))
    by_id: dict[str, dict[str, Any]] = {}
    for pkg in host_meta["packages"]:
        if not isinstance(pkg, dict) or not isinstance(pkg.get("id"), str):
            violations.append(f"cargo metadata malformed package entry: {pkg!r}")
            continue
        by_id[pkg["id"]] = pkg

    ws_dirs: dict[str, Path | None] = {}
    for mid in ws_ids:
        pkg = by_id.get(mid)
        if pkg and isinstance(pkg.get("name"), str):
            mp = pkg.get("manifest_path")
            ws_dirs[pkg["name"]] = Path(mp).resolve().parent if isinstance(mp, str) else None
    ws_names = set(ws_dirs)

    for expected in sorted(ALLOWED_DIRECT_DEPS):
        if expected not in ws_names:
            violations.append(f"expected workspace member missing from metadata: {expected}")

    for mid in sorted(ws_ids):
        pkg = by_id.get(mid)
        member = pkg.get("name") if pkg else None
        if not isinstance(member, str):
            violations.append(f"workspace member missing name: {mid}")
            continue
        if member not in ALLOWED_DIRECT_DEPS:
            violations.append(f"unexpected workspace member without dependency policy: {member}")
            continue
        deps = pkg.get("dependencies")
        if not isinstance(deps, list):
            violations.append(f"{member}: metadata missing dependencies array")
            continue
        seen: set[str] = set()
        for dep in deps:
            if not isinstance(dep, dict) or not isinstance(dep.get("name"), str):
                violations.append(f"{member}: malformed dependency entry: {dep!r}")
                continue
            name, source = dep["name"], dep.get("source")
            seen.add(name)
            if not source:
                expected_dir = ws_dirs.get(name)
                dep_path = dep.get("path")
                path_ok = (
                    expected_dir is None
                    or (isinstance(dep_path, str) and Path(dep_path).resolve() == expected_dir)
                )
                if name not in ALLOWED_WORKSPACE_DEPS[member] or name not in ws_names or not path_ok:
                    violations.append(f"{member}: non-registry direct dependency rejected: {name}")
            elif source != CRATES_IO_REGISTRY:
                violations.append(f"{member}: non-crates.io direct dependency rejected: {name} ({source})")
            elif name not in ALLOWED_DIRECT_DEPS[member]:
                violations.append(f"{member}: direct dependency not allowlisted: {name}")
        direct_by_member[member] = sorted(seen)

    active: dict[tuple[str, str], dict[str, Any]] = {}
    for pkg in host_meta["packages"]:
        if not isinstance(pkg, dict) or pkg.get("id") in ws_ids:
            continue
        name, ver, src = pkg.get("name"), pkg.get("version"), pkg.get("source")
        if not isinstance(name, str) or not isinstance(ver, str):
            violations.append(f"cargo metadata package missing name/version: {pkg!r}")
            continue
        if src != CRATES_IO_REGISTRY:
            violations.append(f"active host crate {name} {ver} uses non-crates.io source: {src!r}")
        active[(name, ver)] = pkg
    if not active:
        violations.append("active host dependency graph is empty")

    all_ext: dict[tuple[str, str], dict[str, Any]] = {}
    if all_meta is not None:
        all_ws = set(all_meta.get("workspace_members", []))
        for pkg in all_meta["packages"]:
            if not isinstance(pkg, dict) or pkg.get("id") in all_ws:
                continue
            name, ver, src = pkg.get("name"), pkg.get("version"), pkg.get("source")
            if not isinstance(name, str) or not isinstance(ver, str):
                violations.append(f"unfiltered cargo metadata package missing name/version: {pkg!r}")
                continue
            if src != CRATES_IO_REGISTRY:
                violations.append(f"resolved crate {name} {ver} uses non-crates.io source: {src!r}")
            all_ext[(name, ver)] = pkg

    try:
        lock_pkgs, lock_errs = load_lock_packages(repo_root / "Cargo.lock")
        violations.extend(lock_errs)
    except (OSError, tomllib.TOMLDecodeError, ValueError) as exc:
        violations.append(f"could not parse Cargo.lock: {exc}")
        lock_pkgs = []

    external_sources: dict[tuple[str, str], set[str]] = {}
    for name, ver, src in lock_pkgs:
        if not src:
            if name not in ws_names:
                violations.append(f"non-workspace path package rejected in Cargo.lock: {name} {ver}")
            continue
        if src != CRATES_IO_REGISTRY:
            violations.append(f"non-crates.io package rejected in Cargo.lock: {name} {ver} ({src})")
        external_sources.setdefault((name, ver), set()).add(src)

    for (name, ver), srcs in sorted(external_sources.items()):
        if len(srcs) > 1:
            violations.append(f"Cargo.lock has conflicting sources for {name} {ver}: {sorted(srcs)}")

    external_lock = sorted(external_sources)
    lock_keys = set(external_lock)

    for label, names in (
        ("Cargo.lock", {n for (n, _, _) in lock_pkgs}),
        ("active host graph", {n for (n, _) in active}),
    ):
        if banned := sorted(names & BANNED_CRATES):
            violations.append(f"banned crates present in {label}: {', '.join(banned)}")
    if missing := sorted(f"{n} {v}" for (n, v) in active if (n, v) not in lock_keys):
        violations.append(f"active host crates absent from Cargo.lock: {', '.join(missing)}")

    for name, ver in external_lock:
        crate = f"{name} {ver}"
        key = (name, ver)
        meta_pkg = active.get(key) or all_ext.get(key)
        if meta_pkg is None:
            reason = "offline metadata unavailable for non-host crate; run 'cargo fetch --locked'"
            if all_err:
                reason = f"{reason} ({all_err})"
            unavailable_evidence.append({"crate": crate, "reason": reason})
            continue

        source = "cargo_metadata_host" if key in active else "cargo_metadata_all"
        raw = meta_pkg.get("license")
        if isinstance(raw, str) and raw.strip():
            lic = raw.strip()
        elif meta_pkg.get("license_file"):
            unsupported_licenses.append({"crate": crate, "license": "", "reason": "uses license-file instead of SPDX expression"})
            continue
        else:
            violations.append(f"{crate}: missing SPDX license ({source})")
            continue

        status, detail = evaluate_spdx(lic)
        if status == "unsupported":
            unsupported_licenses.append({"crate": crate, "license": lic, "reason": detail or "unsupported SPDX expression"})
        elif status == "violation":
            violations.append(f"{crate}: {detail} ({lic!r}, {source})")

    return {
        "ok": not violations and not unsupported_licenses and not unavailable_evidence,
        "direct_dependencies": direct_by_member,
        "active_host_external_count": len(active),
        "cargo_lock_external_count": len(external_lock),
        "violations": violations,
        "unsupported_licenses": unsupported_licenses,
        "unavailable_evidence": unavailable_evidence,
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Audit workspace dependencies and SPDX licenses.")
    ap.add_argument("--repo", type=Path, default=REPO_ROOT, help=argparse.SUPPRESS)
    args = ap.parse_args(argv)

    result = audit_dependencies(args.repo.resolve())
    if result["ok"]:
        members = ", ".join(f"{n}={len(d)}" for n, d in sorted(result["direct_dependencies"].items()))
        print(
            f"dependencies ok ({members}; {result['active_host_external_count']} active host / "
            f"{result['cargo_lock_external_count']} locked external crates)"
        )
        return 0
    for item in result["violations"]:
        print(f"policy violation: {item}", file=sys.stderr)
    for item in result["unsupported_licenses"]:
        suffix = f" ({item['license']!r})" if item["license"] else ""
        print(f"unsupported license: {item['crate']}: {item['reason']}{suffix}", file=sys.stderr)
    for item in result["unavailable_evidence"]:
        print(f"unavailable license evidence: {item['crate']}: {item['reason']}", file=sys.stderr)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
