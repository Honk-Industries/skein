#!/usr/bin/env python3
"""Report repository source sizes, dependency counts, and release binary sizes.

Usage: scripts/measure.py [--json]
Exit status: 0. Advisory measurements only; enforces no thresholds.
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path
from typing import Any

SCRIPTS_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPTS_DIR.parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

import check_deps  # noqa: E402


def measure_rust_tree(repo_root: Path, rel_dir: str) -> dict[str, Any]:
    """Count physical and non-blank/non-comment lines across Rust files under `rel_dir`."""
    root = repo_root / rel_dir
    files: dict[str, dict[str, int]] = {}
    if root.is_dir():
        for path in sorted(root.rglob("*.rs")):
            lines = path.read_text(encoding="utf-8").splitlines()
            files[path.relative_to(repo_root).as_posix()] = {
                "physical_lines": len(lines),
                "code_lines": sum(1 for ln in lines if ln.strip() and not ln.strip().startswith("//")),
            }
    largest = sorted(({"path": p, **c} for p, c in files.items()), key=lambda x: (-x["physical_lines"], x["path"]))[:5]
    return {
        "file_count": len(files),
        "physical_lines": sum(c["physical_lines"] for c in files.values()),
        "code_lines": sum(c["code_lines"] for c in files.values()),
        "largest_files": largest,
    }


def collect_measurements(repo_root: Path) -> dict[str, Any]:
    """Collect factual source, dependency, and release binary measurements."""
    sources = {k: measure_rust_tree(repo_root, d) for k, d in (("core", "src"), ("app", "app/src"), ("shared", "shared/src"))}
    deps = check_deps.audit_dependencies(repo_root)
    deps_unavailable = deps["host"] is None or (
        not deps["direct_dependencies"] and deps["active_host_external_count"] == 0 and bool(deps["violations"])
    )
    dep_block: dict[str, Any] = {
        "direct": None if deps_unavailable else deps["direct_dependencies"],
        "active_host_external_crates": None if deps_unavailable else deps["active_host_external_count"],
        "cargo_lock_external_crates": None if deps_unavailable else deps["cargo_lock_external_count"],
    }
    if deps_unavailable:
        dep_block["error"] = "; ".join(deps["violations"])
    binaries = {
        name: (p.stat().st_size if (p := repo_root / "target/release" / name).is_file() else None)
        for name in ("skein", "skein-app")
    }
    return {
        "host": deps["host"],
        "sources": sources,
        "total_rust_physical_lines": sum(s["physical_lines"] for s in sources.values()),
        "total_rust_code_lines": sum(s["code_lines"] for s in sources.values()),
        "dependencies": dep_block,
        "release_binary_bytes": binaries,
    }


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description="Measure repository source, dependency, and binary sizes.")
    ap.add_argument("--json", action="store_true", help="Write structured JSON measurements to stdout.")
    ap.add_argument("--repo", type=Path, default=REPO_ROOT, help=argparse.SUPPRESS)
    args = ap.parse_args(argv)

    data = collect_measurements(args.repo.resolve())
    if args.json:
        print(json.dumps(data, indent=2))
        return 0
    print("Source lines:")
    for name in ("core", "app", "shared"):
        s = data["sources"][name]
        print(f"  {name:<8} {s['physical_lines']:>7,} physical  {s['code_lines']:>7,} code  ({s['file_count']} files)")
    print(f"  {'total':<8} {data['total_rust_physical_lines']:>7,} physical  {data['total_rust_code_lines']:>7,} code")
    print("\nDependencies:")
    dep = data["dependencies"]
    if dep["direct"] is None:
        print(f"  unavailable ({dep.get('error', 'metadata error')})")
    else:
        for member, names in sorted(dep["direct"].items()):
            print(f"  {member:<14} {len(names)} direct ({', '.join(names) if names else 'none'})")
        print(f"  external crates: {dep['active_host_external_crates']} active host, {dep['cargo_lock_external_crates']} in Cargo.lock")
    print("\nRelease binaries:")
    for name, size in data["release_binary_bytes"].items():
        text = "not built" if size is None else f"{size:,} bytes ({size / (1024 * 1024):.2f} MiB)"
        print(f"  {name:<14} {text}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
