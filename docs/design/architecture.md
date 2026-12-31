# Architecture

## Two programs and an event stream

`skein` is the engine and the command-line interface. It holds the provider's key, runs commands in a sandbox, and writes the journal. `skein-app` is the terminal application. It starts `skein`, reads its output, and never opens a thread's files itself.

There are two reasons for the separation:

- An interface needs Unicode libraries and tends to grow. The program that holds the key should contain neither Unicode libraries nor interface code.
- If the application had private access to the engine, the application and the shell would soon offer different features.

The interface between them is a versioned stream of JSON events, one per line. The engine computes derived facts, such as the cost of a thread and the way it ended, once. The application rejects events and versions that it does not recognize.

The engine has few direct dependencies and no asynchronous runtime. The application adds two direct dependencies for Unicode, and `skein-shared` has no external dependencies. `scripts/check_deps.py` compares all workspace direct dependencies against explicit allowlists.

## The journal

A thread is a directory that contains one append-only log. Each record contains the hash of the preceding record. Skein stores content larger than 32 KiB in separate files named by digest. It writes those files before a record refers to them. There is no database.

Skein records every action with an external effect as an intent, performs the action, and then records a receipt. If the process ends between the intent and the receipt, the outcome is unknown. Skein reports the unknown outcome and does not repeat the action because the action may have succeeded.

Decisions about the journal:

- **Record what cannot be reconstructed.** The time of a record, its author, the origin of a copy, and the resource usage of a command are lost if they are not recorded at the time. A feature that displays these facts can be added later. Older threads keep their gaps.
- **A thread keeps its terms.** The directory, the prompt, and the route are part of the thread. An edited settings file cannot redirect an existing thread to a different provider without the user's consent.
- **Threads share no content.** Sharing would save space, but deleting a directory would no longer delete everything the thread contained.
- **An anchor outside the thread** stores the thread's last known position. The anchor detects an outdated copy, such as one restored from a backup. This prevents both copies of a thread from continuing simultaneously.
- **One format is supported.** Skein rejects threads in any other format and leaves their files unchanged. There is no migration. Until 2026-12-31, Skein displayed threads in the first format, continued threads of version 0.5.0, and kept every earlier version of its prompts. The owner decided that compatibility before version 1.0 does not justify this code.

## The lifecycle of a turn

Work must outlive the window in which the user requested it. Any window must be able to follow that work, and a stop request must take effect promptly.

The first implementation used a hidden command with a stop file, a thread that polled the file, and request identifiers to detect duplicates. In rare cases, it sent the same request twice, or a stop request reached work that had started later. Operating system primitives replaced that implementation. Detached work runs in a fresh `skein --worker` process (`setsid` + `exec`) so threads created before detaching cannot poison the worker across `fork`:

| Requirement | Mechanism |
|---|---|
| Work outlives its window | A fresh `skein --worker` process started in its own session (`setsid` + `exec`) |
| Identify the working process | The kernel reports which process holds the lock on the file `live` |
| Stop it | `SIGTERM` to that process, then wait for it to exit |
| Follow it | A `kqueue` that wakes when the journal, the partial response, or the process changes |
| Detect a repeated request | Compare the last record the sender had seen while holding the writer's lock |

Alternatives that were rejected:

- **A daemon** would have to be installed, supervised, and authorized for one user on one computer.
- **A process ID in a file** can refer to a process that exited after a crash or to an unrelated process.
- **Waiting for the lock instead of the process** has no time limit and could wait for later work.

Two limitations remain. The working process must open `live` exactly once because closing any descriptor of a file releases a POSIX lock. For that reason, and so that an older window does not mistake it for the answer, the reasoning being received is in a separate file, `reasoning`. Text is checked for the API key before it is written to either file, because other processes read them immediately and a killed worker cannot remove anything. macOS provides no way to eliminate the few-microsecond interval between the last check of a process ID and the signal.

## Messages during work

Only one process writes to a thread. A message that the user sends while the model is working is therefore stored as a file next to the journal. The engine records it before its next step. A message sent with `--later` becomes a separate question after the current answer. `skein unsend` withdraws a message that has not been read.

A review of this queue found three defects with a common cause:

- A queued question used settings from the time when the work started, including a route that the user had since removed.
- Consent to an unknown cost, given for one question, applied to every question after it.
- After a stop, older messages were sent after newer ones. "Delete section two", followed by a stop and "No, leave section two alone", reached the model in the wrong order.

