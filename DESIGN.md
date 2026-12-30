# Skein

Skein is a personal Unix agent runtime for unattended software engineering
and research. It sends requests to language models, executes authorized
commands, records activity, and accounts for usage.

Skein assumes one user, one machine, and a functioning operating system.

Correct results are a requirement and are never traded for anything
else. Correctness, security, and accurate accounting take precedence over
performance. Evaluate performance independently by completed work per
dollar, per joule, and per second; do not combine these measurements into
a single score. No comparison on real tasks has been run yet, so Skein
makes no claims about them.

## Scope

This document defines Skein's terminology, guarantees, architecture, and
development goals.

Skein is not an assistant platform, a chat gateway, a plugin marketplace,
or a resident service.

Only the guarantees are normative. Architecture describes current design
preferences. Goals describe potential future work.

- AGENTS.md contains development instructions.
- skein.1 describes the user interface and command-line interface.
- docs/design/ contains design rationale and historical decisions.
- Git history records implementation changes and previous designs.

## Terms

- Thread: A conversation and its associated commands, changes, and costs.
- Turn: A user message and all subsequent work through the final response.
- Journal: The append-only record of a thread's activity and costs. It
  is the only authority on what happened and what it cost.
- Engine: The process that executes a thread and determines its next
  operation from the journal.
- View: The directories accessible to commands, enforced by the operating
  system.
- Route: A pinned combination of provider, model, service tier, and billing
  method.
- Role: A purpose, system prompt, permissions, limits, and permitted routes.
- Lead: A thread that starts one or more subagents.
- Subagent: A thread that performs a task assigned by its lead.

## Guarantees

These requirements protect security, privacy, consent, accounting, and
persistent data.

Weakening a guarantee requires explicit owner approval.

The keywords MUST, MUST NOT, and MAY have the meanings defined in IETF
BCP 14 (RFC 2119 and RFC 8174) when written in uppercase.

Every guarantee requires test coverage. Untested objectives belong in
Goals. Explanations and documented limitations do not introduce additional
requirements.

Default limits are documented in skein.1.

### Requests

Tests: tests/route.rs, tests/ask.rs, tests/attended.rs,
tests/subscription.rs, tests/b3_b5_invariants.rs

- Each model step MUST issue exactly one request, except for permitted
  retries. Skein MUST NOT make any other call to a model.
- Model requests MUST NOT follow redirects or use proxies.
- Skein MUST reject responses from a provider or model that differs from
  the configured route. Skein MUST still record any associated cost.
- Skein MUST reject unknown settings, unsupported options, unavailable
  sandboxing, and unsupported effort levels before sending a request.
- Skein MUST NOT silently substitute configuration values or anything
  else.
- Skein MUST count an accidentally duplicated submission once.

OpenRouter and local model requests that receive HTTP 429 or 503 MUST be
retried after a delay until a different outcome occurs, the retry limit
is reached or an exclusion applies.

Skein MUST NOT retry when:

- The previous attempt may have incurred a charge.
- The provider rules out a retry, or asks for a delay that exceeds the
  configured maximum or cannot be interpreted.
- The turn limits prevent another attempt.
- The user stops the thread.

Skein MUST evaluate these conditions after each attempt and record every
attempt separately.

In every other case, including a lost response, Skein MUST NOT repeat a
request automatically.

### Permissions and consent

Tests: tests/role.rs, tests/ask.rs, tests/attended.rs, tests/edit.rs,
tests/subagents.rs, tests/subscription.rs, app/tests/real.py

- Only the user's own roles MUST grant permissions.
- A project role MUST inherit from one of the user's own roles.
- A project role MAY add a prompt, suggest an effort level, reduce limits,
  or remove file access. It MUST NOT introduce other changes.
- Projects MUST NOT override the default look and talk roles.
- A thread MUST retain its role. Changing roles requires a fork.
- Models MUST NOT select roles, except that a lead MAY select a subagent role
  that the user has explicitly allowed for delegation. Existing threads retain
  their roles. Only the user's own roles and delegation policy grant authority;
  project roles require explicit user opt-in for delegation.
- Skein MUST NOT substitute a different role for one named by the user.
- A role MUST use only its configured routes.
- Routes MUST NOT fall back to other routes.
- Skein MUST identify a provider before sending it a thread for the
  first time.
- If the role now gives commands access to files other than those available
  when the thread started, or the thread's route has changed, the thread
  MUST NOT continue until the user explicitly accepts this.
- The application MUST display and require confirmation of every
  permission increase resulting from a role change.
