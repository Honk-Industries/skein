# Distribution

Apple silicon macOS releases are published as standalone archives on GitHub Releases and through the private Homebrew tap `honk-industries/homebrew-tap`.

## Archives

A release is one archive, `skein-VERSION-SYSTEM-ARCH.tar.gz`, that contains `bin` and `share`. Unpacking it in `~/.local` installs or upgrades Skein, and deleting the same files removes it. There is no installer and no service, and administrator rights are not needed. The archive contains nothing that belongs in the directories for settings or threads.

`scripts/release.py` builds the archive from the last commit in a temporary directory. `--twice` builds it in two directories and compares every byte. `--check` installs, uses, upgrades and uninstalls it in a temporary home directory. Whether two different computers produce identical archives has not been tested.

Defects found while preparing this:

- An ordinary Rust build contained the path of the builder's home directory 124 times. The script replaces these paths and rejects an archive that still contains one.
- The first archive contained entries for directories. If `~/.local/bin` was a symbolic link, the `tar` program of macOS replaced it with a new directory. The archive now contains only files.
- The completion for bash could run a command. Bash expands completion words, and a project can contain a role named `$(command).md`. Names that are not valid role names are no longer listed.

The script reads the workspace version from `[workspace.package]` in `Cargo.toml`, requires every workspace manifest (`Cargo.toml`, `app/Cargo.toml`, `shared/Cargo.toml`) to inherit it via `version.workspace = true`, and refuses to build if any version tag on the commit differs. It writes the version into the manual in the archive, so that no other file has to be changed for a release.

## Homebrew

Private Apple Silicon distribution uses the `honk-industries/homebrew-tap` repository, installed via:

```sh
brew install honk-industries/tap/skein
```

`Cargo.toml` defines the single authoritative version in `[workspace.package]`, inherited via `version.workspace = true` in `Cargo.toml`, `app/Cargo.toml`, and `shared/Cargo.toml`. `scripts/release.py --bump X.Y.Z` updates `[workspace.package]` and `Cargo.lock` together. After committing the version bump, `scripts/release.py --publish` requires release verification without mandating `scripts/check.py`: pass `--verify-cmd CMD` to run a chosen verification command, `--verified EVIDENCE` to reuse valid verification evidence or an alternative release procedure, or omit both to run `mandoc -T lint skein.1` and `scripts/check.py` by default. With `--dry-run`, `--publish` verifies the release, builds reproducibly (`--twice`), runs the isolated `--check` suite, and prints the generated formula without touching GitHub. Without `--dry-run`, `--publish [--upgrade]` additionally verifies tap privacy, verifies or creates the `vX.Y.Z` tag on `HEAD`, publishes the GitHub release archive and `SHA256SUMS` (or verifies existing assets and SHA-256 checksums before reusing them when resuming an interrupted release), updates `Formula/skein.rb`, pushes the tap, and with `--upgrade` refreshes only `honk-industries/tap` with `HOMEBREW_NO_AUTO_UPDATE=1` before upgrading and testing `honk-industries/tap/skein`.

`scripts/release.py --formula ARCHIVE --github` and `--write-tap DIR ARCHIVE --github` remain available for manual formula generation. The formula installs the prebuilt Apple Silicon binaries (`skein`, `skein-app`, `skein-login`), manual page (`skein.1`), zsh and bash completions, and third-party license texts without requiring Rust.

`scripts/release.py --check ARCHIVE` verifies installation, upgrading while a worker thread is actively in flight, reinstallation, removal, symlink preservation, and preservation of `~/.config/skein` and `~/.local/state/skein` in an isolated temporary home directory. `brew upgrade` deletes old binaries, so open Skein windows should be closed and started again after an upgrade while in-flight threads finish cleanly.

## Platforms

| System | Supported | Verified by |
|---|---|---|
| macOS on Apple silicon | Everything | Automated core, application, login, and release tests |
| Linux, arm64 | Conversation, following and stopping threads, the application | Installing and using the archive on Debian 13 in a virtual machine |
| Linux, x86-64 | Presumably the same | Built, never run |
| FreeBSD 15.2, arm64 | The same as on Linux. Further work is parked indefinitely | Built and tested in a virtual machine |
| macOS on Intel | Unknown | Not built |

[Security](security.md) explains why commands require macOS.

## Distribution channels

| Channel | Assessment |
|---|---|
| GitHub releases | First. Other channels refer to these archives |
| Homebrew tap | Published privately in `honk-industries/homebrew-tap` for Apple silicon macOS |
| `cargo install --git` | Works, but installs neither the manual nor `skein-login` |
| crates.io | Rejected. The name belongs to another package, and Skein is not a library |
| `curl … \| sh` | Rejected. It requires trust in a script that does the work of one `tar` command |
| Self-update | Rejected. It would be the only part of Skein that contacts its developer |
| Packages for Linux distributions, containers | Rejected. A static binary doesn't need them |

## Signing

The linker signs programs for Apple silicon without an identity. This is sufficient for archives downloaded with `curl` or Homebrew. macOS blocks programs downloaded with a browser until the user allows them. A Developer ID and notarization would avoid this and require a paid membership.

## Downgrades

There are no migrations. An older version reads all threads that it recognizes. A thread that contains newer record types is reported as damaged and is not modified, and the newer version can still read it.
