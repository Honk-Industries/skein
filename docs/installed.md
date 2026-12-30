# Skein

A Unix agent runtime for software engineering and research.

This archive contains the installed programs and documentation:

- `bin/skein` — engine and command-line interface.
- `bin/skein-app` — terminal application.
- `share/man/man1/skein.1` — manual page; read it with `man skein`.
- `share/zsh/site-functions/_skein` — zsh completion.
- `share/bash-completion/completions/skein` — Bash completion.
- `LICENSE` and `THIRD-PARTY` — license texts.
- `COMMIT` — the commit from which the archive was built.

Run `skein -V` to print the installed version. Settings are stored in
`~/.config/skein` and thread state in `~/.local/state/skein`. Upgrades and
removal do not touch either directory. The installed programs require neither
Rust nor Python.

Documentation for the commit in this archive:

- Repository: <https://github.com/Honk-Industries/skein/tree/@COMMIT@>
- Manual: <https://github.com/Honk-Industries/skein/blob/@COMMIT@/skein.1>
- Guarantees and architecture: <https://github.com/Honk-Industries/skein/blob/@COMMIT@/DESIGN.md>
- Design documentation: <https://github.com/Honk-Industries/skein/tree/@COMMIT@/docs>
- Releases and checksums: <https://github.com/Honk-Industries/skein/releases>

Skein is built at Honk Industries and licensed under Apache-2.0.
