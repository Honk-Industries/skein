# AGENTS.md

This document defines how people and language models develop Skein. It applies
to human and generated contributions alike. Existing wording and past commits do
not establish exceptions.

Imperative sentences in this document are instructions. Only uppercase MUST,
MUST NOT, SHOULD, SHOULD NOT, and MAY have the meanings defined in BCP 14.
Examples and the [Sources](#sources) section add no requirements.

Read AGENTS.md completely. Use bounded reads with explicit offsets and limits,
continue until the entire file has been read, and verify that no portion was
omitted.

Skein is a personal Unix application. Assume one user, one machine, and a
functioning operating system.

Read [DESIGN.md](DESIGN.md) before changing behavior. Its guarantees are
binding. Its architecture describes preferences.

| Document | Contents |
| --- | --- |
| [DESIGN.md](DESIGN.md) | Terms, guarantees, architecture, and goals |
| [skein.1](skein.1) | User interface and command-line interface |
| [docs/json.md](docs/json.md) | Machine-readable interfaces |
| [docs/installed.md](docs/installed.md) | README included in release archives; describes an installed release |
| [docs/design/](docs/design/README.md) | Design history and rationale; not normative |

Give each requirement one authoritative definition. Link to it elsewhere instead
of copying it.

## Authorization

Ask the owner before you do any of the following.

- Make a live model request, including a subscription request or a model review.
- Read or use credentials or account sign-ins.
- Add a dependency, weaken a guarantee, or raise a default spending limit.
- Commit an executable file without corresponding source, a file with no SPDX
  license identifier, or a file under a license expression containing a license
  term that is not in `ALLOWED_SPDX_TOKENS` in `scripts/check_deps.py`.
  Operators such as `AND`, `OR`, and `WITH` are not license terms and do not
  need to appear in the list.
- Start an unrequested goal from DESIGN.md.
- Delete user data, remove untracked files or branches you did not create, or
  discard another session's work. You can remove obsolete tracked code within
  the requested change.
- Run `git reset`, force-push, amend a published commit, or publish another
  session's work.
- Create a release tag, publish a GitHub release, update the public Homebrew
  tap, or change a host Homebrew installation.
- Modify another computer or change system settings.

Approval covers the authorized task. Do not ask again within that scope.

Research, planning, implementation, committing, pushing, and publication are
separate activities. Permission for one does not include the others. A request
that names only committing, pushing, or publication, such as "commit this fix",
grants only that named activity. A request to change the repository includes the
commits and pushes described in [Workflow](#workflow) unless the owner limits
the request. A request to investigate or plan does not permit changes.

An unrelated message from the owner does not approve a pending proposal.

Treat memory notes and session summaries as interpretations. Check consequential
instructions against the owner's original request.

Obtain the owner's approval before you change the meaning of a rule in this
document.

## Workflow

1. Create a Git worktree in `.worktrees/` for each independent task. Separate
   worktrees keep concurrent sessions from editing the same uncommitted files.
2. Keep changes focused. Preserve unrelated work. Do not edit or commit another
   session's uncommitted changes without the owner's approval.
3. Follow [Verification](#verification) to run the checks for each affected
   area, and commit the work to the branch of the task. If a check that requires
   the committed result fails, correct the work and amend the unpublished,
   unreviewed task commit before you continue.
4. Fetch and merge `origin/main`, whether or not the change requires review. If
   `origin/main` has new commits, start a merge without committing, resolve any
   conflicts, and repeat the affected checks that do not require the committed
   result on the combined result. If a check fails, correct the failure before
   creating the merge commit. Create the merge commit, then run the affected
   checks that require the committed result. If one fails, correct the failure
   and amend the unpublished, unreviewed merge commit before you continue.
5. Obtain an [independent review](#independent-review) if the change requires
   one. The review gates the push, not the task-branch commit. After the review,
   do not rebase or amend a reviewed commit, because the reviewed commits must
   stay unchanged. Commit corrections to the task branch. Follow the rules for
   corrections under [Independent review](#independent-review). If `origin/main`
   changes before the push, repeat step 4. Repeat affected checks and reviews
   when the change invalidates their results.
6. After verification and any required review, push your own work to `main`
   without asking. The task branch contains `origin/main`, so the push does not
   rewrite reviewed commits. Approval to edit or commit another session's work
   does not include approval to push it.
7. After pushing from another worktree, run `git pull --ff-only` in the primary
   checkout only if it is clean and on `main`.
8. After your commits are on `main`, remove your own worktree and branch only if
   the worktree contains no files from another session, every commit on the
   branch is on `main`, and no untracked or ignored files would be lost. Ask the
   owner before removing any other worktree or branch.

Report consequential assumptions, results, and open issues. Stop when progress
requires an owner decision or practical feedback.

### Independent review

Before pushing changes to security boundaries, permissions, credentials,
accounting, or persistent storage, obtain independent review. Also require
review at significant engineering milestones and before major releases. Other
routine work needs no independent review.

A human or a model approved for this task can review the changes. The reviewer
must be independent of the authors and examine the accumulated diff since the
last relevant review. A review is complete when the reviewer states a result.
Lack of a response is not a result. A stated result completes the review; it is
not an approval.

Resolve material findings. The author rechecks fixes. A substantive correction
requires independent re-review. A purely mechanical correction needs
verification but no independent re-review, whether the reviewer was a human or a
model. Report remaining limitations.

## Engineering

- Preserve security, accounting accuracy, and stored data compatibility.
- Treat the filesystem as a supported interface.
- Plan for interruption and recovery.
- Prefer existing dependencies, operating system primitives, and simple control
  flow.
- Add abstractions only for demonstrated needs.
- Give each responsibility one authoritative implementation.
- Let actual use guide further development.

### Performance

Performance is a first-class engineering requirement. Preserve responsiveness,
minimize resource consumption, and avoid unnecessary computational complexity.

Performance improvements MUST NOT compromise correctness, security, durability,
consent, or accounting guarantees.

Unbounded workloads MUST NOT incur quadratic or worse complexity without a
justification in a comment beside the code. State the expected input size and
the reason.

- Measure before optimizing and verify improvements against a baseline. Use
  `scripts/measure.sh` for the behavior it covers. Run it before and after the
  change on the same machine.
- Investigate performance regressions as defects.
- Prefer simple, efficient implementations over speculative optimization or
  unnecessary abstraction. Reject an optimization if its complexity outweighs
  its measured benefit.
- Review computational complexity across complete execution paths, including
  transitive function calls.
- Avoid repeated parsing, resolution, verification, and traversal of unchanged
  inputs. Avoid unnecessary allocation, process creation, and I/O.
- Reuse derived state within an explicit validity scope. Use a bounded cache
  when measurements show that the reduction in computation or I/O outweighs its
  complexity. A cache must not become a second authoritative source of data.
- Do not recompute unchanged data only to save memory.
- Consider latency, processor time, memory, energy, and correct invalidation.
- Prefer linear algorithms where practical.
- Eliminate redundant work before introducing parallelism.
- Preserve integrity, freshness, and concurrency guarantees.

## Repository

Keep the kinds of files listed here in these places. The list does not exclude
files that belong beside them, such as unit tests beside the code they test.
Other files, including root manifests, follow established Cargo and Unix
conventions. Git worktrees follow the [Workflow](#workflow). Pay particular
attention to the following security boundaries and ownership areas.

- `src/` contains the engine and CLI. Check `role.rs` for authority, `sandbox/`
  for confinement, `provider/` and `credential.rs` for credentials, `mcp.rs` and
  `tools.rs` for external processes, and `journal.rs` and `accounting.rs` for
  recovery and charges. `provider/chatgpt_signin.rs` and
  `provider/chatgpt_auth.rs` share one credential format, lock, and renewal
  protocol.
- `app/` contains the terminal application. Review consent, drafts, input
  handling, and display of untrusted output.
- `shared/` contains code used by both binaries. Check text sanitization and
  editor arguments in both callers.
- `tests/` contains Rust integration tests. `tests/support/` contains generic
  helpers. `tests/fixtures/` contains shared data and test probes.
- `examples/` contains test-fixture programs, not public examples.
  `cargo build --examples` builds them, and they are never installed.
- `scripts/` contains development and release tools.
- `docs/` contains the machine contracts, the README included in release
  archives (`installed.md`), and the design history.
- `art/` contains documentation screenshots and their source art.
- `skein.1`, `_skein`, and `skein.bash` are the manual and shell completions.

## Languages and files

Follow established Cargo and Unix conventions.

- Use Rust for shipped programs, libraries, and native tests.
- Use POSIX `sh` for process orchestration and system utilities. Do not parse
  JSON, checksums, TOML, or archive metadata in shell.
- Use Python for development tooling only where its standard library provides a
  material advantage. Python is a development prerequisite for the Python tools.
  Installed products must not require Python.
- Use another language only where the operating system interface justifies it.
- Keep each directory responsible for one kind of artifact.
- Do not add miscellaneous utility directories, duplicated helpers,
  compatibility wrappers, or speculative abstractions. Avoid unnecessary
  nesting.
- Keep experiments outside tracked source or in an ignored scratch area.
- Do not commit generated build output, release archives, logs, or temporary
  files. Commit a generated fixture or document only when it is a repository
  input.

## Code

`rustfmt.toml` and Clippy govern Rust. Use idiomatic Rust when a C convention
has no direct equivalent.

### Layout and names

- Indent shell scripts with tabs and Python with four spaces. Do not add
  whitespace at the end of a line.
- Keep a diagnostic message on one source line, so that a search can find it.
- Do not change only the style of existing code without a good reason.
- Choose descriptive identifiers and conventional names.
- Keep a function or type private unless another module uses it.

### Implementation

- Prefer the standard library.
- Name intermediate values when they clarify a decision.
- Use iterators for simple filtering, transformation, and collection. Use a loop
  when iteration combines branching, mutation, and side effects.
- Handle errors explicitly and keep nesting shallow. Use the existing
  error-reporting functions instead of writing new ones.
- Check numeric arguments for valid values.
- Exit with 0 on success and a nonzero status on failure. An advisory script
  exits with 0 whatever it finds, and with a nonzero status if it cannot run.
- Add optimization attributes such as `#[inline]` or `#[cold]` only when a
  measurement shows a benefit.

Write a usage message in the form of a manual synopsis. List options without
arguments first, then options with arguments, then required operands, and then
optional operands. Sort options alphabetically. Put optional items in brackets,
and separate alternatives with `|`.

### Comments

Code explains its implementation. Comments explain intent, constraints, and
non-obvious decisions.

- Write a comment as one or more complete sentences.
- Describe a major function briefly unless its name is sufficient. Begin each
  program and script with a description of what it does.
- Explain an invariant where a change could break it.
- Document ownership, safety, recovery, and tradeoffs when the implementation
  alone leaves a question open.
- Remove misleading or redundant comments. Keep useful rationale.

For example, `Acquire the lock` adds little beside a lock call.
`Check for duplicates under the lock because another writer may have accepted the message`
explains why the order matters.

## Tests

- Add regression tests for fixes and preserve tests of guarantees.
- Name a test for the behavior it verifies.
- Cite the relevant `DESIGN.md` ID above each guarantee test, for example
  `// DESIGN.md WEB-04`. Use `#` in Python. A guarantee-ID citation is an
  exception to the complete-sentence comment rule.
- Give enough context in a failure message to distinguish the expected result
  from the observed result.
- Use loopback mocks only. Tests must not contact real providers or spend money.
- Do not add ignored tests.
- Test scaling when work depends on input size or collection cardinality. Where
  practical, count operations deterministically instead of relying solely on
  elapsed time.
- Do not depend on debug-only simulation hooks in release acceptance tests. The
  simulated web hook is compiled only into debug builds.

Put tests and their support files in these places.

- Unit tests: beside the code they test.
- Integration tests: `tests/`.
- Acceptance tests that need a real terminal, archive, or release: `scripts/`.
- Generic helpers for temporary directories, processes, and loopback HTTP:
  `tests/support/`.
- Protocol-specific mocks: with their suite.
- Shared fixture data and probes: `tests/fixtures/`.

## Verification

Before a push or milestone, run the checks for each affected area. For ordinary
pushes, choose equivalent checks if needed and reuse results only for unchanged
inputs. Report exact commands and outcomes. If you substitute a check, name the
original check and give the reason. Fix failures and repeat affected checks. A
check that inspects the commit or a clean clone of it requires the committed
result and runs after the commit; the packaging dry run is the only such check
in the table. Other standalone checks, including `scripts/check.sh`, run before
the commit. A `scripts/check.sh` invocation inside the packaging dry run is part
of that dry run.

Non-normative prose edits need no code tests. Changes to guarantees require
their tests, and interface changes require the manual checks.

| Change | Checks |
| --- | --- |
| `skein.1` | `mandoc -T lint skein.1` and `python3 -B -W ignore -m unittest scripts/test_terminal.py` |
| `scripts/` | `python3 -m py_compile` with changed Python paths, `sh -n scripts/check.sh scripts/publish.sh scripts/measure.sh`, `python3 -B -m unittest scripts/test_deps.py`, and `python3 -B -m unittest scripts/test_release.py` |
| Packaging, formula, or workspace manifests | Also run `python3 scripts/check_deps.py` and the [packaging dry run](#packaging-dry-run) on committed changes |
| Core, shared code, compiled prompts, manifests, or lockfile | Format, lint, and run affected Rust tests |
| `app/` | Format, lint, run app unit tests, and run `scripts/test_terminal.py` |

Run commands from the repository root. `scripts/check.sh` is the authoritative
complete mandatory sequence. The other commands are for targeted checks during
development.

```sh
# Run the full mandatory verification suite.
sh scripts/check.sh

# Check Rust formatting and Clippy warnings.
cargo fmt --all --check
cargo clippy --offline --locked --workspace --all-targets --all-features -- -D warnings

# Audit workspace dependencies and SPDX licenses.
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

| Script | Responsibility | Exit status |
| --- | --- | --- |
| `scripts/check.sh` | Runs the complete mandatory verification sequence: formatting, Clippy, `check_deps.py`, `mandoc -T lint skein.1`, workspace Rust tests (explicitly building examples, forbidding `#[ignore]` tests, requiring core invariant tests by exact name, and covering `shared/` and headless `app/` tests), Python unit tests (`test_deps.py`, `test_release.py`), release build, and real-terminal integration tests (`test_terminal.py`). Requires `python3`, `mandoc`, and `tmux`. | `0` pass, non-zero on first failure |
| `scripts/check_deps.py` | Audits direct-dependency allowlists for every workspace member (`skein`, `skein-app`, `skein-shared`), crates.io-only sources across metadata and `Cargo.lock`, banned crates, and SPDX licenses across all external crates. Fails closed on violations, unsupported SPDX expressions, or unavailable offline metadata. | `0` pass, `1` failure |
| `scripts/release.py` | Owns workspace version checks, reproducible archive construction, archive naming, SHA-256 parsing, required archive files, formula data, and GitHub release metadata. | `0` pass, non-zero on failure |
| `scripts/publish.sh` | Orchestrates publication by running the publication steps in order. | `0` pass, non-zero on failure |
| `scripts/test_archive.py` | Tests archive installation, active-work upgrade, reinstallation, removal, symlink preservation, and user-data preservation in isolation. | `0` pass, `1` failure |
| `scripts/test_terminal.py` | Real-PTY and cross-binary integration tests (`unittest`) covering `skein.1` manual examples, TTY raw-mode/signal restoration, scrollback anchoring and resize reflow, live engine+app workflows, detached worker and upgrade survival, and interactive CLI prompts + zsh completions. Requires `tmux`. | `0` pass, `1` failure |
| `scripts/measure.sh` | Measures real `skein` and `skein-app` idle CPU/wakeups, memory footprint, typing overhead, and CLI startup latency using standard system utilities (`tmux`, `pgrep`, `top`, `/usr/bin/time`). Not part of `check.sh`. Required as the baseline when optimizing the behavior it covers. | `0` when it completes, nonzero if it cannot run |
| `scripts/check_language.py [REVISION \| --all]` | Lists comments and test names worth rereading. Advisory findings do not fail verification; if the script is invoked and cannot complete, that is a verification failure. | `0` when it completes, nonzero if it cannot run |

Verification uses standard tools (`cargo`, `python3 -m unittest`, `mandoc`,
`tmux`, and POSIX `sh`) with inherited standard I/O and ordinary exit statuses.
Custom verification scripts exist only where standard tools do not cover the
requirement.

Skein runs Claude Code through the Claude Code transport. After Claude Code
updates, obtain approval before manually checking the tool restrictions, process
termination, session isolation, and subscription billing of that transport.

## Writing

Documentation explains behavior. Manual pages describe the interface. Update
documentation with behavior changes.

Skein follows the principles of the [sources](#sources) without claiming formal
compliance. It uses neither a restricted vocabulary nor fixed word counts. The
rules for sentences, words, and structure apply to technical documentation,
comments, and commit messages. Commit-specific conventions take precedence over
general prose conventions in commit messages.

Preserve qualifications and uncertainty in all text, in particular about
outcomes and charges. Preserve intentional humor and the voices of Gossamer,
Frank, and Wayne in all text. Avoid personification elsewhere.

Interface text, such as labels and prompts, is not technical documentation,
comments, or commit messages for the general rules in this section. It can use
contractions, humor, and sentence fragments. The rules against slang, invented
terminology, and ambiguous references still apply to interface text. The
Documentation Project avoids contractions and humor. ASD-STE100 principles apply
to technical documentation, comments, and commit messages, not to interface
text.

### Sentences

- Write complete sentences. Prefer short sentences, the active voice, and
  explicit subjects.
- Name the actor, action, and state.
- Give an instruction in the imperative. Put one instruction in a sentence
  unless two actions occur together.
- When an instruction has a condition, state the condition first if the reader
  needs it before acting.
- Use a verb for an action instead of a noun.
- Keep the articles and other words that make a sentence clear. Avoid
  contractions in documentation.
- Avoid strings of more than three nouns.
- Prefer two sentences to a semicolon.

### Words

- Use DESIGN.md terminology and established technical terms. Use the same term
  for the same thing throughout.
- Avoid invented terminology, literary constructions, slang, and ambiguous
  references.
- Avoid empty phrases, such as "in order to", and words that patronize the
  reader, such as "basically".
- Avoid Latin abbreviations.
- Avoid words that suggest doubt, such as "might" or "should", about known
  facts. Use them to state real uncertainty, and do not remove a qualifier that
  expresses real uncertainty.
- Expand an abbreviation at its first use in a document unless it is generally
  known.
- Use American English spelling and the serial comma.
- Avoid redundant words around names. Write `csh(1)`, not "the csh command".

### Structure

- Give each paragraph one topic. Introduce information gradually.
- Use a list for complex text, and a numbered list for steps in order.
- State what the reader needs to know. Link to background information instead of
  repeating it.
- Give correct, tested examples. Do not show an example of what to avoid without
  the correct form.
- Refer to a requirement by its ID or section title, not by its position, such
  as "above".
- Put a warning before the step to which it applies. Begin with the command or
  condition, and then state the risk.
- Wrap paragraphs for source review.

### Requirements

Use IETF BCP 14 (RFC 2119 and RFC 8174) in normative specifications throughout
the repository, including the guarantees in DESIGN.md and the JSON interface.

| Word | Meaning |
| --- | --- |
| MUST, MUST NOT | An absolute requirement or prohibition. |
| SHOULD, SHOULD NOT | A requirement or prohibition to which a justified exception is possible. Understand the consequences before making an exception. |
| MAY | A permitted choice. |

- Reserve the uppercase words for these meanings. Use them sparingly and
  consistently.
- State the scope, the binding parts, and the BCP 14 words in each normative
  document. Explain that only uppercase forms carry the defined meanings.
- Use a BCP 14 word only to require behavior or to limit harm, not to impose a
  method that the result does not need.
- State each requirement once and make it verifiable.
- Separate requirements, recommendations, and explanations. Do not put a
  requirement in a note, an example, or a footnote.
- Use "can" for a possibility. Do not write "may not", which can mean either a
  prohibition or a possibility.
- Where the effect on security is not obvious, state what happens when a
  requirement is not met.
- Use ordinary technical English in explanations, examples, comments, manual
  pages, and historical notes unless quoting a requirement.

BCP 14 takes precedence over other drafting conventions for requirement
terminology and levels.

### Messages, prompts, and structured data

- A diagnostic identifies the failed operation, gives the cause when known, and
  offers a corrective action when one exists.
- Use structured data for machine interfaces. Keep machine-readable fields
  independent of display text.
- Review model-facing prompt changes separately.

## Manual pages

`skein.1` uses mdoc(7).

- Use semantic macros for commands, options, arguments, and paths.
- Keep the synopsis, descriptions, and examples consistent with the accepted
  command line.
- Describe defaults, side effects, and failure conditions where users need them.
- Keep the standard sections in this order, and omit those that do not apply:
  NAME, SYNOPSIS, DESCRIPTION, ENVIRONMENT, EXIT STATUS, EXAMPLES,
  COMPATIBILITY, SEE ALSO, STANDARDS, HISTORY, BUGS, AUTHORS. Place other
  sections, such as FILES, SETTINGS, and CAVEATS, where `mandoc -T lint` accepts
  them.
- List options in alphabetical order.
- Mark complete literal commands and quoted literal strings with `.Ql`. Outside
  a complete literal command, use the semantic macros for individual commands,
  options, arguments, and paths. Do not style the parts of a literal command
  with other macros.
- Format each example as an item of a `.Bl -tag -width 0n` list with the heading
  `.It Sy Example N\&: Title`.
- Set the `-width` of any other list to its longest item, or to `indent` if that
  item is too long to read well.
- Do not put spaces around the `|` between alternatives in the synopsis.
- Use `.Cm` for characters that modify a command, such as `,`, `@`, or `=`.
- Quote ordinary nonliteral text with `.Dq`, and use `.Sq` for a quotation
  inside a quotation.
- Put an argument in angle brackets with `.Aq` when it adjoins text in a similar
  style.

## Commit messages

Commit messages explain what changed and why.

- Keep each commit focused on one behavior. Include tests for a behavior in the
  same commit.
- Keep editorial, formatting, and pure-move changes separate from behavior
  changes.
- Add or change a dependency and `Cargo.lock` in the same commit.
- A commit must build and pass its affected checks so that the history is
  bisectable.
- Inspect `git diff --cached` before committing.
- Never commit credentials, personal information, private paths, raw reviews,
  transcripts, handoff notes, or generated scratch output.

Write the subject as follows.

- Start with the component and a colon, and then an imperative verb in the
  present tense. Use the component name that earlier commits to the same files
  use.
- Capitalize the first word after the component. Do not end the subject with
  punctuation.
- Keep the subject below 67 characters. Aim for 50.

For example:
`provider: Keep responses if the key resembles the name of a field`.

Separate the body from the subject with a blank line, and wrap it at 72 columns.

- Explain the motivation and the background. Do not describe how the code works,
  because the diff shows it.
- Include relevant tradeoffs, limitations, and measured results.
- Put an explanation of difficult code in a code comment instead.
- Write for a reader who does not know the discussion and cannot open its links.
- Cite an earlier commit by its hash and subject.
- Put metadata, such as `Co-Authored-By`, in lines at the end.

## Releases

Versions follow Semantic Versioning 2.0.0. The public interface consists of the
following.

- The command line.
- The JSON documents in [docs/json.md](docs/json.md).
- The settings and role files in `~/.config/skein`.
- The thread journals and retained records in `~/.local/state/skein`.
- The archive layout.

Human-readable display text and the separate document version fields in
`docs/json.md` follow their own rules.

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

### Packaging dry run

`sh scripts/publish.sh --dry-run` verifies a commit, builds its archive twice,
tests the archive, and prints the formula. It does not change GitHub or the tap.
It requires a clean checkout of a branch named `main`. For a task branch, run it
in a separate clone. Replace `TASK` with the branch and `DIR` with a new
directory outside the repository.

```sh
git clone --quiet --branch TASK . DIR
git -C DIR checkout --quiet -B main
(cd DIR && sh scripts/publish.sh --dry-run)
```

### Procedure

1. Run `python3 scripts/release.py --bump X.Y.Z` and commit `Cargo.toml` and
   `Cargo.lock`. All three packages inherit `[workspace.package].version`. The
   tag is `vX.Y.Z`.
2. Push the commit to `main` and start the workflow `release` with its full
   hash, the release notes, and `publish=true` for publication. Omit
   `publish=true` to verify and build without publishing. The commit must be on
   `main`. Later commits on `main` do not affect the release. The workflow
   verifies the commit, builds it twice, tests the archive, and stores it.
3. If the runner uses an older macOS version than the current one, run
   `sh scripts/check.sh` on the current version before the approval.
4. **Publication requires owner approval.** The owner inspects the commit, the
   checksum, and the formula, and approves the environment `release`. The
   workflow publishes the stored archive, updates the public tap, and tests an
   installation.
5. Upgrade the host installation only with the owner's approval. It refreshes
   only the tap, then runs `brew upgrade` and `brew test` with
   `HOMEBREW_NO_AUTO_UPDATE=1`.

Use `sh scripts/publish.sh --build DIR` to verify a commit and leave its
archive in `DIR`, and `sh scripts/publish.sh --publish DIR --notes TEXT` only
for an archive that `--build` verified for the same commit. The publish step
does not verify or build again. If the commit changes, restart verification.
Resume interrupted publication only if existing tags point to the same commit
and the published assets match the rebuilt archive and its SHA-256 checksum.

Keep `honk-industries/homebrew-tap` public. Only the owner, or a release
workflow explicitly approved by the owner, may write to the tap. Retain
standalone archives. Preserve repository visibility, `~/.config/skein`, and
`~/.local/state/skein`.

## Sources

Skein adapted these conventions from the sources below. The rules in this
repository replace the listed sources for work on Skein. Reading the sources is
not required.

| Source | Edition | Used for |
| --- | --- | --- |
| [style(9)](https://man.freebsd.org/cgi/man.cgi?query=style&sektion=9&manpath=FreeBSD+15.0-RELEASE) | FreeBSD 15.0, July 28, 2025 | Code, comments, and usage messages |
| [FreeBSD Developers' Handbook, chapter 5](https://docs.freebsd.org/en/books/developers-handbook/policies/) | June 18, 2026 | Files that need approval |
| [FreeBSD Documentation Project Primer, chapters 11 and 12](https://docs.freebsd.org/en/books/fdp-primer/writing-style/) | November 15, 2026 | Writing and manual pages |
| [style.mdoc(5)](https://man.freebsd.org/cgi/man.cgi?query=style.mdoc&sektion=5) | December 21, 2024 | Manual pages |
| [FreeBSD Committer's Guide, sections 8 and 10](https://docs.freebsd.org/en/articles/committers-guide/) | Read on December 30, 2026 | Review and commit messages |
| ISO/IEC Directives, Part 2 | Ninth edition, 2021 | Requirements and structure |
| ASD-STE100, Simplified Technical English | Issue 9, January 15, 2025 | Sentences and words |
| BCP 14: [RFC 2119](https://www.rfc-editor.org/rfc/rfc2119) and [RFC 8174](https://www.rfc-editor.org/rfc/rfc8174) | 1997 and 2017 | Requirement levels |
| [Semantic Versioning](https://semver.org/) | 2.0.0 | Releases |

Skein differs from its sources in these points.

- `rustfmt.toml` sets a line width of 100 characters and four spaces of
  indentation for Rust. style(9) prefers 80 characters and tabs.
- Skein expresses requirements with BCP 14 words. ISO/IEC uses "shall", and the
  Documentation Project advises against "should".
- Skein wraps paragraphs. The Documentation Project puts one sentence on each
  line.
- Skein has no limits on sentence length or paragraph length. ASD-STE100 does.
- Skein requires review for the changes named in its review rules. The
  Committer's Guide recommends it for all non-trivial changes.
