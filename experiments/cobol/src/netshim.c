/*
 * Minimal TCP/TLS transport shim for the COBOL provider experiment.
 *
 * DNS resolution, TCP connect, nonblocking poll timeouts, and macOS
 * SecureTransport TLS live here because GnuCOBOL cannot safely invoke them.
 * HTTP formatting, header parsing, redirect/proxy rejection, streaming SSE
 * parsing, JSON handling, model/provider validation and retry policy live in
 * COBOL.
 */
#define _DARWIN_C_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <netdb.h>
#include <poll.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <sys/types.h>
#include <time.h>
#include <unistd.h>
#include <Security/SecureTransport.h>
#include <CoreFoundation/CoreFoundation.h>

#define MAX_CONN 1024
static SSLContextRef g_ssl[MAX_CONN];
/* Absolute monotonic deadline for each connection, fixed at connect start. */
static long long g_deadline_ms[MAX_CONN];

extern int sp_cancel_requested(int *out);
extern int sp_lead_lost(int *lost);

#define SP_ERR_CANCELLED 9000
#define SP_ERR_LEAD_LOST 9001

static long long now_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (long long)ts.tv_sec * 1000LL + ts.tv_nsec / 1000000LL;
}

/* Returns 0, SP_ERR_LEAD_LOST, or SP_ERR_CANCELLED when the transfer must stop. */
static int stop_reason(void) {
    int lost = 0;
    sp_lead_lost(&lost);
    if (lost) return SP_ERR_LEAD_LOST;
    int cancelled = 0;
    sp_cancel_requested(&cancelled);
    if (cancelled) return SP_ERR_CANCELLED;
    return 0;
}

static int wait_fd(int fd, short events, long long deadline) {
    for (;;) {
        int stop = stop_reason();
        if (stop) return stop;
        long long left = deadline - now_ms();
        if (left <= 0) return ETIMEDOUT;
        int slice = left > 50 ? 50 : (int)left;
        struct pollfd p = { fd, events, 0 };
        int rc = poll(&p, 1, slice);
        if (rc > 0) {
            stop = stop_reason();
            if (stop) return stop;
            return 0;
        }
        if (rc == 0) continue;
        if (errno != EINTR) return errno;
    }
}

static OSStatus ssl_read_cb(SSLConnectionRef conn, void *data, size_t *len) {
    int fd = *(const int *)conn;
    ssize_t n = recv(fd, data, *len, 0);
    if (n > 0) { *len = (size_t)n; return 0; }
    if (n == 0) { *len = 0; return errSSLClosedGraceful; }
    if (errno == EAGAIN || errno == EWOULDBLOCK) { *len = 0; return errSSLWouldBlock; }
    *len = 0;
    return errSSLClosedAbort;
}

static OSStatus ssl_write_cb(SSLConnectionRef conn, const void *data, size_t *len) {
    int fd = *(const int *)conn;
    ssize_t n = send(fd, data, *len, 0);
    if (n >= 0) { *len = (size_t)n; return 0; }
    if (errno == EAGAIN || errno == EWOULDBLOCK) { *len = 0; return errSSLWouldBlock; }
    *len = 0;
    return errSSLClosedAbort;
}

