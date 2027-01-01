/*
 * Small C probe for osshim.c behaviors that are not reachable through the
 * sandbox differential harness: bounded stdin reads and run-lock shims.
 */

#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

int sp_read_stdin(char *buf, int *max, int *len_out);
int sp_flock_hold(const char *path, int *path_len, int *fd_out, int *err_out);
int sp_flock_release(int *fd);
int sp_flock_exclusive(const char *path, int *path_len, int *fd_out,
                       int *err_out);
int sp_write_file_new(const char *path, int *path_len, const char *buf,
                      int *len, int *mode);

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

static int fork_lock_cmd(const char *path) {
    int len = (int)strlen(path);
    int fd = -1;
    int err = -1;
    sp_flock_hold(path, &len, &fd, &err);
    if (fd < 0) {
        printf("HOLD -1 %d\n", err);
        return 0;
    }
    pid_t child = fork();
    if (child < 0) {
        printf("FORK -1\n");
        return 1;
    }
    if (child == 0) {
        for (;;) pause();
    }
    int released = fd;
    sp_flock_release(&released);
    int fd2 = -1;
    int err2 = -1;
    sp_flock_exclusive(path, &len, &fd2, &err2);
    printf("AFTER %d %d\n", fd2, err2);
    if (fd2 >= 0) {
        int again = fd2;
        sp_flock_release(&again);
    }
    kill(child, SIGKILL);
    waitpid(child, NULL, 0);
    return 0;
}

static int write_new_cmd(const char *path, const char *data) {
    int plen = (int)strlen(path);
    int len = (int)strlen(data);
    int mode = 0600;
    int rc = sp_write_file_new(path, &plen, data, &len, &mode);
    printf("WRITE %d\n", rc);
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
    if (argc >= 3 && strcmp(argv[1], "fork-lock") == 0) {
        return fork_lock_cmd(argv[2]);
    }
    if (argc >= 4 && strcmp(argv[1], "write-new") == 0) {
        return write_new_cmd(argv[2], argv[3]);
    }
    fprintf(stderr, "usage: osshim_probe read-stdin MAX | flock-hold PATH | "
                    "flock-sequence PATH_A PATH_B | fork-lock PATH | "
                    "write-new PATH DATA\n");
    return 2;
}
