# Role resolution and inheritance port plan

Implementation status: milestone R1 is implemented in `src/role.cob`,
`src/role_prompts.c`, `tests/role_probe.cob`, and `tests/test_role.py`
(check_name, precedence/discovery, symlink-safe reads, role schema,
inheritance/merge, prompts, `Role::parts()`, list and `default_role`). The
worker-side delegation policy is implemented in `src/role_policy.cob` with
`tests/test_role_policy.py`. `role::settings`/RunConfig assembly, route
loading/selection, offers, specialists, and route readiness remain
unimplemented. No production Rust changes. The behavioral authority is `src/role.rs`, with supporting definitions in `src/config.rs`,
`src/prompts/roles.rs`, `src/run.rs`, `src/price.rs`, `src/sandbox/mod.rs`,
`src/credential.rs`, `src/provider/models.rs`, `src/provider/responses.rs`,
`src/provider/chatgpt_auth.rs`, and `src/provider/claude_code.rs`. Existing
COBOL configuration validation lives in `experiments/cobol/src/config.cob`.
Guarantees touched: `PERM-01` through `PERM-06` in `DESIGN.md`.

## 1. Files, locations, precedence, and macOS discovery

### Locations

All role paths are relative to an explicitly supplied configuration directory
`config` (normally `~/.config/skein`; tests pass a temporary directory):

- User roles: `<config>/roles/<name>.json` and/or `<name>.md`.
- User routes: `<config>/routes/<name>.json` (plural directory).
- User search services: `<config>/search/<name>.json` (singular directory).
- Project roles: `<repo>/.skein/roles/<name>.json` and/or `<name>.md`.
- Built-in roles: compiled-in prompts and settings in
  `src/prompts/roles.rs` (`BUILT_IN_ROLES`), with no files on disk.

A role or route name is a file name and must pass `check_name`
(`src/role.rs:205-213`): 1..=40 bytes, lowercase ASCII letters, digits, and
hyphens only, and not starting with `-`. Error:
`<what> <name>: use only lowercase letters, digits and hyphens`.

### Project discovery

`project(here)` (`src/role.rs:507-517`) works as follows:

1. Canonicalize `here`; if canonicalization fails, there is no project role
   directory.
2. Walk ancestors from `here` upward. Find the first ancestor containing
   `.git` (either a file or directory; `exists()` follows links). If none is
   found, the search limit is `here` itself only.
3. Check each ancestor from `here` through that repository root (inclusive)
   for `.skein/roles` being a directory; the nearest one wins.
4. `project_root(here)` is the canonicalized parent of the parent of that
   roles directory (i.e. the repository root).

`look` and `talk` can never be project roles (`DEFAULT_ROLES`,
`src/role.rs:198`, `671`). Project discovery must not escape the repository
boundary into a parent repository.

On macOS, the COBOL experiment should receive `config` and `here` as explicit
parameters (probe environment variables in tests), and use `HOME` from the
environment for `short()` display (`src/role.rs:216-224`). Do not derive the
config directory from the passwd entry: existing `sp_get_home` uses
`getpwuid_r`, whereas Rust's `short()` and sandbox checks read `HOME`. Use
`sp_realpath`, `sp_is_dir`, and `sp_file_exists` from `osshim.c`; path
joining/ancestor walking can be done in COBOL or a small C helper.

### Precedence

`find` (`src/role.rs:663-692`) and `all`/`precedence_layers`
(`src/role.rs:1073-1168`) use this order:

1. **User**: `<config>/roles/<name>.json` or `.md` (either file makes the role
   active). A user file shadows project and built-in roles.
2. **Project**: `<project>/.skein/roles/<name>.json` or `.md`, unless the name
   is `look` or `talk`. Ignored when a user role exists.
3. **Built-in**: only if `name` is in `BUILT_IN_ROLES` **and**
   `<config>/roles/look.json` exists (`src/role.rs:676-679`, `1077-1079`,
   `1153`). If no `look.json` exists, built-ins are unavailable and a missing
   role error is reported:
   `there is no role "name": no file <short config>/roles/name.json`.

Built-in roles (`src/prompts/roles.rs:12-31`):

| Name | Default settings JSON | Prompt file |
| --- | --- | --- |
| `audit` | none | `audit.md` (941 B) |
| `debug` | none | `debug.md` (701 B) |
| `explore` | `{"like":"look","effort":"low","limits":{"max_requests":10,"max_tool_calls":25,"max_wall_seconds":180}}` | `explore.md` (453 B) |
| `plan` | none | `plan.md` (685 B) |
| `research` | none | `research.md` (994 B) |
| `review` | none | `review.md` (861 B) |
| `talk` | `{"like":"look","view":null}` | `talk.md` (1081 B) |
| `test` | none | `test.md` (607 B) |

