#include "share/atspre_staload.hats"
staload "proc.sats"

%{
#include <unistd.h>
#include <sys/wait.h>
#include <stdlib.h>
%}

extern fun c_fork (): int = "mac#fork"
extern fun c_waitpid (pid: int, status: &int, options: int): int = "mac#waitpid"
extern fun c__exit (status: int): void = "mac#_exit"
extern fun c_exit (status: int): void = "mac#exit"
extern fun c_unlink (path: string): int = "mac#unlink"
extern fun c_mkdir (path: string, mode: int): int = "mac#mkdir"
extern fun c_rmdir (path: string): int = "mac#rmdir"

val base: string =
  "/private/var/folders/57/h9bvh6jn2c16rmpgfzdw7v940000gn/T/opencode/ats-proc-test"

fun cat (a: string, b: string): string =
  strptr2string(string0_append(a, b))

fun under (name: string): string = cat(base, name)

fun check_eq
  (failures: ref(int), name: string, got: string, want: string): void =
  if (got = want) then
    let
      val _ = println!("ok   ", name)
    in
      ()
    end
  else
    let
      val _ = println!("FAIL ", name)
      val _ = println!("     got:  ", got)
      val _ = println!("     want: ", want)
      val n = ref_get_elt(failures)
      val () = ref_set_elt(failures, n + 1)
    in
      ()
    end

fun check_int
  (failures: ref(int), name: string, got: int, want: int): void =
  check_eq(failures, name, tostring_int(got), tostring_int(want))

fun check_true (failures: ref(int), name: string, ok: bool): void =
  if ok then
    let
      val _ = println!("ok   ", name)
    in
      ()
    end
  else
    let
      val _ = println!("FAIL ", name)
      val n = ref_get_elt(failures)
      val () = ref_set_elt(failures, n + 1)
    in
      ()
    end

fun test_exit_codes (failures: ref(int)): void =
  let
    val r0 = proc_run_command("exit 0", 0, "")
    val r7 = proc_run_command("exit 7", 0, "")
    val r127 = proc_run_command("exit 127", 0, "")
    val () = check_eq(failures, "exit 0", r0, "exited 0")
    val () = check_eq(failures, "exit 7", r7, "exited 7")
    val () = check_eq(failures, "exit 127", r127, "exited 127")
  in
    ()
  end

fun test_signals (failures: ref(int)): void =
  let
    val r15 = proc_run_command("kill -TERM $$", 0, "")
    val r9 = proc_run_command("kill -KILL $$", 0, "")
    val () = check_eq(failures, "signal TERM", r15, "signalled 15")
    val () = check_eq(failures, "signal KILL", r9, "signalled 9")
  in
    ()
  end

fun test_timeout_escalation (failures: ref(int)): void =
  let
    val pidfile = under("/timeout.pid")
    val _ = c_unlink(pidfile)
    val cmd = cat("echo $$ > ", pidfile)
    val cmd = cat(cmd, "; trap '' TERM; sleep 30")
    val r = proc_run_command(cmd, 100, "")
    val alive_cmd = cat("kill -0 $(cat ", pidfile)
    val alive_cmd = cat(alive_cmd, ") 2>/dev/null")
    val after = proc_run_command(alive_cmd, 0, "")
    val () = check_eq(failures, "timeout ignores SIGTERM", r, "timed_out")
    val () = check_eq(failures, "timeout leader reaped", after, "exited 1")
    val _ = c_unlink(pidfile)
  in
    ()
  end

fun test_cancel_file (failures: ref(int)): void =
  let
    val cancel = under("/cancel")
    val pre_cancel = under("/pre-cancel")
    val pre_marker = under("/pre-marker")
    val _ = c_unlink(cancel)
    val _ = c_unlink(pre_cancel)
    val _ = c_unlink(pre_marker)
    val create = cat("echo x > ", cancel)
    val cmd = cat(create, "; sleep 30")
    val r = proc_run_command(cmd, 5000, cancel)
    val _ = c_unlink(cancel)
    val touch_pre = cat("touch ", pre_cancel)
    val setup = proc_run_command(touch_pre, 0, "")
    val pre_cmd = cat("touch ", pre_marker)
    val pre_r = proc_run_command(pre_cmd, 0, pre_cancel)
    val check_cmd = cat("test -e ", pre_marker)
    val check = proc_run_command(check_cmd, 0, "")
    val _ = c_unlink(pre_cancel)
    val _ = c_unlink(pre_marker)
    val () = check_eq(failures, "cancel file during wait", r, "cancelled")
    val () = check_eq(failures, "cancel setup", setup, "exited 0")
    val () = check_eq(failures, "pre-existing cancel file", pre_r, "cancelled")
    val () = check_eq(failures, "pre-existing cancel skips command", check, "exited 1")
  in
    ()
  end

