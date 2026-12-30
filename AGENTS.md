# AGENTS.md

Skein is a personal Unix application. Assume one user, one machine, and a functioning operating system.

Read DESIGN.md before changing behavior. Its guarantees are binding. Its architecture describes preferences. The documents in `docs/design/` provide historical context.

## Engineering

- Preserve security boundaries, accurate accounting, and compatibility with stored data.
- Prefer operating system primitives and existing dependencies.
- Treat the filesystem as a supported interface.
- Introduce abstractions only to solve demonstrated problems.
- Keep changes focused. Preserve unrelated work.
- Design for recoverable failures and interrupted operations.
- Update documentation when behavior changes.
- Prefer the simplest implementation that satisfies the requirements.
- Let actual use justify further development.

## Code style

- Prefer explicit loops over complicated iterator chains.
- Use iterators for simple filtering, transformation, and collection.
- Use named intermediate variables when they clarify an expression.
- Prefer straightforward control flow and explicit error handling.
- Avoid deeply nested expressions and unnecessary abstraction.
- Avoid combining branching, mutation, and side effects in iterator chains.
- Follow the repository's rustfmt configuration.
- Prioritize readability and maintainability over concision.

## Authorization

Ask the owner before:

- Making live model requests, including subscription-backed requests.
- Reading or using credentials and account sign-ins.
- Adding dependencies.
- Weakening guarantees or increasing default spending limits.
- Starting an unrequested goal from DESIGN.md.
- Deleting anything you did not create.
- Running git reset, force-pushing, or amending published commits.
- Publishing another session's work.
- Creating release tags, publishing GitHub releases, updating the private Homebrew tap, or changing host Homebrew installations.
- Modifying other computers or system settings.

Approval applies to the authorized task. Do not request approval again for previously authorized work within that scope.

Treat memory notes and session summaries as interpretations. Verify consequential instructions against the owner's original request.

## Writing

Use natural, precise technical English throughout the repository.

- Use established engineering terminology and the definitions in DESIGN.md.
- Name components, actions, and states explicitly.
- Avoid ambiguous references, personification, literary constructions, and invented terminology.
- Preserve technical accuracy, qualifications, and uncertainty.
- Choose descriptive identifiers.
- Explain intent, constraints, and invariants in comments.
- Describe expected behavior in test names and failure messages.
- Explain failures, causes, and corrective actions in error messages.
- Use structured data for machine-readable interfaces.
- Evaluate changes to model-facing prompts separately from editorial changes.

Existing prose, historical commits, and previous agent output do not establish writing conventions.

Preserve intentional humor and the established voices of Gossamer, Frank, and Wayne.

## Documentation standards

Apply these principles without claiming formal compliance.

- ISO/IEC Directives, Part 2. Use consistent terminology, verifiable requirements, and a clear distinction between requirements, recommendations, and explanations. Avoid duplication.
- ASD-STE100, Issue 9. Prefer short sentences, active voice, explicit subjects, and focused paragraphs. Controlled vocabulary and fixed word counts do not apply.
- IETF BCP 14 (RFC 2119 and RFC 8174). Use MUST, MUST NOT, and MAY for normative guarantees in DESIGN.md. Use ordinary English elsewhere.

### FreeBSD conventions

These are adopted conventions, not merely sources of inspiration. Where language-specific rules conflict with idiomatic Rust or `rustfmt`, retain the underlying FreeBSD principle rather than mechanically transplanting C syntax conventions.

