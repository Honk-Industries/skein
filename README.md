# Skein

A personal Unix agent runtime that keeps receipts.

*Skein: a length of yarn, or a flock of geese in flight. Built at Honk Industries, naturally.*

Skein lets you run language models against local directories inside an operating-system sandbox, from the shell or in a terminal UI. Commands are read-only by default. In your home directory, no files are exposed at all and you simply have a conversation. Every model request, command, and file change is recorded in an append-only, hash-chained journal.

![The greeting: nothing needs you, and a goose](art/screens/greeting.webp)

Skein is built around a few hard rules:

- Costs are reported by the provider, counted against a subscription, or marked `unknown`. Skein never turns a price-table estimate into a bill and never prints an unknown cost as `$0`.
- Nothing runs behind your back. There is no background daemon, no auto-generated thread title, and no silent switch to another model. Active turns finish on their own if you close the window; idle threads hold zero processes and burn zero CPU.
- Actions do not repeat by accident. Skein writes an intent record before running a request or command and writes the receipt afterwards. OpenRouter and local HTTP 429/503 errors retry only when the failed attempt could not have been billed. Lost or ambiguous outcomes stay `unknown` until you retry by hand.
- History stays verifiable. Each model request records its `request_sha256` and prompt version in the journal, so old requests remain byte-for-byte reproducible across Skein upgrades and host tool changes.
- Rules fail closed. If Skein cannot enforce a sandbox rule, route pin, or permission boundary, it refuses to run.

## Interface

Running `skein` with no arguments opens `skein-app`. Every workflow is available from the shell (`skein ask`, `skein list`, `skein show`, and so on), and inspection and listing commands (`add`, `cost`, `diff`, `fork`, `list`, `mcp`, `model`, `role`, `show`, `stats`, and `tools`) accept `-j` for versioned JSON output; see [`docs/json.md`](docs/json.md). `skein-app` never reads thread journals directly and never touches provider credentials; it drives `skein` through that JSON interface.

![A question, the command that was run, the answer with the lines it names, and the cost](art/screens/answer.webp)

Conversations print into ordinary terminal scrollback, so scrolling, searching, and copying work with your terminal's own bindings. Press `→` to inspect cited files, diffs, command output, or subagent results (`↑`/`↓` to pick, `Enter` to open, `←` to go back). Pager views use `j`, `k`, `/`, `n`, and `q`. Press `Ctrl-X` (or `/bg` and `/fg`) to park the open thread and return later to its exact draft, selection, and scroll position. Press `?` for searchable help.

Cited source files open at the referenced line. If the file changed or the line moved since the model read it, Skein says so instead of pointing at the wrong line:

![Source code, open at the line cited in the answer](art/screens/line.webp)

<details>
<summary>More screenshots: models, roles, subagents, thread list, live output, help, typos, narrow windows, the dogs</summary>

