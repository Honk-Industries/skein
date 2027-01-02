/*
 * Minimal POSIX interoperability layer for the COBOL experiment.
 *
 * Everything here is a thin wrapper around an operating-system interface that
 * GnuCOBOL cannot invoke safely or at all: descriptors, poll(2), waitpid(2),
 * kill(2), signal disposition, monotonic time, kqueue process watching,
 * posix_spawn(2), and bounded file reads. Scheduling, state transitions,
 * concurrency limits, cancellation policy, signal policy, pipe draining,
 * timers, result assembly, protocol handling, and all data structures live in
 * COBOL.
 *
 * GnuCOBOL passes every CALL argument BY REFERENCE by default, so scalar
 * inputs and outputs are pointers. Every function returns int (0 unless
 * documented) because GnuCOBOL assigns the return register to RETURN-CODE
 * after an external CALL.
 */

#define _DARWIN_C_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <poll.h>
#include <signal.h>
#include <spawn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/event.h>
#include <sys/stat.h>
#include <sys/sysctl.h>
#include <sys/time.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#include <CommonCrypto/CommonDigest.h>
#include <dirent.h>
#include <pwd.h>
#include <libproc.h>

extern char **environ;

/* Apple private spawn and sandbox APIs used to remove Mach ports from confined children. */
extern int posix_spawnattr_setspecialport_np(posix_spawnattr_t *, uint32_t, int);
extern int posix_spawnattr_set_registered_ports_np(posix_spawnattr_t *, uint32_t *, uint32_t);
extern int posix_spawnattr_setexceptionports_np(posix_spawnattr_t *, uint32_t, uint32_t, int, int);
extern int sandbox_check(pid_t, const char *, int, ...);

/* ---- descriptors and pipes ---- */

int sp_pipe(int *fds) {
    if (pipe(fds) != 0) {
        fds[0] = -1;
        fds[1] = -1;
        return errno;
    }
    return 0;
}

int sp_close(int *fd) {
    if (*fd < 0) return 0;
    return close(*fd) == 0 ? 0 : errno;
}

int sp_set_nonblock(int *fd, int *on) {
    int flags = fcntl(*fd, F_GETFL, 0);
    if (flags < 0) return errno;
    if (*on) flags |= O_NONBLOCK;
    else flags &= ~O_NONBLOCK;
    return fcntl(*fd, F_SETFL, flags) == 0 ? 0 : errno;
}

int sp_set_cloexec(int *fd, int *on) {
    int flags = fcntl(*fd, F_GETFD, 0);
    if (flags < 0) return errno;
    if (*on) flags |= FD_CLOEXEC;
    else flags &= ~FD_CLOEXEC;
    return fcntl(*fd, F_SETFD, flags) == 0 ? 0 : errno;
}

int sp_dup2(int *oldfd, int *newfd) {
    return dup2(*oldfd, *newfd) == 0 ? 0 : errno;
}

int sp_open_devnull(int *writable, int *fd_out) {
    int fd = open("/dev/null", *writable ? O_WRONLY : O_RDONLY);
    if (fd < 0) return errno;
    *fd_out = fd;
    return 0;
}

/* ---- nonblocking I/O ---- */

/* Returns bytes read, 0 at EOF, -1 on error, -2 when it would block. */
int sp_read(int *fd, char *buf, int *len) {
    ssize_t n = read(*fd, buf, (size_t)*len);
    if (n >= 0) return (int)n;
    if (errno == EAGAIN || errno == EWOULDBLOCK) return -2;
    if (errno == EINTR) return -2;
    return -1;
}

/* Returns bytes written, -1 on error, -2 when it would block. */
int sp_write(int *fd, const char *buf, int *len) {
    ssize_t n = write(*fd, buf, (size_t)*len);
    if (n >= 0) return (int)n;
    if (errno == EAGAIN || errno == EWOULDBLOCK) return -2;
    if (errno == EINTR) return -2;
    return -1;
}

int sp_errno(int *out) {
    *out = errno;
    return 0;
}

/*
 * poll(2) wrapper. events[i]: 1 = POLLIN, 2 = POLLOUT. revents[i] receives
 * 1 = readable, 2 = writable, 4 = error/hangup/invalid. Returns number ready,
 * 0 timeout, or -errno.
 */
int sp_poll(int *fds, int *events, int *n, int *timeout_ms, int *revents) {
    if (*n < 0 || *n > 256) return -EINVAL;
    struct pollfd p[256];
    for (int i = 0; i < *n; i++) {
        p[i].fd = fds[i];
        p[i].events = 0;
        if (events[i] & 1) p[i].events |= POLLIN;
        if (events[i] & 2) p[i].events |= POLLOUT;
        p[i].revents = 0;
        revents[i] = 0;
    }
    int rc = poll(p, (nfds_t)*n, *timeout_ms);
    if (rc < 0) return -errno;
    for (int i = 0; i < *n; i++) {
        short re = p[i].revents;
        int out = 0;
        if (re & POLLIN) out |= 1;
        if (re & POLLOUT) out |= 2;
        if (re & (POLLERR | POLLHUP | POLLNVAL)) out |= 4;
        revents[i] = out;
    }
    return rc;
}

/* ---- processes ---- */

int sp_waitpid(int *pid, int *options, int *status_out) {
    int status = 0;
    pid_t rc = waitpid((pid_t)*pid, &status, *options);
    if (rc < 0) return -errno;
    *status_out = status;
    return (int)rc;
}

/* Matches Rust's ExitStatus::code().unwrap_or(-1). */
int sp_exit_code(int *status, int *out) {
    *out = WIFEXITED(*status) ? WEXITSTATUS(*status) : -1;
    return 0;
}

int sp_term_signal(int *status, int *out) {
    *out = WIFSIGNALED(*status) ? WTERMSIG(*status) : 0;
    return 0;
}

int sp_kill(int *pid, int *sig) {
    return kill((pid_t)*pid, *sig) == 0 ? 0 : errno;
}

int sp_getpid(int *out) {
    *out = (int)getpid();
    return 0;
}

int sp_getppid(int *out) {
    *out = (int)getppid();
    return 0;
}

/* Whether pid is this process or one of its ancestors. */
int sp_pid_is_ancestor(int *pid, int *out) {
    pid_t target = (pid_t)*pid;
    pid_t cur = getpid();
    *out = 0;
    if (target <= 1) return 0;
    for (int i = 0; i < 128 && cur > 1; i++) {
        if (cur == target) { *out = 1; return 0; }
        int mib[4] = { CTL_KERN, KERN_PROC, KERN_PROC_PID, (int)cur };
        struct kinfo_proc info;
        size_t len = sizeof(info);
        if (sysctl(mib, 4, NULL, &len, NULL, 0) != 0) break;
        if (len < sizeof(info)) break;
        if (sysctl(mib, 4, &info, &len, NULL, 0) != 0) break;
        pid_t next = info.kp_eproc.e_ppid;
        if (next <= 0 || next == cur) break;
        cur = next;
    }
    return 0;
}

