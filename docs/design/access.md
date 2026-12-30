# Thread access and roles

**Status: approved by the owner on 2026-12-30, not implemented.** Implementation starts only when the owner says so. Until then, [`DESIGN.md`](../../DESIGN.md), the manual, and the code describe the current behavior, and this document describes the intended replacement.

## Why change

Findings from reading `3999c9e`; no tests were run.

- A role combines model, prompt, and authority. Changing one of them requires a fork, and the fork can also change the model.
- Two roles with different route lists can be unable to fork into each other, even if the fork would use none of the additional routes.
- Permissions are compared in at least seven places, which disagree. `/role` in a thread forks without listing permission increases, and `Shift-Tab` reports a lower limit as an increase. Both conflict with PERM-09.
- `Terms` omits the web and search permission, subagent models, and limits of a lead. Editing a role therefore changes existing threads without a record.

- The route rule protects little, because a route can be added to the role and the thread continued. The effective protection is PERM-07, which identifies a new provider before it receives the history.
- A fork is not technically required. `-C` already appends new `Terms` to an existing thread, and undo already uses the `Terms` in force at each change.

The comparisons are in `role::build`, `additional_permissions`, `Terms::next`, `fork`, `evaluate_specialist` with `Lead::prepare` and `may_send`, the recheck in `run_subagent`, and `describe_role_transition` in the application.

## Other harnesses

These statements come from documentation and source read on 2026-12-30. The programs were not run.

