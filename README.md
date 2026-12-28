# Skein

A small agent runtime that tells you the truth about what it did.

*Skein: a length of thread, or a flock of geese in flight. From Honk Industries, naturally.*

Skein lets you ask a language model of your choice about the files in a directory. The model examines them with shell commands and answers. Those commands can't change anything unless you choose a role that allows it. In your home directory, Skein doesn't expose any files, and you simply have a conversation. Skein records each action before performing it, performs it once, records the result, and stops. When it doesn't know something, it says so.

![The greeting: nothing needs you, and a goose](art/screens/greeting.webp)

- **Costs are reported or unknown.** An estimate is never presented as a fact.
- **Nothing runs behind your back.** No generated titles and no silent switch to another model. When there is no work, there is no process.
- **Nothing happens twice by accident.** If a response is lost, the outcome is unknown, and Skein doesn't just try again and hope for the best.
- **If Skein can't enforce a rule, it refuses to proceed.**

## What it looks like

An answer, the command that was run for it, and the cost:

![A question, the command that was run, the answer with the lines it names, and the cost](art/screens/answer.webp)

Conversations are printed to your terminal, so you can scroll, search and copy them as usual. To take a closer look, press →, select a file or command output with ↑ and ↓, and open it with Enter. ← goes back. All pages support the usual pager keys: `j`, `k`, `/`, `n`, `q`.

Source files open at the cited line. If that line has moved or changed since, Skein says so:

![Source code, open at the line cited in the answer](art/screens/line.webp)

<details>
<summary>More: models, roles, subagents, the thread list, work in progress, help, a mistyped command, a narrow window, the dogs</summary>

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

The screenshots show the real application, with a script in place of the model.

## Status

Skein is at an early stage. It runs on macOS (arm64), as a command-line tool and as a terminal application. Subagents are new: with Claude as the lead and DeepSeek reading, two real questions about this repository were answered in about two minutes each, for one cent plus some of the Claude subscription's allowance. With other providers, subagents have only been tested with scripted models.

With Skein, you can:

- Ask, follow up, interrupt, change your mind. If you close the window, the work continues.
- Use a ChatGPT or Claude subscription, a model on your own computer, or metered models through OpenRouter, and switch between them within a thread.
- See what a thread cost and how much of the context it uses, and free up context. `/stats` shows requests, tokens, cache use and cost by period and model, as reported by the providers.
- Drag a screenshot into the window and ask about it.
- Let the model change files, review each change in place, and undo a whole turn.
- Let the model start subagents that work in parallel: small models to read a lot of material, or a more capable one for a second opinion. You can also start them yourself. You can see what each subagent does and costs, and open, stop or question any of them.
- Let subagents read public web pages, starting from an address you provide or found through a search service with which you have an account. These subagents have no access to your files, so there is little they could disclose. Cited pages open as they were retrieved, at the text that appears to match the quotation. Reading pages has been tested with a real model; search has only been tested with a simulated service.

Commands have no access to the network or to your home directory as a whole, so projects that need either can't be built or tested. Support for Claude subscriptions is new: renewing a sign-in, reaching the usage limit and encountering extra usage have not been observed in practice yet.

**Check the answers.** Skein is careful about recording what it did. It doesn't verify that the model is right.

## Installation

Commands and web access currently require macOS on Apple silicon. On Linux, Skein supports conversation only; FreeBSD support is parked indefinitely.

On Apple silicon macOS, install from the private Homebrew tap:

```sh
brew install honk-industries/tap/skein
```

To build from source with Rust:

```sh
cargo build --release --locked
install -m 755 target/release/skein target/release/skein-app chatgpt-login/skein-login ~/.local/bin/
install -d ~/.local/share/man/man1 && install -m 644 skein.1 ~/.local/share/man/man1/
install -m 644 _skein /opt/homebrew/share/zsh/site-functions/   # zsh completion; any directory in fpath works
install -m 644 skein.bash /opt/homebrew/etc/bash_completion.d/  # bash completion; or source skein.bash
```

To install Skein on a computer without Rust, build a standalone reproducible archive and unpack it there:

```sh
scripts/release.py out                              # built from the last commit, with a SHA-256 checksum
scripts/release.py --check out/skein-*.tar.gz       # tests install, active-work upgrade, reinstall and removal
tar -xzf out/skein-*.tar.gz --strip-components 1 -C ~/.local
```

The same `tar` command upgrades an existing installation. After an upgrade, close any open Skein windows and run `skein` again. Threads that are working finish, but can't start subagents until your next message if the old programs were deleted. If `~/.local/bin` is a symbolic link, the `tar` included with macOS also needs `-P`. To uninstall Skein, delete the installed files. Your settings and threads are stored separately, in `~/.config/skein` and `~/.local/state/skein`.

## Usage

Set up Skein and sign in:

```sh
skein                 # offers to create the settings on first use
skein login chatgpt   # or claude, or openrouter
skein config          # checks the configuration and asks for missing information
```

Then, in the directory you want to ask about:

```sh
skein ask "Where are timeouts handled?"
skein add opus                  # another model included in your subscription
skein add google/gemini-helium  # lists its providers at OpenRouter, with prices
skein refresh --models          # lists the current models of your subscriptions
```

To let the model change files, use the `edit` role:

```sh
skein ask -r edit -n names "Rename step to stage in lib"
skein diff names      # shows what the last turn changed
skein undo names      # restores the previous state, or explains why it can't
```

For a conversation without file access, start `skein` in your home directory or use the role `talk` anywhere. You can allow it to look things up on the web, which still doesn't give it access to files. To continue such a thread with access to a project, run `skein fork -r look NAME` in the project's directory.

```sh
skein role -s web=on talk
```