int sp_http_connect(const char *host, int *host_len, int *port,
                    int *use_tls, int *timeout_ms, int *conn_out, int *err_out) {
    long long deadline = now_ms() + *timeout_ms;
    *conn_out = -1;
    *err_out = 0;
    int stop = stop_reason();
    if (stop) { *err_out = stop; return 0; }
    char hostbuf[512];
    if (*host_len <= 0 || *host_len >= (int)sizeof(hostbuf)) { *err_out = EINVAL; return 0; }
    memcpy(hostbuf, host, (size_t)*host_len);
    hostbuf[*host_len] = 0;
    char portstr[16];
    snprintf(portstr, sizeof(portstr), "%d", *port);
#ifdef SP_TEST_CONNECT
    /* Tests may map a hostname (for example openrouter.ai) to the loopback mock. */
    const char *loop_host = getenv("SP_TEST_LOOPBACK_HOST");
    if (loop_host && strcmp(hostbuf, loop_host) == 0) {
        snprintf(hostbuf, sizeof(hostbuf), "%s", "127.0.0.1");
    }
#endif
    struct addrinfo hints;
    memset(&hints, 0, sizeof(hints));
    hints.ai_family = AF_UNSPEC;
    hints.ai_socktype = SOCK_STREAM;
    struct addrinfo *res = NULL;
    int gai = getaddrinfo(hostbuf, portstr, &hints, &res);
    if (gai != 0) { *err_out = 1000 + gai; return 0; }
    int fd = -1;
    int last_err = ECONNREFUSED;
    for (struct addrinfo *ai = res; ai; ai = ai->ai_next) {
        if (now_ms() >= deadline) { last_err = ETIMEDOUT; break; }
        fd = socket(ai->ai_family, ai->ai_socktype, ai->ai_protocol);
        if (fd < 0) { last_err = errno; continue; }
        int one = 1;
        setsockopt(fd, SOL_SOCKET, SO_NOSIGPIPE, &one, sizeof(one));
        fcntl(fd, F_SETFD, FD_CLOEXEC);
        int flags = fcntl(fd, F_GETFL, 0);
        fcntl(fd, F_SETFL, flags | O_NONBLOCK);
        int rc = connect(fd, ai->ai_addr, ai->ai_addrlen);
        if (rc != 0 && errno != EINPROGRESS) { last_err = errno; close(fd); fd = -1; continue; }
        if (rc != 0) {
            int w = wait_fd(fd, POLLOUT, deadline);
            if (w != 0) {
                last_err = w;
                close(fd);
                fd = -1;
                if (w == SP_ERR_CANCELLED) break;
                continue;
            }
            int soerr = 0; socklen_t sl = sizeof(soerr);
            getsockopt(fd, SOL_SOCKET, SO_ERROR, &soerr, &sl);
            if (soerr != 0) { last_err = soerr; close(fd); fd = -1; continue; }
        }
        break;
    }
    freeaddrinfo(res);
    if (fd < 0) { *err_out = last_err; return 0; }
    if (fd >= MAX_CONN) { close(fd); *err_out = EMFILE; return 0; }
    if (now_ms() >= deadline) { close(fd); *err_out = ETIMEDOUT; return 0; }
    if (*use_tls) {
        SSLContextRef ctx = SSLCreateContext(NULL, kSSLClientSide, kSSLStreamType);
        if (!ctx) { close(fd); *err_out = ENOMEM; return 0; }
        SSLSetIOFuncs(ctx, ssl_read_cb, ssl_write_cb);
        /* The connection ref points at the fd value. */
        static int fd_slot[MAX_CONN];
        fd_slot[fd] = fd;
        SSLSetConnection(ctx, (SSLConnectionRef)&fd_slot[fd]);
        SSLSetPeerDomainName(ctx, hostbuf, (size_t)*host_len);
        SSLSetProtocolVersionMin(ctx, kTLSProtocol12);
        for (;;) {
            int stop = stop_reason();
            if (stop) {
                CFRelease(ctx);
                close(fd);
                *err_out = stop;
                return 0;
            }
            if (now_ms() >= deadline) {
                CFRelease(ctx);
                close(fd);
                *err_out = ETIMEDOUT;
                return 0;
            }
            OSStatus st = SSLHandshake(ctx);
            if (now_ms() >= deadline) {
                CFRelease(ctx);
                close(fd);
                *err_out = ETIMEDOUT;
                return 0;
            }
            if (st == errSecSuccess) break;
            if (st == errSSLWouldBlock) {
                int w = wait_fd(fd, POLLIN | POLLOUT, deadline);
                if (w != 0) {
                    CFRelease(ctx);
                    close(fd);
                    *err_out = w;
                    return 0;
                }
                continue;
            }
            CFRelease(ctx);
            close(fd);
            *err_out = 2000 + (int)st;
            return 0;
        }
        g_ssl[fd] = ctx;
    }
    g_deadline_ms[fd] = deadline;
    *conn_out = fd;
    return 0;
}

