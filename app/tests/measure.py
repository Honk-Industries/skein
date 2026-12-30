#!/usr/bin/env python3
"""The resource usage of the interface on this Mac, read from the system counters: CPU time,
wakeups and memory."""
import ctypes, subprocess, sys, time
sys.path.insert(0, __file__.rsplit("/", 1)[0])
import check

libc = ctypes.CDLL(None)


class Usage(ctypes.Structure):  # `rusage_info_v4`, cut short after the fields that are read
    _fields_ = [("uuid", ctypes.c_uint8 * 16)] + [(n, ctypes.c_uint64) for n in
        "user system pkg_idle_wkups interrupt_wkups pageins wired resident footprint start exit c_user c_system c_pkg c_int c_pageins c_elapsed read written q_default q_maint q_bg q_util q_legacy q_init q_inter billed serviced lwritten lmax instr cycles energy sys_energy".split()] + [("rest", ctypes.c_uint64 * 8)]


class Timebase(ctypes.Structure):
    _fields_ = [("n", ctypes.c_uint32), ("d", ctypes.c_uint32)]


tb = Timebase()
libc.mach_timebase_info(ctypes.byref(tb))


def usage(pid):
    """CPU milliseconds, wakeups and memory in megabytes of one process, from `proc_pid_rusage`."""
    u = Usage()
    if libc.proc_pid_rusage(pid, 4, ctypes.byref(u)):
        raise SystemExit("cannot read the counters")
    return (u.user + u.system) * tb.n / tb.d / 1e6, u.pkg_idle_wkups + u.interrupt_wkups, u.footprint / 1e6


def pid_in(t):
    pane = t.tmux("display", "-p", "-t", "t", "#{pane_pid}").strip()
    return int(subprocess.run(["pgrep", "-P", pane], capture_output=True, text=True).stdout.split()[0])


def span(name, t, seconds):
    """Print the average CPU use, wakeups and memory of the window's process over `seconds`."""
    pid = pid_in(t)
    a = usage(pid)
    time.sleep(seconds)
    b = usage(pid)
    ms, wakes = b[0] - a[0], b[1] - a[1]
    print(f"{name:<44} {ms / seconds / 10:6.3f} % of a core  {wakes / seconds:5.1f} wakeups/s  {b[2]:5.1f} MB")


if __name__ == "__main__":
    check.files()
    quiet = check.T(100, 34, "open exec-limit")
    time.sleep(1)
    # Stop the demo subagents first, because they would cause wakeups on every screen.
    quiet.cli("stop", "heat-pumps")
    time.sleep(1)
    span("a conversation, nothing happening, 20 s", quiet, 20)
    quiet.close()
    door = check.T(100, 24, "")
    door.cli("stop", "heat-pumps")
    time.sleep(1.5)
    span("the opening screen, Gossamer awake, 20 s", door, 20)
    time.sleep(75)
    span("the same, she, Frank and Wayne asleep, 20 s", door, 20)
    door.close()
    t = check.T(100, 34, "afternoon")
    span("streaming and typing without a break, 20 s", t, 20)
    t.close()
    t = check.T(100, 40, "")
    t.type("/subagents heat-pumps")
    t.key("Enter")
    time.sleep(1)
    span("watching subagents of heat-pumps, 20 s", t, 20)
    pid = pid_in(t)
    a = usage(pid)[0]
    for c in "where is the journal locked":
        t.tmux("send-keys", "-t", "t", "-l", c)
    time.sleep(0.5)
    print(f"{'  one key, there':<44} {(usage(pid)[0] - a) / 27:6.2f} ms of processor time")
    t.close()
    for args in (["status"], ["help"]):
        t = check.T(80, 24, shell=True)
        a = time.time()
        for _ in range(20):
            t.cli(*args)
        print(f"skein-pretend {args[0]:<32} {(time.time() - a) * 50:6.1f} ms from start to exit")
        t.close()