int sp_now_ms(long long *out) {
    struct timespec ts;
    if (clock_gettime(CLOCK_MONOTONIC, &ts) != 0) {
        *out = 0;
        return errno;
    }
    *out = (long long)ts.tv_sec * 1000LL + (long long)ts.tv_nsec / 1000000LL;
    return 0;
}

/*
 * Spawn a child with posix_spawn(2), matching the properties Rust's
 * Command/posix_spawn uses: duplicated stdio, working directory, own process
 * group when requested, cleared signal mask, default SIGPIPE, close-on-exec
 * default.
 *
 * argv_block is a sequence of NUL-terminated strings ending with an extra NUL.
 * env_block is a sequence of NUL-terminated "KEY=VALUE" overrides ending with
 * an extra NUL. Unconfined children inherit the parent environment with those
 * overrides merged in; confined children receive only the env_block entries.
 * Returns 0 on success (pid in *pid_out), or an errno value.
 */
static int spawn_impl(const char *path, int *path_len,
                      const char *argv_block, int *argv_len,
                      const char *env_block, int *env_len,
                      const char *cwd, int *cwd_len,
                      int *stdin_fd, int *stdout_fd, int *stderr_fd,
                      int *new_pgroup, int *pid_out, int confined) {
    char *pathbuf = malloc((size_t)*path_len + 1);
    char *cwdbuf = malloc((size_t)*cwd_len + 1);
    if (!pathbuf || !cwdbuf) { free(pathbuf); free(cwdbuf); return ENOMEM; }
    memcpy(pathbuf, path, (size_t)*path_len); pathbuf[*path_len] = 0;
    memcpy(cwdbuf, cwd, (size_t)*cwd_len); cwdbuf[*cwd_len] = 0;

    const char *argv[512];
    int argc = 0;
    int i = 0;
    while (i < *argv_len && argc < 511) {
        const char *s = argv_block + i;
        argv[argc++] = s;
        i += (int)strlen(s) + 1;
    }
    argv[argc] = NULL;

    const char *over[256];
    int nover = 0;
    i = 0;
    while (i < *env_len && nover < 256) {
        const char *s = env_block + i;
        over[nover++] = s;
        i += (int)strlen(s) + 1;
    }

    int envc = 0;
    if (!confined && environ) while (environ[envc]) envc++;
    char **envp = calloc((size_t)envc + (size_t)nover + 1, sizeof(char *));
    if (!envp) { free(pathbuf); free(cwdbuf); return ENOMEM; }
    int e = 0;
    if (confined) {
        /* Confined children get only the explicit environment entries. */
        for (int j = 0; j < nover; j++) {
            if (over[j][0] != 0) envp[e++] = (char *)over[j];
        }
    } else {
        for (int k = 0; k < envc; k++) {
            int replaced = 0;
            for (int j = 0; j < nover; j++) {
                const char *eq = strchr(over[j], '=');
                size_t keylen = eq ? (size_t)(eq - over[j]) : strlen(over[j]);
                if (strncmp(environ[k], over[j], keylen) == 0 && environ[k][keylen] == '=') {
                    replaced = 1;
                    break;
                }
            }
            if (!replaced) envp[e++] = environ[k];
        }
        for (int j = 0; j < nover; j++) envp[e++] = (char *)over[j];
    }
    envp[e] = NULL;

    posix_spawn_file_actions_t actions;
    posix_spawnattr_t attr;
    int rc = posix_spawn_file_actions_init(&actions);
    if (rc != 0) goto done;
    rc = posix_spawnattr_init(&attr);
    if (rc != 0) { posix_spawn_file_actions_destroy(&actions); goto done; }

    int fds[3] = { *stdin_fd, *stdout_fd, *stderr_fd };
    for (int t = 0; t < 3; t++) {
        if (fds[t] >= 0) {
            rc = posix_spawn_file_actions_adddup2(&actions, fds[t], t);
            if (rc != 0) goto destroy;
        }
    }
    rc = posix_spawn_file_actions_addchdir_np(&actions, cwdbuf);
    if (rc != 0) goto destroy;

    sigset_t sigs;
    sigemptyset(&sigs);
    rc = posix_spawnattr_setsigmask(&attr, &sigs);
    if (rc != 0) goto destroy;
    sigaddset(&sigs, SIGPIPE);
    rc = posix_spawnattr_setsigdefault(&attr, &sigs);
    if (rc != 0) goto destroy;

    if (confined) {
        const uint32_t NONE = 0;
        const int TASK_BOOTSTRAP_PORT = 4;
        rc = posix_spawnattr_setspecialport_np(&attr, NONE, TASK_BOOTSTRAP_PORT);
        if (rc != 0) goto destroy;
        uint32_t none[3] = { NONE, NONE, NONE };
        rc = posix_spawnattr_set_registered_ports_np(&attr, none, 3);
        if (rc != 0) goto destroy;
        const uint32_t ALL_EXCEPTIONS = 0x3ffe;
        const int EXC_DEFAULT = 1;
        rc = posix_spawnattr_setexceptionports_np(&attr, ALL_EXCEPTIONS, NONE,
                                                  EXC_DEFAULT, 0);
        if (rc != 0) goto destroy;
    }

    short flags = POSIX_SPAWN_CLOEXEC_DEFAULT | POSIX_SPAWN_SETSIGDEF | POSIX_SPAWN_SETSIGMASK;
    if (*new_pgroup) {
        rc = posix_spawnattr_setpgroup(&attr, 0);
        if (rc != 0) goto destroy;
        flags |= POSIX_SPAWN_SETPGROUP;
    }
    rc = posix_spawnattr_setflags(&attr, flags);
    if (rc != 0) goto destroy;

    pid_t pid = 0;
    rc = posix_spawn(&pid, pathbuf, &actions, &attr, (char *const *)argv, envp);
    if (rc == 0) *pid_out = (int)pid;

destroy:
    posix_spawn_file_actions_destroy(&actions);
    posix_spawnattr_destroy(&attr);
done:
    free(envp);
    free(pathbuf);
    free(cwdbuf);
    return rc;
}

int sp_spawn(const char *path, int *path_len,
             const char *argv_block, int *argv_len,
             const char *env_block, int *env_len,
             const char *cwd, int *cwd_len,
             int *stdin_fd, int *stdout_fd, int *stderr_fd,
             int *new_pgroup, int *pid_out) {
    return spawn_impl(path, path_len, argv_block, argv_len, env_block, env_len,
                      cwd, cwd_len, stdin_fd, stdout_fd, stderr_fd, new_pgroup,
                      pid_out, 0);
}

int sp_spawn_confined(const char *path, int *path_len,
                      const char *argv_block, int *argv_len,
                      const char *env_block, int *env_len,
                      const char *cwd, int *cwd_len,
                      int *stdin_fd, int *stdout_fd, int *stderr_fd,
                      int *new_pgroup, int *pid_out) {
    return spawn_impl(path, path_len, argv_block, argv_len, env_block, env_len,
                      cwd, cwd_len, stdin_fd, stdout_fd, stderr_fd, new_pgroup,
                      pid_out, 1);
}

/* ---- signals and cancellation ---- */

static volatile sig_atomic_t g_cancel = 0;
static volatile sig_atomic_t g_seen = 0;
static volatile int g_wake_fd = -1;

