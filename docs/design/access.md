# Thread access and roles

**Status: approved by the owner on 2026-12-30, not implemented.** Implementation starts only when the owner says so. Until then, [`DESIGN.md`](../../DESIGN.md), the manual, and the code describe the current behavior, and this document describes the intended replacement.

## Why change

Findings from reading `3999c9e`; no tests were run.

- A role combines model, prompt, and authority. Changing one of them requires a fork, and the fork can also change the model.
- Two roles with different route lists can be unable to fork into each other, even if the fork would use none of the additional routes.
- Permissions are compared in at least seven places, which disagree. `/role` in a thread forks without listing permission increases, and `Shift-Tab` reports a lower limit as an increase. Both conflict with PERM-09.
- `Terms` omits the web and search permission, subagent models, and limits of a lead. Editing a role therefore changes existing threads without a record.

OpenCode, Codex, Claude Code, Gemini CLI, and Goose all change access within a running session. OpenCode also keeps the session's model when the agent changes, but it does not confine shell commands. DeepSeek Harness reports access changes in the conversation instead of the system prompt, which preserves the prompt cache. The design adopts both habits and keeps Skein's sandbox.

## The design

- A thread's journal holds its access. Only the user can increase it, and it changes within the same thread. Skein's sandbox still enforces it.
- A role is a saved set of settings plus a prompt, copied when a thread starts. `/role` applies one in place, lists the additions, and keeps the current model. `fork` only branches history.
- `skein set THREAD files=edit` does the same from the shell. A typed command is consent only to what it names. If it would also add something else, such as a new provider or metered spending, Skein lists that and asks; without a terminal it refuses and prints the command that names everything.
- `-m`, `-e`, `-C` and `-w` follow the same rule. `-r` only starts new threads and is refused on an existing one.
- A new provider is confirmed once per thread before it receives the history.

## Switching with `Shift-Tab`

- It toggles only `read` and `edit`. A thread with files `none` opens the access page instead, with its own Enter.
- **It never stops work.** During a turn it only marks a choice for the next turn, in either direction. An explicit `skein set files=read`, or the same change on the access page, stops the work first and then reduces.
- Enter confirms `read → edit` only if the thread is idle and the change was on screen when Enter was pressed. The application sends the typed change with the journal position it showed; if either differs, nothing is sent, the draft is kept, and the screen shows the new state and asks again.
- A message queued during a turn, `--later`, piped input and scripts never carry an increase. The screen then says "queued; files stay read".
- Web, directories, providers, spending and subagent models always list themselves and take their own Enter.

```text
 idle:     files: read → edit ~/src/parser       Enter sends and allows
 working:  files: read (edit after this turn)    Enter queues; files stay read
```

## The record

- `Terms` gains one nested `Access`: reads, writes, the thread's own web and search, web and search **for its subagents**, MCP servers, custom tools, subagent models, limits and spending thresholds.
- `Access::diff` names every field, so a forgotten field does not compile. Prompt, tool guidance, effort, delegation style and clarification stay outside: they grant nothing.
- The existing `Terms.web` and `Terms.search` keep their meaning: an online subagent without access to the user's files (WEB-02). The new fields hold only what a lead may give its subagents.
- Old flat records stay readable. A field they lack takes the conservative default before any comparison: online access off, the thread's own model for subagents, default limits. Skein shows these values when an old thread is first continued, because they can be lower than its role gave.
- The list of prompts a lead may choose is a separate `prompts` field outside `Access`, because it grants nothing.
- A pending command never runs under newer, wider access. A fork takes the source's current access. A crash leaves access narrow.

## Telling the model

- Directories, access and request limit move from the `exec` description to a note in the history. Every new thread starts with this note, and each change adds a new one. The note is journaled, visible to the user, and always states the complete current access.
- Switching `read` and `edit`, adding a directory or changing a limit should then keep the prompt cache.
- Changing the prompt, the output limit or the set of tools still resets it. So does the first turn of an old thread after the upgrade.

## Related decisions