Built-in prompts are ASCII, newline-terminated Markdown. `default_prompt`
(`src/role.rs:1017-1025`) uses a built-in prompt for a **user** role that
defines settings for a built-in name but no `.md` file, provided
`system_prompt` is absent; for `talk`, this additionally requires
`"view": null` in the user's settings.

### File reading and symlink rules

`text()` (`src/role.rs:583-626`):

- Role `.json` and `.md` files are limited to 64 KiB (`MAX_PROMPT_BYTES`).
  Missing files are `None`; non-regular files or files over 64 KiB produce
  `<short path>: it is not a regular file of at most 64 kB`.
- User and built-in reads open with `O_NONBLOCK` (avoid blocking on FIFOs);
  symlinks are not rejected for user roles, but the target must be a regular
  file.
- Project role reads use `open_without_symlinks` (`src/role.rs:628-644`):
  open the parent directory, then open the last three path components
  (`.skein`, `roles`, `<name>.<ext>`) with `O_NOFOLLOW`, `O_NONBLOCK`,
  `O_CLOEXEC` and `O_DIRECTORY` for the two directories. Any symlink at those
  steps (ELOOP/ENOTDIR/EMLINK) is rejected with:
  `<short path>: it is a symbolic link, which is not allowed for project roles`.
- `files()` reads both extensions independently; the role's files list keeps
  `.json` before `.md`, then appends inherited role files.
- Route and search files use the ordinary `load()` path (`src/role.rs:345-355`),
  not the 64 KiB role limit; use the existing 4 MiB configuration buffer.

## 2. JSON schemas and exact parsing rules

### Strict JSON behavior

`parse()` (`src/role.rs:357-382`) and `config.rs`:

- Reject unknown fields at every object level (`#[serde(deny_unknown_fields)]`).
- Reject duplicate object keys at any depth. `JSON-PARSE` already fails with
  `duplicate_key` and a byte position; Rust reports
  `duplicate JSON key: "<key>" at line N column M`.
- Reject legacy names before schema validation: top-level `"helpers"` (even
  null) and `limits.max_helper_requests` (when `limits` is an object), with:
  - `"helpers" is now called "subagents"; rename it in this file`
  - `"max_helper_requests" is now called "max_subagent_requests"; rename it in this file`
- Settings-file errors carry the code `invalid_settings_file:`. Role loading
  wraps them as
  `invalid_settings_file: role "<name>": <short path>: <plain error>`
  (`src/role.rs:823-826`, `events::reworded`), and inherited-file parse errors
  as `invalid_settings_file: role "<like>": <plain error>`. Route/search file
  errors are wrapped similarly with `route "<name>"` / `search "<name>"`.
- Rust `plain()` (`src/role.rs:391-426`) converts serde messages to
  `line N: unknown setting "x"; did you mean "y"?` (or lists valid names),
  `line N: the setting "x" is missing`, etc. Exact serde wording and
  line/column extraction are not required for parity with existing
  `config.cob`; preserve the code prefix and semantic message text.

### `RoleFile` schema (`src/role.rs:32-106`)

All fields are optional. JSON `null` on an `Option<T>` field means absent/None
except `view`, which distinguishes missing from explicit `null`.

| Field | Type | Merge / default behavior | Project/built-in restriction |
| --- | --- | --- | --- |
| `like` | string | Inherited role name | Allowed |
| `about` | string | Fallback to Markdown `# ` heading | Allowed |
| `routes` | array of strings | Replaces inherited; also controls `subagents` filtering | Forbidden |
| `preferred_model` | string | Replaces inherited; cleared if outside own `routes` | Forbidden |
| `subagents` | array of strings | Replaces inherited; if own `routes` set and this absent, filter inherited to own routes | Forbidden |
| `delegate_roles` | array of strings | Replaces inherited; default `[]` | Forbidden |
| `auto_delegate` | bool | Default `delegate_roles` non-empty | Forbidden |
| `delegation` | `manual`/`selective`/`balanced`/`aggressive` | Replaces inherited; default from role name | Forbidden |
| `allow_project_roles` | array of strings | Replaces inherited; entries `"<abs-dir>:<role>"` | Forbidden |
| `web` | bool | Default `false` | Forbidden |
| `search` | string | Default `None` | Forbidden |
| `clarify` | bool | Default `false` | Forbidden |
| `mcp` | array of strings | Default `[]` | Forbidden |
| `tools` | array of strings | Default `[]` | Forbidden |
| `tool_guidance` | bool | Default `true` | Forbidden |
| `system_prompt` | string | Conflicts with Markdown prompt body | Allowed |
| `effort` | string | Replaces inherited; applied only if route supports it | Allowed |
| `view` | `ViewConfig` or `null` | Missing inherits; `null` removes inherited view; object replaces | Only `null` allowed |
| `limits` | `RunLimitsConfig` or `null` | Per-key merge if both objects; otherwise replace/remove | Allowed; clamped to inherited |
| `stop` | `StopConfig` or `null` | Per-key merge if both objects; otherwise replace/remove | Forbidden |

