# Skein design

This document defines Skein's rules, design decisions and goals. When a decision changes, update this document and explain the reason in the commit message. Usage is documented in `skein.1`. The history behind earlier decisions is in the commit log and under the tag `docs-archive-2026-12`.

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

The tests listed in each section enforce its rules. Anything that isn't enforced by a test is a goal, not a rule.

### Requests

`tests/route.rs`, `tests/ask.rs`, `tests/attended.rs`, `tests/subscription.rs`, `tests/b3_b5_invariants.rs`

- Each step sends one request. Skein follows no redirects, uses no proxy and makes no hidden second call.
- If a response is lost, the request is not repeated automatically. The one exception is a provider that reports being busy: OpenRouter and local models are retried up to three times, and every attempt is recorded.
- A response from a different model or provider than the route specifies is rejected. Its cost is still recorded.
- Unknown settings, unsupported options, unavailable sandboxing and unsupported effort levels are rejected before anything is sent. Skein never silently substitutes something else.
- A role can use only the routes it names. Before a thread is sent to a provider that hasn't received it before, Skein names that provider.
- A request submitted twice by accident is counted once.

### Costs

`tests/ask.rs`, `tests/edit.rs`, `tests/add.rs`, `tests/b3_b5_invariants.rs`

- A cost is one of four things: the amount the provider reported, zero for a stated reason, "not metered" for a subscription, or unknown. An unknown cost is never shown as zero, and no cost is calculated from a price list.
- A thread on a metered route warns at $1 and stops at $5 unless its role sets other thresholds. The thresholds are checked against an estimate, so they are never described as a cap. Only a limit on the provider's API key is a cap.
- Settled costs, unknown costs and subscription usage are never added together. A request copied by a fork is counted once.
- Context usage, cached tokens and the amount charged are reported as separate figures.

### The journal

`tests/journal_v2.rs`, `tests/b3_b5_invariants.rs`, `tests/ask.rs`, `tests/view.rs`

- Skein records each action before performing it and records the result afterwards. If the result is missing, the outcome is unknown and the action is never repeated automatically.
- Only one process writes to a thread at a time. If Skein is killed at any point, no completed record is lost and none is invented. Skein makes no guarantee about power loss.
- Within one home directory, Skein refuses to continue an outdated or duplicate copy of a thread; `skein fork` creates one that can continue. Viewing threads sends nothing to a model and changes nothing, with one exception: `diff` completes the record of a command that was killed.
- Nothing is omitted from a request unless the user asks for it. Helpers are the exception, because no user is present to free up context for them. Only images and command output are omitted. They remain in the thread, and the model is told that they were omitted. Skein never replaces the history with a model-written summary.
- Resource usage of commands is recorded as reported by the operating system. Unavailable figures are shown as unavailable, not as zero, and no energy figure is derived from them.
- The user's messages, piped input and images are recorded as distinct kinds of content. An image is sent only if the user names it.

### Commands and changes

`tests/view.rs`, `tests/edit.rs`, `tests/desk.rs`

- A command can read the directories in its view and the system's programs. It has no network access. It can write to a temporary directory and, only if the role allows it, to the files in the view's writable directories.
- Files that other programs execute or trust automatically stay protected even in a writable directory: `.git`, and the configuration of hooks, editors and agents.
- The changes a command made are recorded before its result. A turn is undone as a whole, or not at all if one of its files has been modified since. Undo names whatever it can't restore. Threads that write to the same directory take turns.
- All processes started by a command end with it, or the result says that they didn't. Processes can be left behind only if Skein itself is killed with `SIGKILL`, and they remain sandboxed.
- No view can include the entire home directory, or the directories where Skein stores keys and threads. API keys are read from private files that no command can access.
- Text from a model or a file can't control the terminal or imitate Skein's own messages. When output is truncated, both the model and the user are told.

### Helpers

`tests/helpers.rs`

- A helper's access never exceeds its lead's. Helpers are read-only, except that a helper sent on its own may be allowed to change files; those changes are undone with the lead's turn. Helpers can't start helpers. A web helper has access to public pages instead, and to none of the lead's files.
- A helper receives its task and exactly the material the lead passes to it. Only its final message is returned.
- A thread and its helpers share one spending threshold and one time limit, and all helpers together share one request limit. On metered routes, the lead can start a helper only on its own route or on one that the role names for helpers, so it never uses a paid route the user hasn't agreed to.
- The user can start helpers directly, and can stop one or all of them. Helpers end when their lead does.

### Web access

`tests/web.rs`, `tests/page.rs`

