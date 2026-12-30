# AGENTS.md

Skein is a personal Unix application. Assume one user, one machine, and a
functioning operating system.

Read [DESIGN.md](DESIGN.md) before changing behavior. Its guarantees are
binding. Its architecture describes preferences. The documents in `docs/design/`
provide historical context.

## Authorization

Ask the owner before you do any of the following.

- Make a live model request, including a subscription request or a model review.
- Read or use credentials or account sign-ins.
- Add a dependency, weaken a guarantee, or raise a default spending limit.
- Start an unrequested goal from DESIGN.md.
- Delete user data, remove untracked files or branches you did not create,
  or discard another session's work. You can remove obsolete tracked code
  within the requested change.
- Run `git reset`, force-push, amend a published commit, or publish another
  session's work.
- Create a release tag, publish a GitHub release, update the private Homebrew
  tap, or change a host Homebrew installation.
- Modify another computer or change system settings.

Approval covers the authorized task. Do not ask again within that scope.
Treat memory notes and session summaries as interpretations. Check consequential
instructions against the owner's original request.

## Repository map

Pay particular attention to the following security boundaries.

- `src/` contains the engine and CLI. Check `role.rs` for authority, `sandbox/`
  for confinement, `provider/` and `credential.rs` for credentials, `mcp.rs`
  and `tools.rs` for external processes, and `journal.rs` and `accounting.rs`
  for recovery and charges.
- `app/` contains the terminal application. Review consent, drafts, input
  handling, and display of untrusted output.
- `shared/` contains code used by both binaries. Check text sanitization and
  editor arguments in both callers.
- `chatgpt-login/` handles sign-in. Protect tokens and credential files.

## Engineering

Preserve security, accounting accuracy, and stored data compatibility. Treat
the filesystem as a supported interface. Plan for interruption and recovery.
Prefer existing dependencies, operating system primitives, and simple control
flow. Keep changes focused. Add abstractions only for demonstrated needs.
Preserve unrelated work. Let actual use guide further development.

Report consequential assumptions, results, and open issues. Stop when
progress requires an owner decision or practical feedback.

## Writing

- Code explains its implementation.
- Comments explain intent, constraints, and non-obvious decisions.
- Documentation explains behavior.
- Manual pages describe the interface.
- Commit messages explain what changed and why.