static void notify(int fd, char c) {
    if (fd >= 0) {
        char b = c;
        ssize_t ignored = write(fd, &b, 1);
        (void)ignored;
    }
}

static void on_cancel(int sig) {
    if (sig == SIGINT && g_seen) _exit(128 + sig);
    g_seen = 1;
    g_cancel = 1;
    notify(g_wake_fd, sig == SIGINT ? 'I' : 'T');
}

static void on_child(int sig) {
    (void)sig;
    notify(g_wake_fd, 'H');
}

int sp_install_signals(int *wake_fd) {
    g_wake_fd = *wake_fd;
    signal(SIGPIPE, SIG_IGN);
    struct sigaction sa;
    memset(&sa, 0, sizeof sa);
    sa.sa_handler = on_cancel;
    sa.sa_flags = SA_RESTART;
    sigemptyset(&sa.sa_mask);
    if (sigaction(SIGINT, &sa, NULL) != 0) return errno;
    if (sigaction(SIGTERM, &sa, NULL) != 0) return errno;
    struct sigaction sc;
    memset(&sc, 0, sizeof sc);
    sc.sa_handler = on_child;
    sc.sa_flags = SA_RESTART | SA_NOCLDSTOP;
    sigemptyset(&sc.sa_mask);
    if (sigaction(SIGCHLD, &sc, NULL) != 0) return errno;
    return 0;
}

int sp_cancel_requested(int *out) {
    *out = g_cancel ? 1 : 0;
    return 0;
}

/* ---- kqueue process watch (worker watches its lead) ---- */

int sp_kq_new(int *out) {
    int kq = kqueue();
    if (kq < 0) return errno;
    fcntl(kq, F_SETFD, FD_CLOEXEC);
    *out = kq;
    return 0;
}

int sp_kq_watch_pid(int *kq, int *pid, int *existed) {
    struct kevent ev;
    EV_SET(&ev, (uintptr_t)*pid, EVFILT_PROC, EV_ADD | EV_CLEAR, NOTE_EXIT, 0, NULL);
    if (kevent(*kq, &ev, 1, NULL, 0, NULL) == 0) {
        *existed = 1;
        return 0;
    }
    if (errno == ESRCH) {
        *existed = 0;
        return 0;
    }
    return errno;
}

/* Returns 1 if the watched process exited, 0 on timeout, -errno on error. */
int sp_kq_wait(int *kq, int *timeout_ms, int *got) {
    struct timespec ts;
    struct timespec *tsp = NULL;
    if (*timeout_ms >= 0) {
        ts.tv_sec = *timeout_ms / 1000;
        ts.tv_nsec = (long)(*timeout_ms % 1000) * 1000000L;
        tsp = &ts;
    }
    struct kevent ev;
    int n = kevent(*kq, NULL, 0, &ev, 1, tsp);
    if (n < 0) return -errno;
    *got = n > 0 ? 1 : 0;
    return 0;
}

/*
 * Latched lead-process watcher shared by the worker loop, the HTTP transport
 * and the sandbox runner. sp_lead_watch_start arms a kqueue NOTE_EXIT watch;
 * sp_lead_lost reports the latched loss without blocking. The OS delivers the
 * parent exit asynchronously, so the shim observes it and COBOL decides how
 * each activity stops.
 */
static int g_lead_kq = -1;
static volatile sig_atomic_t g_lead_lost = 0;

int sp_lead_watch_start(int *pid, int *existed) {
    *existed = 0;
    if (g_lead_kq >= 0) {
        close(g_lead_kq);
        g_lead_kq = -1;
    }
    g_lead_lost = 0;
    if (*pid <= 1) return 0;
    int kq = kqueue();
    if (kq < 0) return errno;
    fcntl(kq, F_SETFD, FD_CLOEXEC);
    struct kevent ev;
    EV_SET(&ev, (uintptr_t)*pid, EVFILT_PROC, EV_ADD | EV_CLEAR, NOTE_EXIT, 0, NULL);
    if (kevent(kq, &ev, 1, NULL, 0, NULL) != 0) {
        int e = errno;
        close(kq);
        if (e == ESRCH) return 0;
        return e;
    }
    g_lead_kq = kq;
    *existed = 1;
    return 0;
}

int sp_lead_lost(int *lost) {
    if (g_lead_lost) {
        *lost = 1;
        return 0;
    }
    *lost = 0;
    if (g_lead_kq < 0) return 0;
    struct timespec zero = { 0, 0 };
    struct kevent ev;
    int n = kevent(g_lead_kq, NULL, 0, &ev, 1, &zero);
    if (n > 0) {
        g_lead_lost = 1;
        *lost = 1;
    } else if (n < 0 && errno != EINTR) {
        return errno;
    }
    return 0;
}

/* ---- files ---- */

int sp_file_exists(const char *path, int *len, int *exists) {
    char *p = malloc((size_t)*len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*len); p[*len] = 0;
    struct stat st;
    *exists = stat(p, &st) == 0 ? 1 : 0;
    free(p);
    return 0;
}

int sp_file_is_regular(const char *path, int *len, int *is_regular) {
    char *p = malloc((size_t)*len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*len); p[*len] = 0;
    struct stat st;
    *is_regular = (lstat(p, &st) == 0 && S_ISREG(st.st_mode)) ? 1 : 0;
    free(p);
    return 0;
}