int sp_http_write(int *conn, const char *buf, int *len, int *written, int *err_out) {
    *written = 0;
    *err_out = 0;
    int fd = *conn;
    if (fd < 0 || fd >= MAX_CONN) { *err_out = EBADF; return 0; }
    long long deadline = g_deadline_ms[fd];
    int off = 0;
    while (off < *len) {
        int stop = stop_reason();
        if (stop) { *written = off; *err_out = stop; return 0; }
        if (now_ms() >= deadline) { *written = off; *err_out = ETIMEDOUT; return 0; }
        if (g_ssl[fd]) {
            size_t processed = 0;
            OSStatus st = SSLWrite(g_ssl[fd], buf + off, (size_t)(*len - off), &processed);
            off += (int)processed;
            if (now_ms() >= deadline) { *written = off; *err_out = ETIMEDOUT; return 0; }
            if (st == errSecSuccess) continue;
            if (st == errSSLWouldBlock) {
                int w = wait_fd(fd, POLLOUT, deadline);
                if (w != 0) { *written = off; *err_out = w; return 0; }
                continue;
            }
            *written = off;
            *err_out = 2000 + (int)st;
            return 0;
        }
        ssize_t n = send(fd, buf + off, (size_t)(*len - off), 0);
        if (n > 0) {
            off += (int)n;
            if (now_ms() >= deadline) { *written = off; *err_out = ETIMEDOUT; return 0; }
            continue;
        }
        if (now_ms() >= deadline) { *written = off; *err_out = ETIMEDOUT; return 0; }
        if (n < 0 && (errno == EAGAIN || errno == EWOULDBLOCK)) {
            int w = wait_fd(fd, POLLOUT, deadline);
            if (w != 0) { *written = off; *err_out = w; return 0; }
            continue;
        }
        *written = off;
        *err_out = n < 0 ? errno : EPIPE;
        return 0;
    }
    *written = off;
    return 0;
}

/* Returns bytes read (>0), 0 on EOF, negative on error (-errno or -OSStatus). */
int sp_http_read(int *conn, char *buf, int *max, int *err_out) {
    *err_out = 0;
    int fd = *conn;
    if (fd < 0 || fd >= MAX_CONN) { *err_out = EBADF; return -1; }
    long long deadline = g_deadline_ms[fd];
    for (;;) {
        int stop = stop_reason();
        if (stop) { *err_out = stop; return -1; }
        if (now_ms() >= deadline) { *err_out = ETIMEDOUT; return -1; }
        if (g_ssl[fd]) {
            size_t processed = 0;
            OSStatus st = SSLRead(g_ssl[fd], buf, (size_t)*max, &processed);
            if (now_ms() >= deadline) { *err_out = ETIMEDOUT; return -1; }
            if (processed > 0) return (int)processed;
            if (st == errSecSuccess) return 0;
            if (st == errSSLClosedGraceful || st == errSSLClosedNoNotify) return 0;
            if (st == errSSLWouldBlock) {
                int w = wait_fd(fd, POLLIN, deadline);
                if (w != 0) { *err_out = w; return -1; }
                continue;
            }
            *err_out = 2000 + (int)st;
            return -1;
        }
        ssize_t n = recv(fd, buf, (size_t)*max, 0);
        if (now_ms() >= deadline) { *err_out = ETIMEDOUT; return -1; }
        if (n > 0) return (int)n;
        if (n == 0) return 0;
        if (errno == EAGAIN || errno == EWOULDBLOCK) {
            int w = wait_fd(fd, POLLIN, deadline);
            if (w != 0) { *err_out = w; return -1; }
            continue;
        }
        *err_out = errno;
        return -1;
    }
}

int sp_http_close(int *conn) {
    int fd = *conn;
    if (fd < 0 || fd >= MAX_CONN) return 0;
    if (g_ssl[fd]) {
        SSLClose(g_ssl[fd]);
        CFRelease(g_ssl[fd]);
        g_ssl[fd] = NULL;
    }
    close(fd);
    g_deadline_ms[fd] = 0;
    *conn = -1;
    return 0;
}
