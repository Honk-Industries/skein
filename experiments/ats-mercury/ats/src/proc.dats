#define ATS_DYNLOADFLAG 0
#include "share/atspre_staload.hats"
staload "./proc.sats"

%{
#include <unistd.h>
#include <sys/wait.h>
#include <signal.h>
#include <fcntl.h>
#include <sys/file.h>
#include <errno.h>
#include <time.h>
#include <libproc.h>
%}

extern fun c_fork (): int = "mac#fork"
extern fun c_setsid (): int = "mac#setsid"
extern fun c_execvp (file: string, argv: &(@[ptr][4])): int = "mac#execvp"
extern fun c__exit (status: int): void = "mac#_exit"
extern fun c_waitpid (pid: int, status: &int, options: int): int = "mac#waitpid"
extern fun c_kill (pid: int, sig: int): int = "mac#kill"
extern fun c_usleep (usec: int): int = "mac#usleep"
extern fun c_access (path: string, mode: int): int = "mac#access"
extern fun c_clock_gettime_nsec_np (clk: int): lint = "mac#clock_gettime_nsec_np"
extern fun c_open (path: string, flags: int, mode: int): int = "mac#open"
extern fun c_close (fd: int): int = "mac#close"
extern fun c_flock_fn (fd: int, operation: int): int = "mac#flock"
extern fun c_getuid (): int = "mac#getuid"
extern fun c_getpgid (pid: int): int = "mac#getpgid"
extern fun c_proc_listpids (what: int, typeinfo: int, buffer: ptr, buffersize: int): int = "mac#proc_listpids"
extern fun c_dup2 (oldfd: int, newfd: int): int = "mac#dup2"
extern fun c_fcntl (fd: int, cmd: int, arg: int): int = "mac#fcntl"

val CLOCK_MONOTONIC_c: int = $extval(int, "CLOCK_MONOTONIC")
val O_RDWR_c: int = $extval(int, "O_RDWR")
val O_CREAT_c: int = $extval(int, "O_CREAT")
val O_NOFOLLOW_c: int = $extval(int, "O_NOFOLLOW")
val O_CLOEXEC_c: int = $extval(int, "O_CLOEXEC")
val LOCK_EX_c: int = $extval(int, "LOCK_EX")
val LOCK_NB_c: int = $extval(int, "LOCK_NB")
val LOCK_UN_c: int = $extval(int, "LOCK_UN")
val WNOHANG_c: int = $extval(int, "WNOHANG")
val SIGTERM_c: int = $extval(int, "SIGTERM")
val SIGKILL_c: int = $extval(int, "SIGKILL")
val EINTR_c: int = $extval(int, "EINTR")
val EWOULDBLOCK_c: int = $extval(int, "EWOULDBLOCK")
val EAGAIN_c: int = $extval(int, "EAGAIN")
val F_GETFD_c: int = $extval(int, "F_GETFD")
val F_SETFD_c: int = $extval(int, "F_SETFD")
val FD_CLOEXEC_c: int = $extval(int, "FD_CLOEXEC")

val lock_busy_sentinel: int = 1000000
val lock_slot_fd: int = 1023
val grace_term_ms: int = 200
val grace_group_ms: int = 100
val grace_kill_ms: int = 500
val poll_us: int = 5000

fun errno_value (): int = $extval(int, "errno")

fun now_ns (): lint = c_clock_gettime_nsec_np(CLOCK_MONOTONIC_c)

fun ms_to_ns (ms: int): lint =
  g0int2int_int_lint(ms) * g0int2int_int_lint(1000000)

fun cancel_file_exists (path: string): bool = c_access(path, 0) = 0

fun group_exists (pgid: int): bool = c_kill(0 - pgid, 0) = 0

fun wait_child_blocking (pid: int, status: &int): void =
  let
    var running: bool = true
    val () = while (running) {
      val r = c_waitpid(pid, status, 0)
      val () = if (r = pid) then (running := false)
               else if (r < 0) then (
                 let
                   val e = errno_value()
                 in
                   if (e = EINTR_c) then () else (running := false)
                 end
               )
               else ()
    }
  in
    ()
  end