- For a role change in the application, consent MUST apply only to the
  displayed settings and thread state. If either changes, Skein MUST
  display the change before sending another message.
- A subscription MUST NOT be used until the user has confirmed that extra
  usage or credits are disabled, because Skein cannot verify this in
  advance.
- Skein MUST NOT repeat a sign-in renewal when the outcome of the
  previous attempt is unknown.

### Costs and usage

Tests: tests/ask.rs, tests/edit.rs, tests/add.rs, tests/route.rs,
tests/subagents.rs, tests/b3_b5_invariants.rs

Skein MUST classify each request cost as one of the following:

- An amount reported by the provider.
- Zero, with a documented reason.
- Unmetered subscription usage.
- Unknown.

Skein MUST NOT report unknown costs as zero or calculate actual charges
from published prices.

- Metered threads MUST have warning and stopping thresholds. The
  thresholds are checked against an estimate, so Skein MUST NOT describe
  them as a cap.
- Every turn MUST have a time limit and a request limit. A subscription
  has no spending threshold, so these limits bound its usage.
- Settled costs, unknown costs, and subscription usage MUST NOT be added
  together; they MUST remain separate.
- A request copied by a fork MUST be counted once.
- A fork's spending threshold MUST include costs from omitted portions
  of the original thread.
- Context usage, cached tokens, and actual charges MUST be reported
  separately.
- A figure that the provider did not report MUST be shown as
  unavailable, not as zero.
- Reports MUST state how many requests are missing from a sum.

Only a limit on the provider's API key is a cap. Skein's local thresholds
cannot guarantee an exact maximum charge.

### Journal and persistent data

Tests: tests/journal_v2.rs, tests/b3_b5_invariants.rs, tests/ask.rs,
tests/desk.rs, tests/view.rs

The journal is the authoritative record of thread activity and cost.

- Skein MUST record an action before execution and its result afterwards.
- A missing result MUST indicate an unknown outcome. Skein MUST NOT
  automatically repeat the action.
- Each thread MUST have at most one writing process.
- If Skein is killed at any point, completed records MUST NOT be lost,
  and records MUST NOT be invented.
- Within a single home directory, Skein MUST reject attempts to continue
  outdated or duplicate thread copies; `skein fork` creates a copy that can
  continue.
- Viewing a thread MUST NOT send model requests or modify state, except
  when diff completes the record of an interrupted command.
- Skein MUST record command resource usage as reported by the operating
  system.
- Unavailable figures MUST be shown as unavailable, not as zero. Skein
  MUST NOT derive energy consumption from command resource measurements.
- User messages, piped input, and images MUST be recorded as distinct
  kinds of content.
- Skein MUST send an image only when the user explicitly names it.

Skein makes no guarantee about power loss.

#### Context management

- Skein MUST NOT omit anything from a request unless the user asks for
  it. Subagents are the exception, because no user is present to free up
  context for them.
- Only images and command output MAY be omitted.
- Omitted material MUST remain in the thread.
- The model MUST be informed of omissions.
- Skein MUST NOT replace conversation history with model-generated
  summaries.

#### Deletion

Deleting a thread MUST remove its contents, including unsent text.

For usage reports, Skein keeps only:

- Request date.
- Model and provider.
- Billing information.
- Token counts.
- Request duration.
- Subagent attribution.
- Identifiers required to prevent duplicate accounting.

The user MUST be able to delete retained accounting records.

### Command execution and changes

Tests: tests/view.rs, tests/edit.rs, tests/desk.rs

- Roles without a view MUST NOT execute commands.
- Commands MUST be able to read the directories in their view and
  system programs, subject to protected-file restrictions.
- Commands MUST NOT read the user's files outside their view.
- Commands MUST be able to write to a temporary directory and, when
  authorized, writable directories in the view.
- Commands MUST NOT write elsewhere or access the network.
- Files that other programs execute or trust automatically MUST remain
  protected even in a writable directory, including `.git` and
  configuration for hooks, editors, and agents.
- A view MUST NOT include the entire home directory or Skein's
  credential and thread storage directories.
- API keys MUST be read from private files that no command can access.

Skein MUST record filesystem changes before recording command results.

- Undo MUST operate on an entire turn.
- Undo MUST NOT modify any files if an affected file has changed since
  the recorded operation.
- Skein MUST identify files that cannot be restored.
- Threads with write access to the same directory MUST serialize their
  changes.

Processes started by a command MUST terminate with the command, or the
result MUST report incomplete termination. Processes MAY remain only
after Skein itself is killed with SIGKILL, and they MUST remain
sandboxed.

Model and file output MUST NOT control the terminal or impersonate
Skein's messages. Skein MUST notify both the model and the user when
output is truncated.

