# Architecture

## Two programs and an event stream

`skein` is the engine and the command-line interface. It holds the provider's key, runs commands in a sandbox and writes the journal. `skein-app` is the terminal application. It starts `skein`, reads its output, and never opens a thread's files itself.

There are two reasons for the separation:

- An interface needs libraries for Unicode and tends to grow. The program that holds the key should contain neither.
- If the application had private access to the engine, the application and the shell would soon offer different features.

The interface between them is a versioned stream of JSON events, one per line. Derived facts, such as the cost of a thread or how it ended, are computed once, in the engine. The application rejects events and versions it doesn't recognize.

The engine has few direct dependencies and no async runtime. The application adds two, for Unicode. The gate compares all direct dependencies with an allowlist.

## The journal

A thread is a directory that contains one append-only log. Each record contains the hash of the preceding record. Content larger than 32 KiB is stored in separate files named by their digest, which are written before a record refers to them. There is no database.

Every action with an external effect is recorded as an intent, performed, and then recorded as a receipt. If the process ends between the two, the outcome is unknown, and Skein reports it as unknown. It doesn't repeat the action, because the action may have succeeded.

Decisions about the journal:

- **Record what can't be reconstructed.** The time of a record, its author, the origin of a copy, and the resource usage of a command are lost if they are not recorded at the time. A feature that displays them can be added later. Older threads keep their gaps.
- **A thread keeps its terms.** The directory, the prompt and the route are part of the thread. An edited settings file can't redirect an existing thread to a different provider without the user's consent.
- **Threads share no content.** Sharing would save space, but deleting a directory would no longer delete everything the thread contained.
- **An anchor outside the thread** stores its last known position. It is used to detect an outdated copy, for example one restored from a backup, so that two copies of a thread can't both continue.
- **Old formats remain readable.** Threads in the first format can be displayed but not continued. There is no migration.

## The lifecycle of a turn

Work must outlive the window in which it was requested, any window must be able to follow it, and stopping it must take effect promptly.

The first implementation used a hidden command with a stop file, a thread that polled the file, and request identifiers to detect duplicates. In rare cases it sent a repeated request twice, or a stop request reached work that had started later. It was replaced by operating system primitives, and detached work runs in a fresh `skein --worker` process (`setsid` + `exec`) so threads created before detaching cannot poison the worker across `fork`:

| Requirement | Mechanism |
|---|---|
| Work outlives its window | A fresh `skein --worker` process started in its own session (`setsid` + `exec`) |
| Identify the working process | The kernel reports which process holds the lock on the file `live` |
| Stop it | `SIGTERM` to that process, then wait for it to exit |
| Follow it | A `kqueue` that wakes when the journal, the partial response or the process changes |
| Detect a repeated request | Compare the last record the sender had seen, while holding the writer's lock |

Alternatives that were rejected:

- **A daemon** would have to be installed, supervised and authorized, for one user on one computer.
- **A process ID in a file** identifies a process that has exited after a crash, or an unrelated one.
- **Waiting for the lock instead of the process** has no time limit and could wait for later work.

Two limitations remain. The working process must open `live` exactly once, because closing any descriptor of a file releases a POSIX lock. And macOS provides no way to close the interval of a few microseconds between the last check of a process ID and the signal.

## Messages during work

Only one process writes to a thread. A message that the user sends while the model is working is therefore stored as a file next to the journal. The engine records it before its next step. A message sent with `--later` becomes a separate question after the current answer. `skein unsend` withdraws a message that has not been read.

A review of this queue found three defects with a common cause:

- A queued question used settings from the time at which the work had started, including a route that the user had since removed.
- Consent to an unknown cost, given for one question, applied to every question after it.
- After a stop, older messages were sent after newer ones. "Delete section two", followed by a stop and "No, leave section two alone", reached the model in the wrong order.

The resulting principle: a queued question is planned when it is asked, not when it was queued. Settings, sign-ins and consent are evaluated at that time.

## Roles

