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
  "limits": { "requests": 40, "commands": 80, "seconds": 1800, "command_seconds": 300 },
  "system_prompt": "You are a software engineering assistant." }
```

The converter maps `max_requests` to `requests`, `max_tool_calls` to `commands`, `max_wall_seconds` to `seconds`, and `view.timeout_seconds` to `command_seconds`. It must not round a limit up.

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
- **It never stops work.** During a turn it only marks a choice for the next turn. Once the thread is idle, a marked reduction applies by itself, and a marked increase asks for Enter (PERM-14). An explicit `skein set files=read`, or the same change on the access page, stops the work first and then reduces.
- Enter confirms `read → edit` only if the thread is idle and the change was on screen when Enter was pressed. This Enter only changes the access. It does not send the draft, which stays in the input line. The application sends the typed change with the journal position it showed; if either differs, nothing changes, and the screen shows the new state and asks again.
- A message queued during a turn, `--later`, piped input and scripts never carry an increase. The screen then says "queued; files stay read".
- Web, directories, providers, spending and subagent models always list themselves and take their own Enter.

```text
 idle:     Allow parser to change files?                        Enter allows
 working:  files: read (Enter confirms edit after this turn)    files stay read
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

The owner approved moving these rules into [DESIGN.md](../../DESIGN.md#permissions-and-consent), retiring the old fork-required `PERM-04`, and assigning the recorded-access rule `PERM-13`. The rules in JRN, COST, CTX, DEL, and WORK, and WEB-02 to WEB-09, stay unchanged, except the words "role prompt" in WEB-02, which follow the new definition of Role. In CMD, only CMD-01 changes its wording, because it refers to roles.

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

These points were added after approval. The implementation resolves them as follows; the approved guarantee text is in `DESIGN.md`.

### Resolved decisions

- **Directory:** The directory stays in `Terms`. Consent and the pending-command check compare it separately; `Access` does not include it. Moving the directory with `-C` records the new directory and complete access note, so the removed old path is absent from the displayed access.
- **Increases:** `Access::diff` names every field and compares paths by containment of recorded canonical paths. A noncanonical path never counts as covered. Missing limits or thresholds take conservative defaults and never count as lower than a recorded value.
- **Time limits:** Roles store seconds. The converter maps `max_wall_seconds` to `seconds` and `view.timeout_seconds` to `command_seconds` without rounding up. The manual example uses seconds.
- **Old records:** Flat `Terms` fields are accepted only when reading old journals. Every new `Terms` record writes `Access`. `legacy` records clamp the conservative defaults against the role limits when the thread is first continued.
- **Old threads and limits:** `clamp_legacy_access` takes the lower of the default and the role limit when the role file is still available. If the role is gone, the conservative defaults stay.
- **Increasing during work:** A pending command never runs under newer or wider access or a different directory. The replay check in `journal.rs` compares the terms before and after the pending intent and forces a new model call instead of executing the pending command.
- **Provider confirmation:** Confirmed providers are recorded in `Terms.confirmed_providers` with a protocol version. The lead's first provider is confirmed on its first send; a fork copies the recorded confirmations. A new provider requires explicit consent (`--provider`, `skein set THREAD provider=...`, or a terminal question) before it receives any part of the thread. Subagent providers must already be confirmed for the thread; model-chosen offers on unconfirmed providers are excluded, and user `-w` names ask or require `--provider`. Entries written by older journals without the current protocol version are trusted only when a non-`not_sent` model receipt proves the provider received the thread.
- **New thread and provider confirmation:** Choosing the model for a new thread is the user's choice of its lead provider, and the first send records that provider as confirmed. A provider added later asks once for the thread.
- **Subagent models and providers:** A role's `subagents` list allows models, not providers. A model-chosen subagent on an unconfirmed provider is not offered; naming one with `-w` asks before the turn starts, or requires `--provider` without a terminal.
- **`-C` display:** Moving the thread's own directory removes the old path from the recorded access and prints the new directory as an addition; the complete access note shows that the old path is gone.
- **`skein set` names:** `provider=PROVIDER`, `metered=yes`, `stop=AMOUNT`, and `warn=AMOUNT` name the settings that a non-interactive refusal must include. The refusal prints a command that names every disclosure and change.
- **PERM-01 and missing text:** The owner approved moving the access guarantees into `DESIGN.md`, retiring the old `PERM-04`, assigning `PERM-13` to recorded access, and updating the related rule and architecture text. `DESIGN.md` now defines Role as a saved preset copied into a thread.
- **Rule numbers:** Old fork-required `PERM-04` is retired and not reused. The recorded-access rule is `PERM-13`. `PERM-02`, `PERM-03`, and `PERM-06` keep their numbers and subjects.
- **Role previews and default model:** A role's default model is part of its saved preset. Previewing or editing a role lists a default model change that makes new threads spend money or send to another recipient. `--from` compares what applying a role to an existing thread allows; applying a role keeps the thread's model, so it excludes the default model difference. `role -s` changes the saved preset and requires terminal confirmation for additional permissions; `--preview` lists gains without writing, and `--accept-permissions` accepts gains already confirmed by the application.
- **Role model selection in the application:** Choosing a route for an existing thread confirms each new provider and metered-spending change with a second Enter, then carries that exact confirmation to `skein model`. The application no longer accepts metered spending or infers a provider silently. All configured routes are listed independently of roles.
- **Project prompts:** Project `.md` files remain inspectable prompt-only roles, but a specialist prompt must use the canonical `project:NAME`; a bare project name is rejected when resolving prompts. Built-in names never fall through to project prompts even when the user's look role is missing.
- **Default route and conversion:** Role display, previews, and execution share one effective default route: the role's chosen route or the first readable configured route. On systems without sandboxing, roles default to files none. Conversion leaves a legacy role unchanged with a notice unless its view is exactly representable, including reading the thread directory.
- **Instruction reads:** Instruction loading canonicalizes authorized roots, fails closed when repository metadata cannot be read, and opens each file below an authorized root with no-follow directory descriptors.

### Remaining future work

- **Stage 6 record:** Requests from the model for exact access ("this turn", "this thread", or "deny") are not part of v0.6.0. A future stage that adds them must define the scoped grant record and expiry. A message queued during a turn joins that turn, so a turn-scoped permission ends with the turn.
- **Prompt cache measurement:** The cache benefit is inferred from the design and DeepSeek Harness measurements. Skein records cached tokens (COST-08), but a controlled real-provider measurement remains future work.

## Alternatives considered

- **Threads own access (chosen):** one record and one comparison, without a live link to settings. The cost is that a role can no longer exclude a provider permanently. Confirming each new provider replaces that protection.
- **Repairing roles** would fix the comparisons but keep model, prompt, and authority tied together. Stage 1 is useful on its own for this reason.
- **Separate Grant and Profile objects** would duplicate `Terms`, which already records the grant.
- **A consent envelope with manifests, hashes, scopes, and expiry** would add several objects. Typed values and a journal position bind consent without them.
- **Access per directory** would let a settings edit change existing threads.
- **Approval per command** causes consent fatigue and depends on judging shell text.
- **Consent to a list printed by the command** was rejected because the user would see it only after typing the command.
- **Reporting only the change to the model** was rejected because the model would have to combine several notes.