Skein also includes the built-in roles `audit`, `debug`, `plan`, `research`, `review`, `talk` and `test`, which inherit permissions from `look` (with `talk` removing file access). To define a reusable specialist role, add a Markdown and/or JSON file to `~/.config/skein/roles` or to `.skein/roles` in a project. Only your own settings determine which files a role can access, which providers receive them, which specialist roles a lead may delegate to, and how much can be spent.

```sh
skein role review     # shows source, precedence, inheritance, routes, permissions, and delegation eligibility
skein ask -r review "What is wrong with this change?"
skein role -e docs    # creates or edits your own role
```

To have parts of the work done in parallel, ask for subagents or allow a lead to choose from explicitly authorized specialist roles:

```sh
skein ask -n audit "Have a small model check each folder of src for unhandled errors. Then judge what they found."
skein list audit             # lists its subagents
skein reply audit/net "Which of these can a user cause?"
skein ask -w luna -w claude "Is this lock needed?"          # direct route selection; in the app, /with luna,claude
skein ask -w @review/astra/high:Check\ auth.rs "Review it"  # direct specialist role, route, and effort override
```

Example specialist delegation setup: define reusable specialists with preferred models and efforts, allow selected specialists on your lead role, cap concurrency, and explicitly opt in to a project role if desired:

```sh
skein role -r look -s preferred_model=deepseek -s effort=low -s about="Fast repository explorer" explore
skein role -s subagents=deepseek,helium,astra -s delegate_roles=explore,review,test -s concurrency=4 edit
skein role -s delegate_roles=explore,review,test,proj-arch -s allow_project_roles=proj-arch edit  # scoped to this project's canonical root
skein role -s auto_delegate=off edit   # disable automatic role selection; allow -w @ROLE only
```

Effective subagent permissions, routes, and limits are always enforced as the intersection of the lead's permissions, the specialist's restrictions, and your delegation policy. New threads with local file access also persist deterministic guidance for Skein's 14-tool local CLI catalog (`skein tools`) so models know bounded examples, fallbacks, and offline/headless sandbox restrictions without adding per-command tools or mutating existing threads when installed tools change (adopt updates explicitly with `-C DIR`, or disable per role with `skein role -s tool_guidance=off ROLE`).

So far, the best results have come from a capable model as the lead and an inexpensive one for reading:

```sh
skein add -n deepseek -r look deepseek/deepseek-v4.1-flash-1214@deepinfra/fp8:high
```

Capable models tend to choose subagents of their own kind, so specify which route subagents should use. With `web` enabled, subagents can also read public web pages:

```sh
skein role -s subagents=deepseek -s web=on look
```

```sh
skein ask "Have a subagent read https://sqlite.org/limits.html. How many columns can a table have?"
```

Running `skein` without arguments opens the application, where `?` shows help. `/model` searches the available models (with model accent colors from a centralized sRGB/Display P3 palette and truecolor/256-color/light-dark/`NO_COLOR` fallbacks), and `/role` shows and changes the permissions of a role. Changes that extend its access or could cost more are described before they take effect.

Press `Ctrl-X` (or run `/bg` and `/fg`) to send the current thread to the background and restore it later at its exact draft, selection, and reading position without breaking `Ctrl-B` paging or shell editing. Enable persistent interactive clarification with `skein role -s clarify=on ROLE` or `skein ask --clarify`, and answer paused questions in the application or with `skein answer`. Configure external local stdio MCP servers and custom executable tools with `skein mcp` and `skein tools` (or `/mcp` and `/tools` in the application); servers remain external, require explicit approval and user-role authorization, never auto-run project configs or receive credentials, and run inside Skein's sandbox and journaled bounds.

Settings are small files in `~/.config/skein`. A **route** defines how to reach a model and how it is billed. A **role** defines the prompt, which files can be read or changed, and which routes may receive them. The complete reference is in `man skein`, and the JSON documents written by `-j` are described in [docs/json.md](docs/json.md).

## Security and privacy

**Whatever the model reads is sent to the provider.** Files whose names usually indicate secrets are not accessible: `.env`, `.env.*`, `.envrc`, `.netrc`, `.npmrc`, `.pypirc`, `.pgpass`, `.git-credentials`, `.credentials.json`, `.cargo/credentials.toml`, `.git/config`, `.docker/config.json`, `*.pem`, `*.key`, `*.p12`, `*.pfx`, `id_rsa`, `id_dsa`, `id_ecdsa`, `id_ed25519`, and the directories `.ssh`, `.aws`, `.gnupg`, `.kube`, `.hermes` and `Keychains`. This includes copies with a recognizable name, such as `.env~`, `id_rsa.bak` or `server.key.old`, but not public keys (`id_*.pub`). The list is not complete: `prod.env` and `secrets.json`, for example, are accessible. A key in any other file can be sent, and so can one that was ever committed to the repository.

**Files can contain prompt injections.** Commands have no network access, which limits the consequences but doesn't eliminate them. Review the output of `skein diff` before running anything that a turn has changed.

**With a Claude subscription, Skein doesn't control everything.** It stops using the subscription once extra usage is reported. Exactly what is sent and what is ultimately billed depend on Claude Code and Anthropic.

**On metered routes,** a thread warns at $1 and stops at $5 by default, based on an estimate. Only a spending limit on the provider's API key is a real cap.

A goose may be asleep on your desk. `/goose` sends her away, and she stays away. Her portrait, and the dogs', are in [`art/`](art).

## More

[`DESIGN.md`](DESIGN.md) documents the rules and design decisions, [`docs/design`](docs/design/README.md) the reasons, evidence and rejected alternatives, and [`AGENTS.md`](AGENTS.md) the development process. Skein is mostly written by language models, supervised by one person.

Apache-2.0.