Nested schemas:

- `RunLimitsConfig` (`src/config.rs:176-234`), defaults:
  `max_requests=20` (1..=200), `max_tool_calls=40` (1..=500),
  `max_wall_seconds=600` (1..=28800), `max_subagent_requests=100` (0..=500),
  `max_searches=40` (0..=500), `max_subagent_concurrency=8` (1..=8).
  Unknown fields rejected; values are non-negative integers at parse time;
  bounds are checked in `SkeinConfig::validate()`.
- `StopConfig` (`src/config.rs:64-106`): `warn_usd` default `"1.00"`,
  `stop_usd` default `"5.00"`, both strings; `amounts()` requires stop > 0
  and `warn <= stop`.
- `ViewConfig` (`src/config.rs:112-173`): `read` required array of absolute
  path strings; `write` default `[]`; `timeout_seconds` default 60
  (1..=600); `max_output_bytes` default 16384 (256..=262144). Unknown fields
  rejected. Path/bounds validation happens in `ViewConfig::validate()` when
  `role::settings` calls `RunConfig::validate()`, not during `role::open`.
- `SearchService` (`src/search/mod.rs:156-216`): strict object with
  `name` (must be empty in file; set from file name), `service` (`parallel`),
  `url`, `mode`, `credential_file`, `price_usd`, `checked_on`; `check()`
  validates decimal price, date, Parallel endpoints
  (`https://eu.parallel.ai/v1/search` or `https://api.parallel.ai/v1/search`),
  modes `fast|turbo|basic|advanced`, and rejects `advanced` at the EU URL.

### Prompt, heading, and inheritance build (`build`, `src/role.rs:803-972`)

1. If no `.md` text was read and the role is a user role with settings, try
   `default_prompt(name, settings)`.