- Reading public pages and sending out private data are separate concerns. A thread that reads the web has no access to the user's material, and a thread with access to that material can't reach the web. Only helpers read the web, and only if one of the user's own roles enables `web`.
- A web helper receives no directory, no text from the role's prompt, no piped input, no images, and no answers from helpers that read files. Its commands can access only the pages it has opened, have no network access, and are limited to a few text-processing programs.
- A web helper selects addresses by number and can't write one itself. The numbered addresses come from the user's messages and from links on pages it has opened.
- Addresses must use HTTPS and resolve only to public IP addresses. The address that was checked is the address that is connected to. Redirects to another site are not followed.
- A task that copies text found only in private material is rejected. This guards against carelessness, not intent: a lead can paraphrase private information, and the choice of links reveals a little to the sites visited.
- Pages are stored with their address and retrieval time. Skein reports when a page was truncated, couldn't be read or appears to be generated by scripts. A page cited in an answer opens as it was retrieved, without fetching it again. Skein shows where text similar to a quotation appears, but doesn't verify that the quotation is accurate. A cited page that no helper opened is marked as such.
- Helpers in the same turn share pages and failures. An unresponsive site delays a helper by at most 45 seconds per page.

### Search

`tests/search.rs`

- A search query sends data out, so search is a separate permission. One of the user's own roles must name the search service, and the lead decides for each helper whether it may search.
- The restriction depends on what the lead has seen, not on how the text looks. A lead can write the task for a search helper only until it has seen a file, command output, piped input, an image, or an answer derived from any of these. After that, it can only pass on the user's own words verbatim. The lead always knows the role's prompt and, if it can read files, the names of its directories. Those are protected only by the check for copied text.
- Each search is one request to one service, recorded before it is sent. Skein never repeats a search, and helpers in the same turn don't send the same query twice.
- All helpers share one search limit. Search services don't report a price, so searches are counted separately and never included in the cost. The price in the user's settings counts only towards the spending threshold.
- Addresses found by a search are numbered in the same way as links. An answer that cites a search result rather than a page is marked as such.

### User interaction

`app/tests/real.py`, `app/tests/check.py`, `tests/attended.rs`

- Closing the window doesn't stop work, stopping takes effect promptly, and unsent text is never lost. Messages sent while the model is working are read before its next step.
- Skein uses no resources while waiting for the user, and an idle screen doesn't redraw. It doesn't poll, except when a command is waiting for exclusive access to its directory.
- When work in another open thread finishes, the application shows it once, at the edge of the screen. The end of a helper is shown only in its lead's thread. If a helper fails, the start screen and the thread list also say so until the lead continues, because the lead may be able to finish without it. A thread's row shows the number of failures where there is room.
- After a failure, Skein names a command that continues from that point.
- Conversations are printed to the terminal and don't change afterwards; typing there writes a message. All other pages use pager keys, so nothing typed on them is sent to a model. ↑, ↓, Enter and ← work the same way on every page. Esc closes the innermost element and never leaves a conversation. A name becomes a link only if its target is certain.
- Text uses the full width of the window, including prose. Resizing loses neither text nor position. There are no side panels. The interface works without color and in ASCII.
- Skein displays source files and doesn't edit them. A goose that has been sent away stays away.

### Claude Code as a transport

`tests/claude_code.rs`

Claude Code sends the requests for Claude subscriptions. It is a replaceable transport: the journal, commands and limits remain Skein's.

Skein enforces the following:

- Nothing is sent unless Claude Code reports a Claude subscription and no API key.
- Claude Code has no tools except Skein's, and every call is recorded before it runs.
- The operating system restricts which programs Claude Code can start and which files it can open.
- If Claude Code reports extra usage, every route through it is disabled until the user has checked their account.

If Skein is killed during a response, that response still completes and counts against the subscription. Skein can only observe, not control, exactly what Claude Code sends, how often it retries after a refusal, and what is ultimately billed.

## Decisions

- **Rust, with few dependencies.** Dependencies are on an allowlist, must have permissive licenses, and don't include an async runtime. The application is a separate program that runs `skein` and reads its event stream, so it can do nothing that a script couldn't.
- **No daemon.** The engine runs until the thread is waiting for the user, then exits. A working thread is a process that holds a lock; file locks and the filesystem do what a daemon would otherwise do.
- **One mechanism per task.** A replaced mechanism is removed in the same change, and existing data stays readable. MCP servers and domain-specific tools remain outside Skein, as programs that a command can run.
- **Files are the interface.** A thread is a hash-chained log in a directory. Deleting the directory deletes everything except the date, model and cost of each request. Older versions of Skein reject record types they don't recognize, so new types are written only when they are needed.
- **The view is the permission.** Skein doesn't try to judge commands by their text, because that can't be done reliably. No tool does anything that the operating system can't confine and the journal can't show. Permission to change files is granted by the role; there are no per-command prompts, and every turn's changes can be undone.
- **Prompt injection is expected.** No way of marking untrusted text is reliable, so Skein limits the consequences instead: commands have no network access, and threads that read the web have no access to files. A role with write access can still produce malicious code that the user later runs. Protecting secrets by filename is only partial, and commands can see the arguments of other processes.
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