/* Reads up to max bytes from path. *len_out gets bytes read. Returns errno or 0. */
int sp_read_file(const char *path, int *path_len, char *buf, int *max, int *len_out) {
    char *p = malloc((size_t)*path_len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    int fd = open(p, O_RDONLY);
    free(p);
    if (fd < 0) return errno;
    int total = 0;
    while (total < *max) {
        ssize_t n = read(fd, buf + total, (size_t)(*max - total));
        if (n > 0) { total += (int)n; continue; }
        if (n < 0 && errno == EINTR) continue;
        break;
    }
    close(fd);
    *len_out = total;
    return 0;
}

/*
 * Read a regular file without following symlinks and without blocking on a
 * FIFO, matching Skein's plain_file discipline. Returns 0 on success, an errno
 * value on failure, and sets *is_plain to 0 when the path is not a regular
 * file (including symlinks).
 */
/*
 * Reads all of standard input up to max bytes. Returns errno or 0. When the
 * input fills the buffer, probes for one more byte and returns EMSGSIZE with
 * *len_out set to the bytes read if more input exists.
 */
int sp_read_stdin(char *buf, int *max, int *len_out) {
    int total = 0;
    while (total < *max) {
        ssize_t n = read(0, buf + total, (size_t)(*max - total));
        if (n > 0) { total += (int)n; continue; }
        if (n < 0 && errno == EINTR) continue;
        if (n < 0) { *len_out = total; return errno; }
        *len_out = total;
        return 0;
    }
    if (total == *max) {
        char extra;
        for (;;) {
            ssize_t n = read(0, &extra, 1);
            if (n > 0) { *len_out = total; return EMSGSIZE; }
            if (n == 0) break;
            if (errno == EINTR) continue;
            *len_out = total;
            return errno;
        }
    }
    *len_out = total;
    return 0;
}

int sp_read_plain_file(const char *path, int *path_len, char *buf, int *max,
                       int *len_out, int *is_plain) {
    char *p = malloc((size_t)*path_len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    *is_plain = 0;
    *len_out = 0;
    int fd = open(p, O_RDONLY | O_NOFOLLOW | O_NONBLOCK);
    if (fd < 0) { int e = errno; free(p); return e; }
    free(p);
    struct stat st;
    if (fstat(fd, &st) != 0) { int e = errno; close(fd); return e; }
    if (!S_ISREG(st.st_mode)) { close(fd); return EINVAL; }
    *is_plain = 1;
    int total = 0;
    while (total < *max) {
        ssize_t n = read(fd, buf + total, (size_t)(*max - total));
        if (n > 0) { total += (int)n; continue; }
        if (n < 0 && errno == EINTR) continue;
        break;
    }
    close(fd);
    *len_out = total;
    return 0;
}

int sp_write_file(const char *path, int *path_len, const char *buf, int *len, int *mode) {
    char *p = malloc((size_t)*path_len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    int fd = open(p, O_WRONLY | O_CREAT | O_TRUNC, (mode_t)*mode);
    free(p);
    if (fd < 0) return errno;
    int total = 0;
    while (total < *len) {
        ssize_t n = write(fd, buf + total, (size_t)(*len - total));
        if (n > 0) { total += (int)n; continue; }
        if (n < 0 && errno == EINTR) continue;
        int e = errno;
        close(fd);
        return e;
    }
    return close(fd) == 0 ? 0 : errno;
}

/* Create a new file without following symlinks or replacing an existing file. */
int sp_write_file_new(const char *path, int *path_len, const char *buf, int *len, int *mode) {
    char *p = malloc((size_t)*path_len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    int fd = open(p, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW, (mode_t)*mode);
    if (fd < 0) { int e = errno; free(p); return e; }
    int total = 0;
    while (total < *len) {
        ssize_t n = write(fd, buf + total, (size_t)(*len - total));
        if (n > 0) { total += (int)n; continue; }
        if (n < 0 && errno == EINTR) continue;
        int e = errno;
        close(fd);
        unlink(p);
        free(p);
        return e;
    }
    int rc = 0;
    if (fsync(fd) != 0) rc = errno;
    if (close(fd) != 0 && rc == 0) rc = errno;
    if (rc != 0) unlink(p);
    free(p);
    return rc;
}

/* lstat metadata for change snapshots: kind 1 regular, 2 dir, 3 symlink, 4 other. */
int sp_stat_meta(const char *path, int *path_len, int *exists, int *kind,
                 long long *len, int *mode) {
    char *p = malloc((size_t)*path_len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    struct stat st;
    int rc = lstat(p, &st);
    int e = errno;
    free(p);
    *exists = 0; *kind = 0; *len = 0; *mode = 0;
    if (rc != 0) return (e == ENOENT || e == ENOTDIR) ? 0 : e;
    *exists = 1;
    if (S_ISREG(st.st_mode)) *kind = 1;
    else if (S_ISDIR(st.st_mode)) *kind = 2;
    else if (S_ISLNK(st.st_mode)) *kind = 3;
    else *kind = 4;
    *len = (long long)st.st_size;
    *mode = (int)st.st_mode;
    return 0;
}

int sp_sha256_file(const char *path, int *path_len, char *out_hex) {
    char *p = malloc((size_t)*path_len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    int fd = open(p, O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC);
    free(p);
    if (fd < 0) return errno;
    struct stat st;
    if (fstat(fd, &st) != 0) { int e = errno; close(fd); return e; }
    if (!S_ISREG(st.st_mode)) { close(fd); return EINVAL; }
    CC_SHA256_CTX ctx;
    CC_SHA256_Init(&ctx);
    unsigned char buf[16384];
    for (;;) {
        ssize_t n = read(fd, buf, sizeof buf);
        if (n > 0) { CC_SHA256_Update(&ctx, buf, (CC_LONG)n); continue; }
        if (n == 0) break;
        if (errno == EINTR) continue;
        int e = errno; close(fd); return e;
    }
    close(fd);
    unsigned char digest[CC_SHA256_DIGEST_LENGTH];
    CC_SHA256_Final(digest, &ctx);
    const char *hex = "0123456789abcdef";
    for (int i = 0; i < CC_SHA256_DIGEST_LENGTH; i++) {
        out_hex[i * 2] = hex[digest[i] >> 4];
        out_hex[i * 2 + 1] = hex[digest[i] & 15];
    }
    return 0;
}

int sp_read_symlink(const char *path, int *path_len, char *buf, int *max,
                    int *len_out) {
    char *p = malloc((size_t)*path_len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    ssize_t n = readlink(p, buf, (size_t)*max);
    int e = errno;
    free(p);
    if (n < 0) return e;
    if (n > *max) return ENOSPC;
    *len_out = (int)n;
    return 0;
}

int sp_remove_path(const char *path, int *path_len) {
    char *p = malloc((size_t)*path_len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    int rc = unlink(p) == 0 ? 0 : errno;
    free(p);
    return rc;
}

static int sync_parent_dir(const char *path) {
    char *copy = strdup(path);
    if (!copy) return ENOMEM;
    char *slash = strrchr(copy, '/');
    const char *parent;
    if (!slash) parent = ".";
    else if (slash == copy) parent = "/";
    else { *slash = 0; parent = copy; }
    int fd = open(parent, O_RDONLY | O_DIRECTORY | O_CLOEXEC);
    int rc = fd < 0 ? errno : (fsync(fd) == 0 ? 0 : errno);
    if (fd >= 0) close(fd);
    free(copy);
    return rc;
}

/* Remove one non-directory path after verifying its parent is not a symlink. */
int sp_remove_path_safe(const char *path, int *path_len) {
    char *p = malloc((size_t)*path_len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    char *slash = strrchr(p, '/');
    char *parent;
    if (!slash) parent = strdup(".");
    else if (slash == p) parent = strdup("/");
    else {
        size_t n = (size_t)(slash - p);
        parent = malloc(n + 1);
        if (parent) { memcpy(parent, p, n); parent[n] = 0; }
    }
    if (!parent) { free(p); return ENOMEM; }
    char *real = realpath(parent, NULL);
    if (!real) { int e = errno; free(parent); free(p); return e; }
    if (strcmp(real, parent) != 0) {
        free(real); free(parent); free(p); return ELOOP;
    }
    free(real); free(parent);
    int rc = unlink(p) == 0 ? 0 : errno;
    if (rc == 0) rc = sync_parent_dir(p);
    free(p);
    return rc;
}

/* Atomically restore one file or symlink, rejecting symlinked parent directories. */
int sp_write_temp_rename(const char *path, int *path_len, const char *data,
                         int *data_len, int *mode) {
    char *p = malloc((size_t)*path_len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    char *slash = strrchr(p, '/');
    char *parent;
    if (!slash) parent = strdup(".");
    else if (slash == p) parent = strdup("/");
    else {
        size_t n = (size_t)(slash - p);
        parent = malloc(n + 1);
        if (parent) { memcpy(parent, p, n); parent[n] = 0; }
    }
    if (!parent) { free(p); return ENOMEM; }
    char *real = realpath(parent, NULL);
    if (!real) { int e = errno; free(parent); free(p); return e; }
    if (strcmp(real, parent) != 0) {
        free(real); free(parent); free(p); return ELOOP;
    }
    free(real);
    size_t plen = strlen(parent) + 8 + 32 + 1;
    char *tmp = malloc(plen);
    if (!tmp) { free(parent); free(p); return ENOMEM; }
    const char *hex = "0123456789abcdef";
    int ok = 0;
    int fd = -1;
    for (int attempt = 0; attempt < 100 && !ok; attempt++) {
        unsigned char bytes[16];
        arc4random_buf(bytes, sizeof bytes);
        int n = snprintf(tmp, plen, "%s/.skein-", parent);
        for (int i = 0; i < 16; i++) {
            tmp[n + i * 2] = hex[bytes[i] >> 4];
            tmp[n + i * 2 + 1] = hex[bytes[i] & 15];
        }
        tmp[n + 32] = 0;
        if (S_ISLNK((mode_t)*mode)) {
            char *target = malloc((size_t)*data_len + 1);
            if (!target) { free(tmp); free(parent); free(p); return ENOMEM; }
            memcpy(target, data, (size_t)*data_len); target[*data_len] = 0;
            int rc = symlink(target, tmp);
            int e = errno;
            free(target);
            if (rc == 0) { ok = 1; break; }
            if (e != EEXIST) { free(tmp); free(parent); free(p); return e; }
        } else {
            fd = open(tmp, O_WRONLY | O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC,
                      0600);
            if (fd >= 0) { ok = 1; break; }
            if (errno != EEXIST) {
                int e = errno; free(tmp); free(parent); free(p); return e;
            }
        }
    }
    if (!ok) { free(tmp); free(parent); free(p); return EEXIST; }
    int rc = 0;
    if (fd >= 0) {
        int total = 0;
        while (total < *data_len) {
            ssize_t w = write(fd, data + total, (size_t)(*data_len - total));
            if (w > 0) { total += (int)w; continue; }
            if (w < 0 && errno == EINTR) continue;
            rc = w < 0 ? errno : EIO;
            break;
        }
        if (rc == 0 && fchmod(fd, (mode_t)(*mode & 0777)) != 0) rc = errno;
        if (rc == 0 && fsync(fd) != 0) rc = errno;
        if (close(fd) != 0 && rc == 0) rc = errno;
    }
    if (rc == 0 && rename(tmp, p) != 0) rc = errno;
    if (rc == 0) rc = sync_parent_dir(p);
    if (rc != 0) unlink(tmp);
    free(tmp); free(parent); free(p);
    return rc;
}

int sp_unlink(const char *path, int *path_len) {
    char *p = malloc((size_t)*path_len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    int rc = unlink(p) == 0 ? 0 : errno;
    free(p);
    return rc;
}

int sp_mkdir(const char *path, int *path_len, int *mode) {
    char *p = malloc((size_t)*path_len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    int rc = mkdir(p, (mode_t)*mode) == 0 ? 0 : errno;
    free(p);
    return rc;
}

int sp_file_size(const char *path, int *len, long long *size_out) {
    char *p = malloc((size_t)*len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*len); p[*len] = 0;
    struct stat st;
    int rc = stat(p, &st) == 0 ? 0 : errno;
    if (rc == 0) *size_out = (long long)st.st_size;
    free(p);
    return rc;
}

/* Whether lstat(2) succeeds for path, including dangling symlinks. */
int sp_lstat_exists(const char *path, int *path_len, int *exists) {
    char *p = malloc((size_t)*path_len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    struct stat st;
    int rc = lstat(p, &st);
    int e = errno;
    *exists = rc == 0 ? 1 : 0;
    free(p);
    if (rc == 0 || e == ENOENT || e == ENOTDIR) return 0;
    return e;
}

/*
 * Role text reader. kind: 0 = user/built-in path (follows symlinks, opens
 * with O_NONBLOCK), 1 = project role (openat chain rejecting symlinks at
 * .skein, roles and the file). status: 0 ok, 1 missing, 2 symlink,
 * 3 not regular, 4 too large, 5 I/O error (errno_out set).
 */
static int role_open_error(const char *full, int err, int *status_out,
                           int *errno_out) {
    if (err == ELOOP || err == ENOTDIR || err == EMLINK) {
        *status_out = 2;
        return 0;
    }
    if (err == ENOENT) {
        struct stat st;
        if (lstat(full, &st) != 0) {
            *status_out = 1;
            return 0;
        }
    }
    *status_out = 5;
    *errno_out = err;
    return 0;
}

static int role_finish_fd(int fd, char *buf, int max, int *len_out,
                          int *status_out, int *errno_out) {
    struct stat st;
    if (fstat(fd, &st) != 0) {
        *status_out = 5; *errno_out = errno; close(fd); return 0;
    }
    if (!S_ISREG(st.st_mode)) {
        *status_out = 3; close(fd); return 0;
    }
    int total = 0;
    while (total < max) {
        ssize_t n = read(fd, buf + total, (size_t)(max - total));
        if (n > 0) { total += (int)n; continue; }
        if (n == 0) break;
        if (errno == EINTR) continue;
        *status_out = 5; *errno_out = errno; close(fd); return 0;
    }
    if (total == max) {
        char extra;
        for (;;) {
            ssize_t n = read(fd, &extra, 1);
            if (n > 0) { *status_out = 4; close(fd); return 0; }
            if (n == 0) break;
            if (errno == EINTR) continue;
            *status_out = 5; *errno_out = errno; close(fd); return 0;
        }
    }
    close(fd);
    *len_out = total;
    *status_out = 0;
    return 0;
}

static int role_open_project(const char *full, int *status_out,
                             int *errno_out, int *fd_out) {
    size_t len = strlen(full);
    char *p = malloc(len + 1);
    char *fullz = malloc(len + 1);
    if (!p || !fullz) { free(p); free(fullz); *status_out = 5; *errno_out = ENOMEM; return 0; }
    memcpy(p, full, len + 1);
    memcpy(fullz, full, len + 1);
    ssize_t s0 = -1, s1 = -1, s2 = -1;
    int comps = 0;
    for (ssize_t i = (ssize_t)len - 1; i >= 0; i--) {
        if (p[i] != '/') continue;
        if (i == (ssize_t)len - 1) continue;
        if (comps == 0) { s2 = i; comps = 1; }
        else if (comps == 1) { s1 = i; comps = 2; }
        else if (comps == 2) { s0 = i; comps = 3; break; }
    }
    if (comps < 3 || s0 < 0 || s1 < 0 || s2 < 0) {
        *status_out = 5; *errno_out = EINVAL;
        free(p); free(fullz); return 0;
    }
    char *c3 = p + s2 + 1;
    p[s2] = 0;
    char *c2 = p + s1 + 1;
    p[s1] = 0;
    char *c1 = p + s0 + 1;
    p[s0] = 0;
    const char *above = (s0 == 0) ? "/" : p;
    int at = open(above, O_RDONLY | O_CLOEXEC);
    if (at < 0) {
        int e = errno;
        role_open_error(fullz, e, status_out, errno_out);
        free(p); free(fullz); return 0;
    }
    const char *steps[3] = { c1, c2, c3 };
    for (int i = 0; i < 3; i++) {
        int flags = O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC;
        if (i < 2) flags |= O_DIRECTORY;
        int fd = openat(at, steps[i], flags);
        if (fd < 0) {
            int e = errno;
            close(at);
            role_open_error(fullz, e, status_out, errno_out);
            free(p); free(fullz); return 0;
        }
        close(at);
        at = fd;
    }
    free(p); free(fullz);
    *status_out = 0;
    *fd_out = at;
    return 0;
}

int sp_read_role_text(const char *path, int *path_len, char *buf, int *max,
                      int *len_out, int *status_out, int *errno_out, int *kind) {
    *len_out = 0;
    *status_out = 0;
    *errno_out = 0;
    char *full = malloc((size_t)*path_len + 1);
    if (!full) { *status_out = 5; *errno_out = ENOMEM; return 0; }
    memcpy(full, path, (size_t)*path_len); full[*path_len] = 0;
    int fd = -1;
    if (*kind == 1) {
        role_open_project(full, status_out, errno_out, &fd);
        free(full);
        if (*status_out != 0) return 0;
    } else {
        fd = open(full, O_RDONLY | O_NONBLOCK | O_CLOEXEC);
        if (fd < 0) {
            int e = errno;
            role_open_error(full, e, status_out, errno_out);
            free(full);
            return 0;
        }
        free(full);
    }
    if (*max < 0) { close(fd); *status_out = 5; *errno_out = EINVAL; return 0; }
    return role_finish_fd(fd, buf, *max, len_out, status_out, errno_out);
}

/* Verified library SHA-256 (CommonCrypto) for journal integrity checks. */
int sp_sha256(const char *prefix, int *prefix_len,
              const char *data, int *data_len, char *out_hex) {
    unsigned char digest[CC_SHA256_DIGEST_LENGTH];
    CC_SHA256_CTX ctx;
    CC_SHA256_Init(&ctx);
    if (*prefix_len > 0) CC_SHA256_Update(&ctx, prefix, (CC_LONG)*prefix_len);
    if (*data_len > 0) CC_SHA256_Update(&ctx, data, (CC_LONG)*data_len);
    CC_SHA256_Final(digest, &ctx);
    const char *hex = "0123456789abcdef";
    for (int i = 0; i < CC_SHA256_DIGEST_LENGTH; i++) {
        out_hex[i * 2] = hex[digest[i] >> 4];
        out_hex[i * 2 + 1] = hex[digest[i] & 15];
    }
    return 0;
}

int sp_wall_ms(long long *out) {
    struct timespec ts;
    if (clock_gettime(CLOCK_REALTIME, &ts) != 0) {
        *out = 0;
        return errno;
    }
    *out = (long long)ts.tv_sec * 1000LL + ts.tv_nsec / 1000000LL;
    return 0;
}

/*
 * Process-local run-lock registry populated by sp_flock_hold. The held path
 * is copied so comparisons use exact bytes and length.
 */
static char *g_held_path = NULL;
static int g_held_path_len = 0;
static int g_held_fd = -1;
static dev_t g_held_dev;
static ino_t g_held_ino;

/* Open a path as a regular file owned by this user with no additional hard links. */
static int open_own_file(const char *path, int flags, mode_t mode, int *err_out) {
    int fd = open(path, flags | O_NOFOLLOW | O_CLOEXEC, mode);
    if (fd < 0) { *err_out = errno; return -1; }
    struct stat st;
    if (fstat(fd, &st) != 0) {
        *err_out = errno;
        close(fd);
        return -1;
    }
    if (!S_ISREG(st.st_mode)) {
        *err_out = EINVAL;
        close(fd);
        return -1;
    }
    if (st.st_nlink > 1 || st.st_uid != geteuid()) {
        *err_out = EPERM;
        close(fd);
        return -1;
    }
    *err_out = 0;
    return fd;
}

/*
 * Lock the whole file with a POSIX record lock, matching Rust
 * durability::hold_path. On Linux also hold flock for compatibility with
 * older workers. Errors are mapped to 35 for contention so COBOL callers
 * can report writer_locked uniformly.
 */
static int lock_whole_file(int fd, int *err_out) {
    struct flock all;
    memset(&all, 0, sizeof all);
    all.l_type = F_WRLCK;
    all.l_whence = SEEK_SET;
    all.l_start = 0;
    all.l_len = 0;
    if (fcntl(fd, F_SETLK, &all) != 0) {
        int e = errno;
        *err_out = (e == EAGAIN || e == EACCES) ? 35 : e;
        return -1;
    }
#ifdef __linux__
    if (flock(fd, LOCK_EX | LOCK_NB) != 0) {
        int e = errno;
        all.l_type = F_UNLCK;
        fcntl(fd, F_SETLK, &all);
        *err_out = (e == EWOULDBLOCK || e == EAGAIN) ? 35 : e;
        return -1;
    }
#endif
    *err_out = 0;
    return 0;
}

/* Whether path names the file already held by sp_flock_hold. */
static int held_same_file(const char *path, int path_len) {
    if (g_held_fd < 0 || path_len < 0) return 0;
    char *p = malloc((size_t)path_len + 1);
    if (!p) return 0;
    memcpy(p, path, (size_t)path_len); p[path_len] = 0;
    struct stat st;
    int same = lstat(p, &st) == 0 && S_ISREG(st.st_mode) &&
               st.st_dev == g_held_dev && st.st_ino == g_held_ino;
    free(p);
    return same;
}

int sp_flock_hold(const char *path, int *path_len, int *fd_out, int *err_out) {
    *fd_out = -1;
    *err_out = 0;
    if (*path_len < 0) { *err_out = EINVAL; return 0; }
    if (held_same_file(path, *path_len)) { *err_out = 35; return 0; }
    char *p = malloc((size_t)*path_len + 1);
    if (!p) { *err_out = ENOMEM; return 0; }
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    int e = 0;
    int fd = open_own_file(p, O_RDWR | O_CREAT, 0600, &e);
    if (fd < 0) {
        free(p);
        *err_out = e;
        return 0;
    }
    free(p);
    if (lock_whole_file(fd, &e) != 0) {
        close(fd);
        *err_out = e;
        return 0;
    }
    struct stat st;
    if (fstat(fd, &st) != 0) {
        int se = errno;
        close(fd);
        *err_out = se;
        return 0;
    }
    char *copy = malloc((size_t)*path_len + 1);
    if (!copy) {
        close(fd);
        *err_out = ENOMEM;
        return 0;
    }
    memcpy(copy, path, (size_t)*path_len); copy[*path_len] = 0;
    if (g_held_fd >= 0) close(g_held_fd);
    free(g_held_path);
    g_held_path = copy;
    g_held_path_len = *path_len;
    g_held_fd = fd;
    g_held_dev = st.st_dev;
    g_held_ino = st.st_ino;
    *fd_out = fd;
    *err_out = 0;
    return 0;
}

int sp_flock_release(int *fd) {
    int f = *fd;
    if (f >= 0 && f == g_held_fd) {
        free(g_held_path);
        g_held_path = NULL;
        g_held_path_len = 0;
        g_held_fd = -1;
    }
    if (f >= 0) close(f);
    *fd = -1;
    return 0;
}

/*
 * Acquire an exclusive nonblocking lock on path. Returns the descriptor in
 * *fd_out and 0 in *err_out on success, or -1 and errno on failure. If this
 * process already holds a run lock for the same file through sp_flock_hold,
 * succeeds without opening or re-locking and sets *fd_out = -2, *err_out = 0.
 * The -2 sentinel tells callers such as journal_write that the append is
 * covered by the run lock and the returned descriptor must not be unlocked or
 * closed.
 */
int sp_flock_exclusive(const char *path, int *path_len, int *fd_out, int *err_out) {
    if (held_same_file(path, *path_len)) {
        *fd_out = -2;
        *err_out = 0;
        return 0;
    }
    char *p = malloc((size_t)*path_len + 1);
    if (!p) { *err_out = ENOMEM; return 0; }
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    int e = 0;
    int fd = open_own_file(p, O_RDWR | O_CREAT, 0600, &e);
    free(p);
    if (fd < 0) { *err_out = e; *fd_out = -1; return 0; }
    if (lock_whole_file(fd, &e) != 0) {
        *err_out = e;
        close(fd);
        *fd_out = -1;
        return 0;
    }
    *fd_out = fd;
    *err_out = 0;
    return 0;
}

int sp_append_file(const char *path, int *path_len, const char *buf, int *len, int *mode) {
    char *p = malloc((size_t)*path_len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    int fd = open(p, O_WRONLY | O_CREAT | O_APPEND, (mode_t)*mode);
    free(p);
    if (fd < 0) return errno;
    int total = 0;
    while (total < *len) {
        ssize_t n = write(fd, buf + total, (size_t)(*len - total));
        if (n > 0) { total += (int)n; continue; }
        if (n < 0 && errno == EINTR) continue;
        int e = errno; close(fd); return e;
    }
    int rc = 0;
#ifdef F_FULLFSYNC
    if (fcntl(fd, F_FULLFSYNC) != 0) rc = 0; /* fall back to fsync */
#endif
    if (fsync(fd) != 0 && rc == 0) rc = errno;
    if (close(fd) != 0 && rc == 0) rc = errno;
    return rc;
}

/*
 * Truncate a regular file to *len bytes and sync it to storage. This is only
 * the OS interface (open, ftruncate, fsync, close); the recovery policy that
 * decides when and by how much to truncate lives in COBOL. Sets *err_out to
 * errno or 0 and always returns 0.
 */
int sp_truncate_sync(const char *path, int *path_len, long long *len,
                     int *err_out) {
    *err_out = 0;
    if (*path_len < 0 || *len < 0) { *err_out = EINVAL; return 0; }
    char *p = malloc((size_t)*path_len + 1);
    if (!p) { *err_out = ENOMEM; return 0; }
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    int e = 0;
    int fd = open_own_file(p, O_WRONLY, 0, &e);
    free(p);
    if (fd < 0) { *err_out = e; return 0; }
    if (ftruncate(fd, (off_t)*len) != 0) {
        *err_out = errno;
        close(fd);
        return 0;
    }
#ifdef F_FULLFSYNC
    if (fcntl(fd, F_FULLFSYNC) != 0) { /* fall back to fsync */ }
#endif
    if (fsync(fd) != 0) {
        *err_out = errno;
        close(fd);
        return 0;
    }
    if (close(fd) != 0) {
        *err_out = errno;
        return 0;
    }
    return 0;
}

int sp_sync_dir(const char *path, int *path_len) {
    char *p = malloc((size_t)*path_len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    int fd = open(p, O_RDONLY);
    free(p);
    if (fd < 0) return errno;
    int rc = fsync(fd) == 0 ? 0 : errno;
    close(fd);
    return rc;
}

/* ---- sandbox filesystem and process helpers ---- */

int sp_realpath(const char *path, int *path_len, char *out, int *out_max, int *out_len) {
    char *p = malloc((size_t)*path_len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    char *resolved = realpath(p, NULL);
    free(p);
    if (!resolved) return errno;
    int n = (int)strlen(resolved);
    if (n > *out_max) { free(resolved); return ENAMETOOLONG; }
    memcpy(out, resolved, (size_t)n);
    *out_len = n;
    free(resolved);
    return 0;
}

int sp_is_dir(const char *path, int *path_len, int *is_dir) {
    char *p = malloc((size_t)*path_len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    struct stat st;
    *is_dir = (stat(p, &st) == 0 && S_ISDIR(st.st_mode)) ? 1 : 0;
    free(p);
    return 0;
}

int sp_get_home(char *home, int *home_max, int *home_len,
                char *user, int *user_max, int *user_len) {
    long size = sysconf(_SC_GETPW_R_SIZE_MAX);
    if (size < 1024) size = 16384;
    char *buf = malloc((size_t)size);
    if (!buf) return ENOMEM;
    struct passwd pwd;
    struct passwd *found = NULL;
    int rc = getpwuid_r(getuid(), &pwd, buf, (size_t)size, &found);
    if (rc != 0) { free(buf); return rc; }
    if (!found || !found->pw_dir || !found->pw_name) { free(buf); return ENOENT; }
    int hl = (int)strlen(found->pw_dir);
    int ul = (int)strlen(found->pw_name);
    if (hl > *home_max || ul > *user_max) { free(buf); return ENAMETOOLONG; }
    memcpy(home, found->pw_dir, (size_t)hl);
    memcpy(user, found->pw_name, (size_t)ul);
    *home_len = hl;
    *user_len = ul;
    free(buf);
    return 0;
}

int sp_make_temp_dir(const char *base, int *base_len,
                     char *out, int *out_max, int *out_len) {
    char *p = malloc((size_t)*base_len + 64);
    if (!p) return ENOMEM;
    memcpy(p, base, (size_t)*base_len);
    p[*base_len] = 0;
    size_t n = strlen(p);
    if (n > 0 && p[n - 1] == '/') p[n - 1] = 0;
    n = strlen(p);
    const char *hex = "0123456789abcdef";
    for (int attempt = 0; attempt < 100; attempt++) {
        unsigned char bytes[16];
        arc4random_buf(bytes, sizeof bytes);
        memcpy(p + n, "/skein-", 7);
        for (int i = 0; i < 16; i++) {
            p[n + 7 + i * 2] = hex[bytes[i] >> 4];
            p[n + 7 + i * 2 + 1] = hex[bytes[i] & 15];
        }
        p[n + 39] = 0;
        if (mkdir(p, 0700) == 0) {
            chmod(p, 0700);
            int len = (int)strlen(p);
            if (len > *out_max) { rmdir(p); free(p); return ENAMETOOLONG; }
            memcpy(out, p, (size_t)len);
            *out_len = len;
            free(p);
            return 0;
        }
        if (errno != EEXIST) { int e = errno; free(p); return e; }
    }
    free(p);
    return EEXIST;
}

static int remove_tree_inner(const char *path) {
    struct stat st;
    if (lstat(path, &st) != 0) return errno;
    if (!S_ISDIR(st.st_mode)) return unlink(path) == 0 ? 0 : errno;
    chmod(path, 0700);
    DIR *d = opendir(path);
    if (!d) return errno;
    int rc = 0;
    struct dirent *ent;
    while ((ent = readdir(d)) != NULL) {
        if (strcmp(ent->d_name, ".") == 0 || strcmp(ent->d_name, "..") == 0) continue;
        size_t len = strlen(path) + 1 + strlen(ent->d_name) + 1;
        char *child = malloc(len);
        if (!child) { rc = ENOMEM; break; }
        snprintf(child, len, "%s/%s", path, ent->d_name);
        int r = remove_tree_inner(child);
        free(child);
        if (r != 0 && rc == 0) rc = r;
    }
    closedir(d);
    if (rc != 0) return rc;
    return rmdir(path) == 0 ? 0 : errno;
}

int sp_remove_tree(const char *path, int *path_len) {
    char *p = malloc((size_t)*path_len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    int rc = remove_tree_inner(p);
    free(p);
    return rc;
}

/* List directory entries as NUL-terminated records: 'D', 'L' or 'F' then name. */
int sp_list_dir(const char *path, int *path_len, char *buf, int *max,
                int *len_out, int *count_out) {
    char *p = malloc((size_t)*path_len + 1);
    if (!p) return ENOMEM;
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    DIR *d = opendir(p);
    if (!d) { int e = errno; free(p); return e; }
    int used = 0;
    int count = 0;
    struct dirent *ent;
    while ((ent = readdir(d)) != NULL) {
        if (strcmp(ent->d_name, ".") == 0 || strcmp(ent->d_name, "..") == 0) continue;
        size_t nlen = strlen(ent->d_name);
        if (used + (int)nlen + 2 > *max) { closedir(d); free(p); return ENOSPC; }
        size_t plen = strlen(p);
        char *child = malloc(plen + 1 + nlen + 1);
        if (!child) { closedir(d); free(p); return ENOMEM; }
        snprintf(child, plen + 1 + nlen + 1, "%s/%s", p, ent->d_name);
        struct stat st;
        char type = 'F';
        if (lstat(child, &st) == 0) {
            if (S_ISDIR(st.st_mode)) type = 'D';
            else if (S_ISLNK(st.st_mode)) type = 'L';
        }
        free(child);
        buf[used++] = type;
        memcpy(buf + used, ent->d_name, nlen);
        used += (int)nlen;
        buf[used++] = 0;
        count++;
    }
    closedir(d);
    free(p);
    *len_out = used;
    *count_out = count;
    return 0;
}

int sp_wait4_usage(int *pid, int *options, int *status_out,
                   long long *user_us, long long *system_us,
                   long long *maxrss, int *have_usage) {
    int status = 0;
    struct rusage ru;
    memset(&ru, 0, sizeof ru);
    pid_t rc = wait4((pid_t)*pid, &status, *options, &ru);
    if (rc < 0) return -errno;
    *status_out = status;
    if (rc > 0) {
        *user_us = (long long)ru.ru_utime.tv_sec * 1000000LL + ru.ru_utime.tv_usec;
        *system_us = (long long)ru.ru_stime.tv_sec * 1000000LL + ru.ru_stime.tv_usec;
        *maxrss = (long long)ru.ru_maxrss;
        *have_usage = 1;
    }
    return (int)rc;
}

int sp_mark_new(char *name, char *other) {
    unsigned char bytes[16];
    const char *hex = "0123456789abcdef";
    for (int which = 0; which < 2; which++) {
        arc4random_buf(bytes, sizeof bytes);
        char *out = which == 0 ? name : other;
        memcpy(out, "skein.", 6);
        for (int i = 0; i < 16; i++) {
            out[6 + i * 2] = hex[bytes[i] >> 4];
            out[6 + i * 2 + 1] = hex[bytes[i] & 15];
        }
        for (int k = 38; k < 64; k++) out[k] = ' ';
    }
    return 0;
}

static int mark_is_on(pid_t pid, const char *name, const char *other) {
    const int GLOBAL_NAME = 2;
    const int SANDBOX_CHECK_NO_REPORT = 0x40000000;
    int asked_other = sandbox_check(pid, "mach-lookup",
        GLOBAL_NAME | SANDBOX_CHECK_NO_REPORT, other);
    if (asked_other != 1) return 0;
    int asked = sandbox_check(pid, "mach-lookup",
        GLOBAL_NAME | SANDBOX_CHECK_NO_REPORT, name);
    return asked == 0;
}

int sp_mark_is_on(int *pid, char *name, char *other, int *on) {
    *on = mark_is_on((pid_t)*pid, name, other);
    return 0;
}

static int own_processes(pid_t **out, int *count) {
    int room = proc_listpids(PROC_UID_ONLY, (uint32_t)getuid(), NULL, 0);
    if (room < 0) return errno;
    int capacity = room + 256;
    pid_t *all = calloc((size_t)capacity, sizeof(pid_t));
    if (!all) return ENOMEM;
    int bytes = proc_listpids(PROC_UID_ONLY, (uint32_t)getuid(), all,
                              capacity * (int)sizeof(pid_t));
    if (bytes < 0) { int e = errno; free(all); return e; }
    int n = 0;
    pid_t self = getpid();
    for (int i = 0; i < bytes / (int)sizeof(pid_t); i++) {
        if (all[i] > 1 && all[i] != self) all[n++] = all[i];
    }
    *out = all;
    *count = n;
    return 0;
}

int sp_mark_end_all(char *name, char *other, char *err, int *err_max) {
    long long deadline_ms = 0;
    sp_now_ms(&deadline_ms);
    int none = 0;
    while (none < 3) {
        long long now = 0;
        sp_now_ms(&now);
        if (now > deadline_ms + 5000) {
            const char *msg = "failed to terminate a process started by the command";
            int n = (int)strlen(msg);
            if (n > *err_max) n = *err_max;
            memcpy(err, msg, (size_t)n);
            return 1;
        }
        pid_t *pids = NULL;
        int count = 0;
        int rc = own_processes(&pids, &count);
        if (rc != 0) {
            const char *msg = "list the processes";
            int n = (int)strlen(msg);
            if (n > *err_max) n = *err_max;
            memcpy(err, msg, (size_t)n);
            return 1;
        }
        int ours = 0;
        for (int i = 0; i < count; i++) {
            if (mark_is_on(pids[i], name, other)) {
                kill(pids[i], SIGKILL);
                ours++;
            }
        }
        free(pids);
        if (ours == 0) none++;
        else { none = 0; usleep(1000); }
    }
    return 0;
}

int sp_cpu_count(int *out) {
    long n = sysconf(_SC_NPROCESSORS_ONLN);
    *out = n > 0 ? (int)n : 1;
    return 0;
}