fun test_process_group (failures: ref(int)): void =
  let
    val pidfile = under("/group.pid")
    val pidfile2 = under("/background.pid")
    val _ = c_unlink(pidfile)
    val _ = c_unlink(pidfile2)
    val write_pid = cat("echo $! > ", pidfile)
    val cmd = cat("sleep 30 & ", write_pid)
    val cmd = cat(cmd, "; wait")
    val r = proc_run_command(cmd, 150, "")
    val alive_cmd = cat("kill -0 $(cat ", pidfile)
    val alive_cmd = cat(alive_cmd, ") 2>/dev/null")
    val after = proc_run_command(alive_cmd, 0, "")
    val write_pid2 = cat("echo $! > ", pidfile2)
    val bg_cmd = cat("sleep 30 & ", write_pid2)
    val bg_r = proc_run_command(bg_cmd, 0, "")
    val alive2_cmd = cat("kill -0 $(cat ", pidfile2)
    val alive2_cmd = cat(alive2_cmd, ") 2>/dev/null")
    val after2 = proc_run_command(alive2_cmd, 0, "")
    val () = check_eq(failures, "process group timeout", r, "timed_out")
    val () = check_eq(failures, "grandchild terminated", after, "exited 1")
    val () = check_eq(failures, "background command exits", bg_r, "exited 0")
    val () = check_eq(failures, "background descendant terminated", after2, "exited 1")
    val _ = c_unlink(pidfile)
    val _ = c_unlink(pidfile2)
  in
    ()
  end

fun test_no_retry (failures: ref(int)): void =
  let
    val marker = under("/marker")
    val _ = c_unlink(marker)
    val cmd = cat("echo x >> ", marker)
    val cmd = cat(cmd, "; sleep 30")
    val r = proc_run_command(cmd, 100, "")
    val count_cmd = cat("test $(wc -l < ", marker)
    val count_cmd = cat(count_cmd, ") -eq 1")
    val count = proc_run_command(count_cmd, 0, "")
    val () = check_eq(failures, "timeout no retry", r, "timed_out")
    val () = check_eq(failures, "marker written once", count, "exited 0")
    val _ = c_unlink(marker)
  in
    ()
  end

fun test_locks (failures: ref(int)): void =
  let
    val path = under("/lock")
    val _ = c_unlink(path)
    val r1 = proc_lock_try(path)
    val fd = proc_lock_fd()
    val r2 = proc_lock_try(path)
    val child = c_fork()
    val () = if (child = 0) then (
               let
                 val cr = proc_lock_try(path)
                 val code: int0 = if (cr = 1) then 0 else 3
               in
                 c__exit(code)
               end
             ) else ()
    var status: int = 0
    val () = if (child > 0) then (
               let
                 var running: bool = true
                 val () = while (running) {
                   val w: int0 = c_waitpid(child, status, 0)
                   val () = if (w = child) then (running := false)
                            else if (w < 0) then (running := false)
                            else ()
                 }
               in
                 ()
               end
             ) else ()
    val child_status: int0 =
      if (child > 0) then g0int_mod_int(g0int_div_int(status, 256), 256) else 99
    val rel1 = proc_lock_release(fd)
    val after_fd = proc_lock_fd()
    val r3 = proc_lock_try(path)
    val fd3 = proc_lock_fd()
    val rel2 = proc_lock_release(fd3)
    val out = proc_lock_open(path)
    val () = case+ out of
      | ~PROC_LOCK_OK(lock) => (
          let
            val busy = proc_lock_try(path)
            val () = check_int(failures, "linear lock blocks try", busy, 1)
            val rc = proc_lock_close(lock)
            val () = check_int(failures, "linear lock close", rc, 0)
          in
            ()
          end
        )
      | ~PROC_LOCK_BUSY() =>
          check_true(failures, "linear lock acquired", false)
      | ~PROC_LOCK_ERROR(e) =>
          check_int(failures, "linear lock acquired", e, 0)
    val () = check_int(failures, "lock first try", r1, 0)
    val () = check_true(failures, "lock fd valid", fd >= 0)
    val () = check_int(failures, "lock contention same process", r2, 1)
    val () = check_int(failures, "lock contention child process", child_status, 0)
    val () = check_int(failures, "lock release", rel1, 0)
    val () = check_int(failures, "lock slot cleared", after_fd, 0 - 1)
    val () = check_int(failures, "lock reacquire", r3, 0)
    val () = check_int(failures, "lock release again", rel2, 0)
    val _ = c_unlink(path)
  in
    ()
  end

implement main0 () =
  let
    val failures = ref<int>(0)
    val _ = c_mkdir(base, 448)
    val _ = c_unlink(under("/marker"))
    val _ = c_unlink(under("/cancel"))
    val _ = c_unlink(under("/pre-cancel"))
    val _ = c_unlink(under("/pre-marker"))
    val _ = c_unlink(under("/timeout.pid"))
    val _ = c_unlink(under("/group.pid"))
    val _ = c_unlink(under("/background.pid"))
    val _ = c_unlink(under("/lock"))
    val () = test_exit_codes(failures)
    val () = test_signals(failures)
    val () = test_timeout_escalation(failures)
    val () = test_cancel_file(failures)
    val () = test_process_group(failures)
    val () = test_no_retry(failures)
    val () = test_locks(failures)
    val n = ref_get_elt(failures)
    val () = if (n = 0) then println!("all proc tests passed")
             else println!("proc tests failed: ", n)
    val _ = c_rmdir(base)
  in
    c_exit(if (n = 0) then 0 else 1)
  end
