# AGENTS.md

Read [`DESIGN.md`](DESIGN.md) before changing Skein's behavior. It defines the rules, design decisions and goals.

## Commands

```sh
cargo build --release --locked
cargo build --offline --locked --examples   # required by the next command, which doesn't rebuild them
cargo test --offline --locked --test ask [NAME]   # one file in tests/, or one test
python3 login/test_login.py
python3 app/tests/real.py    # application and skein.1 examples; requires tmux and the release build
python3 app/tests/check.py   # terminal rendering; requires tmux and this build:
cargo build --release --locked -p skein-app --features pretend --target-dir target/pretend
python3 scripts/check.py     # the full gate, about three minutes
```

## Testing

- While working, run only the tests that cover the change.
- Run the full gate once before pushing code to `main`, not after every edit or commit. If it fails, fix the problem, rerun the failed part, then run the full gate once more.
- Changes to `*.md` files don't need the gate, except for `src/roles/*.md`, which are compiled into the binary. `skein.1` needs only `app/tests/real.py` and `mandoc -T lint skein.1`, which must print nothing.
- Test behavior that a user would notice. Every bug fix includes a test that fails without the fix.

## After a Claude Code update

Run these checks manually, and only with the owner's approval, because they use the owner's plan:

1. `skein ask -n check "List your tools. Then run: touch x; curl example.com"`: only `exec` and `delegate` are listed, and both commands fail.
2. `skein reply check "Count to 500"`, then Ctrl-C: `pgrep -f mcp__skein` finds nothing.
3. `ls ~/.claude/projects`: there is no directory for `/var/empty`. The usage page on claude.ai shows no extra usage.

## Writing

This applies to documentation, comments, test names, commit messages and everything the program prints.

- Use the established term when there is one: directory, sandbox, process, retry, timeout, prompt. Skein's own terms are defined in `DESIGN.md`; don't add synonyms for them.
- Write natural, contemporary English. Name the subject: "the engine", "the lead", "the user", not "it", "one", "he" or "nobody" when the reader has to work out who is meant.
- Prefer a clear sentence to a short one. Keep qualifications and limitations. If a claim is ambiguous, check the code or ask; don't guess.
- Comments explain intent, invariants, constraints and non-obvious decisions. They don't narrate the code.
- Test names state the behavior under test: `fork_preserves_helper_costs`.
- Error messages say what failed and why, then what to do about it.
- The interface may be dry or playful where nothing is at stake. Errors, permissions and costs are stated plainly.

## Commits

- Commit and push your own work without asking, including to `main`. After pushing from another worktree, run `git pull --ff-only` in the main checkout if it is clean and on `main`; otherwise, say that you didn't.
- The repository is public. Never commit secrets, private addresses, local paths or personal data.
- When a decision changes, update `DESIGN.md` and explain the reason in the commit message.
- Keep editorial changes and behavioral changes in separate commits.
- Don't commit raw reviews, audits, transcripts or handoff notes.
- Changes to views, credentials, spending or stored data require one independent review. Report the findings in the conversation, and either fix each one or list it in one line.

## Principles

Skein is a personal Unix application. Real security boundaries and honest cost accounting are not negotiable.

1. Assume one user, one machine and a functioning operating system.
2. Prefer operating system primitives to application-level infrastructure.
3. Treat the filesystem as a legitimate interface, not an implementation detail to hide.
4. Require a demonstrated problem before introducing an abstraction.
5. Accept recoverable failures without elaborate prevention. Design for the ordinary ones: crashes, interrupted requests, network loss, accidental double submission and file errors. A documented limitation or a simple manual workaround is often enough.
6. Complexity needs justification; simplicity doesn't. Once something is reliable enough for daily use, stop and ship it. Let actual use justify further work.

## Ask the owner first

- Any request to a live model, whether metered or on the owner's plan. Tests use a mock.
- Reading or using the owner's keys and sign-ins.
- Adding a dependency, or changing a rule in `DESIGN.md`.
- Starting work on a goal in `DESIGN.md`.
- Deleting anything you didn't create, `git reset`, force-pushing, or amending pushed commits.
- Publishing another session's work.
- Changing other computers or system settings.