### Subagents

Tests: tests/subagents.rs

- A subagent's access MUST NOT exceed its lead's permissions.
- Subagents MUST be read-only unless a single subagent is dispatched
  alone with explicit write permission.
- Subagent changes MUST be included in the lead's undo operation.
- Subagents MUST NOT start other subagents.
- A web subagent has access to public pages instead, and to none of its
  lead's files.
- A subagent MUST receive only its assigned task and the material
  explicitly supplied by its lead.
- Skein MUST return only the subagent's final response to its lead.
- A lead and its subagents MUST share one spending threshold and one
  time limit.
- All subagents in a turn MUST share one request limit.
- On metered routes, a lead MUST NOT start a subagent on any route other
  than its own and those that the role explicitly authorizes for
  subagents, so it never uses a paid route the user has not agreed to.
- Users MUST be able to start subagents directly and stop individual
  subagents or all subagents.
- Subagents MUST terminate when their lead terminates.

### Web access

Tests: tests/web.rs, tests/page.rs

- Reading public pages and sending out private data are separate
  concerns. A thread that reads the web MUST NOT have access to the
  user's material, and a thread with access to that material MUST NOT
  reach the web.
- Only authorized web subagents MAY retrieve public web pages; a thread
  that is not a subagent MUST NOT read the web.
- Web access MUST require explicit permission from one of the user's own
  roles.
- Web subagents MUST NOT receive a directory, role prompt text, piped
  input, images, or responses from file-reading subagents.
- Web subagent commands MUST access only retrieved pages.
- These commands MUST have no network access and MUST be restricted
  to permitted text-processing programs.

#### Address selection

- Web subagents MUST select addresses by number.
- Models MUST NOT supply arbitrary addresses.
- Available addresses MUST originate from user messages, links in
  retrieved pages, or authorized search results.
- Addresses MUST use HTTPS and resolve exclusively to public IP addresses.
- Skein MUST connect to the address it validated.
- Skein MUST NOT follow redirects to another site.
- Skein MUST reject tasks containing text copied exclusively from
  private material.

Copied-text checks reduce accidental disclosure. They cannot prevent
deliberate paraphrasing. Link selection can disclose limited information
to remote sites.

#### Retrieval and citations

- Skein MUST retain each retrieved page, its address, and retrieval time.
- Skein MUST identify truncated, unreadable, or apparently script-generated
  pages.
- Opening a citation MUST display the stored page without retrieving
  it again.
- Skein MUST identify citations to pages that no subagent opened.
- Subagents in the same turn MUST share retrieved pages and retrieval
  failures.
- Waiting for a page MUST have a time limit.

Skein can locate text similar to a quotation. It does not verify the
accuracy of quotations.

### Search

Tests: tests/search.rs

- Search MUST require permission separate from web access.
- One of the user's own roles MUST identify the search service.
- The lead MUST determine whether each subagent may search.
- Search restrictions MUST depend on the information the lead has
  received, and not on how the text looks.

After receiving private material, a lead MUST NOT compose a search
subagent's task. It MUST supply the user's original words verbatim.

Private material includes file contents, command output, piped input,
images, and responses derived from these sources.

The lead already has access to its role prompt and, where applicable,
directory names. Copied-text checks provide limited protection for
this information.

- Each search MUST consist of one request to one service.
- Skein MUST record the search before sending it.
- Skein MUST NOT repeat a search.
- Subagents in the same turn MUST NOT submit duplicate queries.
- All subagents in a turn MUST share one search limit.
- Search counts MUST remain separate from all costs and MUST NOT be
  included in them.
- Configured search prices MUST affect only spending thresholds.
- Search result addresses MUST use the same numbering system as
  retrieved links.
- Skein MUST distinguish citations to search results from citations
  to retrieved pages.

### Work and input

Tests: tests/attended.rs, app/tests/real.py, app/tests/check.py

- Closing the application window MUST NOT stop active work.
- Stop requests MUST take effect promptly.
- Unsent text MUST NOT be lost.
- Messages sent while the model is working MUST be read before its next
  step unless the user explicitly queues them for later.
- Keys pressed on a page MUST NOT be sent to a model as text.
- Following a link MUST NOT run anything.

### Claude Code transport

Tests: tests/claude_code.rs

Claude Code provides access to Claude subscriptions. Skein retains
responsibility for execution, journaling, and limits.

- Skein MUST NOT send anything unless Claude Code reports a Claude
  subscription and no API key.
- Claude Code MUST NOT have any tools except Skein's, and Skein MUST
  record every tool invocation before it runs.
