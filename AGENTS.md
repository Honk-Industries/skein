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

## Repository organization

Pay particular attention to the following security boundaries and ownership
areas.

- `src/` contains the engine and CLI. Check `role.rs` for authority, `sandbox/`
  for confinement, `provider/` and `credential.rs` for credentials, `mcp.rs`
  and `tools.rs` for external processes, and `journal.rs` and `accounting.rs`
  for recovery and charges. `provider/chatgpt_signin.rs` and
  `provider/chatgpt_auth.rs` share one credential format, lock, and renewal
  protocol.
- `app/` contains the terminal application. Review consent, drafts, input
  handling, and display of untrusted output.
- `shared/` contains code used by both binaries. Check text sanitization and
  editor arguments in both callers.
- `tests/` contains Rust integration tests and their fixtures. `tests/support/`
  contains generic cross-suite helpers; protocol-specific mocks stay with their
  tests. `tests/fixtures/` contains shared data and test probes.
- `examples/` contains Cargo test-fixture programs, not public examples. They
  are built by `cargo build --examples` and are never installed.
- `scripts/` contains development and release tools. `scripts/check.sh` is the
  verification entry point; `scripts/release.py` owns release data;
  `scripts/publish.sh` orchestrates publication. `scripts/measure.sh` is
  advisory.
- `docs/` contains the machine contracts (`json.md`), writing conventions
  (`style.md`), and non-normative historical rationale (`design/`).
- `art/` contains documentation screenshots and their source art.
- `skein.1`, `_skein`, and `skein.bash` are the manual and shell completions.

Use Rust for shipped programs, libraries, and native tests. Use POSIX `sh` for
process orchestration and system utilities, not for parsing JSON, checksums,
TOML, or archive metadata. Use Python for development tools only where its
standard library provides a material advantage; installed products must not
require Python. Use another language only where the operating system interface
justifies it, such as the test-only Mach probe in `tests/fixtures/`.

Each responsibility has one authoritative implementation. Do not add
miscellaneous utility directories, duplicated helpers, compatibility wrappers,
or speculative abstractions. A new directory or file needs a clear purpose and
an owner. Prefer established Cargo and Unix conventions.

Experiments stay outside tracked source or in an ignored scratch area. Generated
build output, release archives, logs, and temporary files are never committed.
A fixture or generated document is committed only when it is an input to the
repository, such as a compatibility fixture or documentation screenshot.

## Engineering

Preserve security, accounting accuracy, and stored data compatibility. Treat
the filesystem as a supported interface. Plan for interruption and recovery.
Prefer existing dependencies, operating system primitives, and simple control
flow. Keep changes focused. Add abstractions only for demonstrated needs.
Preserve unrelated work. Let actual use guide further development.

Review computational complexity across complete execution paths, including
transitive function calls. Avoid repeated parsing, resolution, verification,
and traversal of unchanged inputs. Reuse derived state within an explicit
validity scope. Prefer linear algorithms where practical. Eliminate redundant
work before introducing parallelism. Preserve integrity, freshness, and
concurrency guarantees.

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

