/*
 * Small C probe for osshim.c behaviors that are not reachable through the
 * sandbox differential harness: bounded stdin reads and run-lock shims.
 */

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int sp_read_stdin(char *buf, int *max, int *len_out);
int sp_flock_hold(const char *path, int *path_len, int *fd_out, int *err_out);
int sp_flock_release(int *fd);
int sp_flock_exclusive(const char *path, int *path_len, int *fd_out,
                       int *err_out);

static int read_stdin_cmd(int max) {
    char *buf = calloc((size_t)(max > 0 ? max : 1), 1);
    if (!buf) return 1;
    int len = -1;
    int rc = sp_read_stdin(buf, &max, &len);
    printf("RC %d LEN %d DATA ", rc, len);
    for (int i = 0; i < len; i++) {
        printf("%02x", (unsigned char)buf[i]);
    }
    printf("\n");
    free(buf);
    return 0;
}

static int flock_hold_cmd(const char *path) {
    int plen = (int)strlen(path);
    int fd = -99;
    int err = -99;
    sp_flock_hold(path, &plen, &fd, &err);
    printf("HOLD %d %d\n", fd, err);
    if (fd >= 0) {
        int released = fd;
        sp_flock_release(&released);
        printf("RELEASED %d\n", released);
    }
    return 0;
}

static int flock_sequence_cmd(const char *path_a, const char *path_b) {
    int alen = (int)strlen(path_a);
    int blen = (int)strlen(path_b);
    int fd = -99;
    int err = -99;
    sp_flock_hold(path_a, &alen, &fd, &err);
    printf("HOLD %d %d\n", fd, err);
    int held = fd;
    sp_flock_exclusive(path_a, &alen, &fd, &err);
    printf("SAME %d %d\n", fd, err);
    sp_flock_exclusive(path_b, &blen, &fd, &err);
    printf("OTHER %d %d\n", fd, err);
    int other = fd;
    sp_flock_release(&other);
    printf("OTHERRELEASE %d\n", other);
    sp_flock_release(&held);
    printf("RELEASE %d\n", held);
    sp_flock_exclusive(path_a, &alen, &fd, &err);
    printf("AFTER %d %d\n", fd, err);
    if (fd >= 0) {
        int released = fd;
        sp_flock_release(&released);
    }
    return 0;
}

int main(int argc, char **argv) {
    if (argc >= 3 && strcmp(argv[1], "read-stdin") == 0) {
        return read_stdin_cmd(atoi(argv[2]));
    }
    if (argc >= 3 && strcmp(argv[1], "flock-hold") == 0) {
        return flock_hold_cmd(argv[2]);
    }
    if (argc >= 4 && strcmp(argv[1], "flock-sequence") == 0) {
        return flock_sequence_cmd(argv[2], argv[3]);
    }
    fprintf(stderr, "usage: osshim_probe read-stdin MAX | flock-hold PATH | "
                    "flock-sequence PATH_A PATH_B\n");
    return 2;
}
