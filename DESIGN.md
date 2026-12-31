# Skein

Skein is a personal Unix agent runtime for unattended software engineering
and research. It sends requests to language models, executes authorized
commands, records activity, and accounts for usage.

Skein assumes one user, one machine, and a functioning operating system.

Correct results are a requirement and are never traded for anything else.
Correctness, security, and accurate accounting take precedence over
performance. Evaluate performance independently by completed work per
dollar, per joule, and per second. Keep the three measures separate. No
comparison on real tasks has been run yet, so Skein makes no claims about
them.

## Scope

This document defines Skein's terminology, guarantees, architecture, and
development goals.

Assistant platforms, chat gateways, plugin marketplaces, and resident
services are outside the scope of Skein.

Only the guarantees are normative. Architecture describes current design
preferences. Goals describe potential future work.

- [AGENTS.md](AGENTS.md) contains development instructions.
- [skein.1](skein.1) describes the user interface and command-line
  interface.
- [docs/design/](docs/design/) contains design rationale and historical
  decisions.
- Git history records implementation changes and previous designs.

## Terms

- **Thread**. A conversation and its associated commands, changes, and
  costs.
- **Turn**. A user message and all subsequent work through the final
  response.
- **Journal**. The append-only record of a thread's actions and results.
- **Engine**. The process that determines and executes the next operation
  from the journal.
- **View**. The directories a command can access under operating system
  restrictions.
- **Route**. A pinned provider, model, service tier, and billing method.
- **Role**. A saved set of settings and a system prompt, copied into a
  thread when it starts.
- **Lead**. A thread that starts one or more subagents.
- **Subagent**. A thread that performs a task assigned by its lead.
- **Fork**. An independent thread created from part or all of another
  thread's history.
- **Worker**. The process that runs the engine for a thread and may execute
  multiple turns during its lifetime. The worker and the engine are the same
  process. A stop request ends this process at a step boundary; queued messages
  remain for later work.
- **Private material**. This includes file contents, command output, piped
  input, images, and responses derived from these sources.

## Guarantees

These requirements protect security, privacy, consent, accounting, and
persistent data. Weakening a guarantee requires explicit owner approval.
Only uppercase MUST, MUST NOT, and MAY have the meanings defined in IETF
BCP 14 (RFC 2119 and RFC 8174). Terms and scope statements define the
meaning of the guarantees. A term or scope statement that changes the meaning
of a guarantee is part of that guarantee for approval, review, and testing.
Explanations and limitations add no requirements.

Every guarantee requires test coverage. Keep IDs stable when moving or
rewording a rule. Never reuse a retired ID. Untested objectives belong in
Goals.

To find tests for a guarantee, search for its ID.

```sh
git grep -w WEB-04 -- tests app/tests app/src src
```

### Requests

