# Sources of the development conventions

Skein adapted its development conventions from the sources listed here, without
claiming formal compliance. The rules in [AGENTS.md](../../AGENTS.md),
[Specifications and manual pages](../writing.md), and
[Releases](../releasing.md) replace these sources for work on Skein. Reading the
sources is not required.

| Source | Edition | Used for |
| --- | --- | --- |
| [style(9)](https://man.freebsd.org/cgi/man.cgi?query=style&sektion=9&manpath=FreeBSD+15.0-RELEASE) | FreeBSD 15.0, July 28, 2025 | Code, comments, and usage messages |
| [FreeBSD Developers' Handbook, chapter 5](https://docs.freebsd.org/en/books/developers-handbook/policies/) | June 18, 2026 | Files that need approval |
| [FreeBSD Documentation Project Primer, chapters 11 and 12](https://docs.freebsd.org/en/books/fdp-primer/writing-style/) | November 15, 2026 | Writing and manual pages |
| [style.mdoc(5)](https://man.freebsd.org/cgi/man.cgi?query=style.mdoc&sektion=5) | December 21, 2024 | Manual pages |
| [FreeBSD Committer's Guide, sections 8 and 10](https://docs.freebsd.org/en/articles/committers-guide/) | Read on December 30, 2026 | Review and commit messages |
| ISO/IEC Directives, Part 2 | Ninth edition, 2021 | Requirements and structure |
| ASD-STE100, Simplified Technical English | Issue 9, January 15, 2025 | Sentences and words |
| BCP 14: [RFC 2119](https://www.rfc-editor.org/rfc/rfc2119) and [RFC 8174](https://www.rfc-editor.org/rfc/rfc8174) | 1997 and 2017 | Requirement levels |
| [Semantic Versioning](https://semver.org/) | 2.0.0 | Releases |

Skein differs from its sources in these points.

- `rustfmt.toml` sets a line width of 100 characters and four spaces of
  indentation for Rust. style(9) prefers 80 characters and tabs.
- Skein expresses requirements with BCP 14 words in specifications and with
  plain imperatives in development instructions. ISO/IEC uses "shall", and the
  Documentation Project advises against "should".
- Skein wraps paragraphs. The Documentation Project puts one sentence on each
  line.
- Skein has no limits on sentence length or paragraph length. ASD-STE100 does.
- Skein requires review for the changes named in its review rules. The
  Committer's Guide recommends it for all non-trivial changes.
