# Machine-readable CLI documents

This document defines the JSON formats that `skein` writes and the rules
that the application and other local readers follow. The requirements and
field definitions in this document are normative. Explanations and examples
add no requirements.

The key words MUST, MUST NOT, and MAY in this document have the meanings
defined in IETF BCP 14 ([RFC 2119](https://www.rfc-editor.org/rfc/rfc2119)
and [RFC 8174](https://www.rfc-editor.org/rfc/rfc8174)) only when written
in all capitals.

Unless noted below, commands with `-j` write one JSON document to standard
output. `skein role --preview` also writes JSON without `-j`.

Readers MUST check the version and the required fields. They MUST NOT
interpret a document with an unexpected version. For a supported version,
readers MUST ignore unknown fields.

| Command | Version field |
|---|---|
| `SKEIN_ERRORS=json skein ...` (on failure) | `skein_error: 1` |
| `skein list -j [-a] [NAME]` | `skein_list: 3` |
| `skein show -j NAME` | stream of `v: 3` lines |
| `skein show -j NAME` on a version 1 thread | `skein_export: 1` |
| `skein add -j -l WORDS` | `skein_add: 1` |
| `skein add -j MODEL` | `skein_add: 1` |
| `skein model -j [-a] [-r ROLE] [-e EFFORT] [NAME]` | `skein_model: 2` |
| `skein set -j THREAD` | `skein_set: 2` |
| `skein set -j THREAD setting=value...` | `skein_set: 2` |
| `skein set --preview THREAD setting=value...` | `skein_set_preview: 2` |
| `skein role -j` | `skein_role: 2` |
| `skein role -j NAME` | `skein_role: 4` |
| `skein role --preview [-j] [-s ...] NAME` | `skein_role_preview: 2` |
| `skein role --preview --from OLD [-j] NAME` | `skein_role_preview: 2` |
| `skein cost -j` | `skein_cost: 1` |
| `skein stats -j` | `skein_stats: 1` |
| `skein delegate -j [-r ROLE] [THREAD]` | `skein_delegate: 1` |
| `skein diff -j NAME` | `skein_diff: 1` |
| `skein fork -j [-b N] NAME` | `skein_fork: 1` |
| `skein mcp -j [ACTION ...]` | `skein_mcp: 1` |
| `skein tools -j [ACTION ...]` | `skein_tools: 1` |

## Notation and presence

Types are `integer`, `number`, `string`, `boolean`, `null`, `array<T>`, and `object{...}`. An enum lists
its exact string values.

- `name: T` means the key is required and the value always has type `T`.
- `name: T|null` means the key is required; the value is either `T` or `null`.
- `[name: T]` means the key is optional and omitted when not applicable. An omitted key is not the same
  as a key whose value is `null`.
- `[name: T|null]` means the key is optional and omitted when not applicable, but its value can be `null`
  when the key is present.
- `[name: true]` means an optional boolean that is present only when it is `true`.

Arrays listed without brackets are required even when empty.

## Common objects

`PictureBrief`: `name: string`, `bytes: integer`.

`Sum`: `settled: string|null` (a decimal amount in US dollars, or `null` when no settled or verified-zero
cost has been recorded), `unknown: integer` (requests whose cost is unknown), `plan: integer` (unmetered
subscription requests).

`UsageTotal`: `requests: integer`, `by_subagents: integer` (requests sent by subagents),
`of_unknown_origin: integer` (requests recorded without lead/subagent attribution),
`tokens_in: integer|null`, `tokens_cached: integer|null`, `tokens_out: integer|null`,
`cache_percent: number|null`, `incomplete: integer` (requests missing token or duration figures),
`ms: integer|null`, `searches: integer`, `settled: string|null`, `unknown: integer`, `plan: integer`.

`RouteChoice`: `name: string`, `about: string|null`, `brief: string|null`, `current: boolean`,
`selected: boolean`, `levels: array<EffortLevel>`, `new_provider: string|null`,
`changed: string|null`, `trouble: string|null`, `trouble_kind: string|null`, `model: string|null`,
`payer: string|null`, `metered: boolean`, `context_tokens: integer|null`, `add: string|null`,
`only_effort: boolean`, `source: string`, `description: string|null`, `readiness: Readiness`,
`readiness_note: string|null`. `context_tokens` is the route's configured context-window size in tokens,
or null when that metadata is unavailable.

`Readiness`: `"ready"|"not_ready"|"unverifiable_offline"`. The check uses local evidence only and never
contacts a provider. `ready` means that local checks pass and either no remote check is needed or cached
account evidence includes the model. `not_ready` identifies a concrete local problem.
`unverifiable_offline` means that local files and permissions are valid, but remote provider, key, balance,
account or plan status is unknown. `readiness_note` is null for `ready` and contains an explanation for the other states.

`EffortLevel`: `level: string`, `note: string`, `counts: boolean`.

`DelegationStyle`: `"manual"|"selective"|"balanced"|"aggressive"`.

`ThreadRecord` is defined in the `skein_list` section. In a `show` stream it is also the body of a
`state` line, with the additional field `event: "state"`.

## `skein_error` (version 1)

Written to standard error when `SKEIN_ERRORS=json`. `error` is human-readable, single-line text; `kind`
is a stable error code such as `invalid_settings_file` or null when no stable code applies; `try` is a
complete suggested command or null.

| Field | Type | Presence |
|---|---|---|
| `skein_error` | integer `1` | required |
| `kind` | `string`\|`null` | required |
| `error` | `string` | required |
| `try` | `string`\|`null` | required |

## `skein_list` (version 3)

| Field | Type | Presence |
|---|---|---|
| `skein_list` | integer `3` | required |
| `threads` | `array<ThreadRecord>` | required |

`ThreadRecord` fields:

| Field | Type | Presence |
|---|---|---|
| `id` | `string` | required |
| `name` | `string` | required |
| `role` | `string` | required |
| `subagent` | `boolean` | required |
| `route` | `string`\|`null` | required |
| `away` | `boolean` | required |
| `folder` | `string`\|`null` | required |
| `state` | `string`: `working`, `needs_you`, `finished`, `failed`, `stopped`, `damaged`, or `unknown` | required |
| `detail` | `string`\|`null` | required |
| `asked` | `string`\|`null` | required |
| `asked_with` | `array<PictureBrief>` | required |
| `answer` | `string`\|`null` | required |
| `began_unix_ms` | `integer`\|`null` | required |
| `changed_unix_ms` | `integer` | required |
| `records` | `integer` | required |
| `resend` | `boolean` | required |
| `new_provider` | `string`\|`null` | required |
| `new_price` | `string`\|`null` | required |
| `new_route` | `object{name: string, changes: string}`\|`null` | required |
| `effort_used` | `string`\|`null` | required |
| `context_measured` | `integer`\|`null` | required |
| `context_estimated` | `integer` | required |
| `context_limit` | `integer`\|`null` | required |
| `needs` | `string`\|`null`: `folder` or `cost`, or `null` | required |
| `waiting` | `array<QueuedNote>` | required |
| `resume_command` | `string`\|`null` | required |
| `resume_action` | `string`\|`null`: `retry` or `shorten`, or `null` | required |
| `[failure]` | `Failure` (see below) | optional (omitted when no structured failure applies) |
| `[ask]` | `object{id: string, kind: "choice"\|"permission", title: string, facts: array<[string, string]>, choices: array<[string, string]>, waits: string}` | optional (omitted when no question is open) |

`QueuedNote` fields:

| Field | Type | Presence |
|---|---|---|
| `id` | `string` | required |
| `text` | `string` | required |
| `later` | `boolean` | required |
| `pictures` | `array<PictureBrief>` | required |
| `by` | `string`: `owner`, `piped` or `lead` | optional (omitted when null) |
| `piped` | `string` | optional (omitted when null) |
| `after` | `integer` | optional (omitted when null) |
| `seen` | `integer`: the number of records in the thread when the message was queued | optional |

`subagent` is part of `ThreadRecord` in version 3. Readers MUST ignore unknown optional fields.

## `show -j` event stream (version 3)

Each line is a JSON object. Lines are separated by newlines; the final line of a command that does not
follow the thread is a `state` event. Common envelope fields:

| Field | Type | Presence |
|---|---|---|
| `v` | integer `3` | required |
| `thread` | `string` | required |
| `event` | `string` enum below | required |
| `[seq]` | `integer` | optional; omitted when the event is not derived from a numbered record |
| `[at]` | `integer` (Unix milliseconds) | optional; omitted when the event is not derived from a record or the time is unknown |

`Payer` is `plan`, `metered`, `local`, or `not_recorded`. `Cost` is
`object{kind: "settled", picos: integer|string}` (non-negative pico-dollars), or
`object{kind: "zero"}` / `object{kind: "not_metered"}` (subscription usage) / `object{kind: "unknown"}`.
`Speaker` is `owner`, `piped`, or `lead`. `Reason` is `owner`, `limit`, or `broke_off`.
`Failure` is a tagged object (`category`) kept separate from delivery and billing classification:
- `{"category": "process", "detail": string, ["signal": integer], ["signal_name": string], ["exit_code": integer], ["stderr": string]}`
- `{"category": "transport", "phase": "dns"|"connect"|"tls"|"timeout"|"read"|"io", "detail": string, ["host": string]}`
- `{"category": "provider", "detail": string, ["http_status": integer], ["provider": string], ["model": string], ["request_id": string]}`
- `{"category": "storage", "kind": "journal_corrupt"|"journal_torn"|"journal_write"|"lock_busy"|"lock_io", "detail": string}`

The event bodies are:

| `event` | Required and optional fields beyond the envelope |
|---|---|
| `began` | `role: string\|null`, `version: string\|null`, `forked_from: Origin\|null` |
| `terms` | `folder: string`, `reads: array<string>`, `writes: array<string>`, `route: string`, `model: string`, `base_url: string`, `provider: string`, `effort: string\|null`, `effort_pinned: boolean`, `tier: string\|null`, `payer: Payer`, `brief: string`, `[web: boolean]` when true, `[search: string]` when set, `[delegation: DelegationStyle]` omitted when null, `[view_notice: string]` omitted when null, `[access: Access]`, `[prompts: array<string>]` |
| `instructions` | `instructions: array<Instruction>` |
| `model` | `model: string`, `base_url: string` |
| `said` | `text: string`, `by: Speaker\|null`, `piped: string\|null`, `note: string\|null`, `midway: boolean`, `[pictures: array<PictureBrief>]` when non-empty |
| `request` | `id: string`, `payer: Payer` |
| `reply` | `id: string`, `ms: integer`, `[reasoning: Reasoning]` when the provider returned any, `text: string`, `cost: Cost`, `tokens_in: integer\|null`, `tokens_cached: integer\|null`, `tokens_cache_written: integer\|null`, `tokens_out: integer\|null`, `context_measured: integer\|null`, `context_estimated: integer`, `effort_used: string\|null`, `differs: string\|null`, `[differs_kind: "mismatch"\|"info"]` when `differs` is non-null |
| `tool` | `id: string`, `name: string`, `argument: string\|null`, `[subagents: array<Assignment>]` when non-empty |
| `tool_end` | `id: string`, `ms: integer`, `ok: boolean`, `used: Used\|null`, `end: string`, `output: string`, `omitted_bytes: integer`, `[stopped: true]`, `[exit_code: integer]`, `[subagents: array<Returned>]` when non-empty |
| `search` | `by: string`, `price: integer\|string` (pico-dollars) |
| `not_copied` | `files: integer`, `bytes: integer` |
| `changed` | `id: string`, `files: array<ChangedFile>`, `doubt: string\|null`, `ignored: array<string>`, `lost: array<string>` |
| `undone` | `files: array<string>`, `asked: string`, `commands: array<string>` |
| `shortened` | `[kept_tokens: integer]` when set |
| `busy` | `why: string`, `seconds: integer` |
| `renewed` | no additional fields |
| `lost` | `id: string`, `cost: Cost\|null`, `why: string` |
| `failed` | `why: string`, `[stopped: true]`, `[id: string]` and `[not_sent: true]` when a model request failed during local preflight before anything was sent, `[failure: Failure]` when classified |
| `stopped` | `reason: Reason`, `by_user: boolean`, `why: string`, `[failure: Failure]` when process or transport failure evidence is available |
| `finished` | no additional fields |
| `ask` | `id: string`, `kind: "choice"\|"permission"`, `title: string`, `facts: array<[string, string]>`, `choices: array<[string, string]>`, `waits: string` |
| `answered` | `id: string`, `[choice: integer]` (1-based option number), `text: string`, `[granted: string]` |
| `withdrawn` | `id: string`, `why: string` |
| `partial` | `id: string`, `text: string`, `[reasoning: Reasoning]` when the line contains reasoning, in which case `text` is empty; `seq` and `at` are omitted |
| `state` | all `ThreadRecord` fields, plus `event: "state"`; `seq` and `at` are omitted |

`delegation` is the delegation style in effect for the thread. The key is optional and is omitted when null.

`Instruction` describes one instruction file loaded for the thread: `source: "user"|"project"`,
`path: string`, `sha256: string`, `bytes: integer`, `text: string`. The `instructions` event replaces the
current instruction snapshot with the complete ordered list; a later snapshot supersedes earlier ones.

`Access` is the complete recorded authority of a thread:

| Field | Type | Presence |
|---|---|---|
| `reads` | `array<string>` | required |
| `writes` | `array<string>` | required |
| `web` | `boolean` | required |
| `search` | `SearchService`\|`null` | required |
| `subagent_web` | `boolean` | required |
| `subagent_search` | `SearchService`\|`null` | required |
| `mcp` | `array<string>` | required |
| `tools` | `array<string>` | required |
| `subagent_models` | `array<string>` | required |
| `limits` | `object{max_requests: integer, max_tool_calls: integer, max_wall_seconds: integer, max_subagent_requests: integer, max_searches: integer, max_subagent_concurrency: integer}` | required |
| `stop` | `object{warn_usd: string, stop_usd: string}` | required |
| `command_seconds` | `integer` | required |
| `max_output_bytes` | `integer` | required |

`SearchService` is `object{name: string, service: "parallel", url: string, mode: string, credential_file: string, price_usd: string, checked_on: string}`.
`web` and `search` describe the thread's own online access (an online subagent); `subagent_web` and `subagent_search` describe what a lead may give its subagents.

`view_notice` explains why a lead thread has no local file access although its role names a view that contains an
excluded directory. It is omitted when there is no such notice.

`differs_kind` classifies a non-null `differs` value on `reply` (omitted when `differs` is null). `"mismatch"` means that a requested
effort or service tier differed from what the provider reported. `"info"` means that no service tier
was requested and the provider reported a non-default service tier, such as `flex`.

`Reasoning` is `object{kind: "text"|"summary"|"encrypted", [text: string]}`. `"text"` is the reasoning itself
and `"summary"` a summary of it, both as declared by the provider. `"encrypted"` means that the provider
returned only data that cannot be read; `text` is then omitted. On `partial`, `text` contains only the new
part. A partial `reasoning` may never be recorded. The field was added without changing the version.

Nested event objects:

- `Origin`: `thread: string`, `records: integer`, `[not_copied: Spend]`.
- `Spend`: `settled: integer|string`, `searched: integer|string`, and `largest: integer|string`
  (pico-dollar amounts); `unknown: integer`, `under_way: integer`, and `searches: integer` (counts).
- `Assignment`: `name: string`, `task: string`, `[role: string]`, `[model: string]`, `[effort: string]`,
  `[give: array<string>]`, `[changes: true]`, `[web: boolean]`, `[search: boolean]`.
- `Used`: `user_us: integer`, `system_us: integer`, `[peak_rss_bytes: integer]`.
- `ChangedFile`: `path: string`, `how: "new"|"gone"|"changed"`, `added: integer`, `removed: integer`,
  `patch: string`.
- `Returned`: `name: string`, `state: string`, `[role: string]`, `model: string`, `[effort: string]`,
  `requests: integer`, `cost: string`, `[duration_ms: integer]`,
  `[why: string]`, `[answer: string]`, `[unfinished: string]`, `[omitted_bytes: integer]`,
  `[outside: true]`, `[sources: array<string>]`, `[searched: array<string>]`, `[searches: integer]`,
  `[cited: array<Cited>]`.
- `Cited`: each key is optional and omitted when null: `[file: string]`, `[address: string]`,
  `[wrong: string]`.

The optional `duration_ms` field on `Returned` reports the elapsed wall-clock time in milliseconds
from process launch to observed exit for a started subagent, and is omitted when a queued or
rejected subagent never starts.

Readers MUST reject an event line with an unknown `event` or `v` as a whole.

## `skein_export` (version 1)

Written by `show -j` for a thread in the old journal format, and by `journal::export`.

| Field | Type | Presence |
|---|---|---|
| `skein_export` | integer `1` | required |
| `format` | integer `1`, `2`, or `3` | required |
| `tail` | `string` | required |
| `records` | `array<object>` | required |

For `format: 1`, each record is an old event object. For `format: 2` and `format: 3`, each record has an
optional `at` (`integer`, omitted when unknown) and a flattened journal record with `kind: string` and fields
defined by that kind. Format `3` is written by this version and adds the `instructions` record kind with an
`instructions: array<Instruction>` field, using the definition under `show -j`. Format `2` was written by
older versions. `tail` is `clean`, `torn: …` or `corrupt: …`.
A `terms` record written by this version contains `access` as defined under `show -j`. A `terms` record
written by an older version has flat `reads`, `writes`, `web`, `search`, `mcp` and `tools` fields and no
`access` field; readers MUST accept both and MUST apply the conservative defaults for missing fields.
An `answer` record written by this version contains `decision` (`"allow"`, `"deny"`, or `"cancel"`) for a
permission request. The older `granted` string remains readable.

## `skein_add` (version 1)

Search form (`skein add -j -l WORDS`): `skein_add: 1` and `models: array<ModelSummary>`.
Provider form (`skein add -j MODEL`): `skein_add: 1`, `model: string`, `efforts: array<string>` and
`providers: array<ModelSummary>`.

`ModelSummary`: `name: string`, `about: string`.

## `skein_set` (version 2)

Listing form, `skein set -j THREAD`:

| Field | Type | Presence |
|---|---|---|
| `skein_set` | integer `2` | required |
| `thread` | `string` | required |
| `role` | `string` | required |
| `fields` | `array<SetField>` | required |

`SetField`: `key: string`, `value: string`, `at: integer|null` (the time the value was last set).
The setting keys are `folder`, `model`, `reads`, `writes`, `web`, `search`, `subagent_web`,
`subagent_search`, `subagents`, `prompts`, `mcp`, `tools`, `providers`, `requests`, `commands`,
`seconds`, `command_seconds`, `output_bytes`, `subagent_requests`, `searches`, `concurrency`,
`warn`, and `stop`.

Change form, `skein set -j THREAD setting=value...`:

| Field | Type | Presence |
|---|---|---|
| `skein_set` | integer `2` | required |
| `thread` | `string` | required |
| `changed` | `boolean` | required |
| `[adds_permissions]` | `array<string>` | optional when changed is true |
| `[access]` | `Access` | optional when changed is true |

## `skein_set_preview` (version 2)

Preview form, `skein set --preview THREAD setting=value...` (emits JSON even without `-j`):

| Field | Type | Presence |
|---|---|---|
| `skein_set_preview` | integer `2` | required |
| `thread` | `string` | required |
| `changed` | `boolean` | required |
| `adds_permissions` | `array<string>` | required |
| `extras` | `array<string>` | required; provider or metered spending disclosures |
| `consent` | `array<string>` | required; arguments that name the disclosures when applying |

The preview validates the same changes as the change form, checks `--after` when given, and writes
nothing.

## `skein_model` (version 2)

| Field | Type | Presence |
|---|---|---|
| `skein_model` | integer `2` | required |
| `routes` | `array<RouteChoice>` | required |
| `in` | `string` (the role whose default model is shown) | required |

## `skein_role` (version 2 and version 4)

List form, `skein role -j`, version 2:

| Field | Type | Presence |
|---|---|---|
| `skein_role` | integer `2` | required |
| `roles` | `array<RoleChoice>` | required |
| `[ignored_project_files]` | `array<string>` | optional; present when project `.json` role files were ignored |

Project `.md` files in `.skein/roles` are offered as prompt-only roles. Project `.json` files are ignored and listed in `ignored_project_files` when present.

`RoleChoice`: `name: string`, `about: string|null`, `trouble: string|null`, `project: boolean`,
`for: string|null`, `blocked_reason: string|null`, `default: boolean`, `reach: string|null`,
`files: "none"|"read"|"change_elsewhere"|"change"|null`, `web: boolean`, `search: boolean`,
`[delegation: DelegationStyle]`, `[mcp: array<string>]`,
`[source: "user"|"project"|"built-in"]`, `[model: string]`, `[prompts: array<string>]`.

For a role that loads successfully, `delegation` and `mcp` are always present. `delegation` is its effective style,
including the role default. `mcp` lists the external local stdio MCP servers authorized for the role and is empty
when none are authorized. Both fields are omitted when the role fails to load. Neither field is nullable.

`search` is true when the role loads successfully and names a search service. It does not report whether that
service is ready.

Page form, `skein role -j NAME`, version 4:

| Field | Type | Presence |
|---|---|---|
| `skein_role` | integer `4` | required |
| `name` | `string` | required |
| `facts` | `array<[string, string]>` (label, value) | required |
| `prompt` | `string` | required |
| `file` | `string`\|`null` | required |
| `inherits` | `string`\|`null` | required; always null in this version |
| `prompt_source` | `string`: `project`, `user` or `built-in` | required |
| `settings` | `array<Setting>` | required |
| `followers` | `array<string>` | required; always empty in this version |
| `user` | `boolean` | required |
| `project` | `boolean` | required |

`Setting`: `group: string`, `key: string`, `label: string`, `about: string`, `is: string`,
`choices: array<SettingChoice>`, `many: boolean`, `reset: SettingReset|null`.
The setting groups are `Model`, `Access`, `Subagents`, and `Limits`. The keys are `model`, `effort`,
`delegation`, `subagents`, `prompts`, `files`, `also_read`, `web`, `search`, `clarify`, `mcp`, `tools`,
`requests`, `commands`, `seconds`, `command_seconds`, `output_bytes`, `subagent_requests`, `searches`,
`concurrency`, `warn`, and `stop`.
`SettingChoice`: `value: string`, `description: string`, `on: boolean`,
`adds_permissions: string|null`, `sets: string|null`, `[removes_from: array<string>]`,
`[readiness: Readiness]`, `[readiness_note: string|null]`.
`removes_from` is optional and reserved for older role formats; version 2 and 4 do not emit it.
For route choices in the `model` and `subagents` settings, `readiness` and `readiness_note` are
both present. They are omitted together for other setting choices and for the `auto` and `none` choices.
When present, `readiness_note` is null if `readiness` is `ready`, as it is for `RouteChoice`.
`SettingReset`: `is: string|null`, `adds_permissions: string|null`.

## `skein_role_preview` (version 2)

Preview form, `skein role --preview [-j] [-s ...] NAME` (emits JSON even without `-j`):

| Field | Type | Presence |
|---|---|---|
| `skein_role_preview` | integer `2` | required |
| `name` | `string` | required |
| `adds_permissions` | `array<string>` | required |
| `followers` | `array<string>` | required; always empty in this version |
| `pruned` | `array<string>` | required; always empty in this version |
| `user` | `boolean` | required |

The command validates the complete batch and writes no role or prompt file. `adds_permissions` lists the permission
increases across the whole batch, including a default model change that makes new threads spend money or send to
another recipient. Behavior settings (prompt, effort, delegation style, clarification, and tool guidance)
grant no access and do not appear in `adds_permissions`. `user` reports whether the named role is one of
the user's own roles.

With `--from OLD`, `adds_permissions` lists what role `NAME` allows in addition to role `OLD` when applied to a
thread. Applying a role to a thread keeps its model, so a default model difference is not listed by `--from`.
`--from` can't be combined with `-e`, `-r`, or `-s`. If either role can't be read, the command fails.

## `skein_delegate` (version 1)

The listing form, `skein delegate -j [-r ROLE] [THREAD]`, writes:

| Field | Type | Presence |
|---|---|---|
| `skein_delegate` | integer `1` | required |
| `current` | `DelegationStyle` | required |
| `pinned` | `boolean` | required |
| `default` | `DelegationStyle` | required |
| `styles` | `array<DelegationChoice>` | required |

`DelegationChoice`: `style: DelegationStyle`, `description: string`, `current: boolean`, `default: boolean`.

`current` is the style in effect for the thread or for a new thread in the selected role. `default` is the role's
effective default. `pinned` reports whether an existing thread has an explicit pin; it is false when listing styles
for a new thread. `styles` contains `manual`, `selective`, `balanced` and `aggressive`, in that order. Each entry's
`current` and `default` flags correspond to the top-level fields.

The form with a `STYLE` operand, `skein delegate THREAD STYLE`, records new terms instead and does not emit this
document.

## `skein_cost` (version 1)

| Field | Type | Presence |
|---|---|---|
| `skein_cost` | integer `1` | required |
| `rows` | `array<CostRow>` | required |
| `total` | `Sum` | required |
| `missing` | `array<string>` | required |

`CostRow`: `day: string|null`, `model: string`, `through: string`, `sum: Sum`.

## `skein_stats` (version 1)

| Field | Type | Presence |
|---|---|---|
| `skein_stats` | integer `1` | required |
| `periods` | `array<Period>` | required |
| `models` | `array<ModelUsage>` | required |
| `records` | `Records` | required |
| `missing` | `array<string>` | required |

`Period`: `period: string`, `from: string|null` (date `YYYY-MM-DD`), `usage: UsageTotal`.
`ModelUsage`: `model: string`, `through: string`, `usage: UsageTotal`.
`Records`: `busiest_day: {day: string, requests: integer}|null`,
`longest_response: {tokens: integer, model: string, day: string|null}|null`,
`longest_working_thread: {thread: string, ms: integer}|null`,
`most_expensive_thread: {thread: string, settled: string}|null`.

## `skein_diff` (version 1)

| Field | Type | Presence |
|---|---|---|
| `skein_diff` | integer `1` | required |
| `asked` | `string`\|`null` | required |
| `state` | `string` | required |
| `change` | `string` | required |
| `can_undo` | `boolean` | required |
| `notes` | `array<string>` | required |
| `patch` | `string` | required |

## `skein_fork` (version 1)

| Field | Type | Presence |
|---|---|---|
| `skein_fork` | integer `1` | required |
| `messages` | `array<ForkMessage>` | required |

`ForkMessage`: `number: integer`, `at: integer|null`, `text: string`, `by_lead: boolean`,
`attachments: integer`, `with: array<string>`, `files_changed_since: boolean`.

## `skein_mcp` (version 1)

Returned by `skein mcp -j` for each subcommand:

- `list` (default): `skein_mcp: 1`, `servers: array<McpServer>`, `ignored_project_configs: array<string>`.
- `show`, `approve`, `revoke`: `skein_mcp: 1`, `server: McpServer`.
- `add`: `skein_mcp: 1`, `server: McpServer`, `path: string`.
- `discover`: `skein_mcp: 1`, `server: McpServer`, `discovered_count: integer`.
- `rm`: `skein_mcp: 1`, `removed: string`.

`McpServer`: `name: string`, `command: string`, `args: array<string>`, `env_allow: array<string>`,
`approved: boolean`, `timeout_seconds: integer`, `max_output_bytes: integer`, `about: string|null`,
`tools: array<McpTool>`.

`McpTool`: `name: string`, `description: string`, `input_schema: object`.

## `skein_tools` (version 1)

Returned by `skein tools -j` for each subcommand:

- `list` (default): `skein_tools: 1`, `optional: array<OptionalTool>`, `custom: array<CustomTool>`, `mcp: array<DiscoveredMcpTool>`.
- `show`, `approve`, `revoke`: `skein_tools: 1`, `custom_tool: CustomTool`.
- `add`: `skein_tools: 1`, `custom_tool: CustomTool`, `path: string`.
- `rm`: `skein_tools: 1`, `removed: string`.

`OptionalTool`: `name: string`, `binary: string`, `available: boolean`, `path: string|null`,
`category: string`, `fallback: string`, `bounded_usage: string`, `[sandbox_usable: boolean]`,
`[limitation: string]`.

`CustomTool`: `name: string`, `command: string`, `args: array<string>`, `description: string`,
`input_schema: object`, `env_allow: array<string>`, `approved: boolean`, `timeout_seconds: integer`,
`max_output_bytes: integer`.

`DiscoveredMcpTool`: `server: string`, `approved: boolean`, `name: string`, `description: string`,
`input_schema: object`.

## Stability rules

Each document format has its own version. Writers MAY add optional fields
without changing the version. Within a version, writers MUST preserve the
names, types, and meanings of existing fields. Writers MUST use a new
version to add a required field, remove a field, or change the nullability
of a required field.

For example, adding `readiness`, `readiness_note`, `RouteChoice.context_tokens`,
`RoleChoice.search`, `terms.delegation`, `RoleChoice.delegation`, and
`RoleChoice.mcp` left the corresponding document versions unchanged. Version 0.6.0
raised the versions of `skein_list`, `show -j`, `skein_export` format, `skein_model`,
`skein_set`, `skein_set_preview`, `skein_role`, and `skein_role_preview` for the
recorded-access and prompt-only role changes.

When a required nullable field has no value, writers MUST include it as
`null`. Writers MUST omit inapplicable optional fields. They MUST NOT
write `null` for an optional field unless its type permits `null`.

`tests/json_contracts.rs` checks versions, field types, required presence,
the distinction between nullable and optional fields, nested objects, and
representative errors.
