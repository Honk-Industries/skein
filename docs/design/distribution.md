# Distribution

Apple Silicon macOS releases are published as standalone archives on GitHub Releases and through the public Homebrew tap `honk-industries/homebrew-tap`.

## Archives

A release is one archive, `skein-VERSION-SYSTEM-ARCH.tar.gz`, that contains `bin` and `share`. Unpacking it in `~/.local` installs or upgrades Skein, and deleting those files removes Skein. There is no installer and no service, and administrator rights are not needed. The archive contains nothing that belongs in the settings or thread directories. Its `share/doc/skein/README.md` is generated from `docs/installed.md` with documentation links pinned to the archive commit.

`scripts/release.py` builds the archive from a commit in a temporary directory and owns archive naming, SHA-256 parsing, required-file checks, formula data, and GitHub release metadata. `--twice` builds it in two directories and compares every byte. `scripts/publish.sh` orchestrates external commands and delegates release data to `release.py`. `scripts/test_archive.py` installs, uses, upgrades, and uninstalls the archive in a temporary home directory. Whether two different computers produce identical archives has not been tested.

Defects found while preparing the release process:

- An ordinary Rust build contained the path of the builder's home directory 124 times. The script replaces these paths and rejects an archive that still contains such a path.
- The first archive contained entries for directories. If `~/.local/bin` was a symbolic link, macOS `tar` replaced the symbolic link with a new directory. The archive now contains only files.
- The Bash completion could run a command. Bash expands completion words, and a project can contain a role named `$(command).md`. Names that are not valid role names are no longer listed.

The script reads the workspace version from `[workspace.package]` in `Cargo.toml` and requires every workspace manifest (`Cargo.toml`, `app/Cargo.toml`, and `shared/Cargo.toml`) to inherit that version through `version.workspace = true`. It refuses to build if any version tag on the commit differs from the workspace version. The script writes the version into the archived manual, so the archive build requires no other file change.

## Homebrew

Public Apple Silicon distribution uses the `honk-industries/homebrew-tap` repository. Install Skein from that tap with:

```sh
brew install honk-industries/tap/skein
```

`Cargo.toml` defines the single authoritative version in `[workspace.package]`, inherited through `version.workspace = true` in `Cargo.toml`, `app/Cargo.toml`, and `shared/Cargo.toml`. `scripts/release.py --bump X.Y.Z` updates `[workspace.package]` and `Cargo.lock` together. Skein follows [Semantic Versioning 2.0.0](https://semver.org/); [Releases](../releasing.md#versions) declares the public interface and the increment rules.

`scripts/publish.sh --build DIR` verifies the commit and leaves its archive and
`SHA256SUMS` in `DIR` without changing GitHub. `scripts/publish.sh --publish
DIR --notes TEXT` publishes only an archive that `--build` verified for the
same commit; it does not verify or build again. Both require a clean `main`
branch and record its commit. Verification runs `sh scripts/check.sh` (which
includes `mandoc -T lint skein.1`) in a fresh local clone, builds the archive
reproducibly with `scripts/release.py --twice`, and runs
`scripts/test_archive.py`. The script stops if verification fails or the
branch changes during verification. A release commit must be on `main`; later
commits on `main` do not affect that release, and publishing an older commit
does not move `main`.

With `--dry-run`, `scripts/publish.sh` performs verification and the two builds,
runs `scripts/test_archive.py`, and prints the generated formula without
modifying GitHub. In legacy publication mode (no `--dry-run`, `--build`, or
`--publish`), `scripts/publish.sh [--upgrade]` requires `--notes`, verifies
that the tap is public, verifies or creates the `vX.Y.Z` tag on `HEAD`,
publishes the GitHub release archive and `SHA256SUMS`, updates
`Formula/skein.rb`, and pushes the tap. With `--publish DIR`, the same remote
mutations publish the stored archive without verifying or building again. The
script refuses to replace a newer tap version with an older candidate. When
resuming an interrupted release, it verifies existing assets and SHA-256
checksums before reusing them. With `--upgrade`, it refreshes only
`honk-industries/tap` with `HOMEBREW_NO_AUTO_UPDATE=1`, then upgrades and
tests `honk-industries/tap/skein`. If `SKEIN_TAP_TOKEN` is set, it is used only
for commands that contact the tap repository.

The `release` workflow runs `--build` in a read-only job with no secrets, then
waits for the owner to approve the `release` environment before a separate
job runs `--publish` and verifies the installation. The workflow is a draft
until the owner creates the environment, tap token, and immutable-release
settings.

`scripts/release.py --formula ARCHIVE --github` and `--write-tap DIR ARCHIVE --github` remain available for manual formula generation. The formula installs the prebuilt Apple Silicon binaries (`skein` and `skein-app`), the manual page (`skein.1`), zsh and Bash completions, and third-party license texts without requiring Rust or Python.

`scripts/test_archive.py ARCHIVE` verifies installation, an upgrade while a worker thread is in flight, reinstallation, removal, symbolic-link preservation, and preservation of `~/.config/skein` and `~/.local/state/skein` in an isolated temporary home directory. `brew upgrade` deletes old binaries. After an upgrade, close open Skein windows and start them again. In-flight threads finish cleanly.

## Platforms

| System | Supported | Verified by |
|---|---|---|
| macOS on Apple Silicon | Everything | Automated core, application, login, and release tests |
| Linux, arm64 | Conversation support, thread following and stopping, and the application | Installing and using the archive on Debian 13 in a virtual machine |
| Linux, x86-64 | Expected to match Linux on arm64 | Built, never run |
| FreeBSD 15.2, arm64 | The same as Linux on arm64; further work is parked indefinitely | Built and tested in a virtual machine |
| macOS on Intel | Unknown | Not built |

[Security](security.md) explains why commands require macOS.

## Distribution channels

| Channel | Assessment |
|---|---|
| GitHub releases | Primary. Other channels refer to these archives |
| Homebrew tap | Published publicly in `honk-industries/homebrew-tap` for Apple Silicon macOS |
| `cargo install --git` | Works, but installs neither the manual nor `skein-app` |
| crates.io | Rejected. The name belongs to another package, and Skein is not a library |
| `curl … \| sh` | Rejected. It requires trust in a script that performs the work of one `tar` command |
| Self-update | Rejected. It would be the only part of Skein that contacts its developer |
| Packages for Linux distributions, containers | Rejected. A static binary does not need distribution packages or containers |

## Signing

The linker signs programs for Apple Silicon without an identity. This is sufficient for archives downloaded with `curl` or Homebrew. macOS blocks programs downloaded with a browser until the user allows them. A Developer ID and notarization would avoid this block and require a paid membership.

## Downgrades

There are no migrations. Skein rejects a thread that another version wrote in an unsupported format and does not modify it. The version that wrote the thread can still read it. Version 0.6.0 and earlier versions report such a thread as damaged.