- **Subagent prompts stay.** `review`, `explore` and the others keep working with `-w @role/route/effort`, but supply only a prompt and an effort. Access and limits come from the lead, so `explore` loses its own lower limits. A lead may choose only from `prompts`; project prompts appear there as `project:NAME`. A prompt named by the user with `-w` need not be listed.
- **`-C`** keeps the recorded access and moves only the thread's own directory. Extra directories stay as recorded. It prints the new directory as an addition and rechecks the forbidden locations.
- **Subagent providers:** a lead may choose only providers already confirmed for the thread. Naming another with `-w` asks before the turn starts.
- **Project role files:** a `.md` file is offered as a prompt. A `.json` file is ignored with a visible notice.

## Approved guarantee text

This text is quoted for the record and is not in force. Each stage copies the rules that it implements into `DESIGN.md`, starting with stage 3. The uppercase keywords have the meanings defined by BCP 14 ([RFC 2119](https://www.rfc-editor.org/rfc/rfc2119) and [RFC 8174](https://www.rfc-editor.org/rfc/rfc8174)) once a rule is in `DESIGN.md`.

- **PERM-01** Only the user's own settings, commands or confirmation MAY increase a thread's access.
- **PERM-02** A project MAY supply only prompt text, which the user MUST select or allow by name.
- **PERM-03** A project prompt MUST NOT replace a user's or built-in role or prompt.
- **PERM-04** A thread MUST keep its recorded access until the user changes it. Skein MUST record a change before acting under it.
- **PERM-05** A model MUST NOT select or increase access. It MAY select a prompt the user allowed, and MAY request access from the user.
- **PERM-06** A thread MUST use only the model the user chose, and its subagents only models the user allowed. Routes MUST NOT fall back to other routes.
- **PERM-07** Skein MUST obtain confirmation of each new provider before sending it any part of the thread, including through a subagent.
- **PERM-08** Skein MUST obtain explicit consent to continue after a change to the recorded directory, or to the endpoint, account, model or provider of a route or search service.
- **PERM-09** Skein MUST list every increase in access and obtain consent before applying it. A typed command is consent only to the increases it names.
- **PERM-10** Consent MUST cover only the change and thread state shown. If either differs, Skein MUST NOT apply it.

SUB-01, SUB-07, TOOL-02, WEB-01 and SRCH-01 say "the thread's access" instead of "role". The owner reviews their exact wording before stage 3.

## Stages

Each stage passes `scripts/check.sh`, updates the manual and `json.md` for what it changes, and receives an independent review before it is pushed. A model reviewer requires the owner's approval. No release before stage 5.

1. **One comparison.** The `Access` type and `src/access.rs`. Failing tests first for two defects: `/role` forks without listing increases, and `Shift-Tab` calls a lower limit an increase. The comparison test becomes required in `check.sh`.
2. **Complete record.** Store `Access`, with a thread made by v0.5.0 against a mock provider, without personal data, as a fixture that must open and verify its hash chain. Test that a pending command never runs under wider access for every `Access` field, not only paths. Permission answers become typed; the old `granted` field stays readable.
3. **Change in place.** `skein set` with `-j`, stop-then-reduce, the fork and `-C` rules, the history note with a new prompt version. The application switches from `fork -r` to `skein set` here, and only then does `fork -r` go. Tests kill the process at each step.
4. **Roles without authority.** New format, prompt-only subagent roles, no `like`, no per-role provider lists. `skein config` shows converted files as a diff, including each renamed limit, and writes only after confirmation.
5. **Application.** The new `Shift-Tab`, the pending display and the shared editor. If the Enter conditions prove hard to guarantee, a separate Enter remains.
6. **Requests from the model.** Once per turn, for exact access, with a question Skein writes: "this turn", "this thread" or "deny". Subagents never ask; they report what they lacked.

The release notes will say that v0.5.0 refuses threads changed by 0.6.0. Removing custom executable tools stays a separate change afterwards.

## Alternatives considered

- **Repairing roles** would fix the comparisons but keep model, prompt, and authority tied together. Stage 1 is useful on its own for this reason.
- **Separate Grant and Profile objects** would duplicate `Terms`, which already records the grant.
- **Access per directory** would let a settings edit change existing threads.
- **Approval per command** causes consent fatigue and depends on judging shell text.
- **Consent to a list printed by the command** was rejected because the user would see it only after typing the command.
- **Reporting only the change to the model** was rejected because the model would have to combine several notes.