![Favorite models, recently used models, and models the role doesn't allow yet, with their prices](art/screens/model.webp)
![A role, with a description of what a change would allow, before it takes effect](art/screens/role.webp)
![Three subagents, the cost of each, and the answer based on their results](art/screens/helpers.webp)
![The thread list, with the state of each thread](art/screens/list.webp)
![An answer while it is being written](art/screens/working.webp)
![Help, starting with the keys for the current page](art/screens/help.webp)
![/modle: there is no such command, did you mean /model?](art/screens/meant.webp)
![The same answer in a narrow window](art/screens/narrow.webp)
![Frank and Wayne, the dogs](art/screens/dogs.webp)

</details>

*Screenshots show the real application driven by a scripted local model.*

## Platform support and limitations

Full command sandboxing and web access target **Apple Silicon macOS (`arm64`)**. Linux supports conversation-only roles (`view: null`). FreeBSD support is parked indefinitely.

Limitations:

- Sandboxed commands have no network access and cannot read your home directory as a whole, so builds or test suites that fetch dependencies will fail inside `exec`.
- Specialist delegation, web search services, and Claude subscription renewal or usage-limit edge cases have thorough offline test coverage and limited testing with live models.
- Check the answers. Skein guarantees an accurate record of what ran, not that the model's conclusion is right.

## Installation

On Apple Silicon macOS, install from the private Homebrew tap:

```sh
brew install honk-industries/tap/skein
```

To build and install from source with Rust:

```sh
cargo build --release --locked
install -m 755 target/release/skein target/release/skein-app chatgpt-login/skein-login ~/.local/bin/
install -d ~/.local/share/man/man1 && install -m 644 skein.1 ~/.local/share/man/man1/
install -m 644 _skein /opt/homebrew/share/zsh/site-functions/   # zsh completion
install -m 644 skein.bash /opt/homebrew/etc/bash_completion.d/  # bash completion
```

To build a reproducible standalone archive for a Mac without Rust:

```sh
python3 scripts/release.py out                              # builds from HEAD with SHA-256 checksum
python3 scripts/release.py --check out/skein-*.tar.gz       # tests install, active-work upgrade, reinstall, removal
tar -xzf out/skein-*.tar.gz --strip-components 1 -C ~/.local
```

Upgrading uses the same `tar` command (or `brew upgrade honk-industries/tap/skein`). If `~/.local/bin` is a symbolic link, macOS `tar` also needs `-P`. Close open `skein-app` windows after upgrading; running threads finish normally, though they cannot launch new subagents until your next message if the old binaries were deleted. Configuration lives in `~/.config/skein` and thread state in `~/.local/state/skein`; neither is touched by upgrades or uninstalls.

## Basic usage

Initialize configuration and sign in:

```sh
skein                 # opens the TUI and offers first-time setup
skein login chatgpt   # or claude, or openrouter
skein config          # validates routes and roles, confirms subscription settings
```

Ask about the current directory, add routes, inspect costs, or edit files:

```sh
skein ask -n timeouts "Where are timeouts handled?"
skein reply timeouts "And who calls that?"
skein add opus                  # add a subscription model
skein add google/gemini-helium  # inspect OpenRouter providers and prices
skein refresh --models          # refresh subscription model lists on demand
skein cost                      # provider-reported costs and unknown counts
skein stats                     # requests, tokens, cache hit rates, and spend by period

skein ask -r edit -n names "Rename step to stage in lib"
skein diff names                # unified diff for the last turn
skein undo names                # revert the turn if files were not changed externally
```

Other day-to-day workflows:

- **Detached and queued messages:** close the terminal while a turn runs, steer mid-turn with `skein reply`, queue a follow-up with `--later`, or interrupt with `Ctrl-C` / `skein stop`.
- **Images and context control:** attach PNG, JPEG, GIF, or WebP files with `-p` (or drag-and-drop into the TUI), and drop old command output on demand with `skein shorten` (`/omit-output`) without model-written summaries.
- **Conversations without files:** start `skein` in your home directory or pass `-r talk` anywhere. Enable web access on `talk` with `skein role -s web=on talk`, or fork a conversation into a project later with `skein fork -r look my-chat`.
- **Clarification pauses:** opt in with `skein role -s clarify=on ROLE` or `skein ask --clarify` so a model can pause with `ask_user` instead of guessing; answer in the TUI or with `skein answer`.
- **Model and role selection:** `/model` and `/role` in the TUI inspect and change routes and permissions. Any change that widens access or increases potential spend is summarized first and requires a second confirmation.

## Routes, roles, and subagents

Settings are plain files in `~/.config/skein`:

- A **route** (`routes/<name>.json`) pins one provider, model, service tier, and billing method. You can mix ChatGPT subscriptions, Claude subscriptions (via sandboxed Claude Code), local loopback servers, and pinned OpenRouter routes in the same thread; switching to a new recipient prints a notice before anything is sent.
- A **role** (`roles/<name>.json` and optional `<name>.md`) sets the prompt, file view, allowed routes, turn limits, and delegation policy.

Skein ships with seven built-in roles (`audit`, `debug`, `plan`, `research`, `review`, `talk`, and `test`) that inherit routes and permissions from your `look` role (`talk` drops file access). Repositories may include role prompts under `.skein/roles`, but **only your own roles grant permissions, routes, spending limits, or delegation authority**.

```sh
skein role review     # source, precedence, inheritance, routes, permissions, delegation status
skein role -e docs    # create or edit a personal role prompt
```

### Subagents and specialist delegation

By default, subagents inherit the lead thread's role. You can also define specialist roles with their own prompts, preferred models, reasoning effort, and limits, then explicitly allow a lead role to delegate to them:

```sh
# Define a fast read-only explorer specialist
skein role -r look \
  -s preferred_model=deepseek \
  -s effort=low \
  -s about="Fast repository exploration" \
  explore

# Allow specialists on a lead role and cap concurrency
skein role -s subagents=deepseek,helium,astra \
  -s delegate_roles=explore,review,test \
  -s concurrency=4 \
  edit

# Opt in to a project-defined specialist (automatically scoped to this project's canonical root)
skein role -s delegate_roles=explore,review,test,proj-arch \
  -s allow_project_roles=proj-arch \
  edit

# Optional: disable model-chosen delegation so only direct -w / /with invokes specialists
skein role -s auto_delegate=off edit
```

Dispatch subagents directly from the shell (or with `/with` in the TUI), overriding specialist role, route, or effort within policy:

```sh
skein ask -w deepseek -w claude "Is this lock needed?"
skein ask -w @review/astra/high:Check\ auth.rs "Review the auth changes"
skein ask -w @debug//high "Isolate why the retry test flakes"
skein list my-thread
skein reply my-thread/review "Which of these is user-triggerable?"
```

Delegation boundaries are enforced on every dispatch, continuation, and fork:

- Subagents receive the **intersection** of the lead's permissions, the specialist's restrictions, and your delegation policy. A specialist can narrow file access, routes, or limits, never widen them.
- `allow_project_roles` entries are pinned to canonical project roots (`"/canonical/project/path:role"`), so opting into `proj-arch` in one repository never authorizes a role with the same name in another.
- Existing threads and subagents keep their recorded role. Subagents cannot start further subagents.
- Lead and subagents share one wall-clock deadline, one request pool, and one spending threshold. Only a single subagent dispatched alone may edit files, and its changes roll into the lead's `skein diff` and `skein undo`.

### Web and search subagents

When a role enables `web` (or a configured search service), web subagents fetch public HTTPS pages pinned to public IP addresses (no cross-site redirects) or run searches with zero access to local files, piped input, role prompts, or images. Tasks that copy names, numbers, or phrases seen only in local files or command output are rejected and shown to you.

## Local tools, MCP servers, and custom tools

New threads with local file access store deterministic guidance for optional CLI utilities discovered on the host (inspect them with `skein tools`), covering bounded flags, Unix fallbacks, and offline sandbox restrictions without adding per-command model tools. Installing or removing tools on your machine never alters existing threads, replay hashes, or prompt caches. Adopt updated guidance explicitly with `-C DIR`, or disable it per role with `skein role -s tool_guidance=off ROLE`.

External local stdio MCP servers and custom executable tools are configured with `skein mcp` and `skein tools` (or `/mcp` and `/tools` in the TUI). Both live strictly under `~/.config/skein/{mcp,tools}`. Skein never auto-runs project `.mcp.json` files, requires explicit approval and user-role authorization, strips Skein credentials from the environment, and runs servers and tools inside Seatbelt with stripped Mach ports and full process-group and detached-child reaping.

## Security and privacy

- **Everything a command reads can be sent to the active route's provider.** Skein hides common secret filenames and their backups (`.env`, `.env.*`, `.envrc`, `.netrc`, `.npmrc`, `.pypirc`, `.pgpass`, `.git-credentials`, `.credentials.json`, `.cargo/credentials.toml`, `.git/config`, `.docker/config.json`, `*.pem`, `*.key`, `*.p12`, `*.pfx`, `id_rsa`, `id_dsa`, `id_ecdsa`, `id_ed25519`, plus `.ssh`, `.aws`, `.gnupg`, `.kube`, `.hermes`, and `Keychains`, while keeping `id_*.pub` readable). Filename matching is incomplete: secrets in arbitrary files such as `prod.env` or `secrets.json`, or anything committed to git history, remain readable inside the view.
- **Files and web pages are untrusted input.** On macOS, commands run under `sandbox-exec` (Seatbelt) with no network access, no access to `launchd` (Mach bootstrap, registered, and exception ports are stripped), write protection on `.git`, hook configs, and editor/agent config directories, and sandbox-marked teardown that reaps even `setsid()`-detached descendants. A writable role can still modify scripts or source files you execute later, so inspect `skein diff` before running changed code.
- **Claude subscriptions run through Claude Code.** Skein confines Claude Code's sandbox and tool surface and halts all Claude routes if extra usage is reported, but exact upstream handling and billing remain under Anthropic and Claude Code.
- **Metered thresholds are estimates, not hard caps.** Threads warn at `$1` and stop at `$5` by default. Set a spending limit on your provider API key if you need a hard cap.

## The desk

Gossamer, a goose, occasionally naps on an idle desk, and Frank and Wayne wander in if you step away long enough. Once settled they use zero CPU, and none of them touch your threads. Run `/goose` if you prefer a strictly bird-free terminal. Their portraits live in [`art/`](art).

## Reference

| Document | Contents |
|---|---|
| `man skein` ([`skein.1`](skein.1)) | Complete CLI, TUI, and configuration reference |
| [`docs/json.md`](docs/json.md) | Machine-readable `-j` JSON event and document contracts |
| [`DESIGN.md`](DESIGN.md) | Architecture and guarantees |
| [`docs/design/README.md`](docs/design/README.md) | Design rationale, measurements, and rejected alternatives |
| [`AGENTS.md`](AGENTS.md) | Engineering rules, writing standards, and verification commands |

Skein is mostly written by language models. Maintained by one person.

Apache-2.0.
