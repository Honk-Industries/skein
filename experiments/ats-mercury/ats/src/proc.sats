#include "share/atspre_staload.hats"

(* Process lifecycle, cancellation and nonblocking file locks.

   proc_run_command runs `/bin/sh -c <command>` in a new session and
   process group. It waits until the command exits, its timeout expires or
   the cancel file exists. On timeout or cancellation it sends SIGTERM to
   the process group, waits briefly, then sends SIGKILL to the process group
   and reaps the child. After every outcome it terminates any process that
   remains in the original process group. A command is never retried.

   timeout_ms <= 0 disables the timeout. An empty cancel_file disables
   cancellation; otherwise cancellation is requested when the path exists.
   If cancel_file already exists before the command starts, the command is
   not started and "cancelled" is returned.

   The result is one deterministic line:
     exited <code>
     signalled <sig>
     timed_out
     cancelled
     left <n> after <kind>
   where <kind> is one of the four forms above and <n> is the number of
   processes still observed in the command's original process group after
   cleanup. A process that left the group cannot be observed here. A fork
   failure is reported as "exited 127". *)

fun proc_run_command
  (command: string, timeout_ms: int, cancel_file: string): string

(* Linear ownership of an acquired file lock. PROC_LOCK holds the open
   descriptor; proc_lock_close releases the lock and closes the descriptor. *)

datavtype proc_lock_v = PROC_LOCK of (int)

datavtype proc_lock_outcome =
  | PROC_LOCK_OK of (proc_lock_v)
  | PROC_LOCK_BUSY of ()
  | PROC_LOCK_ERROR of (int)

(* Try to acquire an exclusive nonblocking flock on [path]. The file is
   opened with O_CREAT | O_RDWR | O_NOFOLLOW | O_CLOEXEC and mode 0600.
   The caller must consume the outcome; PROC_LOCK_OK must be closed with
   proc_lock_close. PROC_LOCK_BUSY means another lock holder conflicts.
   PROC_LOCK_ERROR carries a negative error value (negative errno). *)
fun proc_lock_open (path: string): proc_lock_outcome
fun proc_lock_close (lock: proc_lock_v): int

(* Convenience status API for a single slot. proc_lock_try returns 0 when
   the lock was acquired (the descriptor is available from proc_lock_fd),
   1 when the lock is busy, or a negative error value. The acquired
   descriptor is moved to descriptor 1023 with FD_CLOEXEC; proc_lock_fd
   returns 1023 when that slot is open and -1 otherwise. If that slot
   already holds a lock, proc_lock_try returns -2 without disturbing it.
   proc_lock_release unlocks and closes [fd] and returns 0 or a negative
   error value. Use proc_lock_open/close for more than one simultaneously
   held lock or to avoid the fixed descriptor. *)
fun proc_lock_try (path: string): int
fun proc_lock_fd (): int
fun proc_lock_release (fd: int): int
