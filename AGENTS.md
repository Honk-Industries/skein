# AGENTS.md

This document defines how people and language models develop Skein. It applies
to human and generated contributions alike. Existing wording and past commits do
not establish exceptions.

Imperative sentences in this document are binding instructions. They do not need
a keyword such as MUST to be binding. Examples add no requirements.

Read AGENTS.md completely. Use bounded reads with explicit offsets and limits,
continue until the entire file has been read, and verify that no portion was
omitted.

Skein is a personal Unix application. Assume one user, one machine, and a
functioning operating system.

| Document | Contents |
| --- | --- |
| [DESIGN.md](DESIGN.md) | Terms, guarantees, architecture, and goals |
| [skein.1](skein.1) | User interface and command-line interface |
| [docs/json.md](docs/json.md) | Machine-readable interfaces |
| [docs/writing.md](docs/writing.md) | Wording of requirements, and manual page conventions |
| [docs/releasing.md](docs/releasing.md) | Version numbers, the packaging dry run, and the release procedure |
| [docs/installed.md](docs/installed.md) | README included in release archives; describes an installed release |
| [docs/design/](docs/design/README.md) | Design history and rationale; not normative |

The guarantees in DESIGN.md are binding. Its architecture describes preferences.
The instructions in docs/writing.md and docs/releasing.md are as binding as the
instructions in this document.

Read the listed text before you start one of these activities.

| Activity | Required reading |
| --- | --- |
| Change behavior | [DESIGN.md](DESIGN.md) |
| Edit `skein.1` | [Manual pages](docs/writing.md#manual-pages) |
| Add or reword a requirement in a normative specification, such as DESIGN.md or docs/json.md, or a rule in this document, docs/writing.md, or docs/releasing.md | [Requirements](docs/writing.md#requirements) |
| Change packaging, the formula, or workspace manifests | [Packaging dry run](docs/releasing.md#packaging-dry-run) |
| Change a version, start the release workflow, build, publish, or resume a release, create a release tag, update the public tap, or upgrade the host installation | [docs/releasing.md](docs/releasing.md) |
| Edit docs/writing.md or docs/releasing.md | The complete document that you edit |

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
document, docs/writing.md, or docs/releasing.md.

## Workflow

1. Create a separate Git worktree for each independent task. Separate worktrees
   keep concurrent sessions from editing the same uncommitted files. Create it
   in `.worktrees/` by default. If your harness manages worktrees, you can use
   the location that it chooses.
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
   do not rebase or amend a reviewed commit, so that the reviewed commits stay
   unchanged. Commit corrections to the task branch. Follow the rules for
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

A human or a model approved for this task can review the changes. Choose a
reviewer who is independent of the authors. Have the reviewer examine the
accumulated diff since the last relevant review. A review is complete when the
reviewer states a result. Lack of a response is not a result. A stated result
completes the review; it is not an approval.

Resolve material findings. The author rechecks fixes. Obtain independent
re-review of each substantive correction. Limit the re-review to the correction
and the requirements that it affects. Verify a purely mechanical correction, but
do not repeat the review for it, whether the reviewer was a human or a model.
Report remaining limitations.

## Engineering

- Preserve security and accounting accuracy.
- Before version 1.0.0, you can make incompatible changes, including changes to
  the format of stored threads. Remove obsolete compatibility and conversion
  code in the same change. Handle data in an unsupported format as
  [JRN-09](DESIGN.md#journal-and-persistent-data) requires.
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

Never compromise correctness, security, durability, consent, or accounting
guarantees to improve performance.

Do not give an unbounded workload quadratic or worse complexity without a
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
  complexity. Never let a cache become a second authoritative source of data.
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
- `docs/` contains the machine contracts, the task-specific development
  instructions (`writing.md` and `releasing.md`), the README included in release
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
  Do not make installed products require Python.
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
- Use loopback mocks only. Never contact a real provider or spend money in a
  test.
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
| Packaging, formula, or workspace manifests | Also run `python3 scripts/check_deps.py` and the [packaging dry run](docs/releasing.md#packaging-dry-run), `sh scripts/publish.sh --dry-run`, on committed changes |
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

The header of each script describes how to use it. Exit statuses follow the
rules under [Implementation](#implementation).

| Script | Purpose |
| --- | --- |
| `scripts/check.sh` | Runs the complete mandatory verification sequence. Requires `python3`, `mandoc`, and `tmux`. |
| `scripts/check_deps.py` | Audits dependencies, their sources, and their licenses. |
| `scripts/check_language.py` | Lists comments and test names worth rereading. |
| `scripts/measure.sh` | Measures idle use, memory, typing overhead, and startup. Not part of `check.sh`. |
| `scripts/publish.sh` | Runs the publication steps in order. |
| `scripts/release.py` | Owns version checks, archives, checksums, formula data, and release metadata. |
| `scripts/test_archive.py` | Tests a release archive in isolation. |
| `scripts/test_terminal.py` | Tests both binaries in a real terminal. Requires `tmux`. |

Findings of `scripts/check_language.py` are advisory and do not fail
verification. If you run it and it cannot complete, treat that as a verification
failure.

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

The rules for sentences, words, and structure apply to technical documentation,
comments, and commit messages. They set neither a restricted vocabulary nor
fixed word counts. Commit-specific conventions take precedence over general
prose conventions in commit messages.

Preserve qualifications and uncertainty in all text, in particular about
outcomes and charges. Preserve intentional humor and the voices of Gossamer,
Frank, and Wayne in all text. Avoid personification elsewhere.

Interface text, such as labels and prompts, is not technical documentation,
comments, or commit messages for the general rules in this section. It can use
contractions, humor, and sentence fragments. The rules against slang, invented
terminology, and ambiguous references still apply to interface text.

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

### Messages, prompts, and structured data

- A diagnostic identifies the failed operation, gives the cause when known, and
  offers a corrective action when one exists.
- Use structured data for machine interfaces. Keep machine-readable fields
  independent of display text.
- Review model-facing prompt changes separately.

## Commit messages

Commit messages explain what changed and why.

- Keep each commit focused on one behavior. Include tests for a behavior in the
  same commit.
- Keep editorial, formatting, and pure-move changes separate from behavior
  changes.
- Add or change a dependency and `Cargo.lock` in the same commit.
- Make sure that each commit builds and passes its affected checks, so that the
  history is bisectable.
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

[docs/releasing.md](docs/releasing.md) defines version numbers and the release
procedure. [Authorization](#authorization) lists the release activities that
need the owner's approval.

- Never modify a released version. Any change after publication requires a new
  version.
- **Publication requires owner approval.** The owner inspects the commit, the
  checksum, and the formula, and approves the environment `release`.
- Keep `honk-industries/homebrew-tap` public. Do not write to the tap unless you
  are the owner or a release workflow that the owner explicitly approved.
- Retain standalone archives.
- Preserve repository visibility, `~/.config/skein`, and
  `~/.local/state/skein`.
