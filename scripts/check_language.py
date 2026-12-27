#!/usr/bin/env python3
"""List comments and test names that are worth rereading. Advisory: a match never fails anything.

usage: scripts/check_language.py [REVISION | --all]     default: changes since HEAD, including new files

The patterns come from the literary style that this repository had until 2026-12-26. They detect that style
reliably, but not unclear identifiers, and only about a third of the comments that needed a rewrite after the
first cleanup. A match is a reason to reread a sentence, not to avoid a word. See "Writing" in AGENTS.md.
"""
import re
import subprocess
import sys

VOICED = ("goose.rs", "dogs.rs")  # The animals keep their voices.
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


def added_lines(base):
    """The lines added since `base`: {path: {line number: text}}."""
    files, path, number = {}, None, 0
    for line in git("diff", "-U0", "--no-ext-diff", "--no-color", base, "--", "*.rs", "*.py").splitlines():
        if line.startswith("+++ "):
            path = line[6:] if line.startswith("+++ b/") else None
        elif m := re.match(r"@@ -\S+ \+(\d+)", line):
            number = int(m[1])
        elif line.startswith("+") and path:
            files.setdefault(path, {})[number] = line[1:]
            number += 1
    return files


def passages(lines, python):
    """Yield (line number, text, patterns) for each comment, with its lines joined, and each test name."""
    comment, start, previous = [], 0, None
    for number, line in sorted(lines.items()):
        m = re.match(r"\s*#(?!!)\s?(.*)" if python else r"\s*//[/!]?\s?(.*)", line)
        text = m[1].strip() if m else ""
        if comment and (not text or number - 1 != previous):
            yield start, " ".join(comment), COMMENT
            comment = []
        if text:
            start = start if comment else number
            comment.append(text)
        if python:
            test = re.match(r"\s*def test_(\w+)\(", line)
        else:
            test = "#[test]" in lines.get(number - 1, "") and re.match(r"\s*fn (\w+)\(", line)
        if test:
            yield number, test[1], TEST_NAME
        previous = number
    if comment:
        yield start, " ".join(comment), COMMENT


def main():
    args = sys.argv[1:]
    if len(args) > 1 or args[:1] in (["-h"], ["--help"]):
        sys.exit(__doc__)
    paths = git("ls-files", "-o", "--exclude-standard", "*.rs", "*.py").splitlines()
    files = {}
    if args == ["--all"]:
        paths += git("ls-files", "*.rs", "*.py").splitlines()
    else:
        files = added_lines(args[0] if args else "HEAD")
    for path in paths:
        with open(path, encoding="utf-8") as f:
            files[path] = dict(enumerate(f.read().splitlines(), 1))
    total = matches = 0
    for path, lines in sorted(files.items()):
        if path.endswith(VOICED):
            continue
        for number, text, patterns in passages(lines, path.endswith(".py")):
            total += 1
            plain = re.sub(QUOTED, "…", text)
            if reasons := [reason for reason, pattern in patterns.items() if re.search(pattern, plain)]:
                matches += 1
                print(f"{path}:{number}: {', '.join(reasons)}: {text[:160]}")
    print(f"language: {matches} of {total} comments and test names to reread")


if __name__ == "__main__":
    main()