A role defines which providers may receive the data, which directories commands can read and change, the limits, and the prompt. Its settings are stored in `NAME.json` and its prompt in `NAME.md`.

Roles come from three sources, in this order of precedence: the user, the project (`.skein/roles`), and Skein itself. Only the user's own roles grant permissions. The others inherit from one of the user's roles. They can add a prompt, lower limits, request an effort level, or remove access. A project role that sets routes, preferred model, subagents, delegation policy (`delegate_roles`, `auto_delegate`, `allow_project_roles`), `tool_guidance`, `mcp`, `tools`, `clarify`, spending thresholds or a view is rejected, including one that sets them to `null`. A cloned repository can therefore provide instructions but not permissions, and project roles require explicit per-project, per-role user opt-in (`"/canonical/project/path:role"`) in `allow_project_roles` before any lead can delegate to them.

A lead role may explicitly allow specialist subagent roles via `delegate_roles` (with optional `auto_delegate: false` to restrict selection to user `-w` / `/with` overrides, and `limits.max_subagent_concurrency` to bound concurrent subagent processes). Effective subagent permissions, routes, limits, and spending thresholds are always computed as the intersection of the lead's permissions, the specialist's restrictions, and the user's delegation policy. Existing threads retain their recorded roles.

A thread keeps its role, because the role names the providers that may receive what was read under it. If a thread could change its role, data read under a private role could be sent to a provider that the new role allows. Instead, `skein fork -r ROLE` creates a copy with a different role. The copy is refused if the new role allows a route that the old one does not.

`look` reads the current directory. `talk` has no file access and is offered no commands. Skein uses `talk` by default where a directory can't be exposed, such as the home directory. File access, web access and search are independent, so `talk` can send subagents to the web without gaining access to files.

Role settings can be changed in the application. An early version decided by the kind of setting whether a change increased permissions. A review found several cases in which this was wrong: a metered model could become the default without a question. Skein now compares the effective permissions before and after the change, lists every increase, and requires a second confirmation.

## Subagents

A subagent is an ordinary thread with its own process. It starts with an empty history and receives a task from its lead. Only its final message is returned. The design differs from other agents in several ways:

| Decision | Reason | Cost |
|---|---|---|
| The lead waits for all subagents | Needs no mailbox, polling or scheduler | The slowest subagent determines the duration |
| The history is not copied | Every subagent would pay for it again, and no cache applies to a different model | A poor task description produces a poor answer |
| Subagents can't start subagents | Cost and access stay easy to understand | No deeper hierarchies |
| Subagents only read, unless a single subagent is started | Nothing has to be merged, and undo of the lead's turn covers the changes | No parallel changes |
| One spending threshold and one time limit for the lead and its subagents | Delegation can't bypass a limit | A costly subagent reduces what remains for the others |
| No model-written summaries | A summary can omit something without anyone noticing | A subagent that runs out of context loses old command output and is told so |

In early runs, a capable lead always started subagents that used its own model, even when it was offered an inexpensive one described as suitable for reading. More instructions didn't seem a reliable remedy. The role therefore defines which routes subagents can use, and the lead chooses among those. With subagents restricted to DeepSeek V4.1 Flash and Claude Sonnet as the lead, a question about Skein's source code was answered in 96 seconds. The three subagents cost $0.0118, and the lead corrected two of their mistakes. This was a single run.

## Context

The entire conversation is sent with each request. Skein doesn't let a model summarize it: a summary costs a request, and afterwards it can't be determined what was omitted. Omitting content also resets the provider's prompt cache, which can cost more than it saves. `/omit-output` therefore omits only images and command output, and only when the user requests it. Subagents are the exception, because no user is present to do so.

A model that reaches the request limit of a turn would end without an answer. Skein reserves the last request and tells the model to answer. This instruction is sent as a separate message, not as part of a command's output. In a test, DeepSeek had treated the same text inside a command's output as a prompt injection, which is the correct reaction. Tools remain declared in that request, because removing them emptied the prompt cache and, for DeepSeek, removed the model's earlier reasoning.
