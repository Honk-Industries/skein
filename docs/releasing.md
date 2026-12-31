# Releases

This document defines version numbers and the release procedure.
[AGENTS.md](../AGENTS.md#releases) states when to read it, which activities need
the owner's approval, and which rules protect published releases. Imperative
sentences in this document are binding instructions, as they are in AGENTS.md.

## Versions

Versions follow Semantic Versioning 2.0.0. The public interface consists of the
following.

- The command line.
- The JSON documents in [docs/json.md](json.md).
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
- Use normal `X.Y.Z` versions with non-negative integers and no leading zeroes.
  The release script accepts only normal versions, not pre-release identifiers
  or build metadata.

## Packaging dry run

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

## Procedure

1. Run `python3 scripts/release.py --bump X.Y.Z` and commit `Cargo.toml` and
   `Cargo.lock`. All three packages inherit `[workspace.package].version`. The
   tag is `vX.Y.Z`.
2. Push the commit to `main` and start the workflow `release` with its full
   hash, the release notes, and `publish=true` for publication. Omit
   `publish=true` to verify and build without publishing. The workflow accepts
   only a commit on `main`. Later commits on `main` do not affect the release.
   The workflow verifies the commit, builds it twice, tests the archive, and
   stores it.
3. If the runner uses an older macOS version than the current one, run
   `sh scripts/check.sh` on the current version before the approval.
4. Wait for the approval that [AGENTS.md](../AGENTS.md#releases) requires for
   publication. The workflow then publishes the stored archive, updates the
   public tap, and tests an installation.
5. Upgrade the host installation only with the owner's approval. It refreshes
   only the tap, then runs `brew upgrade` and `brew test` with
   `HOMEBREW_NO_AUTO_UPDATE=1`.

Use `sh scripts/publish.sh --build DIR` to verify a commit and leave its
archive in `DIR`, and `sh scripts/publish.sh --publish DIR --notes TEXT` only
for an archive that `--build` verified for the same commit. The publish step
does not verify or build again. If the commit changes, restart verification.
Resume interrupted publication only if existing tags point to the same commit
and the published assets match the rebuilt archive and its SHA-256 checksum.
