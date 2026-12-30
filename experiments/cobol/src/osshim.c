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
#include <sys/time.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>
#include <CommonCrypto/CommonDigest.h>

extern char **environ;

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
 * an extra NUL; overrides replace inherited entries with the same key.
 * Returns 0 on success (pid in *pid_out), or an errno value.
 */
int sp_spawn(const char *path, int *path_len,
             const char *argv_block, int *argv_len,
             const char *env_block, int *env_len,
             const char *cwd, int *cwd_len,
             int *stdin_fd, int *stdout_fd, int *stderr_fd,
             int *new_pgroup, int *pid_out) {
    char *pathbuf = malloc((size_t)*path_len + 1);
    char *cwdbuf = malloc((size_t)*cwd_len + 1);
    if (!pathbuf || !cwdbuf) { free(pathbuf); free(cwdbuf); return ENOMEM; }
    memcpy(pathbuf, path, (size_t)*path_len); pathbuf[*path_len] = 0;
    memcpy(cwdbuf, cwd, (size_t)*cwd_len); cwdbuf[*cwd_len] = 0;

    const char *argv[128];
    int argc = 0;
    int i = 0;
    while (i < *argv_len && argc < 127) {
        const char *s = argv_block + i;
        argv[argc++] = s;
        i += (int)strlen(s) + 1;
    }
    argv[argc] = NULL;

    const char *over[64];
    int nover = 0;
    i = 0;
    while (i < *env_len && nover < 64) {
        const char *s = env_block + i;
        over[nover++] = s;
        i += (int)strlen(s) + 1;
    }

    int envc = 0;
    if (environ) while (environ[envc]) envc++;
    char **envp = calloc((size_t)envc + (size_t)nover + 1, sizeof(char *));
    if (!envp) { free(pathbuf); free(cwdbuf); return ENOMEM; }
    int e = 0;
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

int sp_flock_exclusive(const char *path, int *path_len, int *fd_out, int *err_out) {
    char *p = malloc((size_t)*path_len + 1);
    if (!p) { *err_out = ENOMEM; return 0; }
    memcpy(p, path, (size_t)*path_len); p[*path_len] = 0;
    int fd = open(p, O_RDWR | O_CREAT, 0600);
    free(p);
    if (fd < 0) { *err_out = errno; *fd_out = -1; return 0; }
    if (flock(fd, LOCK_EX | LOCK_NB) != 0) {
        *err_out = errno;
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
