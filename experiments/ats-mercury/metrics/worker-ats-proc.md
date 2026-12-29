# Worker metrics: ATS process lifecycle and cancellation

## Scope

Files owned by this worker:

- `ats/src/proc.sats`
- `ats/src/proc.dats`
- `ats/tests/proc_test.dats`
- `metrics/worker-ats-proc.md` (this file)

No `$UNSAFE` casts, `$UN` references or fabricated proofs are used. The module
uses standard prelude interfaces (`string2ptr`, `string0_append`,
`strptr2string`, `arrszref`, `tostring_int`) and ordinary libc FFI
declarations. The linear lock handle is a `datavtype` value consumed by
`proc_lock_close`.

## Implementation notes

- `proc_run_command` forks `/bin/sh -c <command>`, calls `setsid()` in the
  child and execs with `execvp`. The parent polls `waitpid(..., WNOHANG)` every
  5 ms and checks the cancel file and monotonic timeout (`clock_gettime_nsec_np`).
- On timeout or cancellation, the parent sends `SIGTERM` to the process group
  and leader, waits up to 200 ms for the child to exit, then sends `SIGKILL`
  to the process group and leader and reaps the child. After every outcome it
  sends `SIGTERM` to any remaining group members, waits up to 100 ms, sends
  `SIGKILL` if needed, waits up to 500 ms and counts remaining group members
  through `proc_listpids` and `getpgid`.
- The result is exactly one line: `exited <code>`, `signalled <sig>`,
  `timed_out`, `cancelled`, or `left <n> after <kind>`. A pre-existing cancel
  file prevents starting the command and returns `cancelled`. Fork failure is
  reported as `exited 127`. There is no retry path.
- `proc_lock_open` returns a linear `proc_lock_outcome` containing either a
  `PROC_LOCK` handle, busy, or a negative error. `proc_lock_close` releases
  the `flock` and closes the descriptor.
- `proc_lock_try` provides the requested `0`/`1`/negative status API using a
  single fixed descriptor slot (1023) moved with `dup2` and marked
  `FD_CLOEXEC`; `proc_lock_fd` returns 1023 while that slot is open and `-1`
  otherwise. `proc_lock_release` unlocks and closes the descriptor.
- Descendant counting uses the macOS `libproc` interface. FreeBSD was not
  verified. Processes that leave the command's process group cannot be
  observed by the group count.

## Line counts

```
      60 experiments/ats-mercury/ats/src/proc.sats
     416 experiments/ats-mercury/ats/src/proc.dats
     269 experiments/ats-mercury/ats/tests/proc_test.dats
     745 total
```

## Build and test commands

Final build command (from the worktree root):

```
/usr/bin/time -p patscc -cleanaft -DATS_MEMALLOC_LIBC -IATS experiments/ats-mercury/ats/src -o /private/var/folders/57/h9bvh6jn2c16rmpgfzdw7v940000gn/T/opencode/proc_test experiments/ats-mercury/ats/src/proc.dats experiments/ats-mercury/ats/tests/proc_test.dats -L/opt/homebrew/Cellar/ats2-postiats/0.4.2_1/lib/ats2-postiats-0.4.2/ccomp/atslib/lib -latslib
```

Result:

```
real 0.30
user 0.24
sys 0.07
```

Compiler diagnostic: one warning from the generated C for the
`execvp` binding, because the ATS argv array is `void *[]` and the C prototype
expects `char *const *`:

```
proc_dats.c:10236:52: warning: incompatible pointer types passing
'atstype_ptrk *' (aka 'void **') to parameter of type 'char *const *'
```

The same build from `experiments/ats-mercury` with `-IATS ats/src` took
`real 0.32`, `user 0.24`, `sys 0.07`.

Test run:

```
/usr/bin/time -p /private/var/folders/57/h9bvh6jn2c16rmpgfzdw7v940000gn/T/opencode/proc_test
```

Result: all 27 checks passed, exit status `0`.

```
real 0.83
user 0.03
sys 0.07
```

Checks covered: exit codes 0, 7 and 127; `SIGTERM` and `SIGKILL` signal
termination; timeout escalation against a child that ignores `SIGTERM` and
leader reaping; cancellation via a file created while waiting and a
pre-existing cancel file that skips the command; process-group termination of
a `sleep 30 & wait` grandchild; termination of a background descendant after a
normal command exit; a marker written exactly once across a timeout; lock
acquisition, same-process and forked-child contention, release, slot clearing,
reacquisition, and the linear `proc_lock_open`/`proc_lock_close` API.

After the test run, `ps -axo pid,ppid,pgid,command` found no remaining
`sleep 30` or `trap '' TERM` process from the tests.

## Failed attempts and corrections

1. Declared the `flock` binding parameter as `op`; ATS rejected the declaration
   because `op` is a keyword. Renamed the parameter to `operation`.
2. Used `ref<int>` in function parameter types; the parser rejected it. Changed
   parameter annotations to `ref(int)`.
3. Bound local `int` results from `if` expressions without type annotations;
   ATS reported overload ambiguity for later `<`, `>`, `/` and `%` operations.
   Added explicit `int0` annotations and `g0int_*` helpers where needed.
4. Passing `proc.dats` and `proc_test.dats` separately initially failed to link
   with an undefined `proc.dats__dynloadflag` symbol. Added
   `#define ATS_DYNLOADFLAG 0` at the top of `proc.dats`, matching the other ATS
   modules in this experiment.
5. Used a top-level `ref<int>` for the `proc_lock_try` slot. The module's
   top-level initialization was not run when the test binary was linked from
   separate `.dats` files, causing a segmentation fault in `proc_lock_fd`.
   Replaced the global reference with a fixed descriptor slot moved with
   `dup2` and marked `FD_CLOEXEC`; no top-level runtime allocation remains.
6. First test program used `@[int][4096]()` followed by `array_initize_elt`;
   the element type remained unresolved for indexing. Used `arrszref` with
   `arrszref_get_at` for the process listing buffer instead.
7. First test program declared `staload "../src/proc.sats"`; `patsopt` did not
   resolve the relative path from the test directory. Reverted to
   `staload "proc.sats"` with `-IATS ats/src`, matching the Makefile and other
   ATS tests.