Use IETF BCP 14 ([RFC 2119](https://www.rfc-editor.org/rfc/rfc2119)
and [RFC 8174](https://www.rfc-editor.org/rfc/rfc8174)) in normative
specifications throughout the repository.

Reserve uppercase `MUST`, `MUST NOT`, `SHOULD`, `SHOULD NOT`, and `MAY`
for their defined meanings. Use them sparingly and consistently. State
the scope and BCP 14 keywords in each normative document, and explain
that only uppercase forms carry those meanings.

Use ordinary technical English for explanatory prose, examples,
implementation comments, manual pages, and historical rationale unless
quoting a requirement.

Give each requirement one authoritative definition. Reference it
elsewhere rather than restating it. Where drafting conventions
conflict, BCP 14 takes precedence for requirement terminology.
Use [style.mdoc(5)](https://man.freebsd.org/cgi/man.cgi?query=style.mdoc&sektion=5)
for `skein.1`. Use structured data for machine interfaces. Review model-facing
prompt changes separately. Update documentation with behavior changes.

Each document has one role: `DESIGN.md` defines guarantees, `skein.1` describes
the user interface, `docs/json.md` defines machine contracts, `docs/style.md`
defines writing and code conventions, and `docs/design/` records history. Link
to an authoritative rule instead of copying it.

## Tests and fixtures

Use unit tests beside the code they test, integration tests in `tests/`, and
acceptance tests in `scripts/` when a real PTY, archive, or release boundary is
required. Use `scripts/measure.sh` for advisory performance measurements.

Tests use loopback mocks only and must not contact real providers or spend
money. The simulated web hook is compiled only into debug builds; release
acceptance tests must not depend on it. Add regression tests for fixes and
preserve tests of guarantees. Cite the relevant ID above each guarantee test,
for example `// DESIGN.md WEB-04`. Use `#` for Python tests.

Keep generic temporary-directory, process, and loopback HTTP helpers in
`tests/support/`. Keep protocol-specific mocks local. Put shared fixture data
and probes in `tests/fixtures/`. Do not add ignored tests. Test scaling when
work depends on input size or collection cardinality; prefer deterministic
operation counts over wall-clock assertions. Measure performance changes
against a representative baseline.

## Verification

Before a push or milestone, run the checks for each affected area. For ordinary
pushes, choose equivalent checks if needed and reuse results only for unchanged
inputs. Report exact commands and outcomes. Fix failures and repeat affected
checks. Non-normative prose edits need no code tests; changes to guarantees
require their tests, and interface changes require the manual checks.

| Change | Checks |
| --- | --- |
| `skein.1` | `mandoc -T lint skein.1` and `python3 -B -W ignore -m unittest scripts/test_terminal.py` |
| `scripts/` | `python3 -m py_compile` with changed Python paths, `sh -n scripts/check.sh scripts/publish.sh scripts/measure.sh`, `python3 -B -m unittest scripts/test_deps.py`, and `python3 -B -m unittest scripts/test_release.py` |
| Packaging, formula, or workspace manifests | Also run `python3 scripts/check_deps.py` and the release dry run below on committed changes |
| Core, shared code, compiled prompts, manifests, or lockfile | Format, lint, and run affected Rust tests |
| `app/` | Format, lint, run app unit tests, and run `scripts/test_terminal.py` |

### Verification scripts

Verification relies on standard tools (`cargo`, `python3 -m unittest`,
`mandoc`, `tmux`, and POSIX `sh`) with inherited standard I/O and ordinary exit
statuses. Python is a development prerequisite for the Python tools; it is not
a runtime prerequisite for installed Skein programs. Custom scripts exist only
where standard tools do not cover the requirement.

| Script | Responsibility | Exit status |
| --- | --- | --- |
| `scripts/check.sh` | Runs the complete mandatory verification sequence: formatting, Clippy, `check_deps.py`, `mandoc -T lint skein.1`, workspace Rust tests (explicitly building examples, forbidding `#[ignore]` tests, requiring core invariant tests by exact name, and covering `shared/` and headless `app/` tests), Python unit tests (`test_deps.py`, `test_release.py`), release build, and real-terminal integration tests (`test_terminal.py`). Requires `python3`, `mandoc`, and `tmux`. | `0` pass, non-zero on first failure |
| `scripts/check_deps.py` | Audits direct-dependency allowlists for every workspace member (`skein`, `skein-app`, `skein-shared`), crates.io-only sources across metadata and `Cargo.lock`, banned crates, and SPDX licenses across all external crates. Fails closed on violations, unsupported SPDX expressions, or unavailable offline metadata. | `0` pass, `1` failure |
| `scripts/release.py` | Owns workspace version checks, reproducible archive construction, archive naming, SHA-256 parsing, required archive files, formula data, and GitHub release metadata. | `0` pass, non-zero on failure |
| `scripts/test_archive.py` | Tests archive installation, active-work upgrade, reinstallation, removal, symlink preservation, and user-data preservation in isolation. | `0` pass, `1` failure |
| `scripts/test_terminal.py` | Real-PTY and cross-binary integration tests (`unittest`) covering `skein.1` manual examples, TTY raw-mode/signal restoration, scrollback anchoring and resize reflow, live engine+app workflows, detached worker and upgrade survival, and interactive CLI prompts + zsh completions. Requires `tmux`. | `0` pass, `1` failure |
| `scripts/measure.sh` | Measures real `skein` and `skein-app` idle CPU/wakeups, memory footprint, typing overhead, and CLI startup latency using standard system utilities (`tmux`, `pgrep`, `top`, `/usr/bin/time`). Advisory; not part of `check.sh`. | `0` |
| `scripts/check_language.py [REVISION \| --all]` | Lists comments and test names worth rereading. Advisory; never fails verification. | `0` |

Run from the repository root. Terminal integration tests require `tmux`.
`scripts/check.sh` is the authoritative full sequence; these are targeted
development commands.

```sh
# Run the full mandatory verification suite.
sh scripts/check.sh

# Check Rust formatting and Clippy warnings.
cargo fmt --all --check
cargo clippy --offline --locked --workspace --all-targets --all-features -- -D warnings

# Audit workspace dependencies and SPDX licenses independently.
python3 -B scripts/check_deps.py

# Build fixtures for integration tests and run one suite. Replace ask as needed.
cargo build --offline --locked --examples
cargo test --offline --locked --test ask

# Build the release binaries and run real-terminal integration tests.
cargo build --offline --release --locked
python3 -B -W ignore -m unittest scripts/test_terminal.py

# Inspect wording. Findings are advisory.
python3 scripts/check_language.py
```

After Claude Code updates, obtain approval before manually checking tool
restrictions, process termination, session isolation, and subscription billing.

## Commits and review

Keep each commit focused on one behavior. Include the tests for a behavior in
the same commit. Separate editorial, formatting, and pure-move changes from
behavior changes. A commit must build and pass its affected checks so that the
history is bisectable. Inspect `git diff --cached` before every commit.

Add or change a dependency and `Cargo.lock` in the same commit with the
required approval. Never commit credentials, personal information, private
paths, raw reviews, transcripts, handoff notes, or generated scratch output.

Before pushing changes to security boundaries, permissions, credentials,
accounting, or persistent storage, obtain independent review. Also require
review at significant engineering milestones and before major releases.
A human or a model approved for this task can review the changes. The
reviewer must be independent of the authors and examine the accumulated
diff since the last relevant review. Resolve material findings, recheck
fixes, and report remaining limitations. Other routine work needs no
independent review.

After verification and any required review, commit and push your own work
without asking, including to `main`. After pushing from another worktree, run
`git pull --ff-only` in the primary checkout only if it is clean and on `main`.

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
   Run `sh scripts/publish.sh --dry-run`. The script runs
   `sh scripts/check.sh` (which includes `mandoc -T lint skein.1`) in a fresh
   local clone of that commit, compares two builds (`scripts/release.py --twice`),
   and tests installation, upgrade during active work, and removal in isolation
   (`scripts/test_archive.py`). Inspect the formula and record the results.
3. **Publication requires owner approval.** Verify clean `main` and the same
   commit immediately before `sh scripts/publish.sh`. The script repeats verification,
   pushes `main`, tags the commit, publishes the archive, and updates the
   private tap. If the commit changes, restart verification. Resume interrupted
   publication only if existing tags point to the same commit and the
   published assets match the rebuilt archive and its SHA-256 checksum.
4. Add `--upgrade` only with approval to change the host installation.
   It refreshes only the tap, then runs `brew upgrade` and `brew test` with
   `HOMEBREW_NO_AUTO_UPDATE=1`.

Keep `honk-industries/homebrew-tap` private. Retain standalone archives.
Preserve repository visibility, `~/.config/skein`, and `~/.local/state/skein`.
