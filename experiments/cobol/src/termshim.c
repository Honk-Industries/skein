/*
 * Minimal terminal system interface for the COBOL terminal prototype:
 * termios raw mode with restoration, window size, and bounded key reads.
 * Rendering, key decoding, sanitization, input editing and application state
 * live in COBOL.
 */
#define _DARWIN_C_SOURCE
#include <errno.h>
#include <poll.h>
#include <signal.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <termios.h>
#include <unistd.h>

static int g_fd = -1;
static struct termios g_saved;
static volatile sig_atomic_t g_raw = 0;

static void restore_term(void) {
    if (g_raw && g_fd >= 0) {
        tcsetattr(g_fd, TCSAFLUSH, &g_saved);
        g_raw = 0;
    }
}

static void on_term_signal(int sig) {
    restore_term();
    _exit(128 + sig);
}

int sp_term_enter_raw(int *fd, int *err_out) {
    *err_out = 0;
    if (tcgetattr(*fd, &g_saved) != 0) { *err_out = errno; return 0; }
    struct termios raw = g_saved;
    cfmakeraw(&raw);
    if (tcsetattr(*fd, TCSAFLUSH, &raw) != 0) { *err_out = errno; return 0; }
    g_fd = *fd;
    g_raw = 1;
    atexit(restore_term);
    struct sigaction sa;
    memset(&sa, 0, sizeof sa);
    sa.sa_handler = on_term_signal;
    sigemptyset(&sa.sa_mask);
    sigaction(SIGTERM, &sa, NULL);
    sigaction(SIGHUP, &sa, NULL);
    return 0;
}

int sp_term_leave_raw(int *fd) {
    (void)fd;
    restore_term();
    g_fd = -1;
    return 0;
}

int sp_term_size(int *fd, int *rows, int *cols) {
    struct winsize ws;
    if (ioctl(*fd, TIOCGWINSZ, &ws) == 0) {
        *rows = ws.ws_row > 0 ? ws.ws_row : 24;
        *cols = ws.ws_col > 0 ? ws.ws_col : 80;
    } else {
        *rows = 24;
        *cols = 80;
    }
    return 0;
}

/* Returns bytes read (>0), 0 timeout, -1 EOF/error. */
int sp_term_read(int *fd, int *timeout_ms, char *buf, int *max, int *err_out) {
    *err_out = 0;
    struct pollfd p = { *fd, POLLIN, 0 };
    int rc = poll(&p, 1, *timeout_ms);
    if (rc == 0) return 0;
    if (rc < 0) {
        if (errno == EINTR) return 0;
        *err_out = errno;
        return -1;
    }
    ssize_t n = read(*fd, buf, (size_t)*max);
    if (n > 0) return (int)n;
    if (n == 0) return -1;
    if (errno == EINTR || errno == EAGAIN || errno == EWOULDBLOCK) return 0;
    *err_out = errno;
    return -1;
}

int sp_term_write(int *fd, const char *buf, int *len) {
    int off = 0;
    while (off < *len) {
        ssize_t n = write(*fd, buf + off, (size_t)(*len - off));
        if (n > 0) { off += (int)n; continue; }
        if (n < 0 && errno == EINTR) continue;
        return n < 0 ? errno : EIO;
    }
    return 0;
}
