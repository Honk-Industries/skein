# Skein design

This document defines Skein's rules, design decisions and goals. When a decision changes, update this document and explain the reason in the commit message. Usage is documented in `skein.1`. The reasons, evidence and rejected alternatives are described in [`docs/design`](docs/design/README.md). The history behind earlier decisions is in the commit log and under the tag `docs-archive-2026-12`.

## Overview

Skein is an agent runtime that can be left to work unattended. It sends one user's questions to a language model of their choice, lets the model run commands within the access the user has granted, and records what was attempted, what happened and what it cost. It is a personal Unix application: it assumes one user, one computer and a functioning operating system.

Correct results are a requirement and are never traded for anything else. Beyond that, Skein is meant to be judged by three measures: correct work per dollar, per joule and per second. They are never combined into a single score. No comparison on real tasks has been run yet, so Skein makes no claims about any of them.

### Terms

- **Thread:** a conversation, including its commands, changes and costs.
- **Turn:** one message from the user and all the work that follows, up to the answer.
- **Journal:** the append-only record of a thread. It is the only authority on what happened and what it cost.
- **Engine:** the process that works on a thread. It reads the journal to determine the next step.
- **View:** the directories that commands can access, enforced by the operating system.
- **Route:** a pinned configuration for reaching one model: provider, model, service tier and billing.
- **Role:** a purpose, a prompt, permissions, limits, and the routes that may receive the data.
- **Helper:** a thread started by another thread, its **lead**, to do part of the work.

Skein is not an assistant platform, a chat gateway, a plugin marketplace or a resident service.

## Rules

