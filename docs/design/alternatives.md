# Rejected alternatives

Each entry states the reason for the decision at that time. A reason that no longer applies provides a good argument for reconsideration.

## Infrastructure

- **A daemon, a socket, or a supervisor.** It would have to be installed, supervised, and authorized for one user on one computer.
- **Strict spending caps and a ledger.** They were implemented and removed. See [Costs](costs.md).
- **Request identifiers.** Comparing the last record that the sender had seen with the journal is sufficient.
- **A database.** A thread is a directory. Deleting the directory deletes the thread.
- **Content shared between threads.** It would save space and make deletion incomplete.
- **A provider framework.** Two integrations do not justify one.
- **An agent service on each computer.** No task has required it. A single sandboxed command over `ssh` would be the first step.
- **Workflow graphs.** The shell has loops, and a lead can start subagents.

## Models and requests

- **Using a subscription's token directly.** Anthropic's terms prohibit it.
- **Retrying after a lost response.** The request may be billed twice.
- **Falling back to another model or provider.** The data would be sent to a provider that the user did not select, or billed at a price that the user has not seen.
- **Selecting a model by rules,** such as the lowest price. The order of the routes in a role is the only preference.
- **Automatic summaries,** of long conversations or on returning to a thread. They would require requests that the user did not ask for, and their omissions could not be determined.
- **A model that selects the role or a specialist.** It would conceal a request, and an explicit name is sufficient.
- **An on-device model for selecting passages of web pages.** It performed worse than counting words.

## Permissions

- **A confirmation for each command.** Users learn to accept everything.
- **Judging the text of a command.** It cannot be done reliably.
- **An editing tool.** See [File changes](file-changes.md).
- **Commits made by the model.** `.git` remains protected.
- **Including `AGENTS.md` in every request.** Originally rejected because Skein would send the file without displaying it, and a file from an unknown repository would have the authority of Skein's prompt. Instead, the prompt asked the model to read the file as a command. Superseded in v0.6.0: Skein now loads only the authorized user and project instruction files completely, journals their provenance and exact text, displays them as an untrusted user-history note rather than a system prompt, protects `AGENTS.md` from command writes, and grants no authority through instruction content. The read is deterministic and does not depend on command output limits.
- **Following a symbolic link to `AGENTS.md`.** Some repositories link `AGENTS.md` to another file. Skein refuses every link, because a link can lead outside the directories that the user approved, and its target can change between the check and the read. The error names the target and explains how to exchange the two names. A link whose target is a regular file inside the approved directories could be supported safely. That is a separate decision, which has not been made.
- **Asking whether a project is trusted.** A project cannot grant permissions, so there is nothing to trust.
- **A command that clears the block after extra usage.** The user deletes a file, a more deliberate action.
- **Network access for commands, or a proxy with a list of sites.** Both grant permission to send data and then attempt to restrict that permission.

## Interface

- **An editable document format, as in DolDoc.** Pages are generated from the thread and the files, so a page cannot become inconsistent with them.
- **Links that run something.** The text comes from a model.
- **A full-screen application** that manages its own scrollback.
- **Side panels and two-column diffs.** They make copying from the terminal difficult.
- **A frame around the input line.** It needs two rows and conveys nothing.
- **Syntax highlighting.** It requires a large dependency and competes with the few colors that have assigned meanings.
- **Sorting threads by urgency.** Entries that keep their position are easier to find.
- **Tips, badges, configurable status lines, and a sound at the end of an answer.**
- **Aliases for commands.** Skein suggests and completes the canonical command name when the user enters a name used by another program, but it does not execute the alias. Each function has only one canonical name.

## Documentation

- **Architecture decision records, requirements, handoff notes, and reviews in the repository.** Before 2026-12-24, the repository contained about 135,000 words of documentation for 15,000 lines of code. Maintaining that documentation took more work than it saved. `DESIGN.md` replaced those documents. The documents in this directory were added later to explain the reasons behind the rules. They are not needed to change the code.
- **Hard limits on words and lines.** They led to compressed prose and omitted qualifications. Source and binary sizes are inspected directly with standard Unix tools (`wc`, `ls`, `cargo tree`) rather than enforced in verification.

## Declined review findings

A review is evidence, not an instruction. Some correct findings were not adopted:

- *A follower can exit just as other work begins.* This is equivalent to work that begins a moment later.
- *Every closing tag in file content should be escaped.* Since 2026-12-27, Skein escapes, in any spelling, the closing tags that separate messages in a request to Claude Code. It leaves other tags unchanged. Escaping does not prevent prompt injection. The protection comes from limits on what commands can do.
- *Claude Code should be required to report the billing status with every response.* Claude Code reports only changes, so this requirement would interrupt ordinary turns.
- *A changed renderer should have a new version number.* Older threads would no longer be readable.
