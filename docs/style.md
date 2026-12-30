# Skein contribution style

Skein adopts the FreeBSD conventions below for code, documentation, and
commits. Use idiomatic Rust when a C convention has no direct equivalent.
The repository's `rustfmt` configuration and Clippy checks govern Rust.
The same rules apply to people, agents, and generated material. Existing
wording and past commits do not establish exceptions.

## Repository and languages

Follow established Cargo and Unix conventions. Keep each directory responsible
for one kind of artifact, and give each responsibility one authoritative
implementation.

- Use Rust for shipped programs, libraries, and native tests. Keep the engine
  and CLI in `src/`, the terminal application in `app/`, and code used by both
  in `shared/`.
- Use POSIX `sh` for process orchestration and system utilities. Do not parse
  JSON, checksums, TOML, or archive metadata in shell.
- Use Python for development tooling only where its standard library provides a
  material advantage. Installed products must not require Python. Use another
  language only where the operating system interface justifies it.
- Put development tools in `scripts/`, Rust integration tests in `tests/`,
  generic test support in `tests/support/`, and shared fixture data and probes
  in `tests/fixtures/`. Treat `examples/` as Cargo test-fixture programs, not
  public examples.
- Keep experiments outside tracked source or in an ignored scratch area. Do not
  commit generated build output, release archives, logs, or temporary files.
  Commit a generated fixture or document only when it is a repository input.
- Avoid miscellaneous utility directories, duplicated helpers, compatibility
  wrappers, unnecessary nesting, and speculative abstractions.

## Code and comments

Follow [style(9)](https://man.freebsd.org/cgi/man.cgi?query=style&sektion=9&manpath=FreeBSD+15.0-RELEASE)
and the [FreeBSD Developers' Handbook policies](https://docs.freebsd.org/en/books/developers-handbook/policies/).

- Choose descriptive identifiers and conventional names. Prefer the standard
  library. Name intermediate values when they clarify a decision.
- Use iterators for simple filtering, transformation, and collection. Use a
  loop when iteration combines branching, mutation, and side effects. Handle
  errors explicitly and keep nesting shallow.
- Explain an invariant where a change could break it. Document ownership,
  safety, recovery, and tradeoffs when the implementation alone leaves a
  question open. Remove misleading or redundant comments. Keep useful rationale.
- Name tests for the behavior they verify. Give enough context in a failure
  message to distinguish the expected result from the observed result.

For example, `Acquire the lock` adds little beside a lock call.
`Check for duplicates under the lock because another writer may have
accepted the message` explains why the order matters.

## Tests and fixtures

- Put unit tests beside the code they test, integration tests in `tests/`, and
  acceptance tests in `scripts/` when a real PTY, archive, or release boundary
  is required.
- Use loopback mocks only. Tests must not contact real providers or spend money.
  Do not depend on debug-only simulation hooks in release acceptance tests.
- Keep generic temporary-directory, process, and loopback HTTP helpers in
  `tests/support/`. Keep protocol-specific mocks with their suite. Put shared
  fixture data and probes in `tests/fixtures/`.
- Name a test for the behavior it verifies. Cite the relevant `DESIGN.md` ID
  above each guarantee test. Do not add ignored tests.
- Test scaling when work depends on input size or collection cardinality.
  Prefer deterministic operation counts over wall-clock assertions.

## Technical prose

Follow the [FreeBSD Documentation Project writing style](https://docs.freebsd.org/en/books/fdp-primer/writing-style/).
Use established technical terms consistently. Use the serial comma in lists.
Name the actor, action, and state. Write complete sentences and wrap
paragraphs for source review.
Avoid invented terminology, literary constructions, and ambiguous references.

Apply these principles without claiming formal compliance.

- **ISO/IEC Directives, Part 2.** Separate requirements, recommendations, and
  explanations. State each requirement once and make it verifiable.
- **ASD-STE100, Issue 9.** Prefer short sentences, active voice, explicit
  subjects, and one topic per paragraph. Skein uses neither a restricted
  vocabulary nor fixed word counts.
- **IETF BCP 14.** Follow [RFC 2119](https://www.rfc-editor.org/rfc/rfc2119)
  and [RFC 8174](https://www.rfc-editor.org/rfc/rfc8174) in normative
  specifications, including the guarantees in [DESIGN.md](../DESIGN.md)
  and the [JSON interface](json.md). BCP 14 takes precedence over other
  drafting conventions for requirement levels.

State which parts of each specification are binding. Identify the BCP 14
keywords it uses and explain that only uppercase forms carry those meanings.
Use `MUST` and `MUST NOT` for absolute requirements and prohibitions.
Use `SHOULD` and `SHOULD NOT` when a justified exception is possible.
Use `MAY` for a permitted choice.

Use these keywords sparingly. Link to the authoritative requirement when
another document needs to refer to it. Use ordinary English in examples,
explanations, comments, manual pages, and historical notes unless quoting
a requirement.

Diagnostics identify the failed operation, give the cause when known, and
offer a corrective action when one exists. Preserve uncertainty about
outcomes and charges. Keep machine-readable fields independent of display text.

## Manual pages

Follow [style.mdoc(5)](https://man.freebsd.org/cgi/man.cgi?query=style.mdoc&sektion=5)
in [skein.1](../skein.1). Use semantic macros for commands, options,
arguments, and paths. Keep the synopsis, descriptions, and examples consistent
with the accepted command line. Describe defaults, side effects, and failure
conditions where users need them.

## Commits

Follow the [FreeBSD Committer's Guide](https://docs.freebsd.org/en/articles/committers-guide/).
Keep each commit focused on one behavior. Start the subject with the component
and an imperative verb. Explain the motivation in the body. Include relevant
tradeoffs, limitations, and measured results.

Include tests for a behavior in the same commit. Keep editorial, formatting,
and pure-move changes separate from behavior changes. Add or change a dependency
and `Cargo.lock` in the same commit. A commit must build and pass its affected
checks so that the history is bisectable. Inspect `git diff --cached` before
committing. Never commit credentials, personal information, private paths, raw
reviews, transcripts, handoff notes, or generated scratch output.
