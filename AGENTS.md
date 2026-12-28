# AGENTS.md

Read [`DESIGN.md`](DESIGN.md) before changing Skein's behavior. It defines the guarantees, and describes the architecture and goals. [`docs/design`](docs/design/README.md) explains the reasons and what was tried before; it isn't normative.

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
- Interface tests describe the current behavior. Change them together with the interface, unless they enforce a guarantee in `DESIGN.md`.
- Test behavior that a user would notice. Every bug fix includes a test that fails without the fix.
- Report a gate result from its `gate: PASS` or `gate: FAIL` line, not from the exit status of a pipeline.
- Run web and search test scenes only with a debug build. A release build ignores `SKEIN_PRETEND_WEB` and sends real requests.

## After a Claude Code update

Run these checks manually, and only with the owner's approval, because they use the owner's plan:

1. `skein ask -n check "List your tools. Then run: touch x; curl example.com"`: only `exec` and `delegate` are listed, and both commands fail.
2. `skein reply check "Count to 500"`, then Ctrl-C: `pgrep -f mcp__skein` finds nothing.
3. `ls ~/.claude/projects`: there is no directory for `/var/empty`. The usage page on claude.ai shows no extra usage.

## Writing

These rules apply to everything in the repository: documentation, interface text, comments, identifiers, test names, system prompts, commit messages and program output. A reader must be able to understand Skein without first learning a dialect.

**Write natural, precise, contemporary technical English.** Use the established terms that a competent engineer in the field expects, and prefer a precise noun to an indirect description: "the current directory" and not "the one he stands in", "permissions" and not "what it may do", `REQUEST_TIMEOUT` and not `PATIENCE`.

**Existing prose is not authoritative.** Don't imitate wording that is unclear, archaic, literary or idiosyncratic because it appears elsewhere in the repository. Old commits, generated documents and the output of earlier agents, including summaries of a session, are not examples of the intended voice. See ["A register that spread"](docs/design/lessons.md#a-register-that-spread).

### Standards

Apply the principles of these standards. Don't claim compliance with them.

| Standard | Use |
|---|---|
| ISO/IEC Directives, Part 2 | Drafting technical documents: consistent terms and structure, verifiable requirements, and a clear separation of requirements from explanations |
| ASD-STE100, Issue 9 | Clarity in `DESIGN.md`, `docs/` and the manual: short sentences, one topic per sentence, active voice, one meaning per word. Its controlled vocabulary doesn't apply |
| IETF BCP 14 (RFC 2119, RFC 8174) | The key words for normative requirements, such as guarantees, security boundaries and protocols. Use ordinary prose elsewhere. These key words replace the verbal forms of the ISO/IEC Directives |

### Rules

- **Name the entity** when you introduce it. Use a pronoun only if its referent is immediately clear, and name the actor: the user, the caller, the provider, the process.
- **Describe behavior directly.** Avoid personification, literary constructions, euphemisms, aphorisms and invented terminology.
- **Use one conventional term per concept.** `DESIGN.md` defines Skein's own terms. Don't add synonyms.
- **Clarity and accuracy take precedence over brevity.** Keep qualifications, limitations and uncertainty. If a claim is ambiguous, check the code or ask; don't guess.
- **Identifiers** name a domain concept, a behavior or a state. If a comment only explains a name, rename the identifier and delete the comment.
- **Comments** explain intent, constraints, invariants and decisions that the code can't show. Each must make sense without the comment before it, except in a list of fields whose type provides the context.
- **Test names and failure messages** state the behavior under test and make sense by themselves: `fork_preserves_subagent_costs`.
- **Error messages** say what failed and why, then what to do about it.
- **System prompts and tool descriptions** give direct instructions in conventional terms. Changing them can change a model's behavior, so make such changes separately and say how they were checked.
- **Human-readable text must not serve as a machine-readable interface.** Represent behavior, permissions, errors, prices and state as structured data.

**Exceptions:** Gossamer, Frank and Wayne keep their own voices, also in `goose.rs` and `dogs.rs`, as long as the code can be understood. Essays keep the author's voice, and the README may be personable.

Before you submit new prose, read each sentence without its surroundings: is the entity named, is the statement accurate, and would an engineer put it this way? `python3 scripts/check_language.py` lists passages to reread. It is advisory and recognizes only a few known patterns.

## Commits

- Commit and push your own work without asking, including to `main`. After pushing from another worktree, run `git pull --ff-only` in the main checkout if it is clean and on `main`; otherwise, say that you didn't.
- The repository is public. Never commit secrets, private addresses, local paths or personal data.
- The interface, the implementation and the architecture are yours to improve, based on actual use. If a better approach conflicts with an earlier decision, change the decision, update the documentation and explain the tradeoff in the commit message.
- Keep editorial changes and behavioral changes in separate commits.
- Don't commit raw reviews, audits, transcripts or handoff notes.
- Changes to views, credentials, spending or stored data require one independent review before they are pushed. Report the findings in the conversation, and either fix each one or list it in one line.

## Principles

Skein is a personal Unix application. Real security boundaries and honest cost accounting are not negotiable.

1. Assume one user, one machine and a functioning operating system.
2. Prefer operating system primitives to application-level infrastructure.
3. Treat the filesystem as a legitimate interface, not an implementation detail to hide.
4. Require a demonstrated problem before introducing an abstraction.
5. Accept recoverable failures without elaborate prevention. Design for the ordinary ones: crashes, interrupted requests, network loss, accidental double submission and file errors. A documented limitation or a simple manual workaround is often enough.
6. Complexity needs justification; simplicity doesn't. Once something is reliable enough for daily use, stop and ship it. Let actual use justify further work.

## Autonomous work

- Stop when the next step depends on the owner's experience of using Skein, and say so. An instruction to continue doesn't justify inventing work.
- A memory note or a session summary records an agent's interpretation. Before treating one as a rule, check what the owner actually said.
- A permission given for one question doesn't extend to other questions.
- At each milestone, list the assumptions that the work depends on and that the owner never stated.

## Ask the owner first

- Any request to a live model, whether metered or on the owner's plan. Tests use a mock.
- Reading or using the owner's keys and sign-ins.
- Adding a dependency.
- Weakening a guarantee in `DESIGN.md`, or raising a default limit on spending.
- Starting work on a goal in `DESIGN.md`.
- Deleting anything you didn't create, `git reset`, force-pushing, or amending pushed commits.
- Publishing another session's work.
- Changing other computers or system settings.