- **OpenCode** changes the agent with `Shift-Tab` in the same session, from the next model call. The session stores its model separately. Its `plan` agent denies the edit tools, but shell commands run with the user's full authority. A subagent uses its own permissions, not a subset of its parent's. Users reported subagents editing files in plan mode ([#26514](https://github.com/anomalyco/opencode/issues/26514)).
- **Codex** changes the permission profile within a session. Its model can request exact additional access for the turn, which is the default, or the session. One open report says that the picker showed a change that did not take effect ([#52458](https://github.com/openai/codex/issues/52458)). Skein therefore displays only recorded access as current.
- **DeepSeek Harness** appends a note to the history when access changes. With its earlier system prompt edits, only 256 tokens stayed cached and about 14,700 were not. Its subagents cannot ask for approval.
- **Claude Code and Gemini CLI** cycle modes with `Shift-Tab` in a running session. **Goose** keeps existing sessions unchanged when the default changes.
- **Pi** has no approvals and states that isolation must come from the operating system or a container.

OpenCode, Codex, Claude Code, Gemini CLI, and Goose all change access within a running session. OpenCode also keeps the session's model when the agent changes, but it does not confine shell commands. DeepSeek Harness reports access changes in the conversation instead of the system prompt, which preserves the prompt cache. The design adopts both habits and keeps Skein's sandbox.

## The design

- A thread's journal holds its access. Only the user can increase it, and it changes within the same thread. Skein's sandbox still enforces it.
- A role is a saved set of settings plus a prompt, copied when a thread starts. `/role` applies one in place, lists the additions, and keeps the current model. `fork` only branches history.
- `skein set THREAD files=edit` does the same from the shell. A typed command is consent only to what it names. If it would also add something else, such as a new provider or metered spending, Skein lists that and asks; without a terminal it refuses and prints the command that names everything.
- `-m`, `-e`, `-C` and `-w` follow the same rule. `-r` only starts new threads and is refused on an existing one.
- A new provider is confirmed once per thread before it receives the history.

### Settings

- **Model:** any configured route, chosen independently of the role.
- **Files:** `none`, `read`, or `edit` for the thread's directory, plus optional additional readable directories.
- **Online:** web access on or off, and one search service or none. Both work only through subagents without access to the user's files.
- **Subagent models:** an explicit list. If it is absent, only the thread's own model.
- **Limits:** requests, time, commands, and spending, copied into the thread.
- **Behavior:** prompt, effort, delegation style, clarification, and tool guidance. These grant no access.

Every role starts from the built-in `look` settings and overrides individual keys, so `like` is not needed:

```json
{ "model": "claude", "files": "edit", "web": true,
  "also_read": ["~/.cargo/registry"],
  "subagents": ["claude", "local"],
  "limits": { "requests": 40, "commands": 80, "minutes": 30, "command_seconds": 300 },
  "system_prompt": "You are a software engineering assistant." }
```

The converter maps `max_requests` to `requests`, `max_tool_calls` to `commands`, `max_wall_seconds` to `minutes`, and `view.timeout_seconds` to `command_seconds`. It must not round a limit up.

### Command line

```console
$ skein ask "Why does the parser drop the last token?"
$ skein set parser                    # show each value and when it was set
$ skein set parser files=edit         # allow changes in the thread's directory
$ skein reply parser "Fix it."        # same thread, model, and history
$ skein set parser model=claude       # list a new provider and ask
$ skein set parser files=read         # stop running work, then reduce
$ skein fork -b 3 parser              # only branch the history
```

### Application

`/role` lists only the additions that a role would make. The two-column editor remains, with four groups: Model, Access, Subagents, and Limits. The same page edits a thread or a saved role. A new thread needs no additional confirmation, because its access is visible before Enter. If a command fails because the thread is read-only, the status line suggests `Shift-Tab`.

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

## Difficult cases

- **Historical data:** a new provider receives everything in the thread. Reducing file access does not remove what was already read, and the interface says so.
- **Web access after private work:** WEB-02, WEB-06, and SRCH-02 stay unchanged. They depend on the whole journal, not on a role.
- **Forks before a reduction:** `fork -b` also takes the source's current access. Otherwise, branching earlier would restore revoked access.
- **Reducing during work:** Skein stops the worker and its subagents, takes the writer lock, appends the record, and then reports success. If a step fails, it reports that the reduction did not happen.
- **Crashes:** an incomplete increase is discarded. An incomplete reduction was never reported as done. An interrupted action keeps an unknown outcome and is not repeated.
- **Continued subagents:** they stay within the lead's current access, not the access at their start.
- **External tools:** the thread names the servers it may use. `skein mcp revoke` still blocks all threads at the next call.
- **Spending:** raising a limit or adding a metered subagent model is an increase. Thresholds still include costs from before a fork.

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

This text is quoted for the record and is not in force. Each stage moves the rules that it implements into `DESIGN.md`, with tests that cite their IDs, starting with stage 2. A link then replaces the moved text here. The uppercase keywords have the meanings defined by BCP 14 ([RFC 2119](https://www.rfc-editor.org/rfc/rfc2119) and [RFC 8174](https://www.rfc-editor.org/rfc/rfc8174)) once a rule is in `DESIGN.md`.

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

CMD-01, SUB-01, SUB-07, TOOL-02, WEB-01, and SRCH-01 say "the thread's access" instead of "role". The owner reviews their exact wording before stage 3.

The rules in JRN, COST, CTX, DEL, and WORK, and WEB-02 to WEB-09, stay unchanged, except the words "role prompt" in WEB-02, which follow the new definition of Role. In CMD, only CMD-01 changes its wording, because it refers to roles.

## Removals

- The settings `like`, `routes`, `preferred_model`, `delegate_roles`, `auto_delegate`, `allow_project_roles`, and `view`.
- `fork -r`, errors about changed roles, `-C` as a way to accept changed permissions, offers to allow a route in a role, and the permission intersections of specialists.
- The special cases for starting in the home directory. Such a thread starts with files `none`, which is displayed.

## Migration

- Stored threads are neither rewritten nor moved. Their recorded paths, tools, and route stay in force. The role in the directory name becomes a label.
- A lead's web and search permission was never recorded, so both are off in old threads until the user enables them.
- `skein config` shows the converted role files as a diff and writes only after confirmation. It lists the effective subagent models explicitly, so that conversion changes nothing silently.
- The release is 0.6.0, with new JSON document versions.

## Stages

Each stage passes `scripts/check.sh`, updates the manual and `json.md` for what it changes, and receives an independent review before it is pushed. A model reviewer requires the owner's approval. No release before stage 5.

1. **One comparison.** The `Access` type and `src/access.rs`. Regression tests cover two defects: `/role` forks without listing increases, and `Shift-Tab` calls a lower limit an increase. Existing fixes are verified and moved to the shared comparison. The comparison test becomes required in `check.sh`.
2. **Complete record.** Store `Access`, with a thread made by v0.5.0 against a mock provider, without personal data, as a fixture that must open and verify its hash chain. Test that a pending command never runs under wider access for every `Access` field, not only paths. Permission answers become typed; the old `granted` field stays readable.
3. **Change in place.** `skein set` with `-j`, stop-then-reduce, the fork and `-C` rules, the history note with a new prompt version. The application switches from `fork -r` to `skein set` here, and only then does `fork -r` go. Tests kill the process at each step.
4. **Roles without authority.** New format, prompt-only subagent roles, no `like`, no per-role provider lists. `skein config` shows converted files as a diff, including each renamed limit, and writes only after confirmation.
5. **Application.** The new `Shift-Tab`, the pending display and the shared editor. If the Enter conditions prove hard to guarantee, a separate Enter remains.
6. **Requests from the model.** Once per turn, for exact access, with a question Skein writes: "this turn", "this thread" or "deny". Subagents never ask; they report what they lacked.

The release notes will say that v0.5.0 refuses threads changed by 0.6.0. Removing custom executable tools stays a separate change afterwards.

## Performance

Correctness, security, and accurate accounting take precedence, as `DESIGN.md` states. Within those limits, the redesign must not undo the improvements in the [performance review](performance.md), and it should remove work.

- **One pass over the journal:** `Thread::terms` searches backward through the records at each call, and `Thread::next` searches again. The current and earlier access should be derived once during replay and reused while the journal is unchanged.
- **One resolution of settings:** a thread continues from its journal, so it does not need to resolve its role. Removing `like`, per-role route lists, and specialist intersections also removes the repeated role and route resolution that the review lists as remaining work.
- **No process for a comparison:** the engine reports a thread's current access in the document that the application already reads. Marking a choice with `Shift-Tab` starts no process and does not read the journal again.
- **Linear comparison:** `Access::diff` takes time proportional to the sizes of the two values, except for path containment, where the lists are short. Containment compares the recorded canonical paths as text; a consent check does not resolve paths on disk.
- **Fewer uncached tokens:** the access note keeps the request prefix unchanged when files or limits change. This affects cost, energy, and time, and the three are measured separately. Recorded cached tokens (COST-08) will confirm or refute this in real use.
- **Idle use stays at zero:** access changes need no daemon, timer, or polling.

Stages 2, 3, 4, and 5 are compared with release builds of the preceding commit: replay of a large journal, `skein list`, `show -j`, start of a turn, and a switch in the application. Tests count journal reads and process starts instead of asserting times. A regression is investigated as a defect, as [`AGENTS.md`](../../AGENTS.md) requires, and resolved before the next stage.

## Open questions and risks

These points were added after the approval. They do not change the approved guarantee text.

### Details to settle

- **Directory:** `Access` does not list the thread's directory. The directory can stay in `Terms`, but consent and the check of pending commands must compare it, as the current check does.
- **Increases:** stage 1 defines for each field what counts as an increase. Paths are compared by containment of the recorded canonical paths, not by equality. A missing limit or spending threshold never counts as lower than a recorded one.
- **Time limits:** roles store seconds, and the example uses minutes. Some values cannot be converted exactly. Keeping seconds avoids this; the example and the converter mapping should use seconds.
- **Stages 2 and 3:** roles keep their authority until stage 4. From stage 2, the recorded access already takes precedence over a later edit of the role.
- **Old records:** whether the flat `Terms` fields are accepted only when reading and every new record writes `Access`, or both shapes may be written to old threads.
- **Old threads and limits:** taking the default limits for a record that lacks them can raise a limit the old role set lower. Migration can take the lower of the old role's limit and the default, because the role files still exist then.
- **Increasing during work:** an explicit increase from another terminal while the worker has a journaled command pending is not covered by the reduction rule. Either the increase waits for the turn or the pending command does not run.
- **Provider confirmation:** the design replaces per-role provider lists with confirmation of each new provider for a thread. Where the confirmation is recorded, whether a fork inherits it, and how a new thread's first send and a subagent's first use obtain it are not yet specified.
- **New thread and provider confirmation:** whether choosing the model on the new-thread screen is the confirmation that PERM-07 requires before the first send, or whether the first send asks.
- **Subagent models and providers:** a role's subagent list allows models; a provider still needs confirmation before it receives thread material. The first subagent on an unconfirmed provider asks.
- **Stage 6 record:** "this turn" is a scoped grant with an expiry. Either reserve it in the record design or state that stage 6 adds a record type. A message queued during a turn joins that turn, so the permission ends with the turn, not with the next message.
- **`-C` display:** moving the thread's own directory removes the old one from the view. The diff should show the removal as well as the addition.
- **`skein set` names:** the syntax for naming a spending threshold or a provider when the command has to print the command that names everything.
- **PERM-01:** "settings" seed new threads; existing threads change only by command or confirmation. The wording needs review before the rule moves.
- **Missing text:** the new wording of CMD-01, SUB-01, SUB-07, TOOL-02, WEB-01, and SRCH-01, and the words "role prompt" in WEB-02, are not written. The definition of "Role", REQ-05, and the architecture sections about permissions, roles, and routes also need review. The owner reviews all of it before stage 3.
- **Rule numbers:** the new PERM-04 states a different rule, and `DESIGN.md` forbids reusing a retired ID. The proposal is to retire PERM-04 and give the new rule the next unused number. PERM-02, PERM-03, and PERM-06 keep their subjects and numbers. The new rule lands with stage 2, when recorded access takes precedence over the role. The owner decides this with the missing text.

### Unverified assumptions

- The benefit for the prompt cache is inferred from the measurement in DeepSeek Harness and from Skein's code. It has not been measured in Skein.
- The original findings come from reading code. No Skein tests were run for them.

### Compatibility risks

- Published prompt versions are frozen, because they verify the hashes of recorded requests. The history note needs a new version.
- `Terms.web` identifies an online subagent without access to the user's files. Using it for a lead's permission would violate WEB-02.
- The user's role files are never converted without confirmation.

## Alternatives considered

- **Threads own access (chosen):** one record and one comparison, without a live link to settings. The cost is that a role can no longer exclude a provider permanently. Confirming each new provider replaces that protection.
- **Repairing roles** would fix the comparisons but keep model, prompt, and authority tied together. Stage 1 is useful on its own for this reason.
- **Separate Grant and Profile objects** would duplicate `Terms`, which already records the grant.
- **A consent envelope with manifests, hashes, scopes, and expiry** would add several objects. Typed values and a journal position bind consent without them.
- **Access per directory** would let a settings edit change existing threads.
- **Approval per command** causes consent fatigue and depends on judging shell text.
- **Consent to a list printed by the command** was rejected because the user would see it only after typing the command.
- **Reporting only the change to the model** was rejected because the model would have to combine several notes.