fun wait_child_briefly (pid: int, status: &int, limit_ms: int): bool =
  let
    val start = now_ns()
    val limit = ms_to_ns(limit_ms)
    var done: bool = false
    var running: bool = true
    val () = while (running) {
      val r = c_waitpid(pid, status, WNOHANG_c)
      val () = if (r = pid) then (done := true; running := false)
               else if (r < 0) then (
                 let
                   val e = errno_value()
                 in
                   if (e = EINTR_c) then ()
                   else (done := true; running := false)
                 end
               )
               else if ((now_ns() - start) >= limit) then (running := false)
               else (
                 let
                   val _ = c_usleep(poll_us)
                 in
                   ()
                 end
               )
    }
  in
    done
  end

fun wait_group_gone (pgid: int, limit_ms: int): void =
  let
    val start = now_ns()
    val limit = ms_to_ns(limit_ms)
    var running: bool = group_exists(pgid)
    val () = while (running) {
      val () = if ((now_ns() - start) >= limit) then (running := false) else ()
      val () = if (running) then (
                 let
                   val _ = c_usleep(poll_us)
                 in
                   running := group_exists(pgid)
                 end
               ) else ()
    }
  in
    ()
  end

fun group_members (pgid: int): int =
  let
    val buf = arrszref_make_elt<int>(i2sz(8192), 0)
    val nbytes: int0 = c_proc_listpids(4, c_getuid(), arrszref_get_ref(buf), 32768)
    val n0: int0 = if g0int_gt_int(nbytes, 0) then g0int_div_int(nbytes, 4) else 0
    val n: int0 = if g0int_gt_int(n0, 8192) then 8192 else n0
    var i: int0 = 0
    var count: int0 = 0
    val () = while (g0int_lt_int(i, n)) {
      val pid: int0 = arrszref_get_at(buf, i)
      val () = if g0int_gt_int(pid, 1) then (
                 let
                   val g: int0 = c_getpgid(pid)
                 in
                   if (g = pgid) then (count := g0int_add_int(count, 1)) else ()
                 end
               ) else ()
      val () = i := g0int_add_int(i, 1)
    }
  in
    count
  end

fun terminate_group_soft (pgid: int): void =
  let
    val _ = c_kill(0 - pgid, SIGTERM_c)
    val _ = c_kill(pgid, SIGTERM_c)
  in
    ()
  end

fun terminate_group_hard (pgid: int): void =
  let
    val _ = c_kill(0 - pgid, SIGKILL_c)
    val _ = c_kill(pgid, SIGKILL_c)
  in
    ()
  end

fun cleanup_group (pgid: int): int =
  if group_exists(pgid) then
    let
      val () = terminate_group_soft(pgid)
      val () = wait_group_gone(pgid, grace_group_ms)
    in
      if group_exists(pgid) then
        let
          val () = terminate_group_hard(pgid)
          val () = wait_group_gone(pgid, grace_kill_ms)
        in
          group_members(pgid)
        end
      else 0
    end
  else 0

fun decode_status (status: int): string =
  let
    val low = status % 256
  in
    if (low = 0) then
      let
        val code = (status / 256) % 256
        val text = strptr2string(string0_append("exited ", tostring_int(code)))
      in
        text
      end
    else
      let
        val sig = low % 128
        val text = strptr2string(string0_append("signalled ", tostring_int(sig)))
      in
        text
      end
  end

fun left_result (count: int, kind: string): string =
  let
    val p1 = strptr2string(string0_append("left ", tostring_int(count)))
    val p2 = strptr2string(string0_append(p1, " after "))
    val p3 = strptr2string(string0_append(p2, kind))
  in
    p3
  end

fun lock_acquire_fd (path: string): int =
  let
    val flags = O_RDWR_c + O_CREAT_c + O_NOFOLLOW_c + O_CLOEXEC_c
    val fd = c_open(path, flags, 384)
  in
    if (fd < 0) then
      let
        val e = errno_value()
      in
        if (e > 0) then (0 - e) else (0 - 1)
      end
    else
      let
        val r = c_flock_fn(fd, LOCK_EX_c + LOCK_NB_c)
      in
        if (r = 0) then fd
        else
          let
            val e = errno_value()
            val _ = c_close(fd)
          in
            if (e = EWOULDBLOCK_c) then (0 - lock_busy_sentinel)
            else if (e = EAGAIN_c) then (0 - lock_busy_sentinel)
            else if (e > 0) then (0 - e)
            else (0 - 1)
          end
      end
  end