- The operating system MUST restrict which programs Claude Code can
  start and which files it can access.
- If Claude Code reports extra usage, Skein MUST disable every route
  using that transport until the user checks the account.

Skein cannot fully control Claude Code's request construction, internal
retries, or provider billing. If Skein is killed during a response, that
response still completes and counts against the subscription. Skein can
only observe what Claude Code sends, how often it retries after a
refusal, and what is ultimately billed.

## Architecture

These are implementation preferences. Changes are permitted when the
guarantees remain satisfied.

### Implementation

Skein uses Rust with a dependency allowlist and permissive licensing
requirements. It does not require an asynchronous runtime.

The application runs the skein executable and consumes structured events,
so it can do nothing that a script could not. The command-line interface
exposes the same underlying operations to scripts.

### Process lifecycle

The engine runs while a thread has work to perform. It exits when the
thread requires user input.

Detached workers start in a fresh executable image (`skein --worker` via
`setsid` and `exec`), matching how subagents start. Between `fork` and
`exec`, Skein performs only strictly necessary async-signal-safe process
setup (`setsid`). It never continues running application code in a
post-`fork`, pre-`exec` child. This avoids macOS process-safety failures
when threads are created before detaching or when C library calls such
as `getaddrinfo` dynamically load system frameworks (`libnetwork`,
`Foundation`, and `libobjc`).

A working thread owns a process lock. The filesystem and operating
system provide coordination. Skein requires no resident daemon or
background polling. An idle Skein uses no processor time.

Each subagent runs in a separate process with an independent journal
and an initially empty conversation history. There is no scheduler; the
lead waits for all the subagents it started.

### Storage

Each thread occupies a directory containing a hash-chained journal
and associated files.

Older versions reject unknown record types. Introduce new record types
only when necessary. Preserve compatibility with existing data. A
replaced mechanism is removed in the same change, and existing data
stays readable. External local stdio MCP servers and user-registered custom executable
tools remain separate processes outside Skein. They are configured
strictly in user-owned settings, require explicit approval and role
authorization, and never auto-run from project files or receive Skein
credentials. Skein runs them inside its sandbox and process-group bounds,
and journals every call and result with bounded time and output.

Prefer filesystem interfaces and structured records. Avoid maintaining
multiple mechanisms for the same operation.

### Interfaces

Use structured fields and stable error codes for communication between
programs.

Interpret display text only when an external program provides no
structured alternative or an older Skein version stored only text.

Keep conversations in terminal scrollback. See docs/design/interface.md
for the current interface design.

### Permissions

The view defines command access. Skein does not attempt to determine
command safety by interpreting shell syntax. No tool does anything that
the operating system cannot confine and the journal cannot show.

Roles grant permissions before execution. Commands within the approved
view do not require individual confirmation.

Undo depends on the availability of recorded file contents. Files that
exceed storage limits or cannot be copied may be unrestorable, which undo
reports.

### Untrusted input

Assume that files, command output, and web pages can contain hostile
instructions.

Limit the consequences through operating system enforcement and
separation of capabilities.

A model with write access can still introduce harmful changes within
a writable directory. Filename-based credential protection is partial.

### Roles and routes

The default role is look when the current directory can be exposed.
Otherwise, Skein uses talk without file access.

Select each route as a complete configuration. Keep user preferences,
published model information, and observed provider behavior separate.

Search results remain within their originating thread because service
terms restrict their collection.

### Model context

Skein sends the complete available conversation with each request,
subject to permitted context omissions.

Return reasoning data only to the model that generated it, unless
that model rejects the reasoning data.

Request prompt caching where it reduces cost.

### Platform support

Full functionality requires macOS on Apple silicon.

Other platforms support conversation only until equivalent command
sandboxing is implemented.

A release is a single archive built reproducibly from a commit.

## Goals

The following objectives require separate approval before implementation.

### Evaluation

Compare Skein with other harnesses on real tasks. Measure completed
work per dollar, per joule, and per second independently. Until a
comparison has been made, the value of further features is a guess.

### Practical validation

A feature is complete when the user has relied on it for real work. File
editing, subagents, and web access require practical evaluation beyond
automated tests, so they are implemented but not complete.

### Energy measurement

Measure energy consumption on the host system and document measurement
limitations.

### Interactive clarification

Allow a model to request clarification or additional permissions without
terminating active work.

### Independent evidence

Identify responses that depend on the same underlying source and count
that source once.

### Interface parity

Everything the application can do is also available in the shell. Skein
notifies the user once, and only when the user is needed. Nothing on the
screen moves while the user works in the application.