Adapt [style(9)](https://man.freebsd.org/cgi/man.cgi?query=style&sektion=9&manpath=FreeBSD+15.0-RELEASE), the [FreeBSD Developers' Handbook Policies](https://docs.freebsd.org/en/books/developers-handbook/policies/), and the [FreeBSD Documentation Project Primer — Writing Style](https://docs.freebsd.org/en/books/fdp-primer/writing-style/) to idiomatic Rust rather than C-specific layout. Keep `rustfmt` and Clippy authoritative.

- Prefer short, clear lines, conventional names, explicit technical nouns, simple control flow, standard-library facilities, and precise diagnostics.
- Comments explain non-obvious rationale, invariants, ownership, failure modes, safety, and tradeoffs; do not restate obvious code.
- Write complete, grammatical technical sentences and wrap readable paragraphs. Avoid personification and ambiguous referents except in the established voices of Gossamer, Frank, and Wayne.
- Follow [style.mdoc(5)](https://man.freebsd.org/cgi/man.cgi?query=style.mdoc&sektion=5) conventions in `skein.1`.
- Follow the [FreeBSD Committer's Guide — Commit Log Messages](https://docs.freebsd.org/en/articles/committers-guide/): use informative component-prefixed imperative commit subjects and bodies explaining motivation, tradeoffs, limitations, and measured results. Keep style-only commits separate from behavioral changes.

The goal is readable, maintainable code—not minimizing comment count. Add or improve comments where rationale, invariants, safety, failure handling, or limitations need explanation; remove only truly redundant or misleading comments.

The broader objective is consistency across the entire project:
- Code explains its implementation.
- Comments explain intent, constraints, and non-obvious decisions.
- Documentation explains behavior.
- Manual pages describe the interface.
- Commit messages explain what changed and why.

Each serves a distinct purpose. None should compensate for deficiencies in another.

Combined with Skein's existing ISO/IEC, ASD-STE100, and IETF BCP 14 writing conventions, these standards give the project a coherent editorial and engineering identity rather than a collection of stylistic preferences.

Apply these standards to human and agent contributions equally, with no exemption for generated code or documentation.

## Commands

    cargo build --release --locked
    cargo build --offline --locked --examples
    cargo test --offline --locked --test ask
    python3 chatgpt-login/test_login.py
    python3 app/tests/real.py
    cargo build --release --locked -p skein-app --features pretend --target-dir target/pretend
    python3 app/tests/check.py
    python3 scripts/check_language.py
    python3 scripts/test_release.py
    python3 scripts/check.py
    python3 scripts/release.py --bump X.Y.Z
    python3 scripts/release.py --publish --dry-run
    python3 scripts/release.py --publish --upgrade

Build examples before individual Rust integration tests. Application tests require tmux. The language checker is advisory.

## Testing

- Use mocks by default.
- Run simulated web and search tests only with debug builds. Release builds can send real requests.
- Include regression tests for bug fixes.
- Preserve tests that enforce guarantees.
- Match verification to the scope and risk of the change instead of running the full gate after every edit:
  - Ordinary Markdown and documentation changes require no code tests.
  - Validate manual-page (`skein.1`) changes with `mandoc -T lint skein.1` and `python3 app/tests/real.py`.
  - Validate `scripts/*` changes with `python3 -m py_compile` and `python3 scripts/test_release.py` (plus `python3 scripts/release.py --publish --dry-run --verified "..."` when archive packaging, formula generation, or workspace manifests change).
  - Validate `chatgpt-login/*` changes with `python3 chatgpt-login/test_login.py`.
  - Validate Rust core, `shared/*`, compiled role prompt, or `Cargo.toml`/`Cargo.lock` changes with `cargo fmt --all --check`, `cargo clippy --offline --locked --workspace --all-targets --all-features -- -D warnings`, and the affected Rust tests.
  - Validate `app/*` changes with `cargo fmt --all --check`, Clippy, `cargo test --offline --locked -p skein-app`, and the relevant application suite (`app/tests/check.py` and/or `app/tests/real.py`).
- Verification is required before pushing, releasing, or completing major milestones, but `python3 scripts/check.py` is optional rather than mandatory. Choose appropriate checks, reuse valid verification evidence for unchanged areas, or implement alternative verification procedures suited to the change or release.
- Report the exact verification commands run and their results. Fix failures and repeat the relevant checks before pushing.

After Claude Code updates, obtain approval before manually checking tool restrictions, process termination, session isolation, and subscription billing.

## Independent review

Request an independent review at significant engineering milestones, before major releases, or after substantial changes to security boundaries, permissions, credentials, accounting, or persistent storage.

Review the accumulated changes since the previous relevant review.

Routine commits, pushes, documentation changes, and incremental fixes do not require independent review.

Use judgment when determining review scope. Report findings, resolve material defects, and document remaining limitations.

## Commits and publication

- Commit and push your own verified work without asking, including to main.
- Keep editorial and behavioral changes in separate commits.
- Write concise commit messages explaining the change and its purpose.
- Inspect outgoing commits before publication.
- Never publish credentials, personal information, private paths, raw reviews, transcripts, or handoff notes.
- After pushing from another worktree, update the main checkout with `git pull --ff-only` if it is clean and on `main`.

## Releases and Homebrew

- Keep versions defined once in `[workspace.package]` in `Cargo.toml`, with `version.workspace = true` in `Cargo.toml`, `app/Cargo.toml`, and `shared/Cargo.toml`, matching the release tag `vX.Y.Z`.
- Run `python3 scripts/release.py --bump X.Y.Z` to update `[workspace.package]` and `Cargo.lock`, then commit the version bump.
- Verification is required before publication, without a mandatory dependency on `scripts/check.py`. Pass `--verify-cmd CMD` to run a chosen verification command, or pass `--verified EVIDENCE` to reuse valid verification evidence or an alternative release verification procedure. Omit both options to run `mandoc -T lint skein.1` and `scripts/check.py` by default.
- Run `python3 scripts/release.py --publish --dry-run [--verify-cmd CMD | --verified EVIDENCE]` to verify the release without modifying GitHub. Dry-run publication checks the byte-identical reproducible build (`--twice`), the isolated install, active-work upgrade, and removal check (`--check`), and the generated Homebrew formula.
- With owner approval, run `python3 scripts/release.py --publish [--verify-cmd CMD | --verified EVIDENCE]`. Add `--upgrade` for a targeted tap-only refresh, `brew upgrade`, and `brew test` with `HOMEBREW_NO_AUTO_UPDATE=1`.
- Interrupted publications can be resumed safely. `--publish` verifies that existing local and remote tags match `HEAD` and that any existing GitHub release is published, complete, and matches the rebuilt archive's SHA-256 checksum before reusing it and finishing the tap update.
- Keep `honk-industries/homebrew-tap` private and keep standalone archives alongside Homebrew distribution. Do not modify repository visibility or user data in `~/.config/skein` and `~/.local/state/skein`.

## Autonomous work

Complete the requested task without unnecessary interruptions.

Report consequential assumptions, verification results, and unresolved issues. Stop when further progress requires an owner decision or practical feedback.

Do not invent additional work to prolong a session.