fun close_fd_with_lock (fd: int): int =
  let
    val ur: int0 = c_flock_fn(fd, LOCK_UN_c)
    val ue: int0 = if (ur < 0) then errno_value() else 0
    val cr: int0 = c_close(fd)
    val ce: int0 = if (cr < 0) then errno_value() else 0
  in
    if (ur < 0) then
      (if g0int_gt_int(ue, 0) then g0int_sub_int(0, ue) else g0int_sub_int(0, 1))
    else if (cr < 0) then
      (if g0int_gt_int(ce, 0) then g0int_sub_int(0, ce) else g0int_sub_int(0, 1))
    else 0
  end

implement proc_lock_open (path) =
  let
    val res = lock_acquire_fd(path)
  in
    if (res >= 0) then PROC_LOCK_OK(PROC_LOCK(res))
    else if (res = (0 - lock_busy_sentinel)) then PROC_LOCK_BUSY()
    else PROC_LOCK_ERROR(res)
  end

implement proc_lock_close (lock) =
  case+ lock of
  | ~PROC_LOCK(fd) => close_fd_with_lock(fd)

fun slot_is_open (): bool =
  c_fcntl(lock_slot_fd, F_GETFD_c, 0) >= 0

implement proc_lock_try (path) =
  let
    val res = lock_acquire_fd(path)
  in
    if (res >= 0) then
      if (slot_is_open()) then
        let
          val _ = c_close(res)
        in
          0 - 2
        end
      else
        let
          val moved = c_dup2(res, lock_slot_fd)
        in
          if (moved < 0) then
            let
              val e = errno_value()
              val _ = c_close(res)
            in
              if (e > 0) then (0 - e) else (0 - 1)
            end
          else
            let
              val _ = if (res <> lock_slot_fd) then c_close(res) else 0
              val fr = c_fcntl(lock_slot_fd, F_SETFD_c, FD_CLOEXEC_c)
            in
              if (fr < 0) then
                let
                  val e = errno_value()
                  val _ = c_close(lock_slot_fd)
                in
                  if (e > 0) then (0 - e) else (0 - 1)
                end
              else 0
            end
        end
    else if (res = (0 - lock_busy_sentinel)) then 1
    else res
  end

implement proc_lock_fd () =
  if slot_is_open() then lock_slot_fd else (0 - 1)

implement proc_lock_release (fd) =
  close_fd_with_lock(fd)

implement proc_run_command (command, timeout_ms, cancel_file) =
  if cancel_file_exists(cancel_file) then "cancelled"
  else
    let
      var argv = @[ptr][4]()
      val () = argv[0] := string2ptr("/bin/sh")
      val () = argv[1] := string2ptr("-c")
      val () = argv[2] := string2ptr(command)
      val () = argv[3] := the_null_ptr
      val pid = c_fork()
    in
      if (pid < 0) then "exited 127"
      else if (pid = 0) then
        let
          val _ = c_setsid()
          val _ = c_execvp("/bin/sh", argv)
          val () = c__exit(127)
        in
          "exited 127"
        end
      else
        let
          var status: int = 0
          var child_done: bool = false
          var stop_kind: int = 0
          val start = now_ns()
          val timeout_limit = ms_to_ns(timeout_ms)
          var running: bool = true
          val () = while (running) {
            val r = c_waitpid(pid, status, WNOHANG_c)
            val () = if (r = pid) then (
                       child_done := true; running := false
                     )
                     else if (r < 0) then (
                       let
                         val e = errno_value()
                       in
                         if (e = EINTR_c) then ()
                         else (child_done := true; running := false)
                       end
                     )
                     else if (cancel_file_exists(cancel_file)) then (
                       stop_kind := 2; running := false
                     )
                     else if (timeout_ms > 0) then (
                       if ((now_ns() - start) >= timeout_limit) then (
                         stop_kind := 1; running := false
                       ) else (
                         let
                           val _ = c_usleep(poll_us)
                         in
                           ()
                         end
                       )
                     )
                     else (
                       let
                         val _ = c_usleep(poll_us)
                       in
                         ()
                       end
                     )
          }
          val () = if (stop_kind <> 0) then (
                     let
                       val () = terminate_group_soft(pid)
                       val got = wait_child_briefly(pid, status, grace_term_ms)
                     in
                       if (got) then (child_done := true)
                       else (
                         let
                           val () = terminate_group_hard(pid)
                           val () = wait_child_blocking(pid, status)
                         in
                           child_done := true
                         end
                       )
                     end
                   ) else ()
          val left = cleanup_group(pid)
          val kind =
            if (stop_kind = 1) then "timed_out"
            else if (stop_kind = 2) then "cancelled"
            else decode_status(status)
        in
          if (left > 0) then left_result(left, kind) else kind
        end
    end
