# Rejected alternatives

Each entry states the reason at the time of the decision. A reason that no longer applies is a good argument for reconsidering.

## Infrastructure

- **A daemon, a socket or a supervisor.** It would have to be installed, supervised and authorized for one user on one computer.
- **Strict spending caps and a ledger.** They were implemented and removed. See [Costs](costs.md).
- **Request identifiers.** Comparing the last record that the sender had seen is sufficient.
- **A database.** A thread is a directory. Deleting the directory deletes the thread.
- **Content shared between threads.** It would save space and make deletion incomplete.
- **A provider framework.** Two integrations don't justify one.
- **An agent service on each computer.** No task has required it. A single sandboxed command over `ssh` would be the first step.
- **Workflow graphs.** The shell has loops, and a lead can start subagents.

## Models and requests

- **Using a subscription's token directly.** Anthropic's terms prohibit it.
- **Retrying after a lost response.** The request may be billed twice.
- **Falling back to another model or provider.** The data would be sent to a provider that the user didn't select, or billed at a price they haven't seen.
- **Selecting a model by rules,** such as the lowest price. The order of the routes in a role is the only preference.
- **Automatic summaries,** of long conversations or on returning to a thread. They are requests that the user didn't ask for, and what they omit can't be determined.
- **A model that selects the role or a specialist.** It would be a hidden request, and a name is sufficient.
- **An on-device model for selecting passages of web pages.** It performed worse than counting words.

## Permissions

- **A confirmation for each command.** Users learn to accept everything.
- **Judging the text of a command.** It can't be done reliably.
- **An editing tool.** See [File changes](file-changes.md).
- **Commits made by the model.** `.git` remains protected.
- **Including `AGENTS.md` in every request.** The file would be sent without being displayed, and a file from an unknown repository would have the authority of Skein's prompt. Instead, the prompt asks the model to read the file, which appears as a command in the thread.
- **Asking whether a project is trusted.** A project can't grant permissions, so there is nothing to trust.
- **A command that clears the block after extra usage.** The user deletes a file, which is a more deliberate action.
- **Network access for commands, or a proxy with a list of sites.** Both grant the permission to send and then try to restrict it.

## Interface

- **An editable document format, as in DolDoc.** Pages are generated from the thread and the files, so nothing can become inconsistent.
- **Links that run something.** The text comes from a model.
- **A full-screen application** that manages its own scrollback.
- **Side panels and two-column diffs.** They make copying from the terminal difficult.
- **A frame around the input line.** It needs two rows and conveys nothing.
- **Syntax highlighting.** It requires a large dependency and competes with the few colors that have a meaning.
- **Sorting threads by urgency.** Entries that keep their position are easier to find.
- **Tips, badges, configurable status lines and a sound at the end of an answer.**
- **Aliases for commands.** Skein suggests the correct name for names used by other programs, but each function has only one name.

## Documentation

- **Architecture decision records, requirements, handoff notes and reviews in the repository.** Before 2026-12-24, the repository contained about 135,000 words of documentation for 15,000 lines of code, which took more work to maintain than it saved. `DESIGN.md` replaced it. The documents in this directory were added later for the reasons behind the rules. They are not needed to change the code.
- **Hard limits on words and lines.** They led to compressed prose and omitted qualifications. Sizes are reported and don't fail the gate.

## Declined review findings

A review is evidence, not an instruction. Some correct findings were not acted on:

- *A follower can exit just as other work begins.* This is equivalent to work that begins a moment later.
- *Every closing tag in file content should be escaped.* Since 2026-12-27, Skein escapes the closing tags that separate the messages in a request to Claude Code, in any spelling. It leaves other tags unchanged. Escaping doesn't prevent prompt injection. The protection is what commands can do.
- *Claude Code should be required to report the billing status with every response.* It reports only changes, so this would interrupt ordinary turns.
- *A changed renderer should have a new version number.* Older threads would no longer be readable.
