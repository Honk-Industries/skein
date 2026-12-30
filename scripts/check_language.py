#!/usr/bin/env python3
"""List comments and test names that are worth rereading. Advisory: a match never fails anything.

usage: scripts/check_language.py [REVISION | --all]     default: changes since HEAD, including new files

The patterns look for indirect or unclear prose in comments and test names. They detect some known patterns,
but not unclear identifiers, and many matches are ordinary English. A match is a reason to reread a sentence,
not to avoid a word. Comments at the end of a line of code and Python docstrings are not checked. See
"Writing" in AGENTS.md.
"""
import os
import re
import subprocess
import sys

VOICED = ("goose.rs", "dogs.rs")  # Gossamer and Frank keep their voices, so these files are not checked.
COMMENT = {
    "unclear person": r"(?i)\b(he|him|his|himself|nobody|whoever|whom|somebody|anybody)\b",
    "depends on the previous comment": r"^(Also|And|Or|Nor|But|The same|Not even|Likewise|As above)\b",
    "unnamed entity": r"^(One|Those|Something) (that|who|which|has|is)\b|\bthe (ones?|others?)( (he|that|who|which|it|they)\b|[.,;:]|$)",
    "indirect description": r"(?i)^what (it|is|was|has|had|would|could|he|she|they|this|that)\b[^?]*$|\bwhat\b[^.?]*\bwhat\b",
    "figurative verb": r"\b(stands|stood|lies|dwells|speaks|spoke)\b",
}
TEST_NAME = {"not a statement": r"^(an?|the|what|whoever|nobody|nothing|and|or|but|nor|also|neither)_"}
QUOTED = r"`[^`]*`|\"[^\"]*\"|“[^”]*”"


def git(*args):
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout


def changed_lines(base):
    """The numbers of the lines added or changed since the common ancestor with `base`, by path."""
    options = ["-U0", "--no-ext-diff", "--no-color", "--src-prefix=a/", "--dst-prefix=b/", "--merge-base"]
    files, path = {}, None
    for line in git("diff", *options, base, "--", "*.rs", "*.py").splitlines():
        if line.startswith("+++ "):
            path = line[6:] if line.startswith("+++ b/") else None
        elif path and (m := re.match(r"@@ -\S+ \+(\d+)(?:,(\d+))? @@", line)):
            start = int(m[1])
            files.setdefault(path, set()).update(range(start, start + int(m[2] or 1)))
    return files


def passages(lines, python):
    """Yield `(first line, last line, text, patterns)` for each comment and each test name.

    The lines of one comment are joined into a single passage, so that a pattern can match across them.
    """
    comment, start, previous = [], 0, ""
    for number, line in enumerate(lines, 1):
        m = re.match(r"\s*#(?!!)\s?(.*)" if python else r"\s*//[/!]?\s?(.*)", line)
        text = m[1].strip() if m else ""
        if comment and not text:
            yield start, number - 1, " ".join(comment), COMMENT
            comment = []
        if text:
            start = start if comment else number
            comment.append(text)
        if python:
            test = re.match(r"\s*def test_(\w+)\(", line)
        else:
            test = "#[test]" in previous and re.match(r"\s*fn (\w+)\(", line)
        if test:
            yield number, number, test[1], TEST_NAME
        previous = line
    if comment:
        yield start, len(lines), " ".join(comment), COMMENT


def main():
    args = sys.argv[1:]
    if args in (["-h"], ["--help"]):
        return print(__doc__.strip())
    if len(args) > 1:
        sys.exit("check_language.py takes at most one argument; see --help")
    os.chdir(git("rev-parse", "--show-toplevel").strip())
    whole = git("ls-files", "-o", "--exclude-standard", "*.rs", "*.py").splitlines()
    changed = {}
    if args == ["--all"]:
        whole += git("ls-files", "*.rs", "*.py").splitlines()
    else:
        changed = changed_lines(args[0] if args else "HEAD")
    total = matches = 0
    for path in sorted({*whole, *changed}):
        if path.endswith(VOICED) or not os.path.exists(path):
            continue
        with open(path, encoding="utf-8") as f:
            lines = f.read().split("\n")
        for number, last, text, patterns in passages(lines, path.endswith(".py")):
            # Read whole passages, even if only one of their lines has changed.
            if path not in whole and changed[path].isdisjoint(range(number, last + 1)):
                continue
            total += 1
            plain = re.sub(QUOTED, "…", text)
            if reasons := [reason for reason, pattern in patterns.items() if re.search(pattern, plain)]:
                matches += 1
                print(f"{path}:{number}: {', '.join(reasons)}: {text[:160]}")
    print(f"language: {matches} of {total} comments and test names to reread")


if __name__ == "__main__":
    main()
