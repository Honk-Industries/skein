# Distribution

No release has been published.

## Archives

A release is one archive, `skein-VERSION-SYSTEM-ARCH.tar.gz`, that contains `bin` and `share`. Unpacking it in `~/.local` installs or upgrades Skein, and deleting the same files removes it. There is no installer and no service, and administrator rights are not needed. The archive contains nothing that belongs in the directories for settings or threads.

`scripts/release.py` builds the archive from the last commit in a temporary directory. `--twice` builds it in two directories and compares every byte. `--check` installs, uses, upgrades and uninstalls it in a temporary home directory. Whether two different computers produce identical archives has not been tested.

Defects found while preparing this:

- An ordinary Rust build contained the path of the builder's home directory 124 times. The script replaces these paths and rejects an archive that still contains one.
- The first archive contained entries for directories. If `~/.local/bin` was a symbolic link, the `tar` program of macOS replaced it with a new directory. The archive now contains only files.
- The completion for bash could run a command. Bash expands completion words, and a project can contain a role named `$(command).md`. Names that are not valid role names are no longer listed.

The script refuses to build if the versions in the two `Cargo.toml` files or a version tag of the commit differ. It writes the version into the manual in the archive, so that no other file has to be changed for a release.

## Homebrew

Private Apple Silicon distribution uses the `honk-industries/homebrew-tap` repository, installed via:

```sh
brew install honk-industries/tap/skein
```

`scripts/release.py --bump X.Y.Z` updates `Cargo.toml`, `app/Cargo.toml`, `shared/Cargo.toml`, and `Cargo.lock` together. After committing the version bump, `scripts/release.py --publish --dry-run` verifies the gate, reproducible `--twice` build, isolated `--check` suite, and generated formula without touching GitHub; `scripts/release.py --publish [--upgrade]` tags `vX.Y.Z`, publishes the GitHub release archive and `SHA256SUMS`, verifies `honk-industries/homebrew-tap` is private, updates `Formula/skein.rb`, pushes the tap, and optionally upgrades and tests the local Homebrew install.

`scripts/release.py --formula ARCHIVE --github` and `--write-tap DIR ARCHIVE --github` remain available for manual formula generation. The formula installs the prebuilt Apple Silicon binaries (`skein`, `skein-app`, `skein-login`), manual page (`skein.1`), zsh and bash completions, and third-party license texts without requiring Rust.

`scripts/release.py --check ARCHIVE` verifies installation, upgrading while a worker thread is actively in flight, reinstallation, removal, symlink preservation, and preservation of `~/.config/skein` and `~/.local/state/skein` in an isolated temporary home directory. `brew upgrade` deletes old binaries, so open Skein windows should be closed and started again after an upgrade while in-flight threads finish cleanly.

## Platforms

| System | Supported | Verified by |
|---|---|---|
| macOS on Apple silicon | Everything | The full gate |
| Linux, arm64 | Conversation, following and stopping threads, the application | Installing and using the archive on Debian 13 in a virtual machine |
| Linux, x86-64 | Presumably the same | Built, never run |
| FreeBSD 15.2, arm64 | The same as on Linux. Further work is parked indefinitely | Built and tested in a virtual machine |
| macOS on Intel | Unknown | Not built |

[Security](security.md) explains why commands require macOS.

## Distribution channels

| Channel | Assessment |
|---|---|
| GitHub releases | First. Other channels refer to these archives |
| Homebrew tap | Suitable for macOS. The formula is prepared, but not published |
| `cargo install --git` | Works, but installs neither the manual nor `skein-login` |
| crates.io | Rejected. The name belongs to another package, and Skein is not a library |
| `curl … \| sh` | Rejected. It requires trust in a script that does the work of one `tar` command |
| Self-update | Rejected. It would be the only part of Skein that contacts its developer |
| Packages for Linux distributions, containers | Rejected. A static binary doesn't need them |

## Signing

The linker signs programs for Apple silicon without an identity. This is sufficient for archives downloaded with `curl` or Homebrew. macOS blocks programs downloaded with a browser until the user allows them. A Developer ID and notarization would avoid this and require a paid membership.

## Downgrades

There are no migrations. An older version reads all threads that it recognizes. A thread that contains newer record types is reported as damaged and is not modified, and the newer version can still read it.
