# Specifications and manual pages

This document defines how to word requirements and how to write `skein.1`.
[AGENTS.md](../AGENTS.md) states when to read it and contains the general rules
for writing. Imperative sentences in this document are binding instructions, as
they are in AGENTS.md.

## Requirements

Use IETF BCP 14 (RFC 2119 and RFC 8174) in normative specifications throughout
the repository, including the guarantees in DESIGN.md and the JSON interface.
Use plain imperatives instead in AGENTS.md, docs/releasing.md, and this
document.

| Word | Meaning |
| --- | --- |
| MUST, MUST NOT | An absolute requirement or prohibition. |
| SHOULD, SHOULD NOT | A requirement or prohibition to which a justified exception is possible. Understand the consequences before making an exception. |
| MAY | A permitted choice. |

- Reserve the uppercase words for these meanings. Use them sparingly and
  consistently.
- State the scope, the binding parts, and the BCP 14 words in each normative
  document. Explain that only uppercase forms carry the defined meanings.
- Use a BCP 14 word only to require behavior or to limit harm, not to impose a
  method that the result does not need.
- State each requirement once and make it verifiable.
- Separate requirements, recommendations, and explanations. Do not put a
  requirement in a note, an example, or a footnote.
- Use "can" for a possibility. Do not write "may not", which can mean either a
  prohibition or a possibility.
- Where the effect on security is not obvious, state what happens when a
  requirement is not met.
- Use ordinary technical English in explanations, examples, comments, manual
  pages, and historical notes unless quoting a requirement.

BCP 14 takes precedence over other drafting conventions for requirement
terminology and levels.

## Manual pages

`skein.1` uses mdoc(7).

- Use semantic macros for commands, options, arguments, and paths.
- Keep the synopsis, descriptions, and examples consistent with the accepted
  command line.
- Describe defaults, side effects, and failure conditions where users need them.
- Keep the standard sections in this order, and omit those that do not apply:
  NAME, SYNOPSIS, DESCRIPTION, ENVIRONMENT, EXIT STATUS, EXAMPLES,
  COMPATIBILITY, SEE ALSO, STANDARDS, HISTORY, BUGS, AUTHORS. Place other
  sections, such as FILES, SETTINGS, and CAVEATS, where `mandoc -T lint` accepts
  them.
- List options in alphabetical order.
- Mark complete literal commands and quoted literal strings with `.Ql`. Outside
  a complete literal command, use the semantic macros for individual commands,
  options, arguments, and paths. Do not style the parts of a literal command
  with other macros.
- Format each example as an item of a `.Bl -tag -width 0n` list with the heading
  `.It Sy Example N\&: Title`.
- Set the `-width` of any other list to its longest item, or to `indent` if that
  item is too long to read well.
- Do not put spaces around the `|` between alternatives in the synopsis.
- Use `.Cm` for characters that modify a command, such as `,`, `@`, or `=`.
- Quote ordinary nonliteral text with `.Dq`, and use `.Sq` for a quotation
  inside a quotation.
- Put an argument in angle brackets with `.Aq` when it adjoins text in a similar
  style.