The resulting principle: plan a queued question when the engine starts it, not when the user queues it. Settings, sign-ins, and consent are evaluated at that time.

## Roles

A role is a saved set of settings and a system prompt, copied into a thread when it starts. Its settings are stored in `NAME.json` and its prompt in `NAME.md`. Every role starts from the built-in `look` settings and overrides individual keys; the former `like` inheritance and per-role route and provider lists were removed in v0.6.0.

Model selection is independent of roles. The role's optional `model` is only the default route for a new thread. A thread records its own access, limits, prompt, route, confirmed providers, and instruction snapshot in its journal. Later changes to a role do not change existing threads. `/role` and `skein set THREAD role=ROLE` apply a role in place and list every access increase; `fork` only branches history. Project and built-in roles supply prompt text and defaults but grant no authority over the user's recorded access.

Roles come from three sources: the user, built-in definitions, and project prompts in `.skein/roles`. A project `.md` file supplies only prompt text and appears as `project:NAME` for subagents. A project `.json` file is ignored with a visible notice. A project prompt cannot replace a user or built-in role or prompt. The user's own settings, commands, and confirmation are the only ways to increase a thread's access.

Specialist prompts supply only a prompt and a suggested effort. A lead may choose only prompts listed in its role's `prompts`; the user may name any prompt with `-w`. Access and limits for every subagent come from the lead's current recorded access, not from the specialist prompt. Subagents may use only models the user allowed and providers already confirmed for the lead thread.

`look` reads the current directory. `talk` has no file access and is offered no commands. A thread started in the home directory uses `look` and starts with files none, which is displayed in its history note; a thread started in Skein's own storage uses `talk`. File access, web access, and search are independent, so `talk` can use web subagents without gaining access to files.

Role settings can be changed in the application or with `skein role -s`. Skein compares the effective recorded access before and after a change, lists every increase, and requires confirmation before applying an increase. Native instruction files are loaded separately from roles, journaled with provenance, and rendered as untrusted user-history notes.

## Subagents

A subagent is an ordinary thread with its own process. It starts with an empty history and receives a task from its lead. The lead receives only its final message. The design differs from other agents in several ways:

| Decision | Reason | Cost |
|---|---|---|
| The lead waits for all subagents | Needs no mailbox, polling, or scheduler | The slowest subagent determines the duration |
| The history is not copied | Every subagent would pay for the history again, and no cache applies to a different model | A poor task description produces a poor answer |
| Subagents cannot start subagents | Cost and access stay easy to understand | No deeper hierarchies |
| Subagents only read, unless one subagent starts alone with write permission | No changes need to be merged, and undo of the lead's turn covers the changes | No parallel changes |
| One spending threshold and one time limit for the lead and its subagents | Delegation cannot bypass a limit | A costly subagent reduces what remains for the others |
| No model-written summaries | A summary can omit something without anyone noticing | A subagent that runs out of context loses old command output from its requests and is told about the omission |

In early runs, a capable lead always started subagents that used its own model, even when it was offered an inexpensive one described as suitable for reading. More instructions did not seem a reliable remedy. The role therefore defines which routes subagents can use, and the lead chooses among those. With the subagents restricted to DeepSeek V4.1 Flash and with Claude Sonnet as the lead, a question about Skein's source code was answered in 96 seconds. The three subagents cost $0.0118, and the lead corrected two of their mistakes. This was a single run.

## Context

Skein sends the complete available conversation with each request, subject to permitted omissions. Skein does not let a model summarize it: a summary costs a request, and afterward the omitted content cannot be determined. Omitting content also resets the provider's prompt cache, so this reset can cost more than the omission saves. `/omit-output` therefore omits only images and command output, and only when the user requests it. The route setting `shorten_at` records the user's advance request for automatic omission of older command output. Subagents are the exception because no user is present to request the omission.

If a model reaches the request limit for a turn, it would end without an answer. Skein reserves the last request and tells the model to answer. This instruction is sent as a separate message, not as part of a command's output. In a test, DeepSeek treated the same text inside a command's output as a prompt injection, which is the correct reaction. Tools remain declared in that request because removing them emptied the prompt cache and, for DeepSeek, removed the model's earlier reasoning.
