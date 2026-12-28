# Design documentation

These documents explain why Skein is built the way it is: the problems, the alternatives that were considered, the evidence, and what remains unsolved. They are not normative. [`DESIGN.md`](../../DESIGN.md) defines the rules, and `skein.1` documents the usage. If a document here disagrees with either of them or with the code, this document is wrong.

| Document | Contents |
|---|---|
| [Architecture](architecture.md) | Processes, the journal, the lifecycle of a turn, roles, subagents |
| [Security](security.md) | Threat model, the sandbox, detached processes, known gaps |
| [Providers](providers.md) | Routes, subscriptions, Claude Code as a transport, OpenRouter |
| [Costs](costs.md) | Why a cost is reported, zero for a reason, not metered or unknown |
| [File changes](file-changes.md) | Permission to change files, recording changes, undo |
| [Web access](web-access.md) | Reading pages and searching without access to private data |
| [Interface](interface.md) | Printed conversations, pages, links, navigation |
| [Evaluation](evaluation.md) | The three measures, energy, and the comparison that has not been run |
| [Distribution](distribution.md) | Archives, platforms, signing |
| [Rejected alternatives](alternatives.md) | What was left out, and the reasons |
| [Lessons](lessons.md) | Defects that were found, and what they have in common |
| [Retrospective](retrospective.md) | Claude's answers about the literary style of the autonomous run |
| [Greatest hits](greatest-hits.md) | The quips, a sonnet, the Book of Constants, and the exhibits with translations |

Most of the work described here was done between 2026-12-23 and 2026-12-27. Measurements were taken on one computer, a MacBook Pro with an M5 Pro running macOS 27, unless stated otherwise. Statements about other programs and services describe their documentation or source code as of 2026-12-26.