The request count, redirect, proxy, and retry rules cover requests Skein
sends directly. [Claude Code](#claude-code-transport) controls its internal
HTTP exchanges. The remaining rules apply to all routes.

- **REQ-01** For direct requests, Skein MUST send one request per model
  step, except for the retries below. On every route, Skein MUST NOT
  initiate other model calls.
- **REQ-02** Model requests MUST NOT follow redirects or use proxies.
- **REQ-03** Skein MUST reject a response from a provider or model that
  differs from the configured route and MUST record any associated cost.
- **REQ-04** Before sending, Skein MUST reject unknown settings, unsupported
  options or effort levels, and unavailable required sandboxing.
- **REQ-05** Skein MUST NOT silently substitute settings, routes, roles, or
  other requested values.
- **REQ-06** Skein MUST process a submission at most once for the same
  thread, journal position (`--after`), text, piped input, and images. The
  same rule applies to a request to resume at that position. Identical text
  submitted from a later position is a new message.

#### Retries

- **REQ-07** After HTTP 503 from OpenRouter, Skein MUST delay and retry
  until the outcome changes, the retry limit is reached, or an exclusion
  below applies. Repeated HTTP 503 responses remain subject to this rule, the
  retry limit, and REQ-08 through REQ-10. Skein MUST NOT retry an overload
  response other than HTTP 503 from OpenRouter, because it cannot verify that
  the attempt was free.
- **REQ-08** Skein MUST verify that the failed attempt incurred no charge
  before retrying. A local address or a previous free response is insufficient.
  Skein MUST NOT retry if the provider forbids it, the delay is invalid or
  too long, the turn limits exclude another attempt, or the user stops the
  thread.
- **REQ-09** Skein MUST check these conditions after each attempt and record
  each attempt separately.
- **REQ-10** Skein MUST NOT automatically repeat any other direct model
  request. This includes a request whose response was lost.

### Permissions and consent

- **PERM-01** Only the user's own settings, commands or confirmation MAY
  increase a thread's access.
- **PERM-02** A project MAY supply only prompt text, which the user MUST
  select or allow by name.
- **PERM-03** A project prompt MUST NOT replace a user's or built-in role or
  prompt.
- **PERM-05** A model MUST NOT select or increase access. It MAY select a
  prompt the user allowed, and MAY request access from the user.
- **PERM-06** A thread MUST use only the model the user chose, and its
  subagents only models the user allowed. Routes MUST NOT fall back to other
  routes.
- **PERM-07** Skein MUST obtain confirmation of each new provider before
  sending it any part of the thread, including through a subagent.
- **PERM-08** Skein MUST obtain explicit consent to continue after a change
  to the recorded directory, or to the endpoint, account, model or provider
  of a route or search service.
- **PERM-09** Skein MUST list every increase in access and obtain consent
  before applying it. A typed command is consent only to the increases it
  names.
- **PERM-10** Consent MUST cover only the change and thread state shown. If
  either differs, Skein MUST NOT apply it.
- **PERM-11** Before using a subscription, Skein MUST obtain the user's
  confirmation that extra usage or credits are disabled. Skein cannot verify
  this in advance.
- **PERM-12** Skein MUST NOT repeat a sign-in renewal if the previous
  attempt's outcome is unknown.
- **PERM-13** A thread MUST keep its recorded access until the user changes
  it. Skein MUST record a change before acting under it.
- **PERM-14** Skein MUST NOT deliver a queued message with more access than
  the thread had when the message was queued. The limits that a subagent
  receives as its share of its lead's turn are not part of this comparison.

### Costs and usage

- **COST-01** Skein MUST classify each request as a provider-reported
  charge, zero with a documented reason, unmetered subscription usage, or
  unknown cost.
- **COST-02** Skein MUST NOT report an unknown charge as zero or derive an
  actual charge from published prices.
- **COST-03** Metered threads MUST have warning and stopping thresholds.
  Skein checks estimates and MUST NOT describe these thresholds as caps.
- **COST-04** Every turn MUST have time and request limits. These also bound
  subscription usage, which has no spending threshold of its own.
- **COST-05** Reports MUST keep settled charges, unknown costs, and
  subscription usage separate.
- **COST-06** Reports MUST count each request ID once across journals,
  forks, and retained records, using the most complete available record.
- **COST-07** A fork's spending threshold MUST include costs from omitted
  portions of the original thread.
- **COST-08** Reports MUST distinguish context usage, cached tokens, and
  charges. They MUST mark missing figures as unavailable and state how many
  requests lack data for each sum.

Only the provider can enforce a hard spending cap on an API key.

### Journal and persistent data

- **JRN-01** While a thread exists, its journal MUST determine its activity
  and costs. Skein MUST record each action before execution and its result
  afterwards.
- **JRN-02** A missing result MUST indicate an unknown outcome.
  Skein MUST NOT automatically repeat the action.
- **JRN-03** Each thread MUST have at most one writer.
- **JRN-04** If Skein is killed at any point, it MUST preserve completed
  records and MUST NOT invent records. Power loss is outside this guarantee.
- **JRN-05** Within one home directory, Skein MUST reject attempts to
  continue outdated or duplicate thread copies. `skein fork` creates a
  thread that can continue.
- **JRN-06** Viewing a thread MUST NOT send model requests or modify state.
  Only `diff` MAY complete the record of an interrupted command.
- **JRN-07** Skein MUST record command resource usage as reported by the
  operating system and mark missing figures as unavailable. It MUST NOT
  infer energy use from these figures.
- **JRN-08** Skein MUST distinguish user messages, piped input, and images
  in the journal. It MUST send an image only when the user names it.
- **JRN-09** Skein MUST reject a stored thread or usage record in a format
  that it does not support. It MUST say that the format is unsupported and
  MUST NOT describe the data as damaged. Reports MUST state how many threads
  and records they omit for this reason. Skein MUST NOT modify this data. It
  MUST NOT delete this data unless the user requests the deletion.

#### Context management

- **CTX-01** Skein MUST send the complete available history unless the user
  requests shortening or enables it on the route. Subagents MAY shorten
  context automatically.
- **CTX-02** Skein MAY omit only images and command output when shortening.
  It MUST keep the original material in the thread and inform the model of
  omissions.
- **CTX-03** Skein MUST NOT replace history with model-generated summaries.

#### Deletion

- **DEL-01** Deleting a thread MUST remove its contents, including unsent
  drafts. A lead and its subagents MUST be deleted together. Skein MUST
  refuse separate deletion of a subagent. Independent forks MUST keep
  their own histories, including material copied from the deleted thread.
- **DEL-02** Before removing the journals, Skein MUST save the accounting
  records for the deleted threads. These records become authoritative for
  their usage reports, subject to COST-06. They confer no authority to
  resume work.
- **DEL-03** Retained records MUST contain only the request date, request
  kind, model, provider, billing information, token counts, duration,
  subagent attribution, and identifiers needed to count requests once. They
  MUST NOT include conversation text, outputs, drafts, or file names.
- **DEL-04** Users MUST be able to delete retained records after confirming
  `skein stats --delete-records`. Requests still present in a surviving
  journal remain reportable.

### Command execution and changes

- **CMD-01** A thread without a view MUST NOT execute commands.
- **CMD-02** Commands MUST be able to read system programs and the
  directories in their view, subject to protected-file restrictions. They
  MUST NOT read user files outside the view.
- **CMD-03** Commands MUST be able to write to a temporary directory and
  authorized writable directories. They MUST NOT write elsewhere or access
  the network.
- **CMD-04** Files that other programs execute or trust automatically
  MUST remain protected even in writable directories. These include
  `.git` and configuration for hooks, editors, and agents. The current
  [sandbox rules](src/sandbox/rules.rs) implement this requirement through
  protected names, the `.git` suffix rule, and secret-file patterns.
  The requirement also covers files those rules miss.
- **CMD-05** A view MUST NOT include the entire home directory or Skein's
  credential and thread storage directories.
- **CMD-06** Skein MUST read API keys only from private files inaccessible
  to commands.
- **CMD-07** Skein MUST record filesystem changes before command results.
- **CMD-08** Undo MUST operate on a whole turn. If any affected file has
  changed since the recorded operation, undo MUST leave all files untouched.
  Skein MUST identify files it cannot restore.
- **CMD-09** Threads with write access to the same directory MUST serialize
  changes.
- **CMD-10** Processes started by a command MUST end with it, or Skein MUST
  report incomplete termination. Processes MAY survive only if `SIGKILL`
  terminates Skein itself. They MUST remain sandboxed.
- **CMD-11** Model and file output MUST NOT control the terminal or
  impersonate Skein's messages. Skein MUST notify the model and user when it
  truncates output.

### Local MCP servers and custom tools

These rules cover local Model Context Protocol (MCP) servers using standard
input and output, and user-registered executable tools.

- **TOOL-01** Skein MUST load registrations only from user-owned settings.
  Project files MUST NOT register, approve, or start a server or tool.
- **TOOL-02** Skein MUST require explicit user approval before starting a
  server for discovery or invoking a tool. A model-initiated call MUST also
  have authorization from the thread's access. Revocation MUST block subsequent
  use.
- **TOOL-03** Each server or tool MUST run in a separate process under
  Skein's operating system sandbox and process-group controls. Skein MUST
  refuse to start it if confinement is unavailable.
- **TOOL-04** Skein MUST keep its credentials out of the child's environment
  and deny access to credential files. If Skein cannot identify those files,
  it MUST refuse to launch the child.
- **TOOL-05** Skein MUST bound execution time and output size, terminate
  child processes on timeout or cancellation, and mark truncated output.
- **TOOL-06** For every tool call in a thread, Skein MUST journal the intent
  before execution and the corresponding result or error afterwards. An
  interrupted call without a result is subject to JRN-02.

### Subagents

- **SUB-01** A subagent's access MUST stay within its lead's access.
  Delegated web retrieval and search are the only exceptions. A lead MAY
  delegate either capability when the thread's access permits it, even though
  the lead cannot use it directly. A subagent with either capability MUST NOT
  inherit the lead's file view.
- **SUB-02** Subagents MUST be read-only unless the lead dispatches a single
  subagent alone with explicit write permission. Its changes MUST be
  included in the lead's undo operation.
- **SUB-03** Subagents MUST NOT start other subagents.
- **SUB-04** From its lead, a subagent MUST receive only its assignment and
  explicitly supplied material, subject to the web and search rules.
- **SUB-05** Skein MUST return only the subagent's final response to its
  lead. It MUST NOT forward the subagent's conversation or tool log.
- **SUB-06** A lead and its subagents MUST share one spending threshold and
  time limit. All subagents in a turn MUST share one request limit.
- **SUB-07** For metered work, a lead MUST use only its own route or routes
  the thread's access explicitly permits for subagents.
- **SUB-08** Users MUST be able to start subagents directly and stop one or
  all of them.
- **SUB-09** Subagent workers MUST terminate when their lead exits,
  including when `SIGKILL` kills the lead. This is distinct from the command
  processes covered by CMD-10.

### Web access

- **WEB-01** Only authorized web subagents MAY retrieve public pages. The
  thread's access MUST explicitly permit this. A lead MUST NOT retrieve pages
  itself.
- **WEB-02** Web access and access to private material MUST be mutually
  exclusive. Web subagents MUST NOT receive the lead's directory, prompt,
  piped input, images, or responses from file-reading subagents.
- **WEB-03** Web subagent commands MUST be limited to permitted text
  processors operating on retrieved pages without network access.

#### Address and task selection

- **WEB-04** A web subagent MUST select addresses by number. Models MUST NOT
  supply arbitrary addresses. Numbers MUST refer only to addresses from user
  messages, retrieved links, or authorized search results.
- **WEB-05** Addresses MUST use HTTPS and resolve exclusively to public IP
  addresses. Skein MUST connect to the IP address it validated and MUST NOT
  follow redirects to a different site.
- **WEB-06** Skein MUST reject a web or search assignment if **any** term,
  number, or phrase in the subagent name or task matches material seen only
  in private sources under the [copied-text rules](src/words.rs). Adding
  public text to the task does not make a match acceptable.

The check recognizes selected words, numbers, and word sequences. It can
miss common words, paraphrases, and deliberately split text. Choosing a link
can disclose information to a remote site.

#### Retrieval and citations

- **WEB-07** Skein MUST retain each retrieved page, its address, and
  retrieval time. It MUST identify truncated, unreadable, or apparently
  script-generated pages.
- **WEB-08** Opening a citation MUST display the stored page without
  fetching it again. Skein MUST identify citations to unopened pages.
- **WEB-09** Subagents in the same turn MUST share retrieved pages and
  retrieval failures. Waiting for a page MUST have a time limit.

Skein locates text similar to a quotation. The reader checks its accuracy.

### Search

- **SRCH-01** Search MUST require permission separate from web retrieval.
  The thread's access MUST identify the search service. The lead MUST decide
  separately for each subagent whether it may search.
- **SRCH-02** Search restrictions MUST depend on what the lead has received.
  After receiving private material, the lead MUST NOT compose a search
  subagent's task. The entire task MUST be a contiguous quotation from one
  user message, allowing only whitespace normalization. Passing WEB-06 does
  not waive this rule.
- **SRCH-03** Each search MUST send one request to one service. Skein MUST
  record it before sending and MUST NOT repeat it.
- **SRCH-04** Subagents in one turn MUST share a search limit and MUST NOT
  submit duplicate queries.
- **SRCH-05** Reports MUST keep search counts separate from charges.
  Configured search prices MUST affect only spending thresholds.
- **SRCH-06** Search results MUST use the same address numbering as
  retrieved links. Skein MUST distinguish citations to search results from
  citations to retrieved pages.

Even a failed command can disclose a file name. The role prompt and directory
names are subject to the more limited copied-text check in WEB-06.

### Work and input

- **WORK-01** Closing the application window MUST NOT stop active work.
- **WORK-02** A stop request MUST stop the current worker without starting
  another step or stopping later work. In the local tests, `skein stop` MUST
  complete in under one second for a stalled direct response or sleeping
  command, and in under five seconds for a lead with an active subagent or
  the simulated Claude Code transport.
- **WORK-03** Skein MUST preserve unsent text until the user sends it,
  discards it, or deletes its thread.
- **WORK-04** The engine MUST read messages sent during work before its next
  step unless the user explicitly queues them for later.
- **WORK-05** Keys pressed on a page MUST NOT reach the model as text.
  Following a link MUST display its target without executing it.

### Claude Code transport

Claude Code provides access to Claude subscriptions. Skein controls
execution, journaling, and limits for the steps it starts.

- **CC-01** Skein MUST withhold the conversation until Claude Code reports a
  Claude subscription and no API key.
- **CC-02** Claude Code MUST have access only to Skein's tools. Skein MUST
  journal each invocation before execution.
- **CC-03** The operating system MUST restrict which programs Claude Code
  can start and which files it can access.
- **CC-04** If Claude Code reports extra usage, Skein MUST disable all
  routes using that transport until the user checks the account.

Skein cannot guarantee how Claude Code constructs requests, how often it
retries internally after a refusal, or what the provider bills. Killing
Skein during a response does not cancel work the provider has accepted. That
response can still count against the subscription.

## Architecture

These are implementation preferences. Changes are permitted when the
guarantees remain satisfied.

### Implementation

Skein uses Rust with a dependency allowlist and permissive licensing
requirements. It does not require an asynchronous runtime.

The application runs the `skein` executable and consumes structured events.
Keep the engine operations accessible to scripts.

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
and an initially empty conversation history. The lead waits for all
its subagents. Skein needs no scheduler.

### Storage

Each thread occupies a directory containing a hash-chained journal
and associated files.

Skein reads and writes one stored format. It contains no code that reads or
converts another format, and JRN-09 applies to data in one. The text that
Skein adds to a request is part of the format because the journal must be
sufficient to rebuild each request. Before version 1.0.0, a release can
replace the format. Existing threads then become unsupported, so replace the
format only when necessary. Remove a replaced mechanism in the same change.

Prefer filesystem interfaces and structured records. Avoid maintaining
multiple mechanisms for the same operation.

### Interfaces

Use structured fields and stable error codes for communication between
programs.

Interpret display text only when an external program provides no
structured alternative.

Keep conversations in terminal scrollback. See the
[interface design](docs/design/interface.md) for details.

### Permissions

The view defines command access. Skein does not attempt to determine
command safety by interpreting shell syntax. No tool does anything that
the operating system cannot confine and the journal cannot show.

A thread's recorded access grants permissions before execution. Commands
within the approved view do not require individual confirmation.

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

The default role is look. Starting in a directory whose view cannot be
exposed, including the home directory, starts the thread with files none,
which is displayed. Model selection is independent of roles.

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

Skein can pause a turn to ask the user a question or to let a model request
permission. Preserve active work while the user considers either.

### Independent evidence

Identify responses that depend on the same underlying source and count
that source once.

### Interface parity

Verify that scripts can perform every operation available in the terminal
application through the CLI. Expose any missing operations.

### Notifications and screen stability

Notify the user once when work requires their attention. Keep the current
selection and reading position stable while the user works in the application.
