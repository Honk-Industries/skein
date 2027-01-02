# Bounded lead-side change tracking and undo

`src/changes.cob` implements a bounded COBOL port of lead-side change
snapshots, `Changed` records, and undo for writable subagent batches. The lead
model loop calls `CHANGES-SNAPSHOT` before launching a delegate batch that
contains a writable job, and `CHANGES-RECORD` after the batch result is parsed
and before the tool receipt is appended. The resulting `Changed` record has the
production Rust shape and is accepted by Rust `journal-read`.

## Recorded data

- Regular files and symlinks under the lead's canonical writable directories
  are walked up to 512 files, 4096-byte paths, and 64 nested directories.
- File content is stored as content-addressed blobs in
  `<thread>/blobs/<sha256>` (mode `0600`), with existing blobs verified by
  length and SHA-256. Regular files larger than 1 MiB, and symlinks whose
  target exceeds 1 MiB, record metadata without a blob; undo refuses to
  restore them.
- Each `Change` records `path`, `before`/`after` `SavedFile` (`blob`, `len`,
  `mode`, with `blob` omitted when unavailable), `added: 0`, `removed: 0`,
  and an empty `patch`. Rust can recompute unified patches from stored blobs.
- `Changed` records contain the worker tool-call `id` and sorted file entries.
  Secret path components are excluded through the sandbox secret rules plus
  contextual rules matching Rust (`SANDBOX-PATH-HIDDEN`):
  `.cargo/credentials*` copy names and files below SSH-key parent directories
  without the `.pub` leaf exemption. Secret contents never enter blobs or
  records. Git repositories (`.git` entries or ancestors of a writable root)
  fail closed with `not_ported: git repository change tracking` rather than
  falling back to a plain walk, and root listing errors fail closed. Writable
  roots and collected paths are normalized and deduplicated so overlapping
  roots do not create bogus added entries.
- New blob files and restored files are synchronized before the journal record,
  and the blob directory and restore parent directories are synchronized before
  `Changed` or `Undone` is appended.

## Undo

`tests/changes_probe.cob` exposes `CHANGES-UNDO` for tests. It follows Rust
`last_changes`: a `Say` starts a new turn unless it is a `note` sent while the
thread is unanswered; empty `Changed` records do not create an undo target;
`Undone` pops the latest turn with changes, skipping net-empty turns; and
`by: lead` turns refuse undo with the Rust `for_lead` message. It merges
multiple `Changed` records in one turn, takes the first `before` and last
`after` per path, removes entries whose net `before` and `after` are equal and
restorable (so net-empty turns are not undo targets and do not consume an
`Undone`), detects an intermediate external edit between commands, and
preserves any recorded `Changed.doubt` (including an empty string) as the
diagnostic; doubt refuses undo while files still need restoring. Writable roots
and doubt are scoped to the selected turn, so later `Terms` or unrelated turn
doubt does not block an earlier target. It also:

1. Validates every journal path as absolute, normalized (no `.`/`..`, empty
   segments, or trailing slash), inside the writable roots recorded for that
   turn, not hidden, and not inside a `.git` path; validates `Change` fields
   and lowercase-hex blob identifiers.
2. Verifies every current file still matches the recorded `after` state
   (presence, length, mode, and SHA-256). Missing blobs or modified files refuse
   the whole undo before changing anything.
3. Deletes files that did not exist before, then restores modified or deleted
   files from verified blobs with a temporary file and rename. Deletion and
   restore recheck the file immediately before changing it and reject symlinked
   parent directories; symlinks are recreated from their recorded target bytes.
4. Appends `Undone` with sorted file paths, the truncated opening words of the
   turn message, and the turn's `Changed` command IDs. Repeating undo works turn
   by turn; when no turns remain it reports
   `there are no changes left to undo in this thread`.

## Bounded gaps

- No Git `ls-files`, `.gitignore`, ignored/lost file reporting, or nested
  repository handling; Git repositories fail closed.
- No `NotCopied` records, `before/list.json` crash recovery, kill-recovery
  `doubt`, folder locks, or concurrent-thread protection. Recorded and
  merge-conflict `doubt` is handled during undo.
- No patch text or added/removed counts; stored `added`/`removed` values are
  zero and `patch` is empty.
- Only lead delegate batches are recorded. Writable `exec` commands and
  subagent-thread journals do not record `Changed` records.
- `first_words` uses ASCII whitespace and byte truncation rather than Unicode
  scalar counting.
- Files other than regular files and symlinks are skipped; APFS clones, copy
  budgets, and the Rust 64 MiB per-file / 1 GiB per-turn limits are not ported.