2. If no settings JSON was read, use `base(name)` for non-project roles (so a
   user `.md` overriding a built-in inherits that built-in's base settings).
3. Parse settings into `RoleFile`.
4. Parse prompt text: trim whitespace; if it starts with `# `, the first line
   (trimmed) is the heading/title and the remainder after the newline
   (trimmed) is the prompt body; otherwise there is no heading and the whole
   trimmed text is the body. Empty body becomes `None`.
5. If both a non-empty Markdown body and `system_prompt` exist:
   `the prompt is defined both here and in <name>.md; remove one of them`.
   `told = markdown_body.or(system_prompt)`.
   `about = own.about.or(heading)`.
6. For non-user roles (`Project` and `Skein`), inspect the **original** own
   JSON for forbidden keys, counting explicit `null` as setting the key
   except for `view: null` (`src/role.rs:842-877`). Forbidden list:
   `routes, preferred_model, subagents, delegate_roles, auto_delegate,
   delegation, allow_project_roles, web, search, clarify, mcp, tools,
   tool_guidance, view, stop`. Error:
   `a project role can't set "<key>": only your own roles determine who
   receives the files, what can be changed and how much can be spent. Use
   "like" to inherit from one of them`.
7. Resolve `like`:
   - explicit `like` -> use it;
   - no settings at all (e.g. project `.md` only) -> `look`;
   - settings present with `routes` -> standalone role (no inheritance);
   - settings present without `routes` -> error
     `specify "routes", or "like" with the name of another role`.
8. If standalone, build the `Role` directly. Otherwise:
   - `check_name("role", like)`.
   - The inherited role must be a **user** role (`<config>/roles/<like>.*`),
     must have a JSON settings file, must not itself have `like`, and must
     have `routes`. Errors:
     `it inherits from "<like>", which is not one of your roles` and
     `it inherits from "<like>", which itself inherits; name a role that
     defines "routes"`.
   - Merge raw fields: own field present overrides inherited (including
     `null` removing an optional value); `limits` and `stop` merge one level
     of keys when both are objects (shallow `old.extend(new)`), otherwise
     own replaces inherited; `view` uses missing/inherit, null/remove,
     object/replace. Then apply defaults from `whole()`.
   - If own sets `routes`: if own `subagents` is absent, retain only inherited
     `subagents` that are in own routes; if own `preferred_model` is absent
     and inherited preferred is not in own routes, clear it.
   - For non-user roles (`Project`/`Skein`), clamp each `limits` field to
     `min(merged_value, inherited_base_value)` (using defaults for absent
     fields). A project role can reduce limits but never raise them.
   - Prompt joining: inherited prompt first (body from inherited `.md`, else
     inherited `system_prompt`), then own `told`, joined with `"\n\n"`.
     Special `talk` rule: if `name == "talk"`, `from != Project`, effective
     view is absent/`null`, and the inherited role has a non-null view, the
     inherited prompt is suppressed (`blind`, `src/role.rs:947-956`).
   - `files` = own files followed by inherited files.

`whole()` (`src/role.rs:974-1010`) defaults: `routes=[]`,
`delegate_roles=[]`, `auto_delegate = !delegate_roles.is_empty()`,
`allow_project_roles=[]`, `web=false`, `clarify=false`, `mcp=[]`,
`tools=[]`, `tool_guidance=true`, `view=file.view.flatten()`,
`limits=file.limits`, `stop=file.stop`, `own_prompt` is own body.

### Listing and helpers

- `user_roles(config)`: sorted unique stems of `.json`/`.md` files in
  `<config>/roles` (`src/role.rs:1052-1071`).
- `all(config, here)`: user roles, then project names filtered by
  `check_name` and excluding `look`/`talk`, then built-in names (only when
  `look.json` exists), deduplicated in that order (`src/role.rs:1075-1089`).
- `precedence_layers`: user/project/built-in layers in order with active flag
  and notes (`shadowed by your role`, `ignored: projects cannot override
  default roles look and talk`, `shadowed by higher-precedence role`).
- `default_role(config, here)`: `look` unless its resolved view contains an
  excluded read directory (home or Skein-owned paths) **and** `talk` resolves
  to no view; then `talk` (`src/role.rs:1039-1050`).

## 3. `role::settings` assembly

`settings(folder, role, route, here)` (`src/role.rs:1919-2051`) is the main
entry point to port.

1. Validate the opened role:
   - `preferred_model` must be in `routes`:
     `role "<role>": "preferred_model" names "<p>", which is not one of its routes`.
   - Every `delegate_roles` entry passes `check_name("delegate_roles", ...)`.
   - Every `allow_project_roles` entry parses as
     `"<absolute project dir>:<role>"` via `rsplit_once(':')`, has a
     non-empty absolute dir with no ASCII control characters, and passes
     `check_name` on the role part; the role must appear in `delegate_roles`:
     `role "<role>": "allow_project_roles" contains "<entry>", whose role
     "<r>" is not in "delegate_roles"`.
2. Choose the route:
   - First route = `preferred_model` or `routes[0]`; if none:
     `role "<role>" doesn't name any routes`.
   - Explicit route must be in `routes`; otherwise error
     `role "<role>" doesn't allow route "<name>"; allowed routes: <list>`
     plus `; did you mean "<did>"?` when `suggest_route` finds exactly one
     candidate (prefix, token, or Levenshtein <= 2). Suggestions consider
     allowed routes first, then other configured route file names.
3. Validate explicit `subagents` entries are all in `routes`:
   `role "<role>": "subagents" contains "<r>", which is not one of its routes`.
4. Load route file strictly (`load_route`): `RouteConfig` validation and
   canonicalization reuse `CONFIG-ROUTE-PARSE`; for `billing=subscription`,
   fill missing `context_tokens` from the 8-entry `SUBSCRIPTION_MODELS`
   table (`src/provider/models.rs:12-67`). Apply role `effort` only when it
   appears in `route.levels()` (`src/role.rs:1491-1496`).
5. `can_start_subagents = view.is_some() || (SANDBOX_AVAILABLE && (web ||
   search.is_some()))`; on macOS `SANDBOX_AVAILABLE` is true. When true, build
   offers; otherwise offers/excluded routes are empty.
6. `offers(folder, role, own_route)` (`src/role.rs:1654-1696`):
   - Candidate list = explicit `subagents`, or `routes` if absent.
   - Skip unreadable/invalid route files.
   - If `subagents` is absent, skip metered non-loopback routes other than
     the thread's own route (`route.spends_money()`).
   - Run `check_route_readiness`; `NotReady` routes are omitted and recorded
     in `excluded_subagent_routes` with the reason; `UnverifiableOffline` and
     `Ready` remain.
   - Offer words: `[model, good_for or subscription model description, cost
     label, effort <levels joined by />]` joined by `"; "`. Cost label:
     priced metered -> `PriceConfig::for_models()`; unpriced metered ->
     `metered`; local -> `local`; subscription -> `subscription`.
7. `specialist_offers` (`src/role.rs:1888-1910`): only when
   `can_start_subagents && auto_delegate && !offers.is_empty()`. Iterate
   `delegate_roles` in order, deduplicating names, and omit ineligible roles
   silently. `evaluate_specialist` (`src/role.rs:1702-1884`):
   - Open specialist in the same config/here; errors omit the offer.
   - Project specialist requires `is_project_role_opted_in`: entry role name
     matches and canonicalized entry directory equals canonicalized
     `project_root(here)` (repository root of the active `.skein/roles`).
   - Specialist `preferred_model` must be in its routes.
   - Eligible routes = preferred/default route first if present in lead
     offers and specialist routes, then remaining specialist routes in order,
     deduplicated; drop routes whose readiness is `NotReady`; error/omit if
     empty (`shares no allowed subagent routes with this lead`).
   - `preferred_route` = eligible specialist preferred route, else first
     eligible route.
   - View capabilities: resolve both views (`"."` -> `here`), canonicalize
     every read/write path; `can_read` if the canonical read-path
     intersections are non-empty using `starts_with` (equal or nested);
     `can_write = can_read && write intersection non-empty`. Missing view on
     either side -> both false.
   - `web = lead.web && spec.web`; `search = lead.search.is_some() &&
     lead.search == spec.search` (both gated by sandbox availability).
   - Require `can_read || web || search`, else omit with
     `has no file, web, or search capabilities permitted by both roles`.
   - Intersect limits by minimum of `max_requests`, `max_tool_calls`,
     `max_wall_seconds`, `max_subagent_concurrency` (defaults when absent).
   - Purpose = specialist `about`, else first sentence/line of
     `system_prompt` split after `.` or newline, trimmed; quoted with `“...”`
     (inner curly quotes replaced by `'`) when specialist is a project role.
   - Access text is the 12-way table in `src/role.rs:1814-1827`.
   - Route briefs: `<name>[*] (<model>, <cost label>)`, with `*` on the
     preferred route only when more than one route is eligible.
   - Summary parts joined by `"; "`: optional purpose, `authority: <access>`,
     `routes: <briefs>`, optional `effort: <effort>`, and
     `limits: <= <req> req, <= <cmd> cmd, <= <secs>s, concurrency <conc>`.
8. Validate `stop.amounts()` as `role "<role>": <error>`. Resolve view `"."`
   to `here` and set `ViewSettings.keys = keys(folder)` (credential files
   named by all `routes/*.json` and, if present, `search/*.json`; unreadable
   or malformed files fail closed). Load `search_file` if `role.search` is
   set. Delegation = explicit `delegation`, else `balanced` for
   `research|review|audit`, `selective` otherwise.
9. Assemble `RunConfig` (`src/run.rs:80-134`): `route`, `system_prompt`,
   default `authority {allow_dispatch:true}`, resolved view, limits, stop,
   offers, specialists, `delegate_roles`, `auto_delegate`, `delegation`,
   `allow_project_roles`, `subagent=false`, `pages=null`, `web = role.web &&
   !offers.is_empty()`, `search = loaded search filtered to !offers.is_empty()`,
   `clarify`, `mcp`, `custom_tools=role.tools`,
   `tool_guidance_enabled=role.tool_guidance`, `config_dir=folder`,
   `origin` (none for user roles; `{from, like}` for project/built-in when
   inherited), `view_notice=null`, `excluded_subagent_routes`.
10. If the chosen route does not spend money and there is no search service,
    clear `stop`. Validate the assembled config (route/view/limits/stop
    checks); errors are wrapped as `route "<route_name>": <error>`. Return
    the config and chosen route name.

## 4. COBOL module and interface proposal

### Files and build

- Add `src/role.cob` (new). Keep `src/config.cob` behavior unchanged; add
  additive helper entries only if needed:
  - a route accessor entry (or `role.cob` parses the canonical route JSON
    emitted by `CONFIG-ROUTE-PARSE`) so role code can read `base_url`,
    `model`, `billing`, `claude_code`, `credential_file`, `credits_blocked_on`,
    `efforts`, `reasoning_effort`, `context_tokens`, `good_for`, `price`,
    `provider_only`, `expected_response_provider`, `stream`, etc.;
  - a validation entry for assembled view/limits/stop or reuse the existing
    validation paragraphs without changing current error text.
- Add `src/role_prompts.c` (generated from `src/prompts/roles/*.md` and checked
  in) exposing exact byte strings for the 8 built-in prompts. Fixed-format
  COBOL literals are awkward at 72 columns and 1 KiB prompts; a C table is
  simple and testable byte-for-byte. Do not change Rust.
- Add C helpers in `osshim.c`:
  - `sp_read_role_text(path, len, buf, max, len_out, kind_out, errno_out)`:
    - for user roles: `open` with `O_RDONLY|O_NONBLOCK`, require regular
      file, read up to `max+1`, reject >64 KiB;
    - for project roles: open parent, then `openat` last three components
      with `O_NOFOLLOW|O_NONBLOCK|O_CLOEXEC` (`O_DIRECTORY` for first two),
      map ELOOP/ENOTDIR/EMLINK to symlink rejection;
    - return distinct "missing", "symlink", "not regular/too large", and
      I/O error statuses. Existing `sp_read_plain_file` only applies
      `O_NOFOLLOW` to the final component and `sp_read_file` follows
      symlinks, so neither is sufficient for project roles.
  - Optional `sp_lstat_kind` for `precedence_layers` (detect `.json`/`.md`
    existence including dangling symlinks, matching `symlink_metadata().is_ok()`).
  - Optional path/ancestor helper for canonical project discovery, or use
    `sp_realpath` plus COBOL path splitting.
  - `sp_read_private_file` (or metadata getter for uid/mode/size) if
    metered/local route readiness is implemented in COBOL (see §5).

### Entry points

Use explicit lengths and fixed buffers consistent with existing modules;
return error text in a 512-byte buffer. Suggested linkage:

- `ROLE-CHECK-NAME USING L-WHAT L-WHATLEN L-NAME L-NAMELEN L-ERR`
  returns empty error on success.
- `ROLE-OPEN USING L-CONFIG L-CONFIGLEN L-NAME L-NAMELEN L-HERE L-HERELEN
  L-JSON L-JSONMAX L-JSONLEN L-ERR`
  resolves precedence, loads/parses/merges, and emits a canonical Role JSON
  object for probes/tests (or fills a documented working-storage role table
  plus `ROLE-ROLE-JSON`).
- `ROLE-SETTINGS USING L-CONFIG L-CONFIGLEN L-NAME L-NAMELEN
  L-ROUTE L-ROUTELEN L-HERE L-HERELEN L-JSON L-JSONMAX L-JSONLEN
  L-ROUTE-NAME L-ROUTE-NAMEMAX L-ROUTE-NAMELEN L-ERR`
  implements §3 and emits canonical RunConfig JSON.
- `ROLE-LIST USING L-CONFIG L-CONFIGLEN L-HERE L-HERELEN L-JSON
  L-JSONMAX L-JSONLEN L-ERR` emits `user_roles`, `all`,
  `precedence_layers`, and `default_role`.
- Internal paragraphs: `ROLE-FIND`, `ROLE-BUILD`, `ROLE-MERGE`,
  `ROLE-PROMPT-HEADING`, `ROLE-LOAD-ROUTE`, `ROLE-OFFERS`,
  `ROLE-EVALUATE-SPECIALIST`, `ROLE-CHECK-READINESS`,
  `ROLE-PROJECT-OPT-IN`, `ROLE-INTERSECT-PATHS`, `ROLE-KEYS`.
- Keep UI/editing helpers (`preview`, `try_out`, `role_broken_by`,
  `followers`, `permission_source`, `summary`, `reach`, `blocked_reason`,
  `web_only_here_description`) out of the first port; they are application
  presentation/editing helpers, not resolution inputs. `suggest_route`,
  `format_unknown_route`, `short`, and `Origin::words` are small and should
  be ported because `settings` and tests use them.

### Fixed-buffer limits

Explicitly return `resource_limit: ...` rather than truncating:

- Role `.json`/`.md` file: 65,536 bytes + 1-byte over-limit detection per
  file. Joined `system_prompt`: 131,072 bytes + separator (two 64 KiB
  prompts).
- Paths: 4,096 bytes. Names: 64-byte storage after `check_name` (40-byte
  semantic limit).
- Role list fields (`routes`, `subagents`, `delegate_roles`,
  `allow_project_roles`, `mcp`, `tools`): 64 entries each, 256 bytes per
  entry. View `read`/`write`: 32 each (matching `config.cob`/sandbox).
- Route/search JSON: existing 4 MiB JSON source buffer and 32,768 node limit.
  Canonical output JSON: 1 MiB. Offers: 64; specialists: 64; excluded
  routes: 64; credential keys: 256 x 4,096 bytes.
- Built-in prompts: 8 entries, each <= 2,048 bytes.

### Diagnostics

- Preserve the `invalid_settings_file:` code on role and route schema errors;
  format role errors as
  `invalid_settings_file: role "<name>": <short path>: line <N>: <message>`
  (and `role "<like>": ...` for inherited parse errors).
- Use Rust's exact semantic messages for inheritance, project permission,
  route selection, specialist eligibility, `check_name`, and stop/limit
  validation (listed in §2-3).
- Compute line numbers from `JSON-PARSE` byte positions when practical;
  otherwise emit the same message without line/column, consistent with
  `docs/limitations.md` ("schema errors use descriptive text without serde's
  line/column suffix"). Unknown-field diagnostics should name the field and
  either suggest the closest valid name or list valid names; duplicate-key
  diagnostics should include `duplicate JSON key` (adding key name requires
  extending `json.cob`, otherwise report the generic duplicate-key error).
- `short(path)` abbreviates `$HOME/` to `~/`.

### Implementation order

1. C shims + prompt table + `check_name` + role JSON schema parser with
   unknown-field/duplicate/legacy checks and 64 KiB limits.
2. `find`/`build`/prompt heading/merge/defaults/precedence layers/list.
3. Route loading through `config.cob`, subscription model table, effort
   application, route selection/suggestions.
4. `settings` assembly: stop/view/search/keys, delegation, RunConfig
   validation and canonical output.
5. Offers and specialists, readiness subset, path intersection and summaries.
6. Differential probe and tests; update `parity-matrix.md`,
   `limitations.md`, and `README.md` after behavior lands.

## 5. Behaviors needing shims, partial support, or deferral

1. **Project symlink-safe reads require a C shim.** `role.rs:628-644` uses
   `openat` with `O_NOFOLLOW` across `.skein`, `roles`, and the file. Existing
   `osshim.c` `sp_read_plain_file` only opens the final component with
   `O_NOFOLLOW` (parent symlinks followed) and `sp_read_file` follows
   symlinks. Add the `openat` chain shim and test symlinks at all three
   levels.
2. **`HOME` vs passwd mismatch.** `sp_get_home` reads `getpwuid_r`, while
   `role::short` and sandbox exclusions use the `HOME` environment
   variable. Read `HOME` via `ACCEPT ... FROM ENVIRONMENT` (or pass it
   explicitly) for path shortening and exclusion checks.
3. **Route readiness is only partially portable.** `check_route_readiness`
   (`src/role.rs:1554-1648`) calls credential-file validation
   (`credential::read_key`: O_NOFOLLOW/O_NONBLOCK, regular file, owner
   `euid`, mode `& 0o077 == 0`, <=64 KiB, trimmed key >=8 ASCII graphic
   characters), ChatGPT stored-sign-in checks (`provider/chatgpt_auth.rs`),
   Claude Code lockout/route checks, cached `models.json`, and subscription
   route validation. `docs/limitations.md` records that credential-file
   loading, Responses API, and Claude Code transport are not ported. For the
   first port:
   - Implement local/metered readiness in COBOL with a private-file C
     helper: local without credential file -> `Ready`; local with credential
     file -> validate key then `Ready`; metered with missing/unreadable key
     -> `NotReady` with the same messages; metered with valid key ->
     `UnverifiableOffline("API key and balance not verified offline")`.
   - Treat subscription/Claude Code readiness as a named gap (do not guess
     `Ready`); differential fixtures should use local/metered routes, or
     mark those cases expected-gap until the provider subsystems are ported.
4. **`PriceConfig::for_models()` formatting is not in `config.cob`.**
   Offers and specialist route briefs include price text from
   `src/price.rs:112-278` (`amounts`, conditional `words`, weekday names,
   legacy `also`). `config.cob` currently validates/emits price JSON raw
   (`docs/limitations.md`). Port this deterministic formatter to match
   priced-route offers, or initially restrict offer differential tests to
   unpriced metered/local/subscription routes and record the gap.
5. **`keys(config)` fails closed on every route/search JSON file.** With a
   view, `role::settings` scans all `routes/*.json` and `search/*.json` for
   `credential_file` and fails on unreadable/malformed files
   (`src/role.rs:446-503`). `sp_list_dir` exists; COBOL must implement the
   scan and strict JSON parse. Sandbox currently accepts credential paths
   separately, so this is new role-layer work, not a sandbox change.
6. **Search service parsing is small but web/search execution is out of
   scope.** `search_file` only needs the `SearchService` schema and Parallel
   endpoint/mode/date/price checks to populate `RunConfig.search`; actual
   search execution remains unported.
7. **Built-in prompt embedding.** Rust uses `include_str!`; COBOL cannot.
   Check in a generated C or COBOL table from `src/prompts/roles/*.md` and add
   a test that compares each prompt byte-for-byte with the source file.
8. **Application-only helpers.** `preview`, `try_out`, `role_broken_by`,
   `followers`, `permission_source`, and display functions (`summary`,
   `reach`, `blocked_reason`, `web_only_here_description`) can be deferred;
   none are needed to resolve roles or assemble `RunConfig`. `default_role`
   needs the sandbox exclusion rules already present in `sandbox.cob` plus
   both passwd/HOME homes as in `src/sandbox/mod.rs:366-384`.

## 6. Test plan and differential harness

Extend `experiments/cobol/diff/src/main.rs` (linked against the real `skein`
crate) with commands that call the public Rust API and print JSON:

- `role-open <config> <role> <here>`: `role::open`, serialize `Role` fields
  including `from`, `like`, `files`, `about`, `routes`, `preferred_model`,
  `effort`, `delegate_roles`, `auto_delegate`, `delegation`,
  `allow_project_roles`, `web`, `search`, `clarify`, `mcp`, `tools`,
  `tool_guidance`, `system_prompt`, `own_prompt`, `Role::parts()` (view,
  limits, stop, subagents), `can_start_subagents`, `origin().to_string()`.
- `role-settings <config> <role> <route|""> <here>`: `role::settings`, output
  `route_name` plus canonical `RunConfig` fields (`route` including
  subscription `context_tokens` and applied `reasoning_effort`,
  `system_prompt`, `authority`, resolved view including `keys`, `limits`,
  `stop`, `subagents` offers, `specialists` with all `SpecialistOffer`
  fields, `delegate_roles`, `auto_delegate`, `delegation`,
  `allow_project_roles`, `web`, `search`, `clarify`, `mcp`, `custom_tools`,
  `tool_guidance_enabled`, `origin`, `excluded_subagent_routes`).
- `role-list <config> <here>`: `user_roles`, `all`, `precedence_layers`,
  `default_role`, and optionally `check_name`/`suggest_route` cases.
- Add `tests/role_probe.cob` (mode/config/role/route/here via environment,
  same `OK`/`ERR` convention as `config_probe.cob`) and build it in
  `build.sh` with `src/role.cob src/config.cob src/json.cob src/osshim.c
  src/role_prompts.c`. Add `tests/test_role.py` that builds both binaries
  like `tests/test_config.py` and compares parsed JSON for valid cases and
  failure plus error prefix/substring for invalid cases.

Fixture cases (set `HOME` and temp `config`/`here` for both binaries):

1. **Precedence/discovery**: user shadows project and built-in; project
   shadows built-in; `look`/`talk` ignore project files; project applies in
   nested subdirectory, not outside `.git` root or in sibling repo; built-ins
   unavailable without `look.json`; user `.json` + `.md` both read;
   `precedence_layers` notes; `all` order/dedup.
2. **Built-ins/prompts**: each of 8 built-in prompts matches source bytes;
   heading stripped from body; `about` from heading or JSON; `explore` base
   settings/limits/effort; `talk` `view:null` and blind inherited prompt;
   user settings-only built-in role gets default prompt (and `talk` only with
   `view:null`); prompt + `system_prompt` conflict; prompt join order.
3. **Inheritance/merge**: project role inherits user role permissions;
   project forbidden keys (including explicit `null` for all forbidden keys,
   `view:null` allowed); project limits clamp (raise clamped, lower kept);
   project `.md` only inherits `look`; missing/non-user/self-inheriting
   target errors; own `routes` filters inherited `subagents` and clears
   out-of-range `preferred_model`; per-key `limits`/`stop` merge; explicit
   `null` removes view/limits/stop; standalone user role requires `routes`;
   `check_name` boundaries; invalid project role symlink at each of the three
   path steps; >64 KiB role file; unknown fields at every level; duplicate
   keys at depth; legacy `helpers` and `max_helper_requests`; type errors;
   view/limits bounds reported through `settings` route wrapper.
4. **Settings/route selection**: preferred/default/explicit route; route not
   allowed with suggestion; no routes; invalid `delegate_roles`; malformed
   `allow_project_roles` and role not in `delegate_roles`; explicit
   `subagents` outside routes; route file missing/invalid; subscription
   `context_tokens` default; effort applied only when route levels include
   it; stop validation and clearing for local routes; `"."` view resolution
   and `keys` collection; malformed route file in `routes/` fails view
   `keys`; search service schema/validation; delegation defaults for
   `research`/`review`/`audit` vs other names; origin for project/built-in.
5. **Offers/specialists**: no view/web/search -> no offers and `web`/`search`
   false; explicit vs default subagent routes; unpriced metered route skipped
   when not own and `subagents` absent; local route offer words with effort;
   unreadable route omitted; readiness exclusions for missing metered key;
   specialist project opt-in scoped by canonical repo root (same role name in
   another repo rejected); route intersection ordering/preferred route and
   `*` marker; canonical view read/write intersection including nested paths
   and missing paths; web/search intersection; limits minimum; project
   purpose quoting; access table; summary formatting; duplicate
   `delegate_roles`; `auto_delegate=false`; empty offers suppress specialists.
6. **Default role/list**: `default_role` returns `look` in a work directory
   and `talk` where `look` view is excluded and `talk` has no view; explicit
   named role never substituted. Update `parity-matrix.md` and
   `limitations.md` only after the COBOL implementation and tests pass.
