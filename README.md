# Skein

A Unix agent runtime for software engineering and research.

Skein runs language models from the shell or a terminal application. Commands run inside an operating-system sandbox, with read-only access by default and no network access.

Skein keeps receipts. Every request, command, and file change is recorded in an append-only, hash-chained journal. Costs come from provider reports. Unknown charges stay unknown. Interrupted actions are never silently repeated.

Skein is a length of yarn, or a flock of geese in flight. Built at Honk Industries, naturally.

![A question, the command that was run, the answer with the files and lines it cites, and the provider-reported cost](art/screens/answer.webp)

*Screenshot from the real application driven by a scripted local model.*

## Install and quick start

On Apple Silicon macOS, install with Homebrew:

```sh
brew install honk-industries/tap/skein
```

Releases are also published as standalone archives for Apple Silicon macOS (`arm64`). Download the latest `skein-VERSION-macos-arm64.tar.gz` and `SHA256SUMS` from [Releases](https://github.com/Honk-Industries/skein/releases), verify the archive, and unpack it into `~/.local`:

```sh
shasum -a 256 -c SHA256SUMS
mkdir -p ~/.local
tar -xzf skein-*-macos-arm64.tar.gz --strip-components 1 -C ~/.local
```

The archive contains `skein`, `skein-app`, `skein(1)`, shell completions, license texts, and an installed README. It requires neither Rust nor Python. Settings live in `~/.config/skein` and thread state in `~/.local/state/skein`; upgrades and removal do not touch either directory.

To build from source, clone the repository and run:

```sh
cargo build --release --locked
mkdir -p ~/.local/bin
install -m 755 target/release/skein target/release/skein-app ~/.local/bin/
install -d ~/.local/share/man/man1
install -m 644 skein.1 ~/.local/share/man/man1/
```

Rust is required to build. Add `~/.local/share/man` to `MANPATH` if your system does not search it. Shell completions are in `_skein` for zsh and `skein.bash` for Bash. Archive construction and verification are documented in [`docs/design/distribution.md`](docs/design/distribution.md).

Sign in to a provider, create the initial roles, and check route readiness:

```sh
skein login chatgpt   # or: claude, or openrouter
skein login parallel  # optional: Parallel web search
skein config          # creates the look and edit roles; confirms subscription settings
skein                 # opens the terminal application
```

From a project directory, ask about the current directory, continue the thread, and inspect usage:

```sh
cd ~/src/project
skein ask -n timeouts "Where are timeouts handled?"
skein reply timeouts "And who calls that?"
skein show timeouts
skein cost
skein stats
```

Use a role that can change files, inspect the diff, and undo the turn:

```sh
skein ask -r edit -n names "Rename step to stage in lib"
skein diff names
skein undo names
```

`edit` is created by `skein config`. Routes can use ChatGPT subscriptions, Claude subscriptions through Claude Code, OpenRouter, or local loopback servers. `skein add MODEL` lists OpenRouter providers and prices without using the API key; `skein refresh` updates route metadata. Web search uses Parallel and is a separate permission from web page retrieval. Other day-to-day operations include detached work and queued messages (`-d`, `--later`, `skein reply`, `skein stop`), reversible archiving (`skein put-away`), image attachments (`-p`), context shortening (`skein shorten` or `/omit-output`), clarification pauses (`--clarify`, `skein answer`), and explicit subagents (`-w`). See [`skein.1`](skein.1) for the complete command and key reference.

## Architecture

Skein has two programs. `skein` is the engine and command-line interface: it holds provider credentials, runs sandboxed commands, and writes each thread's journal. `skein-app` is the terminal application; it never opens journals or reads credentials and consumes a versioned JSON event stream.

A thread is a directory containing an append-only, hash-chained journal. Skein records an intent before an action and a receipt afterwards. There is no database, daemon, or scheduler; a detached turn runs in a fresh `skein --worker` process, and an idle thread has no worker process. Roles define prompts, file views, permitted routes, limits, and delegation; project roles can narrow access but cannot grant it. Subagents are separate threads with separate processes; web and search subagents have no access to local files, piped input, role prompts, or images. See [`DESIGN.md`](DESIGN.md) and [`docs/design/architecture.md`](docs/design/architecture.md) for the full design, and [`docs/design/performance.md`](docs/design/performance.md) for measurements.

## Guarantees

- **Costs come from provider reports.** Each request is classified as provider-reported, zero with a documented reason, unmetered subscription usage, or `unknown`. Skein never turns a price-table estimate into a bill and never prints an unknown cost as `$0`. Threads warn at `$1` and stop at `$5` by default; these thresholds are estimates, not hard caps. Set a spending limit on your provider API key if you need a hard cap.
- **Nothing runs behind your back.** There is no background daemon, no model-generated thread title, and no silent switch to another model or provider. Active turns finish when the window closes.
- **Interrupted actions are not repeated automatically.** Skein retries an eligible OpenRouter HTTP 503 response up to three times after verifying zero cost; other failures require a manual retry.
- **History stays verifiable.** Each model request records `request_sha256` and a prompt version, and each thread keeps its tool guidance, so recorded hashes remain verifiable when host tools change. Before version 1.0, an upgrade can change the stored format. Skein then rejects older threads with a clear message and leaves their files unchanged.
- **Rules fail closed.** Skein refuses to run when it cannot enforce a sandbox rule, route pin, or permission boundary.
- **Permissions are explicit.** Only your own roles grant access. A thread keeps its recorded role, a new provider is named before it receives the thread, and permission increases require confirmation. Subagents cannot widen their lead's access.
- **MCP servers and custom tools** are local stdio processes configured under `~/.config/skein/{mcp,tools}`, with project configuration ignored; they require explicit approval and role authorization, run without Skein credentials in a zero-network Seatbelt sandbox, and are unavailable on other platforms.

## Limitations

Full command sandboxing, web access, MCP servers, custom tools, and Claude Code require macOS on Apple Silicon. Linux arm64 supports conversation, thread management, and the terminal application; Linux x86-64 is built but not run; FreeBSD 15.2 arm64 has the same conversation-only support and further work is parked indefinitely; macOS Intel is not built.

- Sandboxed commands have no network access and cannot read your home directory as a whole, so builds or test suites that fetch dependencies fail during command execution.
- Everything a command reads can be sent to the active route's provider. Filename-based secret hiding is incomplete: secrets in arbitrary files such as `prod.env` or `Copy of id_rsa`, or anything committed to Git history, remain readable inside the view, and some harmless names such as `id_rsa_test.go` are hidden. See [`docs/design/security.md`](docs/design/security.md) and the caveats in [`skein.1`](skein.1).
- Files and web pages are untrusted input; Skein does not try to detect prompt injection. A writable role can change scripts or source files that you execute later, so inspect `skein diff` before running changed code.
- File changes are undoable only when Skein recorded the prior contents; files ignored by Git and files larger than 64 MB are not restored, and undo refuses to touch a file changed outside Skein.
- Specialist delegation and web search have offline test coverage and limited live use. Claude subscription renewal, usage limits, and extra-usage reporting have offline tests but have not been observed with a live subscription.
- The copied-text check for web and search tasks is lexical and can miss common words, paraphrases, and deliberately split text.
- Check the answers. Skein guarantees an accurate record of what ran, not that the model's conclusion is right.

## Documentation

- [`skein.1`](skein.1) — manual page: command line, terminal application, roles, routes, settings, MCP, and caveats. Installed as `skein(1)`.
- [`DESIGN.md`](DESIGN.md) — normative guarantees, terminology, architecture, and goals.
- [`docs/design/README.md`](docs/design/README.md) — design rationale, security, providers, costs, interface, evaluation, distribution, and performance.
- [`docs/json.md`](docs/json.md) — versioned `-j` documents and error codes.
- [`AGENTS.md`](AGENTS.md) — engineering rules, writing standards, verification commands, and authorization.
- [`docs/writing.md`](docs/writing.md) — wording of requirements, and manual page conventions.
- [`docs/releasing.md`](docs/releasing.md) — version numbers and the release procedure.
- [`app/README.md`](app/README.md) — terminal application layout, tests, and known limitations.

## Development

Skein is mostly written by language models and maintained by one person at [Honk Industries](https://github.com/Honk-Industries). Contributions are welcome; read [`AGENTS.md`](AGENTS.md) first. It defines authorization boundaries, engineering requirements, writing conventions, verification commands, and commit rules. Do not include credentials, private data, raw reviews, transcripts, or generated scratch output in the repository.

Build with Rust. The complete verification suite is:

```sh
sh scripts/check.sh
```

It requires `python3`, `mandoc`, and `tmux`. Tests use loopback mocks only and never contact real providers or spend money. For the terminal application, `cargo test --offline --locked -p skein-app` runs unit and headless tests; `python3 -B -W ignore -m unittest scripts/test_terminal.py` runs real-PTY integration tests. [`docs/design/distribution.md`](docs/design/distribution.md) documents reproducible archive builds and release verification.

## The desk

The interface is plain by default. Run `skein --pets`, or `/pets` to make the choice permanent, and Gossamer, a goose, occasionally naps on an idle desk while Frank and Wayne wander in. Once settled they use no CPU, and they do not touch your threads. Their portraits and sprite strips are in [`art/`](art).

![With --pets, Frank and Wayne asleep beside Gossamer on an idle desk](art/screens/dogs.webp)

---

Skein is built at [Honk Industries](https://github.com/Honk-Industries). Licensed under [Apache-2.0](LICENSE).