Apply [Skein's adopted conventions](docs/style.md) to human and generated
contributions alike. Use DESIGN.md terminology, explicit subjects, and precise
diagnostics. Preserve qualifications, uncertainty, intentional humor, and the
voices of Gossamer, Frank, and Wayne. Avoid personification elsewhere.

Reserve BCP 14 keywords `MUST`, `MUST NOT`, and `MAY` for guarantees in DESIGN.md.
Use [style.mdoc(5)](https://man.freebsd.org/cgi/man.cgi?query=style.mdoc&sektion=5)
for `skein.1`. Use structured data for machine interfaces. Review model-facing
prompt changes separately. Update documentation with behavior changes.

## Verification

Use mocks. Run simulated web and search tests only in debug builds. Release
builds can send real requests. Add regression tests for fixes. Preserve tests
of guarantees. Cite the relevant IDs above each test, for example
`// DESIGN.md WEB-04`. Use `#` for Python tests.

Before a push or milestone, run the checks for each affected area.
For ordinary pushes, choose equivalent checks if needed and reuse results
only for unchanged inputs. Report exact commands and outcomes. Fix
failures and repeat affected checks. Ordinary Markdown edits need no code tests.

| Change | Checks |
| --- | --- |
| `skein.1` | `mandoc -T lint skein.1` and the real-binary suite below |
| `scripts/` | `python3 -m py_compile` with changed paths, `python3 scripts/test_check.py`, and `python3 scripts/test_release.py` |
| Packaging, formula, or workspace manifests | Also run `python3 scripts/check_deps.py` and the release dry run below on committed changes |
| `chatgpt-login/` | `python3 chatgpt-login/test_login.py` for sign-in |
| Core, shared code, compiled prompts, manifests, or lockfile | Format, lint, and run affected Rust tests |
| `app/` | Format, lint, run app unit tests, and run `python3 app/tests/run.py` or the relevant terminal suite |

### Verification tools

Each script is directly executable from the repository root and uses only the
Python 3 standard library. Progress and diagnostics go to stderr; `--json`
writes structured JSON to stdout.

| Tool | Responsibility | Exit status |
| --- | --- | --- |
| `scripts/check.py [--json] [--out PATH] [--verbose] [--keep-going]` | Coordinates mandatory verification: formatting, Clippy, `check_deps.py`, `mandoc -T lint skein.1`, all workspace Rust tests (`skein`, `skein-app`, `skein-shared`, including five required core invariant tests), Python unit tests (`test_login.py`, `test_release.py`, `test_check.py`), and `app/tests/run.py`. | `0` pass, `1` failure or timeout, `128 + signal` interrupted |
| `scripts/check_deps.py [--json]` | Audits direct-dependency allowlists for every workspace member (`skein`, `skein-app`, `skein-shared`), banned crates in `Cargo.lock` and the active host graph, lockfile consistency, and SPDX licenses across all external crates. Fails closed on violations, unsupported SPDX expressions, or unavailable offline license evidence. | `0` pass, `1` failure |
| `app/tests/run.py [--json] [--verbose] [--keep-going] [--skip-build] [--timeout SEC]` | Builds `target/release` and `target/pretend/release` in parallel and runs `app/tests/check.py` and `app/tests/real.py` inside an isolated temporary directory. Requires `tmux`. | `0` pass, `1` failure, timeout, or missing `tmux`, `128 + signal` interrupted |
| `scripts/measure.py [--json]` | Reports Rust source lines (`src/`, `app/src/`, `shared/src/`), dependency counts, and release binary sizes. Advisory; enforces no thresholds. | `0` |
| `scripts/check_language.py [REVISION \| --all]` | Lists comments and test names worth rereading. Advisory; never fails verification. | `0` |

Run from the repository root. Both terminal suites require `tmux`.

```sh
# Run the full mandatory verification suite.
python3 scripts/check.py

# Check Rust formatting and Clippy warnings.
cargo fmt --all --check
cargo clippy --offline --locked --workspace --all-targets --all-features -- -D warnings

# Audit workspace dependencies and SPDX licenses independently.
python3 scripts/check_deps.py

# Build fixtures for integration tests and run one suite. Replace ask as needed.
cargo build --offline --locked --examples
cargo test --offline --locked --test ask

# Run application and shared crate unit tests.
cargo test --offline --locked -p skein-app
cargo test --offline --locked -p skein-shared

# Build and run both terminal application suites.
python3 app/tests/run.py

# Advisory measurements and wording notes (outside mandatory verification).
python3 scripts/measure.py
python3 scripts/check_language.py
```

After Claude Code updates, obtain approval before manually checking tool
restrictions, process termination, session isolation, and subscription billing.

## Review and publication

Before pushing changes to security boundaries, permissions, credentials,
accounting, or persistent storage, obtain independent review. Also require
review at significant engineering milestones and before major releases.
A human or a model approved for this task can review the changes. The
reviewer must be independent of the authors and examine the accumulated
diff since the last relevant review. Resolve material findings, recheck
fixes, and report remaining limitations. Other routine work needs no
independent review.

Separate editorial and behavioral commits. Inspect outgoing commits for
credentials, personal information, private paths, raw reviews, transcripts,
and handoff notes. Never publish them. After verification and any required
review, commit and push your own work without asking, including to `main`.
After pushing from another worktree, run `git pull --ff-only` in the primary
checkout only if it is clean and on `main`.

## Releases and Homebrew

Versions follow [Semantic Versioning 2.0.0](https://semver.org/). The public
interface is the command line, the machine-readable JSON documents in
[docs/json.md](docs/json.md), the settings and role files in
`~/.config/skein`, the thread journals and retained records in
`~/.local/state/skein`, and the archive layout. Human-readable display text
and the separate document version fields in `docs/json.md` follow their own
rules.

- Increment MAJOR for a backward-incompatible change to the public interface.
- Increment MINOR for backward-compatible functionality or a deprecation.
- Increment PATCH for backward-compatible fixes only.
- Reset lower components to zero when a higher component increases.
- Choose the increment from the most significant change since the previous
  release.
- While the major version is zero, increment MINOR for incompatible changes or
  new functionality and PATCH for backward-compatible fixes. The public
  interface is not stable until version 1.0.0.
- Never modify a released version. Any change after publication requires a new
  version.
- Use normal `X.Y.Z` versions with non-negative integers and no leading zeroes.
  The release script accepts only normal versions, not pre-release identifiers
  or build metadata.

1. Run `python3 scripts/release.py --bump X.Y.Z` and commit `Cargo.toml` and
   `Cargo.lock`. All three packages inherit `[workspace.package].version`.
   The tag is `vX.Y.Z`.
2. On clean `main` on Apple silicon macOS, record `git rev-parse HEAD`.
   Run `python3 scripts/release.py --publish --dry-run`. The script runs
   `python3 scripts/check.py --json` (which includes `mandoc -T lint skein.1`)
   in a fresh local clone of that commit and validates its structured report.
   It compares two builds and tests installation, upgrade during active
   work, and removal in isolation. Inspect the formula and record the results.
3. **Publication requires owner approval.** Verify clean `main` and the same
   commit immediately before `python3 scripts/release.py --publish`. The script repeats verification,
   pushes `main`, tags the commit, publishes the archive, and updates the
   private tap. If the commit changes, restart verification. Resume interrupted
   publication only if existing tags point to the same commit and the
   published assets match the rebuilt archive and its SHA-256 checksum.
4. Add `--upgrade` only with approval to change the host installation.
   It refreshes only the tap, then runs `brew upgrade` and `brew test` with
   `HOMEBREW_NO_AUTO_UPDATE=1`.

Keep `honk-industries/homebrew-tap` private. Retain standalone archives.
Preserve repository visibility, `~/.config/skein`, and `~/.local/state/skein`.