The key words "MUST", "MUST NOT" and "MAY" in this section are to be interpreted as described in BCP 14 ([RFC 2119](https://www.rfc-editor.org/rfc/rfc2119), [RFC 8174](https://www.rfc-editor.org/rfc/rfc8174)) when, and only when, they appear in all capitals.

The tests listed in each section enforce its rules. Anything that isn't enforced by a test is a goal, not a rule. Statements without a key word explain a rule or describe a limitation.

### Requests

`tests/route.rs`, `tests/ask.rs`, `tests/attended.rs`, `tests/subscription.rs`, `tests/b3_b5_invariants.rs`

- Each step MUST send exactly one request to a model, except for the retries defined in the next rule. Skein MUST NOT make any other call to a model. Requests to a model MUST NOT follow redirects or use a proxy.
- A request to OpenRouter or a local model is retryable if the provider reports that it is busy (HTTP 429 or 503). Skein MUST retry it, after a delay, until an attempt has any other outcome, three retries have been made, or one of these exclusions applies:
  - The failed attempt may have been billed.
  - The provider rules out a retry, or asks for a delay that is longer than 60 seconds or that Skein can't interpret.
  - The limits of the turn don't allow another attempt.
  - The user stops the thread.

  The exclusions MUST be evaluated again after each attempt, and each attempt MUST be recorded as a separate request. In every other case, including a lost response, Skein MUST NOT repeat a request automatically.
- A response from a different model or provider than the route specifies MUST be rejected. Its cost MUST still be recorded.
- Unknown settings, unsupported options, unavailable sandboxing and unsupported effort levels MUST be rejected before anything is sent. Skein MUST NOT silently substitute something else.
- A role MUST use only the routes it names. Before a thread is sent to a provider that hasn't received it before, Skein MUST name that provider.
- A request submitted twice by accident MUST be counted once.

### Costs

`tests/ask.rs`, `tests/edit.rs`, `tests/add.rs`, `tests/b3_b5_invariants.rs`

- A cost MUST be one of four things: the amount the provider reported, zero for a stated reason, "not metered" for a subscription, or unknown. An unknown cost MUST NOT be shown as zero, and a cost MUST NOT be calculated from a price list.
- A thread on a metered route MUST warn at $1 and stop at $5 unless its role sets other thresholds. The thresholds are checked against an estimate, so Skein MUST NOT describe them as a cap. Only a limit on the provider's API key is a cap.
- Settled costs, unknown costs and subscription usage MUST NOT be added together. A request copied by a fork MUST be counted once.
- Context usage, cached tokens and the amount charged MUST be reported as separate figures.

### The journal

`tests/journal_v2.rs`, `tests/b3_b5_invariants.rs`, `tests/ask.rs`, `tests/view.rs`

- Skein MUST record each action before performing it, and its result afterwards. If the result is missing, the outcome is unknown, and Skein MUST NOT repeat the action automatically.
- A thread MUST NOT have more than one writing process at a time. If Skein is killed at any point, completed records MUST NOT be lost, and records MUST NOT be invented. Skein makes no guarantee about power loss.
- Within one home directory, Skein MUST refuse to continue an outdated or duplicate copy of a thread; `skein fork` creates one that can continue. Viewing threads MUST NOT send anything to a model or change anything, with one exception: `diff` completes the record of a command that was killed.
- Skein MUST NOT omit anything from a request unless the user asks for it. Helpers are the exception, because no user is present to free up context for them. In both cases, Skein MUST NOT omit anything other than images and command output. They MUST remain in the thread, and the model MUST be told that they were omitted. Skein MUST NOT replace the history with a model-written summary.
- Resource usage of commands MUST be recorded as reported by the operating system. Unavailable figures MUST be shown as unavailable, not as zero, and Skein MUST NOT derive an energy figure from them.
- The user's messages, piped input and images MUST be recorded as distinct kinds of content. An image MUST be sent only if the user names it.

### Commands and changes

`tests/view.rs`, `tests/edit.rs`, `tests/desk.rs`

- A command MUST be able to read the directories in its view and the system's programs, and MUST NOT be able to read the user's other files. It MUST be able to write to a temporary directory and, if the role allows it, to the view's writable directories, and MUST NOT be able to write anywhere else. The protected files in the next rule are excluded. It MUST NOT have network access.
- Files that other programs execute or trust automatically MUST stay protected even in a writable directory: `.git`, and the configuration of hooks, editors and agents.
- The changes a command made MUST be recorded before its result. Undo MUST apply to a turn as a whole, and MUST NOT change anything if one of its files has been modified since. If a file can't be restored, undo MUST name it. Threads that write to the same directory MUST take turns.
- All processes started by a command MUST end with it, or the result MUST say that they didn't. Processes can be left behind only if Skein itself is killed with `SIGKILL`, and they MUST remain sandboxed.
- A view MUST NOT include the entire home directory, or the directories where Skein stores keys and threads. API keys MUST be read from private files that no command can access.
- Text from a model or a file MUST NOT be able to control the terminal or imitate Skein's own messages. When output is truncated, both the model and the user MUST be told.

### Helpers

`tests/helpers.rs`

- A helper's access MUST NOT exceed its lead's. Helpers MUST be read-only, except that a helper sent on its own MAY be allowed to change files; those changes MUST be undone with the lead's turn. Helpers MUST NOT start helpers. A web helper has access to public pages instead, and to none of the lead's files.
- A helper MUST receive only its task and exactly the material the lead passes to it. Skein MUST return only its final message.
- A thread and its helpers MUST share one spending threshold and one time limit, and all helpers together MUST share one request limit. On metered routes, the lead MUST NOT start a helper on any route other than its own and those that the role names for helpers, so it never uses a paid route the user hasn't agreed to.
- The user MUST be able to start helpers directly, and to stop one or all of them. Helpers MUST end when their lead does.

### Web access

`tests/web.rs`, `tests/page.rs`

- Reading public pages and sending out private data are separate concerns. A thread that reads the web MUST NOT have access to the user's material, and a thread with access to that material MUST NOT reach the web. A thread that isn't a helper MUST NOT read the web, and a helper MUST NOT read it unless one of the user's own roles enables `web`.
- A web helper MUST NOT receive a directory, text from the role's prompt, piped input, images, or answers from helpers that read files. Its commands MUST access only the pages it has opened, MUST NOT have network access, and MUST be limited to a few text-processing programs.
- A web helper MUST select addresses by number and MUST NOT be able to write one itself. The numbered addresses MUST come from the user's messages and from links on pages it has opened.
- Addresses MUST use HTTPS and resolve only to public IP addresses. The address that was checked MUST be the address that is connected to. Redirects to another site MUST NOT be followed.
- A task that copies text found only in private material MUST be rejected. This guards against carelessness, not intent: a lead can paraphrase private information, and the choice of links reveals a little to the sites visited.
- Pages MUST be stored with their address and retrieval time. Skein MUST report when a page was truncated, couldn't be read or appears to be generated by scripts. A page cited in an answer MUST open as it was retrieved, without being fetched again. Skein shows where text similar to a quotation appears, but doesn't verify that the quotation is accurate. A cited page that no helper opened MUST be marked as such.
- Helpers in the same turn MUST share pages and failures. An unresponsive site MUST NOT delay a helper by more than 45 seconds per page.

### Search

`tests/search.rs`

- A search query sends data out, so search MUST be a separate permission. One of the user's own roles MUST name the search service, and the lead decides for each helper whether it may search.
- The restriction MUST depend on what the lead has seen, not on how the text looks. Once a lead has seen a file, command output, piped input, an image, or an answer derived from any of these, it MUST NOT write the task for a search helper itself, and MUST pass on only the user's own words, verbatim. The lead always knows the role's prompt and, if it can read files, the names of its directories. Those are protected only by the check for copied text.
- Each search MUST be one request to one service, recorded before it is sent. Skein MUST NOT repeat a search, and helpers in the same turn MUST NOT send the same query twice.
- All helpers MUST share one search limit. Search services don't report a price, so searches MUST be counted separately and MUST NOT be included in the cost. The price in the user's settings MUST count only towards the spending threshold.
- Addresses found by a search MUST be numbered in the same way as links. An answer that cites a search result rather than a page MUST be marked as such.

### User interaction

`app/tests/real.py`, `app/tests/check.py`, `tests/attended.rs`

- Closing the window MUST NOT stop work, stopping MUST take effect promptly, and unsent text MUST NOT be lost. Messages sent while the model is working MUST be read before its next step.
- Skein MUST NOT use resources while waiting for the user, and an idle screen MUST NOT redraw. Skein MUST NOT poll, except when a command is waiting for exclusive access to its directory.
- When work in another open thread finishes, the application MUST show it once, at the edge of the screen. The end of a helper MUST be shown only in its lead's thread. If a helper fails, the start screen and the thread list MUST also say so until the lead continues, because the lead may be able to finish without it. A thread's row shows the number of failures where there is room.
- After a failure, Skein MUST name a command that continues from that point.
- Conversations are printed to the terminal and MUST NOT change afterwards; typing there writes a message. All other pages use pager keys, so text typed on them MUST NOT be sent to a model. ↑, ↓, Enter and ← MUST work the same way on every page. Esc closes the innermost element and MUST NOT leave a conversation. A name MUST become a link only if its target is certain.
- Text uses the full width of the window, including prose. Resizing MUST NOT lose text or position. There are no side panels. The interface MUST work without color and in ASCII.
- Skein displays source files and MUST NOT edit them. A goose that has been sent away MUST stay away.

### Claude Code as a transport

`tests/claude_code.rs`

Claude Code sends the requests for Claude subscriptions. It is a replaceable transport: the journal, commands and limits remain Skein's.

- Skein MUST NOT send anything unless Claude Code reports a Claude subscription and no API key.
- Claude Code MUST NOT have any tools except Skein's, and every call MUST be recorded before it runs.
- The operating system MUST restrict which programs Claude Code can start and which files it can open.
- If Claude Code reports extra usage, every route through it MUST be disabled until the user has checked their account.

If Skein is killed during a response, that response still completes and counts against the subscription. Skein can only observe, not control, exactly what Claude Code sends, how often it retries after a refusal, and what is ultimately billed.

## Decisions

- **Rust, with few dependencies.** Dependencies are on an allowlist, must have permissive licenses, and don't include an async runtime. The application is a separate program that runs `skein` and reads its event stream, so it can do nothing that a script couldn't.
- **No daemon.** The engine runs until the thread is waiting for the user, then exits. A working thread is a process that holds a lock; file locks and the filesystem do what a daemon would otherwise do.
- **One mechanism per task.** A replaced mechanism is removed in the same change, and existing data stays readable. MCP servers and domain-specific tools remain outside Skein, as programs that a command can run.
- **Text for people is not an interface between programs.** Messages and descriptions can change at any time. The application, scripts and Skein itself decide by typed fields and by error codes, which are stored and exchanged and never change. Text is interpreted only if it comes from another program that offers nothing better, or if an older version of Skein stored it (`rewording` in `app/tests/real.py`).
- **Files are the interface.** A thread is a hash-chained log in a directory. Deleting the directory deletes everything except the date, model and cost of each request. Older versions of Skein reject record types they don't recognize, so new types are written only when they are needed.
- **The view is the permission.** Skein doesn't try to judge commands by their text, because that can't be done reliably. No tool does anything that the operating system can't confine and the journal can't show. Permission to change files is granted by the role; there are no per-command prompts, and a turn's changes can be undone, unless a file was too large to store or could not be copied, which undo reports.
- **Prompt injection is expected.** No way of marking untrusted text is reliable, so Skein limits the consequences instead: commands have no network access, and threads that read the web have no access to files. A role with write access can still produce malicious code that the user later runs. Protecting secrets by filename is only partial, and commands can read the environment of the user's launchd jobs.
- **Only the user's own roles grant permissions** (`tests/role.rs`). A project's role inherits from one of the user's roles, and can add a prompt and lower the limits. A thread keeps its role; to grant more access, fork it into another role. Roles can be changed in the application, with `skein role -s` or by editing their files. The application lists every increase in permissions and asks for confirmation. A model never selects a role.
- **File access, web access and search are independent permissions.** A role without a view runs no commands. It can still send helpers to the web if it enables `web` or `search`.
- **The default role depends on the directory.** If no role is named, a new thread uses `look`, which reads the current directory. Where the directory can't be exposed, such as the home directory, it uses `talk`, a built-in role without file access. A project can't override either role. A role the user has named is never replaced by another. A thread without file access isn't tied to a directory: it continues if the directory is removed, and a fork uses the current directory.
- **A route is selected as a whole:** model, provider, service tier and billing. Routes never fall back to one another. A route that the role doesn't allow yet is shown as such. Skein keeps the user's choice, the published information about it and the observed behavior separate. A search service is a separate kind of route; supporting another one means adding a module like `parallel.rs`. Search results stay in their thread, because the services' terms prohibit collecting them.
- **Turns are limited in time.** The default limit is ten minutes, and a role can raise it to eight hours. The last request is reserved for the answer, as is the last fifth of the time, up to three minutes.
- **A helper is an ordinary thread** with its own process and an empty history. There is no scheduler; the lead waits for all the helpers it started.
- **The entire conversation is sent with each request.** Reasoning is returned only to the model that produced it, unless that model rejects it. Prompt caching is requested where it saves money.
- **Signing in is handled by a separate program.** An expired token is renewed before the request that needs it. If the outcome of a renewal is unknown, it isn't repeated. Skein can't verify that a subscription has no additional charges, so it relies on the user's confirmation.
- **HTML is parsed by `html5gum`, and Skein extracts the text itself.** This retained more content in fewer tokens than existing converters, and parsers that build a tree took more than 20 seconds on a hostile page. The parser can be replaced.
- **Full functionality requires macOS on Apple silicon.** On other systems, Skein supports conversation only. It doesn't run commands or send helpers to the web, because sandboxing isn't implemented there. A release is a single archive built reproducibly from a commit.

## Goals

- **Evidence first:** compare Skein with alternatives on real tasks, using all three measures. Until then, the value of further features is a guess.
- **Actual use:** a feature is complete when the user has relied on it for real work. By that standard, changing files, helpers and web access are implemented but not complete.
- **Energy:** measure the energy that work uses on this computer, and state what the measurement leaves out.
- **Steering:** let the model ask the user a question, including a request for more access, without stopping the work.
- **Independent evidence:** count answers from helpers that rely on the same source as one.
- **Parity and calm:** everything the application can do is also available in the shell. Skein notifies the user once, and only when it needs them. Nothing on the screen moves while the user is working with it.
