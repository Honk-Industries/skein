# Design documentation

These documents explain why Skein is built the way it is: the problems, the alternatives considered, the evidence, and the remaining unsolved problems. They are not normative. [`DESIGN.md`](../../DESIGN.md) defines the rules, and `skein.1` documents the user and command-line interfaces. If a document in this directory conflicts with either of those documents or with the code, the document in this directory is wrong.

| Document | Contents |
|---|---|
| [Architecture](architecture.md) | Processes, the journal, the lifecycle of a turn, roles, and subagents |
| [Security](security.md) | Threat model, the sandbox, detached processes, and known gaps |
| [Thread access and roles](access.md) | Approved but unimplemented redesign of roles, permissions, and consent |
| [Providers](providers.md) | Routes, subscriptions, Claude Code as a transport, and OpenRouter |
| [Costs](costs.md) | Settled, zero, unmetered subscription, and unknown costs |
| [File changes](file-changes.md) | Permission to change files, recording changes, and undo |
| [Web access](web-access.md) | Reading pages and searching without access to private data |
| [Interface](interface.md) | Printed conversations, pages, links, and navigation |
| [Evaluation](evaluation.md) | The three measures, energy, and the comparison that has not been run |
| [Distribution](distribution.md) | Archives, platforms, and signing |
| [Rejected alternatives](alternatives.md) | What was left out and why |
| [Lessons](lessons.md) | Defects found during development and their common causes |
| [Development conventions](conventions.md) | External sources of the writing, code, and release conventions |
| [Performance](performance.md) | Complexity review, landed optimizations, and remaining opportunities |

Most of the core design work was recorded between 2026-12-23 and 2026-12-28. Measurements were taken on one Apple Silicon MacBook Pro (M5 Pro, macOS 27) unless stated otherwise. Each statement about an external tool or service reflects that tool's or service's documentation or behavior when it was checked.
